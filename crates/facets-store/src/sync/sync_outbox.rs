use facets_sync::SyncEnvelope;

use crate::StoreError;

pub const DEFAULT_SYNC_OUTBOX_CLAIM_OWNER_ID: &str = "facets-runtime-default";
pub use facets_sync::SYNC_OUTBOX_ACKNOWLEDGED_RETENTION_MS;
pub(crate) const SYNC_OUTBOX_REFUSED_CONTROL_RETENTION_MS: u64 = 30 * 24 * 60 * 60 * 1_000;
pub const SYNC_OUTBOX_COMPACTION_BATCH_SIZE: u64 = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwedSpaceWakes {
    pub scope_id: facets_sync::ScopeId,
    pub alerts_whole_space: bool,
    pub members: Vec<OwedMemberWake>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwedMemberWake {
    pub address: String,
    pub named: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwedPushWakes {
    pub through_owed_id: u64,
    pub spaces: Vec<OwedSpaceWakes>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncOutboxStatus {
    Waiting,
    InFlight,
    Sent,
    Acknowledged,
}

impl SyncOutboxStatus {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::InFlight => "in-flight",
            Self::Sent => "sent",
            Self::Acknowledged => "acknowledged",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "waiting" => Ok(Self::Waiting),
            "in-flight" => Ok(Self::InFlight),
            "sent" => Ok(Self::Sent),
            "acknowledged" => Ok(Self::Acknowledged),
            _ => Err(StoreError::Validation(
                crate::StoreValidationFailure::UnknownSyncOutboxStatus,
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncOutboxWaitCause {
    Retrying,
    AwaitingEpochInstall,
    SealedForOldEpoch,
    SpaceFrozenForMembership,
    OwnMembershipCatchUp,
}

impl SyncOutboxWaitCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Retrying => "retrying",
            Self::AwaitingEpochInstall => "awaiting-epoch-install",
            Self::SealedForOldEpoch => "sealed-for-old-epoch",
            Self::SpaceFrozenForMembership => "space-frozen-for-membership",
            Self::OwnMembershipCatchUp => "own-membership-catch-up",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        [
            Self::Retrying,
            Self::AwaitingEpochInstall,
            Self::SealedForOldEpoch,
            Self::SpaceFrozenForMembership,
            Self::OwnMembershipCatchUp,
        ]
        .into_iter()
        .find(|cause| cause.as_str() == value)
        .ok_or({
            StoreError::Validation(crate::StoreValidationFailure::UnknownSyncOutboxWaitCause)
        })
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum SyncOutboxAuthorship {
    Authored { envelope: SyncEnvelope },
    PendingAuthorship(PendingAuthorship),
}

#[derive(Clone, PartialEq, Eq)]
pub struct PendingAuthorship {
    placeholder: SyncEnvelope,
    pending_payload: Vec<u8>,
}

impl PendingAuthorship {
    pub(crate) fn pending_payload(&self) -> &[u8] {
        &self.pending_payload
    }

    pub(crate) fn carry_snapshot_as_update(&mut self) {
        if self.placeholder.kind == facets_crypto::EnvelopeKind::Snapshot {
            self.placeholder.kind = facets_crypto::EnvelopeKind::Update;
        }
    }
}

impl SyncOutboxAuthorship {
    pub fn pending(
        scope_id: facets_sync::ScopeId,
        stream_id: String,
        epoch: u64,
        lane_sequence: u64,
        kind: facets_crypto::EnvelopeKind,
        profile: facets_sync::SyncProtectionProfile,
        pending_payload: Vec<u8>,
    ) -> Self {
        let protected_body = match profile {
            facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage => {
                facets_sync::ProtectedSyncBody::OpenMlsPrivateMessage { bytes: Vec::new() }
            }
            facets_sync::SyncProtectionProfile::SpaceDocumentEpoch => {
                facets_sync::ProtectedSyncBody::SpaceDocumentEpoch {
                    nonce: [0; 12],
                    ciphertext: Vec::new(),
                }
            }
        };
        Self::PendingAuthorship(PendingAuthorship {
            placeholder: SyncEnvelope {
                scope_id,
                stream_id,
                epoch,
                lane_sequence,
                kind,
                protected_body,
                relay_signed_header_json: String::new(),
            },
            pending_payload,
        })
    }

    pub fn envelope(&self) -> &SyncEnvelope {
        match self {
            Self::Authored { envelope } => envelope,
            Self::PendingAuthorship(pending) => &pending.placeholder,
        }
    }

    pub fn pending_payload(&self) -> Option<&[u8]> {
        match self {
            Self::Authored { .. } => None,
            Self::PendingAuthorship(pending) => Some(pending.pending_payload()),
        }
    }

    pub fn is_pending(&self) -> bool {
        matches!(self, Self::PendingAuthorship(_))
    }
}

impl std::fmt::Debug for SyncOutboxAuthorship {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Authored { envelope } => formatter
                .debug_struct("Authored")
                .field("envelope", &RedactedEnvelopeDebug(envelope))
                .finish(),
            Self::PendingAuthorship(pending) => formatter
                .debug_struct("PendingAuthorship")
                .field("placeholder", &RedactedEnvelopeDebug(&pending.placeholder))
                .field(
                    "pending_payload",
                    &RedactedPayloadDebug::from(Some(pending.pending_payload())),
                )
                .finish(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncOutboxFileLinkKind {
    Creates,
    NeedsCreatePublished,
}

impl SyncOutboxFileLinkKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Creates => "creates",
            Self::NeedsCreatePublished => "needs-create-published",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncOutboxFileLink {
    pub file_id: String,
    pub kind: SyncOutboxFileLinkKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSyncOutboxItem {
    pub authorship: SyncOutboxAuthorship,
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewDocumentSyncOutboxItem {
    pub envelope: SyncEnvelope,
    pub pending_payload_bytes: Option<Vec<u8>>,
    pub body_kind: facets_crypto::ProjectDocumentBodyKind,
    pub update_part: Option<crate::DocumentUpdatePart>,
    pub logical_document_id: String,
}

impl std::fmt::Debug for NewDocumentSyncOutboxItem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NewDocumentSyncOutboxItem")
            .field("envelope", &RedactedEnvelopeDebug(&self.envelope))
            .field(
                "pending_payload_bytes",
                &RedactedPayloadDebug::from(self.pending_payload_bytes.as_deref()),
            )
            .field("body_kind", &self.body_kind)
            .field("logical_document_id", &"redacted")
            .field("update_part", &self.update_part)
            .finish()
    }
}

pub struct WaitingDocumentOutboxMerge {
    pub lane_sequence: u64,
    pub merged_payload: Vec<u8>,
}

#[derive(Debug)]
pub enum DocumentSavePlacement {
    WaitingHead(WaitingDocumentOutboxMerge),
    NewRows { first_lane_sequence: u64 },
}

#[derive(Debug)]
pub enum DocumentSaveOutbox {
    NewRows(Vec<NewDocumentSyncOutboxItem>),
    WaitingHead(NewDocumentSyncOutboxItem),
}

impl std::fmt::Debug for WaitingDocumentOutboxMerge {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WaitingDocumentOutboxMerge")
            .field("lane_sequence", &self.lane_sequence)
            .field(
                "merged_payload",
                &RedactedPayloadDebug::from(Some(self.merged_payload.as_slice())),
            )
            .finish()
    }
}

struct RedactedEnvelopeDebug<'a>(&'a SyncEnvelope);

impl std::fmt::Debug for RedactedEnvelopeDebug<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SyncEnvelope")
            .field("scope_id", &self.0.scope_id)
            .field("stream_id", &self.0.stream_id)
            .field("epoch", &self.0.epoch)
            .field("lane_sequence", &self.0.lane_sequence)
            .field("kind", &self.0.kind)
            .field("protected_body", &"redacted")
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct SyncOutboxDocumentMetadata {
    pub logical_document_id: String,
    pub update_part: Option<crate::DocumentUpdatePart>,
}

impl std::fmt::Debug for SyncOutboxDocumentMetadata {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SyncOutboxDocumentMetadata")
            .field("logical_document_id", &"redacted")
            .field("update_part", &self.update_part)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredSyncOutboxItem {
    pub outbox_id: u64,
    pub authorship: SyncOutboxAuthorship,
    pub author_device_id: Option<String>,
    pub native_logical_stream_id: Option<String>,
    pub native_logical_kind: Option<facets_crypto::EnvelopeKind>,
    pub local_update_sequence: Option<u64>,
    pub document: Option<SyncOutboxDocumentMetadata>,
    pub status: SyncOutboxStatus,
    pub claim_owner_id: Option<String>,
    pub attempt_count: u64,
    pub next_retry_unix_ms: Option<u64>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
    pub published_at_unix_ms: Option<u64>,
    pub published_relay_sequence: Option<u64>,
}

impl std::fmt::Debug for StoredSyncOutboxItem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredSyncOutboxItem")
            .field("outbox_id", &self.outbox_id)
            .field("authorship", &self.authorship)
            .field("local_update_sequence", &self.local_update_sequence)
            .field("document", &self.document)
            .field("status", &self.status)
            .field("claim_owner_id", &self.claim_owner_id)
            .field("attempt_count", &self.attempt_count)
            .field("next_retry_unix_ms", &self.next_retry_unix_ms)
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .field("updated_at_unix_ms", &self.updated_at_unix_ms)
            .field("published_at_unix_ms", &self.published_at_unix_ms)
            .field("published_relay_sequence", &self.published_relay_sequence)
            .finish()
    }
}

struct RedactedPayloadDebug(Option<usize>);

impl From<Option<&[u8]>> for RedactedPayloadDebug {
    fn from(payload: Option<&[u8]>) -> Self {
        Self(payload.map(<[u8]>::len))
    }
}

impl std::fmt::Debug for RedactedPayloadDebug {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            Some(length) => write!(formatter, "<{length} plaintext bytes redacted>"),
            None => formatter.write_str("None"),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum SyncOutboxReseal {
    RetainedOriginal,
    PendingPayload(Vec<u8>),
    DocumentParts(Vec<Vec<u8>>),
    FileTreeOperation(crate::FileTreeOperationReseal),
}

impl std::fmt::Debug for SyncOutboxReseal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RetainedOriginal => formatter.write_str("RetainedOriginal"),
            Self::PendingPayload(_) => formatter.write_str("PendingPayload(redacted)"),
            Self::DocumentParts(parts) => formatter
                .debug_struct("DocumentParts")
                .field("part_count", &parts.len())
                .finish(),
            Self::FileTreeOperation(operation) => formatter
                .debug_tuple("FileTreeOperation")
                .field(operation)
                .finish(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SyncOutboxPruneReport {
    pub acknowledged_pruned: u64,
    pub refused_controls_pruned: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncOutboxSpaceWait {
    pub space_id: facets_sync::SpaceId,
    pub cause: SyncOutboxWaitCause,
    pub since_unix_ms: u64,
    pub epoch: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncOutboxRowState {
    pub status: SyncOutboxStatus,
    pub refused_by_current_authority: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SyncOutboxStreamState {
    pub head_sequence: Option<u64>,
    pub first_control_status: Option<SyncOutboxStatus>,
    pub first_unresolved_control: Option<SyncOutboxRowState>,
}

impl SyncOutboxStreamState {
    pub fn first_control_awaits_delivery(&self) -> bool {
        match (self.first_control_status, self.first_unresolved_control) {
            (None | Some(SyncOutboxStatus::Acknowledged), _) => false,
            (_, Some(control)) if control.refused_by_current_authority => false,
            _ => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct SyncOutboxWorkObservation {
    pub control: Option<crate::SyncWorkItemObservation>,
    pub ordinary: Option<crate::SyncWorkItemObservation>,
    pub document_ordinary: Option<crate::SyncWorkItemObservation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncOutboxLocalUpdatePublication {
    Published,
    Awaiting,
    RefusedByCurrentAuthority,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncOutboxNativeAuthoringOutcome {
    Committed,
    ClaimLost,
    GroupStateAdvanced,
    RunAheadWindowExhausted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncOutboxDocumentAuthoringOutcome {
    Committed,
    ClaimLost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublishedEnvelopeReplayReceiptOutcome {
    NotAuthoredLocally,
    CursorAdvanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplayedDocumentLanePublicationOutcome {
    NotAuthoredLocally,
    SelfPublicationSettled,
}
