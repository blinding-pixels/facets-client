export type AccountBootstrapStatusDto = {
	localBootstrapState: string,
	onboardingComplete: boolean,
	account: LocalAccountSummaryDto | null,
	bindingStatement: AccountVaultBindingStatementDto | null,
	recoveryPhrase: RecoveryPhraseConfirmationStatusDto,
	accountLink: AccountLinkStatusDto,
	identityAssertion: IdentityAssertionPublicationStatusDto | null,
	profile: ProfileMetadataDto | null,
	avatar: ProfileAvatarStatusDto,
	retirementReason: DeviceRetirementReasonDto | null,
	firstRunStep: FirstRunStepDto | null,
};

export type AccountLinkStateDto = "not-linked" | "linked" | "link-unavailable" | "restore-relink-required";

export type AccountLinkStatusDto = {
	state: AccountLinkStateDto,
	unavailableReason: SyncLinkUnavailableReasonDto | null,
	linkedAt: string | null,
};

export type AccountStatusDto = { scope: "locked-bootstrap"; localBootstrapState: LockedBootstrapStateDto; onboardingComplete: boolean; unlockKeyAvailable: boolean; recoveryAvailable: boolean; retirementReason: DeviceRetirementReasonDto | null } | {
	scope: "full",
} & {
	localBootstrapState: string,
	onboardingComplete: boolean,
	account: LocalAccountSummaryDto | null,
	bindingStatement: AccountVaultBindingStatementDto | null,
	recoveryPhrase: RecoveryPhraseConfirmationStatusDto,
	accountLink: AccountLinkStatusDto,
	identityAssertion: IdentityAssertionPublicationStatusDto | null,
	profile: ProfileMetadataDto | null,
	avatar: ProfileAvatarStatusDto,
	retirementReason: DeviceRetirementReasonDto | null,
	firstRunStep: FirstRunStepDto | null,
};

export type AccountVaultBindingStatementDto = {
	bindingVersion: number,
	facetsAccountId: string,
	vaultLineageId: string,
	deviceId: string,
	createdAt: string,
	lineageState: string,
	platformUnlockKeyFingerprint: string,
	bindingPublicKey: string,
	signedPayload: string,
	signature: string,
};

export type BackendCommandDto = {
	command: string,
	status: BackendCommandStatusDto,
	unavailableReason: string | null,
	backend: BackendStatusDto,
};

export type BackendCommandStatusDto = "applied" | "unavailable";

export type BackendEngineDto = "security-engine";

export type BackendStateDto = "locked" | "unlocked" | "account-bound" | "workspace-granted" | "local-store-open" | "sync-enrolled" | "runtime-material-ready" | "paused" | "offline" | "error";

export type BackendStatusDto = {
	state: BackendStateDto,
	backend: BackendEngineDto,
	unsupportedReason: string | null,
	localStore: LocalStoreStatusDto,
	sync: SyncStatusDto,
	authorityGeneration: number,
};

export type BeginManualVerificationForMemberRequestDto = {
	spaceId: string,
	memberId: string,
};

export type BeginManualVerificationResponseDto = {
	command: BackendCommandDto,
	flow: ManualVerificationFlowStatusDto | null,
};

export type CancelProfileAvatarEditRequestDto = {
	sessionId: string,
};

export type CommitProfileAvatarRequestDto = {
	sessionId: string,
	crop: ProfileAvatarCropDto,
};

export type ConfirmManualVerificationRequestDto = {
	sessionId: string,
};

export type ConfirmManualVerificationResponseDto = {
	command: BackendCommandDto,
	pinEntryId: string | null,
	trustSource: ManualVerificationTrustSourceDto | null,
	userPresenceMethodClass: string | null,
};

export type CreateSyncLinkChallengeRequestDto = {
	websiteBaseUrl?: string | null,
	prefillEmail?: string | null,
};

export type DeviceRetirementReasonDto = "account-deleted" | "signed-out-of-account";

export type FinishFirstRunStepRequestDto = {
	step: FirstRunStepDto,
};

export type FirstRunStepDto = "notifications" | "first-space";

export type HostMaterialStateDto = "not-exposed";

export type IdentityAssertionPublicationStatusDto = {
	state: string,
	unavailableReason: InviteVerificationUnavailableReasonDto | null,
	updatedAt: string | null,
	publishedAt: string | null,
};

export type InviteVerificationUnavailableReasonDto = "identity-assertion-publication-pending" | "identity-assertion-publication-failed";

export type LocalAccountSummaryDto = {
	facetsAccountId: string,
	vaultLineageId: string,
	deviceId: string,
	createdAt: string,
	onboardingCompletedAt: string | null,
};

export type LocalStoreStateDto = "closed" | "open" | "unavailable";

export type LocalStoreStatusDto = {
	state: LocalStoreStateDto,
	hostMaterial: HostMaterialStateDto,
};

export type LockedBootstrapStateDto = "uninitialized" | "onboarding" | "recovery-pending" | "transfer-pending" | "onboarded" | "unavailable";

export type ManualVerificationFlowStateDto = "started" | "dismissed" | "failed";

export type ManualVerificationFlowStatusDto = {
	state: ManualVerificationFlowStateDto,
	sessionId: string | null,
	peerAccountId: string | null,
	algorithmId: string | null,
	expiresAtUnixMs: number | null,
	unavailableReason: ManualVerificationUnavailableReasonDto | null,
};

export type ManualVerificationTrustSourceDto = "provider-asserted" | "manually-verified";

export type ManualVerificationUnavailableReasonDto = "local-store-not-open" | "store-unavailable" | "stale-authority" | "manual-verification-invalid" | "manual-verification-session-expired" | "manual-verification-session-missing" | "manual-verification-session-consumed" | "manual-verification-user-presence-unavailable" | "manual-verification-peer-unavailable" | "trust-pin-quarantined" | "unlock-key-binding-mismatch" | "platform-unlock-proof-mismatch" | "native-manual-verification-window-unavailable" | "native-manual-verification-window-unsupported" | "native-manual-verification-window-timeout" | "invalid-native-manual-verification-input" | "invalid-native-manual-verification-output" | "manual-verification-unavailable";

export type PollSyncLinkOutcomeRequestDto = {
	linkChallengeId: string,
};

export type PollSyncLinkOutcomeResultDto = {
	status: SyncLinkOutcomeStatusDto,
	unavailableReason: SyncLinkUnavailableReasonDto | null,
};

export type ProfileAvatarCropDto = {
	xBps: number,
	yBps: number,
	sizeBps: number,
};

export type ProfileAvatarEditResultDto = {
	status: ProfileAvatarEditStatusDto,
	command: BackendCommandDto,
	sessionId: string | null,
	previewDataUrl: string | null,
	pixelWidth: number | null,
	pixelHeight: number | null,
	crop: ProfileAvatarCropDto,
	unavailableReason: ProfileAvatarUnavailableReasonDto | null,
};

export type ProfileAvatarEditStatusDto = "selected" | "dismissed" | "unavailable";

export type ProfileAvatarStateDto = "initials" | "custom" | "custom-set-elsewhere" | "unavailable";

export type ProfileAvatarStatusDto = {
	state: ProfileAvatarStateDto,
	previewDataUrl: string | null,
};

export type ProfileAvatarUnavailableReasonDto = "local-store-locked" | "local-store-not-open" | "account-binding-required" | "avatar-file-unavailable" | "avatar-file-too-large" | "avatar-file-invalid" | "avatar-image-unsupported" | "avatar-image-required" | "avatar-edit-expired" | "avatar-crop-invalid" | "avatar-normalization-failed" | "store-unavailable" | "avatar-unavailable";

export type ProfileMetadataDto = {
	firstName: string,
	lastName: string,
	email?: string | null,
	profilePictureRef?: string | null,
};

export type RecoveryPhraseConfirmationStatusDto = {
	state: string,
	revealedAt: string | null,
	confirmedAt: string | null,
	challengeSlots: RecoveryPhraseWordSlotDto[],
	requiresFreshProof: boolean,
};

export type RecoveryPhraseFlowResultDto = {
	status: RecoveryPhraseFlowStatusDto,
	command: BackendCommandDto,
	unavailableReason: RecoveryPhraseUnavailableReasonDto | null,
};

export type RecoveryPhraseFlowStatusDto = "confirmed" | "dismissed" | "failed";

export type RecoveryPhraseUnavailableReasonDto = "native-recovery-window-timeout" | "native-recovery-window-unavailable" | "platform-unlock-required" | "fresh-proof-required" | "platform-unlock-cancelled" | "platform-unlock-authorization-failed" | "platform-unlock-timeout" | "unlock-key-binding-mismatch" | "platform-unlock-proof-mismatch" | "local-unlock-required" | "recovery-phrase-confirmation-unavailable";

export type RecoveryPhraseWordSlotDto = {
	position: number,
	expectedWordLength: number,
};

export type RelayUnavailableReasonDto = "facets-relay-url-not-configured" | "local-unlock-required" | "account-binding-required" | "account-verification-required" | "workspace-grant-required" | "runtime-material-required" | "sync-reconnecting" | "runtime-paused" | "sync-service-disabled" | "sync-service-stopped" | "sync-service-error" | "app-update-required";

export type SaveProfileRegistrationIntentRequestDto = {
	profile: ProfileMetadataDto,
};

export type SyncHistoryStopReasonDto = "relay-history-behind" | "relay-history-forked";

export type SyncLinkChallengeDto = {
	linkChallengeId: string,
	facetsAccountId: string,
	deviceId: string,
	accountPublicKey: string,
	accountPublicKeyCommitment: string,
	devicePublicKeyCommitment: string,
	challengeNonce: string,
	callbackUri: string,
	shortCode: string,
	websiteUrl: string,
	expiresAt: string,
};

export type SyncLinkChallengeResultDto = {
	status: SyncLinkChallengeStatusDto,
	challenge: SyncLinkChallengeDto | null,
	unavailableReason: SyncLinkUnavailableReasonDto | null,
};

export type SyncLinkChallengeStatusDto = "ready" | "unavailable";

export type SyncLinkOutcomeStatusDto = "pending" | "completed" | "unavailable";

export type SyncLinkUnavailableReasonDto = "sync-link-url-untrusted" | "external-browser-unavailable" | "sync-link-service-unavailable" | "sync-link-acknowledgement-invalid" | "sync-link-invalid" | "sync-link-stale" | "sync-link-expired" | "sync-link-challenge-missing" | "sync-link-conflict" | "sync-link-subject-mismatch" | "local-unlock-required" | "local-store-locked" | "local-store-not-open" | "local-onboarding-required" | "account-authority-required";

export type SyncServicePhaseDto = "disabled" | "local-only" | "waiting-for-unlock" | "waiting-for-account" | "waiting-for-verification" | "waiting-for-grant" | "waiting-for-runtime-material" | "waiting-for-relay" | "connecting" | "online" | "paused" | "backoff" | "error" | "stopped" | "update-required";

export type SyncStateDto = "offline" | "online" | "error";

export type SyncStatusDto = {
	state: SyncStateDto,
	transport: string,
	unavailableReason: RelayUnavailableReasonDto | null,
	servicePhase: SyncServicePhaseDto,
	syncWorkActive: boolean,
	pendingReconnect: boolean,
	unsentWork: UnsentWorkCountsDto,
	waits: SyncWaitDto[],
	updateDeadline: UpdateDeadlineDto | null,
};

export type SyncWaitDto = {
	spaceId: string,
	class: string,
	historyStop: SyncHistoryStopReasonDto | null,
	sinceUnixMs: number,
	epoch: number,
};

export type UnsentWorkCountsDto = {
	changes: number,
	invites: number,
	membershipSteps: number,
	uploads: number,
};

export type UpdateDeadlineDto = {
	stopsSyncingAtUnixMs: number,
	daysLeft: number,
};

export type UpdateProfileNameRequestDto = {
	firstName: string,
	lastName: string,
};
