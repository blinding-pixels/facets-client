use super::native_sender_slot_policy::{
    classify_native_lane_carriers, resolve_permanently_refused_skips_from_schedule,
    resolve_skippable_stragglers, AuthenticatedNativeCarrierFact, NativeHeldSlotAttention,
    NativeLaneContext, NativeReceiveReceiptFact, NativeSenderReceiveFacts, NativeSlotSettlement,
    SkippableNativeStraggler,
};
use super::{
    evaluate_replay_envelope, native_sender_slot_policy, parse_relay_signed_header,
    persist_cycle_outcomes, run_blocking_sync_phase, AsyncRelayTransport, BTreeMap,
    EnsureRelayHistoryGenerationRequest, EnvelopeDecryptor, NativeCarrierDisposition,
    ReplayApplicationReport, ReplayApplyConfig, ReplayApplyError, ReplayRequest, ReplayResponse,
    RuntimeSyncAuthorityGrantSource, StoreError, StreamHeadRequest, SyncAuthorityState,
    SyncEnvelope, SyncProgressBudget, SyncProtectionProfile, RELAY_REPLAY_UPDATE_ORIGIN,
    SYNC_PROGRESS_RETRY_ATTENTION_MS,
};
use facets_runtime_foundation::runtime_foundation::runtime_control_contracts::ReceivedControlEnvelopeStep;

pub use facets_runtime_foundation::runtime_foundation::recipient_admission_contracts::JoinerBootstrapControlOutcome;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ScheduledNativeReplayEnvelope {
    pub envelope: SyncEnvelope,
    pub relay_sequence: u64,
    pub disposition: NativeCarrierDisposition,
    pub author: facets_authority_judge::EnvelopeAuthorSignature,
}

#[derive(Debug)]
pub(crate) enum NativeReplayApplyOutcome {
    Applied(facets_sync::OpenMlsReplayEnvelopeOutcome),
    ExactDuplicate {
        progress: facets_store::NativeSettlementProgress,
    },
    Unsettled(facets_authority_judge::RowOutcome),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NativeReplayAttentionReason {
    GenuineGap {
        author_device_id: String,
        missing_sequence: u64,
        gap_limit_exceeded: bool,
    },
    HistorySearchIncomplete,
    RelayHistoryStalled,
    AuthorityCatchupRequired,
    UntrustedCarrier,
    ConflictingAuthenticatedCarrier,
    PreAdmissionStragglerBlocked,
    WithheldRelayPosition {
        missing_sequence: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeReplayAttention {
    pub reason: NativeReplayAttentionReason,
    pub(crate) retry_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct NativeLaneReplayPlan {
    pub pages_fetched: usize,
    pub rows_fetched: usize,
    pub classifier_inputs: usize,
    pub rejected_before_classifier: usize,
    pub executable: Vec<ScheduledNativeReplayEnvelope>,
    pub held_in_memory: Vec<ScheduledNativeReplayEnvelope>,
    pub authenticated_gap_observations: BTreeMap<(u64, String), u64>,
    pub skippable_stragglers: Vec<SkippableNativeStraggler>,
    pub safe_cursor_sequence: Option<u64>,
    pub highest_skipped_cursor_sequence: Option<u64>,
    pub withheld_relay_sequence: Option<u64>,
    pub permanently_refused_skips: Vec<SkippableNativeStraggler>,
    pub attention: Option<NativeReplayAttention>,
    pub reached_relay_head: bool,
    pub relay_has_more: bool,
    pub covered_native_through: Option<u64>,
}

#[derive(Debug, Clone)]
struct AuthenticatedNativeReplayEnvelope {
    envelope: SyncEnvelope,
    relay_sequence: u64,
    fact: AuthenticatedNativeCarrierFact,
    author: facets_authority_judge::EnvelopeAuthorSignature,
}

impl<H: crate::sync::OrderedLaneRuntimeHost> crate::sync::RuntimeOrderedLaneEngine<'_, H> {
    pub async fn replay_native_lane_for_terminal_removal_boundary_async<T>(
        &self,
        transport: &mut T,
        config: ReplayApplyConfig,
        authority: &SyncAuthorityState,
        terminal_epoch: u64,
        relay_cutoff: Option<u64>,
        removes_this_device: bool,
        live_generation: Option<u64>,
        now_unix_ms: u64,
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
    ) -> Result<ReplayApplicationReport, ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        let native_replay_started_at = facets_clock_entropy::monotonic_now();
        self.ensure_sync_generations_current(None, live_generation)
            .map_err(|error| ReplayApplyError::Sink(error.into()))?;
        let plan = self
            .plan_native_lane_replay_with_optional_terminal_epoch(
                transport,
                &authority.space_id,
                config.clone(),
                authority,
                Some(terminal_epoch),
                relay_cutoff,
                removes_this_device,
                now_unix_ms,
                SyncProgressBudget::default(),
                authority_grant_source,
            )
            .await?;
        self.accept_transport_relay_history_generation(
            transport,
            &config.scope_id,
            &config.stream_id,
        )?;
        let report = self
            .apply_native_lane_replay_plan(
                authority,
                &plan,
                None,
                live_generation,
                authority_grant_source,
                now_unix_ms,
            )
            .map_err(ReplayApplyError::Sink)?;
        self.record_native_lane_held_disposition(authority, &plan);
        self.confirm_document_dependency_catchup_at_settled_native_head(
            authority,
            &plan,
            &report,
            native_replay_started_at,
        );
        Ok(report)
    }

    pub(crate) async fn replay_native_lane_for_generation_async<T>(
        &self,
        transport: &mut T,
        config: ReplayApplyConfig,
        authority: &SyncAuthorityState,
        generation: Option<u64>,
        live_generation: Option<u64>,
        now_unix_ms: u64,
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
    ) -> Result<ReplayApplicationReport, ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        let native_replay_started_at = facets_clock_entropy::monotonic_now();
        self.ensure_sync_generations_current(generation, live_generation)
            .map_err(|error| ReplayApplyError::Sink(error.into()))?;
        let replay_budget = SyncProgressBudget::default();
        let plan = self
            .plan_native_lane_replay_within_progress_budget(
                transport,
                &authority.space_id,
                config.clone(),
                authority,
                now_unix_ms,
                replay_budget,
                authority_grant_source,
            )
            .await?;
        self.accept_transport_relay_history_generation(
            transport,
            &config.scope_id,
            &config.stream_id,
        )?;
        let report = self
            .apply_native_lane_replay_plan(
                authority,
                &plan,
                generation,
                live_generation,
                authority_grant_source,
                now_unix_ms,
            )
            .map_err(ReplayApplyError::Sink)?;
        self.record_native_lane_held_disposition(authority, &plan);
        self.confirm_document_dependency_catchup_at_settled_native_head(
            authority,
            &plan,
            &report,
            native_replay_started_at,
        );
        Ok(report)
    }
    fn confirm_document_dependency_catchup_at_settled_native_head(
        &self,
        authority: &SyncAuthorityState,
        plan: &NativeLaneReplayPlan,
        report: &ReplayApplicationReport,
        native_replay_started_at: std::time::Instant,
    ) {
        if plan.reached_relay_head
            && plan.attention.is_none()
            && plan.held_in_memory.is_empty()
            && !report.pass_incomplete
            && !report.authority_catchup_required
        {
            self.host
                .confirm_document_dependency_catchup_after_native_head(
                    &authority.scope_id,
                    &super::space_document_lane_id(&authority.space_id),
                    native_replay_started_at,
                );
        }
    }

    pub(crate) fn apply_native_lane_replay_plan(
        &self,
        authority: &SyncAuthorityState,
        plan: &NativeLaneReplayPlan,
        generation: Option<u64>,
        live_generation: Option<u64>,
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
        now_unix_ms: u64,
    ) -> Result<ReplayApplicationReport, crate::RuntimeStoreAccessError> {
        let mut report = ReplayApplicationReport {
            fetched: plan.rows_fetched,
            rejected: plan.rejected_before_classifier,
            highest_accepted_cursor_sequence: plan.safe_cursor_sequence,
            highest_skipped_cursor_sequence: plan.highest_skipped_cursor_sequence,
            reached_relay_head: plan.reached_relay_head,
            relay_has_more: plan.relay_has_more,
            ..ReplayApplicationReport::default()
        };
        let mut executable: Vec<&ScheduledNativeReplayEnvelope> = plan.executable.iter().collect();
        let structure_publisher_device_id = run_blocking_sync_phase(|| {
            let Ok(mut store) = self
                .store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
            else {
                return Err(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                });
            };
            store.load_document_baseline_epoch_author_binding(
                &authority.scope_id,
                facets_sync::SPACE_AUTHORITY_STREAM_ID,
            )
        })?
        .map(|binding| binding.device_id);
        if let Some(publisher_device_id) = structure_publisher_device_id.as_deref() {
            let (publisher_rows, other_rows): (Vec<_>, Vec<_>) =
                executable.into_iter().partition(|scheduled| {
                    facets_authority_judge::parse_relay_signed_header(&scheduled.envelope)
                        .is_ok_and(|header| header.author_device_id == publisher_device_id)
                });
            executable = publisher_rows;
            executable.extend(other_rows);
        }
        if !plan.authenticated_gap_observations.is_empty() {
            self.ensure_sync_generations_current(generation, live_generation)?;
            for (epoch, observations) in plan.authenticated_gap_observations.iter().fold(
                BTreeMap::<u64, Vec<(String, u64)>>::new(),
                |mut grouped, ((epoch, author_device_id), sequence)| {
                    grouped
                        .entry(*epoch)
                        .or_default()
                        .push((author_device_id.clone(), *sequence));
                    grouped
                },
            ) {
                run_blocking_sync_phase(|| {
                    self.store
                        .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                        .record_authenticated_native_lane_observations(
                            &authority.scope_id,
                            &authority.stream_id,
                            epoch,
                            &observations,
                        )
                })?;
            }
        }
        let executable_floor = executable
            .iter()
            .map(|scheduled| scheduled.relay_sequence)
            .min();
        for straggler in &plan.skippable_stragglers {
            self.ensure_sync_generations_current(generation, live_generation)?;
            run_blocking_sync_phase(|| {
                self.store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                    .commit_refused_native_receive_receipt(
                        &authority.scope_id,
                        &authority.stream_id,
                        authority.accepted_epoch,
                        straggler.epoch,
                        &straggler.author_device_id,
                        straggler.lane_sequence,
                        straggler.relay_sequence,
                        &straggler.body_identity,
                        cursor_below_unapplied_rows(
                            plan.safe_cursor_sequence
                                .map(|cursor| cursor.min(straggler.relay_sequence)),
                            executable_floor,
                        ),
                    )
            })?;
        }
        let mut held_floor: Option<u64> = None;
        let before = (!executable.is_empty()).then(|| {
            self.host
                .operational_state_before_receipt(&authority.space_id)
        });
        let mut alerts_nothing = matches!(before, Some(None));
        let mut received = crate::runtime_capabilities::ReceivedSpacePage {
            operational_state_before: before.flatten().flatten(),
            operational_authors: std::collections::BTreeSet::new(),
        };
        let operational_stream_id = facets_store::space_operational_stream_id(&authority.space_id);
        for (index, scheduled) in executable.iter().copied().enumerate() {
            let unapplied_floor = executable[index + 1..]
                .iter()
                .map(|later| later.relay_sequence)
                .chain(held_floor)
                .min();
            self.ensure_sync_generations_current(generation, live_generation)?;
            let safe_cursor_sequence =
                cursor_below_unapplied_rows(plan.safe_cursor_sequence, unapplied_floor);
            match run_blocking_sync_phase(|| {
                self.apply_scheduled_native_replay_envelope(
                    &authority.space_id,
                    authority,
                    scheduled,
                    safe_cursor_sequence,
                    authority_grant_source,
                    scheduled.envelope.kind != facets_crypto::EnvelopeKind::Control
                        && plan
                            .covered_native_through
                            .is_some_and(|covered| scheduled.relay_sequence <= covered),
                    now_unix_ms,
                )
            })? {
                NativeReplayApplyOutcome::Applied(outcome) => {
                    report.accepted += 1;
                    report.settlement_progressed = true;
                    self.sync.note_remote_change_pending_presentation();
                    if let facets_sync::OpenMlsReplayEnvelopeOutcome::Applied { outcome, payload } =
                        outcome
                    {
                        if outcome == facets_sync::ReplayAppendOutcome::Appended {
                            report.appended += 1;
                            alerts_nothing |= payload.kind == facets_crypto::EnvelopeKind::Snapshot;
                            if let (true, Ok(header)) = (
                                payload.stream_id == operational_stream_id,
                                facets_authority_judge::parse_relay_signed_header(
                                    &scheduled.envelope,
                                ),
                            ) {
                                received
                                    .operational_authors
                                    .insert(header.author_participant_id);
                            }
                        }
                    }
                }
                NativeReplayApplyOutcome::ExactDuplicate { progress } => {
                    if progress != facets_store::NativeSettlementProgress::Unchanged {
                        report.accepted += 1;
                    }
                }
                NativeReplayApplyOutcome::Unsettled(outcome) => {
                    report.rejected += 1;
                    let row_cursor_sequence =
                        safe_cursor_sequence.map(|cursor| cursor.min(scheduled.relay_sequence));
                    match run_blocking_sync_phase(|| {
                        self.settle_unapplied_native_row(
                            authority,
                            &scheduled.envelope,
                            scheduled.relay_sequence,
                            outcome,
                            row_cursor_sequence,
                        )
                    })? {
                        (facets_sync::RowVerdict::Refuse(reason), progress) => {
                            if progress != facets_store::NativeSettlementProgress::Unchanged {
                                report.settled_refusals += 1;
                            }
                            if progress == facets_store::NativeSettlementProgress::ReceiptWritten {
                                report.settlement_progressed = true;
                                self.sync.note_remote_change_pending_presentation();
                            }
                            if reason == facets_sync::RefusalReason::ConflictingCarrier {
                                self.warn_product_of_conflicting_carrier(authority, scheduled)?;
                            }
                        }
                        (
                            facets_sync::RowVerdict::Retry(_)
                            | facets_sync::RowVerdict::ReasonGone(_),
                            _,
                        ) => {
                            held_floor =
                                Some(held_floor.map_or(scheduled.relay_sequence, |floor| {
                                    floor.min(scheduled.relay_sequence)
                                }));
                        }
                        (facets_sync::RowVerdict::Wait(wait), _) => {
                            report.held += 1;
                            held_floor =
                                Some(held_floor.map_or(scheduled.relay_sequence, |floor| {
                                    floor.min(scheduled.relay_sequence)
                                }));
                            if wait == facets_sync::Wait::Data(facets_sync::DataWait::KeyForEpoch) {
                                report.authority_catchup_required = true;
                            }
                        }
                    }
                }
            }
        }
        report.highest_accepted_cursor_sequence =
            cursor_below_unapplied_rows(report.highest_accepted_cursor_sequence, held_floor);
        report.highest_skipped_cursor_sequence =
            cursor_below_unapplied_rows(report.highest_skipped_cursor_sequence, held_floor);
        if let Some(passable) = plan.highest_skipped_cursor_sequence {
            let mut refused = plan
                .permanently_refused_skips
                .iter()
                .filter(|skip| skip.relay_sequence <= passable)
                .collect::<Vec<_>>();
            refused.sort_by(|left, right| {
                left.author_device_id
                    .cmp(&right.author_device_id)
                    .then(left.lane_sequence.cmp(&right.lane_sequence))
            });
            for skip in refused {
                self.ensure_sync_generations_current(generation, live_generation)?;
                run_blocking_sync_phase(|| {
                    self.store
                        .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                        .commit_refused_native_receive_receipt(
                            &authority.scope_id,
                            &authority.stream_id,
                            authority.accepted_epoch,
                            skip.epoch,
                            &skip.author_device_id,
                            skip.lane_sequence,
                            skip.relay_sequence,
                            &skip.body_identity,
                            None,
                        )
                })?;
            }
        }
        if plan.attention.as_ref().is_some_and(|attention| {
            attention.reason == NativeReplayAttentionReason::AuthorityCatchupRequired
        }) {
            report.authority_catchup_required = true;
        }
        report.pass_incomplete = plan.attention.as_ref().is_some_and(|attention| {
            attention.reason == NativeReplayAttentionReason::HistorySearchIncomplete
        });
        if let Some(NativeReplayAttention {
            reason: NativeReplayAttentionReason::WithheldRelayPosition { .. },
            ..
        }) = plan.attention.as_ref()
        {
            self.record_native_lane_withheld_relay_position(authority);
        }
        self.commit_native_lane_cursor_progress(authority, &report)?;
        self.host
            .record_files_tree_checkpoints_after_native_settlement(authority)?;
        if alerts_nothing {
            received.operational_authors.clear();
        }
        if report.appended > 0 {
            self.host
                .refresh_space_derived_records(&authority.space_id, Some(received));
        }
        Ok(report)
    }

    fn commit_native_lane_cursor_progress(
        &self,
        authority: &SyncAuthorityState,
        report: &ReplayApplicationReport,
    ) -> Result<(), StoreError> {
        let Some(cursor_sequence) = max_option_u64(
            report.highest_accepted_cursor_sequence,
            report.highest_skipped_cursor_sequence,
        ) else {
            return Ok(());
        };
        run_blocking_sync_phase(|| {
            self.store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .update_sync_accepted_cursor_sequence(
                    &authority.scope_id,
                    &authority.stream_id,
                    authority.accepted_epoch,
                    cursor_sequence,
                )
        })
    }

    pub(crate) fn apply_scheduled_native_replay_envelope(
        &self,
        expected_space_id: &facets_sync::SpaceId,
        authority: &SyncAuthorityState,
        scheduled: &ScheduledNativeReplayEnvelope,
        safe_cursor_sequence: Option<u64>,
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
        covered_by_snapshot: bool,
        now_unix_ms: u64,
    ) -> Result<NativeReplayApplyOutcome, crate::RuntimeStoreAccessError> {
        let context = NativeLaneContext {
            space_id: authority.space_id.clone(),
            scope_id: authority.scope_id.clone(),
            lane_id: authority.stream_id.clone(),
            epoch: authority.accepted_epoch,
        };
        if !scheduled.disposition.executes()
            || expected_space_id.trim().is_empty()
            || authority.space_id != *expected_space_id
            || authority.scope_id != scheduled.envelope.scope_id
            || authority.stream_id != scheduled.envelope.stream_id
            || !context.processes_epoch(scheduled.envelope.epoch)
        {
            return Err(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            }
            .into());
        }
        self.host
            .ensure_stream_authority_by_authority(
                authority,
                facets_runtime_foundation::StreamAuthorityCheck::Replay(authority_grant_source),
            )
            .map_err(facets_runtime_foundation::StreamAuthorityRefusal::into_start_error)
        .map_err(|error| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_REPLAY_APPLY_SCHEDULED_NATIVE_REPLAY_ENVELOPE_CAPABILITY_AUTHORIZATION_1, crate::RuntimeDiagnosticErrorClass::sync_start_source_cause_diagnostic_class(&error), false);
crate::RuntimeStoreAccessError::SyncGateFailed {
            state: self.authority.state(),
            reason: crate::SyncGateRefusal::ReplaySpaceCapabilityAuthorizationFailed,
        }
})?;

        let public_data = match facets_authority_judge::AuthorityVerdict::evaluate_replay(
            authority,
            &scheduled.envelope,
            &scheduled.author,
        )
        .unwrap_or_else(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_REPLAY_AUTHORITY_VERDICT,
                facets_runtime_foundation::SyncAuthorityFailureSite::SyncCauseAuthority
                    .class(error),
                false,
            );
            facets_authority_judge::AuthorityVerdict::from_replay_error(
                error,
                authority,
                &scheduled.envelope,
            )
        }) {
            facets_authority_judge::AuthorityVerdict::Accepted { author, .. } => author,
            verdict => {
                return Ok(NativeReplayApplyOutcome::Unsettled(
                    facets_authority_judge::RowOutcome::Authority(verdict),
                ));
            }
        };
        let body_identity = scheduled.envelope.content_identity().map_err(|error| {
            self.diagnostics.record_runtime_local_failure(
                "product-sync",
                crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY,
                facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            );
            crate::RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::NativeReplayContentIdentityInvalid,
            }
        })?;
        let fact = AuthenticatedNativeCarrierFact {
            space_id: authority.space_id.clone(),
            scope_id: scheduled.envelope.scope_id.clone(),
            lane_id: scheduled.envelope.stream_id.clone(),
            epoch: scheduled.envelope.epoch,
            protection_profile: scheduled.envelope.protection_profile(),
            author_device_id: public_data.author_device_id.clone(),
            lane_sequence: scheduled.envelope.lane_sequence,
            relay_sequence: scheduled.relay_sequence,
            body_identity: body_identity.clone(),
        };
        let authenticated = AuthenticatedNativeReplayEnvelope {
            envelope: scheduled.envelope.clone(),
            relay_sequence: scheduled.relay_sequence,
            fact: fact.clone(),
            author: scheduled.author.clone(),
        };
        let sender_facts =
            load_native_sender_receive_facts(self, &context, &[authenticated], std::iter::empty())?;
        let current = classify_current_native_lane(&context, &sender_facts, &[fact]);
        let mut classified = current
            .senders
            .into_iter()
            .flat_map(|sender| sender.carriers)
            .chain(current.rejected);
        let disposition = classified
            .next()
            .filter(|_| classified.next().is_none())
            .ok_or(StoreError::InvalidEnvelope {
                cause: facets_store::StoreEnvelopeCause::Direct,
            })?
            .disposition;
        let safe_cursor_sequence =
            safe_cursor_sequence.map(|cursor| cursor.min(scheduled.relay_sequence));

        for refusing in [&disposition, &scheduled.disposition] {
            if let NativeSlotSettlement::SettleRefusal(outcome) = refusing.slot_settlement() {
                if let Some(detail) = refusing.carrier_diagnostic_detail() {
                    self.record_native_lane_refused_carrier(authority, detail);
                }
                return Ok(NativeReplayApplyOutcome::Unsettled(outcome));
            }
        }
        if disposition.slot_settlement() == NativeSlotSettlement::SettleExactDuplicate {
            let progress = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .commit_exact_native_receive_cursor(
                    &scheduled.envelope.scope_id,
                    &scheduled.envelope.stream_id,
                    authority.accepted_epoch,
                    scheduled.envelope.epoch,
                    &public_data.author_device_id,
                    scheduled.envelope.lane_sequence,
                    scheduled.relay_sequence,
                    &body_identity,
                    safe_cursor_sequence,
                )?;
            return Ok(NativeReplayApplyOutcome::ExactDuplicate { progress });
        }
        if disposition.slot_settlement() != NativeSlotSettlement::Apply
            || scheduled.disposition.slot_settlement() != NativeSlotSettlement::Apply
        {
            return Err(StoreError::InvalidEnvelope {
                cause: facets_store::StoreEnvelopeCause::Direct,
            }
            .into());
        }

        let outcome = persist_cycle_outcomes::dispatch_openmls_replay_envelope(
            self,
            authority,
            &public_data,
            &scheduled.envelope,
            scheduled.relay_sequence,
            RELAY_REPLAY_UPDATE_ORIGIN,
            covered_by_snapshot,
            Some(facets_store::NativeReceiveCoordinates {
                epoch: scheduled.envelope.epoch,
                author_device_id: public_data.author_device_id.clone(),
                lane_sequence: scheduled.envelope.lane_sequence,
                body_identity,
                safe_cursor_sequence,
            }),
            match &scheduled.author {
                facets_authority_judge::EnvelopeAuthorSignature::AuthenticatedSender {
                    signing_public_key,
                } => signing_public_key,
                _ => &[],
            },
            now_unix_ms,
        )?
        .ok_or(StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::Direct,
        })?;
        match &outcome {
            facets_sync::OpenMlsReplayEnvelopeOutcome::Applied {
                outcome: facets_sync::ReplayAppendOutcome::Appended,
                ..
            } => Ok(NativeReplayApplyOutcome::Applied(outcome)),
            facets_sync::OpenMlsReplayEnvelopeOutcome::RejectedWithProgress
            | facets_sync::OpenMlsReplayEnvelopeOutcome::AlreadyAppliedLocalPublish { .. } => {
                Ok(NativeReplayApplyOutcome::Applied(outcome))
            }
            facets_sync::OpenMlsReplayEnvelopeOutcome::AuthorityCatchupRequired => {
                Ok(NativeReplayApplyOutcome::Unsettled(
                    facets_authority_judge::RowOutcome::KeyingCatchupRequired,
                ))
            }
            facets_sync::OpenMlsReplayEnvelopeOutcome::InvalidBody
            | facets_sync::OpenMlsReplayEnvelopeOutcome::Applied {
                outcome: facets_sync::ReplayAppendOutcome::Rejected,
                ..
            } => Ok(NativeReplayApplyOutcome::Unsettled(
                facets_authority_judge::RowOutcome::InvalidBody,
            )),
            facets_sync::OpenMlsReplayEnvelopeOutcome::Applied {
                outcome: facets_sync::ReplayAppendOutcome::Held,
                ..
            } => Ok(NativeReplayApplyOutcome::Unsettled(
                facets_authority_judge::RowOutcome::CounterAdvanceBoundExceeded,
            )),
            facets_sync::OpenMlsReplayEnvelopeOutcome::Applied { .. }
            | facets_sync::OpenMlsReplayEnvelopeOutcome::AlreadyAppliedControl { .. }
            | facets_sync::OpenMlsReplayEnvelopeOutcome::RejectedDeletedStream => {
                Err(StoreError::InvalidEnvelope {
                    cause: facets_store::StoreEnvelopeCause::Direct,
                }
                .into())
            }
        }
    }
    pub(crate) async fn plan_native_lane_replay_within_progress_budget<T>(
        &self,
        transport: &mut T,
        expected_space_id: &facets_sync::SpaceId,
        config: ReplayApplyConfig,
        authority: &SyncAuthorityState,
        now_unix_ms: u64,
        budget: SyncProgressBudget,
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
    ) -> Result<NativeLaneReplayPlan, ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        self.plan_native_lane_replay_with_optional_terminal_epoch(
            transport,
            expected_space_id,
            config,
            authority,
            None,
            None,
            false,
            now_unix_ms,
            budget,
            authority_grant_source,
        )
        .await
    }
    pub(crate) async fn plan_native_lane_replay_with_optional_terminal_epoch<T>(
        &self,
        transport: &mut T,
        expected_space_id: &facets_sync::SpaceId,
        config: ReplayApplyConfig,
        authority: &SyncAuthorityState,
        optional_terminal_epoch: Option<u64>,
        relay_ceiling: Option<u64>,
        removes_this_device: bool,
        now_unix_ms: u64,
        budget: SyncProgressBudget,
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
    ) -> Result<NativeLaneReplayPlan, ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        if expected_space_id.trim().is_empty()
            || authority.space_id != *expected_space_id
            || authority.scope_id != config.scope_id
            || authority.stream_id != config.stream_id
            || authority.accepted_epoch != config.accepted_epoch
            || optional_terminal_epoch.is_some_and(|terminal_epoch| {
                config.accepted_epoch.checked_add(1) != Some(terminal_epoch)
            })
        {
            return Err(ReplayApplyError::Sink(
                StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                }
                .into(),
            ));
        }
        run_blocking_sync_phase(|| {
            self.host
            .ensure_stream_authority_by_authority(
                authority,
                facets_runtime_foundation::StreamAuthorityCheck::Replay(authority_grant_source),
            )
            .map_err(facets_runtime_foundation::StreamAuthorityRefusal::into_start_error)
        })
        .map_err(|error| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_REPLAY_PLAN_NATIVE_LANE_CAPABILITY_AUTHORIZATION_1, crate::RuntimeDiagnosticErrorClass::sync_start_source_cause_diagnostic_class(&error), false);
crate::RuntimeStoreAccessError::SyncGateFailed {
            state: self.authority.state(),
            reason: crate::SyncGateRefusal::ReplaySpaceCapabilityAuthorizationFailed,
        }
})
        .map_err(ReplayApplyError::Sink)?;

        let started_at = facets_clock_entropy::monotonic_now();
        let mut request =
            run_blocking_sync_phase(|| self.prepare_replay_request(&config, authority))
                .map_err(|error| ReplayApplyError::Sink(error.into()))?;
        if request.after_relay_sequence == Some(0) {
            request.after_relay_sequence = None;
        }
        let starting_cursor = request.after_relay_sequence;
        let retry_at_unix_ms = now_unix_ms.saturating_add(SYNC_PROGRESS_RETRY_ATTENTION_MS);
        let Some(remaining) = remaining_native_replay_time(started_at, budget) else {
            return Ok(native_replay_attention_plan(
                starting_cursor,
                NativeReplayAttentionReason::HistorySearchIncomplete,
                retry_at_unix_ms,
            ));
        };
        let relay_withholds_head =
            config.relay_head == facets_sync::RelayHeadAccess::WithheldFromThisDevice;
        let head_sequence = if relay_withholds_head {
            relay_ceiling
        } else {
            let head = match facets_clock_entropy::timeout(
                remaining,
                transport.head_async(StreamHeadRequest::new(
                    config.scope_id.clone(),
                    &config.stream_id,
                )),
            )
            .await
            {
                Ok(result) => result.map_err(ReplayApplyError::Transport)?,
                Err(facets_clock_entropy::Elapsed { .. }) => {
                    return Ok(native_replay_attention_plan(
                        starting_cursor,
                        NativeReplayAttentionReason::RelayHistoryStalled,
                        retry_at_unix_ms,
                    ))
                }
            };
            if head.scope_id != config.scope_id
                || head.stream_id != config.stream_id
                || head.epoch == Some(0)
                || head.relay_sequence == Some(0)
            {
                return Err(ReplayApplyError::Sink(
                    StoreError::InvalidEnvelope {
                        cause: facets_store::StoreEnvelopeCause::Direct,
                    }
                    .into(),
                ));
            }
            if starting_cursor
                .zip(head.relay_sequence)
                .is_some_and(|(starting_cursor, head_sequence)| starting_cursor > head_sequence)
                || (starting_cursor.is_some() && head.relay_sequence.is_none())
            {
                return self
                    .host
                    .diagnose_replay_store_result(
                        crate::RuntimeDiagnosticStage::REPLAY_NATIVE_HEAD_CONTINUITY,
                        Err(StoreError::RelayHistoryReplaced),
crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_FETCH_RESULT_NATIVE_HEAD_CONTINUITY_1,
)
                    .map_err(|error| ReplayApplyError::Sink(error.into()));
            }
            let Some(relay_head_sequence) = head.relay_sequence else {
                if relay_ceiling.is_some_and(|ceiling| ceiling > 0) {
                    return Err(ReplayApplyError::Sink(
                        StoreError::RelayHistoryReplaced.into(),
                    ));
                }
                return Ok(NativeLaneReplayPlan {
                    safe_cursor_sequence: starting_cursor,
                    reached_relay_head: true,
                    ..NativeLaneReplayPlan::default()
                });
            };
            if relay_ceiling.is_some_and(|ceiling| ceiling > relay_head_sequence) {
                return Err(ReplayApplyError::Sink(
                    StoreError::RelayHistoryReplaced.into(),
                ));
            }
            Some(
                relay_ceiling
                    .map(|ceiling| ceiling.min(relay_head_sequence))
                    .unwrap_or(relay_head_sequence),
            )
        };
        if starting_cursor
            .zip(head_sequence)
            .is_some_and(|(cursor, head_sequence)| cursor >= head_sequence)
        {
            return Ok(NativeLaneReplayPlan {
                safe_cursor_sequence: starting_cursor,
                reached_relay_head: true,
                ..NativeLaneReplayPlan::default()
            });
        }

        let mut pass_history_generation = self
            .bind_persisted_relay_history_generation(
                transport,
                &config.scope_id,
                &config.stream_id,
            )?
            .map(Some);

        let page_limit = config.limit.unwrap_or(100);
        if page_limit == 0 {
            return Err(ReplayApplyError::Sink(
                StoreError::InvalidEnvelope {
                    cause: facets_store::StoreEnvelopeCause::Direct,
                }
                .into(),
            ));
        }
        request.limit = Some(page_limit);
        let context = NativeLaneContext {
            space_id: authority.space_id.clone(),
            scope_id: config.scope_id.clone(),
            lane_id: config.stream_id.clone(),
            epoch: config.accepted_epoch,
        };
        let mut authenticated_rows = Vec::new();
        let mut plan = NativeLaneReplayPlan {
            safe_cursor_sequence: starting_cursor,
            ..NativeLaneReplayPlan::default()
        };
        let mut authority_catchup_sequence = None;
        let mut fetched_relay_sequences = std::collections::BTreeSet::new();
        let mut untrusted_sequence = None;
        let mut skipped_low: Option<u64> = None;
        let mut skipped_high: Option<u64> = None;
        let mut withheld_sequence: Option<u64> = None;
        let installed_snapshot = run_blocking_sync_phase(|| {
            self.store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .load_installed_structure_snapshot(&config.scope_id)
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })
        })
        .map_err(|error| ReplayApplyError::Sink(error.into()))?;
        let pruned_history = facets_runtime_foundation::PrunedHistorySnapshot::newest_known(
            self.sync.pruned_history_snapshot(&config.scope_id),
            installed_snapshot.as_ref(),
        );
        plan.covered_native_through =
            pruned_history.map(|snapshot| snapshot.covers.native_relay_sequence);
        let admission_epoch =
            run_blocking_sync_phase(|| self.local_admission_epoch_for_space(&authority.space_id))
                .map_err(|error| ReplayApplyError::Sink(error.into()))?;
        let mut straggler_candidates: Vec<SkippableNativeStraggler> = Vec::new();
        let mut refusal_candidates: Vec<SkippableNativeStraggler> = Vec::new();

        loop {
            let remaining = remaining_native_replay_time(started_at, budget)
                .filter(|_| plan.pages_fetched < budget.max_steps);
            let Some(remaining) = remaining else {
                self.settle_exhausted_native_search(
                    &context,
                    &mut plan,
                    NativeReplayAttentionReason::HistorySearchIncomplete,
                    retry_at_unix_ms,
                )?;
                return Ok(plan);
            };
            let response = match facets_clock_entropy::timeout(
                remaining,
                transport.replay_async(request.clone()),
            )
            .await
            {
                Ok(result) => result.map_err(ReplayApplyError::Transport)?,
                Err(facets_clock_entropy::Elapsed { .. }) => {
                    self.settle_exhausted_native_search(
                        &context,
                        &mut plan,
                        NativeReplayAttentionReason::RelayHistoryStalled,
                        retry_at_unix_ms,
                    )?;
                    return Ok(plan);
                }
            };
            if transport.supports_history_generation() {
                let page_history_generation =
                    transport.last_history_generation().map(str::to_owned);
                match &pass_history_generation {
                    Some(expected) if *expected != page_history_generation => {
                        return self
                            .host
                            .diagnose_replay_store_result(
                                crate::RuntimeDiagnosticStage::REPLAY_HISTORY_GENERATION,
                                Err(StoreError::RelayHistoryReplaced),
crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_FETCH_RESULT_HISTORY_GENERATION_1,
)
                            .map_err(|error| ReplayApplyError::Sink(error.into()));
                    }
                    Some(_) => {}
                    None => pass_history_generation = Some(page_history_generation),
                }
            }
            plan.pages_fetched = plan.pages_fetched.saturating_add(1);
            let ReplayResponse {
                mut envelopes,
                mut relay_sequences,
                has_more,
                after_row_identity: _,
            } = response;
            if envelopes.len() != relay_sequences.len()
                || u64::try_from(envelopes.len()).map_or(true, |count| count > page_limit)
            {
                return Err(ReplayApplyError::Sink(
                    StoreError::InvalidEnvelope {
                        cause: facets_store::StoreEnvelopeCause::Direct,
                    }
                    .into(),
                ));
            }
            if relay_sequences.windows(2).any(|pair| pair[0] >= pair[1]) {
                return Err(ReplayApplyError::Sink(
                    StoreError::InvalidEnvelope {
                        cause: facets_store::StoreEnvelopeCause::Direct,
                    }
                    .into(),
                ));
            }
            plan.rows_fetched = plan.rows_fetched.saturating_add(envelopes.len());
            if let Some(first_past_cutoff) = head_sequence.and_then(|head_sequence| {
                relay_sequences
                    .iter()
                    .position(|sequence| *sequence > head_sequence)
            }) {
                relay_sequences.truncate(first_past_cutoff);
                envelopes.truncate(first_past_cutoff);
            }
            let fetched_row_identities = self
                .relay_row_identities(&envelopes, &relay_sequences)
                .map_err(ReplayApplyError::Sink)?;
            self.stage_relay_row_identities(
                &config.scope_id,
                &config.stream_id,
                &fetched_row_identities,
            )
            .map_err(|error| ReplayApplyError::Sink(error.into()))?;
            let page_highest_sequence = relay_sequences.iter().copied().max();
            let page_reached_head = page_highest_sequence
                .zip(head_sequence)
                .is_some_and(|(sequence, head_sequence)| sequence >= head_sequence);
            let page_reached_relay_bound = page_reached_head || (relay_withholds_head && !has_more);
            plan.relay_has_more = has_more;
            let previous_page_cursor = request.after_relay_sequence;
            fetched_relay_sequences.extend(relay_sequences.iter().copied());
            if let Some(withheld) = first_withheld_relay_sequence(
                previous_page_cursor,
                &relay_sequences,
                pruned_history.as_ref(),
            ) {
                withheld_sequence =
                    Some(withheld_sequence.map_or(withheld, |current: u64| current.min(withheld)));
                plan.withheld_relay_sequence = withheld_sequence;
                self.sync.record_lane_history_gap(&config.scope_id);
            }

            for (envelope, relay_sequence) in envelopes.into_iter().zip(relay_sequences) {
                if envelope.kind != facets_crypto::EnvelopeKind::Control
                    && pruned_history.as_ref().is_some_and(|snapshot| {
                        snapshot.covers_native_row(envelope.epoch, relay_sequence)
                    })
                {
                    continue;
                }
                if previous_page_cursor.is_some_and(|cursor| relay_sequence <= cursor)
                    || envelope.scope_id != config.scope_id
                    || envelope.stream_id != config.stream_id
                {
                    untrusted_sequence = Some(
                        untrusted_sequence
                            .map_or(relay_sequence, |current: u64| current.min(relay_sequence)),
                    );
                    plan.rejected_before_classifier =
                        plan.rejected_before_classifier.saturating_add(1);
                    continue;
                }
                let mut retained_past_epoch_public_data = None;
                let straggler = pre_admission_straggler(
                    self.diagnostics,
                    admission_epoch,
                    &envelope,
                    relay_sequence,
                );
                let author = match straggler {
                    Some(_) => facets_authority_judge::EnvelopeAuthorSignature::Unauthenticated,
                    None => run_blocking_sync_phase(|| {
                        self.native_replay_author_proof(authority, &envelope, relay_sequence)
                    })
                    .map_err(|error| ReplayApplyError::Sink(error.into()))?,
                };
                if envelope.epoch != config.accepted_epoch {
                    match straggler {
                        Some(candidate) => straggler_candidates.push(candidate),
                        None => match evaluate_replay_envelope(authority, &envelope, &author) {
                            Err(error) => {
                                let skipped = self.dispose_unauthorized_replay(
                                    &mut refusal_candidates,
                                    error,
                                    &envelope,
                                    relay_sequence,
                                    authority,
                                );
                                if !skipped {
                                    authority_catchup_sequence = Some(
                                        authority_catchup_sequence
                                            .map_or(relay_sequence, |current: u64| {
                                                current.min(relay_sequence)
                                            }),
                                    );
                                }
                            }
                            Ok(public_data) => {
                                if context.processes_epoch(envelope.epoch) {
                                    retained_past_epoch_public_data = Some(public_data);
                                } else if !run_blocking_sync_phase(|| {
                                    self.own_native_publication_confirmed(
                                        &envelope,
                                        &public_data.author_device_id,
                                        relay_sequence,
                                    )
                                })
                                .map_err(ReplayApplyError::Sink)?
                                {
                                    untrusted_sequence = Some(
                                        untrusted_sequence
                                            .map_or(relay_sequence, |current: u64| {
                                                current.min(relay_sequence)
                                            }),
                                    );
                                }
                            }
                        },
                    }
                    if retained_past_epoch_public_data.is_none() {
                        plan.rejected_before_classifier =
                            plan.rejected_before_classifier.saturating_add(1);
                        continue;
                    }
                }
                let public_data = match retained_past_epoch_public_data
                    .map(Ok)
                    .unwrap_or_else(|| evaluate_replay_envelope(authority, &envelope, &author))
                {
                    Ok(public_data) => public_data,
                    Err(error) => {
                        let skipped = self.dispose_unauthorized_replay(
                            &mut refusal_candidates,
                            error,
                            &envelope,
                            relay_sequence,
                            authority,
                        );
                        if !skipped {
                            authority_catchup_sequence = Some(
                                authority_catchup_sequence
                                    .map_or(relay_sequence, |current| current.min(relay_sequence)),
                            );
                        }
                        plan.rejected_before_classifier =
                            plan.rejected_before_classifier.saturating_add(1);
                        continue;
                    }
                };
                let body_identity = envelope
                    .content_identity()
                    .map_err(|error| { self.diagnostics.record_runtime_local_failure("product-sync", crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error), false); crate::RuntimeStoreAccessError::SyncGateFailed {
                        state: self.authority.state(),
                        reason: crate::SyncGateRefusal::NativeReplayContentIdentityInvalid,
                    } })
                    .map_err(ReplayApplyError::Sink)?;
                let fact = AuthenticatedNativeCarrierFact {
                    space_id: authority.space_id.clone(),
                    scope_id: envelope.scope_id.clone(),
                    lane_id: envelope.stream_id.clone(),
                    epoch: envelope.epoch,
                    protection_profile: envelope.protection_profile(),
                    author_device_id: public_data.author_device_id,
                    lane_sequence: envelope.lane_sequence,
                    relay_sequence,
                    body_identity,
                };
                authenticated_rows.push(AuthenticatedNativeReplayEnvelope {
                    envelope,
                    relay_sequence,
                    fact,
                    author,
                });
            }

            let sender_facts = run_blocking_sync_phase(|| {
                load_native_sender_receive_facts(
                    self,
                    &context,
                    &authenticated_rows,
                    straggler_candidates
                        .iter()
                        .chain(refusal_candidates.iter())
                        .map(|candidate| (candidate.epoch, candidate.author_device_id.as_str())),
                )
            })
            .map_err(|error| ReplayApplyError::Sink(error.into()))?;
            let carrier_facts = authenticated_rows
                .iter()
                .map(|row| row.fact.clone())
                .collect::<Vec<_>>();
            let (skippable, blocked_straggler_sequence) =
                resolve_skippable_stragglers(&sender_facts, &carrier_facts, &straggler_candidates);
            let mut planned_sender_facts = sender_facts.clone();
            for skip in &skippable {
                let Some(sender) = planned_sender_facts.iter_mut().find(|sender| {
                    sender.epoch == skip.epoch && sender.author_device_id == skip.author_device_id
                }) else {
                    return Err(ReplayApplyError::Sink(
                        StoreError::InvalidEnvelope {
                            cause: facets_store::StoreEnvelopeCause::Direct,
                        }
                        .into(),
                    ));
                };
                if skip.lane_sequence != sender.contiguous_sequence.saturating_add(1) {
                    return Err(ReplayApplyError::Sink(
                        StoreError::InvalidEnvelope {
                            cause: facets_store::StoreEnvelopeCause::Direct,
                        }
                        .into(),
                    ));
                }
                sender.contiguous_sequence = skip.lane_sequence;
            }
            let schedule =
                classify_current_native_lane(&context, &planned_sender_facts, &carrier_facts);
            let gap_observations = schedule
                .senders
                .iter()
                .flat_map(|sender| sender.carriers.iter())
                .filter(|classified| classified.disposition.observes_sender_gap())
                .fold(
                    BTreeMap::<(u64, String), u64>::new(),
                    |mut observed, classified| {
                        observed
                            .entry((
                                classified.carrier.epoch,
                                classified.carrier.author_device_id.clone(),
                            ))
                            .and_modify(|sequence| {
                                *sequence = (*sequence).max(classified.carrier.lane_sequence)
                            })
                            .or_insert(classified.carrier.lane_sequence);
                        observed
                    },
                )
                .into_iter()
                .collect::<Vec<_>>();
            for (author_epoch, sequence) in gap_observations {
                plan.authenticated_gap_observations
                    .entry(author_epoch)
                    .and_modify(|observed| *observed = (*observed).max(sequence))
                    .or_insert(sequence);
            }
            let (executable, mut held_in_memory) =
                materialize_native_replay_schedule(&authenticated_rows, &schedule)
                    .map_err(|error| ReplayApplyError::Sink(error.into()))?;
            if removes_this_device {
                held_in_memory.retain(|held| {
                    held.envelope.kind == facets_crypto::EnvelopeKind::Control
                        || !matches!(
                            held.disposition,
                            NativeCarrierDisposition::GapLimitExceeded { .. }
                        )
                });
            }
            plan.classifier_inputs = authenticated_rows.len();
            plan.executable = executable;
            plan.held_in_memory = held_in_memory;
            let (permanently_refused_skips, blocked_permanent_refusal_sequence) =
                resolve_permanently_refused_skips_from_schedule(
                    &sender_facts,
                    &schedule,
                    &refusal_candidates,
                );
            for skip in &permanently_refused_skips {
                self.consume_into_replay_skip_frontier(
                    &mut skipped_low,
                    &mut skipped_high,
                    skip.relay_sequence,
                    crate::RuntimeDiagnosticErrorClass::REPLAY_PERMANENTLY_REFUSED,
                );
            }
            plan.permanently_refused_skips = permanently_refused_skips;
            plan.rejected_before_classifier = plan
                .rejected_before_classifier
                .saturating_sub(skippable.len());
            plan.skippable_stragglers = skippable;

            if let Some(blocked_sequence) = authority_catchup_sequence {
                let earliest_blocking_sequence = plan
                    .held_in_memory
                    .iter()
                    .map(|row| row.relay_sequence)
                    .chain(untrusted_sequence)
                    .chain(blocked_straggler_sequence)
                    .chain(blocked_permanent_refusal_sequence)
                    .chain(withheld_sequence)
                    .chain(std::iter::once(blocked_sequence))
                    .min()
                    .unwrap_or(blocked_sequence);
                let earliest_unresolved_sequence = skipped_low
                    .map_or(earliest_blocking_sequence, |skipped| {
                        skipped.min(earliest_blocking_sequence)
                    });
                let settled_before_unresolved = fetched_relay_sequences
                    .range(..earliest_unresolved_sequence)
                    .try_fold(starting_cursor, |cursor, sequence| match cursor {
                        Some(settled)
                            if settled.checked_add(1) != Some(*sequence)
                                && !pruned_history.as_ref().is_some_and(|snapshot| {
                                    snapshot.covers_native_position(sequence.saturating_sub(1))
                                }) =>
                        {
                            Err(cursor)
                        }
                        _ => Ok(Some(*sequence)),
                    });
                let pruned_before_unresolved =
                    earliest_unresolved_sequence
                        .checked_sub(1)
                        .filter(|sequence| {
                            pruned_history
                                .as_ref()
                                .is_some_and(|snapshot| snapshot.covers_native_position(*sequence))
                        });
                plan.safe_cursor_sequence = match settled_before_unresolved {
                    Ok(cursor) => cursor.max(pruned_before_unresolved),
                    Err(cursor) => cursor,
                };
                plan.highest_skipped_cursor_sequence =
                    skipped_high.filter(|skipped| *skipped < earliest_blocking_sequence);
                plan.attention = Some(NativeReplayAttention {
                    reason: NativeReplayAttentionReason::AuthorityCatchupRequired,
                    retry_at_unix_ms,
                });
                return Ok(plan);
            }
            if (page_highest_sequence.is_none() && !page_reached_relay_bound)
                || previous_page_cursor.is_some_and(|cursor| {
                    page_highest_sequence.is_some_and(|sequence| sequence <= cursor)
                })
            {
                plan.attention = Some(NativeReplayAttention {
                    reason: NativeReplayAttentionReason::RelayHistoryStalled,
                    retry_at_unix_ms,
                });
                return Ok(plan);
            }
            if plan.held_in_memory.is_empty()
                && untrusted_sequence.is_none()
                && blocked_straggler_sequence.is_none()
                && blocked_permanent_refusal_sequence.is_none()
                && skipped_low.is_none()
                && withheld_sequence.is_none()
            {
                plan.safe_cursor_sequence = page_highest_sequence.or(previous_page_cursor);
                plan.reached_relay_head = page_reached_relay_bound;
                return Ok(plan);
            }

            let earliest_held = plan
                .held_in_memory
                .iter()
                .min_by_key(|row| row.relay_sequence);
            let earliest_blocking_sequence = earliest_held
                .map(|row| row.relay_sequence)
                .into_iter()
                .chain(untrusted_sequence)
                .chain(blocked_straggler_sequence)
                .chain(blocked_permanent_refusal_sequence)
                .chain(withheld_sequence)
                .min();
            let earliest_unresolved_sequence = earliest_blocking_sequence
                .into_iter()
                .chain(skipped_low)
                .min()
                .expect("held, untrusted, blocked, or skipped replay history has an earliest row");
            plan.safe_cursor_sequence =
                cursor_before_blocked_relay_sequence(starting_cursor, earliest_unresolved_sequence);
            plan.highest_skipped_cursor_sequence = skipped_high.filter(|skipped| {
                earliest_blocking_sequence.is_none_or(|blocking| *skipped < blocking)
            });
            if page_reached_relay_bound {
                plan.reached_relay_head = true;
                plan.attention = Some(NativeReplayAttention {
                    reason: if withheld_sequence == Some(earliest_unresolved_sequence) {
                        NativeReplayAttentionReason::WithheldRelayPosition {
                            missing_sequence: earliest_unresolved_sequence,
                        }
                    } else if untrusted_sequence == Some(earliest_unresolved_sequence)
                        || skipped_low == Some(earliest_unresolved_sequence)
                    {
                        NativeReplayAttentionReason::UntrustedCarrier
                    } else if blocked_straggler_sequence == Some(earliest_unresolved_sequence) {
                        NativeReplayAttentionReason::PreAdmissionStragglerBlocked
                    } else if let Some(earliest_held) = earliest_held
                        .filter(|held| held.relay_sequence == earliest_unresolved_sequence)
                    {
                        exhausted_history_attention(earliest_held)
                    } else {
                        blocked_refusal_attention(
                            &sender_facts,
                            &refusal_candidates,
                            earliest_unresolved_sequence,
                        )
                    },
                    retry_at_unix_ms,
                });
                return Ok(plan);
            }
            let Some(page_highest_sequence) = page_highest_sequence else {
                plan.attention = Some(NativeReplayAttention {
                    reason: NativeReplayAttentionReason::RelayHistoryStalled,
                    retry_at_unix_ms,
                });
                return Ok(plan);
            };
            if previous_page_cursor.is_some_and(|cursor| page_highest_sequence <= cursor) {
                plan.attention = Some(NativeReplayAttention {
                    reason: NativeReplayAttentionReason::RelayHistoryStalled,
                    retry_at_unix_ms,
                });
                return Ok(plan);
            }
            request.after_relay_sequence = Some(page_highest_sequence);
        }
    }
    pub async fn establish_relay_history_generation_async<T>(
        &self,
        transport: &mut T,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        create_if_missing: bool,
        generation: Option<u64>,
        live_generation: Option<u64>,
        device_label: Option<&str>,
        relay_head: facets_sync::RelayHeadAccess,
    ) -> Result<(), ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        if !transport.supports_history_generation() {
            return Ok(());
        }
        self.host
            .diagnose_replay_store_result(
                crate::RuntimeDiagnosticStage::REPLAY_GENERATION_CHECK,
                self.ensure_sync_generations_current(generation, live_generation),
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_FETCH_RESULT_GENERATION_CHECK_1,
            )
            .map_err(|error| ReplayApplyError::Sink(error.into()))?;
        let persisted_generation =
            self.bind_relay_history_generation_header(transport, scope_id, stream_id)?;
        if create_if_missing {
            let ensure = EnsureRelayHistoryGenerationRequest::new(scope_id.clone(), stream_id);
            if let Err(error) = transport
                .ensure_history_generation_async(ensure.clone())
                .await
            {
                if persisted_generation.is_none()
                    || !self
                        .reanchor_after_announced_restore_async(
                            transport,
                            scope_id,
                            stream_id,
                            device_label,
                        )
                        .await?
                {
                    return Err(ReplayApplyError::Transport(error));
                }
                transport
                    .ensure_history_generation_async(ensure)
                    .await
                    .map_err(ReplayApplyError::Transport)?;
            }
        } else if relay_head == facets_sync::RelayHeadAccess::WithheldFromThisDevice {
            transport
                .head_async(StreamHeadRequest {
                    device_label: device_label.map(str::to_string),
                    ..StreamHeadRequest::new(scope_id.clone(), stream_id)
                })
                .await
                .map_err(ReplayApplyError::Transport)?;
        } else {
            self.verify_relay_history_token_async(transport, scope_id, stream_id, device_label)
                .await?;
        }
        self.host
            .diagnose_replay_store_result(
                crate::RuntimeDiagnosticStage::REPLAY_GENERATION_CHECK,
                self.ensure_sync_generations_current(generation, live_generation),
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_FETCH_RESULT_GENERATION_CHECK_3,
            )
            .map_err(|error| ReplayApplyError::Sink(error.into()))?;
        if create_if_missing && transport.last_history_generation().is_none() {
            return Err(ReplayApplyError::Sink(
                StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                }
                .into(),
            ));
        }
        self.accept_transport_relay_history_generation(transport, scope_id, stream_id)?;
        Ok(())
    }

    pub fn bind_persisted_relay_history_generation<T>(
        &self,
        transport: &mut T,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<String>, ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        let persisted_generation =
            self.bind_relay_history_generation_header(transport, scope_id, stream_id)?;
        self.ensure_space_relay_history_running(scope_id, stream_id)
            .map_err(ReplayApplyError::Sink)?;
        Ok(persisted_generation)
    }

    pub(super) fn bind_relay_history_generation_header<T>(
        &self,
        transport: &mut T,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<String>, ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        if !transport.supports_history_generation() {
            return Ok(None);
        }
        let persisted_generation = run_blocking_sync_phase(
            || -> Result<Option<String>, ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>> {
                let mut store = self
                    .store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics).map_err(|error| ReplayApplyError::Sink(facets_runtime_foundation::RuntimeStoreAccessError::Store(error)))?;
                let persisted_generation = store
                    .load_sync_relay_history_generation(scope_id, stream_id)
                    .map_err(|error| ReplayApplyError::Sink(error.into()))?;
                let accepted_cursor = store
                    .load_sync_accepted_cursor_sequence(scope_id, stream_id)
                    .map_err(|error| ReplayApplyError::Sink(error.into()))?;
                if persisted_generation.is_none() && accepted_cursor.is_some() {
                    return Err(ReplayApplyError::Sink(StoreError::RelayHistoryReplaced.into()));
                }
                Ok(persisted_generation)
            },
        )?;
        transport.set_history_generation(persisted_generation.as_deref());
        Ok(persisted_generation)
    }

    pub fn accept_transport_relay_history_generation<T>(
        &self,
        transport: &T,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<String>, ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        if !transport.supports_history_generation() {
            return Ok(None);
        }
        let accepted_history_generation = transport.last_history_generation().map(str::to_owned);
        let history_result = run_blocking_sync_phase(|| {
            self.accept_relay_history_generation(
                scope_id,
                stream_id,
                accepted_history_generation.as_deref(),
            )
        });
        self.host
            .diagnose_replay_store_result(
                crate::RuntimeDiagnosticStage::REPLAY_HISTORY_GENERATION,
                history_result,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_FETCH_RESULT_HISTORY_GENERATION_2,
            )
            .map_err(|error| ReplayApplyError::Sink(error.into()))?;
        Ok(accepted_history_generation)
    }

    pub(crate) fn accept_relay_history_generation(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        remote_generation: Option<&str>,
    ) -> Result<(), StoreError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let persisted_generation = store.load_sync_relay_history_generation(scope_id, stream_id)?;
        let accepted_cursor = store.load_sync_accepted_cursor_sequence(scope_id, stream_id)?;
        let Some(remote_generation) = remote_generation else {
            return if persisted_generation.is_some() || accepted_cursor.is_some() {
                Err(StoreError::RelayHistoryReplaced)
            } else {
                Ok(())
            };
        };
        match persisted_generation {
            Some(persisted_generation) if persisted_generation != remote_generation => {
                Err(StoreError::RelayHistoryReplaced)
            }
            Some(_) => Ok(()),
            None if accepted_cursor.is_some() => Err(StoreError::RelayHistoryReplaced),
            None => {
                store.save_sync_relay_history_generation(scope_id, stream_id, remote_generation)
            }
        }
    }

    pub async fn replay_remote_updates_after_mls_keying_catchup_async<T>(
        &self,
        transport: &mut T,
        config: ReplayApplyConfig,
        authority: SyncAuthorityState,
        live_generation: Option<u64>,
        document_removal_cutoff: Option<u64>,
    ) -> Result<ReplayApplicationReport, ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        let document_lane = config.stream_id == super::space_document_lane_id(&authority.space_id);
        if document_removal_cutoff.is_some() && !document_lane {
            return Err(ReplayApplyError::Sink(
                StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                }
                .into(),
            ));
        }
        let grant_source = if document_removal_cutoff.is_some() {
            RuntimeSyncAuthorityGrantSource::RemovalCutoffReplay
        } else {
            RuntimeSyncAuthorityGrantSource::MembershipLifecycle
        };
        self.host
            .diagnose_replay_store_result(
                crate::RuntimeDiagnosticStage::REPLAY_GENERATION_CHECK,
                self.ensure_sync_generations_current(None, live_generation),
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_FETCH_RESULT_GENERATION_CHECK_4,
            )
            .map_err(|error| ReplayApplyError::Sink(error.into()))?;
        self.host
            .ensure_local_store_open()
            .map_err(ReplayApplyError::Sink)?;
        let account_authority = self
            .host
            .ensure_verified_account_for_remote_authority()
            .map_err(|error| crate::RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: error.into(),
            });
        self.host
            .diagnose_replay_store_result(
                crate::RuntimeDiagnosticStage::REPLAY_ACCOUNT_AUTHORITY,
                account_authority,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_FETCH_RESULT_ACCOUNT_AUTHORITY_1,
            )
            .map_err(ReplayApplyError::Sink)?;
        if authority.scope_id != config.scope_id
            || authority.stream_id != config.stream_id
            || authority.accepted_epoch != config.accepted_epoch
        {
            return self
                .host
                .diagnose_replay_store_result::<ReplayApplicationReport, StoreError>(
                    crate::RuntimeDiagnosticStage::REPLAY_AUTHORITY_COORDINATE,
                    Err(StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct }),
crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_FETCH_RESULT_AUTHORITY_COORDINATE_1,
)
                .map_err(|error| ReplayApplyError::Sink(error.into()));
        }
        run_blocking_sync_phase(|| {
            self.host
            .ensure_stream_authority_by_authority(
                &authority,
                facets_runtime_foundation::StreamAuthorityCheck::Replay(grant_source),
            )
            .map_err(facets_runtime_foundation::StreamAuthorityRefusal::into_start_error)
        })
        .map_err(|error| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_REPLAY_AFTER_KEYING_CATCHUP_CAPABILITY_AUTHORIZATION_1, crate::RuntimeDiagnosticErrorClass::sync_start_source_cause_diagnostic_class(&error), false);
crate::RuntimeStoreAccessError::SyncGateFailed {
            state: self.authority.state(),
            reason: crate::SyncGateRefusal::ReplaySpaceCapabilityAuthorizationFailed,
        }
})
        .map_err(ReplayApplyError::Sink)?;
        if document_lane {
            if document_removal_cutoff.is_none() {
                self.establish_relay_history_generation_async(
                    transport,
                    &config.scope_id,
                    &config.stream_id,
                    true,
                    None,
                    live_generation,
                    None,
                    config.relay_head,
                )
                .await?;
            }
            return self
                .host
                .replay_document_lane_for_generation_async(
                    transport,
                    config,
                    &authority,
                    None,
                    live_generation,
                    grant_source,
                    document_removal_cutoff,
                )
                .await;
        }

        self.bind_persisted_relay_history_generation(
            transport,
            &config.scope_id,
            &config.stream_id,
        )?;

        if let Some(proof) =
            self.host
                .load_deferred_space_closure(&config.scope_id, &config.stream_id)
                .map_err(|error| {
                    ReplayApplyError::Sink(match error {
                        crate::MlsArtifactReceiveError::Store(error) => error,
                        crate::MlsArtifactReceiveError::ClosureGate(
                            crate::SyncGateRefusal::Store(reason, cause),
                        ) => StoreError::SyncGateFailed { reason, cause }.into(),
                        crate::MlsArtifactReceiveError::ClosureGate(reason) => {
                            crate::RuntimeStoreAccessError::SyncGateFailed {
                                state: self.authority.state(),
                                reason,
                            }
                        }
                        _ => StoreError::InvalidKeyingState.into(),
                    })
                })?
        {
            if proof.removed_at_epoch() > config.accepted_epoch.saturating_add(1) {
                return Err(ReplayApplyError::Sink(
                    crate::RuntimeStoreAccessError::SyncGateFailed {
                        state: self.authority.state(),
                        reason: crate::SyncGateRefusal::SpaceClosureAuthorityCatchupPending,
                    },
                ));
            }
            let now_unix_ms = facets_clock_entropy::positive_unix_time_ms()
                .ok_or(ReplayApplyError::Sink(StoreError::NumericRange { field: facets_store::StoreNumericField::SyncProtocolCycleApplyRelayReplayRuntimeOrderedLaneEngineReplayRemoteUpdatesAfterMlsKeyingCatchupAsyncCheckClock, prior_cause: None }.into()))?;
            return self
                .replay_native_lane_for_terminal_removal_boundary_async(
                    transport,
                    config,
                    &authority,
                    proof.removed_at_epoch(),
                    None,
                    true,
                    live_generation,
                    now_unix_ms,
                    RuntimeSyncAuthorityGrantSource::MembershipLifecycle,
                )
                .await;
        }

        let native_receive_lane = self
            .host
            .native_outer_stream_id_for_space(&authority.space_id)
            .map_err(|error| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_REPLAY_AFTER_KEYING_CATCHUP_OUTER_STREAM_LOOKUP_1, { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, &error); crate::RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(&error) }, false);
crate::RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            }
})
            .map_err(ReplayApplyError::Sink)?
            == config.stream_id;
        if !native_receive_lane {
            return Err(ReplayApplyError::Sink(
                StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                }
                .into(),
            ));
        }
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms()
            .ok_or(ReplayApplyError::Sink(StoreError::NumericRange { field: facets_store::StoreNumericField::SyncProtocolCycleApplyRelayReplayRuntimeOrderedLaneEngineReplayRemoteUpdatesAfterMlsKeyingCatchupAsyncCheckClockStep2, prior_cause: None }.into()))?;
        self.replay_native_lane_for_generation_async(
            transport,
            config,
            &authority,
            None,
            live_generation,
            now_unix_ms,
            RuntimeSyncAuthorityGrantSource::MembershipLifecycle,
        )
        .await
    }

    pub async fn replay_joiner_authority_bootstrap_control_async<T, D>(
        &self,
        transport: &mut T,
        _decryptor: &D,
        config: ReplayApplyConfig,
    ) -> Result<
        JoinerBootstrapControlOutcome,
        ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>,
    >
    where
        T: AsyncRelayTransport + ?Sized,
        D: EnvelopeDecryptor,
    {
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(|error| crate::RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: error.into(),
            })
            .map_err(ReplayApplyError::Sink)?;
        run_blocking_sync_phase(|| {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(|error| {
                    ReplayApplyError::Sink(
                        facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                    )
                })?;
            if store
                .load_sync_authority_state(&config.scope_id, &config.stream_id).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                .map_err(|error| ReplayApplyError::Sink(error.into()))?
                .is_some()
            {
                return Err(ReplayApplyError::Sink(
                    StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct }.into(),
                ));
            }
            let keying_epoch = store
                .load_latest_sync_keying_epoch(&config.scope_id, &config.stream_id)
                .map_err(|error| ReplayApplyError::Sink(error.into()))?
                .ok_or(ReplayApplyError::Sink(
                    StoreError::InvalidKeyingState.into(),
                ))?;
            if keying_epoch.epoch.epoch != config.accepted_epoch {
                return Err(ReplayApplyError::Sink(
                    StoreError::InvalidKeyingState.into(),
                ));
            }
            Ok(())
        })?;

        self.establish_relay_history_generation_async(
            transport,
            &config.scope_id,
            &config.stream_id,
            false,
            None,
            None,
            config.device_label.as_deref(),
            config.relay_head,
        )
        .await?;
        let expected_generation = transport
            .supports_history_generation()
            .then(|| transport.last_history_generation().map(str::to_string))
            .flatten();
        let head = transport
            .head_async(StreamHeadRequest {
                device_label: config.device_label.clone(),
                ..StreamHeadRequest::new(config.scope_id.clone(), &config.stream_id)
            })
            .await
            .map_err(ReplayApplyError::Transport)?;
        self.accept_transport_relay_history_generation(
            transport,
            &config.scope_id,
            &config.stream_id,
        )?;
        let after_sequence = config.after_sequence.unwrap_or(0);
        if head.scope_id != config.scope_id
            || head.stream_id != config.stream_id
            || head.relay_sequence == Some(0)
            || head.relay_sequence.unwrap_or(0) < after_sequence
        {
            record_joiner_replay_rejection(self, crate::RuntimeDiagnosticStage::REPLAY_HEAD_BOUND);
            return Err(ReplayApplyError::Sink(
                StoreError::RelayHistoryReplaced.into(),
            ));
        }
        let scan = crate::sync::admission_control_history_scan::scan_history_for_unique_admission_control(
            transport,
            &config.scope_id,
            &config.stream_id,
            config.accepted_epoch,
            after_sequence,
            head.relay_sequence.unwrap_or(0),
            head.epoch,
            expected_generation.as_deref(),
            config.device_label.as_deref(),
        )
        .await
        .map_err(|error| match error {
            crate::sync::admission_control_history_scan::AdmissionHistoryScanError::Transport(error) => {
                ReplayApplyError::Transport(error)
            }
            crate::sync::admission_control_history_scan::AdmissionHistoryScanError::HistoryUnavailable => {
                record_joiner_replay_rejection(self, crate::RuntimeDiagnosticStage::REPLAY_HISTORY_CONTIGUITY);
                ReplayApplyError::Sink(StoreError::RelayHistoryReplaced.into())
            }
            crate::sync::admission_control_history_scan::AdmissionHistoryScanError::HistoryWithheldPosition => {
                record_joiner_replay_rejection(self, crate::RuntimeDiagnosticStage::REPLAY_HISTORY_WITHHELD_POSITION);
                ReplayApplyError::Sink(StoreError::RelayHistoryReplaced.into())
            }
        })?;
        let Some((envelope, relay_sequence)) = scan.admission else {
            return Ok(JoinerBootstrapControlOutcome::AdmissionControlPending {
                scanned: scan.scanned,
            });
        };

        let Ok(authority) = parse_relay_signed_header(&envelope) else {
            record_joiner_replay_rejection(
                self,
                crate::RuntimeDiagnosticStage::REPLAY_AUTHORITY_PUBLIC_DATA,
            );
            return Ok(JoinerBootstrapControlOutcome::Refused);
        };
        if envelope.epoch > 1 && authority.commit_sha256.is_none() {
            record_joiner_replay_rejection(
                self,
                crate::RuntimeDiagnosticStage::REPLAY_AUTHORITY_CONTROL_COMMIT_HASH,
            );
            return Ok(JoinerBootstrapControlOutcome::Refused);
        }
        let outcome = run_blocking_sync_phase(|| -> Result<_, crate::RuntimeStoreAccessError> {
            let state = self.authority.state();
            if matches!(
                state,
                crate::runtime_foundation::command_status::LocalRuntimeState::Locked
                    | crate::runtime_foundation::command_status::LocalRuntimeState::Error
            ) {
                return Err(crate::RuntimeStoreAccessError::LocalStoreNotOpen { state });
            }
            let mut processed = self
                .host
                .process_joiner_openmls_control_message(&envelope, &authority)?;
            processed.set_native_receive(Some(facets_store::NativeReceiveCoordinates {
                epoch: envelope.epoch,
                author_device_id: authority.author_device_id.clone(),
                lane_sequence: envelope.lane_sequence,
                body_identity: envelope.content_identity().map_err(|error| {
                    self.diagnostics.record_runtime_local_failure(
                        "product-sync",
                        crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY,
                        facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                            &error,
                        ),
                        false,
                    );
                    crate::RuntimeStoreAccessError::SyncGateFailed {
                        state: self.authority.state(),
                        reason: crate::SyncGateRefusal::NativeReplayContentIdentityInvalid,
                    }
                })?,
                safe_cursor_sequence: Some(relay_sequence),
            }));
            let payload = processed.payload().clone();
            let entry = self
                .courier_dispatch
                .entry(super::super::courier_startup_registry::CourierLogicalSelector::Control);
            let super::super::courier_startup_registry::CourierReceiverEntry::GuardTakingControl {
                received,
                ..
            } = &entry.receiver
            else {
                unreachable!()
            };
            received(
                self.host,
                facets_sync::ReplayControlEnvelope {
                    scope_id: payload.scope_id,
                    stream_id: payload.stream_id,
                    epoch: payload.epoch,
                    sequence: envelope.lane_sequence,
                    remote_sequence: relay_sequence,
                    authority,
                    protected_body: envelope.protected_body.clone(),
                    payload_bytes: payload.payload_bytes,
                },
                processed,
            )
            .map_err(Into::into)
        })
        .map_err(ReplayApplyError::Sink)?;
        let outcome = match outcome {
            ReceivedControlEnvelopeStep::Settled(outcome) => outcome,
            ReceivedControlEnvelopeStep::HeldForInheritedParticipantAssertion => {
                return Ok(JoinerBootstrapControlOutcome::InheritedParticipantAssertionPending)
            }
        };
        match outcome {
            facets_sync::ReplayAppendOutcome::Appended
            | facets_sync::ReplayAppendOutcome::CursorAdvanced => {
                if let Err(error) = self.host.ensure_canonical_derived_space_sync_streams(
                    &facets_sync::SpaceId::from(config.scope_id.as_str()),
                ) {
                    return Ok(JoinerBootstrapControlOutcome::DerivedStreamEnrollmentFailed(error));
                }
                record_sync_replay_transition(
                    self,
                    "recipient-invite-join",
                    crate::RuntimeDiagnosticStage::REPLAY_UPDATE_COMMIT,
                    "applied",
                );
                record_sync_replay_transition(
                    self,
                    "recipient-invite-join",
                    crate::RuntimeDiagnosticStage::REPLAY_CURSOR_COMMIT,
                    "completed",
                );
                record_sync_replay_transition(
                    self,
                    "recipient-invite-join",
                    crate::RuntimeDiagnosticStage::REMOTE_UPDATES_APPLIED,
                    "applied",
                );
                Ok(JoinerBootstrapControlOutcome::Applied { relay_sequence })
            }
            facets_sync::ReplayAppendOutcome::Held => {
                record_joiner_replay_rejection(
                    self,
                    crate::RuntimeDiagnosticStage::REPLAY_SINK_HELD,
                );
                Ok(JoinerBootstrapControlOutcome::Refused)
            }
            facets_sync::ReplayAppendOutcome::Rejected => {
                record_joiner_replay_rejection(
                    self,
                    crate::RuntimeDiagnosticStage::REPLAY_SINK_REJECTED,
                );
                Ok(JoinerBootstrapControlOutcome::Refused)
            }
        }
    }

    pub(super) fn prepare_replay_request(
        &self,
        config: &ReplayApplyConfig,
        _authority: &SyncAuthorityState,
    ) -> Result<ReplayRequest, StoreError> {
        let accepted_relay_sequence = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_sync_accepted_cursor_sequence(&config.scope_id, &config.stream_id)?;
        let after_sequence = config.after_sequence.or(accepted_relay_sequence);

        Ok(ReplayRequest {
            scope_id: config.scope_id.clone(),
            stream_id: config.stream_id.clone(),
            epoch: None,
            after_relay_sequence: after_sequence,
            accepted_relay_sequence,
            accepted_epoch: Some(config.accepted_epoch),
            limit: config.limit,
            device_label: config.device_label.clone(),
        })
    }
}

impl<H: crate::sync::OrderedLaneRuntimeHost> crate::sync::RuntimeOrderedLaneEngine<'_, H> {
    fn own_native_publication_confirmed(
        &self,
        envelope: &SyncEnvelope,
        author_device_id: &str,
        relay_sequence: u64,
    ) -> Result<bool, crate::RuntimeStoreAccessError> {
        let body_identity = match envelope.content_identity() {
            Ok(body_identity) => body_identity,
            Err(error) => {
                self.diagnostics.record_runtime_local_failure(
                    "product-sync",
                    crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY,
                    facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                        &error,
                    ),
                    false,
                );
                return Ok(false);
            }
        };
        self.store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?
            .own_native_publication_confirmed(&facets_store::OwnNativePublication {
                scope_id: &envelope.scope_id,
                lane_id: &envelope.stream_id,
                generation_epoch: envelope.epoch,
                author_device_id,
                lane_sequence: envelope.lane_sequence,
                relay_sequence,
                body_identity: &body_identity,
            })
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })
            .map_err(Into::into)
    }

    fn consume_into_replay_skip_frontier(
        &self,
        skipped_low: &mut Option<u64>,
        skipped_high: &mut Option<u64>,
        relay_sequence: u64,
        error_class: crate::RuntimeDiagnosticErrorClass,
    ) {
        *skipped_low =
            Some(skipped_low.map_or(relay_sequence, |current: u64| current.min(relay_sequence)));
        *skipped_high =
            Some(skipped_high.map_or(relay_sequence, |current: u64| current.max(relay_sequence)));
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                crate::RuntimeDiagnosticStage::REPLAY_SKIP_FRONTIER,
                error_class,
                false,
            ),
        );
    }

    fn dispose_unauthorized_replay(
        &self,
        permanently_refused_skips: &mut Vec<SkippableNativeStraggler>,
        error: facets_sync::SyncAuthorityError,
        envelope: &SyncEnvelope,
        relay_sequence: u64,
        authority: &SyncAuthorityState,
    ) -> bool {
        match facets_authority_judge::classify_row(facets_authority_judge::RowOutcome::Authority(
            facets_authority_judge::AuthorityVerdict::from_replay_error(error, authority, envelope),
        )) {
            Some(facets_sync::RowVerdict::Refuse(_)) => {
                let Some(skip) = refused_native_row(self.diagnostics, envelope, relay_sequence)
                else {
                    return false;
                };
                permanently_refused_skips.push(skip);
                true
            }
            None
            | Some(facets_sync::RowVerdict::Wait(_))
            | Some(facets_sync::RowVerdict::ReasonGone(_))
            | Some(facets_sync::RowVerdict::Retry(_)) => false,
        }
    }

    pub(crate) fn settle_unapplied_native_row(
        &self,
        authority: &SyncAuthorityState,
        envelope: &SyncEnvelope,
        relay_sequence: u64,
        outcome: facets_authority_judge::RowOutcome,
        safe_cursor_sequence: Option<u64>,
    ) -> Result<
        (
            facets_sync::RowVerdict,
            facets_store::NativeSettlementProgress,
        ),
        crate::RuntimeStoreAccessError,
    > {
        let verdict = facets_authority_judge::classify_row(outcome).ok_or(
            StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            },
        )?;
        let facets_sync::RowVerdict::Refuse(_) = verdict else {
            return Ok((verdict, facets_store::NativeSettlementProgress::Unchanged));
        };
        let refusal = refused_native_row(self.diagnostics, envelope, relay_sequence).ok_or(
            StoreError::InvalidEnvelope {
                cause: facets_store::StoreEnvelopeCause::Direct,
            },
        )?;
        let progress = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(facets_runtime_foundation::RuntimeStoreAccessError::Store)?
            .commit_refused_native_receive_receipt(
                &authority.scope_id,
                &authority.stream_id,
                authority.accepted_epoch,
                refusal.epoch,
                &refusal.author_device_id,
                refusal.lane_sequence,
                refusal.relay_sequence,
                &refusal.body_identity,
                safe_cursor_sequence,
            )?;
        Ok((verdict, progress))
    }

    fn settle_exhausted_native_search<E>(
        &self,
        context: &NativeLaneContext,
        plan: &mut NativeLaneReplayPlan,
        exhausted_reason: NativeReplayAttentionReason,
        retry_at_unix_ms: u64,
    ) -> Result<(), ReplayApplyError<E, crate::RuntimeStoreAccessError>> {
        let unchanged_hold = run_blocking_sync_phase(|| self.unchanged_native_hold(context, plan))
            .map_err(ReplayApplyError::Sink)?;
        plan.attention = Some(NativeReplayAttention {
            reason: match unchanged_hold {
                Some(reason) => {
                    plan.reached_relay_head = true;
                    reason
                }
                None => exhausted_reason,
            },
            retry_at_unix_ms,
        });
        Ok(())
    }

    fn unchanged_native_hold(
        &self,
        context: &NativeLaneContext,
        plan: &NativeLaneReplayPlan,
    ) -> Result<Option<NativeReplayAttentionReason>, crate::RuntimeStoreAccessError> {
        if plan
            .executable
            .iter()
            .any(|row| row.disposition.slot_settlement() == NativeSlotSettlement::Apply)
        {
            return Ok(None);
        }
        let Some(earliest_held) = plan
            .held_in_memory
            .iter()
            .min_by_key(|row| row.relay_sequence)
            .filter(|row| {
                matches!(
                    row.disposition.slot_settlement(),
                    NativeSlotSettlement::Unsettled(facets_sync::RowVerdict::Wait(_))
                ) && plan.safe_cursor_sequence.unwrap_or(0).checked_add(1)
                    == Some(row.relay_sequence)
            })
        else {
            return Ok(plan.withheld_relay_sequence.map(|missing_sequence| {
                NativeReplayAttentionReason::WithheldRelayPosition { missing_sequence }
            }));
        };
        let Ok(header) = parse_relay_signed_header(&earliest_held.envelope) else {
            return Ok(None);
        };
        let observed_before_this_pass = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(facets_runtime_foundation::RuntimeStoreAccessError::Store)?
            .load_native_receive_frontier(
                &context.scope_id,
                &context.lane_id,
                earliest_held.envelope.epoch,
                &header.author_device_id,
            )?
            .is_some_and(|frontier| {
                frontier.highest_observed_sequence >= earliest_held.envelope.lane_sequence
            });
        Ok(observed_before_this_pass.then(|| exhausted_history_attention(earliest_held)))
    }

    fn warn_product_of_conflicting_carrier(
        &self,
        authority: &SyncAuthorityState,
        scheduled: &ScheduledNativeReplayEnvelope,
    ) -> Result<(), crate::RuntimeStoreAccessError> {
        let Ok(header) = parse_relay_signed_header(&scheduled.envelope) else {
            return Err(StoreError::InvalidEnvelope {
                cause: facets_store::StoreEnvelopeCause::Direct,
            }
            .into());
        };
        match self
            .host
            .background_enqueue_conflicting_carrier_notification(
                authority.space_id.clone(),
                facets_runtime_foundation::ConflictingCarrierNotificationDetails {
                    author_device_id: header.author_device_id,
                    epoch: scheduled.envelope.epoch,
                    lane_sequence: scheduled.envelope.lane_sequence,
                },
            ) {
            Ok(()) => Ok(()),
            Err(denial) => {
                let refusal: crate::SyncGateRefusal = denial.into();
                self.diagnostics.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                        crate::RuntimeDiagnosticStage::REPLAY_LANE_CARRIER_REFUSED,
                        refusal.diagnostic_class(),
                        true,
                    ),
                );
                Ok(())
            }
        }
    }

    fn record_native_lane_refused_carrier(
        &self,
        authority: &SyncAuthorityState,
        detail: &'static str,
    ) {
        debug_assert!(crate::diagnostics::RUNTIME_REPLAY_LANE_CARRIER_DETAILS.contains(&detail));
        self.diagnostics.record_runtime_operation_transition(
            crate::diagnostics::RuntimeOperationTransitionDiagnostic {
                operation: "sync-cycle",
                stage: crate::RuntimeDiagnosticStage::REPLAY_LANE_CARRIER_REFUSED,
                status: "refused",
                scope_kind: "sync-scope",
                grant_epoch: None,
                accepted_epoch: Some(authority.accepted_epoch),
                base_epoch: None,
                target_epoch: None,
                relay_head_sequence: None,
                accepted_cursor_sequence: None,
                detail: Some(detail),
            },
        );
    }

    fn record_native_lane_withheld_relay_position(&self, authority: &SyncAuthorityState) {
        self.diagnostics.record_runtime_operation_transition(
            crate::diagnostics::RuntimeOperationTransitionDiagnostic {
                operation: "sync-cycle",
                stage: crate::RuntimeDiagnosticStage::REPLAY_LANE_WITHHELD_POSITION,
                status: "withheld",
                scope_kind: "sync-scope",
                grant_epoch: None,
                accepted_epoch: Some(authority.accepted_epoch),
                base_epoch: None,
                target_epoch: None,
                relay_head_sequence: None,
                accepted_cursor_sequence: None,
                detail: None,
            },
        );
    }

    fn record_native_lane_held_disposition(
        &self,
        authority: &SyncAuthorityState,
        plan: &NativeLaneReplayPlan,
    ) {
        let Some(held) = plan
            .held_in_memory
            .iter()
            .min_by_key(|row| row.relay_sequence)
        else {
            return;
        };
        let kind = held.disposition.held_diagnostic_kind();
        let detail = held.disposition.carrier_diagnostic_detail();
        debug_assert!(detail.is_none_or(|detail| {
            crate::diagnostics::RUNTIME_REPLAY_LANE_CARRIER_DETAILS.contains(&detail)
        }));
        self.diagnostics.record_runtime_operation_transition(
            crate::diagnostics::RuntimeOperationTransitionDiagnostic {
                operation: "sync-cycle",
                stage: crate::RuntimeDiagnosticStage::REPLAY_LANE_HELD,
                status: kind,
                scope_kind: "sync-scope",
                grant_epoch: None,
                accepted_epoch: Some(authority.accepted_epoch),
                base_epoch: None,
                target_epoch: None,
                relay_head_sequence: None,
                accepted_cursor_sequence: None,
                detail,
            },
        );
    }
}

fn record_joiner_replay_rejection(
    runtime: &crate::sync::RuntimeOrderedLaneEngine<'_, impl crate::sync::OrderedLaneRuntimeHost>,
    stage: crate::RuntimeDiagnosticStage,
) {
    runtime.diagnostics.record_runtime_operation_error(
        crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
            "recipient-invite-join",
            stage,
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_INVALID_ENVELOPE,
            false,
        ),
    );
}

impl<H: crate::sync::OrderedLaneRuntimeHost> crate::sync::RuntimeOrderedLaneEngine<'_, H> {
    fn local_admission_epoch_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<u64>, StoreError> {
        let binding = match self.authority.required_account_binding() {
            Ok(binding) => binding,
            Err(crate::RuntimeSyncStartError::AccountBindingRequired) => return Ok(None),
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_REPLAY_LOCAL_ADMISSION_BINDING,
                    crate::RuntimeDiagnosticErrorClass::sync_start_source_cause_diagnostic_class(
                        &error,
                    ),
                    false,
                );
                return Err(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                });
            }
        };
        let records = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_authority_grant_provenance_records(space_id)?;
        Ok(records
            .into_iter()
            .filter(|record| {
                record.minted_account_subject == binding.account_id
                    && record.minted_device_id.as_deref() == Some(binding.device_id.as_str())
            })
            .map(|record| record.accepted_epoch)
            .max())
    }
}

pub(crate) fn pre_admission_straggler(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    admission_epoch: Option<u64>,
    envelope: &SyncEnvelope,
    relay_sequence: u64,
) -> Option<SkippableNativeStraggler> {
    let admission_epoch = admission_epoch?;
    if envelope.epoch >= admission_epoch
        || envelope.protection_profile() != SyncProtectionProfile::OpenMlsPrivateMessage
    {
        return None;
    }
    let public_data = match parse_relay_signed_header(envelope) {
        Ok(public_data) => public_data,
        Err(error) => return unreadable_header_straggler(error),
    };
    let body_identity = match envelope.content_identity() {
        Ok(body_identity) => body_identity,
        Err(error) => return unidentified_body_straggler(diagnostics, error),
    };
    Some(SkippableNativeStraggler {
        epoch: envelope.epoch,
        author_device_id: public_data.author_device_id,
        lane_sequence: envelope.lane_sequence,
        relay_sequence,
        body_identity,
    })
}

fn unreadable_header_straggler(
    _: facets_sync::SyncAuthorityError,
) -> Option<SkippableNativeStraggler> {
    None
}

fn unidentified_body_straggler(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    error: facets_crypto::EnvelopeCryptoError,
) -> Option<SkippableNativeStraggler> {
    diagnostics.record_runtime_local_failure(
        "product-sync",
        crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY,
        facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
        false,
    );
    None
}

fn refused_native_row(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    envelope: &SyncEnvelope,
    relay_sequence: u64,
) -> Option<SkippableNativeStraggler> {
    let public_data = match parse_relay_signed_header(envelope) {
        Ok(public_data) => public_data,
        Err(error) => {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_REPLAY_REFUSED_ROW_HEADER,
                facets_runtime_foundation::SyncAuthorityFailureSite::SyncCauseAuthority
                    .class(error),
                false,
            );
            return None;
        }
    };
    Some(SkippableNativeStraggler {
        epoch: envelope.epoch,
        author_device_id: public_data.author_device_id,
        lane_sequence: envelope.lane_sequence,
        relay_sequence,
        body_identity: match envelope.content_identity() {
            Ok(identity) => identity,
            Err(error) => {
                diagnostics.record_runtime_local_failure(
                    "product-sync",
                    crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY,
                    facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                        &error,
                    ),
                    false,
                );
                return None;
            }
        },
    })
}

fn remaining_native_replay_time(
    started_at: std::time::Instant,
    budget: SyncProgressBudget,
) -> Option<std::time::Duration> {
    let remaining = budget.max_elapsed.saturating_sub(started_at.elapsed());
    (!remaining.is_zero()).then_some(remaining)
}

fn native_replay_attention_plan(
    safe_cursor_sequence: Option<u64>,
    reason: NativeReplayAttentionReason,
    retry_at_unix_ms: u64,
) -> NativeLaneReplayPlan {
    NativeLaneReplayPlan {
        safe_cursor_sequence,
        attention: Some(NativeReplayAttention {
            reason,
            retry_at_unix_ms,
        }),
        ..NativeLaneReplayPlan::default()
    }
}

fn load_native_sender_receive_facts<'a>(
    runtime: &crate::sync::RuntimeOrderedLaneEngine<'_, impl crate::sync::OrderedLaneRuntimeHost>,
    context: &NativeLaneContext,
    rows: &'a [AuthenticatedNativeReplayEnvelope],
    additional_author_epochs: impl IntoIterator<Item = (u64, &'a str)>,
) -> Result<Vec<NativeSenderReceiveFacts>, StoreError> {
    let mut author_epochs = rows
        .iter()
        .map(|row| (row.fact.epoch, row.fact.author_device_id.as_str()))
        .collect::<std::collections::BTreeSet<_>>();
    author_epochs.extend(additional_author_epochs);
    let mut store = runtime
        .store
        .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)?;
    let mut sender_facts = Vec::with_capacity(author_epochs.len());
    for (epoch, author_device_id) in author_epochs {
        let contiguous_sequence = store
            .load_native_receive_frontier(
                &context.scope_id,
                &context.lane_id,
                epoch,
                author_device_id,
            )?
            .map(|frontier| frontier.contiguous_sequence)
            .unwrap_or(0);
        let diagnostic_receipt_sequences = rows
            .iter()
            .filter(|row| row.fact.epoch == epoch && row.fact.author_device_id == author_device_id)
            .map(|row| row.fact.lane_sequence)
            .flat_map(|lane_sequence| {
                [
                    Some(lane_sequence),
                    lane_sequence
                        .checked_add(1)
                        .filter(|successor| *successor <= contiguous_sequence),
                ]
                .into_iter()
                .flatten()
            })
            .collect::<std::collections::BTreeSet<_>>();
        let mut receipts = Vec::with_capacity(diagnostic_receipt_sequences.len());
        for lane_sequence in diagnostic_receipt_sequences {
            if let Some(receipt) = store.load_native_receive_receipt(
                &context.scope_id,
                &context.lane_id,
                epoch,
                author_device_id,
                lane_sequence,
            )? {
                receipts.push(NativeReceiveReceiptFact {
                    lane_sequence: receipt.lane_sequence,
                    relay_sequence: receipt.relay_sequence,
                    body_identity: receipt.body_identity,
                });
            }
        }
        sender_facts.push(NativeSenderReceiveFacts {
            scope_id: context.scope_id.clone(),
            lane_id: context.lane_id.clone(),
            epoch,
            author_device_id: author_device_id.to_string(),
            contiguous_sequence,
            receipts,
        });
    }
    Ok(sender_facts)
}

fn classify_current_native_lane(
    context: &NativeLaneContext,
    sender_facts: &[NativeSenderReceiveFacts],
    carrier_facts: &[AuthenticatedNativeCarrierFact],
) -> native_sender_slot_policy::NativeLaneSchedule {
    classify_native_lane_carriers(context, sender_facts, carrier_facts)
}

fn materialize_native_replay_schedule(
    rows: &[AuthenticatedNativeReplayEnvelope],
    schedule: &native_sender_slot_policy::NativeLaneSchedule,
) -> Result<
    (
        Vec<ScheduledNativeReplayEnvelope>,
        Vec<ScheduledNativeReplayEnvelope>,
    ),
    StoreError,
> {
    let mut remaining_rows = rows.iter().cloned().map(Some).collect::<Vec<_>>();
    let mut executable = Vec::new();
    let mut held_in_memory = Vec::new();
    let classified = schedule
        .senders
        .iter()
        .flat_map(|sender| sender.carriers.iter())
        .chain(schedule.rejected.iter());
    for classified in classified {
        let Some(index) = remaining_rows.iter().position(|row| {
            row.as_ref()
                .is_some_and(|row| row.fact == classified.carrier)
        }) else {
            return Err(StoreError::InvalidEnvelope {
                cause: facets_store::StoreEnvelopeCause::Direct,
            });
        };
        let row = remaining_rows[index]
            .take()
            .expect("the matched replay row is still available");
        let scheduled = ScheduledNativeReplayEnvelope {
            envelope: row.envelope,
            relay_sequence: row.relay_sequence,
            disposition: classified.disposition.clone(),
            author: row.author,
        };
        match scheduled.disposition.slot_settlement() {
            NativeSlotSettlement::Apply
            | NativeSlotSettlement::SettleExactDuplicate
            | NativeSlotSettlement::SettleRefusal(_) => executable.push(scheduled),
            NativeSlotSettlement::Unsettled(facets_sync::RowVerdict::Wait(_)) => {
                held_in_memory.push(scheduled)
            }
            NativeSlotSettlement::Unsettled(
                facets_sync::RowVerdict::Refuse(_)
                | facets_sync::RowVerdict::Retry(_)
                | facets_sync::RowVerdict::ReasonGone(_),
            ) => {
                return Err(StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                })
            }
        }
    }
    if remaining_rows.iter().any(Option::is_some) {
        return Err(StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::Direct,
        });
    }
    Ok((executable, held_in_memory))
}

pub(crate) fn cursor_below_unapplied_rows(
    cursor: Option<u64>,
    unapplied_floor: Option<u64>,
) -> Option<u64> {
    match unapplied_floor {
        Some(floor) => cursor
            .map(|cursor| cursor.min(floor.saturating_sub(1)))
            .filter(|cursor| *cursor > 0),
        None => cursor,
    }
}

fn first_withheld_relay_sequence(
    page_base_sequence: Option<u64>,
    page_sequences: &[u64],
    pruned_history: Option<&facets_runtime_foundation::PrunedHistorySnapshot>,
) -> Option<u64> {
    let mut expected = match page_base_sequence.filter(|base| *base > 0) {
        Some(base) => base.checked_add(1)?,
        None => *page_sequences.first()?,
    };
    for sequence in page_sequences.iter().copied() {
        if sequence < expected {
            continue;
        }
        if sequence > expected
            && !pruned_history.is_some_and(|snapshot| snapshot.covers_native_position(sequence - 1))
        {
            return Some(expected);
        }
        expected = sequence.checked_add(1)?;
    }
    None
}

fn cursor_before_blocked_relay_sequence(
    starting_cursor: Option<u64>,
    blocked_relay_sequence: u64,
) -> Option<u64> {
    blocked_relay_sequence
        .checked_sub(1)
        .filter(|sequence| *sequence > 0)
        .map_or(starting_cursor, |sequence| {
            Some(starting_cursor.map_or(sequence, |cursor| cursor.max(sequence)))
        })
}

fn blocked_refusal_attention(
    sender_facts: &[NativeSenderReceiveFacts],
    refusal_candidates: &[SkippableNativeStraggler],
    blocked_relay_sequence: u64,
) -> NativeReplayAttentionReason {
    let Some(blocked) = refusal_candidates
        .iter()
        .find(|candidate| candidate.relay_sequence == blocked_relay_sequence)
    else {
        return NativeReplayAttentionReason::UntrustedCarrier;
    };
    let contiguous_sequence = sender_facts
        .iter()
        .find(|facts| {
            facts.epoch == blocked.epoch && facts.author_device_id == blocked.author_device_id
        })
        .map_or(0, |facts| facts.contiguous_sequence);
    NativeReplayAttentionReason::GenuineGap {
        author_device_id: blocked.author_device_id.clone(),
        missing_sequence: contiguous_sequence.saturating_add(1),
        gap_limit_exceeded: true,
    }
}

fn exhausted_history_attention(
    earliest_held: &ScheduledNativeReplayEnvelope,
) -> NativeReplayAttentionReason {
    let author_device_id = parse_relay_signed_header(&earliest_held.envelope)
        .map(|header| header.author_device_id)
        .unwrap_or_else(|_| "unknown".to_string());
    match earliest_held.disposition.held_slot_attention() {
        NativeHeldSlotAttention::GenuineGap {
            missing_sequence,
            gap_limit_exceeded,
        } => NativeReplayAttentionReason::GenuineGap {
            author_device_id,
            missing_sequence,
            gap_limit_exceeded,
        },
        NativeHeldSlotAttention::ConflictingCarrier => {
            NativeReplayAttentionReason::ConflictingAuthenticatedCarrier
        }
        NativeHeldSlotAttention::Contiguous => {
            NativeReplayAttentionReason::ConflictingAuthenticatedCarrier
        }
    }
}

fn record_sync_replay_transition(
    runtime: &crate::sync::RuntimeOrderedLaneEngine<'_, impl crate::sync::OrderedLaneRuntimeHost>,
    operation: &'static str,
    stage: crate::RuntimeDiagnosticStage,
    status: &'static str,
) {
    runtime.diagnostics.record_runtime_operation_transition(
        crate::diagnostics::RuntimeOperationTransitionDiagnostic {
            operation,
            stage,
            status,
            scope_kind: "sync-scope",
            grant_epoch: None,
            accepted_epoch: None,
            base_epoch: None,
            target_epoch: None,
            relay_head_sequence: None,
            accepted_cursor_sequence: None,
            detail: None,
        },
    );
}

pub(super) fn max_option_u64(left: Option<u64>, right: Option<u64>) -> Option<u64> {
    match (left, right) {
        (Some(left), Some(right)) => Some(left.max(right)),
        (Some(value), None) | (None, Some(value)) => Some(value),
        (None, None) => None,
    }
}
