use super::apply_relay_replay::max_option_u64;
use super::{
    apply_recorded_sync_outbox_resolution, envelope_size, parse_relay_signed_header,
    run_blocking_sync_phase, settled_outbox_resolution, AsyncRelayTransport, DrainConfig,
    DrainError, DrainReport, PublishEnvelopeRequest, RecordedClaimedSyncOutbox,
    RecordedClaimedSyncOutboxResolution, RelayFailureClass, ReplayApplyError,
    RuntimeSyncAuthorityGrantSource, RuntimeSyncStartError, StoreError, SyncAuthorityState,
};
use facets_sync::{AttemptReport, ProcessWait, RefusalReason, RetryReason, Wait};

const MAX_RELAY_CONFLICT_EXACT_RETRY_ATTEMPTS: u64 = 5;

impl<H: crate::sync::OrderedLaneRuntimeHost> crate::sync::RuntimeOrderedLaneEngine<'_, H> {
    fn native_logical_coordinates_for_claimed_outbox_item(
        &self,
        claimed: &facets_store::StoredSyncOutboxItem,
    ) -> Result<(String, facets_crypto::EnvelopeKind), crate::RuntimeStoreAccessError> {
        match (
            claimed.native_logical_stream_id.clone(),
            claimed.native_logical_kind,
        ) {
            (Some(stream_id), Some(kind)) => Ok((stream_id, kind)),
            _ => Err(crate::RuntimeStoreAccessError::Store(
                StoreError::InvalidEnvelope {
                    cause: facets_store::StoreEnvelopeCause::Direct,
                },
            )),
        }
    }

    pub(super) fn space_grant_for_sync_outbox_authority(
        &self,
        authority: &SyncAuthorityState,
        source: RuntimeSyncAuthorityGrantSource,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        RuntimeSyncStartError,
    > {
        if super::space_document_lane_space_id(&authority.stream_id).is_some() {
            return self
                .host
                .validated_projected_document_lane_grant_for_authority(
                    authority,
                    facets_store::DocumentLaneEntitlement::ActiveMember,
                );
        }
        match source {
            RuntimeSyncAuthorityGrantSource::MembershipLifecycle
            | RuntimeSyncAuthorityGrantSource::RemovalCutoffReplay => {
                Err(RuntimeSyncStartError::SpaceGrantRequired)
            }
            RuntimeSyncAuthorityGrantSource::Persisted => {
                self.host.persisted_space_grant_for_authority(
                    &authority.scope_id,
                    &authority.stream_id,
                    authority.accepted_epoch,
                )
            }
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn drain_sync_outbox<T>(
        &self,
        transport: &mut T,
        config: DrainConfig,
        now_unix_ms: u64,
    ) -> Result<
        DrainReport,
        DrainError<crate::RuntimeStoreAccessError, T::Error, crate::RuntimeDiagnosticErrorClass>,
    >
    where
        T: AsyncRelayTransport + ?Sized,
    {
        facets_runtime_foundation::test_support::block_on_async(
            self.drain_sync_outbox_detached_generation_async(
                transport,
                config,
                now_unix_ms,
                None,
                None,
                None,
                RuntimeSyncAuthorityGrantSource::Persisted,
                None,
                None,
            ),
        )
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn drain_sync_outbox_expecting_exact_item_for_authority<T>(
        &self,
        transport: &mut T,
        now_unix_ms: u64,
        authority: &SyncAuthorityState,
        expected_author: crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
    ) -> Result<
        DrainReport,
        DrainError<crate::RuntimeStoreAccessError, T::Error, crate::RuntimeDiagnosticErrorClass>,
    >
    where
        T: AsyncRelayTransport + ?Sized,
    {
        facets_runtime_foundation::test_support::block_on_async(
            self.drain_sync_outbox_detached_generation_async(
                transport,
                DrainConfig {
                    batch_limit: 1,
                    ..DrainConfig::default()
                },
                now_unix_ms,
                Some(authority),
                None,
                None,
                RuntimeSyncAuthorityGrantSource::Persisted,
                Some(expected_author),
                None,
            ),
        )
    }

    pub(super) async fn drain_sync_outbox_for_authority_generation_async<T>(
        &self,
        transport: &mut T,
        config: DrainConfig,
        now_unix_ms: u64,
        authority: &SyncAuthorityState,
        generation: Option<u64>,
        live_generation: Option<u64>,
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
        lane_read_through_relay_head: Option<u64>,
    ) -> Result<
        DrainReport,
        DrainError<crate::RuntimeStoreAccessError, T::Error, crate::RuntimeDiagnosticErrorClass>,
    >
    where
        T: AsyncRelayTransport + ?Sized,
    {
        if self.sync.product_service_is_stopped() {
            return Ok(DrainReport::default());
        }
        self.drain_sync_outbox_detached_generation_async(
            transport,
            config,
            now_unix_ms,
            Some(authority),
            generation,
            live_generation,
            authority_grant_source,
            None,
            lane_read_through_relay_head,
        )
        .await
    }

    async fn drain_sync_outbox_detached_generation_async<T>(
        &self,
        transport: &mut T,
        config: DrainConfig,
        now_unix_ms: u64,
        authority: Option<&SyncAuthorityState>,
        generation: Option<u64>,
        live_generation: Option<u64>,
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
        explicit_expected_author: Option<
            crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        >,
        lane_read_through_relay_head: Option<u64>,
    ) -> Result<
        DrainReport,
        DrainError<crate::RuntimeStoreAccessError, T::Error, crate::RuntimeDiagnosticErrorClass>,
    >
    where
        T: AsyncRelayTransport + ?Sized,
    {
        self.host
            .ensure_local_store_open()
            .map_err(DrainError::Outbox)?;
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(|error| crate::RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: error.into(),
            })
            .map_err(DrainError::Outbox)?;
        let mut report = DrainReport::default();
        let expected_author = match (explicit_expected_author, authority) {
            (Some(grant), Some(_)) => Some(grant),
            (Some(_), None) => {
                return Err(DrainError::Invariant(
                    crate::RuntimeDiagnosticErrorClass::SYNC_RECOVERY_AUTHORITY_INVALID,
                ))
            }
            (None, Some(authority)) => Some(
                run_blocking_sync_phase(|| {
                    self.space_grant_for_sync_outbox_authority(authority, authority_grant_source)
                })
                .map_err(|error| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_OUTBOX_DRAIN_GENERATION_CAPABILITY_AUTHORIZATION_1, crate::RuntimeDiagnosticErrorClass::sync_start_source_cause_diagnostic_class(&error), false);
crate::RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::SyncOutboxSpaceGrantAuthorizationFailed,
                }
})
                .map_err(DrainError::Outbox)?,
            ),
            (None, None) => None,
        };
        if config.batch_limit == 0 {
            return Ok(report);
        }

        while report.claimed < config.batch_limit {
            self.ensure_sync_generations_current(None, live_generation)
                .map_err(|error| DrainError::Outbox(error.into()))?;
            let claimed = run_blocking_sync_phase(
                || -> Result<
                    Option<facets_store::StoredSyncOutboxItem>,
                    DrainError<crate::RuntimeStoreAccessError, T::Error, crate::RuntimeDiagnosticErrorClass>,
                > {
                let mut store = self
                    .store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics).map_err(|error| DrainError::Outbox(facets_runtime_foundation::RuntimeStoreAccessError::Store(error)))?;
                match authority {
                    Some(authority) => store
                        .claim_next_sync_outbox_item_for_owner_and_stream(
                            now_unix_ms,
                            self.sync.outbox_claim_owner_id(),
                            &authority.scope_id,
                            &authority.stream_id,
                        )
                        .map_err(|error| DrainError::Outbox(error.into())),
                    None => store
                        .claim_next_sync_outbox_item_for_owner(
                            now_unix_ms,
                            self.sync.outbox_claim_owner_id(),
                        )
                        .map_err(|error| DrainError::Outbox(error.into())),
                }
            })?;
            let Some(mut claimed) = claimed else {
                break;
            };
            report.claimed += 1;
            let claimed_outbox_id = claimed.outbox_id;
            let claimed_attempt_count = claimed.attempt_count;
            let sent_retry = claimed.status == facets_store::SyncOutboxStatus::Sent;
            let claimed_file_tree_epoch_reauthor =
                ClaimedOutboxEpochReauthorContext::from(&claimed);
            let document_lane_outbox = claimed.authorship.envelope().protection_profile()
                == facets_sync::SyncProtectionProfile::SpaceDocumentEpoch;
            let files_lane_outbox = authority.is_some_and(|authority| {
                claimed.native_logical_stream_id.as_deref()
                    == Some(facets_sync::files_tree_stream_id(&authority.space_id).as_str())
            }) || expected_author.as_ref().is_some_and(|grant| {
                claimed.native_logical_stream_id.as_deref()
                    == Some(facets_sync::files_tree_stream_id(&grant.space_id).as_str())
            });
            let outbox_lane_kind = if document_lane_outbox {
                "document"
            } else if files_lane_outbox {
                "files-tree"
            } else {
                "native"
            };
            let mut document_lane_publish_acknowledged = false;
            let mut cancellation_cleanup = ClaimedSyncOutboxCancellationCleanup::new(
                self.diagnostics.runtime_diagnostics_handle(),
                std::sync::Arc::clone(self.store),
                claimed_outbox_id,
                self.sync.outbox_claim_owner_id().to_string(),
                now_unix_ms,
            );
            if let Some(grant) = expected_author.as_ref() {
                if outbox_row_sealed_for_older_epoch(&claimed, grant, files_lane_outbox) {
                    let settled = self.settle_claimed_row_sealed_for_older_epoch(
                        &claimed,
                        &claimed_file_tree_epoch_reauthor,
                        grant,
                        authority,
                        files_lane_outbox,
                        lane_read_through_relay_head,
                        now_unix_ms,
                    )?;
                    cancellation_cleanup.disarm();
                    match settled {
                        OlderEpochRowSettlement::Resealed => {
                            record_sync_outbox_deferred(
                                self,
                                crate::RuntimeDiagnosticStage::OUTBOX_DEFER_EPOCH_REAUTHOR,
                            );
                            continue;
                        }
                        OlderEpochRowSettlement::Refused => {
                            report.refused_for_lost_publish += 1;
                            continue;
                        }
                        OlderEpochRowSettlement::Waiting => {
                            report.retryable_failures += 1;
                            return Ok(report);
                        }
                    }
                }
            }
            if let Some(payload_bytes) = claimed.authorship.pending_payload().map(<[u8]>::to_vec) {
                let grant = expected_author.as_ref().ok_or(
                    crate::RuntimeStoreAccessError::SyncGateFailed {
                        state: self.authority.state(),
                        reason: crate::SyncGateRefusal::SpaceGrantRequired,
                    },
                );
                match (
                    claimed.authorship.envelope().protection_profile(),
                    claimed.authorship.envelope().kind,
                ) {
                    (
                        facets_sync::SyncProtectionProfile::SpaceDocumentEpoch,
                        facets_crypto::EnvelopeKind::Update | facets_crypto::EnvelopeKind::Snapshot,
                    ) => {
                        let resealed = run_blocking_sync_phase(|| {
                            grant
                                .map_err(crate::DocumentLaneAuthorshipError::from)
                                .and_then(|_| {
                                    self.host.reauthor_claimed_document_lane_body(
                                        &claimed,
                                        payload_bytes,
                                    )
                                })
                        });
                        let envelope = match resealed {
                            Ok(envelope) => envelope,
                            Err(crate::DocumentLaneAuthorshipError::Authorship(
                                error @ (crate::RuntimeStoreAccessError::LocalStoreNotOpen {
                                    ..
                                }
                                | crate::RuntimeStoreAccessError::Store(
                                    StoreError::StoreUnavailable { .. },
                                )),
                            )) => {
                                self.diagnostics.record_store_access_error_causes(
                                    crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                                    &error,
                                );
                                return Err(DrainError::Outbox(
                                    StoreError::StoreUnavailable {
                                        cause: facets_store::StoreUnavailableCause::Direct,
                                        prior_cause: None,
                                    }
                                    .into(),
                                ));
                            }
                            Err(error) => {
                                self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_OUTBOX_DOCUMENT_REAUTHOR, error.diagnostic_class(), false);
                                defer_claimed_outbox_until_retry(
                                    self,
                                    claimed_outbox_id,
                                    claimed_attempt_count,
                                    now_unix_ms,
                                    AttemptReport::NotPrepared(RetryReason::LocalPreparation),
                                    Some(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH),
                                )?;
                                cancellation_cleanup.disarm();
                                report.retryable_failures += 1;
                                return Ok(report);
                            }
                        };
                        let authoring_outcome = run_blocking_sync_phase(|| {
                            self.store
                                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                                .commit_claimed_sync_outbox_document_message(
                                    claimed_outbox_id,
                                    self.sync.outbox_claim_owner_id(),
                                    now_unix_ms,
                                    envelope.clone(),
                                ).inspect_err(|error| { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); })
                        })
                        .map_err(|error| DrainError::Outbox(error.into()))?;
                        match authoring_outcome {
                            facets_store::SyncOutboxDocumentAuthoringOutcome::Committed => {}
                            facets_store::SyncOutboxDocumentAuthoringOutcome::ClaimLost => {
                                cancellation_cleanup.disarm();
                                continue;
                            }
                        }
                        claimed.authorship =
                            facets_store::SyncOutboxAuthorship::Authored { envelope };
                    }
                    (
                        facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage,
                        facets_crypto::EnvelopeKind::Update | facets_crypto::EnvelopeKind::Snapshot,
                    ) => {
                        if let Ok(grant) = grant {
                            if claimed.author_device_id.is_some()
                                && claimed.authorship.envelope().epoch > grant.accepted_epoch
                            {
                                defer_claimed_outbox_until_retry(
                                    self,
                                    claimed_outbox_id,
                                    claimed_attempt_count,
                                    now_unix_ms,
                                    AttemptReport::Waiting(Wait::Process(
                                        ProcessWait::OwnAuthorityCatchUp,
                                    )),
                                    Some(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH),
                                )?;
                                cancellation_cleanup.disarm();
                                report.retryable_failures += 1;
                                return Ok(report);
                            }
                        }
                        let prepared = run_blocking_sync_phase(|| {
                            grant.and_then(|grant| {
                                let (logical_stream_id, logical_kind) = self
                                    .native_logical_coordinates_for_claimed_outbox_item(&claimed)?;
                                let logical_sequence = claimed.local_update_sequence.ok_or(
                                    crate::RuntimeStoreAccessError::Store(
                                        StoreError::InvalidEnvelope { cause: facets_store::StoreEnvelopeCause::Direct },
                                    ),
                                )?;
                                let lane_sequence = match claimed.author_device_id.as_deref() {
                                    Some(author_device_id)
                                        if author_device_id == grant.device_id =>
                                    {
                                        claimed.authorship.envelope().lane_sequence
                                    }
                                    Some(_) => {
                                        return Err(
                                            crate::RuntimeStoreAccessError::SyncGateFailed {
                                                state: self.authority.state(),
                                                reason: crate::SyncGateRefusal::SyncOutboxReservedAuthorMismatch,
                                            },
                                        )
                                    }
                                    None => {
                                        let mut store = self
                                            .store
                                            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
                                        store
                                            .next_native_lane_sequence(
                                                &claimed.authorship.envelope().scope_id,
                                                &claimed.authorship.envelope().stream_id,
                                                grant.accepted_epoch,
                                                &grant.device_id,
                                            )
                                            .map_err(crate::RuntimeStoreAccessError::from)?
                                    }
                                };
                                self.host.author_openmls_application_message_for_grant_at_sequence(
                                    facets_store::NewOpaqueUpdate {
                                        scope_id: claimed.authorship.envelope().scope_id.clone(),
                                        stream_id: logical_stream_id,
                                        update_bytes: payload_bytes,
                                        expected_after_sequence: None,
                                        origin_id: None,
                                    },
                                    grant.clone(),
                                    lane_sequence,
                                    logical_sequence,
                                    logical_kind,
                                    now_unix_ms,
                                )
                            })
                        });
                        let prepared = match prepared {
                            Ok(prepared) => prepared,
                            Err(crate::RuntimeStoreAccessError::SyncGateFailed { .. }) => {
                                defer_claimed_outbox_until_retry(
                                    self,
                                    claimed_outbox_id,
                                    claimed_attempt_count,
                                    now_unix_ms,
                                    AttemptReport::Waiting(Wait::Process(
                                        ProcessWait::OwnAuthorityCatchUp,
                                    )),
                                    Some(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH),
                                )?;
                                cancellation_cleanup.disarm();
                                report.retryable_failures += 1;
                                return Ok(report);
                            }
                            Err(crate::RuntimeStoreAccessError::Store(
                                StoreError::SyncLaneWindowExhausted,
                            )) => {
                                defer_claimed_outbox_until_retry(
                                    self,
                                    claimed_outbox_id,
                                    claimed_attempt_count,
                                    now_unix_ms,
                                    AttemptReport::Waiting(Wait::Process(ProcessWait::LaneWindow)),
                                    Some(crate::RuntimeDiagnosticStage::OUTBOX_DEFER_LANE_WINDOW_EXHAUSTED),
                                )?;
                                cancellation_cleanup.disarm();
                                report.retryable_failures += 1;
                                return Ok(report);
                            }
                            Err(
                                error @ (crate::RuntimeStoreAccessError::LocalStoreNotOpen {
                                    ..
                                }
                                | crate::RuntimeStoreAccessError::Store(
                                    StoreError::StoreUnavailable { .. },
                                )),
                            ) => {
                                self.diagnostics.record_store_access_error_causes(
                                    crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                                    &error,
                                );
                                return Err(DrainError::Outbox(
                                    StoreError::StoreUnavailable {
                                        cause: facets_store::StoreUnavailableCause::Direct,
                                        prior_cause: None,
                                    }
                                    .into(),
                                ));
                            }
                            Err(error) => {
                                self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_OUTBOX_ENVELOPE_PREPARATION, { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, &error); crate::RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(&error) }, false);
                                defer_claimed_outbox_until_retry(
                                    self,
                                    claimed_outbox_id,
                                    claimed_attempt_count,
                                    now_unix_ms,
                                    AttemptReport::NotPrepared(RetryReason::LocalPreparation),
                                    Some(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH),
                                )?;
                                cancellation_cleanup.disarm();
                                report.retryable_failures += 1;
                                return Ok(report);
                            }
                        };
                        let (prepared_envelope, expected_epoch, updated_epoch) =
                            prepared.into_baseline_envelope_parts();
                        let envelope = prepared_envelope.clone();
                        let Some(expected_epoch) = expected_epoch else {
                            defer_claimed_outbox_until_retry(
                                self,
                                claimed_outbox_id,
                                claimed_attempt_count,
                                now_unix_ms,
                                AttemptReport::NotPrepared(RetryReason::LocalPreparation),
                                Some(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH),
                            )?;
                            cancellation_cleanup.disarm();
                            report.retryable_failures += 1;
                            return Ok(report);
                        };
                        let diagnostic_attempt = self.host.openmls_application_diagnostic_attempt(
                            &facets_sync::ScopeId::from(expected_epoch.scope_id.as_str()),
                            &expected_epoch.stream_id,
                            envelope.epoch,
                            expected_epoch.epoch,
                        );
                        let authoring_outcome = run_blocking_sync_phase(|| {
                            self.store
                                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                                .commit_claimed_sync_outbox_native_message(
                                    claimed_outbox_id,
                                    self.sync.outbox_claim_owner_id(),
                                    now_unix_ms,
                                    expected_epoch,
                                    updated_epoch,
                                    envelope.clone(),
                                ).inspect_err(|error| { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); })
                        })
                        .map_err(|error| DrainError::Outbox(error.into()))?;
                        match authoring_outcome {
                            facets_store::SyncOutboxNativeAuthoringOutcome::Committed => {
                                self.host.record_openmls_application_persisted(diagnostic_attempt);
                            }
                            facets_store::SyncOutboxNativeAuthoringOutcome::ClaimLost => {
                                cancellation_cleanup.disarm();
                                continue;
                            }
                            facets_store::SyncOutboxNativeAuthoringOutcome::GroupStateAdvanced => {
                                defer_claimed_outbox_until_retry(
                                    self,
                                    claimed_outbox_id,
                                    claimed_attempt_count,
                                    now_unix_ms,
                                    AttemptReport::Waiting(Wait::Process(ProcessWait::GroupStateAdvanced)),
                                    None,
                                )?;
                                cancellation_cleanup.disarm();
                                continue;
                            }
                            facets_store::SyncOutboxNativeAuthoringOutcome::RunAheadWindowExhausted => {
                                defer_claimed_outbox_until_retry(
                                    self,
                                    claimed_outbox_id,
                                    claimed_attempt_count,
                                    now_unix_ms,
                                    AttemptReport::Waiting(Wait::Process(ProcessWait::LaneWindow)),
                                    Some(crate::RuntimeDiagnosticStage::OUTBOX_DEFER_LANE_WINDOW_EXHAUSTED),
                                )?;
                                cancellation_cleanup.disarm();
                                report.retryable_failures += 1;
                                return Ok(report);
                            }
                        }
                        claimed.authorship =
                            facets_store::SyncOutboxAuthorship::Authored { envelope };
                    }
                    (_, facets_crypto::EnvelopeKind::Control) => {
                        return Err(DrainError::Outbox(
                            StoreError::InvalidEnvelope {
                                cause: facets_store::StoreEnvelopeCause::Direct,
                            }
                            .into(),
                        ));
                    }
                }
            }

            let mut claimed_outbox = RecordedClaimedSyncOutbox::new(claimed);
            let mut short_circuit_publish = false;
            if generation.is_some_and(|generation| {
                !self
                    .host
                    .product_sync_service_generation_matches(generation)
            }) {
                claimed_outbox.defer();
                record_sync_outbox_deferred(
                    self,
                    crate::RuntimeDiagnosticStage::OUTBOX_DEFER_GENERATION_CHANGE,
                );
                short_circuit_publish = true;
            }
            if !short_circuit_publish {
                if let Some(envelope) = claimed_outbox.claimed_envelope() {
                    match check_outbox_envelope_before_transmission(
                        self.diagnostics,
                        self.store,
                        envelope,
                        expected_author.as_ref(),
                        authority,
                        sent_retry,
                        config.max_serialized_payload_bytes,
                    ) {
                        OutboxEnvelopeCheck::Transmit => {
                            let envelope_bytes = envelope_size(envelope);
                            if report
                                .serialized_payload_bytes
                                .checked_add(envelope_bytes)
                                .is_none_or(|total| total > config.max_serialized_payload_bytes)
                            {
                                claimed_outbox.defer();
                                record_sync_outbox_deferred(
                                    self,
                                    crate::RuntimeDiagnosticStage::OUTBOX_DEFER_BATCH_CAP,
                                );
                                short_circuit_publish = true;
                            } else {
                                report.serialized_payload_bytes += envelope_bytes;
                            }
                        }
                        OutboxEnvelopeCheck::Wait(waiting) => {
                            claimed_outbox.settle_claimed_attempt(waiting, now_unix_ms);
                            short_circuit_publish = true;
                        }
                        OutboxEnvelopeCheck::LostPublish => {
                            claimed_outbox.settle_claimed_attempt(
                                AttemptReport::NotAllowed(RefusalReason::PublishDenied),
                                now_unix_ms,
                            );
                            short_circuit_publish = true;
                        }
                    }
                }
            }

            if !short_circuit_publish
                && live_generation.is_some_and(|generation| {
                    self.host
                        .ensure_live_sync_generation_current(generation)
                        .is_err()
                })
            {
                claimed_outbox.defer();
                record_sync_outbox_deferred(
                    self,
                    crate::RuntimeDiagnosticStage::OUTBOX_DEFER_LIVE_GENERATION_CHANGE,
                );
                short_circuit_publish = true;
            }

            if !short_circuit_publish {
                let Some(envelope) = claimed_outbox.claimed_envelope().cloned() else {
                    return Err(DrainError::Outbox(
                        StoreError::InvariantViolation(facets_store::StoreInvariantFailure::ClaimedSyncOutboxItemMissingEnvelopeBeforePublish)
                        .into(),
                    ));
                };
                self.bind_persisted_relay_history_generation(
                    transport,
                    &envelope.scope_id,
                    &envelope.stream_id,
                )
                .map_err(|error| match error {
                    ReplayApplyError::Transport(error) => DrainError::Transport(error),
                    ReplayApplyError::Sink(error) => DrainError::Outbox(error),
                    ReplayApplyError::HistoryReplaced => {
                        DrainError::Outbox(StoreError::RelayHistoryReplaced.into())
                    }
                    ReplayApplyError::NumericRange => DrainError::NumericRange,
                })?;
                let record_publish_shape = |status, retryable| {
                    self.diagnostics.record_runtime_outbox_publish(
                        crate::diagnostics::RuntimeOutboxPublishDiagnostic {
                            status,
                            lane_kind: outbox_lane_kind,
                            envelope_kind: envelope.kind.as_str(),
                            protection_profile: envelope.protection_profile().as_str(),
                            epoch: envelope.epoch,
                            lane_sequence: envelope.lane_sequence,
                            serialized_envelope_bytes: u64::try_from(envelope_size(&envelope))
                                .unwrap_or(u64::MAX),
                            serialized_payload_limit_bytes: u64::try_from(
                                config.max_serialized_payload_bytes,
                            )
                            .unwrap_or(u64::MAX),
                            retryable,
                        },
                    );
                };
                let may_transmit = run_blocking_sync_phase(|| {
                    self.store
                        .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                        .map_err(|error| {
                            DrainError::Outbox(
                                facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                            )
                        })?
                        .prepare_sync_outbox_transmission(
                            claimed_outbox_id,
                            self.sync.outbox_claim_owner_id(),
                            sent_retry,
                            now_unix_ms,
                        )
                        .map_err(|error| DrainError::Outbox(error.into()))
                })?;
                if !may_transmit {
                    cancellation_cleanup.disarm();
                    continue;
                }
                record_publish_shape(
                    crate::diagnostics::RuntimeOutboxPublishStatus::Attempting,
                    false,
                );
                let publish_result = transport
                    .publish_async(PublishEnvelopeRequest {
                        envelope: envelope.clone(),
                    })
                    .await;
                match publish_result {
                    Ok(response) => {
                        record_publish_shape(
                            crate::diagnostics::RuntimeOutboxPublishStatus::Accepted,
                            false,
                        );
                        claimed_outbox.mark_published_at_relay_sequence(response.relay_sequence);
                        document_lane_publish_acknowledged = document_lane_outbox;
                    }
                    Err(error) => {
                        let failure_class = transport.classify_publish_error(&error);
                        let retryable = matches!(&failure_class, RelayFailureClass::Retryable(_));
                        record_publish_shape(
                            crate::diagnostics::RuntimeOutboxPublishStatus::Rejected,
                            retryable,
                        );
                        let relay_conflict_exact_retry_exhausted = matches!(
                            &failure_class,
                            RelayFailureClass::Retryable(error_class)
                                if error_class == "relay-conflict"
                        ) && claimed_attempt_count
                            >= MAX_RELAY_CONFLICT_EXACT_RETRY_ATTEMPTS;
                        let continue_after_conflict = relay_conflict_exact_retry_exhausted
                            || matches!(
                                &failure_class,
                                RelayFailureClass::Retryable(error_class)
                                    if error_class == "sync-epoch-superseded"
                            );
                        if continue_after_conflict {
                            record_sync_outbox_deferred(
                                self,
                                crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH_RELAY_CONFLICT,
                            );
                        }
                        let attempt =
                            relay_failure_attempt_report(self.diagnostics, &failure_class);
                        claimed_outbox.settle_claimed_attempt(attempt, now_unix_ms);
                        if attempt == AttemptReport::RelayRefusedScope {
                            let resolution = claimed_outbox.into_resolution().ok_or_else(|| {
                                    DrainError::Outbox(
                                        StoreError::InvariantViolation(facets_store::StoreInvariantFailure::OutboxClaimAcceptedResultMissing).into(),
                                    )
                                })?;
                            self.record_and_apply_outbox_resolution(
                                &mut report,
                                resolution,
                                false,
                                now_unix_ms,
                            )?;
                            cancellation_cleanup.disarm();
                            return Err(DrainError::Transport(error));
                        }
                        let resolution = claimed_outbox.into_resolution().ok_or_else(|| {
                            DrainError::Outbox(
                                StoreError::InvariantViolation(facets_store::StoreInvariantFailure::OutboxClaimRetryableResultMissing)
                                .into(),
                            )
                        })?;
                        let generation_current = generation.is_none_or(|generation| {
                            self.host
                                .product_sync_service_generation_matches(generation)
                        });
                        self.record_and_apply_outbox_resolution(
                            &mut report,
                            resolution,
                            generation_current
                                && live_generation.is_none_or(|generation| {
                                    self.host
                                        .ensure_live_sync_generation_current(generation)
                                        .is_ok()
                                }),
                            now_unix_ms,
                        )?;
                        cancellation_cleanup.disarm();
                        if continue_after_conflict
                            && envelope.kind != facets_crypto::EnvelopeKind::Update
                        {
                            continue;
                        }
                        return Err(DrainError::Transport(error));
                    }
                }
            }

            let resolution = claimed_outbox.into_resolution().ok_or_else(|| {
                DrainError::Outbox(
                    StoreError::InvariantViolation(
                        facets_store::StoreInvariantFailure::OutboxClaimFatalResultMissing,
                    )
                    .into(),
                )
            })?;
            let generation_current = generation.is_none_or(|generation| {
                self.host
                    .product_sync_service_generation_matches(generation)
            });
            let live_generation_current = live_generation.is_none_or(|generation| {
                self.host
                    .ensure_live_sync_generation_current(generation)
                    .is_ok()
            });
            let sync_generations_current = generation_current && live_generation_current;
            let cursor_sequence =
                record_outbox_resolution(&mut report, resolution.clone(), sync_generations_current);
            run_blocking_sync_phase(
                || -> Result<(), DrainError<crate::RuntimeStoreAccessError, T::Error, crate::RuntimeDiagnosticErrorClass>> {
                    self.accept_relay_history_generation_for_recorded_publish(
                        authority,
                        cursor_sequence,
                        sync_generations_current,
                        transport.supports_history_generation(),
                        transport.last_history_generation(),
                        generation,
                        live_generation,
                    )?;

                    if sync_generations_current {
                        self.ensure_sync_generations_current(generation, live_generation)
                            .map_err(|error| DrainError::Outbox(error.into()))?;
                    }
                    let mut store = self
                        .store
                        .main_store_handle_lock_or_record_unavailable(self.diagnostics).map_err(|error| DrainError::Outbox(facets_runtime_foundation::RuntimeStoreAccessError::Store(error)))?;
                    apply_recorded_sync_outbox_resolution(
                        store.as_mut(),
                        self.sync.outbox_claim_owner_id(),
                        resolution,
                        now_unix_ms,
                    ).inspect_err(|error| { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); })
                    .map_err(|error| DrainError::Outbox(error.into()))?;
                    Ok(())
                },
            )?;
            cancellation_cleanup.disarm();
            if document_lane_publish_acknowledged {
                self.diagnostics.record_runtime_document_lane(
                    crate::diagnostics::RuntimeDocumentLaneDiagnostic {
                        message_code: "document-lane-outbox-publish",
                        status: "confirmed",
                        error_category: None,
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
            }

            if short_circuit_publish {
                break;
            }
        }

        Ok(report)
    }
}

pub(super) struct ClaimedSyncOutboxCancellationCleanup {
    diagnostics: Option<facets_runtime_foundation::diagnostics::RuntimeDiagnosticsHandle>,
    store: crate::LocalStoreHandle,
    outbox_id: u64,
    claim_owner_id: String,
    claimed_at_unix_ms: u64,
    armed: bool,
}

impl ClaimedSyncOutboxCancellationCleanup {
    pub(super) fn new(
        diagnostics: Option<facets_runtime_foundation::diagnostics::RuntimeDiagnosticsHandle>,
        store: crate::LocalStoreHandle,
        outbox_id: u64,
        claim_owner_id: String,
        claimed_at_unix_ms: u64,
    ) -> Self {
        Self {
            diagnostics,
            store,
            outbox_id,
            claim_owner_id,
            claimed_at_unix_ms,
            armed: true,
        }
    }

    pub(super) fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for ClaimedSyncOutboxCancellationCleanup {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let Ok(mut store) = self.store.main_store_handle_lock().map_err(|error| {
            if let Some(diagnostics) = &self.diagnostics {
                diagnostics.record_runtime_operation_error(error.diagnostic());
            }
            error
        }) else {
            return;
        };
        let _ = store.release_sync_outbox_claim(
            self.outbox_id,
            &self.claim_owner_id,
            None,
            self.claimed_at_unix_ms,
        );
    }
}

pub(crate) fn merge_drain_reports(target: &mut DrainReport, incoming: DrainReport) {
    target.claimed += incoming.claimed;
    target.published += incoming.published;
    target.serialized_payload_bytes = target
        .serialized_payload_bytes
        .saturating_add(incoming.serialized_payload_bytes);
    target.retryable_failures += incoming.retryable_failures;
    target.refused_for_lost_publish += incoming.refused_for_lost_publish;
    target.highest_published_cursor_sequence = max_option_u64(
        target.highest_published_cursor_sequence,
        incoming.highest_published_cursor_sequence,
    );
}

pub(super) fn relay_failure_attempt_report(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    failure: &RelayFailureClass,
) -> AttemptReport {
    let attempt = facets_sync::attempt_report_for_relay_failure(failure);
    if attempt == AttemptReport::RequestInvalid {
        record_own_request_invalid(diagnostics);
    }
    attempt
}

pub(super) fn record_own_request_invalid(diagnostics: &crate::RuntimeDiagnosticsRecorder) {
    diagnostics.record_runtime_local_failure(
        "sync-own-request-invalid",
        crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
        crate::RuntimeDiagnosticErrorClass::SYNC_OWN_REQUEST_INVALID,
        true,
    );
}

fn defer_claimed_outbox_until_retry<E>(
    runtime: &crate::sync::RuntimeOrderedLaneEngine<'_, impl crate::sync::OrderedLaneRuntimeHost>,
    outbox_id: u64,
    attempt_count: u64,
    now_unix_ms: u64,
    attempt: AttemptReport,
    cause: Option<crate::RuntimeDiagnosticStage>,
) -> Result<(), DrainError<crate::RuntimeStoreAccessError, E, crate::RuntimeDiagnosticErrorClass>> {
    let Some(resolution) =
        settled_outbox_resolution(outbox_id, attempt, attempt_count, now_unix_ms)
    else {
        return Ok(());
    };
    run_blocking_sync_phase(|| {
        let mut store = runtime
            .store
            .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)?;
        apply_recorded_sync_outbox_resolution(
            store.as_mut(),
            runtime.sync.outbox_claim_owner_id(),
            resolution,
            now_unix_ms,
        )
    })
    .map_err(|error| DrainError::Outbox(error.into()))?;
    if let Some(cause) = cause {
        record_sync_outbox_deferred(runtime, cause);
    }
    Ok(())
}

pub(crate) enum OutboxEnvelopeCheck {
    Transmit,
    Wait(AttemptReport),
    LostPublish,
}

pub(crate) fn check_outbox_envelope_before_transmission(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    store: &crate::LocalStoreHandle,
    envelope: &facets_sync::SyncEnvelope,
    expected_author: Option<&crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant>,
    authority: Option<&SyncAuthorityState>,
    sent_retry: bool,
    max_serialized_payload_bytes: usize,
) -> OutboxEnvelopeCheck {
    if envelope_size(envelope) > max_serialized_payload_bytes {
        record_own_request_invalid(diagnostics);
        return OutboxEnvelopeCheck::Wait(AttemptReport::RequestInvalid);
    }
    if let Some(grant) = expected_author {
        let authored_by_grant = parse_relay_signed_header(envelope).is_ok_and(|public_data| {
            public_data.author_participant_id == grant.participant_id
                && public_data.author_device_id == grant.device_id
        });
        if !authored_by_grant {
            return OutboxEnvelopeCheck::Wait(AttemptReport::Waiting(Wait::Process(
                ProcessWait::OwnAuthorityCatchUp,
            )));
        }
    }
    let Some(authority) = authority else {
        return OutboxEnvelopeCheck::Transmit;
    };
    let Ok(author_signature) = crate::sync::gates::outbox_envelope_author_signature(
        diagnostics.runtime_diagnostics_handle().as_ref(),
        store,
        authority,
        envelope,
    ) else {
        return OutboxEnvelopeCheck::Wait(AttemptReport::NotPrepared(
            RetryReason::LocalStoreFailure,
        ));
    };
    match facets_authority_judge::evaluate_publish_envelope(
        authority,
        envelope,
        sent_retry,
        &author_signature,
    ) {
        Ok(_) => OutboxEnvelopeCheck::Transmit,
        Err(error)
            if facets_authority_judge::AuthorityVerdict::from_error(
                error,
                Some(envelope.epoch),
            )
            .closes_publish_intent() =>
        {
            OutboxEnvelopeCheck::LostPublish
        }
        Err(error) => {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_OUTBOX_AUTHORITY_VERDICT,
                facets_runtime_foundation::SyncAuthorityFailureSite::SyncCauseAuthority
                    .class(error),
                false,
            );
            OutboxEnvelopeCheck::Wait(AttemptReport::Waiting(Wait::Process(
                ProcessWait::OwnAuthorityCatchUp,
            )))
        }
    }
}

pub(super) fn outbox_row_sealed_for_older_epoch(
    claimed: &facets_store::StoredSyncOutboxItem,
    grant: &crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
    files_lane: bool,
) -> bool {
    let envelope = claimed.authorship.envelope();
    envelope.kind == facets_crypto::EnvelopeKind::Update
        && claimed.local_update_sequence.is_some()
        && envelope.epoch < grant.accepted_epoch
        && (files_lane || claimed.author_device_id.is_some() || claimed.document.is_some())
}

pub use facets_runtime_foundation::runtime_foundation::sync_cycle_contracts::{
    ClaimedOutboxEpochReauthorContext, FileTreeOperationEpochResign,
};

enum OlderEpochRowSettlement {
    Resealed,
    Refused,
    Waiting,
}

impl<H: crate::sync::OrderedLaneRuntimeHost> crate::sync::RuntimeOrderedLaneEngine<'_, H> {
    fn settle_claimed_row_sealed_for_older_epoch<E>(
        &self,
        claimed: &facets_store::StoredSyncOutboxItem,
        file_tree: &ClaimedOutboxEpochReauthorContext,
        grant: &crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        authority: Option<&SyncAuthorityState>,
        files_lane: bool,
        lane_read_through_relay_head: Option<u64>,
        now_unix_ms: u64,
    ) -> Result<
        OlderEpochRowSettlement,
        DrainError<crate::RuntimeStoreAccessError, E, crate::RuntimeDiagnosticErrorClass>,
    > {
        let envelope = claimed.authorship.envelope();
        let sent = claimed.status == facets_store::SyncOutboxStatus::Sent;
        if sent {
            let lane_read_through_its_head = match lane_read_through_relay_head {
                Some(head) => run_blocking_sync_phase(|| {
                    let mut store = self
                        .store
                        .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
                    crate::sync::removed_device_row_line::first_frozen_head_ahead(
                        store.as_mut(),
                        &envelope.scope_id,
                        &[facets_sync::ScopeFrozenRelayHead {
                            stream_id: envelope.stream_id.clone(),
                            relay_sequence: head,
                        }],
                    )
                    .map(|ahead| ahead.is_none())
                })
                .map_err(|error| DrainError::Outbox(error.into()))?,
                None => false,
            };
            if !lane_read_through_its_head {
                return self.wait_claimed_row_sealed_for_older_epoch(
                    claimed,
                    now_unix_ms,
                    AttemptReport::SentWithoutAnswer,
                );
            }
        }
        if let Some(authority) = authority.filter(|_| !claimed.authorship.is_pending()) {
            let author_signature = crate::sync::gates::outbox_envelope_author_signature(
                self.diagnostics.runtime_diagnostics_handle().as_ref(),
                self.store,
                authority,
                envelope,
            )
            .map_err(DrainError::Outbox)?;
            match facets_authority_judge::evaluate_historical_reauthor_source(
                authority,
                envelope,
                &author_signature,
            )
            .inspect_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                    crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_OLDER_EPOCH_AUTHORITY_VERDICT,
                    facets_runtime_foundation::SyncAuthorityFailureSite::SyncCauseAuthority
                        .class(*error),
                    false,
                );
            }) {
                Ok(_) => {}
                Err(error)
                    if facets_authority_judge::AuthorityVerdict::from_error(
                        error,
                        Some(envelope.epoch),
                    )
                    .closes_publish_intent() =>
                {
                    let resolution = settled_outbox_resolution(
                        claimed.outbox_id,
                        AttemptReport::NotAllowed(RefusalReason::PublishDenied),
                        claimed.attempt_count,
                        now_unix_ms,
                    );
                    run_blocking_sync_phase(|| {
                        let mut store = self
                            .store
                            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
                        match resolution {
                            Some(RecordedClaimedSyncOutboxResolution::RefusedForLostPublish {
                                outbox_id,
                                next_retry_unix_ms,
                            }) if sent => store
                                .retract_claimed_sent_sync_outbox_row_that_never_landed(
                                    outbox_id,
                                    self.sync.outbox_claim_owner_id(),
                                    next_retry_unix_ms,
                                    now_unix_ms,
                                ),
                            Some(resolution) => apply_recorded_sync_outbox_resolution(
                                store.as_mut(),
                                self.sync.outbox_claim_owner_id(),
                                resolution,
                                now_unix_ms,
                            ),
                            None => Ok(()),
                        }
                    })
                    .map_err(|error| DrainError::Outbox(error.into()))?;
                    return Ok(OlderEpochRowSettlement::Refused);
                }
                Err(..) => {
                    return self.wait_claimed_row_sealed_for_older_epoch(
                        claimed,
                        now_unix_ms,
                        AttemptReport::Waiting(Wait::Process(ProcessWait::OwnAuthorityCatchUp)),
                    );
                }
            }
        }
        let reseal = if files_lane {
            match run_blocking_sync_phase(|| {
                self.host
                    .resign_claimed_file_tree_operation_for_current_epoch(
                        file_tree, grant, authority,
                    )
            })
            .map_err(|error| DrainError::Outbox(error.into()))?
            {
                Some(FileTreeOperationEpochResign::Resigned(operation)) => {
                    facets_store::SyncOutboxReseal::FileTreeOperation(operation)
                }
                Some(FileTreeOperationEpochResign::Cancelled) => {
                    return Ok(OlderEpochRowSettlement::Refused)
                }
                None => {
                    return self.wait_claimed_row_sealed_for_older_epoch(
                        claimed,
                        now_unix_ms,
                        AttemptReport::NotPrepared(RetryReason::LocalPreparation),
                    )
                }
            }
        } else if claimed.document.is_some() {
            match run_blocking_sync_phase(|| {
                self.host.document_lane_reseal_for_claimed_row(claimed)
            }) {
                Ok(reseal) => reseal,
                Err(crate::DocumentLaneAuthorshipError::Authorship(
                    error @ (crate::RuntimeStoreAccessError::LocalStoreNotOpen { .. }
                    | crate::RuntimeStoreAccessError::Store(StoreError::StoreUnavailable {
                        ..
                    })),
                )) => {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                        &error,
                    );
                    return Err(DrainError::Outbox(
                        StoreError::StoreUnavailable {
                            cause: facets_store::StoreUnavailableCause::Direct,
                            prior_cause: None,
                        }
                        .into(),
                    ));
                }
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                        crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_OLDER_EPOCH_DOCUMENT_RESEAL,
                        error.diagnostic_class(),
                        false,
                    );
                    return self.wait_claimed_row_sealed_for_older_epoch(
                        claimed,
                        now_unix_ms,
                        AttemptReport::NotPrepared(RetryReason::LocalPreparation),
                    );
                }
            }
        } else {
            match claimed.authorship.pending_payload() {
                Some(payload) => facets_store::SyncOutboxReseal::PendingPayload(payload.to_vec()),
                None => facets_store::SyncOutboxReseal::RetainedOriginal,
            }
        };
        let requeued = run_blocking_sync_phase(|| {
            self.store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .requeue_claimed_sync_outbox_update_for_reauthor(
                    claimed.outbox_id,
                    self.sync.outbox_claim_owner_id(),
                    grant.accepted_epoch,
                    reseal,
                    now_unix_ms,
                ).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
        })
        .map_err(|error| DrainError::Outbox(error.into()))?;
        if !requeued {
            return self.wait_claimed_row_sealed_for_older_epoch(
                claimed,
                now_unix_ms,
                AttemptReport::NotPrepared(RetryReason::LocalPreparation),
            );
        }
        Ok(OlderEpochRowSettlement::Resealed)
    }

    fn wait_claimed_row_sealed_for_older_epoch<E>(
        &self,
        claimed: &facets_store::StoredSyncOutboxItem,
        now_unix_ms: u64,
        attempt: AttemptReport,
    ) -> Result<
        OlderEpochRowSettlement,
        DrainError<crate::RuntimeStoreAccessError, E, crate::RuntimeDiagnosticErrorClass>,
    > {
        defer_claimed_outbox_until_retry(
            self,
            claimed.outbox_id,
            claimed.attempt_count,
            now_unix_ms,
            attempt,
            Some(crate::RuntimeDiagnosticStage::OUTBOX_DEFER_EPOCH_REAUTHOR),
        )?;
        Ok(OlderEpochRowSettlement::Waiting)
    }
}

impl<H: crate::sync::OrderedLaneRuntimeHost> crate::sync::RuntimeOrderedLaneEngine<'_, H> {
    fn accept_relay_history_generation_for_recorded_publish<E>(
        &self,
        authority: Option<&SyncAuthorityState>,
        cursor_sequence: Option<u64>,
        sync_generations_current: bool,
        supports_history_generation: bool,
        remote_generation: Option<&str>,
        generation: Option<u64>,
        live_generation: Option<u64>,
    ) -> Result<(), DrainError<crate::RuntimeStoreAccessError, E, crate::RuntimeDiagnosticErrorClass>>
    {
        let Some(authority) = authority else {
            return Ok(());
        };
        if cursor_sequence.is_none() || !sync_generations_current || !supports_history_generation {
            return Ok(());
        }
        self.ensure_sync_generations_current(generation, live_generation)
            .map_err(|error| DrainError::Outbox(error.into()))?;
        let remote_generation =
            remote_generation.ok_or(DrainError::Outbox(StoreError::RelayHistoryReplaced.into()))?;
        self.accept_relay_history_generation(
            &authority.scope_id,
            &authority.stream_id,
            Some(remote_generation),
        )
        .map_err(|error| DrainError::Outbox(error.into()))
    }

    fn record_and_apply_outbox_resolution<E>(
        &self,
        report: &mut DrainReport,
        resolution: RecordedClaimedSyncOutboxResolution,
        record_authority_progress: bool,
        now_unix_ms: u64,
    ) -> Result<
        Option<u64>,
        DrainError<crate::RuntimeStoreAccessError, E, crate::RuntimeDiagnosticErrorClass>,
    > {
        let cursor_sequence =
            record_outbox_resolution(report, resolution.clone(), record_authority_progress);
        run_blocking_sync_phase(|| {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(|error| {
                    DrainError::Outbox(facets_runtime_foundation::RuntimeStoreAccessError::Store(
                        error,
                    ))
                })?;
            apply_recorded_sync_outbox_resolution(
                store.as_mut(),
                self.sync.outbox_claim_owner_id(),
                resolution,
                now_unix_ms,
            )
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })
            .map_err(|error| DrainError::Outbox(error.into()))
        })?;
        Ok(cursor_sequence)
    }
}

fn record_outbox_resolution(
    report: &mut DrainReport,
    resolution: RecordedClaimedSyncOutboxResolution,
    record_authority_progress: bool,
) -> Option<u64> {
    match resolution {
        RecordedClaimedSyncOutboxResolution::Deferred { .. } => None,
        RecordedClaimedSyncOutboxResolution::Published {
            cursor_sequence, ..
        } => {
            report.published += 1;
            if let Some(cursor_sequence) = cursor_sequence.filter(|_| record_authority_progress) {
                report.highest_published_cursor_sequence = Some(
                    report
                        .highest_published_cursor_sequence
                        .map_or(cursor_sequence, |current| current.max(cursor_sequence)),
                );
            }
            cursor_sequence
        }
        RecordedClaimedSyncOutboxResolution::Waiting { .. } => {
            report.retryable_failures += 1;
            None
        }
        RecordedClaimedSyncOutboxResolution::RefusedForLostPublish { .. } => {
            report.refused_for_lost_publish += 1;
            None
        }
    }
}

fn record_sync_outbox_deferred(
    runtime: &crate::sync::RuntimeOrderedLaneEngine<'_, impl crate::sync::OrderedLaneRuntimeHost>,
    cause: crate::RuntimeDiagnosticStage,
) {
    runtime
        .diagnostics
        .record_runtime_sync_transition(cause, "deferred");
}
