use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

use futures_util::{stream, StreamExt};

use crate::diagnostics::RuntimeOperationErrorDiagnostic;
use crate::RuntimeStoreAccessError;
use crate::RuntimeSyncConfig;
use crate::RuntimeSyncStartError;
use crate::PRODUCT_SYNC_MAX_CONCURRENT_SCOPES;

use super::protocol_cycle::transient_retry_delay_ms;

const LANE_FULL_CHECK_ATTENTION_MS: u64 = 3_600_000;
pub use facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::{
    INVITE_UPLOAD_MAX_RELAY_CALLS_PER_ITEM, SYNC_PROGRESS_RETRY_ATTENTION_MS,
};
const MAX_IMMEDIATE_SYNC_CONTINUATIONS: u32 = 3;

pub(crate) const REMOVAL_PROOF_UNAVAILABLE_WINDOW_MS: u64 = 600_000;

#[path = "product_sync_progress/account_sealed_record_publication_step.rs"]
mod account_sealed_record_publication_step;
#[path = "product_sync_progress/detached_sync_work.rs"]
mod detached_sync_work;
#[path = "product_sync_progress/paid_space_billing_refresh.rs"]
mod paid_space_billing_refresh;
#[path = "product_sync_progress/space_reconcile.rs"]
mod space_reconcile;
#[path = "product_sync_progress/space_reconcile_facts.rs"]
mod space_reconcile_facts;
#[path = "product_sync_progress/space_reconcile_pass.rs"]
mod space_reconcile_pass;
#[path = "product_sync_progress/space_reconcile_wake.rs"]
mod space_reconcile_wake;
#[path = "product_sync_progress/space_storage_usage_refresh.rs"]
mod space_storage_usage_refresh;

pub use detached_sync_work::{
    DetachedSyncCompletion, DetachedSyncTask, DetachedSyncTasks, DetachedSyncWork, ProductSyncWake,
};
pub use space_reconcile::{
    LaneExchangeReport, SpaceReconcileReport, SpaceSyncStepKind, SpaceSyncWait, SpaceToReconcile,
};
pub use space_reconcile_pass::{
    AccountSyncWorkOutcome, AccountSyncWorkPlan, SpaceReconcileSpawner, SyncProgressPassReport,
};
pub(crate) use space_reconcile_wake::{
    ProductSyncAttentionState, SyncProgressReconstructibleAttention,
};
pub use space_reconcile_wake::{ProductSyncFollowUp, ProductSyncTransportOutcome};

pub use facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::{
    ConfiguredSyncProgressScopeSelection, DocumentLaneAdmissionPhase, RecoveryWallBudget,
    SpaceSyncStep, SyncProgressBudget, SyncProgressInviteTransport, SyncProgressProductTransport,
    SyncProgressTransportProvider,
};
pub use facets_runtime_foundation::SyncProgressExecutorHandoff;

pub struct SyncProgressCoordinator<'a, H: crate::sync::CourierServiceRuntimeHost> {
    runtime: crate::sync::RuntimeCourierService<'a, H>,
}

impl<'a, H: crate::sync::CourierServiceRuntimeHost> SyncProgressCoordinator<'a, H> {
    pub fn new(runtime: crate::sync::RuntimeCourierService<'a, H>) -> Self {
        Self { runtime }
    }

    pub(crate) fn document_lane_admission_phase(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<DocumentLaneAdmissionPhase, RuntimeStoreAccessError> {
        let facts = self.runtime.host.document_lane_admission_facts(space_id)?;
        Ok(classify_document_lane_admission(facts))
    }
}

pub fn classify_document_lane_admission(
    facts: facets_runtime_foundation::DocumentLaneAdmissionFacts,
) -> DocumentLaneAdmissionPhase {
    if facts.awaiting_read_model_materialization {
        return DocumentLaneAdmissionPhase::AwaitingNativeStructure;
    }
    DocumentLaneAdmissionPhase::Runnable
}

pub(crate) fn configured_product_grant_is_document_lane(
    grant: &crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
) -> bool {
    grant.stream_id == facets_runtime_foundation::runtime_foundation::project_document_contracts::space_document_lane_id(&grant.space_id)
}

pub fn record_sync_progress_fixed_cause(
    runtime: &(impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess + ?Sized),
    stage: crate::RuntimeDiagnosticStage,
    error_class: crate::RuntimeDiagnosticErrorClass,
    retryable: bool,
) {
    runtime.record_runtime_operation_error(RuntimeOperationErrorDiagnostic::sync_progress(
        stage,
        error_class,
        retryable,
    ));
}

pub fn record_sync_progress_store_cause(
    runtime: &(impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess + ?Sized),
    stage: crate::RuntimeDiagnosticStage,
    error: &facets_store::StoreError,
) {
    runtime.record_runtime_store_error_causes(stage, error);
    record_sync_progress_fixed_cause(
        runtime,
        stage,
        {
            runtime.record_runtime_store_error_causes(stage, error);
            crate::runtime_sync_store_error_class(error)
        },
        true,
    );
}

pub(crate) fn record_sync_progress_start_cause(
    runtime: &(impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess + ?Sized),
    stage: crate::RuntimeDiagnosticStage,
    error: &RuntimeSyncStartError,
) {
    record_sync_progress_fixed_cause(
        runtime,
        stage,
        crate::runtime_sync_start_error_class(error),
        true,
    );
}

pub(crate) fn record_configured_product_grant_inventory_failure(
    runtime: &(impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess + ?Sized),
    error: &RuntimeSyncStartError,
) {
    record_sync_progress_fixed_cause(
        runtime,
        crate::RuntimeDiagnosticStage::WORKSPACE_GRANT_UNAVAILABLE,
        error.diagnostic_class(),
        true,
    );
}

pub fn removal_proof_window_elapsed(now_unix_ms: u64, first_observed_unix_ms: Option<u64>) -> bool {
    first_observed_unix_ms.is_some_and(|first| {
        now_unix_ms.saturating_sub(first) >= REMOVAL_PROOF_UNAVAILABLE_WINDOW_MS
    })
}
