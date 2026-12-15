use std::collections::BTreeMap;

use crate::error::{CoreError, Result};
use crate::miniflux::EntryStatus;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DesiredState {
    pub status: Option<EntryStatus>,
    pub starred: Option<bool>,
}

impl DesiredState {
    pub const fn new(status: Option<EntryStatus>, starred: Option<bool>) -> Self {
        Self { status, starred }
    }

    pub const fn is_empty(self) -> bool {
        self.status.is_none() && self.starred.is_none()
    }

    fn merge(&mut self, update: Self) {
        if update.status.is_some() {
            self.status = update.status;
        }
        if update.starred.is_some() {
            self.starred = update.starred;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingMutation {
    pub entry_id: i64,
    pub desired: DesiredState,
    pub attempts: u32,
    pub last_error: Option<String>,
}

impl PendingMutation {
    fn new(entry_id: i64, desired: DesiredState) -> Self {
        Self {
            entry_id,
            desired,
            attempts: 0,
            last_error: None,
        }
    }

    pub fn record_failure(&mut self, message: impl Into<String>) {
        self.attempts = self.attempts.saturating_add(1);
        self.last_error = Some(message.into());
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Outbox {
    pending: BTreeMap<i64, PendingMutation>,
}

impl Outbox {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&mut self, entry_id: i64, update: DesiredState) -> Result<()> {
        if update.is_empty() {
            return Err(CoreError::Validation(
                "outbox mutation requires status or starred".into(),
            ));
        }
        match self.pending.get_mut(&entry_id) {
            Some(existing) => existing.desired.merge(update),
            None => {
                self.pending
                    .insert(entry_id, PendingMutation::new(entry_id, update));
            }
        }
        Ok(())
    }

    pub fn enqueue_many(&mut self, entry_ids: &[i64], update: DesiredState) -> Result<()> {
        if entry_ids.is_empty() {
            return Err(CoreError::Validation(
                "outbox mutation requires at least one entry id".into(),
            ));
        }
        for entry_id in entry_ids {
            self.enqueue(*entry_id, update)?;
        }
        Ok(())
    }

    pub fn get(&self, entry_id: i64) -> Option<&PendingMutation> {
        self.pending.get(&entry_id)
    }

    pub fn pending_state(&self, entry_id: i64) -> Option<DesiredState> {
        self.pending.get(&entry_id).map(|mutation| mutation.desired)
    }

    pub fn remove(&mut self, entry_id: i64) -> Option<PendingMutation> {
        self.pending.remove(&entry_id)
    }

    pub fn len(&self) -> usize {
        self.pending.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &PendingMutation> {
        self.pending.values()
    }

    /// Applies remote state unless the entry has a pending local desired state.
    pub fn apply_remote(
        &self,
        entry_id: i64,
        remote_status: EntryStatus,
        remote_starred: bool,
    ) -> (EntryStatus, bool) {
        match self.pending_state(entry_id) {
            Some(desired) => (
                desired.status.unwrap_or(remote_status),
                desired.starred.unwrap_or(remote_starred),
            ),
            None => (remote_status, remote_starred),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryDecision {
    PauseAuth,
    Drop,
    Retry,
}

pub fn classify_failure(status_code: u16) -> RetryDecision {
    match status_code {
        401 | 403 => RetryDecision::PauseAuth,
        400 | 404 | 409 | 410 | 422 => RetryDecision::Drop,
        _ => RetryDecision::Retry,
    }
}

const BACKOFF_BASE_SECONDS: u64 = 5;
const BACKOFF_MAX_SECONDS: u64 = 3600;

pub fn backoff_seconds(attempt: u32) -> u64 {
    let exponent = attempt.min(10);
    let multiplier = 1u64.checked_shl(exponent).unwrap_or(u64::MAX);
    BACKOFF_BASE_SECONDS
        .saturating_mul(multiplier)
        .min(BACKOFF_MAX_SECONDS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coalesces_multiple_updates_for_same_entry() {
        let mut outbox = Outbox::new();
        outbox
            .enqueue(7, DesiredState::new(Some(EntryStatus::Read), None))
            .unwrap();
        outbox
            .enqueue(7, DesiredState::new(None, Some(true)))
            .unwrap();
        outbox
            .enqueue(7, DesiredState::new(Some(EntryStatus::Unread), None))
            .unwrap();

        assert_eq!(outbox.len(), 1);
        let pending = outbox.get(7).unwrap();
        assert_eq!(pending.desired.status, Some(EntryStatus::Unread));
        assert_eq!(pending.desired.starred, Some(true));
    }

    #[test]
    fn pending_state_wins_over_remote() {
        let mut outbox = Outbox::new();
        outbox
            .enqueue(1, DesiredState::new(Some(EntryStatus::Read), None))
            .unwrap();

        assert_eq!(
            outbox.apply_remote(1, EntryStatus::Unread, false),
            (EntryStatus::Read, false)
        );
        assert_eq!(
            outbox.apply_remote(2, EntryStatus::Unread, true),
            (EntryStatus::Unread, true)
        );
    }

    #[test]
    fn enqueue_many_validates_and_adds_entries() {
        let mut outbox = Outbox::new();
        outbox
            .enqueue_many(&[1, 2, 3], DesiredState::new(Some(EntryStatus::Read), None))
            .unwrap();
        assert_eq!(outbox.len(), 3);
        assert!(outbox
            .enqueue_many(&[], DesiredState::new(Some(EntryStatus::Read), None))
            .is_err());
        assert!(outbox.enqueue(1, DesiredState::default()).is_err());
    }

    #[test]
    fn classifies_failures_and_caps_backoff() {
        assert_eq!(classify_failure(401), RetryDecision::PauseAuth);
        assert_eq!(classify_failure(403), RetryDecision::PauseAuth);
        assert_eq!(classify_failure(404), RetryDecision::Drop);
        assert_eq!(classify_failure(400), RetryDecision::Drop);
        assert_eq!(classify_failure(429), RetryDecision::Retry);
        assert_eq!(classify_failure(500), RetryDecision::Retry);
        assert_eq!(backoff_seconds(0), 5);
        assert_eq!(backoff_seconds(3), 40);
        assert_eq!(backoff_seconds(100), 3600);
    }
}
