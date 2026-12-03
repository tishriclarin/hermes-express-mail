use hermes_encrypted_outbox::Store;
use hermes_mail_core::outbox::FencedOutboxStore;
use std::{fs, path::PathBuf, sync::atomic::{AtomicU64, Ordering}};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Dir(PathBuf);
impl Dir {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!("hermes-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Dir { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
#[test]
fn encrypted_reopen_and_wrong_key() {
    let d = Dir::new();
    let key = [42; 32];
    let mut s = Store::open(&d.0, &key).unwrap();
    s.enqueue("a", "m", b"synthetic payload").unwrap();
    drop(s);
    let bytes = fs::read(d.0.join("outbox.db")).unwrap();
    assert!(!bytes.starts_with(b"SQLite format 3\0"));
    assert!(Store::open(&d.0, &[43;32]).is_err());
    let mut s = Store::open(&d.0, &key).unwrap();
    assert_eq!(s.claim_fenced("a", "m").unwrap(), Some((1, b"synthetic payload".to_vec())));
}
#[test]
fn exclusive_owner_and_recovery() {
    let d = Dir::new();
    let key = [42;32];
    let mut s = Store::open(&d.0, &key).unwrap();
    assert!(Store::open(&d.0, &key).is_err());
    s.enqueue("a", "m", b"payload").unwrap();
    assert!(s.claim_fenced("a", "m").unwrap().is_some());
    drop(s);
    let mut s = Store::open(&d.0, &key).unwrap();
    assert_eq!(s.recover("a").unwrap(), 1);
    assert!(s.claim_fenced("a", "m").unwrap().is_none());
}
#[test]
fn rejects_zero_key() {
    let d = Dir::new();
    assert!(Store::open(&d.0, &[0;32]).is_err());
}

 // Run the same test executable as a separate OS process. The child must
 // fail to open while the parent owns the lock, then succeed after release.
#[test]
fn subprocess_lock_probe() {
    let Some(dir) = std::env::var_os("HERMES_TEST_LOCK_DIR") else { return; };
    let result = Store::open(std::path::Path::new(&dir), &[42; 32]);
    if std::env::var_os("HERMES_TEST_EXPECT_LOCKED").is_some() {
        assert!(matches!(result, Err(hermes_encrypted_outbox::Error::Io)));
    } else {
        assert!(result.is_ok());
    }
}

#[test]
fn independent_process_ownership() {
    let d = Dir::new();
    let owner = Store::open(&d.0, &[42; 32]).unwrap();
    let probe = |locked: bool| {
        let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
        cmd.args(["--exact", "subprocess_lock_probe", "--nocapture"])
            .env("HERMES_TEST_LOCK_DIR", &d.0)
            .env_remove("HERMES_TEST_EXPECT_LOCKED");
        if locked { cmd.env("HERMES_TEST_EXPECT_LOCKED", "1"); }
        let output = cmd.output().unwrap();
        assert!(output.status.success(), "child probe failed: {:?}", output);
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    };
    probe(true);
    drop(owner);
    probe(false);
}

#[test]
fn repeated_failed_open_releases_owner() {
    let d = Dir::new();
    let key = [42; 32];
    let mut owner = Store::open(&d.0, &key).unwrap();
    owner.enqueue("a", "m", b"durable").unwrap();
    drop(owner);
    for _ in 0..32 {
        assert!(matches!(
            Store::open(&d.0, &[43; 32]),
            Err(hermes_encrypted_outbox::Error::Encryption)
        ));
        let owner = Store::open(&d.0, &key).unwrap();
        assert!(matches!(
            Store::open(&d.0, &key),
            Err(hermes_encrypted_outbox::Error::Io)
        ));
        drop(owner);
    }
    let mut owner = Store::open(&d.0, &key).unwrap();
    assert_eq!(
        owner.claim_fenced("a", "m").unwrap(),
        Some((1, b"durable".to_vec()))
    );
}
