use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityAssertionSessionContextResponse {
    pub facets_account_id: String,
    pub device_id: String,
    pub clerk_subject_id: String,
    pub clerk_verified_email: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityAssertionPublicationRequest {
    pub assertion_bytes_base64: String,
    pub clerk_key_history_entry_id: String,
    pub clerk_issuer_url: String,
    pub clerk_jwks_snapshot_bytes_base64: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityAssertionPublicationResponse {
    pub facets_account_id: String,
    pub assertion_bytes_base64: String,
    pub assertion_sha256: String,
    pub clerk_key_history_entry_id: String,
    pub clerk_issuer_url: String,
    pub clerk_jwks_snapshot_bytes_base64: String,
    pub published_at_unix_ms: i64,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaimHandleAccountResolutionRequest {
    pub recipient_claim_handle: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaimHandleAccountResolutionResponse {
    pub facets_account_id: String,
}

#[cfg(test)]
mod tests {
    use super::{
        ClaimHandleAccountResolutionRequest, ClaimHandleAccountResolutionResponse,
        IdentityAssertionPublicationRequest, IdentityAssertionPublicationResponse,
        IdentityAssertionSessionContextResponse,
    };
    use serde_json::json;

    #[test]
    fn claim_handle_account_resolution_dtos_keep_exact_camel_case_json() {
        assert_eq!(
            serde_json::to_string(&ClaimHandleAccountResolutionRequest {
                recipient_claim_handle: "email:member@example.invalid".to_string(),
            })
            .expect("request should serialize"),
            r#"{"recipientClaimHandle":"email:member@example.invalid"}"#
        );
        assert_eq!(
            serde_json::to_string(&ClaimHandleAccountResolutionResponse {
                facets_account_id: "account-b".to_string(),
            })
            .expect("response should serialize"),
            r#"{"facetsAccountId":"account-b"}"#
        );
    }

    #[test]
    fn identity_assertion_wire_dtos_keep_exact_camel_case_json() {
        assert_eq!(
            serde_json::to_value(IdentityAssertionSessionContextResponse {
                facets_account_id: "account-a".to_string(),
                device_id: "device-a".to_string(),
                clerk_subject_id: "user-a".to_string(),
                clerk_verified_email: "member@example.invalid".to_string(),
            })
            .expect("context should serialize"),
            json!({
                "facetsAccountId": "account-a",
                "deviceId": "device-a",
                "clerkSubjectId": "user-a",
                "clerkVerifiedEmail": "member@example.invalid",
            })
        );
        assert_eq!(
            serde_json::to_value(IdentityAssertionPublicationRequest {
                assertion_bytes_base64: "YXNzZXJ0aW9u".to_string(),
                clerk_key_history_entry_id: "key-history-a".to_string(),
                clerk_issuer_url: "https://clerk.example.invalid".to_string(),
                clerk_jwks_snapshot_bytes_base64: "andrcw==".to_string(),
            })
            .expect("publication request should serialize"),
            json!({
                "assertionBytesBase64": "YXNzZXJ0aW9u",
                "clerkKeyHistoryEntryId": "key-history-a",
                "clerkIssuerUrl": "https://clerk.example.invalid",
                "clerkJwksSnapshotBytesBase64": "andrcw==",
            })
        );
    }

    #[test]
    fn identity_assertion_wire_dtos_reject_missing_or_null_required_fields() {
        assert!(
            serde_json::from_value::<IdentityAssertionSessionContextResponse>(json!({
                "facetsAccountId": "account-a",
                "deviceId": null,
                "clerkSubjectId": "user-a",
                "clerkVerifiedEmail": "member@example.invalid",
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<IdentityAssertionPublicationRequest>(json!({
                "assertionBytesBase64": "YXNzZXJ0aW9u",
                "clerkKeyHistoryEntryId": "key-history-a",
                "clerkJwksSnapshotBytesBase64": "andrcw==",
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<IdentityAssertionPublicationResponse>(json!({
                "facetsAccountId": "account-a",
                "assertionBytesBase64": null,
                "assertionSha256": "assertion-sha",
                "clerkKeyHistoryEntryId": "key-history-a",
                "clerkIssuerUrl": "https://clerk.example.invalid",
                "clerkJwksSnapshotBytesBase64": "andrcw==",
                "publishedAtUnixMs": 11,
            }))
            .is_err()
        );
    }

    #[test]
    fn identity_assertion_wire_dtos_preserve_existing_unknown_field_tolerance() {
        let value = json!({
            "facetsAccountId": "account-a",
            "deviceId": "device-a",
            "clerkSubjectId": "user-a",
            "clerkVerifiedEmail": "member@example.invalid",
            "futureField": {"nested": true},
        });

        assert!(
            serde_json::from_value::<IdentityAssertionSessionContextResponse>(value).is_ok(),
            "wire DTOs historically accept additive response fields"
        );
    }
}
