#![deny(unreachable_pub)]

#[path = "runtime_foundation_diagnostics.rs"]
pub mod diagnostics;
#[path = "runtime_foundation.rs"]
pub mod runtime_foundation;
pub use diagnostics::{
    invite_admission_error_class, invite_admission_error_diagnostic_retryable,
    is_document_editor_diagnostic_stage, runtime_b2_cleanup_envelope_error_class,
    runtime_b2_space_namespace_error_class,
    runtime_cloud_session_refresh_proof_signing_diagnostic_class,
    runtime_cross_account_claim_package_error_class, runtime_delivered_invite_material_error_class,
    runtime_document_epoch_envelope_error_class, runtime_document_join_bundle_error_class,
    runtime_document_part_group_refusal_class, runtime_envelope_crypto_error_class,
    runtime_invite_rejection_diagnostic_class, runtime_io_failure_code,
    runtime_mls_application_message_error_class, runtime_mls_certificate_error_class,
    runtime_openmls_rejection_stage, runtime_relay_diagnostic_class,
    runtime_scope_closed_notice_error_class, runtime_signed_invite_envelope_error_class,
    runtime_store_gate_diagnostic_class, runtime_structure_snapshot_v2_codec_error_class,
    runtime_sync_access_error_class, runtime_sync_authority_diagnostic_class,
    runtime_sync_store_error_class, runtime_sync_store_error_public_class,
    runtime_vault_provider_diagnostic_class, security_trust_pin_store_diagnostic, Base64Failure,
    Base64FailureSite, EnvelopeFailureSite, EnvelopeShapeFailureSite, HttpFailure, HttpFailureSite,
    ImageFailureSite, IoFailureSite, JsonFailureSite, KeychainFailureSite, MeasurementOutcome,
    NativeUnlockFailure, NativeUnlockFailureSite, ProviderCleanupFailureSite,
    RelayClientFailureSite, RuntimeAdmissionTimingDiagnostic, RuntimeAdmissionTimingStage,
    RuntimeDiagnosticErrorClass, RuntimeDiagnosticStage, RuntimeDiagnosticsHandle,
    RuntimeDiagnosticsSink, RuntimeDocumentLaneDiagnostic, RuntimeOpenMlsApplicationDiagnostic,
    RuntimeOperationErrorDiagnostic, RuntimeOperationTransitionDiagnostic,
    RuntimeOutboxPublishDiagnostic, RuntimeOutboxPublishStatus, RuntimeStateFailureSite,
    RuntimeStoreErrorDiagnostic, RuntimeSyncPassSummaryDiagnostic, SyncAuthorityFailureSite,
    TaskFailure, TaskFailureSite, TlsCodecFailureSite, UrlFailureSite, YdocReadFailureSite,
    APP_RUNTIME_SURFACE_READ_OPERATION, DOCUMENT_EDITOR_DIAGNOSTIC_STATUSES,
    RUNTIME_DIAGNOSTIC_OPERATIONS, RUNTIME_DIAGNOSTIC_STAGES, RUNTIME_REPLAY_LANE_CARRIER_DETAILS,
    RUNTIME_SYNC_ATTENTION_SOURCES, RUNTIME_SYNC_IMMEDIATE_REASONS,
};
use diagnostics::{
    runtime_store_envelope_source_cause, runtime_store_space_authority_source_cause,
    SignatureVerificationFailureSite, SqliteFailureSite, StoreFieldFailureSite,
};
pub use runtime_foundation::account_contracts::RecoveryBootstrapSource;
pub use runtime_foundation::account_invites_contract::{
    invite_relay_envelope_upload_id, AccountInviteEntry, AccountInviteState,
    AccountInvitesContents, ACCOUNT_INVITE_EXPIRED_RETENTION_MS,
};
pub use runtime_foundation::account_sealed_record_contract::{
    account_sealed_record_error_diagnostic_class, account_sealed_record_publication_stage,
    record_account_record_refusal, AccountRecordContents, AccountRecordPublication,
    AccountRecordPublished, AccountSealedRecordPublicationError,
};
pub use runtime_foundation::device_list_contract::{
    AccountDeviceState, DeviceListContents, DeviceListEntry, MintedWakeSecret,
    DEVICE_NAME_MAX_CHARS, FREE_ACCOUNT_DEVICES,
};
pub use runtime_foundation::gate_refusal_contracts::SyncGateRefusal;
pub use runtime_foundation::identity_publication_contracts::IdentityPublicationFailureProjection;
pub use runtime_foundation::notices_contract::NoticesContents;
pub use runtime_foundation::profile_contract::{
    ProfileContents, ProfileIdentity, ProfileName, Stamped,
};
pub use runtime_foundation::quick_thoughts_contract::QuickThoughtsContents;
pub use runtime_foundation::runtime_store_failure_vocabulary::{
    device_retirement_diagnostic_class, RuntimeStoreAccessError,
};
pub use runtime_foundation::security_contracts::SecurityFailureCode;
pub use runtime_foundation::space_directory_contract::{
    SpaceDirectoryContents, SpaceDirectoryEntry, SpaceDirectoryEntryState,
};
pub use runtime_foundation::sync_invite_package_relay_vocabulary::InvitePackageRelayFailure;
#[path = "runtime_foundation_bootstrap.rs"]
pub mod bootstrap;
pub use bootstrap::store_traits::{LocalRuntimeStore, LocalRuntimeStoreTestSupport};
pub use bootstrap::{CloudSessionRefresherHandle, LocalStoreHandle, VaultBootstrapStoreHandle};
#[path = "runtime_foundation_runtime_authority.rs"]
pub mod runtime_authority;
#[path = "runtime_foundation_runtime_capabilities.rs"]
pub mod runtime_capabilities;
#[cfg(any(test, feature = "test-support"))]
#[path = "test_support.rs"]
pub mod test_support;
pub use bootstrap::NativeHostHandoffLease;
#[path = "backup_staging.rs"]
pub mod backup_staging;
#[path = "iso_timestamp.rs"]
pub mod iso_timestamp;
#[path = "platform.rs"]
pub mod platform;
#[path = "uri_component.rs"]
pub mod uri_component;
pub use runtime_foundation::account_contracts::RuntimeAccountBootstrapSnapshot;
pub use runtime_foundation::files_contracts::FilesAuthorityError;
pub use runtime_foundation::files_contracts::{
    FileShareLinkRefusal, FilesRuntimeError, RemoteFileMaterializationStage,
};
pub use runtime_foundation::runtime_control_contracts::RuntimeControlEnvelopePayload;
pub use runtime_foundation::runtime_control_contracts::RuntimeControlHost;
pub use runtime_foundation::sync_admitted_participant_identity_gate_vocabulary::AdmittedParticipantIdentityVerdict;
pub use runtime_foundation::sync_config_types_vocabulary::RuntimeSyncStartError;
pub use runtime_foundation::sync_product_sync_progress_pass_contracts_vocabulary::SyncProgressExecutorHandoff;
pub use runtime_foundation::sync_service_status_vocabulary::{
    RuntimeSyncServicePhase, RuntimeSyncServiceStatus, RuntimeSyncWait,
};
pub use runtime_foundation::sync_unsent_work_summary_vocabulary::RuntimeUnsentWorkCounts;
#[path = "runtime_foundation_cloud_session.rs"]
pub mod cloud_session;
pub use cloud_session::types::{RuntimeCloudRelayConfigError, RuntimeCloudSessionError};

pub use runtime_foundation::files_contracts::FileActionCaller;
pub use runtime_foundation::invite_upload_drain_outcome::InviteRelayPackageUploadSyncProgressOutcome;
pub use runtime_foundation::security_contracts::SecurityFailure;
#[path = "membership_policy.rs"]
pub mod membership_policy;
pub use cloud_session::transport::{CloudSessionFencedSyncTransport, CloudSessionFencedTransport};
pub use runtime_authority::{
    RuntimeAuthorityCore, RuntimeSelectionState, RuntimeSyncEnrollment, SpaceRuntimeProjection,
};
pub use runtime_foundation::background_delivery_contracts::BackgroundDenial;
pub use runtime_foundation::command_status::RuntimeCommandReport;
pub use runtime_foundation::identity_publication_contracts::IdentityAssertionPublicationTransport;
pub use runtime_foundation::identity_publication_contracts::RuntimeIdentityAssertionPublicationError;
pub use runtime_foundation::identity_publication_contracts::{
    RuntimeIdentityAssertionPublicationUpload, RuntimeIdentityAssertionSessionContext,
    RuntimePublishedIdentityAssertion,
};
pub use runtime_foundation::identity_verification_contracts::ClerkJwksTrustFetch;
pub use runtime_foundation::invite_package_transport_port::{
    DeviceAdmissionRequestRelayPackage, DeviceAdmissionRequestRelayPackageUpload,
    InviteEnvelopeOwnerSecret, InvitePackageRelayTransport, InviteRelayClaimPackage,
    InviteRelayClaimPackageUpload, InviteRelayEnvelopePackage, InviteRelayEnvelopePackageUpload,
    InviteRelayRecipientIdentity,
};
pub use runtime_foundation::local_authority_contracts::HostVaultMaterial;
pub use runtime_foundation::local_authority_contracts::LocalCertifiedDeviceAuthority;
pub use runtime_foundation::mls_artifact_read_transport_port::{
    AsyncMlsArtifactReadTransport, MlsArtifactReadTransport,
};
pub use runtime_foundation::recipient_admission_contracts::JoinerBootstrapControlOutcome;
pub use runtime_foundation::space_grant_contracts::SpaceSyncGrant;
pub use runtime_foundation::space_mutation_contracts::{
    SpaceInviteIssuance, SpaceInviteIssuanceReport,
};
pub use runtime_foundation::spaces_membership_catchup_contracts::MembershipSyncProgressGrantFact;
pub use runtime_foundation::spaces_membership_catchup_contracts::{
    FrozenHeadAhead, FrozenHeadLane,
};
pub use runtime_foundation::spaces_membership_progress_contracts::MembershipReconciliationDrainError;
pub use runtime_foundation::spaces_membership_reconciliation_transport::{
    publish_account_record, publish_own_account_record, AsyncMembershipReconciliationTransport,
};
pub use runtime_foundation::spaces_mls_artifact_receive_contracts::{
    MlsArtifactCryptoError, MlsArtifactReceiveError,
};
pub use runtime_foundation::spaces_runtime_sync_contracts::OpenMlsReplayFallbackGuard;

pub use runtime_foundation::account_contracts::RuntimeAccountBinding;

pub use cloud_session::authority::CloudSessionAuthority;
pub use cloud_session::types::RuntimeCloudSessionRequestFence;
pub use runtime_foundation::identity_publication_contracts::{
    RuntimeClerkCountersignatureIssue, IDENTITY_ASSERTION_PUBLICATION_FAILED_REASON,
    IDENTITY_ASSERTION_PUBLICATION_PENDING_REASON,
};
pub use runtime_foundation::invite_admission_refusal_vocabulary::InviteAdmissionRefusal;
pub use runtime_foundation::space_epoch_owner::{
    SpaceEpochHold, SpaceEpochOwner, SpaceEpochRelease, SpaceEpochTakeRefusal,
    SPACE_EPOCH_HELD_CLASS,
};

pub use runtime_foundation::spaces_runtime_sync_contracts::{
    relay_refusal_requires_removed_member_catchup, relay_waiting_executor_handoff,
    runtime_sync_cycle_error_breaks_relay_history, runtime_sync_cycle_error_class,
    runtime_sync_cycle_error_sync_progress_handoff_and_cause,
    runtime_sync_cycle_error_to_sync_progress_handoff, RuntimeLiveSyncWakeHint,
    RuntimeProductSyncContext, StreamAuthorityCheck, StreamAuthorityRefusal,
};

pub use runtime_foundation::spaces_membership_progress_contracts::{
    ConfiguredSyncProgressScopeSelection, MembershipReconciliationDrainReport, RecoveryWallBudget,
    SyncProgressBudget, INVITE_UPLOAD_MAX_RELAY_CALLS_PER_ITEM, SYNC_PROGRESS_RETRY_ATTENTION_MS,
};

pub use runtime_foundation::spaces_membership_catchup_contracts::{
    AuthorityFrontierStepProgress, MembershipAuthorityCatchupContext,
    MembershipAuthorityCatchupError, MembershipAuthorityCatchupProgress,
    MembershipSyncProgressObservation, PersistedSpaceGrantObservation,
    RequiredAuthorityCatchupOutcome,
};

pub use runtime_foundation::fresh_proof_contracts::{
    FreshProofRequired, RuntimeFreshProofChallenge, RuntimeFreshProofPurpose,
    RuntimeRecoveryPhraseFreshProof,
};

pub use runtime_foundation::spaces_join_bundle_sealer_contracts::{
    DocumentLaneAuthorship, JoinBundleSealer,
};

pub use runtime_foundation::spaces_mls_transition_contracts::{
    AtomicAdmissionAuthoring, PreparedRuntimeControlEpochTransition, StagedAtomicAdmission,
};

pub use runtime_foundation::spaces_membership_mutation_contracts::{
    CloseSpaceRequest, RemoveSpaceMemberRequest, RetryMembershipActionRequest,
    SpaceMembershipMutationOutcome, UpdateSpaceMemberRoleRequest,
};

pub use runtime_foundation::spaces_join_bundle_send_contracts::{
    JoinBundleLaneHeads, JoinBundleSendKey, JoinBundleSendRequestOutcome, PrunedHistorySnapshot,
};

pub use runtime_foundation::spaces_membership_progress_contracts::SpaceSyncStep;
pub use runtime_foundation::spaces_membership_progress_contracts::{
    SyncProgressInviteTransport, SyncProgressProductTransport, SyncProgressProductTransportApi,
    SyncProgressTransportProvider,
};
pub use runtime_foundation::spaces_mls_commit_packaging_contracts::{
    MlsCommitArtifactPackagingRejected, MlsCommitArtifactTrigger, MlsCommitStreamIdentity,
};
pub use runtime_foundation::spaces_runtime_sync_contracts::RuntimeSyncConfig;
pub use runtime_foundation::spaces_runtime_sync_contracts::{
    sync_progress_relay_executor_handoff, sync_progress_store_executor_handoff,
};
pub use runtime_foundation::spaces_runtime_sync_contracts::{
    RuntimeSyncCycleError, RuntimeSyncCycleReport,
};

pub use runtime_foundation::identity_publication_contracts::IdentityAssertionPublicationTransportError;

pub use runtime_foundation::identity_publication_contracts::RuntimeIdentityAssertionPublicationSnapshot;

pub use runtime_capabilities::RuntimeRemoteAccountAuthority;
pub use runtime_foundation::project_document_contracts::DocumentJoinBundleInstallError;
pub use runtime_foundation::project_document_contracts::{
    DocumentJoinBundleInstallReport, JoinBundleDomainEntry,
};

pub use runtime_foundation::sync_cycle_contracts::MembershipReconciliationFuture;

pub use runtime_foundation::cloud_session_fenced_sync_transport::BlockingAdmissionDocumentPartsUploadTransport;
pub use runtime_foundation::cloud_session_fenced_sync_transport::BlockingEpochReservationTransport;
pub use runtime_foundation::cloud_session_fenced_sync_transport::BlockingMembershipPreflightTransport;
pub use runtime_foundation::cloud_session_fenced_sync_transport::BlockingMembershipReconciliationTransport;
pub use runtime_foundation::spaces_mls_transition_contracts::PreparedMlsApplicationOutboxMessage;

pub use runtime_foundation::mls_artifact_read_contracts::MlsArtifactReadFuture;
pub use runtime_foundation::spaces_mls_artifact_receive_contracts::AuthenticatedTerminalSelfRemovalCommit;

pub use runtime_capabilities::RuntimeMlsApplicationCommitAccess;
pub use runtime_foundation::background_delivery_contracts::ConflictingCarrierNotificationDetails;
pub use runtime_foundation::mls_received_epoch_application_signature_values::TransitionRefusal;
pub use runtime_foundation::mls_received_epoch_application_signature_values::TransitionStep;
pub use runtime_foundation::mls_received_epoch_application_signature_values::TransitionWait;
pub use runtime_foundation::notification_gateway::{
    Activity, AlertChoice, AlertClock, AlertKind, Group, InviteNotice, MemberNotice, Notice,
    Notification, Presentation, Timed,
};
pub use runtime_foundation::recipient_admission_contracts::RecipientKeyPackagePoolTransport;
pub use runtime_foundation::recipient_admission_contracts::RuntimeConsumedRecipientKeyPackage;
pub use runtime_foundation::recipient_admission_contracts::RuntimeRecipientKeyPackagePoolStatus;
pub use runtime_foundation::recipient_admission_contracts::RuntimeRecipientKeyPackagePublication;
pub use runtime_foundation::spaces_membership_progress_contracts::RemovedMemberCatchupPendingReason;
pub use runtime_foundation::spaces_membership_progress_contracts::RemovedMemberCatchupProgress;

pub use runtime_capabilities::RuntimeRelayAccess;
pub use runtime_foundation::spaces_join_bundle_send_contracts::RuntimeJoinBundleSendActivity;
pub use runtime_foundation::spaces_membership_progress_contracts::DocumentLaneAdmissionFacts;
pub use runtime_foundation::spaces_membership_progress_contracts::NoticeDeliveryError;

pub use runtime_foundation::invite_service_outcome_values::AccountInviteObligationsReport;
pub use runtime_foundation::invite_service_outcome_values::ExpiredInviteSettlementOutcome;
pub use runtime_foundation::space_grant_contracts::SelectedSpaceGrantAuthority;
pub use runtime_foundation::space_grant_contracts::SpaceGrantAuthorityError;

pub use runtime_capabilities::RuntimeDeviceAuthorityAccess;
pub use runtime_capabilities::{RuntimeSpaceAccess, RuntimeSpaceAuthorityGuard};
pub use runtime_foundation::spaces_join_bundle_sealer_contracts::DocumentLaneAuthorshipError;

pub use cloud_session::types::RuntimeCloudRelayConfig;

pub use runtime_foundation::command_status::LocalRuntimeState;
pub use runtime_foundation::space_grant_contracts::LocalSpaceReadGrant;

pub use runtime_foundation::sync_config_types_vocabulary::runtime_sync_start_error_class;

#[cfg(any(test, feature = "test-support"))]
#[path = "bounded_relay_json_test_support.rs"]
pub mod bounded_relay_json_test_support;

pub use facets_sync::RemovedDeviceRowLine;
pub use runtime_foundation::spaces_membership_catchup_contracts::ReceivedCommitAuthorizationError;
pub use runtime_foundation::spaces_membership_progress_contracts::DocumentLaneAdmissionPhase;
pub use runtime_foundation::spaces_runtime_sync_contracts::RuntimeSyncAuthorityGrantSource;

pub use runtime_capabilities::{
    RuntimeSpaceAccessTransition, SpaceAccessEvent, SpaceAccessEventDispatch,
};
