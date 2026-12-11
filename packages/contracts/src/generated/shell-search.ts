export type DismissShellQuickThoughtRequestDto = {
	itemId: string,
	clientMutationId: string,
};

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

export type LegalPageKindDto = "privacy" | "terms" | "refunds";

export type MarkShellNotificationReadRequestDto = {
	notificationId: string,
};

export type NotificationSoundDto = {
	fileName: string | null,
};

export type NotificationSoundSaveRequestDto = {
	samples: (number | null)[] | null,
	sampleRate: number,
};

export type QueryHomeReadModelResponseDto = {
	notifications: HomeReadModelNotificationDto[],
	quickThoughts: QuickThoughtDto[],
};

export type QuerySearchContextDto = {
	routeKind: string,
	spaceId?: string | null,
	sourceProjectId?: string | null,
};

export type QuerySearchRequestDto = {
	query: string,
	limit?: number | null,
	context?: QuerySearchContextDto | null,
};

export type QuerySearchResponseDto = {
	results: SearchResultDto[],
};

export type QueryShellProfileRequestDto = Record<string, never>;

export type QueryShellProfileResponseDto = {
	profile: ShellProfileDto,
	menuLabel: string,
};

export type QuickThoughtDto = {
	thoughtId: string,
	text: string,
	createdAt: string,
};

export type SearchResultDto = {
	id: string,
	kind: string,
	title: string,
	subtitle: string | null,
	snippet: SearchResultSnippetDto | null,
	target: SearchResultTargetDto,
	spaceId: string | null,
	sourceProjectId: string | null,
};

export type SearchResultSnippetDto = {
	text: string,
	matchedRanges: SearchResultSnippetRangeDto[],
	source: string,
};

export type SearchResultSnippetRangeDto = {
	start: number,
	end: number,
};

export type SearchResultTargetDto = { kind: "home-section"; surface: string; itemId: string | null; entityKind: string | null } | { kind: "space-overview"; spaceId: string; surface: string; itemId: string | null; entityKind: string | null; fileId: string | null } | { kind: "project-surface"; spaceId: string; sourceProjectId: string; surface: string; itemId: string | null; entityKind: string | null; documentId: string | null; fileId: string | null };

export type ShellMutationResultDto = {
	status: ShellMutationStatusDto,
	unavailableReason: SpaceRefusalReasonDto | null,
	shellState: ShellStateMutationEnvelopeDto | null,
};

export type ShellMutationStatusDto = "applied" | "unavailable";

export type ShellProfileDto = {
	initials: string,
	name: string,
};

export type ShellStateMutationEnvelopeDto = {
	shellStateGeneration: number,
	homeReadModel: QueryHomeReadModelResponseDto,
};

export type SpaceRefusalReasonDto = "local-store-locked" | "local-store-not-open" | "grant-missing" | "grant-revoked" | "device-revoked" | "member-revoked" | "space-publish-denied" | "account-deleted" | "device-signed-out-of-account" | "account-deletion-pending" | "space-joining" | "document-arriving" | "documents-not-yet-available" | "document-full" | "document-too-large" | "document-not-found" | "deleted-surface-stream" | "space-closing" | "space-closed" | "stale-authority" | "operational-stream-not-enrolled" | "authority-transition-in-progress" | "membership-transition-stale" | "connection-required" | "sync-service-unavailable" | "account-link-required" | "account-verification-required" | "owner-authority-required" | "fresh-proof-required" | "native-unlock-key-required" | "invalid-role" | "owner-transfer-unavailable" | "member-limit-exceeded" | "subscription-lapsed" | "invite-role-conflict" | "invite-not-open" | "space-member-not-found" | "member-return-words-mismatch" | "member-return-request-unavailable" | "display-name-required" | "project-order-stale" | "active-membership-forget-denied" | "space-cleanup-in-progress" | "cli-grant-stale" | "provider-unavailable" | "store-unavailable" | "local-storage-full" | "capture-space-required" | "capture-date-not-understood" | "capture-priority-unknown" | "shell-surface-unavailable" | "capture-apply-outcome-unknown" | "capture-apply-response-invalid" | "unavailable";
