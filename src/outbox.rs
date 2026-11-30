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
