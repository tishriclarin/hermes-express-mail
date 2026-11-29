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
    if account.trim().is_empty() {
        return Err(SyncError::InvalidAccount);
    }
    if page.next_cursor.is_empty()
        || (page.has_more && expected == Some(page.next_cursor.as_str()))
    {
        return Err(SyncError::InvalidCursor);
    }
    if !store
        .apply_page(account, expected, page)
        .map_err(SyncError::Store)?
    {
        return Err(SyncError::Conflict);
    }
    Ok(())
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
        fn apply_page(
            &mut self,
            _: &str,
            _: Option<&str>,
            _: &ChangePage<u8>,
        ) -> Result<bool, ()> {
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
}
