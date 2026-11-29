//! Deterministic, offline provider for delivery failure tests.
use crate::{MailProvider, SubmissionOutcome};
use std::collections::VecDeque;

/// No network, credentials or message contents are retained.
#[derive(Default)]
pub struct MockProvider {
    outcomes: VecDeque<SubmissionOutcome>,
    calls: usize,
}

impl MockProvider {
    pub fn scripted(outcomes: impl IntoIterator<Item = SubmissionOutcome>) -> Self {
        Self {
            outcomes: outcomes.into_iter().collect(),
            calls: 0,
        }
    }

    pub fn calls(&self) -> usize {
        self.calls
    }
}

impl MailProvider for MockProvider {
    type Message = Vec<u8>;

    fn submit(&mut self, _: &Self::Message) -> SubmissionOutcome {
        self.calls = self.calls.saturating_add(1);
        self.outcomes
            .pop_front()
            .unwrap_or(SubmissionOutcome::DefinitelyNotSubmitted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outbox::{dispatch, DispatchError, OutboxStore};
    use crate::DeliveryState;

    struct Store(DeliveryState);

    impl OutboxStore for Store {
        type Error = ();

        fn compare_exchange(
            &mut self,
            _: &str,
            expected: DeliveryState,
            next: DeliveryState,
        ) -> Result<bool, Self::Error> {
            if self.0 != expected {
                return Ok(false);
            }
            self.0 = next;
            Ok(true)
        }
    }

    #[test]
    fn scripted_ambiguity_blocks_second_submission() {
        let mut provider = MockProvider::scripted([
            SubmissionOutcome::Ambiguous,
            SubmissionOutcome::Accepted,
        ]);
        let mut store = Store(DeliveryState::Queued);
        let message = vec![1, 2, 3];
        assert_eq!(
            dispatch(&mut store, &mut provider, "demo", &message),
            Ok(DeliveryState::Uncertain)
        );
        assert_eq!(
            dispatch(&mut store, &mut provider, "demo", &message),
            Err(DispatchError::Conflict)
        );
        assert_eq!(provider.calls(), 1);
    }

    #[test]
    fn definite_failure_allows_retry() {
        let mut provider = MockProvider::scripted([
            SubmissionOutcome::DefinitelyNotSubmitted,
            SubmissionOutcome::Accepted,
        ]);
        let mut store = Store(DeliveryState::Queued);
        let message = vec![];
        assert_eq!(
            dispatch(&mut store, &mut provider, "demo", &message),
            Ok(DeliveryState::Queued)
        );
        assert_eq!(
            dispatch(&mut store, &mut provider, "demo", &message),
            Ok(DeliveryState::Accepted)
        );
        assert_eq!(provider.calls(), 2);
    }

    #[test]
    fn exhausted_script_never_claims_acceptance() {
        let mut provider = MockProvider::default();
        assert_eq!(
            provider.submit(&vec![]),
            SubmissionOutcome::DefinitelyNotSubmitted
        );
    }
}
