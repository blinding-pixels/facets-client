use super::{ProjectDocumentsRuntimeHost, RuntimeProjectDocuments};
use facets_authority_judge::{evaluate_replay_envelope, EnvelopeAuthorSignature};
use facets_crypto::{
    space_document_epoch_key_from_canonical_state, EnvelopeKind, OpenedProjectDocumentEpochBody,
    ProjectDocumentBodyKind, ProjectDocumentEpochBody,
};
use facets_store::{
    DocumentRoutePartGroup, DocumentRoutePendingPart, DocumentRouteReceipt, ReceiptSettlement,
    ReceivedDocumentRouteBody, ReceivedDocumentRouteOutcome,
    ReplayedDocumentLanePublicationOutcome, StoreError,
};
use facets_sync::{
    run_blocking_in_place as run_blocking_sync_phase, AsyncRelayTransport, ProtectedSyncBody,
    RelaySignedHeader, ReplayApplicationReport, ReplayApplyConfig, ReplayApplyError,
    ReplayResponse, SyncAuthorityState, SyncDeviceAuthority, SyncEnvelope, SyncProtectionProfile,
};

use super::project_document_held_part_replay::DocumentLanePageParts;
use super::project_document_lane_authorship::{
    space_document_lane_id, space_document_lane_space_id,
};
use crate::RuntimeStoreAccessError;
use facets_runtime_foundation::DocumentLaneAdmissionPhase;
use facets_runtime_foundation::RuntimeSyncAuthorityGrantSource;

pub(super) use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::DocumentLaneReceiveOutcome;
pub use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::DocumentLaneReplayReceipt;

#[derive(Default)]
struct DocumentLaneEpochKeys(std::collections::BTreeMap<u64, facets_crypto::SpaceDocumentEpochKey>);

struct DocumentLanePageAuthority {
    space_authority: facets_store::StoredSpaceAuthorityRecord,
    lane_id: String,
    authority: SyncAuthorityState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DocumentLaneReplayRow {
    pub envelope: SyncEnvelope,
    pub relay_sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct DocumentLaneReplayReport {
    pub applied: usize,
    pub exact_duplicates: usize,
    pub tombstoned: usize,
    pub causal_pending: usize,
    pub self_publications: usize,
    pub pending_part_groups: usize,
    pub awaiting_dependency: bool,
    pub refused_part_groups: Vec<crate::RuntimeDiagnosticErrorClass>,
    pub unsettled_part_groups: Vec<crate::RuntimeDiagnosticErrorClass>,
    pub denied: Vec<(
        u64,
        crate::RuntimeDiagnosticErrorClass,
        facets_sync::RowVerdict,
    )>,
    pub accepted_cursor_sequence: Option<u64>,
}

impl DocumentLaneReplayReport {
    pub(crate) fn record_receive_outcome(&mut self, outcome: &DocumentLaneReceiveOutcome) {
        match outcome {
            DocumentLaneReceiveOutcome::Received(ReceivedDocumentRouteOutcome::Applied {
                ..
            }) => self.applied += 1,
            DocumentLaneReceiveOutcome::Received(
                ReceivedDocumentRouteOutcome::PendingMultipart { .. },
            ) => self.pending_part_groups += 1,
            DocumentLaneReceiveOutcome::Received(
                ReceivedDocumentRouteOutcome::AwaitingDependency { .. },
            ) => self.awaiting_dependency = true,
            DocumentLaneReceiveOutcome::Received(ReceivedDocumentRouteOutcome::Refused {
                ..
            }) => self
                .refused_part_groups
                .push(crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_UPDATE_PART_REFUSED),
            DocumentLaneReceiveOutcome::Received(
                ReceivedDocumentRouteOutcome::PartGroupRefused { reason, .. },
            ) => self
                .refused_part_groups
                .push(crate::diagnostics::runtime_document_part_group_refusal_class(*reason)),
            DocumentLaneReceiveOutcome::Received(
                ReceivedDocumentRouteOutcome::ExactDuplicate { .. }
                | ReceivedDocumentRouteOutcome::CoveredByCursor { .. },
            ) => self.exact_duplicates += 1,
            DocumentLaneReceiveOutcome::Received(ReceivedDocumentRouteOutcome::Tombstoned {
                ..
            }) => self.tombstoned += 1,
            DocumentLaneReceiveOutcome::SelfPublicationSettled => self.self_publications += 1,
        }
    }

    fn absorb_settled_part_groups(&mut self, settled: Self) {
        self.applied += settled.applied;
        self.pending_part_groups += settled.pending_part_groups;
        self.awaiting_dependency |= settled.awaiting_dependency;
        self.exact_duplicates += settled.exact_duplicates;
        self.tombstoned += settled.tombstoned;
        self.refused_part_groups.extend(settled.refused_part_groups);
        self.unsettled_part_groups
            .extend(settled.unsettled_part_groups);
    }

    pub(crate) fn settlement_progressed(&self) -> bool {
        self.applied + self.tombstoned + self.refused_part_groups.len() > 0
    }
}

pub(crate) fn document_lane_row_verdict(
    error: &RuntimeStoreAccessError,
) -> facets_sync::RowVerdict {
    facets_authority_judge::classify_unapplied_row(match error {
        RuntimeStoreAccessError::LocalStoreNotOpen { .. } => {
            facets_authority_judge::RowOutcome::LocalStoreFailure
        }
        RuntimeStoreAccessError::SyncGateFailed { reason, .. } => gate_refusal_row_outcome(reason),
        RuntimeStoreAccessError::Store(error) => store_error_row_outcome(error),
    })
}

fn gate_refusal_row_outcome(reason: &crate::SyncGateRefusal) -> facets_authority_judge::RowOutcome {
    use crate::SyncGateRefusal as Refusal;
    use facets_authority_judge::RowOutcome;
    match reason {
        Refusal::DocumentLaneEpochSuperseded | Refusal::DocumentLaneEpochMismatch => {
            RowOutcome::KeyingCatchupRequired
        }
        Refusal::SyncAuthority(error) => RowOutcome::Authority(
            facets_authority_judge::AuthorityVerdict::from_error(*error, None),
        ),
        Refusal::DocumentLaneRemovedAuthorRow => {
            RowOutcome::Authority(facets_authority_judge::AuthorityVerdict::from_error(
                facets_sync::SyncAuthorityError::ParticipantRemoved,
                None,
            ))
        }
        Refusal::StoreFailure(failure) => store_error_row_outcome(failure.error()),
        Refusal::DocumentLaneBaselinePartInvalid
        | Refusal::DocumentLaneBodyAuthenticationFailed
        | Refusal::DocumentLaneBodyCanonicalizationInvalid
        | Refusal::DocumentLaneBodyKindUnsupported
        | Refusal::DocumentLaneBodyRequiresDocumentRoute
        | Refusal::DocumentLaneContentIdentityInvalid
        | Refusal::DocumentLaneCoordinateRequired
        | Refusal::DocumentLaneEnvelopeOversized
        | Refusal::DocumentLaneEnvelopeShapeInvalid
        | Refusal::DocumentLaneIneligibleBody
        | Refusal::DocumentLaneProfileRequired
        | Refusal::DocumentLaneRelayPositionRequired
        | Refusal::DocumentLaneUpdatePartCountInvalid
        | Refusal::DocumentLaneUpdatePartInvalid
        | Refusal::NativeReplayContentIdentityInvalid
        | Refusal::SyncControlEnvelopeInvalid
        | Refusal::InvalidSyncLocator => RowOutcome::InvalidBody,
        Refusal::AccountBootstrapRequired
        | Refusal::AccountFrozen
        | Refusal::AccountLinkRequired
        | Refusal::AccountSessionExpired
        | Refusal::AccountSessionInvalid
        | Refusal::AccountVerificationRequired
        | Refusal::AccountVerificationUnavailable
        | Refusal::BindingStatementRequired
        | Refusal::CaptureDefaultSpaceUnavailable
        | Refusal::CaptureThoughtIsNotSpaceScoped
        | Refusal::CliGrantStale
        | Refusal::CloudSessionDenied
        | Refusal::CloudSessionExpired
        | Refusal::CloudSessionInvalid
        | Refusal::CloudSessionRequired
        | Refusal::CloudSessionUnavailable
        | Refusal::DeviceRevoked
        | Refusal::DeviceSigningKeyUnavailable
        | Refusal::DocumentLaneBaselineAlreadySettled
        | Refusal::DocumentLaneBaselineAuthorityChanged
        | Refusal::DocumentLaneBaselineAuthorityUnavailable
        | Refusal::DocumentLaneBodySealFailed
        | Refusal::DocumentLaneEpochKeyDerivationFailed
        | Refusal::DocumentLaneUnboundDocument
        | Refusal::FileUploadCancelled
        | Refusal::FileUploadUnfinished
        | Refusal::GrantRevoked
        | Refusal::InvalidAccountBinding
        | Refusal::InvalidRole
        | Refusal::LocalStoreNotOpen
        | Refusal::Locked
        | Refusal::MemberLimitExceeded
        | Refusal::MemberRevoked
        | Refusal::MembershipTransitionStale
        | Refusal::OnboardingSessionUnavailable
        | Refusal::OpenmlsRemoveMemberFailed
        | Refusal::OpenmlsRoleUpdateFailed
        | Refusal::OwnerTransferUnavailable
        | Refusal::RecoveryPhraseDisplaySessionUnavailable
        | Refusal::RelayConfigInvalid
        | Refusal::RelayUnavailable
        | Refusal::RemovalFreezeBoundaryInvalid
        | Refusal::RemovalManifestSigningFailed
        | Refusal::ReplaySpaceCapabilityAuthorizationFailed
        | Refusal::RestorePendingRevalidation
        | Refusal::RuntimeAccountBindingUnavailable
        | Refusal::RuntimeBusy
        | Refusal::RuntimeError
        | Refusal::RuntimeMaterialMismatch
        | Refusal::RuntimeMaterialRequired
        | Refusal::RuntimePaused
        | Refusal::RuntimeRecoveryProofUnavailable
        | Refusal::RuntimeStateUnavailable
        | Refusal::SpaceAuthorityRequired
        | Refusal::SpaceClosureAuthorityCatchupPending
        | Refusal::SpaceRelayHistoryStopped
        | Refusal::SpaceClosureEvidenceMissing
        | Refusal::SpaceMemberNotFound
        | Refusal::SpacesReadModelUnavailable
        | Refusal::StaleFileUploadJob
        | Refusal::StoreFailed(_)
        | Refusal::StructureUpdateEncodeFailed
        | Refusal::SurfaceAcceptedEpochStale
        | Refusal::SyncAcceptedEpochMismatch
        | Refusal::SyncAuthorityInvalid
        | Refusal::SyncAuthorityMismatch
        | Refusal::SyncDeviceSigningKeyMismatch
        | Refusal::SyncEnvelopeAuthoringFailed
        | Refusal::SyncEnvelopeNotAuthorized
        | Refusal::SyncKeyingStateMismatch
        | Refusal::SyncOpenmlsOwnLeafSigningKeyMismatch
        | Refusal::SyncOutboxReservedAuthorMismatch
        | Refusal::SyncOutboxSpaceGrantAuthorizationFailed
        | Refusal::SyncScopeBusy
        | Refusal::SyncServiceUnavailable
        | Refusal::Unavailable
        | Refusal::UnknownSyncGate
        | Refusal::SpaceGrantMismatch
        | Refusal::SpaceGrantRequired
        | Refusal::SpaceGrantUnavailable
        | Refusal::Security(_)
        | Refusal::Store(..)
        | Refusal::Files(_) => RowOutcome::LocalStoreFailure,
    }
}

fn store_error_row_outcome(error: &StoreError) -> facets_authority_judge::RowOutcome {
    use facets_authority_judge::RowOutcome;
    match error {
        StoreError::EmptyUpdate
        | StoreError::SyncPayloadTooLarge
        | StoreError::InvalidEnvelope { .. }
        | StoreError::InvalidEnvelopeScopeClosedNotice(..)
        | StoreError::HeadAttestationCoverageExceeded
        | StoreError::JoinerBaselineCoverageInvalid
        | StoreError::EmptySpaceId
        | StoreError::EmptyScopeId
        | StoreError::EmptyStreamId
        | StoreError::ScopeIdTooLong
        | StoreError::StreamIdTooLong
        | StoreError::EmptyParticipantId
        | StoreError::EmptyDeviceId => RowOutcome::InvalidBody,
        StoreError::EmptyFileId
        | StoreError::EmptyRevisionId
        | StoreError::EmptyVaultId
        | StoreError::EmptyAccountSubject
        | StoreError::InvalidAccountSubject
        | StoreError::EmptyDeviceBindingId
        | StoreError::EmptyWrapId
        | StoreError::EmptyWrappedRoot
        | StoreError::EmptyClientMutationId
        | StoreError::ClientMutationConflict
        | StoreError::EmptyEncryptionKey
        | StoreError::EncryptionUnavailable { .. }
        | StoreError::InvalidEncryptionKey
        | StoreError::RetainedPublicationMismatch
        | StoreError::SyncGateFailed { .. }
        | StoreError::DeletedSurfaceStream
        | StoreError::SyncLaneWindowExhausted
        | StoreError::SyncSparseReceiptLimitExceeded
        | StoreError::InvalidKeyingState
        | StoreError::InvalidKeyingStateCrypto(..)
        | StoreError::InvalidAuthorityState { .. }
        | StoreError::DocumentLaneAuthorityGap(..)
        | StoreError::RelayHistoryReplaced
        | StoreError::InvalidFileMaterializationState { .. }
        | StoreError::InvalidFileMaterializationStateB2CleanupEnvelope(..)
        | StoreError::InvalidFileMaterializationStateB2SpaceNamespace(..)
        | StoreError::InvalidFileAuthorityState
        | StoreError::InvalidSpaceAuthorityState { .. }
        | StoreError::InvalidSpaceAuthorityStateScopeClosedNotice(..)
        | StoreError::InvalidSpaceMembershipState
        | StoreError::InvalidSpaceRole
        | StoreError::InvalidSpaceBillingState
        | StoreError::InvalidSpaceDeviceState
        | StoreError::InvalidInviteAdmissionState { .. }
        | StoreError::InvalidInviteAdmissionStateCrypto(..)
        | StoreError::InvalidInviteAdmissionStateDeliveredInviteMaterial(..)
        | StoreError::InvalidInviteAdmissionStateCrossAccountClaimPackage(..)
        | StoreError::InvalidTrustPinState
        | StoreError::InvalidClerkKeyHistoryState { .. }
        | StoreError::InvalidLocalAccountState
        | StoreError::LocalAccountBootstrapConflict
        | StoreError::InvalidVaultAuthorityState { .. }
        | StoreError::DeviceRetired(..)
        | StoreError::SequenceConflict { .. }
        | StoreError::NumericRange { .. }
        | StoreError::SchemaRebaselineRequired
        | StoreError::SchemaMigrationManifestInvalid
        | StoreError::SchemaMigrationHistoryInvalid { .. }
        | StoreError::SchemaMigrationVersionTooNew
        | StoreError::StoreAlreadyExists
        | StoreError::StoreMissing
        | StoreError::StoreUnavailable { .. }
        | StoreError::ProjectOutsideSpace
        | StoreError::Sqlite(..)
        | StoreError::Validation(..)
        | StoreError::Serialization(..)
        | StoreError::Filesystem { .. }
        | StoreError::TimeFormat
        | StoreError::InvariantViolation(..) => RowOutcome::LocalStoreFailure,
    }
}

impl<H: ProjectDocumentsRuntimeHost> RuntimeProjectDocuments<'_, H> {
    pub(crate) fn verified_document_lane_body(
        &self,
        expected_space_id: &facets_sync::SpaceId,
        envelope: &SyncEnvelope,
        relay_sequence: u64,
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
    ) -> Result<
        (
            SyncAuthorityState,
            RelaySignedHeader,
            ProjectDocumentEpochBody,
        ),
        RuntimeStoreAccessError,
    > {
        self.require_document_lane_relay_position(relay_sequence)?;
        let authority = self.document_lane_receive_authority(
            expected_space_id,
            envelope,
            authority_grant_source,
        )?;
        let (public_data, body) = self.verified_document_lane_body_after_authority(
            &authority,
            envelope,
            relay_sequence,
            &mut DocumentLaneEpochKeys::default(),
        )?;
        Ok((authority, public_data, body))
    }

    fn verified_document_lane_page_row(
        &self,
        page: &DocumentLanePageAuthority,
        expected_space_id: &facets_sync::SpaceId,
        envelope: &SyncEnvelope,
        relay_sequence: u64,
        epoch_keys: &mut DocumentLaneEpochKeys,
    ) -> Result<(RelaySignedHeader, ProjectDocumentEpochBody), RuntimeStoreAccessError> {
        self.require_document_lane_relay_position(relay_sequence)?;
        self.require_document_lane_envelope_admissible(expected_space_id, envelope)?;
        self.require_document_lane_row_epoch_admitted(expected_space_id, page, envelope)?;
        self.verified_document_lane_body_after_authority(
            &page.authority,
            envelope,
            relay_sequence,
            epoch_keys,
        )
    }

    fn require_document_lane_relay_position(
        &self,
        relay_sequence: u64,
    ) -> Result<(), RuntimeStoreAccessError> {
        if relay_sequence == 0 {
            return Err(self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::DocumentLaneRelayPositionRequired,
            ));
        }
        Ok(())
    }

    fn verified_document_lane_body_after_authority(
        &self,
        authority: &SyncAuthorityState,
        envelope: &SyncEnvelope,
        relay_sequence: u64,
        epoch_keys: &mut DocumentLaneEpochKeys,
    ) -> Result<(RelaySignedHeader, ProjectDocumentEpochBody), RuntimeStoreAccessError> {
        let claimed_header =
            facets_authority_judge::parse_relay_signed_header(envelope).map_err(|error| {
                self.document_lane_receive_gate_failure(crate::SyncGateRefusal::SyncAuthority(
                    error,
                ))
            })?;
        let opened =
            self.open_document_lane_body_with(authority, envelope, &claimed_header, epoch_keys)?;
        let author = self.document_lane_author_signature(&opened)?;
        let public_data = self.verified_document_lane_header(authority, envelope, &author)?;
        self.verified_document_lane_author_device(
            authority,
            envelope,
            &public_data,
            &author,
            crate::SyncGateRefusal::SyncAuthority(
                facets_sync::SyncAuthorityError::DeviceNotGranted,
            ),
        )?;
        if facets_authority_judge::removed_device_row_line(
            authority,
            &public_data.author_participant_id,
            envelope.epoch,
            &envelope.stream_id,
            relay_sequence,
            |removal_epoch| {
                self.store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                    .map_err(crate::RuntimeStoreAccessError::Store)?
                    .load_applied_removal_frozen_heads(&authority.scope_id, removal_epoch)
                    .map_err(RuntimeStoreAccessError::from)
            },
        )?
        .refuses_row()
        {
            return Err(self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::DocumentLaneRemovedAuthorRow,
            ));
        }
        Ok((public_data, opened.body))
    }

    fn document_lane_author_signature(
        &self,
        opened: &OpenedProjectDocumentEpochBody,
    ) -> Result<EnvelopeAuthorSignature, RuntimeStoreAccessError> {
        EnvelopeAuthorSignature::sealed_in(opened).map_err(|_| {
            self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::DocumentLaneBodyAuthenticationFailed,
            )
        })
    }

    fn document_lane_author_signature_if_epoch_held(
        &self,
        authority: &SyncAuthorityState,
        envelope: &SyncEnvelope,
        public_data: &RelaySignedHeader,
        unauthenticated_reason: crate::SyncGateRefusal,
    ) -> Result<Option<EnvelopeAuthorSignature>, RuntimeStoreAccessError> {
        let epoch_held = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::Store)?
            .load_sync_mls_group_epoch(&authority.scope_id, envelope.epoch)?
            .is_some();
        if !epoch_held {
            return Ok(None);
        }
        let opened = match self.open_document_lane_body(authority, envelope, public_data) {
            Ok(opened) => opened,
            Err(RuntimeStoreAccessError::SyncGateFailed { .. }) => {
                return Err(self.document_lane_receive_gate_failure(unauthenticated_reason))
            }
            Err(error) => return Err(error),
        };
        self.document_lane_author_signature(&opened).map(Some)
    }

    pub(crate) fn apply_ordered_document_lane_replay_page(
        &self,
        expected_space_id: &facets_sync::SpaceId,
        page: &[DocumentLaneReplayRow],
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
        accepted_history_generation: Option<&str>,
    ) -> DocumentLaneReplayReport {
        let mut report = DocumentLaneReplayReport::default();
        let mut page_parts = DocumentLanePageParts::default();
        let mut epoch_keys = DocumentLaneEpochKeys::default();
        let page_authority = if page.is_empty() {
            Err(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            }
            .into())
        } else {
            self.verified_document_lane_page_authority(expected_space_id, authority_grant_source)
        };
        let mut contiguous_cursor: Option<u64> = None;
        let mut ascending_prefix_position = page
            .first()
            .and_then(|row| row.relay_sequence.checked_sub(1))
            .unwrap_or(0);
        for row in page {
            let extends_prefix = row.relay_sequence == ascending_prefix_position.saturating_add(1);
            let relay_sequence = row.relay_sequence;
            let verified = match &page_authority {
                Ok(page_authority) => self
                    .verified_document_lane_page_row(
                        page_authority,
                        expected_space_id,
                        &row.envelope,
                        relay_sequence,
                        &mut epoch_keys,
                    )
                    .and_then(|(public_data, body)| {
                        if self.settle_replayed_local_document_lane_publication(
                            &row.envelope,
                            relay_sequence,
                            accepted_history_generation,
                        )? {
                            return Ok(DocumentLaneReplayReceipt {
                                logical_document_id: body.document_id,
                                author_device_id: public_data.author_device_id,
                                outcome: DocumentLaneReceiveOutcome::SelfPublicationSettled,
                            });
                        }
                        self.host.dispatch_replayed_project_document_body(
                            &page_authority.authority,
                            &row.envelope,
                            &public_data,
                            body,
                            relay_sequence,
                            matches!(
                                authority_grant_source,
                                RuntimeSyncAuthorityGrantSource::RemovalCutoffReplay
                            ),
                            &mut page_parts,
                        )
                    }),
                Err(error) => Err(error.clone()),
            };
            match verified {
                Ok(receipt) => {
                    report.record_receive_outcome(&receipt.outcome);
                    if extends_prefix && report.causal_pending == 0 {
                        ascending_prefix_position = row.relay_sequence;
                        contiguous_cursor = Some(row.relay_sequence);
                    }
                }
                Err(error) => {
                    let reason = {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            &error,
                        );
                        error.diagnostic_class()
                    };
                    let verdict = document_lane_row_verdict(&error);
                    if !matches!(verdict, facets_sync::RowVerdict::Refuse(_)) {
                        report.denied.push((row.relay_sequence, reason, verdict));
                        break;
                    }
                    match self.commit_current_epoch_refusal(
                        expected_space_id,
                        &row.envelope,
                        relay_sequence,
                        authority_grant_source,
                    ) {
                        Ok(facets_store::DocumentRouteReceiptCommitOutcome::Recorded {
                            ..
                        }) => {
                            report.refused_part_groups.push(reason);
                            ascending_prefix_position = row.relay_sequence;
                        }
                        Ok(
                            facets_store::DocumentRouteReceiptCommitOutcome::ExactDuplicate {
                                ..
                            }
                            | facets_store::DocumentRouteReceiptCommitOutcome::CoveredByCursor {
                                ..
                            },
                        ) => {
                            report.exact_duplicates += 1;
                            ascending_prefix_position = row.relay_sequence;
                        }
                        Err(refusal_error) => {
                            report.denied.push((
                                row.relay_sequence,
                                reason,
                                document_lane_row_verdict(&refusal_error),
                            ));
                            break;
                        }
                    }
                }
            }
        }
        let durable_cursor = match self.store.main_store_handle_lock_or_record_failure(self.diagnostics) {
            Ok(mut store) => page.first().and_then(|row| {
                store
                    .load_document_route_cursor(&row.envelope.scope_id, &row.envelope.stream_id)
                    .map_or_else(
                        |diagnostic_discard_error| {
                            let diagnostic_discard_step =
                                crate::RuntimeDiagnosticErrorClass::DOCUMENT_REPLAY_CURSOR;
                            self.diagnostics
                                .record_runtime_local_failure(
                                    diagnostic_discard_step.as_str(),
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    diagnostic_discard_step,
                                    false,
                                );
                            self.diagnostics
                                .record_runtime_local_failure(
                                    diagnostic_discard_step.as_str(),
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &diagnostic_discard_error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(
                                        &diagnostic_discard_error,
                                    ) },
                                    false,
                                );
                            None
                        },
                        Some,
                    )
                    .flatten()
            }),
            Err(diagnostic_discard_error) => {
                let diagnostic_discard_step =
                    crate::RuntimeDiagnosticErrorClass::DOCUMENT_REPLAY_CURSOR_STORE;
                self.diagnostics
                    .record_runtime_local_failure(
                        diagnostic_discard_step.as_str(),
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        diagnostic_discard_step,
                        false,
                    );
                self.diagnostics
                    .record_runtime_local_failure(
                        diagnostic_discard_step.as_str(),
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        diagnostic_discard_error
                            .diagnostic()
                            .error_class,
                        false,
                    );
                None
            }
        };
        report.accepted_cursor_sequence = durable_cursor
            .map(|cursor| {
                if page
                    .last()
                    .is_some_and(|row| cursor.accepted_cursor_sequence < row.relay_sequence)
                {
                    report.causal_pending = 1;
                }
                cursor.accepted_cursor_sequence
            })
            .or(contiguous_cursor);
        if report.settlement_progressed() {
            self.host.note_remote_change_pending_presentation();
        }
        report
    }

    pub async fn replay_document_lane_for_generation_async<T>(
        &self,
        transport: &mut T,
        config: ReplayApplyConfig,
        authority: &SyncAuthorityState,
        generation: Option<u64>,
        live_generation: Option<u64>,
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
        relay_cutoff: Option<u64>,
    ) -> Result<ReplayApplicationReport, ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        if authority.stream_id != space_document_lane_id(&authority.space_id)
            || authority.scope_id != config.scope_id
            || authority.stream_id != config.stream_id
            || authority.accepted_epoch != config.accepted_epoch
            || (matches!(
                authority_grant_source,
                RuntimeSyncAuthorityGrantSource::RemovalCutoffReplay
            ) && relay_cutoff.is_none())
        {
            return Err(ReplayApplyError::Sink(
                StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                }
                .into(),
            ));
        }
        self.host
            .ensure_sync_generations_current(generation, live_generation)
            .map_err(|error| ReplayApplyError::Sink(error.into()))?;
        run_blocking_sync_phase(|| {
            self.host
                .ensure_stream_authority_by_authority(
                    authority,
                    facets_runtime_foundation::StreamAuthorityCheck::Replay(authority_grant_source),
                )
                .map_err(facets_runtime_foundation::StreamAuthorityRefusal::into_start_error)
        })
        .map_err(|error| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_DOCUMENT_REPLAY_FOR_GENERATION_CAPABILITY_AUTHORIZATION_1, crate::RuntimeDiagnosticErrorClass::sync_start_source_cause_diagnostic_class(&error), false);

            self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::ReplaySpaceCapabilityAuthorizationFailed,
            )

})
        .map_err(ReplayApplyError::Sink)?;

        let document_admission_phase = run_blocking_sync_phase(|| {
            self.host
                .document_lane_admission_facts(&authority.space_id)
                .map(|facts| self.host.classify_document_lane_admission(facts))
        })
        .map_err(ReplayApplyError::Sink)?;
        self.diagnostics.record_runtime_document_lane_state(
            &authority.space_id,
            document_admission_phase.privacy_safe_diagnostic(),
        );
        if !matches!(
            document_admission_phase,
            DocumentLaneAdmissionPhase::Runnable
        ) {
            return Ok(ReplayApplicationReport {
                pass_incomplete: true,
                ..ReplayApplicationReport::default()
            });
        }
        let settled_part_groups = self
            .settle_held_document_lane_part_groups(
                transport,
                authority,
                authority_grant_source,
                relay_cutoff,
            )
            .await
            .map_err(ReplayApplyError::Sink)?;
        self.host.bind_persisted_relay_history_generation(
            transport,
            &config.scope_id,
            &config.stream_id,
        )?;
        let request = run_blocking_sync_phase(|| {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            let cursor = store
                .load_document_route_cursor(&config.scope_id, &config.stream_id)?
                .ok_or(StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                })?;
            let resume_sequence = store
                .load_document_route_resume_sequence(&config.scope_id, &config.stream_id)?
                .ok_or(StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                })?;
            let page_limit = match relay_cutoff {
                Some(cutoff) => Some(
                    cutoff
                        .saturating_sub(resume_sequence)
                        .min(config.limit.unwrap_or(100)),
                ),
                None => config.limit,
            };
            let pushed_rows_admissible = resume_sequence == cursor.accepted_cursor_sequence
                && (!transport.supports_history_generation()
                    || store
                        .load_sync_relay_history_generation(&config.scope_id, &config.stream_id)?
                        .is_some());
            Ok::<_, StoreError>((
                facets_sync::ReplayRequest {
                    scope_id: config.scope_id.clone(),
                    stream_id: config.stream_id.clone(),
                    epoch: None,
                    after_relay_sequence: (resume_sequence > 0).then_some(resume_sequence),
                    accepted_relay_sequence: (cursor.applied_through_sequence > 0)
                        .then_some(cursor.applied_through_sequence),
                    accepted_epoch: Some(config.accepted_epoch),
                    limit: page_limit,
                    device_label: None,
                },
                pushed_rows_admissible,
                cursor.accepted_cursor_sequence,
            ))
        })
        .map_err(|error| ReplayApplyError::Sink(error.into()))?;
        let (request, pushed_rows_admissible, cursor_before_page) = request;
        if request.limit == Some(0) {
            return Ok(ReplayApplicationReport::default());
        }
        let config = ReplayApplyConfig {
            limit: request.limit,
            ..config
        };
        let pushed_page = (pushed_rows_admissible && relay_cutoff.is_none())
            .then(|| {
                self.host.take_pushed_document_lane_page(
                    &config.scope_id,
                    &config.stream_id,
                    request.after_relay_sequence.unwrap_or(0),
                    config
                        .limit
                        .and_then(|limit| {
                            usize::try_from(limit)
                                .map_or_else(|std::num::TryFromIntError { .. }| None, Some)
                        })
                        .unwrap_or(100),
                )
            })
            .flatten();
        let page_was_pushed = pushed_page.is_some();
        let (response, accepted_history_generation) = match pushed_page {
            Some(page) => {
                self.diagnostics.record_runtime_sync_transition(
                    crate::RuntimeDiagnosticStage::DOCUMENT_LANE_PUSHED_ROW_PAGE,
                    "ordered",
                );
                (page, None)
            }
            None => {
                let response = transport
                    .replay_async(request.clone())
                    .await
                    .map_err(ReplayApplyError::Transport)?;
                self.host
                    .ensure_sync_generations_current(generation, live_generation)
                    .map_err(|error| ReplayApplyError::Sink(error.into()))?;
                let accepted_history_generation =
                    self.host.accept_transport_relay_history_generation(
                        transport,
                        &config.scope_id,
                        &config.stream_id,
                    )?;
                (response, accepted_history_generation)
            }
        };
        let relay_has_more = response.has_more;
        if std::iter::once(request.after_relay_sequence.unwrap_or(0))
            .chain(response.relay_sequences.iter().copied())
            .collect::<Vec<_>>()
            .windows(2)
            .any(|pair| pair[1] > pair[0].saturating_add(1))
        {
            self.host.note_document_lane_history_gap(&config.scope_id);
        }
        let rows = document_lane_replay_rows(&config, request.after_relay_sequence, response)
            .map_err(|error| ReplayApplyError::Sink(error.into()))?;
        if rows.is_empty()
            && !relay_has_more
            && !page_was_pushed
            && relay_cutoff.is_none()
            && self.join_publication_searches.document_tail_check_due(
                &authority.space_id,
                facets_sync::positive_unix_time_ms().unwrap_or(0),
            )
        {
            let head = transport
                .head_async(facets_sync::StreamHeadRequest::new(
                    config.scope_id.clone(),
                    &config.stream_id,
                ))
                .await
                .map_err(ReplayApplyError::Transport)?;
            if request.after_relay_sequence.is_some_and(|after| {
                head.relay_sequence
                    .is_none_or(|head_sequence| after > head_sequence)
            }) {
                return self
                    .host
                    .diagnose_replay_store_result(
                        crate::RuntimeDiagnosticStage::REPLAY_DOCUMENT_HEAD_CONTINUITY,
                        Err(StoreError::RelayHistoryReplaced),
crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_DOCUMENT_RESULT_DOCUMENT_HEAD_CONTINUITY_1,
)
                    .map_err(|error| ReplayApplyError::Sink(error.into()));
            }
            if head.relay_sequence.unwrap_or(0) > request.after_relay_sequence.unwrap_or(0) {
                self.host.note_document_lane_history_gap(&config.scope_id);
            }
        }
        let relay_has_more = relay_has_more
            && relay_cutoff.is_none_or(|cutoff| {
                rows.last()
                    .map_or(request.after_relay_sequence.unwrap_or(0), |row| {
                        row.relay_sequence
                    })
                    < cutoff
            });
        let fetched_row_identities = rows
            .iter()
            .map(|row| {
                row.envelope
                    .relay_row_identity()
                    .map(|identity| (row.relay_sequence, identity))
                    .map_err(|error| {
                        self.diagnostics
                            .record_runtime_local_failure(
                                "product-sync",
                                crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY,
                                facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                                    &error,
                                ),
                                false,
                            );
                        self.document_lane_receive_gate_failure(
                            crate::SyncGateRefusal::DocumentLaneEnvelopeShapeInvalid,
                        )
                    })
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(ReplayApplyError::Sink)?;
        if !fetched_row_identities.is_empty() {
            run_blocking_sync_phase(|| {
                self.store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                    .stage_relay_row_identities(
                        &config.scope_id,
                        &config.stream_id,
                        &fetched_row_identities,
                    )
            })
            .map_err(|error| ReplayApplyError::Sink(error.into()))?;
        }
        let mut lane_report = run_blocking_sync_phase(|| {
            self.diagnostics
                .measure_document_lane_replay_page(rows.len(), || {
                    self.apply_ordered_document_lane_replay_page(
                        &authority.space_id,
                        &rows,
                        authority_grant_source,
                        accepted_history_generation.as_deref(),
                    )
                })
        });
        lane_report.absorb_settled_part_groups(settled_part_groups);
        let completed_part_groups = self
            .settle_held_document_lane_part_groups(
                transport,
                authority,
                authority_grant_source,
                relay_cutoff,
            )
            .await
            .map_err(ReplayApplyError::Sink)?;
        lane_report.absorb_settled_part_groups(completed_part_groups);
        let observed_through_relay_sequence = rows
            .last()
            .map(|row| row.relay_sequence)
            .max(lane_report.accepted_cursor_sequence);
        let awaiting_native_authority = lane_report.denied.iter().any(|(sequence, _, verdict)| {
            *verdict
                == facets_sync::RowVerdict::Wait(facets_sync::Wait::Data(
                    facets_sync::DataWait::KeyForEpoch,
                ))
                && rows.iter().any(|row| row.relay_sequence == *sequence)
        });
        match (
            lane_report.awaiting_dependency || awaiting_native_authority,
            observed_through_relay_sequence,
        ) {
            (true, Some(observed_through_relay_sequence)) => {
                self.host.request_document_dependency_catchup(
                    &config.scope_id,
                    &config.stream_id,
                    observed_through_relay_sequence,
                )
            }
            _ => {
                if let Some(cursor) = lane_report.accepted_cursor_sequence {
                    self.host.settle_document_dependency_catchup_through_cursor(
                        &config.scope_id,
                        &config.stream_id,
                        cursor,
                    );
                }
            }
        }
        let replay_status = document_lane_replay_page_status(&lane_report);
        if let Some((status, error_category)) = replay_status {
            record_document_lane_diagnostic(
                self,
                "document-lane-replay",
                status,
                error_category,
                Some(diagnostic_count(rows.len())),
                Some(diagnostic_count(lane_report.applied)),
                Some(diagnostic_count(
                    lane_report.denied.len()
                        + lane_report.refused_part_groups.len()
                        + lane_report.unsettled_part_groups.len(),
                )),
                None,
            );
        }
        for diagnostic in document_lane_denial_diagnostics(&lane_report.denied) {
            self.diagnostics.record_runtime_document_lane(diagnostic);
        }
        let retryable_denial_count = lane_report
            .denied
            .iter()
            .filter(|(_, _, verdict)| matches!(verdict, facets_sync::RowVerdict::Retry(_)))
            .count();
        let mut report = ReplayApplicationReport {
            fetched: rows.len(),
            accepted: lane_report.applied
                + lane_report.exact_duplicates
                + lane_report.tombstoned
                + lane_report.self_publications,
            appended: lane_report.applied,
            rejected: lane_report.denied.len() - retryable_denial_count,
            highest_accepted_cursor_sequence: lane_report.accepted_cursor_sequence,
            settlement_progressed: lane_report.settlement_progressed(),
            pass_incomplete: page_was_pushed
                || lane_report.causal_pending > 0
                || retryable_denial_count > 0
                || lane_report.awaiting_dependency
                || awaiting_native_authority
                || !lane_report.unsettled_part_groups.is_empty(),
            reached_relay_head: !relay_has_more,
            relay_has_more,
            ..ReplayApplicationReport::default()
        };
        if report.reached_relay_head
            && !report.pass_incomplete
            && relay_cutoff.is_none()
            && lane_report.accepted_cursor_sequence > Some(cursor_before_page)
        {
            report.absorb(
                Box::pin(self.replay_document_lane_for_generation_async(
                    transport,
                    config,
                    authority,
                    generation,
                    live_generation,
                    authority_grant_source,
                    None,
                ))
                .await?,
            );
        }
        Ok(report)
    }

    pub fn document_lane_receive_gate_failure(
        &self,
        reason: crate::SyncGateRefusal,
    ) -> RuntimeStoreAccessError {
        RuntimeStoreAccessError::SyncGateFailed {
            state: self.authority.state(),
            reason,
        }
    }

    fn document_lane_receive_authority(
        &self,
        expected_space_id: &facets_sync::SpaceId,
        envelope: &SyncEnvelope,
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
    ) -> Result<SyncAuthorityState, RuntimeStoreAccessError> {
        self.require_document_lane_envelope_admissible(expected_space_id, envelope)?;
        let page =
            self.verified_document_lane_page_authority(expected_space_id, authority_grant_source)?;
        self.require_document_lane_row_epoch_admitted(expected_space_id, &page, envelope)?;
        Ok(page.authority)
    }

    fn require_document_lane_envelope_admissible(
        &self,
        expected_space_id: &facets_sync::SpaceId,
        envelope: &SyncEnvelope,
    ) -> Result<(), RuntimeStoreAccessError> {
        envelope.validate_shape().map_err(|_| {
            self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::DocumentLaneEnvelopeShapeInvalid,
            )
        })?;
        facets_sync::validate_envelope_limit(envelope, facets_sync::RelayPayloadLimits::default())
            .map_err(|_| {
                self.document_lane_receive_gate_failure(
                    crate::SyncGateRefusal::DocumentLaneEnvelopeOversized,
                )
            })?;
        if envelope.protection_profile() != SyncProtectionProfile::SpaceDocumentEpoch {
            return Err(self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::DocumentLaneProfileRequired,
            ));
        }
        if envelope.kind != EnvelopeKind::Update {
            return Err(self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::DocumentLaneBodyKindUnsupported,
            ));
        }
        let lane_space_id = space_document_lane_space_id(&envelope.stream_id).ok_or_else(|| {
            self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::DocumentLaneCoordinateRequired,
            )
        })?;
        if expected_space_id.trim().is_empty() || lane_space_id != *expected_space_id {
            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_DOCUMENT_REPLAY_RECEIVE_AUTHORITY_COORDINATE_REFUSAL_1, if expected_space_id.trim().is_empty() { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_RECEIVE_EXPECTED_SPACE_EMPTY } else { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_RECEIVE_LANE_SPACE_MISMATCH }, false);
            return Err(
                self.document_lane_receive_gate_failure(crate::SyncGateRefusal::SpaceGrantMismatch)
            );
        }
        Ok(())
    }

    fn verified_document_lane_page_authority(
        &self,
        expected_space_id: &facets_sync::SpaceId,
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
    ) -> Result<DocumentLanePageAuthority, RuntimeStoreAccessError> {
        let space_authority = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_space_authority_record(expected_space_id)?;
        let space_authority = space_authority.ok_or_else(|| {
            self.document_lane_receive_gate_failure(crate::SyncGateRefusal::SpaceAuthorityRequired)
        })?;
        let lane_id = space_document_lane_id(&space_authority.space_id);
        let authority = self.host.load_document_lane_sync_authority(
            &space_authority.sync_scope_id,
            &lane_id,
            None,
            authority_grant_source.document_lane_entitlement(),
        )?;
        self.host
            .ensure_stream_authority_by_authority(
                &authority,
                facets_runtime_foundation::StreamAuthorityCheck::Replay(authority_grant_source),
            )
            .map_err(facets_runtime_foundation::StreamAuthorityRefusal::into_start_error)
            .map_err(|error| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_DOCUMENT_REPLAY_RECEIVE_AUTHORITY_CAPABILITY_AUTHORIZATION_1, crate::RuntimeDiagnosticErrorClass::sync_start_source_cause_diagnostic_class(&error), false);

                self.document_lane_receive_gate_failure(
                    crate::SyncGateRefusal::ReplaySpaceCapabilityAuthorizationFailed,
                )

})?;
        if authority.space_id != *expected_space_id || authority.stream_id != lane_id {
            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_DOCUMENT_REPLAY_RECEIVE_AUTHORITY_COORDINATE_REFUSAL_3, if authority.space_id != *expected_space_id { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_RECEIVE_DERIVED_SPACE_MISMATCH } else { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_RECEIVE_DERIVED_STREAM_MISMATCH }, false);
            return Err(
                self.document_lane_receive_gate_failure(crate::SyncGateRefusal::SpaceGrantMismatch)
            );
        }
        Ok(DocumentLanePageAuthority {
            space_authority,
            lane_id,
            authority,
        })
    }

    fn require_document_lane_row_epoch_admitted(
        &self,
        expected_space_id: &facets_sync::SpaceId,
        page: &DocumentLanePageAuthority,
        envelope: &SyncEnvelope,
    ) -> Result<(), RuntimeStoreAccessError> {
        let DocumentLanePageAuthority {
            space_authority,
            lane_id,
            authority,
        } = page;
        if space_authority.space_id != *expected_space_id
            || envelope.scope_id != space_authority.sync_scope_id
            || envelope.stream_id != *lane_id
            || *lane_id == space_authority.sync_stream_id
        {
            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_DOCUMENT_REPLAY_RECEIVE_AUTHORITY_COORDINATE_REFUSAL_2, if space_authority.space_id != *expected_space_id { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_RECEIVE_STORED_SPACE_MISMATCH } else if envelope.scope_id != space_authority.sync_scope_id { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_RECEIVE_STORED_SCOPE_MISMATCH } else if envelope.stream_id != *lane_id { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_RECEIVE_STORED_STREAM_MISMATCH } else { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_RECEIVE_NATIVE_STREAM_ALIAS }, false);
            return Err(
                self.document_lane_receive_gate_failure(crate::SyncGateRefusal::SpaceGrantMismatch)
            );
        }
        if envelope.epoch > authority.accepted_epoch {
            return Err(self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::DocumentLaneEpochMismatch,
            ));
        }
        let historical_public_data = if envelope.epoch != authority.accepted_epoch {
            let public_data =
                facets_authority_judge::parse_relay_signed_header(envelope).map_err(|_| {
                    self.document_lane_receive_gate_failure(
                        crate::SyncGateRefusal::SyncEnvelopeNotAuthorized,
                    )
                })?;
            if let Some(author) = self.document_lane_author_signature_if_epoch_held(
                authority,
                envelope,
                &public_data,
                crate::SyncGateRefusal::SyncEnvelopeNotAuthorized,
            )? {
                self.verified_document_lane_author_device(
                    authority,
                    envelope,
                    &public_data,
                    &author,
                    crate::SyncGateRefusal::SyncEnvelopeNotAuthorized,
                )?;
            }
            Some(public_data)
        } else {
            None
        };
        if envelope.epoch < authority.accepted_epoch {
            let public_data = historical_public_data.as_ref().ok_or_else(|| {
                self.document_lane_receive_gate_failure(crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::InvalidSyncAuthority,
                ))
            })?;
            let retained_open_frontier = authority.known_frontiers.iter().any(|frontier| {
                frontier.authority_frontier_id == public_data.authority_frontier_id
                    && frontier.frontier_epoch == public_data.frontier_epoch
                    && frontier.frontier_epoch == envelope.epoch
            });
            if facets_sync::SyncWireLane::older_epoch_document_row(retained_open_frontier)
                == facets_sync::OlderEpochDocumentRow::Refused
            {
                return Err(self.document_lane_receive_gate_failure(
                    crate::SyncGateRefusal::DocumentLaneEpochSuperseded,
                ));
            }
        }
        Ok(())
    }

    fn record_current_epoch_refusal_author_unverified(
        &self,
        error_class: crate::RuntimeDiagnosticErrorClass,
    ) {
        self.diagnostics.record_runtime_local_failure(
            "product-sync",
            crate::RuntimeDiagnosticStage::REPLAY_DOCUMENT_ROW_REFUSED,
            error_class,
            false,
        );
    }

    fn commit_current_epoch_refusal(
        &self,
        expected_space_id: &facets_sync::SpaceId,
        envelope: &SyncEnvelope,
        relay_sequence: u64,
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
    ) -> Result<facets_store::DocumentRouteReceiptCommitOutcome, RuntimeStoreAccessError> {
        let authority = self.document_lane_receive_authority(
            expected_space_id,
            envelope,
            authority_grant_source,
        )?;
        let author = facets_authority_judge::parse_relay_signed_header(envelope)
            .map_or_else(|diagnostic_discard_error| { let diagnostic_discard_cause = crate::RuntimeDiagnosticErrorClass::document_refusal_header_diagnostic_class(&diagnostic_discard_error);
self.diagnostics.record_runtime_local_failure(diagnostic_discard_cause.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, diagnostic_discard_cause, false,); None }, Some)
            .and_then(|claimed| {
                match self.open_document_lane_body(&authority, envelope, &claimed) {
                    Ok(opened) => Some(opened),
                    Err(error) => {
                        self.record_current_epoch_refusal_author_unverified(
                            { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() },
                        );
                        None
                    }
                }
            })
            .and_then(
                |opened| match self.document_lane_author_signature(&opened) {
                    Ok(author) => Some(author),
                    Err(error) => {
                        self.record_current_epoch_refusal_author_unverified(
                            { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() },
                        );
                        None
                    }
                },
            );
        let authenticated = author
            .and_then(|author| {
                match facets_authority_judge::authenticate_retained_replay_envelope_with_cursor(
                    &authority,
                    envelope,
                    relay_sequence,
                    &author,
                ) {
                    Ok(authenticated) => Some(authenticated),
                    Err(error) => {
                        self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_REPLAY_RETAINED_AUTHOR_AUTHENTICATE, facets_runtime_foundation::SyncAuthorityFailureSite::SyncCauseAuthority.class(error), false);
                        self.record_current_epoch_refusal_author_unverified(
                            crate::diagnostics::runtime_sync_authority_diagnostic_class(&error),
                        );
                        None
                    }
                }
            })
            .filter(|(public_data, authenticated_device)| {
                facets_authority_judge::device_grant_is_valid_at(
                    authenticated_device,
                    public_data.frontier_epoch,
                )
            })
            .map(|(public_data, _)| public_data);
        let authenticated_author = authenticated.is_some();
        let public_data = match authenticated {
            Some(public_data) => public_data,
            None => facets_authority_judge::parse_relay_signed_header(envelope).map_err(|_| {
                self.document_lane_receive_gate_failure(
                    crate::SyncGateRefusal::SyncEnvelopeNotAuthorized,
                )
            })?,
        };
        let body_identity = envelope.content_identity().map_err(|error| {
            self.diagnostics.record_runtime_local_failure(
                "product-sync",
                crate::RuntimeDiagnosticStage::REPLAY_DOCUMENT_ROW_REFUSED,
                facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            );
            self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::DocumentLaneContentIdentityInvalid,
            )
        })?;
        let protected_body_bytes = envelope
            .protected_body
            .canonical_bytes()
            .map_err(|error| {
                self.diagnostics.record_runtime_local_failure(
                    "product-sync",
                    crate::RuntimeDiagnosticStage::REPLAY_DOCUMENT_ROW_REFUSED,
                    facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                        &error,
                    ),
                    false,
                );
                self.document_lane_receive_gate_failure(
                    crate::SyncGateRefusal::DocumentLaneBodyCanonicalizationInvalid,
                )
            })?
            .len();
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let cursor = store
            .load_document_route_cursor(&authority.scope_id, &authority.stream_id)?
            .ok_or(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            })?;
        let receipt = DocumentRouteReceipt {
            scope_id: authority.scope_id,
            lane_id: authority.stream_id,
            history_generation: cursor.history_generation,
            relay_sequence,
            author_participant_id: public_data.author_participant_id,
            author_device_id: public_data.author_device_id,
            epoch: envelope.epoch,
            lane_sequence: envelope.lane_sequence,
            body_identity,
            settlement: ReceiptSettlement::Refused,
            protected_body_bytes: u64::try_from(protected_body_bytes)
                .map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: facets_store::StoreNumericField::ProjectDocumentsProjectDocumentLaneReplayApplyCommitCurrentEpochRefusalCheckProtectedBodyBytes, prior_cause: None })?,
            pending_part: None,
        };
        let outcome = if authenticated_author {
            store.commit_document_route_receipt(receipt)?
        } else {
            store.commit_unverified_document_route_refusal(receipt)?
        };
        Ok(outcome)
    }

    fn verified_document_lane_header(
        &self,
        authority: &SyncAuthorityState,
        envelope: &SyncEnvelope,
        author: &EnvelopeAuthorSignature,
    ) -> Result<RelaySignedHeader, RuntimeStoreAccessError> {
        evaluate_replay_envelope(authority, envelope, author).map_err(|error| {
            self.document_lane_receive_gate_failure(crate::SyncGateRefusal::SyncAuthority(error))
        })
    }

    fn verified_document_lane_author_device<'authority>(
        &self,
        authority: &'authority SyncAuthorityState,
        envelope: &SyncEnvelope,
        public_data: &RelaySignedHeader,
        author: &EnvelopeAuthorSignature,
        ungranted_reason: crate::SyncGateRefusal,
    ) -> Result<&'authority SyncDeviceAuthority, RuntimeStoreAccessError> {
        let mut named = authority
            .devices
            .iter()
            .filter(|device| {
                device.device_id == public_data.author_device_id
                    && device.participant_id == public_data.author_participant_id
            })
            .peekable();
        if named.peek().is_none() {
            return Err(self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::SyncAuthority(
                    facets_sync::SyncAuthorityError::DeviceNotGranted,
                ),
            ));
        }
        let mut authenticated = named
            .filter(|device| {
                facets_authority_judge::relay_signed_header_is_signed_by_device(
                    envelope,
                    public_data,
                    device,
                    author,
                )
                .is_ok()
            })
            .peekable();
        if authenticated.peek().is_none() {
            return Err(self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::SyncAuthority(
                    facets_sync::SyncAuthorityError::DeviceSignatureMismatch,
                ),
            ));
        }
        let mut granted = authenticated.filter(|device| {
            facets_authority_judge::device_grant_is_valid_at(device, envelope.epoch)
        });
        let device = granted
            .next()
            .ok_or_else(|| self.document_lane_receive_gate_failure(ungranted_reason))?;
        if granted.next().is_some() {
            return Err(self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::SyncDeviceSigningKeyMismatch,
            ));
        }
        Ok(device)
    }

    pub(crate) fn document_lane_epoch_key(
        &self,
        scope_id: &facets_sync::ScopeId,
        epoch: u64,
    ) -> Result<facets_crypto::SpaceDocumentEpochKey, RuntimeStoreAccessError> {
        let canonical_group = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)?
            .load_sync_mls_group_epoch(scope_id, epoch)?
            .ok_or(StoreError::InvalidKeyingState)?;
        space_document_epoch_key_from_canonical_state(&canonical_group.group).map_err(|error| {
            self.diagnostics.record_runtime_local_failure(
                "product-sync",
                crate::RuntimeDiagnosticStage::KEYING_LOAD,
                facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            );
            self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::DocumentLaneEpochKeyDerivationFailed,
            )
        })
    }

    pub(crate) fn open_document_lane_body(
        &self,
        authority: &SyncAuthorityState,
        envelope: &SyncEnvelope,
        public_data: &RelaySignedHeader,
    ) -> Result<OpenedProjectDocumentEpochBody, RuntimeStoreAccessError> {
        self.open_document_lane_body_with(
            authority,
            envelope,
            public_data,
            &mut DocumentLaneEpochKeys::default(),
        )
    }

    fn open_document_lane_body_with(
        &self,
        authority: &SyncAuthorityState,
        envelope: &SyncEnvelope,
        public_data: &RelaySignedHeader,
        epoch_keys: &mut DocumentLaneEpochKeys,
    ) -> Result<OpenedProjectDocumentEpochBody, RuntimeStoreAccessError> {
        if !matches!(
            envelope.protected_body,
            ProtectedSyncBody::SpaceDocumentEpoch { .. }
        ) {
            return Err(self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::DocumentLaneProfileRequired,
            ));
        }
        let epoch_key = match epoch_keys.0.entry(envelope.epoch) {
            std::collections::btree_map::Entry::Occupied(held) => held.into_mut(),
            std::collections::btree_map::Entry::Vacant(missing) => {
                missing.insert(self.document_lane_epoch_key(&authority.scope_id, envelope.epoch)?)
            }
        };
        let body =
            facets_sync::open_space_document_epoch_envelope(epoch_key, envelope, public_data)
                .map_err(|error| {
                    self.diagnostics
                .record_runtime_local_failure(
                "product-sync",
                crate::RuntimeDiagnosticStage::REPLAY_DOCUMENT_ROW_REFUSED,
                facets_runtime_foundation::diagnostics::runtime_document_epoch_envelope_error_class(
                    &error,
                ),
                false,
            );
                    self.document_lane_receive_gate_failure(
                        crate::SyncGateRefusal::DocumentLaneBodyAuthenticationFailed,
                    )
                })?;
        let outer_kind_matches_body = match body.body.kind {
            ProjectDocumentBodyKind::Update | ProjectDocumentBodyKind::UpdatePart => {
                envelope.kind == EnvelopeKind::Update
            }
        };
        if !outer_kind_matches_body {
            return Err(self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::DocumentLaneBodyKindUnsupported,
            ));
        }
        Ok(body)
    }

    pub fn commit_received_document_lane_body(
        &self,
        authority: &SyncAuthorityState,
        envelope: &SyncEnvelope,
        public_data: &RelaySignedHeader,
        body: ProjectDocumentEpochBody,
        relay_sequence: u64,
        removal_cutoff_replay: bool,
        page_parts: &mut DocumentLanePageParts,
    ) -> Result<DocumentLaneReplayReceipt, RuntimeStoreAccessError> {
        let logical_document_id = body.document_id.clone();
        let dependency_absence_confirmed_through = self.dependency_absence_confirmed_through(
            authority,
            removal_cutoff_replay.then_some(relay_sequence),
        );
        let body_identity = envelope.content_identity().map_err(|error| {
            self.diagnostics.record_runtime_local_failure(
                "product-sync",
                crate::RuntimeDiagnosticStage::REPLAY_DOCUMENT_ROW_REFUSED,
                facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            );
            self.document_lane_receive_gate_failure(
                crate::SyncGateRefusal::DocumentLaneContentIdentityInvalid,
            )
        })?;
        let protected_body_bytes = envelope
            .protected_body
            .canonical_bytes()
            .map_err(|error| {
                self.diagnostics.record_runtime_local_failure(
                    "product-sync",
                    crate::RuntimeDiagnosticStage::REPLAY_DOCUMENT_ROW_REFUSED,
                    facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                        &error,
                    ),
                    false,
                );
                self.document_lane_receive_gate_failure(
                    crate::SyncGateRefusal::DocumentLaneBodyCanonicalizationInvalid,
                )
            })?
            .len();
        let (pending_part, update_bytes) = if body.kind == ProjectDocumentBodyKind::UpdatePart {
            let frame = super::project_document_update_part_codec::decode_document_update_part(
                &body.yjs_bytes,
            )
            .map_err(|reason| self.document_lane_receive_gate_failure(reason))?;
            (
                Some((
                    DocumentRoutePendingPart {
                        logical_document_id: logical_document_id.clone(),
                        group_digest: frame.group_digest,
                        part_index: frame.part_index,
                        part_count: frame.part_count,
                    },
                    frame.chunk,
                )),
                None,
            )
        } else {
            (None, Some(body.yjs_bytes))
        };
        let (pending_part, part_chunk) = pending_part.unzip();
        let history_generation = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_document_route_cursor(&authority.scope_id, &authority.stream_id)?
            .ok_or(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            })?
            .history_generation;
        let receipt = DocumentRouteReceipt {
            scope_id: authority.scope_id.clone(),
            lane_id: authority.stream_id.clone(),
            history_generation,
            relay_sequence,
            author_participant_id: public_data.author_participant_id.clone(),
            author_device_id: public_data.author_device_id.clone(),
            epoch: envelope.epoch,
            lane_sequence: envelope.lane_sequence,
            body_identity,
            settlement: if pending_part.is_some() {
                ReceiptSettlement::PendingMultipart
            } else {
                ReceiptSettlement::Applied
            },
            protected_body_bytes: u64::try_from(protected_body_bytes)
                .map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: facets_store::StoreNumericField::ProjectDocumentsProjectDocumentLaneReplayApplyCommitReceivedDocumentLaneBodyCheckProtectedBodyBytes, prior_cause: None })?,
            pending_part,
        };
        if self.settle_replayed_local_document_lane_publication(
            envelope,
            relay_sequence,
            Some(&receipt.history_generation),
        )? {
            return Ok(DocumentLaneReplayReceipt {
                logical_document_id,
                author_device_id: public_data.author_device_id.clone(),
                outcome: DocumentLaneReceiveOutcome::SelfPublicationSettled,
            });
        }
        let group = DocumentRoutePartGroup {
            history_generation: receipt.history_generation.clone(),
            epoch: receipt.epoch,
            author_device_id: receipt.author_device_id.clone(),
            logical_document_id: logical_document_id.clone(),
            group_digest: match (receipt.pending_part.as_ref(), update_bytes.as_deref()) {
                (Some(part), _) => part.group_digest,
                (None, Some(update)) => facets_crypto::document_lane_update_sha256(update),
                (None, None) => {
                    return Err(StoreError::InvalidEnvelope {
                        cause: facets_store::StoreEnvelopeCause::Direct,
                    }
                    .into())
                }
            },
        };
        if let (Some(part), Some(chunk)) = (receipt.pending_part.as_ref(), part_chunk) {
            page_parts.insert(&group, part.part_index, chunk);
        }
        let received = ReceivedDocumentRouteBody {
            receipt,
            local_space_id: authority.space_id.clone(),
            logical_document_id: logical_document_id.clone(),
            update_bytes,
            dependency_absence_confirmed_through,
        };
        let mut outcome = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .commit_received_document_route_body(received)
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })?;
        self.host.mark_document_search_stale();
        if matches!(
            outcome,
            ReceivedDocumentRouteOutcome::PendingMultipart { .. }
        ) {
            outcome = self.settle_document_lane_part_group_from_page(
                authority,
                &group,
                dependency_absence_confirmed_through,
                page_parts,
            )?;
        }
        self.fetch_renditions_an_edit_waits_on(&outcome);
        Ok(DocumentLaneReplayReceipt {
            logical_document_id,
            author_device_id: public_data.author_device_id.clone(),
            outcome: DocumentLaneReceiveOutcome::Received(outcome),
        })
    }

    pub(crate) fn fetch_renditions_an_edit_waits_on(&self, outcome: &ReceivedDocumentRouteOutcome) {
        let ReceivedDocumentRouteOutcome::AwaitingDependency {
            dependency: facets_store::ReceiptDependency::File { embedded_file_ids },
            ..
        } = outcome
        else {
            return;
        };
        if let Err(error) = self.host.fetch_embedded_file_previews(embedded_file_ids) {
            self.host.report_files_failure(
                crate::RuntimeDiagnosticStage::FILES_TREE_PUBLICATION,
                error.gate_failure(),
            );
        }
    }

    pub(crate) fn dependency_absence_confirmed_through(
        &self,
        authority: &SyncAuthorityState,
        removal_confirmed_through: Option<u64>,
    ) -> Option<u64> {
        self.host
            .document_dependency_absence_confirmed_through(
                &authority.scope_id,
                &authority.stream_id,
            )
            .max(removal_confirmed_through)
    }

    fn settle_replayed_local_document_lane_publication(
        &self,
        envelope: &SyncEnvelope,
        relay_sequence: u64,
        accepted_history_generation: Option<&str>,
    ) -> Result<bool, RuntimeStoreAccessError> {
        let now_unix_ms =
            self.host
                .now_unix_ms()
                .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::SystemTimeUnavailable,
                    ),
                })?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let accepted_history_generation = match accepted_history_generation {
            Some(generation) => generation.to_string(),
            None => store
                .load_sync_relay_history_generation(&envelope.scope_id, &envelope.stream_id)?
                .ok_or(StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                })?,
        };
        let settlement = store
            .commit_replayed_published_document_lane_receipt(
                envelope,
                relay_sequence,
                &accepted_history_generation,
                now_unix_ms,
            )
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            });
        drop(store);
        let settlement = self.host.diagnose_replay_store_result(
            crate::RuntimeDiagnosticStage::DOCUMENT_LANE_SELF_PUBLISH_RECEIPT,
            settlement,
crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_DOCUMENT_RESULT_DOCUMENT_LANE_SELF_PUBLISH_RECEIPT_1,
)?;
        if settlement == ReplayedDocumentLanePublicationOutcome::SelfPublicationSettled {
            self.diagnostics.record_runtime_sync_transition(
                crate::RuntimeDiagnosticStage::DOCUMENT_LANE_SELF_PUBLISH_RECEIPT,
                "settled",
            );
            return Ok(true);
        }
        Ok(false)
    }
}

pub(crate) fn document_lane_replay_rows(
    config: &ReplayApplyConfig,
    after_relay_sequence: Option<u64>,
    response: ReplayResponse,
) -> Result<Vec<DocumentLaneReplayRow>, StoreError> {
    let ReplayResponse {
        envelopes,
        relay_sequences,
        ..
    } = response;
    if envelopes.len() != relay_sequences.len() {
        return Err(StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::Direct,
        });
    }
    if config
        .limit
        .is_some_and(|limit| u64::try_from(envelopes.len()).is_ok_and(|count| count > limit))
    {
        return Err(StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::Direct,
        });
    }
    let mut rows = Vec::with_capacity(envelopes.len());
    let mut highest_relay_sequence = after_relay_sequence.unwrap_or(0);
    for (envelope, relay_sequence) in envelopes.into_iter().zip(relay_sequences) {
        if relay_sequence != highest_relay_sequence.saturating_add(1)
            || envelope.scope_id != config.scope_id
            || envelope.stream_id != config.stream_id
        {
            return Err(StoreError::InvalidEnvelope {
                cause: facets_store::StoreEnvelopeCause::Direct,
            });
        }
        highest_relay_sequence = relay_sequence;
        rows.push(DocumentLaneReplayRow {
            envelope,
            relay_sequence,
        });
    }
    Ok(rows)
}

fn document_lane_denial_status(verdict: facets_sync::RowVerdict) -> &'static str {
    match verdict {
        facets_sync::RowVerdict::Retry(_) | facets_sync::RowVerdict::ReasonGone(_) => "deferred",
        facets_sync::RowVerdict::Wait(_) | facets_sync::RowVerdict::Refuse(_) => "denied",
    }
}

fn diagnostic_count(count: usize) -> u64 {
    u64::try_from(count).unwrap_or(u64::MAX)
}

pub(crate) fn document_lane_denial_diagnostics(
    denied: &[(
        u64,
        crate::RuntimeDiagnosticErrorClass,
        facets_sync::RowVerdict,
    )],
) -> Vec<crate::diagnostics::RuntimeDocumentLaneDiagnostic> {
    let mut denied_by_reason = std::collections::BTreeMap::new();
    for (_, reason, verdict) in denied {
        *denied_by_reason
            .entry((*reason, document_lane_denial_status(*verdict)))
            .or_insert(0_u64) += 1;
    }
    denied_by_reason
        .into_iter()
        .map(
            |((reason, status), count)| crate::diagnostics::RuntimeDocumentLaneDiagnostic {
                message_code: "document-lane-replay",
                status,
                error_category: Some(reason.as_str()),
                expected_part_count: None,
                authored_part_count: None,
                receipted_part_count: None,
                fetched_count: None,
                applied_count: None,
                denied_count: Some(count),
                document_count: None,
                outbox_count: None,
                opaque_update_count: None,
                mutation_ledger_count: None,
                search_projection_count: None,
            },
        )
        .collect()
}

pub(crate) fn document_lane_replay_page_status(
    report: &DocumentLaneReplayReport,
) -> Option<(&'static str, Option<&'static str>)> {
    if let Some((_, reason, verdict)) = report.denied.first() {
        Some((document_lane_denial_status(*verdict), Some(reason.as_str())))
    } else if let Some(reason) = report.refused_part_groups.first() {
        Some(("denied", Some(reason.as_str())))
    } else if let Some(reason) = report.unsettled_part_groups.first() {
        Some(("deferred", Some(reason.as_str())))
    } else if report.awaiting_dependency {
        Some(("awaiting-dependency", None))
    } else if report.pending_part_groups > 0 {
        Some(("pending-parts", None))
    } else if report.applied > 0 {
        Some(("applied", None))
    } else {
        None
    }
}

fn record_document_lane_diagnostic(
    runtime: &RuntimeProjectDocuments<'_, impl ProjectDocumentsRuntimeHost>,
    message_code: &'static str,
    status: &'static str,
    error_category: Option<&'static str>,
    fetched_count: Option<u64>,
    applied_count: Option<u64>,
    denied_count: Option<u64>,
    document_count: Option<u64>,
) {
    runtime.diagnostics.record_runtime_document_lane(
        crate::diagnostics::RuntimeDocumentLaneDiagnostic {
            message_code,
            status,
            error_category,
            expected_part_count: None,
            authored_part_count: None,
            receipted_part_count: None,
            fetched_count,
            applied_count,
            denied_count,
            document_count,
            outbox_count: None,
            opaque_update_count: None,
            mutation_ledger_count: None,
            search_projection_count: None,
        },
    );
}
