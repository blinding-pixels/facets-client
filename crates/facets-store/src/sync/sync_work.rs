#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncWorkItemObservation {
    pub attention_unix_ms: u64,
    pub checked_each_pass: bool,
}

impl SyncWorkItemObservation {
    pub fn due_at(attention_unix_ms: u64) -> Self {
        Self {
            attention_unix_ms,
            checked_each_pass: false,
        }
    }

    pub fn checked_each_pass() -> Self {
        Self {
            attention_unix_ms: u64::MAX,
            checked_each_pass: true,
        }
    }

    pub fn is_due(self, now_unix_ms: u64) -> bool {
        self.checked_each_pass || self.attention_unix_ms <= now_unix_ms
    }

    pub fn combined(self, other: Self) -> Self {
        Self {
            attention_unix_ms: self.attention_unix_ms.min(other.attention_unix_ms),
            checked_each_pass: self.checked_each_pass || other.checked_each_pass,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnsentSyncWorkSummary {
    pub changes: u64,
    pub membership_steps: u64,
    pub invite_recipient_claim_handles: Vec<Option<String>>,
    pub invites_awaiting_recipient_claim_handles: Vec<String>,
}

impl UnsentSyncWorkSummary {
    pub fn is_empty(&self) -> bool {
        self.changes == 0
            && self.membership_steps == 0
            && self.invite_recipient_claim_handles.is_empty()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScopedSyncWorkObservation {
    pub membership_reconciliation: Option<SyncWorkItemObservation>,
    pub invite_upload: Option<SyncWorkItemObservation>,
    pub invite_admission: Option<SyncWorkItemObservation>,
    pub control: Option<SyncWorkItemObservation>,
    pub ordinary: Option<SyncWorkItemObservation>,
    pub document_ordinary: Option<SyncWorkItemObservation>,
    pub removal_frozen_head_catch_up_pending: bool,
}
