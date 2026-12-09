use std::path::PathBuf;
use std::time::Duration;

use crate::transport::local_socket::UnixStream;
use facets_clock_entropy::timeout;

use crate::{
    read_frame_contents, read_frame_header, write_frame, DeclaredClientInfo, RequestEnvelope,
    ResponseEnvelope, SessionCreateRequest, SessionCreateResponse, BRIDGE_PROTOCOL_VERSION,
    SESSION_CREATE_COMMAND,
};

#[derive(Debug)]
pub enum BridgeTransportClientError {
    Connect(std::io::Error),
    Frame(crate::FrameError),
    ResponseDecode(serde_json::Error),
    SessionEncode(serde_json::Error),
    SessionDecode(serde_json::Error),
    InvalidResponse(&'static str),
    SessionCreateFailed(ResponseEnvelope),
    ConnectTimeout,
}

pub struct BridgeClient {
    stream: UnixStream,
}

impl BridgeClient {
    pub async fn connect(socket_path: PathBuf) -> Result<Self, BridgeTransportClientError> {
        let stream = timeout(Duration::from_secs(5), UnixStream::connect(socket_path))
            .await
            .map_err(|facets_clock_entropy::Elapsed { .. }| {
                BridgeTransportClientError::ConnectTimeout
            })?
            .map_err(BridgeTransportClientError::Connect)?;
        Ok(Self { stream })
    }

    pub async fn send(
        &mut self,
        request: RequestEnvelope,
    ) -> Result<ResponseEnvelope, BridgeTransportClientError> {
        write_frame(
            &mut self.stream,
            &request,
            &request.body,
            crate::transport::framing::BRIDGE_MAX_REQUEST_BODY_BYTES,
        )
        .await
        .map_err(BridgeTransportClientError::Frame)?;
        let header = read_frame_header(
            &mut self.stream,
            crate::transport::framing::BRIDGE_MAX_REPLY_BODY_BYTES,
        )
        .await
        .map_err(BridgeTransportClientError::Frame)?;
        let frame = read_frame_contents(&mut self.stream, header)
            .await
            .map_err(BridgeTransportClientError::Frame)?;
        let mut response: ResponseEnvelope = serde_json::from_value(frame.envelope)
            .map_err(BridgeTransportClientError::ResponseDecode)?;
        response.body = frame.body;
        response
            .validate()
            .map_err(BridgeTransportClientError::InvalidResponse)?;
        Ok(response)
    }

    pub async fn create_session(
        &mut self,
        client: DeclaredClientInfo,
    ) -> Result<SessionCreateResponse, BridgeTransportClientError> {
        let response = self
            .send(RequestEnvelope {
                protocol: BRIDGE_PROTOCOL_VERSION,
                request_id: "session-create".to_string(),
                session_id: None,
                command: SESSION_CREATE_COMMAND.to_string(),
                payload: serde_json::to_value(SessionCreateRequest { client })
                    .map_err(BridgeTransportClientError::SessionDecode)?,
                body: Vec::new(),
            })
            .await?;
        if response.status != crate::ProtocolStatus::Ok {
            return Err(BridgeTransportClientError::SessionCreateFailed(response));
        }
        serde_json::from_value(response.payload.unwrap_or(serde_json::Value::Null))
            .map_err(BridgeTransportClientError::SessionDecode)
    }
}
