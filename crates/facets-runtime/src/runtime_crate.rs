#![deny(unreachable_pub)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::print_stderr))]
#![cfg_attr(not(test), deny(clippy::print_stdout))]

#[cfg(feature = "test-support")]
#[path = "runtime_program_support.rs"]
pub mod runtime_program_support;

#[path = "runtime_bootstrap_source.rs"]
mod bootstrap;
#[path = "runtime_diagnostic_contracts.rs"]
mod diagnostics;
pub(crate) use facets_runtime_foundation::platform;

pub(crate) use facets_runtime_cloud_session::cloud_session;
pub(crate) use facets_runtime_identity::identity;

#[path = "runtime_authority.rs"]
mod runtime_authority;
pub(crate) use facets_runtime_foundation::runtime_foundation;
pub use facets_store::space_operational_stream_id;
pub use facets_store::{
    AddDraft, AddDraftKind, DeviceLockAfter, DeviceNotificationShow, DeviceSettings,
};
pub use runtime_foundation::account_contracts::RuntimeAccountBinding;
pub use runtime_foundation::account_settings_registry;
pub use runtime_foundation::command_status::{
    LocalRuntimeState, RuntimeCommandReport, RuntimeCommandStatus,
};
pub use runtime_foundation::gate_refusal_contracts::SyncGateRefusal;
pub use runtime_foundation::local_authority_contracts::RuntimeMaterialHandle;
pub use runtime_foundation::runtime_store_failure_vocabulary::RuntimeStoreAccessError;
pub use runtime_foundation::security_contracts::SecurityFailureCode;
pub use runtime_foundation::space_grant_contracts::{LocalSpaceReadAccessKind, SpaceSyncGrant};
pub use runtime_foundation::space_mutation_contracts::SpaceInviteMutationError;

pub use bootstrap::courier_startup_composition::render_sync_courier_registry_map;
pub(crate) use facets_runtime_mls::mls;
pub(crate) use facets_runtime_project_documents::project_documents;
pub(crate) use facets_runtime_space_mutations::spaces;
pub(crate) use facets_runtime_sync_orchestration::sync;
pub use project_documents::space_document_lane_id;
pub use project_documents::DocumentLaneAuthorshipError;
pub use project_documents::DOCUMENT_UPDATE_MAX_BYTES;
pub use spaces::JOIN_BUNDLE_SEND_WORKERS;

pub(crate) use facets_runtime_background::background;
pub(crate) use facets_runtime_backup::backup;
pub(crate) use facets_runtime_backup::backup_artifact;
pub(crate) use facets_runtime_backup::backup_cloud;
pub(crate) use facets_runtime_backup::backup_restore;
pub(crate) use facets_runtime_file_workflows::files;
pub(crate) use facets_runtime_foundation::iso_timestamp;
pub(crate) use facets_runtime_profile_avatar::profile_avatar;
pub use profile_avatar::RuntimeProfileAvatar;
#[path = "runtime_capabilities.rs"]
mod runtime_capabilities;
pub(crate) use facets_runtime_search::search;
pub(crate) use facets_runtime_shared_surfaces::shared_surfaces;
pub(crate) use facets_runtime_spaces_read_model::spaces_read_model;
pub use shared_surfaces::RuntimeSharedSurfaces;
pub use spaces_read_model::RuntimeSpacesReadModel;

pub(crate) use facets_runtime_control::runtime_control;
#[cfg(any(test, feature = "test-support"))]
#[path = "runtime_fixture_authority.rs"]
mod runtime_fixture_authority;
#[cfg(any(test, feature = "test-support"))]
pub use runtime_fixture_authority::ScriptedPlatformUnlockKey;

pub use background::BackgroundDenial;
pub use background::{
    Activity, AlertChoice, AlertClock, AlertKind, Group, InviteNotice, MemberNotice, Notice,
    Notification, Presentation, Timed,
};
pub use background::{
    BackgroundContinuityState, BackgroundKernelMode, BackgroundNotificationAuthorization,
    BackgroundNotificationHandoff, BackgroundNotificationPresentation,
    BackgroundNotificationShowRequest, BackgroundPlatformAction, BackgroundReminderDeliveryRequest,
    BackgroundReminderScheduleRequest, LocalReminderState, SpaceReminderIntent, UpcomingReminder,
};
pub use backup_artifact::{DataBackupArtifactWriteRequest, DataBackupFailureReason};
pub use backup_cloud::{DataBackupCloudCompletion, DataBackupCloudError, DataBackupCloudRestore};
pub use backup_restore::DataBackupRestoreSummary;
pub(crate) use bootstrap::LocalRuntimeStore;
pub(crate) use bootstrap::ProductSyncRuntimeHandle;
pub use bootstrap::{
    default_files_root, device_vault_store_paths, FacetsRuntime, FinishedSyncRound,
    PersistedRuntimeBootstrapConfig, PersistedRuntimeBootstrapError, RuntimeBootstrapSecretPort,
    RuntimeBootstrapSecretPortFailure, RuntimeBootstrapSecretSlot, SyncRoundChangedArea,
    SyncRoundChanges, SyncServiceHost, SyncServiceHostHooks,
};
pub use bootstrap::{
    AccountDeletionProgress, AccountDeletionRequestError, AccountDeletionRequestOutcome,
    AccountDeletionStillBilling,
};
pub use bootstrap::{OperationalMutationFailure, OperationalMutationOutcome, SpaceAssignees};
pub(crate) use cloud_session::CloudSessionAuthority;
pub(crate) use cloud_session::CloudSessionFencedSyncTransport;
pub(crate) use cloud_session::CloudSessionFencedTransport;
pub(crate) use cloud_session::RuntimeCloudRelayConfigError;
pub(crate) use cloud_session::RuntimeCloudSessionError;
pub(crate) use cloud_session::RuntimeCloudSessionRefreshProof;
pub(crate) use cloud_session::RuntimeCloudSessionRequestFence;
pub(crate) use cloud_session::UnavailableRuntimeCloudSessionRefresher;
pub use cloud_session::{RuntimeSyncLinkCompletion, RuntimeSyncLinkCompletionTarget};
#[cfg(feature = "perf-observers")]
pub use diagnostics::performance::ReadMeasurement;
pub use diagnostics::performance::{MeasurementCommand, MeasurementStage, PerformanceMeasurement};
pub use diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder;
pub use diagnostics::runtime_store_error_diagnostic_class;
#[cfg(feature = "perf-observers")]
pub use diagnostics::{
    current_store_call_capture, measure_store_calls, StoreCallCapture, StoreCallTiming,
};
#[cfg(any(test, feature = "test-support"))]
pub(crate) use facets_runtime_account::AccountVerificationProvider;
#[cfg(any(test, feature = "test-support"))]
pub use facets_runtime_account::MockAccountVerificationProvider;
pub(crate) use facets_runtime_account::RuntimeAccountVerificationProvider;
pub use facets_runtime_account::{
    sync_link_https_host_allowed, RuntimeAccountBillingAllowance, RuntimeAccountRecoveryFailure,
    RuntimeAccountRecoveryLinkSession, RuntimeAccountRecoveryPrepareStatus,
    RuntimeAccountRecoveryWrapUploadStatus, RuntimeDeviceLinkCode, RuntimeDeviceLinkFailure,
    RuntimeDeviceRetirement, RuntimeLinkCountersignatureRequest, RuntimeLockedBootstrapLifecycle,
    RuntimePlatformUnlockKeyCreateRequest, RuntimePlatformUnlockKeyPort,
    RuntimePlatformUnlockProofRequest, RuntimePlatformUnlockPurpose,
    RuntimePlatformUnlockUnwrapRequest, RuntimeProfileRegistrationIntent,
    RuntimeRecoveryBootstrapInput, RuntimeRecoveryPhraseFreshProof,
    RuntimeRecoveryPhraseNativeDisplay, RuntimeSignedSyncLinkResponse, RuntimeSyncLinkCallback,
    RuntimeSyncLinkChallenge,
};
pub(crate) use facets_runtime_account::{
    AccountProviderError, ManualVerificationUserPresenceChallenge,
    ManualVerificationUserPresenceReceipt, RuntimeAccountBootstrapSnapshot,
};
pub(crate) use facets_runtime_account::{
    RuntimePlatformUnlockStaging, UnavailableAccountVerificationProvider,
};
pub use facets_runtime_foundation::bootstrap::operation_gate::OperationGate;
pub use facets_runtime_foundation::diagnostics::{
    is_document_editor_diagnostic_stage, runtime_io_failure_code, Base64FailureSite, IoFailureSite,
    JsonFailureSite, KeychainFailureSite, MeasurementOutcome, NativeUnlockFailure,
    NativeUnlockFailureSite, RuntimeAdmissionTimingDiagnostic, RuntimeDiagnosticErrorClass,
    RuntimeDiagnosticStage, RuntimeDiagnosticsSink, RuntimeDocumentLaneDiagnostic,
    RuntimeOpenMlsApplicationDiagnostic, RuntimeOperationErrorDiagnostic,
    RuntimeOperationTransitionDiagnostic, RuntimeOutboxPublishDiagnostic,
    RuntimeOutboxPublishStatus, RuntimeStoreErrorDiagnostic, RuntimeSyncPassSummaryDiagnostic,
    TaskFailure, TaskFailureSite, UrlFailureSite, DOCUMENT_EDITOR_DIAGNOSTIC_STATUSES,
    RUNTIME_DIAGNOSTIC_OPERATIONS, RUNTIME_DIAGNOSTIC_STAGES, RUNTIME_SYNC_ATTENTION_SOURCES,
    RUNTIME_SYNC_IMMEDIATE_REASONS,
};
pub use facets_runtime_foundation::runtime_foundation::spaces_read_model_query_vocabulary::{
    SpaceBillingManagementUnavailable, SpaceInviteDelivery, SpacesReadModelInvitePolicy,
    SpacesReadModelMember, SpacesReadModelOpenInvite, SpacesReadModelProject, SpacesReadModelSpace,
};
pub use facets_runtime_foundation::FileShareLinkRefusal;
pub(crate) use facets_runtime_foundation::RuntimeJoinBundleSendActivity;
pub use facets_runtime_foundation::{AccountDeviceState, FREE_ACCOUNT_DEVICES};
pub(crate) use facets_runtime_security_engine::{
    BackgroundOpenKeyring, BeginManualVerificationRequest, SecurityEngine, SecurityFailure,
    SecurityUnlockOutcome,
};
pub use facets_runtime_security_engine::{
    BeginManualVerificationForMemberRequest, BeginManualVerificationReport,
    ConfirmManualVerificationRequest, ManualVerificationNativeDisplay,
};
pub use facets_sync::{
    is_valid_relay_error_correlation_id, relay_error_from_async_response, RelayActivityCallback,
    RelayClientError, RelayErrorCode, RelayErrorResponse, RelayPayloadLimits,
    SafeRelayResponseCoordinates,
};
pub use files::FilesAuthorityError;
pub use files::{
    AssociateFileWithProjectRequest, CreateFileFolderRequest, CreateFileShareLinkRequest,
    CreateProjectFileRequest, CreateProjectFileSource, CreateSpaceFileRequest,
    CreatedFileShareLink, DeleteFilePermanentlyRequest, DocumentFileUsage,
    EmbedFileInDocumentRequest, EmbedFileSource, FileAction, FileActionReport, FileActionStatus,
    FileDownloadRequest, FileEmbedAvailability, FileEmbedBytes, FileEmbedDisplay,
    FileEmbedLocalImage, FileEmbedOpenAction, FileEmbedRendition, FileEmbedSummary,
    FileManifestSummary, FilePreviewDecision, FilePreviewDisposition, FileShareAccess,
    FileShareLinkSummary, FileTransferCompletionKind, FileTreeMutationSummary, FileTreeNodeSummary,
    FileTreeProjection, FileUploadChange, FileUploadDurabilityState, FilesFolderLinkV1,
    FilesOpenFlowError, FilesPreviewPolicyError, FilesRuntimeError, MoveFileNodeRequest,
    MoveFileNodeToTrashRequest, PrepareDeleteRequest, QueryFileTreeRequest,
    QueryProjectFilesRequest, QuerySpaceFilesRequest, RemoveFileFromProjectRequest,
    RenameFileNodeRequest, RestoreFileNodeFromTrashRequest, WithdrawFileUploadRequest,
};
pub(crate) use identity::HttpIdentityAssertionPublicationClient;
pub(crate) use identity::IdentityAssertionPublicationTransport;
pub(crate) use identity::RuntimeIdentityAssertionPublicationError;
pub(crate) use identity::RuntimeIdentityAssertionSource;
pub use identity::{
    RuntimeIdentityAssertionPublicationSnapshot, UnavailableRuntimeIdentityAssertionSource,
};

pub use facets_runtime_foundation::uri_component::encode_uri_component;
pub use iso_timestamp::unix_ms_to_iso;
pub use platform::{
    append_private_file, platform_notification_sound_dir, platform_runtime_state_root,
    quarantine_marking_supported, set_android_device_name, set_android_keychain_bridge,
    set_android_state_root, set_external_file_opener, AndroidKeychainBridge,
};
pub use profile_avatar::{
    RuntimeProfileAvatarCrop, RuntimeProfileAvatarEditReport, RuntimeProfileAvatarEditStatus,
    RuntimeProfileAvatarState, RuntimeProfileAvatarStatus,
};
pub use runtime_authority::{
    AcceptSpaceInviteRequest, ApproveMemberReturnRequest, DeliveredInviteDiscoveryPackageSnapshot,
    DeliveredInviteDiscoveryPackageState, DeliveredInviteDiscoverySnapshot, InviteAdmissionRefusal,
    LocalBridgeDispatchAuthority, MemberReturnApprovalRefusal, RecipientInviteAdmission,
    RuntimeAuthorityCore,
};
pub(crate) use runtime_authority::{DeliveredClaimPackageGauntletStep, FileAuthorityContext};
pub use search::{
    QuerySearchRequest, ReplaceSpaceOperationalSearchRowsRequest, RuntimeSearch,
    SearchQueryContext, SearchResult, SearchResultSnippet, SearchResultTarget, SearchSnippetRange,
    DEFAULT_SEARCH_LIMIT, MAX_SEARCH_LIMIT,
};
pub use shared_surfaces::{
    apply_operational_mutation, operational_entity_id_for_client_mutation,
    project_operational_records, OperationalEventRecord, OperationalEventSchedule,
    OperationalItemKind, OperationalMutation, OperationalMutationRefusal, OperationalRecords,
    OperationalReminderLifecycle, OperationalReminderRecord, OperationalReminderSchedule,
    OperationalTaskDue, OperationalTaskRecord, OperationalTaskState, OperationalTaskStatus,
};
pub use shared_surfaces::{
    CaptureDraft, CaptureResolutionWarning, CaptureScope, DismissShellQuickThoughtRequest,
    HomeRead, MarkShellNotificationReadRequest, RecordCaptureSpaceRequest, ResolveCaptureRequest,
    ResolvedCapture, ShellStateSnapshot, SpaceScopedParsedCapture, SubmitCaptureRequest,
};
pub use spaces::{
    CreateProjectRequest, CreateSpaceRequest, CreateSpaceResult, DeleteSpaceRequest,
    ForgetSpaceRequest, ReorderSpaceProjectsRequest, SpaceProjectMutationRefusal,
    SpaceProjectMutationStatus,
};
pub use spaces_read_model::{
    CancelSpaceInviteRequest, CloseSpaceRequest, InviteSpaceMemberRequest, PendingSpaceInvite,
    ProcessingSpaceInvite, RemoveSpaceMemberRequest, RetryMembershipActionRequest,
    SpaceMembershipMutationOutcome, UpdateSpaceMemberRoleRequest,
};
pub(crate) use sync::product_sync_progress::ProductSyncWake;
pub(crate) use sync::{
    AsyncMlsArtifactReadTransport, HttpInvitePackageRelayClient, InvitePackageRelayFailure,
    MlsArtifactReadTransport, MlsArtifactReceiveError, RuntimeProductSyncContext,
    RuntimeSyncCycleError, RuntimeSyncStartError,
};
pub(crate) use sync::{
    ConfiguredSyncProgressScopeSelection, InvitePackageRelayTransport, RuntimeLiveSyncDrain,
    RuntimeSyncConfig, RuntimeSyncCycleReport, RuntimeUnsentWork,
    PRODUCT_SYNC_MAX_CONCURRENT_SCOPES,
};
pub use sync::{RuntimeLiveSyncError, RuntimeSyncServicePhase, RuntimeSyncServiceStatus};
pub(crate) use sync::{SyncDemand, SyncTickRequest, SCOPED_SYNC_TIMEOUT};

pub(crate) use bootstrap::{
    AccountProviderHandle, CloudSessionRefresherHandle, IdentityAssertionSourceHandle,
    LocalStoreHandle, VaultBootstrapStoreHandle,
};
pub(crate) use runtime_authority::RuntimeSyncEnrollment;
pub(crate) use sync::space_membership_mls_artifact_transport::AuthenticatedTerminalSelfRemovalCommit;

pub use bootstrap::NativeHostHandoffLease;
pub use facets_crypto::{
    platform_notification_tag_sha256_hex, windows_hello_gesture_message_sha256, Zeroize, Zeroizing,
    RECOVERY_PHRASE_WORD_COUNT,
};

pub use runtime_capabilities::RuntimeYdocMaintenanceAccess;

pub(crate) use facets_runtime_foundation::{
    AsyncMembershipReconciliationTransport, MembershipReconciliationDrainError,
};

pub(crate) use facets_runtime_foundation::runtime_foundation::sync_authority_conversion::{
    sync_authority_from_store, validate_persisted_sync_keying_epoch_alignment,
};
