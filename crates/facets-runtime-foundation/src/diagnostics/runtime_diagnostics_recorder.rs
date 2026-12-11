use super::{
    MeasurementOutcome, RuntimeAdmissionTimingDiagnostic, RuntimeAdmissionTimingStage,
    RuntimeDiagnosticErrorClass, RuntimeDiagnosticStage, RuntimeDiagnosticsHandle,
    RuntimeDocumentLaneDiagnostic, RuntimeOperationErrorDiagnostic,
    RuntimeOperationTransitionDiagnostic, RuntimeOutboxPublishDiagnostic,
    RuntimeStoreErrorDiagnostic, RuntimeSyncPassSummaryDiagnostic,
};
use std::{collections::BTreeMap, sync::Mutex};

#[derive(Default)]
pub struct RuntimeDiagnosticsRecorder {
    runtime_diagnostics: Mutex<Option<RuntimeDiagnosticsHandle>>,
    admission_timing_states: Mutex<BTreeMap<String, RuntimeAdmissionTimingState>>,
    document_lane_diagnostic_states:
        Mutex<BTreeMap<(String, &'static str), RuntimeDocumentLaneDiagnostic>>,
}

pub(crate) struct RuntimeAdmissionTimingState {
    started: std::time::Instant,
    preparation_ms: Option<u64>,
    settlement_ms: Option<u64>,
    accepted_ms: Option<u64>,
    reserve_ms: Option<u64>,
    author_seal_ms: Option<u64>,
    preflight_ms: Option<u64>,
}

#[must_use]
pub struct RuntimeAdmissionTimingLease<'a> {
    runtime: &'a RuntimeDiagnosticsRecorder,
    invite_id: &'a str,
}

impl RuntimeAdmissionTimingLease<'_> {
    pub fn discard(self) {
        self.runtime
            .admission_timing_states
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(self.invite_id);
    }
}

impl Drop for RuntimeAdmissionTimingLease<'_> {
    fn drop(&mut self) {
        self.runtime.emit_runtime_admission_timing(
            self.invite_id,
            0,
            if std::thread::panicking() {
                MeasurementOutcome::Cancelled
            } else {
                MeasurementOutcome::Failed
            },
        );
    }
}

pub struct RuntimeAdmissionStageLease<'a> {
    runtime: &'a RuntimeDiagnosticsRecorder,
    invite_id: &'a str,
    stage: RuntimeAdmissionTimingStage,
    started: Option<std::time::Instant>,
}

impl Drop for RuntimeAdmissionStageLease<'_> {
    fn drop(&mut self) {
        if let Some(started) = self.started {
            self.runtime.record_runtime_admission_timing_stage(
                self.invite_id,
                self.stage,
                started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64,
            );
        }
    }
}

fn update_document_lane_diagnostic_state(
    states: &mut std::collections::BTreeMap<(String, &'static str), RuntimeDocumentLaneDiagnostic>,
    key: &(String, &'static str),
    event: &RuntimeDocumentLaneDiagnostic,
) -> bool {
    if states.get(key) == Some(event) {
        return false;
    }
    states.insert(key.clone(), event.clone());
    true
}

impl RuntimeDiagnosticsRecorder {
    #[cfg(any(test, feature = "test-support"))]
    pub fn admission_timing_active_for_test(&self, invite_id: &str) -> bool {
        self.admission_timing_states
            .lock()
            .expect("admission timing should lock")
            .contains_key(invite_id)
    }

    pub fn store_runtime_diagnostics_sink(&self, sink: RuntimeDiagnosticsHandle) {
        let mut diagnostics = self
            .runtime_diagnostics
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *diagnostics = Some(sink);
        drop(diagnostics);
    }

    pub fn runtime_diagnostics_handle(&self) -> Option<RuntimeDiagnosticsHandle> {
        self.runtime_diagnostics
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn record_main_store_access_error_causes(
        &self,
        stage: RuntimeDiagnosticStage,
        error: &crate::bootstrap::main_store_access::MainStoreAccessError,
    ) {
        if let crate::bootstrap::main_store_access::MainStoreAccessError::OpenFailed(source) = error
        {
            self.record_store_error_causes(stage, source);
        }
    }
    pub fn record_store_error_causes(
        &self,
        stage: RuntimeDiagnosticStage,
        error: &facets_store::StoreError,
    ) {
        use facets_store::{
            StoreEnvelopeCause, StoreError, StoreInviteAdmissionCause, StoreSpaceAuthorityCause,
            StoreSyncGateCause, StoreUnavailableCause,
        };
        let context = crate::runtime_sync_store_error_class(error);
        match error {
            StoreError::InvalidEnvelope { cause }
                if !matches!(cause, StoreEnvelopeCause::Direct) =>
            {
                if let Some(source) = crate::runtime_store_envelope_source_cause(cause) {
                    self.record_runtime_local_cause(stage, context, source, false);
                } else {
                    self.record_runtime_local_failure(context.as_str(), stage, context, false);
                }
                if let StoreEnvelopeCause::SpaceStructureReplayValidation(source) = cause {
                    self.record_store_error_causes(stage, source);
                }
            }
            StoreError::InvalidSpaceAuthorityState { cause }
                if !matches!(cause, StoreSpaceAuthorityCause::Direct) =>
            {
                if let Some(source) = crate::runtime_store_space_authority_source_cause(cause) {
                    self.record_runtime_local_cause(stage, context, source, false);
                } else {
                    self.record_runtime_local_failure(context.as_str(), stage, context, false);
                }
                if let StoreSpaceAuthorityCause::DeviceGrantHistory(source)
                | StoreSpaceAuthorityCause::SnapshotSyncLink(source) = cause
                {
                    self.record_store_error_causes(stage, source);
                }
            }
            StoreError::InvalidInviteAdmissionState { cause } => match cause {
                StoreInviteAdmissionCause::Direct => {}
                StoreInviteAdmissionCause::PendingClaimHandles(source)
                | StoreInviteAdmissionCause::LoadedProvenance(source)
                | StoreInviteAdmissionCause::LoadedInvite(source)
                | StoreInviteAdmissionCause::ClaimedSummaryHandle(source)
                | StoreInviteAdmissionCause::LoadedRequest(source)
                | StoreInviteAdmissionCause::LoadedApproval(source) => {
                    self.record_runtime_local_cause(
                        stage,
                        context,
                        crate::invite_admission_error_class(source),
                        false,
                    );
                    self.record_invite_error_causes(stage, source);
                }
                StoreInviteAdmissionCause::PrunedKeyPackageHash(source)
                | StoreInviteAdmissionCause::PrunedAssertionHash(source) => {
                    self.record_runtime_local_cause(
                        stage,
                        context,
                        crate::runtime_sync_store_error_class(source),
                        false,
                    );
                    self.record_store_error_causes(stage, source);
                }
            },
            StoreError::SyncGateFailed { cause, .. } => match cause {
                StoreSyncGateCause::Direct => {}
                StoreSyncGateCause::DocumentReceiptShape(_) => {
                    self.record_runtime_local_failure(context.as_str(), stage, context, false)
                }
                StoreSyncGateCause::OutboxInsert { write, inspection } => {
                    self.record_runtime_local_cause(
                        stage,
                        context,
                        crate::runtime_sync_store_error_class(write),
                        false,
                    );
                    self.record_store_error_causes(stage, write);
                    if let Some(inspection) = inspection {
                        self.record_runtime_local_cause(
                            stage,
                            context,
                            crate::runtime_sync_store_error_class(inspection),
                            false,
                        );
                        self.record_store_error_causes(stage, inspection);
                    }
                }
            },
            StoreError::StoreUnavailable { cause, prior_cause } => {
                if !matches!(cause, StoreUnavailableCause::Direct) {
                    self.record_runtime_local_failure(context.as_str(), stage, context, false);
                }
                if let Some(prior) = prior_cause {
                    self.record_runtime_local_cause(
                        stage,
                        context,
                        crate::runtime_sync_store_error_class(prior),
                        false,
                    );
                    self.record_store_error_causes(stage, prior);
                }
            }
            StoreError::Sqlite(_, Some(prior))
            | StoreError::NumericRange {
                prior_cause: Some(prior),
                ..
            } => {
                self.record_runtime_local_cause(
                    stage,
                    context,
                    crate::runtime_sync_store_error_class(prior),
                    false,
                );
                self.record_store_error_causes(stage, prior);
            }
            _ => {}
        }
    }

    pub fn record_invite_error_causes(
        &self,
        stage: RuntimeDiagnosticStage,
        error: &facets_store::InviteAdmissionError,
    ) {
        use facets_store::{InviteAdminAuthorityCause, InviteAdmissionError, InviteInvalidCause};
        let context = crate::invite_admission_error_class(error);
        match error {
            InviteAdmissionError::Store(source) => self.record_store_error_causes(stage, source),
            InviteAdmissionError::InviteInvalid { cause }
                if !matches!(cause, InviteInvalidCause::Direct) =>
            {
                self.record_runtime_local_failure(context.as_str(), stage, context, false)
            }
            InviteAdmissionError::AdminAuthorityRequired {
                cause:
                    InviteAdminAuthorityCause::NewInviteSnapshot(source)
                    | InviteAdminAuthorityCause::NewDeviceApprovalSnapshot(source),
            } => {
                self.record_runtime_local_cause(
                    stage,
                    context,
                    crate::invite_admission_error_class(source),
                    false,
                );
                self.record_invite_error_causes(stage, source);
            }
            _ => {}
        }
    }

    pub fn record_store_access_error_causes(
        &self,
        stage: RuntimeDiagnosticStage,
        error: &crate::RuntimeStoreAccessError,
    ) {
        error.with_store_error(|source| self.record_store_error_causes(stage, source));
    }

    pub fn record_runtime_operation_error(&self, event: RuntimeOperationErrorDiagnostic) {
        if let Some(sink) = self.runtime_diagnostics_handle() {
            sink.record_runtime_operation_error(event);
        }
    }

    pub fn record_runtime_store_error(&self, event: RuntimeStoreErrorDiagnostic) {
        if let Some(sink) = self.runtime_diagnostics_handle() {
            sink.record_runtime_store_error(event);
        }
    }

    pub fn record_runtime_local_failure(
        &self,
        operation: &'static str,
        stage: RuntimeDiagnosticStage,
        error_class: RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) {
        self.record_runtime_operation_error(RuntimeOperationErrorDiagnostic::local_for_operation(
            operation,
            stage,
            error_class,
            retryable,
        ));
    }

    pub fn record_runtime_local_cause(
        &self,
        stage: RuntimeDiagnosticStage,
        context: RuntimeDiagnosticErrorClass,
        cause: RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) {
        self.record_runtime_local_failure(context.as_str(), stage, context, retryable);
        self.record_runtime_local_failure(context.as_str(), stage, cause, retryable);
    }

    pub fn record_runtime_operation_transition(&self, event: RuntimeOperationTransitionDiagnostic) {
        if let Some(sink) = self.runtime_diagnostics_handle() {
            sink.record_runtime_operation_transition(event);
        }
    }

    pub fn record_runtime_sync_transition(
        &self,
        stage: RuntimeDiagnosticStage,
        status: &'static str,
    ) {
        self.record_runtime_operation_transition(RuntimeOperationTransitionDiagnostic::stage(
            "sync-cycle",
            stage,
            status,
            "sync-scope",
        ));
    }

    pub fn record_runtime_sync_pass_summary(&self, event: RuntimeSyncPassSummaryDiagnostic) {
        if let Some(sink) = self.runtime_diagnostics_handle() {
            sink.record_runtime_sync_pass_summary(event);
        }
    }

    pub fn begin_runtime_admission_timing<'a>(
        &'a self,
        invite_id: &'a str,
    ) -> RuntimeAdmissionTimingLease<'a> {
        let lease = RuntimeAdmissionTimingLease {
            runtime: self,
            invite_id,
        };
        let mut states = self
            .admission_timing_states
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        states
            .entry(invite_id.to_string())
            .or_insert(RuntimeAdmissionTimingState {
                started: facets_clock_entropy::monotonic_now(),
                preparation_ms: None,
                settlement_ms: None,
                accepted_ms: None,
                reserve_ms: None,
                author_seal_ms: None,
                preflight_ms: None,
            });
        lease
    }

    pub(crate) fn record_runtime_admission_timing_stage(
        &self,
        invite_id: &str,
        stage: RuntimeAdmissionTimingStage,
        elapsed_ms: u64,
    ) {
        let Ok(mut states) = self.admission_timing_states.lock() else {
            return;
        };
        let Some(state) = states.get_mut(invite_id) else {
            return;
        };
        let slot = match stage {
            RuntimeAdmissionTimingStage::Reserve => &mut state.reserve_ms,
            RuntimeAdmissionTimingStage::AuthorSeal => &mut state.author_seal_ms,
            RuntimeAdmissionTimingStage::Preflight => &mut state.preflight_ms,
            RuntimeAdmissionTimingStage::Preparation => &mut state.preparation_ms,
            RuntimeAdmissionTimingStage::Settlement => &mut state.settlement_ms,
            RuntimeAdmissionTimingStage::Accepted => &mut state.accepted_ms,
        };
        *slot = Some(slot.unwrap_or_default().saturating_add(elapsed_ms));
    }

    pub fn admission_stage<'a>(
        &'a self,
        invite_id: &'a str,
        stage: RuntimeAdmissionTimingStage,
    ) -> RuntimeAdmissionStageLease<'a> {
        RuntimeAdmissionStageLease {
            runtime: self,
            invite_id,
            stage,
            started: Some(facets_clock_entropy::monotonic_now()),
        }
    }

    pub fn finish_runtime_admission_timing(&self, invite_id: &str, epoch: u64) {
        self.emit_runtime_admission_timing(invite_id, epoch, MeasurementOutcome::Success);
    }

    fn emit_runtime_admission_timing(
        &self,
        invite_id: &str,
        epoch: u64,
        outcome: MeasurementOutcome,
    ) {
        let state = self
            .admission_timing_states
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(invite_id);
        let Some(state) = state else {
            return;
        };
        let event = RuntimeAdmissionTimingDiagnostic {
            stage: "atomic-admission",
            epoch,
            elapsed_ms: state
                .started
                .elapsed()
                .as_millis()
                .min(u128::from(u64::MAX)) as u64,
            outcome,
            reserve_ms: state.reserve_ms,
            preparation_ms: state.preparation_ms,
            author_seal_ms: state.author_seal_ms,
            settlement_ms: state.settlement_ms,
            accepted_ms: state.accepted_ms,
            preflight_ms: state.preflight_ms,
        };
        if let Some(sink) = self.runtime_diagnostics_handle() {
            sink.record_runtime_admission_timing(event);
        }
    }

    pub fn measure_document_lane_replay_page<T>(
        &self,
        rows: usize,
        apply: impl FnOnce() -> T,
    ) -> T {
        let started = facets_clock_entropy::monotonic_now();
        let applied = apply();
        if let Some(sink) = self.runtime_diagnostics_handle() {
            sink.record_runtime_document_lane_replay_timing(rows as u64, started.elapsed());
        }
        applied
    }

    pub fn record_runtime_document_lane(&self, event: RuntimeDocumentLaneDiagnostic) {
        let sink = self.runtime_diagnostics_handle();
        if let Some(sink) = sink {
            sink.record_runtime_document_lane(event);
        }
    }

    pub fn record_runtime_outbox_publish(&self, event: RuntimeOutboxPublishDiagnostic) {
        let sink = self.runtime_diagnostics_handle();
        if let Some(sink) = sink {
            sink.record_runtime_outbox_publish(event);
        }
    }

    pub fn record_runtime_document_lane_state(
        &self,
        space_id: &facets_sync::SpaceId,
        event: RuntimeDocumentLaneDiagnostic,
    ) {
        let key = (space_id.to_string(), event.message_code);
        let should_record = match self.document_lane_diagnostic_states.lock() {
            Ok(mut states) => update_document_lane_diagnostic_state(&mut states, &key, &event),
            Err(poisoned) => {
                let should_record =
                    update_document_lane_diagnostic_state(&mut poisoned.into_inner(), &key, &event);
                self.document_lane_diagnostic_states.clear_poison();
                should_record
            }
        };
        if should_record {
            self.record_runtime_document_lane(event);
        }
    }

    pub fn clear_runtime_document_lane_states(&self) {
        match self.document_lane_diagnostic_states.lock() {
            Ok(mut states) => states.clear(),
            Err(poisoned) => {
                poisoned.into_inner().clear();
                self.document_lane_diagnostic_states.clear_poison();
            }
        }
    }

    pub fn record_runtime_openmls_application(
        &self,
        event: super::RuntimeOpenMlsApplicationDiagnostic,
    ) {
        if let Some(sink) = self.runtime_diagnostics_handle() {
            sink.record_runtime_openmls_application(event);
        }
    }
}
