#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::print_stdout))]
#![deny(unreachable_pub)]

pub mod account_picture;
mod core_traits;
mod document_size_limits;
mod files_tree;
mod outbox_retention;
mod payload_limits;
pub mod relay;
mod removal_row_vocabulary;
mod response_validation;
mod retry;
mod row_settlement_policy;
mod space_document_epoch_envelope;
mod space_document_epoch_envelope_opening;
mod space_scope_ids;
mod sync_ordering_contract;
mod sync_stream;
mod tasks;
mod wire_byte_encoding;

pub use core_traits::{
    AsyncRelayLiveTransport, AsyncRelayTransport, ClaimedOutboxEnvelope, DrainConfig, DrainError,
    DrainReport, EnvelopeDecryptor, KnownAuthorityFrontier, KnownAuthorityFrontierStatus,
    OpenMlsReplayEnvelopeOutcome, RelayFailureClass, RelayHeadAccess, ReplayAppendOutcome,
    ReplayApplicationReport, ReplayApplyConfig, ReplayApplyError, ReplayControlEnvelope,
    ReplayOpaqueUpdate, SpaceRole, SyncAuthorityError, SyncAuthorityState, SyncDeviceAuthority,
    SyncDeviceState, SyncMemberState, SyncParticipantAuthority, SyncParticipantPublishAuthority,
    VerifiedEnvelopePayload,
};
#[cfg(any(test, feature = "test-support"))]
pub use core_traits::{RelayLiveTransport, RelayTransport};
pub use document_size_limits::{
    DOCUMENT_CHARACTER_LIMIT, DOCUMENT_MARKDOWN_IMPORT_MAX_BYTES, DOCUMENT_MERGED_CHARACTER_CEILING,
};
pub use files_tree::FilesTreeAdmissionError;
pub use files_tree::{
    decode_files_tree_payload, encode_files_tree_payload, AcceptedFilesTreeEnvelope,
    FilesTreeAdmissionAuthority, FilesTreeEnvelopeKind,
};
pub use outbox_retention::SYNC_OUTBOX_ACKNOWLEDGED_RETENTION_MS;
pub use payload_limits::{
    encode_publish_request_within_limit, envelope_size, validate_envelope_limit,
    validate_membership_reconciliation_request_limit, validate_request_limit,
    validate_response_limit, RelayPayloadLimits, MAX_DOCUMENT_LANE_PAYLOAD_BYTES,
    MAX_MLS_APPLICATION_PAYLOAD_BYTES, MAX_SEALED_BODY_BYTES,
    RELAY_ADMISSION_DOCUMENT_PART_LIST_PAGE_SIZE, RELAY_MAX_ADMISSION_DOCUMENT_PARTS_PER_REQUEST,
    RELAY_MAX_ADMISSION_DOCUMENT_PARTS_PER_TARGET_EPOCH,
    RELAY_MAX_ADMISSION_DOCUMENT_PART_BYTES_PER_TARGET_EPOCH, RELAY_MAX_ENVELOPE_BYTES,
    RELAY_MAX_MEMBERSHIP_RECONCILIATION_REQUEST_BYTES, RELAY_MAX_REQUEST_BYTES,
    RELAY_MAX_RESPONSE_BYTES,
};
pub use relay::client::{
    RelayActivityCallback, RelayClientConfig, RelayClientDiagnosticClass, RelayClientError,
    RelayFailureDetail, SafeRelayResponseCoordinates, FACETS_OBJECT_STORE_EDGE_BASE_URL_ENV,
    FACETS_RELAY_BEARER_TOKEN_ENV, FACETS_RELAY_URL_ENV,
};
pub use relay::client_protocol_notice::relay_client_protocol_deadline_unix_seconds;
pub use relay::composite::CompositeRelayClient;
pub use relay::configured_base_url::{
    is_loopback_host, validate_configured_base_url, ConfiguredBaseUrlError,
};
pub use relay::error::{
    is_valid_relay_error_correlation_id, RelayErrorCode, RelayErrorResponse, RelayFreezeReason,
    RelayLimitCode, RelayLimitRejection, RelayLimitResource,
};
pub use relay::gateway::{BlockingRelayHttp, RelayDestination, RelayHttp};
pub(crate) use relay::http::normalize_base_url;
pub use relay::http::{
    decode_bounded_relay_json, relay_error_from_async_response, relay_error_from_status_body,
    relay_error_from_status_body_with_coordinates, relay_error_response_body_limit,
    safe_relay_response_coordinates, HttpRelayClient, HttpRelayClientFactory,
    HttpRelayConnectionPool, HISTORY_GENERATION_HEADER,
};
pub use relay::space_request_signing::{
    space_request_headers, SharedSpaceRequestSigner, SignedSpaceRequest, SpaceRequestSigner,
};
pub use relay::transport::{
    object_broker, relay_client_default_headers, space_membership_reconciliation_proof_sha256,
    AccountBillingStatusResponse, EnsureRelayHistoryGenerationRequest, MlsArtifactKind,
    MlsWelcomeArtifactPayload, PaidSpaceBillingStatusResponse, ProtectedSyncBody,
    PublishEnvelopeRequest, PublishEnvelopeResponse, ReadMlsArtifactsForDeviceRequest,
    ReadMlsArtifactsForDeviceResponse, RelayClientFrame, RelayControlPlaneHeaders,
    RelayDocumentPushEvent, RelayHistoryRestoreAnnouncement, RelayLivePushMessage, RelayPushEvent,
    RelayPushEventKind, RelayServerFrame, RelaySignedHeader, RelaySubscription, RemovalManifest,
    RemovalManifestAuthorship, ReplayRequest, ReplayResponse, ScopeEpochReservationRequest,
    ScopeEpochReservationResponse, ScopeFrozenRelayHead, SpaceAdmissionDocumentPart,
    SpaceAdmissionDocumentPartDigest, SpaceAdmissionDocumentPartListing,
    SpaceAdmissionDocumentPartsDeleteRequest, SpaceAdmissionDocumentPartsDeleteResponse,
    SpaceAdmissionDocumentPartsFetchRequest, SpaceAdmissionDocumentPartsFetchResponse,
    SpaceAdmissionDocumentPartsListRequest, SpaceAdmissionDocumentPartsListResponse,
    SpaceAdmissionDocumentPartsUploadRequest, SpaceAdmissionDocumentPartsUploadResponse,
    SpaceAdmissionDocumentPublicationCompletion, SpaceAdmissionDocumentPublicationCoverage,
    SpaceAdmissionPreflightRequest, SpaceAdmissionPreflightResponse, SpaceClosureFreezeRequest,
    SpaceClosureReconciliationRequest, SpaceClosureReconciliationResponse, SpaceMemberRosterEntry,
    SpaceMembershipAcceptedEvent, SpaceMembershipAdmissionDelivery, SpaceMembershipFreezeRequest,
    SpaceMembershipFreezeResponse, SpaceMembershipReconciliationOperation,
    SpaceMembershipReconciliationProof, SpaceMembershipReconciliationRequest,
    SpaceMembershipReconciliationResponse, SpaceMembershipReconciliationStatus,
    SpaceMembershipRosterResponse, SpaceMembershipRosterState, SpaceOpenInviteReleaseRequest,
    StoredMlsArtifact, StreamHeadRequest, StreamHeadResponse, SubmitMlsArtifact,
    SubmitMlsArtifactsBody, SyncEnvelope, SyncProtectionProfile, FREE_ACCOUNT_STORAGE_POOL_BYTES,
    MAX_PROTECTED_BODY_BYTES, RELAY_ACCOUNT_ID_HEADER, RELAY_ACCOUNT_PUBLIC_KEY_HEADER,
    RELAY_CLIENT_PROTOCOL, RELAY_CLIENT_PROTOCOL_HEADER, RELAY_DEVICE_ID_HEADER,
    RELAY_MINIMUM_CLIENT_PROTOCOL_FROM_HEADER, RELAY_MINIMUM_CLIENT_PROTOCOL_HEADER,
    RELAY_OLDEST_SERVED_CLIENT_PROTOCOL, SCOPE_EPOCH_RESERVATION_TTL_MS,
};
pub use relay::transport::{
    relay_document_publish_signed_body, valid_space_device_label,
    SpaceMemberKeyRegistrationRequest, SpaceMemberRegistrationCommitment,
    SpaceMemberRequestSignature, RELAY_DOCUMENT_PUBLISH_SIGNED_METHOD,
    RELAY_DOCUMENT_PUBLISH_SIGNED_PATH, RELAY_SPACE_DEVICE_HEADER, RELAY_SPACE_MEMBER_HEADER,
    RELAY_SPACE_MEMBER_PUBLIC_KEY_HEADER, RELAY_SPACE_SIGNATURE_HEADER, SPACE_DEVICE_LABEL_PREFIX,
};
#[cfg(test)]
pub(crate) use relay::websocket::normalize_ws_url_for_config;
pub(crate) use relay::websocket::RelayWebSocketClient;
pub use removal_row_vocabulary::RemovedDeviceRowLine;
pub(crate) use response_validation::*;
pub use retry::{
    classify_relay_client_error, relay_error_response_error_class,
    relay_limit_rejection_error_class, RelayErrorClass,
};
pub use row_settlement_policy::{
    attempt_report_for_relay_failure, delivery_next_retry_unix_ms, relay_error_class_failure,
    settle_attempt, settle_attempt_after_relay_delay, AttemptReport, DataWait, Gate, GoneReason,
    ProcessWait, RefusalReason, RetryReason, RowSettlement, RowVerdict, Wait, Wake,
};
pub use space_document_epoch_envelope::{
    relay_header_authenticated_data, space_document_epoch_coordinates,
};
pub use space_document_epoch_envelope_opening::open_space_document_epoch_envelope;
pub use space_scope_ids::{ScopeId, SpaceId};
pub use sync_ordering_contract::{
    render_sync_ordering_contract_json, sync_ordering_contract, CodeSite, ContractRule,
    InternalDetail, RuleContract, RuleStatus, RuleTable, Ruling,
};
pub use sync_stream::{
    files_tree_stream_id, space_document_lane_stream_id, space_operational_stream_id,
    LaneSequenceWindow, OlderEpochDocumentRow, RelayNumberingGap, RetrySealing, RowPrerequisite,
    SendOrder, SyncStreamClassification, SyncStreamKind, SyncWireLane, FILES_TREE_STREAM_PREFIX,
    LOCAL_SURFACE_STREAM_PREFIX, SPACE_AUTHORITY_STREAM_ID, SPACE_DOCUMENT_LANE_STREAM_PREFIX,
    SPACE_OPERATIONAL_STREAM_PREFIX,
};
pub use tasks::{launch, run_blocking, run_blocking_in_place, set_process_runtime};
pub use wire_byte_encoding::{
    LengthPrefixedFieldError, LengthPrefixedFieldReader, LengthPrefixedFieldWriter,
};

#[cfg(test)]
mod tests;
