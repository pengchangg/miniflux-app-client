#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SyncCursor {
    pub changed_after: i64,
}

impl SyncCursor {
    pub const fn new(changed_after: i64) -> Self {
        Self { changed_after }
    }

    /// Re-reads a small overlap window to avoid missing entries changed in the same second.
    pub fn overlap_cursor(last_success_changed_after: i64, overlap_seconds: i64) -> Self {
        Self {
            changed_after: last_success_changed_after
                .saturating_sub(overlap_seconds.max(0))
                .max(0),
        }
    }

    pub fn advance(&mut self, observed_changed_after: i64) {
        self.changed_after = self.changed_after.max(observed_changed_after.max(0));
    }
}

pub fn should_apply_remote(
    remote_changed_at: Option<i64>,
    local_changed_at: Option<i64>,
    has_pending_local_mutation: bool,
) -> bool {
    if has_pending_local_mutation {
        return false;
    }
    match (remote_changed_at, local_changed_at) {
        (None, _) => true,
        (Some(_), None) => true,
        (Some(remote), Some(local)) => remote >= local,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlap_cursor_clamps_at_zero() {
        assert_eq!(SyncCursor::overlap_cursor(100, 60).changed_after, 40);
        assert_eq!(SyncCursor::overlap_cursor(10, 60).changed_after, 0);
        assert_eq!(SyncCursor::overlap_cursor(100, -5).changed_after, 100);
    }

    #[test]
    fn cursor_never_moves_backwards() {
        let mut cursor = SyncCursor::new(50);
        cursor.advance(40);
        assert_eq!(cursor.changed_after, 50);
        cursor.advance(80);
        assert_eq!(cursor.changed_after, 80);
    }

    #[test]
    fn remote_changes_are_ignored_when_local_mutation_pending() {
        assert!(!should_apply_remote(Some(10), Some(5), true));
        assert!(should_apply_remote(Some(10), Some(5), false));
        assert!(!should_apply_remote(Some(4), Some(5), false));
        assert!(should_apply_remote(None, Some(5), false));
    }
}
