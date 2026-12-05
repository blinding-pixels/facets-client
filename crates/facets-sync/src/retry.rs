use crate::{
    RelayClientError, RelayErrorCode, RelayErrorResponse, RelayFailureClass, RelayFreezeReason,
    RelayLimitCode, RelayLimitRejection, RelayLimitResource,
};

pub fn classify_relay_client_error(error: &RelayClientError) -> RelayFailureClass {
    match error.public_parent() {
        RelayClientError::Source { parent, .. } => classify_relay_client_error(parent),
        RelayClientError::Relay { error, .. } => {
            crate::relay_error_class_failure(relay_error_response_error_class(error))
        }
        RelayClientError::Transport(_) => {
            RelayFailureClass::Retryable("relay-transport".to_string())
        }
        RelayClientError::HttpTransport(error) => {
            RelayFailureClass::Retryable(error.retry_class().to_string())
        }
        RelayClientError::Decode(_) => {
            RelayFailureClass::Refused("relay-response-decode".to_string())
        }
        RelayClientError::Disconnected => {
            RelayFailureClass::Retryable("relay-disconnected".to_string())
        }
        RelayClientError::RequestInvalidated => {
            RelayFailureClass::Retryable("relay-request-invalidated".to_string())
        }
        RelayClientError::InvalidErrorResponse { status, .. } if is_retryable_status(*status) => {
            RelayFailureClass::Retryable("relay-error-response-invalid".to_string())
        }
        RelayClientError::InvalidErrorResponse { .. } => {
            RelayFailureClass::Refused("relay-error-response-invalid".to_string())
        }
        RelayClientError::Protocol(error_class) => {
            RelayFailureClass::Refused(error_class.to_string())
        }
        RelayClientError::InvalidConfig
        | RelayClientError::InvalidPathSegment
        | RelayClientError::InvalidEnvelope
        | RelayClientError::PayloadTooLarge => {
            RelayFailureClass::RequestInvalid("relay-request-invalid".to_string())
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RelayErrorClass {
    RequestInvalid,
    CloudSessionExpired,
    DeviceRelinkRequired,
    AccountVerificationRequired,
    ScopeDenied,
    ScopeClosed,
    MemberRemoved,
    EntitlementDenied,
    SeatOverage,
    StorageOverage,
    RateLimited,
    Conflict,
    EpochReservationHeadMoved,
    AdmissionFrozen,
    SyncEpochSuperseded,
    RelayBehind,
    MembershipProofRequired,
    AccountReconciliationRequired,
    StaleQuotaReservation,
    SyncLinkExpired,
    NotFound,
    ObjectNotDeleted,
    ObjectUnavailable,
    Unavailable,
    SubscriptionLapsed,
    EntitlementExpired,
    EntitlementUnavailable,
    EntitlementPending,
    MemberLimitExceeded,
    LimitRejected,
    UpdateRequired,
}

impl RelayErrorClass {
    pub const ALL: [Self; 31] = [
        Self::RequestInvalid,
        Self::CloudSessionExpired,
        Self::DeviceRelinkRequired,
        Self::AccountVerificationRequired,
        Self::ScopeDenied,
        Self::ScopeClosed,
        Self::MemberRemoved,
        Self::EntitlementDenied,
        Self::SeatOverage,
        Self::StorageOverage,
        Self::RateLimited,
        Self::Conflict,
        Self::EpochReservationHeadMoved,
        Self::AdmissionFrozen,
        Self::SyncEpochSuperseded,
        Self::RelayBehind,
        Self::MembershipProofRequired,
        Self::AccountReconciliationRequired,
        Self::StaleQuotaReservation,
        Self::SyncLinkExpired,
        Self::NotFound,
        Self::ObjectNotDeleted,
        Self::ObjectUnavailable,
        Self::Unavailable,
        Self::SubscriptionLapsed,
        Self::EntitlementExpired,
        Self::EntitlementUnavailable,
        Self::EntitlementPending,
        Self::MemberLimitExceeded,
        Self::LimitRejected,
        Self::UpdateRequired,
    ];

    pub const AWAITING_ACCOUNT: [Self; 15] = [
        Self::CloudSessionExpired,
        Self::DeviceRelinkRequired,
        Self::AccountVerificationRequired,
        Self::EntitlementDenied,
        Self::SeatOverage,
        Self::StorageOverage,
        Self::SubscriptionLapsed,
        Self::EntitlementExpired,
        Self::EntitlementUnavailable,
        Self::EntitlementPending,
        Self::MemberLimitExceeded,
        Self::LimitRejected,
        Self::AccountReconciliationRequired,
        Self::MembershipProofRequired,
        Self::SyncLinkExpired,
    ];

    pub fn awaits_account(self) -> bool {
        Self::AWAITING_ACCOUNT.contains(&self)
    }

    pub const REFUSED_AFTER_DUPLICATE_LOOKUP: [Self; 9] = [
        Self::EpochReservationHeadMoved,
        Self::SeatOverage,
        Self::StorageOverage,
        Self::SubscriptionLapsed,
        Self::EntitlementExpired,
        Self::EntitlementUnavailable,
        Self::EntitlementPending,
        Self::MemberLimitExceeded,
        Self::LimitRejected,
    ];

    pub fn refused_after_duplicate_lookup(self) -> bool {
        Self::REFUSED_AFTER_DUPLICATE_LOOKUP.contains(&self)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::RequestInvalid => "relay-request-invalid",
            Self::CloudSessionExpired => "cloud-session-expired",
            Self::DeviceRelinkRequired => "device-relink-required",
            Self::AccountVerificationRequired => "account-verification-required",
            Self::ScopeDenied => "relay-scope-denied",
            Self::ScopeClosed => "scope-closed",
            Self::MemberRemoved => "member-removed",
            Self::EntitlementDenied => "relay-entitlement-denied",
            Self::SeatOverage => "seat-overage",
            Self::StorageOverage => "storage-overage",
            Self::RateLimited => "relay-rate-limited",
            Self::Conflict => "relay-conflict",
            Self::EpochReservationHeadMoved => "epoch-reservation-head-moved",
            Self::AdmissionFrozen => "admission-frozen",
            Self::SyncEpochSuperseded => "sync-epoch-superseded",
            Self::RelayBehind => "relay-behind",
            Self::MembershipProofRequired => "membership-proof-required",
            Self::AccountReconciliationRequired => "account-reconciliation-required",
            Self::StaleQuotaReservation => "stale-quota-reservation",
            Self::SyncLinkExpired => "sync-link-expired",
            Self::NotFound => "relay-not-found",
            Self::ObjectNotDeleted => "relay-object-not-deleted",
            Self::ObjectUnavailable => "relay-object-unavailable",
            Self::Unavailable => "relay-unavailable",
            Self::SubscriptionLapsed => "subscription-lapsed",
            Self::EntitlementExpired => "entitlement-expired",
            Self::EntitlementUnavailable => "entitlement-unavailable",
            Self::EntitlementPending => "entitlement-pending",
            Self::MemberLimitExceeded => "member-limit-exceeded",
            Self::LimitRejected => "relay-limit-rejected",
            Self::UpdateRequired => "relay-update-required",
        }
    }
}

pub fn relay_error_response_error_class(error: &RelayErrorResponse) -> RelayErrorClass {
    if let Some(limit) = error.limit.as_ref() {
        return relay_limit_rejection_error_class(limit);
    }
    match error.code {
        RelayErrorCode::InvalidRequest => RelayErrorClass::RequestInvalid,
        RelayErrorCode::SessionExpired => RelayErrorClass::CloudSessionExpired,
        RelayErrorCode::DeviceRelinkRequired => RelayErrorClass::DeviceRelinkRequired,
        RelayErrorCode::VerificationRequired => RelayErrorClass::AccountVerificationRequired,
        RelayErrorCode::ScopeDenied => RelayErrorClass::ScopeDenied,
        RelayErrorCode::ScopeClosed => RelayErrorClass::ScopeClosed,
        RelayErrorCode::MemberRemoved => RelayErrorClass::MemberRemoved,
        RelayErrorCode::EntitlementDenied => RelayErrorClass::EntitlementDenied,
        RelayErrorCode::EntitlementPending => RelayErrorClass::EntitlementPending,
        RelayErrorCode::SeatLimitReached => RelayErrorClass::SeatOverage,
        RelayErrorCode::QuotaDenied => RelayErrorClass::StorageOverage,
        RelayErrorCode::RateLimited => RelayErrorClass::RateLimited,
        RelayErrorCode::Conflict => RelayErrorClass::Conflict,
        RelayErrorCode::HeadMoved => RelayErrorClass::EpochReservationHeadMoved,
        RelayErrorCode::AdmissionFrozen => RelayErrorClass::AdmissionFrozen,
        RelayErrorCode::EpochSuperseded => RelayErrorClass::SyncEpochSuperseded,
        RelayErrorCode::RelayBehind => RelayErrorClass::RelayBehind,
        RelayErrorCode::MembershipProofRequired => RelayErrorClass::MembershipProofRequired,
        RelayErrorCode::AccountReconciliationRequired => {
            RelayErrorClass::AccountReconciliationRequired
        }
        RelayErrorCode::StaleQuotaReservation => RelayErrorClass::StaleQuotaReservation,
        RelayErrorCode::LinkExpired => RelayErrorClass::SyncLinkExpired,
        RelayErrorCode::NotFound => RelayErrorClass::NotFound,
        RelayErrorCode::ObjectNotDeleted => RelayErrorClass::ObjectNotDeleted,
        RelayErrorCode::ObjectUnavailable => RelayErrorClass::ObjectUnavailable,
        RelayErrorCode::TemporarilyUnavailable => RelayErrorClass::Unavailable,
        RelayErrorCode::UpdateRequired => RelayErrorClass::UpdateRequired,
    }
}

pub fn relay_limit_rejection_error_class(rejection: &RelayLimitRejection) -> RelayErrorClass {
    match rejection.freeze_reason {
        Some(RelayFreezeReason::SeatOverage) => RelayErrorClass::SeatOverage,
        Some(RelayFreezeReason::SubscriptionLapsed) => RelayErrorClass::SubscriptionLapsed,
        Some(RelayFreezeReason::EntitlementExpired) => RelayErrorClass::EntitlementExpired,
        Some(RelayFreezeReason::EntitlementUnavailable) => RelayErrorClass::EntitlementUnavailable,
        Some(RelayFreezeReason::EntitlementPending) => RelayErrorClass::EntitlementPending,
        Some(RelayFreezeReason::StorageOverage) => RelayErrorClass::StorageOverage,
        None if rejection.code == RelayLimitCode::MemberLimitExceeded
            && rejection.resource == Some(RelayLimitResource::CollaboratorMemberships) =>
        {
            RelayErrorClass::MemberLimitExceeded
        }
        None if rejection.code == RelayLimitCode::QuotaDenied
            && rejection.resource == Some(RelayLimitResource::StorageBytes) =>
        {
            RelayErrorClass::StorageOverage
        }
        None => RelayErrorClass::LimitRejected,
    }
}

fn is_retryable_status(status: u16) -> bool {
    status == 408 || status == 429 || (500..=599).contains(&status)
}
