use crate::runtime_control::{RuntimeControl, RuntimeControlHost};
use crate::FacetsRuntime;

impl FacetsRuntime {
    pub(crate) fn runtime_control(&self) -> RuntimeControl<'_, Self> {
        RuntimeControl::new(&self.store, &self.diagnostics, self)
    }
}

impl RuntimeControlHost for FacetsRuntime {
    fn sync_authority_from_new(
        &self,
        authority: &facets_store::NewSyncAuthorityState,
    ) -> Result<facets_sync::SyncAuthorityState, facets_store::StoreError> {
        crate::mls::epoch_advance::sync_authority_from_new(authority).inspect_err(|error| {
            if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                    self.diagnostics
                        .record_runtime_local_failure(
                            "sync-authority-frontier",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                }
            }
        })
    }

    fn verify_bootstrapped_participants_against_published_assertions(
        &self,
        bootstrapped_authority: &facets_store::SyncStreamAuthorityState,
    ) -> Result<
        crate::identity::identity_admission_assertion_gate::AdmittedParticipantIdentityVerdict,
        facets_store::StoreError,
    > {
        self.identity()
            .verify_bootstrapped_participants_against_published_assertions(bootstrapped_authority)
    }
    fn refuse_joiner_control_admission(
        &self,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> facets_sync::ReplayAppendOutcome {
        self.mls().refuse_joiner_control_admission(reason)
    }
    fn apply_joiner_bootstrap_control_envelope(
        &self,
        store: crate::bootstrap::main_store_access::MainStoreGuard<'_>,
        control: facets_sync::ReplayControlEnvelope,
        payload: crate::runtime_control::RuntimeControlEnvelopePayload,
        received_application: facets_store::ReceivedMlsApplicationState,
        sender_mls_signature_key: &[u8],
        sender_credential_bytes: &[u8],
        head_attestation: Option<&facets_crypto::EnvelopeHeadAttestation>,
    ) -> Result<facets_sync::ReplayAppendOutcome, facets_store::StoreError> {
        self.mls().apply_joiner_bootstrap_control_envelope(
            store,
            control,
            payload,
            received_application,
            sender_mls_signature_key,
            sender_credential_bytes,
            head_attestation,
        )
    }
}
