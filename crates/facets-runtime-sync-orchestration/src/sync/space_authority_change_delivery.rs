use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::RuntimeStoreAccessError;
use facets_runtime_foundation::runtime_capabilities::space_authority_change_delivery::{
    AuthorityChangeCatchUp, AuthorityChangeCatchUpError, AuthorityChangeFreeze,
    AuthorityChangeFreezeReceipt, CatchUp, CaughtUpMarker, ControlPublication, FrozenRelayHeads,
    RelayAcceptance,
};
use facets_runtime_foundation::{
    AsyncMembershipReconciliationTransport, MembershipReconciliationDrainError,
};
use facets_store::StoreError;
use facets_sync::{
    AsyncRelayTransport, PublishEnvelopeRequest, RelayClientError, RelayFailureClass,
};

const MEMBERSHIP_AUTHORING_CATCHUP_PASSES: usize = 8;
pub async fn publish_authority_change_control<T>(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    store: &crate::LocalStoreHandle,
    grant: &SpaceSyncGrant,
    transport: &mut T,
    now_unix_ms: u64,
    attempt_count: u64,
) -> Result<ControlPublication, MembershipReconciliationDrainError<RelayClientError>>
where
    T: AsyncMembershipReconciliationTransport + ?Sized,
{
    let initial_control = {
        let mut store = store
            .main_store_handle_lock_or_record_unavailable(diagnostics)
            .map_err(MembershipReconciliationDrainError::Store)?;
        let state = store
            .load_sync_outbox_stream_state(&grant.scope_id, &grant.stream_id)
            .map_err(MembershipReconciliationDrainError::Store)?;
        if state
            .first_unresolved_control
            .is_some_and(|control| control.refused_by_current_authority)
        {
            return Ok(ControlPublication::Terminal);
        }
        if state.first_unresolved_control.is_some() {
            store
                .claim_membership_control_prerequisite(
                    now_unix_ms,
                    "membership-control-prerequisite",
                    &grant.scope_id,
                    &grant.stream_id,
                )
                .map_err(MembershipReconciliationDrainError::Store)?
        } else {
            None
        }
    };
    if let Some(control) = initial_control {
        if control.authorship.envelope().kind != facets_crypto::EnvelopeKind::Control {
            return Err(MembershipReconciliationDrainError::Invariant({
                diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_PREREQUISITE_KIND.as_str(), crate::RuntimeDiagnosticStage::MEMBERSHIP_DECISION, crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_PREREQUISITE_KIND, false);
                "membership-control-prerequisite-order-invalid"
            }));
        }
        let sent_retry = control.status == facets_store::SyncOutboxStatus::Sent;
        if let crate::sync::protocol_cycle::OutboxEnvelopeCheck::Wait(waiting) =
            crate::sync::protocol_cycle::check_outbox_envelope_before_transmission(
                diagnostics,
                store,
                control.authorship.envelope(),
                Some(grant),
                None,
                sent_retry,
                facets_sync::DrainConfig::default().max_serialized_payload_bytes,
            )
        {
            let settlement = facets_sync::settle_attempt(waiting, attempt_count, now_unix_ms)
                .ok_or(MembershipReconciliationDrainError::NumericRange)?;
            let next_retry_unix_ms = settlement.next_attempt_unix_ms;
            let wait_kind = next_retry_unix_ms
                .is_none()
                .then(|| crate::sync::protocol_cycle::held_wait_kind(settlement.verdict))
                .flatten();
            store
                .main_store_handle_lock_or_record_unavailable(diagnostics)
                .map_err(MembershipReconciliationDrainError::Store)?
                .mark_sync_outbox_waiting(
                    control.outbox_id,
                    "membership-control-prerequisite",
                    next_retry_unix_ms,
                    wait_kind,
                    now_unix_ms,
                )
                .map_err(MembershipReconciliationDrainError::Store)?;
            return Ok(ControlPublication::Retryable(
                "membership-control-prerequisite-waits".to_string(),
            ));
        }
        let may_transmit = store
            .main_store_handle_lock_or_record_unavailable(diagnostics)
            .map_err(MembershipReconciliationDrainError::Store)?
            .prepare_sync_outbox_transmission(
                control.outbox_id,
                "membership-control-prerequisite",
                sent_retry,
                now_unix_ms,
            )
            .map_err(MembershipReconciliationDrainError::Store)?;
        if !may_transmit {
            return Err(MembershipReconciliationDrainError::Invariant({
                diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_PREREQUISITE_CLAIM.as_str(), crate::RuntimeDiagnosticStage::MEMBERSHIP_DECISION, crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_PREREQUISITE_CLAIM, false);
                "membership-control-prerequisite-claim-lost"
            }));
        }
        match transport
            .publish_envelope_async(PublishEnvelopeRequest {
                envelope: control.authorship.envelope().clone(),
            })
            .await
        {
            Ok(receipt)
                if receipt.scope_id == control.authorship.envelope().scope_id
                    && receipt.stream_id == control.authorship.envelope().stream_id =>
            {
                store
                    .main_store_handle_lock_or_record_unavailable(diagnostics)
                    .map_err(MembershipReconciliationDrainError::Store)?
                    .mark_sync_outbox_published_with_relay_receipt(
                        control.outbox_id,
                        "membership-control-prerequisite",
                        &control.authorship.envelope().scope_id,
                        &control.authorship.envelope().stream_id,
                        control.authorship.envelope().epoch,
                        receipt.relay_sequence,
                        now_unix_ms,
                    )
                    .inspect_err(|error| {
                        diagnostics.record_store_error_causes(
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            error,
                        );
                    })
                    .map_err(MembershipReconciliationDrainError::Store)?;
            }
            Ok(_) => {
                return Err(MembershipReconciliationDrainError::Invariant({
                    diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_PREREQUISITE_RECEIPT.as_str(), crate::RuntimeDiagnosticStage::MEMBERSHIP_DECISION, crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_PREREQUISITE_RECEIPT, false);
                    "membership-control-prerequisite-receipt-invalid"
                }));
            }
            Err(error) => {
                let failure = classify_membership_relay_failure(transport, &error);
                let attempt = facets_sync::attempt_report_for_relay_failure(&failure);
                let (RelayFailureClass::Retryable(error_class)
                | RelayFailureClass::Refused(error_class)
                | RelayFailureClass::RequestInvalid(error_class)) = failure;
                let settlement = facets_sync::settle_attempt(attempt, attempt_count, now_unix_ms)
                    .ok_or(MembershipReconciliationDrainError::NumericRange)?;
                let next_retry_unix_ms = settlement.next_attempt_unix_ms;
                let wait_kind = next_retry_unix_ms
                    .is_none()
                    .then(|| crate::sync::protocol_cycle::held_wait_kind(settlement.verdict))
                    .flatten();
                store
                    .main_store_handle_lock_or_record_unavailable(diagnostics)
                    .map_err(MembershipReconciliationDrainError::Store)?
                    .mark_sync_outbox_waiting(
                        control.outbox_id,
                        "membership-control-prerequisite",
                        next_retry_unix_ms,
                        wait_kind,
                        now_unix_ms,
                    )
                    .map_err(MembershipReconciliationDrainError::Store)?;
                return Ok(ControlPublication::Retryable(error_class));
            }
        }
    }
    Ok(ControlPublication::Ready)
}

pub fn classify_membership_relay_failure<T>(
    transport: &T,
    error: &RelayClientError,
) -> RelayFailureClass
where
    T: AsyncMembershipReconciliationTransport + ?Sized,
{
    transport.classify_reconciliation_error(error)
}

pub async fn freeze_authority_change_at_relay<
    T: AsyncMembershipReconciliationTransport + ?Sized,
>(
    space_id: &facets_sync::SpaceId,
    transport: &mut T,
    request: AuthorityChangeFreeze,
) -> Result<AuthorityChangeFreezeReceipt, RelayClientError> {
    let response = match request {
        AuthorityChangeFreeze::Membership(request) => {
            transport
                .freeze_space_member_async(space_id, request)
                .await?
        }
        AuthorityChangeFreeze::Closure(request) => {
            transport
                .freeze_space_closure_async(space_id, request)
                .await?
        }
    };
    Ok(AuthorityChangeFreezeReceipt { response })
}

pub async fn submit_authority_change_to_relay<
    T: AsyncMembershipReconciliationTransport + ?Sized,
>(
    space_id: &facets_sync::SpaceId,
    transport: &mut T,
    request: facets_sync::SpaceMembershipReconciliationRequest,
) -> Result<RelayAcceptance, RelayClientError> {
    transport
        .reconcile_space_membership_async(space_id, request)
        .await
        .map(|response| RelayAcceptance { response })
}

pub async fn submit_authority_closure_to_relay<
    T: AsyncMembershipReconciliationTransport + ?Sized,
>(
    space_id: &facets_sync::SpaceId,
    transport: &mut T,
    request: facets_sync::SpaceClosureReconciliationRequest,
) -> Result<RelayAcceptance<facets_sync::SpaceClosureReconciliationResponse>, RelayClientError> {
    transport
        .reconcile_space_closure_async(space_id, request)
        .await
        .map(|response| RelayAcceptance { response })
}

pub async fn fetch_membership_reconciliation_roster<
    T: AsyncMembershipReconciliationTransport + ?Sized,
>(
    space_id: &facets_sync::SpaceId,
    transport: &mut T,
) -> Result<facets_sync::SpaceMembershipRosterResponse, RelayClientError> {
    transport.space_members_async(space_id).await
}

impl<H: super::SyncAuthorityProgressionHost> super::RuntimeSyncAuthorityProgression<'_, H> {
    pub async fn catch_up_authority_change_native_lane<T, O: super::OrderedLaneRuntimeHost>(
        &self,
        grant: &SpaceSyncGrant,
        ordered: &super::RuntimeOrderedLaneEngine<'_, O>,
        transport: &mut T,
        frozen_heads: Option<FrozenRelayHeads>,
    ) -> CatchUp
    where
        T: facets_sync::AsyncRelayTransport<Error = RelayClientError> + ?Sized,
    {
        let through_relay_sequence = frozen_heads.as_ref().and_then(|heads| {
            heads
                .heads
                .iter()
                .find(|head| head.stream_id == grant.stream_id)
                .map(|head| head.relay_sequence)
        });
        if through_relay_sequence.is_some_and(|through| {
            self.native_cursor_reaches_frozen_head(grant, through)
                .unwrap_or(false)
        }) {
            return CatchUp::Reached(CaughtUpMarker {
                frozen_heads: FrozenRelayHeads::native(
                    grant,
                    through_relay_sequence.unwrap_or_default(),
                ),
            });
        }
        let relay_head_sequence = match transport
            .head_async(facets_sync::StreamHeadRequest::new(
                grant.scope_id.clone(),
                grant.stream_id.clone(),
            ))
            .await
        {
            Ok(head) => head.relay_sequence.unwrap_or(0),
            Err(error) => {
                self.host.record_runtime_relay_failure(
                    "membership-reconciliation",
                    crate::RuntimeDiagnosticStage::AUTHORING_CATCHUP_HEAD,
                    &error,
                );
                return CatchUp::Pending;
            }
        };
        let through_relay_sequence = through_relay_sequence.unwrap_or(relay_head_sequence);
        if relay_head_sequence < through_relay_sequence {
            return CatchUp::Pending;
        }
        for _ in 0..MEMBERSHIP_AUTHORING_CATCHUP_PASSES {
            if self
                .native_cursor_reaches_frozen_head(grant, through_relay_sequence)
                .unwrap_or(false)
            {
                return CatchUp::Reached(CaughtUpMarker {
                    frozen_heads: FrozenRelayHeads::native(grant, through_relay_sequence),
                });
            }
            let Ok(authority) =
                ordered.load_sync_authority_from_store(&grant.scope_id, &grant.stream_id, None)
            else {
                return CatchUp::Pending;
            };
            let config = facets_sync::ReplayApplyConfig {
                scope_id: grant.scope_id.clone(),
                stream_id: grant.stream_id.clone(),
                accepted_epoch: authority.accepted_epoch,
                after_sequence: None,
                limit: Some(100),
                authority: Some(authority.clone()),
                device_label: None,
                relay_head: facets_sync::RelayHeadAccess::Served,
            };
            let Ok(report) = self
                .host
                .replay_remote_updates_after_mls_keying_catchup_async(
                    transport,
                    config,
                    authority.clone(),
                    None,
                    None,
                )
                .await
            else {
                return CatchUp::Pending;
            };
            if report.authority_catchup_required {
                return CatchUp::NewerEpoch;
            }
            if report.reached_relay_head && !report.pass_incomplete {
                return CatchUp::Reached(CaughtUpMarker {
                    frozen_heads: FrozenRelayHeads::native(grant, through_relay_sequence),
                });
            }
            if report.fetched == 0 {
                break;
            }
        }
        if self
            .native_cursor_reaches_frozen_head(grant, through_relay_sequence)
            .unwrap_or(false)
        {
            CatchUp::Reached(CaughtUpMarker {
                frozen_heads: FrozenRelayHeads::native(grant, through_relay_sequence),
            })
        } else {
            CatchUp::Pending
        }
    }

    fn native_cursor_reaches_frozen_head(
        &self,
        grant: &SpaceSyncGrant,
        through_relay_sequence: u64,
    ) -> Result<bool, RuntimeStoreAccessError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(facets_runtime_foundation::RuntimeStoreAccessError::Store)?;
        Ok(super::removed_device_row_line::first_frozen_head_ahead(
            store.as_mut(),
            &grant.scope_id,
            &[facets_sync::ScopeFrozenRelayHead {
                stream_id: grant.stream_id.clone(),
                relay_sequence: through_relay_sequence,
            }],
        )?
        .is_none())
    }
}

pub fn probe_authority_change_heads(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    store: &crate::LocalStoreHandle,
    scope_id: &facets_sync::ScopeId,
    frozen_heads: &FrozenRelayHeads,
) -> Result<Option<facets_runtime_foundation::FrozenHeadAhead>, StoreError> {
    let mut store = store.main_store_handle_lock_or_record_unavailable(diagnostics)?;
    super::removed_device_row_line::first_frozen_head_ahead(
        store.as_mut(),
        scope_id,
        &frozen_heads.heads,
    )
}

use super::space_membership_mls_artifact_transport::map_removal_boundary_replay_error;
use crate::MlsArtifactReceiveError;
use facets_runtime_foundation::runtime_foundation::spaces_mls_artifact_receive_contracts::report_mls_artifact_receive_failure;
use facets_sync::ReplayApplyConfig;

impl<H: super::SyncAuthorityProgressionHost> super::RuntimeSyncAuthorityProgression<'_, H> {
    pub async fn deliver_authority_change_catchup<T, O: super::OrderedLaneRuntimeHost>(
        &self,
        ordered: &super::RuntimeOrderedLaneEngine<'_, O>,
        transport: &mut T,
        request: AuthorityChangeCatchUp,
    ) -> Result<CatchUp, AuthorityChangeCatchUpError>
    where
        T: facets_sync::AsyncRelayTransport<Error = RelayClientError> + ?Sized,
    {
        match request {
            AuthorityChangeCatchUp::Authoring {
                grant,
                frozen_heads,
            } => Ok(self
                .catch_up_authority_change_native_lane(&grant, ordered, transport, frozen_heads)
                .await),
            AuthorityChangeCatchUp::Removal {
                scope_id,
                stream_id,
                removal_epoch,
                frozen_heads,
                removes_this_device,
                live_generation,
            } => self
                .deliver_authority_change_removal_cutoff(
                    transport,
                    &scope_id,
                    &stream_id,
                    removal_epoch,
                    &frozen_heads.heads,
                    removes_this_device,
                    live_generation,
                )
                .await
                .map_err(AuthorityChangeCatchUpError::Artifact),
            AuthorityChangeCatchUp::EntitledReplay {
                config,
                authority,
                live_generation,
            } => {
                let report = self
                    .host
                    .replay_remote_updates_after_mls_keying_catchup_async(
                        transport,
                        config,
                        authority,
                        live_generation,
                        None,
                    )
                    .await
                    .map_err(AuthorityChangeCatchUpError::Replay)?;
                if report.authority_catchup_required {
                    Ok(CatchUp::NewerEpoch)
                } else if report.reached_relay_head {
                    Ok(CatchUp::Reached(CaughtUpMarker {
                        frozen_heads: FrozenRelayHeads { heads: Vec::new() },
                    }))
                } else {
                    Ok(CatchUp::Pending)
                }
            }
        }
    }
    pub async fn deliver_authority_change_removal_cutoff<T>(
        &self,
        transport: &mut T,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        removal_epoch: u64,
        heads: &[facets_sync::ScopeFrozenRelayHead],
        removes_this_device: bool,
        live_generation: Option<u64>,
    ) -> Result<CatchUp, crate::MlsArtifactReceiveError>
    where
        T: facets_sync::AsyncRelayTransport<Error = RelayClientError> + ?Sized,
    {
        let Some(ahead) = crate::sync::removed_device_row_line::unresolved_removal_cutoff(
            self.diagnostics,
            self.store,
            scope_id,
            stream_id,
            heads,
            removes_this_device,
        )
        .inspect_err(|error| {
            report_mls_artifact_receive_failure(
                self.diagnostics,
                crate::RuntimeDiagnosticStage::REMOVAL_FRONTIER_PRECHECK,
                error,
            )
        })?
        else {
            return Ok(CatchUp::Reached(CaughtUpMarker {
                frozen_heads: FrozenRelayHeads {
                    heads: heads.to_vec(),
                },
            }));
        };
        if ahead.lane == crate::sync::removed_device_row_line::FrozenHeadLane::Native {
            self.replay_lane_through_removal_cutoff_async(
                scope_id,
                stream_id,
                removal_epoch,
                heads[0].relay_sequence,
                removes_this_device,
                transport,
                live_generation,
            )
            .await?;
        }
        let document_head = &heads[1];
        if crate::sync::removed_device_row_line::unresolved_removal_cutoff(
            self.diagnostics,
            self.store,
            scope_id,
            stream_id,
            heads,
            removes_this_device,
        )?
        .is_some_and(|ahead| {
            ahead.lane == crate::sync::removed_device_row_line::FrozenHeadLane::Document
        }) {
            self.replay_lane_through_removal_cutoff_async(
                scope_id,
                &document_head.stream_id,
                removal_epoch,
                document_head.relay_sequence,
                removes_this_device,
                transport,
                live_generation,
            )
            .await?;
        }
        Ok(CatchUp::Pending)
    }
    pub(crate) async fn replay_lane_through_removal_cutoff_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        removal_epoch: u64,
        relay_cutoff: u64,
        removes_this_device: bool,
        transport: &mut T,
        live_generation: Option<u64>,
    ) -> Result<(), MlsArtifactReceiveError>
    where
        T: AsyncRelayTransport<Error = RelayClientError> + ?Sized,
    {
        let crossable_through = if removes_this_device {
            relay_cutoff
        } else {
            let installed = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(|error| {
                    MlsArtifactReceiveError::Store(
                        facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                    )
                })?
                .load_installed_structure_snapshot(scope_id)
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })
                .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
            facets_runtime_foundation::PrunedHistorySnapshot::newest_known(
                self.host.pruned_history_coverage_hint(scope_id),
                installed.as_ref(),
            )
            .map_or(0, |snapshot| {
                if stream_id.starts_with(facets_sync::SPACE_DOCUMENT_LANE_STREAM_PREFIX) {
                    snapshot.covers.document_relay_sequence
                } else {
                    snapshot.covers.native_relay_sequence
                }
            })
        };
        let mut cursor =
            crate::sync::removed_device_row_line::removal_lane_cursor(self, scope_id, stream_id)?;
        while cursor < relay_cutoff {
            let crossed = self
                .cross_relay_history_gone_before_removal_cutoff_async(
                    scope_id,
                    stream_id,
                    cursor,
                    relay_cutoff,
                    crossable_through,
                    transport,
                )
                .await?;
            if crossed > cursor {
                cursor = crossed;
                continue;
            }
            self.replay_lane_page_toward_removal_cutoff_async(
                scope_id,
                stream_id,
                removal_epoch,
                relay_cutoff,
                removes_this_device,
                transport,
                live_generation,
            )
            .await?;
            let advanced = crate::sync::removed_device_row_line::removal_lane_cursor(
                self, scope_id, stream_id,
            )?;
            if advanced <= cursor {
                break;
            }
            cursor = advanced;
        }
        Ok(())
    }

    async fn cross_relay_history_gone_before_removal_cutoff_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        cursor: u64,
        relay_cutoff: u64,
        crossable_through: u64,
        transport: &mut T,
    ) -> Result<u64, MlsArtifactReceiveError>
    where
        T: AsyncRelayTransport<Error = RelayClientError> + ?Sized,
    {
        if transport.supports_history_generation() {
            let generation = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(|error| {
                    MlsArtifactReceiveError::Store(
                        facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                    )
                })?
                .load_sync_relay_history_generation(scope_id, stream_id)
                .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
            transport.set_history_generation(generation.as_deref());
        }
        let next = transport
            .replay_async(facets_sync::ReplayRequest::new(
                scope_id.clone(),
                stream_id,
                None,
                (cursor > 0).then_some(cursor),
                None,
                Some(1),
            ))
            .await
            .map_err(|error| {
                map_removal_boundary_replay_error(facets_sync::ReplayApplyError::Transport(error))
            })?
            .relay_sequences
            .first()
            .copied();
        let through = match next {
            None => relay_cutoff,
            Some(next) if next > cursor.saturating_add(1) => {
                next.saturating_sub(1).min(relay_cutoff)
            }
            Some(_) => return Ok(cursor),
        }
        .min(crossable_through);
        let document_lane = stream_id.starts_with(facets_sync::SPACE_DOCUMENT_LANE_STREAM_PREFIX);
        self.diagnostics.record_runtime_operation_transition(
            crate::diagnostics::RuntimeOperationTransitionDiagnostic {
                operation: "membership-authority-catchup",
                stage: crate::RuntimeDiagnosticStage::PRUNED_HISTORY_CROSSING,
                status: if through <= cursor {
                    "gap-named"
                } else {
                    "crossed"
                },
                scope_kind: "sync-scope",
                grant_epoch: None,
                accepted_epoch: None,
                base_epoch: None,
                target_epoch: None,
                relay_head_sequence: Some(through.max(cursor)),
                accepted_cursor_sequence: Some(cursor),
                detail: Some(if document_lane { "document" } else { "native" }),
            },
        );
        if through <= cursor {
            self.host.note_lane_history_gap(scope_id);
            return Ok(cursor);
        }
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(
                    facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                )
            })?
            .cross_relay_history_gone_before_removal_cutoff(scope_id, stream_id, through)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
        crate::sync::removed_device_row_line::removal_lane_cursor(self, scope_id, stream_id)
    }
    async fn replay_lane_page_toward_removal_cutoff_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        removal_epoch: u64,
        relay_cutoff: u64,
        removes_this_device: bool,
        transport: &mut T,
        live_generation: Option<u64>,
    ) -> Result<(), MlsArtifactReceiveError>
    where
        T: AsyncRelayTransport<Error = RelayClientError> + ?Sized,
    {
        let document_lane = stream_id.starts_with(facets_sync::SPACE_DOCUMENT_LANE_STREAM_PREFIX);
        let authority = if document_lane {
            self.host.load_document_lane_sync_authority(
                scope_id,
                stream_id,
                None,
                facets_store::DocumentLaneEntitlement::RemovalCutoffReplay,
            )
        } else {
            self.host.load_sync_authority(scope_id, stream_id, None)
        }
        .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
        let config = ReplayApplyConfig {
            scope_id: scope_id.clone(),
            stream_id: stream_id.to_string(),
            accepted_epoch: authority.accepted_epoch,
            after_sequence: None,
            limit: Some(100),
            authority: Some(authority.clone()),
            device_label: None,
            relay_head: if removes_this_device {
                facets_sync::RelayHeadAccess::WithheldFromThisDevice
            } else {
                facets_sync::RelayHeadAccess::Served
            },
        };
        let replayed = if document_lane {
            self.host
                .replay_remote_updates_after_mls_keying_catchup_async(
                    transport,
                    config,
                    authority,
                    live_generation,
                    Some(relay_cutoff),
                )
                .await
        } else {
            self.host
                .replay_native_lane_for_terminal_removal_boundary_async(
                    transport,
                    config,
                    &authority,
                    removal_epoch,
                    Some(relay_cutoff),
                    removes_this_device,
                    live_generation,
                    facets_clock_entropy::positive_unix_time_ms().ok_or(MlsArtifactReceiveError::Store(
                        StoreError::NumericRange { field: facets_store::StoreNumericField::SyncSpaceAuthorityChangeDeliveryReplayLanePageTowardRemovalCutoffAsyncCheckClock, prior_cause: None }.into(),
                    ))?,
                    crate::sync::protocol_cycle::RuntimeSyncAuthorityGrantSource::Persisted,
                )
                .await
        };
        replayed
            .map(|_| ())
            .map_err(map_removal_boundary_replay_error)
            .inspect_err(|error| {
                report_mls_artifact_receive_failure(
                    self.diagnostics,
                    crate::RuntimeDiagnosticStage::REMOVAL_BOUNDARY_REPLAY,
                    error,
                )
            })
    }
}

pub fn send_admission_epoch_reservation<
    T: facets_runtime_foundation::cloud_session::transport::BlockingEpochReservationTransport,
>(
    transport: T,
) -> Result<facets_sync::ScopeEpochReservationResponse, RelayClientError> {
    transport.reserve_scope_epoch()
}

pub fn send_admission_preflight<
    T: facets_runtime_foundation::cloud_session::transport::BlockingMembershipPreflightTransport,
>(
    transport: T,
) -> Result<facets_sync::SpaceAdmissionPreflightResponse, RelayClientError> {
    transport.preflight_space_admission()
}

pub fn send_admission_reconciliation<
    T: facets_runtime_foundation::cloud_session::transport::BlockingMembershipReconciliationTransport,
>(
    transport: T,
) -> Result<facets_sync::SpaceMembershipReconciliationResponse, RelayClientError> {
    transport.reconcile_space_membership()
}
