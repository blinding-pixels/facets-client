use super::project_document_update_part_codec::{
    decode_document_update_part, encode_document_update_part, DOCUMENT_UPDATE_PART_MAX_CHUNK_BYTES,
};
use super::{ProjectDocumentsRuntimeHost, RuntimeProjectDocuments};
use facets_crypto::{
    project_document_epoch_body_sha256, relay_sealed_author_signature_message,
    seal_project_document_epoch_body, sign_openmls_device_authority,
    space_document_epoch_key_from_canonical_state, EnvelopeKind, ProjectDocumentBodyKind,
    ProjectDocumentEpochBody, SpaceDocumentEpochKey, DOCUMENT_EPOCH_AUTHOR_SIGNATURE_BYTES,
};
use facets_store::{
    DocumentSaveOutbox, DocumentSavePlacement, NewDocumentSyncOutboxItem, NewOpaqueUpdate,
    StoreError, StoredSyncOutboxItem,
};
use facets_sync::{
    ProtectedSyncBody, RelaySignedHeader, SyncDeviceState, SyncEnvelope, SyncProtectionProfile,
};

use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::RuntimeStoreAccessError;

impl<H: ProjectDocumentsRuntimeHost> RuntimeProjectDocuments<'_, H> {
    pub fn join_bundle_sealer(
        &self,
        grant: &SpaceSyncGrant,
        target_epoch: u64,
        signer: facets_crypto::OpenMlsDeviceSigningKeyPair,
    ) -> Result<JoinBundleSealer, StoreError> {
        let group = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_sync_mls_group_epoch(&grant.scope_id, target_epoch)?
            .ok_or(StoreError::InvalidKeyingState)?;
        Ok(JoinBundleSealer::from_persisted_join_epoch_parts(
            space_document_epoch_key_from_canonical_state(&group.group).map_err(|error| {
                self.diagnostics.record_runtime_local_failure(
                    "product-sync",
                    crate::RuntimeDiagnosticStage::KEYING_LOAD,
                    facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                        &error,
                    ),
                    false,
                );
                StoreError::InvalidKeyingState
            })?,
            signer,
            grant.device_id.clone(),
            grant.scope_id.clone(),
            target_epoch,
        ))
    }
}

pub(super) struct DocumentLaneBodyAuthorship {
    pub(super) staged_update: NewOpaqueUpdate,
    pub(super) kind: ProjectDocumentBodyKind,
    pub(super) payload_bytes: Vec<u8>,
    pub(super) client_mutation_id: String,
}

pub(super) struct DocumentLaneAuthority {
    pub(super) grant: SpaceSyncGrant,
    native_grant: SpaceSyncGrant,
    lane_id: String,
    signing_public_key: Vec<u8>,
    signer: facets_crypto::OpenMlsDeviceSigningKeyPair,
    binding: crate::runtime_foundation::account_contracts::RuntimeAccountBinding,
    current_device_binding_id: String,
    state: LocalRuntimeState,
}

impl DocumentLaneAuthority {
    fn gate_failure(&self, reason: crate::SyncGateRefusal) -> DocumentLaneAuthorshipError {
        DocumentLaneAuthorshipError::Authorship(RuntimeStoreAccessError::SyncGateFailed {
            state: self.state,
            reason,
        })
    }
}

struct SealedDocumentLaneAuthorship {
    envelope: SyncEnvelope,
}

enum DocumentLaneEnvelopeSealError {
    BodySeal(facets_crypto::DocumentEpochEnvelopeError),
    BodyCanonicalization(facets_crypto::DocumentEpochEnvelopeError),
    AuthorSigning(facets_crypto::EnvelopeCryptoError),
    Authoring,
    Authority(crate::SyncGateRefusal),
}

fn exact_document_lane_author_signature(
    signature: &[u8],
) -> Option<[u8; DOCUMENT_EPOCH_AUTHOR_SIGNATURE_BYTES]> {
    (signature.len() == DOCUMENT_EPOCH_AUTHOR_SIGNATURE_BYTES).then(|| {
        let mut exact = [0_u8; DOCUMENT_EPOCH_AUTHOR_SIGNATURE_BYTES];
        exact.copy_from_slice(signature);
        exact
    })
}

#[allow(
    clippy::too_many_arguments,
    reason = "each argument is one sealed document-lane header field or its signing input"
)]
fn seal_document_lane_envelope_from_authority(
    lane_authority: &facets_sync::SyncAuthorityState,
    epoch_key: &SpaceDocumentEpochKey,
    signer: &facets_crypto::OpenMlsDeviceSigningKeyPair,
    participant_id: &str,
    device_id: &str,
    lane_id: &str,
    lane_sequence: u64,
    kind: ProjectDocumentBodyKind,
    logical_document_id: String,
    payload_bytes: Vec<u8>,
) -> Result<SyncEnvelope, DocumentLaneEnvelopeSealError> {
    let envelope_kind = match kind {
        ProjectDocumentBodyKind::Update | ProjectDocumentBodyKind::UpdatePart => {
            EnvelopeKind::Update
        }
    };
    let header = RelaySignedHeader {
        author_participant_id: participant_id.to_string(),
        author_device_id: device_id.to_string(),
        signed_epoch: lane_authority.accepted_epoch,
        lane_sequence,
        protection_profile: SyncProtectionProfile::SpaceDocumentEpoch,
        head_attestation_digest: None,
        commit_sha256: None,
        authority_frontier_id: lane_authority.authority_frontier_id.clone(),
        frontier_epoch: lane_authority.frontier_epoch,
    };
    let coordinates =
        facets_sync::space_document_epoch_coordinates(&lane_authority.scope_id, lane_id, &header);
    let body = ProjectDocumentEpochBody::for_kind(kind, logical_document_id, payload_bytes);
    let plaintext_body_sha256 = project_document_epoch_body_sha256(&body)
        .map_err(DocumentLaneEnvelopeSealError::BodyCanonicalization)?;
    let message = relay_sealed_author_signature_message(
        &lane_authority.scope_id,
        lane_id,
        lane_authority.accepted_epoch,
        lane_sequence,
        SyncProtectionProfile::SpaceDocumentEpoch.as_str(),
        envelope_kind.as_str(),
        participant_id,
        device_id,
        &lane_authority.authority_frontier_id,
        lane_authority.frontier_epoch,
        &plaintext_body_sha256,
    );
    let author_signature: [u8; DOCUMENT_EPOCH_AUTHOR_SIGNATURE_BYTES] =
        sign_openmls_device_authority(signer, &message)
            .map_err(DocumentLaneEnvelopeSealError::AuthorSigning)
            .and_then(|signature| {
                exact_document_lane_author_signature(&signature)
                    .ok_or(DocumentLaneEnvelopeSealError::Authoring)
            })?;
    let sealed =
        seal_project_document_epoch_body(epoch_key, &coordinates, &body, &author_signature)
            .map_err(DocumentLaneEnvelopeSealError::BodySeal)?;
    let envelope = SyncEnvelope {
        scope_id: lane_authority.scope_id.clone(),
        stream_id: lane_id.to_string(),
        epoch: lane_authority.accepted_epoch,
        lane_sequence,
        kind: envelope_kind,
        protected_body: ProtectedSyncBody::SpaceDocumentEpoch {
            nonce: sealed.nonce,
            ciphertext: sealed.ciphertext,
        },
        relay_signed_header_json: serde_json::to_string(&header)
            .map_err(|_| DocumentLaneEnvelopeSealError::Authoring)?,
    };
    facets_authority_judge::evaluate_publish_envelope(
        lane_authority,
        &envelope,
        false,
        &facets_authority_judge::EnvelopeAuthorSignature::SealedInBody {
            plaintext_body_sha256,
            signature: author_signature.to_vec(),
        },
    )
    .map_err(|error| DocumentLaneEnvelopeSealError::Authority(error.into()))?;
    facets_sync::encode_publish_request_within_limit(
        &facets_sync::PublishEnvelopeRequest {
            envelope: envelope.clone(),
        },
        facets_sync::RelayPayloadLimits::default(),
    )
    .map_err(|_| {
        DocumentLaneEnvelopeSealError::Authority(
            crate::SyncGateRefusal::DocumentLaneEnvelopeOversized,
        )
    })?;
    Ok(envelope)
}

impl<H: ProjectDocumentsRuntimeHost> RuntimeProjectDocuments<'_, H> {
    pub fn author_project_document_lane_update(
        &self,
        space_id: &facets_sync::SpaceId,
        update: NewOpaqueUpdate,
        client_mutation_id: &str,
    ) -> Result<DocumentLaneAuthorship, DocumentLaneAuthorshipError> {
        let authored =
            self.append_project_document_lane_update(space_id, update, client_mutation_id)?;
        self.host
            .maintain_local_ydoc_history_after_save(&authored.append.update);
        self.host.mark_document_search_stale();
        Ok(authored)
    }

    fn append_project_document_lane_update(
        &self,
        space_id: &facets_sync::SpaceId,
        update: NewOpaqueUpdate,
        client_mutation_id: &str,
    ) -> Result<DocumentLaneAuthorship, DocumentLaneAuthorshipError> {
        self.host
            .authorize_local_opaque_path(&update.scope_id, &update.stream_id)?;
        if !self
            .host
            .local_update_uses_project_document_outer_route(&update)?
        {
            return Err(
                self.document_lane_gate_failure(crate::SyncGateRefusal::DocumentLaneIneligibleBody)
            );
        }

        let space_authority = self
            .space_authority_record_for_space(space_id)?
            .ok_or_else(|| {
                self.document_lane_gate_failure(crate::SyncGateRefusal::SpaceAuthorityRequired)
            })?;
        let document_lane_activated = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_document_baseline_epoch_author_binding(
                &space_authority.sync_scope_id,
                &space_authority.sync_stream_id,
            )?
            .is_some();
        if !document_lane_activated {
            self.diagnostics.record_runtime_document_lane(
                crate::diagnostics::RuntimeDocumentLaneDiagnostic {
                    message_code: "document-lane-authorship",
                    status: "deferred",
                    error_category: Some(
                        facets_store::SyncGateReason::DocumentsNotYetAvailable.as_str(),
                    ),
                    expected_part_count: None,
                    authored_part_count: None,
                    receipted_part_count: None,
                    fetched_count: None,
                    applied_count: None,
                    denied_count: None,
                    document_count: Some(1),
                    outbox_count: None,
                    opaque_update_count: None,
                    mutation_ledger_count: None,
                    search_projection_count: None,
                },
            );
            return Err(
                self.document_lane_gate_failure(crate::SyncGateRefusal::Store(
                    facets_store::SyncGateReason::DocumentsNotYetAvailable,
                    facets_store::StoreSyncGateCause::Direct,
                )),
            );
        }

        let authority = self.document_lane_authority(&space_authority)?;
        self.commit_authored_document_lane_body(
            DocumentLaneBodyAuthorship {
                payload_bytes: update.update_bytes.clone(),
                staged_update: update,
                kind: ProjectDocumentBodyKind::Update,
                client_mutation_id: client_mutation_id.to_string(),
            },
            authority,
        )
    }

    pub(crate) fn document_lane_gate_failure(
        &self,
        reason: crate::SyncGateRefusal,
    ) -> DocumentLaneAuthorshipError {
        DocumentLaneAuthorshipError::Authorship(RuntimeStoreAccessError::SyncGateFailed {
            state: self.authority.state(),
            reason,
        })
    }

    pub(crate) fn space_authority_record_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<facets_store::StoredSpaceAuthorityRecord>, DocumentLaneAuthorshipError> {
        let record = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_space_authority_record(space_id)?;
        Ok(record)
    }

    pub(super) fn document_lane_authority(
        &self,
        space_authority: &facets_store::StoredSpaceAuthorityRecord,
    ) -> Result<DocumentLaneAuthority, DocumentLaneAuthorshipError> {
        let lane_id = space_document_lane_id(&space_authority.space_id);
        if lane_id == space_authority.sync_stream_id {
            return Err(self.document_lane_gate_failure(crate::SyncGateRefusal::SpaceGrantMismatch));
        }
        let grant = self
            .host
            .projected_document_lane_grant_for_sync_path(&space_authority.sync_scope_id, &lane_id)?
            .ok_or_else(|| {
                self.document_lane_gate_failure(crate::SyncGateRefusal::SpaceGrantRequired)
            })?;
        let native_grant = self
            .host
            .authorized_space_grant_for_space(&space_authority.space_id)?;
        if grant.stream_id != lane_id || grant.scope_id != space_authority.sync_scope_id {
            return Err(self.document_lane_gate_failure(crate::SyncGateRefusal::SpaceGrantMismatch));
        }
        if native_grant.scope_id != grant.scope_id
            || native_grant.stream_id != space_authority.sync_stream_id
            || native_grant.participant_id != grant.participant_id
            || native_grant.device_id != grant.device_id
        {
            return Err(self.document_lane_gate_failure(crate::SyncGateRefusal::SpaceGrantMismatch));
        }
        self.host.authorize_local_publish_for_grant(&grant)?;

        let state = self.authority.state();
        let (binding, current_device_binding_id) = self
            .host
            .space_grant_authority_context()
            .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: reason.into(),
            })?;
        let (signing_public_key, signer) = self.host.load_local_device_authority_signer(
            &binding.account_id,
            &current_device_binding_id,
            &grant.scope_id,
            state,
        )?;
        Ok(DocumentLaneAuthority {
            grant,
            native_grant,
            lane_id,
            signing_public_key,
            signer,
            binding,
            current_device_binding_id,
            state,
        })
    }

    pub(super) fn commit_authored_document_lane_body(
        &self,
        request: DocumentLaneBodyAuthorship,
        authority: DocumentLaneAuthority,
    ) -> Result<DocumentLaneAuthorship, DocumentLaneAuthorshipError> {
        let DocumentLaneBodyAuthorship {
            staged_update: update,
            kind,
            payload_bytes,
            client_mutation_id,
        } = request;
        let logical_document_id = update.stream_id.clone();

        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        if kind == ProjectDocumentBodyKind::Update {
            store
                .refuse_local_document_growth_past_ceiling(
                    &update.scope_id,
                    &update.stream_id,
                    &update.update_bytes,
                )
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })
                .map_err(|error| match error {
                    StoreError::SyncGateFailed { reason, .. } => {
                        authority.gate_failure(crate::SyncGateRefusal::Store(
                            reason,
                            facets_store::StoreSyncGateCause::Direct,
                        ))
                    }
                    error => error.into(),
                })?;
        }
        let placement = store.document_save_placement(
            &authority.grant.scope_id,
            &logical_document_id,
            &authority.lane_id,
            &authority.grant.device_id,
            &payload_bytes,
            (kind == ProjectDocumentBodyKind::Update)
                .then_some(DOCUMENT_UPDATE_PART_MAX_CHUNK_BYTES),
        )?;
        let outbox = match placement {
            DocumentSavePlacement::WaitingHead(merge) => {
                let sealed = self.seal_document_lane_envelope(
                    store.as_mut(),
                    &authority,
                    &logical_document_id,
                    kind,
                    merge.merged_payload.clone(),
                    merge.lane_sequence,
                )?;
                DocumentSaveOutbox::WaitingHead(NewDocumentSyncOutboxItem {
                    envelope: sealed.envelope,
                    pending_payload_bytes: Some(merge.merged_payload),
                    body_kind: kind,
                    update_part: None,
                    logical_document_id,
                })
            }
            DocumentSavePlacement::NewRows {
                first_lane_sequence,
            } => DocumentSaveOutbox::NewRows(self.seal_document_lane_items(
                store.as_mut(),
                &authority,
                &logical_document_id,
                kind,
                payload_bytes,
                first_lane_sequence,
            )?),
        };
        let (append, outbox) = store
            .append_idempotent_document_update_and_sync_outbox_item(
                update,
                outbox,
                &facets_store::validate_client_mutation_id(&client_mutation_id)?,
            )
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })
            .inspect_err(|error| {
                if let facets_store::StoreError::Validation(
                    facets_store::StoreValidationFailure::OpaqueUpdateBaselinePrefixInvalid {
                        cause,
                    },
                ) = error
                {
                    if *cause != facets_store::StoreOpaqueBaselineSequenceCause::Direct {
                        self.diagnostics.record_runtime_local_failure(
                            "product-sync",
                            crate::RuntimeDiagnosticStage::DOCUMENT_LANE_AUTHORSHIP,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::DOCUMENT_LANE_AUTHORSHIP,
                                    error,
                                );
                                facets_runtime_foundation::runtime_sync_store_error_class(error)
                            },
                            false,
                        );
                    }
                }
            })?;
        Ok(DocumentLaneAuthorship { append, outbox })
    }

    fn seal_document_lane_items(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        authority: &DocumentLaneAuthority,
        logical_document_id: &str,
        kind: ProjectDocumentBodyKind,
        payload_bytes: Vec<u8>,
        first_lane_sequence: u64,
    ) -> Result<Vec<NewDocumentSyncOutboxItem>, DocumentLaneAuthorshipError> {
        let parts = if kind == ProjectDocumentBodyKind::Update
            && payload_bytes.len() > DOCUMENT_UPDATE_PART_MAX_CHUNK_BYTES
        {
            document_update_part_frames(&payload_bytes)
                .ok_or_else(|| {
                    authority
                        .gate_failure(crate::SyncGateRefusal::DocumentLaneUpdatePartCountInvalid)
                })?
                .into_iter()
                .map(|frame| (ProjectDocumentBodyKind::UpdatePart, frame))
                .collect::<Vec<_>>()
        } else {
            vec![(kind, payload_bytes)]
        };
        let mut items = Vec::with_capacity(parts.len());
        for (index, (part_kind, payload)) in parts.into_iter().enumerate() {
            let lane_sequence = first_lane_sequence
                .checked_add(index as u64)
                .ok_or(StoreError::NumericRange { field: facets_store::StoreNumericField::ProjectDocumentsProjectDocumentLaneAuthorshipSealDocumentLaneItemsCheckFirstLaneSequence, prior_cause: None })?;
            let update_part = if part_kind == ProjectDocumentBodyKind::UpdatePart {
                let frame = decode_document_update_part(&payload).map_err(|_| {
                    authority.gate_failure(crate::SyncGateRefusal::DocumentLaneUpdatePartInvalid)
                })?;
                Some(facets_store::DocumentUpdatePart {
                    group_digest: frame.group_digest,
                    part_index: frame.part_index,
                    part_count: frame.part_count,
                })
            } else {
                None
            };
            let sealed = self.seal_document_lane_envelope(
                store,
                authority,
                logical_document_id,
                part_kind,
                payload.clone(),
                lane_sequence,
            )?;
            items.push(NewDocumentSyncOutboxItem {
                envelope: sealed.envelope,
                pending_payload_bytes: Some(payload),
                body_kind: part_kind,
                update_part,
                logical_document_id: logical_document_id.to_string(),
            });
        }
        Ok(items)
    }

    fn seal_document_lane_envelope(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        authority: &DocumentLaneAuthority,
        logical_document_id: &str,
        kind: ProjectDocumentBodyKind,
        payload_bytes: Vec<u8>,
        lane_sequence: u64,
    ) -> Result<SealedDocumentLaneAuthorship, DocumentLaneAuthorshipError> {
        let DocumentLaneAuthority {
            grant,
            native_grant,
            lane_id,
            signing_public_key,
            signer,
            binding,
            current_device_binding_id,
            state,
        } = authority;
        let state = *state;
        let current_native_grant = self
            .host
            .held_store_space_authority(
                store,
                binding,
                Some(current_device_binding_id),
                crate::runtime_foundation::space_grant_contracts::SpaceAuthorityAction::SpaceGrant {
                    space_id: &native_grant.space_id,
                    publish: true,
                },
            )
            .space_authority_grant()
            .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: reason.into(),
            })?;
        let derived_authority = store
            .load_document_lane_authority_view(&binding.vault_id, &grant.space_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.diagnostics
                            .record_runtime_local_failure(
                            "sync-authority",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })?
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::SyncAuthorityRequired,
                ),
            })?;
        derived_authority.require_active_document_authority()?;
        if derived_authority.scope_id != grant.scope_id
            || derived_authority.native_stream_id != native_grant.stream_id
            || derived_authority.document_lane_id != lane_id.as_str()
            || derived_authority.local_participant_id != grant.participant_id
            || derived_authority.local_device_id != grant.device_id
            || current_native_grant.stream_id != native_grant.stream_id
            || current_native_grant.participant_id != grant.participant_id
            || current_native_grant.device_id != grant.device_id
            || derived_authority.native_epoch != current_native_grant.accepted_epoch
            || derived_authority.local_grant_epoch != current_native_grant.grant_epoch
        {
            return Err(authority.gate_failure(crate::SyncGateRefusal::SpaceGrantMismatch));
        }
        let mut lane_authority = self.host.document_sync_authority_from_store(
            facets_store::StoredSyncAuthorityState {
                authority: derived_authority.native_authority,
                updated_at_unix_ms: 1,
            },
        )?;
        lane_authority.stream_id = lane_id.clone();
        let current_device = lane_authority
            .devices
            .iter()
            .find(|device| {
                device.device_id == grant.device_id
                    && &device.device_binding_id == current_device_binding_id
                    && device.participant_id == grant.participant_id
                    && device.device_state == SyncDeviceState::Active
                    && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_active(
                        device.granted_at_epoch,
                        device.revoked_at_epoch,
                        lane_authority.accepted_epoch,
                    )
            })
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SyncAuthority(
                    facets_sync::SyncAuthorityError::DeviceNotGranted,
                ),
            })?;
        if &current_device.signing_public_key != signing_public_key {
            return Err(
                authority.gate_failure(crate::SyncGateRefusal::SyncDeviceSigningKeyMismatch)
            );
        }
        self.host.validate_document_sync_keying_epoch_alignment(
            store,
            &grant.scope_id,
            &native_grant.stream_id,
            current_native_grant.accepted_epoch,
        )?;

        let canonical_group = store
            .load_sync_mls_group_epoch(&grant.scope_id, current_native_grant.accepted_epoch)?
            .ok_or(StoreError::InvalidKeyingState)?;
        let epoch_key = space_document_epoch_key_from_canonical_state(&canonical_group.group)
            .map_err(|error| {
                self.diagnostics.record_runtime_local_failure(
                    "product-sync",
                    crate::RuntimeDiagnosticStage::DOCUMENT_LANE_AUTHORSHIP,
                    facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                        &error,
                    ),
                    false,
                );
                authority.gate_failure(crate::SyncGateRefusal::DocumentLaneEpochKeyDerivationFailed)
            })?;

        let envelope = seal_document_lane_envelope_from_authority(
            &lane_authority,
            &epoch_key,
            signer,
            &grant.participant_id,
            &grant.device_id,
            lane_id,
            lane_sequence,
            kind,
            logical_document_id.to_string(),
            payload_bytes,
        )
        .map_err(|error| {
            authority.gate_failure(match error {
                DocumentLaneEnvelopeSealError::BodySeal(error) => {
                    self.diagnostics.record_runtime_local_failure("product-sync", crate::RuntimeDiagnosticStage::DOCUMENT_LANE_AUTHORSHIP, facets_runtime_foundation::diagnostics::runtime_document_epoch_envelope_error_class(&error), false);
                    crate::SyncGateRefusal::DocumentLaneBodySealFailed
                }
                DocumentLaneEnvelopeSealError::BodyCanonicalization(error) => {
                    self.diagnostics.record_runtime_local_failure("product-sync", crate::RuntimeDiagnosticStage::DOCUMENT_LANE_AUTHORSHIP, facets_runtime_foundation::diagnostics::runtime_document_epoch_envelope_error_class(&error), false);
                    crate::SyncGateRefusal::DocumentLaneBodyCanonicalizationInvalid
                }
                DocumentLaneEnvelopeSealError::AuthorSigning(error) => {
                    self.diagnostics.record_runtime_local_failure("product-sync", crate::RuntimeDiagnosticStage::DOCUMENT_LANE_AUTHORSHIP, facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error), false);
                    crate::SyncGateRefusal::SyncEnvelopeAuthoringFailed
                }
                DocumentLaneEnvelopeSealError::Authoring => {
                    crate::SyncGateRefusal::SyncEnvelopeAuthoringFailed
                }
                DocumentLaneEnvelopeSealError::Authority(reason) => reason,
            })
        })?;
        drop(epoch_key);
        Ok(SealedDocumentLaneAuthorship { envelope })
    }

    pub fn document_lane_reseal_for_claimed_row(
        &self,
        claimed: &StoredSyncOutboxItem,
    ) -> Result<facets_store::SyncOutboxReseal, DocumentLaneAuthorshipError> {
        let ineligible =
            || self.document_lane_gate_failure(crate::SyncGateRefusal::DocumentLaneIneligibleBody);
        let envelope = claimed.authorship.envelope();
        let document = claimed.document.as_ref().ok_or_else(ineligible)?;
        let space_id = space_document_lane_space_id(&envelope.stream_id).ok_or_else(ineligible)?;
        match crate::project_documents::reserved_document_lane_body_kind(
            envelope, document, &space_id,
        ) {
            Some(ProjectDocumentBodyKind::Update) => {
                Ok(facets_store::SyncOutboxReseal::RetainedOriginal)
            }
            Some(ProjectDocumentBodyKind::UpdatePart) => {
                let local_update_sequence =
                    claimed
                        .local_update_sequence
                        .ok_or(StoreError::InvalidAuthorityState {
                            cause: facets_store::StoreSyncAuthorityCause::Direct,
                        })?;
                let original = self
                    .store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                    .replay_updates(
                        &envelope.scope_id,
                        &document.logical_document_id,
                        local_update_sequence
                            .checked_sub(1)
                            .filter(|value| *value > 0),
                        Some(1),
                    )?
                    .into_iter()
                    .next()
                    .filter(|update| update.sequence == local_update_sequence)
                    .ok_or(StoreError::InvalidAuthorityState {
                        cause: facets_store::StoreSyncAuthorityCause::Direct,
                    })?;
                document_update_part_frames(&original.update_bytes)
                    .map(facets_store::SyncOutboxReseal::DocumentParts)
                    .ok_or_else(|| {
                        self.document_lane_gate_failure(
                            crate::SyncGateRefusal::DocumentLaneUpdatePartCountInvalid,
                        )
                    })
            }
            None => Err(ineligible()),
        }
    }

    pub fn reauthor_claimed_document_lane_body(
        &self,
        claimed: &StoredSyncOutboxItem,
        payload_bytes: Vec<u8>,
    ) -> Result<SyncEnvelope, DocumentLaneAuthorshipError> {
        let document = claimed.document.as_ref().ok_or_else(|| {
            self.document_lane_gate_failure(crate::SyncGateRefusal::DocumentLaneIneligibleBody)
        })?;
        let Some(space_id) = space_document_lane_space_id(&claimed.authorship.envelope().stream_id)
        else {
            return Err(
                self.document_lane_gate_failure(crate::SyncGateRefusal::DocumentLaneIneligibleBody)
            );
        };
        let kind = crate::project_documents::reserved_document_lane_body_kind(
            claimed.authorship.envelope(),
            document,
            &space_id,
        )
        .ok_or_else(|| {
            self.document_lane_gate_failure(crate::SyncGateRefusal::DocumentLaneIneligibleBody)
        })?;
        let Some(space_authority) = self.space_authority_record_for_space(&space_id)? else {
            return Err(
                self.document_lane_gate_failure(crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::SyncAuthorityRequired,
                )),
            );
        };
        let authority = self.document_lane_authority(&space_authority)?;
        if authority.lane_id != claimed.authorship.envelope().stream_id
            || authority.grant.scope_id != claimed.authorship.envelope().scope_id
        {
            return Err(self.document_lane_gate_failure(crate::SyncGateRefusal::SpaceGrantMismatch));
        }
        let lane_sequence = match claimed.author_device_id.as_deref() {
            Some(author_device_id) if author_device_id == authority.grant.device_id => {
                let sender = self
                    .store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                    .load_sync_lane_sender_state(
                        &authority.grant.scope_id,
                        &authority.lane_id,
                        facets_sync::SyncProtectionProfile::SpaceDocumentEpoch,
                        0,
                        &authority.grant.device_id,
                    )?;
                if sender.as_ref().is_some_and(|sender| {
                    claimed.authorship.envelope().lane_sequence > sender.confirmed_sequence
                        && claimed.authorship.envelope().lane_sequence
                            <= sender.highest_allocated_sequence
                }) {
                    claimed.authorship.envelope().lane_sequence
                } else {
                    sender
                        .map(|sender| sender.highest_allocated_sequence)
                        .unwrap_or(0)
                        .checked_add(1)
                        .ok_or(StoreError::NumericRange { field: facets_store::StoreNumericField::ProjectDocumentsProjectDocumentLaneAuthorshipReauthorClaimedDocumentLaneBodyCheckRange, prior_cause: None })?
                }
            }
            Some(_) => {
                return Err(self.document_lane_gate_failure(
                    crate::SyncGateRefusal::SyncOutboxReservedAuthorMismatch,
                ))
            }
            None => self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .next_document_lane_sequence(
                    &authority.grant.scope_id,
                    &authority.lane_id,
                    &authority.grant.device_id,
                )?,
        };

        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let sealed = self.seal_document_lane_envelope(
            store.as_mut(),
            &authority,
            &document.logical_document_id,
            kind,
            payload_bytes,
            lane_sequence,
        )?;
        Ok(sealed.envelope)
    }
}

fn document_update_part_frames(payload_bytes: &[u8]) -> Option<Vec<Vec<u8>>> {
    let digest = facets_crypto::document_lane_update_sha256(payload_bytes);
    let count = u64::try_from(
        payload_bytes
            .len()
            .div_ceil(DOCUMENT_UPDATE_PART_MAX_CHUNK_BYTES),
    )
    .map_or_else(|std::num::TryFromIntError { .. }| None, Some)?;
    if count == 0 || count > facets_store::DOCUMENT_UPDATE_PART_MAX_COUNT {
        return None;
    }
    Some(
        payload_bytes
            .chunks(DOCUMENT_UPDATE_PART_MAX_CHUNK_BYTES)
            .zip(1..)
            .map(|(chunk, part_index)| {
                encode_document_update_part(&digest, part_index, count, chunk)
            })
            .collect(),
    )
}

pub fn reserved_document_lane_body_kind(
    envelope: &SyncEnvelope,
    document: &facets_store::SyncOutboxDocumentMetadata,
    space_id: &facets_sync::SpaceId,
) -> Option<ProjectDocumentBodyKind> {
    (envelope.kind == EnvelopeKind::Update
        && document.logical_document_id != space_document_lane_id(space_id))
    .then_some(if document.update_part.is_some() {
        ProjectDocumentBodyKind::UpdatePart
    } else {
        ProjectDocumentBodyKind::Update
    })
}

pub use facets_runtime_foundation::runtime_foundation::spaces_join_bundle_sealer_contracts::{
    DocumentLaneAuthorshipError, JoinBundleSealer,
};

pub use facets_runtime_foundation::runtime_foundation::spaces_join_bundle_sealer_contracts::DocumentLaneAuthorship;

pub use facets_runtime_foundation::runtime_foundation::project_document_contracts::space_document_lane_id;

pub use facets_runtime_foundation::runtime_foundation::project_document_contracts::space_document_lane_space_id;

pub use facets_runtime_foundation::runtime_foundation::project_document_contracts::removal_freeze_head_stream_ids;

pub(crate) struct JoinBundleOpener {
    epoch_key: facets_crypto::SpaceDocumentEpochKey,
    scope_id: facets_sync::ScopeId,
    target_epoch: u64,
}

impl JoinBundleOpener {
    pub(crate) fn verify_part(
        &self,
        author_signing_public_key: &[u8],
        part: &facets_crypto::SealedDocumentJoinBundlePart,
    ) -> Result<(), facets_crypto::DocumentJoinBundleError> {
        if part.header.scope_id != self.scope_id.as_str()
            || part.header.target_epoch != self.target_epoch
        {
            return Err(facets_crypto::DocumentJoinBundleError::InvalidPartSet);
        }
        facets_crypto::verify_document_join_bundle_part(
            &self.epoch_key,
            author_signing_public_key,
            part,
        )
    }

    pub(crate) fn open_parts(
        &self,
        parts: &[facets_crypto::SealedDocumentJoinBundlePart],
    ) -> Result<facets_crypto::DocumentJoinBundleBody, facets_crypto::DocumentJoinBundleError> {
        facets_crypto::open_document_join_bundle(
            &self.epoch_key,
            self.scope_id.as_str(),
            self.target_epoch,
            parts,
        )
    }
}

impl<H: super::ProjectDocumentsRuntimeHost> super::RuntimeProjectDocuments<'_, H> {
    pub(crate) fn join_bundle_opener(
        &self,
        scope_id: &facets_sync::ScopeId,
        target_epoch: u64,
    ) -> Result<JoinBundleOpener, crate::RuntimeStoreAccessError> {
        Ok(JoinBundleOpener {
            epoch_key: self.document_lane_epoch_key(scope_id, target_epoch)?,
            scope_id: scope_id.clone(),
            target_epoch,
        })
    }
}
