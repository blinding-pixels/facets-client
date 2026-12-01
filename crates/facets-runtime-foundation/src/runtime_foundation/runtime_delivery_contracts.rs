use facets_crypto::{EnvelopeKind, ProjectDocumentBodyKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CourierLogicalSelector {
    Control,
    DeletedSurface,
    RemovedDeviceUpdate,
    FilesTree,
    SpaceAuthorityUpdate,
    BoundedOpaque,
    DocumentUpdate,
    DocumentUpdatePart,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CourierOuterLaneRule {
    PersistedNativeLane,
    SpaceDocumentLane,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CourierOrderingPhase {
    BeforeMlsOpen,
    AfterMlsOpen,
    AfterDocumentSelfPublication,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourierStreamDescriptor {
    pub owner_feature: &'static str,
    pub selector: CourierLogicalSelector,
    pub envelope_kinds: &'static [EnvelopeKind],
    pub body_kinds: &'static [ProjectDocumentBodyKind],
    pub outer_lane: CourierOuterLaneRule,
    pub relay_routes: &'static [&'static str],
    pub phase: CourierOrderingPhase,
    pub precedence: u16,
}
pub const COURIER_SHARED_RELAY_ROUTE_TEMPLATES: &[&str] = &[
    "/v1/sync/envelopes",
    "/v1/sync/scopes/{scope_id}/streams/{stream_id}/head",
    "/v1/sync/scopes/{scope_id}/streams/{stream_id}/history-generation",
    "/v1/sync/scopes/{scope_id}/streams/{stream_id}/replay",
    "/v1/sync/ws",
];
pub enum CourierReceiverEntry<H, P> {
    NativeLogical(CourierNativeReceiverEntry<H>),
    GuardTakingControl {
        already_applied: fn(
            &H,
            crate::bootstrap::main_store_access::MainStoreGuard<'_>,
            facets_sync::ReplayControlEnvelope,
            facets_store::StoredSyncAuthorityState,
            &[u8],
        )
            -> Result<facets_sync::ReplayAppendOutcome, facets_store::StoreError>,
        received: fn(
            &H,
            facets_sync::ReplayControlEnvelope,
            super::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication,
        ) -> Result<
            super::runtime_control_contracts::ReceivedControlEnvelopeStep,
            facets_store::StoreError,
        >,
    },
    DocumentBody(
        fn(
            &H,
            &facets_sync::SyncAuthorityState,
            &facets_sync::SyncEnvelope,
            &facets_sync::RelaySignedHeader,
            facets_crypto::ProjectDocumentEpochBody,
            u64,
            bool,
            &mut P,
        ) -> Result<
            super::runtime_delivery_contracts::DocumentLaneReplayReceipt,
            crate::RuntimeStoreAccessError,
        >,
    ),
}
pub enum CourierNativeReceiverEntry<H> {
    Replay(
        fn(
            &H,
            &facets_sync::RelaySignedHeader,
            super::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication,
            u64,
            &str,
        ) -> Result<facets_sync::ReplayAppendOutcome, facets_store::StoreError>,
    ),
    Projection(
        fn(
            &H,
            &facets_sync::SyncAuthorityState,
            &facets_sync::RelaySignedHeader,
            super::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication,
            u64,
            &str,
        ) -> Result<
            super::runtime_delivery_contracts::ProjectionReceiveOutcome,
            facets_store::StoreError,
        >,
    ),
    Mls(
        fn(
            &H,
            super::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication,
            u64,
            &str,
        )
            -> Result<facets_store::ReceivedMlsApplicationOutcome, facets_store::StoreError>,
    ),
    RemovedDevice(
        fn(
            &H,
            &facets_sync::SyncAuthorityState,
            &facets_sync::SyncEnvelope,
            u64,
            Option<&facets_store::NativeReceiveCoordinates>,
        ) -> Result<(), facets_store::StoreError>,
    ),
}
pub struct CourierRegisteredReceiver<H, P> {
    pub descriptor: CourierStreamDescriptor,
    pub receiver: CourierReceiverEntry<H, P>,
}
impl CourierLogicalSelector {
    pub fn document_kind(self) -> Option<ProjectDocumentBodyKind> {
        match self {
            Self::DocumentUpdate => Some(ProjectDocumentBodyKind::Update),
            Self::DocumentUpdatePart => Some(ProjectDocumentBodyKind::UpdatePart),
            _ => None,
        }
    }
    pub fn required_precedence(self) -> u16 {
        match self {
            Self::Control => 0,
            Self::DeletedSurface => 10,
            Self::RemovedDeviceUpdate => 20,
            Self::FilesTree => 40,
            Self::SpaceAuthorityUpdate => 60,
            Self::BoundedOpaque => 70,
            Self::DocumentUpdate => 30,
            Self::DocumentUpdatePart => 40,
        }
    }
}

pub enum ProjectionReceiveOutcome {
    Applied(facets_sync::ReplayAppendOutcome),
    RejectedWithProgress,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentLaneReceiveOutcome {
    Received(facets_store::ReceivedDocumentRouteOutcome),
    SelfPublicationSettled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentLaneReplayReceipt {
    pub logical_document_id: String,
    pub author_device_id: String,
    pub outcome: DocumentLaneReceiveOutcome,
}

use facets_crypto::OpenMlsPersistedEpoch;
use facets_sync::VerifiedEnvelopePayload;

pub struct ProcessedOpenMlsSyncApplication {
    payload: VerifiedEnvelopePayload,
    sender_mls_signature_key: Vec<u8>,
    sender_credential_bytes: Vec<u8>,
    expected_epoch: OpenMlsPersistedEpoch,
    updated_epoch: OpenMlsPersistedEpoch,
    committed_authority_epoch: u64,
    native_receive: Option<facets_store::NativeReceiveCoordinates>,
    diagnostic_attempt: Option<super::mls_diagnostic_attempt::OpenMlsApplicationDiagnosticAttempt>,
}

impl ProcessedOpenMlsSyncApplication {
    pub fn from_verified_openmls_application(
        payload: VerifiedEnvelopePayload,
        sender_mls_signature_key: Vec<u8>,
        sender_credential_bytes: Vec<u8>,
        expected_epoch: OpenMlsPersistedEpoch,
        updated_epoch: OpenMlsPersistedEpoch,
        committed_authority_epoch: u64,
        diagnostic_attempt: Option<
            super::mls_diagnostic_attempt::OpenMlsApplicationDiagnosticAttempt,
        >,
    ) -> Self {
        Self {
            payload,
            sender_mls_signature_key,
            sender_credential_bytes,
            expected_epoch,
            updated_epoch,
            committed_authority_epoch,
            native_receive: None,
            diagnostic_attempt,
        }
    }
    pub fn payload(&self) -> &VerifiedEnvelopePayload {
        &self.payload
    }
    pub fn committed_authority_epoch(&self) -> u64 {
        self.committed_authority_epoch
    }
    pub fn sender_mls_signature_key(&self) -> &[u8] {
        &self.sender_mls_signature_key
    }
    pub fn native_receive(&self) -> Option<&facets_store::NativeReceiveCoordinates> {
        self.native_receive.as_ref()
    }
    pub fn set_native_receive(
        &mut self,
        native_receive: Option<facets_store::NativeReceiveCoordinates>,
    ) {
        self.native_receive = native_receive;
    }
    pub fn diagnostic_attempt(
        &self,
    ) -> Option<super::mls_diagnostic_attempt::OpenMlsApplicationDiagnosticAttempt> {
        self.diagnostic_attempt
    }
    pub fn into_received_application_state(
        self,
        relay_sequence: u64,
        logical_stream_id: String,
        logical_kind: facets_crypto::EnvelopeKind,
    ) -> facets_store::ReceivedMlsApplicationState {
        facets_store::ReceivedMlsApplicationState {
            expected_epoch: self.expected_epoch,
            updated_epoch: self.updated_epoch,
            authority_epoch: self.committed_authority_epoch,
            relay_sequence,
            logical_stream_id,
            logical_kind,
            native_receive: self.native_receive,
        }
    }
    pub fn into_received_payload_and_state(
        self,
        relay_sequence: u64,
    ) -> (
        VerifiedEnvelopePayload,
        facets_store::ReceivedMlsApplicationState,
    ) {
        let Self {
            payload,
            expected_epoch,
            updated_epoch,
            committed_authority_epoch,
            native_receive,
            ..
        } = self;
        let state = facets_store::ReceivedMlsApplicationState {
            expected_epoch,
            updated_epoch,
            authority_epoch: committed_authority_epoch,
            relay_sequence,
            logical_stream_id: payload.stream_id.clone(),
            logical_kind: payload.kind,
            native_receive,
        };
        (payload, state)
    }
    pub fn into_received_control_application(
        self,
        relay_sequence: u64,
        logical_stream_id: String,
    ) -> (
        facets_store::ReceivedMlsApplicationState,
        Vec<u8>,
        Vec<u8>,
        VerifiedEnvelopePayload,
    ) {
        let Self {
            payload,
            sender_mls_signature_key,
            sender_credential_bytes,
            expected_epoch,
            updated_epoch,
            committed_authority_epoch,
            native_receive,
            ..
        } = self;
        (
            facets_store::ReceivedMlsApplicationState {
                expected_epoch,
                updated_epoch,
                authority_epoch: committed_authority_epoch,
                relay_sequence,
                logical_stream_id,
                logical_kind: facets_crypto::EnvelopeKind::Control,
                native_receive,
            },
            sender_mls_signature_key,
            sender_credential_bytes,
            payload,
        )
    }
}

pub fn received_mls_application_outcome_to_replay(
    outcome: facets_store::ReceivedMlsApplicationOutcome,
) -> Result<facets_sync::ReplayAppendOutcome, facets_store::StoreError> {
    match outcome {
        facets_store::ReceivedMlsApplicationOutcome::Applied => {
            Ok(facets_sync::ReplayAppendOutcome::Appended)
        }
        facets_store::ReceivedMlsApplicationOutcome::CursorAdvanced
        | facets_store::ReceivedMlsApplicationOutcome::AwaitingDependency(_) => {
            Ok(facets_sync::ReplayAppendOutcome::CursorAdvanced)
        }
        facets_store::ReceivedMlsApplicationOutcome::GroupStateAdvanced => {
            Err(facets_store::StoreError::InvalidKeyingState)
        }
    }
}
