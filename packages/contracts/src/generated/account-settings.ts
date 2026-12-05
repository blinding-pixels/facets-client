export type AccountClockDto = "automatic" | "twelve-hour" | "twenty-four-hour";

export type AccountDeletionBlockingSpaceDto = {
	spaceId: string,
	name: string,
	role: AccountDeletionSpaceRoleDto,
};

export type AccountDeletionConfirmationDto = "touch-id" | "recovery-phrase";

export type AccountDeletionDeniedReasonDto = "spaces-remain" | "not-linked" | "vault-key-required";

export type AccountDeletionSpaceRoleDto = "owner" | "member";

export type AccountDeletionStateDto = {
	status: AccountDeletionStatusDto,
	blockingSpaces: AccountDeletionBlockingSpaceDto[],
	stillBilling: AccountDeletionStillBillingDto,
};

export type AccountDeletionStatusDto = "not-linked" | "available" | "blocked" | "deleting" | "relay-refused" | "deleted";

export type AccountDeletionStillBillingDto = {
	personalStorage: boolean,
	spaceNames: string[],
};

export type AccountDeviceDto = {
	deviceId: string,
	name: string,
	thisDevice: boolean,
	handingOver: boolean,
};

export type AccountDeviceMutationResultDto = {
	status: BackendCommandStatusDto,
	refusal: AccountDeviceRefusalDto | null,
};

export type AccountDeviceRefusalDto = "device-limit-reached" | "code-invalid" | "code-expired" | "code-used" | "cancelled" | "other-account" | "message-refused" | "locked" | "connection-required" | "not-one-of-your-devices" | "this-device" | "removal-pending" | "unavailable";

export type AccountDevicesDto = {
	available: boolean,
	devices: AccountDeviceDto[],
	devicesAllowed: number,
	overDeviceLimit: boolean,
};

export type AccountHolidayRegionDto = {
	code: string,
	name: string,
	parentCode: string | null,
};

export type AccountHolidaysDto = { mode: "off" } | { mode: "automatic" } | { mode: "region"; region: string };

export type AccountSettingDeniedReasonDto = "value-kind-mismatch" | "time-zone-unknown" | "time-of-day-invalid" | "weekdays-repeated" | "minutes-out-of-range" | "holiday-region-unknown";

export type AccountSettingDto = {
	setting: AccountSettingKeyDto,
	section: AccountSettingsSectionDto,
	kind: AccountSettingKindDto,
	value: AccountSettingValueDto,
	defaultValue: AccountSettingValueDto,
	isDefault: boolean,
};

export type AccountSettingKeyDto = "time-zone" | "clock" | "week-start" | "weekend-days" | "day-start" | "default-notification-time" | "default-event-length" | "morning" | "afternoon" | "evening" | "tonight" | "after-work" | "breakfast" | "brunch" | "lunch" | "afternoon-tea" | "dinner" | "drinks" | "holidays" | "sounds" | "delete-account";

export type AccountSettingKindDto = { kind: "timeZone" } | { kind: "clock" } | { kind: "weekday" } | { kind: "weekdays" } | { kind: "timeOfDay" } | { kind: "minutes"; min: number; max: number; step: number } | { kind: "holidays" } | { kind: "onOff" } | { kind: "action" };

export type AccountSettingMutationStatusDto = "applied" | "replayed" | "denied" | "unavailable";

export type AccountSettingValueDto = { kind: "timeZone"; value: string | null } | { kind: "clock"; value: AccountClockDto } | { kind: "weekday"; value: AccountWeekdayDto } | { kind: "weekdays"; value: AccountWeekdayDto[] } | { kind: "timeOfDay"; value: string } | { kind: "minutes"; value: number } | { kind: "holidays"; value: AccountHolidaysDto } | { kind: "onOff"; value: boolean } | { kind: "accountDeletion"; value: AccountDeletionStateDto };

export type AccountSettingsDto = {
	status: AccountSettingsStatusDto,
	settings: AccountSettingDto[],
	effectiveTimeZone: string,
	automaticHolidayRegion: string | null,
	timeZones: string[],
	holidayRegions: AccountHolidayRegionDto[],
	unavailableReason: SpaceRefusalReasonDto | null,
};

export type AccountSettingsSectionDto = "date-and-time" | "reminders-and-events" | "times-of-day" | "meal-times" | "holidays" | "sounds" | "account";

export type AccountSettingsStatusDto = "available" | "unavailable";

export type AccountStorageDto = {
	available: boolean,
	usedBytes: number,
	limitBytes: number,
};

export type AccountWeekdayDto = "monday" | "tuesday" | "wednesday" | "thursday" | "friday" | "saturday" | "sunday";

export type BackendCommandStatusDto = "applied" | "unavailable";

export type DeleteAccountRequestDto = {
	clientMutationId: string,
	confirmWith?: AccountDeletionConfirmationDto | null,
};

export type DeleteAccountResponseDto = {
	status: AccountSettingMutationStatusDto,
	clientMutationId: string,
	mutationKind: string,
	deletion: AccountDeletionStateDto | null,
	denialReason: AccountDeletionDeniedReasonDto | null,
	unavailableReason: SpaceRefusalReasonDto | null,
};

export type HostMutationGenerationDto = {
	generation: number,
};

export type QueryAccountDevicesRequestDto = Record<string, never>;

export type QueryAccountSettingsRequestDto = {
	deviceTimeZone: string,
};

export type QueryAccountStorageRequestDto = Record<string, never>;

export type RemoveAccountDeviceRequestDto = {
	deviceId: string,
};

export type SetAccountSettingRequestDto = {
	setting: AccountSettingKeyDto,
	value: AccountSettingValueDto | null,
	clientMutationId: string,
};

export type SetAccountSettingResponseDto = {
	status: AccountSettingMutationStatusDto,
	clientMutationId: string,
	mutationKind: string,
	generation: HostMutationGenerationDto | null,
	denialReason: AccountSettingDeniedReasonDto | null,
	unavailableReason: SpaceRefusalReasonDto | null,
};

export type SpaceRefusalReasonDto = "local-store-locked" | "local-store-not-open" | "grant-missing" | "grant-revoked" | "device-revoked" | "member-revoked" | "space-publish-denied" | "account-deleted" | "device-signed-out-of-account" | "account-deletion-pending" | "space-joining" | "document-arriving" | "documents-not-yet-available" | "document-full" | "document-too-large" | "document-not-found" | "deleted-surface-stream" | "space-closing" | "space-closed" | "stale-authority" | "operational-stream-not-enrolled" | "authority-transition-in-progress" | "membership-transition-stale" | "connection-required" | "sync-service-unavailable" | "account-link-required" | "account-verification-required" | "owner-authority-required" | "fresh-proof-required" | "native-unlock-key-required" | "invalid-role" | "owner-transfer-unavailable" | "member-limit-exceeded" | "subscription-lapsed" | "invite-role-conflict" | "invite-not-open" | "space-member-not-found" | "member-return-words-mismatch" | "member-return-request-unavailable" | "display-name-required" | "project-order-stale" | "active-membership-forget-denied" | "space-cleanup-in-progress" | "cli-grant-stale" | "provider-unavailable" | "store-unavailable" | "local-storage-full" | "capture-space-required" | "capture-date-not-understood" | "capture-priority-unknown" | "shell-surface-unavailable" | "capture-apply-outcome-unknown" | "capture-apply-response-invalid" | "unavailable";
