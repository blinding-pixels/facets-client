import type { AccountStatusDto } from "../generated/account-sync-link";

export const FACETS_ACCOUNT_COMMANDS = {
  queryStatus: "facets_account_query_status",
  querySettings: "facets_account_query_settings",
  setSetting: "facets_account_set_setting",
  deleteAccount: "facets_account_delete",
  queryDevices: "facets_account_query_devices",
  queryStorage: "facets_account_query_storage",
  removeDevice: "facets_account_remove_device",
  addDevice: "facets_account_add_device",
  openBilling: "facets_account_open_billing",
  updateProfileName: "facets_account_update_profile_name",
  finishFirstRunStep: "facets_account_finish_first_run_step",
  beginBootstrap: "facets_account_begin_bootstrap",
  createUnlockKey: "facets_account_create_unlock_key",
  revealRecoveryPhrase: "facets_account_reveal_recovery_phrase",
  beginManualVerificationForMember: "facets_account_begin_manual_verification_for_member",
  confirmManualVerification: "facets_account_confirm_manual_verification",
  saveProfileIntent: "facets_account_save_profile_intent",
  beginProfileAvatarEdit: "facets_account_begin_profile_avatar_edit",
  beginProfileAvatarRecrop: "facets_account_begin_profile_avatar_recrop",
  commitProfileAvatar: "facets_account_commit_profile_avatar",
  cancelProfileAvatarEdit: "facets_account_cancel_profile_avatar_edit",
  removeProfileAvatar: "facets_account_remove_profile_avatar",
  openSyncLink: "facets_account_open_sync_link",
  pollSyncLinkOutcome: "facets_account_poll_sync_link_outcome"
} as const;

export const MANUAL_VERIFICATION_WORD_ALGORITHM_ID =
  "facets.manual-verification.bip39-english-word-list.v1";

export const LOCAL_BOOTSTRAP_STATES = [
  "uninitialized",
  "binding-unlock-key",
  "generating-recovery-phrase",
  "confirming-recovery-phrase",
  "bootstrap-complete",
  "bootstrap-failed"
] as const;

export type LocalBootstrapStateDto = (typeof LOCAL_BOOTSTRAP_STATES)[number];

export const LINEAGE_STATES = [
  "active",
  "frozen",
  "succession-pending",
  "superseded",
  "revoked"
] as const;

export type LineageStateDto = (typeof LINEAGE_STATES)[number];

export const SYNC_LINK_FLOW_STATES = [
  "not-started",
  "pending",
  "timeout",
  "retry-ready",
  "unavailable",
  "success",
  "rejected",
  "expired",
  "conflict"
] as const;

export type SyncLinkFlowStateDto = (typeof SYNC_LINK_FLOW_STATES)[number];

export type LockedAccountBootstrapStatusDto = Extract<
  AccountStatusDto,
  { scope: "locked-bootstrap" }
>;

export type {
  AccountBootstrapStatusDto,
  AccountLinkStateDto,
  AccountLinkStatusDto,
  AccountStatusDto,
  AccountVaultBindingStatementDto,
  BeginManualVerificationForMemberRequestDto,
  BeginManualVerificationResponseDto,
  CancelProfileAvatarEditRequestDto,
  CommitProfileAvatarRequestDto,
  ConfirmManualVerificationRequestDto,
  ConfirmManualVerificationResponseDto,
  CreateSyncLinkChallengeRequestDto,
  DeviceRetirementReasonDto,
  FinishFirstRunStepRequestDto,
  FirstRunStepDto,
  IdentityAssertionPublicationStatusDto,
  LocalAccountSummaryDto,
  LockedBootstrapStateDto,
  ManualVerificationFlowStatusDto,
  ManualVerificationTrustSourceDto,
  PollSyncLinkOutcomeRequestDto,
  PollSyncLinkOutcomeResultDto,
  ProfileAvatarCropDto,
  ProfileAvatarEditResultDto,
  ProfileAvatarEditStatusDto,
  ProfileAvatarStateDto,
  ProfileAvatarStatusDto,
  SaveProfileRegistrationIntentRequestDto,
  SyncLinkChallengeDto,
  SyncLinkChallengeResultDto,
  UpdateProfileNameRequestDto,
  ManualVerificationFlowStateDto,
  SyncLinkChallengeStatusDto,
  SyncLinkOutcomeStatusDto,
} from "../generated/account-sync-link";

export type {
  AccountClockDto,
  AccountDeletionBlockingSpaceDto,
  AccountDeletionDeniedReasonDto,
  AccountDeletionSpaceRoleDto,
  AccountDeletionStateDto,
  AccountDeletionStillBillingDto,
  AccountDeletionStatusDto,
  AccountDeletionConfirmationDto,
  AccountDeviceDto,
  AccountDeviceMutationResultDto,
  AccountDeviceRefusalDto,
  AccountDevicesDto,
  AccountHolidayRegionDto,
  AccountHolidaysDto,
  AccountSettingDeniedReasonDto,
  AccountSettingDto,
  AccountSettingKeyDto,
  AccountSettingKindDto,
  AccountSettingMutationStatusDto,
  AccountSettingValueDto,
  AccountSettingsDto,
  AccountSettingsSectionDto,
  AccountStorageDto,
  AccountWeekdayDto,
  DeleteAccountRequestDto,
  DeleteAccountResponseDto,
  QueryAccountDevicesRequestDto,
  QueryAccountSettingsRequestDto,
  QueryAccountStorageRequestDto,
  RemoveAccountDeviceRequestDto,
  SetAccountSettingRequestDto,
  SetAccountSettingResponseDto,
} from "../generated/account-settings";
