#![forbid(unsafe_code)]
//! Provider-independent core. No live provider or durable storage is implemented yet.

pub mod attachment;
pub mod audit;
pub mod auth;
pub mod lock;
#[cfg(any(test, feature = "mock-provider"))]
pub mod mock;
pub mod outbox;
pub mod sync;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryState {
    Queued,
    Submitting,
    Accepted,
    Uncertain,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryEvent {
    Begin,
    ProviderAccepted,
    DefinitelyNotSubmitted,
    AmbiguousOutcome,
    PermanentRejection,
    ReconciledAccepted,
    ReconciledAbsent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTransition;

impl DeliveryState {
    pub fn apply(self, event: DeliveryEvent) -> Result<Self, InvalidTransition> {
        use DeliveryEvent::*;
        use DeliveryState::*;
        match (self, event) {
            (Queued, Begin) => Ok(Submitting),
            (Submitting, ProviderAccepted) => Ok(Accepted),
            (Submitting, DefinitelyNotSubmitted) => Ok(Queued),
            (Submitting, AmbiguousOutcome) => Ok(Uncertain),
            (Submitting, PermanentRejection) => Ok(Rejected),
            (Uncertain, ReconciledAccepted) => Ok(Accepted),
            (Uncertain, ReconciledAbsent) => Ok(Queued),
            _ => Err(InvalidTransition),
        }
    }

    /// Recover an interrupted submission without blindly resending.
    pub fn recover(self) -> Self {
        if self == Self::Submitting {
            Self::Uncertain
        } else {
            self
        }
    }
}

/// A provider must distinguish a confirmed rejection from an unknown outcome.
/// Accepted means provider acceptance, not delivery to the recipient.
pub trait MailProvider {
    type Message;
    fn submit(&mut self, message: &Self::Message) -> SubmissionOutcome;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubmissionOutcome {
    Accepted,
    DefinitelyNotSubmitted,
    Ambiguous,
    Rejected,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambiguous_submission_cannot_be_retried_blindly() {
        let state = DeliveryState::Queued
            .apply(DeliveryEvent::Begin)
            .unwrap()
            .apply(DeliveryEvent::AmbiguousOutcome)
            .unwrap();
        assert_eq!(state, DeliveryState::Uncertain);
        assert!(state.apply(DeliveryEvent::Begin).is_err());
    }

    #[test]
    fn interrupted_submission_requires_reconciliation() {
        assert_eq!(DeliveryState::Submitting.recover(), DeliveryState::Uncertain);
        assert_eq!(DeliveryState::Queued.recover(), DeliveryState::Queued);
    }

    #[test]
    fn accepted_submission_is_terminal() {
        let state = DeliveryState::Submitting
            .apply(DeliveryEvent::ProviderAccepted)
            .unwrap();
        assert_eq!(state, DeliveryState::Accepted);
        assert!(state.apply(DeliveryEvent::Begin).is_err());
    }

    #[test]
    fn confirmed_absence_allows_retry() {
        assert_eq!(
            DeliveryState::Uncertain.apply(DeliveryEvent::ReconciledAbsent),
            Ok(DeliveryState::Queued)
        );
    }

    #[test]
    fn definite_non_submission_allows_retry() {
        assert_eq!(
            DeliveryState::Submitting.apply(DeliveryEvent::DefinitelyNotSubmitted),
            Ok(DeliveryState::Queued)
        );
    }
}
