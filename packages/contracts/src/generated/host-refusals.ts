export type AcceptSpaceInviteUnavailableReasonDto = "account-verification-required" | "connection-required" | "local-store-locked" | "local-store-not-open" | "invite-expired" | "invite-revoked" | "invite-material-required" | "space-grant-required" | "space-authority-unavailable" | "invite-unavailable";

export type AccountSettingDeniedReasonDto = "value-kind-mismatch" | "time-zone-unknown" | "time-of-day-invalid" | "weekdays-repeated" | "minutes-out-of-range" | "holiday-region-unknown";

export type BackgroundUnavailableReasonDto = "locked" | "runtime-account-binding-unavailable" | "grant-revoked" | "provider-unavailable" | "unavailable";

export type CapturePreviewUnavailableReasonDto = "capture-text-required" | "capture-preview-unavailable";

export type DataBackupUnavailableReasonDto = "unlock-required" | "opening" | "connection-required" | "recovery-words-required" | "choose-another-file" | "choose-save-location" | "free-space-required" | "account-link-required" | "account-verification-required" | "account-unavailable" | "backup-unavailable" | "try-again" | "unavailable";

export type DeliveredInviteDiscoveryUnavailableReasonDto = "account-verification-required" | "account-verification-unavailable" | "account-session-invalid" | "account-session-expired" | "account-link-required" | "local-store-locked" | "local-store-not-open" | "local-unlock-required" | "cloud-session-required" | "relay-unavailable" | "facets-relay-url-not-configured" | "identity-assertion-required" | "identity-assertion-invalid" | "invite-invalid" | "sync-epoch-mismatch" | "store-unavailable";

export type DocumentFileUnavailableReasonDto = "authority-unavailable" | "unsupported-file-type" | "file-too-large" | "read-failed" | "write-failed" | "attachments-incomplete" | "print-failed";

export type FilesUnavailableReasonDto = "locked" | "deferred" | "picker-dismissed" | "materialization-required" | "too-large" | "quota-denied" | "upload-denied" | "delete-denied" | "provider-denied" | "cloud-denied" | "cloud-unavailable" | "original-uploading" | "space-closed" | "unavailable";

export type InviteVerificationUnavailableReasonDto = "identity-assertion-publication-pending" | "identity-assertion-publication-failed";

export type ManualVerificationUnavailableReasonDto = "local-store-not-open" | "store-unavailable" | "stale-authority" | "manual-verification-invalid" | "manual-verification-session-expired" | "manual-verification-session-missing" | "manual-verification-session-consumed" | "manual-verification-user-presence-unavailable" | "manual-verification-peer-unavailable" | "trust-pin-quarantined" | "unlock-key-binding-mismatch" | "platform-unlock-proof-mismatch" | "native-manual-verification-window-unavailable" | "native-manual-verification-window-unsupported" | "native-manual-verification-window-timeout" | "invalid-native-manual-verification-input" | "invalid-native-manual-verification-output" | "manual-verification-unavailable";

export type OpenSpaceBillingUnavailableReasonDto = "invalid-space-billing-request" | "account-link-required" | "owner-authority-required" | "external-browser-unavailable" | "space-billing-unavailable" | "billing-url-untrusted" | "billing-management-unavailable";

export type ProfileAvatarUnavailableReasonDto = "local-store-locked" | "local-store-not-open" | "account-binding-required" | "avatar-file-unavailable" | "avatar-file-too-large" | "avatar-file-invalid" | "avatar-image-unsupported" | "avatar-image-required" | "avatar-edit-expired" | "avatar-crop-invalid" | "avatar-normalization-failed" | "store-unavailable" | "avatar-unavailable";

export type ProfileLockUnavailableReasonDto = "runtime-busy" | "lock-unavailable";

export type RecoveryPhraseUnavailableReasonDto = "native-recovery-window-timeout" | "native-recovery-window-unavailable" | "platform-unlock-required" | "fresh-proof-required" | "platform-unlock-cancelled" | "platform-unlock-authorization-failed" | "platform-unlock-timeout" | "unlock-key-binding-mismatch" | "platform-unlock-proof-mismatch" | "local-unlock-required" | "recovery-phrase-confirmation-unavailable";

export type RefusalDispositionDto = "wait" | "act" | "none";

export type RelayUnavailableReasonDto = "facets-relay-url-not-configured" | "local-unlock-required" | "account-binding-required" | "account-verification-required" | "workspace-grant-required" | "runtime-material-required" | "sync-reconnecting" | "runtime-paused" | "sync-service-disabled" | "sync-service-stopped" | "sync-service-error" | "app-update-required";

export type SpaceRefusalReasonDto = "local-store-locked" | "local-store-not-open" | "grant-missing" | "grant-revoked" | "device-revoked" | "member-revoked" | "space-publish-denied" | "account-deleted" | "device-signed-out-of-account" | "account-deletion-pending" | "space-joining" | "document-arriving" | "documents-not-yet-available" | "document-full" | "document-too-large" | "document-not-found" | "deleted-surface-stream" | "space-closing" | "space-closed" | "stale-authority" | "operational-stream-not-enrolled" | "authority-transition-in-progress" | "membership-transition-stale" | "connection-required" | "sync-service-unavailable" | "account-link-required" | "account-verification-required" | "owner-authority-required" | "fresh-proof-required" | "native-unlock-key-required" | "invalid-role" | "owner-transfer-unavailable" | "member-limit-exceeded" | "subscription-lapsed" | "invite-role-conflict" | "invite-not-open" | "space-member-not-found" | "member-return-words-mismatch" | "member-return-request-unavailable" | "display-name-required" | "project-order-stale" | "active-membership-forget-denied" | "space-cleanup-in-progress" | "cli-grant-stale" | "provider-unavailable" | "store-unavailable" | "local-storage-full" | "capture-space-required" | "capture-date-not-understood" | "capture-priority-unknown" | "shell-surface-unavailable" | "capture-apply-outcome-unknown" | "capture-apply-response-invalid" | "unavailable";

export type SyncHistoryStopReasonDto = "relay-history-behind" | "relay-history-forked";

export type SyncLinkUnavailableReasonDto = "sync-link-url-untrusted" | "external-browser-unavailable" | "sync-link-service-unavailable" | "sync-link-acknowledgement-invalid" | "sync-link-invalid" | "sync-link-stale" | "sync-link-expired" | "sync-link-challenge-missing" | "sync-link-conflict" | "sync-link-subject-mismatch" | "local-unlock-required" | "local-store-locked" | "local-store-not-open" | "local-onboarding-required" | "account-authority-required";

export const profileLockUnavailableReasonDispositions: Record<ProfileLockUnavailableReasonDto, RefusalDispositionDto> = {
	"runtime-busy": "act",
	"lock-unavailable": "none",
};

export const profileAvatarUnavailableReasonDispositions: Record<ProfileAvatarUnavailableReasonDto, RefusalDispositionDto> = {
	"local-store-locked": "act",
	"local-store-not-open": "wait",
	"account-binding-required": "none",
	"avatar-file-unavailable": "act",
	"avatar-file-too-large": "act",
	"avatar-file-invalid": "act",
	"avatar-image-unsupported": "act",
	"avatar-image-required": "act",
	"avatar-edit-expired": "act",
	"avatar-crop-invalid": "act",
	"avatar-normalization-failed": "none",
	"store-unavailable": "none",
	"avatar-unavailable": "none",
};

export const manualVerificationUnavailableReasonDispositions: Record<ManualVerificationUnavailableReasonDto, RefusalDispositionDto> = {
	"local-store-not-open": "act",
	"store-unavailable": "none",
	"stale-authority": "wait",
	"manual-verification-invalid": "act",
	"manual-verification-session-expired": "act",
	"manual-verification-session-missing": "act",
	"manual-verification-session-consumed": "act",
	"manual-verification-user-presence-unavailable": "act",
	"manual-verification-peer-unavailable": "none",
	"trust-pin-quarantined": "none",
	"unlock-key-binding-mismatch": "act",
	"platform-unlock-proof-mismatch": "act",
	"native-manual-verification-window-unavailable": "none",
	"native-manual-verification-window-unsupported": "none",
	"native-manual-verification-window-timeout": "act",
	"invalid-native-manual-verification-input": "none",
	"invalid-native-manual-verification-output": "none",
	"manual-verification-unavailable": "none",
};

export const recoveryPhraseUnavailableReasonDispositions: Record<RecoveryPhraseUnavailableReasonDto, RefusalDispositionDto> = {
	"native-recovery-window-timeout": "act",
	"native-recovery-window-unavailable": "none",
	"platform-unlock-required": "act",
	"fresh-proof-required": "act",
	"platform-unlock-cancelled": "act",
	"platform-unlock-authorization-failed": "act",
	"platform-unlock-timeout": "act",
	"unlock-key-binding-mismatch": "none",
	"platform-unlock-proof-mismatch": "none",
	"local-unlock-required": "act",
	"recovery-phrase-confirmation-unavailable": "wait",
};

export const capturePreviewUnavailableReasonDispositions: Record<CapturePreviewUnavailableReasonDto, RefusalDispositionDto> = {
	"capture-text-required": "wait",
	"capture-preview-unavailable": "wait",
};

export const dataBackupUnavailableReasonDispositions: Record<DataBackupUnavailableReasonDto, RefusalDispositionDto> = {
	"unlock-required": "act",
	"opening": "wait",
	"connection-required": "act",
	"recovery-words-required": "act",
	"choose-another-file": "act",
	"choose-save-location": "act",
	"free-space-required": "act",
	"account-link-required": "act",
	"account-verification-required": "act",
	"account-unavailable": "none",
	"backup-unavailable": "none",
	"try-again": "act",
	"unavailable": "none",
};

export const spaceRefusalReasonDispositions: Record<SpaceRefusalReasonDto, RefusalDispositionDto> = {
	"local-store-locked": "act",
	"local-store-not-open": "wait",
	"grant-missing": "none",
	"grant-revoked": "none",
	"device-revoked": "none",
	"member-revoked": "none",
	"space-publish-denied": "none",
	"account-deleted": "none",
	"device-signed-out-of-account": "none",
	"account-deletion-pending": "none",
	"space-joining": "wait",
	"document-arriving": "wait",
	"documents-not-yet-available": "wait",
	"document-full": "act",
	"document-too-large": "act",
	"document-not-found": "none",
	"deleted-surface-stream": "none",
	"space-closing": "none",
	"space-closed": "none",
	"stale-authority": "wait",
	"operational-stream-not-enrolled": "wait",
	"authority-transition-in-progress": "wait",
	"membership-transition-stale": "act",
	"connection-required": "act",
	"sync-service-unavailable": "act",
	"account-link-required": "act",
	"account-verification-required": "act",
	"owner-authority-required": "none",
	"fresh-proof-required": "act",
	"native-unlock-key-required": "act",
	"invalid-role": "none",
	"owner-transfer-unavailable": "none",
	"member-limit-exceeded": "act",
	"subscription-lapsed": "act",
	"invite-role-conflict": "act",
	"invite-not-open": "none",
	"space-member-not-found": "none",
	"member-return-words-mismatch": "act",
	"member-return-request-unavailable": "none",
	"display-name-required": "act",
	"project-order-stale": "act",
	"active-membership-forget-denied": "none",
	"space-cleanup-in-progress": "wait",
	"cli-grant-stale": "act",
	"provider-unavailable": "none",
	"store-unavailable": "none",
	"local-storage-full": "act",
	"capture-space-required": "act",
	"capture-date-not-understood": "act",
	"capture-priority-unknown": "act",
	"shell-surface-unavailable": "none",
	"capture-apply-outcome-unknown": "none",
	"capture-apply-response-invalid": "none",
	"unavailable": "none",
};

export const filesUnavailableReasonDispositions: Record<FilesUnavailableReasonDto, RefusalDispositionDto> = {
	"locked": "act",
	"deferred": "wait",
	"picker-dismissed": "none",
	"materialization-required": "act",
	"too-large": "act",
	"quota-denied": "act",
	"upload-denied": "none",
	"delete-denied": "none",
	"provider-denied": "act",
	"cloud-denied": "act",
	"cloud-unavailable": "wait",
	"original-uploading": "wait",
	"space-closed": "none",
	"unavailable": "act",
};

export const backgroundUnavailableReasonDispositions: Record<BackgroundUnavailableReasonDto, RefusalDispositionDto> = {
	"locked": "act",
	"runtime-account-binding-unavailable": "none",
	"grant-revoked": "none",
	"provider-unavailable": "none",
	"unavailable": "none",
};

export const relayUnavailableReasonDispositions: Record<RelayUnavailableReasonDto, RefusalDispositionDto> = {
	"facets-relay-url-not-configured": "none",
	"local-unlock-required": "act",
	"account-binding-required": "act",
	"account-verification-required": "act",
	"workspace-grant-required": "wait",
	"runtime-material-required": "wait",
	"sync-reconnecting": "wait",
	"runtime-paused": "wait",
	"sync-service-disabled": "none",
	"sync-service-stopped": "wait",
	"sync-service-error": "none",
	"app-update-required": "act",
};

export const syncHistoryStopReasonDispositions: Record<SyncHistoryStopReasonDto, RefusalDispositionDto> = {
	"relay-history-behind": "wait",
	"relay-history-forked": "none",
};

export const inviteVerificationUnavailableReasonDispositions: Record<InviteVerificationUnavailableReasonDto, RefusalDispositionDto> = {
	"identity-assertion-publication-pending": "wait",
	"identity-assertion-publication-failed": "wait",
};

export const acceptSpaceInviteUnavailableReasonDispositions: Record<AcceptSpaceInviteUnavailableReasonDto, RefusalDispositionDto> = {
	"account-verification-required": "act",
	"connection-required": "act",
	"local-store-locked": "act",
	"local-store-not-open": "wait",
	"invite-expired": "none",
	"invite-revoked": "none",
	"invite-material-required": "wait",
	"space-grant-required": "wait",
	"space-authority-unavailable": "none",
	"invite-unavailable": "none",
};

export const deliveredInviteDiscoveryUnavailableReasonDispositions: Record<DeliveredInviteDiscoveryUnavailableReasonDto, RefusalDispositionDto> = {
	"account-verification-required": "act",
	"account-verification-unavailable": "act",
	"account-session-invalid": "act",
	"account-session-expired": "act",
	"account-link-required": "act",
	"local-store-locked": "act",
	"local-store-not-open": "wait",
	"local-unlock-required": "act",
	"cloud-session-required": "wait",
	"relay-unavailable": "wait",
	"facets-relay-url-not-configured": "none",
	"identity-assertion-required": "wait",
	"identity-assertion-invalid": "none",
	"invite-invalid": "none",
	"sync-epoch-mismatch": "wait",
	"store-unavailable": "wait",
};

export const syncLinkUnavailableReasonDispositions: Record<SyncLinkUnavailableReasonDto, RefusalDispositionDto> = {
	"sync-link-url-untrusted": "none",
	"external-browser-unavailable": "act",
	"sync-link-service-unavailable": "act",
	"sync-link-acknowledgement-invalid": "none",
	"sync-link-invalid": "none",
	"sync-link-stale": "none",
	"sync-link-expired": "act",
	"sync-link-challenge-missing": "act",
	"sync-link-conflict": "none",
	"sync-link-subject-mismatch": "none",
	"local-unlock-required": "act",
	"local-store-locked": "act",
	"local-store-not-open": "wait",
	"local-onboarding-required": "act",
	"account-authority-required": "none",
};

export const accountSettingDeniedReasonDispositions: Record<AccountSettingDeniedReasonDto, RefusalDispositionDto> = {
	"value-kind-mismatch": "act",
	"time-zone-unknown": "act",
	"time-of-day-invalid": "act",
	"weekdays-repeated": "act",
	"minutes-out-of-range": "act",
	"holiday-region-unknown": "act",
};

export const openSpaceBillingUnavailableReasonDispositions: Record<OpenSpaceBillingUnavailableReasonDto, RefusalDispositionDto> = {
	"invalid-space-billing-request": "act",
	"account-link-required": "act",
	"owner-authority-required": "none",
	"external-browser-unavailable": "act",
	"space-billing-unavailable": "act",
	"billing-url-untrusted": "none",
	"billing-management-unavailable": "none",
};

export const documentFileUnavailableReasonDispositions: Record<DocumentFileUnavailableReasonDto, RefusalDispositionDto> = {
	"authority-unavailable": "act",
	"unsupported-file-type": "act",
	"file-too-large": "act",
	"read-failed": "act",
	"write-failed": "act",
	"attachments-incomplete": "act",
	"print-failed": "act",
};
