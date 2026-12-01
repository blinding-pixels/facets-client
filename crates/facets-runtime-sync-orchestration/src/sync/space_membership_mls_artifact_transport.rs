use facets_crypto::{
    join_openmls_group_from_welcome, load_openmls_group_from_canonical_state,
    OpenMlsExporterSecret, OpenMlsPersistedEpoch,
};
use facets_runtime_foundation::runtime_capabilities::space_authority_change_delivery::{
    AuthorityChangeCatchUp, AuthorityChangeCatchUpError, CatchUp, FrozenRelayHeads,
};
use facets_runtime_foundation::runtime_foundation::spaces_mls_artifact_receive_contracts::report_mls_artifact_receive_failure;
use facets_store::{
    openmls_key_package_content_identity, NewSyncKeyingEpoch, NewSyncMlsArtifactUpload, StoreError,
};
use facets_sync::{
    AsyncRelayTransport, HttpRelayClient, MlsArtifactKind, MlsWelcomeArtifactPayload,
    ReadMlsArtifactsForDeviceRequest, ReadMlsArtifactsForDeviceResponse, RelayClientError,
    ReplayApplyError, StoredMlsArtifact, SubmitMlsArtifact,
};

pub use facets_runtime_foundation::runtime_foundation::mls_artifact_read_contracts::{
    JoinerWelcomeMlsArtifactsOutcome, MlsArtifactReceiveReport,
};

enum JoinerWelcomeArtifactOutcome {
    Processed,
    WelcomeNotAddressed,
}

pub use facets_runtime_foundation::runtime_foundation::mls_artifact_read_transport_port::MlsArtifactReadTransport;

pub struct RelayMlsArtifactReader {
    admission_lookup: std::sync::Arc<dyn InviteEnvelopeAdmissionLookup>,
    config: facets_sync::RelayClientConfig,
    control_plane_headers: facets_sync::RelayControlPlaneHeaders,
}

impl RelayMlsArtifactReader {
    pub fn new(
        config: facets_sync::RelayClientConfig,
        control_plane_headers: facets_sync::RelayControlPlaneHeaders,
        admission_lookup: std::sync::Arc<dyn InviteEnvelopeAdmissionLookup>,
    ) -> Result<Self, RelayClientError> {
        Ok(Self {
            admission_lookup,
            config,
            control_plane_headers,
        })
    }
}

impl MlsArtifactReadTransport for RelayMlsArtifactReader {
    fn read_mls_artifacts_for_device(
        &mut self,
        request: ReadMlsArtifactsForDeviceRequest,
    ) -> Result<ReadMlsArtifactsForDeviceResponse, RelayClientError> {
        let config = self.config.clone();
        std::thread::scope(|scope| {
            scope
                .spawn(move || read_mls_artifacts_on_owned_runtime(config, request))
                .join()
                .unwrap_or_else(|_| {
                    Err(RelayClientError::Transport(
                        "mls-artifact-read-worker-join-failed".into(),
                    ))
                })
        })
    }

    fn devices_admitted_for_invite_envelope(
        &mut self,
        envelope_id: &str,
    ) -> Result<Vec<String>, RelayClientError> {
        let config = self.config.clone();
        let headers = &self.control_plane_headers;
        let admission_lookup = std::sync::Arc::clone(&self.admission_lookup);
        std::thread::scope(|scope| {
            scope
                .spawn(move || admission_lookup.lookup(config, headers, envelope_id))
                .join()
                .unwrap_or_else(|_| {
                    Err(RelayClientError::Transport(
                        "invite-envelope-admission-worker-join-failed".into(),
                    ))
                })
        })
    }

    fn relay_reachable(&mut self) -> Result<(), RelayClientError> {
        relay_reachable(self.config.clone())
    }
}

pub fn relay_reachable_through(
    transport: Option<&mut (dyn MlsArtifactReadTransport + '_)>,
    configured: Option<facets_sync::RelayClientConfig>,
) -> Result<(), RelayClientError> {
    match (transport, configured) {
        (Some(transport), _) => transport.relay_reachable(),
        (None, Some(config)) => relay_reachable(config),
        (None, None) => Ok(()),
    }
}

fn relay_reachable(config: facets_sync::RelayClientConfig) -> Result<(), RelayClientError> {
    std::thread::scope(|scope| {
        scope
            .spawn(move || {
                let executor = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|error| RelayClientError::Transport(error.into()))?;
                let mut client = executor.block_on(async { HttpRelayClient::new(config) })?;
                executor.block_on(client.health_async())
            })
            .join()
            .unwrap_or_else(|_| {
                Err(RelayClientError::Transport(
                    "relay-health-worker-join-failed".into(),
                ))
            })
    })
}

fn read_mls_artifacts_on_owned_runtime(
    config: facets_sync::RelayClientConfig,
    request: ReadMlsArtifactsForDeviceRequest,
) -> Result<ReadMlsArtifactsForDeviceResponse, RelayClientError> {
    let executor = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| RelayClientError::Transport(error.into()))?;
    let mut client = executor.block_on(async { HttpRelayClient::new(config) })?;
    executor.block_on(client.read_mls_artifacts_for_device_async(request))
}

impl<H: crate::sync::SyncAuthorityProgressionHost>
    crate::sync::RuntimeSyncAuthorityProgression<'_, H>
{
    pub async fn resolve_removal_boundaries_before_merge_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        artifact: &StoredMlsArtifact,
        transport: &mut T,
        live_generation: Option<u64>,
    ) -> Result<(), MlsArtifactReceiveError>
    where
        T: AsyncRelayTransport<Error = RelayClientError> + ?Sized,
    {
        let cutoff = self
            .host
            .security_removal_cutoff_for_commit(scope_id, stream_id, artifact)?;
        let heads = cutoff.frozen_heads;
        if heads.is_empty() {
            return Ok(());
        }

        let progress = self
            .host
            .catch_up_through(
                transport,
                AuthorityChangeCatchUp::Removal {
                    scope_id: scope_id.clone(),
                    stream_id: stream_id.to_string(),
                    removal_epoch: artifact.epoch,
                    frozen_heads: FrozenRelayHeads {
                        heads: heads.clone(),
                    },
                    removes_this_device: cutoff.removes_this_device,
                    live_generation,
                },
            )
            .await
            .map_err(|error| match error {
                AuthorityChangeCatchUpError::Artifact(error) => error,
                AuthorityChangeCatchUpError::Replay(error) => {
                    map_removal_boundary_replay_error(error)
                }
            })?;
        if matches!(progress, CatchUp::Reached(_)) {
            return Ok(());
        }
        match crate::sync::removed_device_row_line::unresolved_removal_cutoff(
            self.diagnostics,
            self.store,
            scope_id,
            stream_id,
            &heads,
            cutoff.removes_this_device,
        ) {
            Ok(None) => Ok(()),
            Ok(Some(_)) => Err(MlsArtifactReceiveError::RemovalCatchupPending),
            Err(error) => {
                report_mls_artifact_receive_failure(
                    self.diagnostics,
                    crate::RuntimeDiagnosticStage::REMOVAL_FRONTIER_POSTCHECK,
                    &error,
                );
                Err(error)
            }
        }
    }

    pub async fn read_existing_device_mls_artifacts_with_transport_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        target_device_id: &str,
        transport: &mut T,
    ) -> Result<ReadMlsArtifactsForDeviceResponse, MlsArtifactReceiveError>
    where
        T: AsyncMlsArtifactReadTransport + ?Sized,
    {
        let held_epoch = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(
                    facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                )
            })?
            .load_latest_sync_keying_epoch(scope_id, stream_id)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
            .map(|stored| stored.epoch.epoch);
        self.read_device_mls_artifacts_after_epoch_async(
            scope_id,
            stream_id,
            target_device_id,
            held_epoch.and_then(|epoch| epoch.checked_sub(1)),
            transport,
        )
        .await
    }

    pub async fn read_device_mls_artifacts_after_epoch_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        target_device_id: &str,
        since_epoch_exclusive: Option<u64>,
        transport: &mut T,
    ) -> Result<ReadMlsArtifactsForDeviceResponse, MlsArtifactReceiveError>
    where
        T: AsyncMlsArtifactReadTransport + ?Sized,
    {
        let response = transport
            .read_mls_artifacts_for_device_async(ReadMlsArtifactsForDeviceRequest {
                scope_id: scope_id.clone(),
                stream_id: stream_id.to_string(),
                target_device_id: target_device_id.to_string(),
                since_epoch_exclusive,
                member_registration: None,
            })
            .await
            .map_err(|error| {
                self.host.record_runtime_relay_failure(
                    "mls-artifact-receive",
                    crate::RuntimeDiagnosticStage::ARTIFACT_READ,
                    &error,
                );
                MlsArtifactReceiveError::Relay {
                    request: crate::RuntimeDiagnosticStage::ARTIFACT_READ,
                    error,
                }
            })?;
        Ok(response)
    }

    pub fn process_joiner_welcome_mls_artifacts_response_for_candidate(
        &self,
        space_id: &facets_sync::SpaceId,
        account_subject: &str,
        participant_id: &str,
        device_id: &str,
        device_binding_id: &str,
        key_package_sha256: &str,
        mut response: ReadMlsArtifactsForDeviceResponse,
    ) -> Result<JoinerWelcomeMlsArtifactsOutcome, MlsArtifactReceiveError> {
        response
            .artifacts
            .sort_by_key(|artifact| (artifact.epoch, artifact.kind == MlsArtifactKind::Commit));
        let mut report = MlsArtifactReceiveReport {
            fetched: response.artifacts.len(),
            ..MlsArtifactReceiveReport::default()
        };
        let mut welcome_not_addressed = false;
        for artifact in response.artifacts {
            match artifact.kind {
                MlsArtifactKind::Commit => {}
                MlsArtifactKind::Welcome => {
                    report.welcomes_observed += 1;
                    let outcome = self.process_joiner_welcome_artifact(
                        space_id,
                        account_subject,
                        participant_id,
                        device_id,
                        device_binding_id,
                        key_package_sha256,
                        &response.scope_id,
                        &response.stream_id,
                        &response.target_device_id,
                        artifact,
                    )?;
                    match outcome {
                        JoinerWelcomeArtifactOutcome::Processed => {
                            report.welcomes_processed += 1;
                            return Ok(JoinerWelcomeMlsArtifactsOutcome::Processed(report));
                        }
                        JoinerWelcomeArtifactOutcome::WelcomeNotAddressed => {
                            welcome_not_addressed = true;
                        }
                    }
                }
            }
        }
        if welcome_not_addressed {
            Ok(JoinerWelcomeMlsArtifactsOutcome::WelcomeNotAddressed(
                report,
            ))
        } else {
            Ok(JoinerWelcomeMlsArtifactsOutcome::Processed(report))
        }
    }

    pub fn existing_device_commit_already_applied(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        artifact: &StoredMlsArtifact,
    ) -> Result<bool, MlsArtifactReceiveError> {
        self.host
            .existing_device_access_commit_already_applied(scope_id, stream_id, artifact)
    }

    pub fn authenticate_terminal_self_removal_commit(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        removed_at_epoch: u64,
        commit_payload: &[u8],
        closure: Option<facets_crypto::OpenMlsSpaceClosureMarker>,
        update_path_present: bool,
        retired_by_own_device: bool,
    ) -> Result<AuthenticatedTerminalSelfRemovalCommit, MlsArtifactReceiveError> {
        let now = facets_sync::positive_unix_time_ms().ok_or(MlsArtifactReceiveError::Store(
            StoreError::NumericRange { field: facets_store::StoreNumericField::SyncSpaceMembershipMlsArtifactTransportAuthenticateTerminalSelfRemovalCommitCheckClock, prior_cause: None }.into(),
        ))?;
        let proof = AuthenticatedTerminalSelfRemovalCommit::from_validated_self_removal_commit(
            scope_id.clone(),
            stream_id.to_string(),
            removed_at_epoch,
            closure.map(
                |marker| facets_store::StoredSyncMlsProcessedCommitEvidence {
                    epoch: removed_at_epoch,
                    commit_identity: Some(facets_crypto::mls_commit_sha256_hex(commit_payload)),
                    authenticated_closure: Some(marker),
                    update_path_present,
                    applied: false,
                    created_at_unix_ms: now,
                },
            ),
            retired_by_own_device,
        );
        if proof.authenticated_closure_evidence().is_some() {
            self.host
                .record_received_space_access_closure(&proof, false)?;
        }
        Ok(proof)
    }

    pub fn load_deferred_space_closure(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<AuthenticatedTerminalSelfRemovalCommit>, MlsArtifactReceiveError> {
        self.host
            .load_deferred_space_access_closure(scope_id, stream_id)
    }

    pub fn apply_authenticated_terminal_self_removal_commit(
        &self,
        proof: AuthenticatedTerminalSelfRemovalCommit,
    ) -> Result<(), MlsArtifactReceiveError> {
        self.host
            .apply_authenticated_terminal_space_access_commit(proof)
    }

    fn process_joiner_welcome_artifact(
        &self,
        space_id: &facets_sync::SpaceId,
        account_subject: &str,
        participant_id: &str,
        device_id: &str,
        device_binding_id: &str,
        key_package_sha256: &str,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        target_device_id: &str,
        artifact: StoredMlsArtifact,
    ) -> Result<JoinerWelcomeArtifactOutcome, MlsArtifactReceiveError> {
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(
                    facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                )
            })?
            .ensure_space_scope_not_closed(scope_id)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
        if artifact.target_device_id.as_deref() != Some(target_device_id) {
            self.host.record_recipient_join_local_failure(
                crate::RuntimeDiagnosticStage::WELCOME_TARGET_VALIDATION,
                crate::RuntimeDiagnosticErrorClass::TARGET_MISMATCH,
            );
            return Err(MlsArtifactReceiveError::Store(
                StoreError::InvalidKeyingState.into(),
            ));
        }
        let welcome: MlsWelcomeArtifactPayload = serde_json::from_slice(&artifact.payload)
            .map_err(|error| {
                MlsArtifactReceiveError::Decode(
                    crate::JsonFailureSite::MlsWelcomePayloadJson.class(error.classify()),
                )
            })?;
        let key_package_state = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(
                    facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                )
            })?
            .load_openmls_key_package_state(key_package_sha256)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
        let Some(key_package_state) = key_package_state else {
            self.host.record_recipient_join_local_failure(
                crate::RuntimeDiagnosticStage::WELCOME_KEY_PACKAGE_LOAD,
                crate::RuntimeDiagnosticErrorClass::NOT_FOUND,
            );
            return Err(MlsArtifactReceiveError::Store(
                StoreError::InvalidKeyingState.into(),
            ));
        };
        if key_package_state.account_subject != account_subject
            || key_package_state.device_id != device_id
            || key_package_state.device_binding_id != device_binding_id
            || (key_package_state.used_at_unix_ms.is_some() && !key_package_state.last_resort())
            || openmls_key_package_content_identity(&key_package_state.key_package_bytes)
                .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
                != key_package_sha256
        {
            self.host.record_recipient_join_local_failure(
                crate::RuntimeDiagnosticStage::WELCOME_KEY_PACKAGE_VALIDATION,
                crate::RuntimeDiagnosticErrorClass::IDENTITY_OR_LIFECYCLE_MISMATCH,
            );
            return Err(MlsArtifactReceiveError::Store(
                StoreError::InvalidKeyingState.into(),
            ));
        }
        let joined = match join_openmls_group_from_welcome(
            scope_id,
            &welcome.welcome_bytes,
            &key_package_state.provider_state_bytes,
            artifact.epoch,
            &key_package_state.mls_leaf_signing_public_key,
        ) {
            Ok(joined) => joined,
            Err(facets_crypto::EnvelopeCryptoError::WelcomeNotAddressed) => {
                return Ok(JoinerWelcomeArtifactOutcome::WelcomeNotAddressed)
            }
            Err(error) => {
                return Err(MlsArtifactReceiveError::Crypto(
                    crate::MlsArtifactCryptoError::WelcomeJoin(error),
                ))
            }
        };
        let reloaded = load_openmls_group_from_canonical_state(&joined.group).map_err(|error| {
            MlsArtifactReceiveError::Crypto(crate::MlsArtifactCryptoError::WelcomeGroupReload(
                error,
            ))
        })?;
        let exporter_secret = reloaded
            .exporter_secret_for_stream(stream_id)
            .map_err(|error| {
                MlsArtifactReceiveError::Crypto(crate::MlsArtifactCryptoError::WelcomeStreamExport(
                    error,
                ))
            })?;
        let epoch = OpenMlsPersistedEpoch {
            scope_id: scope_id.to_string(),
            stream_id: stream_id.to_string(),
            epoch: joined.group.epoch,
            serialized_group_state: joined.group.serialized_group_state,
            exporter_secret: OpenMlsExporterSecret::from_bytes(exporter_secret).map_err(
                |error| {
                    MlsArtifactReceiveError::Crypto(
                        crate::MlsArtifactCryptoError::WelcomeExporterMaterial(error),
                    )
                },
            )?,
        };
        let installed_at_unix_ms =
            self.host
                .now_unix_ms()
                .ok_or(MlsArtifactReceiveError::Store(
                    StoreError::NumericRange {
                        field: facets_store::StoreNumericField::SyncJoinerWelcomeInstallCheckClock,
                        prior_cause: None,
                    }
                    .into(),
                ))?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(crate::RuntimeStoreAccessError::Store(error))
            })?;
        if let Err(error) = store.mark_openmls_key_package_state_used_for_joiner_welcome(
            &key_package_state.key_package_sha256,
            space_id,
            participant_id,
            NewSyncKeyingEpoch {
                epoch,
                created_at_unix_ms: installed_at_unix_ms,
            },
        ) {
            drop(store);
            return Err(self.joiner_welcome_store_failure(
                crate::RuntimeDiagnosticStage::WELCOME_INSTALL_RECORD,
                error,
            ));
        }
        Ok(JoinerWelcomeArtifactOutcome::Processed)
    }

    fn joiner_welcome_store_failure(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: StoreError,
    ) -> MlsArtifactReceiveError {
        let error_class = if matches!(error, StoreError::StoreUnavailable { .. }) {
            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
        } else {
            crate::RuntimeDiagnosticErrorClass::STORE_VALIDATION
        };
        self.host
            .record_recipient_join_local_failure(stage, error_class);
        MlsArtifactReceiveError::Store(error.into())
    }
}

pub(super) fn map_removal_boundary_replay_error(
    error: ReplayApplyError<RelayClientError, crate::RuntimeStoreAccessError>,
) -> MlsArtifactReceiveError {
    match error {
        ReplayApplyError::Transport(error) => MlsArtifactReceiveError::Relay {
            request: crate::RuntimeDiagnosticStage::REMOVAL_BOUNDARY_REPLAY,
            error,
        },
        ReplayApplyError::Sink(error) => MlsArtifactReceiveError::Store(error),
        ReplayApplyError::HistoryReplaced => {
            MlsArtifactReceiveError::Store(StoreError::RelayHistoryReplaced.into())
        }
        ReplayApplyError::NumericRange => {
            MlsArtifactReceiveError::Store(StoreError::NumericRange { field: facets_store::StoreNumericField::SyncSpaceMembershipMlsArtifactTransportMapRemovalBoundaryReplayErrorCheckRange, prior_cause: None }.into())
        }
    }
}

pub fn submit_artifacts_from_candidate_upload(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    upload: &NewSyncMlsArtifactUpload,
) -> Result<Vec<SubmitMlsArtifact>, StoreError> {
    let removal_manifest = upload
        .removal_manifest_bytes
        .as_deref()
        .map(serde_json::from_slice)
        .transpose()
        .map_err(|error| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RELAY_SUBMIT,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MEMBERSHIP_CANDIDATE_REMOVAL_MANIFEST_DECODE,
                crate::JsonFailureSite::SyncCauseJson.class(error.classify()),
                false,
            );
            StoreError::InvalidKeyingState
        })?;
    let mut artifacts = vec![SubmitMlsArtifact {
        kind: MlsArtifactKind::Commit,
        epoch: upload.epoch,
        target_device_id: None,
        payload: upload.commit_bytes.clone(),
        removal_manifest,
    }];
    match (
        upload.welcome_target_device_id.as_deref(),
        upload.welcome_bytes.as_deref(),
    ) {
        (None, None) => {}
        (Some(target_device_id), Some(welcome_bytes)) => {
            let payload = serde_json::to_vec(&MlsWelcomeArtifactPayload {
                welcome_bytes: welcome_bytes.to_vec(),
            })
            .map_err(|error| {
                diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RELAY_SUBMIT,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MEMBERSHIP_CANDIDATE_WELCOME_ENCODE,
                crate::JsonFailureSite::SyncCauseJson.class(error.classify()),
                false,
            );
                StoreError::InvalidKeyingState
            })?;
            artifacts.push(SubmitMlsArtifact {
                kind: MlsArtifactKind::Welcome,
                epoch: upload.epoch,
                target_device_id: Some(target_device_id.to_string()),
                payload,
                removal_manifest: None,
            });
        }
        _ => return Err(StoreError::InvalidKeyingState),
    }
    Ok(artifacts)
}

pub use facets_runtime_foundation::runtime_foundation::spaces_mls_artifact_receive_contracts::{
    AuthenticatedTerminalSelfRemovalCommit, MlsArtifactCryptoError, MlsArtifactReceiveError,
};

pub use facets_runtime_foundation::runtime_foundation::mls_artifact_read_transport_port::AsyncMlsArtifactReadTransport;
pub use facets_runtime_foundation::MlsArtifactReadFuture;

pub trait InviteEnvelopeAdmissionLookup: Send + Sync + 'static {
    fn lookup(
        &self,
        config: facets_sync::RelayClientConfig,
        headers: &facets_sync::RelayControlPlaneHeaders,
        envelope_id: &str,
    ) -> Result<Vec<String>, RelayClientError>;
}
