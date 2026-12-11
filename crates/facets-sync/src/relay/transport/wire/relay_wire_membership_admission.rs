use super::SyncEnvelope;
use facets_crypto::{membership_reconciliation_proof_sha256, space_admission_document_part_sha256};
use serde::{Deserialize, Serialize};

const MEMBERSHIP_RECONCILIATION_PROOF_DOMAIN_V1: &[u8] =
    b"facets.space-membership.reconciliation-proof.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MlsArtifactKind {
    Welcome,
    Commit,
}

impl MlsArtifactKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Welcome => "welcome",
            Self::Commit => "commit",
        }
    }

    pub fn from_wire_name(value: &str) -> Option<Self> {
        match value {
            "welcome" => Some(Self::Welcome),
            "commit" => Some(Self::Commit),
            _ => None,
        }
    }
}

#[cfg(test)]
mod mls_artifact_kind_tests {
    use super::MlsArtifactKind;

    #[test]
    fn canonical_names_match_the_serde_wire_representation() {
        for kind in [MlsArtifactKind::Welcome, MlsArtifactKind::Commit] {
            assert_eq!(
                serde_json::to_string(&kind).expect("MLS artifact kind should serialize"),
                format!("\"{}\"", kind.as_str())
            );
            assert_eq!(MlsArtifactKind::from_wire_name(kind.as_str()), Some(kind));
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovalManifest {
    pub scope_id: crate::ScopeId,
    pub removal_epoch: u64,
    pub commit_identity: String,
    pub frozen_heads: Vec<ScopeFrozenRelayHead>,
    #[serde(with = "crate::wire_byte_encoding::base64_bytes")]
    pub sealed_authorship: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemovalManifestAuthorship {
    pub remover_device_id: String,
    #[serde(with = "crate::wire_byte_encoding::base64_bytes")]
    pub signature: Vec<u8>,
}

impl RemovalManifest {
    pub fn public_fields(&self) -> Vec<u8> {
        [
            self.scope_id.as_str().as_bytes().to_vec(),
            self.removal_epoch.to_be_bytes().to_vec(),
            self.commit_identity.as_bytes().to_vec(),
        ]
        .into_iter()
        .chain(self.frozen_heads.iter().flat_map(|head| {
            [
                head.stream_id.as_bytes().to_vec(),
                head.relay_sequence.to_be_bytes().to_vec(),
            ]
        }))
        .flat_map(|field| {
            (field.len() as u64)
                .to_be_bytes()
                .into_iter()
                .chain(field)
                .collect::<Vec<_>>()
        })
        .collect()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitMlsArtifact {
    pub kind: MlsArtifactKind,
    pub epoch: u64,
    pub target_device_id: Option<String>,
    #[serde(with = "crate::wire_byte_encoding::base64_bytes")]
    pub payload: Vec<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removal_manifest: Option<RemovalManifest>,
}

impl std::fmt::Debug for SubmitMlsArtifact {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SubmitMlsArtifact")
            .field("kind", &self.kind)
            .field("epoch", &self.epoch)
            .field("target_device_id", &self.target_device_id)
            .field("payload_len", &self.payload.len())
            .field("removal_manifest", &self.removal_manifest)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MlsWelcomeArtifactPayload {
    #[serde(with = "crate::wire_byte_encoding::base64_bytes")]
    pub welcome_bytes: Vec<u8>,
}

impl std::fmt::Debug for MlsWelcomeArtifactPayload {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MlsWelcomeArtifactPayload")
            .field("welcome_bytes_len", &self.welcome_bytes.len())
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitMlsArtifactsBody {
    pub artifacts: Vec<SubmitMlsArtifact>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadMlsArtifactsForDeviceRequest {
    pub scope_id: crate::ScopeId,
    pub stream_id: String,
    pub target_device_id: String,
    pub since_epoch_exclusive: Option<u64>,
    pub member_registration: Option<SpaceMemberKeyRegistrationRequest>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredMlsArtifact {
    pub kind: MlsArtifactKind,
    pub epoch: u64,
    pub target_device_id: Option<String>,
    #[serde(with = "crate::wire_byte_encoding::base64_bytes")]
    pub payload: Vec<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removal_manifest: Option<RemovalManifest>,
}

impl std::fmt::Debug for StoredMlsArtifact {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredMlsArtifact")
            .field("kind", &self.kind)
            .field("epoch", &self.epoch)
            .field("target_device_id", &self.target_device_id)
            .field("payload_len", &self.payload.len())
            .field("removal_manifest", &self.removal_manifest)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadMlsArtifactsForDeviceResponse {
    pub scope_id: crate::ScopeId,
    pub stream_id: String,
    pub target_device_id: String,
    pub artifacts: Vec<StoredMlsArtifact>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayControlPlaneHeaders {
    pub facets_account_id: String,
    pub device_id: String,
    pub account_public_key: String,
}

pub const RELAY_ACCOUNT_ID_HEADER: &str = "x-facets-account-id";

pub const RELAY_DEVICE_ID_HEADER: &str = "x-facets-device-id";

pub const RELAY_ACCOUNT_PUBLIC_KEY_HEADER: &str = "x-facets-account-public-key";

pub const RELAY_CLIENT_PROTOCOL_HEADER: &str = "x-facets-client-protocol";
pub const RELAY_CLIENT_PROTOCOL: u32 = 3;
pub const RELAY_OLDEST_SERVED_CLIENT_PROTOCOL: u32 = 3;
pub const RELAY_MINIMUM_CLIENT_PROTOCOL_HEADER: &str = "x-facets-minimum-client-protocol";
pub const RELAY_MINIMUM_CLIENT_PROTOCOL_FROM_HEADER: &str = "x-facets-minimum-client-protocol-from";

pub fn relay_client_default_headers() -> reqwest::header::HeaderMap {
    reqwest::header::HeaderMap::from_iter([(
        reqwest::header::HeaderName::from_static(RELAY_CLIENT_PROTOCOL_HEADER),
        reqwest::header::HeaderValue::from(RELAY_CLIENT_PROTOCOL),
    )])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SpaceMembershipReconciliationOperation {
    AdvanceEpoch,
    RemoveMember,
    UpdateMemberRole,
    FreezeMember,
}

impl SpaceMembershipReconciliationOperation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AdvanceEpoch => "advance-epoch",
            Self::RemoveMember => "remove-member",
            Self::UpdateMemberRole => "update-member-role",
            Self::FreezeMember => "freeze-member",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SpaceMembershipRosterState {
    Active,
    Revoked,
    Frozen,
}

impl SpaceMembershipRosterState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Revoked => "revoked",
            Self::Frozen => "frozen",
        }
    }

    pub fn from_label(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "revoked" => Some(Self::Revoked),
            "frozen" => Some(Self::Frozen),
            _ => None,
        }
    }
}

impl std::str::FromStr for SpaceMembershipRosterState {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::from_label(value).ok_or(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SpaceMembershipReconciliationStatus {
    Accepted,
    Duplicate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceMembershipReconciliationProof {
    pub control_envelope: SyncEnvelope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reserved_at_relay_sequence: Option<u64>,
    pub mls_artifacts: SubmitMlsArtifactsBody,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceAdmissionDocumentPartDigest {
    #[serde(with = "crate::wire_byte_encoding::base64_byte_array")]
    pub part_sha256: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceAdmissionDocumentPart {
    #[serde(with = "crate::wire_byte_encoding::base64_bytes")]
    pub sealed_part: Vec<u8>,
}

impl SpaceAdmissionDocumentPart {
    pub fn digest(&self) -> SpaceAdmissionDocumentPartDigest {
        SpaceAdmissionDocumentPartDigest {
            part_sha256: space_admission_document_part_sha256(&self.sealed_part),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceAdmissionDocumentPartsUploadRequest {
    pub target_epoch: u64,
    pub parts: Vec<SpaceAdmissionDocumentPart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completes_publication: Option<SpaceAdmissionDocumentPublicationCompletion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceAdmissionDocumentPublicationCompletion {
    pub parts: Vec<SpaceAdmissionDocumentPartDigest>,
    pub covers: SpaceAdmissionDocumentPublicationCoverage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceAdmissionDocumentPublicationCoverage {
    pub native_relay_sequence: u64,
    pub document_relay_sequence: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceAdmissionDocumentPartsUploadResponse {
    pub stored_part_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceAdmissionDocumentPartsListRequest {
    pub target_epoch: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<SpaceAdmissionDocumentPartDigest>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceAdmissionDocumentPartListing {
    #[serde(with = "crate::wire_byte_encoding::base64_byte_array")]
    pub part_sha256: [u8; 32],
    pub complete: bool,
}

impl SpaceAdmissionDocumentPartListing {
    pub fn digest(&self) -> SpaceAdmissionDocumentPartDigest {
        SpaceAdmissionDocumentPartDigest {
            part_sha256: self.part_sha256,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceAdmissionDocumentPartsListResponse {
    pub parts: Vec<SpaceAdmissionDocumentPartListing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_after: Option<SpaceAdmissionDocumentPartDigest>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub covers: Option<SpaceAdmissionDocumentPublicationCoverage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceAdmissionDocumentPartsFetchRequest {
    pub target_epoch: u64,
    pub parts: Vec<SpaceAdmissionDocumentPartDigest>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceAdmissionDocumentPartsFetchResponse {
    pub parts: Vec<SpaceAdmissionDocumentPart>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceAdmissionDocumentPartsDeleteRequest {
    pub target_epoch: u64,
    pub parts: Vec<SpaceAdmissionDocumentPartDigest>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceAdmissionDocumentPartsDeleteResponse {
    pub deleted_part_count: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SpaceMembershipReconciliationProofEncodingError {
    JsonIo,
    JsonSyntax,
    JsonData,
    JsonEof,
    NumericRange,
}

impl std::fmt::Debug for SpaceMembershipReconciliationProofEncodingError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("SpaceMembershipReconciliationProofEncodingError")
    }
}

pub fn space_membership_reconciliation_proof_sha256(
    proof: &SpaceMembershipReconciliationProof,
) -> Result<[u8; 32], SpaceMembershipReconciliationProofEncodingError> {
    let encoded = serde_json::to_vec(proof).map_err(|error| match error.classify() {
        serde_json::error::Category::Io => SpaceMembershipReconciliationProofEncodingError::JsonIo,
        serde_json::error::Category::Syntax => {
            SpaceMembershipReconciliationProofEncodingError::JsonSyntax
        }
        serde_json::error::Category::Data => {
            SpaceMembershipReconciliationProofEncodingError::JsonData
        }
        serde_json::error::Category::Eof => {
            SpaceMembershipReconciliationProofEncodingError::JsonEof
        }
    })?;
    let encoded_len =
        u64::try_from(encoded.len()).map_err(|std::num::TryFromIntError { .. }| {
            SpaceMembershipReconciliationProofEncodingError::NumericRange
        })?;
    let mut digest_input = Vec::with_capacity(
        MEMBERSHIP_RECONCILIATION_PROOF_DOMAIN_V1.len()
            + std::mem::size_of::<u64>()
            + encoded.len(),
    );
    digest_input.extend_from_slice(MEMBERSHIP_RECONCILIATION_PROOF_DOMAIN_V1);
    digest_input.extend_from_slice(&encoded_len.to_be_bytes());
    digest_input.extend_from_slice(&encoded);
    Ok(membership_reconciliation_proof_sha256(&digest_input))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScopeEpochReservationRequest {
    pub scope_id: crate::ScopeId,
    pub stream_ids: Vec<String>,
    pub client_mutation_id: String,
    pub base_epoch: u64,
    pub target_epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScopeFrozenRelayHead {
    pub stream_id: String,
    pub relay_sequence: u64,
}

pub const SCOPE_EPOCH_RESERVATION_TTL_MS: u64 = 120_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScopeEpochReservationResponse {
    pub granted: bool,
    pub held_by_peer: bool,
    pub frozen_heads: Vec<ScopeFrozenRelayHead>,
    pub expires_at_unix_ms: u64,
    pub cool_down_until_unix_ms: u64,
}

impl ScopeEpochReservationResponse {
    pub fn is_well_formed(&self, requested_stream_ids: &[String]) -> bool {
        if self.is_cool_down_refusal() {
            return self.frozen_heads.is_empty() && self.expires_at_unix_ms == 0;
        }
        self.has_exact_frozen_streams(requested_stream_ids)
    }

    pub fn is_cool_down_refusal(&self) -> bool {
        !self.granted && !self.held_by_peer && self.cool_down_until_unix_ms > 0
    }

    pub fn has_exact_frozen_streams(&self, requested_stream_ids: &[String]) -> bool {
        if self.granted == self.held_by_peer
            || self.expires_at_unix_ms == 0
            || self.frozen_heads.len() != requested_stream_ids.len()
        {
            return false;
        }
        let requested = requested_stream_ids
            .iter()
            .collect::<std::collections::BTreeSet<_>>();
        let returned = self
            .frozen_heads
            .iter()
            .map(|head| &head.stream_id)
            .collect::<std::collections::BTreeSet<_>>();
        requested.len() == requested_stream_ids.len()
            && returned.len() == self.frozen_heads.len()
            && requested == returned
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceMembershipAdmissionDelivery {
    pub mailbox_capability: String,
    pub sealed_welcome_base64: String,
}

impl std::fmt::Debug for SpaceMembershipAdmissionDelivery {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SpaceMembershipAdmissionDelivery")
            .field("mailbox_capability", &"<redacted>")
            .field(
                "sealed_welcome_base64",
                &format_args!("<redacted:{}>", self.sealed_welcome_base64.len()),
            )
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceMembershipReconciliationRequest {
    pub client_mutation_id: String,
    pub authority_event_id: String,
    pub operation: SpaceMembershipReconciliationOperation,
    pub actor_member_id: String,
    pub target_member_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_member_registration_commitment: Option<SpaceMemberRegistrationCommitment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admission_delivery: Option<SpaceMembershipAdmissionDelivery>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_device_label: Option<String>,
    pub target_role: crate::SpaceRole,
    pub target_state: SpaceMembershipRosterState,
    pub granted_at_epoch: u64,
    pub publish_denied_at_epoch: Option<u64>,
    pub revoked_at_epoch: Option<u64>,
    pub base_epoch: u64,
    pub accepted_epoch: u64,
    pub current_epoch: u64,
    pub proof: Option<SpaceMembershipReconciliationProof>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invite_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "operation",
    rename = "close-space",
    rename_all = "camelCase",
    deny_unknown_fields
)]
pub struct SpaceClosureReconciliationRequest {
    pub client_mutation_id: String,
    pub authority_event_id: String,
    pub scope_id: crate::ScopeId,
    pub actor_member_id: String,
    pub actor_device_id: String,
    pub base_epoch: u64,
    pub resulting_epoch: u64,
    pub proof: Option<SpaceMembershipReconciliationProof>,
}

impl<'de> Deserialize<'de> for SpaceClosureReconciliationRequest {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ClosureRequestVisitor;
        impl<'de> serde::de::Visitor<'de> for ClosureRequestVisitor {
            type Value = SpaceClosureReconciliationRequest;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a close-space reconciliation request")
            }

            fn visit_map<M: serde::de::MapAccess<'de>>(
                self,
                mut map: M,
            ) -> Result<Self::Value, M::Error> {
                const FIELDS: &[&str] = &[
                    "operation",
                    "clientMutationId",
                    "authorityEventId",
                    "scopeId",
                    "actorMemberId",
                    "actorDeviceId",
                    "baseEpoch",
                    "resultingEpoch",
                    "proof",
                ];
                let mut request = SpaceClosureReconciliationRequest {
                    client_mutation_id: String::new(),
                    authority_event_id: String::new(),
                    scope_id: String::new().into(),
                    actor_member_id: String::new(),
                    actor_device_id: String::new(),
                    base_epoch: 0,
                    resulting_epoch: 0,
                    proof: None,
                };
                let mut seen = 0_u16;
                while let Some(key) = map.next_key::<String>()? {
                    let Some(index) = FIELDS.iter().position(|&field| field == key) else {
                        return Err(serde::de::Error::unknown_field(&key, FIELDS));
                    };
                    if seen & (1 << index) != 0 {
                        return Err(serde::de::Error::duplicate_field(FIELDS[index]));
                    }
                    seen |= 1 << index;
                    match index {
                        0 => {
                            if map.next_value::<String>()? != "close-space" {
                                return Err(serde::de::Error::custom(
                                    "operation must be close-space",
                                ));
                            }
                        }
                        1 => request.client_mutation_id = map.next_value()?,
                        2 => request.authority_event_id = map.next_value()?,
                        3 => request.scope_id = map.next_value()?,
                        4 => request.actor_member_id = map.next_value()?,
                        5 => request.actor_device_id = map.next_value()?,
                        6 => request.base_epoch = map.next_value()?,
                        7 => request.resulting_epoch = map.next_value()?,
                        8 => request.proof = map.next_value()?,
                        _ => unreachable!(),
                    }
                }
                for (index, field) in FIELDS[..8].iter().enumerate() {
                    if seen & (1 << index) == 0 {
                        return Err(serde::de::Error::missing_field(field));
                    }
                }
                Ok(request)
            }
        }
        deserializer.deserialize_map(ClosureRequestVisitor)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceClosureFreezeRequest {
    pub reconciliation: SpaceClosureReconciliationRequest,
    pub native_stream_id: String,
    pub opaque_stream_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceClosureReconciliationResponse {
    pub settlement: SpaceMembershipReconciliationResponse,
    pub authority_event_id: String,
    pub commit_identity: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceMembershipFreezeRequest {
    pub reconciliation: SpaceMembershipReconciliationRequest,
    pub native_stream_id: String,
    pub opaque_stream_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceMembershipFreezeResponse {
    pub space_id: crate::SpaceId,
    pub frozen_until_unix_ms: u64,
    pub frozen_heads: Vec<ScopeFrozenRelayHead>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_event: Option<SpaceMembershipAcceptedEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceAdmissionPreflightRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invite_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold_until_unix_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces_invite_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceOpenInviteReleaseRequest {
    pub invite_label: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SpaceMemberRegistrationCommitment(
    #[serde(with = "crate::wire_byte_encoding::base64_byte_array")] pub [u8; 32],
);

impl std::fmt::Debug for SpaceMemberRegistrationCommitment {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_tuple("SpaceMemberRegistrationCommitment")
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceMemberKeyRegistrationRequest {
    #[serde(with = "crate::wire_byte_encoding::base64_byte_array")]
    pub registration_token: [u8; facets_crypto::SPACE_MEMBER_REGISTRATION_TOKEN_BYTES],
}

impl std::fmt::Debug for SpaceMemberKeyRegistrationRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SpaceMemberKeyRegistrationRequest")
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceAdmissionPreflightResponse {
    pub available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rejection: Option<crate::RelayLimitRejection>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceMemberRosterEntry {
    pub member_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member_key_id: Option<String>,
    pub role: crate::SpaceRole,
    pub state: SpaceMembershipRosterState,
    pub granted_at_epoch: u64,
    pub publish_denied_at_epoch: Option<u64>,
    pub revoked_at_epoch: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceMembershipRosterResponse {
    pub space_id: crate::SpaceId,
    pub accepted_epoch: u64,
    pub current_epoch: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_authority_event_id: Option<String>,
    pub members: Vec<SpaceMemberRosterEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceMembershipReconciliationResponse {
    pub status: SpaceMembershipReconciliationStatus,
    pub roster: SpaceMembershipRosterResponse,
    pub control_relay_sequence: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_event: Option<SpaceMembershipAcceptedEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceMembershipAcceptedEvent {
    pub authority_event_id: String,
    pub client_mutation_id: String,
    pub base_epoch: u64,
    pub resulting_epoch: u64,
}

impl SpaceMembershipAcceptedEvent {
    pub fn for_request(request: &SpaceMembershipReconciliationRequest) -> Self {
        Self {
            authority_event_id: request.authority_event_id.clone(),
            client_mutation_id: request.client_mutation_id.clone(),
            base_epoch: request.base_epoch,
            resulting_epoch: request.current_epoch,
        }
    }
}
