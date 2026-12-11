import type {
  AcceptSpaceInviteRequestDto,
  AcceptSpaceInviteResponseDto,
  AccountDeviceMutationResultDto,
  AccountDevicesDto,
  AccountSettingsDto,
  AccountStatusDto,
  AccountStorageDto,
  AppRuntimeSnapshotDto,
  ApplySpaceOperationalMutationRequestDto,
  ApproveSpaceMemberReturnRequestDto,
  AssociateFileWithProjectRequestDto,
  BackendCommandDto,
  BackendStatusDto,
  BackgroundStatusDto,
  BeginManualVerificationForMemberRequestDto,
  BeginManualVerificationResponseDto,
  CancelProfileAvatarEditRequestDto,
  CancelSpaceInviteRequestDto,
  CaptureEditableKindDto,
  CaptureEventEndDto,
  CaptureEventEndRequestDto,
  CapturePreviewRequestDto,
  CapturePreviewResultDto,
  CaptureResolveRequestDto,
  CaptureResolveResponseDto,
  CaptureSubmitRequestDto,
  CaptureSubmitResponseDto,
  CaptureSubmitStatusDto,
  CommitProfileAvatarRequestDto,
  ConfirmManualVerificationRequestDto,
  ConfirmManualVerificationResponseDto,
  CreateFileFolderRequestDto,
  CreateFileShareLinkRequestDto,
  CreateProjectDocumentResponseDto,
  CreateProjectRequestDto,
  CreateProjectResponseDto,
  CreateSpaceRequestDto,
  CreateSpaceResponseDto,
  CreateSyncLinkChallengeRequestDto,
  DataBackupUnavailableReasonDto,
  DeleteAccountRequestDto,
  DeleteAccountResponseDto,
  DeleteProjectDocumentRequestDto,
  DeleteProjectRequestDto,
  DeleteSpaceRequestDto,
  DismissShellQuickThoughtRequestDto,
  DocumentFileUnavailableReasonDto,
  DocumentMutationResultDto,
  EmbedFileRequestDto,
  EmbedFileResponseDto,
  EmbedNativeFilesRequestDto,
  EmbedNativeFilesResponseDto,
  FileShareLinkRequestDto,
  FileShareLinkRevokeResponseDto,
  FileShareLinkUrlResponseDto,
  FileShareLinksRequestDto,
  FileShareLinksResponseDto,
  FileTreeMutationResponseDto,
  FilesActionResultDto,
  FilesDeleteRequestDto,
  FilesFileIdentityDto,
  FilesMaterializeResponseDto,
  FilesPreviewDecisionResponseDto,
  FinishFirstRunStepRequestDto,
  ForgetSpaceRequestDto,
  InviteSpaceMemberRequestDto,
  LegalPageKindDto,
  MarkShellNotificationReadRequestDto,
  MoveFileNodeRequestDto,
  MoveFileNodeToTrashRequestDto,
  NotificationSoundDto,
  NotificationSoundSaveRequestDto,
  OpenAccountBillingRequestDto,
  OpenSpaceBillingRequestDto,
  OpenSpaceBillingResponseDto,
  OpenSpaceRequestDto,
  PollSyncLinkOutcomeRequestDto,
  PollSyncLinkOutcomeResultDto,
  PrepareDeleteRequestDto,
  PrepareDeleteResponseDto,
  ProfileAvatarEditResultDto,
  QueryAccountDevicesRequestDto,
  QueryAccountSettingsRequestDto,
  QueryAccountStorageRequestDto,
  QueryFileEmbedsRequestDto,
  QueryFileEmbedsResponseDto,
  QueryFileTreeRequestDto,
  QueryFileTreeResponseDto,
  QueryHomeReadModelRequestDto,
  QueryHomeReadModelResponseDto,
  QueryOwnMemberReturnRequestsRequestDto,
  QueryOwnMemberReturnRequestsResponseDto,
  QueryPendingSpaceInvitesRequestDto,
  QueryPendingSpaceInvitesResponseDto,
  QueryProjectDocumentRequestDto,
  QueryProjectDocumentResponseDto,
  QueryProjectDocumentsRequestDto,
  QueryProjectDocumentsResponseDto,
  QueryProjectFilesRequestDto,
  QueryProjectFilesResponseDto,
  QuerySearchRequestDto,
  QuerySearchResponseDto,
  QueryShellProfileRequestDto,
  QueryShellProfileResponseDto,
  QuerySpaceDetailRequestDto,
  QuerySpaceFilesRequestDto,
  QuerySpaceMemberReturnRequestsRequestDto,
  QuerySpaceMemberReturnRequestsResponseDto,
  QuerySpaceOperationalSurfacesRequestDto,
  QuerySpaceOperationalSurfacesResponseDto,
  QuerySpaceStorageRequestDto,
  QuerySpaceStorageResponseDto,
  QuerySpacesReadModelResponseDto,
  RecordCaptureSpaceRequestDto,
  RecoveryPhraseFlowResultDto,
  RelayReadinessDto,
  ReminderAlertActionDto,
  RemoveAccountDeviceRequestDto,
  RemoveSpaceMemberRequestDto,
  RenameFileNodeRequestDto,
  ReorderSpaceProjectsRequestDto,
  RequestProjectFileUploadRequestDto,
  RequestProjectFileUploadResponseDto,
  RequestSpaceFileUploadRequestDto,
  RestoreFileNodeFromTrashRequestDto,
  RetryMembershipActionRequestDto,
  SaveDocumentUpdateRequestDto,
  SaveProfileRegistrationIntentRequestDto,
  SetAccountSettingRequestDto,
  SetAccountSettingResponseDto,
  ShellMutationResultDto,
  SpaceDetailReadModelDto,
  SpaceMembershipMutationResultDto,
  SpaceOperationalAssigneeDto,
  SpaceOperationalSurfaceMutationResultDto,
  SpaceProjectMutationResponseDto,
  SpaceRefusalReasonDto,
  SyncActivityDto,
  SyncLinkChallengeResultDto,
  SyncStatusDto,
  UpdateProfileNameRequestDto,
  UpdateSpaceMemberRoleRequestDto,
} from "../index";

export type AlertActionDto = {
	id: string,
	title: string,
	opens: boolean,
};

export type AlertCategoryDto = {
	id: string,
	actions: AlertActionDto[],
	placeholder: string,
};

export type AlertResponseDto = "Open" | { Act: {
	action: ReminderAlertActionDto,
} };

export type CaptureApplyResultResponseDto = {
	status: CaptureSubmitStatusDto,
	kind: CaptureEditableKindDto | null,
	message: string,
	unavailableReason: SpaceRefusalReasonDto | null,
	shellState?: unknown | null,
};

export type DataBackupCloudCreateResponseDto = {
	status: DataBackupCloudCreateStateDto,
	backup: DataBackupCloudStatusDto | null,
	unavailableStage: string | null,
	unavailableReason: DataBackupUnavailableReasonDto | null,
};

export type DataBackupCloudCreateStateDto = "completed" | "unavailable";

export type DataBackupCloudStateDto = "not-checked-yet" | "never-backed-up" | "current" | "unavailable";

export type DataBackupCloudStatusDto = {
	state: DataBackupCloudStateDto,
	backupGeneration: number | null,
	artifactSizeBytes: number | null,
	artifactCreatedAtUnixMs: number | null,
	lastBackedUpAtUnixMs: number | null,
	checkedAtUnixMs: number | null,
	unavailableStage: string | null,
	unavailableReason: DataBackupUnavailableReasonDto | null,
};

export type DataBackupLocalFileResponseDto = {
	status: DataBackupLocalFileStatusDto,
	artifactSizeBytes: number | null,
	unavailableReason: DataBackupUnavailableReasonDto | null,
};

export type DataBackupLocalFileStatusDto = "written" | "cancelled" | "unavailable";

export type DataBackupRefusedGenerationDto = {
	backupGeneration: number,
	stage: string,
	reason: DataBackupUnavailableReasonDto,
};

export type DataBackupRestoreResponseDto = {
	status: DataBackupRestoreStatusDto,
	restoredBackupGeneration: number | null,
	restoredBackupCreatedAtUnixMs: number | null,
	refusedBackupGenerations: DataBackupRefusedGenerationDto[],
	restoredSpaceCount: number | null,
	restoredProjectCount: number | null,
	restoredDocumentCount: number | null,
	restoredFileCount: number | null,
	unavailableStage: string | null,
	unavailableReason: DataBackupUnavailableReasonDto | null,
};

export type DataBackupRestoreStatusDto = "restored" | "cancelled" | "unavailable";

export type DiagnosticsStatusDto = {
	compiled: boolean,
	enabled: boolean,
	sink: string,
	recentEventCount: number,
};

export type DocumentFileStatusDto = "selected" | "written" | "cancelled" | "denied" | "unavailable";

export type ExportDocumentAttachmentDto = {
	spaceId: string,
	fileId: string,
	fileName: string,
	rendition: ExportDocumentRenditionDto,
};

export type ExportDocumentBlockDto = {
	kind: ExportDocumentBlockKindDto,
	quoteDepth: number,
	list: ExportDocumentListPlaceDto | null,
	runs: ExportDocumentRunDto[],
};

export type ExportDocumentBlockKindDto = { kind: "paragraph" } | { kind: "heading"; level: number } | { kind: "code" } | { kind: "file"; fileId: string; label: string; image: boolean };

export type ExportDocumentContentDto = { format: "markdown"; markdown: string; attachmentsFolderPlaceholder: string } | { format: "pdf" } | { format: "word"; blocks: ExportDocumentBlockDto[] };

export type ExportDocumentListPlaceDto = {
	list: number,
	level: number,
	ordered: boolean,
	start: number,
	marker: boolean,
};

export type ExportDocumentRenditionDto = "original" | "preview";

export type ExportDocumentRequestDto = {
	suggestedFileStem: string,
	content: ExportDocumentContentDto,
	attachments: ExportDocumentAttachmentDto[],
};

export type ExportDocumentResponseDto = {
	status: DocumentFileStatusDto,
	unavailableReason: DocumentFileUnavailableReasonDto | null,
};

export type ExportDocumentRunDto = {
	text: string,
	bold: boolean,
	italic: boolean,
	code: boolean,
	link: string | null,
};

export type FeedbackKindDto = "feedback" | "problem";

export type FeedbackSendRequestDto = {
	kind: FeedbackKindDto,
	text: string,
	clientMutationId: string,
	problemBundle: number[] | null,
};

export type FeedbackSendResultDto = { status: "sent"; id: string } | { status: "offline" } | { status: "too-large" } | { status: "rejected" } | { status: "unavailable" };

export type ImportDocumentMarkdownResponseDto = {
	status: DocumentFileStatusDto,
	markdown: string | null,
	unavailableReason: DocumentFileUnavailableReasonDto | null,
};

export type MenuShortcutsRequestDto = {
	enabled: string[],
};

export type ProblemReportBundleDto = {
	bundleBytes: number[],
	previewLines: string[],
};

export type ProblemReportExportErrorDto = "invalid-title" | "unavailable" | "read-failed" | "encode-failed";

export type ProblemReportRequestDto = {
	title: string,
};

export type QueryUpcomingRemindersResponseDto = {
	reminders: UpcomingReminderDto[],
	categories: AlertCategoryDto[],
};

export type RestoreCloudDataBackupRequestDto = {
	confirmedBackupGeneration: number | null,
};

export type SpaceOperationalDateDto = {
	date: string,
	startsAt: string,
	endsAt: string,
	relative: SpaceOperationalRelativeDayDto,
	items: SpaceOperationalDayItemDto[],
};

export type SpaceOperationalDayItemDto = {
	id: string,
	recordId: string,
	spaceId: string,
	kind: SpaceOperationalDayItemKindDto,
	title: string,
	at: string | null,
	endsAt: string | null,
	sourceProjectId: string | null,
	state: SpaceOperationalItemStateDto,
	open: boolean,
	upcoming: boolean,
	overdue: boolean,
	backlog: boolean,
	priority: string | null,
	location: string | null,
	repeats: string | null,
	occurrence: string | null,
	assignees: SpaceOperationalAssigneeDto[],
	forMe: boolean,
};

export type SpaceOperationalDayItemKindDto = "event" | "task" | "reminder";

export type SpaceOperationalDayRangeDto = { kind: "today" } | { kind: "week"; of: string | null } | { kind: "records" };

export type SpaceOperationalDayRequestDto = {
	spaceIds: string[],
	deviceTimeZone: string,
	range: SpaceOperationalDayRangeDto,
};

export type SpaceOperationalDaysDto = {
	today: string,
	timeZone: string,
	days: SpaceOperationalDateDto[],
	undated: SpaceOperationalDayItemDto[],
	overdue: SpaceOperationalDateDto[],
	openToday: SpaceOperationalOpenTodayDto[],
	previous: string,
	next: string,
	unreadableSpaces: number,
	captureSpaceId: string | null,
	nextHour: string,
	changesAt: string,
};

export type SpaceOperationalItemStateDto = "todo" | "done" | "scheduled" | "fired" | "dismissed";

export type SpaceOperationalOpenTodayDto = {
	spaceId: string,
	sourceProjectId: string | null,
	count: number,
};

export type SpaceOperationalRelativeDayDto = "yesterday" | "today" | "tomorrow" | "other";

export type UpcomingReminderDto = {
	reminderId: string,
	spaceId: string,
	spaceName: string | null,
	sourceProjectId: string | null,
	title: string,
	body: string,
	category: string,
	quietCategory: string,
	hidden: string,
	surface: string,
	itemId: string,
	occurrence: string,
	remindAt: string,
	firesInMs: number,
};

export type WebDiagnosticEventDto = {
	kind: string,
	measurements?: unknown | null,
	correlationId?: string | null,
	command?: string | null,
	routePattern?: string | null,
	scopeKind?: string | null,
	status?: string | null,
	errorCategory?: string | null,
	messageCode?: string | null,
	durationMs?: number | null,
	backendState?: string | null,
	localStoreState?: string | null,
};

export interface FacetsIpcCommandMap {
  facets_feedback_send: {
    request: { request: FeedbackSendRequestDto };
    response: FeedbackSendResultDto;
  };
  facets_backend_status: {
    request: undefined;
    response: BackendStatusDto;
  };
  facets_background_status: {
    request: undefined;
    response: BackgroundStatusDto;
  };
  facets_diagnostics_status: {
    request: undefined;
    response: DiagnosticsStatusDto;
  };
  facets_diagnostics_prepare_problem_report: {
    request: { request: ProblemReportRequestDto };
    response: ProblemReportBundleDto;
  };
  facets_diagnostics_record_web_event: {
    request: { event: WebDiagnosticEventDto };
    response: undefined;
  };
  facets_account_query_status: {
    request: undefined;
    response: AccountStatusDto;
  };
  facets_account_open_billing: {
    request: { request: OpenAccountBillingRequestDto };
    response: OpenSpaceBillingResponseDto;
  };
  facets_account_query_settings: {
    request: { request: QueryAccountSettingsRequestDto };
    response: AccountSettingsDto;
  };
  facets_account_query_devices: {
    request: { request: QueryAccountDevicesRequestDto };
    response: AccountDevicesDto;
  };
  facets_account_query_storage: {
    request: { request: QueryAccountStorageRequestDto };
    response: AccountStorageDto;
  };
  facets_account_remove_device: {
    request: { request: RemoveAccountDeviceRequestDto };
    response: AccountDeviceMutationResultDto;
  };
  facets_account_add_device: {
    request: undefined;
    response: AccountDeviceMutationResultDto;
  };
  facets_account_set_setting: {
    request: { request: SetAccountSettingRequestDto };
    response: SetAccountSettingResponseDto;
  };
  facets_account_delete: {
    request: { request: DeleteAccountRequestDto };
    response: DeleteAccountResponseDto;
  };
  facets_account_begin_bootstrap: {
    request: { request: SaveProfileRegistrationIntentRequestDto };
    response: BackendCommandDto;
  };
  facets_account_create_unlock_key: {
    request: undefined;
    response: BackendCommandDto;
  };
  facets_account_reveal_recovery_phrase: {
    request: undefined;
    response: RecoveryPhraseFlowResultDto;
  };
  facets_account_begin_manual_verification_for_member: {
    request: { request: BeginManualVerificationForMemberRequestDto };
    response: BeginManualVerificationResponseDto;
  };
  facets_account_confirm_manual_verification: {
    request: { request: ConfirmManualVerificationRequestDto };
    response: ConfirmManualVerificationResponseDto;
  };
  facets_account_save_profile_intent: {
    request: { request: SaveProfileRegistrationIntentRequestDto };
    response: BackendCommandDto;
  };
  facets_account_begin_profile_avatar_edit: {
    request: undefined;
    response: ProfileAvatarEditResultDto;
  };
  facets_account_begin_profile_avatar_recrop: {
    request: undefined;
    response: ProfileAvatarEditResultDto;
  };
  facets_account_commit_profile_avatar: {
    request: { request: CommitProfileAvatarRequestDto };
    response: BackendCommandDto;
  };
  facets_account_cancel_profile_avatar_edit: {
    request: { request: CancelProfileAvatarEditRequestDto };
    response: BackendCommandDto;
  };
  facets_account_update_profile_name: {
    request: { request: UpdateProfileNameRequestDto };
    response: BackendCommandDto;
  };
  facets_account_finish_first_run_step: {
    request: { request: FinishFirstRunStepRequestDto };
    response: BackendCommandDto;
  };
  facets_account_remove_profile_avatar: {
    request: undefined;
    response: BackendCommandDto;
  };
  facets_backup_create_cloud: {
    request: undefined;
    response: DataBackupCloudCreateResponseDto;
  };
  facets_backup_query_cloud_status: {
    request: undefined;
    response: DataBackupCloudStatusDto;
  };
  facets_backup_restore_from_cloud: {
    request: { confirmedBackupGeneration?: number };
    response: DataBackupRestoreResponseDto;
  };
  facets_backup_restore_from_native_file: {
    request: undefined;
    response: DataBackupRestoreResponseDto;
  };
  facets_backup_save_to_native_file: {
    request: undefined;
    response: DataBackupLocalFileResponseDto;
  };
  facets_account_open_sync_link: {
    request: { request: CreateSyncLinkChallengeRequestDto };
    response: SyncLinkChallengeResultDto;
  };
  facets_account_poll_sync_link_outcome: {
    request: { request: PollSyncLinkOutcomeRequestDto };
    response: PollSyncLinkOutcomeResultDto;
  };
  facets_vault_unlock: {
    request: undefined;
    response: BackendCommandDto;
  };
  facets_vault_recover_bootstrap: {
    request: undefined;
    response: BackendCommandDto;
  };
  facets_vault_link_this_device: {
    request: undefined;
    response: AccountDeviceMutationResultDto;
  };
  facets_vault_set_aside: {
    request: undefined;
    response: BackendCommandDto;
  };
  facets_vault_start_over: {
    request: undefined;
    response: BackendCommandDto;
  };
  facets_vault_move_here: {
    request: undefined;
    response: BackendCommandDto;
  };
  facets_vault_lock: {
    request: undefined;
    response: BackendCommandDto;
  };
  facets_window_pending_saves_flushed: {
    request: { requestId: number };
    response: undefined;
  };
  facets_window_set_menu_shortcuts: {
    request: { request: MenuShortcutsRequestDto };
    response: undefined;
  };
  facets_app_install_update: {
    request: undefined;
    response: undefined;
  };
  facets_sync_status: {
    request: undefined;
    response: SyncStatusDto;
  };
  facets_sync_activity: {
    request: undefined;
    response: SyncActivityDto;
  };
  facets_relay_status: {
    request: undefined;
    response: RelayReadinessDto;
  };
  facets_preview_capture: {
    request: { request: CapturePreviewRequestDto };
    response: CapturePreviewResultDto;
  };
  facets_warm_capture_parser: {
    request: undefined;
    response: undefined;
  };
  facets_event_end_after_start_moves: {
    request: { request: CaptureEventEndRequestDto };
    response: CaptureEventEndDto;
  };
  facets_submit_capture: {
    request: { request: CaptureSubmitRequestDto };
    response: CaptureSubmitResponseDto;
  };
  facets_capture_apply_via_shell: {
    request: { request: CaptureSubmitRequestDto };
    response: CaptureSubmitResponseDto;
  };
  facets_capture_apply_via_shell_result: {
    request: { requestId: string; response: unknown };
    response: undefined;
  };
  facets_resolve_capture: {
    request: { request: CaptureResolveRequestDto };
    response: CaptureResolveResponseDto;
  };
  facets_record_capture_space: {
    request: { request: RecordCaptureSpaceRequestDto };
    response: ShellMutationResultDto;
  };
  facets_app_runtime_snapshot_query: {
    request: undefined;
    response: AppRuntimeSnapshotDto;
  };
  facets_app_runtime_generation_query: {
    request: undefined;
    response: number;
  };
  facets_shell_open_legal_page: {
    request: { page: LegalPageKindDto };
    response: boolean;
  };
  facets_notification_sound_save: {
    request: { request: NotificationSoundSaveRequestDto };
    response: NotificationSoundDto;
  };
  facets_shell_query_profile: {
    request: { request: QueryShellProfileRequestDto };
    response: QueryShellProfileResponseDto;
  };
  facets_search_query: {
    request: { request: QuerySearchRequestDto };
    response: QuerySearchResponseDto;
  };
  facets_shell_mark_notification_read: {
    request: { request: MarkShellNotificationReadRequestDto };
    response: ShellMutationResultDto;
  };
  facets_shell_dismiss_quick_thought: {
    request: { request: DismissShellQuickThoughtRequestDto };
    response: ShellMutationResultDto;
  };
  facets_spaces_query_storage: {
    request: { request: QuerySpaceStorageRequestDto };
    response: QuerySpaceStorageResponseDto;
  };
  facets_documents_list_project_documents: {
    request: { request: QueryProjectDocumentsRequestDto };
    response: QueryProjectDocumentsResponseDto;
  };
  facets_documents_import_markdown_from_native_file: {
    request: undefined;
    response: ImportDocumentMarkdownResponseDto;
  };
  facets_documents_export_to_native_file: {
    request: { request: ExportDocumentRequestDto };
    response: ExportDocumentResponseDto;
  };
  facets_documents_query_file_embeds: {
    request: { request: QueryFileEmbedsRequestDto };
    response: QueryFileEmbedsResponseDto;
  };
  facets_documents_embed_file: {
    request: { request: EmbedFileRequestDto };
    response: EmbedFileResponseDto;
  };
  facets_documents_embed_native_files: {
    request: { request: EmbedNativeFilesRequestDto };
    response: EmbedNativeFilesResponseDto;
  };
  facets_documents_create_project_document: {
    request: { request: QueryProjectDocumentsRequestDto };
    response: CreateProjectDocumentResponseDto;
  };
  facets_documents_get_project_document: {
    request: { request: QueryProjectDocumentRequestDto };
    response: QueryProjectDocumentResponseDto;
  };
  facets_documents_save_document_update: {
    request: { request: SaveDocumentUpdateRequestDto };
    response: DocumentMutationResultDto;
  };
  facets_documents_delete_project_document: {
    request: { request: DeleteProjectDocumentRequestDto };
    response: DocumentMutationResultDto;
  };
  facets_files_query_project_files: {
    request: { request: QueryProjectFilesRequestDto };
    response: QueryProjectFilesResponseDto;
  };
  facets_files_query_space_files: {
    request: { request: QuerySpaceFilesRequestDto };
    response: QueryProjectFilesResponseDto;
  };
  facets_files_query_tree: {
    request: { request: QueryFileTreeRequestDto };
    response: QueryFileTreeResponseDto;
  };
  facets_files_create_folder: {
    request: { request: CreateFileFolderRequestDto };
    response: FileTreeMutationResponseDto;
  };
  facets_files_rename_node: {
    request: { request: RenameFileNodeRequestDto };
    response: FileTreeMutationResponseDto;
  };
  facets_files_move_node: {
    request: { request: MoveFileNodeRequestDto };
    response: FileTreeMutationResponseDto;
  };
  facets_files_move_node_to_trash: {
    request: { request: MoveFileNodeToTrashRequestDto };
    response: FileTreeMutationResponseDto;
  };
  facets_files_restore_node_from_trash: {
    request: { request: RestoreFileNodeFromTrashRequestDto };
    response: FileTreeMutationResponseDto;
  };
  facets_files_request_project_file_upload: {
    request: { request: RequestProjectFileUploadRequestDto };
    response: RequestProjectFileUploadResponseDto;
  };
  facets_files_request_space_file_upload: {
    request: { request: RequestSpaceFileUploadRequestDto };
    response: RequestProjectFileUploadResponseDto;
  };
  facets_files_materialize: {
    request: { request: FilesFileIdentityDto };
    response: FilesMaterializeResponseDto;
  };
  facets_space_operational_surfaces_load: {
    request: { request: QuerySpaceOperationalSurfacesRequestDto };
    response: QuerySpaceOperationalSurfacesResponseDto;
  };
  facets_space_operational_day_load: {
    request: { request: SpaceOperationalDayRequestDto };
    response: SpaceOperationalDaysDto;
  };
  facets_space_operational_surface_apply_mutation: {
    request: { request: ApplySpaceOperationalMutationRequestDto };
    response: SpaceOperationalSurfaceMutationResultDto;
  };
  facets_files_preview_decision: {
    request: { request: FilesFileIdentityDto };
    response: FilesPreviewDecisionResponseDto;
  };
  facets_files_open_externally: {
    request: { request: FilesFileIdentityDto };
    response: FilesActionResultDto;
  };
  facets_files_export: {
    request: { request: FilesFileIdentityDto };
    response: FilesActionResultDto;
  };
  facets_files_associate_file_with_project: {
    request: { request: AssociateFileWithProjectRequestDto };
    response: FilesActionResultDto;
  };
  facets_files_remove_file_from_project: {
    request: { request: AssociateFileWithProjectRequestDto };
    response: FilesActionResultDto;
  };
  facets_files_prepare_delete: {
    request: { request: PrepareDeleteRequestDto };
    response: PrepareDeleteResponseDto;
  };
  facets_files_delete_permanently: {
    request: { request: FilesDeleteRequestDto };
    response: FilesActionResultDto;
  };
  facets_files_withdraw_upload: {
    request: { request: FilesDeleteRequestDto };
    response: FilesActionResultDto;
  };
  facets_files_create_share_link: {
    request: { request: CreateFileShareLinkRequestDto };
    response: FileShareLinkUrlResponseDto;
  };
  facets_files_share_links: {
    request: { request: FileShareLinksRequestDto };
    response: FileShareLinksResponseDto;
  };
  facets_files_copy_share_link: {
    request: { request: FileShareLinkRequestDto };
    response: FileShareLinkUrlResponseDto;
  };
  facets_files_revoke_share_link: {
    request: { request: FileShareLinkRequestDto };
    response: FileShareLinkRevokeResponseDto;
  };
  facets_home_read_model_query: {
    request: { request: QueryHomeReadModelRequestDto };
    response: QueryHomeReadModelResponseDto;
  };
  facets_spaces_read_model_query: {
    request: undefined;
    response: QuerySpacesReadModelResponseDto;
  };
  facets_space_detail_query: {
    request: { request: QuerySpaceDetailRequestDto };
    response: SpaceDetailReadModelDto;
  };
  facets_spaces_pending_invites_query: {
    request: { request: QueryPendingSpaceInvitesRequestDto };
    response: QueryPendingSpaceInvitesResponseDto;
  };
  facets_spaces_own_member_returns_query: {
    request: { request: QueryOwnMemberReturnRequestsRequestDto };
    response: QueryOwnMemberReturnRequestsResponseDto;
  };
  facets_spaces_member_returns_query: {
    request: { request: QuerySpaceMemberReturnRequestsRequestDto };
    response: QuerySpaceMemberReturnRequestsResponseDto;
  };
  facets_spaces_approve_member_return: {
    request: { request: ApproveSpaceMemberReturnRequestDto };
    response: SpaceMembershipMutationResultDto;
  };
  facets_spaces_accept_invite: {
    request: { request: AcceptSpaceInviteRequestDto };
    response: AcceptSpaceInviteResponseDto;
  };
  facets_spaces_create_space: {
    request: { request: CreateSpaceRequestDto };
    response: CreateSpaceResponseDto;
  };
  facets_spaces_create_project: {
    request: { request: CreateProjectRequestDto };
    response: CreateProjectResponseDto;
  };
  facets_spaces_reorder_projects: {
    request: { request: ReorderSpaceProjectsRequestDto };
    response: SpaceProjectMutationResponseDto;
  };
  facets_spaces_delete_project: {
    request: { request: DeleteProjectRequestDto };
    response: SpaceProjectMutationResponseDto;
  };
  facets_spaces_delete_space: {
    request: { request: DeleteSpaceRequestDto };
    response: SpaceMembershipMutationResultDto;
  };
  facets_spaces_open_space: {
    request: { request: OpenSpaceRequestDto };
    response: BackendCommandDto;
  };
  facets_spaces_forget_space: {
    request: { request: ForgetSpaceRequestDto };
    response: SpaceProjectMutationResponseDto;
  };
  facets_spaces_open_paid_billing: {
    request: { request: OpenSpaceBillingRequestDto };
    response: OpenSpaceBillingResponseDto;
  };
  facets_spaces_invite_member: {
    request: { request: InviteSpaceMemberRequestDto };
    response: SpaceMembershipMutationResultDto;
  };
  facets_spaces_remove_member: {
    request: { request: RemoveSpaceMemberRequestDto };
    response: SpaceMembershipMutationResultDto;
  };
  facets_spaces_cancel_invite: {
    request: { request: CancelSpaceInviteRequestDto };
    response: SpaceMembershipMutationResultDto;
  };
  facets_spaces_update_member_role: {
    request: { request: UpdateSpaceMemberRoleRequestDto };
    response: SpaceMembershipMutationResultDto;
  };
  facets_spaces_retry_membership_action: {
    request: { request: RetryMembershipActionRequestDto };
    response: SpaceMembershipMutationResultDto;
  };
}
