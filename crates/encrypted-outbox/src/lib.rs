//! Candidate SQLCipher adapter. Requires an app-private directory and a key
//! obtained from OS secure storage. Not yet wired into production dispatch.
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::{fs::{File, OpenOptions}, path::Path};
use fs2::FileExt;
use hermes_mail_core::{DeliveryState, outbox::FencedOutboxStore};
#[path = "../../../storage/outbox-queries.rs"]
mod queries;

#[derive(Debug)]
pub enum Error { Io, Database, Encryption, Invalid }
impl From<rusqlite::Error> for Error { fn from(_: rusqlite::Error) -> Self { Self::Database } }
impl From<std::io::Error> for Error { fn from(_: std::io::Error) -> Self { Self::Io } }

struct OwnerLock(File);
impl Drop for OwnerLock {
    fn drop(&mut self) {
        // The database is dropped before this guard (including on open errors).
        // Closing the file remains the fallback if explicit unlock fails.
        let _ = FileExt::unlock(&self.0);
    }
}

pub struct Store { db: Connection, _owner: OwnerLock, claimed_since_open: bool }
impl Store {
    /// All cooperating processes must use the same private directory and lock
    /// inode. Never unlink the lock file. No network filesystem support.
    pub fn open(dir: &Path, key: &[u8;32]) -> Result<Self, Error> {
        if key.iter().all(|b| *b == 0) { return Err(Error::Invalid); }
        // Defense in depth: reject redirected or non-regular storage paths.
        // This is not a substitute for an OS-enforced private directory:
        // metadata checks alone cannot prevent concurrent path replacement.
        if !std::fs::symlink_metadata(dir)?.file_type().is_dir() {
            return Err(Error::Invalid);
        }
        for name in ["outbox.lock", "outbox.db", "outbox.db-journal", "outbox.db-wal", "outbox.db-shm"] {
            match std::fs::symlink_metadata(dir.join(name)) {
                Ok(meta) if !meta.file_type().is_file() => return Err(Error::Invalid),
                #[cfg(unix)]
                Ok(meta) if std::os::unix::fs::MetadataExt::nlink(&meta) != 1 => return Err(Error::Invalid),
                Ok(_) => {},
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {},
                Err(e) => return Err(e.into()),
            }
        }
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let owner = options.open(dir.join("outbox.lock"))?;
        // Check the opened object too, not just its preflight pathname.
        let opened = owner.metadata()?;
        if !opened.is_file() { return Err(Error::Invalid); }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let current = std::fs::symlink_metadata(dir.join("outbox.lock"))?;
            if !current.is_file() || opened.nlink() != 1
                || opened.dev() != current.dev() || opened.ino() != current.ino() {
                return Err(Error::Invalid);
            }
        }
        FileExt::try_lock_exclusive(&owner)?;
        // Explicitly unlock on every exit, including failed SQLCipher opens.
        // A concurrent fork may briefly inherit the file description on Unix;
        // closing only our descriptor would leave its flock held until exec.
        let owner = OwnerLock(owner);
        let mut db = Connection::open(dir.join("outbox.db"))?;
        let version: String = db.query_row("PRAGMA cipher_version", [], |r| r.get(0))
            .map_err(|_| Error::Encryption)?;
        if version.is_empty() { return Err(Error::Encryption); }
        // SQLCipher expects a quoted raw-key literal, not a SQLite BLOB.
        use std::fmt::Write;
        let mut raw_key = zeroize::Zeroizing::new(String::with_capacity(67));
        raw_key.push_str("x'");
        for byte in key {
            write!(&mut raw_key, "{byte:02x}").map_err(|_| Error::Invalid)?;
        }
        raw_key.push('\'');
        db.pragma_update(None, "key", raw_key.as_str())?;
        drop(raw_key);
        db.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_,i64>(0))
            .map_err(|_| Error::Encryption)?;
        db.pragma_update(None, "synchronous", "FULL")?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        match version {
            0 => { tx.execute_batch(include_str!("../../../storage/outbox-v1.sql"))?;
                   tx.pragma_update(None, "user_version", 1)?; }
            1 => {},
            _ => return Err(Error::Invalid),
        }
        tx.commit()?;
        Ok(Self { db, _owner: owner, claimed_since_open: false })
    }
    pub fn enqueue(&mut self, account: &str, key: &str, payload: &[u8]) -> Result<(), Error> {
        self.db.execute("INSERT INTO outbox_v1(account,message_key,payload) VALUES (?1,?2,?3)", params![account,key,payload])?;
        Ok(())
    }
    pub fn recover(&mut self, account: &str) -> Result<usize, Error> {
        // Recovery is a startup-only operation, before any dispatch claim.
        if self.claimed_since_open { return Err(Error::Invalid); }
        Ok(self.db.execute(queries::RECOVER, [account])?)
    }
}
impl FencedOutboxStore for Store {
    type Error = Error;
    type Message = Vec<u8>;
    fn claim_fenced(&mut self, account: &str, key: &str) -> Result<Option<(u64,Vec<u8>)>, Error> {
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row: Option<(i64,Vec<u8>)> = tx.query_row(queries::CLAIM, params![account,key],
            |r| Ok((r.get(0)?,r.get(1)?))).optional()?;
        tx.commit()?;
        if row.is_some() { self.claimed_since_open = true; }
        Ok(row.map(|(g,p)| (g as u64,p)))
    }
    fn finish_fenced(&mut self, account: &str, key: &str, generation: u64, next: DeliveryState) -> Result<bool, Error> {
        let state = match next {
            DeliveryState::Queued => "queued", DeliveryState::Accepted => "accepted",
            DeliveryState::Uncertain => "uncertain", DeliveryState::Rejected => "rejected",
            DeliveryState::Submitting => return Err(Error::Invalid),
        };
        let generation = i64::try_from(generation).map_err(|_| Error::Invalid)?;
        Ok(self.db.execute(queries::FINISH, params![state,account,key,generation])? == 1)
    }
}
