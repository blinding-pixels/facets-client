use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipientKeyPackagePublicationEntry {
    pub key_package_id: String,
    pub key_package_bytes_base64: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipientKeyPackagePublicationRequest {
    pub device_id: String,
    pub key_packages: Vec<RecipientKeyPackagePublicationEntry>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipientKeyPackagePoolStatusResponse {
    pub device_id: String,
    pub unconsumed_count: u32,
    pub held_key_package_ids: Vec<String>,
    pub unclaimed_last_resort_key_package_id: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipientKeyPackagePurgeRequest {
    pub device_id: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipientKeyPackageAdmittedDeviceRequest {
    pub envelope_id: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipientKeyPackageAdmittedDeviceResponse {
    pub device_ids: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipientKeyPackageConsumeRequest {
    pub target_facets_account_id: String,
    pub envelope_id: String,
    pub exclude_device_id: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipientKeyPackageConsumeResponse {
    pub key_packages: Vec<ConsumedRecipientKeyPackageField>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsumedRecipientKeyPackageField {
    pub facets_account_id: String,
    pub device_id: String,
    pub key_package_id: String,
    pub key_package_bytes_base64: String,
}

#[cfg(test)]
mod tests {
    use super::{
        ConsumedRecipientKeyPackageField, RecipientKeyPackageAdmittedDeviceRequest,
        RecipientKeyPackageAdmittedDeviceResponse, RecipientKeyPackageConsumeRequest,
        RecipientKeyPackageConsumeResponse, RecipientKeyPackagePoolStatusResponse,
        RecipientKeyPackagePublicationEntry, RecipientKeyPackagePublicationRequest,
        RecipientKeyPackagePurgeRequest,
    };
    use serde_json::json;

    #[test]
    fn recipient_key_package_pool_wire_dtos_keep_exact_camel_case_json() {
        assert_eq!(
            serde_json::to_value(RecipientKeyPackagePublicationRequest {
                device_id: "device-a".to_string(),
                key_packages: vec![RecipientKeyPackagePublicationEntry {
                    key_package_id: "a".repeat(64),
                    key_package_bytes_base64: "a2V5".to_string(),
                }],
            })
            .expect("publication request should serialize"),
            json!({
                "deviceId": "device-a",
                "keyPackages": [{
                    "keyPackageId": "a".repeat(64),
                    "keyPackageBytesBase64": "a2V5",
                }],
            })
        );
        assert_eq!(
            serde_json::to_value(RecipientKeyPackagePoolStatusResponse {
                device_id: "device-a".to_string(),
                unconsumed_count: 1,
                held_key_package_ids: vec!["c".repeat(64)],
                unclaimed_last_resort_key_package_id: Some("d".repeat(64)),
            })
            .expect("pool status response should serialize"),
            json!({
                "deviceId": "device-a",
                "unconsumedCount": 1,
                "heldKeyPackageIds": ["c".repeat(64)],
                "unclaimedLastResortKeyPackageId": "d".repeat(64),
            })
        );
        assert_eq!(
            serde_json::to_value(RecipientKeyPackagePurgeRequest {
                device_id: "device-a".to_string(),
            })
            .expect("purge request should serialize"),
            json!({"deviceId": "device-a"})
        );
        assert_eq!(
            serde_json::to_value(RecipientKeyPackageAdmittedDeviceRequest {
                envelope_id: "invite-a".to_string(),
            })
            .expect("admitted device request should serialize"),
            json!({"envelopeId": "invite-a"})
        );
        assert_eq!(
            serde_json::to_value(RecipientKeyPackageAdmittedDeviceResponse {
                device_ids: vec!["device-x".to_string(), "device-y".to_string()],
            })
            .expect("admitted device response should serialize"),
            json!({"deviceIds": ["device-x", "device-y"]})
        );
        assert_eq!(
            serde_json::to_value(RecipientKeyPackageConsumeRequest {
                target_facets_account_id: "account-b".to_string(),
                envelope_id: "invite-a".to_string(),
                exclude_device_id: Some("device-claimer".to_string()),
            })
            .expect("consume request should serialize"),
            json!({
                "targetFacetsAccountId": "account-b",
                "envelopeId": "invite-a",
                "excludeDeviceId": "device-claimer",
            })
        );
        assert_eq!(
            serde_json::to_value(RecipientKeyPackageConsumeResponse {
                key_packages: vec![ConsumedRecipientKeyPackageField {
                    facets_account_id: "account-b".to_string(),
                    device_id: "device-a".to_string(),
                    key_package_id: "b".repeat(64),
                    key_package_bytes_base64: "a2V5".to_string(),
                }],
            })
            .expect("consume response should serialize"),
            json!({
                "keyPackages": [{
                    "facetsAccountId": "account-b",
                    "deviceId": "device-a",
                    "keyPackageId": "b".repeat(64),
                    "keyPackageBytesBase64": "a2V5",
                }],
            })
        );
    }

    #[test]
    fn empty_pool_consume_response_is_an_empty_set() {
        let response = serde_json::from_value::<RecipientKeyPackageConsumeResponse>(
            json!({"keyPackages": []}),
        )
        .expect("an empty set should deserialize");

        assert!(response.key_packages.is_empty());
    }

    #[test]
    fn recipient_key_package_pool_wire_dtos_reject_missing_required_fields() {
        assert!(
            serde_json::from_value::<RecipientKeyPackagePublicationRequest>(json!({
                "keyPackages": [],
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<RecipientKeyPackagePublicationEntry>(json!({
                "keyPackageId": "a".repeat(64),
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<ConsumedRecipientKeyPackageField>(json!({
                "facetsAccountId": "account-b",
                "deviceId": "device-a",
                "keyPackageId": "b".repeat(64),
                "keyPackageBytesBase64": null,
            }))
            .is_err()
        );
    }
}
