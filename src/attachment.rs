//! Attachment presentation and exclusive export policy; never launches files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presentation {
    PlainText,
    DownloadOnly,
}

/// Only explicitly declared plain text may be rendered, and only as inert text.
/// The caller must enforce byte limits and must not interpret markup or URLs.
pub fn presentation(content_type: &str, size: u64, limit: u64) -> Presentation {
    if size <= limit && content_type.trim().eq_ignore_ascii_case("text/plain") {
        Presentation::PlainText
    } else {
        Presentation::DownloadOnly
    }
}

/// Read an inert preview with a hard cap on actual decoded bytes, not metadata.
/// Invalid UTF-8, oversized bodies and read failures are never previewed.
/// The caller must still render the returned text without markup or links.
pub fn read_preview<R: std::io::Read>(
    reader: R,
    content_type: &str,
    declared_size: u64,
    limit: u64,
) -> Option<String> {
    use std::io::Read;
    let limit = limit.min(256 * 1024);
    if presentation(content_type, declared_size, limit) != Presentation::PlainText {
        return None;
    }
    let mut bytes = Vec::new();
    reader.take(limit + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 != declared_size || bytes.len() as u64 > limit {
        return None;
    }
    let text = String::from_utf8(bytes).ok()?;
    // Reject terminal escape sequences and invisible direction overrides and zero-width formatting characters.
    if text.chars().any(|c| {
        (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
            || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}')
    }) {
        return None;
    }
    Some(text)
}

/// Return a conservative display/export name. Never use this as a unique
/// storage key; export must use exclusive creation and explicit user consent.
pub fn safe_name(input: &str) -> String {
    let name: String = input
        .chars()
        .take(100)
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    // Windows normalizes trailing dots; remove them on every platform.
    let name = name.trim_matches('.');
    if name.is_empty() {
        "attachment".into()
    } else {
        format!("attachment-{name}")
    }
}

/// Export only to a caller-selected trusted private directory, after explicit
/// user consent. Never overwrite an existing file or follow a final symlink.
/// Stage and validate before publishing with a no-overwrite hard link.
/// Requires a trusted directory and hard-link support; crash remnants may remain.
/// This is not a substitute for platform directory-handle security.
#[must_use = "inspect cleanup_warning and durability_warning before treating export as fully reconciled"]
#[derive(Debug)]
pub struct ExportOutcome {
    pub path: std::path::PathBuf,
    pub cleanup_warning: Option<std::io::ErrorKind>,
    /// Publication may exist even when directory synchronization fails.
    pub durability_warning: Option<std::io::ErrorKind>,
}

/// Deprecated alias for the detailed API. Both names preserve all warnings.
/// The old path-only return type was intentionally removed: a published file
/// must not be reported as a retryable failure or silently lose warnings.
#[deprecated(note = "use export_exclusive_detailed and inspect both warnings")]
pub fn export_exclusive<R: std::io::Read>(
    reader: R,
    directory: &std::path::Path,
    name: &str,
    expected_size: u64,
    limit: u64,
) -> std::io::Result<ExportOutcome> {
    export_exclusive_detailed(reader, directory, name, expected_size, limit)
}

/// Publish without treating a post-publication cleanup warning as a failed export.
pub fn export_exclusive_detailed<R: std::io::Read>(
    mut reader: R,
    directory: &std::path::Path,
    name: &str,
    expected_size: u64,
    limit: u64,
) -> std::io::Result<ExportOutcome> {
    use std::io::{Error, ErrorKind, Write};
    if expected_size > limit || expected_size == u64::MAX {
        return Err(Error::new(ErrorKind::InvalidInput, "attachment size"));
    }
    // Reject a symlink at the directory itself before creating plaintext.
    // This is a preflight check, not protection against directory replacement.
    let metadata = std::fs::symlink_metadata(directory)?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(Error::new(ErrorKind::InvalidInput, "attachment directory"));
    }
    // Reject group/world-accessible export directories on Unix. This is
    // defense in depth; the caller still must establish trusted ownership
    // and ancestors, and prevent concurrent directory replacement.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(Error::new(
                ErrorKind::PermissionDenied,
                "attachment directory",
            ));
        }
    }
    let path = directory.join(safe_name(name));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut nonce = [0u8; 16];
    getrandom::getrandom(&mut nonce).map_err(|_| Error::other("attachment staging randomness"))?;
    let staging = directory.join(format!(
        ".hermes-export-{}",
        base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, nonce),
    ));
    let mut file = options.open(&staging)?;
    let result = (|| {
        let mut bounded = std::io::Read::take(&mut reader, expected_size);
        let copied = std::io::copy(&mut bounded, &mut file)?;
        let mut extra = [0u8; 1];
        let trailing = loop {
            match reader.read(&mut extra) {
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                result => break result?,
            }
        };
        if copied != expected_size || trailing != 0 {
            return Err(Error::new(
                ErrorKind::InvalidData,
                "attachment size mismatch",
            ));
        }
        file.flush()?;
        file.sync_all()?;
        Ok(())
    })();
    drop(file);
    let published = result.and_then(|()| std::fs::hard_link(&staging, &path));
    // A missing staging name already satisfies cleanup; never retry publication.
    let cleanup = reconcile_cleanup(std::fs::remove_file(&staging));
    let durability = sync_export_directory(directory);
    finish_export_with_durability(path, published, cleanup, durability)
}

/// Failed publication with uncertain staging cleanup durability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportDurabilityUncertain {
    pub publication: std::io::ErrorKind,
    pub cleanup: Option<std::io::ErrorKind>,
    pub durability: std::io::ErrorKind,
}

impl std::fmt::Display for ExportDurabilityUncertain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "attachment publication failed ({:?}); cleanup ({:?}); directory sync failed ({:?}); reconciliation required",
            self.publication, self.cleanup, self.durability
        )
    }
}

impl std::error::Error for ExportDurabilityUncertain {}

fn finish_export_with_durability(
    path: std::path::PathBuf,
    published: std::io::Result<()>,
    cleanup: std::io::Result<()>,
    durability: std::io::Result<()>,
) -> std::io::Result<ExportOutcome> {
    let durability_warning = durability.err().map(|error| error.kind());
    if let (Err(publication), Some(durability)) = (&published, durability_warning) {
        return Err(std::io::Error::other(ExportDurabilityUncertain {
            publication: publication.kind(),
            cleanup: cleanup.err().map(|error| error.kind()),
            durability,
        }));
    }
    let mut outcome = finish_export(path, published, cleanup)?;
    outcome.durability_warning = durability_warning;
    Ok(outcome)
}

/// Recover orphaned plaintext staging names after a crash.
///
/// Call only during startup, before any export workers, with exclusive
/// ownership of a trusted private directory and its ancestors. Do not
/// run against a user download directory or a directory shared with
/// another process. This is not race-safe against directory replacement.
/// Published attachment names are never removed.
#[must_use = "inspect failures and durability_warning before allowing exports"]
#[derive(Debug, Default, PartialEq, Eq)]
pub struct StagingRecovery {
    pub removed: usize,
    pub failures: Vec<std::io::ErrorKind>,
    pub durability_warning: Option<std::io::ErrorKind>,
}

/// Match only canonical staging names generated from a 16-byte nonce.
fn is_staging_name(name: &str) -> bool {
    use base64::Engine;
    let Some(encoded) = name.strip_prefix(".hermes-export-") else {
        return false;
    };
    if encoded.len() != 22 {
        return false;
    }
    let engine = &base64::engine::general_purpose::URL_SAFE_NO_PAD;
    match engine.decode(encoded) {
        Ok(bytes) => bytes.len() == 16 && engine.encode(bytes) == encoded,
        Err(_) => false,
    }
}

/// Remove only canonical regular staging files, preserving published hard
/// links. Unexpected file types are reported, never followed or removed.
/// The caller must establish exclusive directory ownership as above.
pub fn recover_staging(directory: &std::path::Path) -> std::io::Result<StagingRecovery> {
    use std::io::{Error, ErrorKind};
    let metadata = std::fs::symlink_metadata(directory)?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(Error::new(ErrorKind::InvalidInput, "attachment directory"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(Error::new(
                ErrorKind::PermissionDenied,
                "attachment directory",
            ));
        }
    }
    let mut report = StagingRecovery::default();
    for entry in std::fs::read_dir(directory)? {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                report.failures.push(error.kind());
                continue;
            }
        };
        if !entry.file_name().to_str().is_some_and(is_staging_name) {
            continue;
        }
        match entry.file_type() {
            Ok(kind) if kind.is_file() => match std::fs::remove_file(entry.path()) {
                Ok(()) => report.removed += 1,
                Err(error) if error.kind() == ErrorKind::NotFound => (),
                Err(error) => report.failures.push(error.kind()),
            },
            Ok(_) => report.failures.push(ErrorKind::InvalidData),
            Err(error) if error.kind() == ErrorKind::NotFound => (),
            Err(error) => report.failures.push(error.kind()),
        }
    }
    // Sync even if no names remain: a previous unlink may not be durable.
    report.durability_warning = sync_export_directory(directory)
        .err()
        .map(|error| error.kind());
    Ok(report)
}

/// Startup recovery was incomplete. Error details contain only error kinds,
/// not attachment names or directory paths.
impl std::fmt::Display for StagingRecovery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "attachment recovery incomplete ({} failures; durability {:?})",
            self.failures.len(),
            self.durability_warning
        )
    }
}

impl std::error::Error for StagingRecovery {}

/// Fail-closed export gate for a dedicated private directory.
/// On Unix, hold an advisory lock on the directory throughout recovery and
/// export. All cooperating workers must use this gate. Trusted ancestors,
/// local filesystems, user consent and local authentication remain caller
/// responsibilities. Path checks are not race-safe against hostile replacement.
/// Do not use the low-level export functions alongside a session.
pub struct AttachmentExportSession {
    directory: std::path::PathBuf,
    #[cfg(unix)]
    directory_lock: std::fs::File,
    blocked: bool,
}

impl AttachmentExportSession {
    /// Recover before permitting any exports. Unsupported platforms fail
    /// before touching staging files, rather than accepting uncertain durability.
    #[cfg(unix)]
    pub fn start(directory: std::path::PathBuf) -> std::io::Result<Self> {
        use std::io::{Error, ErrorKind};
        if !directory.is_absolute() {
            return Err(Error::new(ErrorKind::InvalidInput, "attachment directory"));
        }
        let initial = std::fs::symlink_metadata(&directory)?;
        if !initial.is_dir() {
            return Err(Error::new(ErrorKind::InvalidInput, "attachment directory"));
        }
        let directory_lock = std::fs::File::open(&directory)?;
        validate_locked_directory(&directory, &directory_lock)?;
        // Nonblocking: a second cooperating process must never recover
        // another process's active plaintext staging files.
        directory_lock.try_lock()?;
        validate_locked_directory(&directory, &directory_lock)?;
        let report = recover_staging(&directory)?;
        if !report.failures.is_empty() || report.durability_warning.is_some() {
            return Err(Error::other(report));
        }
        validate_locked_directory(&directory, &directory_lock)?;
        Ok(Self {
            directory,
            directory_lock,
            blocked: false,
        })
    }

    #[cfg(not(unix))]
    pub fn start(_: std::path::PathBuf) -> std::io::Result<Self> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    /// Once blocked, callers must stop workers and reconcile under exclusive
    /// ownership before creating a new session. Never blindly retry publication.
    pub fn is_blocked(&self) -> bool {
        self.blocked
    }

    /// Serialize exports within this session and preserve the original result.
    /// Block subsequent exports on any failure or post-publication warning.
    /// Set the gate before invoking the reader so unwinding also leaves it blocked.
    pub fn export<R: std::io::Read>(
        &mut self,
        reader: R,
        name: &str,
        expected_size: u64,
        limit: u64,
    ) -> std::io::Result<ExportOutcome> {
        use std::io::{Error, ErrorKind};
        if self.blocked {
            return Err(Error::new(
                ErrorKind::PermissionDenied,
                "attachment reconciliation required",
            ));
        }
        self.blocked = true;
        #[cfg(unix)]
        validate_locked_directory(&self.directory, &self.directory_lock)?;
        let result = export_exclusive_detailed(reader, &self.directory, name, expected_size, limit);
        if let Ok(outcome) = &result {
            self.blocked =
                outcome.cleanup_warning.is_some() || outcome.durability_warning.is_some();
        }
        result
    }
}

// Detect stable path substitution and unsafe permissions before operations.
// These checks cannot exclude replacement between path-based syscalls.
#[cfg(unix)]
fn validate_locked_directory(
    path: &std::path::Path,
    handle: &std::fs::File,
) -> std::io::Result<()> {
    use std::io::ErrorKind;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    let current = std::fs::symlink_metadata(path)?;
    let opened = handle.metadata()?;
    if !current.is_dir()
        || !opened.is_dir()
        || current.dev() != opened.dev()
        || current.ino() != opened.ino()
        || current.permissions().mode() & 0o077 != 0
    {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

// Directory synchronization is not portable through std on non-Unix targets.
#[cfg(unix)]
fn sync_export_directory(directory: &std::path::Path) -> std::io::Result<()> {
    std::fs::File::open(directory)?.sync_all()
}

#[cfg(not(unix))]
fn sync_export_directory(_: &std::path::Path) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// Both publication and staging cleanup failed; do not retry blindly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportReconciliationRequired {
    pub publication: std::io::ErrorKind,
    pub cleanup: std::io::ErrorKind,
}

impl std::fmt::Display for ExportReconciliationRequired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "attachment publication failed ({:?}); staging cleanup failed ({:?}); reconciliation required",
            self.publication, self.cleanup
        )
    }
}

impl std::error::Error for ExportReconciliationRequired {}

// Normalize only absence; permission and I/O failures must remain visible.
fn reconcile_cleanup(result: std::io::Result<()>) -> std::io::Result<()> {
    match result {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

// Separate outcome classification from filesystem operations for deterministic tests.
fn finish_export(
    path: std::path::PathBuf,
    published: std::io::Result<()>,
    cleanup: std::io::Result<()>,
) -> std::io::Result<ExportOutcome> {
    use std::io::Error;
    if let Err(error) = published {
        return match cleanup {
            Ok(()) => Err(error),
            Err(cleanup_error) => Err(Error::other(ExportReconciliationRequired {
                publication: error.kind(),
                cleanup: cleanup_error.kind(),
            })),
        };
    }
    // Publication succeeded; do not report a retryable failure after commit.
    // The detailed API preserves the cleanup warning for callers that can reconcile it.
    Ok(ExportOutcome {
        path,
        cleanup_warning: cleanup.err().map(|error| error.kind()),
        durability_warning: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Create private test directories atomically, independent of the runner umask.
    fn create_private_dir(path: &std::path::Path) {
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(path).unwrap();
    }

    #[test]
    fn recovery_preserves_published_links_and_unrelated_files() {
        let dir = std::env::temp_dir().join(format!(
            "hermes-recovery-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        create_private_dir(&dir);
        let staging = dir.join(".hermes-export-AAAAAAAAAAAAAAAAAAAAAA");
        let published = dir.join("attachment-report.txt");
        let unrelated = dir.join(".hermes-export-not-a-nonce");
        std::fs::write(&staging, b"published").unwrap();
        std::fs::hard_link(&staging, &published).unwrap();
        std::fs::write(&unrelated, b"unrelated").unwrap();
        let report = recover_staging(&dir).unwrap();
        assert_eq!(report.removed, 1);
        assert!(report.failures.is_empty());
        assert!(!staging.exists());
        assert_eq!(std::fs::read(published).unwrap(), b"published");
        assert_eq!(std::fs::read(unrelated).unwrap(), b"unrelated");
        let again = recover_staging(&dir).unwrap();
        assert_eq!(again.removed, 0);
        assert!(again.failures.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn session_recovers_before_export_and_blocks_after_failure() {
        use std::io::ErrorKind;
        let dir = std::env::temp_dir().join(format!(
            "hermes-session-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        create_private_dir(&dir);
        let staging = dir.join(".hermes-export-AAAAAAAAAAAAAAAAAAAAAA");
        std::fs::write(&staging, b"orphan").unwrap();
        let mut session = AttachmentExportSession::start(dir.clone()).unwrap();
        assert!(!staging.exists());
        let first = session.export(&b"abc"[..], "x", 3, 3).unwrap();
        assert!(!session.is_blocked());
        assert_eq!(std::fs::read(&first.path).unwrap(), b"abc");
        assert!(session.export(&b"xyz"[..], "x", 3, 3).is_err());
        assert!(session.is_blocked());
        let denied = session.export(&b"xyz"[..], "y", 3, 3).unwrap_err();
        assert_eq!(denied.kind(), ErrorKind::PermissionDenied);
        assert!(!dir.join(safe_name("y")).exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn session_lock_prevents_competing_recovery() {
        let dir = std::env::temp_dir().join(format!(
            "hermes-session-lock-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        create_private_dir(&dir);
        let session = AttachmentExportSession::start(dir.clone()).unwrap();
        let staging = dir.join(".hermes-export-AAAAAAAAAAAAAAAAAAAAAA");
        std::fs::write(&staging, b"active").unwrap();
        let Err(error) = AttachmentExportSession::start(dir.clone()) else {
            panic!("competing recovery must not acquire the directory lock");
        };
        assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock);
        assert_eq!(std::fs::read(&staging).unwrap(), b"active");
        drop(session);
        let next = AttachmentExportSession::start(dir.clone()).unwrap();
        assert!(!staging.exists());
        drop(next);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn session_blocks_export_after_directory_replacement() {
        let dir = std::env::temp_dir().join(format!(
            "hermes-session-replace-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        create_private_dir(&dir);
        let mut session = AttachmentExportSession::start(dir.clone()).unwrap();
        let moved = dir.with_extension("original");
        std::fs::rename(&dir, &moved).unwrap();
        create_private_dir(&dir);
        let error = session.export(&b"x"[..], "test", 1, 1).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(session.is_blocked());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        drop(session);
        std::fs::remove_dir_all(dir).unwrap();
        std::fs::remove_dir_all(moved).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn session_rejects_unexpected_staging_type() {
        use std::os::unix::fs::symlink;
        let dir = std::env::temp_dir().join(format!(
            "hermes-session-link-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        create_private_dir(&dir);
        let target = dir.join("target");
        std::fs::write(&target, b"preserve").unwrap();
        let staging = dir.join(".hermes-export-AAAAAAAAAAAAAAAAAAAAAA");
        symlink(&target, &staging).unwrap();
        let Err(error) = AttachmentExportSession::start(dir.clone()) else {
            panic!("unexpected staging type must block startup");
        };
        let report = error
            .get_ref()
            .and_then(|detail| detail.downcast_ref::<StagingRecovery>())
            .unwrap();
        assert_eq!(report.failures, vec![std::io::ErrorKind::InvalidData]);
        assert_eq!(std::fs::read(&target).unwrap(), b"preserve");
        assert_eq!(std::fs::read_link(&staging).unwrap(), target);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(not(unix))]
    #[test]
    fn session_rejects_unsupported_directory_durability() {
        let Err(error) = AttachmentExportSession::start("unused".into()) else {
            panic!("unsupported platform must block startup");
        };
        assert_eq!(error.kind(), std::io::ErrorKind::Unsupported);
    }

    #[test]
    fn recovery_rejects_noncanonical_names() {
        assert!(is_staging_name(".hermes-export-AAAAAAAAAAAAAAAAAAAAAA"));
        for name in [
            ".hermes-export-AAAAAAAAAAAAAAAAAAAAAB",
            ".hermes-export-AAAAAAAAAAAAAAAAAAAAAA=",
            ".hermes-export-short",
            "attachment-AAAAAAAAAAAAAAAAAAAAAA",
        ] {
            assert!(!is_staging_name(name));
        }
    }

    #[test]
    fn cleanup_reconciliation_is_idempotent_and_preserves_failures() {
        use std::io::ErrorKind;
        assert!(reconcile_cleanup(Ok(())).is_ok());
        assert!(reconcile_cleanup(Err(ErrorKind::NotFound.into())).is_ok());
        for kind in [ErrorKind::PermissionDenied, ErrorKind::Other] {
            assert_eq!(
                reconcile_cleanup(Err(kind.into())).unwrap_err().kind(),
                kind
            );
        }
    }

    #[test]
    fn export_outcomes_preserve_publication_and_cleanup_status() {
        use std::io::{Error, ErrorKind};
        let path = std::path::PathBuf::from("attachment-test");
        let success = finish_export(path.clone(), Ok(()), Ok(())).unwrap();
        assert_eq!(success.path, path);
        assert_eq!(success.cleanup_warning, None);
        let warning = finish_export(
            path.clone(),
            Ok(()),
            Err(ErrorKind::PermissionDenied.into()),
        )
        .unwrap();
        assert_eq!(warning.path, path);
        assert_eq!(warning.cleanup_warning, Some(ErrorKind::PermissionDenied));
        let failure =
            finish_export(path.clone(), Err(ErrorKind::AlreadyExists.into()), Ok(())).unwrap_err();
        assert_eq!(failure.kind(), ErrorKind::AlreadyExists);
        let combined = finish_export(
            path,
            Err(Error::new(ErrorKind::AlreadyExists, "private destination")),
            Err(Error::new(ErrorKind::PermissionDenied, "private staging")),
        )
        .unwrap_err();
        assert_eq!(combined.kind(), ErrorKind::Other);
        let detail = combined
            .get_ref()
            .and_then(|error| error.downcast_ref::<ExportReconciliationRequired>())
            .unwrap();
        assert_eq!(detail.publication, ErrorKind::AlreadyExists);
        assert_eq!(detail.cleanup, ErrorKind::PermissionDenied);
        let message = combined.to_string();
        assert!(message.contains("AlreadyExists"));
        assert!(message.contains("PermissionDenied"));
        assert!(message.contains("reconciliation required"));
        assert!(!message.contains("private"));
    }

    #[test]
    fn published_outcome_preserves_both_warnings() {
        use std::io::ErrorKind;
        for cleanup in [None, Some(ErrorKind::PermissionDenied)] {
            for durability in [None, Some(ErrorKind::Unsupported)] {
                let path = std::path::PathBuf::from("attachment-test");
                let outcome = finish_export_with_durability(
                    path.clone(),
                    Ok(()),
                    cleanup.map_or(Ok(()), |kind| Err(kind.into())),
                    durability.map_or(Ok(()), |kind| Err(kind.into())),
                )
                .unwrap();
                assert_eq!(outcome.path, path);
                assert_eq!(outcome.cleanup_warning, cleanup);
                assert_eq!(outcome.durability_warning, durability);
            }
        }
    }

    #[test]
    #[allow(deprecated)]
    fn legacy_export_alias_returns_detailed_outcome() {
        let dir = std::env::temp_dir().join(format!(
            "hermes-alias-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        create_private_dir(&dir);
        let outcome = export_exclusive(&b"abc"[..], &dir, "alias.txt", 3, 3).unwrap();
        assert_eq!(std::fs::read(&outcome.path).unwrap(), b"abc");
        assert_eq!(outcome.cleanup_warning, None);
        #[cfg(not(unix))]
        assert_eq!(
            outcome.durability_warning,
            Some(std::io::ErrorKind::Unsupported)
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_publication_preserves_directory_sync_failure() {
        use std::io::ErrorKind;
        for cleanup in [None, Some(ErrorKind::PermissionDenied)] {
            let error = finish_export_with_durability(
                "attachment-test".into(),
                Err(ErrorKind::AlreadyExists.into()),
                cleanup.map_or(Ok(()), |kind| Err(kind.into())),
                Err(ErrorKind::Unsupported.into()),
            )
            .unwrap_err();
            let detail = error
                .get_ref()
                .and_then(|error| error.downcast_ref::<ExportDurabilityUncertain>())
                .unwrap();
            assert_eq!(detail.publication, ErrorKind::AlreadyExists);
            assert_eq!(detail.cleanup, cleanup);
            assert_eq!(detail.durability, ErrorKind::Unsupported);
        }
    }

    #[test]
    fn active_content_is_not_previewed() {
        for mime in ["text/html", "image/svg+xml", "application/pdf", ""] {
            assert_eq!(presentation(mime, 1, 100), Presentation::DownloadOnly);
        }
        assert_eq!(
            presentation("text/plain", 101, 100),
            Presentation::DownloadOnly
        );
        assert_eq!(
            presentation("TEXT/PLAIN", 100, 100),
            Presentation::PlainText
        );
    }

    #[test]
    fn preview_checks_actual_body() {
        assert_eq!(
            read_preview(&b"hello"[..], "text/plain", 5, 5),
            Some("hello".into())
        );
        assert_eq!(read_preview(&b"hello!"[..], "text/plain", 5, 5), None);
        assert_eq!(read_preview(&b"hi"[..], "text/plain", 5, 5), None);
        assert_eq!(read_preview(&[255u8][..], "text/plain", 1, 5), None);
        assert_eq!(read_preview(&b"hi"[..], "text/html", 2, 5), None);
    }

    #[test]
    fn preview_rejects_control_and_direction_overrides() {
        for text in [
            "a\u{001b}[31m",
            "a\u{0000}",
            "a\u{202e}exe",
            "a\u{2067}b",
            "a\u{200b}b",
            "a\u{200c}b",
            "a\u{200d}b",
            "a\u{2060}b",
            "a\u{feff}b",
        ] {
            assert_eq!(
                read_preview(text.as_bytes(), "text/plain", text.len() as u64, 100),
                None
            );
        }
        let text = "hello\nworld\t!";
        assert_eq!(
            read_preview(text.as_bytes(), "text/plain", text.len() as u64, 100),
            Some(text.into())
        );
    }

    #[test]
    fn exclusive_export_never_overwrites() {
        let dir = std::env::temp_dir().join(format!(
            "hermes-export-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        create_private_dir(&dir);
        let outcome = export_exclusive_detailed(&b"abc"[..], &dir, "x.txt", 3, 3).unwrap();
        assert!(outcome.cleanup_warning.is_none());
        #[cfg(not(unix))]
        assert_eq!(
            outcome.durability_warning,
            Some(std::io::ErrorKind::Unsupported)
        );
        let path = outcome.path;
        assert!(export_exclusive_detailed(&b"xyz"[..], &dir, "x.txt", 3, 3).is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"abc");
        assert!(export_exclusive_detailed(&b"abcd"[..], &dir, "y.txt", 3, 3).is_err());
        assert!(export_exclusive_detailed(&b"a"[..], &dir, "z.txt", 3, 3).is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn export_rejects_destination_symlink() {
        use std::os::unix::fs::symlink;
        let dir = std::env::temp_dir().join(format!(
            "hermes-link-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        create_private_dir(&dir);
        let target = dir.join("target");
        std::fs::write(&target, b"original").unwrap();
        let destination = dir.join(safe_name("x.txt"));
        symlink(&target, &destination).unwrap();
        assert!(export_exclusive_detailed(&b"abc"[..], &dir, "x.txt", 3, 3).is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"original");
        assert_eq!(std::fs::read_link(&destination).unwrap(), target);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn export_rejects_directory_symlink() {
        use std::os::unix::fs::symlink;
        let dir = std::env::temp_dir().join(format!(
            "hermes-dir-link-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        create_private_dir(&dir);
        let target = dir.join("target");
        create_private_dir(&target);
        let alias = dir.join("alias");
        symlink(&target, &alias).unwrap();
        assert!(export_exclusive_detailed(&b"abc"[..], &alias, "x.txt", 3, 3).is_err());
        assert_eq!(std::fs::read_dir(&target).unwrap().count(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn export_retries_interrupted_eof_probe() {
        struct InterruptedEof(bool);
        impl std::io::Read for InterruptedEof {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                if self.0 {
                    Ok(0)
                } else {
                    self.0 = true;
                    Err(std::io::ErrorKind::Interrupted.into())
                }
            }
        }
        let dir = std::env::temp_dir().join(format!(
            "hermes-eof-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        create_private_dir(&dir);
        let outcome =
            export_exclusive_detailed(InterruptedEof(false), &dir, "empty", 0, 0).unwrap();
        assert!(outcome.cleanup_warning.is_none());
        let path = outcome.path;
        assert_eq!(std::fs::metadata(path).unwrap().len(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn export_rejects_shared_accessible_directory() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!(
            "hermes-shared-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        create_private_dir(&dir);
        for mode in [0o770, 0o707, 0o750, 0o705, 0o740, 0o704] {
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
            let error = export_exclusive_detailed(&b"abc"[..], &dir, "x.txt", 3, 3).unwrap_err();
            assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        }
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(export_exclusive_detailed(&b"abc"[..], &dir, "x.txt", 3, 3).is_ok());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn export_names_have_no_trailing_dots_or_reserved_device_basename() {
        assert_eq!(safe_name("report.txt..."), "attachment-report.txt");
        assert_eq!(safe_name("CON.txt"), "attachment-CON.txt");
        assert_eq!(safe_name("..."), "attachment");
    }

    #[test]
    fn names_are_conservative() {
        for input in [
            "../../secret",
            "C:\\Windows\\file",
            "CON",
            "a\u{202e}exe",
            "...",
        ] {
            let name = safe_name(input);
            assert!(name.starts_with("attachment"));
            assert!(name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')));
        }
    }
}
