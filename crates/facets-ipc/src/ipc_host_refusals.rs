use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RefusalDispositionDto {
    Wait,
    Act,
    None,
}

impl RefusalDispositionDto {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Wait => "wait",
            Self::Act => "act",
            Self::None => "none",
        }
    }
}

pub trait HostRefusalReason: Copy + Serialize + 'static {
    const ALL: &'static [Self];

    fn from_str(value: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|reason| reason.as_str() == value)
    }

    fn as_str(self) -> &'static str;

    fn disposition(self) -> RefusalDispositionDto;
}

macro_rules! host_refusal_reasons {
    ($name:ident { $($variant:ident = $wire:literal => $disposition:ident),+ $(,)? }) => {
        #[cfg_attr(feature = "specta-types", derive(specta::Type))]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
        #[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
        pub enum $name {
            $(#[serde(rename = $wire)] $variant),+
        }

        impl HostRefusalReason for $name {
            const ALL: &'static [Self] = &[$(Self::$variant),+];

            fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $wire),+
                }
            }

            fn disposition(self) -> RefusalDispositionDto {
                match self {
                    $(Self::$variant => RefusalDispositionDto::$disposition),+
                }
            }
        }
    };
}

host_refusal_reasons!(SpaceRefusalReasonDto {
    LocalStoreLocked = "local-store-locked" => Act,
    LocalStoreNotOpen = "local-store-not-open" => Wait,
    GrantMissing = "grant-missing" => None,
    GrantRevoked = "grant-revoked" => None,
    DeviceRevoked = "device-revoked" => None,
    MemberRevoked = "member-revoked" => None,
    SpacePublishDenied = "space-publish-denied" => None,
    AccountDeleted = "account-deleted" => None,
    DeviceSignedOutOfAccount = "device-signed-out-of-account" => None,
    AccountDeletionPending = "account-deletion-pending" => None,
    SpaceJoining = "space-joining" => Wait,
    DocumentArriving = "document-arriving" => Wait,
    DocumentsNotYetAvailable = "documents-not-yet-available" => Wait,
    DocumentFull = "document-full" => Act,
    DocumentTooLarge = "document-too-large" => Act,
    DocumentNotFound = "document-not-found" => None,
    DeletedSurfaceStream = "deleted-surface-stream" => None,
    SpaceClosing = "space-closing" => None,
    SpaceClosed = "space-closed" => None,
    StaleAuthority = "stale-authority" => Wait,
    OperationalStreamNotEnrolled = "operational-stream-not-enrolled" => Wait,
    AuthorityTransitionInProgress = "authority-transition-in-progress" => Wait,
    MembershipTransitionStale = "membership-transition-stale" => Act,
    ConnectionRequired = "connection-required" => Act,
    SyncServiceUnavailable = "sync-service-unavailable" => Act,
    AccountLinkRequired = "account-link-required" => Act,
    AccountVerificationRequired = "account-verification-required" => Act,
    OwnerAuthorityRequired = "owner-authority-required" => None,
    FreshProofRequired = "fresh-proof-required" => Act,
    NativeUnlockKeyRequired = "native-unlock-key-required" => Act,
    InvalidRole = "invalid-role" => None,
    OwnerTransferUnavailable = "owner-transfer-unavailable" => None,
    MemberLimitExceeded = "member-limit-exceeded" => Act,
    SubscriptionLapsed = "subscription-lapsed" => Act,
    InviteRoleConflict = "invite-role-conflict" => Act,
    InviteNotOpen = "invite-not-open" => None,
    SpaceMemberNotFound = "space-member-not-found" => None,
    MemberReturnWordsMismatch = "member-return-words-mismatch" => Act,
    MemberReturnRequestUnavailable = "member-return-request-unavailable" => None,
    DisplayNameRequired = "display-name-required" => Act,
    ProjectOrderStale = "project-order-stale" => Act,
    ActiveMembershipForgetDenied = "active-membership-forget-denied" => None,
    SpaceCleanupInProgress = "space-cleanup-in-progress" => Wait,
    CliGrantStale = "cli-grant-stale" => Act,
    ProviderUnavailable = "provider-unavailable" => None,
    StoreUnavailable = "store-unavailable" => None,
    LocalStorageFull = "local-storage-full" => Act,
    CaptureSpaceRequired = "capture-space-required" => Act,
    CaptureDateNotUnderstood = "capture-date-not-understood" => Act,
    CapturePriorityUnknown = "capture-priority-unknown" => Act,
    ShellSurfaceUnavailable = "shell-surface-unavailable" => None,
    CaptureApplyOutcomeUnknown = "capture-apply-outcome-unknown" => None,
    CaptureApplyResponseInvalid = "capture-apply-response-invalid" => None,
    Unavailable = "unavailable" => None,
});

host_refusal_reasons!(FilesUnavailableReasonDto {
    Locked = "locked" => Act,
    Deferred = "deferred" => Wait,
    PickerDismissed = "picker-dismissed" => None,
    MaterializationRequired = "materialization-required" => Act,
    TooLarge = "too-large" => Act,
    QuotaDenied = "quota-denied" => Act,
    UploadDenied = "upload-denied" => None,
    DeleteDenied = "delete-denied" => None,
    ProviderDenied = "provider-denied" => Act,
    CloudDenied = "cloud-denied" => Act,
    CloudUnavailable = "cloud-unavailable" => Wait,
    OriginalUploading = "original-uploading" => Wait,
    SpaceClosed = "space-closed" => None,
    Unavailable = "unavailable" => Act,
});

host_refusal_reasons!(BackgroundUnavailableReasonDto {
    Locked = "locked" => Act,
    AccountBindingUnavailable = "runtime-account-binding-unavailable" => None,
    GrantRevoked = "grant-revoked" => None,
    ProviderUnavailable = "provider-unavailable" => None,
    Unavailable = "unavailable" => None,
});

host_refusal_reasons!(RelayUnavailableReasonDto {
    RelayNotConfigured = "facets-relay-url-not-configured" => None,
    LocalUnlockRequired = "local-unlock-required" => Act,
    AccountBindingRequired = "account-binding-required" => Act,
    AccountVerificationRequired = "account-verification-required" => Act,
    WorkspaceGrantRequired = "workspace-grant-required" => Wait,
    RuntimeMaterialRequired = "runtime-material-required" => Wait,
    SyncReconnecting = "sync-reconnecting" => Wait,
    RuntimePaused = "runtime-paused" => Wait,
    SyncServiceDisabled = "sync-service-disabled" => None,
    SyncServiceStopped = "sync-service-stopped" => Wait,
    SyncServiceError = "sync-service-error" => None,
    UpdateRequired = "app-update-required" => Act,
});

host_refusal_reasons!(SyncHistoryStopReasonDto {
    RelayHistoryBehind = "relay-history-behind" => Wait,
    RelayHistoryForked = "relay-history-forked" => None,
});

host_refusal_reasons!(InviteVerificationUnavailableReasonDto {
    Pending = "identity-assertion-publication-pending" => Wait,
    Failed = "identity-assertion-publication-failed" => Wait,
});

host_refusal_reasons!(OpenSpaceBillingUnavailableReasonDto {
    InvalidSpaceBillingRequest = "invalid-space-billing-request" => Act,
    AccountLinkRequired = "account-link-required" => Act,
    OwnerAuthorityRequired = "owner-authority-required" => None,
    ExternalBrowserUnavailable = "external-browser-unavailable" => Act,
    SpaceBillingUnavailable = "space-billing-unavailable" => Act,
    BillingUrlUntrusted = "billing-url-untrusted" => None,
    BillingManagementUnavailable = "billing-management-unavailable" => None,
});

host_refusal_reasons!(AcceptSpaceInviteUnavailableReasonDto {
    AccountVerificationRequired = "account-verification-required" => Act,
    ConnectionRequired = "connection-required" => Act,
    LocalStoreLocked = "local-store-locked" => Act,
    LocalStoreNotOpen = "local-store-not-open" => Wait,
    InviteExpired = "invite-expired" => None,
    InviteRevoked = "invite-revoked" => None,
    InviteMaterialRequired = "invite-material-required" => Wait,
    SpaceGrantRequired = "space-grant-required" => Wait,
    SpaceAuthorityUnavailable = "space-authority-unavailable" => None,
    InviteUnavailable = "invite-unavailable" => None,
});

host_refusal_reasons!(DeliveredInviteDiscoveryUnavailableReasonDto {
    AccountVerificationRequired = "account-verification-required" => Act,
    AccountVerificationUnavailable = "account-verification-unavailable" => Act,
    AccountSessionInvalid = "account-session-invalid" => Act,
    AccountSessionExpired = "account-session-expired" => Act,
    AccountLinkRequired = "account-link-required" => Act,
    LocalStoreLocked = "local-store-locked" => Act,
    LocalStoreNotOpen = "local-store-not-open" => Wait,
    LocalUnlockRequired = "local-unlock-required" => Act,
    CloudSessionRequired = "cloud-session-required" => Wait,
    RelayUnavailable = "relay-unavailable" => Wait,
    RelayNotConfigured = "facets-relay-url-not-configured" => None,
    IdentityAssertionRequired = "identity-assertion-required" => Wait,
    IdentityAssertionInvalid = "identity-assertion-invalid" => None,
    InviteInvalid = "invite-invalid" => None,
    SyncEpochMismatch = "sync-epoch-mismatch" => Wait,
    StoreUnavailable = "store-unavailable" => Wait,
});

host_refusal_reasons!(SyncLinkUnavailableReasonDto {
    UrlUntrusted = "sync-link-url-untrusted" => None,
    ExternalBrowserUnavailable = "external-browser-unavailable" => Act,
    ServiceUnavailable = "sync-link-service-unavailable" => Act,
    AcknowledgementInvalid = "sync-link-acknowledgement-invalid" => None,
    Invalid = "sync-link-invalid" => None,
    Stale = "sync-link-stale" => None,
    Expired = "sync-link-expired" => Act,
    ChallengeMissing = "sync-link-challenge-missing" => Act,
    Conflict = "sync-link-conflict" => None,
    SubjectMismatch = "sync-link-subject-mismatch" => None,
    LocalUnlockRequired = "local-unlock-required" => Act,
    LocalStoreLocked = "local-store-locked" => Act,
    LocalStoreNotOpen = "local-store-not-open" => Wait,
    LocalOnboardingRequired = "local-onboarding-required" => Act,
    AccountAuthorityRequired = "account-authority-required" => None,
});

host_refusal_reasons!(AccountSettingDeniedReasonDto {
    ValueKindMismatch = "value-kind-mismatch" => Act,
    TimeZoneUnknown = "time-zone-unknown" => Act,
    TimeOfDayInvalid = "time-of-day-invalid" => Act,
    WeekdaysRepeated = "weekdays-repeated" => Act,
    MinutesOutOfRange = "minutes-out-of-range" => Act,
    HolidayRegionUnknown = "holiday-region-unknown" => Act,
});

host_refusal_reasons!(DocumentFileUnavailableReasonDto {
    AuthorityUnavailable = "authority-unavailable" => Act,
    UnsupportedFileType = "unsupported-file-type" => Act,
    FileTooLarge = "file-too-large" => Act,
    ReadFailed = "read-failed" => Act,
    WriteFailed = "write-failed" => Act,
    AttachmentsIncomplete = "attachments-incomplete" => Act,
    PrintFailed = "print-failed" => Act,
});

host_refusal_reasons!(ProfileAvatarUnavailableReasonDto {
    LocalStoreLocked = "local-store-locked" => Act,
    LocalStoreNotOpen = "local-store-not-open" => Wait,
    AccountBindingRequired = "account-binding-required" => None,
    FileUnavailable = "avatar-file-unavailable" => Act,
    FileTooLarge = "avatar-file-too-large" => Act,
    FileInvalid = "avatar-file-invalid" => Act,
    ImageUnsupported = "avatar-image-unsupported" => Act,
    ImageRequired = "avatar-image-required" => Act,
    EditExpired = "avatar-edit-expired" => Act,
    CropInvalid = "avatar-crop-invalid" => Act,
    NormalizationFailed = "avatar-normalization-failed" => None,
    StoreUnavailable = "store-unavailable" => None,
    Unavailable = "avatar-unavailable" => None,
});

host_refusal_reasons!(ManualVerificationUnavailableReasonDto {
    LocalStoreNotOpen = "local-store-not-open" => Act,
    StoreUnavailable = "store-unavailable" => None,
    StaleAuthority = "stale-authority" => Wait,
    Invalid = "manual-verification-invalid" => Act,
    SessionExpired = "manual-verification-session-expired" => Act,
    SessionMissing = "manual-verification-session-missing" => Act,
    SessionConsumed = "manual-verification-session-consumed" => Act,
    UserPresenceUnavailable = "manual-verification-user-presence-unavailable" => Act,
    PeerUnavailable = "manual-verification-peer-unavailable" => None,
    TrustPinQuarantined = "trust-pin-quarantined" => None,
    UnlockKeyBindingMismatch = "unlock-key-binding-mismatch" => Act,
    PlatformUnlockProofMismatch = "platform-unlock-proof-mismatch" => Act,
    NativeWindowUnavailable = "native-manual-verification-window-unavailable" => None,
    NativeWindowUnsupported = "native-manual-verification-window-unsupported" => None,
    NativeWindowTimeout = "native-manual-verification-window-timeout" => Act,
    NativeInputInvalid = "invalid-native-manual-verification-input" => None,
    NativeOutputInvalid = "invalid-native-manual-verification-output" => None,
    Unavailable = "manual-verification-unavailable" => None,
});

host_refusal_reasons!(ProfileLockUnavailableReasonDto {
    Busy = "runtime-busy" => Act,
    Unavailable = "lock-unavailable" => None,
});

host_refusal_reasons!(CapturePreviewUnavailableReasonDto {
    CaptureTextRequired = "capture-text-required" => Wait,
    CapturePreviewUnavailable = "capture-preview-unavailable" => Wait,
});

host_refusal_reasons!(DataBackupUnavailableReasonDto {
    UnlockRequired = "unlock-required" => Act,
    Opening = "opening" => Wait,
    ConnectionRequired = "connection-required" => Act,
    RecoveryWordsRequired = "recovery-words-required" => Act,
    ChooseAnotherFile = "choose-another-file" => Act,
    ChooseSaveLocation = "choose-save-location" => Act,
    FreeSpaceRequired = "free-space-required" => Act,
    AccountLinkRequired = "account-link-required" => Act,
    AccountVerificationRequired = "account-verification-required" => Act,
    AccountUnavailable = "account-unavailable" => None,
    BackupUnavailable = "backup-unavailable" => None,
    TryAgain = "try-again" => Act,
    Unavailable = "unavailable" => None,
});

impl From<facets_runtime::DataBackupFailureReason> for DataBackupUnavailableReasonDto {
    fn from(reason: facets_runtime::DataBackupFailureReason) -> Self {
        match reason {
            facets_runtime::DataBackupFailureReason::UnlockRequired => Self::UnlockRequired,
            facets_runtime::DataBackupFailureReason::Opening => Self::Opening,
            facets_runtime::DataBackupFailureReason::ConnectionRequired => Self::ConnectionRequired,
            facets_runtime::DataBackupFailureReason::RecoveryWordsRequired => {
                Self::RecoveryWordsRequired
            }
            facets_runtime::DataBackupFailureReason::ChooseAnotherFile => Self::ChooseAnotherFile,
            facets_runtime::DataBackupFailureReason::ChooseSaveLocation => Self::ChooseSaveLocation,
            facets_runtime::DataBackupFailureReason::FreeSpaceRequired => Self::FreeSpaceRequired,
            facets_runtime::DataBackupFailureReason::AccountLinkRequired => {
                Self::AccountLinkRequired
            }
            facets_runtime::DataBackupFailureReason::AccountVerificationRequired => {
                Self::AccountVerificationRequired
            }
            facets_runtime::DataBackupFailureReason::AccountUnavailable => Self::AccountUnavailable,
            facets_runtime::DataBackupFailureReason::BackupUnavailable => Self::BackupUnavailable,
            facets_runtime::DataBackupFailureReason::TryAgain => Self::TryAgain,
            facets_runtime::DataBackupFailureReason::Unavailable => Self::Unavailable,
        }
    }
}

host_refusal_reasons!(RecoveryPhraseUnavailableReasonDto {
    NativeRecoveryWindowTimeout = "native-recovery-window-timeout" => Act,
    NativeRecoveryWindowUnavailable = "native-recovery-window-unavailable" => None,
    PlatformUnlockRequired = "platform-unlock-required" => Act,
    FreshProofRequired = "fresh-proof-required" => Act,
    PlatformUnlockCancelled = "platform-unlock-cancelled" => Act,
    PlatformUnlockAuthorizationFailed = "platform-unlock-authorization-failed" => Act,
    PlatformUnlockTimeout = "platform-unlock-timeout" => Act,
    UnlockKeyBindingMismatch = "unlock-key-binding-mismatch" => None,
    PlatformUnlockProofMismatch = "platform-unlock-proof-mismatch" => None,
    LocalUnlockRequired = "local-unlock-required" => Act,
    RecoveryPhraseConfirmationUnavailable = "recovery-phrase-confirmation-unavailable" => Wait,
});

impl RecoveryPhraseUnavailableReasonDto {
    pub fn recovery_phrase_unavailable_reason_for_failed_confirmation(reason: &str) -> Self {
        <Self as HostRefusalReason>::from_str(reason)
            .unwrap_or(Self::RecoveryPhraseConfirmationUnavailable)
    }
}
