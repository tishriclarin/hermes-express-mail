//! Deterministic test-only provider; never connects to a mailbox.
use hermes_mail_core::{DeliveryEvent, DeliveryState, MailProvider, SubmissionOutcome};
use std::collections::{HashSet, VecDeque};

struct MockProvider {
    outcomes: VecDeque<(SubmissionOutcome, bool)>,
    accepted: HashSet<u64>,
    calls: usize,
}

impl MailProvider for MockProvider {
    type Message = u64;

    fn submit(&mut self, message: &u64) -> SubmissionOutcome {
        self.calls += 1;
        let (outcome, committed) = self.outcomes.pop_front().expect("script exhausted");
        if committed {
            assert!(self.accepted.insert(*message), "duplicate submission");
        }
        outcome
    }
}

#[test]
fn lost_response_after_acceptance_is_reconciled_without_resend() {
    let mut provider = MockProvider {
        outcomes: VecDeque::from([(SubmissionOutcome::Ambiguous, true)]),
        accepted: HashSet::new(),
        calls: 0,
    };
    let id = 42;
    let state = DeliveryState::Queued.apply(DeliveryEvent::Begin).unwrap();
    assert_eq!(provider.submit(&id), SubmissionOutcome::Ambiguous);
    let state = state.recover();
    assert!(state.apply(DeliveryEvent::Begin).is_err());
    assert!(provider.accepted.contains(&id));
    let state = state.apply(DeliveryEvent::ReconciledAccepted).unwrap();
    assert_eq!(state, DeliveryState::Accepted);
    assert_eq!(provider.calls, 1);
}

#[test]
fn definite_non_submission_can_be_retried() {
    let mut provider = MockProvider {
        outcomes: VecDeque::from([
            (SubmissionOutcome::DefinitelyNotSubmitted, false),
            (SubmissionOutcome::Accepted, true),
        ]),
        accepted: HashSet::new(),
        calls: 0,
    };
    let id = 43;
    let state = DeliveryState::Queued.apply(DeliveryEvent::Begin).unwrap();
    assert_eq!(
        provider.submit(&id),
        SubmissionOutcome::DefinitelyNotSubmitted
    );
    let state = state.apply(DeliveryEvent::DefinitelyNotSubmitted).unwrap();
    let state = state.apply(DeliveryEvent::Begin).unwrap();
    assert_eq!(provider.submit(&id), SubmissionOutcome::Accepted);
    assert_eq!(
        state.apply(DeliveryEvent::ProviderAccepted),
        Ok(DeliveryState::Accepted)
    );
    assert_eq!(provider.calls, 2);
    assert_eq!(provider.accepted.len(), 1);
}
