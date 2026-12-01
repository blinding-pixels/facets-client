use facets_runtime::FacetsRuntime;
use serde::{Deserialize, Serialize};

use crate::{HandlerError, RuntimeContext};

pub(crate) type HandlerResult = Result<DispatchResponse, HandlerError>;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DispatchRequest {
    pub payload: serde_json::Value,
    pub body: Vec<u8>,
}

impl DispatchRequest {
    pub fn json(payload: serde_json::Value) -> Self {
        Self {
            payload,
            body: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DispatchResponse {
    pub payload: serde_json::Value,
    pub body: Vec<u8>,
}

impl DispatchResponse {
    pub fn json(payload: serde_json::Value) -> Self {
        Self {
            payload,
            body: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DispatchBodyRange {
    pub body_offset: usize,
    pub body_length: usize,
}

impl DispatchBodyRange {
    pub fn append(body: &mut Vec<u8>, bytes: &[u8]) -> Self {
        let range = Self {
            body_offset: body.len(),
            body_length: bytes.len(),
        };
        body.extend_from_slice(bytes);
        range
    }

    pub fn slice(self, body: &[u8]) -> Option<&[u8]> {
        let end = self.body_offset.checked_add(self.body_length)?;
        body.get(self.body_offset..end)
    }
}

#[derive(Default)]
pub struct HostResources<'a> {
    pub runtime: Option<&'a FacetsRuntime>,
}

impl<'a> HostResources<'a> {
    pub fn runtime(&self) -> Result<&'a FacetsRuntime, HandlerError> {
        self.runtime
            .ok_or_else(|| HandlerError::unavailable("host-runtime-unavailable"))
    }
}

#[async_trait::async_trait]
pub trait CommandHandler: Send + Sync {
    fn accepts_body(&self) -> bool {
        false
    }

    async fn handle(
        &self,
        request: DispatchRequest,
        ctx: &RuntimeContext,
        resources: &HostResources<'_>,
    ) -> HandlerResult;
}
