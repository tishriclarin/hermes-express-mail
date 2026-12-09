//! Provider-neutral incremental synchronization transaction boundary.
#[derive(Clone, PartialEq, Eq)]
pub struct ChangePage<M> {
    pub changes: Vec<M>,
    pub next_cursor: String,
    pub has_more: bool,
}

/// A store must atomically apply changes and replace the checkpoint only if
/// the expected checkpoint still matches, within the specified account.
/// Implementations must commit durably before returning true.
pub trait SyncStore<M> {
    type Error;
    fn apply_page(
        &mut self,
        account: &str,
        expected: Option<&str>,
        page: &ChangePage<M>,
    ) -> Result<bool, Self::Error>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum SyncError<E> {
    InvalidAccount,
    InvalidCursor,
    PageTooLarge,
    Conflict,
    Store(E),
}

/// Never advance the caller's checkpoint on a failed or conflicting write.
/// Cursors are opaque provider data; do not log them.
pub fn commit_page<M, S: SyncStore<M>>(
    store: &mut S,
    account: &str,
    expected: Option<&str>,
    page: &ChangePage<M>,
) -> Result<(), SyncError<S::Error>> {
    validate_page(account, expected, page)?;
    if !store
        .apply_page(account, expected, page)
        .map_err(SyncError::Store)?
    {
        return Err(SyncError::Conflict);
    }
    Ok(())
}

fn validate_page<M, E>(
    account: &str,
    expected: Option<&str>,
    page: &ChangePage<M>,
) -> Result<(), SyncError<E>> {
    if account.trim().is_empty() {
        return Err(SyncError::InvalidAccount);
    }
    // Bound untrusted pagination metadata before invoking durable storage.
    if page.changes.len() > 10_000 {
        return Err(SyncError::PageTooLarge);
    }
    if page.next_cursor.is_empty()
        || page.next_cursor.len() > 16_384
        || expected.is_some_and(|cursor| cursor.is_empty() || cursor.len() > 16_384)
        || (page.has_more && expected == Some(page.next_cursor.as_str()))
    {
        return Err(SyncError::InvalidCursor);
    }
    Ok(())
}

/// Bound a single synchronization pass; durable checkpoints permit resumption.
pub const MAX_PASS_PAGES: usize = 128;
/// Bound retained cursor history to 32 passes (4,096 committed pages).
pub const MAX_EPISODE_PASSES: usize = 32;

#[derive(Debug, PartialEq, Eq)]
pub enum ResumeError {
    NotResumable,
    CheckpointMismatch,
    EpisodeLimit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassProgress {
    More,
    Complete,
    BudgetExhausted,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PassError<E> {
    Closed,
    CursorCycle,
    NonprogressingTerminal,
    Commit(SyncError<E>),
}

/// Account-bound, bounded pagination coordinator. No provider I/O occurs here.
/// Start with a checkpoint read from the durable account store. Resume only
/// after budget exhaustion, retaining cursor history across passes. After any
/// commit error, discard this pass and reload the durable checkpoint before
/// retrying. History is process-local, not a durable replay guard.
/// No Debug implementation: account identifiers and cursors are sensitive.
pub struct SyncPass {
    account: String,
    cursor: Option<String>,
    seen: std::collections::HashSet<[u8; 32]>,
    remaining: usize,
    remaining_passes: usize,
    resumable: bool,
    closed: bool,
}

fn cursor_digest(cursor: &str) -> [u8; 32] {
    use sha2::Digest;
    sha2::Sha256::digest(cursor.as_bytes()).into()
}

impl SyncPass {
    pub fn new(
        account: &str,
        expected: Option<&str>,
    ) -> Result<Self, SyncError<std::convert::Infallible>> {
        if account.trim().is_empty() || account.len() > 1024 {
            return Err(SyncError::InvalidAccount);
        }
        if expected.is_some_and(|cursor| cursor.is_empty() || cursor.len() > 16_384) {
            return Err(SyncError::InvalidCursor);
        }
        let mut seen = std::collections::HashSet::new();
        if let Some(cursor) = expected {
            seen.insert(cursor_digest(cursor));
        }
        Ok(Self {
            account: account.into(),
            cursor: expected.map(str::to_owned),
            seen,
            remaining: MAX_PASS_PAGES,
            remaining_passes: MAX_EPISODE_PASSES - 1,
            resumable: false,
            closed: false,
        })
    }

    /// Opaque checkpoint for the next provider request; never log it.
    /// After an error this is only the last confirmed checkpoint, not proof
    /// that an ambiguous storage operation failed to commit.
    pub fn cursor(&self) -> Option<&str> {
        self.cursor.as_deref()
    }

    /// Resume after a page budget is exhausted. The caller must reload the
    /// account's durable checkpoint; the next commit also checks it atomically.
    /// A mismatch or episode limit permanently closes this coordinator.
    pub fn resume(
        &mut self,
        account: &str,
        durable_cursor: Option<&str>,
    ) -> Result<(), ResumeError> {
        if !self.resumable {
            return Err(ResumeError::NotResumable);
        }
        self.resumable = false;
        if account != self.account || durable_cursor != self.cursor() {
            return Err(ResumeError::CheckpointMismatch);
        }
        if self.remaining_passes == 0 {
            return Err(ResumeError::EpisodeLimit);
        }
        self.remaining_passes -= 1;
        self.remaining = MAX_PASS_PAGES;
        self.closed = false;
        Ok(())
    }

    /// Commit against the account and checkpoint bound at construction.
    /// Stop on cycles, conflicts, errors, final page, or budget exhaustion.
    /// A terminal unchanged cursor is accepted only for an empty page.
    pub fn commit_next<M, S: SyncStore<M>>(
        &mut self,
        store: &mut S,
        page: &ChangePage<M>,
    ) -> Result<PassProgress, PassError<S::Error>> {
        if self.closed {
            return Err(PassError::Closed);
        }
        // Fail closed on errors and unwinding through the storage adapter.
        self.closed = true;
        validate_page(&self.account, self.cursor(), page).map_err(PassError::Commit)?;
        let unchanged = self.cursor() == Some(page.next_cursor.as_str());
        let digest = cursor_digest(&page.next_cursor);
        if unchanged && !page.changes.is_empty() {
            return Err(PassError::NonprogressingTerminal);
        }
        if !unchanged && self.seen.contains(&digest) {
            return Err(PassError::CursorCycle);
        }
        commit_page(store, &self.account, self.cursor(), page).map_err(PassError::Commit)?;
        self.seen.insert(digest);
        self.cursor = Some(page.next_cursor.clone());
        self.remaining -= 1;
        if !page.has_more {
            return Ok(PassProgress::Complete);
        }
        if self.remaining == 0 {
            self.resumable = true;
            return Ok(PassProgress::BudgetExhausted);
        }
        self.closed = false;
        Ok(PassProgress::More)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Store {
        calls: usize,
        fail: bool,
        conflict: bool,
    }

    impl SyncStore<u8> for Store {
        type Error = ();
        fn apply_page(&mut self, _: &str, _: Option<&str>, _: &ChangePage<u8>) -> Result<bool, ()> {
            self.calls += 1;
            if self.fail {
                Err(())
            } else {
                Ok(!self.conflict)
            }
        }
    }

    fn page() -> ChangePage<u8> {
        ChangePage {
            changes: vec![1],
            next_cursor: "next".into(),
            has_more: true,
        }
    }

    #[test]
    fn rejects_nonprogressing_pagination() {
        let mut store = Store::default();
        assert_eq!(
            commit_page(&mut store, "account", Some("next"), &page()),
            Err(SyncError::InvalidCursor)
        );
        assert_eq!(store.calls, 0);
    }

    #[test]
    fn rejects_oversized_page_and_invalid_checkpoints_before_storage() {
        let mut store = Store::default();
        let mut candidate = page();
        candidate.changes = vec![0; 10_001];
        assert_eq!(
            commit_page(&mut store, "account", None, &candidate),
            Err(SyncError::PageTooLarge)
        );
        candidate.changes.clear();
        candidate.next_cursor = "x".repeat(16_385);
        assert_eq!(
            commit_page(&mut store, "account", None, &candidate),
            Err(SyncError::InvalidCursor)
        );
        candidate.next_cursor = "next".into();
        assert_eq!(
            commit_page(&mut store, "account", Some(""), &candidate),
            Err(SyncError::InvalidCursor)
        );
        assert_eq!(store.calls, 0);
    }

    #[test]
    fn rejects_empty_account() {
        let mut store = Store::default();
        assert_eq!(
            commit_page(&mut store, "", None, &page()),
            Err(SyncError::InvalidAccount)
        );
        assert_eq!(store.calls, 0);
    }

    #[test]
    fn propagates_storage_failure_and_conflict() {
        let mut store = Store {
            fail: true,
            ..Store::default()
        };
        assert_eq!(
            commit_page(&mut store, "account", None, &page()),
            Err(SyncError::Store(()))
        );
        store.fail = false;
        store.conflict = true;
        assert_eq!(
            commit_page(&mut store, "account", None, &page()),
            Err(SyncError::Conflict)
        );
        store.conflict = false;
        assert_eq!(commit_page(&mut store, "account", None, &page()), Ok(()));
    }

    #[test]
    fn pass_rejects_cursor_cycles_before_storage() {
        let mut store = Store::default();
        let mut pass = SyncPass::new("account", Some("first")).unwrap();
        let mut candidate = page();
        assert_eq!(
            pass.commit_next(&mut store, &candidate),
            Ok(PassProgress::More)
        );
        candidate.next_cursor = "first".into();
        assert_eq!(
            pass.commit_next(&mut store, &candidate),
            Err(PassError::CursorCycle)
        );
        assert_eq!(pass.cursor(), Some("next"));
        assert_eq!(store.calls, 1);
        assert_eq!(
            pass.commit_next(&mut store, &candidate),
            Err(PassError::Closed)
        );
    }

    #[test]
    fn pass_closes_after_storage_failure_without_advancing() {
        let mut store = Store {
            fail: true,
            ..Store::default()
        };
        let mut pass = SyncPass::new("account", Some("first")).unwrap();
        assert_eq!(
            pass.commit_next(&mut store, &page()),
            Err(PassError::Commit(SyncError::Store(())))
        );
        assert_eq!(pass.cursor(), Some("first"));
        store.fail = false;
        assert_eq!(
            pass.commit_next(&mut store, &page()),
            Err(PassError::Closed)
        );
        assert_eq!(store.calls, 1);
    }

    #[test]
    fn pass_budget_preserves_checkpoint_and_is_not_completion() {
        let mut store = Store::default();
        let mut pass = SyncPass::new("account", None).unwrap();
        let mut candidate = page();
        for index in 0..MAX_PASS_PAGES {
            candidate.next_cursor = format!("cursor-{index}");
            let expected = if index + 1 == MAX_PASS_PAGES {
                PassProgress::BudgetExhausted
            } else {
                PassProgress::More
            };
            assert_eq!(pass.commit_next(&mut store, &candidate), Ok(expected));
        }
        assert_eq!(pass.cursor(), Some(candidate.next_cursor.as_str()));
        assert_eq!(
            pass.commit_next(&mut store, &candidate),
            Err(PassError::Closed)
        );
        assert_eq!(store.calls, MAX_PASS_PAGES);
    }

    #[test]
    fn pass_terminal_unchanged_cursor_requires_empty_page() {
        let mut store = Store::default();
        let mut candidate = page();
        candidate.has_more = false;
        let mut pass = SyncPass::new("account", Some("next")).unwrap();
        assert_eq!(
            pass.commit_next(&mut store, &candidate),
            Err(PassError::NonprogressingTerminal)
        );
        assert_eq!(store.calls, 0);
        candidate.changes.clear();
        let mut pass = SyncPass::new("account", Some("next")).unwrap();
        assert_eq!(
            pass.commit_next(&mut store, &candidate),
            Ok(PassProgress::Complete)
        );
        assert_eq!(
            pass.commit_next(&mut store, &candidate),
            Err(PassError::Closed)
        );
        assert_eq!(store.calls, 1);
    }

    #[test]
    fn pass_binds_account_and_expected_checkpoint() {
        #[derive(Default)]
        struct BoundStore {
            cursor: Option<String>,
        }
        impl SyncStore<u8> for BoundStore {
            type Error = ();
            fn apply_page(
                &mut self,
                account: &str,
                expected: Option<&str>,
                page: &ChangePage<u8>,
            ) -> Result<bool, ()> {
                assert_eq!(account, "isolated-account");
                if self.cursor.as_deref() != expected {
                    return Ok(false);
                }
                self.cursor = Some(page.next_cursor.clone());
                Ok(true)
            }
        }
        let mut store = BoundStore::default();
        let mut pass = SyncPass::new("isolated-account", None).unwrap();
        let mut candidate = page();
        assert_eq!(
            pass.commit_next(&mut store, &candidate),
            Ok(PassProgress::More)
        );
        candidate.next_cursor = "final".into();
        candidate.has_more = false;
        assert_eq!(
            pass.commit_next(&mut store, &candidate),
            Ok(PassProgress::Complete)
        );
        assert_eq!(store.cursor.as_deref(), Some("final"));
        let mut stale = SyncPass::new("isolated-account", None).unwrap();
        assert_eq!(
            stale.commit_next(&mut store, &candidate),
            Err(PassError::Commit(SyncError::Conflict))
        );
        assert_eq!(stale.cursor(), None);
    }

    #[test]
    fn resumed_pass_detects_cycle_from_previous_pass() {
        let mut store = Store::default();
        let mut pass = SyncPass::new("account", Some("initial")).unwrap();
        let mut candidate = page();
        for index in 0..MAX_PASS_PAGES {
            candidate.next_cursor = format!("cursor-{index}");
            pass.commit_next(&mut store, &candidate).unwrap();
        }
        pass.resume("account", Some(&candidate.next_cursor))
            .unwrap();
        candidate.next_cursor = "initial".into();
        assert_eq!(
            pass.commit_next(&mut store, &candidate),
            Err(PassError::CursorCycle)
        );
        assert_eq!(store.calls, MAX_PASS_PAGES);
        assert_eq!(
            pass.resume("account", Some("initial")),
            Err(ResumeError::NotResumable)
        );
    }

    #[test]
    fn resume_requires_matching_durable_account_and_cursor() {
        for (account, cursor) in [("other", "last"), ("account", "stale")] {
            let mut store = Store::default();
            let mut pass = SyncPass::new("account", None).unwrap();
            assert_eq!(pass.resume("account", None), Err(ResumeError::NotResumable));
            let mut candidate = page();
            for index in 0..MAX_PASS_PAGES {
                candidate.next_cursor = format!("cursor-{index}");
                if index + 1 == MAX_PASS_PAGES {
                    candidate.next_cursor = "last".into();
                }
                pass.commit_next(&mut store, &candidate).unwrap();
            }
            assert_eq!(
                pass.resume(account, Some(cursor)),
                Err(ResumeError::CheckpointMismatch)
            );
            assert_eq!(
                pass.resume("account", Some("last")),
                Err(ResumeError::NotResumable)
            );
            assert_eq!(
                pass.commit_next(&mut store, &candidate),
                Err(PassError::Closed)
            );
            assert_eq!(store.calls, MAX_PASS_PAGES);
        }
    }

    #[test]
    fn resume_caps_total_episode_history() {
        let mut store = Store::default();
        let mut pass = SyncPass::new("account", None).unwrap();
        let mut candidate = page();
        for batch in 0..MAX_EPISODE_PASSES {
            for index in 0..MAX_PASS_PAGES {
                candidate.next_cursor = format!("cursor-{batch}-{index}");
                pass.commit_next(&mut store, &candidate).unwrap();
            }
            let expected = if batch + 1 == MAX_EPISODE_PASSES {
                Err(ResumeError::EpisodeLimit)
            } else {
                Ok(())
            };
            assert_eq!(
                pass.resume("account", Some(&candidate.next_cursor)),
                expected
            );
        }
        assert_eq!(store.calls, MAX_PASS_PAGES * MAX_EPISODE_PASSES);
        assert_eq!(
            pass.commit_next(&mut store, &candidate),
            Err(PassError::Closed)
        );
    }

    #[test]
    fn completed_pass_cannot_resume() {
        let mut store = Store::default();
        let mut pass = SyncPass::new("account", None).unwrap();
        let mut candidate = page();
        candidate.has_more = false;
        assert_eq!(
            pass.commit_next(&mut store, &candidate),
            Ok(PassProgress::Complete)
        );
        assert_eq!(
            pass.resume("account", Some("next")),
            Err(ResumeError::NotResumable)
        );
    }
}
