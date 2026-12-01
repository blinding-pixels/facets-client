use std::{
    collections::BTreeSet,
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    time::Duration,
};

use tokio::sync::Notify;

use crate::{ConfiguredSyncProgressScopeSelection, RuntimeLiveSyncWakeHint};

#[derive(Default)]
pub struct SyncDemand {
    generation: AtomicU64,
    pending: Mutex<SyncTickRequest>,
    notify: Notify,
}

#[derive(Default)]
pub struct SyncTickRequest {
    pub full_sweep: bool,
    pub hourly_check: bool,
    pub coordinator_due: bool,
    pub upload_retry_due: bool,
    pub file_deletes_due: bool,
    pub join_bundle_sends_due: bool,
    pub drains_settled: bool,
    pub relay_activity: bool,
    pub inbox_activity: bool,
    pub scopes: BTreeSet<RuntimeLiveSyncWakeHint>,
}

impl SyncTickRequest {
    pub fn configured_sync_progress_scope_selection(&self) -> ConfiguredSyncProgressScopeSelection {
        if self.full_sweep || self.inbox_activity {
            ConfiguredSyncProgressScopeSelection::AllAuthorizedScopes
        } else if self.coordinator_due || (!self.relay_activity && self.scopes.is_empty()) {
            ConfiguredSyncProgressScopeSelection::DueScopes(self.scopes.clone())
        } else {
            ConfiguredSyncProgressScopeSelection::LiveHintScopes(self.scopes.clone())
        }
    }

    pub fn runs_product_sync_work(&self) -> bool {
        self.full_sweep
            || self.coordinator_due
            || self.relay_activity
            || self.inbox_activity
            || !self.scopes.is_empty()
    }
}

impl SyncDemand {
    pub fn request(&self) -> u64 {
        self.extend_pending(|pending| pending.full_sweep = true)
    }

    pub fn request_hourly_check(&self) {
        self.extend_pending(|pending| {
            pending.full_sweep = true;
            pending.hourly_check = true;
        });
    }

    pub fn request_due_work(&self) {
        self.extend_pending(|pending| pending.coordinator_due = true);
    }

    pub fn request_account_inbox(&self) {
        self.extend_pending(|pending| pending.inbox_activity = true);
    }

    pub fn request_file_deletes(&self) {
        self.extend_pending(|pending| pending.file_deletes_due = true);
    }

    pub fn request_file_uploads(&self) {
        self.extend_pending(|pending| pending.upload_retry_due = true);
    }

    pub fn request_relay_activity(&self) {
        self.extend_pending(|pending| pending.relay_activity = true);
    }

    pub fn request_join_bundle_sends(&self) {
        self.extend_pending(|pending| pending.join_bundle_sends_due = true);
    }

    pub fn note_drains_settled(&self) {
        self.extend_pending(|pending| pending.drains_settled = true);
    }

    pub fn request_scope(
        &self,
        scope_id: facets_sync::ScopeId,
        stream_id: impl Into<String>,
    ) -> u64 {
        self.request_scopes([RuntimeLiveSyncWakeHint {
            scope_id,
            stream_id: stream_id.into(),
            kind: None,
            epoch: None,
            relay_sequence: None,
        }])
    }

    pub fn request_scopes(&self, scopes: impl IntoIterator<Item = RuntimeLiveSyncWakeHint>) -> u64 {
        self.extend_pending(|pending| pending.scopes.extend(scopes))
    }

    fn extend_pending(&self, extend: impl FnOnce(&mut SyncTickRequest)) -> u64 {
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        extend(&mut pending);
        let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
        drop(pending);
        self.notify.notify_one();
        generation
    }

    pub fn take(&self) -> (SyncTickRequest, u64) {
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let generation = self.generation.load(Ordering::Acquire);
        (std::mem::take(&mut *pending), generation)
    }

    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    pub async fn wait_for_change(&self, observed_generation: u64) -> u64 {
        facets_runtime_foundation::runtime_foundation::runtime_wait_clock::changed_generation(
            &self.notify,
            || self.generation(),
            observed_generation,
        )
        .await
    }
}

pub const SCOPED_SYNC_TIMEOUT: Duration = Duration::from_secs(60);
