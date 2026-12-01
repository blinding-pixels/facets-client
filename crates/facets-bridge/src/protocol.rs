#[path = "protocol/bridge_protocol_status.rs"]
pub mod status;
use serde::{Deserialize, Deserializer, Serialize};

use crate::{
    failure_with_diagnostic, is_valid_correlation_id, ProtocolStatus, PublicFailure,
    PublicFailureCode,
};

pub const BRIDGE_PROTOCOL_VERSION: u32 = 2;
pub const SESSION_CREATE_COMMAND: &str = "facets_session_create";
pub const INTERACTION_STATUS_COMMAND: &str = "facets_interaction_status";
pub const INTERACTION_CANCEL_COMMAND: &str = "facets_interaction_cancel";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeclaredClientInfo {
    pub name: String,
    pub version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestEnvelope {
    pub protocol: u32,
    pub request_id: String,
    pub session_id: Option<String>,
    pub command: String,
    #[serde(default)]
    pub payload: serde_json::Value,
    #[serde(skip)]
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponseEnvelope {
    pub protocol: u32,
    pub request_id: String,
    pub status: ProtocolStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked: Option<BlockedResponse>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<PublicFailure>,
    #[serde(skip)]
    pub body: Vec<u8>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResponseEnvelopeWire {
    protocol: u32,
    request_id: String,
    status: ProtocolStatus,
    payload: Option<serde_json::Value>,
    blocked: Option<BlockedResponse>,
    error: Option<PublicFailure>,
}

impl<'de> Deserialize<'de> for ResponseEnvelope {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let wire = ResponseEnvelopeWire::deserialize(deserializer)?;
        let response = Self {
            protocol: wire.protocol,
            request_id: wire.request_id,
            status: wire.status,
            payload: wire.payload,
            blocked: wire.blocked,
            error: wire.error,
            body: Vec::new(),
        };
        response.validate().map_err(serde::de::Error::custom)?;
        Ok(response)
    }
}

impl ResponseEnvelope {
    pub fn ok(request_id: impl Into<String>, payload: serde_json::Value) -> Self {
        Self {
            protocol: BRIDGE_PROTOCOL_VERSION,
            request_id: request_id.into(),
            status: ProtocolStatus::Ok,
            payload: Some(payload),
            blocked: None,
            error: None,
            body: Vec::new(),
        }
    }

    pub fn failure(
        request_id: impl Into<String>,
        code: PublicFailureCode,
        diagnostic: &'static str,
    ) -> Self {
        let failure = failure_with_diagnostic(code, [diagnostic.into()]);
        Self {
            protocol: BRIDGE_PROTOCOL_VERSION,
            request_id: request_id.into(),
            status: failure.protocol_status(),
            payload: None,
            blocked: None,
            error: Some(failure),
            body: Vec::new(),
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if let Some(failure) = &self.error {
            if failure.version != crate::PUBLIC_FAILURE_VERSION {
                return Err("unsupported public failure version");
            }
            if !is_valid_correlation_id(&failure.correlation_id) {
                return Err("public failure correlation reference is invalid");
            }
            if self.status != failure.protocol_status() {
                return Err("public failure code does not match protocol status");
            }
            if self.payload.is_some() || self.blocked.is_some() || !self.body.is_empty() {
                return Err(
                    "public failure response cannot include payload, blocked action or body",
                );
            }
        }
        Ok(())
    }

    pub fn from_host_result(request_id: impl Into<String>, result: crate::HostResult) -> Self {
        let status = result
            .error
            .as_ref()
            .map(PublicFailure::protocol_status)
            .unwrap_or(result.status);
        Self {
            protocol: BRIDGE_PROTOCOL_VERSION,
            request_id: request_id.into(),
            status,
            payload: result.payload,
            blocked: result.blocked,
            error: result.error,
            body: result.body,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockedResponse {
    pub state: BridgeProtocolBlockedState,
    pub interaction_id: Option<String>,
    pub retry_after_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BridgeProtocolBlockedState {
    VaultLocked,
    GrantRequired,
    HostUiUnavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionCreateRequest {
    pub client: DeclaredClientInfo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionCreateResponse {
    pub session_id: String,
    pub expires_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionStatusRequest {
    pub interaction_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionCancelRequest {
    pub interaction_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionStatusResponse {
    pub interaction_id: String,
    pub state: String,
    pub retry_after_ms: Option<u64>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn envelope_variants_round_trip() {
        let request = RequestEnvelope {
            protocol: BRIDGE_PROTOCOL_VERSION,
            request_id: "request-a".to_string(),
            session_id: Some("session-a".to_string()),
            command: "facets_backend_status".to_string(),
            payload: json!({ "spaceId": "space-a" }),
            body: Vec::new(),
        };
        let value = serde_json::to_value(&request).unwrap();
        assert_eq!(
            serde_json::from_value::<RequestEnvelope>(value).unwrap(),
            request
        );

        let response = ResponseEnvelope {
            protocol: BRIDGE_PROTOCOL_VERSION,
            request_id: "request-a".to_string(),
            status: ProtocolStatus::Blocked,
            payload: None,
            blocked: Some(BlockedResponse {
                state: BridgeProtocolBlockedState::VaultLocked,
                interaction_id: Some("interaction-a".to_string()),
                retry_after_ms: Some(250),
            }),
            error: None,
            body: Vec::new(),
        };
        let value = serde_json::to_value(&response).unwrap();
        assert_eq!(
            serde_json::from_value::<ResponseEnvelope>(value).unwrap(),
            response
        );
    }

    #[test]
    fn session_and_interaction_payloads_round_trip() {
        let session = SessionCreateRequest {
            client: DeclaredClientInfo {
                name: "facets".to_string(),
                version: Some("0.0.0".to_string()),
            },
        };
        let value = serde_json::to_value(&session).unwrap();
        assert_eq!(
            serde_json::from_value::<SessionCreateRequest>(value).unwrap(),
            session
        );

        let interaction = InteractionStatusResponse {
            interaction_id: "interaction-a".to_string(),
            state: "pending".to_string(),
            retry_after_ms: Some(250),
        };
        let value = serde_json::to_value(&interaction).unwrap();
        assert_eq!(
            serde_json::from_value::<InteractionStatusResponse>(value).unwrap(),
            interaction
        );
    }

    #[test]
    fn bridge_failure_does_not_expose_its_native_diagnostic() {
        let response = ResponseEnvelope::failure(
            "request-a",
            PublicFailureCode::InternalError,
            "database=facets-secret provider=https://private.example",
        );
        let public_json = serde_json::to_string(&response).expect("response should serialize");
        let failure = response.error.expect("failure should be present");

        assert!(!public_json.contains("facets-secret"));
        assert!(!public_json.contains("private.example"));
        let chain = crate::resolve_failure_diagnostic(&failure.correlation_id)
            .expect("bridge correlation should resolve natively");
        assert_eq!(chain.entries, vec!["redacted"]);
    }

    #[test]
    fn deserialization_rejects_every_mismatched_failure_code_and_status_pair() {
        let statuses = [
            ProtocolStatus::Denied,
            ProtocolStatus::InvalidRequest,
            ProtocolStatus::Unavailable,
            ProtocolStatus::SessionExpired,
            ProtocolStatus::InternalError,
        ];
        for code in PublicFailureCode::ALL {
            for status in statuses {
                if status == code.protocol_status() {
                    continue;
                }
                let value = serde_json::json!({
                    "protocol": BRIDGE_PROTOCOL_VERSION,
                    "requestId": "request-a",
                    "status": serde_json::to_value(status).expect("status should serialize"),
                    "error": {
                        "version": crate::PUBLIC_FAILURE_VERSION,
                        "code": code.to_string(),
                        "correlationId": "fct-failure-v1-0123456789abcdef0123456789abcdef"
                    }
                });
                let error = serde_json::from_value::<ResponseEnvelope>(value)
                    .expect_err("mismatched status and code must be rejected");
                assert!(error.to_string().contains("does not match"));
            }
        }
    }

    #[test]
    fn deserialization_rejects_malformed_correlation_references_before_client_rendering() {
        let oversized = format!("fct-failure-v1-{}", "a".repeat(4_096));
        let invalid_references = [
            "wrong-prefix-0123456789abcdef0123456789abcdef".to_string(),
            "fct-failure-v1-ABCDEF0123456789abcdef0123456789".to_string(),
            "fct-failure-v1-0123456789abcdef".to_string(),
            oversized,
            "fct-failure-v1-0123456789abcdef0123456789abc\n".to_string(),
            "fct-failure-v1-0123456789abcdef0123456789abc\u{0001}".to_string(),
        ];
        for correlation_id in invalid_references {
            let value = serde_json::json!({
                "protocol": BRIDGE_PROTOCOL_VERSION,
                "requestId": "request-a",
                "status": "internal-error",
                "error": {
                    "version": crate::PUBLIC_FAILURE_VERSION,
                    "code": "internal-error",
                    "correlationId": correlation_id,
                }
            });
            let error = serde_json::from_value::<ResponseEnvelope>(value)
                .expect_err("malformed correlation references must reject before CLI rendering");
            assert!(error
                .to_string()
                .contains("correlation reference is invalid"));
        }
    }
}
