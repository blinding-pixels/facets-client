use crate::RelayClientDiagnosticClass as SourceClass;
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    time::Duration,
};

use facets_crypto::validate_sync_locator_ids;
use futures_util::{SinkExt, StreamExt};
use reqwest::Url;
use tokio::sync::{mpsc as tokio_mpsc, oneshot};
use tokio_tungstenite::{
    connect_async_tls_with_config,
    tungstenite::client::IntoClientRequest,
    tungstenite::error::TlsError,
    tungstenite::{
        http::{self, HeaderValue},
        Message,
    },
    Connector,
};

use crate::{
    encode_publish_request_within_limit, normalize_base_url, relay_error_from_status_body,
    validate_publish_response_coordinates, validate_relay_push_event, PublishEnvelopeRequest,
    PublishEnvelopeResponse, RelayClientConfig, RelayClientError, RelayClientFrame,
    RelayControlPlaneHeaders, RelayLivePushMessage, RelayPayloadLimits, RelayServerFrame,
    RelaySubscription,
};

const RELAY_WEBSOCKET_COMMAND_BUFFER: usize = 1024;
const RELAY_WEBSOCKET_PUSH_BUFFER: usize = 1024;
const RELAY_WEBSOCKET_KEEPALIVE_INTERVAL: Duration = Duration::from_secs(20);

pub(crate) struct RelayWebSocketClient {
    command_tx: tokio_mpsc::Sender<RelayWebSocketCommand>,
    push_rx: Receiver<RelayLivePushMessage>,
    request_counter: AtomicU64,
    operation_timeout: Duration,
    payload_limits: RelayPayloadLimits,
    #[cfg(any(test, feature = "test-support"))]
    sync_loop_cancel_tx: Option<oneshot::Sender<()>>,
    async_loop_handle: Option<tokio::task::JoinHandle<()>>,
}

enum RelayWebSocketCommand {
    Subscribe {
        request_id: String,
        subscription: RelaySubscription,
        response_tx: oneshot::Sender<Result<(), RelayClientError>>,
    },
    SubscribeInbox {
        request_id: String,
        response_tx: oneshot::Sender<Result<(), RelayClientError>>,
    },
    Unsubscribe {
        request_id: String,
        subscription: RelaySubscription,
        response_tx: oneshot::Sender<Result<(), RelayClientError>>,
    },
    PublishDocument {
        request_id: String,
        request: PublishEnvelopeRequest,
        expected_history_generation: Option<String>,
        response_tx: oneshot::Sender<Result<PublishEnvelopeResponse, RelayClientError>>,
    },
    CancelPendingRequest {
        request_id: String,
    },
}

enum RelayWebSocketPendingResponse {
    Control(oneshot::Sender<Result<(), RelayClientError>>),
    DocumentPublish {
        scope_id: crate::ScopeId,
        stream_id: String,
        response_tx: oneshot::Sender<Result<PublishEnvelopeResponse, RelayClientError>>,
    },
}

impl RelayWebSocketPendingResponse {
    fn fail(self, error: RelayClientError) {
        match self {
            Self::Control(response_tx) => {
                let _ = response_tx.send(Err(error));
            }
            Self::DocumentPublish { response_tx, .. } => {
                let _ = response_tx.send(Err(error));
            }
        }
    }
}

struct RelayWebSocketConnection {
    websocket_url: Url,
    bearer_token: Option<String>,
    control_plane_headers: Option<RelayControlPlaneHeaders>,
    space_request_signer: Option<crate::SharedSpaceRequestSigner>,
    keepalive_interval: Duration,
}

enum RelayWebSocketReadyTx {
    #[cfg(any(test, feature = "test-support"))]
    Blocking(mpsc::SyncSender<Result<(), RelayClientError>>),
    Async(oneshot::Sender<Result<(), RelayClientError>>),
}

impl RelayWebSocketReadyTx {
    fn send(self, result: Result<(), RelayClientError>) {
        match self {
            #[cfg(any(test, feature = "test-support"))]
            Self::Blocking(sender) => {
                let _ = sender.send(result);
            }
            Self::Async(sender) => {
                let _ = sender.send(result);
            }
        }
    }
}

impl RelayWebSocketClient {
    #[cfg(any(test, feature = "test-support"))]
    pub(crate) fn connect(config: RelayClientConfig) -> Result<Self, RelayClientError> {
        let websocket_url =
            normalize_ws_url_for_config(&config.base_url, config.allow_insecure_http)?;
        let bearer_token = config.bearer_token.clone();
        let control_plane_headers = config.control_plane_headers.clone();
        let space_request_signer = config.space_request_signer.clone();
        let activity_callback = config.activity_callback.clone();
        let (command_tx, command_rx) = tokio_mpsc::channel(RELAY_WEBSOCKET_COMMAND_BUFFER);
        let (push_tx, push_rx) = mpsc::sync_channel(RELAY_WEBSOCKET_PUSH_BUFFER);
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        let (cancel_tx, cancel_rx) = oneshot::channel();
        let connect_timeout = config.timeout;
        let payload_limits = config.payload_limits;

        std::thread::Builder::new()
            .name("facets-relay-websocket-sync-test".to_string())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        let _ = ready_tx.send(Err(RelayClientError::Transport(error.into())));
                        return;
                    }
                };
                runtime.block_on(async move {
                    tokio::select! {
                        result = run_websocket_loop(
                            RelayWebSocketConnection {
                                websocket_url,
                                bearer_token,
                                control_plane_headers,
                                space_request_signer,
                                keepalive_interval: RELAY_WEBSOCKET_KEEPALIVE_INTERVAL,
                            },
                            command_rx,
                            push_tx,
                            activity_callback.clone(),
                            Some(RelayWebSocketReadyTx::Blocking(ready_tx)),
                        ) => {
                            let _ = result;
                        }
                        _ = cancel_rx => {}
                    }
                });
            })
            .map_err(|error| RelayClientError::Transport(error.into()))?;

        match ready_rx.recv_timeout(connect_timeout) {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                let _ = cancel_tx.send(());
                return Err(error);
            }
            Err(error) => {
                let cause = match error {
                    mpsc::RecvTimeoutError::Timeout => {
                        SourceClass::SourceWsConnectReadyReceiveTimeout
                    }
                    mpsc::RecvTimeoutError::Disconnected => {
                        SourceClass::SourceWsConnectReadyReceiveDisconnected
                    }
                };
                let _ = cancel_tx.send(());
                return Err(
                    RelayClientError::Transport("websocket connect timeout".into())
                        .with_source_diagnostic(cause),
                );
            }
        }

        Ok(Self {
            command_tx,
            push_rx,
            request_counter: AtomicU64::new(1),
            operation_timeout: connect_timeout,
            payload_limits,
            sync_loop_cancel_tx: Some(cancel_tx),
            async_loop_handle: None,
        })
    }

    pub(crate) async fn connect_async(config: RelayClientConfig) -> Result<Self, RelayClientError> {
        Self::connect_async_with_keepalive(config, RELAY_WEBSOCKET_KEEPALIVE_INTERVAL).await
    }

    async fn connect_async_with_keepalive(
        config: RelayClientConfig,
        keepalive_interval: Duration,
    ) -> Result<Self, RelayClientError> {
        let websocket_url =
            normalize_ws_url_for_config(&config.base_url, config.allow_insecure_http)?;
        let bearer_token = config.bearer_token.clone();
        let control_plane_headers = config.control_plane_headers.clone();
        let space_request_signer = config.space_request_signer.clone();
        let activity_callback = config.activity_callback.clone();
        let (command_tx, command_rx) = tokio_mpsc::channel(RELAY_WEBSOCKET_COMMAND_BUFFER);
        let (push_tx, push_rx) = mpsc::sync_channel(RELAY_WEBSOCKET_PUSH_BUFFER);
        let (ready_tx, ready_rx) = oneshot::channel();
        let connect_timeout = config.timeout;
        let payload_limits = config.payload_limits;

        let loop_handle = tokio::spawn(async move {
            let _ = run_websocket_loop(
                RelayWebSocketConnection {
                    websocket_url,
                    bearer_token,
                    control_plane_headers,
                    space_request_signer,
                    keepalive_interval,
                },
                command_rx,
                push_tx,
                activity_callback.clone(),
                Some(RelayWebSocketReadyTx::Async(ready_tx)),
            )
            .await;
        });

        match tokio::time::timeout(connect_timeout, ready_rx).await {
            Ok(Ok(Ok(()))) => {}
            Ok(Ok(Err(error))) => {
                loop_handle.abort();
                return Err(error);
            }
            Ok(Err(oneshot::error::RecvError { .. })) => {
                loop_handle.abort();
                return Err(RelayClientError::Disconnected);
            }
            Err(tokio::time::error::Elapsed { .. }) => {
                loop_handle.abort();
                return Err(RelayClientError::Transport(
                    "websocket connect timeout".into(),
                ));
            }
        }

        Ok(Self {
            command_tx,
            push_rx,
            request_counter: AtomicU64::new(1),
            operation_timeout: connect_timeout,
            payload_limits,
            #[cfg(any(test, feature = "test-support"))]
            sync_loop_cancel_tx: None,
            async_loop_handle: Some(loop_handle),
        })
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(crate) fn subscribe(
        &self,
        subscription: RelaySubscription,
    ) -> Result<(), RelayClientError> {
        validate_sync_locator_ids(&subscription.scope_id, &subscription.stream_id).map_err(
            |error| {
                RelayClientError::InvalidPathSegment
                    .with_source_diagnostic(SourceClass::SourceWsSubscribeLocator(error))
            },
        )?;
        let request_id = self.next_request_id("subscribe");
        let (response_tx, response_rx) = oneshot::channel();
        self.command_tx
            .try_send(RelayWebSocketCommand::Subscribe {
                request_id,
                subscription,
                response_tx,
            })
            .map_err(command_send_error)?;
        response_rx
            .blocking_recv()
            .unwrap_or(Err(RelayClientError::Disconnected))
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(crate) fn subscribe_inbox(&self) -> Result<(), RelayClientError> {
        let request_id = self.next_request_id("subscribe-inbox");
        let (response_tx, response_rx) = oneshot::channel();
        self.command_tx
            .try_send(RelayWebSocketCommand::SubscribeInbox {
                request_id,
                response_tx,
            })
            .map_err(command_send_error)?;
        response_rx
            .blocking_recv()
            .unwrap_or(Err(RelayClientError::Disconnected))
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(crate) fn unsubscribe(
        &self,
        subscription: RelaySubscription,
    ) -> Result<(), RelayClientError> {
        validate_sync_locator_ids(&subscription.scope_id, &subscription.stream_id).map_err(
            |error| {
                RelayClientError::InvalidPathSegment
                    .with_source_diagnostic(SourceClass::SourceWsUnsubscribeLocator(error))
            },
        )?;
        let request_id = self.next_request_id("unsubscribe");
        let (response_tx, response_rx) = oneshot::channel();
        self.command_tx
            .try_send(RelayWebSocketCommand::Unsubscribe {
                request_id,
                subscription,
                response_tx,
            })
            .map_err(command_send_error)?;
        response_rx
            .blocking_recv()
            .unwrap_or(Err(RelayClientError::Disconnected))
    }

    pub(crate) async fn subscribe_async(
        &mut self,
        subscription: RelaySubscription,
    ) -> Result<(), RelayClientError> {
        validate_sync_locator_ids(&subscription.scope_id, &subscription.stream_id).map_err(
            |error| {
                RelayClientError::InvalidPathSegment
                    .with_source_diagnostic(SourceClass::SourceWsSubscribeAsyncLocator(error))
            },
        )?;
        let request_id = self.next_request_id("subscribe");
        let cancel_request_id = request_id.clone();
        let (response_tx, response_rx) = oneshot::channel();
        self.command_tx
            .try_send(RelayWebSocketCommand::Subscribe {
                request_id,
                subscription,
                response_tx,
            })
            .map_err(command_send_error)?;
        self.acknowledgement(
            response_rx,
            cancel_request_id,
            "websocket subscribe acknowledgement timeout",
        )
        .await
    }

    pub(crate) async fn subscribe_inbox_async(&mut self) -> Result<(), RelayClientError> {
        let request_id = self.next_request_id("subscribe-inbox");
        let cancel_request_id = request_id.clone();
        let (response_tx, response_rx) = oneshot::channel();
        self.command_tx
            .try_send(RelayWebSocketCommand::SubscribeInbox {
                request_id,
                response_tx,
            })
            .map_err(command_send_error)?;
        self.acknowledgement(
            response_rx,
            cancel_request_id,
            "websocket inbox subscribe acknowledgement timeout",
        )
        .await
    }

    pub(crate) async fn unsubscribe_async(
        &mut self,
        subscription: RelaySubscription,
    ) -> Result<(), RelayClientError> {
        validate_sync_locator_ids(&subscription.scope_id, &subscription.stream_id).map_err(
            |error| {
                RelayClientError::InvalidPathSegment
                    .with_source_diagnostic(SourceClass::SourceWsUnsubscribeAsyncLocator(error))
            },
        )?;
        let request_id = self.next_request_id("unsubscribe");
        let cancel_request_id = request_id.clone();
        let (response_tx, response_rx) = oneshot::channel();
        self.command_tx
            .try_send(RelayWebSocketCommand::Unsubscribe {
                request_id,
                subscription,
                response_tx,
            })
            .map_err(command_send_error)?;
        self.acknowledgement(
            response_rx,
            cancel_request_id,
            "websocket unsubscribe acknowledgement timeout",
        )
        .await
    }

    pub(crate) async fn publish_document_async(
        &mut self,
        request: PublishEnvelopeRequest,
        expected_history_generation: Option<String>,
    ) -> Result<PublishEnvelopeResponse, RelayClientError> {
        validate_sync_locator_ids(&request.envelope.scope_id, &request.envelope.stream_id)
            .map_err(|error| {
                RelayClientError::InvalidPathSegment
                    .with_source_diagnostic(SourceClass::SourceWsPublishLocator(error))
            })?;
        encode_publish_request_within_limit(&request, self.payload_limits)?;
        let request_id = self.next_request_id("publish-document");
        let cancel_request_id = request_id.clone();
        let (response_tx, response_rx) = oneshot::channel();
        self.command_tx
            .try_send(RelayWebSocketCommand::PublishDocument {
                request_id,
                request,
                expected_history_generation,
                response_tx,
            })
            .map_err(command_send_error)?;
        self.acknowledgement(
            response_rx,
            cancel_request_id,
            "websocket document publish acknowledgement timeout",
        )
        .await
    }

    async fn acknowledgement<Response>(
        &mut self,
        response_rx: oneshot::Receiver<Result<Response, RelayClientError>>,
        request_id: String,
        timeout: &'static str,
    ) -> Result<Response, RelayClientError> {
        match tokio::time::timeout(self.operation_timeout, response_rx).await {
            Ok(Ok(result)) => result,
            Ok(Err(oneshot::error::RecvError { .. })) => Err(RelayClientError::Disconnected),
            Err(tokio::time::error::Elapsed { .. }) => {
                self.cancel_pending_request(request_id);
                Err(RelayClientError::Transport(timeout.into()))
            }
        }
    }

    fn cancel_pending_request(&self, request_id: String) {
        let _ = self
            .command_tx
            .try_send(RelayWebSocketCommand::CancelPendingRequest { request_id });
    }

    fn next_request_id(&self, operation: &str) -> String {
        let request_id = self.request_counter.fetch_add(1, Ordering::SeqCst);
        format!("relay-{operation}-{request_id}")
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(crate) fn try_next_live_push_message(
        &mut self,
    ) -> Result<Option<RelayLivePushMessage>, RelayClientError> {
        self.try_next_live_push_message_inner()
    }

    fn try_next_live_push_message_inner(
        &mut self,
    ) -> Result<Option<RelayLivePushMessage>, RelayClientError> {
        match self.push_rx.try_recv() {
            Ok(message) => Ok(Some(message)),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => Err(RelayClientError::Disconnected),
        }
    }

    pub(crate) async fn try_next_live_push_message_async(
        &mut self,
    ) -> Result<Option<RelayLivePushMessage>, RelayClientError> {
        self.try_next_live_push_message_inner()
    }
}

impl Drop for RelayWebSocketClient {
    fn drop(&mut self) {
        if let Some(loop_handle) = self.async_loop_handle.take() {
            loop_handle.abort();
        }
        #[cfg(any(test, feature = "test-support"))]
        {
            let _ = self.sync_loop_cancel_tx.take();
        }
    }
}

fn command_send_error(
    error: tokio_mpsc::error::TrySendError<RelayWebSocketCommand>,
) -> RelayClientError {
    match error {
        tokio_mpsc::error::TrySendError::Full(_) => {
            RelayClientError::Transport("websocket command buffer full".into())
        }
        tokio_mpsc::error::TrySendError::Closed(_) => RelayClientError::Disconnected,
    }
}

fn enqueue_live_push_message(
    push_tx: &SyncSender<RelayLivePushMessage>,
    message: RelayLivePushMessage,
) -> Result<(), RelayClientError> {
    push_tx.try_send(message).map_err(push_send_error)
}

fn push_send_error(error: mpsc::TrySendError<RelayLivePushMessage>) -> RelayClientError {
    match error {
        mpsc::TrySendError::Full(_) => {
            RelayClientError::Transport("websocket push event buffer full".into())
        }
        mpsc::TrySendError::Disconnected(_) => RelayClientError::Disconnected,
    }
}

fn sign_subscription(
    signer: Option<&crate::SharedSpaceRequestSigner>,
    subscription: &RelaySubscription,
) -> Result<crate::SpaceMemberRequestSignature, RelayClientError> {
    signer
        .ok_or(RelayClientError::InvalidConfig)?
        .sign_space_subscription(
            subscription.scope_id.as_str(),
            subscription.scope_id.as_str(),
            &subscription.stream_id,
        )
}

fn sign_document_publish(
    signer: Option<&crate::SharedSpaceRequestSigner>,
    request: &PublishEnvelopeRequest,
) -> Result<crate::SpaceMemberRequestSignature, RelayClientError> {
    let body = crate::relay_document_publish_signed_body(request)
        .map_err(|error| RelayClientError::Transport(error.into()))?;
    signer
        .ok_or(RelayClientError::InvalidConfig)?
        .sign_space_request(
            request.envelope.scope_id.as_str(),
            None,
            crate::RELAY_DOCUMENT_PUBLISH_SIGNED_METHOD,
            crate::RELAY_DOCUMENT_PUBLISH_SIGNED_PATH,
            &body,
        )
        .map(|signed| signed.signature)
}

fn fail_pending_request(
    pending_requests: &mut HashMap<String, RelayWebSocketPendingResponse>,
    request_id: &str,
    error: RelayClientError,
) {
    match pending_requests.remove(request_id) {
        Some(RelayWebSocketPendingResponse::Control(response_tx)) => {
            let _ = response_tx.send(Err(error));
        }
        Some(RelayWebSocketPendingResponse::DocumentPublish { response_tx, .. }) => {
            let _ = response_tx.send(Err(error));
        }
        None => {}
    }
}

async fn run_websocket_loop(
    connection: RelayWebSocketConnection,
    command_rx: tokio_mpsc::Receiver<RelayWebSocketCommand>,
    push_tx: SyncSender<RelayLivePushMessage>,
    activity_callback: Option<crate::RelayActivityCallback>,
    ready_tx: Option<RelayWebSocketReadyTx>,
) -> Result<(), RelayClientError> {
    let mut request = connection
        .websocket_url
        .as_str()
        .into_client_request()
        .map_err(|error| RelayClientError::Transport(error.into()))?;
    if let Some(token) = connection
        .bearer_token
        .as_deref()
        .filter(|token| !token.is_empty())
    {
        request.headers_mut().insert(
            http::header::AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {token}")).map_err(
                |http::header::InvalidHeaderValue { .. }| RelayClientError::InvalidConfig,
            )?,
        );
    }
    request
        .headers_mut()
        .extend(crate::relay_client_default_headers());
    if let Some(headers) = connection.control_plane_headers.as_ref() {
        insert_control_plane_header(
            request.headers_mut(),
            "x-facets-account-id",
            &headers.facets_account_id,
        )?;
        insert_control_plane_header(
            request.headers_mut(),
            "x-facets-device-id",
            &headers.device_id,
        )?;
        insert_control_plane_header(
            request.headers_mut(),
            "x-facets-account-public-key",
            &headers.account_public_key,
        )?;
    }

    let connected = match relay_tls_connector() {
        Ok(connector) => connect_async_tls_with_config(request, None, false, Some(connector)).await,
        Err(error) => Err(error.into()),
    };
    let (socket, _) = match connected {
        Ok(connection) => {
            if let Some(ready_tx) = ready_tx {
                ready_tx.send(Ok(()));
            }
            connection
        }
        Err(error) => {
            let error = websocket_connect_error(error);
            if let Some(ready_tx) = ready_tx {
                ready_tx.send(Err(error.clone()));
            }
            return Err(error);
        }
    };
    let session = run_connected_websocket_session(
        socket,
        connection,
        command_rx,
        push_tx,
        activity_callback.clone(),
    )
    .await;
    if let Some(callback) = activity_callback.as_ref() {
        callback();
    }
    session
}

async fn run_connected_websocket_session(
    socket: tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
    connection: RelayWebSocketConnection,
    mut command_rx: tokio_mpsc::Receiver<RelayWebSocketCommand>,
    push_tx: SyncSender<RelayLivePushMessage>,
    activity_callback: Option<crate::RelayActivityCallback>,
) -> Result<(), RelayClientError> {
    let (mut sender, mut receiver) = socket.split();
    let mut pending_requests = HashMap::new();
    let mut keepalive = tokio::time::interval(connection.keepalive_interval);
    keepalive.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    keepalive.tick().await;

    loop {
        tokio::select! {
            _ = keepalive.tick() => {
                sender
                    .send(Message::Ping(Vec::new().into()))
                    .await
                    .map_err(|error| RelayClientError::Transport(error.into()))?;
            }
            maybe_command = command_rx.recv() => {
                let Some(command) = maybe_command else {
                    break;
                };
                let Some(frame) = (match command {
                    RelayWebSocketCommand::Subscribe {
                        request_id,
                        subscription,
                        response_tx,
                    } => {
                        pending_requests.insert(
                            request_id.clone(),
                            RelayWebSocketPendingResponse::Control(response_tx),
                        );
                        match sign_subscription(connection.space_request_signer.as_ref(), &subscription) {
                            Ok(authorization) => Some(RelayClientFrame::Subscribe {
                                request_id,
                                subscription,
                                authorization,
                            }),
                            Err(error) => {
                                fail_pending_request(&mut pending_requests, &request_id, error);
                                None
                            }
                        }
                    }
                    RelayWebSocketCommand::SubscribeInbox {
                        request_id,
                        response_tx,
                    } => {
                        pending_requests.insert(
                            request_id.clone(),
                            RelayWebSocketPendingResponse::Control(response_tx),
                        );
                        Some(RelayClientFrame::SubscribeInbox { request_id })
                    }
                    RelayWebSocketCommand::Unsubscribe {
                        request_id,
                        subscription,
                        response_tx,
                    } => {
                        pending_requests.insert(
                            request_id.clone(),
                            RelayWebSocketPendingResponse::Control(response_tx),
                        );
                        match sign_subscription(connection.space_request_signer.as_ref(), &subscription) {
                            Ok(authorization) => Some(RelayClientFrame::Unsubscribe {
                                request_id,
                                subscription,
                                authorization,
                            }),
                            Err(error) => {
                                fail_pending_request(&mut pending_requests, &request_id, error);
                                None
                            }
                        }
                    }
                    RelayWebSocketCommand::PublishDocument {
                        request_id,
                        request,
                        expected_history_generation,
                        response_tx,
                    } => {
                        pending_requests.insert(
                            request_id.clone(),
                            RelayWebSocketPendingResponse::DocumentPublish {
                                scope_id: request.envelope.scope_id.clone(),
                                stream_id: request.envelope.stream_id.clone(),
                                response_tx,
                            },
                        );
                        match sign_document_publish(connection.space_request_signer.as_ref(), &request) {
                            Ok(authorization) => Some(RelayClientFrame::PublishDocument {
                                request_id,
                                request,
                                expected_history_generation,
                                authorization,
                            }),
                            Err(error) => {
                                fail_pending_request(&mut pending_requests, &request_id, error);
                                None
                            }
                        }
                    }
                    RelayWebSocketCommand::CancelPendingRequest { request_id } => {
                        pending_requests.remove(&request_id);
                        None
                    }
                }) else {
                    continue;
                };
                let payload = serde_json::to_string(&frame)
                    .map_err(|error| RelayClientError::Transport(error.into()))?;
                sender
                    .send(Message::Text(payload.into()))
                    .await
                    .map_err(|error| RelayClientError::Transport(error.into()))?;
            }
            maybe_message = receiver.next() => {
                let Some(message) = maybe_message else {
                    fail_pending_requests(
                        &mut pending_requests,
                        RelayClientError::Disconnected,
                    );
                    return Err(RelayClientError::Disconnected);
                };
                let message = message
                    .map_err(|error| RelayClientError::Transport(error.into()))?;
                let Message::Text(text) = message else {
                    continue;
                };
                let frame = serde_json::from_str::<RelayServerFrame>(&text)
                    .map_err(|error| RelayClientError::Decode(error.into()))?;
                match frame {
                    RelayServerFrame::Subscribed { request_id }
                    | RelayServerFrame::Unsubscribed { request_id } => {
                        if let Some(RelayWebSocketPendingResponse::Control(response_tx)) =
                            pending_requests.remove(&request_id)
                        {
                            let _ = response_tx.send(Ok(()));
                        }
                    }
                    RelayServerFrame::Nack {
                        request_id,
                        error,
                    } => {
                        if let Some(pending) = pending_requests.remove(&request_id) {
                            let status = error.status_hint();
                            let error = if error.is_valid() {
                                RelayClientError::relay(status, error)
                            } else {
                                RelayClientError::invalid_error_response(status)
                            };
                            pending.fail(error);
                        }
                    }
                    RelayServerFrame::Push { event } => {
                        if validate_relay_push_event(&event).is_ok() {
                            enqueue_live_push_message(
                                &push_tx,
                                RelayLivePushMessage::WakeHint(event),
                            )?;
                            if let Some(callback) = activity_callback.as_ref() {
                                callback();
                            }
                        }
                    }
                    RelayServerFrame::InboxPush {} => {
                        enqueue_live_push_message(&push_tx, RelayLivePushMessage::InboxWake)?;
                        if let Some(callback) = activity_callback.as_ref() {
                            callback();
                        }
                    }
                    RelayServerFrame::DocumentPublished {
                        request_id,
                        response,
                    } => {
                        if let Some(RelayWebSocketPendingResponse::DocumentPublish {
                            scope_id,
                            stream_id,
                            response_tx,
                        }) = pending_requests.remove(&request_id)
                        {
                            let result = validate_publish_response_coordinates(
                                &response,
                                &scope_id,
                                &stream_id,
                            )
                            .map(|()| response);
                            let _ = response_tx.send(result);
                        }
                    }
                    RelayServerFrame::DocumentPush { event } => {
                        enqueue_live_push_message(
                            &push_tx,
                            RelayLivePushMessage::DocumentCommitted(event),
                        )?;
                        if let Some(callback) = activity_callback.as_ref() {
                            callback();
                        }
                    }
                }
            }
        }
    }

    fail_pending_requests(&mut pending_requests, RelayClientError::Disconnected);
    Ok(())
}

fn relay_tls_connector() -> Result<Connector, TlsError> {
    Ok(Connector::Rustls(facets_crypto::relay_tls_client_config()?))
}

fn websocket_connect_error(error: tokio_tungstenite::tungstenite::Error) -> RelayClientError {
    match error {
        tokio_tungstenite::tungstenite::Error::Http(response) => {
            relay_error_from_status_body(response.status().as_u16(), response.body().as_deref())
        }
        error => RelayClientError::Transport(error.into()),
    }
}

fn insert_control_plane_header(
    headers: &mut http::HeaderMap,
    name: &'static str,
    value: &str,
) -> Result<(), RelayClientError> {
    headers.insert(
        http::HeaderName::from_static(name),
        HeaderValue::from_str(value)
            .map_err(|http::header::InvalidHeaderValue { .. }| RelayClientError::InvalidConfig)?,
    );
    Ok(())
}

fn fail_pending_requests(
    pending: &mut HashMap<String, RelayWebSocketPendingResponse>,
    error: RelayClientError,
) {
    for (_, pending_response) in pending.drain() {
        pending_response.fail(error.clone());
    }
}

pub(crate) fn normalize_ws_url_for_config(
    base_url: &str,
    allow_insecure_http: bool,
) -> Result<Url, RelayClientError> {
    let normalized_base_url = normalize_base_url(base_url, allow_insecure_http)?;
    let mut parsed = Url::parse(&normalized_base_url).map_err(|error| {
        RelayClientError::InvalidConfig
            .with_source_diagnostic(SourceClass::SourceWsNormalizeUrl(error))
    })?;
    match parsed.scheme() {
        "https" => {
            parsed
                .set_scheme("wss")
                .map_err(|()| RelayClientError::InvalidConfig)?;
        }
        "http" if allow_insecure_http => {
            parsed
                .set_scheme("ws")
                .map_err(|()| RelayClientError::InvalidConfig)?;
        }
        _ => return Err(RelayClientError::InvalidConfig),
    }
    let base_path = parsed.path().trim_end_matches('/');
    let websocket_path = if base_path.is_empty() {
        "/v1/sync/ws".to_string()
    } else {
        format!("{base_path}/v1/sync/ws")
    };
    parsed.set_path(&websocket_path);
    parsed.set_query(None);
    parsed.set_fragment(None);
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn websocket_idle_connection_sends_protocol_keepalives() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("websocket test listener should bind");
        let addr = listener
            .local_addr()
            .expect("websocket test listener should have an address");
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("client should connect");
            let mut socket = tokio_tungstenite::accept_async(stream)
                .await
                .expect("websocket handshake should complete");
            loop {
                let message = socket
                    .next()
                    .await
                    .expect("client should remain connected")
                    .expect("websocket frame should decode");
                if matches!(message, Message::Ping(_)) {
                    return;
                }
            }
        });
        let config =
            RelayClientConfig::new(format!("http://{addr}")).allow_insecure_http_for_local_dev();

        let client =
            RelayWebSocketClient::connect_async_with_keepalive(config, Duration::from_millis(5))
                .await
                .expect("websocket client should connect");

        tokio::time::timeout(Duration::from_millis(100), server)
            .await
            .expect("idle websocket should send a keepalive")
            .expect("server task should finish");
        drop(client);
    }

    impl RelayWebSocketClient {
        fn with_command_receiver_for_test() -> (Self, tokio_mpsc::Receiver<RelayWebSocketCommand>) {
            let (command_tx, command_rx) = tokio_mpsc::channel(RELAY_WEBSOCKET_COMMAND_BUFFER);
            let (_push_tx, push_rx) = mpsc::sync_channel(RELAY_WEBSOCKET_PUSH_BUFFER);
            (
                Self {
                    command_tx,
                    push_rx,
                    request_counter: AtomicU64::new(1),
                    operation_timeout: Duration::from_secs(1),
                    payload_limits: RelayPayloadLimits::default(),
                    sync_loop_cancel_tx: None,
                    async_loop_handle: None,
                },
                command_rx,
            )
        }
    }

    fn wake_hint_message_for_test(index: usize) -> RelayLivePushMessage {
        RelayLivePushMessage::WakeHint(crate::RelayPushEvent {
            scope_id: format!("scope-{index}").into(),
            stream_id: format!("stream-{index}"),
            kind: crate::RelayPushEventKind::HeadUpdated,
            epoch: Some(index as u64),
            relay_sequence: Some(index as u64),
        })
    }

    fn document_publish_request_for_test(ciphertext_bytes: usize) -> PublishEnvelopeRequest {
        PublishEnvelopeRequest {
            envelope: crate::SyncEnvelope {
                scope_id: "scope-a".into(),
                stream_id: "space-document-lane:scope-a".to_string(),
                epoch: 7,
                lane_sequence: 1,
                kind: facets_crypto::EnvelopeKind::Update,
                protected_body: crate::ProtectedSyncBody::SpaceDocumentEpoch {
                    nonce: [1_u8; 12],
                    ciphertext: vec![2_u8; ciphertext_bytes],
                },
                relay_signed_header_json: "{}".to_string(),
            },
        }
    }

    #[tokio::test]
    async fn websocket_document_publish_refuses_an_oversized_body_before_it_reaches_the_socket() {
        let (mut client, mut command_rx) = RelayWebSocketClient::with_command_receiver_for_test();
        let limits = RelayPayloadLimits::default();

        let oversized = document_publish_request_for_test(crate::MAX_PROTECTED_BODY_BYTES - 12);
        oversized
            .envelope
            .validate_shape()
            .expect("the fixture body must be shape-valid, so only the size gates can refuse it");
        assert!(crate::envelope_size(&oversized.envelope) > limits.max_envelope_bytes);
        let error = client
            .publish_document_async(oversized, None)
            .await
            .expect_err("an oversized document body must fail closed on the client");
        assert_eq!(error, RelayClientError::PayloadTooLarge);
        assert!(
            command_rx.try_recv().is_err(),
            "a refused publish must not reach the socket loop at all"
        );

        let accepted = document_publish_request_for_test(1024);
        let _ = tokio::time::timeout(
            Duration::from_millis(50),
            client.publish_document_async(accepted, None),
        )
        .await;
        assert!(
            matches!(
                command_rx.try_recv(),
                Ok(RelayWebSocketCommand::PublishDocument { .. })
            ),
            "a body inside the limit must still be handed to the socket loop"
        );
    }

    #[test]
    fn websocket_sync_commands_fail_closed_when_buffer_is_full() {
        let (client, _command_rx) = RelayWebSocketClient::with_command_receiver_for_test();

        for index in 0..RELAY_WEBSOCKET_COMMAND_BUFFER {
            let (response_tx, _response_rx) = oneshot::channel();
            client
                .command_tx
                .try_send(RelayWebSocketCommand::Subscribe {
                    request_id: format!("subscribe-{index}"),
                    subscription: RelaySubscription::new(
                        format!("scope-{index}").into(),
                        format!("stream-{index}"),
                    ),
                    response_tx,
                })
                .expect("bounded command buffer should accept up to capacity");
        }

        let (response_tx, _response_rx) = oneshot::channel();
        let error = client
            .command_tx
            .try_send(RelayWebSocketCommand::Subscribe {
                request_id: "subscribe-overflow".to_string(),
                subscription: RelaySubscription::new("scope-overflow".into(), "stream-overflow"),
                response_tx,
            })
            .map_err(command_send_error)
            .expect_err("full command buffer must fail closed");

        assert_eq!(
            error,
            RelayClientError::Transport("websocket command buffer full".into())
        );
    }

    #[test]
    fn websocket_push_events_fail_closed_when_buffer_is_full() {
        let (push_tx, _push_rx) = mpsc::sync_channel(RELAY_WEBSOCKET_PUSH_BUFFER);

        for index in 0..RELAY_WEBSOCKET_PUSH_BUFFER {
            enqueue_live_push_message(&push_tx, wake_hint_message_for_test(index))
                .expect("bounded push buffer should accept up to capacity");
        }

        let error = enqueue_live_push_message(
            &push_tx,
            wake_hint_message_for_test(RELAY_WEBSOCKET_PUSH_BUFFER + 1),
        )
        .expect_err("full push buffer must fail closed");

        assert_eq!(
            error,
            RelayClientError::Transport("websocket push event buffer full".into())
        );
    }

    #[tokio::test]
    async fn websocket_subscription_timeout_queues_pending_control_cleanup() {
        let (mut client, mut command_rx) = RelayWebSocketClient::with_command_receiver_for_test();
        client.operation_timeout = Duration::from_millis(10);
        let subscribe = tokio::spawn(async move {
            client
                .subscribe_async(RelaySubscription::new("scope-a".into(), "stream-a"))
                .await
        });
        let (request_id, _held_response_tx) = match command_rx
            .recv()
            .await
            .expect("subscribe command should be queued")
        {
            RelayWebSocketCommand::Subscribe {
                request_id,
                response_tx,
                ..
            } => (request_id, response_tx),
            _ => panic!("expected a subscribe command"),
        };

        let error = subscribe
            .await
            .expect("subscription task should join")
            .expect_err("a silent relay must time out the subscription");
        assert_eq!(
            error,
            RelayClientError::Transport("websocket subscribe acknowledgement timeout".into())
        );

        match command_rx
            .recv()
            .await
            .expect("timeout should queue pending control cleanup")
        {
            RelayWebSocketCommand::CancelPendingRequest {
                request_id: cleanup_request_id,
            } => assert_eq!(cleanup_request_id, request_id),
            _ => panic!("expected pending control cleanup"),
        }
    }

    #[tokio::test]
    async fn websocket_subscribe_inbox_sends_frame_and_resolves_on_subscribed_ack() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("websocket test listener should bind");
        let addr = listener
            .local_addr()
            .expect("websocket test listener should have an address");
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("client should connect");
            let mut socket = tokio_tungstenite::accept_async(stream)
                .await
                .expect("websocket handshake should complete");
            let message = socket
                .next()
                .await
                .expect("client should send a frame")
                .expect("frame should decode");
            let Message::Text(text) = message else {
                panic!("expected a text frame, got {message:?}");
            };
            let frame: RelayClientFrame =
                serde_json::from_str(&text).expect("client frame should decode");
            let RelayClientFrame::SubscribeInbox { request_id } = frame else {
                panic!("expected a SubscribeInbox frame, got {frame:?}");
            };
            let ack = serde_json::to_string(&RelayServerFrame::Subscribed { request_id })
                .expect("subscribed ack should encode");
            socket
                .send(Message::Text(ack.into()))
                .await
                .expect("server should send the subscribed ack");
        });

        let config =
            RelayClientConfig::new(format!("http://{addr}")).allow_insecure_http_for_local_dev();
        let mut client = RelayWebSocketClient::connect_async(config)
            .await
            .expect("websocket client should connect");

        client
            .subscribe_inbox_async()
            .await
            .expect("inbox subscribe should resolve on the relay's Subscribed ack");

        server.await.expect("server task should finish");
    }

    #[tokio::test]
    async fn websocket_inbox_push_frame_fires_callback_and_queues_marker() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("websocket test listener should bind");
        let addr = listener
            .local_addr()
            .expect("websocket test listener should have an address");
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("client should connect");
            let mut socket = tokio_tungstenite::accept_async(stream)
                .await
                .expect("websocket handshake should complete");
            let frame = serde_json::to_string(&RelayServerFrame::InboxPush {})
                .expect("inbox push frame should encode");
            socket
                .send(Message::Text(frame.into()))
                .await
                .expect("server should send the inbox push frame");
            tokio::time::sleep(Duration::from_millis(100)).await;
        });

        let config =
            RelayClientConfig::new(format!("http://{addr}")).allow_insecure_http_for_local_dev();
        let activity_notify = std::sync::Arc::new(tokio::sync::Notify::new());
        let callback_notify = activity_notify.clone();
        let config = config
            .with_activity_callback(std::sync::Arc::new(move || callback_notify.notify_one()));

        let mut client = RelayWebSocketClient::connect_async(config)
            .await
            .expect("websocket client should connect");

        tokio::time::timeout(Duration::from_millis(500), activity_notify.notified())
            .await
            .expect("an InboxPush frame must fire the activity callback");
        assert_eq!(
            client
                .try_next_live_push_message_async()
                .await
                .expect("the live queue should remain readable"),
            Some(RelayLivePushMessage::InboxWake),
            "the content-free inbox wake must survive until the runtime drains the socket"
        );

        server.await.expect("server task should finish");
    }
}
