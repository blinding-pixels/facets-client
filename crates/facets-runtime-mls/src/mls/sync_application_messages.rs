use super::{MlsRuntimeHost, RuntimeMls};
use facets_crypto::{
    process_openmls_application_message_with_persisted_state, verify_mls_sync_application_payload,
    OpenMlsOpenedApplicationMessage, OpenMlsPersistedEpoch,
};
use facets_store::StoreError;
use facets_sync::{RelaySignedHeader, SyncAuthorityState, VerifiedEnvelopePayload};

pub use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication;

impl<H: MlsRuntimeHost + ?Sized> RuntimeMls<'_, H> {
    pub fn commit_replayed_local_openmls_publish_receipt(
        &self,
        authority: &SyncAuthorityState,
        envelope: &facets_sync::SyncEnvelope,
        relay_sequence: u64,
        native_receive: Option<&facets_store::NativeReceiveCoordinates>,
        now_unix_ms: u64,
    ) -> Result<Option<facets_sync::ReplayAppendOutcome>, StoreError> {
        let receipt_result = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .commit_replayed_published_envelope_receipt(
                envelope,
                relay_sequence,
                authority.accepted_epoch,
                native_receive,
                now_unix_ms,
            )
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            });
        let outcome = self.host.diagnose_replay_store_result(
            crate::RuntimeDiagnosticStage::REPLAY_LOCAL_PUBLISH_RECEIPT,
            receipt_result,
            crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_RECEIPT_LOCAL_PUBLISH_RECEIPT_1,
        )?;
        match outcome {
            facets_store::PublishedEnvelopeReplayReceiptOutcome::NotAuthoredLocally => Ok(None),
            facets_store::PublishedEnvelopeReplayReceiptOutcome::CursorAdvanced => {
                self.diagnostics.record_runtime_sync_transition(
                    crate::RuntimeDiagnosticStage::REPLAY_LOCAL_PUBLISH_RECEIPT,
                    "cursor-advanced",
                );
                Ok(Some(facets_sync::ReplayAppendOutcome::CursorAdvanced))
            }
        }
    }

    pub fn openmls_sync_application_requires_epoch_catchup(
        &self,
        envelope: &facets_sync::SyncEnvelope,
    ) -> Result<bool, StoreError> {
        let latest_epoch = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_latest_sync_keying_epoch(&envelope.scope_id, &envelope.stream_id)?
            .ok_or(StoreError::InvalidKeyingState)?
            .epoch
            .epoch;
        Ok(latest_epoch < envelope.epoch)
    }

    pub fn process_openmls_sync_application_message(
        &self,
        authority: &SyncAuthorityState,
        envelope: &facets_sync::SyncEnvelope,
        public_data: &RelaySignedHeader,
    ) -> Result<ProcessedOpenMlsSyncApplication, StoreError> {
        let expected_epoch = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            store
                .load_latest_sync_keying_epoch(&envelope.scope_id, &envelope.stream_id)?
                .ok_or(StoreError::InvalidKeyingState)?
                .epoch
        };
        self.process_openmls_sync_application_message_at_epoch(
            authority,
            envelope,
            public_data,
            expected_epoch,
        )
    }

    pub fn process_openmls_sync_application_message_at_epoch(
        &self,
        authority: &SyncAuthorityState,
        envelope: &facets_sync::SyncEnvelope,
        public_data: &RelaySignedHeader,
        expected_epoch: OpenMlsPersistedEpoch,
    ) -> Result<ProcessedOpenMlsSyncApplication, StoreError> {
        if expected_epoch.epoch < envelope.epoch {
            return Err(StoreError::InvalidKeyingState);
        }
        let diagnostic_attempt = self.openmls_application_diagnostic_attempt(
            &envelope.scope_id,
            &envelope.stream_id,
            envelope.epoch,
            expected_epoch.epoch,
        );
        let mls_message_bytes = envelope
            .protected_body
            .openmls_private_message_bytes()
            .ok_or(StoreError::InvalidEnvelope {
                cause: facets_store::StoreEnvelopeCause::Direct,
            })?;
        let (opened, updated_epoch) = process_openmls_application_message_with_persisted_state(
            &expected_epoch,
            mls_message_bytes,
        )
        .map_err(|rejection| {
            self.diagnostics.record_runtime_local_failure(
                "sync-cycle",
                crate::diagnostics::runtime_openmls_rejection_stage(rejection.rejection_code()),
                crate::RuntimeDiagnosticErrorClass::OpenMls(rejection.diagnostic_code()),
                false,
            );
            self.record_openmls_application_rejected(
                diagnostic_attempt,
                crate::diagnostics::runtime_openmls_rejection_stage(rejection.rejection_code())
                    .as_str(),
            );
            let invalid = invalid_openmls_sync_application(
                self,
                "sync-cycle",
                crate::diagnostics::runtime_openmls_rejection_stage(rejection.rejection_code()),
            );
            if rejection.is_local_state_failure() {
                StoreError::InvalidKeyingState
            } else {
                invalid
            }
        })?;
        if opened.authenticated_epoch != envelope.epoch {
            return Err(invalid_openmls_sync_application(
                self,
                "sync-cycle",
                crate::RuntimeDiagnosticStage::AUTHENTICATED_EPOCH_COORDINATE,
            ));
        }

        let verified = verify_opened_sync_application_for_authority(
            self,
            "sync-cycle",
            authority,
            envelope,
            public_data,
            &opened,
        )?;

        Ok(
            ProcessedOpenMlsSyncApplication::from_verified_openmls_application(
                VerifiedEnvelopePayload {
                    scope_id: envelope.scope_id.clone(),
                    stream_id: verified.stream_id.clone(),
                    epoch: verified.epoch,
                    sequence: verified.sequence,
                    kind: verified.kind,
                    payload_bytes: verified.payload_bytes,
                    head_attestation: verified.head_attestation,
                },
                opened.sender_mls_signature_key,
                opened.sender_credential_bytes,
                expected_epoch,
                updated_epoch,
                if envelope.kind == facets_crypto::EnvelopeKind::Control {
                    envelope.epoch
                } else {
                    authority.accepted_epoch
                },
                diagnostic_attempt,
            ),
        )
    }

    pub fn process_joiner_openmls_control_message(
        &self,
        envelope: &facets_sync::SyncEnvelope,
        public_data: &RelaySignedHeader,
    ) -> Result<ProcessedOpenMlsSyncApplication, StoreError> {
        if envelope.kind != facets_crypto::EnvelopeKind::Control {
            return Err(StoreError::InvalidEnvelope {
                cause: facets_store::StoreEnvelopeCause::Direct,
            });
        }
        let expected_epoch = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            store
                .load_latest_sync_keying_epoch(&envelope.scope_id, &envelope.stream_id)?
                .ok_or(StoreError::InvalidKeyingState)?
                .epoch
        };
        if expected_epoch.epoch != envelope.epoch {
            return Err(StoreError::InvalidKeyingState);
        }
        let mls_message_bytes = envelope
            .protected_body
            .openmls_private_message_bytes()
            .ok_or(StoreError::InvalidEnvelope {
                cause: facets_store::StoreEnvelopeCause::Direct,
            })?;
        let (opened, updated_epoch) = process_openmls_application_message_with_persisted_state(
            &expected_epoch,
            mls_message_bytes,
        )
        .map_err(|rejection| {
            self.diagnostics.record_runtime_local_failure(
                "recipient-invite-join",
                crate::diagnostics::runtime_openmls_rejection_stage(rejection.rejection_code()),
                crate::RuntimeDiagnosticErrorClass::OpenMls(rejection.diagnostic_code()),
                false,
            );
            invalid_openmls_sync_application(
                self,
                "recipient-invite-join",
                crate::diagnostics::runtime_openmls_rejection_stage(rejection.rejection_code()),
            )
        })?;
        if opened.authenticated_epoch != envelope.epoch {
            return Err(invalid_openmls_sync_application(
                self,
                "recipient-invite-join",
                crate::RuntimeDiagnosticStage::JOINER_AUTHENTICATED_EPOCH_COORDINATE,
            ));
        }
        let unverified = facets_crypto::unverified_mls_sync_application_payload(
            &opened.application_payload_bytes,
        )
        .map_err(|error| {
            self.diagnostics.record_runtime_local_failure(
                "recipient-invite-join",
                crate::RuntimeDiagnosticStage::JOINER_PAYLOAD_DECODING,
                crate::diagnostics::runtime_mls_application_message_error_class(&error),
                false,
            );
            invalid_openmls_sync_application(
                self,
                "recipient-invite-join",
                crate::RuntimeDiagnosticStage::JOINER_PAYLOAD_DECODING,
            )
        })?;
        if unverified.kind != facets_crypto::EnvelopeKind::Control {
            return Err(invalid_openmls_sync_application(
                self,
                "recipient-invite-join",
                crate::RuntimeDiagnosticStage::JOINER_CONTROL_KIND_COORDINATE,
            ));
        }
        let control_payload = facets_runtime_foundation::runtime_foundation::runtime_control_contracts::RuntimeControlEnvelopePayload::decode(
            &unverified.payload_bytes,
 self.diagnostics, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_JOINER_CODEC_DECODE,
)?;
        let next_authority = facets_sync_authority_from_new(&control_payload.next_authority)
            .inspect_err(|error| {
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
            })?;
        let verified = verify_opened_sync_application_for_authority_and_native_outer_stream(
            self,
            "recipient-invite-join",
            &next_authority,
            envelope,
            public_data,
            &opened,
            &next_authority.stream_id,
        )?;
        Ok(
            ProcessedOpenMlsSyncApplication::from_verified_openmls_application(
                VerifiedEnvelopePayload {
                    scope_id: envelope.scope_id.clone(),
                    stream_id: verified.stream_id.clone(),
                    epoch: verified.epoch,
                    sequence: verified.sequence,
                    kind: verified.kind,
                    payload_bytes: verified.payload_bytes,
                    head_attestation: verified.head_attestation,
                },
                opened.sender_mls_signature_key,
                opened.sender_credential_bytes,
                expected_epoch,
                updated_epoch,
                envelope.epoch,
                None,
            ),
        )
    }

    pub fn commit_generic_openmls_sync_application(
        &self,
        processed: ProcessedOpenMlsSyncApplication,
        relay_sequence: u64,
        origin_id: &str,
    ) -> Result<facets_store::ReceivedMlsApplicationOutcome, StoreError> {
        let (payload, state) = processed.into_received_payload_and_state(relay_sequence);
        let logical_kind = payload.kind;
        let received = facets_store::ReceivedMlsOpaqueUpdate {
            state,
            update: facets_store::NewOpaqueUpdate {
                scope_id: payload.scope_id,
                stream_id: payload.stream_id,
                expected_after_sequence: None,
                update_bytes: payload.payload_bytes,
                origin_id: Some(origin_id.to_string()),
            },
        };
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        if logical_kind == facets_crypto::EnvelopeKind::Snapshot {
            store
                .commit_received_mls_opaque_snapshot(received)
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })
        } else {
            store
                .commit_received_mls_opaque_update(received)
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })
        }
    }

    pub fn commit_openmls_sync_application_without_effect(
        &self,
        processed: ProcessedOpenMlsSyncApplication,
        relay_sequence: u64,
    ) -> Result<facets_store::ReceivedMlsApplicationOutcome, StoreError> {
        let logical_stream_id = processed.payload().stream_id.clone();
        let logical_kind = processed.payload().kind;
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .commit_received_mls_application_without_effect(
                processed.into_received_application_state(
                    relay_sequence,
                    logical_stream_id,
                    logical_kind,
                ),
            )
    }
}

fn verify_opened_sync_application_for_authority(
    runtime: &RuntimeMls<'_, impl MlsRuntimeHost + ?Sized>,
    operation: &'static str,
    authority: &SyncAuthorityState,
    envelope: &facets_sync::SyncEnvelope,
    public_data: &RelaySignedHeader,
    opened: &OpenMlsOpenedApplicationMessage,
) -> Result<facets_crypto::VerifiedMlsSyncApplicationPayload, StoreError> {
    let native_outer_stream_id = runtime
        .native_outer_stream_id_for_space(&authority.space_id)
        .map_err(|error| {
 runtime.diagnostics.record_runtime_local_cause(facets_runtime_foundation::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_STORE_AUTHORITY_MLS_APPLICATION_NATIVE_STREAM, { runtime.diagnostics.record_store_access_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, &error); crate::RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(&error) }, false);
            runtime
                .diagnostics
                .record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::LOGICAL_STREAM_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_APPLICATION_NATIVE_STREAM_LOAD,
                { runtime.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::LOGICAL_STREAM_AUTHORITY, &error); crate::RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(
                    &error,
                ) },
                false,
            );
            StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct }
        })?;
    verify_opened_sync_application_for_authority_and_native_outer_stream(
        runtime,
        operation,
        authority,
        envelope,
        public_data,
        opened,
        &native_outer_stream_id,
    )
}

fn verify_opened_sync_application_for_authority_and_native_outer_stream(
    runtime: &RuntimeMls<'_, impl MlsRuntimeHost + ?Sized>,
    operation: &'static str,
    authority: &SyncAuthorityState,
    envelope: &facets_sync::SyncEnvelope,
    public_data: &RelaySignedHeader,
    opened: &OpenMlsOpenedApplicationMessage,
    native_outer_stream_id: &str,
) -> Result<facets_crypto::VerifiedMlsSyncApplicationPayload, StoreError> {
    if authority.scope_id != envelope.scope_id || authority.stream_id != envelope.stream_id {
        return Err(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        });
    }
    if opened.authenticated_data.as_ref()
        != Some(&facets_sync::relay_header_authenticated_data(
            &envelope.scope_id,
            &envelope.stream_id,
            envelope.epoch,
            envelope.lane_sequence,
            envelope.kind,
            public_data,
        ))
    {
        return Err(invalid_openmls_sync_application(
            runtime,
            operation,
            crate::RuntimeDiagnosticStage::SIGNED_PAYLOAD_RELAY_COORDINATE,
        ));
    }
    let participant = authority
        .participants
        .iter()
        .find(|participant| {
            participant.participant_id == public_data.author_participant_id
                && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_active(
                    participant.granted_at_epoch,
                    participant.removed_at_epoch,
                    envelope.epoch,
                )
        })
        .ok_or_else(|| {
            invalid_openmls_sync_application(
                runtime,
                operation,
                crate::RuntimeDiagnosticStage::SENDER_PARTICIPANT_EPOCH_AUTHORITY,
            )
        })?;
    let mut matching_devices = authority.devices.iter().filter(|device| {
        device.device_id == public_data.author_device_id
            && device.participant_id == public_data.author_participant_id
            && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_active(
                device.granted_at_epoch,
                device.revoked_at_epoch,
                envelope.epoch,
            )
    });
    let device = matching_devices.next().ok_or_else(|| {
        invalid_openmls_sync_application(
            runtime,
            operation,
            crate::RuntimeDiagnosticStage::SENDER_DEVICE_EPOCH_AUTHORITY,
        )
    })?;
    if matching_devices.next().is_some() {
        return Err(invalid_openmls_sync_application(
            runtime,
            operation,
            crate::RuntimeDiagnosticStage::SENDER_DEVICE_EPOCH_AUTHORITY_AMBIGUOUS,
        ));
    }
    if opened.sender_mls_signature_key != device.signing_public_key {
        return Err(invalid_openmls_sync_application(
            runtime,
            operation,
            crate::RuntimeDiagnosticStage::SENDER_DEVICE_SIGNATURE_KEY_AUTHORITY,
        ));
    }

    let verified = verify_mls_sync_application_payload(
        &opened.application_payload_bytes,
        &device.signing_public_key,
    )
    .map_err(|error| {
        runtime.diagnostics.record_runtime_local_failure(
            operation,
            crate::RuntimeDiagnosticStage::SIGNED_PAYLOAD_VERIFICATION,
            crate::diagnostics::runtime_mls_application_message_error_class(&error),
            false,
        );
        invalid_openmls_sync_application(
            runtime,
            operation,
            crate::RuntimeDiagnosticStage::SIGNED_PAYLOAD_VERIFICATION,
        )
    })?;
    let expected_outer_kind = if envelope.stream_id == native_outer_stream_id {
        match verified.kind {
            facets_crypto::EnvelopeKind::Control => facets_crypto::EnvelopeKind::Control,
            facets_crypto::EnvelopeKind::Update | facets_crypto::EnvelopeKind::Snapshot => {
                facets_crypto::EnvelopeKind::Update
            }
        }
    } else {
        verified.kind
    };
    if verified.space_id != authority.space_id
        || verified.stream_id.trim().is_empty()
        || verified.epoch != envelope.epoch
        || verified.sequence == 0
        || expected_outer_kind != envelope.kind
        || verified.authority_frontier_id != public_data.authority_frontier_id
        || verified.frontier_epoch != public_data.frontier_epoch
        || verified.sender_account_id != participant.account_subject
        || verified.sender_device_id != public_data.author_device_id
        || verified.sender_participant_id != public_data.author_participant_id
    {
        return Err(invalid_openmls_sync_application(
            runtime,
            operation,
            crate::RuntimeDiagnosticStage::SIGNED_PAYLOAD_RELAY_COORDINATE,
        ));
    }
    if verified.stream_id != envelope.stream_id {
        let is_deleted = runtime
            .store
            .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)?
            .is_deleted_surface_stream(&envelope.scope_id, &verified.stream_id)?;
        if !is_deleted {
            let logical_authority = load_logical_stream_replay_authority(
                runtime,
                &envelope.scope_id,
                &verified.stream_id,
                envelope.epoch,
            )
            .map_err(|error| match error {
                StoreError::StoreUnavailable { .. } | StoreError::StoreMissing => error,
                _ => invalid_openmls_sync_application(
                    runtime,
                    operation,
                    crate::RuntimeDiagnosticStage::LOGICAL_STREAM_AUTHORITY,
                ),
            })?;
            if !logical_stream_sender_is_authorized(
                &logical_authority,
                &authority.space_id,
                &participant.account_subject,
                public_data,
                &opened.sender_mls_signature_key,
                envelope.epoch,
            ) {
                return Err(invalid_openmls_sync_application(
                    runtime,
                    operation,
                    crate::RuntimeDiagnosticStage::LOGICAL_STREAM_AUTHORITY,
                ));
            }
        }
    }
    match (
        verified.head_attestation.as_ref(),
        public_data.head_attestation_digest.as_deref(),
    ) {
        (Some(attestation), Some(expected_digest))
            if attestation.digest().map_err(|error| {
                runtime.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::HEAD_ATTESTATION_DIGEST,
                    crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_APPLICATION_HEAD_DIGEST,
                    facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                        &error,
                    ),
                    false,
                );
                invalid_openmls_sync_application(
                    runtime,
                    operation,
                    crate::RuntimeDiagnosticStage::HEAD_ATTESTATION_DIGEST,
                )
            })? == expected_digest => {}
        (None, None) => {}
        _ => {
            return Err(invalid_openmls_sync_application(
                runtime,
                operation,
                crate::RuntimeDiagnosticStage::HEAD_ATTESTATION_COORDINATE,
            ))
        }
    }
    if !facets_authority_judge::head_attestation_binding_matches(
        verified.head_attestation.as_ref(),
        Some(public_data),
        Some(authority),
        envelope.lane_sequence,
    )
    .unwrap_or_else(|error| {
        runtime.diagnostics.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::HEAD_ATTESTATION_BINDING,
            crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_HEAD_ATTESTATION_BINDING_DIGEST,
            crate::diagnostics::runtime_envelope_crypto_error_class(&error),
            false,
        );
        false
    }) {
        return Err(invalid_openmls_sync_application(
            runtime,
            operation,
            crate::RuntimeDiagnosticStage::HEAD_ATTESTATION_BINDING,
        ));
    }
    Ok(verified)
}

fn load_logical_stream_replay_authority(
    runtime: &RuntimeMls<'_, impl MlsRuntimeHost + ?Sized>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    envelope_epoch: u64,
) -> Result<facets_store::SyncStreamAuthorityState, StoreError> {
    let stored = runtime
        .store
        .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)?
        .load_sync_authority_state(scope_id, stream_id)
        .inspect_err(|error| {
            if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                    runtime
                        .diagnostics
                        .record_runtime_local_failure(
                            "sync-authority",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { runtime.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                }
            }
        })?
        .ok_or(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        })?;
    crate::known_frontiers_from_store_authority(&stored.authority).inspect_err(|error| {
        if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
            if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                runtime.diagnostics.record_runtime_local_failure(
                    "sync-authority-frontier",
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    {
                        runtime.diagnostics.record_store_error_causes(
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            error,
                        );
                        facets_runtime_foundation::runtime_sync_store_error_class(error)
                    },
                    false,
                );
            }
        }
    })?;
    if stored.authority.accepted_epoch < envelope_epoch {
        return Err(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(stored.authority)
}

fn logical_stream_sender_is_authorized(
    authority: &facets_store::SyncStreamAuthorityState,
    expected_space_id: &facets_sync::SpaceId,
    expected_account_subject: &str,
    public_data: &RelaySignedHeader,
    sender_mls_signature_key: &[u8],
    envelope_epoch: u64,
) -> bool {
    let participant = authority.participants.iter().find(|candidate| {
        candidate.participant_id == public_data.author_participant_id
            && candidate.account_subject == expected_account_subject
            && candidate
                .role_at_epoch(envelope_epoch)
                .is_some_and(|role| role.may_publish())
            && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_active(
                candidate.granted_at_epoch,
                candidate.removed_at_epoch,
                envelope_epoch,
            )
    });
    let device = authority.devices.iter().find(|candidate| {
        candidate.device_id == public_data.author_device_id
            && candidate.participant_id == public_data.author_participant_id
            && candidate.signing_public_key == sender_mls_signature_key
            && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_active(
                candidate.granted_at_epoch,
                candidate.revoked_at_epoch,
                envelope_epoch,
            )
    });
    authority.space_id == *expected_space_id && participant.is_some() && device.is_some()
}

fn invalid_openmls_sync_application(
    runtime: &RuntimeMls<'_, impl MlsRuntimeHost + ?Sized>,
    operation: &'static str,
    stage: crate::RuntimeDiagnosticStage,
) -> StoreError {
    runtime.diagnostics.record_runtime_operation_error(
        crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
            operation,
            stage,
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_ENVELOPE,
            false,
        ),
    );
    StoreError::InvalidEnvelope {
        cause: facets_store::StoreEnvelopeCause::Direct,
    }
}

fn facets_sync_authority_from_new(
    authority: &facets_store::NewSyncAuthorityState,
) -> Result<SyncAuthorityState, StoreError> {
    crate::mls::epoch_advance::sync_authority_from_new(authority)
}

#[cfg(feature = "test-support")]
pub mod test_support {
    use super::*;
    pub fn verify_opened_sync_application_for_authority(
        runtime: &RuntimeMls<'_, impl MlsRuntimeHost + ?Sized>,
        operation: &'static str,
        authority: &SyncAuthorityState,
        envelope: &facets_sync::SyncEnvelope,
        public_data: &RelaySignedHeader,
        opened: &OpenMlsOpenedApplicationMessage,
    ) -> Result<facets_crypto::VerifiedMlsSyncApplicationPayload, StoreError> {
        super::verify_opened_sync_application_for_authority(
            runtime,
            operation,
            authority,
            envelope,
            public_data,
            opened,
        )
    }
    pub fn load_logical_stream_replay_authority(
        runtime: &RuntimeMls<'_, impl MlsRuntimeHost + ?Sized>,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        envelope_epoch: u64,
    ) -> Result<facets_store::SyncStreamAuthorityState, StoreError> {
        super::load_logical_stream_replay_authority(runtime, scope_id, stream_id, envelope_epoch)
    }
    pub fn logical_stream_sender_is_authorized(
        authority: &facets_store::SyncStreamAuthorityState,
        expected_space_id: &facets_sync::SpaceId,
        expected_account_subject: &str,
        public_data: &RelaySignedHeader,
        sender_mls_signature_key: &[u8],
        envelope_epoch: u64,
    ) -> bool {
        super::logical_stream_sender_is_authorized(
            authority,
            expected_space_id,
            expected_account_subject,
            public_data,
            sender_mls_signature_key,
            envelope_epoch,
        )
    }
}

pub use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::received_mls_application_outcome_to_replay;
