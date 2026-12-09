use crate::spaces::{RuntimeSpaces, SpacesRuntimeHost};
use facets_runtime_foundation::runtime_foundation::relay_lane_read_through::{
    first_frozen_head_ahead, frozen_head_lane_cursor,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use facets_store::{SpaceMembershipReconciliationStatus, StoreError};
use facets_sync::{
    RelayClientError, SpaceAdmissionDocumentPart, SpaceAdmissionDocumentPartDigest,
    SpaceAdmissionDocumentPartListing, SpaceAdmissionDocumentPartsUploadRequest,
    SpaceAdmissionDocumentPartsUploadResponse, SpaceAdmissionDocumentPublicationCompletion,
    SpaceAdmissionDocumentPublicationCoverage, SpaceId,
};

use crate::RuntimeStoreAccessError;
use facets_runtime_foundation::cloud_session::types::RuntimeCloudRelayConfig;
use facets_runtime_foundation::membership_policy::MembershipLifecycle;

pub const JOIN_BUNDLE_SEND_WORKERS: usize = 4;

pub(crate) const EPOCH_PUBLICATION_TAKEOVER_SPACING_MS: u64 =
    facets_store::JOIN_BUNDLE_SEND_REVERIFY_SPACING_MS;

pub(crate) type JoinBundleSendObserver = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct JoinBundleSendProgress {
    running: bool,
    sent_documents: u64,
    total_documents: u64,
    lane_heads: Option<JoinBundleLaneHeads>,
}

impl JoinBundleSendProgress {
    fn percent(&self) -> u8 {
        u8::try_from(
            self.sent_documents
                .saturating_mul(100)
                .checked_div(self.total_documents)
                .unwrap_or(0)
                .min(100),
        )
        .unwrap_or(100)
    }
}

pub(crate) struct JoinBundleSendWork {
    pub(crate) key: JoinBundleSendKey,
    lane_heads: Option<JoinBundleLaneHeads>,
    attempt_count: u64,
    refused_over_byte_cap: bool,
}

#[derive(Debug)]
pub(crate) enum JoinBundleSendFailure {
    Local(RuntimeStoreAccessError),
    Relay(RelayClientError),
    SpaceSyncHalted,
    HeldBehindMembershipChange,
    AwaitingCompleteSpace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JoinBundleSendEnd {
    Fulfilled,
    PublisherIneligible,
}

enum JoinBundleSealing {
    At(u64),
    Ended(JoinBundleSendEnd),
}

enum ListedJoinBundlePublication {
    Ended(JoinBundleSendEnd),
    Missing {
        unfinished_at_target: Vec<SpaceAdmissionDocumentPartListing>,
    },
}

enum JoinBundleGroupSend {
    Delivered(u64),
    Ended(JoinBundleSendEnd),
}

impl JoinBundleSendFailure {
    fn refused_over_byte_cap(&self) -> bool {
        if let JoinBundleSendFailure::Relay(error) = self {
            matches!(
                error.public_parent(),
                RelayClientError::PayloadTooLarge
                    | RelayClientError::Relay { status: 413, .. }
                    | RelayClientError::InvalidErrorResponse { status: 413, .. }
            )
        } else {
            false
        }
    }
}

impl From<RuntimeStoreAccessError> for JoinBundleSendFailure {
    fn from(error: RuntimeStoreAccessError) -> Self {
        JoinBundleSendFailure::Local(error)
    }
}

impl From<StoreError> for JoinBundleSendFailure {
    fn from(error: StoreError) -> Self {
        JoinBundleSendFailure::Local(error.into())
    }
}

pub struct JoinBundleSends {
    progress: Mutex<BTreeMap<JoinBundleSendKey, JoinBundleSendProgress>>,
    observer: Mutex<Option<JoinBundleSendObserver>>,
    obligation_scan_requested: AtomicBool,
    spaces_held_behind_membership: Mutex<BTreeSet<SpaceId>>,
}

impl Default for JoinBundleSends {
    fn default() -> Self {
        Self {
            progress: Mutex::default(),
            observer: Mutex::default(),
            obligation_scan_requested: AtomicBool::new(true),
            spaces_held_behind_membership: Mutex::default(),
        }
    }
}

impl JoinBundleSends {
    fn progress(&self) -> MutexGuard<'_, BTreeMap<JoinBundleSendKey, JoinBundleSendProgress>> {
        self.progress.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn set_observer(&self, observer: JoinBundleSendObserver) {
        *self.observer.lock().unwrap_or_else(PoisonError::into_inner) = Some(observer);
    }

    fn notify(&self) {
        let observer = self
            .observer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(observer) = observer {
            observer();
        }
    }

    pub(crate) fn check_epoch_publications_now(&self) {
        self.obligation_scan_requested
            .store(true, Ordering::Release);
    }

    fn take_obligation_scan_request(&self) -> bool {
        self.obligation_scan_requested.swap(false, Ordering::AcqRel)
    }

    fn forget(&self, key: &JoinBundleSendKey) {
        self.progress().remove(key);
    }

    fn start_claimed(
        &self,
        claimed: Vec<facets_store::StoredJoinBundleSend>,
    ) -> Vec<JoinBundleSendWork> {
        let mut progress = self.progress();
        let work = claimed
            .into_iter()
            .filter_map(|send| {
                let key = JoinBundleSendKey {
                    space_id: send.space_id,
                    target_epoch: send.target_epoch,
                };
                let entry = progress.entry(key.clone()).or_default();
                if entry.running {
                    return None;
                }
                entry.running = true;
                entry.sent_documents = 0;
                Some(JoinBundleSendWork {
                    key,
                    lane_heads: entry.lane_heads,
                    attempt_count: send.attempt_count,
                    refused_over_byte_cap: send.refused_over_byte_cap,
                })
            })
            .collect::<Vec<_>>();
        drop(progress);
        if !work.is_empty() {
            self.notify();
        }
        work
    }

    fn finish_run(&self, key: &JoinBundleSendKey) {
        if let Some(progress) = self.progress().get_mut(key) {
            progress.running = false;
        }
        self.notify();
    }

    fn percent(&self, key: &JoinBundleSendKey) -> u8 {
        self.progress()
            .get(key)
            .map_or(0, JoinBundleSendProgress::percent)
    }

    fn observe_membership_holds(
        &self,
        held: &BTreeSet<SpaceId>,
    ) -> (BTreeSet<SpaceId>, BTreeSet<SpaceId>) {
        let mut observed = self
            .spaces_held_behind_membership
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let newly_held = held.difference(&observed).cloned().collect::<BTreeSet<_>>();
        let released = observed.difference(held).cloned().collect::<BTreeSet<_>>();
        observed.clone_from(held);
        drop(observed);
        if !released.is_empty() {
            self.notify();
        }
        (newly_held, released)
    }

    fn record_lane_heads(&self, key: &JoinBundleSendKey, lane_heads: JoinBundleLaneHeads) {
        if let Some(progress) = self.progress().get_mut(key) {
            progress.lane_heads = Some(lane_heads);
        }
    }

    fn record_progress(&self, key: &JoinBundleSendKey, sent_documents: u64, total_documents: u64) {
        if let Some(progress) = self.progress().get_mut(key) {
            progress.sent_documents = sent_documents;
            progress.total_documents = total_documents;
        }
        self.notify();
    }
}

fn is_terminal_space_access_error(error: &RuntimeStoreAccessError) -> bool {
    matches!(
        error,
        RuntimeStoreAccessError::SyncGateFailed {
            reason: crate::SyncGateRefusal::SpaceGrantRequired
                | crate::SyncGateRefusal::GrantRevoked
                | crate::SyncGateRefusal::DeviceRevoked
                | crate::SyncGateRefusal::MemberRevoked
                | crate::SyncGateRefusal::Store(facets_store::SyncGateReason::SpaceClosed, _),
            ..
        }
    )
}

fn join_bundle_send_settlement(
    work: &JoinBundleSendWork,
    outcome: &Result<JoinBundleSendEnd, JoinBundleSendFailure>,
    now_unix_ms: u64,
) -> (facets_store::JoinBundleSendSettlement, u64, bool) {
    let report = match outcome {
        Err(
            JoinBundleSendFailure::SpaceSyncHalted
            | JoinBundleSendFailure::HeldBehindMembershipChange,
        ) => {
            return (
                facets_store::JoinBundleSendSettlement::Held,
                work.attempt_count,
                work.refused_over_byte_cap,
            );
        }
        Ok(JoinBundleSendEnd::Fulfilled) => facets_sync::AttemptReport::Delivered,
        Ok(JoinBundleSendEnd::PublisherIneligible) => {
            facets_sync::AttemptReport::NotAllowed(facets_sync::RefusalReason::PublishDenied)
        }
        Err(JoinBundleSendFailure::Local(error)) if is_terminal_space_access_error(error) => {
            facets_sync::AttemptReport::NotAllowed(facets_sync::RefusalReason::PublishDenied)
        }
        Err(JoinBundleSendFailure::Local(_)) => {
            facets_sync::AttemptReport::NotPrepared(facets_sync::RetryReason::LocalStoreFailure)
        }
        Err(JoinBundleSendFailure::AwaitingCompleteSpace) => {
            facets_sync::AttemptReport::NotPrepared(facets_sync::RetryReason::LocalPreparation)
        }
        Err(JoinBundleSendFailure::Relay(error)) => facets_sync::attempt_report_for_relay_failure(
            &facets_sync::classify_relay_client_error(error),
        ),
    };
    let refused_over_byte_cap = matches!(
        outcome,
        Err(failure) if failure.refused_over_byte_cap()
    );
    match facets_sync::settle_attempt(report, work.attempt_count, now_unix_ms) {
        None => (
            facets_store::JoinBundleSendSettlement::Done {
                verified_at_unix_ms: now_unix_ms,
            },
            0,
            refused_over_byte_cap,
        ),
        Some(facets_sync::RowSettlement {
            verdict: facets_sync::RowVerdict::Refuse(_),
            ..
        }) => (
            facets_store::JoinBundleSendSettlement::Ended,
            work.attempt_count,
            refused_over_byte_cap,
        ),
        Some(settlement) => (
            match settlement.next_attempt_unix_ms {
                Some(next_retry_unix_ms) => {
                    facets_store::JoinBundleSendSettlement::Pending { next_retry_unix_ms }
                }
                None => facets_store::JoinBundleSendSettlement::Held,
            },
            work.attempt_count.saturating_add(1),
            refused_over_byte_cap,
        ),
    }
}

pub trait JoinBundlePartUpload: Sync {
    fn upload_parts(
        &self,
        space_id: &SpaceId,
        request: &SpaceAdmissionDocumentPartsUploadRequest,
    ) -> Result<SpaceAdmissionDocumentPartsUploadResponse, RelayClientError>;

    fn lane_heads(
        &self,
        scope_id: &facets_sync::ScopeId,
        native_lane_id: &str,
        document_lane_id: &str,
    ) -> Result<JoinBundleLaneHeads, RelayClientError>;

    fn list_parts(
        &self,
        space_id: &SpaceId,
        target_epoch: u64,
    ) -> Result<Vec<SpaceAdmissionDocumentPartListing>, RelayClientError>;

    fn delete_own_unfinished_parts(
        &self,
        space_id: &SpaceId,
        target_epoch: u64,
        parts: Vec<SpaceAdmissionDocumentPartDigest>,
    ) -> Result<(), RelayClientError>;
}

struct ConfiguredJoinBundlePartUpload<'a, H: SpacesRuntimeHost + ?Sized> {
    configured: RuntimeCloudRelayConfig,
    host: &'a H,
}
impl<H: SpacesRuntimeHost + ?Sized> JoinBundlePartUpload for ConfiguredJoinBundlePartUpload<'_, H> {
    fn upload_parts(
        &self,
        space_id: &SpaceId,
        request: &SpaceAdmissionDocumentPartsUploadRequest,
    ) -> Result<SpaceAdmissionDocumentPartsUploadResponse, RelayClientError> {
        self.host
            .spaces_upload_join_bundle_parts(&self.configured, space_id, request)
    }

    fn lane_heads(
        &self,
        scope_id: &facets_sync::ScopeId,
        native_lane_id: &str,
        document_lane_id: &str,
    ) -> Result<JoinBundleLaneHeads, RelayClientError> {
        self.host.spaces_fetch_join_bundle_lane_heads(
            &self.configured,
            scope_id,
            native_lane_id,
            document_lane_id,
        )
    }

    fn list_parts(
        &self,
        space_id: &SpaceId,
        target_epoch: u64,
    ) -> Result<Vec<SpaceAdmissionDocumentPartListing>, RelayClientError> {
        self.host
            .spaces_list_join_bundle_parts(&self.configured, space_id, target_epoch)
    }

    fn delete_own_unfinished_parts(
        &self,
        space_id: &SpaceId,
        target_epoch: u64,
        parts: Vec<SpaceAdmissionDocumentPartDigest>,
    ) -> Result<(), RelayClientError> {
        self.host.spaces_delete_own_unfinished_join_bundle_parts(
            &self.configured,
            space_id,
            target_epoch,
            parts,
        )
    }
}

enum JoinBundleEntrySource {
    Structure,
    FilesTree,
    Ydoc(String),
}

impl JoinBundleEntrySource {
    fn entry_stream_id(&self, space_id: &SpaceId) -> String {
        match self {
            Self::Structure => facets_sync::SPACE_AUTHORITY_STREAM_ID.to_string(),
            Self::FilesTree => facets_sync::files_tree_stream_id(space_id),
            Self::Ydoc(stream_id) => stream_id.clone(),
        }
    }
}

#[derive(Default)]
struct JoinBundleUploadedParts(Mutex<JoinBundleUploadedPartSet>);

#[derive(Default)]
struct JoinBundleUploadedPartSet {
    digests: BTreeSet<SpaceAdmissionDocumentPartDigest>,
    smallest: Option<SpaceAdmissionDocumentPart>,
}

impl JoinBundleUploadedParts {
    fn record_uploaded_batch(&self, batch: &[SpaceAdmissionDocumentPart]) {
        let mut uploaded = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        for part in batch {
            uploaded.digests.insert(part.digest());
            if uploaded
                .smallest
                .as_ref()
                .is_none_or(|smallest| part.sealed_part.len() < smallest.sealed_part.len())
            {
                uploaded.smallest = Some(part.clone());
            }
        }
    }
}

struct JoinBundleSendContext {
    scope_id: facets_sync::ScopeId,
    participant_id: String,
    sealer: Mutex<Option<Arc<facets_runtime_foundation::JoinBundleSealer>>>,
    structure: facets_store::DerivedStructureSnapshotPublicationSource,
    entries: Vec<JoinBundleEntrySource>,
}

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    fn join_bundle_send_rows<T>(
        &self,
        use_rows: impl FnOnce(&mut dyn crate::LocalRuntimeStore) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        use_rows(store.as_mut())
    }

    pub fn forget_completed_join_bundle_send(&self, key: &JoinBundleSendKey) {
        self.join_bundle_sends.forget(key);
        match self.join_bundle_send_rows(|store| {
            store.forget_join_bundle_send(&key.space_id, key.target_epoch)
        }) {
            Ok(true) => self.join_bundle_sends.notify(),
            Ok(false) => {}
            Err(error) => {
                self.record_join_bundle_send_failure(&JoinBundleSendFailure::Local(error.into()))
            }
        }
    }

    pub fn request_join_bundle_send(
        &self,
        key: JoinBundleSendKey,
        recipient: Option<String>,
    ) -> Result<JoinBundleSendRequestOutcome, StoreError> {
        let state = self.join_bundle_send_rows(|store| {
            store.request_join_bundle_send(
                &key.space_id,
                key.target_epoch,
                recipient
                    .as_deref()
                    .filter(|recipient| !recipient.is_empty()),
            )
        })?;
        Ok(match state {
            facets_store::JoinBundleSendState::Done => JoinBundleSendRequestOutcome::Sent,
            facets_store::JoinBundleSendState::Ended => JoinBundleSendRequestOutcome::Ended,
            facets_store::JoinBundleSendState::Pending
            | facets_store::JoinBundleSendState::Held
            | facets_store::JoinBundleSendState::InFlight => {
                self.join_bundle_sends.notify();
                JoinBundleSendRequestOutcome::Pending
            }
        })
    }

    pub fn request_epoch_publication_scan(&self) {
        self.join_bundle_sends.check_epoch_publications_now();
    }

    fn request_due_epoch_publications(&self, now_unix_ms: u64) {
        if !self.join_bundle_sends.take_obligation_scan_request() {
            return;
        }
        let scanned = self
            .current_epoch_publication_obligations()
            .and_then(|obligations| {
                let mut changed = false;
                for (key, due_at_unix_ms) in obligations {
                    changed |= self.join_bundle_send_rows(|store| {
                        store.upsert_join_bundle_send_obligation(
                            &key.space_id,
                            key.target_epoch,
                            due_at_unix_ms,
                            now_unix_ms,
                            EPOCH_PUBLICATION_TAKEOVER_SPACING_MS,
                        )
                    })?;
                }
                Ok(changed
                    | self.join_bundle_send_rows(|store| {
                        store.retire_join_bundle_sends_past_reverify(now_unix_ms)
                    })?)
            });
        match scanned {
            Ok(true) => self.join_bundle_sends.notify(),
            Ok(false) => {}
            Err(error) => {
                self.join_bundle_sends.check_epoch_publications_now();
                self.record_join_bundle_send_failure(&JoinBundleSendFailure::Local(error));
            }
        }
    }

    fn current_epoch_publication_obligations(
        &self,
    ) -> Result<Vec<(JoinBundleSendKey, u64)>, RuntimeStoreAccessError> {
        let space_ids = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .list_space_authority_records()?
            .into_iter()
            .map(|record| record.space_id)
            .collect::<Vec<_>>();
        let mut obligations = Vec::new();
        for space_id in space_ids {
            let Ok(grant) = self.host.authorized_space_grant_for_space(&space_id) else {
                continue;
            };
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            if store.load_document_join_install(&space_id)?.is_some() {
                continue;
            }
            let Some(sync_authority) = store.load_sync_authority_state(
                &grant.scope_id,
                facets_sync::SPACE_AUTHORITY_STREAM_ID,
            ).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })?
            else {
                continue;
            };
            let epoch = sync_authority.authority.accepted_epoch;
            if epoch < 2 {
                continue;
            }
            let may_publish = sync_authority
                .authority
                .participants
                .iter()
                .any(|participant| {
                    participant.participant_id == grant.participant_id
                        && MembershipLifecycle::sync_participant_could_publish_at_epoch(
                            participant,
                            epoch,
                        )
                });
            let Some(installed) = store.load_sync_mls_group_epoch(&grant.scope_id, epoch)? else {
                continue;
            };
            if !may_publish {
                continue;
            }
            let started_here = store
                .list_space_membership_reconciliation_jobs(&space_id)?
                .into_iter()
                .any(|job| {
                    job.actor_device_id == grant.device_id
                        && job.resulting_epoch == epoch
                        && job.status == SpaceMembershipReconciliationStatus::Accepted
                });
            obligations.push((
                JoinBundleSendKey {
                    space_id: space_id.clone(),
                    target_epoch: epoch,
                },
                if started_here {
                    installed.created_at_unix_ms
                } else {
                    installed
                        .created_at_unix_ms
                        .saturating_add(EPOCH_PUBLICATION_TAKEOVER_SPACING_MS)
                },
            ));
        }
        Ok(obligations)
    }

    pub fn observe_join_bundle_send_changes(&self, observer: Arc<dyn Fn() + Send + Sync>) {
        self.join_bundle_sends.set_observer(observer);
    }

    pub fn join_bundle_send_activity(
        &self,
    ) -> Result<Vec<RuntimeJoinBundleSendActivity>, StoreError> {
        let now_unix_ms =
            facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
                field: facets_store::StoreNumericField::SpacesJoinBundleSendActivityCheckClock,
                prior_cause: None,
            })?;
        let sends =
            self.join_bundle_send_rows(|store| store.list_shown_join_bundle_sends(now_unix_ms))?;
        Ok(sends
            .into_iter()
            .map(|send| RuntimeJoinBundleSendActivity {
                percent: self.join_bundle_sends.percent(&JoinBundleSendKey {
                    space_id: send.space_id,
                    target_epoch: send.target_epoch,
                }),
                recipient: send.recipient,
                refused_over_byte_cap: send.refused_over_byte_cap,
            })
            .collect())
    }

    fn spaces_holding_join_bundle_sends(
        &self,
        now_unix_ms: u64,
    ) -> Result<BTreeSet<SpaceId>, StoreError> {
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            let diagnostic_discard_step =
                crate::RuntimeDiagnosticErrorClass::SPACES_JOIN_HOLD_STORE;
            self.diagnostics.record_runtime_local_failure(
                diagnostic_discard_step.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                diagnostic_discard_step,
                false,
            );
            self.diagnostics.record_runtime_local_failure(
                diagnostic_discard_step.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                error.diagnostic().error_class,
                false,
            );
            StoreError::StoreUnavailable {
                cause: facets_store::StoreUnavailableCause::Direct,
                prior_cause: None,
            }
        })?;
        let unsent = store
            .list_shown_join_bundle_sends(now_unix_ms)?
            .into_iter()
            .map(|send| send.space_id)
            .collect::<BTreeSet<_>>();
        let held = unsent
            .into_iter()
            .filter(|space_id| {
                !matches!(
                    store.space_membership_change_holds_sends(&facets_sync::ScopeId::for_space(
                        space_id
                    )),
                    Ok(false)
                )
            })
            .collect::<BTreeSet<_>>();
        drop(store);
        let (newly_held, released) = self.join_bundle_sends.observe_membership_holds(&held);
        if !newly_held.is_empty() {
            self.record_join_bundle_send_failure(
                &JoinBundleSendFailure::HeldBehindMembershipChange,
            );
        }
        for space_id in released {
            self.record_join_bundle_send_lane_state(
                &space_id,
                "released-after-membership-change",
                None,
            );
        }
        Ok(held)
    }

    pub fn join_bundle_sends_due(&self, now_unix_ms: u64) -> bool {
        match self.join_bundle_send_rows(|store| store.join_bundle_reverify_due(now_unix_ms)) {
            Ok(true) => self.join_bundle_sends.check_epoch_publications_now(),
            Ok(false) => {}
            Err(error) => {
                self.record_join_bundle_send_failure(&JoinBundleSendFailure::Local(error.into()))
            }
        }
        self.request_due_epoch_publications(now_unix_ms);
        let due = self
            .spaces_holding_join_bundle_sends(now_unix_ms)
            .and_then(|held| {
                Ok((
                    held,
                    self.join_bundle_send_rows(|store| {
                        store.list_due_join_bundle_send_space_ids(now_unix_ms)
                    })?,
                ))
            });
        match due {
            Ok((held, due)) => {
                !self.host.sync_egress_stopped()
                    && due.iter().any(|space_id| !held.contains(space_id))
            }
            Err(error) => {
                self.record_join_bundle_send_failure(&JoinBundleSendFailure::Local(error.into()));
                false
            }
        }
    }

    fn claim_due_join_bundle_sends(&self, now_unix_ms: u64) -> Vec<JoinBundleSendWork> {
        let claimed = self
            .spaces_holding_join_bundle_sends(now_unix_ms)
            .and_then(|held| {
                if self.host.sync_egress_stopped() {
                    return Ok(Vec::new());
                }
                self.join_bundle_send_rows(|store| {
                    store.claim_due_join_bundle_sends(now_unix_ms, &held)
                })
            });
        match claimed {
            Ok(claimed) => self.join_bundle_sends.start_claimed(claimed),
            Err(error) => {
                self.record_join_bundle_send_failure(&JoinBundleSendFailure::Local(error.into()));
                Vec::new()
            }
        }
    }

    fn settle_join_bundle_send(
        &self,
        work: &JoinBundleSendWork,
        outcome: &Result<JoinBundleSendEnd, JoinBundleSendFailure>,
        now_unix_ms: u64,
    ) {
        let (settlement, attempt_count, refused_over_byte_cap) =
            join_bundle_send_settlement(work, outcome, now_unix_ms);
        if matches!(outcome, Err(JoinBundleSendFailure::AwaitingCompleteSpace)) {
            self.host
                .request_space_frozen_head_catch_up_pulls(&work.key.space_id, now_unix_ms);
        }
        if let Err(error) = self.join_bundle_send_rows(|store| {
            store.settle_join_bundle_send(
                &work.key.space_id,
                work.key.target_epoch,
                settlement,
                attempt_count,
                refused_over_byte_cap,
            )
        }) {
            self.record_join_bundle_send_failure(&JoinBundleSendFailure::Local(error.into()));
        }
        self.join_bundle_sends.finish_run(&work.key);
    }

    pub fn drain_join_bundle_sends_against_configured_relay(&self) {
        let Some(now_unix_ms) = facets_clock_entropy::positive_unix_time_ms() else {
            return;
        };
        if !self.join_bundle_sends_due(now_unix_ms) {
            return;
        }
        match self.host.configured_cloud_relay_config_for_sync_context() {
            Ok(configured) => self.drain_join_bundle_sends(&ConfiguredJoinBundlePartUpload {
                configured,
                host: self.host,
            }),
            Err(diagnostic_discard_error) => {
                let diagnostic_discard_step =
                    crate::RuntimeDiagnosticErrorClass::SPACES_JOIN_RELAY_CONFIG;
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_step,
                    false,
                );
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_error.diagnostic_class(),
                    false,
                );
                for work in self.claim_due_join_bundle_sends(now_unix_ms) {
                    self.settle_join_bundle_send(
                        &work,
                        &Err(JoinBundleSendFailure::Relay(
                            RelayClientError::InvalidConfig,
                        )),
                        now_unix_ms,
                    );
                }
            }
        }
    }

    pub fn drain_join_bundle_sends(&self, uploader: &impl JoinBundlePartUpload) {
        let Some(now_unix_ms) = facets_clock_entropy::positive_unix_time_ms() else {
            return;
        };
        self.request_due_epoch_publications(now_unix_ms);
        for work in self.claim_due_join_bundle_sends(now_unix_ms) {
            let outcome = self.send_join_bundles(&work, uploader);
            if let Err(failure) = &outcome {
                self.record_join_bundle_send_failure(failure);
            }
            let finished_unix_ms = facets_clock_entropy::positive_unix_time_ms()
                .unwrap_or(now_unix_ms)
                .max(now_unix_ms);
            self.settle_join_bundle_send(&work, &outcome, finished_unix_ms);
        }
    }
    fn send_join_bundles(
        &self,
        work: &JoinBundleSendWork,
        uploader: &impl JoinBundlePartUpload,
    ) -> Result<JoinBundleSendEnd, JoinBundleSendFailure> {
        let unfinished_at_target = match self.listed_join_bundle_publication(&work.key, uploader)? {
            ListedJoinBundlePublication::Ended(end) => return Ok(end),
            ListedJoinBundlePublication::Missing {
                unfinished_at_target,
            } => unfinished_at_target,
        };
        let context = self.join_bundle_send_context(work, uploader)?;
        self.clear_own_unfinished_join_bundle_parts(&work.key, &unfinished_at_target, uploader)?;
        let sends = &self.join_bundle_sends;
        let total = u64::try_from(context.entries.len()).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: facets_store::StoreNumericField::SpacesJoinBundleSendSendJoinBundlesCheckContextEntriesLen, prior_cause: None })?;
        sends.record_progress(&work.key, 0, total);
        let uploaded = JoinBundleUploadedParts::default();
        let next_index = AtomicUsize::new(0);
        let next_entry = || {
            context
                .entries
                .get(next_index.fetch_add(1, Ordering::AcqRel))
        };
        let sent_entries = AtomicU64::new(0);
        if let Some(JoinBundleEntrySource::Structure) = context.entries.first() {
            match self.send_join_bundle_group(
                &work.key,
                &context,
                &next_entry,
                uploader,
                &uploaded,
            )? {
                JoinBundleGroupSend::Delivered(sent) => {
                    sent_entries.store(sent, Ordering::Release);
                    sends.record_progress(&work.key, sent, total);
                }
                JoinBundleGroupSend::Ended(end) => return Ok(end),
            }
        }
        let abort = AtomicBool::new(false);
        let ended = Mutex::new(None::<JoinBundleSendEnd>);
        let failure = Mutex::new(None::<JoinBundleSendFailure>);
        std::thread::scope(|scope| {
            for _ in 0..JOIN_BUNDLE_SEND_WORKERS.min(context.entries.len()) {
                scope.spawn(|| loop {
                    if abort.load(Ordering::Acquire) {
                        return;
                    }
                    if self.host.sync_egress_stopped() {
                        abort.store(true, Ordering::Release);
                        failure
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .get_or_insert(JoinBundleSendFailure::SpaceSyncHalted);
                        return;
                    }
                    match self.send_join_bundle_group(
                        &work.key,
                        &context,
                        &next_entry,
                        uploader,
                        &uploaded,
                    ) {
                        Ok(JoinBundleGroupSend::Delivered(0)) => return,
                        Ok(JoinBundleGroupSend::Delivered(count)) => {
                            let sent = sent_entries.fetch_add(count, Ordering::AcqRel) + count;
                            sends.record_progress(&work.key, sent, total);
                        }
                        Ok(JoinBundleGroupSend::Ended(end)) => {
                            ended
                                .lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .get_or_insert(end);
                            abort.store(true, Ordering::Release);
                            return;
                        }
                        Err(error) => {
                            abort.store(true, Ordering::Release);
                            failure
                                .lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .get_or_insert(error);
                            return;
                        }
                    }
                });
            }
        });
        if let Some(error) = failure.into_inner().unwrap_or_else(PoisonError::into_inner) {
            return Err(error);
        }
        if let Some(end) = ended.into_inner().unwrap_or_else(PoisonError::into_inner) {
            return Ok(end);
        }
        self.complete_join_bundle_publication(&work.key, &context, uploader, uploaded)
    }

    fn listed_join_bundle_publication(
        &self,
        key: &JoinBundleSendKey,
        uploader: &impl JoinBundlePartUpload,
    ) -> Result<ListedJoinBundlePublication, JoinBundleSendFailure> {
        let grant = match self.host.authorized_space_grant_for_space(&key.space_id) {
            Ok(grant) => grant,
            Err(error) if is_terminal_space_access_error(&error) => {
                return Ok(ListedJoinBundlePublication::Ended(
                    JoinBundleSendEnd::PublisherIneligible,
                ));
            }
            Err(error) => return Err(error.into()),
        };
        let newest_epoch = match self
            .join_bundle_seal_epoch_for(&grant.scope_id, &grant.participant_id)?
        {
            JoinBundleSealing::At(seal_epoch) => seal_epoch,
            JoinBundleSealing::Ended(end) => return Ok(ListedJoinBundlePublication::Ended(end)),
        };
        let mut unfinished_at_target = Vec::new();
        for epoch in (key.target_epoch..=newest_epoch.max(key.target_epoch)).rev() {
            let listed = uploader
                .list_parts(&key.space_id, epoch)
                .map_err(JoinBundleSendFailure::Relay)?;
            if listed.iter().any(|part| part.complete) {
                return Ok(ListedJoinBundlePublication::Ended(
                    JoinBundleSendEnd::Fulfilled,
                ));
            }
            if epoch == key.target_epoch {
                unfinished_at_target = listed;
            }
        }
        Ok(ListedJoinBundlePublication::Missing {
            unfinished_at_target,
        })
    }

    fn clear_own_unfinished_join_bundle_parts(
        &self,
        key: &JoinBundleSendKey,
        unfinished_at_target: &[SpaceAdmissionDocumentPartListing],
        uploader: &impl JoinBundlePartUpload,
    ) -> Result<(), JoinBundleSendFailure> {
        for page in
            unfinished_at_target.chunks(facets_sync::RELAY_ADMISSION_DOCUMENT_PART_LIST_PAGE_SIZE)
        {
            uploader
                .delete_own_unfinished_parts(
                    &key.space_id,
                    key.target_epoch,
                    page.iter()
                        .map(SpaceAdmissionDocumentPartListing::digest)
                        .collect(),
                )
                .map_err(JoinBundleSendFailure::Relay)?;
        }
        Ok(())
    }

    fn complete_join_bundle_publication(
        &self,
        key: &JoinBundleSendKey,
        context: &JoinBundleSendContext,
        uploader: &impl JoinBundlePartUpload,
        uploaded: JoinBundleUploadedParts,
    ) -> Result<JoinBundleSendEnd, JoinBundleSendFailure> {
        let JoinBundleUploadedPartSet { digests, smallest } = uploaded
            .0
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        let smallest = smallest.ok_or(StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::Direct,
        })?;
        if let JoinBundleSealing::Ended(end) = self.join_bundle_seal_epoch(context)? {
            return Ok(end);
        }
        uploader
            .upload_parts(
                &key.space_id,
                &SpaceAdmissionDocumentPartsUploadRequest {
                    target_epoch: key.target_epoch,
                    parts: vec![smallest],
                    completes_publication: Some(SpaceAdmissionDocumentPublicationCompletion {
                        parts: digests.into_iter().collect(),
                        covers: SpaceAdmissionDocumentPublicationCoverage {
                            native_relay_sequence: context
                                .structure
                                .native_accepted_cursor_sequence,
                            document_relay_sequence: context.structure.document_receive_cursor,
                        },
                    }),
                },
            )
            .map_err(JoinBundleSendFailure::Relay)?;
        Ok(JoinBundleSendEnd::Fulfilled)
    }

    fn record_join_bundle_send_failure(&self, failure: &JoinBundleSendFailure) {
        match failure {
            JoinBundleSendFailure::Local(error) => self.diagnostics.record_runtime_local_failure(
                "join-bundle-send",
                crate::RuntimeDiagnosticStage::JOIN_BUNDLE_SEND,
                {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::JOIN_BUNDLE_SEND,
                        error,
                    );
                    error.diagnostic_class()
                },
                true,
            ),
            JoinBundleSendFailure::Relay(error) => self.host.record_runtime_relay_failure(
                "join-bundle-send",
                crate::RuntimeDiagnosticStage::JOIN_BUNDLE_SEND,
                error,
            ),
            JoinBundleSendFailure::HeldBehindMembershipChange => {
                self.diagnostics.record_runtime_local_failure(
                    "join-bundle-send",
                    crate::RuntimeDiagnosticStage::JOIN_BUNDLE_SEND,
                    crate::RuntimeDiagnosticErrorClass::JOIN_BUNDLE_SEND_HELD_BEHIND_MEMBERSHIP,
                    true,
                )
            }
            JoinBundleSendFailure::AwaitingCompleteSpace => {
                self.diagnostics.record_runtime_local_failure(
                    "join-bundle-send",
                    crate::RuntimeDiagnosticStage::JOIN_BUNDLE_SEND,
                    crate::RuntimeDiagnosticErrorClass::JOIN_BUNDLE_SEND_AWAITING_COMPLETE_SPACE,
                    true,
                )
            }
            JoinBundleSendFailure::SpaceSyncHalted => {}
        }
    }

    fn record_join_bundle_send_lane_state(
        &self,
        space_id: &facets_sync::SpaceId,
        status: &'static str,
        document_count: Option<u64>,
    ) {
        self.diagnostics.record_runtime_document_lane_state(
            space_id,
            crate::diagnostics::RuntimeDocumentLaneDiagnostic {
                message_code: "join-bundle-send",
                status,
                error_category: None,
                expected_part_count: None,
                authored_part_count: None,
                receipted_part_count: None,
                fetched_count: None,
                applied_count: None,
                denied_count: None,
                document_count,
                outbox_count: None,
                opaque_update_count: None,
                mutation_ledger_count: None,
                search_projection_count: None,
            },
        );
    }

    fn join_bundle_send_context(
        &self,
        work: &JoinBundleSendWork,
        uploader: &impl JoinBundlePartUpload,
    ) -> Result<JoinBundleSendContext, JoinBundleSendFailure> {
        let grant = self
            .host
            .authorized_space_grant_for_space(&work.key.space_id)?;
        let (binding, _) = self
            .host
            .space_grant_authority_context()
            .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: reason.into(),
            })?;
        let scope_id = grant.scope_id;
        if self.join_bundle_whole_space_unread(
            work,
            &scope_id,
            &grant.participant_id,
            &grant.stream_id,
            uploader,
        )? {
            return Err(JoinBundleSendFailure::AwaitingCompleteSpace);
        }
        let structure =
            self.join_bundle_confirmed_structure(&binding.vault_id, &work.key.space_id)?;
        let documents = structure
            .bindings
            .iter()
            .map(|binding| binding.stream_id.clone())
            .collect::<BTreeSet<_>>();
        let entries = [
            JoinBundleEntrySource::Structure,
            JoinBundleEntrySource::FilesTree,
            JoinBundleEntrySource::Ydoc(facets_store::space_operational_stream_id(
                &work.key.space_id,
            )),
        ]
        .into_iter()
        .chain(documents.into_iter().map(JoinBundleEntrySource::Ydoc))
        .collect();
        Ok(JoinBundleSendContext {
            scope_id,
            participant_id: grant.participant_id,
            sealer: Mutex::new(None),
            structure,
            entries,
        })
    }

    fn join_bundle_whole_space_unread(
        &self,
        work: &JoinBundleSendWork,
        scope_id: &facets_sync::ScopeId,
        participant_id: &str,
        native_lane_id: &str,
        uploader: &impl JoinBundlePartUpload,
    ) -> Result<bool, JoinBundleSendFailure> {
        if self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_document_join_install(&work.key.space_id)?
            .is_some()
        {
            return Ok(true);
        }
        if let JoinBundleSealing::Ended(_) =
            self.join_bundle_seal_epoch_for(scope_id, participant_id)?
        {
            return Ok(false);
        }
        let document_lane_id = facets_sync::space_document_lane_stream_id(&work.key.space_id);
        let lane_heads = match work.lane_heads {
            Some(lane_heads) => lane_heads,
            None => {
                let lane_heads = uploader
                    .lane_heads(scope_id, native_lane_id, &document_lane_id)
                    .map_err(JoinBundleSendFailure::Relay)?;
                self.join_bundle_sends
                    .record_lane_heads(&work.key, lane_heads);
                lane_heads
            }
        };
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        Ok(
            frozen_head_lane_cursor(store.as_mut(), scope_id, native_lane_id)?
                < lane_heads.native_relay_sequence
                || first_frozen_head_ahead(
                    store.as_mut(),
                    scope_id,
                    &[facets_sync::ScopeFrozenRelayHead {
                        stream_id: document_lane_id.clone(),
                        relay_sequence: lane_heads.document_relay_sequence,
                    }],
                )?
                .is_some()
                || store.document_lane_holds_whole_group_before_epoch(
                    scope_id,
                    &document_lane_id,
                    work.key.target_epoch,
                )?,
        )
    }

    fn join_bundle_entry_state(
        &self,
        key: &JoinBundleSendKey,
        context: &JoinBundleSendContext,
        entry: &JoinBundleEntrySource,
        seal_epoch: u64,
    ) -> Result<Vec<u8>, JoinBundleSendFailure> {
        match entry {
            JoinBundleEntrySource::Structure => {
                Ok(self.join_bundle_structure_state(&context.structure, seal_epoch)?)
            }
            JoinBundleEntrySource::FilesTree => Ok(self
                .host
                .join_bundle_files_tree_state(&key.space_id)
                .map_err(|error| self.host.spaces_files_runtime_error_to_store_access(error))?),
            JoinBundleEntrySource::Ydoc(stream_id) => {
                let history = self
                    .store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                    .load_confirmed_local_updates(&context.scope_id, stream_id)?;
                Ok(
                    facets_store::verified_ydoc_full_state(&history).inspect_err(|error| {
                        self.diagnostics.record_store_error_causes(
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            error,
                        );
                    })?,
                )
            }
        }
    }

    fn join_bundle_seal_epoch(
        &self,
        context: &JoinBundleSendContext,
    ) -> Result<JoinBundleSealing, JoinBundleSendFailure> {
        self.join_bundle_seal_epoch_for(&context.scope_id, &context.participant_id)
    }

    fn join_bundle_seal_epoch_for(
        &self,
        scope_id: &facets_sync::ScopeId,
        participant_id: &str,
    ) -> Result<JoinBundleSealing, JoinBundleSendFailure> {
        let authority = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            if store.space_membership_change_holds_sends(scope_id)? {
                return Err(JoinBundleSendFailure::HeldBehindMembershipChange);
            }
            store
                .load_sync_authority_state(scope_id, facets_sync::SPACE_AUTHORITY_STREAM_ID).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })?
                .ok_or(StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct })?
                .authority
        };
        let seal_epoch = authority.accepted_epoch;
        let may_publish = authority.participants.iter().any(|participant| {
            participant.participant_id == participant_id
                && MembershipLifecycle::sync_participant_could_publish_at_epoch(
                    participant,
                    seal_epoch,
                )
        });
        if !may_publish {
            return Ok(JoinBundleSealing::Ended(
                JoinBundleSendEnd::PublisherIneligible,
            ));
        }
        Ok(JoinBundleSealing::At(seal_epoch))
    }

    fn join_bundle_sealer_at(
        &self,
        key: &JoinBundleSendKey,
        context: &JoinBundleSendContext,
        seal_epoch: u64,
    ) -> Result<Arc<facets_runtime_foundation::JoinBundleSealer>, JoinBundleSendFailure> {
        let cached = context
            .sealer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(sealer) = cached.filter(|sealer| sealer.seal_epoch() == seal_epoch) {
            return Ok(sealer);
        }
        let grant = self.host.authorized_space_grant_for_space(&key.space_id)?;
        let (binding, current_device_binding_id) = self
            .host
            .space_grant_authority_context()
            .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: reason.into(),
            })?;
        let (_, signer) = self.host.load_local_device_authority_signer(
            &binding.account_id,
            &current_device_binding_id,
            &grant.scope_id,
            self.authority.state(),
        )?;
        let sealer = Arc::new(self.host.join_bundle_sealer(&grant, seal_epoch, signer)?);
        *context
            .sealer
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(sealer.clone());
        Ok(sealer)
    }

    fn send_join_bundle_group<'c>(
        &self,
        key: &JoinBundleSendKey,
        context: &'c JoinBundleSendContext,
        next_entry: &impl Fn() -> Option<&'c JoinBundleEntrySource>,
        uploader: &impl JoinBundlePartUpload,
        uploaded: &JoinBundleUploadedParts,
    ) -> Result<JoinBundleGroupSend, JoinBundleSendFailure> {
        const PARTS_PER_REQUEST: usize =
            facets_sync::RELAY_MAX_ADMISSION_DOCUMENT_PARTS_PER_REQUEST;
        let mut group = Vec::new();
        'seal: loop {
            let seal_epoch = match self.join_bundle_seal_epoch(context)? {
                JoinBundleSealing::At(seal_epoch) => seal_epoch,
                JoinBundleSealing::Ended(end) => return Ok(JoinBundleGroupSend::Ended(end)),
            };
            let sealer = self.join_bundle_sealer_at(key, context, seal_epoch)?;
            let seal = |entry: &JoinBundleEntrySource| {
                let full_state = self.join_bundle_entry_state(key, context, entry, seal_epoch)?;
                Ok::<_, JoinBundleSendFailure>(
                    sealer
                        .seal_encoded_parts(&entry.entry_stream_id(&key.space_id), full_state)
                        .inspect_err(|error| {
                            self.diagnostics.record_store_error_causes(
                                facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                error,
                            );
                        })?
                        .into_iter()
                        .map(|sealed_part| SpaceAdmissionDocumentPart { sealed_part }),
                )
            };
            let mut parts = Vec::new();
            for &entry in &group {
                parts.extend(seal(entry)?);
            }
            while parts.len() < PARTS_PER_REQUEST {
                let Some(entry) = next_entry() else { break };
                parts.extend(seal(entry)?);
                group.push(entry);
            }
            for batch in parts.chunks(PARTS_PER_REQUEST) {
                if !matches!(
                    self.join_bundle_seal_epoch(context)?,
                    JoinBundleSealing::At(current) if current == seal_epoch
                ) {
                    continue 'seal;
                }
                uploader
                    .upload_parts(
                        &key.space_id,
                        &SpaceAdmissionDocumentPartsUploadRequest {
                            target_epoch: key.target_epoch,
                            parts: batch.to_vec(),
                            completes_publication: None,
                        },
                    )
                    .map_err(JoinBundleSendFailure::Relay)?;
            }
            uploaded.record_uploaded_batch(&parts);
            return Ok(JoinBundleGroupSend::Delivered(group.len() as u64));
        }
    }
}

pub(crate) use facets_runtime_foundation::runtime_foundation::spaces_join_bundle_send_contracts::{
    JoinBundleLaneHeads, JoinBundleSendKey, JoinBundleSendRequestOutcome,
    RuntimeJoinBundleSendActivity,
};
