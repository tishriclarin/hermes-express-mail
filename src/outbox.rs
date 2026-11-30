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
