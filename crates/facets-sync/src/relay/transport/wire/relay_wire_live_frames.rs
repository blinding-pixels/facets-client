use super::{PublishEnvelopeRequest, PublishEnvelopeResponse, SyncEnvelope};
use crate::RelayErrorResponse;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RelayPushEventKind {
    HeadUpdated,
    AuthorityUpdated,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayPushEvent {
    pub scope_id: crate::ScopeId,
    pub stream_id: String,
    pub kind: RelayPushEventKind,
    pub epoch: Option<u64>,
    pub relay_sequence: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RelayDocumentPushEvent {
    pub envelope: SyncEnvelope,
    pub relay_sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayLivePushMessage {
    InboxWake,
    WakeHint(RelayPushEvent),
    DocumentCommitted(RelayDocumentPushEvent),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RelaySubscription {
    pub scope_id: crate::ScopeId,
    pub stream_id: String,
}

impl RelaySubscription {
    pub fn new(scope_id: crate::ScopeId, stream_id: impl Into<String>) -> Self {
        Self {
            scope_id,
            stream_id: stream_id.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum RelayClientFrame {
    Subscribe {
        request_id: String,
        subscription: RelaySubscription,
        authorization: super::SpaceMemberRequestSignature,
    },
    Unsubscribe {
        request_id: String,
        subscription: RelaySubscription,
        authorization: super::SpaceMemberRequestSignature,
    },
    SubscribeInbox {
        request_id: String,
    },
    PublishDocument {
        request_id: String,
        request: PublishEnvelopeRequest,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expected_history_generation: Option<String>,
        authorization: super::SpaceMemberRequestSignature,
    },
}

pub const RELAY_DOCUMENT_PUBLISH_SIGNED_METHOD: &str = "POST";
pub const RELAY_DOCUMENT_PUBLISH_SIGNED_PATH: &str = "/v1/sync/envelopes";

pub fn relay_document_publish_signed_body(
    request: &PublishEnvelopeRequest,
) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(request)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum RelayServerFrame {
    Subscribed {
        request_id: String,
    },
    Unsubscribed {
        request_id: String,
    },
    Nack {
        request_id: String,
        error: RelayErrorResponse,
    },
    Push {
        event: RelayPushEvent,
    },
    DocumentPublished {
        request_id: String,
        response: PublishEnvelopeResponse,
    },
    DocumentPush {
        event: RelayDocumentPushEvent,
    },
    InboxPush {},
}
