use super::{MlsRuntimeHost, RuntimeMls};
use facets_runtime_foundation::membership_policy::MembershipLifecycle;
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication;
use facets_runtime_foundation::runtime_foundation::spaces_membership_catchup_contracts::ReceivedCommitAuthorizationError;
use std::collections::BTreeSet;

use facets_crypto::{
    load_openmls_group_from_canonical_state, merge_validated_openmls_commit,
    openmls_group_leaf_identities, preview_merged_openmls_commit,
    unverified_identity_from_facets_mls_credential_chain, validate_openmls_commit,
    verify_facets_mls_credential_chain, FacetsMlsCredentialChainValidationContext,
    OpenMlsCanonicalGroupState, OpenMlsExporterSecret, OpenMlsLeafIdentity,
    OpenMlsMergedCommitPreview, OpenMlsPersistedEpoch, OpenMlsProcessedCommit,
    OpenMlsValidatedCommit,
};
use facets_store::{
    NativeReceiveCoordinates, NewSyncKeyingEpoch, NewSyncMlsKeyingTransition, StoreError,
    StoredSyncAuthorityState, SyncDeviceState, SyncMemberState, SyncStreamAuthorityState,
};
use facets_sync::{
    AsyncRelayTransport, MlsArtifactKind, RelayClientError, ReplayAppendOutcome, ReplayRequest,
    StoredMlsArtifact, SyncEnvelope,
};

use crate::{
    runtime_foundation::runtime_control_contracts::RuntimeControlEnvelopePayload,
    runtime_foundation::sync_admitted_participant_identity_gate_vocabulary::AdmittedParticipantIdentityVerdict,
    AsyncMlsArtifactReadTransport, MlsArtifactReceiveError,
};

pub(crate) struct ReceivedEpochTransition {
    scope_id: facets_sync::ScopeId,
    stream_id: String,
    previous_epoch: u64,
    current_authority: StoredSyncAuthorityState,
    commit_identity: String,
    update_path_present: bool,
    preview: OpenMlsMergedCommitPreview,
    removal_frozen_heads: Vec<facets_sync::ScopeFrozenRelayHead>,
}

struct OpenedEpochControl {
    stream_id: String,
    epoch: u64,
    current_authority: StoredSyncAuthorityState,
    control: SyncEnvelope,
    public_data: facets_sync::RelaySignedHeader,
    control_relay_sequence: u64,
    opened_control: ProcessedOpenMlsSyncApplication,
    payload: RuntimeControlEnvelopePayload,
}

enum ReceivedCommitMerge {
    Merged(ReceivedEpochTransition),
    Settled(TransitionStep),
}

impl<H: MlsRuntimeHost + ?Sized> RuntimeMls<'_, H> {
    pub async fn next_received_epoch_transition_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        target_device_id: &str,
        transport: &mut T,
        live_generation: Option<u64>,
        pruned_history: Option<facets_runtime_foundation::PrunedHistorySnapshot>,
    ) -> Result<TransitionStep, MlsArtifactReceiveError>
    where
        T: AsyncMlsArtifactReadTransport + AsyncRelayTransport<Error = RelayClientError> + ?Sized,
    {
        if let Some(proof) = self.host.load_deferred_space_closure(scope_id, stream_id)? {
            self.host
                .ensure_sync_generations_current(None, live_generation)
                .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
            return Ok(TransitionStep::SelfRemoved(proof));
        }
        let artifacts = self
            .host
            .read_existing_device_mls_artifacts_with_transport_async(
                scope_id,
                stream_id,
                target_device_id,
                transport,
            )
            .await?;
        self.host
            .ensure_sync_generations_current(None, live_generation)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
        let mut commits = artifacts
            .artifacts
            .into_iter()
            .filter(|artifact| artifact.kind == MlsArtifactKind::Commit)
            .collect::<Vec<_>>();
        commits.sort_by_key(|artifact| artifact.epoch);
        let mut next_commit = None;
        for commit in commits {
            match self.applied_commit_step(scope_id, stream_id, &commit)? {
                Some(TransitionStep::Applied) => {
                    self.record_held_commit_agreement(scope_id, stream_id, true)?;
                }
                Some(settled) => {
                    self.record_held_commit_agreement(scope_id, stream_id, false)?;
                    return Ok(settled);
                }
                None => {
                    next_commit = Some(commit);
                    break;
                }
            }
        }
        let Some(commit) = next_commit else {
            return Ok(TransitionStep::WaitingFor(
                TransitionWait::CommitNotPublished,
            ));
        };
        if self.own_staged_commit_is_held(scope_id, &commit)? {
            return Err(MlsArtifactReceiveError::OwnStagedCommitSettling);
        }
        let (authority_epoch, keying_epoch) = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(|error| {
                    MlsArtifactReceiveError::Store(
                        facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                    )
                })?;
            let authority_epoch = store
                .load_sync_authority_state(scope_id, stream_id).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
                .ok_or(MlsArtifactReceiveError::Store(
                    StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct }.into(),
                ))?
                .authority
                .accepted_epoch;
            let keying_epoch = store
                .load_latest_sync_keying_epoch(scope_id, stream_id)
                .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
                .ok_or(MlsArtifactReceiveError::Store(
                    StoreError::InvalidKeyingState.into(),
                ))?
                .epoch
                .epoch;
            (authority_epoch, keying_epoch)
        };
        if keying_epoch != authority_epoch {
            return Ok(TransitionStep::WaitingFor(
                TransitionWait::ControlNotReplayed,
            ));
        }
        if authority_epoch.checked_add(1) != Some(commit.epoch) {
            return Err(MlsArtifactReceiveError::Store(
                StoreError::InvalidKeyingState.into(),
            ));
        }
        match self
            .host
            .resolve_removal_boundaries_before_merge_async(
                scope_id,
                stream_id,
                &commit,
                transport,
                live_generation,
            )
            .await
        {
            Ok(()) => {}
            Err(MlsArtifactReceiveError::RemovalCatchupPending) => {
                return Ok(TransitionStep::WaitingFor(
                    TransitionWait::RemovalCutoffNotReplayed,
                ))
            }
            Err(error) => return Err(error),
        }
        let transition = match self.merge_received_commit(scope_id, stream_id, &commit)? {
            ReceivedCommitMerge::Merged(transition) => transition,
            ReceivedCommitMerge::Settled(step) => return Ok(step),
        };
        let (settled_cursor, next_row) = self
            .replay_row_after_settled_cursor_async(
                scope_id,
                stream_id,
                transport,
                live_generation,
                pruned_history,
            )
            .await?;
        let Some((control, control_relay_sequence)) = next_row else {
            return Ok(TransitionStep::WaitingFor(
                TransitionWait::ControlNotReplayed,
            ));
        };
        if control.epoch <= authority_epoch
            || settled_cursor
                .is_some_and(|cursor| cursor.checked_add(1) != Some(control_relay_sequence))
        {
            return Ok(TransitionStep::WaitingFor(
                TransitionWait::ReplayBehindControl,
            ));
        }
        self.apply_received_epoch_transition(transition, control, control_relay_sequence)
    }

    async fn replay_row_after_settled_cursor_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        transport: &mut T,
        live_generation: Option<u64>,
        pruned_history: Option<facets_runtime_foundation::PrunedHistorySnapshot>,
    ) -> Result<(Option<u64>, Option<(SyncEnvelope, u64)>), MlsArtifactReceiveError>
    where
        T: AsyncRelayTransport<Error = RelayClientError> + ?Sized,
    {
        let settled_cursor = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(
                    facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                )
            })?
            .load_sync_accepted_cursor_sequence(scope_id, stream_id)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
        self.host
            .bind_persisted_relay_history_generation(transport, scope_id, stream_id)
            .map_err(map_transition_replay_error)?;
        let response = transport
            .replay_async(ReplayRequest::new(
                scope_id.clone(),
                stream_id,
                None,
                settled_cursor,
                settled_cursor,
                Some(1),
            ))
            .await
            .map_err(|error| {
                self.host.record_runtime_relay_failure(
                    "mls-artifact-receive",
                    crate::RuntimeDiagnosticStage::TRANSITION_CONTROL_READ,
                    &error,
                );
                MlsArtifactReceiveError::Relay {
                    request: crate::RuntimeDiagnosticStage::TRANSITION_CONTROL_READ,
                    error,
                }
            })?;
        self.host
            .ensure_sync_generations_current(None, live_generation)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
        self.host
            .accept_transport_relay_history_generation(transport, scope_id, stream_id)
            .map_err(map_transition_replay_error)?;
        let next_row = response
            .envelopes
            .into_iter()
            .zip(response.relay_sequences)
            .next()
            .filter(|(_, relay_sequence)| {
                settled_cursor.is_none_or(|cursor| *relay_sequence > cursor)
            });
        let settled_cursor = match (settled_cursor, next_row.as_ref()) {
            (Some(cursor), Some((control, relay_sequence)))
                if cursor.checked_add(1) != Some(*relay_sequence)
                    && pruned_history.is_some_and(|snapshot| {
                        snapshot.covers_native_row(
                            control.epoch.saturating_sub(1),
                            relay_sequence.saturating_sub(1),
                        )
                    }) =>
            {
                Some(relay_sequence.saturating_sub(1))
            }
            _ => settled_cursor,
        };
        if let Some((control, relay_sequence)) = next_row.as_ref() {
            let identity = control.relay_row_identity().map_err(|error| {
                self.diagnostics.record_runtime_local_failure(
                    "mls-artifact-receive",
                    crate::RuntimeDiagnosticStage::TRANSITION_CONTROL_READ,
                    facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                        &error,
                    ),
                    false,
                );
                MlsArtifactReceiveError::Store(
                    StoreError::InvalidEnvelope {
                        cause: facets_store::StoreEnvelopeCause::Direct,
                    }
                    .into(),
                )
            })?;
            self.store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(|error| {
                    MlsArtifactReceiveError::Store(crate::RuntimeStoreAccessError::Store(error))
                })?
                .stage_relay_row_identities(scope_id, stream_id, &[(*relay_sequence, identity)])
                .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
        }
        Ok((settled_cursor, next_row))
    }

    fn record_held_commit_agreement(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        agrees: bool,
    ) -> Result<(), MlsArtifactReceiveError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(crate::RuntimeStoreAccessError::Store(error))
            })?;
        let recorded = if agrees {
            store.clear_relay_history_stop(
                scope_id,
                stream_id,
                facets_store::RelayHistoryStopKind::Forked,
            )
        } else {
            let stopped_at_unix_ms =
                self.host
                    .now_unix_ms()
                    .ok_or(MlsArtifactReceiveError::Store(
                    StoreError::NumericRange {
                        field:
                            facets_store::StoreNumericField::MlsReceivedEpochApplicationForkedStopCheckClock,
                        prior_cause: None,
                    }
                    .into(),
                ))?;
            store.record_relay_history_stop(
                scope_id,
                stream_id,
                facets_store::RelayHistoryStopKind::Forked,
                stopped_at_unix_ms,
            )
        };
        recorded.map_err(|error| MlsArtifactReceiveError::Store(error.into()))
    }

    fn own_staged_commit_is_held(
        &self,
        scope_id: &facets_sync::ScopeId,
        commit: &StoredMlsArtifact,
    ) -> Result<bool, MlsArtifactReceiveError> {
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(crate::RuntimeStoreAccessError::Store(error))
            })?
            .staged_space_membership_commit_is_held(scope_id, commit.epoch, &commit.payload)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))
    }

    fn applied_commit_step(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        commit: &StoredMlsArtifact,
    ) -> Result<Option<TransitionStep>, MlsArtifactReceiveError> {
        if !self
            .host
            .existing_device_commit_already_applied(scope_id, stream_id, commit)?
        {
            return Ok(None);
        }
        let applied_identity = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(
                    facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                )
            })?
            .load_sync_mls_processed_commit_evidence(scope_id, stream_id, commit.epoch)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
            .and_then(|evidence| evidence.commit_identity);
        Ok(Some(
            if applied_identity.is_some_and(|identity| {
                identity != facets_crypto::mls_commit_sha256_hex(&commit.payload)
            }) {
                TransitionStep::Refused(TransitionRefusal::CommitHashMismatch)
            } else {
                TransitionStep::Applied
            },
        ))
    }

    fn merge_received_commit(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        commit: &StoredMlsArtifact,
    ) -> Result<ReceivedCommitMerge, MlsArtifactReceiveError> {
        let epoch = commit.epoch;
        if let Some(settled) = self.applied_commit_step(scope_id, stream_id, commit)? {
            return Ok(ReceivedCommitMerge::Settled(settled));
        }
        let previous_epoch = epoch
            .checked_sub(1)
            .filter(|previous| *previous > 0)
            .ok_or(MlsArtifactReceiveError::Store(
                StoreError::InvalidKeyingState.into(),
            ))?;
        let (current_authority, previous_group) = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(|error| {
                    MlsArtifactReceiveError::Store(
                        facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                    )
                })?;
            let current_authority = store
                .load_sync_authority_state(scope_id, stream_id).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
                .filter(|authority| authority.authority.accepted_epoch == previous_epoch)
                .ok_or(MlsArtifactReceiveError::Store(
                    StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct }.into(),
                ))?;
            let previous_group = store
                .load_sync_mls_group_epoch(scope_id, previous_epoch)
                .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
                .ok_or(MlsArtifactReceiveError::Store(
                    StoreError::InvalidKeyingState.into(),
                ))?
                .group;
            (current_authority, previous_group)
        };

        let (validated, removal_frozen_heads) = match self
            .gate_received_commit_against_previous_group(
                scope_id,
                stream_id,
                previous_epoch,
                &previous_group,
                commit,
            )? {
            Ok(gated) => gated,
            Err(settled) => return Ok(ReceivedCommitMerge::Settled(settled)),
        };
        let received_update_path_present = validated.update_path_present();
        let retired_by_own_device = removal_retires_a_device_of_its_own_participant(
            &current_authority,
            validated.removal_proposals(),
        );
        let merged = merge_validated_openmls_commit(validated).map_err(|error| {
            MlsArtifactReceiveError::Crypto(crate::MlsArtifactCryptoError::ReceivedCommitMerge(
                error,
            ))
        })?;
        let (group, update_path_present) = match merged {
            OpenMlsProcessedCommit::Active {
                group,
                update_path_present,
                closure: None,
            } => (group, update_path_present),
            OpenMlsProcessedCommit::Active {
                closure: Some(_), ..
            } => {
                return Err(MlsArtifactReceiveError::Store(
                    StoreError::InvalidKeyingState.into(),
                ))
            }
            OpenMlsProcessedCommit::SelfRemoved {
                epoch: removed_at_epoch,
                closure,
            } => {
                if removed_at_epoch != epoch {
                    return Err(MlsArtifactReceiveError::Store(
                        StoreError::InvalidKeyingState.into(),
                    ));
                }
                return self
                    .host
                    .authenticate_terminal_self_removal_commit(
                        scope_id,
                        stream_id,
                        removed_at_epoch,
                        &commit.payload,
                        closure.map(|closure| closure.marker),
                        received_update_path_present,
                        retired_by_own_device,
                    )
                    .map(|proof| ReceivedCommitMerge::Settled(TransitionStep::SelfRemoved(proof)));
            }
        };
        if group.epoch != epoch {
            return Err(MlsArtifactReceiveError::Store(
                StoreError::InvalidKeyingState.into(),
            ));
        }
        let preview = preview_merged_openmls_commit(&previous_group, group).map_err(|error| {
            MlsArtifactReceiveError::Crypto(crate::MlsArtifactCryptoError::ReceivedCommitPreview(
                error,
            ))
        })?;
        if !preview.changed_leaf_identities.is_empty() {
            return Ok(ReceivedCommitMerge::Settled(TransitionStep::Refused(
                TransitionRefusal::LeafIdentityChanged,
            )));
        }
        Ok(ReceivedCommitMerge::Merged(ReceivedEpochTransition {
            scope_id: scope_id.clone(),
            stream_id: stream_id.to_string(),
            previous_epoch,
            current_authority,
            commit_identity: facets_crypto::mls_commit_sha256_hex(&commit.payload),
            update_path_present,
            preview,
            removal_frozen_heads,
        }))
    }

    fn gate_received_commit_against_previous_group(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        previous_epoch: u64,
        previous_group: &OpenMlsCanonicalGroupState,
        commit: &StoredMlsArtifact,
    ) -> Result<
        Result<
            (
                OpenMlsValidatedCommit,
                Vec<facets_sync::ScopeFrozenRelayHead>,
            ),
            TransitionStep,
        >,
        MlsArtifactReceiveError,
    > {
        let validated =
            validate_openmls_commit(previous_group, &commit.payload).map_err(|error| {
                MlsArtifactReceiveError::Crypto(
                    crate::MlsArtifactCryptoError::ReceivedCommitValidate(error),
                )
            })?;
        match self.host.authorize_received_openmls_removals(
            scope_id,
            stream_id,
            previous_epoch,
            validated.removal_proposals(),
            validated.closure(),
        ) {
            Ok(()) => {}
            Err(ReceivedCommitAuthorizationError::Store(error)) => {
                return Err(MlsArtifactReceiveError::Store(error.into()))
            }
            Err(ReceivedCommitAuthorizationError::Denied) => {
                return Ok(Err(TransitionStep::Refused(
                    TransitionRefusal::RemovalNotAuthorized,
                )))
            }
            Err(ReceivedCommitAuthorizationError::ClosureDenied) => {
                return Ok(Err(TransitionStep::Refused(
                    TransitionRefusal::ClosureNotAuthorized,
                )))
            }
        }
        let removal_heads = self.host.validate_received_removal_manifest(
            scope_id,
            stream_id,
            previous_epoch,
            commit,
            validated.removal_proposals(),
            validated.closure(),
        )?;
        if !removal_heads.is_empty()
            && self
                .host
                .unresolved_removal_cutoff(
                    scope_id,
                    stream_id,
                    &removal_heads,
                    self.removal_removes_this_device(
                        scope_id,
                        stream_id,
                        validated.removal_proposals(),
                    )?,
                )?
                .is_some()
        {
            return Ok(Err(TransitionStep::WaitingFor(
                TransitionWait::RemovalCutoffNotReplayed,
            )));
        }
        Ok(Ok((validated, removal_heads)))
    }

    pub(crate) fn apply_received_epoch_transition(
        &self,
        transition: ReceivedEpochTransition,
        control: SyncEnvelope,
        control_relay_sequence: u64,
    ) -> Result<TransitionStep, MlsArtifactReceiveError> {
        let ReceivedEpochTransition {
            scope_id,
            stream_id,
            previous_epoch,
            current_authority,
            commit_identity,
            update_path_present,
            preview,
            removal_frozen_heads,
        } = transition;
        let epoch = preview.next_group.epoch;
        if control.epoch != epoch
            || control.kind != facets_crypto::EnvelopeKind::Control
            || control.scope_id.as_ref() != scope_id
            || control.stream_id != stream_id
        {
            return Ok(TransitionStep::Refused(TransitionRefusal::ControlInvalid));
        }
        let Ok(public_data) = facets_authority_judge::parse_relay_signed_header(&control) else {
            return Ok(TransitionStep::Refused(TransitionRefusal::ControlInvalid));
        };
        if public_data.commit_sha256.as_deref() != Some(commit_identity.as_str()) {
            return Ok(TransitionStep::Refused(
                TransitionRefusal::CommitHashMismatch,
            ));
        }
        let current_sync_authority = crate::sync_authority_from_store(current_authority.clone())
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
            })
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
        let Ok(opened_control) = self.process_openmls_sync_application_message_at_epoch(
            &current_sync_authority,
            &control,
            &public_data,
            merged_persisted_epoch(&scope_id, &stream_id, &preview)?,
        ) else {
            return Ok(TransitionStep::Refused(TransitionRefusal::ControlInvalid));
        };
        if opened_control.payload().kind != facets_crypto::EnvelopeKind::Control {
            return Ok(TransitionStep::Refused(TransitionRefusal::ControlInvalid));
        }
        let Ok(payload) = RuntimeControlEnvelopePayload::decode(
            &opened_control.payload().payload_bytes,
            self.diagnostics,
            crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_RECEIVED_EPOCH_CODEC_DECODE,
        ) else {
            return Ok(TransitionStep::Refused(TransitionRefusal::ControlInvalid));
        };
        if payload
            .validate_envelope_binding(&scope_id, &stream_id, epoch)
            .is_err()
        {
            return Ok(TransitionStep::Refused(TransitionRefusal::ControlInvalid));
        }
        if let Err(refusal) = gate_group_tree_against_authority(
            self.diagnostics,
            &payload.next_authority.authority,
            &preview.leaves,
            epoch,
        ) {
            return Ok(TransitionStep::Refused(refusal));
        }
        if let Err(refusal) = self.gate_added_device_generations_against_trust_pins(
            &current_authority.authority,
            &payload.next_authority.authority,
            &preview.leaves,
        )? {
            return Ok(TransitionStep::Refused(refusal));
        }
        let installed_at_unix_ms =
            self.host
                .now_unix_ms()
                .ok_or(MlsArtifactReceiveError::Store(
                    StoreError::NumericRange {
                        field:
                            facets_store::StoreNumericField::MlsReceivedEpochApplicationCheckClock,
                        prior_cause: None,
                    }
                    .into(),
                ))?;
        let received_commit_keying = NewSyncMlsKeyingTransition {
            previous_epoch,
            epoch: NewSyncKeyingEpoch {
                epoch: merged_persisted_epoch(&scope_id, &stream_id, &preview)?,
                created_at_unix_ms: installed_at_unix_ms,
            },
            received_commit_update_path_present: update_path_present,
            received_commit_identity: commit_identity,
            authenticated_closure: None,
            removal_frozen_heads,
        };
        self.settle_opened_epoch_control(
            OpenedEpochControl {
                stream_id,
                epoch,
                current_authority,
                control,
                public_data,
                control_relay_sequence,
                opened_control,
                payload,
            },
            Some(received_commit_keying),
        )
    }

    pub async fn apply_control_after_installed_keying_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        target_device_id: &str,
        transport: &mut T,
        live_generation: Option<u64>,
        pruned_history: Option<facets_runtime_foundation::PrunedHistorySnapshot>,
    ) -> Result<TransitionStep, MlsArtifactReceiveError>
    where
        T: AsyncRelayTransport<Error = RelayClientError> + AsyncMlsArtifactReadTransport + ?Sized,
    {
        let (current_authority, installed_keying) = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(|error| {
                    MlsArtifactReceiveError::Store(
                        facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                    )
                })?;
            let current_authority = store
                .load_sync_authority_state(scope_id, stream_id).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
                .ok_or(MlsArtifactReceiveError::Store(
                    StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct }.into(),
                ))?;
            let installed_keying = store
                .load_latest_sync_keying_epoch(scope_id, stream_id)
                .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
                .ok_or(MlsArtifactReceiveError::Store(
                    StoreError::InvalidKeyingState.into(),
                ))?
                .epoch;
            (current_authority, installed_keying)
        };
        let epoch = installed_keying.epoch;
        if current_authority.authority.accepted_epoch.checked_add(1) != Some(epoch) {
            return Err(MlsArtifactReceiveError::Store(
                StoreError::InvalidKeyingState.into(),
            ));
        }
        let Some(commit) = self
            .host
            .read_device_mls_artifacts_after_epoch_async(
                scope_id,
                stream_id,
                target_device_id,
                Some(current_authority.authority.accepted_epoch),
                transport,
            )
            .await?
            .artifacts
            .into_iter()
            .find(|artifact| artifact.kind == MlsArtifactKind::Commit && artifact.epoch == epoch)
        else {
            return Ok(TransitionStep::WaitingFor(
                TransitionWait::CommitNotPublished,
            ));
        };
        if self.own_staged_commit_is_held(scope_id, &commit)? {
            return Err(MlsArtifactReceiveError::OwnStagedCommitSettling);
        }
        let (settled_cursor, next_row) = self
            .replay_row_after_settled_cursor_async(
                scope_id,
                stream_id,
                transport,
                live_generation,
                pruned_history,
            )
            .await?;
        let Some((control, control_relay_sequence)) = next_row else {
            return Ok(TransitionStep::WaitingFor(
                TransitionWait::ControlNotReplayed,
            ));
        };
        if control.epoch != epoch
            || settled_cursor
                .is_some_and(|cursor| cursor.checked_add(1) != Some(control_relay_sequence))
        {
            return Ok(TransitionStep::WaitingFor(
                TransitionWait::ReplayBehindControl,
            ));
        }
        if control.kind != facets_crypto::EnvelopeKind::Control
            || control.scope_id.as_ref() != scope_id
            || control.stream_id != stream_id
        {
            return Ok(TransitionStep::Refused(TransitionRefusal::ControlInvalid));
        }
        let Ok(public_data) = facets_authority_judge::parse_relay_signed_header(&control) else {
            return Ok(TransitionStep::Refused(TransitionRefusal::ControlInvalid));
        };
        if public_data.commit_sha256.as_deref()
            != Some(facets_crypto::mls_commit_sha256_hex(&commit.payload).as_str())
        {
            return Ok(TransitionStep::Refused(
                TransitionRefusal::CommitHashMismatch,
            ));
        }
        let installed_group = OpenMlsCanonicalGroupState::from_persisted_epoch(&installed_keying);
        let previous_epoch = current_authority.authority.accepted_epoch;
        let previous_group = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(
                    facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                )
            })?
            .load_sync_mls_group_epoch(scope_id, previous_epoch)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
            .map(|stored| stored.group);
        if let Some(previous_group) = previous_group {
            let (validated, _) = match self.gate_received_commit_against_previous_group(
                scope_id,
                stream_id,
                previous_epoch,
                &previous_group,
                &commit,
            )? {
                Ok(gated) => gated,
                Err(settled) => return Ok(settled),
            };
            if validated.closure().is_some() {
                return Err(MlsArtifactReceiveError::Store(
                    StoreError::InvalidKeyingState.into(),
                ));
            }
            let preview = preview_merged_openmls_commit(
                &previous_group,
                OpenMlsCanonicalGroupState::from_persisted_epoch(&installed_keying),
            )
            .map_err(|error| {
                MlsArtifactReceiveError::Crypto(
                    crate::MlsArtifactCryptoError::InstalledCommitPreview(error),
                )
            })?;
            if !preview.changed_leaf_identities.is_empty() {
                return Ok(TransitionStep::Refused(
                    TransitionRefusal::LeafIdentityChanged,
                ));
            }
        }
        let installed_leaves =
            openmls_group_leaf_identities(&installed_group).map_err(|error| {
                MlsArtifactReceiveError::Crypto(
                    crate::MlsArtifactCryptoError::InstalledGroupLeaves(error),
                )
            })?;
        let current_sync_authority = crate::sync_authority_from_store(current_authority.clone())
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
            })
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
        let Ok(opened_control) = self.process_openmls_sync_application_message_at_epoch(
            &current_sync_authority,
            &control,
            &public_data,
            installed_keying,
        ) else {
            return Ok(TransitionStep::Refused(TransitionRefusal::ControlInvalid));
        };
        if opened_control.payload().kind != facets_crypto::EnvelopeKind::Control {
            return Ok(TransitionStep::Refused(TransitionRefusal::ControlInvalid));
        }
        let Ok(payload) = RuntimeControlEnvelopePayload::decode(
            &opened_control.payload().payload_bytes,
            self.diagnostics,
            crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_INSTALLED_KEYING_CODEC_DECODE,
        ) else {
            return Ok(TransitionStep::Refused(TransitionRefusal::ControlInvalid));
        };
        if payload
            .validate_envelope_binding(scope_id, stream_id, epoch)
            .is_err()
        {
            return Ok(TransitionStep::Refused(TransitionRefusal::ControlInvalid));
        }
        if let Err(refusal) = gate_group_tree_against_authority(
            self.diagnostics,
            &payload.next_authority.authority,
            &installed_leaves,
            epoch,
        ) {
            return Ok(TransitionStep::Refused(refusal));
        }
        if let Err(refusal) = self.gate_added_device_generations_against_trust_pins(
            &current_authority.authority,
            &payload.next_authority.authority,
            &installed_leaves,
        )? {
            return Ok(TransitionStep::Refused(refusal));
        }
        self.settle_opened_epoch_control(
            OpenedEpochControl {
                stream_id: stream_id.to_string(),
                epoch,
                current_authority,
                control,
                public_data,
                control_relay_sequence,
                opened_control,
                payload,
            },
            None,
        )
    }

    fn gate_added_device_generations_against_trust_pins(
        &self,
        current_authority: &SyncStreamAuthorityState,
        next_authority: &SyncStreamAuthorityState,
        leaves: &[facets_crypto::OpenMlsLeafIdentity],
    ) -> Result<Result<(), TransitionRefusal>, MlsArtifactReceiveError> {
        let binding = self
            .authority
            .required_account_binding()
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_ADDED_DEVICE_ACCOUNT_BINDING, crate::RuntimeDiagnosticErrorClass::sync_start_source_cause_diagnostic_class(&error), false);
 self.diagnostics.record_runtime_local_cause(facets_runtime_foundation::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_STORE_AUTHORITY_MLS_KEY_TRUST_BINDING, facets_runtime_foundation::RuntimeDiagnosticErrorClass::sync_start_source_cause_diagnostic_class(&error), false); {
                MlsArtifactReceiveError::Store(StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct }.into())
            } })?;
        let peer_accounts = current_authority
            .participants
            .iter()
            .filter(|participant| participant.account_subject != binding.account_id)
            .map(|participant| participant.account_subject.clone())
            .collect::<BTreeSet<_>>();
        let pinned_generations = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(|error| {
                    MlsArtifactReceiveError::Store(
                        facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                    )
                })?;
            let mut pinned = std::collections::BTreeMap::new();
            for account in peer_accounts {
                if let Some(pin) = store
                    .load_active_trust_pin(&binding.account_id, &account)
                    .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
                {
                    pinned.insert(account, pin.last_accepted_authority_generation);
                }
            }
            pinned
        };
        let meets_pins = MembershipLifecycle::added_devices_meet_pinned_generations(
            current_authority,
            next_authority,
            &binding.account_id,
            |signing_public_key| {
                leaves
                    .iter()
                    .find(|leaf| leaf.signature_key == signing_public_key)
                    .and_then(|leaf| {
                        match unverified_identity_from_facets_mls_credential_chain(&leaf.credential_bytes) { Ok(identity) => Some(identity), Err(error) => { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_ADDED_DEVICE_IDENTITY, facets_runtime_foundation::diagnostics::runtime_mls_certificate_error_class(&error), false); None } }
                    })
                    .map(|identity| identity.authority_generation)
            },
            |account| pinned_generations.get(account).copied(),
        );
        Ok(if meets_pins {
            Ok(())
        } else {
            Err(TransitionRefusal::AddedDeviceGenerationStale)
        })
    }

    fn settle_opened_epoch_control(
        &self,
        opened: OpenedEpochControl,
        received_commit_keying: Option<NewSyncMlsKeyingTransition>,
    ) -> Result<TransitionStep, MlsArtifactReceiveError> {
        let OpenedEpochControl {
            stream_id,
            epoch,
            current_authority,
            control,
            public_data,
            control_relay_sequence,
            opened_control,
            payload,
        } = opened;
        let next_sync_authority =
            crate::mls::epoch_advance::sync_authority_from_new(&payload.next_authority)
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
                })
                .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
        if facets_authority_judge::evaluate_replay_envelope(
            &next_sync_authority,
            &control,
            &facets_authority_judge::EnvelopeAuthorSignature::AuthenticatedSender {
                signing_public_key: opened_control.sender_mls_signature_key().to_vec(),
            },
        )
        .is_err()
        {
            return Ok(TransitionStep::Refused(TransitionRefusal::ControlInvalid));
        }
        match self
            .host
            .verify_admitted_participants_against_published_assertions(
                &current_authority.authority,
                &payload.next_authority.authority,
            ) {
            Ok(AdmittedParticipantIdentityVerdict::Verified) => {}
            Ok(AdmittedParticipantIdentityVerdict::AssertionUnavailable) => {
                return Ok(TransitionStep::WaitingFor(
                    TransitionWait::AdmittedParticipantAssertionUnavailable,
                ))
            }
            Ok(AdmittedParticipantIdentityVerdict::AssertionMissing) => {
                return Ok(TransitionStep::Refused(
                    TransitionRefusal::AdmittedParticipantAssertionMissing,
                ))
            }
            Ok(AdmittedParticipantIdentityVerdict::AssertionInvalid) => {
                return Ok(TransitionStep::Refused(
                    TransitionRefusal::AdmittedParticipantAssertionInvalid,
                ))
            }
            Ok(AdmittedParticipantIdentityVerdict::AccountKeyMismatch) => {
                return Ok(TransitionStep::Refused(
                    TransitionRefusal::AdmittedParticipantAccountKeyMismatch,
                ))
            }
            Err(error) => return Err(MlsArtifactReceiveError::Store(error.into())),
        }

        let body_identity = control.content_identity().map_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::HEAD_ATTESTATION_BINDING,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_OPENED_CONTROL_CONTENT_IDENTITY,
                facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            );
            MlsArtifactReceiveError::Store(
                StoreError::InvalidEnvelope {
                    cause: facets_store::StoreEnvelopeCause::Direct,
                }
                .into(),
            )
        })?;
        let mut opened_control = opened_control;
        opened_control.set_native_receive(Some(NativeReceiveCoordinates {
            epoch,
            author_device_id: public_data.author_device_id.clone(),
            lane_sequence: control.lane_sequence,
            body_identity,
            safe_cursor_sequence: Some(control_relay_sequence),
        }));
        let application_payload = opened_control.payload().payload_bytes.clone();
        let received_application = opened_control.into_received_application_state(
            control_relay_sequence,
            stream_id,
            facets_crypto::EnvelopeKind::Control,
        );
        let replay_control = facets_runtime_foundation::runtime_foundation::runtime_control_contracts::replay_control_from_openmls_envelope(
            &control,
            &public_data,
            control_relay_sequence,
            application_payload,
        );
        let store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(
                    facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                )
            })?;
        let outcome = self
            .host
            .apply_replay_control_envelope_after_mls_keying(
                store,
                replay_control,
                payload,
                current_authority,
                received_application,
                received_commit_keying,
            )
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
        match outcome {
            ReplayAppendOutcome::Appended | ReplayAppendOutcome::CursorAdvanced => {
                Ok(TransitionStep::Applied)
            }
            ReplayAppendOutcome::Rejected | ReplayAppendOutcome::Held => {
                Ok(TransitionStep::Refused(TransitionRefusal::ControlInvalid))
            }
        }
    }
}

fn merged_persisted_epoch(
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    preview: &OpenMlsMergedCommitPreview,
) -> Result<OpenMlsPersistedEpoch, MlsArtifactReceiveError> {
    let reloaded =
        load_openmls_group_from_canonical_state(&preview.next_group).map_err(|error| {
            MlsArtifactReceiveError::Crypto(crate::MlsArtifactCryptoError::MergedEpochGroupReload(
                error,
            ))
        })?;
    let exporter_secret = reloaded
        .exporter_secret_for_stream(stream_id)
        .map_err(|error| {
            MlsArtifactReceiveError::Crypto(crate::MlsArtifactCryptoError::MergedEpochStreamExport(
                error,
            ))
        })?;
    Ok(OpenMlsPersistedEpoch {
        scope_id: scope_id.to_string(),
        stream_id: stream_id.to_string(),
        epoch: preview.next_group.epoch,
        serialized_group_state: preview.next_group.serialized_group_state.clone(),
        exporter_secret: OpenMlsExporterSecret::from_bytes(exporter_secret).map_err(|error| {
            MlsArtifactReceiveError::Crypto(
                crate::MlsArtifactCryptoError::MergedEpochExporterMaterial(error),
            )
        })?,
    })
}

pub(crate) fn gate_group_tree_against_authority(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    next_authority: &SyncStreamAuthorityState,
    leaves: &[OpenMlsLeafIdentity],
    epoch: u64,
) -> Result<(), TransitionRefusal> {
    let active_devices = next_authority
        .devices
        .iter()
        .filter(|device| {
            device.device_state == SyncDeviceState::Active
                && MembershipLifecycle::epoch_is_active(
                    device.granted_at_epoch,
                    device.revoked_at_epoch,
                    epoch,
                )
        })
        .collect::<Vec<_>>();
    let leaf_keys = leaves
        .iter()
        .map(|leaf| leaf.signature_key.as_slice())
        .collect::<BTreeSet<_>>();
    let device_keys = active_devices
        .iter()
        .map(|device| device.signing_public_key.as_slice())
        .collect::<BTreeSet<_>>();
    if leaf_keys.len() != leaves.len()
        || device_keys.len() != active_devices.len()
        || leaf_keys != device_keys
    {
        return Err(TransitionRefusal::TreeDiffersFromAuthority);
    }
    for leaf in leaves {
        let verified = active_devices
            .iter()
            .find(|device| device.signing_public_key == leaf.signature_key)
            .and_then(|device| {
                let participant = next_authority.participants.iter().find(|participant| {
                    participant.participant_id == device.participant_id
                        && participant.member_state == SyncMemberState::Active
                        && !participant.account_binding_public_key.is_empty()
                        && MembershipLifecycle::epoch_is_active(
                            participant.granted_at_epoch,
                            participant.removed_at_epoch,
                            epoch,
                        )
                })?;
                let authority_generation =
                    match unverified_identity_from_facets_mls_credential_chain(
                        &leaf.credential_bytes,
                    ) {
                        Ok(identity) => identity.authority_generation,
                        Err(error) => {
                            diagnostics.record_runtime_local_failure(
                                "mls-received-epoch",
                                crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY,
                                crate::diagnostics::runtime_mls_certificate_error_class(&error),
                                false,
                            );
                            return None;
                        }
                    };
                match verify_facets_mls_credential_chain(
                    &leaf.credential_bytes,
                    &FacetsMlsCredentialChainValidationContext {
                        expected_account_binding_public_key: participant
                            .account_binding_public_key
                            .clone(),
                        expected_account_id: participant.account_subject.clone(),
                        expected_device_id: None,
                        expected_device_binding_id: device.device_binding_id.clone(),
                        expected_participant_id: None,
                        expected_mls_leaf_signing_public_key: device.signing_public_key.clone(),
                        current_authority_generation: authority_generation,
                    },
                ) {
                    Ok(verified) => Some(verified),
                    Err(error) => {
                        diagnostics.record_runtime_local_failure(
                            "mls-received-epoch",
                            crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY,
                            crate::diagnostics::runtime_mls_certificate_error_class(&error),
                            false,
                        );
                        None
                    }
                }
            });
        if verified.is_none() {
            return Err(TransitionRefusal::TreeDiffersFromAuthority);
        }
    }
    Ok(())
}

fn map_transition_replay_error(
    error: facets_sync::ReplayApplyError<RelayClientError, crate::RuntimeStoreAccessError>,
) -> MlsArtifactReceiveError {
    match error {
        facets_sync::ReplayApplyError::Transport(error) => MlsArtifactReceiveError::Relay {
            request: crate::RuntimeDiagnosticStage::TRANSITION_CONTROL_READ,
            error,
        },
        facets_sync::ReplayApplyError::Sink(error) => MlsArtifactReceiveError::Store(error),
        facets_sync::ReplayApplyError::HistoryReplaced => {
            MlsArtifactReceiveError::Store(StoreError::RelayHistoryReplaced.into())
        }
        facets_sync::ReplayApplyError::NumericRange => {
            MlsArtifactReceiveError::Store(StoreError::NumericRange { field: facets_store::StoreNumericField::MlsMlsReceivedEpochApplicationMapTransitionReplayErrorCheckRange, prior_cause: None }.into())
        }
    }
}

pub use facets_runtime_foundation::TransitionRefusal;
pub use facets_runtime_foundation::TransitionStep;
pub use facets_runtime_foundation::TransitionWait;

fn removal_retires_a_device_of_its_own_participant(
    current_authority: &facets_store::StoredSyncAuthorityState,
    removals: &[facets_crypto::OpenMlsRemovalProposal],
) -> bool {
    let device_for = |signing_public_key: &[u8]| {
        current_authority
            .authority
            .devices
            .iter()
            .find(|device| device.signing_public_key == signing_public_key)
    };
    let [removal] = removals else {
        return false;
    };
    match (
        device_for(&removal.sender_mls_signature_key),
        device_for(&removal.removed_mls_signature_key),
    ) {
        (Some(sender), Some(removed)) => {
            sender.participant_id == removed.participant_id && sender.device_id != removed.device_id
        }
        _ => false,
    }
}
