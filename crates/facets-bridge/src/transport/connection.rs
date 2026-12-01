use std::sync::Arc;

use crate::transport::local_socket::UnixStream;

use crate::{
    capture_peer_facts, read_frame, write_frame, AuthorizationResult, FrameError, HostContext,
    InteractionCancelRequest, InteractionState, InteractionStatusRequest,
    InteractionStatusResponse, InteractionStore, PublicFailureCode, RequestEnvelope,
    ResponseEnvelope, SessionError, SessionStore, BRIDGE_PROTOCOL_VERSION,
    INTERACTION_CANCEL_COMMAND, INTERACTION_STATUS_COMMAND, SESSION_CREATE_COMMAND,
};

pub async fn handle_connection(
    mut stream: UnixStream,
    host: Arc<dyn HostContext>,
    session_store: Arc<SessionStore>,
    interaction_store: Arc<InteractionStore>,
    diagnostics: Arc<facets_runtime::RuntimeDiagnosticsRecorder>,
) {
    let peer = match capture_peer_facts(&stream, &diagnostics) {
        Ok(peer) => peer,
        Err(error) => {
            record_connection_failure(
                &diagnostics,
                match error {
                    crate::transport::peer::PeerError::Io(error) => {
                        facets_runtime::IoFailureSite::BridgePeerCredentialsIo.class(error.kind())
                    }
                    crate::transport::peer::PeerError::Unsupported => {
                        facets_runtime::RuntimeDiagnosticErrorClass::BRIDGE_PEER_UNSUPPORTED
                    }
                },
            );
            let response = ResponseEnvelope::failure(
                "unknown",
                PublicFailureCode::PeerUnverified,
                "bridge-peer-verification-failed",
            );
            send_response(&mut stream, response).await;
            return;
        }
    };

    loop {
        let frame = match read_frame(
            &mut stream,
            crate::transport::framing::BRIDGE_MAX_REQUEST_BODY_BYTES,
        )
        .await
        {
            Ok(frame) => frame,
            Err(FrameError::Oversized { .. }) => {
                let response = ResponseEnvelope::failure(
                    "unknown",
                    PublicFailureCode::PayloadTooLarge,
                    "bridge-request-too-large",
                );
                send_response(&mut stream, response).await;
                return;
            }
            Err(FrameError::Io { diagnostic, .. } | FrameError::Json { diagnostic, .. }) => {
                record_connection_failure(&diagnostics, diagnostic);
                return;
            }
        };
        let mut request = match serde_json::from_value::<RequestEnvelope>(frame.envelope) {
            Ok(request) => request,
            Err(error) => {
                record_connection_failure(
                    &diagnostics,
                    facets_runtime::JsonFailureSite::BridgeEnvelopeRequestDecodeJson
                        .class(error.classify()),
                );
                let response = ResponseEnvelope::failure(
                    "unknown",
                    PublicFailureCode::InvalidRequest,
                    "bridge-envelope-invalid",
                );
                send_response(&mut stream, response).await;
                continue;
            }
        };
        request.body = frame.body;
        if request.protocol != BRIDGE_PROTOCOL_VERSION {
            let response = ResponseEnvelope::failure(
                request.request_id,
                PublicFailureCode::ProtocolVersionUnsupported,
                "bridge-protocol-version-unsupported",
            );
            send_response(&mut stream, response).await;
            continue;
        }

        let response = if !request.body.is_empty()
            && matches!(
                request.command.as_str(),
                SESSION_CREATE_COMMAND | INTERACTION_STATUS_COMMAND | INTERACTION_CANCEL_COMMAND
            ) {
            ResponseEnvelope::failure(
                request.request_id,
                PublicFailureCode::InvalidRequest,
                "bridge-body-unexpected",
            )
        } else if request.command == SESSION_CREATE_COMMAND {
            let client =
                match serde_json::from_value::<crate::SessionCreateRequest>(request.payload) {
                    Ok(payload) => payload.client,
                    Err(error) => {
                        record_connection_failure(
                            &diagnostics,
                            facets_runtime::JsonFailureSite::BridgeSessionCreateRequestDecodeJson
                                .class(error.classify()),
                        );
                        let response = ResponseEnvelope::failure(
                            request.request_id,
                            PublicFailureCode::InvalidRequest,
                            "bridge-session-create-request-invalid",
                        );
                        send_response(&mut stream, response).await;
                        continue;
                    }
                };
            match session_store.create(peer.clone(), client) {
                Ok(session) => ResponseEnvelope::ok(
                    request.request_id,
                    serde_json::to_value(crate::SessionCreateResponse {
                        session_id: session.id,
                        expires_at_unix_ms: session.expires_at_unix_ms,
                    })
                    .expect("session response should serialize"),
                ),
                Err(SessionError::ClockUnavailable) => ResponseEnvelope::failure(
                    request.request_id,
                    PublicFailureCode::HostUnavailable,
                    "bridge-session-clock-unavailable",
                ),
                Err(SessionError::Missing | SessionError::Expired | SessionError::PeerMismatch) => {
                    ResponseEnvelope::failure(
                        request.request_id,
                        PublicFailureCode::SessionInvalid,
                        "bridge-session-invalid",
                    )
                }
            }
        } else {
            let session = match request.session_id.as_deref() {
                Some(session_id) => match session_store.validate(session_id, &peer) {
                    Ok(session) => session,
                    Err(error) => {
                        let response = ResponseEnvelope::failure(
                            request.request_id,
                            PublicFailureCode::SessionInvalid,
                            match error {
                                SessionError::ClockUnavailable => {
                                    "bridge-session-clock-unavailable"
                                }
                                SessionError::Missing
                                | SessionError::Expired
                                | SessionError::PeerMismatch => "bridge-session-invalid",
                            },
                        );
                        send_response(&mut stream, response).await;
                        continue;
                    }
                },
                None => {
                    let response = ResponseEnvelope::failure(
                        request.request_id,
                        PublicFailureCode::AccessDenied,
                        "bridge-session-required",
                    );
                    send_response(&mut stream, response).await;
                    continue;
                }
            };
            if request.command == INTERACTION_STATUS_COMMAND {
                interaction_store.expire_due();
                let status_request = match serde_json::from_value::<InteractionStatusRequest>(
                    request.payload,
                ) {
                    Ok(payload) => payload,
                    Err(error) => {
                        record_connection_failure(&diagnostics,
                                facets_runtime::JsonFailureSite::BridgeInteractionStatusRequestDecodeJson.class(error.classify()),
                            );
                        let response = ResponseEnvelope::failure(
                            request.request_id,
                            PublicFailureCode::InvalidRequest,
                            "bridge-interaction-status-request-invalid",
                        );
                        send_response(&mut stream, response).await;
                        continue;
                    }
                };
                match interaction_store.get(&status_request.interaction_id) {
                    Some(interaction) if interaction.bound_to_session == session.id => {
                        ResponseEnvelope::ok(
                            request.request_id,
                            serde_json::to_value(InteractionStatusResponse {
                                interaction_id: interaction.id,
                                state: interaction.state.as_str().to_string(),
                                retry_after_ms: Some(250),
                            })
                            .expect("interaction status should serialize"),
                        )
                    }
                    _ => ResponseEnvelope::failure(
                        request.request_id,
                        PublicFailureCode::SessionInvalid,
                        "bridge-interaction-not-bound",
                    ),
                }
            } else if request.command == INTERACTION_CANCEL_COMMAND {
                let cancel_request = match serde_json::from_value::<InteractionCancelRequest>(
                    request.payload,
                ) {
                    Ok(payload) => payload,
                    Err(error) => {
                        record_connection_failure(&diagnostics,
                                facets_runtime::JsonFailureSite::BridgeInteractionCancelRequestDecodeJson.class(error.classify()),
                            );
                        let response = ResponseEnvelope::failure(
                            request.request_id,
                            PublicFailureCode::InvalidRequest,
                            "bridge-interaction-cancel-request-invalid",
                        );
                        send_response(&mut stream, response).await;
                        continue;
                    }
                };
                match interaction_store.get(&cancel_request.interaction_id) {
                    Some(interaction) if interaction.bound_to_session == session.id => {
                        match interaction_store
                            .transition(&interaction.id, InteractionState::Cancelled)
                        {
                            Ok(interaction) => ResponseEnvelope::ok(
                                request.request_id,
                                serde_json::to_value(InteractionStatusResponse {
                                    interaction_id: interaction.id,
                                    state: InteractionState::Cancelled.as_str().to_string(),
                                    retry_after_ms: None,
                                })
                                .expect("interaction cancel response should serialize"),
                            ),
                            Err(error) => {
                                record_connection_failure(&diagnostics, match error {
                                    crate::host::interaction::InteractionError::Missing => facets_runtime::RuntimeDiagnosticErrorClass::BRIDGE_INTERACTION_CANCEL_MISSING,
                                    crate::host::interaction::InteractionError::Terminal => facets_runtime::RuntimeDiagnosticErrorClass::BRIDGE_INTERACTION_CANCEL_TERMINAL,
                                    crate::host::interaction::InteractionError::InvalidTransition => facets_runtime::RuntimeDiagnosticErrorClass::BRIDGE_INTERACTION_CANCEL_INVALID_TRANSITION,
                                });
                                ResponseEnvelope::failure(
                                    request.request_id,
                                    PublicFailureCode::InvalidRequest,
                                    "bridge-interaction-cancel-invalid",
                                )
                            }
                        }
                    }
                    _ => ResponseEnvelope::failure(
                        request.request_id,
                        PublicFailureCode::SessionInvalid,
                        "bridge-interaction-not-bound",
                    ),
                }
            } else {
                match host.authorization_hint(&request.command, &session) {
                    AuthorizationResult::Denied(_message) => ResponseEnvelope::failure(
                        request.request_id,
                        PublicFailureCode::AccessDenied,
                        "bridge-authorization-denied",
                    ),
                    AuthorizationResult::Allowed => {
                        let result = host
                            .dispatch_command(
                                &request.command,
                                request.payload,
                                request.body,
                                &session,
                            )
                            .await;
                        ResponseEnvelope::from_host_result(request.request_id, result)
                    }
                }
            }
        };

        send_response(&mut stream, response).await;
    }
}

fn record_connection_failure(
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    cause: facets_runtime::RuntimeDiagnosticErrorClass,
) {
    diagnostics.record_runtime_local_failure(
        "bridge-connection",
        facets_runtime::RuntimeDiagnosticStage::BRIDGE_AUTHORITY_CHECK,
        cause,
        false,
    );
}

async fn send_response(stream: &mut UnixStream, response: ResponseEnvelope) {
    let max = crate::transport::framing::BRIDGE_MAX_REPLY_BODY_BYTES;
    if let Err(FrameError::Oversized { .. }) =
        write_frame(stream, &response, &response.body, max).await
    {
        let refusal = ResponseEnvelope::failure(
            response.request_id,
            PublicFailureCode::PayloadTooLarge,
            "bridge-response-too-large",
        );
        let _ = write_frame(stream, &refusal, &refusal.body, max).await;
    }
}
