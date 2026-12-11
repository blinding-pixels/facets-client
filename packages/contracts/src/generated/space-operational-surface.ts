export type ApplySpaceOperationalMutationRequestDto = {
	spaceId: string,
	clientMutationId: string,
	mutation: SpaceOperationalMutationDto,
	authoredAt?: string | null,
};

export type CaptureEditableKindDto = "task" | "calendar-event" | "reminder" | "thought";

export type CaptureTaskDueDto = { kind: "at"; at: string } | { kind: "date"; date: string };

export type QuerySpaceOperationalSurfacesRequestDto = {
	spaceIds: string[],
};

export type QuerySpaceOperationalSurfacesResponseDto = {
	surfaces: SpaceOperationalSurfaceDto[],
};

export type ReminderAlertActionDto = { kind: "done" } | { kind: "snooze"; until: ReminderSnoozeDto };

export type ReminderAlertActionRequestDto = {
	spaceId: string,
	reminderId: string,
	occurrence: string,
	action: ReminderAlertActionDto,
};

export type ReminderSnoozeDto = { kind: "inFifteenMinutes" } | { kind: "inAnHour" } | { kind: "tomorrow"; deviceTimeZone: string } | { kind: "at"; at: string };

export type SpaceOperationalAssigneeDto = {
	memberId: string,
	name: string,
	isMe: boolean,
};

export type SpaceOperationalEventDto = {
	id: string,
	sourceProjectId: string | null,
	title: string,
	schedule: SpaceOperationalEventScheduleDto,
	location: string | null,
	updatedAt: string,
	assignees: SpaceOperationalAssigneeDto[],
	forMe: boolean,
	recurrence: unknown,
};

export type SpaceOperationalEventScheduleDto = { kind: "at"; startAt: string; endAt: string | null; timezone: string | null } | { kind: "date"; startDate: string; endDate: string };

export type SpaceOperationalMutationDto = { kind: "createTask"; itemId?: string | null; sourceProjectId: string | null; title: string; priority: string | null; due: CaptureTaskDueDto | null; recurrenceJson?: string | null; assigneeMemberIds?: string[] } | { kind: "completeTask"; itemId: string; sourceProjectId: string | null; occurrence?: string | null } | { kind: "reopenTask"; itemId: string; sourceProjectId: string | null } | { kind: "rescheduleTask"; itemId: string; sourceProjectId: string | null; at: string; occurrence?: string | null } | { kind: "deleteTask"; itemId: string; sourceProjectId: string | null; occurrence?: string | null } | { kind: "createEvent"; itemId?: string | null; sourceProjectId: string | null; title: string; schedule: SpaceOperationalEventScheduleDto; recurrenceJson?: string | null; location: string | null; assigneeMemberIds?: string[] } | { kind: "deleteEvent"; itemId: string; sourceProjectId: string | null; occurrence?: string | null } | { kind: "createReminder"; reminderId?: string | null; sourceProjectId: string | null; title: string; remindAt: string; recurrenceJson: string | null; location: string | null; scheduleGeneration?: string | null; assigneeMemberIds?: string[] } | { kind: "dismissReminder"; reminderId: string; sourceProjectId: string | null; occurrence?: string | null } | { kind: "snoozeReminder"; reminderId: string; sourceProjectId: string | null; until: ReminderSnoozeDto; occurrence?: string | null } | { kind: "deleteReminder"; reminderId: string; sourceProjectId: string | null; occurrence?: string | null } | { kind: "assign"; itemKind: CaptureEditableKindDto; itemId: string; sourceProjectId: string | null; assigneeMemberIds: string[] };

export type SpaceOperationalMutationRefusalDto = "invalid-mutation" | "field-too-long" | "entity-id-conflict" | "entity-out-of-scope" | "time-has-passed";

export type SpaceOperationalRecordsDto = {
	tasks: SpaceOperationalTaskDto[],
	events: SpaceOperationalEventDto[],
	reminders: SpaceOperationalReminderDto[],
	schemaVersion: number,
};

export type SpaceOperationalReminderDto = {
	id: string,
	sourceProjectId: string | null,
	title: string,
	schedule: SpaceOperationalReminderScheduleDto,
	lifecycle: SpaceOperationalReminderLifecycleDto,
	location: string | null,
	updatedAt: string,
	assignees: SpaceOperationalAssigneeDto[],
	forMe: boolean,
};

export type SpaceOperationalReminderLifecycleDto = {
	firedAt: string | null,
	dismissedAt: string | null,
};

export type SpaceOperationalReminderScheduleDto = {
	remindAt: string,
	channels: string[],
	snoozedUntil: string | null,
	recurrence: unknown,
	scheduleGeneration: string,
};

export type SpaceOperationalSurfaceCommandStatusDto = "applied" | "applied-noop" | "replayed" | "refused" | "denied" | "unavailable";

export type SpaceOperationalSurfaceDto = {
	spaceId: string,
	streamId: string,
	acceptedEpoch: number | null,
	grantEpoch: number | null,
	records: SpaceOperationalRecordsDto | null,
	version: string | null,
	updatedAt: string | null,
	unavailableReason: SpaceRefusalReasonDto | null,
};

export type SpaceOperationalSurfaceMutationResultDto = {
	spaceId: string,
	streamId: string,
	acceptedEpoch: number | null,
	grantEpoch: number | null,
	status: SpaceOperationalSurfaceCommandStatusDto,
	version: string | null,
	updatedAt: string | null,
	unavailableReason: SpaceRefusalReasonDto | null,
	refusal: SpaceOperationalMutationRefusalDto | null,
	surface: SpaceOperationalSurfaceDto | null,
};

export type SpaceOperationalTaskDto = {
	id: string,
	sourceProjectId: string | null,
	title: string,
	status: SpaceOperationalTaskStatusDto,
	priority: string | null,
	due: CaptureTaskDueDto | null,
	updatedAt: string,
	assignees: SpaceOperationalAssigneeDto[],
	forMe: boolean,
	recurrence: unknown,
};

export type SpaceOperationalTaskStateDto = "todo" | "done";

export type SpaceOperationalTaskStatusDto = {
	status: SpaceOperationalTaskStateDto,
	completedAt: string | null,
};

export type SpaceRefusalReasonDto = "local-store-locked" | "local-store-not-open" | "grant-missing" | "grant-revoked" | "device-revoked" | "member-revoked" | "space-publish-denied" | "account-deleted" | "device-signed-out-of-account" | "account-deletion-pending" | "space-joining" | "document-arriving" | "documents-not-yet-available" | "document-full" | "document-too-large" | "document-not-found" | "deleted-surface-stream" | "space-closing" | "space-closed" | "stale-authority" | "operational-stream-not-enrolled" | "authority-transition-in-progress" | "membership-transition-stale" | "connection-required" | "sync-service-unavailable" | "account-link-required" | "account-verification-required" | "owner-authority-required" | "fresh-proof-required" | "native-unlock-key-required" | "invalid-role" | "owner-transfer-unavailable" | "member-limit-exceeded" | "subscription-lapsed" | "invite-role-conflict" | "invite-not-open" | "space-member-not-found" | "member-return-words-mismatch" | "member-return-request-unavailable" | "display-name-required" | "project-order-stale" | "active-membership-forget-denied" | "space-cleanup-in-progress" | "cli-grant-stale" | "provider-unavailable" | "store-unavailable" | "local-storage-full" | "capture-space-required" | "capture-date-not-understood" | "capture-priority-unknown" | "shell-surface-unavailable" | "capture-apply-outcome-unknown" | "capture-apply-response-invalid" | "unavailable";
