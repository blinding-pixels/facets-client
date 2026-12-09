use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::transport::local_socket::{UnixListener, UnixStream};

use crate::{handle_connection, HostContext, InteractionStore, SessionStore};

#[derive(Debug)]
pub enum BridgeServerError {
    Io(facets_runtime::RuntimeDiagnosticErrorClass),
}

impl BridgeServerError {
    pub fn diagnostic_class(&self) -> facets_runtime::RuntimeDiagnosticErrorClass {
        match self {
            Self::Io(cause) => *cause,
        }
    }
}

pub fn socket_path_from_app_data_dir(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("bridge.sock")
}

pub fn default_socket_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("FACETS_BRIDGE_SOCKET") {
        return Some(PathBuf::from(path));
    }
    default_app_data_dir().map(|path| socket_path_from_app_data_dir(&path))
}

pub fn default_app_data_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    #[cfg(target_os = "macos")]
    {
        Some(
            home.join("Library")
                .join("Application Support")
                .join("app.facets"),
        )
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(data_home) = std::env::var_os("XDG_DATA_HOME") {
            return Some(PathBuf::from(data_home).join("app.facets"));
        }
        Some(home.join(".local").join("share").join("app.facets"))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = home;
        None
    }
}

pub async fn start_bridge_server(
    socket_path: PathBuf,
    host: Arc<dyn HostContext>,
    session_store: Arc<SessionStore>,
    interaction_store: Arc<InteractionStore>,
    diagnostics: Arc<facets_runtime::RuntimeDiagnosticsRecorder>,
) -> Result<(), BridgeServerError> {
    let listener = bind_bridge_server(socket_path).await?;
    serve_bridge_server(
        listener,
        host,
        session_store,
        interaction_store,
        diagnostics,
    )
    .await
}

pub async fn bind_bridge_server(socket_path: PathBuf) -> Result<UnixListener, BridgeServerError> {
    if let Some(parent) = socket_path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| {
            BridgeServerError::Io(
                facets_runtime::IoFailureSite::BridgeServerParentCreate.class(error.kind()),
            )
        })?;
    }
    if socket_path.exists() && UnixListener::bind(&socket_path).is_err() {
        let _ = UnixStream::connect(&socket_path).await;
        if UnixStream::connect(&socket_path).await.is_err() {
            std::fs::remove_file(&socket_path).map_err(|error| {
                BridgeServerError::Io(
                    facets_runtime::IoFailureSite::BridgeServerStaleSocketRemove
                        .class(error.kind()),
                )
            })?;
        }
    }
    let listener = UnixListener::bind(&socket_path).map_err(|error| {
        BridgeServerError::Io(
            facets_runtime::IoFailureSite::BridgeServerSocketBind.class(error.kind()),
        )
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&socket_path, std::fs::Permissions::from_mode(0o600)).map_err(
            |error| {
                BridgeServerError::Io(
                    facets_runtime::IoFailureSite::BridgeServerSocketPermissions
                        .class(error.kind()),
                )
            },
        )?;
    }
    Ok(listener)
}

pub async fn serve_bridge_server(
    listener: UnixListener,
    host: Arc<dyn HostContext>,
    session_store: Arc<SessionStore>,
    interaction_store: Arc<InteractionStore>,
    diagnostics: Arc<facets_runtime::RuntimeDiagnosticsRecorder>,
) -> Result<(), BridgeServerError> {
    loop {
        let (stream, _) = listener.accept().await.map_err(|error| {
            BridgeServerError::Io(
                facets_runtime::IoFailureSite::BridgeServerAccept.class(error.kind()),
            )
        })?;
        let host = Arc::clone(&host);
        let session_store = Arc::clone(&session_store);
        let interaction_store = Arc::clone(&interaction_store);
        let diagnostics = Arc::clone(&diagnostics);
        facets_sync::launch(async move {
            handle_connection(stream, host, session_store, interaction_store, diagnostics).await;
        });
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::io::AsyncWriteExt;

    use super::*;
    use crate::{read_frame, AuthorizationResult, BridgeAuthorizedSession, HostResult};

    struct UndispatchedHost;

    #[async_trait::async_trait]
    impl HostContext for UndispatchedHost {
        async fn dispatch_command(
            &self,
            _command: &str,
            _payload: serde_json::Value,
            _body: Vec<u8>,
            _session: &BridgeAuthorizedSession,
        ) -> HostResult {
            HostResult::ok(serde_json::Value::Null)
        }

        fn authorization_hint(
            &self,
            _command: &str,
            _session: &BridgeAuthorizedSession,
        ) -> AuthorizationResult {
            AuthorizationResult::Allowed
        }
    }

    async fn serve_undispatched(name: &str) -> (PathBuf, tokio::task::JoinHandle<()>) {
        let socket_path =
            std::env::temp_dir().join(format!("fb-{name}-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&socket_path);
        let listener = bind_bridge_server(socket_path.clone())
            .await
            .expect("the bridge should bind its socket");
        let server = tokio::spawn(async move {
            let _ = serve_bridge_server(
                listener,
                Arc::new(UndispatchedHost),
                Arc::new(SessionStore::new(Duration::from_secs(60))),
                Arc::new(InteractionStore::default()),
                Arc::new(facets_runtime::RuntimeDiagnosticsRecorder::default()),
            )
            .await;
        });
        (socket_path, server)
    }

    #[tokio::test]
    async fn a_request_too_large_for_the_bridge_is_answered_with_a_typed_failure() {
        let (socket_path, server) = serve_undispatched("request").await;
        let mut stream = tokio::net::UnixStream::connect(&socket_path)
            .await
            .expect("the bridge should accept the connection");
        stream.write_all(&2_u32.to_be_bytes()).await.unwrap();
        stream
            .write_all(
                &((crate::transport::framing::BRIDGE_MAX_REQUEST_BODY_BYTES + 1) as u32)
                    .to_be_bytes(),
            )
            .await
            .unwrap();
        let frame = read_frame(
            &mut stream,
            crate::transport::framing::BRIDGE_MAX_REPLY_BODY_BYTES,
        )
        .await
        .expect("the host must answer before closing with a bridge frame");
        assert_eq!(frame.envelope["error"]["code"], "payload-too-large");
        server.abort();
        let _ = std::fs::remove_file(socket_path);
    }

    #[test]
    fn socket_path_uses_shared_app_data_rule() {
        assert_eq!(
            socket_path_from_app_data_dir(Path::new("/tmp/facets")),
            PathBuf::from("/tmp/facets/bridge.sock")
        );
    }

    #[test]
    fn default_socket_path_honors_test_override() {
        std::env::set_var("FACETS_BRIDGE_SOCKET", "/tmp/facets-test.sock");
        assert_eq!(
            default_socket_path(),
            Some(PathBuf::from("/tmp/facets-test.sock"))
        );
        std::env::remove_var("FACETS_BRIDGE_SOCKET");
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn default_app_data_dir_uses_production_bundle_identifier() {
        let path = default_app_data_dir().expect("supported platform should have app data path");

        assert_eq!(path.file_name(), Some(std::ffi::OsStr::new("app.facets")));
        assert!(!path
            .to_string_lossy()
            .contains(concat!("app.facets.", "alpha")));
    }
}
