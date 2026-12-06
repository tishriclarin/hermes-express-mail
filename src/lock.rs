//! Policy only: trusted platform adapters must verify authentication and permits.
//! No cryptographic verification or OS authentication is implemented here.

#[derive(Debug, Default)]
pub struct LockPolicy {
    local_verified: bool,
    remote_until: Option<u64>,
    last_now: Option<u64>,
}

impl LockPolicy {
    pub fn lock(&mut self) {
        self.local_verified = false;
        self.remote_until = None;
    }

    // Keep the high-water mark even when locked, so clock rollback cannot
    // resurrect an expired permit.
    fn observe_time(&mut self, now: u64) -> bool {
        if self.last_now.is_some_and(|previous| now < previous) {
            self.lock();
            return false;
        }
        self.last_now = Some(now);
        true
    }

    /// Called only after independent platform authentication succeeds.
    pub fn local_verified(&mut self) {
        self.local_verified = true;
    }

    /// Called only after validating a remote permit for this device/session.
    pub fn remote_permit(&mut self, now: u64, until: u64) -> bool {
        if !self.observe_time(now) {
            return false;
        }
        if self.remote_until.is_some_and(|previous| now >= previous) {
            self.lock();
        }
        if until <= now || until - now > 3600 {
            self.lock();
            return false;
        }
        // A renewal may extend a live permit, but must not silently shorten it
        // while preserving local authentication. Treat that as a lock boundary.
        if self.remote_until.is_some_and(|previous| until < previous) {
            self.lock();
        }
        self.remote_until = Some(until);
        true
    }

    pub fn remote_deny(&mut self) {
        self.lock();
    }

    /// Caller supplies a trusted monotonic clock in seconds.
    pub fn access_allowed(&mut self, now: u64) -> bool {
        if !self.observe_time(now) {
            return false;
        }
        if self.remote_until.is_some_and(|until| now >= until) {
            self.lock();
        }
        self.local_verified && self.remote_until.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_denies_and_remote_cannot_bypass_local() {
        let mut policy = LockPolicy::default();
        assert!(!policy.access_allowed(10));
        assert!(policy.remote_permit(10, 20));
        assert!(!policy.access_allowed(10));
        policy.local_verified();
        assert!(policy.access_allowed(10));
        assert!(!policy.access_allowed(20));
        assert!(policy.remote_permit(20, 30));
        assert!(!policy.access_allowed(20));
    }

    #[test]
    fn local_alone_and_invalid_permits_deny() {
        let mut policy = LockPolicy::default();
        policy.local_verified();
        assert!(!policy.access_allowed(10));
        assert!(!policy.remote_permit(10, 10));
        assert!(!policy.remote_permit(10, 3611));
        assert!(!policy.access_allowed(10));
    }

    #[test]
    fn expired_permit_cannot_be_renewed_without_local_authentication() {
        let mut policy = LockPolicy::default();
        policy.local_verified();
        assert!(policy.remote_permit(10, 20));
        assert!(policy.remote_permit(20, 30));
        assert!(!policy.access_allowed(20));
    }

    #[test]
    fn invalid_permit_clears_local_authentication() {
        let mut policy = LockPolicy::default();
        policy.local_verified();
        assert!(policy.remote_permit(10, 20));
        assert!(!policy.remote_permit(11, 11));
        assert!(policy.remote_permit(12, 30));
        assert!(!policy.access_allowed(12));
    }

    #[test]
    fn clock_rollback_clears_factors_and_rejects_permits() {
        let mut policy = LockPolicy::default();
        policy.local_verified();
        assert!(policy.remote_permit(10, 30));
        assert!(policy.access_allowed(20));
        assert!(!policy.access_allowed(19));
        assert!(!policy.remote_permit(19, 30));
        assert!(policy.remote_permit(20, 30));
        assert!(!policy.access_allowed(20));
        policy.local_verified();
        assert!(policy.access_allowed(20));
    }

    #[test]
    fn shortened_permit_requires_fresh_local_authentication() {
        let mut policy = LockPolicy::default();
        policy.local_verified();
        assert!(policy.remote_permit(10, 30));
        assert!(policy.access_allowed(11));
        assert!(policy.remote_permit(12, 20));
        assert!(!policy.access_allowed(12));
        policy.local_verified();
        assert!(policy.access_allowed(12));
        assert!(!policy.access_allowed(20));
    }

    #[test]
    fn denial_clears_both_factors() {
        let mut policy = LockPolicy::default();
        policy.local_verified();
        assert!(policy.remote_permit(10, 20));
        policy.remote_deny();
        assert!(policy.remote_permit(11, 20));
        assert!(!policy.access_allowed(11));
    }
}
