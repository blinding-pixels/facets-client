#[path = "host/bridge_dispatch_host.rs"]
pub(crate) mod bridge_dispatch_host;
#[path = "host/bridge_secret_gate.rs"]
pub(crate) mod bridge_secret_gate;
#[path = "host/bridge_host_interaction.rs"]
pub mod interaction;
#[path = "host/bridge_host_session.rs"]
pub mod session;
use crate::{
    failure_with_diagnostic, BlockedResponse, BridgeAuthorizedSession, ProtocolStatus,
    PublicFailure, PublicFailureCode,
};

#[derive(Debug, Clone, PartialEq)]
pub struct HostResult {
    pub(crate) status: ProtocolStatus,
    pub(crate) payload: Option<serde_json::Value>,
    pub(crate) blocked: Option<BlockedResponse>,
    pub(crate) error: Option<PublicFailure>,
    pub(crate) body: Vec<u8>,
}

impl HostResult {
    pub fn ok(payload: serde_json::Value) -> Self {
        Self::ok_with_body(payload, Vec::new())
    }

    pub fn ok_with_body(payload: serde_json::Value, body: Vec<u8>) -> Self {
        Self {
            status: ProtocolStatus::Ok,
            payload: Some(payload),
            blocked: None,
            error: None,
            body,
        }
    }

    pub fn failure(code: PublicFailureCode, diagnostic: &'static str) -> Self {
        let failure = failure_with_diagnostic(code, [diagnostic.into()]);
        Self {
            status: failure.protocol_status(),
            payload: None,
            blocked: None,
            error: Some(failure),
            body: Vec::new(),
        }
    }

    pub fn public_failure(failure: PublicFailure) -> Self {
        Self {
            status: failure.protocol_status(),
            payload: None,
            blocked: None,
            error: Some(failure),
            body: Vec::new(),
        }
    }

    pub fn blocked(blocked: BlockedResponse) -> Self {
        Self {
            status: ProtocolStatus::Blocked,
            payload: None,
            blocked: Some(blocked),
            error: None,
            body: Vec::new(),
        }
    }

    pub fn public_failure_ref(&self) -> Option<&PublicFailure> {
        self.error.as_ref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthorizationResult {
    Allowed,
    Denied(&'static str),
}

#[async_trait::async_trait]
pub trait HostContext: Send + Sync {
    async fn dispatch_command(
        &self,
        command: &str,
        payload: serde_json::Value,
        body: Vec<u8>,
        session: &BridgeAuthorizedSession,
    ) -> HostResult;

    fn authorization_hint(
        &self,
        command: &str,
        session: &BridgeAuthorizedSession,
    ) -> AuthorizationResult;
}
