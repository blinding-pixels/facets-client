use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelayLimitCode {
    MemberLimitExceeded,
    QuotaDenied,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelayLimitResource {
    CollaboratorMemberships,
    StorageBytes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RelayFreezeReason {
    SeatOverage,
    StorageOverage,
    SubscriptionLapsed,
    EntitlementExpired,
    EntitlementUnavailable,
    EntitlementPending,
}

impl RelayFreezeReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SeatOverage => "seat-overage",
            Self::StorageOverage => "storage-overage",
            Self::SubscriptionLapsed => "subscription-lapsed",
            Self::EntitlementExpired => "entitlement-expired",
            Self::EntitlementUnavailable => "entitlement-unavailable",
            Self::EntitlementPending => "entitlement-pending",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayLimitRejection {
    pub code: RelayLimitCode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<RelayLimitResource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freeze_reason: Option<RelayFreezeReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempted: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
}

impl RelayLimitRejection {
    pub fn is_valid(&self) -> bool {
        let resource_matches_code = matches!(
            (self.code, self.resource),
            (
                RelayLimitCode::MemberLimitExceeded,
                Some(RelayLimitResource::CollaboratorMemberships)
            ) | (
                RelayLimitCode::QuotaDenied,
                Some(RelayLimitResource::StorageBytes)
            )
        );
        if !resource_matches_code {
            return false;
        }
        match self.freeze_reason {
            Some(RelayFreezeReason::SeatOverage) => {
                self.code == RelayLimitCode::MemberLimitExceeded
            }
            Some(RelayFreezeReason::StorageOverage) => self.code == RelayLimitCode::QuotaDenied,
            Some(
                RelayFreezeReason::SubscriptionLapsed
                | RelayFreezeReason::EntitlementExpired
                | RelayFreezeReason::EntitlementUnavailable
                | RelayFreezeReason::EntitlementPending,
            )
            | None => true,
        }
    }

    pub fn collaborator_membership_limit(limit: u64) -> Self {
        Self {
            code: RelayLimitCode::MemberLimitExceeded,
            resource: Some(RelayLimitResource::CollaboratorMemberships),
            freeze_reason: None,
            current: None,
            attempted: Some(1),
            limit: Some(limit),
        }
    }

    pub fn storage_quota_denied() -> Self {
        Self {
            code: RelayLimitCode::QuotaDenied,
            resource: Some(RelayLimitResource::StorageBytes),
            freeze_reason: None,
            current: None,
            attempted: None,
            limit: None,
        }
    }

    pub fn paid_member_seat_limit(limit: u64) -> Self {
        Self {
            code: RelayLimitCode::MemberLimitExceeded,
            resource: Some(RelayLimitResource::CollaboratorMemberships),
            freeze_reason: Some(RelayFreezeReason::SeatOverage),
            current: None,
            attempted: Some(1),
            limit: Some(limit),
        }
    }

    pub fn paid_storage_quota_denied() -> Self {
        Self {
            code: RelayLimitCode::QuotaDenied,
            resource: Some(RelayLimitResource::StorageBytes),
            freeze_reason: Some(RelayFreezeReason::StorageOverage),
            current: None,
            attempted: None,
            limit: None,
        }
    }

    pub fn paid_space_frozen(
        freeze_reason: RelayFreezeReason,
        resource: RelayLimitResource,
    ) -> Self {
        let code = match resource {
            RelayLimitResource::CollaboratorMemberships => RelayLimitCode::MemberLimitExceeded,
            RelayLimitResource::StorageBytes => RelayLimitCode::QuotaDenied,
        };
        Self {
            code,
            resource: Some(resource),
            freeze_reason: Some(freeze_reason),
            current: None,
            attempted: None,
            limit: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RelayErrorCode {
    InvalidRequest,
    SessionExpired,
    DeviceRelinkRequired,
    VerificationRequired,
    ScopeDenied,
    ScopeClosed,
    MemberRemoved,
    EntitlementDenied,
    EntitlementPending,
    SeatLimitReached,
    QuotaDenied,
    RateLimited,
    Conflict,
    HeadMoved,
    AdmissionFrozen,
    EpochSuperseded,
    RelayBehind,
    MembershipProofRequired,
    AccountReconciliationRequired,
    StaleQuotaReservation,
    LinkExpired,
    NotFound,
    ObjectUnavailable,
    ObjectNotDeleted,
    TemporarilyUnavailable,
    UpdateRequired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RelayErrorResponse {
    pub version: u8,
    pub code: RelayErrorCode,
    pub correlation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<RelayLimitRejection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_ms: Option<u64>,
}

impl RelayErrorResponse {
    pub const VERSION: u8 = 1;

    pub const fn new(code: RelayErrorCode) -> Self {
        Self {
            version: Self::VERSION,
            code,
            correlation_id: String::new(),
            limit: None,
            retry_after_ms: None,
        }
    }

    pub fn from_limit(limit: RelayLimitRejection) -> Self {
        let code = Self::code_for_limit(&limit);
        Self {
            version: Self::VERSION,
            code,
            correlation_id: String::new(),
            limit: Some(limit),
            retry_after_ms: None,
        }
    }

    fn code_for_limit(limit: &RelayLimitRejection) -> RelayErrorCode {
        match limit.freeze_reason {
            Some(RelayFreezeReason::SubscriptionLapsed)
            | Some(RelayFreezeReason::EntitlementExpired)
            | Some(RelayFreezeReason::EntitlementUnavailable)
            | Some(RelayFreezeReason::EntitlementPending) => RelayErrorCode::EntitlementDenied,
            Some(RelayFreezeReason::SeatOverage) => RelayErrorCode::SeatLimitReached,
            Some(RelayFreezeReason::StorageOverage) => RelayErrorCode::QuotaDenied,
            None if limit.code == RelayLimitCode::MemberLimitExceeded => {
                RelayErrorCode::SeatLimitReached
            }
            None => RelayErrorCode::QuotaDenied,
        }
    }

    pub fn with_retry_after_ms(mut self, retry_after_ms: u64) -> Self {
        self.retry_after_ms = Some(retry_after_ms);
        self
    }

    pub fn with_correlation_id(mut self, correlation_id: impl Into<String>) -> Self {
        self.correlation_id = correlation_id.into();
        self
    }

    pub fn correlation_id(&self) -> Option<&str> {
        is_valid_relay_error_correlation_id(&self.correlation_id)
            .then_some(self.correlation_id.as_str())
    }

    pub fn is_valid(&self) -> bool {
        if self.version != Self::VERSION
            || !is_valid_relay_error_correlation_id(&self.correlation_id)
        {
            return false;
        }
        if self.retry_after_ms.is_some() && !self.is_retryable() {
            return false;
        }
        match self.limit.as_ref() {
            Some(limit) => limit.is_valid() && Self::code_for_limit(limit) == self.code,
            None => !matches!(
                self.code,
                RelayErrorCode::SeatLimitReached | RelayErrorCode::QuotaDenied
            ),
        }
    }

    pub fn awaits_account(&self) -> bool {
        crate::relay_error_response_error_class(self).awaits_account()
    }

    pub const fn is_retryable(&self) -> bool {
        matches!(
            self.code,
            RelayErrorCode::RateLimited
                | RelayErrorCode::EntitlementPending
                | RelayErrorCode::HeadMoved
                | RelayErrorCode::AdmissionFrozen
                | RelayErrorCode::EpochSuperseded
                | RelayErrorCode::RelayBehind
                | RelayErrorCode::StaleQuotaReservation
                | RelayErrorCode::TemporarilyUnavailable
        )
    }

    pub const fn status_hint(&self) -> u16 {
        match self.code {
            RelayErrorCode::InvalidRequest => 400,
            RelayErrorCode::SessionExpired => 401,
            RelayErrorCode::DeviceRelinkRequired
            | RelayErrorCode::VerificationRequired
            | RelayErrorCode::ScopeDenied
            | RelayErrorCode::ScopeClosed
            | RelayErrorCode::MemberRemoved
            | RelayErrorCode::EntitlementDenied
            | RelayErrorCode::SeatLimitReached => 403,
            RelayErrorCode::QuotaDenied => 413,
            RelayErrorCode::RateLimited => 429,
            RelayErrorCode::ObjectNotDeleted
            | RelayErrorCode::Conflict
            | RelayErrorCode::HeadMoved
            | RelayErrorCode::AdmissionFrozen
            | RelayErrorCode::EpochSuperseded
            | RelayErrorCode::RelayBehind
            | RelayErrorCode::MembershipProofRequired
            | RelayErrorCode::AccountReconciliationRequired
            | RelayErrorCode::StaleQuotaReservation
            | RelayErrorCode::EntitlementPending => 409,
            RelayErrorCode::LinkExpired => 410,
            RelayErrorCode::NotFound | RelayErrorCode::ObjectUnavailable => 404,
            RelayErrorCode::TemporarilyUnavailable => 503,
            RelayErrorCode::UpdateRequired => 426,
        }
    }
}

pub(crate) const RELAY_ERROR_CORRELATION_ID_LENGTH: usize = 36;

pub fn is_valid_relay_error_correlation_id(value: &str) -> bool {
    let Some(uuid) = value.strip_prefix("rel_") else {
        return false;
    };
    value.len() == RELAY_ERROR_CORRELATION_ID_LENGTH
        && uuid.len() == 32
        && uuid
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        && uuid.as_bytes().get(12) == Some(&b'4')
        && uuid
            .as_bytes()
            .get(16)
            .is_some_and(|byte| matches!(byte, b'8' | b'9' | b'a' | b'b'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn correlated(error: RelayErrorResponse) -> RelayErrorResponse {
        error.with_correlation_id("rel_00000000000040008000000000000000")
    }

    #[test]
    fn contradictory_limit_facts_are_rejected() {
        let mut member_limit = RelayLimitRejection::collaborator_membership_limit(3);
        member_limit.resource = Some(RelayLimitResource::StorageBytes);
        assert!(!correlated(RelayErrorResponse::from_limit(member_limit)).is_valid());

        let mut seat_overage = RelayLimitRejection::paid_member_seat_limit(3);
        seat_overage.resource = Some(RelayLimitResource::StorageBytes);
        assert!(!correlated(RelayErrorResponse::from_limit(seat_overage)).is_valid());

        let mut storage_overage = RelayLimitRejection::paid_storage_quota_denied();
        storage_overage.freeze_reason = Some(RelayFreezeReason::SeatOverage);
        assert!(!correlated(RelayErrorResponse::from_limit(storage_overage)).is_valid());
    }

    #[test]
    fn canonical_limit_facts_remain_valid() {
        for limit in [
            RelayLimitRejection::collaborator_membership_limit(3),
            RelayLimitRejection::storage_quota_denied(),
            RelayLimitRejection::paid_member_seat_limit(3),
            RelayLimitRejection::paid_storage_quota_denied(),
        ] {
            assert!(correlated(RelayErrorResponse::from_limit(limit)).is_valid());
        }
    }
}
