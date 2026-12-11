export type AppRuntimeDegradedSurfaceDto = {
	surface: AppRuntimeSurfaceDto,
	unavailableReason: AppRuntimeUnavailableReasonDto,
	retryable: boolean,
};

export type AppRuntimeSnapshotDto = {
	generation: number,
	profile: QueryShellProfileResponseDto | null,
	spaces: QuerySpacesReadModelResponseDto | null,
	home: QueryHomeReadModelResponseDto | null,
	degradedSurfaces: AppRuntimeDegradedSurfaceDto[],
};

export type AppRuntimeSurfaceDto = "documents" | "home" | "profile" | "runtime" | "spaces" | "workspace" | "files" | "account-settings";

export type AppRuntimeSurfaceSnapshotDto = {
	home: QueryHomeReadModelResponseDto | null,
	profile: QueryShellProfileResponseDto | null,
	spaces: QuerySpacesReadModelResponseDto | null,
};

export type AppRuntimeUnavailableReasonDto = "account-mismatch" | "device-mismatch" | "grant-missing" | "grant-revoked" | "locked" | "portable-recovery-required" | "provider-unavailable" | "workspace-unavailable";

export type AppRuntimeUpdatedEventDto = {
	generation: number,
	invalidated: AppRuntimeSurfaceDto[],
	surfaces: AppRuntimeSurfaceSnapshotDto | null,
	retractedSpaceIds: string[],
};

export type CloudCleanupStatusDto = "in-progress" | "done" | "needs-attention";

export type HomeReadModelNotificationDto = {
	notificationId: string,
	spaceId: string | null,
	reason: HomeReadModelNotificationReasonDto,
	entityKind: string | null,
	entityId: string | null,
	summary: HomeReadModelNotificationSummaryDto,
	target?: HomeReadModelNotificationTargetDto | null,
	notificationScope: HomeReadModelNotificationScopeDto,
	readAt: string | null,
	createdAt: string,
};

export type HomeReadModelNotificationReasonDto = "space-invite-received" | "space-invite-accepted" | "space-invite-processed" | "space-invite-expired" | "space-invite-revoked" | "space-invite-denied" | "membership-action-not-applied" | "sync-conflicting-carrier" | "file-deleted-before-attach" | "membership-removal-stuck" | "space-invite-not-sent" | "account-recovered" | "teammate-activity";

export type HomeReadModelNotificationScopeDto = "local" | "network";

export type HomeReadModelNotificationSummaryDto = {
	title?: string | null,
	body?: string | null,
	displaySpaceName?: string | null,
	memberName?: string | null,
	routePath?: string | null,
};

export type HomeReadModelNotificationTargetDto = {
	spaceId: string,
	sourceProjectId: string | null,
	surface: string | null,
	itemId: string | null,
};

export type QueryHomeReadModelResponseDto = {
	notifications: HomeReadModelNotificationDto[],
	quickThoughts: QuickThoughtDto[],
};

export type QueryShellProfileResponseDto = {
	profile: ShellProfileDto,
	menuLabel: string,
};

export type QuerySpacesReadModelResponseDto = {
	spaces: SpacesReadModelSpaceDto[],
	projects: SpacesReadModelProjectDto[],
	invitePolicies: SpacesReadModelInvitePolicyDto[],
};

export type QuickThoughtDto = {
	thoughtId: string,
	text: string,
	createdAt: string,
};

export type ShellProfileDto = {
	initials: string,
	name: string,
};

export type SpaceAdmissionBlockedReasonDto = "member-limit-exceeded" | "seat-overage" | "subscription-lapsed" | "entitlement-expired" | "entitlement-unavailable";

export type SpaceAdmissionStateDto = "blocked";

export type SpaceBillingFreezeReasonDto = "seat-overage" | "storage-overage" | "subscription-lapsed" | "entitlement-expired" | "entitlement-unavailable" | "entitlement-pending";

export type SpaceBillingManagementUnavailableReasonDto = "account-link-required" | "owner-authority-required" | "space-billing-unavailable" | "billing-management-unavailable";

export type SpaceBillingNoticeDto = "manage" | "frozen-manage" | "frozen-ask-owner";

export type SpaceBillingStateDto = "active" | "frozen";

export type SpaceInviteRoleDto = "admin" | "member" | "viewer";

export type SpaceMembershipRoleDto = "owner" | "admin" | "member" | "viewer";

export type SpaceMembershipStatusDto = "active" | "joining" | "removed" | "closed" | "device-revoked";

export type SpaceRefusalReasonDto = "local-store-locked" | "local-store-not-open" | "grant-missing" | "grant-revoked" | "device-revoked" | "member-revoked" | "space-publish-denied" | "account-deleted" | "device-signed-out-of-account" | "account-deletion-pending" | "space-joining" | "document-arriving" | "documents-not-yet-available" | "document-full" | "document-too-large" | "document-not-found" | "deleted-surface-stream" | "space-closing" | "space-closed" | "stale-authority" | "operational-stream-not-enrolled" | "authority-transition-in-progress" | "membership-transition-stale" | "connection-required" | "sync-service-unavailable" | "account-link-required" | "account-verification-required" | "owner-authority-required" | "fresh-proof-required" | "native-unlock-key-required" | "invalid-role" | "owner-transfer-unavailable" | "member-limit-exceeded" | "subscription-lapsed" | "invite-role-conflict" | "invite-not-open" | "space-member-not-found" | "member-return-words-mismatch" | "member-return-request-unavailable" | "display-name-required" | "project-order-stale" | "active-membership-forget-denied" | "space-cleanup-in-progress" | "cli-grant-stale" | "provider-unavailable" | "store-unavailable" | "local-storage-full" | "capture-space-required" | "capture-date-not-understood" | "capture-priority-unknown" | "shell-surface-unavailable" | "capture-apply-outcome-unknown" | "capture-apply-response-invalid" | "unavailable";

export type SpaceStandingDto = "active" | "view-only" | "frozen" | "joining" | "closed" | "cleaning-up" | "removed" | "device-revoked";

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
