export type AcceptSpaceInviteAdmissionDto = "pre-admitted" | "claimed" | "accept-on-admitted-device" | "sent-to-old-device";

export type AcceptSpaceInviteRequestDto = {
	inviteId: string,
};

export type AcceptSpaceInviteResponseDto = {
	status: AcceptSpaceInviteStatusDto,
	unavailableReason: AcceptSpaceInviteUnavailableReasonDto | null,
	admission: AcceptSpaceInviteAdmissionDto | null,
};

export type AcceptSpaceInviteStatusDto = "applied" | "unavailable";

export type AcceptSpaceInviteUnavailableReasonDto = "account-verification-required" | "connection-required" | "local-store-locked" | "local-store-not-open" | "invite-expired" | "invite-revoked" | "invite-material-required" | "space-grant-required" | "space-authority-unavailable" | "invite-unavailable";

export type AccountBillingPageDto = "device-linking" | "personal-storage" | "manage-all";

export type ApproveSpaceMemberReturnRequestDto = {
	spaceId: string,
	requestId: string,
	words: string,
	clientMutationId: string,
};

export type CancelSpaceInviteRequestDto = {
	spaceId: string,
	inviteId: string,
	clientMutationId: string,
};

export type CloudCleanupStatusDto = "in-progress" | "done" | "needs-attention";

export type CreateProjectPresentationDefaultsDto = {
	isPinned?: boolean | null,
};

export type CreateProjectRequestDto = {
	spaceId: string,
	name: string,
	clientMutationId: string,
	presentation?: CreateProjectPresentationDefaultsDto | null,
};

export type CreateProjectResponseDto = {
	status: SpaceProjectMutationStatusDto,
	projectId: string | null,
	unavailableReason: SpaceRefusalReasonDto | null,
	denialReason: SpaceRefusalReasonDto | null,
};

export type CreateSpacePresentationDefaultsDto = {
	colorTone?: SpaceToneDto | null,
};

export type CreateSpaceRequestDto = {
	name: string,
	clientMutationId: string,
	presentation?: CreateSpacePresentationDefaultsDto | null,
};

export type CreateSpaceResponseDto = {
	status: SpaceProjectMutationStatusDto,
	spaceId: string | null,
	unavailableReason: SpaceRefusalReasonDto | null,
	denialReason: SpaceRefusalReasonDto | null,
};

export type DeleteSpaceRequestDto = {
	spaceId: string,
	clientMutationId: string,
};

export type DeliveredInviteDiscoveryDto = {
	attemptedAtUnixMs: number,
	status: DeliveredInviteDiscoveryStatusDto,
	unavailableReason: DeliveredInviteDiscoveryUnavailableReasonDto | null,
	relayPackageCount: number | null,
	materializedInviteCount: number,
	packages: DeliveredInviteDiscoveryPackageDto[],
};

export type DeliveredInviteDiscoveryPackageDto = {
	envelopeId: string,
	recipientClaimHandle: string,
	state: DeliveredInviteDiscoveryPackageStateDto,
	reason: DeliveredInviteDiscoveryUnavailableReasonDto | null,
};

export type DeliveredInviteDiscoveryPackageStateDto = "materialized" | "already-materialized" | "materialization-failed";

export type DeliveredInviteDiscoveryStatusDto = "applied" | "unavailable";

export type DeliveredInviteDiscoveryUnavailableReasonDto = "account-verification-required" | "account-verification-unavailable" | "account-session-invalid" | "account-session-expired" | "account-link-required" | "local-store-locked" | "local-store-not-open" | "local-unlock-required" | "cloud-session-required" | "relay-unavailable" | "facets-relay-url-not-configured" | "identity-assertion-required" | "identity-assertion-invalid" | "invite-invalid" | "sync-epoch-mismatch" | "store-unavailable";

export type ForgetSpaceRequestDto = {
	spaceId: string,
	clientMutationId?: string | null,
};

export type ForgetSpaceResponseDto = {
	status: SpaceProjectMutationStatusDto,
	unavailableReason: SpaceRefusalReasonDto | null,
	denialReason: SpaceRefusalReasonDto | null,
};

export type InviteSpaceMemberRequestDto = {
	spaceId: string,
	email: string,
	role: SpaceInviteRoleDto,
	clientMutationId: string,
};

export type InviteVerificationUnavailableReasonDto = "identity-assertion-publication-pending" | "identity-assertion-publication-failed";

export type OpenAccountBillingRequestDto = {
	page: AccountBillingPageDto,
};

export type OpenSpaceBillingRequestDto = {
	spaceId: string,
};

export type OpenSpaceBillingResponseDto = {
	status: OpenSpaceBillingStatusDto,
	unavailableReason: OpenSpaceBillingUnavailableReasonDto | null,
};

export type OpenSpaceBillingStatusDto = "opened" | "unavailable";

export type OpenSpaceBillingUnavailableReasonDto = "invalid-space-billing-request" | "account-link-required" | "owner-authority-required" | "external-browser-unavailable" | "space-billing-unavailable" | "billing-url-untrusted" | "billing-management-unavailable";

export type OpenSpaceRequestDto = {
	spaceId: string,
};

export type OwnMemberReturnRequestDto = {
	spaceId: string,
	requestId: string,
	verificationWords: string[],
	state: OwnMemberReturnRequestStateDto,
};

export type OwnMemberReturnRequestStateDto = "awaiting-confirmation" | "unavailable";

export type PendingMemberReturnRequestDto = {
	requestId: string,
	memberId: string,
	role: SpaceMembershipRoleDto,
};

export type QueryOwnMemberReturnRequestsRequestDto = Record<string, never>;

export type QueryOwnMemberReturnRequestsResponseDto = {
	requests: OwnMemberReturnRequestDto[],
};

export type QueryPendingSpaceInvitesRequestDto = Record<string, never>;

export type QueryPendingSpaceInvitesResponseDto = {
	invites: RecipientPendingSpaceInviteDto[],
	processing: RecipientClaimedInviteProcessingDto[],
	verificationUnavailableReason: InviteVerificationUnavailableReasonDto | null,
	discovery: DeliveredInviteDiscoveryDto | null,
};

export type QuerySpaceDetailRequestDto = {
	spaceId: string,
};

export type QuerySpaceMemberReturnRequestsRequestDto = {
	spaceId: string,
};

export type QuerySpaceMemberReturnRequestsResponseDto = {
	requests: PendingMemberReturnRequestDto[],
};

export type QuerySpaceStorageRequestDto = {
	spaceId: string,
};

export type QuerySpaceStorageResponseDto = {
	summary: SpaceStorageSummaryDto | null,
	unavailableReason: SpaceStorageUnavailableReasonDto | null,
};

export type QuerySpacesReadModelResponseDto = {
	spaces: SpacesReadModelSpaceDto[],
	projects: SpacesReadModelProjectDto[],
	invitePolicies: SpacesReadModelInvitePolicyDto[],
};

export type RecipientClaimedInviteProcessingDto = {
	inviteId: string,
	spaceId: string,
	displaySpaceName: string,
	inviterDisplayName: string | null,
	role: SpaceInviteRoleDto,
	acceptedAtUnixMs: number,
	expiresAtUnixMs: number,
	processingState: RecipientClaimedInviteProcessingStateDto,
	inviteState: RecipientInviteStateDto,
};

export type RecipientClaimedInviteProcessingStateDto = "waiting-for-authority" | "processed" | "unavailable" | "expired" | "denied" | "superseded" | "cancelled" | "space-closed" | "sent-to-old-device";

export type RecipientInviteStateDto = "pending" | "pre-admitted" | "claimed" | "revoked" | "expired" | "denied" | "superseded" | "space-closed" | "sent-to-old-device";

export type RecipientPendingSpaceInviteDto = {
	inviteId: string,
	spaceId: string,
	rejoining: boolean,
	displaySpaceName: string,
	role: SpaceInviteRoleDto,
	inviterDisplayName: string | null,
	expiresAtUnixMs: number,
	inviteState: RecipientInviteStateDto,
};

export type RemoveSpaceMemberRequestDto = {
	spaceId: string,
	memberId: string,
	clientMutationId: string,
};

export type ReorderSpaceProjectsRequestDto = {
	spaceId: string,
	orderedProjectIds: string[],
};

export type ReorderSpaceProjectsResponseDto = {
	status: SpaceProjectMutationStatusDto,
	unavailableReason: SpaceRefusalReasonDto | null,
	denialReason: SpaceRefusalReasonDto | null,
};

export type RetryMembershipActionRequestDto = {
	spaceId: string,
	actionId: string,
};

export type SpaceAdmissionBlockedReasonDto = "member-limit-exceeded" | "seat-overage" | "subscription-lapsed" | "entitlement-expired" | "entitlement-unavailable";

export type SpaceAdmissionStateDto = "blocked";

export type SpaceBillingFreezeReasonDto = "seat-overage" | "storage-overage" | "subscription-lapsed" | "entitlement-expired" | "entitlement-unavailable" | "entitlement-pending";

export type SpaceBillingManagementUnavailableReasonDto = "account-link-required" | "owner-authority-required" | "space-billing-unavailable" | "billing-management-unavailable";

export type SpaceBillingNoticeDto = "manage" | "frozen-manage" | "frozen-ask-owner";

export type SpaceBillingStateDto = "active" | "frozen";

export type SpaceDetailReadModelDto = {
	space: SpacesReadModelSpaceDto,
	projects: SpacesReadModelProjectDto[],
	invitePolicy: SpacesReadModelInvitePolicyDto | null,
	members: SpacesReadModelMemberDto[],
	openInvites: SpacesReadModelOpenInviteDto[],
};

export type SpaceInviteDeliveryDto = "waiting-for-connection" | "space-full" | "billing-blocked" | "sending" | "sent";

export type SpaceInviteRoleDto = "admin" | "member" | "viewer";

export type SpaceMembershipMutationResultDto = {
	status: SpaceMembershipMutationStatusDto,
	clientMutationId: string | null,
	mutationKind: string | null,
	unavailableReason: SpaceRefusalReasonDto | null,
	denialReason: SpaceRefusalReasonDto | null,
};

export type SpaceMembershipMutationStatusDto = "applied" | "pending" | "replayed" | "denied" | "unavailable";

export type SpaceMembershipRoleDto = "owner" | "admin" | "member" | "viewer";

export type SpaceMembershipStatusDto = "active" | "joining" | "removed" | "closed" | "device-revoked";

export type SpaceProjectMutationStatusDto = "applied" | "replayed" | "denied" | "unavailable";

export type SpaceRefusalReasonDto = "local-store-locked" | "local-store-not-open" | "grant-missing" | "grant-revoked" | "device-revoked" | "member-revoked" | "space-publish-denied" | "account-deleted" | "device-signed-out-of-account" | "account-deletion-pending" | "space-joining" | "document-arriving" | "documents-not-yet-available" | "document-full" | "document-too-large" | "document-not-found" | "deleted-surface-stream" | "space-closing" | "space-closed" | "stale-authority" | "operational-stream-not-enrolled" | "authority-transition-in-progress" | "membership-transition-stale" | "connection-required" | "sync-service-unavailable" | "account-link-required" | "account-verification-required" | "owner-authority-required" | "fresh-proof-required" | "native-unlock-key-required" | "invalid-role" | "owner-transfer-unavailable" | "member-limit-exceeded" | "subscription-lapsed" | "invite-role-conflict" | "invite-not-open" | "space-member-not-found" | "member-return-words-mismatch" | "member-return-request-unavailable" | "display-name-required" | "project-order-stale" | "active-membership-forget-denied" | "space-cleanup-in-progress" | "cli-grant-stale" | "provider-unavailable" | "store-unavailable" | "local-storage-full" | "capture-space-required" | "capture-date-not-understood" | "capture-priority-unknown" | "shell-surface-unavailable" | "capture-apply-outcome-unknown" | "capture-apply-response-invalid" | "unavailable";

export type SpaceStandingDto = "active" | "view-only" | "frozen" | "joining" | "closed" | "cleaning-up" | "removed" | "device-revoked";

export type SpaceStoragePoolDto = "space" | "account";

export type SpaceStorageSummaryDto = {
	spaceId: string,
	pool: SpaceStoragePoolDto,
	filesBytes: number,
	usedBytes: number | null,
	limitBytes: number | null,
	observedAtUnixMs: number,
};

export type SpaceStorageUnavailableReasonDto = "not-seen-yet";

export type SpaceToneDto = "primary" | "blue" | "green" | "muted";

export type SpacesReadModelAdmissionStatusDto = {
	state: SpaceAdmissionStateDto,
	reason: SpaceAdmissionBlockedReasonDto,
	updatedAtUnixMs: number,
};

export type SpacesReadModelBillingStatusDto = {
	state: SpaceBillingStateDto,
	freezeReason: SpaceBillingFreezeReasonDto | null,
	canManageBilling: boolean,
	managementUnavailableReason: SpaceBillingManagementUnavailableReasonDto | null,
	notice: SpaceBillingNoticeDto | null,
};

export type SpacesReadModelDocumentInstallStatusDto = {
	admissionEpoch: number,
	installedDocumentCount: number,
	totalDocumentCount: number,
};

export type SpacesReadModelInvitePolicyDto = {
	spaceId: string,
	canInvite: boolean,
	defaultRole: SpaceInviteRoleDto,
	availableRoles: SpaceInviteRoleDto[],
	unavailableReason: SpaceRefusalReasonDto | null,
	helperText: string,
};

export type SpacesReadModelLifecycleStatusDto = {
	admission: SpacesReadModelAdmissionStatusDto | null,
	documentInstall: SpacesReadModelDocumentInstallStatusDto | null,
};

export type SpacesReadModelMemberDto = {
	spaceId: string,
	memberId: string,
	name: string,
	email: string | null,
	pictureDataUrl: string | null,
	role: SpaceMembershipRoleDto,
	canRemove: boolean,
	verified: boolean,
	identityUnconfirmed: boolean,
	canVerify: boolean,
};

export type SpacesReadModelOpenInviteDto = {
	spaceId: string,
	inviteId: string,
	email: string | null,
	role: SpaceMembershipRoleDto,
	expiresAtUnixMs: number,
	delivery: SpaceInviteDeliveryDto,
};

export type SpacesReadModelProjectDto = {
	spaceId: string,
	sourceProjectId: string,
	name: string,
	visibleOrder: number,
	isPinned: boolean,
	isAccessible: boolean,
};

export type SpacesReadModelSpaceDto = {
	spaceId: string,
	name: string,
	colorTone: SpaceToneDto,
	membershipRole: SpaceMembershipRoleDto,
	membershipStatus: SpaceMembershipStatusDto,
	standing: SpaceStandingDto,
	cloudCleanupStatus: CloudCleanupStatusDto | null,
	canDelete: boolean,
	canPublish: boolean,
	billingStatus: SpacesReadModelBillingStatusDto,
	lifecycleStatus: SpacesReadModelLifecycleStatusDto,
};

export type UpdateSpaceMemberRoleRequestDto = {
	spaceId: string,
	memberId: string,
	role: SpaceInviteRoleDto,
	clientMutationId: string,
};
