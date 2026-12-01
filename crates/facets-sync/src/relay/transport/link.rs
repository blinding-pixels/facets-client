use serde::{Deserialize, Serialize};

pub const DESKTOP_SYNC_LINK_CALLBACK_URI: &str = "facets://link-callback";
pub const UNIVERSAL_SYNC_LINK_CALLBACK_URI: &str = "https://account.getfacets.app/link-callback";
pub const SYNC_LINK_CALLBACK_URIS: [&str; 2] = [
    DESKTOP_SYNC_LINK_CALLBACK_URI,
    UNIVERSAL_SYNC_LINK_CALLBACK_URI,
];

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudSessionRefreshRequest {
    pub proof_version: u64,
    pub facets_account_id: String,
    pub device_id: String,
    pub account_public_key: String,
    pub request_nonce: String,
    pub signed_payload: String,
    pub signature: String,
    pub signed_at_unix_ms: u64,
}

impl std::fmt::Debug for CloudSessionRefreshRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CloudSessionRefreshRequest")
            .field("proof_version", &self.proof_version)
            .field("facets_account_id", &self.facets_account_id)
            .field("device_id", &self.device_id)
            .field("account_public_key", &"<redacted>")
            .field("request_nonce", &self.request_nonce)
            .field("signed_payload", &"<redacted>")
            .field("signature", &"<redacted>")
            .field("signed_at_unix_ms", &self.signed_at_unix_ms)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudSessionCredential {
    pub bearer: String,
    pub issued_at_unix_ms: u64,
    pub expires_at_unix_ms: u64,
}

impl std::fmt::Debug for CloudSessionCredential {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CloudSessionCredential")
            .field("bearer", &"<redacted>")
            .field("issued_at_unix_ms", &self.issued_at_unix_ms)
            .field("expires_at_unix_ms", &self.expires_at_unix_ms)
            .finish()
    }
}

pub const LINK_COUNTERSIGNATURE_REQUEST_SCHEMA_VERSION: u16 = 1;
pub const LINK_COUNTERSIGNATURE_REQUEST_MAX_BYTES: usize = 4 * 1024;
pub const LINK_COUNTERSIGNATURE_TOKEN_MAX_BYTES: usize = 8 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkCountersignatureRequest {
    pub schema_version: u16,
    pub facets_account_id: String,
    pub clerk_subject_id: String,
    pub authority_generation: u64,
    pub issued_at_unix_ms: u64,
    pub assertion_digest_sha256_base64url: String,
    pub account_binding_public_key_sha256_base64url: String,
    pub invite_inbox_public_key_sha256_base64url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkCountersignatureRequestSubmission {
    pub link_challenge_id: String,
    pub short_code: String,
    pub challenge_nonce: String,
    pub request: LinkCountersignatureRequest,
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkCountersignatureSubmission {
    pub link_challenge_id: String,
    pub short_code: String,
    pub challenge_nonce: String,
    pub compact_jws_token: String,
}

impl std::fmt::Debug for LinkCountersignatureSubmission {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LinkCountersignatureSubmission")
            .field("link_challenge_id", &self.link_challenge_id)
            .field("short_code", &"<redacted>")
            .field("challenge_nonce", &"<redacted>")
            .field("compact_jws_token", &"<countersignature>")
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkChallengeStatus {
    pub status: String,
    pub callback_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cloud_session: Option<CloudSessionCredential>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_session_request_wire_vector_is_stable() {
        let request = CloudSessionRefreshRequest {
            proof_version: 1,
            facets_account_id: "account-a".to_string(),
            device_id: "device-a".to_string(),
            account_public_key: "public-key-a".to_string(),
            request_nonce: "nonce-a".to_string(),
            signed_payload: "payload-a".to_string(),
            signature: "signature-a".to_string(),
            signed_at_unix_ms: 1_700_000_000_000,
        };

        assert_eq!(
            serde_json::to_string(&request).expect("request should serialize"),
            r#"{"proofVersion":1,"facetsAccountId":"account-a","deviceId":"device-a","accountPublicKey":"public-key-a","requestNonce":"nonce-a","signedPayload":"payload-a","signature":"signature-a","signedAtUnixMs":1700000000000}"#
        );
    }

    #[test]
    fn full_cloud_session_response_wire_vector_is_stable() {
        let response = LinkChallengeStatus {
            status: "completed".to_string(),
            callback_url: None,
            cloud_session: Some(CloudSessionCredential {
                bearer: "session-a".to_string(),
                issued_at_unix_ms: 1_700_000_000_000,
                expires_at_unix_ms: 1_700_086_400_000,
            }),
        };

        assert_eq!(
            serde_json::to_string(&response).expect("response should serialize"),
            r#"{"status":"completed","callbackUrl":null,"cloudSession":{"bearer":"session-a","issuedAtUnixMs":1700000000000,"expiresAtUnixMs":1700086400000}}"#
        );
        assert_eq!(
            serde_json::to_string(&LinkChallengeStatus {
                status: "registered".to_string(),
                callback_url: None,
                cloud_session: None,
            })
            .expect("empty status response should serialize"),
            r#"{"status":"registered","callbackUrl":null}"#
        );
    }

    #[test]
    fn cloud_session_wire_types_keep_unknown_field_behavior() {
        let request: CloudSessionRefreshRequest = serde_json::from_value(serde_json::json!({
            "proofVersion": 1,
            "facetsAccountId": "account-a",
            "deviceId": "device-a",
            "accountPublicKey": "public-key-a",
            "requestNonce": "nonce-a",
            "signedPayload": "payload-a",
            "signature": "signature-a",
            "signedAtUnixMs": 1700000000000_u64,
            "futureField": true
        }))
        .expect("unknown request fields should remain accepted");
        assert_eq!(request.proof_version, 1);

        let response: LinkChallengeStatus = serde_json::from_value(serde_json::json!({
            "status": "completed",
            "callbackUrl": null,
            "cloudSession": {
                "bearer": "session-a",
                "issuedAtUnixMs": 1700000000000_u64,
                "expiresAtUnixMs": 1700086400000_u64,
                "futureCredentialField": true
            },
            "futureField": true
        }))
        .expect("unknown response fields should remain accepted");
        assert!(response.cloud_session.is_some());
    }

    #[test]
    fn cloud_session_request_rejects_a_missing_required_field() {
        assert!(
            serde_json::from_value::<CloudSessionRefreshRequest>(serde_json::json!({
                "proofVersion": 1,
                "facetsAccountId": "account-a",
                "deviceId": "device-a",
                "accountPublicKey": "public-key-a",
                "requestNonce": "nonce-a",
                "signedPayload": "payload-a",
                "signedAtUnixMs": 1700000000000_u64
            }))
            .is_err()
        );
    }
}
