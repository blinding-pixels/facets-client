use facets_ipc::{CapturePreviewUnavailableReasonDto, RecoveryPhraseUnavailableReasonDto};
use std::{
    fs,
    path::{Path, PathBuf},
};

use facets_ipc::{DataBackupUnavailableReasonDto, DocumentFileUnavailableReasonDto, IpcWireFormat};

use facets_ipc::{
    AcceptSpaceInviteRequestDto, AcceptSpaceInviteResponseDto, AcceptSpaceInviteStatusDto,
    AccountBillingPageDto, AccountClockDto, AccountDeletionBlockingSpaceDto,
    AccountDeletionConfirmationDto, AccountDeletionDeniedReasonDto, AccountDeletionSpaceRoleDto,
    AccountDeletionStateDto, AccountDeletionStatusDto, AccountDeviceDto,
    AccountDeviceMutationResultDto, AccountDeviceRefusalDto, AccountDevicesDto,
    AccountHolidayRegionDto, AccountHolidaysDto, AccountSettingDeniedReasonDto, AccountSettingDto,
    AccountSettingKeyDto, AccountSettingKindDto, AccountSettingMutationStatusDto,
    AccountSettingValueDto, AccountSettingsDto, AccountSettingsSectionDto,
    AccountSettingsStatusDto, AccountStorageDto, AccountWeekdayDto, CancelSpaceInviteRequestDto,
    CreateProjectPresentationDefaultsDto, CreateProjectRequestDto, CreateProjectResponseDto,
    CreateSpacePresentationDefaultsDto, CreateSpaceRequestDto, CreateSpaceResponseDto,
    DeleteAccountRequestDto, DeleteAccountResponseDto, DeleteProjectRequestDto,
    DeleteSpaceRequestDto, DeliveredInviteDiscoveryDto, DeliveredInviteDiscoveryPackageDto,
    DeliveredInviteDiscoveryPackageStateDto, DeliveredInviteDiscoveryStatusDto,
    ForgetSpaceRequestDto, InviteSpaceMemberRequestDto, OpenAccountBillingRequestDto,
    OpenSpaceBillingRequestDto, OpenSpaceBillingResponseDto, OpenSpaceBillingStatusDto,
    OpenSpaceBillingUnavailableReasonDto, OpenSpaceRequestDto, QueryAccountDevicesRequestDto,
    QueryAccountSettingsRequestDto, QueryAccountStorageRequestDto,
    QueryPendingSpaceInvitesRequestDto, QueryPendingSpaceInvitesResponseDto,
    QuerySpaceDetailRequestDto, QuerySpaceStorageRequestDto, QuerySpaceStorageResponseDto,
    QuerySpacesReadModelResponseDto, RecipientClaimedInviteProcessingDto,
    RecipientClaimedInviteProcessingStateDto, RecipientPendingSpaceInviteDto,
    RemoveAccountDeviceRequestDto, RemoveSpaceMemberRequestDto, ReorderSpaceProjectsRequestDto,
    RetryMembershipActionRequestDto, SetAccountSettingRequestDto, SetAccountSettingResponseDto,
    SpaceAdmissionBlockedReasonDto, SpaceAdmissionStateDto, SpaceBillingFreezeReasonDto,
    SpaceBillingManagementUnavailableReasonDto, SpaceBillingStateDto, SpaceDetailReadModelDto,
    SpaceInviteRoleDto, SpaceMembershipMutationResultDto, SpaceMembershipMutationStatusDto,
    SpaceMembershipRoleDto, SpaceProjectMutationResponseDto, SpaceProjectMutationStatusDto,
    SpaceStoragePoolDto, SpaceStorageSummaryDto, SpaceStorageUnavailableReasonDto, SpaceToneDto,
    SpacesReadModelAdmissionStatusDto, SpacesReadModelBillingStatusDto,
    SpacesReadModelInvitePolicyDto, SpacesReadModelLifecycleStatusDto, SpacesReadModelMemberDto,
    SpacesReadModelProjectDto, SpacesReadModelSpaceDto, UpdateSpaceMemberRoleRequestDto,
};
use facets_ipc::{
    AcceptSpaceInviteUnavailableReasonDto, BackgroundUnavailableReasonDto,
    DeliveredInviteDiscoveryUnavailableReasonDto, HostRefusalReason,
    InviteVerificationUnavailableReasonDto, ManualVerificationUnavailableReasonDto,
    ProfileAvatarUnavailableReasonDto, ProfileLockUnavailableReasonDto, RefusalDispositionDto,
    RelayUnavailableReasonDto, SpaceRefusalReasonDto, SyncHistoryStopReasonDto,
};
use facets_ipc::{
    AccountBootstrapStatusDto, AccountLinkStatusDto, AccountStatusDto,
    AccountVaultBindingStatementDto, BeginManualVerificationForMemberRequestDto,
    BeginManualVerificationResponseDto, CancelProfileAvatarEditRequestDto,
    CommitProfileAvatarRequestDto, ConfirmManualVerificationRequestDto,
    ConfirmManualVerificationResponseDto, CreateSyncLinkChallengeRequestDto,
    FinishFirstRunStepRequestDto, FirstRunStepDto, IdentityAssertionPublicationStatusDto,
    LocalAccountSummaryDto, ManualVerificationFlowStatusDto, PollSyncLinkOutcomeRequestDto,
    PollSyncLinkOutcomeResultDto, ProfileAvatarCropDto, ProfileAvatarEditResultDto,
    ProfileAvatarEditStatusDto, ProfileAvatarStateDto, ProfileAvatarStatusDto, ProfileMetadataDto,
    RecoveryPhraseConfirmationStatusDto, RecoveryPhraseFlowResultDto, RecoveryPhraseWordSlotDto,
    SaveProfileRegistrationIntentRequestDto, SyncLinkChallengeDto, SyncLinkChallengeResultDto,
    SyncLinkUnavailableReasonDto, UpdateProfileNameRequestDto,
};
use facets_ipc::{
    ActiveProjectDocumentDto, AppRuntimeDegradedSurfaceDto, AppRuntimeSnapshotDto,
    AppRuntimeSurfaceDto, AppRuntimeSurfaceSnapshotDto, AppRuntimeUnavailableReasonDto,
    AppRuntimeUpdatedEventDto, AssociateFileWithProjectRequestDto, CaptureCalendarEventDraftDto,
    CaptureEditableDraftDto, CaptureEditableKindDto, CaptureEditablePreviewDraftDto,
    CaptureEventEndDto, CaptureEventEndRequestDto, CaptureEventScheduleDto,
    CaptureIntentCandidateDto, CapturePreviewRequestDto, CapturePreviewResultDto,
    CapturePreviewWarningDto, CapturePreviewWarningSeverityDto, CaptureRecurrenceDto,
    CaptureRecurrenceExceptionDto, CaptureRecurrenceWeekdayDto, CaptureReminderDraftDto,
    CaptureReminderFrequencyDto, CaptureReminderRecurrenceDto, CaptureResolvableDraftDto,
    CaptureResolveRequestDto, CaptureResolveResponseDto, CaptureResolveStatusDto,
    CaptureSubmitRequestDto, CaptureSubmitResponseDto, CaptureSubmitStatusDto,
    CaptureSurfaceScopeDto, CaptureTaskDraftDto, CaptureTaskDueDto, CaptureTaskPriorityDto,
    CaptureThoughtDraftDto, CreateFileFolderRequestDto, CreateProjectDocumentResponseDto,
    DeleteProjectDocumentRequestDto, DocumentCommandStatusDto, DocumentMutationResultDto,
    DocumentSnapshotEncodingDto, EmbedFileRequestDto, EmbedFileResponseDto, EmbedFileSourceDto,
    EmbedNativeFilesRequestDto, EmbedNativeFilesResponseDto, EmbedNativeFilesSourceDto,
    FileEmbedAvailabilityDto, FileEmbedDisplayDto, FileEmbedDto, FileEmbedLocalImageDto,
    FileEmbedOpenActionDto, FileEmbedOriginalDto, FileEmbedPreviewSizeDto, FileTreeFolderLinkDto,
    FileTreeMutationResponseDto, FileTreeNodeKindDto, FileTreeNodeSummaryDto,
    FileTreeProjectionDto, FilesActionResultDto, FilesActionStatusDto,
    FilesDeleteConfirmationAssociatedProjectDto, FilesDeleteConfirmationDocumentDto,
    FilesDeleteConfirmationSummaryDto, FilesDeleteRequestDto, FilesFileIdentityDto,
    FilesManifestAssociatedProjectDto, FilesManifestMaterializationStateDto,
    FilesManifestSummaryDto, FilesMaterializeResponseDto, FilesPreviewDecisionResponseDto,
    FilesPreviewDispositionDto, FilesUnavailableReasonDto, FilesUploadStateDto,
    HomeReadModelNotificationDto, HomeReadModelNotificationReasonDto,
    HomeReadModelNotificationScopeDto, MoveFileNodeRequestDto, MoveFileNodeToTrashRequestDto,
    PrepareDeleteRequestDto, PrepareDeleteResponseDto, ProjectDocumentScopeDto,
    ProjectDocumentSummaryDto, QueryFileEmbedsRequestDto, QueryFileEmbedsResponseDto,
    QueryFileTreeRequestDto, QueryFileTreeResponseDto, QueryHomeReadModelRequestDto,
    QueryHomeReadModelResponseDto, QueryProjectDocumentRequestDto, QueryProjectDocumentResponseDto,
    QueryProjectDocumentsRequestDto, QueryProjectDocumentsResponseDto, QueryProjectFilesRequestDto,
    QueryProjectFilesResponseDto, QuerySpaceFilesRequestDto,
    QuerySpaceOperationalSurfacesRequestDto, QuerySpaceOperationalSurfacesResponseDto,
    RecordCaptureSpaceRequestDto, RenameFileNodeRequestDto, RequestProjectFileUploadRequestDto,
    RequestProjectFileUploadResponseDto, RequestSpaceFileUploadRequestDto, ResolvedCaptureDraftDto,
    ResolvedCaptureDto, RestoreFileNodeFromTrashRequestDto, SaveDocumentUpdateRequestDto,
    SpaceOperationalSurfaceCommandStatusDto, SpaceOperationalSurfaceDto,
    SpaceOperationalSurfaceMutationResultDto,
};
use facets_ipc::{
    ApplySpaceOperationalMutationRequestDto, ReminderAlertActionDto, ReminderAlertActionRequestDto,
    ReminderSnoozeDto, SpaceOperationalEventDto, SpaceOperationalEventScheduleDto,
    SpaceOperationalMutationDto, SpaceOperationalMutationRefusalDto, SpaceOperationalRecordsDto,
    SpaceOperationalReminderDto, SpaceOperationalReminderLifecycleDto,
    SpaceOperationalReminderScheduleDto, SpaceOperationalTaskDto, SpaceOperationalTaskStateDto,
    SpaceOperationalTaskStatusDto,
};
use facets_ipc::{
    ApproveSpaceMemberReturnRequestDto, OwnMemberReturnRequestDto, PendingMemberReturnRequestDto,
    QueryOwnMemberReturnRequestsRequestDto, QueryOwnMemberReturnRequestsResponseDto,
    QuerySpaceMemberReturnRequestsRequestDto, QuerySpaceMemberReturnRequestsResponseDto,
};
use facets_ipc::{
    BackendCommandDto, BackendCommandStatusDto, BackendStateDto, BackendStatusDto,
    BackgroundContinuityStateDto, BackgroundKernelModeDto, BackgroundServicesStatusDto,
    BackgroundStatusDto, HostMaterialStateDto, LocalReminderStateDto, LocalStoreStateDto,
    LocalStoreStatusDto, RelayReadinessDto, RelayReadinessStateDto, SyncActivityDto,
    SyncActivityItemDto, SyncServicePhaseDto, SyncStateDto, SyncStatusDto,
};
use facets_ipc::{
    DismissShellQuickThoughtRequestDto, LegalPageKindDto, MarkShellNotificationReadRequestDto,
    NotificationSoundDto, NotificationSoundSaveRequestDto, QuerySearchContextDto,
    QuerySearchRequestDto, QuerySearchResponseDto, QueryShellProfileRequestDto,
    QueryShellProfileResponseDto, SearchResultDto, SearchResultSnippetDto,
    SearchResultSnippetRangeDto, SearchResultTargetDto, ShellMutationResultDto,
    ShellMutationStatusDto, ShellProfileDto, ShellStateMutationEnvelopeDto,
};
use facets_ipc::{HostMutationGenerationDto, OpaqueStoreErrorDto};
use specta::Types;
use specta_typescript::{Exporter, Typescript};

struct Family {
    name: &'static str,
    output: &'static str,
    register: fn(&mut Types),
    dispositions: fn() -> String,
}

fn no_dispositions() -> String {
    String::new()
}

fn disposition_table<R: HostRefusalReason>(constant: &str, reason_type: &str) -> String {
    let rows = R::ALL
        .iter()
        .map(|reason| {
            format!(
                "\t\"{}\": \"{}\",\n",
                reason.as_str(),
                reason.disposition().as_str()
            )
        })
        .collect::<String>();
    format!(
        "\nexport const {constant}: Record<{reason_type}, RefusalDispositionDto> = {{\n{rows}}};\n"
    )
}

fn host_refusal_dispositions() -> String {
    [
        disposition_table::<ProfileLockUnavailableReasonDto>(
            "profileLockUnavailableReasonDispositions",
            "ProfileLockUnavailableReasonDto",
        ),
        disposition_table::<ProfileAvatarUnavailableReasonDto>(
            "profileAvatarUnavailableReasonDispositions",
            "ProfileAvatarUnavailableReasonDto",
        ),
        disposition_table::<ManualVerificationUnavailableReasonDto>(
            "manualVerificationUnavailableReasonDispositions",
            "ManualVerificationUnavailableReasonDto",
        ),
        disposition_table::<RecoveryPhraseUnavailableReasonDto>(
            "recoveryPhraseUnavailableReasonDispositions",
            "RecoveryPhraseUnavailableReasonDto",
        ),
        disposition_table::<CapturePreviewUnavailableReasonDto>(
            "capturePreviewUnavailableReasonDispositions",
            "CapturePreviewUnavailableReasonDto",
        ),
        disposition_table::<DataBackupUnavailableReasonDto>(
            "dataBackupUnavailableReasonDispositions",
            "DataBackupUnavailableReasonDto",
        ),
        disposition_table::<SpaceRefusalReasonDto>(
            "spaceRefusalReasonDispositions",
            "SpaceRefusalReasonDto",
        ),
        disposition_table::<FilesUnavailableReasonDto>(
            "filesUnavailableReasonDispositions",
            "FilesUnavailableReasonDto",
        ),
        disposition_table::<BackgroundUnavailableReasonDto>(
            "backgroundUnavailableReasonDispositions",
            "BackgroundUnavailableReasonDto",
        ),
        disposition_table::<RelayUnavailableReasonDto>(
            "relayUnavailableReasonDispositions",
            "RelayUnavailableReasonDto",
        ),
        disposition_table::<SyncHistoryStopReasonDto>(
            "syncHistoryStopReasonDispositions",
            "SyncHistoryStopReasonDto",
        ),
        disposition_table::<InviteVerificationUnavailableReasonDto>(
            "inviteVerificationUnavailableReasonDispositions",
            "InviteVerificationUnavailableReasonDto",
        ),
        disposition_table::<AcceptSpaceInviteUnavailableReasonDto>(
            "acceptSpaceInviteUnavailableReasonDispositions",
            "AcceptSpaceInviteUnavailableReasonDto",
        ),
        disposition_table::<DeliveredInviteDiscoveryUnavailableReasonDto>(
            "deliveredInviteDiscoveryUnavailableReasonDispositions",
            "DeliveredInviteDiscoveryUnavailableReasonDto",
        ),
        disposition_table::<SyncLinkUnavailableReasonDto>(
            "syncLinkUnavailableReasonDispositions",
            "SyncLinkUnavailableReasonDto",
        ),
        disposition_table::<AccountSettingDeniedReasonDto>(
            "accountSettingDeniedReasonDispositions",
            "AccountSettingDeniedReasonDto",
        ),
        disposition_table::<OpenSpaceBillingUnavailableReasonDto>(
            "openSpaceBillingUnavailableReasonDispositions",
            "OpenSpaceBillingUnavailableReasonDto",
        ),
        disposition_table::<DocumentFileUnavailableReasonDto>(
            "documentFileUnavailableReasonDispositions",
            "DocumentFileUnavailableReasonDto",
        ),
    ]
    .concat()
}

fn register_host_refusals(types: &mut Types) {
    types
        .register_mut::<DataBackupUnavailableReasonDto>()
        .register_mut::<RefusalDispositionDto>()
        .register_mut::<ProfileAvatarUnavailableReasonDto>()
        .register_mut::<ProfileLockUnavailableReasonDto>()
        .register_mut::<ManualVerificationUnavailableReasonDto>()
        .register_mut::<RecoveryPhraseUnavailableReasonDto>()
        .register_mut::<CapturePreviewUnavailableReasonDto>()
        .register_mut::<SpaceRefusalReasonDto>()
        .register_mut::<FilesUnavailableReasonDto>()
        .register_mut::<BackgroundUnavailableReasonDto>()
        .register_mut::<RelayUnavailableReasonDto>()
        .register_mut::<SyncHistoryStopReasonDto>()
        .register_mut::<InviteVerificationUnavailableReasonDto>()
        .register_mut::<AcceptSpaceInviteUnavailableReasonDto>()
        .register_mut::<DeliveredInviteDiscoveryUnavailableReasonDto>()
        .register_mut::<SyncLinkUnavailableReasonDto>()
        .register_mut::<AccountSettingDeniedReasonDto>()
        .register_mut::<OpenSpaceBillingUnavailableReasonDto>()
        .register_mut::<DocumentFileUnavailableReasonDto>();
}

fn register_documents(types: &mut Types) {
    types
        .register_mut::<QueryProjectDocumentsRequestDto>()
        .register_mut::<ProjectDocumentScopeDto>()
        .register_mut::<ProjectDocumentSummaryDto>()
        .register_mut::<QueryProjectDocumentsResponseDto>()
        .register_mut::<CreateProjectDocumentResponseDto>()
        .register_mut::<ActiveProjectDocumentDto>()
        .register_mut::<QueryProjectDocumentRequestDto>()
        .register_mut::<QueryProjectDocumentResponseDto>()
        .register_mut::<SaveDocumentUpdateRequestDto>()
        .register_mut::<DeleteProjectDocumentRequestDto>()
        .register_mut::<DocumentCommandStatusDto>()
        .register_mut::<DocumentMutationResultDto>()
        .register_mut::<DocumentSnapshotEncodingDto>();
}

fn register_files(types: &mut Types) {
    types
        .register_mut::<facets_ipc::FileShareAccessDto>()
        .register_mut::<facets_ipc::FileShareLinkUnavailableReasonDto>()
        .register_mut::<facets_ipc::CreateFileShareLinkRequestDto>()
        .register_mut::<facets_ipc::FileShareLinkUrlResponseDto>()
        .register_mut::<facets_ipc::FileShareLinksRequestDto>()
        .register_mut::<facets_ipc::FileShareLinkDto>()
        .register_mut::<facets_ipc::FileShareLinksResponseDto>()
        .register_mut::<facets_ipc::FileShareLinkRequestDto>()
        .register_mut::<facets_ipc::FileShareLinkRevokeResponseDto>()
        .register_mut::<FilesFileIdentityDto>()
        .register_mut::<QueryProjectFilesRequestDto>()
        .register_mut::<QuerySpaceFilesRequestDto>()
        .register_mut::<FilesManifestMaterializationStateDto>()
        .register_mut::<FilesManifestSummaryDto>()
        .register_mut::<FilesManifestAssociatedProjectDto>()
        .register_mut::<QueryProjectFilesResponseDto>()
        .register_mut::<QueryFileTreeRequestDto>()
        .register_mut::<FileTreeNodeKindDto>()
        .register_mut::<FileTreeNodeSummaryDto>()
        .register_mut::<FileTreeFolderLinkDto>()
        .register_mut::<FileEmbedAvailabilityDto>()
        .register_mut::<FileEmbedOriginalDto>()
        .register_mut::<FileEmbedOpenActionDto>()
        .register_mut::<FileEmbedLocalImageDto>()
        .register_mut::<FileEmbedPreviewSizeDto>()
        .register_mut::<FileEmbedDisplayDto>()
        .register_mut::<FileEmbedDto>()
        .register_mut::<QueryFileEmbedsRequestDto>()
        .register_mut::<QueryFileEmbedsResponseDto>()
        .register_mut::<EmbedFileSourceDto>()
        .register_mut::<EmbedFileRequestDto>()
        .register_mut::<EmbedFileResponseDto>()
        .register_mut::<EmbedNativeFilesSourceDto>()
        .register_mut::<EmbedNativeFilesRequestDto>()
        .register_mut::<EmbedNativeFilesResponseDto>()
        .register_mut::<FileTreeProjectionDto>()
        .register_mut::<QueryFileTreeResponseDto>()
        .register_mut::<CreateFileFolderRequestDto>()
        .register_mut::<RenameFileNodeRequestDto>()
        .register_mut::<MoveFileNodeRequestDto>()
        .register_mut::<MoveFileNodeToTrashRequestDto>()
        .register_mut::<RestoreFileNodeFromTrashRequestDto>()
        .register_mut::<FileTreeMutationResponseDto>()
        .register_mut::<RequestProjectFileUploadRequestDto>()
        .register_mut::<RequestSpaceFileUploadRequestDto>()
        .register_mut::<RequestProjectFileUploadResponseDto>()
        .register_mut::<FilesMaterializeResponseDto>()
        .register_mut::<FilesDeleteRequestDto>()
        .register_mut::<AssociateFileWithProjectRequestDto>()
        .register_mut::<PrepareDeleteRequestDto>()
        .register_mut::<FilesDeleteConfirmationAssociatedProjectDto>()
        .register_mut::<FilesDeleteConfirmationDocumentDto>()
        .register_mut::<FilesDeleteConfirmationSummaryDto>()
        .register_mut::<PrepareDeleteResponseDto>()
        .register_mut::<FilesPreviewDispositionDto>()
        .register_mut::<FilesPreviewDecisionResponseDto>()
        .register_mut::<FilesActionStatusDto>()
        .register_mut::<FilesUploadStateDto>()
        .register_mut::<FilesActionResultDto>()
        .register_mut::<FilesUnavailableReasonDto>();
}

fn register_space_operational_surface(types: &mut Types) {
    types
        .register_mut::<SpaceOperationalSurfaceCommandStatusDto>()
        .register_mut::<SpaceOperationalMutationRefusalDto>()
        .register_mut::<SpaceOperationalEventScheduleDto>()
        .register_mut::<SpaceOperationalTaskStateDto>()
        .register_mut::<SpaceOperationalTaskStatusDto>()
        .register_mut::<SpaceOperationalTaskDto>()
        .register_mut::<SpaceOperationalEventDto>()
        .register_mut::<SpaceOperationalReminderScheduleDto>()
        .register_mut::<SpaceOperationalReminderLifecycleDto>()
        .register_mut::<SpaceOperationalReminderDto>()
        .register_mut::<SpaceOperationalRecordsDto>()
        .register_mut::<QuerySpaceOperationalSurfacesRequestDto>()
        .register_mut::<SpaceOperationalSurfaceDto>()
        .register_mut::<QuerySpaceOperationalSurfacesResponseDto>()
        .register_mut::<ReminderSnoozeDto>()
        .register_mut::<SpaceOperationalMutationDto>()
        .register_mut::<ApplySpaceOperationalMutationRequestDto>()
        .register_mut::<ReminderAlertActionDto>()
        .register_mut::<ReminderAlertActionRequestDto>()
        .register_mut::<SpaceOperationalSurfaceMutationResultDto>();
}

fn register_home_read_model(types: &mut Types) {
    types
        .register_mut::<HomeReadModelNotificationScopeDto>()
        .register_mut::<HomeReadModelNotificationDto>()
        .register_mut::<HomeReadModelNotificationReasonDto>()
        .register_mut::<QueryHomeReadModelRequestDto>()
        .register_mut::<QueryHomeReadModelResponseDto>();
}

fn register_spaces_read_model(types: &mut Types) {
    types
        .register_mut::<SpacesReadModelSpaceDto>()
        .register_mut::<SpaceMembershipRoleDto>()
        .register_mut::<SpaceInviteRoleDto>()
        .register_mut::<SpaceToneDto>()
        .register_mut::<SpacesReadModelBillingStatusDto>()
        .register_mut::<QuerySpaceStorageRequestDto>()
        .register_mut::<QuerySpaceStorageResponseDto>()
        .register_mut::<SpaceStoragePoolDto>()
        .register_mut::<SpaceStorageSummaryDto>()
        .register_mut::<SpaceStorageUnavailableReasonDto>()
        .register_mut::<SpaceBillingStateDto>()
        .register_mut::<SpaceBillingFreezeReasonDto>()
        .register_mut::<SpacesReadModelLifecycleStatusDto>()
        .register_mut::<SpacesReadModelAdmissionStatusDto>()
        .register_mut::<SpaceAdmissionStateDto>()
        .register_mut::<SpaceAdmissionBlockedReasonDto>()
        .register_mut::<SpaceBillingManagementUnavailableReasonDto>()
        .register_mut::<SpacesReadModelProjectDto>()
        .register_mut::<SpacesReadModelMemberDto>()
        .register_mut::<SpacesReadModelInvitePolicyDto>()
        .register_mut::<QuerySpacesReadModelResponseDto>()
        .register_mut::<QuerySpaceDetailRequestDto>()
        .register_mut::<SpaceDetailReadModelDto>()
        .register_mut::<QueryPendingSpaceInvitesRequestDto>()
        .register_mut::<RecipientPendingSpaceInviteDto>()
        .register_mut::<RecipientClaimedInviteProcessingStateDto>()
        .register_mut::<RecipientClaimedInviteProcessingDto>()
        .register_mut::<DeliveredInviteDiscoveryStatusDto>()
        .register_mut::<DeliveredInviteDiscoveryPackageStateDto>()
        .register_mut::<DeliveredInviteDiscoveryPackageDto>()
        .register_mut::<DeliveredInviteDiscoveryDto>()
        .register_mut::<QueryPendingSpaceInvitesResponseDto>()
        .register_mut::<AcceptSpaceInviteRequestDto>()
        .register_mut::<AcceptSpaceInviteResponseDto>()
        .register_mut::<AcceptSpaceInviteStatusDto>()
        .register_mut::<InviteSpaceMemberRequestDto>()
        .register_mut::<DeleteSpaceRequestDto>()
        .register_mut::<CancelSpaceInviteRequestDto>()
        .register_mut::<RemoveSpaceMemberRequestDto>()
        .register_mut::<UpdateSpaceMemberRoleRequestDto>()
        .register_mut::<RetryMembershipActionRequestDto>()
        .register_mut::<QueryOwnMemberReturnRequestsRequestDto>()
        .register_mut::<OwnMemberReturnRequestDto>()
        .register_mut::<QueryOwnMemberReturnRequestsResponseDto>()
        .register_mut::<QuerySpaceMemberReturnRequestsRequestDto>()
        .register_mut::<PendingMemberReturnRequestDto>()
        .register_mut::<QuerySpaceMemberReturnRequestsResponseDto>()
        .register_mut::<ApproveSpaceMemberReturnRequestDto>()
        .register_mut::<CreateSpacePresentationDefaultsDto>()
        .register_mut::<CreateProjectPresentationDefaultsDto>()
        .register_mut::<CreateSpaceRequestDto>()
        .register_mut::<CreateProjectRequestDto>()
        .register_mut::<ReorderSpaceProjectsRequestDto>()
        .register_mut::<DeleteProjectRequestDto>()
        .register_mut::<ForgetSpaceRequestDto>()
        .register_mut::<OpenSpaceRequestDto>()
        .register_mut::<OpenSpaceBillingRequestDto>()
        .register_mut::<OpenAccountBillingRequestDto>()
        .register_mut::<AccountBillingPageDto>()
        .register_mut::<CreateSpaceResponseDto>()
        .register_mut::<CreateProjectResponseDto>()
        .register_mut::<SpaceProjectMutationResponseDto>()
        .register_mut::<OpenSpaceBillingResponseDto>()
        .register_mut::<SpaceProjectMutationStatusDto>()
        .register_mut::<OpenSpaceBillingStatusDto>()
        .register_mut::<OpenSpaceBillingUnavailableReasonDto>()
        .register_mut::<SpaceMembershipMutationResultDto>()
        .register_mut::<SpaceMembershipMutationStatusDto>();
}

fn register_capture(types: &mut Types) {
    types
        .register_mut::<CaptureSurfaceScopeDto>()
        .register_mut::<CapturePreviewRequestDto>()
        .register_mut::<CaptureEventEndRequestDto>()
        .register_mut::<CaptureEventEndDto>()
        .register_mut::<CaptureEditableKindDto>()
        .register_mut::<CaptureIntentCandidateDto>()
        .register_mut::<CapturePreviewWarningSeverityDto>()
        .register_mut::<CapturePreviewWarningDto>()
        .register_mut::<CaptureRecurrenceExceptionDto>()
        .register_mut::<CaptureTaskPriorityDto>()
        .register_mut::<CaptureTaskDueDto>()
        .register_mut::<CaptureEventScheduleDto>()
        .register_mut::<CaptureTaskDraftDto>()
        .register_mut::<CaptureReminderFrequencyDto>()
        .register_mut::<CaptureRecurrenceWeekdayDto>()
        .register_mut::<CaptureReminderRecurrenceDto>()
        .register_mut::<CaptureRecurrenceDto>()
        .register_mut::<CaptureReminderDraftDto>()
        .register_mut::<CaptureCalendarEventDraftDto>()
        .register_mut::<CaptureThoughtDraftDto>()
        .register_mut::<CaptureEditablePreviewDraftDto>()
        .register_mut::<CapturePreviewResultDto>()
        .register_mut::<CaptureEditableDraftDto>()
        .register_mut::<CaptureSubmitRequestDto>()
        .register_mut::<CaptureSubmitStatusDto>()
        .register_mut::<CaptureSubmitResponseDto>()
        .register_mut::<CaptureResolvableDraftDto>()
        .register_mut::<CaptureResolveRequestDto>()
        .register_mut::<ResolvedCaptureDraftDto>()
        .register_mut::<ResolvedCaptureDto>()
        .register_mut::<CaptureResolveStatusDto>()
        .register_mut::<CaptureResolveResponseDto>()
        .register_mut::<RecordCaptureSpaceRequestDto>();
}

fn register_app_runtime(types: &mut Types) {
    types
        .register_mut::<AppRuntimeSurfaceDto>()
        .register_mut::<AppRuntimeUnavailableReasonDto>()
        .register_mut::<AppRuntimeDegradedSurfaceDto>()
        .register_mut::<AppRuntimeSurfaceSnapshotDto>()
        .register_mut::<AppRuntimeSnapshotDto>()
        .register_mut::<AppRuntimeUpdatedEventDto>();
}

fn register_shell_search(types: &mut Types) {
    types
        .register_mut::<LegalPageKindDto>()
        .register_mut::<NotificationSoundSaveRequestDto>()
        .register_mut::<NotificationSoundDto>()
        .register_mut::<QueryShellProfileRequestDto>()
        .register_mut::<ShellProfileDto>()
        .register_mut::<QueryShellProfileResponseDto>()
        .register_mut::<MarkShellNotificationReadRequestDto>()
        .register_mut::<DismissShellQuickThoughtRequestDto>()
        .register_mut::<ShellMutationStatusDto>()
        .register_mut::<ShellMutationResultDto>()
        .register_mut::<ShellStateMutationEnvelopeDto>()
        .register_mut::<QuerySearchRequestDto>()
        .register_mut::<QuerySearchContextDto>()
        .register_mut::<SearchResultTargetDto>()
        .register_mut::<SearchResultSnippetRangeDto>()
        .register_mut::<SearchResultSnippetDto>()
        .register_mut::<SearchResultDto>()
        .register_mut::<QuerySearchResponseDto>();
}

fn register_runtime_status(types: &mut Types) {
    types
        .register_mut::<BackendStateDto>()
        .register_mut::<BackendCommandStatusDto>()
        .register_mut::<LocalStoreStateDto>()
        .register_mut::<SyncStateDto>()
        .register_mut::<SyncServicePhaseDto>()
        .register_mut::<BackgroundKernelModeDto>()
        .register_mut::<BackgroundContinuityStateDto>()
        .register_mut::<HostMaterialStateDto>()
        .register_mut::<LocalStoreStatusDto>()
        .register_mut::<SyncStatusDto>()
        .register_mut::<SyncActivityItemDto>()
        .register_mut::<SyncActivityDto>()
        .register_mut::<BackgroundServicesStatusDto>()
        .register_mut::<BackgroundStatusDto>()
        .register_mut::<LocalReminderStateDto>()
        .register_mut::<BackendStatusDto>()
        .register_mut::<BackendCommandDto>()
        .register_mut::<RelayReadinessStateDto>()
        .register_mut::<RelayReadinessDto>();
}

fn register_account_sync_link(types: &mut Types) {
    types
        .register_mut::<AccountBootstrapStatusDto>()
        .register_mut::<ProfileAvatarStateDto>()
        .register_mut::<ProfileAvatarEditStatusDto>()
        .register_mut::<ProfileAvatarStatusDto>()
        .register_mut::<ProfileAvatarEditResultDto>()
        .register_mut::<ProfileAvatarCropDto>()
        .register_mut::<CommitProfileAvatarRequestDto>()
        .register_mut::<CancelProfileAvatarEditRequestDto>()
        .register_mut::<UpdateProfileNameRequestDto>()
        .register_mut::<FinishFirstRunStepRequestDto>()
        .register_mut::<FirstRunStepDto>()
        .register_mut::<IdentityAssertionPublicationStatusDto>()
        .register_mut::<AccountLinkStatusDto>()
        .register_mut::<LocalAccountSummaryDto>()
        .register_mut::<AccountVaultBindingStatementDto>()
        .register_mut::<RecoveryPhraseConfirmationStatusDto>()
        .register_mut::<RecoveryPhraseWordSlotDto>()
        .register_mut::<RecoveryPhraseFlowResultDto>()
        .register_mut::<SaveProfileRegistrationIntentRequestDto>()
        .register_mut::<ProfileMetadataDto>()
        .register_mut::<CreateSyncLinkChallengeRequestDto>()
        .register_mut::<SyncLinkChallengeDto>()
        .register_mut::<SyncLinkChallengeResultDto>()
        .register_mut::<PollSyncLinkOutcomeRequestDto>()
        .register_mut::<PollSyncLinkOutcomeResultDto>()
        .register_mut::<AccountStatusDto>()
        .register_mut::<BeginManualVerificationForMemberRequestDto>()
        .register_mut::<ManualVerificationFlowStatusDto>()
        .register_mut::<BeginManualVerificationResponseDto>()
        .register_mut::<ConfirmManualVerificationRequestDto>()
        .register_mut::<ConfirmManualVerificationResponseDto>();
}

fn register_account_settings(types: &mut Types) {
    types
        .register_mut::<AccountSettingKeyDto>()
        .register_mut::<AccountSettingsSectionDto>()
        .register_mut::<AccountSettingKindDto>()
        .register_mut::<AccountClockDto>()
        .register_mut::<AccountWeekdayDto>()
        .register_mut::<AccountHolidaysDto>()
        .register_mut::<AccountDeletionStatusDto>()
        .register_mut::<AccountDeletionSpaceRoleDto>()
        .register_mut::<AccountDeletionBlockingSpaceDto>()
        .register_mut::<AccountDeletionStateDto>()
        .register_mut::<AccountSettingValueDto>()
        .register_mut::<AccountSettingDto>()
        .register_mut::<AccountHolidayRegionDto>()
        .register_mut::<AccountSettingsStatusDto>()
        .register_mut::<AccountSettingsDto>()
        .register_mut::<QueryAccountSettingsRequestDto>()
        .register_mut::<SetAccountSettingRequestDto>()
        .register_mut::<AccountSettingMutationStatusDto>()
        .register_mut::<AccountSettingDeniedReasonDto>()
        .register_mut::<SetAccountSettingResponseDto>()
        .register_mut::<AccountDeletionConfirmationDto>()
        .register_mut::<AccountDeletionDeniedReasonDto>()
        .register_mut::<DeleteAccountRequestDto>()
        .register_mut::<DeleteAccountResponseDto>()
        .register_mut::<QueryAccountDevicesRequestDto>()
        .register_mut::<AccountDeviceDto>()
        .register_mut::<AccountDevicesDto>()
        .register_mut::<QueryAccountStorageRequestDto>()
        .register_mut::<AccountStorageDto>()
        .register_mut::<RemoveAccountDeviceRequestDto>()
        .register_mut::<AccountDeviceRefusalDto>()
        .register_mut::<AccountDeviceMutationResultDto>();
}

fn register_local_store_host_mutation(types: &mut Types) {
    types
        .register_mut::<OpaqueStoreErrorDto>()
        .register_mut::<HostMutationGenerationDto>();
}

fn families() -> [Family; 13] {
    [
        Family {
            name: "host-refusals",
            output: "host-refusals.ts",
            register: register_host_refusals,
            dispositions: host_refusal_dispositions,
        },
        Family {
            name: "documents",
            output: "documents.ts",
            register: register_documents,
            dispositions: no_dispositions,
        },
        Family {
            name: "files",
            output: "files.ts",
            register: register_files,
            dispositions: no_dispositions,
        },
        Family {
            name: "space-operational-surface",
            output: "space-operational-surface.ts",
            register: register_space_operational_surface,
            dispositions: no_dispositions,
        },
        Family {
            name: "home-read-model",
            output: "home-read-model.ts",
            register: register_home_read_model,
            dispositions: no_dispositions,
        },
        Family {
            name: "spaces-read-model",
            output: "spaces-read-model.ts",
            register: register_spaces_read_model,
            dispositions: no_dispositions,
        },
        Family {
            name: "capture",
            output: "capture.ts",
            register: register_capture,
            dispositions: no_dispositions,
        },
        Family {
            name: "app-runtime",
            output: "app-runtime.ts",
            register: register_app_runtime,
            dispositions: no_dispositions,
        },
        Family {
            name: "shell-search",
            output: "shell-search.ts",
            register: register_shell_search,
            dispositions: no_dispositions,
        },
        Family {
            name: "runtime-status",
            output: "runtime-status.ts",
            register: register_runtime_status,
            dispositions: no_dispositions,
        },
        Family {
            name: "account-sync-link",
            output: "account-sync-link.ts",
            register: register_account_sync_link,
            dispositions: no_dispositions,
        },
        Family {
            name: "account-settings",
            output: "account-settings.ts",
            register: register_account_settings,
            dispositions: no_dispositions,
        },
        Family {
            name: "local-store-host-mutation",
            output: "local-store-host-mutation.ts",
            register: register_local_store_host_mutation,
            dispositions: no_dispositions,
        },
    ]
}

fn generated_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/contracts/src/generated")
}

fn render(family: &Family) -> String {
    let mut types = Types::default();
    (family.register)(&mut types);
    let types_source =
        Typescript::from(Exporter::from(Typescript::default()).framework_prelude(""))
            .export(&types, IpcWireFormat::ruled())
            .unwrap_or_else(|error| panic!("generate {} bindings: {error}", family.name));
    format!("{types_source}{}", (family.dispositions)())
}

fn write_or_check(family: &Family, directory: &Path, check: bool) -> Result<(), String> {
    let output_path = directory.join(family.output);
    let generated = render(family);
    if check {
        let committed = fs::read_to_string(&output_path)
            .map_err(|error| format!("read {}: {error}", output_path.display()))?;
        if committed != generated {
            return Err(format!(
                "{} bindings are stale; run npm run ipc:types:generate",
                family.name
            ));
        }
        println!("verified {}", output_path.display());
        return Ok(());
    }

    fs::create_dir_all(directory).map_err(|error| {
        format!(
            "create generated contracts directory {}: {error}",
            directory.display()
        )
    })?;
    fs::write(&output_path, generated)
        .map_err(|error| format!("write {}: {error}", output_path.display()))?;
    println!("wrote {}", output_path.display());
    Ok(())
}

pub fn run(arguments: impl IntoIterator<Item = String>) -> Result<(), String> {
    let mut selected_family = None;
    let mut check = false;
    for argument in arguments {
        if argument == "--check" {
            check = true;
        } else if selected_family.replace(argument).is_some() {
            panic!("expected at most one family name");
        }
    }

    let families = families();
    let selected: Vec<_> = match selected_family {
        Some(name) => families
            .iter()
            .filter(|family| family.name == name)
            .collect(),
        None => families.iter().collect(),
    };
    assert!(!selected.is_empty(), "unknown IPC binding family");
    let directory = generated_dir();
    for family in selected {
        write_or_check(family, &directory, check)?;
    }
    Ok(())
}

pub fn registered_types() -> Types {
    let mut types = Types::default();
    for family in families() {
        (family.register)(&mut types);
    }
    types
}

pub fn check_all() -> Result<(), String> {
    check_all_in(&generated_dir())
}

pub fn check_all_in(directory: &Path) -> Result<(), String> {
    for family in families() {
        write_or_check(&family, directory, true)?;
    }
    Ok(())
}

pub fn generate_all_in(directory: &Path) -> Result<(), String> {
    for family in families() {
        write_or_check(&family, directory, false)?;
    }
    Ok(())
}
