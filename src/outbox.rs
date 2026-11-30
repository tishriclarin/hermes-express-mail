//! Transaction boundary for a future encrypted outbox store.
use crate::{DeliveryEvent, DeliveryState, MailProvider, SubmissionOutcome};

/// Implementations must atomically compare and persist state, and commit durably
/// before returning true. Keys must be scoped to the authenticated account.
/// A false result means no transition was made.
pub trait OutboxStore {
    type Error;
    fn compare_exchange(
        &mut self,
        key: &str,
        expected: DeliveryState,
        next: DeliveryState,
    ) -> Result<bool, Self::Error>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum DispatchError<E> {
    Store(E),
    Conflict,
}

/// Never call the provider unless the submission claim has been committed.
/// If recording the outcome fails, leave recovery to the exclusive startup
/// recovery process; do not automatically retry.
pub fn dispatch<S: OutboxStore, P: MailProvider>(
    store: &mut S,
    provider: &mut P,
    key: &str,
    message: &P::Message,
) -> Result<DeliveryState, DispatchError<S::Error>> {
    if !store
        .compare_exchange(key, DeliveryState::Queued, DeliveryState::Submitting)
        .map_err(DispatchError::Store)?
    {
        return Err(DispatchError::Conflict);
    }
    let event = match provider.submit(message) {
        SubmissionOutcome::Accepted => DeliveryEvent::ProviderAccepted,
        SubmissionOutcome::DefinitelyNotSubmitted => DeliveryEvent::DefinitelyNotSubmitted,
        SubmissionOutcome::Ambiguous => DeliveryEvent::AmbiguousOutcome,
        SubmissionOutcome::Rejected => DeliveryEvent::PermanentRejection,
    };
    let next = DeliveryState::Submitting
        .apply(event)
        .map_err(|_| DispatchError::Conflict)?;
    if !store
        .compare_exchange(key, DeliveryState::Submitting, next)
        .map_err(DispatchError::Store)?
    {
        return Err(DispatchError::Conflict);
    }
    Ok(next)
}

/// Recover only while all dispatch workers are stopped and exclusively fenced.
/// Implementations must durably persist the transition before returning true.
pub fn recover_interrupted<S: OutboxStore>(store: &mut S, key: &str) -> Result<bool, S::Error> {
    store.compare_exchange(key, DeliveryState::Submitting, DeliveryState::Uncertain)
}

/// Process-local coordinator: dispatch and recovery share one exclusive mutex.
/// A poisoned mutex fails closed. Cross-process fencing and durable storage
/// remain requirements of the production backend.
pub struct OutboxCoordinator<S> {
    store: std::sync::Mutex<S>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CoordinatorError<E> {
    Poisoned,
    Dispatch(DispatchError<E>),
    Store(E),
}

impl<S: OutboxStore> OutboxCoordinator<S> {
    pub fn new(store: S) -> Self {
        Self {
            store: std::sync::Mutex::new(store),
        }
    }

    pub fn dispatch<P: MailProvider>(
        &self,
        provider: &mut P,
        key: &str,
        message: &P::Message,
    ) -> Result<DeliveryState, CoordinatorError<S::Error>> {
        let mut store = self.store.lock().map_err(|_| CoordinatorError::Poisoned)?;
        dispatch(&mut *store, provider, key, message).map_err(CoordinatorError::Dispatch)
    }

    pub fn recover(&self, key: &str) -> Result<bool, CoordinatorError<S::Error>> {
        let mut store = self.store.lock().map_err(|_| CoordinatorError::Poisoned)?;
        recover_interrupted(&mut *store, key).map_err(CoordinatorError::Store)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Store {
        state: DeliveryState,
        fail_at: usize,
        calls: usize,
    }
    impl OutboxStore for Store {
        type Error = ();
        fn compare_exchange(
            &mut self,
            _: &str,
            expected: DeliveryState,
            next: DeliveryState,
        ) -> Result<bool, ()> {
            self.calls += 1;
            if self.calls == self.fail_at {
                return Err(());
            }
            if self.state != expected {
                return Ok(false);
            }
            self.state = next;
            Ok(true)
        }
    }
    #[derive(Default)]
    struct Provider(usize);
    impl MailProvider for Provider {
        type Message = ();
        fn submit(&mut self, _: &()) -> SubmissionOutcome {
            self.0 += 1;
            SubmissionOutcome::Accepted
        }
    }
    #[test]
    fn coordinator_fails_closed_after_provider_panic() {
        struct PanickingProvider;
        impl MailProvider for PanickingProvider {
            type Message = ();
            fn submit(&mut self, _: &()) -> SubmissionOutcome {
                panic!("simulated provider failure");
            }
        }
        let coordinator = OutboxCoordinator::new(Store {
            state: DeliveryState::Queued,
            fail_at: 0,
            calls: 0,
        });
        let result = std::panic::catch_unwind(|| {
            let _ = coordinator.dispatch(&mut PanickingProvider, "sample", &());
        });
        assert!(result.is_err());
        let mut provider = Provider::default();
        assert_eq!(
            coordinator.dispatch(&mut provider, "sample", &()),
            Err(CoordinatorError::Poisoned)
        );
        assert_eq!(coordinator.recover("sample"), Err(CoordinatorError::Poisoned));
        assert_eq!(provider.0, 0);
    }

    #[test]
    fn recovery_is_idempotent_and_blocks_dispatch() {
        let mut store = Store {
            state: DeliveryState::Submitting,
            fail_at: 0,
            calls: 0,
        };
        assert_eq!(recover_interrupted(&mut store, "sample"), Ok(true));
        assert_eq!(recover_interrupted(&mut store, "sample"), Ok(false));
        let mut provider = Provider::default();
        assert_eq!(
            dispatch(&mut store, &mut provider, "sample", &()),
            Err(DispatchError::Conflict)
        );
        assert_eq!(provider.0, 0);
    }

    #[test]
    fn recovery_failure_does_not_allow_dispatch() {
        let mut store = Store {
            state: DeliveryState::Submitting,
            fail_at: 1,
            calls: 0,
        };
        assert_eq!(recover_interrupted(&mut store, "sample"), Err(()));
        assert_eq!(store.state, DeliveryState::Submitting);
        let mut provider = Provider::default();
        assert!(dispatch(&mut store, &mut provider, "sample", &()).is_err());
        assert_eq!(provider.0, 0);
    }

    #[test]
    fn failed_claim_never_sends() {
        let mut store = Store {
            state: DeliveryState::Queued,
            fail_at: 1,
            calls: 0,
        };
        let mut provider = Provider::default();
        assert_eq!(
            dispatch(&mut store, &mut provider, "sample", &()),
            Err(DispatchError::Store(()))
        );
        assert_eq!(provider.0, 0);
    }
    #[test]
    fn failed_outcome_write_prevents_blind_retry() {
        let mut store = Store {
            state: DeliveryState::Queued,
            fail_at: 2,
            calls: 0,
        };
        let mut provider = Provider::default();
        assert!(dispatch(&mut store, &mut provider, "sample", &()).is_err());
        assert_eq!(store.state.recover(), DeliveryState::Uncertain);
        assert_eq!(
            dispatch(&mut store, &mut provider, "sample", &()),
            Err(DispatchError::Conflict)
        );
        assert_eq!(provider.0, 1);
    }
}

/// Account-bound submission contract for the next durable storage backend.
/// The store must atomically claim and return the immutable queued payload.
/// No caller-supplied message may replace that payload at dispatch time.
pub trait BoundOutboxStore {
    type Error;
    type Message;
    fn claim(
        &mut self,
        account: &str,
        key: &str,
    ) -> Result<Option<Self::Message>, Self::Error>;
    fn finish(
        &mut self,
        account: &str,
        key: &str,
        next: DeliveryState,
    ) -> Result<bool, Self::Error>;
}

/// The provider must be bound to the authenticated account for its lifetime.
pub trait AccountProvider: MailProvider {
    fn account(&self) -> &str;
}

/// Reject mismatched accounts before claiming or submitting any payload.
/// Storage implementations still need durable exclusive worker fencing.
pub fn dispatch_bound<S, P>(
    store: &mut S,
    provider: &mut P,
    account: &str,
    key: &str,
) -> Result<DeliveryState, DispatchError<S::Error>>
where
    S: BoundOutboxStore,
    P: AccountProvider<Message = S::Message>,
{
    if account.is_empty() || key.is_empty() || provider.account() != account {
        return Err(DispatchError::Conflict);
    }
    let message = store
        .claim(account, key)
        .map_err(DispatchError::Store)?
        .ok_or(DispatchError::Conflict)?;
    let next = match provider.submit(&message) {
        SubmissionOutcome::Accepted => DeliveryState::Accepted,
        SubmissionOutcome::DefinitelyNotSubmitted => DeliveryState::Queued,
        SubmissionOutcome::Ambiguous => DeliveryState::Uncertain,
        SubmissionOutcome::Rejected => DeliveryState::Rejected,
    };
    if !store
        .finish(account, key, next)
        .map_err(DispatchError::Store)?
    {
        return Err(DispatchError::Conflict);
    }
    Ok(next)
}

#[cfg(test)]
mod bound_tests {
    use super::*;

    #[derive(Default)]
    struct Store {
        claims: usize,
        finished: bool,
    }

    impl BoundOutboxStore for Store {
        type Error = ();
        type Message = u8;

        fn claim(&mut self, account: &str, key: &str) -> Result<Option<u8>, ()> {
            self.claims += 1;
            Ok((account == "a" && key == "m").then_some(42))
        }

        fn finish(&mut self, account: &str, key: &str, next: DeliveryState) -> Result<bool, ()> {
            self.finished = account == "a" && key == "m" && next == DeliveryState::Accepted;
            Ok(self.finished)
        }
    }

    struct Provider(Option<u8>);

    impl MailProvider for Provider {
        type Message = u8;

        fn submit(&mut self, message: &u8) -> SubmissionOutcome {
            self.0 = Some(*message);
            SubmissionOutcome::Accepted
        }
    }

    impl AccountProvider for Provider {
        fn account(&self) -> &str {
            "a"
        }
    }

    #[test]
    fn mismatched_account_never_claims_or_sends() {
        let mut store = Store::default();
        let mut provider = Provider(None);
        assert_eq!(
            dispatch_bound(&mut store, &mut provider, "b", "m"),
            Err(DispatchError::Conflict)
        );
        assert_eq!(store.claims, 0);
        assert_eq!(provider.0, None);
    }

    #[test]
    fn submission_uses_claimed_payload() {
        let mut store = Store::default();
        let mut provider = Provider(None);
        assert_eq!(
            dispatch_bound(&mut store, &mut provider, "a", "m"),
            Ok(DeliveryState::Accepted)
        );
        assert_eq!(provider.0, Some(42));
        assert!(store.finished);
    }
}

/// A claim generation must never be reused for the same account/message pair,
/// including after recovery. This contract prevents stale completion writes,
/// but does not itself fence a worker from making a remote submission.
pub trait FencedOutboxStore {
    type Error;
    type Message;
    fn claim_fenced(
        &mut self,
        account: &str,
        key: &str,
    ) -> Result<Option<(u64, Self::Message)>, Self::Error>;
    /// Atomically require Submitting and the exact claim generation.
    fn finish_fenced(
        &mut self,
        account: &str,
        key: &str,
        generation: u64,
        next: DeliveryState,
    ) -> Result<bool, Self::Error>;
}

/// The backend must durably claim before returning and must prevent recovery
/// while a worker can still submit. Never treat a timeout as proof of absence.
pub fn dispatch_fenced<S, P>(
    store: &mut S,
    provider: &mut P,
    account: &str,
    key: &str,
) -> Result<DeliveryState, DispatchError<S::Error>>
where
    S: FencedOutboxStore,
    P: AccountProvider<Message = S::Message>,
{
    if account.is_empty() || key.is_empty() || provider.account() != account {
        return Err(DispatchError::Conflict);
    }
    let (generation, message) = store
        .claim_fenced(account, key)
        .map_err(DispatchError::Store)?
        .ok_or(DispatchError::Conflict)?;
    let next = match provider.submit(&message) {
        SubmissionOutcome::Accepted => DeliveryState::Accepted,
        SubmissionOutcome::DefinitelyNotSubmitted => DeliveryState::Queued,
        SubmissionOutcome::Ambiguous => DeliveryState::Uncertain,
        SubmissionOutcome::Rejected => DeliveryState::Rejected,
    };
    if !store
        .finish_fenced(account, key, generation, next)
        .map_err(DispatchError::Store)?
    {
        return Err(DispatchError::Conflict);
    }
    Ok(next)
}

#[cfg(test)]
mod fenced_tests {
    use super::*;

    struct Store {
        generation: u64,
        state: DeliveryState,
    }

    impl FencedOutboxStore for Store {
        type Error = ();
        type Message = ();
        fn claim_fenced(
            &mut self,
            account: &str,
            key: &str,
        ) -> Result<Option<(u64, ())>, ()> {
            if account != "a" || key != "m" || self.state != DeliveryState::Queued {
                return Ok(None);
            }
            self.generation = self.generation.checked_add(1).ok_or(())?;
            self.state = DeliveryState::Submitting;
            Ok(Some((self.generation, ())))
        }
        fn finish_fenced(
            &mut self,
            account: &str,
            key: &str,
            generation: u64,
            next: DeliveryState,
        ) -> Result<bool, ()> {
            if account != "a"
                || key != "m"
                || self.generation != generation
                || self.state != DeliveryState::Submitting
                || next == DeliveryState::Submitting
            {
                return Ok(false);
            }
            self.state = next;
            Ok(true)
        }
    }

    #[test]
    fn stale_completion_cannot_overwrite_new_claim() {
        let mut store = Store {
            generation: 0,
            state: DeliveryState::Queued,
        };
        let (old, ()) = store.claim_fenced("a", "m").unwrap().unwrap();
        // Simulate exclusive recovery followed by authoritative reconciliation.
        store.state = DeliveryState::Uncertain;
        store.state = DeliveryState::Queued;
        let (new, ()) = store.claim_fenced("a", "m").unwrap().unwrap();
        assert_ne!(old, new);
        assert_eq!(
            store.finish_fenced("a", "m", old, DeliveryState::Accepted),
            Ok(false)
        );
        assert_eq!(store.state, DeliveryState::Submitting);
        assert_eq!(
            store.finish_fenced("a", "m", new, DeliveryState::Accepted),
            Ok(true)
        );
    }

    #[test]
    fn generation_exhaustion_fails_closed() {
        let mut store = Store {
            generation: u64::MAX,
            state: DeliveryState::Queued,
        };
        assert_eq!(store.claim_fenced("a", "m"), Err(()));
        assert_eq!(store.state, DeliveryState::Queued);
    }
}
