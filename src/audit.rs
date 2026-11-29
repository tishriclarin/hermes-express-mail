//! Audit vocabulary deliberately accepts no user or provider supplied strings.
//! Persistence, timestamps, retention and access control are separate concerns.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditEvent {
    LocalLock,
    LocalAuthenticationFailed,
    RemoteAuthorizationDenied,
    RemoteAuthorizationExpired,
    ProviderAuthenticationFailed,
    SubmissionClaimFailed,
    SubmissionOutcomeUncertain,
    SubmissionAccepted,
    SyncConflict,
    StorageFailure,
}

impl AuditEvent {
    /// Stable, non-sensitive event code. Never append raw errors or payloads.
    pub const fn code(self) -> &'static str {
        match self {
            Self::LocalLock => "local_lock",
            Self::LocalAuthenticationFailed => "local_auth_failed",
            Self::RemoteAuthorizationDenied => "remote_auth_denied",
            Self::RemoteAuthorizationExpired => "remote_auth_expired",
            Self::ProviderAuthenticationFailed => "provider_auth_failed",
            Self::SubmissionClaimFailed => "submission_claim_failed",
            Self::SubmissionOutcomeUncertain => "submission_uncertain",
            Self::SubmissionAccepted => "submission_accepted",
            Self::SyncConflict => "sync_conflict",
            Self::StorageFailure => "storage_failure",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AuditEvent;
    use std::collections::HashSet;

    #[test]
    fn codes_are_unique_and_ascii_allowlisted() {
        let events = [
            AuditEvent::LocalLock,
            AuditEvent::LocalAuthenticationFailed,
            AuditEvent::RemoteAuthorizationDenied,
            AuditEvent::RemoteAuthorizationExpired,
            AuditEvent::ProviderAuthenticationFailed,
            AuditEvent::SubmissionClaimFailed,
            AuditEvent::SubmissionOutcomeUncertain,
            AuditEvent::SubmissionAccepted,
            AuditEvent::SyncConflict,
            AuditEvent::StorageFailure,
        ];
        let mut seen = HashSet::new();
        for event in events {
            let code = event.code();
            assert!(!code.is_empty());
            assert!(code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'));
            assert!(seen.insert(code));
        }
    }
}
