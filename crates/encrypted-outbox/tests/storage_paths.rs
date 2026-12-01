#![cfg(unix)]
use hermes_encrypted_outbox::Store;
use std::{fs, os::unix::fs::symlink};

#[test]
fn rejects_redirected_storage_paths_without_touching_target() {
    let root = std::env::temp_dir().join(format!(
        "hermes-paths-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let dir = root.join("private");
    fs::create_dir(&dir).unwrap();
    let target = root.join("target");
    fs::write(&target, b"sentinel").unwrap();
    let key = [42u8; 32];
    for name in ["outbox.lock", "outbox.db", "outbox.db-journal", "outbox.db-wal", "outbox.db-shm"] {
        let path = dir.join(name);
        symlink(&target, &path).unwrap();
        assert!(Store::open(&dir, &key).is_err(), "{name}");
        assert_eq!(fs::read(&target).unwrap(), b"sentinel");
        fs::remove_file(path).unwrap();
    }
    for name in ["outbox.lock", "outbox.db", "outbox.db-journal", "outbox.db-wal", "outbox.db-shm"] {
        let path = dir.join(name);
        fs::hard_link(&target, &path).unwrap();
        assert!(Store::open(&dir, &key).is_err(), "hard link: {name}");
        assert_eq!(fs::read(&target).unwrap(), b"sentinel");
        fs::remove_file(path).unwrap();
    }
    let alias = root.join("alias");
    symlink(&dir, &alias).unwrap();
    assert!(Store::open(&alias, &key).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn new_lock_file_is_not_accessible_to_group_or_others() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!(
        "hermes-lock-mode-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    let store = Store::open(&dir, &[42u8; 32]).unwrap();
    let mode = fs::metadata(dir.join("outbox.lock")).unwrap().permissions().mode();
    assert_eq!(mode & 0o077, 0);
    drop(store);
    fs::remove_dir_all(dir).unwrap();
}
