use facets_authority_judge::EnvelopeAuthorSignature;
use facets_store::StoreError;
use facets_sync::{SyncAuthorityState, SyncEnvelope};

impl<H: crate::sync::OrderedLaneRuntimeHost> crate::sync::RuntimeOrderedLaneEngine<'_, H> {
    pub(super) fn native_replay_author_proof(
        &self,
        authority: &SyncAuthorityState,
        envelope: &SyncEnvelope,
        relay_sequence: u64,
    ) -> Result<EnvelopeAuthorSignature, StoreError> {
        let Ok(header) = facets_authority_judge::parse_relay_signed_header(envelope) else {
            return Ok(EnvelopeAuthorSignature::Unauthenticated);
        };
        let Some(named_key) =
            crate::sync::gates::header_named_device_signing_key(authority, &header, envelope.epoch)
        else {
            return Ok(EnvelopeAuthorSignature::Unauthenticated);
        };
        let body_identity = match envelope.content_identity() {
            Ok(identity) => identity,
            Err(error) => {
                self.diagnostics.record_runtime_local_failure(
                    "product-sync",
                    crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY,
                    facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                        &error,
                    ),
                    false,
                );
                return Ok(EnvelopeAuthorSignature::Unauthenticated);
            }
        };
        let recorded = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            store.envelope_published_locally(envelope, relay_sequence)?
                || store
                    .load_native_receive_receipt(
                        &envelope.scope_id,
                        &envelope.stream_id,
                        envelope.epoch,
                        &header.author_device_id,
                        envelope.lane_sequence,
                    )?
                    .is_some_and(|receipt| receipt.body_identity == body_identity)
        };
        if recorded {
            return Ok(EnvelopeAuthorSignature::AuthenticatedSender {
                signing_public_key: named_key,
            });
        }
        match self
            .host
            .openmls_sync_application_requires_epoch_catchup(envelope)
        {
            Ok(true) => return Ok(EnvelopeAuthorSignature::Unauthenticated),
            Ok(false) => {}
            Err(StoreError::StoreUnavailable { .. }) => {
                return Err(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                })
            }
            Err(error) => return Ok(self.unopened_native_replay_author(&error)),
        }
        Ok(
            match self
                .host
                .process_openmls_sync_application_message(authority, envelope, &header)
            {
                Ok(opened) => EnvelopeAuthorSignature::AuthenticatedSender {
                    signing_public_key: opened.sender_mls_signature_key().to_vec(),
                },
                Err(StoreError::StoreUnavailable { .. }) => {
                    return Err(StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    })
                }
                Err(error) => self.unopened_native_replay_author(&error),
            },
        )
    }

    fn unopened_native_replay_author(&self, error: &StoreError) -> EnvelopeAuthorSignature {
        self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_REPLAY_NATIVE_AUTHOR_OPEN, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error) }, false);
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY,
                {
                    self.diagnostics.record_store_error_causes(
                        crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY,
                        error,
                    );
                    crate::runtime_sync_store_error_class(error)
                },
                false,
            ),
        );
        EnvelopeAuthorSignature::Unauthenticated
    }
}
