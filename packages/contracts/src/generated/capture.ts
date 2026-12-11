export type CaptureAssigneeChoiceDto = {
	typed: string,
	matched: boolean,
	members: CaptureAssigneeMemberDto[],
};

export type CaptureAssigneeMemberDto = {
	memberId: string,
	name: string,
};

export type CaptureCalendarEventDraftDto = {
	title: string | null,
	schedule: CaptureEventScheduleDto | null,
	alertAt: string | null,
	dateText: string | null,
	timeText: string | null,
	endTimeText: string | null,
	durationMinutes: number | null,
	location: string | null,
	recurrenceText: string | null,
	recurrenceStartText: string | null,
	recurrenceEndText: string | null,
	recurrenceExceptions: CaptureRecurrenceExceptionDto[],
	alertOffsetMinutes: number[],
	attendees: string[],
};

export type CaptureEditableDraftDto = { kind: "task"; title: string; recurrence?: CaptureRecurrenceDto | null; due: CaptureTaskDueDto | null; dueDateText: string | null; dueTimeText: string | null; priority: CaptureTaskPriorityDto | null } | { kind: "calendar-event"; title: string; recurrence?: CaptureRecurrenceDto | null; schedule: CaptureEventScheduleDto | null; dateText: string | null; timeText: string | null; endTimeText: string | null; durationMinutes: number | null; location: string | null } | { kind: "reminder"; title: string; recurrence?: CaptureRecurrenceDto | null; remindAt: string | null; remindAtText: string | null; location: string | null } | { kind: "thought"; text: string };

export type CaptureEditableKindDto = "task" | "calendar-event" | "reminder" | "thought";

export type CaptureEditablePreviewDraftDto = { kind: "task"; title: string; recurrence?: CaptureRecurrenceDto | null; due: CaptureTaskDueDto | null; dueDateText: string | null; dueTimeText: string | null; priority: CaptureTaskPriorityDto | null } | { kind: "calendar-event"; title: string; recurrence?: CaptureRecurrenceDto | null; schedule: CaptureEventScheduleDto | null; dateText: string | null; timeText: string | null; endTimeText: string | null; durationMinutes: number | null; location: string | null } | { kind: "reminder"; title: string; recurrence?: CaptureRecurrenceDto | null; remindAt: string | null; remindAtText: string | null; location: string | null } | { kind: "thought"; text: string };

export type CaptureEventEndDto = {
	endAt: string | null,
};

export type CaptureEventEndRequestDto = {
	startAt: string,
	endAt: string,
	movedStartAt: string,
	timezone: string,
};

export type CaptureEventScheduleDto = { kind: "at"; startAt: string; endAt: string | null } | { kind: "date"; startDate: string; endDate: string };

export type CaptureIntentCandidateDto = {
	kind: CaptureEditableKindDto,
	score: number,
};

export type CapturePreviewRequestDto = {
	text: string,
	nowIso?: string | null,
	timezone: string,
	locale?: string | null,
	knownAssignees?: string[] | null,
	scope?: CaptureSurfaceScopeDto | null,
	pickedTimeAt?: string | null,
	pickedEndTimeAt?: string | null,
};

export type CapturePreviewResultDto = { kind: "task"; confidence: number; candidates: CaptureIntentCandidateDto[]; task: CaptureTaskDraftDto; draft: CaptureEditablePreviewDraftDto; warnings: CapturePreviewWarningDto[] } | { kind: "calendar-event"; confidence: number; candidates: CaptureIntentCandidateDto[]; event: CaptureCalendarEventDraftDto; draft: CaptureEditablePreviewDraftDto; warnings: CapturePreviewWarningDto[] } | { kind: "reminder"; confidence: number; candidates: CaptureIntentCandidateDto[]; reminder: CaptureReminderDraftDto; draft: CaptureEditablePreviewDraftDto; warnings: CapturePreviewWarningDto[] } | { kind: "thought"; confidence: number; candidates: CaptureIntentCandidateDto[]; thought: CaptureThoughtDraftDto; draft: CaptureEditablePreviewDraftDto; warnings: CapturePreviewWarningDto[] } | { kind: "ambiguous"; confidence: number; candidates: CaptureIntentCandidateDto[]; warnings: CapturePreviewWarningDto[] } | { kind: "unsupported"; confidence: number; candidates: CaptureIntentCandidateDto[]; unavailableReason: CapturePreviewUnavailableReasonDto; warnings: CapturePreviewWarningDto[] };

export type CapturePreviewUnavailableReasonDto = "capture-text-required" | "capture-preview-unavailable";

export type CapturePreviewWarningDto = {
	code: string,
	severity: CapturePreviewWarningSeverityDto,
	message: string,
};

export type CapturePreviewWarningSeverityDto = "info" | "warning" | "error";

export type CaptureRecurrenceDto = {
	rrule: string | null,
	timezone: string,
	label: string,
	exdates: string[],
};

export type CaptureRecurrenceExceptionDto = {
	raw: string,
	condition: string | null,
	action: string | null,
};

export type CaptureRecurrenceWeekdayDto = "monday" | "tuesday" | "wednesday" | "thursday" | "friday" | "saturday" | "sunday";

export type CaptureReminderDraftDto = {
	title: string,
	remindAt: string | null,
	remindAtText: string | null,
	recurrence: CaptureReminderRecurrenceDto | null,
	recurrenceStartText: string | null,
	recurrenceEndText: string | null,
	recurrenceExceptions: CaptureRecurrenceExceptionDto[],
	recurrenceWindowText: string | null,
	location: string | null,
	contextHint: string | null,
};

export type CaptureReminderFrequencyDto = "daily" | "weekly" | "monthly" | "yearly";

export type CaptureReminderRecurrenceDto = {
	frequency: CaptureReminderFrequencyDto,
	interval: number,
	days: CaptureRecurrenceWeekdayDto[] | null,
};

export type CaptureResolvableDraftDto = { kind: "task"; title: string; recurrence?: CaptureRecurrenceDto | null; due: CaptureTaskDueDto | null; dueDateText: string | null; dueTimeText: string | null; priority: CaptureTaskPriorityDto | null } | { kind: "calendar-event"; title: string; recurrence?: CaptureRecurrenceDto | null; schedule: CaptureEventScheduleDto | null; dateText: string | null; timeText: string | null; endTimeText: string | null; durationMinutes: number | null; location: string | null } | { kind: "reminder"; title: string; recurrence?: CaptureRecurrenceDto | null; remindAt: string | null; remindAtText: string | null; location: string | null };

export type CaptureResolveRequestDto = {
	sourceText: string,
	draft: CaptureResolvableDraftDto,
	nowIso?: string | null,
	timezone: string,
	scope: CaptureSurfaceScopeDto,
};

export type CaptureResolveResponseDto = {
	status: CaptureResolveStatusDto,
	capture: ResolvedCaptureDto | null,
	unavailableReason: SpaceRefusalReasonDto | null,
};

export type CaptureResolveStatusDto = "resolved" | "unavailable";

export type CaptureResolveWarningDto = "date-not-understood" | "saved-as-task" | "end-time-not-understood";

export type CaptureSubmitRequestDto = {
	clientMutationId: string,
	sourceText: string,
	draft: CaptureEditableDraftDto,
	nowIso?: string | null,
	timezone: string,
	locale?: string | null,
	scope: CaptureSurfaceScopeDto,
	captureApplyCapability?: string | null,
	assigneeMemberIds?: string[],
};

export type CaptureSubmitResponseDto = {
	status: CaptureSubmitStatusDto,
	kind: CaptureEditableKindDto | null,
	message: string,
	unavailableReason: SpaceRefusalReasonDto | null,
	shellState: ShellStateMutationEnvelopeDto | null,
};

export type CaptureSubmitStatusDto = "applied" | "unavailable";

export type CaptureSurfaceScopeDto = { kind: "home"; label: string } | { kind: "space"; label: string; spaceId: string } | { kind: "project"; label: string; spaceId: string; projectId: string };

export type CaptureTaskDraftDto = {
	title: string,
	assignees: string[],
	assigneeChoices: CaptureAssigneeChoiceDto[],
	projectHint: string | null,
	tags: string[],
	priority: CaptureTaskPriorityDto | null,
	status: string | null,
	due: CaptureTaskDueDto | null,
	dueDateText: string | null,
	dueTimeText: string | null,
	durationText: string | null,
	recurrenceText: string | null,
	recurrenceStartText: string | null,
	recurrenceEndText: string | null,
	recurrenceExceptions: CaptureRecurrenceExceptionDto[],
};

export type CaptureTaskDueDto = { kind: "at"; at: string } | { kind: "date"; date: string };

export type CaptureTaskPriorityDto = "high" | "medium" | "low";

export type CaptureThoughtDraftDto = {
	text: string,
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

export type QueryHomeReadModelResponseDto = {
	notifications: HomeReadModelNotificationDto[],
	quickThoughts: QuickThoughtDto[],
};

export type QuickThoughtDto = {
	thoughtId: string,
	text: string,
	createdAt: string,
};

export type RecordCaptureSpaceRequestDto = {
	spaceId: string,
};

export type ResolvedCaptureDraftDto = { kind: "task"; title: string; due: CaptureTaskDueDto | null; priority: string | null } | { kind: "calendar-event"; title: string; schedule: CaptureEventScheduleDto; timezone: string; location: string | null } | { kind: "reminder"; title: string; remindAt: string; location: string | null };

export type ResolvedCaptureDto = {
	recurrence: CaptureRecurrenceDto | null,
	spaceId: string,
	sourceProjectId: string | null,
	draft: ResolvedCaptureDraftDto,
	warnings: CaptureResolveWarningDto[],
};

export type ShellStateMutationEnvelopeDto = {
	shellStateGeneration: number,
	homeReadModel: QueryHomeReadModelResponseDto,
};

export type SpaceRefusalReasonDto = "local-store-locked" | "local-store-not-open" | "grant-missing" | "grant-revoked" | "device-revoked" | "member-revoked" | "space-publish-denied" | "account-deleted" | "device-signed-out-of-account" | "account-deletion-pending" | "space-joining" | "document-arriving" | "documents-not-yet-available" | "document-full" | "document-too-large" | "document-not-found" | "deleted-surface-stream" | "space-closing" | "space-closed" | "stale-authority" | "operational-stream-not-enrolled" | "authority-transition-in-progress" | "membership-transition-stale" | "connection-required" | "sync-service-unavailable" | "account-link-required" | "account-verification-required" | "owner-authority-required" | "fresh-proof-required" | "native-unlock-key-required" | "invalid-role" | "owner-transfer-unavailable" | "member-limit-exceeded" | "subscription-lapsed" | "invite-role-conflict" | "invite-not-open" | "space-member-not-found" | "member-return-words-mismatch" | "member-return-request-unavailable" | "display-name-required" | "project-order-stale" | "active-membership-forget-denied" | "space-cleanup-in-progress" | "cli-grant-stale" | "provider-unavailable" | "store-unavailable" | "local-storage-full" | "capture-space-required" | "capture-date-not-understood" | "capture-priority-unknown" | "shell-surface-unavailable" | "capture-apply-outcome-unknown" | "capture-apply-response-invalid" | "unavailable";
