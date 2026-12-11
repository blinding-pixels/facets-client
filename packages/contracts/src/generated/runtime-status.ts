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

export type BackgroundContinuityStateDto = "inactive" | "ready" | "denied";

export type BackgroundKernelModeDto = "inactive" | "attached" | "detached";

export type BackgroundServicesStatusDto = {
	sync: BackgroundContinuityStateDto,
	reminderScheduler: BackgroundContinuityStateDto,
	notificationRouter: BackgroundContinuityStateDto,
};

export type BackgroundStatusDto = {
	authorityGeneration: number,
	reminderStates: LocalReminderStateDto[],
	mode: BackgroundKernelModeDto,
	keepaliveActive: boolean,
	attachedWindowCount: number,
	services: BackgroundServicesStatusDto,
	notificationsBlocked: boolean,
	unavailableReason: BackgroundUnavailableReasonDto | null,
};

export type BackgroundUnavailableReasonDto = "locked" | "runtime-account-binding-unavailable" | "grant-revoked" | "provider-unavailable" | "unavailable";

export type HostMaterialStateDto = "not-exposed";

export type LocalReminderStateDto = {
	spaceId: string,
	reminderId: string,
	scheduleGeneration: string,
	state: string,
	nextRemindAt: string | null,
};

export type LocalStoreStateDto = "closed" | "open" | "unavailable";

export type LocalStoreStatusDto = {
	state: LocalStoreStateDto,
	hostMaterial: HostMaterialStateDto,
};

export type RelayReadinessDto = {
	state: RelayReadinessStateDto,
	unavailableReason: RelayUnavailableReasonDto | null,
};

export type RelayReadinessStateDto = "ready" | "unconfigured" | "unavailable";

export type RelayUnavailableReasonDto = "facets-relay-url-not-configured" | "local-unlock-required" | "account-binding-required" | "account-verification-required" | "workspace-grant-required" | "runtime-material-required" | "sync-reconnecting" | "runtime-paused" | "sync-service-disabled" | "sync-service-stopped" | "sync-service-error" | "app-update-required";

export type SyncActivityDto = {
	items: SyncActivityItemDto[],
	unavailableReason: BackgroundUnavailableReasonDto | null,
};

export type SyncActivityItemDto = { kind: "changes"; count: number } | { kind: "invite"; email: string | null } | { kind: "inviteAwaitingRecipient"; email: string } | { kind: "membershipSteps"; count: number } | { kind: "upload"; name: string; percent: number | null } | { kind: "spaceSend"; recipient: string | null; percent: number } | { kind: "spaceSendRefused"; recipient: string | null };

export type SyncHistoryStopReasonDto = "relay-history-behind" | "relay-history-forked";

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
