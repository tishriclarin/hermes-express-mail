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
