#![deny(unreachable_pub)]
#[cfg(feature = "uniffi")]
uniffi::setup_scaffolding!();
#[path = "ipc_account.rs"]
mod account;
#[path = "capture.rs"]
mod capture;
#[path = "ipc_data_backup.rs"]
mod data_backup;
#[path = "ipc_diagnostics.rs"]
mod diagnostics;
#[path = "ipc_document_files.rs"]
mod document_files;
#[path = "ipc_documents.rs"]
mod documents;
#[path = "ipc_errors.rs"]
mod errors;
#[path = "ipc_feedback.rs"]
mod feedback;
#[path = "ipc_files.rs"]
mod files;
#[path = "ipc_home_read_model.rs"]
mod home_read_model;
#[path = "ipc_host_refusals.rs"]
mod host_refusals;
#[cfg(feature = "uniffi")]
#[path = "ipc_native_scalars.rs"]
mod native_scalars;
#[path = "ipc_opaque_updates.rs"]
mod opaque_updates;
#[path = "ipc_operational_day.rs"]
mod operational_day;
#[path = "ipc_search.rs"]
mod search;
#[path = "ipc_shared_surfaces.rs"]
mod shared_surfaces;
#[path = "ipc_shell.rs"]
mod shell;
#[path = "ipc_spaces_read_model.rs"]
mod spaces_read_model;
#[path = "ipc_status.rs"]
mod status;
#[path = "ipc_upcoming_reminders.rs"]
mod upcoming_reminders;
#[cfg(feature = "specta-types")]
#[path = "wire_format.rs"]
mod wire_format;
#[path = "ipc_word_document.rs"]
mod word_document;

pub use account::{
    begin_account_bootstrap, begin_manual_verification_member_response, cancel_profile_avatar_edit,
    commit_profile_avatar, confirm_manual_verification, create_sync_link_challenge,
    delete_account_unavailable, finish_first_run_step, ipc_delete_account,
    ipc_query_account_devices, ipc_query_account_settings, ipc_query_account_storage,
    ipc_remove_account_device, ipc_set_account_setting, manual_verification_terminal_response,
    profile_avatar_edit_dismissed, profile_avatar_edit_result, query_account_status,
    query_account_status_for_runtime, recovery_phrase_confirmation_failed_result,
    recovery_phrase_flow_result, remove_profile_avatar, save_profile_registration_intent,
    sync_link_challenge_from_runtime, update_profile_name, AccountBootstrapStatusDto,
    AccountClockDto, AccountDeletionBlockingSpaceDto, AccountDeletionConfirmationDto,
    AccountDeletionDeniedReasonDto, AccountDeletionSpaceRoleDto, AccountDeletionStateDto,
    AccountDeletionStatusDto, AccountDeviceDto, AccountDeviceMutationResultDto,
    AccountDeviceRefusalDto, AccountDevicesDto, AccountHolidayRegionDto, AccountHolidaysDto,
    AccountLinkStateDto, AccountLinkStatusDto, AccountSettingDeniedReasonDto, AccountSettingDto,
    AccountSettingKeyDto, AccountSettingKindDto, AccountSettingMutationStatusDto,
    AccountSettingValueDto, AccountSettingsDto, AccountSettingsSectionDto,
    AccountSettingsStatusDto, AccountStatusDto, AccountStorageDto, AccountTimeOfDayValue,
    AccountVaultBindingStatementDto, AccountWeekdayDto, BeginManualVerificationForMemberRequestDto,
    BeginManualVerificationResponseDto, CancelProfileAvatarEditRequestDto,
    CommitProfileAvatarRequestDto, ConfirmManualVerificationRequestDto,
    ConfirmManualVerificationResponseDto, CreateSyncLinkChallengeRequestDto,
    DeleteAccountRequestDto, DeleteAccountResponseDto, DeviceRetirementReasonDto,
    FinishFirstRunStepRequestDto, FirstRunStepDto, IdentityAssertionPublicationStatusDto,
    LocalAccountSummaryDto, LockedBootstrapStateDto, ManualVerificationFlowStateDto,
    ManualVerificationFlowStatusDto, PollSyncLinkOutcomeRequestDto, PollSyncLinkOutcomeResultDto,
    ProfileAvatarCropDto, ProfileAvatarEditResultDto, ProfileAvatarEditStatusDto,
    ProfileAvatarStateDto, ProfileAvatarStatusDto, ProfileMetadataDto,
    QueryAccountDevicesRequestDto, QueryAccountSettingsRequestDto, QueryAccountStorageRequestDto,
    RecoveryPhraseConfirmationStatusDto, RecoveryPhraseFlowResultDto, RecoveryPhraseFlowStatusDto,
    RecoveryPhraseWordSlotDto, RemoveAccountDeviceRequestDto,
    SaveProfileRegistrationIntentRequestDto, SetAccountSettingRequestDto,
    SetAccountSettingResponseDto, SyncLinkChallengeDto, SyncLinkChallengeResultDto,
    SyncLinkChallengeStatusDto, SyncLinkOutcomeStatusDto, UpdateProfileNameRequestDto,
    ACCOUNT_DELETION_MUTATION_KIND,
};
pub use capture::{
    event_end_after_start_moves, preview_capture, preview_capture_with_account_settings,
    CaptureAssigneeChoiceDto, CaptureAssigneeMemberDto, CaptureCalendarEventDraftDto,
    CaptureEditableDraftDto, CaptureEditableKindDto, CaptureEditablePreviewDraftDto,
    CaptureEventEndDto, CaptureEventEndRequestDto, CaptureEventScheduleDto,
    CaptureIntentCandidateDto, CapturePreviewHost, CapturePreviewRequestDto,
    CapturePreviewResultDto, CapturePreviewWarningDto, CapturePreviewWarningSeverityDto,
    CaptureRecurrenceDto, CaptureRecurrenceExceptionDto, CaptureRecurrenceWeekdayDto,
    CaptureReminderDraftDto, CaptureReminderFrequencyDto, CaptureReminderRecurrenceDto,
    CaptureResolvableDraftDto, CaptureResolveRequestDto, CaptureResolveResponseDto,
    CaptureResolveStatusDto, CaptureResolveWarningDto, CaptureSubmitRequestDto,
    CaptureSubmitResponseDto, CaptureSubmitStatusDto, CaptureSurfaceScopeDto, CaptureTaskDraftDto,
    CaptureTaskDueDto, CaptureTaskPriorityDto, CaptureThoughtDraftDto,
    RecordCaptureSpaceRequestDto, ResolvedCaptureDraftDto, ResolvedCaptureDto,
};
pub use data_backup::{
    backup_clock_reason, cancelled_restore_response, query_cloud_data_backup_status,
    restored_cloud_response, restored_response, unavailable_restore_response,
    DataBackupCloudCreateResponseDto, DataBackupCloudCreateStateDto, DataBackupCloudStateDto,
    DataBackupCloudStatusDto, DataBackupLocalFileResponseDto, DataBackupLocalFileStatusDto,
    DataBackupRefusedGenerationDto, DataBackupRestoreResponseDto, DataBackupRestoreStatusDto,
    RestoreCloudDataBackupRequestDto,
};
pub use diagnostics::{
    DiagnosticsStatusDto, ProblemReportBundleDto, ProblemReportExportErrorDto,
    ProblemReportRequestDto, WebDiagnosticEventDto,
};
pub use document_files::{
    export_document_under_host_handoff, import_markdown_under_host_handoff, NativePathChoice,
    NativePdfPrint,
};
pub use documents::{
    create_project_document, delete_project_document, encode_project_document_frame,
    get_project_document, list_project_documents, save_document_update, save_document_update_bytes,
    ActiveProjectDocumentDto, CreateProjectDocumentResponseDto, DeleteProjectDocumentRequestDto,
    DocumentCommandStatusDto, DocumentFileStatusDto, DocumentMutationResultDto,
    DocumentSnapshotEncodingDto, ExportDocumentAttachmentDto, ExportDocumentBlockDto,
    ExportDocumentBlockKindDto, ExportDocumentContentDto, ExportDocumentListPlaceDto,
    ExportDocumentRenditionDto, ExportDocumentRequestDto, ExportDocumentResponseDto,
    ExportDocumentRunDto, ImportDocumentMarkdownResponseDto, ProjectDocumentScopeDto,
    ProjectDocumentSummaryDto, QueryProjectDocumentRequestDto, QueryProjectDocumentResponseDto,
    QueryProjectDocumentsRequestDto, QueryProjectDocumentsResponseDto,
    SaveDocumentUpdateRequestDto,
};
pub use errors::{error_from_runtime_store, OpaqueStoreErrorDto};
pub use feedback::{FeedbackKindDto, FeedbackSendRequestDto, FeedbackSendResultDto};
pub use files::{
    associate_file_with_project, create_file_folder, delete_file, embed_file, embed_native_files,
    export_file, materialize_file, move_file_node, move_file_node_to_trash, open_externally,
    prepare_delete, preview_decision, query_file_embeds, query_file_tree, query_project_files,
    query_space_files, remove_file_from_project, rename_file_node, request_project_file_upload,
    request_project_file_upload_from_local_bridge_path,
    request_project_file_upload_from_native_picked_path,
    request_space_file_upload_from_native_picked_path, restore_file_node_from_trash,
    withdraw_upload, AssociateFileWithProjectRequestDto, CreateFileFolderRequestDto,
    EmbedFileRequestDto, EmbedFileResponseDto, EmbedFileSourceDto, EmbedNativeFilesRequestDto,
    EmbedNativeFilesResponseDto, EmbedNativeFilesSourceDto, FileEmbedAvailabilityDto,
    FileEmbedDisplayDto, FileEmbedDto, FileEmbedLocalImageDto, FileEmbedOpenActionDto,
    FileEmbedOriginalDto, FileEmbedPreviewSizeDto, FileTreeFolderLinkDto,
    FileTreeMutationResponseDto, FileTreeNodeKindDto, FileTreeNodeSummaryDto,
    FileTreeProjectionDto, FilesActionResultDto, FilesActionStatusDto,
    FilesDeleteConfirmationAssociatedProjectDto, FilesDeleteConfirmationDocumentDto,
    FilesDeleteConfirmationSummaryDto, FilesDeleteRequestDto, FilesDeleteResponseDto,
    FilesExportRequestDto, FilesExportResponseDto, FilesFileActionDto, FilesFileIdentityDto,
    FilesManifestAssociatedProjectDto, FilesManifestMaterializationStateDto,
    FilesManifestSummaryDto, FilesMaterializeRequestDto, FilesMaterializeResponseDto,
    FilesOpenExternallyRequestDto, FilesOpenExternallyResponseDto, FilesPreviewDecisionRequestDto,
    FilesPreviewDecisionResponseDto, FilesPreviewDispositionDto, FilesUploadStateDto,
    FilesWithdrawUploadRequestDto, MoveFileNodeRequestDto, MoveFileNodeToTrashRequestDto,
    PrepareDeleteRequestDto, PrepareDeleteResponseDto, QueryFileEmbedsRequestDto,
    QueryFileEmbedsResponseDto, QueryFileTreeRequestDto, QueryFileTreeResponseDto,
    QueryProjectFilesRequestDto, QueryProjectFilesResponseDto, QuerySpaceFilesRequestDto,
    QuerySpaceFilesResponseDto, RemoveFileFromProjectRequestDto, RenameFileNodeRequestDto,
    RequestProjectFileUploadRequestDto, RequestProjectFileUploadResponseDto,
    RequestSpaceFileUploadRequestDto, RequestSpaceFileUploadResponseDto,
    RestoreFileNodeFromTrashRequestDto,
};
pub use files::{
    copy_file_share_link, create_file_share_link, file_share_links, revoke_file_share_link,
    CreateFileShareLinkRequestDto, FileShareAccessDto, FileShareLinkDto, FileShareLinkRequestDto,
    FileShareLinkRevokeResponseDto, FileShareLinkUnavailableReasonDto, FileShareLinkUrlResponseDto,
    FileShareLinksRequestDto, FileShareLinksResponseDto,
};
pub use home_read_model::{
    query_home_read_model, HomeReadModelNotificationDto, HomeReadModelNotificationReasonDto,
    HomeReadModelNotificationScopeDto, HomeReadModelNotificationSummaryDto,
    HomeReadModelNotificationTargetDto, QueryHomeReadModelRequestDto,
    QueryHomeReadModelResponseDto, QuickThoughtDto,
};
pub use host_refusals::{
    AcceptSpaceInviteUnavailableReasonDto, BackgroundUnavailableReasonDto,
    CapturePreviewUnavailableReasonDto, DataBackupUnavailableReasonDto,
    DeliveredInviteDiscoveryUnavailableReasonDto, DocumentFileUnavailableReasonDto,
    FilesUnavailableReasonDto, HostRefusalReason, InviteVerificationUnavailableReasonDto,
    ManualVerificationUnavailableReasonDto, OpenSpaceBillingUnavailableReasonDto,
    ProfileAvatarUnavailableReasonDto, ProfileLockUnavailableReasonDto,
    RecoveryPhraseUnavailableReasonDto, RefusalDispositionDto, RelayUnavailableReasonDto,
    SpaceRefusalReasonDto, SyncHistoryStopReasonDto, SyncLinkUnavailableReasonDto,
};
pub use opaque_updates::HostMutationGenerationDto;
pub use operational_day::{
    load_space_operational_day, SpaceOperationalDateDto, SpaceOperationalDayItemDto,
    SpaceOperationalDayItemKindDto, SpaceOperationalDayRangeDto, SpaceOperationalDayRequestDto,
    SpaceOperationalDaysDto, SpaceOperationalItemStateDto, SpaceOperationalRelativeDayDto,
};
pub use search::{
    query_search, QuerySearchContextDto, QuerySearchRequestDto, QuerySearchResponseDto,
    SearchResultDto, SearchResultSnippetDto, SearchResultSnippetRangeDto, SearchResultTargetDto,
};
pub use shared_surfaces::{
    apply_reminder_alert_action, apply_space_operational_mutation,
    apply_space_operational_mutation_for_local_bridge, load_space_operational_surfaces,
    space_operational_mutation_unavailable, ApplySpaceOperationalMutationRequestDto,
    QuerySpaceOperationalSurfacesRequestDto, QuerySpaceOperationalSurfacesResponseDto,
    ReminderAlertActionDto, ReminderAlertActionRequestDto, ReminderSnoozeDto,
    SpaceOperationalAssigneeDto, SpaceOperationalEventDto, SpaceOperationalEventScheduleDto,
    SpaceOperationalMutationDto, SpaceOperationalMutationRefusalDto, SpaceOperationalRecordsDto,
    SpaceOperationalReminderDto, SpaceOperationalReminderLifecycleDto,
    SpaceOperationalReminderScheduleDto, SpaceOperationalSurfaceCommandStatusDto,
    SpaceOperationalSurfaceDto, SpaceOperationalSurfaceMutationResultDto, SpaceOperationalTaskDto,
    SpaceOperationalTaskStateDto, SpaceOperationalTaskStatusDto,
};
pub use shell::{
    capture_apply_outcome_unknown_response, capture_apply_response_invalid_response,
    capture_shell_surface_unavailable_response, dismiss_shell_quick_thought,
    mark_shell_notification_read, query_shell_profile, record_capture_space, resolve_capture,
    submit_capture, submit_capture_for_local_bridge, DismissShellQuickThoughtRequestDto,
    LegalPageKindDto, MarkShellNotificationReadRequestDto, NotificationSoundDto,
    NotificationSoundSaveRequestDto, QueryShellProfileRequestDto, QueryShellProfileResponseDto,
    ShellMutationResultDto, ShellMutationStatusDto, ShellProfileDto, ShellStateMutationEnvelopeDto,
};
pub use spaces_read_model::{
    accept_space_invite, accept_space_invite_for_local_bridge,
    cli_grant_stale_membership_mutation_result, create_project, create_space,
    create_space_for_local_bridge, delete_project, delete_space_error_result,
    execute_invite_mutation, execute_membership_mutation, execute_membership_work,
    existing_approve_space_member_return_result, existing_delete_space_result,
    existing_invite_result, existing_remove_space_member_result,
    existing_retry_membership_action_result, existing_update_space_member_role_result,
    forget_space, ipc_approve_space_member_return,
    ipc_approve_space_member_return_for_local_bridge, ipc_cancel_space_invite, ipc_delete_space,
    ipc_invite_space_member, ipc_query_own_member_return_requests,
    ipc_query_space_member_return_requests, ipc_remove_space_member,
    ipc_remove_space_member_for_local_bridge, ipc_retry_membership_action,
    ipc_update_space_member_role, ipc_update_space_member_role_for_local_bridge,
    membership_readiness_transition_diagnostic, membership_retry_action_space_id, open_space,
    publish_membership_work, query_pending_space_invites, query_space_detail, query_space_storage,
    query_spaces_read_model, reorder_projects, sync_service_unavailable_membership_mutation_result,
    unavailable_space_deletion_result, AcceptSpaceInviteAdmissionDto, AcceptSpaceInviteRequestDto,
    AcceptSpaceInviteResponseDto, AcceptSpaceInviteStatusDto, AccountBillingPageDto,
    ApproveSpaceMemberReturnRequestDto, CancelSpaceInviteRequestDto,
    CreateProjectPresentationDefaultsDto, CreateProjectRequestDto, CreateProjectResponseDto,
    CreateSpacePresentationDefaultsDto, CreateSpaceRequestDto, CreateSpaceResponseDto,
    DeleteProjectRequestDto, DeleteSpaceRequestDto, DeliveredInviteDiscoveryDto,
    DeliveredInviteDiscoveryPackageDto, DeliveredInviteDiscoveryPackageStateDto,
    DeliveredInviteDiscoveryStatusDto, ForgetSpaceRequestDto, InviteSpaceMemberRequestDto,
    MembershipMutationHost, OpenAccountBillingRequestDto, OpenSpaceBillingRequestDto,
    OpenSpaceBillingResponseDto, OpenSpaceBillingStatusDto, OpenSpaceRequestDto,
    OwnMemberReturnRequestDto, OwnMemberReturnRequestStateDto, PendingMemberReturnRequestDto,
    QueryOwnMemberReturnRequestsRequestDto, QueryOwnMemberReturnRequestsResponseDto,
    QueryPendingSpaceInvitesRequestDto, QueryPendingSpaceInvitesResponseDto,
    QuerySpaceDetailRequestDto, QuerySpaceMemberReturnRequestsRequestDto,
    QuerySpaceMemberReturnRequestsResponseDto, QuerySpaceStorageRequestDto,
    QuerySpaceStorageResponseDto, QuerySpacesReadModelResponseDto,
    RecipientClaimedInviteProcessingDto, RecipientClaimedInviteProcessingStateDto,
    RecipientInviteStateDto, RecipientPendingSpaceInviteDto, RemoveSpaceMemberRequestDto,
    ReorderSpaceProjectsRequestDto, RetryMembershipActionRequestDto,
    SpaceAdmissionBlockedReasonDto, SpaceAdmissionStateDto, SpaceBillingFreezeReasonDto,
    SpaceBillingManagementUnavailableReasonDto, SpaceBillingNoticeDto, SpaceBillingStateDto,
    SpaceDetailReadModelDto, SpaceInviteDeliveryDto, SpaceInviteRoleDto,
    SpaceMembershipMutationResultDto, SpaceMembershipMutationStatusDto, SpaceMembershipRoleDto,
    SpaceProjectMutationResponseDto, SpaceProjectMutationStatusDto, SpaceStandingDto,
    SpaceStoragePoolDto, SpaceStorageSummaryDto, SpaceStorageUnavailableReasonDto, SpaceToneDto,
    SpacesReadModelAdmissionStatusDto, SpacesReadModelBillingStatusDto,
    SpacesReadModelInvitePolicyDto, SpacesReadModelLifecycleStatusDto, SpacesReadModelMemberDto,
    SpacesReadModelOpenInviteDto, SpacesReadModelProjectDto, SpacesReadModelSpaceDto,
    UpdateSpaceMemberRoleRequestDto,
};
pub use status::{
    app_runtime_updated_event, background_status_from_runtime, command_from_report,
    current_app_runtime_generation, query_app_runtime_snapshot, query_app_runtime_surface_patch,
    relay_status_from_runtime, status_from_runtime, sync_activity_from_runtime,
    sync_status_from_runtime, unavailable_command, vault_recover_bootstrap,
    AppRuntimeDegradedSurfaceDto, AppRuntimeSnapshotDto, AppRuntimeSurfaceDto,
    AppRuntimeSurfaceSnapshotDto, AppRuntimeUnavailableReasonDto, AppRuntimeUpdatedEventDto,
    BackendCommandDto, BackendCommandStatusDto, BackendStateDto, BackendStatusDto,
    BackgroundContinuityStateDto, BackgroundKernelModeDto, BackgroundServicesStatusDto,
    BackgroundStatusDto, HostMaterialStateDto, LocalReminderStateDto, LocalStoreStateDto,
    LocalStoreStatusDto, RelayReadinessDto, RelayReadinessStateDto, SyncActivityDto,
    SyncActivityItemDto, SyncServicePhaseDto, SyncStateDto, SyncStatusDto, UnsentWorkCountsDto,
    UpdateDeadlineDto,
};
pub use upcoming_reminders::{
    alert_clock, alert_not_applied, alert_response, notice_alert, query_upcoming_reminders,
    AlertActionDto, AlertCategoryDto, AlertResponseDto, NoticeAlert, NoticeWords,
    QueryUpcomingRemindersResponseDto, UpcomingReminderDto,
};
#[cfg(feature = "specta-types")]
pub use wire_format::{IpcWireFormat, YdocStateBytes};

pub(crate) use facets_runtime::unix_ms_to_iso;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
