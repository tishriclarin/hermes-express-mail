use hermes_encrypted_outbox::Store;
use hermes_mail_core::outbox::FencedOutboxStore;

#[test]
fn recovery_cannot_interrupt_claimed_submission() {
    let dir = std::env::temp_dir().join(format!(
        "hermes-recovery-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let key = [42u8; 32];
    {
        let mut store = Store::open(&dir, &key).unwrap();
        store.enqueue("account", "message", b"payload").unwrap();
        assert_eq!(store.recover("account").unwrap(), 0);
        assert!(store.claim_fenced("account", "message").unwrap().is_some());
        assert!(store.recover("account").is_err());
    }
    {
        let mut store = Store::open(&dir, &key).unwrap();
        assert_eq!(store.recover("account").unwrap(), 1);
        assert!(store.claim_fenced("account", "message").unwrap().is_none());
    }
    std::fs::remove_dir_all(dir).unwrap();
}
