use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use facets_store::{
    SpaceMembershipReconciliationFailure, SpaceMembershipReconciliationStatus, StoreError,
    StoredSpaceMembershipReconciliationJob,
};

use crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder;
use crate::LocalStoreHandle;

pub const SPACE_EPOCH_HELD_CLASS: &str = "membership-epoch-held";

const RESERVATION_WINDOW: Duration =
    Duration::from_millis(facets_sync::SCOPE_EPOCH_RESERVATION_TTL_MS);

#[derive(Clone, PartialEq, Eq)]
struct Holder {
    change: String,
    taken_at: Instant,
    granted_at: Option<Instant>,
}

#[derive(Default)]
pub struct SpaceEpochOwner {
    holders: Mutex<BTreeMap<String, Holder>>,
}

#[derive(Debug)]
pub enum SpaceEpochTakeRefusal {
    Held { window_ends_in: Option<Duration> },
    Store(StoreError),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SpaceEpochRelease {
    Applied,
    LetGo,
}

pub struct SpaceEpochHold<'a> {
    owner: &'a SpaceEpochOwner,
    store: &'a LocalStoreHandle,
    diagnostics: &'a RuntimeDiagnosticsRecorder,
    space_id: facets_sync::SpaceId,
    change: String,
    releases: bool,
}

impl SpaceEpochHold<'_> {
    pub fn keep(mut self) {
        self.releases = false;
    }
}

impl Drop for SpaceEpochHold<'_> {
    fn drop(&mut self) {
        if self.releases {
            self.owner.release_epoch(
                self.store,
                self.diagnostics,
                &self.space_id,
                &self.change,
                SpaceEpochRelease::LetGo,
            );
        }
    }
}

fn is_active(job: &StoredSpaceMembershipReconciliationJob) -> bool {
    matches!(
        job.status,
        SpaceMembershipReconciliationStatus::Pending
            | SpaceMembershipReconciliationStatus::Publishing
            | SpaceMembershipReconciliationStatus::FailedRetryable
    )
}

impl SpaceEpochOwner {
    fn holders(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Holder>> {
        self.holders
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn take_epoch<'a>(
        &'a self,
        store: &'a LocalStoreHandle,
        diagnostics: &'a RuntimeDiagnosticsRecorder,
        space_id: &facets_sync::SpaceId,
        change: &str,
    ) -> Result<SpaceEpochHold<'a>, SpaceEpochTakeRefusal> {
        let current = self.holders().get(space_id.as_str()).cloned();
        let jobs = store
            .main_store_handle_lock_or_record_unavailable(diagnostics)
            .map_err(SpaceEpochTakeRefusal::Store)?
            .list_space_membership_reconciliation_jobs(space_id)
            .map_err(SpaceEpochTakeRefusal::Store)?;
        if let Some(holder) = current.as_ref().filter(|holder| holder.change != change) {
            let window_ends_in = RESERVATION_WINDOW.checked_sub(
                facets_clock_entropy::monotonic_now()
                    .saturating_duration_since(holder.granted_at.unwrap_or(holder.taken_at)),
            );
            if window_ends_in.is_some()
                || jobs
                    .iter()
                    .any(|job| job.client_mutation_id == holder.change && is_active(job))
            {
                return Err(SpaceEpochTakeRefusal::Held { window_ends_in });
            }
        }
        if store
            .main_store_handle_lock_or_record_unavailable(diagnostics)
            .map_err(SpaceEpochTakeRefusal::Store)?
            .another_membership_change_holds_space_epoch(space_id, change)
            .map_err(SpaceEpochTakeRefusal::Store)?
        {
            return Err(SpaceEpochTakeRefusal::Held {
                window_ends_in: None,
            });
        }
        let mut holders = self.holders();
        if holders.get(space_id.as_str()) != current.as_ref() {
            return Err(SpaceEpochTakeRefusal::Held {
                window_ends_in: None,
            });
        }
        let releases = current
            .as_ref()
            .is_none_or(|holder| holder.change != change);
        if releases {
            holders.insert(
                space_id.as_str().to_string(),
                Holder {
                    change: change.to_string(),
                    taken_at: facets_clock_entropy::monotonic_now(),
                    granted_at: None,
                },
            );
        }
        drop(holders);
        Ok(SpaceEpochHold {
            owner: self,
            store,
            diagnostics,
            space_id: space_id.clone(),
            change: change.to_string(),
            releases,
        })
    }

    pub fn epoch_granted(
        &self,
        space_id: &facets_sync::SpaceId,
        change: &str,
        at: Instant,
    ) -> bool {
        let mut holders = self.holders();
        match holders.get_mut(space_id.as_str()) {
            Some(holder) if holder.change == change => {
                holder.granted_at = Some(at);
                true
            }
            Some(_) => false,
            None => {
                holders.insert(
                    space_id.as_str().to_string(),
                    Holder {
                        change: change.to_string(),
                        taken_at: at,
                        granted_at: Some(at),
                    },
                );
                true
            }
        }
    }

    pub fn epoch_granted_at(&self, change: &str) -> Option<Instant> {
        self.holders()
            .values()
            .find(|holder| holder.change == change)
            .and_then(|holder| holder.granted_at)
    }

    pub fn epoch_held(&self, space_id: &facets_sync::SpaceId) -> bool {
        self.holders().get(space_id.as_str()).is_some_and(|holder| {
            facets_clock_entropy::monotonic_now()
                .saturating_duration_since(holder.granted_at.unwrap_or(holder.taken_at))
                < RESERVATION_WINDOW
        })
    }

    pub fn release_epoch_of_change(
        &self,
        store: &LocalStoreHandle,
        diagnostics: &RuntimeDiagnosticsRecorder,
        change: &str,
        why: SpaceEpochRelease,
    ) {
        let space_id = self
            .holders()
            .iter()
            .find(|(_, holder)| holder.change == change)
            .map(|(space_id, _)| space_id.clone());
        if let Some(space_id) = space_id {
            self.release_epoch(store, diagnostics, &space_id.as_str().into(), change, why);
        }
    }

    pub fn release_epoch(
        &self,
        store: &LocalStoreHandle,
        diagnostics: &RuntimeDiagnosticsRecorder,
        space_id: &facets_sync::SpaceId,
        change: &str,
        why: SpaceEpochRelease,
    ) {
        {
            let mut holders = self.holders();
            if holders
                .get(space_id.as_str())
                .is_some_and(|holder| holder.change == change)
            {
                holders.remove(space_id.as_str());
            }
        }
        let record = |error: &StoreError| {
            diagnostics
                .record_store_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error);
        };
        let (Ok(mut store), Some(now_unix_ms)) = (
            store.main_store_handle_lock_or_record_unavailable(diagnostics),
            facets_clock_entropy::positive_unix_time_ms(),
        ) else {
            return;
        };
        let Ok(jobs) = store
            .list_space_membership_reconciliation_jobs(space_id)
            .inspect_err(record)
        else {
            return;
        };
        let waiting = jobs.into_iter().filter(|job| {
            job.status == SpaceMembershipReconciliationStatus::FailedRetryable
                && job.last_error_class.as_deref() == Some(SPACE_EPOCH_HELD_CLASS)
        });
        for job in waiting {
            let _ = store
                .mark_space_membership_reconciliation_retryable_failure(
                    &job.job_id,
                    SpaceMembershipReconciliationFailure {
                        error_class: SPACE_EPOCH_HELD_CLASS.to_string(),
                        next_retry_unix_ms: Some(now_unix_ms),
                    },
                )
                .inspect_err(record);
        }
        if why == SpaceEpochRelease::Applied {
            let _ = store
                .mark_space_invite_admissions_due(space_id, now_unix_ms)
                .inspect_err(record);
        }
    }
}
