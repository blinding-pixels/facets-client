use crate::validation::required_text_is_invalid;
use crate::StoreError;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustPinSource {
    ProviderAsserted,
    ManuallyVerified,
}

impl TrustPinSource {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::ProviderAsserted => "provider-asserted",
            Self::ManuallyVerified => "manually-verified",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "provider-asserted" => Ok(Self::ProviderAsserted),
            "manually-verified" => Ok(Self::ManuallyVerified),
            _ => Err(StoreError::InvalidTrustPinState),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustPinStatus {
    Active,
    Quarantined,
}

impl TrustPinStatus {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Quarantined => "quarantined",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "active" => Ok(Self::Active),
            "quarantined" => Ok(Self::Quarantined),
            _ => Err(StoreError::InvalidTrustPinState),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustPinEventKind {
    Introduced,
    Confirmed,
    RecoveryObserved,
    ConflictQuarantined,
    Reapproved,
}

impl TrustPinEventKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Introduced => "introduced",
            Self::Confirmed => "confirmed",
            Self::RecoveryObserved => "recovery-observed",
            Self::ConflictQuarantined => "conflict-quarantined",
            Self::Reapproved => "reapproved",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "introduced" => Ok(Self::Introduced),
            "confirmed" => Ok(Self::Confirmed),
            "recovery-observed" => Ok(Self::RecoveryObserved),
            "conflict-quarantined" => Ok(Self::ConflictQuarantined),
            "reapproved" => Ok(Self::Reapproved),
            _ => Err(StoreError::InvalidTrustPinState),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustPinAlarmKind {
    ConflictingBindingKeyQuarantined,
}

impl TrustPinAlarmKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::ConflictingBindingKeyQuarantined => "conflicting-binding-key-quarantined",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "conflicting-binding-key-quarantined" => Ok(Self::ConflictingBindingKeyQuarantined),
            _ => Err(StoreError::InvalidTrustPinState),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct TrustPinProvenance {
    pub timestamp_unix_ms: u64,
    pub originating_flow: String,
    pub evidence_artifact: Vec<u8>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewTrustPin {
    pub entry_id: String,
    pub owner_account_subject: String,
    pub subject_account_id: String,
    pub subject_clerk_subject_id: String,
    pub account_binding_public_key: Vec<u8>,
    pub authority_generation: u64,
    pub trust_source: TrustPinSource,
    pub provenance: TrustPinProvenance,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredTrustPinEntry {
    pub entry_id: String,
    pub owner_account_subject: String,
    pub subject_account_id: String,
    pub subject_clerk_subject_id: String,
    pub account_binding_public_key: Vec<u8>,
    pub last_accepted_authority_generation: u64,
    pub trust_source: TrustPinSource,
    pub status: TrustPinStatus,
    pub event_kind: TrustPinEventKind,
    pub supersedes_entry_id: Option<String>,
    pub conflict_with_entry_id: Option<String>,
    pub provenance: TrustPinProvenance,
    pub created_at_unix_ms: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredTrustPinAlarmEvent {
    pub alarm_id: String,
    pub owner_account_subject: String,
    pub subject_account_id: String,
    pub active_entry_id: String,
    pub quarantine_entry_id: String,
    pub alarm_kind: TrustPinAlarmKind,
    pub created_at_unix_ms: u64,
}

#[derive(Clone, PartialEq, Eq)]
#[allow(
    clippy::large_enum_variant,
    reason = "returned once per trust-pin write and matched immediately; boxing the quarantine variant only adds an allocation"
)]
pub enum TrustPinWriteOutcome {
    Introduced(StoredTrustPinEntry),
    Confirmed(StoredTrustPinEntry),
    RecoveryObserved(StoredTrustPinEntry),
    ConflictQuarantined {
        active_entry: StoredTrustPinEntry,
        quarantine_entry: StoredTrustPinEntry,
        alarm_event: StoredTrustPinAlarmEvent,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrustPinStoreError {
    Store(StoreError),
    ActivePinRequired,
    StaleGeneration {
        accepted_generation: u64,
        presented_generation: u64,
    },
    ReapprovalWithoutQuarantine,
    ManualVerificationStalePin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrustDependentOperationsRefusal {
    PinQuarantined,
    PinHistoryUnreadable(StoreError),
}

impl From<StoreError> for TrustDependentOperationsRefusal {
    fn from(error: StoreError) -> Self {
        Self::PinHistoryUnreadable(error)
    }
}

impl From<StoreError> for TrustPinStoreError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl fmt::Display for TrustPinStoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Store(error) => write!(formatter, "{error}"),
            Self::ActivePinRequired => {
                write!(formatter, "active trust pin required for update")
            }
            Self::StaleGeneration {
                accepted_generation,
                presented_generation,
            } => write!(
                formatter,
                "stale trust pin generation: accepted {accepted_generation}, presented {presented_generation}"
            ),
            Self::ReapprovalWithoutQuarantine => write!(
                formatter,
                "trust pin reapproval requires retained quarantine evidence"
            ),
            Self::ManualVerificationStalePin => write!(
                formatter,
                "manual verification requires the currently pinned key"
            ),
        }
    }
}

impl std::error::Error for TrustPinStoreError {}

impl fmt::Debug for TrustPinProvenance {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TrustPinProvenance")
            .field("timestamp_unix_ms", &self.timestamp_unix_ms)
            .field("originating_flow", &redact_text(&self.originating_flow))
            .field("evidence_artifact", &redact_bytes(&self.evidence_artifact))
            .finish()
    }
}

impl fmt::Debug for NewTrustPin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NewTrustPin")
            .field("entry_id", &self.entry_id)
            .field(
                "owner_account_subject",
                &redact_text(&self.owner_account_subject),
            )
            .field("subject_account_id", &redact_text(&self.subject_account_id))
            .field(
                "subject_clerk_subject_id",
                &redact_text(&self.subject_clerk_subject_id),
            )
            .field(
                "account_binding_public_key",
                &redact_bytes(&self.account_binding_public_key),
            )
            .field("authority_generation", &self.authority_generation)
            .field("trust_source", &self.trust_source)
            .field("provenance", &self.provenance)
            .finish()
    }
}

impl fmt::Debug for StoredTrustPinEntry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StoredTrustPinEntry")
            .field("entry_id", &self.entry_id)
            .field(
                "owner_account_subject",
                &redact_text(&self.owner_account_subject),
            )
            .field("subject_account_id", &redact_text(&self.subject_account_id))
            .field(
                "subject_clerk_subject_id",
                &redact_text(&self.subject_clerk_subject_id),
            )
            .field(
                "account_binding_public_key",
                &redact_bytes(&self.account_binding_public_key),
            )
            .field(
                "last_accepted_authority_generation",
                &self.last_accepted_authority_generation,
            )
            .field("trust_source", &self.trust_source)
            .field("status", &self.status)
            .field("event_kind", &self.event_kind)
            .field("supersedes_entry_id", &self.supersedes_entry_id)
            .field("conflict_with_entry_id", &self.conflict_with_entry_id)
            .field("provenance", &self.provenance)
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .finish()
    }
}

impl fmt::Debug for StoredTrustPinAlarmEvent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StoredTrustPinAlarmEvent")
            .field("alarm_id", &self.alarm_id)
            .field(
                "owner_account_subject",
                &redact_text(&self.owner_account_subject),
            )
            .field("subject_account_id", &redact_text(&self.subject_account_id))
            .field("active_entry_id", &self.active_entry_id)
            .field("quarantine_entry_id", &self.quarantine_entry_id)
            .field("alarm_kind", &self.alarm_kind)
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .finish()
    }
}

impl fmt::Debug for TrustPinWriteOutcome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Introduced(entry) => formatter.debug_tuple("Introduced").field(entry).finish(),
            Self::Confirmed(entry) => formatter.debug_tuple("Confirmed").field(entry).finish(),
            Self::RecoveryObserved(entry) => formatter
                .debug_tuple("RecoveryObserved")
                .field(entry)
                .finish(),
            Self::ConflictQuarantined {
                active_entry,
                quarantine_entry,
                alarm_event,
            } => formatter
                .debug_struct("ConflictQuarantined")
                .field("active_entry", active_entry)
                .field("quarantine_entry", quarantine_entry)
                .field("alarm_event", alarm_event)
                .finish(),
        }
    }
}

pub(crate) fn validate_new_trust_pin(pin: &NewTrustPin) -> Result<(), StoreError> {
    validate_trust_pin_fields(
        &pin.entry_id,
        &pin.owner_account_subject,
        &pin.subject_account_id,
        &pin.subject_clerk_subject_id,
        &pin.account_binding_public_key,
        pin.authority_generation,
        &pin.provenance,
    )
}

pub(crate) fn validate_loaded_trust_pin_entry(
    entry: StoredTrustPinEntry,
) -> Result<StoredTrustPinEntry, StoreError> {
    validate_trust_pin_fields(
        &entry.entry_id,
        &entry.owner_account_subject,
        &entry.subject_account_id,
        &entry.subject_clerk_subject_id,
        &entry.account_binding_public_key,
        entry.last_accepted_authority_generation,
        &entry.provenance,
    )?;
    if entry.status == TrustPinStatus::Quarantined
        && entry
            .conflict_with_entry_id
            .as_deref()
            .unwrap_or("")
            .trim()
            .is_empty()
    {
        return Err(StoreError::InvalidTrustPinState);
    }
    Ok(entry)
}

pub(crate) fn validate_loaded_trust_pin_alarm_event(
    alarm: StoredTrustPinAlarmEvent,
) -> Result<StoredTrustPinAlarmEvent, StoreError> {
    if required_text_is_invalid(&alarm.alarm_id)
        || required_text_is_invalid(&alarm.owner_account_subject)
        || required_text_is_invalid(&alarm.subject_account_id)
        || required_text_is_invalid(&alarm.active_entry_id)
        || required_text_is_invalid(&alarm.quarantine_entry_id)
        || alarm.created_at_unix_ms == 0
    {
        return Err(StoreError::InvalidTrustPinState);
    }
    Ok(alarm)
}

fn validate_trust_pin_fields(
    entry_id: &str,
    owner_account_subject: &str,
    subject_account_id: &str,
    subject_clerk_subject_id: &str,
    account_binding_public_key: &[u8],
    authority_generation: u64,
    provenance: &TrustPinProvenance,
) -> Result<(), StoreError> {
    if required_text_is_invalid(entry_id) {
        return Err(StoreError::InvalidTrustPinState);
    }
    crate::validation::validate_text(
        crate::StoreValidationField::OwnerAccountSubject,
        owner_account_subject,
    )?;
    if owner_account_subject.trim().is_empty() {
        return Err(StoreError::EmptyAccountSubject);
    }
    if required_text_is_invalid(subject_account_id)
        || required_text_is_invalid(subject_clerk_subject_id)
    {
        return Err(StoreError::InvalidTrustPinState);
    }
    if account_binding_public_key.is_empty()
        || authority_generation == 0
        || provenance.timestamp_unix_ms == 0
        || required_text_is_invalid(&provenance.originating_flow)
        || provenance.evidence_artifact.is_empty()
    {
        return Err(StoreError::InvalidTrustPinState);
    }
    Ok(())
}

fn redact_text(value: &str) -> String {
    if value.is_empty() {
        "<empty>".to_string()
    } else {
        "<redacted>".to_string()
    }
}

fn redact_bytes(value: &[u8]) -> String {
    format!("<redacted:{}>", value.len())
}
