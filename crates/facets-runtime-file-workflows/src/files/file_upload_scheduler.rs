use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
    },
    time::Duration,
};

use facets_runtime_foundation::runtime_authority::teardown_gate::{
    RuntimeStoreAccessGate, StoreAccessTicket,
};
use facets_store::StoredFileUploadJob;
use facets_sync::relay::transport::object_broker::FILE_UPLOADS_IN_FLIGHT_PER_DEVICE;

const UPLOAD_PROGRESS_NOTICE_INTERVAL_MS: u64 = 1_000;

#[derive(Default)]
pub(super) struct FileUploadScheduler {
    state: Mutex<FileUploadSchedulerState>,
    changed: Condvar,
    progress_notice_unix_ms: Arc<AtomicU64>,
}

#[derive(Default)]
struct FileUploadSchedulerState {
    workers: usize,
    work_generation: u64,
    in_flight: BTreeMap<String, Arc<FileUploadTransfer>>,
}

pub(super) struct FileUploadTransfer {
    file_id: String,
    measures_file_progress: bool,
    teardown_gate: RuntimeStoreAccessGate,
    store_generation: u64,
    progress_notice_unix_ms: Arc<AtomicU64>,
    sent_bytes: AtomicU64,
    total_bytes: AtomicU64,
}

pub(super) struct FileUploadWorker<'a> {
    scheduler: &'a FileUploadScheduler,
    retired: bool,
}

pub(super) enum FileUploadClaimAttempt<'a> {
    Claimed(FileUploadClaim<'a>),
    DeviceLimitReached,
    NothingClaimable,
    Suspended,
}

pub(super) struct FileUploadClaim<'a> {
    scheduler: &'a FileUploadScheduler,
    job_id: String,
    transfer: Arc<FileUploadTransfer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileUploadActivity {
    Waiting,
    Transferring { percent: u8 },
}

impl FileUploadScheduler {
    fn state(&self) -> MutexGuard<'_, FileUploadSchedulerState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn reserve_workers(&self) -> usize {
        let mut state = self.state();
        state.work_generation = state.work_generation.wrapping_add(1);
        let workers = FILE_UPLOADS_IN_FLIGHT_PER_DEVICE.saturating_sub(state.workers);
        state.workers += workers;
        drop(state);
        self.changed.notify_all();
        workers
    }

    pub(super) fn reserved_worker(&self) -> FileUploadWorker<'_> {
        FileUploadWorker {
            scheduler: self,
            retired: false,
        }
    }

    pub(super) fn work_generation(&self) -> u64 {
        self.state().work_generation
    }

    pub(super) fn claim_first<'a>(
        &'a self,
        candidates: &[StoredFileUploadJob],
        teardown_gate: &RuntimeStoreAccessGate,
        store_generation: u64,
    ) -> FileUploadClaimAttempt<'a> {
        let mut state = self.state();
        if !teardown_gate.store_access_generation_is_open(store_generation) {
            return FileUploadClaimAttempt::Suspended;
        }
        let Some(job) = candidates
            .iter()
            .find(|job| !state.in_flight.contains_key(&job.job_id))
        else {
            return FileUploadClaimAttempt::NothingClaimable;
        };
        if state.in_flight.len() >= FILE_UPLOADS_IN_FLIGHT_PER_DEVICE {
            return FileUploadClaimAttempt::DeviceLimitReached;
        }
        FileUploadClaimAttempt::Claimed(self.insert_claim(
            &mut state,
            job,
            teardown_gate,
            store_generation,
        ))
    }

    fn insert_claim(
        &self,
        state: &mut FileUploadSchedulerState,
        job: &StoredFileUploadJob,
        teardown_gate: &RuntimeStoreAccessGate,
        store_generation: u64,
    ) -> FileUploadClaim<'_> {
        let transfer = Arc::new(FileUploadTransfer {
            file_id: job.file_id.clone(),
            measures_file_progress: job.rendition == facets_store::FileRevisionRendition::Original,
            teardown_gate: teardown_gate.clone(),
            store_generation,
            progress_notice_unix_ms: Arc::clone(&self.progress_notice_unix_ms),
            sent_bytes: AtomicU64::new(0),
            total_bytes: AtomicU64::new(0),
        });
        state
            .in_flight
            .insert(job.job_id.clone(), Arc::clone(&transfer));
        FileUploadClaim {
            scheduler: self,
            job_id: job.job_id.clone(),
            transfer,
        }
    }

    pub(super) fn wait_for_device_slot(&self) {
        let state = self.state();
        if state.in_flight.len() >= FILE_UPLOADS_IN_FLIGHT_PER_DEVICE {
            let _state = self
                .changed
                .wait_timeout(state, Duration::from_secs(1))
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    pub(super) fn activity_for_file(&self, file_id: &str) -> Option<FileUploadActivity> {
        let state = self.state();
        let mut activity = None;
        for transfer in state
            .in_flight
            .values()
            .filter(|transfer| transfer.file_id == file_id)
        {
            let total = transfer.total_bytes.load(Ordering::Acquire);
            if total == 0 {
                activity.get_or_insert(FileUploadActivity::Waiting);
                continue;
            }
            if !transfer.measures_file_progress {
                activity = Some(FileUploadActivity::Transferring { percent: 0 });
                continue;
            }
            let sent = transfer.sent_bytes.load(Ordering::Acquire).min(total);
            let percent = u8::try_from(sent.saturating_mul(100) / total).unwrap_or(100);
            activity = Some(FileUploadActivity::Transferring { percent });
        }
        activity
    }
}

impl FileUploadWorker<'_> {
    pub(super) fn retire_unless_work_since(&mut self, seen_work_generation: u64) -> bool {
        let mut state = self.scheduler.state();
        if state.work_generation != seen_work_generation {
            return false;
        }
        state.workers = state.workers.saturating_sub(1);
        self.retired = true;
        true
    }
}

impl Drop for FileUploadWorker<'_> {
    fn drop(&mut self) {
        if !self.retired {
            let mut state = self.scheduler.state();
            state.workers = state.workers.saturating_sub(1);
        }
    }
}

impl FileUploadClaim<'_> {
    pub(super) fn job_id(&self) -> &str {
        &self.job_id
    }

    pub(super) fn is_current(&self) -> bool {
        self.transfer.is_current()
    }

    pub(super) fn begin_transfer(&self, total_bytes: u64, already_sent_bytes: u64) {
        self.transfer
            .sent_bytes
            .store(already_sent_bytes.min(total_bytes), Ordering::Release);
        self.transfer
            .total_bytes
            .store(total_bytes.max(1), Ordering::Release);
    }

    pub(super) fn transfer(&self) -> Arc<FileUploadTransfer> {
        Arc::clone(&self.transfer)
    }

    pub(super) fn enter_store_access(&self) -> Option<StoreAccessTicket> {
        self.transfer.enter_store_access()
    }
}

impl Drop for FileUploadClaim<'_> {
    fn drop(&mut self) {
        self.scheduler.state().in_flight.remove(&self.job_id);
        self.scheduler.changed.notify_all();
    }
}

impl FileUploadTransfer {
    pub(super) fn record_sent(&self, bytes: u64) -> bool {
        self.sent_bytes.fetch_add(bytes, Ordering::AcqRel);
        let Some(now_unix_ms) = facets_clock_entropy::positive_unix_time_ms() else {
            return false;
        };
        let last_notice = &self.progress_notice_unix_ms;
        let last = last_notice.load(Ordering::Acquire);
        now_unix_ms.saturating_sub(last) >= UPLOAD_PROGRESS_NOTICE_INTERVAL_MS
            && last_notice
                .compare_exchange(last, now_unix_ms, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
    }

    pub(super) fn is_current(&self) -> bool {
        self.teardown_gate
            .store_access_generation_is_open(self.store_generation)
    }

    pub(super) fn enter_store_access(&self) -> Option<StoreAccessTicket> {
        self.teardown_gate
            .enter_store_access_in_generation(self.store_generation)
    }
}
