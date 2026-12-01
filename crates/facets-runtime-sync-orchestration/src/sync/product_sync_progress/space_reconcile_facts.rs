use super::space_reconcile::{SpaceReconcileReport, SpaceSyncStepKind};
use super::{RuntimeSyncConfig, SyncProgressCoordinator};
use crate::diagnostics::RuntimeOperationErrorDiagnostic;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::sync::membership_authority_catchup::MembershipSyncProgressGrantFact;
use crate::sync::protocol_cycle::LaneExchangePlan;
use crate::RuntimeSyncStartError;
use facets_store::{ScopedSyncWorkObservation, StoreError, SyncWorkItemObservation};

pub(super) struct SpaceSyncFacts {
    pub(super) grant: MembershipSyncProgressGrantFact,
    pub(super) observed_grant: SpaceSyncGrant,
    pub(super) authority_transition_pending: bool,
    pub(super) work: ScopedSyncWorkObservation,
    pub(super) document_ordinary: Option<SyncWorkItemObservation>,
    pub(super) pre_admitted_invite_expiry_pending: bool,
    pub(super) document_route_initialization_pending: bool,
    pub(super) space_closing: bool,
    pub(super) first_control_awaits_delivery: bool,
    pub(super) document_join_install_attempt_unix_ms: Option<u64>,
}

fn due(work: Option<SyncWorkItemObservation>, now_unix_ms: u64) -> bool {
    work.is_some_and(|work| work.is_due(now_unix_ms))
}

impl SpaceSyncFacts {
    pub(super) fn native_lane_plan(&self) -> LaneExchangePlan {
        LaneExchangePlan {
            initialize_document_route: self.document_route_initialization_pending,
            send: !self.document_route_initialization_pending,
        }
    }

    pub(super) fn membership_change_due(&self, now_unix_ms: u64) -> bool {
        due(self.work.membership_reconciliation, now_unix_ms)
    }

    pub(super) fn invite_upload_due(&self, now_unix_ms: u64) -> bool {
        due(self.work.invite_upload, now_unix_ms)
    }

    pub(super) fn invite_admission_due(&self, now_unix_ms: u64) -> bool {
        due(self.work.invite_admission, now_unix_ms)
    }

    pub(super) fn join_bundle_install_due(&self, now_unix_ms: u64) -> bool {
        self.document_join_install_attempt_unix_ms
            .is_some_and(|attempt_unix_ms| attempt_unix_ms <= now_unix_ms)
    }

    pub(super) fn native_send_due(&self, now_unix_ms: u64) -> bool {
        due(self.work.control, now_unix_ms) || due(self.work.ordinary, now_unix_ms)
    }

    pub(super) fn first_control_waits(&self, now_unix_ms: u64) -> bool {
        self.first_control_awaits_delivery && !due(self.work.control, now_unix_ms)
    }

    pub(super) fn document_send_due(&self, now_unix_ms: u64) -> bool {
        due(self.document_ordinary, now_unix_ms)
    }
}

enum SpaceFactsError {
    StoreUnavailable,
    Invariant(RuntimeOperationErrorDiagnostic),
}

fn start_error(
    stage: crate::RuntimeDiagnosticStage,
    error: RuntimeSyncStartError,
) -> SpaceFactsError {
    match error {
        RuntimeSyncStartError::LocalStoreNotOpen { .. } => SpaceFactsError::StoreUnavailable,
        error => SpaceFactsError::Invariant(RuntimeOperationErrorDiagnostic::sync_progress(
            stage,
            crate::runtime_sync_start_error_class(&error),
            false,
        )),
    }
}

fn store_error(stage: crate::RuntimeDiagnosticStage, error: StoreError) -> SpaceFactsError {
    match error {
        StoreError::StoreUnavailable { .. } | StoreError::StoreMissing => {
            SpaceFactsError::StoreUnavailable
        }
        error => {
            SpaceFactsError::Invariant(RuntimeOperationErrorDiagnostic::from_sync_store_failure(
                stage,
                &crate::RuntimeStoreAccessError::Store(error),
            ))
        }
    }
}

impl<'a, H: crate::sync::CourierServiceRuntimeHost> SyncProgressCoordinator<'a, H> {
    pub(super) fn read_space_facts(
        &self,
        report: &mut SpaceReconcileReport,
        membership: &RuntimeSyncConfig,
        now_unix_ms: u64,
    ) -> Option<SpaceSyncFacts> {
        match self.space_facts(membership, now_unix_ms) {
            Ok(facts) => Some(facts),
            Err(error) => {
                self.record_space_facts_failure(error);
                report.ran.push(SpaceSyncStepKind::SpaceFacts);
                report.waits.push(super::space_reconcile::SpaceSyncWait {
                    step: SpaceSyncStepKind::SpaceFacts,
                    wake: facets_sync::Wake::Retry,
                });
                None
            }
        }
    }

    fn record_space_facts_failure(&self, error: SpaceFactsError) {
        let diagnostic = match error {
            SpaceFactsError::StoreUnavailable => {
                crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                    crate::RuntimeDiagnosticStage::CANONICAL_OBSERVATION,
                    crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_STORE_UNAVAILABLE,
                    true,
                )
            }
            SpaceFactsError::Invariant(diagnostic) => diagnostic,
        };
        self.runtime
            .diagnostics
            .record_runtime_operation_error(diagnostic);
    }

    fn space_facts(
        &self,
        membership: &RuntimeSyncConfig,
        now_unix_ms: u64,
    ) -> Result<SpaceSyncFacts, SpaceFactsError> {
        let observed = self
            .runtime
            .host
            .observe_sync_progress_membership(&membership.scope_id, &membership.stream_id)
            .map_err(|error| {
                start_error(
                    crate::RuntimeDiagnosticStage::CANONICAL_MEMBERSHIP_OBSERVATION,
                    error,
                )
            })?;
        let space_id = observed.space_id;
        if observed.grant == MembershipSyncProgressGrantFact::Removed {
            return Ok(SpaceSyncFacts {
                grant: observed.grant,
                observed_grant: observed.observed_grant,
                authority_transition_pending: false,
                work: ScopedSyncWorkObservation::default(),
                document_ordinary: None,
                pre_admitted_invite_expiry_pending: false,
                document_route_initialization_pending: false,
                space_closing: false,
                first_control_awaits_delivery: false,
                document_join_install_attempt_unix_ms: None,
            });
        }
        let document_lane_id =
            facets_runtime_foundation::runtime_foundation::project_document_contracts::space_document_lane_id(&space_id);
        let (
            work,
            document_ordinary,
            document_route_initialization_pending,
            space_closing,
            first_control_awaits_delivery,
        ) = {
            let mut store = self
                .runtime
                .store
                .main_store_handle_lock()
                .map_err(|error| {
                    self.runtime
                        .diagnostics
                        .record_runtime_operation_error(error.diagnostic());
                    SpaceFactsError::StoreUnavailable
                })?;
            let work = store
                .observe_scoped_sync_work(
                    &membership.scope_id,
                    &membership.stream_id,
                    &document_lane_id,
                    &space_id,
                    now_unix_ms,
                )
                .map_err(|error| {
                    store_error(crate::RuntimeDiagnosticStage::CANONICAL_DURABLE_WORK, error)
                })?;
            let document_ordinary = work.document_ordinary;
            let route_pending = membership.stream_id == facets_sync::SPACE_AUTHORITY_STREAM_ID
                && store
                    .load_document_route_cursor(&membership.scope_id, &document_lane_id)
                    .map_err(|error| {
                        store_error(
                            crate::RuntimeDiagnosticStage::CANONICAL_DOCUMENT_ROUTE,
                            error,
                        )
                    })?
                    .is_none();
            let space_closing = store
                .list_space_membership_reconciliation_jobs(&space_id)
                .map_err(|error| {
                    store_error(crate::RuntimeDiagnosticStage::CANONICAL_DURABLE_WORK, error)
                })?
                .iter()
                .any(|job| {
                    job.operation
                        == facets_store::SpaceMembershipReconciliationOperation::CloseSpace
                });
            let first_control_awaits_delivery = store
                .load_sync_outbox_stream_state(&membership.scope_id, &membership.stream_id)
                .map_err(|error| {
                    store_error(crate::RuntimeDiagnosticStage::CANONICAL_DURABLE_WORK, error)
                })?
                .first_control_awaits_delivery();
            (
                work,
                document_ordinary,
                route_pending,
                space_closing,
                first_control_awaits_delivery,
            )
        };
        let mut facts = SpaceSyncFacts {
            grant: observed.grant,
            observed_grant: observed.observed_grant,
            authority_transition_pending: observed.authority_transition_pending,
            work,
            document_ordinary,
            pre_admitted_invite_expiry_pending: false,
            document_route_initialization_pending,
            space_closing,
            first_control_awaits_delivery,
            document_join_install_attempt_unix_ms: None,
        };
        if observed.grant != MembershipSyncProgressGrantFact::Active
            || membership.stream_id != facets_sync::SPACE_AUTHORITY_STREAM_ID
        {
            return Ok(facts);
        }
        let host = &self.runtime.host;
        facts.pre_admitted_invite_expiry_pending = host
            .pre_admitted_invite_expiry_removal_pending(&space_id, now_unix_ms)
            .map_err(|error| {
                start_error(
                    crate::RuntimeDiagnosticStage::CANONICAL_ADMISSION_WORK,
                    RuntimeSyncStartError::from(error),
                )
            })?;
        facts.document_join_install_attempt_unix_ms = host
            .document_join_install_attempt_unix_ms(&space_id, now_unix_ms)
            .map_err(|error| {
                start_error(
                    crate::RuntimeDiagnosticStage::CANONICAL_DOCUMENT_BASELINE_WORK,
                    RuntimeSyncStartError::from(error),
                )
            })?;
        Ok(facts)
    }
}
