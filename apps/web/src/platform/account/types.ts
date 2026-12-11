import type {
  AccountBootstrapStatusDto,
  AccountDeviceMutationResultDto,
  AccountDevicesDto,
  AccountStorageDto,
  OpenAccountBillingRequestDto,
  OpenSpaceBillingResponseDto,
  RemoveAccountDeviceRequestDto,
  AccountSettingsDto,
  DeleteAccountRequestDto,
  DeleteAccountResponseDto,
  QueryAccountSettingsRequestDto,
  SetAccountSettingRequestDto,
  SetAccountSettingResponseDto,
  LockedAccountBootstrapStatusDto,
  CancelProfileAvatarEditRequestDto,
  BeginManualVerificationForMemberRequestDto,
  BeginManualVerificationResponseDto,
  ConfirmManualVerificationRequestDto,
  ConfirmManualVerificationResponseDto,
  CommitProfileAvatarRequestDto,
  CreateSyncLinkChallengeRequestDto,
  PollSyncLinkOutcomeRequestDto,
  PollSyncLinkOutcomeResultDto,
  ProfileAvatarEditResultDto,
  RecoveryPhraseFlowResultDto,
  FinishFirstRunStepRequestDto,
  SaveProfileRegistrationIntentRequestDto,
  SyncLinkChallengeResultDto,
  UpdateProfileNameRequestDto
} from "@facets/contracts";
import type { BackendCommandDto } from "../runtime";

export interface FacetsAccountAdapter {
  queryDevices: () => Promise<AccountDevicesDto>;
  queryStorage: () => Promise<AccountStorageDto>;
  addDevice: () => Promise<AccountDeviceMutationResultDto>;
  openBilling: (request: OpenAccountBillingRequestDto) => Promise<OpenSpaceBillingResponseDto>;
  removeDevice: (request: RemoveAccountDeviceRequestDto) => Promise<AccountDeviceMutationResultDto>;
  queryStatus: () => Promise<AccountBootstrapStatusDto>;
  queryLockedStatus: () => Promise<LockedAccountBootstrapStatusDto>;
  querySettings: (request: QueryAccountSettingsRequestDto) => Promise<AccountSettingsDto>;
  setSetting: (request: SetAccountSettingRequestDto) => Promise<SetAccountSettingResponseDto>;
  deleteAccount: (request: DeleteAccountRequestDto) => Promise<DeleteAccountResponseDto>;
  beginBootstrap: (
    request: SaveProfileRegistrationIntentRequestDto
  ) => Promise<BackendCommandDto>;
  createUnlockKey: () => Promise<BackendCommandDto>;
  finishFirstRunStep: (request: FinishFirstRunStepRequestDto) => Promise<BackendCommandDto>;
  revealRecoveryPhrase: () => Promise<RecoveryPhraseFlowResultDto>;
  beginManualVerificationForMember: (
    request: BeginManualVerificationForMemberRequestDto
  ) => Promise<BeginManualVerificationResponseDto>;
  confirmManualVerification: (
    request: ConfirmManualVerificationRequestDto
  ) => Promise<ConfirmManualVerificationResponseDto>;
  saveProfileIntent: (
    request: SaveProfileRegistrationIntentRequestDto
  ) => Promise<BackendCommandDto>;
  beginProfileAvatarEdit: () => Promise<ProfileAvatarEditResultDto>;
  beginProfileAvatarRecrop: () => Promise<ProfileAvatarEditResultDto>;
  commitProfileAvatar: (
    request: CommitProfileAvatarRequestDto
  ) => Promise<BackendCommandDto>;
  cancelProfileAvatarEdit: (
    request: CancelProfileAvatarEditRequestDto
  ) => Promise<BackendCommandDto>;
  removeProfileAvatar: () => Promise<BackendCommandDto>;
  updateProfileName: (request: UpdateProfileNameRequestDto) => Promise<BackendCommandDto>;
  openSyncLink: (
    request: CreateSyncLinkChallengeRequestDto
  ) => Promise<SyncLinkChallengeResultDto>;
  pollSyncLinkOutcome: (
    request: PollSyncLinkOutcomeRequestDto
  ) => Promise<PollSyncLinkOutcomeResultDto>;
}
