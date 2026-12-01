use crate::validation::required_text_is_invalid;
use crate::StoreError;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustRecoveryNoticeKind {
    SharedGroupOwnerRecoveryObserved,
    OwnAccountUninitiatedGenerationBump,
    DegradedTrustRapidSuccessiveBumps,
}

impl TrustRecoveryNoticeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SharedGroupOwnerRecoveryObserved => "shared-group-owner-recovery-observed",
            Self::OwnAccountUninitiatedGenerationBump => "own-account-uninitiated-generation-bump",
            Self::DegradedTrustRapidSuccessiveBumps => "degraded-trust-rapid-successive-bumps",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "shared-group-owner-recovery-observed" => Ok(Self::SharedGroupOwnerRecoveryObserved),
            "own-account-uninitiated-generation-bump" => {
                Ok(Self::OwnAccountUninitiatedGenerationBump)
            }
            "degraded-trust-rapid-successive-bumps" => Ok(Self::DegradedTrustRapidSuccessiveBumps),
            _ => Err(StoreError::InvalidTrustPinState),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewTrustRecoveryNotice {
    pub notice_id: String,
    pub owner_account_subject: String,
    pub subject_account_id: String,
    pub notice_kind: TrustRecoveryNoticeKind,
    pub authority_generation: u64,
    pub recovery_pin_entry_id: String,
    pub created_at_unix_ms: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredTrustRecoveryNotice {
    pub notice_id: String,
    pub owner_account_subject: String,
    pub subject_account_id: String,
    pub notice_kind: TrustRecoveryNoticeKind,
    pub authority_generation: u64,
    pub recovery_pin_entry_id: String,
    pub created_at_unix_ms: u64,
}

pub(crate) fn validate_new_trust_recovery_notice(
    notice: &NewTrustRecoveryNotice,
) -> Result<(), StoreError> {
    validate_trust_recovery_notice_fields(
        &notice.notice_id,
        &notice.owner_account_subject,
        &notice.subject_account_id,
        notice.authority_generation,
        &notice.recovery_pin_entry_id,
        notice.created_at_unix_ms,
    )
}

pub(crate) fn validate_loaded_trust_recovery_notice(
    notice: StoredTrustRecoveryNotice,
) -> Result<StoredTrustRecoveryNotice, StoreError> {
    validate_trust_recovery_notice_fields(
        &notice.notice_id,
        &notice.owner_account_subject,
        &notice.subject_account_id,
        notice.authority_generation,
        &notice.recovery_pin_entry_id,
        notice.created_at_unix_ms,
    )?;
    Ok(notice)
}

fn validate_trust_recovery_notice_fields(
    notice_id: &str,
    owner_account_subject: &str,
    subject_account_id: &str,
    authority_generation: u64,
    recovery_pin_entry_id: &str,
    created_at_unix_ms: u64,
) -> Result<(), StoreError> {
    if required_text_is_invalid(notice_id) || required_text_is_invalid(recovery_pin_entry_id) {
        return Err(StoreError::InvalidTrustPinState);
    }
    crate::validate_account_subject(owner_account_subject)?;
    crate::validate_account_subject(subject_account_id)?;
    if authority_generation == 0 || created_at_unix_ms == 0 {
        return Err(StoreError::InvalidTrustPinState);
    }
    Ok(())
}

impl fmt::Debug for NewTrustRecoveryNotice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NewTrustRecoveryNotice")
            .field("notice_id", &self.notice_id)
            .field("owner_account_subject", &"<redacted>")
            .field("subject_account_id", &"<redacted>")
            .field("notice_kind", &self.notice_kind)
            .field("authority_generation", &self.authority_generation)
            .field("recovery_pin_entry_id", &self.recovery_pin_entry_id)
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .finish()
    }
}

impl fmt::Debug for StoredTrustRecoveryNotice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StoredTrustRecoveryNotice")
            .field("notice_id", &self.notice_id)
            .field("owner_account_subject", &"<redacted>")
            .field("subject_account_id", &"<redacted>")
            .field("notice_kind", &self.notice_kind)
            .field("authority_generation", &self.authority_generation)
            .field("recovery_pin_entry_id", &self.recovery_pin_entry_id)
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .finish()
    }
}
