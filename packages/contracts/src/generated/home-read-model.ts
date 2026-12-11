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

export type QueryHomeReadModelRequestDto = Record<string, never>;

export type QueryHomeReadModelResponseDto = {
	notifications: HomeReadModelNotificationDto[],
	quickThoughts: QuickThoughtDto[],
};

export type QuickThoughtDto = {
	thoughtId: string,
	text: string,
	createdAt: string,
};
