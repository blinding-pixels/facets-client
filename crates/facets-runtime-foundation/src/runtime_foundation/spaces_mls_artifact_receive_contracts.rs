use facets_sync::*;

pub struct AuthenticatedTerminalSelfRemovalCommit {
    scope_id: facets_sync::ScopeId,
    stream_id: String,
    removed_at_epoch: u64,
    closure_evidence: Option<facets_store::StoredSyncMlsProcessedCommitEvidence>,
    retired_by_own_device: bool,
}

impl AuthenticatedTerminalSelfRemovalCommit {
    pub fn removed_at_epoch(&self) -> u64 {
        self.removed_at_epoch
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum MlsArtifactCryptoError {
    Classified(crate::RuntimeDiagnosticErrorClass),
    WelcomeJoin(facets_crypto::EnvelopeCryptoError),
    WelcomeGroupReload(facets_crypto::EnvelopeCryptoError),
    WelcomeStreamExport(facets_crypto::EnvelopeCryptoError),
    WelcomeExporterMaterial(facets_crypto::EnvelopeCryptoError),
    ReceivedCommitMerge(facets_crypto::EnvelopeCryptoError),
    ReceivedCommitPreview(facets_crypto::EnvelopeCryptoError),
    ReceivedCommitValidate(facets_crypto::EnvelopeCryptoError),
    InstalledCommitPreview(facets_crypto::EnvelopeCryptoError),
    InstalledGroupLeaves(facets_crypto::EnvelopeCryptoError),
    MergedEpochGroupReload(facets_crypto::EnvelopeCryptoError),
    MergedEpochStreamExport(facets_crypto::EnvelopeCryptoError),
    MergedEpochExporterMaterial(facets_crypto::EnvelopeCryptoError),
    RemovalCommitValidate(facets_crypto::EnvelopeCryptoError),
    RemovalAuthorizationDenied,
}

impl std::fmt::Debug for MlsArtifactCryptoError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.as_str(), formatter)
    }
}

impl MlsArtifactCryptoError {
    pub fn as_str(&self) -> &'static str {
        self.diagnostic_class().as_str()
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::Classified(class) => *class,
            Self::RemovalAuthorizationDenied => crate::RuntimeDiagnosticErrorClass::OPENMLS_REMOVAL_APPLICATION_AUTHORIZATION_DENIED,
            Self::WelcomeJoin(error) => crate::EnvelopeFailureSite::MlsWelcomeJoin.class(crate::EnvelopeShapeFailureSite::MlsWelcomeJoinInvalidEnvelopeShape, None, error),
            Self::WelcomeGroupReload(error) => crate::EnvelopeFailureSite::MlsWelcomeGroupReload.class(crate::EnvelopeShapeFailureSite::MlsWelcomeGroupReloadInvalidEnvelopeShape, None, error),
            Self::WelcomeStreamExport(error) => crate::EnvelopeFailureSite::MlsWelcomeStreamExport.class(crate::EnvelopeShapeFailureSite::MlsWelcomeStreamExportInvalidEnvelopeShape, None, error),
            Self::WelcomeExporterMaterial(error) => crate::EnvelopeFailureSite::MlsWelcomeExporterMaterial.class(crate::EnvelopeShapeFailureSite::MlsWelcomeExporterMaterialInvalidEnvelopeShape, None, error),
            Self::ReceivedCommitMerge(error) => crate::EnvelopeFailureSite::MlsReceivedCommitMerge.class(crate::EnvelopeShapeFailureSite::MlsReceivedCommitMergeInvalidEnvelopeShape, None, error),
            Self::ReceivedCommitPreview(error) => crate::EnvelopeFailureSite::MlsReceivedCommitPreview.class(crate::EnvelopeShapeFailureSite::MlsReceivedCommitPreviewInvalidEnvelopeShape, None, error),
            Self::ReceivedCommitValidate(error) => crate::EnvelopeFailureSite::MlsReceivedCommitValidate.class(crate::EnvelopeShapeFailureSite::MlsReceivedCommitValidateInvalidEnvelopeShape, None, error),
            Self::InstalledCommitPreview(error) => crate::EnvelopeFailureSite::MlsInstalledCommitPreview.class(crate::EnvelopeShapeFailureSite::MlsInstalledCommitPreviewInvalidEnvelopeShape, None, error),
            Self::InstalledGroupLeaves(error) => crate::EnvelopeFailureSite::MlsInstalledGroupLeaves.class(crate::EnvelopeShapeFailureSite::MlsInstalledGroupLeavesInvalidEnvelopeShape, None, error),
            Self::MergedEpochGroupReload(error) => crate::EnvelopeFailureSite::MlsMergedEpochGroupReload.class(crate::EnvelopeShapeFailureSite::MlsMergedEpochGroupReloadInvalidEnvelopeShape, None, error),
            Self::MergedEpochStreamExport(error) => crate::EnvelopeFailureSite::MlsMergedEpochStreamExport.class(crate::EnvelopeShapeFailureSite::MlsMergedEpochStreamExportInvalidEnvelopeShape, None, error),
            Self::MergedEpochExporterMaterial(error) => crate::EnvelopeFailureSite::MlsMergedEpochExporterMaterial.class(crate::EnvelopeShapeFailureSite::MlsMergedEpochExporterMaterialInvalidEnvelopeShape, None, error),
            Self::RemovalCommitValidate(error) => crate::EnvelopeFailureSite::MlsRemovalCommitValidate.class(crate::EnvelopeShapeFailureSite::MlsRemovalCommitValidateInvalidEnvelopeShape, None, error),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MlsArtifactReceiveError {
    Store(crate::RuntimeStoreAccessError),
    Decode(crate::RuntimeDiagnosticErrorClass),
    Crypto(crate::MlsArtifactCryptoError),
    ClosureGate(crate::SyncGateRefusal),
    Relay {
        request: crate::RuntimeDiagnosticStage,
        error: RelayClientError,
    },
    RemovalCatchupPending,
    OwnStagedCommitSettling,
}

impl MlsArtifactReceiveError {
    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::Store(error) => crate::runtime_sync_access_error_class(error),
            Self::Decode(class) => *class,
            Self::Crypto(error) => error.diagnostic_class(),
            Self::ClosureGate(reason) => reason.diagnostic_class(),
            Self::Relay { .. } => crate::RuntimeDiagnosticErrorClass::RELAY_FAILED,
            Self::RemovalCatchupPending => {
                crate::RuntimeDiagnosticErrorClass::REMOVAL_CATCHUP_PENDING
            }
            Self::OwnStagedCommitSettling => {
                crate::RuntimeDiagnosticErrorClass::OWN_STAGED_COMMIT_SETTLING
            }
        }
    }

    pub fn into_mls_artifact_receive_sync_progress_handoff(
        self,
        runtime: &(impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess + ?Sized),
    ) -> crate::SyncProgressExecutorHandoff {
        match self {
            Self::Store(error) => crate::sync_progress_store_executor_handoff(
                runtime,
                crate::RuntimeDiagnosticStage::MLS_ARTIFACT_READ,
                &error,
            ),
            Self::Relay { request, error } => {
                crate::sync_progress_relay_executor_handoff(runtime, request, &error)
            }
            Self::RemovalCatchupPending | Self::OwnStagedCommitSettling => {
                crate::SyncProgressExecutorHandoff::ScopeRetry
            }
            Self::Decode(class) => {
                runtime.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                        crate::RuntimeDiagnosticStage::MLS_ARTIFACT_READ,
                        class,
                        false,
                    ),
                );
                crate::SyncProgressExecutorHandoff::ScopeRetry
            }
            Self::Crypto(reason) => {
                let error_class = reason.diagnostic_class();
                runtime.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                        crate::RuntimeDiagnosticStage::MLS_ARTIFACT_READ,
                        error_class,
                        false,
                    ),
                );
                crate::SyncProgressExecutorHandoff::ScopeRetry
            }
            Self::ClosureGate(reason) => {
                runtime.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                        crate::RuntimeDiagnosticStage::MLS_ARTIFACT_READ,
                        reason.diagnostic_class(),
                        false,
                    ),
                );
                crate::SyncProgressExecutorHandoff::ScopeRetry
            }
        }
    }
}
impl AuthenticatedTerminalSelfRemovalCommit {
    pub fn from_validated_self_removal_commit(
        scope_id: facets_sync::ScopeId,
        stream_id: String,
        removed_at_epoch: u64,
        closure_evidence: Option<facets_store::StoredSyncMlsProcessedCommitEvidence>,
        retired_by_own_device: bool,
    ) -> Self {
        Self {
            scope_id,
            stream_id,
            removed_at_epoch,
            closure_evidence,
            retired_by_own_device,
        }
    }
    pub fn retired_by_own_device(&self) -> bool {
        self.retired_by_own_device
    }
    pub fn self_removal_coordinates(&self) -> (&facets_sync::ScopeId, &str, u64) {
        (&self.scope_id, &self.stream_id, self.removed_at_epoch)
    }
    pub fn authenticated_closure_evidence(
        &self,
    ) -> Option<&facets_store::StoredSyncMlsProcessedCommitEvidence> {
        self.closure_evidence.as_ref()
    }
}

pub fn report_mls_artifact_receive_failure(
    diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    stage: crate::RuntimeDiagnosticStage,
    error: &MlsArtifactReceiveError,
) {
    let class = error.diagnostic_class();
    diagnostics.record_runtime_local_failure(
        "mls-artifact-receive",
        stage,
        class,
        matches!(
            error,
            MlsArtifactReceiveError::Relay { .. }
                | MlsArtifactReceiveError::RemovalCatchupPending
                | MlsArtifactReceiveError::OwnStagedCommitSettling
        ),
    );
}
