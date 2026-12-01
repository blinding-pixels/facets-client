#![deny(unreachable_pub)]
#[cfg(feature = "uniffi")]
uniffi::setup_scaffolding!();
#[path = "failure.rs"]
pub mod failure;
#[path = "bridge_host_source.rs"]
pub mod host;
#[path = "protocol.rs"]
pub mod protocol;
#[path = "bridge_transport.rs"]
pub mod transport;

pub use failure::dispatch_public_failure::dispatch_public_failure;
pub use failure::{
    failure_with_diagnostic, resolve_failure_diagnostic, sanitize_native_diagnostic_entry,
    PublicFailure, PublicFailureCode,
};
pub(crate) use failure::{is_valid_correlation_id, PUBLIC_FAILURE_VERSION};
pub use host::bridge_dispatch_host::{
    describe_grant_access, describe_grant_scope, parse_grant_action_key, BridgeDispatchHost,
    BridgeHostPorts, CliGrantKey,
};
pub use host::interaction::{
    BridgeInteractionRecord, InteractionKind, InteractionState, InteractionStore,
};
pub(crate) use host::session::SessionError;
pub use host::session::{BridgeAuthorizedSession, SessionStore};
pub use host::{AuthorizationResult, HostContext, HostResult};
pub use protocol::status::{exit_code_for_status, ProtocolStatus};
pub use protocol::{
    BlockedResponse, BridgeProtocolBlockedState, DeclaredClientInfo, InteractionCancelRequest,
    InteractionStatusRequest, InteractionStatusResponse, RequestEnvelope, ResponseEnvelope,
    BRIDGE_PROTOCOL_VERSION, INTERACTION_CANCEL_COMMAND, INTERACTION_STATUS_COMMAND,
};
pub(crate) use protocol::{SessionCreateRequest, SessionCreateResponse, SESSION_CREATE_COMMAND};
pub use transport::client::{BridgeClient, BridgeTransportClientError};
pub(crate) use transport::connection::handle_connection;
pub use transport::framing::FrameError;
pub(crate) use transport::framing::{
    read_frame, read_frame_contents, read_frame_header, write_frame,
};
pub(crate) use transport::peer::capture_peer_facts;
#[cfg(test)]
pub(crate) use transport::peer::current_process_peer_facts_for_tests;
pub use transport::peer::VerifiedPeerFacts;
pub use transport::server::{
    bind_bridge_server, default_socket_path, serve_bridge_server, socket_path_from_app_data_dir,
    start_bridge_server,
};

pub use facets_runtime::runtime_io_failure_code;
