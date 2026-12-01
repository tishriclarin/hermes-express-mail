use hermes_encrypted_outbox::Store;
use hermes_mail_core::{DeliveryState, MailProvider, SubmissionOutcome, outbox::{AccountProvider, dispatch_fenced}};
struct Mock { account: &'static str, calls: usize, outcome: SubmissionOutcome }
impl MailProvider for Mock {
    type Message = Vec<u8>;
    fn submit(&mut self, message: &Vec<u8>) -> SubmissionOutcome {
        assert_eq!(message.as_slice(), b"immutable payload");
        self.calls += 1;
        self.outcome
    }
}
impl AccountProvider for Mock {
    fn account(&self) -> &str { self.account }
}
#[test]
fn durable_dispatch_is_account_bound_and_ambiguous_is_not_retried() {
    let dir = std::env::temp_dir().join(format!("hermes-dispatch-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let key = [42u8; 32];
    let mut mock = Mock { account: "other", calls: 0, outcome: SubmissionOutcome::Ambiguous };
    {
        let mut store = Store::open(&dir, &key).unwrap();
        store.enqueue("account", "message", b"immutable payload").unwrap();
        assert!(dispatch_fenced(&mut store, &mut mock, "account", "message").is_err());
        assert_eq!(mock.calls, 0);
        mock.account = "account";
        assert_eq!(dispatch_fenced(&mut store, &mut mock, "account", "message").unwrap(), DeliveryState::Uncertain);
        assert_eq!(mock.calls, 1);
    }
    {
        let mut store = Store::open(&dir, &key).unwrap();
        assert_eq!(store.recover("account").unwrap(), 0);
        assert!(dispatch_fenced(&mut store, &mut mock, "account", "message").is_err());
        assert_eq!(mock.calls, 1);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
