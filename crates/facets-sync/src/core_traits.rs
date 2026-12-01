use facets_crypto::{EnvelopeHeadAttestation, EnvelopeKind};
use futures_util::future::BoxFuture;
use serde::{Deserialize, Serialize};

use crate::relay::transport::*;
use crate::ScopeId;

#[derive(Clone, PartialEq, Eq)]
pub struct VerifiedEnvelopePayload {
    pub scope_id: crate::ScopeId,
    pub stream_id: String,
    pub epoch: u64,
    pub sequence: u64,
    pub kind: EnvelopeKind,
    pub payload_bytes: Vec<u8>,
    pub head_attestation: Option<EnvelopeHeadAttestation>,
}

impl std::fmt::Debug for VerifiedEnvelopePayload {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("VerifiedEnvelopePayload")
            .field("scope_id", &self.scope_id)
            .field("stream_id", &self.stream_id)
            .field("epoch", &self.epoch)
            .field("sequence", &self.sequence)
            .field("kind", &self.kind)
            .field(
                "payload_bytes",
                &format_args!("<redacted:{} bytes>", self.payload_bytes.len()),
            )
            .field("head_attestation", &self.head_attestation)
            .finish()
    }
}

pub trait EnvelopeDecryptor: Send + Sync {
    type Error;

    fn decrypt_and_verify(
        &self,
        envelope: &SyncEnvelope,
    ) -> Result<VerifiedEnvelopePayload, Self::Error>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SpaceRole {
    Owner,
    Admin,
    Member,
    Viewer,
}

impl SpaceRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Admin => "admin",
            Self::Member => "member",
            Self::Viewer => "viewer",
        }
    }

    pub fn from_label(value: &str) -> Option<Self> {
        match value {
            "owner" => Some(Self::Owner),
            "admin" => Some(Self::Admin),
            "member" => Some(Self::Member),
            "viewer" => Some(Self::Viewer),
            _ => None,
        }
    }

    pub fn may_issue_member_invites(self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }

    pub fn may_publish(self) -> bool {
        !matches!(self, Self::Viewer)
    }
}

impl std::str::FromStr for SpaceRole {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::from_label(value).ok_or(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SyncMemberState {
    Active,
    Removed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SyncParticipantPublishAuthority {
    Allowed,
    Denied,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncParticipantAuthority {
    pub participant_id: String,
    pub account_subject: String,
    pub member_state: SyncMemberState,
    pub granted_at_epoch: u64,
    pub publish_authority: SyncParticipantPublishAuthority,
    pub publish_denied_at_epoch: Option<u64>,
    pub removed_at_epoch: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SyncDeviceState {
    Active,
    Revoked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncDeviceAuthority {
    pub device_id: String,
    pub device_binding_id: String,
    pub participant_id: String,
    pub signing_public_key: Vec<u8>,
    pub device_state: SyncDeviceState,
    pub granted_at_epoch: u64,
    pub revoked_at_epoch: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnownAuthorityFrontierStatus {
    Current,
    HistoricalOpen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownAuthorityFrontier {
    pub authority_frontier_id: String,
    pub frontier_epoch: u64,
    pub status: KnownAuthorityFrontierStatus,
}

impl KnownAuthorityFrontier {
    pub fn is_current(&self) -> bool {
        self.status == KnownAuthorityFrontierStatus::Current
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncAuthorityState {
    pub space_id: crate::SpaceId,
    pub scope_id: crate::ScopeId,
    pub stream_id: String,
    pub accepted_epoch: u64,
    pub authority_frontier_id: String,
    pub frontier_epoch: u64,
    pub known_frontiers: Vec<KnownAuthorityFrontier>,
    pub participants: Vec<SyncParticipantAuthority>,
    pub devices: Vec<SyncDeviceAuthority>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncAuthorityError {
    InvalidPublicData,
    PublicDataJsonIo,
    PublicDataJsonSyntax,
    PublicDataJsonData,
    PublicDataJsonEof,
    InvalidAuthorityState,
    MissingAuthorParticipantId,
    MissingAuthorDeviceId,
    MissingAuthorityFrontierId,
    MissingAuthorDeviceSignature,
    MalformedAuthorityFrontierId,
    MissingFrontierState,
    ScopeMismatch,
    StreamMismatch,
    FrontierEpochMismatch,
    UnknownAuthorityFrontier,
    AuthorityFrontierMismatch,
    ParticipantNotGranted,
    ParticipantPublishDenied,
    ParticipantRemoved,
    DeviceNotGranted,
    DeviceRevoked,
    DeviceSignatureMismatch,
}

impl SyncAuthorityError {
    pub fn error_class(&self) -> &'static str {
        match self {
            Self::InvalidPublicData
            | Self::PublicDataJsonIo
            | Self::PublicDataJsonSyntax
            | Self::PublicDataJsonData
            | Self::PublicDataJsonEof
            | Self::MissingAuthorParticipantId
            | Self::MissingAuthorDeviceId
            | Self::MissingAuthorityFrontierId
            | Self::MissingAuthorDeviceSignature => "sync-invalid-authority-metadata",
            Self::MalformedAuthorityFrontierId => "sync-malformed-authority-frontier",
            Self::InvalidAuthorityState => "sync-invalid-authority-state",
            Self::MissingFrontierState => "sync-missing-frontier-state",
            Self::ScopeMismatch | Self::StreamMismatch => "sync-authority-scope-mismatch",
            Self::FrontierEpochMismatch => "sync-frontier-epoch-mismatch",
            Self::UnknownAuthorityFrontier => "sync-unknown-authority-frontier",
            Self::AuthorityFrontierMismatch => "sync-authority-frontier-mismatch",
            Self::ParticipantNotGranted => "sync-participant-not-granted",
            Self::ParticipantPublishDenied => "sync-participant-publish-denied",
            Self::ParticipantRemoved => "sync-removed-participant",
            Self::DeviceNotGranted => "sync-device-not-granted",
            Self::DeviceRevoked => "sync-revoked-device",
            Self::DeviceSignatureMismatch => "sync-device-signature-mismatch",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayApplyConfig {
    pub scope_id: ScopeId,
    pub stream_id: String,
    pub accepted_epoch: u64,
    pub after_sequence: Option<u64>,
    pub limit: Option<u64>,
    pub authority: Option<SyncAuthorityState>,
    pub device_label: Option<String>,
    pub relay_head: RelayHeadAccess,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelayHeadAccess {
    Served,
    WithheldFromThisDevice,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReplayApplicationReport {
    pub fetched: usize,
    pub accepted: usize,
    pub rejected: usize,
    pub held: usize,
    pub appended: usize,
    pub highest_accepted_cursor_sequence: Option<u64>,
    pub highest_skipped_cursor_sequence: Option<u64>,
    pub settled_refusals: usize,
    pub settlement_progressed: bool,
    pub authority_catchup_required: bool,
    pub stopped_at_structure_boundary: bool,
    pub pass_incomplete: bool,
    pub reached_relay_head: bool,
    pub relay_has_more: bool,
}

impl ReplayApplicationReport {
    pub fn absorb(&mut self, incoming: Self) {
        self.fetched += incoming.fetched;
        self.accepted += incoming.accepted;
        self.rejected += incoming.rejected;
        self.held += incoming.held;
        self.appended += incoming.appended;
        self.highest_accepted_cursor_sequence = self
            .highest_accepted_cursor_sequence
            .max(incoming.highest_accepted_cursor_sequence);
        self.highest_skipped_cursor_sequence = self
            .highest_skipped_cursor_sequence
            .max(incoming.highest_skipped_cursor_sequence);
        self.settled_refusals = self
            .settled_refusals
            .saturating_add(incoming.settled_refusals);
        self.settlement_progressed |= incoming.settlement_progressed;
        self.authority_catchup_required |= incoming.authority_catchup_required;
        self.pass_incomplete |= incoming.pass_incomplete;
        self.reached_relay_head &= incoming.reached_relay_head;
        self.relay_has_more |= incoming.relay_has_more;
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct ReplayOpaqueUpdate {
    pub scope_id: crate::ScopeId,
    pub stream_id: String,
    pub remote_sequence: u64,
    pub update_bytes: Vec<u8>,
}

impl std::fmt::Debug for ReplayOpaqueUpdate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ReplayOpaqueUpdate")
            .field("scope_id", &self.scope_id)
            .field("stream_id", &self.stream_id)
            .field("remote_sequence", &self.remote_sequence)
            .field(
                "update_bytes",
                &format_args!("<redacted:{} bytes>", self.update_bytes.len()),
            )
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayControlEnvelope {
    pub scope_id: crate::ScopeId,
    pub stream_id: String,
    pub epoch: u64,
    pub sequence: u64,
    pub remote_sequence: u64,
    pub authority: RelaySignedHeader,
    pub protected_body: ProtectedSyncBody,
    pub payload_bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplayAppendOutcome {
    Appended,
    CursorAdvanced,
    Held,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenMlsReplayEnvelopeOutcome {
    Applied {
        outcome: ReplayAppendOutcome,
        payload: VerifiedEnvelopePayload,
    },
    AlreadyAppliedControl {
        outcome: ReplayAppendOutcome,
    },
    AlreadyAppliedLocalPublish {
        outcome: ReplayAppendOutcome,
    },
    RejectedWithProgress,
    AuthorityCatchupRequired,
    RejectedDeletedStream,
    InvalidBody,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayFailureClass {
    Retryable(String),
    Refused(String),
    RequestInvalid(String),
}

#[cfg(any(test, feature = "test-support"))]
pub trait RelayTransport {
    type Error;

    fn publish(
        &mut self,
        request: PublishEnvelopeRequest,
    ) -> Result<PublishEnvelopeResponse, Self::Error>;

    fn head(&mut self, request: StreamHeadRequest) -> Result<StreamHeadResponse, Self::Error>;
    fn replay(&mut self, request: ReplayRequest) -> Result<ReplayResponse, Self::Error>;

    fn last_history_generation(&self) -> Option<&str> {
        None
    }

    fn set_history_generation(&mut self, _history_generation: Option<&str>) {}

    fn supports_history_generation(&self) -> bool {
        false
    }

    fn classify_publish_error(&self, _error: &Self::Error) -> RelayFailureClass {
        RelayFailureClass::Retryable("relay-publish-failed".to_string())
    }
}

pub trait AsyncRelayTransport {
    type Error;

    fn publish_async(
        &mut self,
        request: PublishEnvelopeRequest,
    ) -> BoxFuture<'_, Result<PublishEnvelopeResponse, Self::Error>>;

    fn head_async(
        &mut self,
        request: StreamHeadRequest,
    ) -> BoxFuture<'_, Result<StreamHeadResponse, Self::Error>>;

    fn ensure_history_generation_async(
        &mut self,
        _request: EnsureRelayHistoryGenerationRequest,
    ) -> BoxFuture<'_, Result<(), Self::Error>> {
        Box::pin(async {
            panic!(
                "relay history-generation creation requires an explicit transport implementation"
            )
        })
    }
    fn replay_async(
        &mut self,
        request: ReplayRequest,
    ) -> BoxFuture<'_, Result<ReplayResponse, Self::Error>>;

    fn last_history_generation(&self) -> Option<&str> {
        None
    }

    fn set_history_generation(&mut self, _history_generation: Option<&str>) {}

    fn supports_history_generation(&self) -> bool {
        false
    }

    fn classify_publish_error(&self, _error: &Self::Error) -> RelayFailureClass {
        RelayFailureClass::Retryable("relay-publish-failed".to_string())
    }

    fn refused_as_relay_behind(&self, _error: &Self::Error) -> bool {
        false
    }
}
#[cfg(any(test, feature = "test-support"))]
pub trait RelayLiveTransport: RelayTransport + Send {
    fn connect_live(&mut self) -> Result<(), Self::Error>;

    fn subscribe(&mut self, subscription: RelaySubscription) -> Result<(), Self::Error>;

    fn subscribe_inbox(&mut self) -> Result<(), Self::Error>;

    fn unsubscribe(&mut self, subscription: RelaySubscription) -> Result<(), Self::Error>;

    fn try_next_live_push_message(&mut self) -> Result<Option<RelayLivePushMessage>, Self::Error>;
}

pub trait AsyncRelayLiveTransport: AsyncRelayTransport + Send {
    fn connect_live_async(&mut self) -> BoxFuture<'_, Result<(), Self::Error>>;

    fn publish_document_async(
        &mut self,
        request: PublishEnvelopeRequest,
        expected_history_generation: Option<String>,
    ) -> BoxFuture<'_, Result<PublishEnvelopeResponse, Self::Error>>;

    fn subscribe_async(
        &mut self,
        subscription: RelaySubscription,
    ) -> BoxFuture<'_, Result<(), Self::Error>>;

    fn subscribe_inbox_async(&mut self) -> BoxFuture<'_, Result<(), Self::Error>>;

    fn unsubscribe_async(
        &mut self,
        subscription: RelaySubscription,
    ) -> BoxFuture<'_, Result<(), Self::Error>>;

    fn try_next_live_push_message_async(
        &mut self,
    ) -> BoxFuture<'_, Result<Option<RelayLivePushMessage>, Self::Error>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimedOutboxEnvelope {
    pub outbox_id: u64,
    pub envelope: SyncEnvelope,
    pub attempt_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrainConfig {
    pub batch_limit: usize,
    pub max_serialized_payload_bytes: usize,
}

impl Default for DrainConfig {
    fn default() -> Self {
        Self {
            batch_limit: 1,
            max_serialized_payload_bytes: crate::RELAY_MAX_RESPONSE_BYTES,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DrainReport {
    pub claimed: usize,
    pub published: usize,
    pub serialized_payload_bytes: usize,
    pub retryable_failures: usize,
    pub refused_for_lost_publish: usize,
    pub highest_published_cursor_sequence: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrainError<OutboxError, TransportError, InvariantReason> {
    Outbox(OutboxError),
    Transport(TransportError),
    Invariant(InvariantReason),
    NumericRange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplayApplyError<TransportError, SinkError> {
    Transport(TransportError),
    Sink(SinkError),
    HistoryReplaced,
    NumericRange,
}
