use serde::{Deserialize, Serialize};
use std::fmt;

pub const INVITE_ENVELOPE_OWNER_HEADER: &str = "x-facets-invite-envelope-owner";

pub fn invite_envelope_owner_header_value(owner_secret: &[u8]) -> String {
    base64::Engine::encode(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
        owner_secret,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteEnvelopeDeliveryState {
    AdmissionRejected,
    AwaitingRecipientKey,
    PreAdmitted,
    SealedReady,
}

impl InviteEnvelopeDeliveryState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AwaitingRecipientKey => "awaiting-recipient-key",
            Self::PreAdmitted => "pre-admitted",
            Self::SealedReady => "sealed-ready",
            Self::AdmissionRejected => "admission-rejected",
        }
    }

    pub fn from_label(value: &str) -> Option<Self> {
        match value {
            "awaiting-recipient-key" => Some(Self::AwaitingRecipientKey),
            "pre-admitted" => Some(Self::PreAdmitted),
            "sealed-ready" => Some(Self::SealedReady),
            "admission-rejected" => Some(Self::AdmissionRejected),
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteEnvelopePackageUploadRequest {
    pub envelope_id: String,
    pub recipient_claim_handle: String,
    pub delivery_state: String,
    pub recipient_facets_account_id: Option<String>,
    pub recipient_authority_generation: Option<u64>,
    pub recipient_assertion_sha256: Option<String>,
    pub package_bytes_base64: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inviter_wake_address: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteEnvelopePackageResponse {
    pub admission_rejection_package_bytes_base64: Option<String>,
    pub envelope_id: String,
    pub recipient_claim_handle: String,
    pub package_bytes_base64: String,
    pub uploaded_at_unix_ms: i64,
    pub consumed_at_unix_ms: Option<i64>,
    pub pre_admitted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InviteEnvelopeRecipientWakeRequest {
    pub envelope_id: String,
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InviteAdmissionMailboxRequest {
    pub mailbox_capability: String,
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteAdmissionMailboxResponse {
    pub sealed_admission_welcome_base64: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteEnvelopePackageListResponse {
    pub packages: Vec<InviteEnvelopePackageResponse>,
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteClaimPackageUploadRequest {
    pub envelope_id: String,
    pub package_bytes_base64: String,
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteClaimPackageResponse {
    pub relay_claim_package_id: i64,
    pub envelope_id: String,
    pub package_bytes_base64: String,
    pub package_sha256: String,
    pub uploaded_at_unix_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteClaimPackageListResponse {
    pub packages: Vec<InviteClaimPackageResponse>,
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceAdmissionRequestPackageUploadRequest {
    pub request_id: String,
    pub package_bytes_base64: String,
}

pub const DEVICE_ADMISSION_REQUEST_PACKAGE_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceAdmissionRequestPackagePayload {
    pub version: u32,
    pub request_id: String,
    pub space_id: crate::SpaceId,
    pub requesting_account_subject: String,
    pub new_device_id: String,
    pub new_device_binding_id: String,
    pub new_device_signing_public_key_base64: String,
    pub key_package_bytes_base64: String,
    pub last_known_device_sequence_frontier: Option<String>,
    pub accepted_epoch: u64,
    pub authority_event_id: String,
    pub canonical_payload_hash: String,
    pub admission_state: String,
    pub expires_at_unix_ms: u64,
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceAdmissionRequestPackageResponse {
    pub request_id: String,
    pub package_bytes_base64: String,
    pub package_sha256: String,
    pub uploaded_at_unix_ms: i64,
    pub consumed_at_unix_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceAdmissionRequestPackageListResponse {
    pub packages: Vec<DeviceAdmissionRequestPackageResponse>,
}

pub const INVITE_ADMISSION_MAILBOX_CAPABILITY_HEX_LEN: usize = 64;

pub fn invite_admission_mailbox_capability_is_well_formed(mailbox_capability: &str) -> bool {
    mailbox_capability.len() == INVITE_ADMISSION_MAILBOX_CAPABILITY_HEX_LEN
        && mailbox_capability
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

impl fmt::Debug for InviteAdmissionMailboxRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InviteAdmissionMailboxRequest")
            .field("mailbox_capability", &"<redacted>")
            .finish()
    }
}

impl fmt::Debug for InviteAdmissionMailboxResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InviteAdmissionMailboxResponse")
            .field(
                "sealed_admission_welcome_base64",
                &format_args!("<redacted:{}>", self.sealed_admission_welcome_base64.len()),
            )
            .finish()
    }
}

macro_rules! impl_redacted_package_debug {
    (
        $type:ty,
        $name:literal,
        visible [$($field:ident),* $(,)?],
        redacted [$($redacted_field:ident),* $(,)?]
    ) => {
        impl fmt::Debug for $type {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                let mut debug = formatter.debug_struct($name);
                $(debug.field(stringify!($field), &self.$field);)*
                $(debug.field(stringify!($redacted_field), &"<redacted>");)*
                debug
                    .field(
                        "package_bytes_base64",
                        &format_args!("<redacted:{}>", self.package_bytes_base64.len()),
                    )
                    .finish()
            }
        }
    };
}

impl_redacted_package_debug!(
    InviteEnvelopePackageUploadRequest,
    "InviteEnvelopePackageUploadRequest",
    visible [
        envelope_id,
        delivery_state,
        recipient_facets_account_id,
        recipient_authority_generation,
        recipient_assertion_sha256,
    ],
    redacted [recipient_claim_handle]
);
impl_redacted_package_debug!(
    InviteEnvelopePackageResponse,
    "InviteEnvelopePackageResponse",
    visible [
        envelope_id,
        uploaded_at_unix_ms,
        consumed_at_unix_ms,
        pre_admitted,
    ],
    redacted [recipient_claim_handle]
);
impl_redacted_package_debug!(
    InviteClaimPackageUploadRequest,
    "InviteClaimPackageUploadRequest",
    visible [envelope_id],
    redacted []
);
impl_redacted_package_debug!(
    InviteClaimPackageResponse,
    "InviteClaimPackageResponse",
    visible [
        relay_claim_package_id,
        envelope_id,
        package_sha256,
        uploaded_at_unix_ms,
    ],
    redacted []
);
impl_redacted_package_debug!(
    DeviceAdmissionRequestPackageUploadRequest,
    "DeviceAdmissionRequestPackageUploadRequest",
    visible [request_id],
    redacted []
);
impl_redacted_package_debug!(
    DeviceAdmissionRequestPackageResponse,
    "DeviceAdmissionRequestPackageResponse",
    visible [
        request_id,
        package_sha256,
        uploaded_at_unix_ms,
        consumed_at_unix_ms,
    ],
    redacted []
);

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn invite_package_wire_vectors_preserve_the_existing_json_contract() {
        assert_wire_vector(
            InviteEnvelopeRecipientWakeRequest {
                envelope_id: "envelope-a".to_string(),
            },
            json!({ "envelopeId": "envelope-a" }),
        );
        assert_wire_vector(
            InviteEnvelopePackageUploadRequest {
                envelope_id: "envelope-a".to_string(),
                recipient_claim_handle: "claim-a".to_string(),
                delivery_state: "sealed-ready".to_string(),
                recipient_facets_account_id: Some("account-b".to_string()),
                recipient_authority_generation: Some(7),
                recipient_assertion_sha256: Some("a".repeat(64)),
                package_bytes_base64: "cGFja2FnZQ==".to_string(),
                inviter_wake_address: None,
            },
            json!({
                "envelopeId": "envelope-a",
                "recipientClaimHandle": "claim-a",
                "deliveryState": "sealed-ready",
                "recipientFacetsAccountId": "account-b",
                "recipientAuthorityGeneration": 7,
                "recipientAssertionSha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "packageBytesBase64": "cGFja2FnZQ=="
            }),
        );
        assert_wire_vector(
            InviteEnvelopePackageResponse {
                admission_rejection_package_bytes_base64: None,
                envelope_id: "envelope-a".to_string(),
                recipient_claim_handle: "claim-a".to_string(),
                package_bytes_base64: "cGFja2FnZQ==".to_string(),
                uploaded_at_unix_ms: 11,
                consumed_at_unix_ms: None,
                pre_admitted: true,
            },
            json!({
                "envelopeId": "envelope-a",
                "recipientClaimHandle": "claim-a",
                "packageBytesBase64": "cGFja2FnZQ==",
                "uploadedAtUnixMs": 11,
                "admissionRejectionPackageBytesBase64": null,
                "consumedAtUnixMs": null,
                "preAdmitted": true
            }),
        );
        assert_wire_vector(
            InviteClaimPackageUploadRequest {
                envelope_id: "envelope-a".to_string(),
                package_bytes_base64: "Y2xhaW0=".to_string(),
            },
            json!({
                "envelopeId": "envelope-a",
                "packageBytesBase64": "Y2xhaW0="
            }),
        );
        assert_wire_vector(
            InviteClaimPackageResponse {
                relay_claim_package_id: 13,
                envelope_id: "envelope-a".to_string(),
                package_bytes_base64: "Y2xhaW0=".to_string(),
                package_sha256: "b".repeat(64),
                uploaded_at_unix_ms: 17,
            },
            json!({
                "relayClaimPackageId": 13,
                "envelopeId": "envelope-a",
                "packageBytesBase64": "Y2xhaW0=",
                "packageSha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                "uploadedAtUnixMs": 17
            }),
        );
        assert_wire_vector(
            DeviceAdmissionRequestPackageUploadRequest {
                request_id: "request-a".to_string(),
                package_bytes_base64: "ZGV2aWNl".to_string(),
            },
            json!({
                "requestId": "request-a",
                "packageBytesBase64": "ZGV2aWNl"
            }),
        );
        assert_wire_vector(
            DeviceAdmissionRequestPackageResponse {
                request_id: "request-a".to_string(),
                package_bytes_base64: "ZGV2aWNl".to_string(),
                package_sha256: "c".repeat(64),
                uploaded_at_unix_ms: 19,
                consumed_at_unix_ms: Some(23),
            },
            json!({
                "requestId": "request-a",
                "packageBytesBase64": "ZGV2aWNl",
                "packageSha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
                "uploadedAtUnixMs": 19,
                "consumedAtUnixMs": 23
            }),
        );
        assert_wire_vector(
            InviteEnvelopePackageListResponse {
                packages: vec![InviteEnvelopePackageResponse {
                    admission_rejection_package_bytes_base64: None,
                    envelope_id: "envelope-a".to_string(),
                    recipient_claim_handle: "claim-a".to_string(),
                    package_bytes_base64: "cGFja2FnZQ==".to_string(),
                    uploaded_at_unix_ms: 11,
                    consumed_at_unix_ms: None,
                    pre_admitted: false,
                }],
            },
            json!({
                "packages": [{
                    "envelopeId": "envelope-a",
                    "recipientClaimHandle": "claim-a",
                    "packageBytesBase64": "cGFja2FnZQ==",
                    "uploadedAtUnixMs": 11,
                    "admissionRejectionPackageBytesBase64": null,
                    "consumedAtUnixMs": null,
                    "preAdmitted": false
                }]
            }),
        );
        assert_wire_vector(
            InviteClaimPackageListResponse {
                packages: vec![InviteClaimPackageResponse {
                    relay_claim_package_id: 13,
                    envelope_id: "envelope-a".to_string(),
                    package_bytes_base64: "Y2xhaW0=".to_string(),
                    package_sha256: "b".repeat(64),
                    uploaded_at_unix_ms: 17,
                }],
            },
            json!({
                "packages": [{
                    "relayClaimPackageId": 13,
                    "envelopeId": "envelope-a",
                    "packageBytesBase64": "Y2xhaW0=",
                    "packageSha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                    "uploadedAtUnixMs": 17
                }]
            }),
        );
        assert_wire_vector(
            DeviceAdmissionRequestPackageListResponse {
                packages: vec![DeviceAdmissionRequestPackageResponse {
                    request_id: "request-a".to_string(),
                    package_bytes_base64: "ZGV2aWNl".to_string(),
                    package_sha256: "c".repeat(64),
                    uploaded_at_unix_ms: 19,
                    consumed_at_unix_ms: Some(23),
                }],
            },
            json!({
                "packages": [{
                    "requestId": "request-a",
                    "packageBytesBase64": "ZGV2aWNl",
                    "packageSha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
                    "uploadedAtUnixMs": 19,
                    "consumedAtUnixMs": 23
                }]
            }),
        );
    }

    #[test]
    fn invite_package_wire_defaults_match_the_existing_contract() {
        let with_missing_optionals: InviteEnvelopePackageUploadRequest =
            serde_json::from_value(json!({
                "envelopeId": "envelope-a",
                "recipientClaimHandle": "claim-a",
                "deliveryState": "awaiting-recipient-key",
                "inviterDisplayName": "a name an older build still sends",
                "packageBytesBase64": "cGFja2FnZQ=="
            }))
            .expect("missing Option fields and an older build's dropped name remain accepted");
        assert_eq!(with_missing_optionals.recipient_facets_account_id, None);
        assert_eq!(with_missing_optionals.recipient_authority_generation, None);
        assert_eq!(with_missing_optionals.recipient_assertion_sha256, None);

        let with_unknown_field: InviteClaimPackageUploadRequest = serde_json::from_value(json!({
            "envelopeId": "envelope-a",
            "packageBytesBase64": "Y2xhaW0=",
            "futureField": true
        }))
        .expect("unknown fields remain accepted");
        assert_eq!(with_unknown_field.envelope_id, "envelope-a");
    }

    #[test]
    fn invite_package_wire_types_reject_missing_required_fields() {
        assert!(
            serde_json::from_value::<InviteEnvelopePackageUploadRequest>(json!({
                "recipientClaimHandle": "claim-a",
                "deliveryState": "sealed-ready",
                "packageBytesBase64": "cGFja2FnZQ=="
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<InviteClaimPackageUploadRequest>(json!({
                "envelopeId": "envelope-a"
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<DeviceAdmissionRequestPackageUploadRequest>(json!({
                "packageBytesBase64": "ZGV2aWNl"
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<InviteEnvelopePackageResponse>(json!({
                "recipientClaimHandle": "claim-a",
                "packageBytesBase64": "cGFja2FnZQ==",
                "uploadedAtUnixMs": 11,
                "admissionRejectionPackageBytesBase64": null,
                "consumedAtUnixMs": null
            }))
            .is_err()
        );
        assert!(serde_json::from_value::<InviteClaimPackageResponse>(json!({
            "relayClaimPackageId": 13,
            "envelopeId": "envelope-a",
            "packageBytesBase64": "Y2xhaW0=",
            "uploadedAtUnixMs": 17
        }))
        .is_err());
        assert!(
            serde_json::from_value::<DeviceAdmissionRequestPackageResponse>(json!({
                "requestId": "request-a",
                "packageBytesBase64": "ZGV2aWNl",
                "packageSha256": "c".repeat(64),
                "consumedAtUnixMs": null
            }))
            .is_err()
        );
    }

    #[test]
    fn invite_package_debug_redacts_package_payloads() {
        let value = InviteClaimPackageUploadRequest {
            envelope_id: "envelope-a".to_string(),
            package_bytes_base64: "secret-package-payload".to_string(),
        };
        let debug = format!("{value:?}");
        assert!(!debug.contains("secret-package-payload"));
        assert!(debug.contains("<redacted:22>"));

        let envelope = InviteEnvelopePackageResponse {
            admission_rejection_package_bytes_base64: None,
            envelope_id: "envelope-a".to_string(),
            recipient_claim_handle: "secret-claim-handle".to_string(),
            package_bytes_base64: "secret-envelope-payload".to_string(),
            uploaded_at_unix_ms: 1,
            consumed_at_unix_ms: None,
            pre_admitted: false,
        };
        let debug = format!("{envelope:?}");
        assert!(!debug.contains("secret-claim-handle"));
        assert!(!debug.contains("secret-envelope-payload"));
    }

    fn assert_wire_vector<T>(value: T, expected: serde_json::Value)
    where
        T: Serialize + for<'de> Deserialize<'de> + PartialEq + std::fmt::Debug,
    {
        let encoded = serde_json::to_value(&value).expect("wire value should serialize");
        assert_eq!(encoded, expected);
        let decoded: T = serde_json::from_value(expected).expect("wire vector should deserialize");
        assert_eq!(decoded, value);
    }
}
