use std::collections::HashSet;
use std::future::Future;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::failure::dispatch_public_failure::host_result_for_dispatch;
use crate::host::bridge_secret_gate::{check_response_dto, is_cli_eligible};
use crate::{
    AuthorizationResult, BridgeAuthorizedSession, HostContext, HostResult, InteractionKind,
    InteractionStore, PublicFailure, PublicFailureCode,
};

pub trait BridgeHostPorts: Send + Sync + 'static {
    fn runtime(&self) -> &facets_runtime::FacetsRuntime;

    fn execute_local_bridge_membership_mutation(
        &self,
        mutation: facets_dispatch::LocalBridgeMembershipMutation,
        authorize_live_authority: impl Fn(&facets_runtime::FacetsRuntime) -> Option<String>
            + Clone
            + Send
            + Sync
            + 'static,
    ) -> impl Future<Output = facets_dispatch::LocalBridgeMembershipOutcome> + Send;

    fn execute_space_deletion(
        &self,
        request: facets_ipc::DeleteSpaceRequestDto,
        expected_authority_fingerprint: Option<String>,
    ) -> impl Future<Output = facets_ipc::SpaceMembershipMutationResultDto> + Send;

    fn execute_account_deletion(
        &self,
        request: facets_ipc::DeleteAccountRequestDto,
        expected_authority_fingerprint: Option<String>,
    ) -> impl Future<Output = facets_ipc::DeleteAccountResponseDto> + Send;

    fn dispatch_capture_apply_via_shell(
        &self,
        request: serde_json::Value,
        authority_fingerprint: String,
    ) -> impl Future<Output = facets_ipc::CaptureSubmitResponseDto> + Send;

    fn publish_local_change(
        &self,
        command: &str,
        response: &serde_json::Value,
    ) -> impl Future<Output = Result<(), &'static str>> + Send;

    fn schedule_interaction(
        &self,
        kind: InteractionKind,
        action: String,
        interactions: &Arc<InteractionStore>,
        cli_grants: &Arc<Mutex<HashSet<CliGrantKey>>>,
    );

    fn record_public_failure(&self, failure: &PublicFailure, command: Option<&str>);
}

pub struct BridgeDispatchHost<P: BridgeHostPorts> {
    pub ports: P,
    pub interactions: Arc<InteractionStore>,
    pub next_interaction_id: AtomicU64,
    pub cli_grants: Arc<Mutex<HashSet<CliGrantKey>>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CliGrantKey {
    authority_fingerprint: String,
    session_id: String,
    uid: u32,
    gid: u32,
    pid: Option<u32>,
    pub executable_path: Option<PathBuf>,
    client_name: String,
    client_version: Option<String>,
    command: String,
    scope: String,
    capabilities: Vec<facets_dispatch::CliGrantCapability>,
}

#[async_trait::async_trait]
impl<P: BridgeHostPorts> HostContext for BridgeDispatchHost<P> {
    async fn dispatch_command(
        &self,
        command: &str,
        payload: serde_json::Value,
        body: Vec<u8>,
        session: &BridgeAuthorizedSession,
    ) -> HostResult {
        if !is_cli_eligible(command) {
            return recorded_host_failure(
                &self.ports,
                Some(command),
                PublicFailureCode::AccessDenied,
                "bridge-command-not-cli-eligible",
            );
        }
        let runtime = self.ports.runtime();
        let authority_fingerprint = runtime.authority().local_bridge_authority_fingerprint();
        let dispatch_authority = match runtime
            .runtime_authority()
            .pin_local_bridge_dispatch_authority(&authority_fingerprint)
        {
            Ok(authority) => authority,
            Err(report) => {
                return host_result_for_dispatch_authority_report(&self.ports, command, report)
            }
        };
        dispatch_authority.scope(async {
        let grant_key = grant_key_for_request(command, &payload, session, &authority_fingerprint);
        let grant_capabilities = grant_key
            .as_ref()
            .map(|key| key.capabilities.clone())
            .unwrap_or_default();
        let cli_grant_present = grant_key
            .as_ref()
            .is_some_and(|key| self.has_cli_grant(key));
        let context = local_bridge_context_for_runtime(
            runtime,
            session,
            cli_grant_present,
            grant_capabilities.clone(),
            authority_fingerprint.clone(),
        );
        let resources = facets_dispatch::HostResources {
            runtime: Some(runtime),
        };
        let request_payload = payload.clone();
        match facets_dispatch::dispatch_with_resources(
            &facets_dispatch::command_registry(),
            command,
            facets_dispatch::DispatchRequest { payload, body },
            &context,
            &resources,
        )
        .await
        {
            facets_dispatch::DispatchResult::Handled(facets_dispatch::DispatchResponse {
                payload,
                body,
            }) => {
                if let Err(error) = check_response_dto(command, &payload) {
                    runtime
                        .runtime_diagnostics_recorder()
                        .record_runtime_local_failure(
                            "bridge-response-gate",
                            facets_runtime::RuntimeDiagnosticStage::BRIDGE_RESPONSE_CHECK,
                            error.diagnostic_class(),
                            false,
                        );
                    return recorded_host_failure(
                        &self.ports,
                        Some(command),
                        PublicFailureCode::InternalError,
                        "bridge-secret-gate-rejected",
                    );
                }
                if let Some(mutation) = facets_dispatch::LocalBridgeMembershipMutation::decode(
                    command,
                    &request_payload,
                    &runtime.runtime_diagnostics_recorder(),
                ) {
                    let cli_grants = Arc::clone(&self.cli_grants);
                    let grant_command = command.to_string();
                    let grant_payload = request_payload.clone();
                    let grant_session = session.clone();
                    let outcome = self
                        .ports
                        .execute_local_bridge_membership_mutation(mutation, move |runtime| {
                            live_cli_grant_authority(
                                &grant_command,
                                &grant_payload,
                                &grant_session,
                                &cli_grants,
                                runtime.authority().local_bridge_authority_fingerprint(),
                            )
                        })
                        .await;
                    let response = match outcome {
                        facets_dispatch::LocalBridgeMembershipOutcome::Executed(response) => {
                            response
                        }
                        facets_dispatch::LocalBridgeMembershipOutcome::CliGrantRequired => {
                            return self.blocked_result(
                                facets_dispatch::DispatchRequirementBlockedState::CliGrantRequired,
                                command,
                                &request_payload,
                                session,
                            );
                        }
                    };
                    let final_payload = match checked_host_executed_payload(
                        &self.ports,
                        command,
                        &response,
                        "spaces-membership-mutation-serialization-failed",
                    ) {
                        Ok(payload) => payload,
                        Err(failure) => return failure,
                    };
                    return HostResult::ok(final_payload);
                }
                if command == facets_dispatch::FACETS_SPACES_DELETE_SPACE {
                    let request = match serde_json::from_value(request_payload) {
                        Ok(request) => request,
                        Err(error) => {
                            runtime.runtime_diagnostics_recorder().record_runtime_local_failure(
                                "bridge-space-delete-request-decode",
                                facets_runtime::RuntimeDiagnosticStage::BRIDGE_RESPONSE_CHECK,
                                facets_runtime::JsonFailureSite::BridgeSpaceDeleteRequestDecodeJson.class(error.classify()),
                                false,
                            );
                            return recorded_host_failure(
                                &self.ports,
                                Some(command),
                                PublicFailureCode::InvalidRequest,
                                "spaces-delete-space-request-invalid",
                            );
                        }
                    };
                    let response = self
                        .ports
                        .execute_space_deletion(
                            request,
                            Some(authority_fingerprint),
                        )
                        .await;
                    return match checked_host_executed_payload(
                        &self.ports,
                        command,
                        &response,
                        "spaces-delete-space-serialization-failed",
                    ) {
                        Ok(payload) => HostResult::ok(payload),
                        Err(failure) => failure,
                    };
                }
                if command == facets_dispatch::FACETS_ACCOUNT_DELETE {
                    let request = match serde_json::from_value(request_payload) {
                        Ok(request) => request,
                        Err(error) => {
                            return recorded_host_failure(
                                &self.ports,
                                Some(command),
                                PublicFailureCode::InvalidRequest,
                                match error.classify() {
                                    serde_json::error::Category::Data => {
                                        "account-delete-request-invalid"
                                    }
                                    serde_json::error::Category::Syntax
                                    | serde_json::error::Category::Eof
                                    | serde_json::error::Category::Io => {
                                        "account-delete-request-unreadable"
                                    }
                                },
                            )
                        }
                    };
                    let response = self
                        .ports
                        .execute_account_deletion(
                            request,
                            Some(authority_fingerprint),
                        )
                        .await;
                    return match checked_host_executed_payload(
                        &self.ports,
                        command,
                        &response,
                        "account-delete-serialization-failed",
                    ) {
                        Ok(payload) => HostResult::ok(payload),
                        Err(failure) => failure,
                    };
                }
                if command == facets_dispatch::FACETS_CAPTURE_APPLY_VIA_SHELL {
                    let dispatch_authority = match runtime
                        .runtime_authority()
                        .pin_local_bridge_dispatch_authority(&authority_fingerprint)
                    {
                        Ok(guard) => guard,
                        Err(report) => {
                            return host_result_for_dispatch_authority_report(
                                &self.ports,
                                command,
                                report,
                            );
                        }
                    };
                    drop(dispatch_authority);
                    let response = self
                        .ports
                        .dispatch_capture_apply_via_shell(
                            request_payload,
                            authority_fingerprint,
                        )
                        .await;
                    return match checked_host_executed_payload(
                        &self.ports,
                        command,
                        &response,
                        "bridge-capture-apply-serialization-failed",
                    ) {
                        Ok(payload) => HostResult::ok(payload),
                        Err(failure) => failure,
                    };
                }
                if command_changes_local_data(&grant_capabilities) {
                    if let Err(reason) = self
                        .ports
                        .publish_local_change(command, &payload)
                        .await
                    {
                        self.ports.runtime().runtime_diagnostics_recorder().record_runtime_local_failure(facets_runtime::RuntimeDiagnosticErrorClass::BRIDGE_LOCAL_CHANGE_REFRESH.as_str(), facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK, match reason { "desktop-runtime-refresh-unavailable" => facets_runtime::RuntimeDiagnosticErrorClass::BRIDGE_LOCAL_CHANGE_REFRESH, _ => facets_runtime::RuntimeDiagnosticErrorClass::BRIDGE_LOCAL_CHANGE_REFRESH_UNEXPECTED_REASON }, false);
                    }
                }
                HostResult::ok_with_body(payload, body)
            }
            facets_dispatch::DispatchResult::Blocked(reason) => {
                self.blocked_result(reason, command, &request_payload, session)
            }
            result => {
                let host_result = host_result_for_dispatch(
                    command, result,
                );
                record_host_result_failure(&self.ports, Some(command), &host_result);
                host_result
            }
        }
        }).await
    }

    fn authorization_hint(
        &self,
        command: &str,
        _session: &BridgeAuthorizedSession,
    ) -> AuthorizationResult {
        if !is_cli_eligible(command) {
            return AuthorizationResult::Denied("bridge-command-not-cli-eligible");
        }
        AuthorizationResult::Allowed
    }
}

impl<P: BridgeHostPorts> BridgeDispatchHost<P> {
    fn has_cli_grant(&self, key: &CliGrantKey) -> bool {
        cli_grants_cover(&self.cli_grants, key)
    }

    fn blocked_result(
        &self,
        reason: facets_dispatch::DispatchRequirementBlockedState,
        command: &str,
        payload: &serde_json::Value,
        session: &BridgeAuthorizedSession,
    ) -> HostResult {
        let (state, kind, action) = match reason {
            facets_dispatch::DispatchRequirementBlockedState::VaultLocked => (
                crate::BridgeProtocolBlockedState::VaultLocked,
                crate::InteractionKind::Unlock,
                "unlock".to_string(),
            ),
            facets_dispatch::DispatchRequirementBlockedState::SpaceGrantRequired => {
                return HostResult::blocked(crate::BlockedResponse {
                    state: crate::BridgeProtocolBlockedState::HostUiUnavailable,
                    interaction_id: None,
                    retry_after_ms: Some(500),
                });
            }
            facets_dispatch::DispatchRequirementBlockedState::CliGrantRequired => {
                let runtime = self.ports.runtime();
                let authority_fingerprint =
                    runtime.authority().local_bridge_authority_fingerprint();
                let grant_key =
                    grant_key_for_request(command, payload, session, &authority_fingerprint);
                (
                    crate::BridgeProtocolBlockedState::GrantRequired,
                    crate::InteractionKind::Grant,
                    grant_key
                        .as_ref()
                        .map(|key| grant_action_key(&grant_approval_for_request(key)))
                        .unwrap_or_else(|| format!("grant-cli|unknown|{command}")),
                )
            }
        };
        let interaction = self.create_interaction(kind, session.id.clone(), action);
        HostResult::blocked(crate::BlockedResponse {
            state,
            interaction_id: Some(interaction.id),
            retry_after_ms: Some(250),
        })
    }

    fn create_interaction(
        &self,
        kind: crate::InteractionKind,
        session_id: String,
        action: String,
    ) -> crate::BridgeInteractionRecord {
        let id = format!(
            "desktop-interaction-{}",
            self.next_interaction_id.fetch_add(1, Ordering::Relaxed)
        );
        let (interaction, should_schedule) = self.interactions.create_or_get_pending_for_action(
            id,
            kind,
            Duration::from_secs(120),
            session_id,
            action.clone(),
        );
        if should_schedule {
            self.ports
                .schedule_interaction(kind, action, &self.interactions, &self.cli_grants);
        }
        interaction
    }
}

fn host_result_for_dispatch_authority_report<P: BridgeHostPorts>(
    ports: &P,
    command: &str,
    report: facets_runtime::RuntimeCommandReport,
) -> HostResult {
    match report.reason {
        Some(facets_runtime::RuntimeDiagnosticErrorClass::CLI_GRANT_STALE) => {
            recorded_host_failure(
                ports,
                Some(command),
                PublicFailureCode::AccessDenied,
                "bridge-cli-grant-stale",
            )
        }
        Some(reason) => {
            ports
                .runtime()
                .runtime_diagnostics_recorder()
                .record_runtime_local_failure(
                    "bridge-runtime-authority",
                    facets_runtime::RuntimeDiagnosticStage::BRIDGE_AUTHORITY_CHECK,
                    reason,
                    false,
                );
            recorded_host_failure(
                ports,
                Some(command),
                PublicFailureCode::HostUnavailable,
                "bridge-runtime-authority-unavailable",
            )
        }
        None => recorded_host_failure(
            ports,
            Some(command),
            PublicFailureCode::HostUnavailable,
            "bridge-runtime-authority-unavailable",
        ),
    }
}

fn checked_host_executed_payload<P: BridgeHostPorts>(
    ports: &P,
    command: &str,
    response: &impl serde::Serialize,
    serialization_failure: &'static str,
) -> Result<serde_json::Value, HostResult> {
    let payload = serde_json::to_value(response).map_err(|error| {
        ports
            .runtime()
            .runtime_diagnostics_recorder()
            .record_runtime_local_failure(
                "bridge-host-response-encode",
                facets_runtime::RuntimeDiagnosticStage::BRIDGE_RESPONSE_CHECK,
                facets_runtime::JsonFailureSite::BridgeHostResponseEncodeJson
                    .class(error.classify()),
                false,
            );
        recorded_host_failure(
            ports,
            Some(command),
            PublicFailureCode::InternalError,
            serialization_failure,
        )
    })?;
    if let Err(error) = check_response_dto(command, &payload) {
        ports
            .runtime()
            .runtime_diagnostics_recorder()
            .record_runtime_local_failure(
                "bridge-response-gate",
                facets_runtime::RuntimeDiagnosticStage::BRIDGE_RESPONSE_CHECK,
                error.diagnostic_class(),
                false,
            );
        return Err(recorded_host_failure(
            ports,
            Some(command),
            PublicFailureCode::InternalError,
            "bridge-secret-gate-rejected",
        ));
    }
    Ok(payload)
}

fn recorded_host_failure<P: BridgeHostPorts>(
    ports: &P,
    command: Option<&str>,
    code: PublicFailureCode,
    diagnostic: &'static str,
) -> HostResult {
    let result = HostResult::failure(code, diagnostic);
    record_host_result_failure(ports, command, &result);
    result
}

fn record_host_result_failure<P: BridgeHostPorts>(
    ports: &P,
    command: Option<&str>,
    result: &HostResult,
) {
    if let Some(failure) = result.public_failure_ref() {
        ports.record_public_failure(failure, command);
    }
}

fn grant_key_for_request(
    command: &str,
    payload: &serde_json::Value,
    session: &BridgeAuthorizedSession,
    authority_fingerprint: &str,
) -> Option<CliGrantKey> {
    let capabilities =
        facets_dispatch::command_cli_grant_capabilities_for_payload(command, payload);
    if capabilities.is_empty() {
        return None;
    }
    Some(CliGrantKey {
        authority_fingerprint: authority_fingerprint.to_string(),
        session_id: session.id.clone(),
        uid: session.peer.uid,
        gid: session.peer.gid,
        pid: session.peer.pid,
        executable_path: session.peer.executable_path.clone(),
        client_name: session.client.name.clone(),
        client_version: session.client.version.clone(),
        command: command.to_string(),
        scope: scope_for_payload(payload),
        capabilities,
    })
}

fn grant_approval_for_request(key: &CliGrantKey) -> CliGrantKey {
    CliGrantKey {
        authority_fingerprint: key.authority_fingerprint.clone(),
        session_id: "any-session".to_string(),
        uid: key.uid,
        gid: key.gid,
        pid: None,
        executable_path: key.executable_path.clone(),
        client_name: key.client_name.clone(),
        client_version: key.client_version.clone(),
        command: "local-cli".to_string(),
        scope: "local-store".to_string(),
        capabilities: key.capabilities.clone(),
    }
}

fn live_cli_grant_authority(
    command: &str,
    payload: &serde_json::Value,
    session: &BridgeAuthorizedSession,
    cli_grants: &Mutex<HashSet<CliGrantKey>>,
    authority_fingerprint: String,
) -> Option<String> {
    grant_key_for_request(command, payload, session, &authority_fingerprint)
        .filter(|key| cli_grants_cover(cli_grants, key))
        .map(|_| authority_fingerprint)
}

fn cli_grants_cover(grants: &Mutex<HashSet<CliGrantKey>>, key: &CliGrantKey) -> bool {
    grants
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .iter()
        .any(|grant| cli_grant_covers(grant, key))
}

fn cli_grant_covers(grant: &CliGrantKey, request: &CliGrantKey) -> bool {
    grant.authority_fingerprint == request.authority_fingerprint
        && grant.uid == request.uid
        && grant.gid == request.gid
        && grant.executable_path == request.executable_path
        && grant.client_name == request.client_name
        && grant.client_version == request.client_version
        && request
            .capabilities
            .iter()
            .all(|capability| grant.capabilities.contains(capability))
}

fn command_changes_local_data(capabilities: &[facets_dispatch::CliGrantCapability]) -> bool {
    capabilities
        .iter()
        .any(|capability| capability.changes_local_data())
}

fn scope_for_payload(payload: &serde_json::Value) -> String {
    let space_id = payload
        .get("spaceId")
        .or_else(|| payload.pointer("/scope/spaceId"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("all-spaces");
    let project_id = payload
        .get("sourceProjectId")
        .or_else(|| payload.get("projectId"))
        .and_then(serde_json::Value::as_str);
    let invite_id = payload
        .get("inviteId")
        .or_else(|| payload.get("invite_id"))
        .and_then(serde_json::Value::as_str);
    match (project_id, invite_id) {
        (Some(project_id), _) => {
            format!("space:{space_id}:project:{project_id}")
        }
        (None, Some(invite_id)) => {
            format!("space:{space_id}:invite:{invite_id}")
        }
        (None, None) => format!("space:{space_id}"),
    }
}

fn escape_action_part(value: &str) -> String {
    value.replace('%', "%25").replace('|', "%7C")
}

fn unescape_action_part(value: &str) -> String {
    value.replace("%7C", "|").replace("%25", "%")
}

fn grant_action_key(key: &CliGrantKey) -> String {
    let executable_path = key
        .executable_path
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    [
        "grant-cli".to_string(),
        escape_action_part(&key.authority_fingerprint),
        escape_action_part(&key.session_id),
        key.uid.to_string(),
        key.gid.to_string(),
        key.pid.map(|pid| pid.to_string()).unwrap_or_default(),
        escape_action_part(&executable_path),
        escape_action_part(&key.client_name),
        escape_action_part(key.client_version.as_deref().unwrap_or_default()),
        escape_action_part(&key.command),
        escape_action_part(&key.scope),
        escape_action_part(&serialize_grant_capabilities(&key.capabilities)),
    ]
    .join("|")
}

fn parse_grant_number(
    value: &str,
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    diagnostic_class: fn(&std::num::IntErrorKind) -> facets_runtime::RuntimeDiagnosticErrorClass,
) -> Option<u32> {
    match value.parse() {
        Ok(value) => Some(value),
        Err(error) => {
            diagnostics.record_runtime_local_failure(
                "bridge-grant-action-parse",
                facets_runtime::RuntimeDiagnosticStage::BRIDGE_AUTHORITY_CHECK,
                diagnostic_class(error.kind()),
                false,
            );
            None
        }
    }
}

pub fn parse_grant_action_key(
    action: &str,
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
) -> Option<CliGrantKey> {
    let mut parts = action.split('|');
    if parts.next()? != "grant-cli" {
        return None;
    }
    let authority_fingerprint = unescape_action_part(parts.next()?);
    let session_id = unescape_action_part(parts.next()?);
    let uid = parse_grant_number(
        parts.next()?,
        diagnostics,
        facets_runtime::RuntimeDiagnosticErrorClass::bridge_grant_uid_parse_int_diagnostic_class,
    )?;
    let gid = parse_grant_number(
        parts.next()?,
        diagnostics,
        facets_runtime::RuntimeDiagnosticErrorClass::bridge_grant_gid_parse_int_diagnostic_class,
    )?;
    let pid = match parts.next()? {
        "" => None,
        value => Some(parse_grant_number(
            value,
            diagnostics,
            facets_runtime::RuntimeDiagnosticErrorClass::bridge_grant_pid_parse_int_diagnostic_class,
        )?),
    };
    let executable_path = match parts.next()? {
        "" => None,
        value => Some(PathBuf::from(unescape_action_part(value))),
    };
    let client_name = unescape_action_part(parts.next()?);
    let client_version = match parts.next()? {
        "" => None,
        value => Some(unescape_action_part(value)),
    };
    let command = unescape_action_part(parts.next()?);
    let scope = unescape_action_part(parts.next()?);
    let capabilities = parse_grant_capabilities(&unescape_action_part(parts.next()?))?;
    if parts.next().is_some() {
        return None;
    }
    Some(CliGrantKey {
        authority_fingerprint,
        session_id,
        uid,
        gid,
        pid,
        executable_path,
        client_name,
        client_version,
        command,
        scope,
        capabilities,
    })
}

fn serialize_grant_capabilities(capabilities: &[facets_dispatch::CliGrantCapability]) -> String {
    capabilities
        .iter()
        .map(grant_capability_token)
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_grant_capabilities(value: &str) -> Option<Vec<facets_dispatch::CliGrantCapability>> {
    if value.is_empty() {
        return None;
    }
    let mut capabilities = Vec::new();
    for token in value.split(',') {
        let capability = parse_grant_capability_token(token)?;
        if !capabilities.contains(&capability) {
            capabilities.push(capability);
        }
    }
    Some(capabilities)
}

fn grant_capability_token(capability: &facets_dispatch::CliGrantCapability) -> &'static str {
    match capability {
        facets_dispatch::CliGrantCapability::Status => "status",
        facets_dispatch::CliGrantCapability::Read => "read",
        facets_dispatch::CliGrantCapability::Documents => "documents",
        facets_dispatch::CliGrantCapability::Write => "write",
        facets_dispatch::CliGrantCapability::Files => "files",
        facets_dispatch::CliGrantCapability::FilesMaterialize => "files-materialize",
        facets_dispatch::CliGrantCapability::FilesDelete => "files-delete",
        facets_dispatch::CliGrantCapability::MembershipAdmin => "membership-admin",
        facets_dispatch::CliGrantCapability::SyncCloud => "sync-cloud",
        facets_dispatch::CliGrantCapability::Admin => "admin",
    }
}

fn parse_grant_capability_token(token: &str) -> Option<facets_dispatch::CliGrantCapability> {
    match token {
        "status" => Some(facets_dispatch::CliGrantCapability::Status),
        "read" => Some(facets_dispatch::CliGrantCapability::Read),
        "documents" => Some(facets_dispatch::CliGrantCapability::Documents),
        "write" => Some(facets_dispatch::CliGrantCapability::Write),
        "files" => Some(facets_dispatch::CliGrantCapability::Files),
        "files-materialize" => Some(facets_dispatch::CliGrantCapability::FilesMaterialize),
        "files-delete" => Some(facets_dispatch::CliGrantCapability::FilesDelete),
        "membership-admin" => Some(facets_dispatch::CliGrantCapability::MembershipAdmin),
        "sync-cloud" => Some(facets_dispatch::CliGrantCapability::SyncCloud),
        "admin" => Some(facets_dispatch::CliGrantCapability::Admin),
        _ => None,
    }
}

pub fn describe_grant_access(key: &CliGrantKey) -> String {
    let labels = key
        .capabilities
        .iter()
        .map(grant_capability_label)
        .collect::<Vec<_>>();
    match labels.as_slice() {
        [] => "CLI access".to_string(),
        [label] => format!("{label} access"),
        [first, second] => format!("{first} and {second} access"),
        _ => {
            let last = labels.last().expect("labels should be non-empty");
            let leading = labels[..labels.len() - 1].join(", ");
            format!("{leading}, and {last} access")
        }
    }
}

pub fn describe_grant_scope(key: &CliGrantKey) -> String {
    if key.scope == "local-store" {
        "this Facets local store".to_string()
    } else {
        key.scope.clone()
    }
}

fn grant_capability_label(capability: &facets_dispatch::CliGrantCapability) -> &'static str {
    match capability {
        facets_dispatch::CliGrantCapability::Status => "status",
        facets_dispatch::CliGrantCapability::Read => "read",
        facets_dispatch::CliGrantCapability::Write => "write",
        facets_dispatch::CliGrantCapability::Files => "files",
        facets_dispatch::CliGrantCapability::FilesMaterialize => "files materialize",
        facets_dispatch::CliGrantCapability::FilesDelete => "files delete",
        facets_dispatch::CliGrantCapability::Documents => "documents",
        facets_dispatch::CliGrantCapability::MembershipAdmin => "membership admin",
        facets_dispatch::CliGrantCapability::SyncCloud => "cloud sync",
        facets_dispatch::CliGrantCapability::Admin => "admin",
    }
}

fn local_bridge_context_for_runtime(
    runtime: &facets_runtime::FacetsRuntime,
    session: &BridgeAuthorizedSession,
    cli_read_granted: bool,
    grant_capabilities: Vec<facets_dispatch::CliGrantCapability>,
    authority_fingerprint: String,
) -> facets_dispatch::RuntimeContext {
    let mut context = facets_dispatch::RuntimeContext::tauri_for_runtime(runtime);
    context.transport = facets_dispatch::DispatchCommandTransport::LocalBridge;
    context.cli_session = Some(facets_dispatch::CliSessionInfo {
        session_id: session.id.clone(),
    });
    context.local_bridge_authority_fingerprint = Some(authority_fingerprint);
    if cli_read_granted {
        let mut capabilities = vec![facets_dispatch::CliGrantCapability::Status];
        for capability in grant_capabilities {
            if !capabilities.contains(&capability) {
                capabilities.push(capability);
            }
        }
        context.cli_grant = Some(facets_dispatch::CliGrantInfo { capabilities });
    }
    context
}

#[cfg(test)]
mod tests {
    use super::*;

    const AUTHORITY_A: &str = "authority-a";
    const AUTHORITY_B: &str = "authority-b";

    fn session(path: &str) -> BridgeAuthorizedSession {
        BridgeAuthorizedSession {
            id: "session-a".to_string(),
            created_at_unix_ms: 1,
            expires_at_unix_ms: 2,
            peer: crate::VerifiedPeerFacts {
                uid: 501,
                gid: 20,
                pid: Some(42),
                executable_path: Some(PathBuf::from(path)),
            },
            client: crate::DeclaredClientInfo {
                name: "facets-cli".to_string(),
                version: Some("0.0.0".to_string()),
            },
        }
    }

    #[test]
    fn membership_authority_after_catch_up_requires_the_grant_to_survive_the_wait() {
        let session = session("/Applications/Facets.app/Contents/MacOS/Facets");
        let payload = serde_json::json!({
            "spaceId": "space-a",
            "memberId": "member-b",
            "clientMutationId": "removal-after-catch-up",
        });
        let command = facets_dispatch::FACETS_SPACES_REMOVE_MEMBER;
        let approved_before_wait = grant_approval_for_request(
            &grant_key_for_request(command, &payload, &session, AUTHORITY_A)
                .expect("member removal should require a grant key"),
        );
        let cases = [
            ("grant still live", true, AUTHORITY_A, Some(AUTHORITY_A)),
            ("grant revoked during the wait", false, AUTHORITY_A, None),
            ("authority changed during the wait", true, AUTHORITY_B, None),
        ];

        for (name, grant_kept, authority_after_wait, expected) in cases {
            let grants = Mutex::new(HashSet::new());
            if grant_kept {
                grants
                    .lock()
                    .expect("grant set should lock")
                    .insert(approved_before_wait.clone());
            }
            assert_eq!(
                live_cli_grant_authority(
                    command,
                    &payload,
                    &session,
                    &grants,
                    authority_after_wait.to_string(),
                )
                .as_deref(),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn cli_grant_key_binds_peer_client_command_scope_and_capability() {
        let list_key = grant_key_for_request(
            facets_dispatch::FACETS_SPACES_READ_MODEL_QUERY,
            &serde_json::json!({}),
            &session("/Applications/Facets.app/Contents/MacOS/Facets"),
            AUTHORITY_A,
        )
        .expect("spaces query should require a read grant key");
        let show_key = grant_key_for_request(
            facets_dispatch::FACETS_SPACES_READ_MODEL_QUERY,
            &serde_json::json!({ "spaceId": "space-a" }),
            &session("/Applications/Facets.app/Contents/MacOS/Facets"),
            AUTHORITY_A,
        )
        .expect("spaces show should require a read grant key");

        assert_ne!(list_key, show_key);
        assert_eq!(list_key.scope, "space:all-spaces");
        assert_eq!(
            show_key.capabilities,
            vec![facets_dispatch::CliGrantCapability::Read]
        );
    }

    #[test]
    fn cli_grant_key_binds_all_command_capabilities() {
        let key = grant_key_for_request(
            facets_dispatch::FACETS_SPACES_INVITE_MEMBER,
            &serde_json::json!({ "spaceId": "space-a" }),
            &session("/Applications/Facets.app/Contents/MacOS/Facets"),
            AUTHORITY_A,
        )
        .expect("membership invite should require a grant key");

        assert_eq!(
            key.capabilities,
            vec![
                facets_dispatch::CliGrantCapability::MembershipAdmin,
                facets_dispatch::CliGrantCapability::SyncCloud,
            ]
        );
        assert_eq!(
            describe_grant_access(&key),
            "membership admin and cloud sync access"
        );
    }

    #[test]
    fn cli_grant_key_adds_cloud_capability_for_cloud_space_create_only() {
        let local_key = grant_key_for_request(
            facets_dispatch::FACETS_SPACES_CREATE_SPACE,
            &serde_json::json!({ "name": "Local" }),
            &session("/Applications/Facets.app/Contents/MacOS/Facets"),
            AUTHORITY_A,
        )
        .expect("local Space create should require a write grant key");
        let cloud_key = grant_key_for_request(
            facets_dispatch::FACETS_SPACES_CREATE_SPACE,
            &serde_json::json!({ "name": "Cloud", "cloud": "enabled" }),
            &session("/Applications/Facets.app/Contents/MacOS/Facets"),
            AUTHORITY_A,
        )
        .expect("cloud Space create should require a write and cloud grant key");

        assert_eq!(
            local_key.capabilities,
            vec![facets_dispatch::CliGrantCapability::Write]
        );
        assert_eq!(
            cloud_key.capabilities,
            vec![
                facets_dispatch::CliGrantCapability::Write,
                facets_dispatch::CliGrantCapability::SyncCloud,
            ]
        );
        assert_ne!(grant_action_key(&local_key), grant_action_key(&cloud_key));
        assert_eq!(
            parse_grant_action_key(
                &grant_action_key(&cloud_key),
                &facets_runtime::RuntimeDiagnosticsRecorder::default()
            ),
            Some(cloud_key.clone())
        );
        assert_eq!(
            describe_grant_access(&cloud_key),
            "write and cloud sync access"
        );
    }

    #[test]
    fn cli_grant_approval_reuses_one_dialog_for_same_verified_cli_capability_set() {
        let read_key = grant_key_for_request(
            facets_dispatch::FACETS_HOME_READ_MODEL_QUERY,
            &serde_json::json!({}),
            &session("/Applications/Facets.app/Contents/MacOS/facets-cli"),
            AUTHORITY_A,
        )
        .expect("home query should require a read grant key");
        let write_key = grant_key_for_request(
            facets_dispatch::FACETS_SUBMIT_CAPTURE,
            &serde_json::json!({ "scope": "home", "text": "task", "kind": "task" }),
            &session("/Applications/Facets.app/Contents/MacOS/facets-cli"),
            AUTHORITY_A,
        )
        .expect("capture submit should require a write grant key");
        let document_write_key = grant_key_for_request(
            facets_dispatch::FACETS_DOCUMENTS_SAVE_DOCUMENT_UPDATE,
            &serde_json::json!({
                "spaceId": "space-a",
                "projectId": "project-a",
                "documentId": "document-a",
                "title": "Doc"
            }),
            &session("/Applications/Facets.app/Contents/MacOS/facets-cli"),
            AUTHORITY_A,
        )
        .expect("document save should require document and write grant keys");

        let approval = grant_approval_for_request(&read_key);

        assert_ne!(grant_action_key(&approval), grant_action_key(&write_key));
        assert!(cli_grant_covers(&approval, &read_key));
        assert!(!cli_grant_covers(&approval, &write_key));
        assert!(!cli_grant_covers(&approval, &document_write_key));

        let write_approval = grant_approval_for_request(&write_key);
        assert!(cli_grant_covers(&write_approval, &write_key));
        assert!(!cli_grant_covers(&write_approval, &document_write_key));

        let document_write_approval = grant_approval_for_request(&document_write_key);
        assert!(cli_grant_covers(
            &document_write_approval,
            &document_write_key
        ));
        assert_eq!(
            grant_action_key(&document_write_approval),
            grant_action_key(&grant_approval_for_request(&document_write_key))
        );
    }

    #[test]
    fn cli_grant_approval_still_binds_runtime_authority_and_executable() {
        let request = grant_key_for_request(
            facets_dispatch::FACETS_HOME_READ_MODEL_QUERY,
            &serde_json::json!({}),
            &session("/Applications/Facets.app/Contents/MacOS/facets-cli"),
            AUTHORITY_A,
        )
        .expect("home query should require a read grant key");
        let approval = grant_approval_for_request(&request);
        let different_authority = grant_key_for_request(
            facets_dispatch::FACETS_HOME_READ_MODEL_QUERY,
            &serde_json::json!({}),
            &session("/Applications/Facets.app/Contents/MacOS/facets-cli"),
            AUTHORITY_B,
        )
        .expect("home query should require a read grant key");
        let different_executable = grant_key_for_request(
            facets_dispatch::FACETS_HOME_READ_MODEL_QUERY,
            &serde_json::json!({}),
            &session("/tmp/facets-cli"),
            AUTHORITY_A,
        )
        .expect("home query should require a read grant key");

        assert!(!cli_grant_covers(&approval, &different_authority));
        assert!(!cli_grant_covers(&approval, &different_executable));
    }

    #[test]
    fn every_cli_write_tells_the_open_window_and_no_read_does() {
        let changes_window = |command: &str| {
            command_changes_local_data(
                &facets_dispatch::command_cli_grant_capabilities_for_payload(
                    command,
                    &serde_json::json!({}),
                ),
            )
        };
        for command in [
            facets_dispatch::FACETS_SPACES_CREATE_SPACE,
            facets_dispatch::FACETS_SPACES_CREATE_PROJECT,
            facets_dispatch::FACETS_SPACES_REORDER_PROJECTS,
            facets_dispatch::FACETS_SPACES_FORGET_SPACE,
            facets_dispatch::FACETS_SPACES_DELETE_SPACE,
            facets_dispatch::FACETS_SPACES_INVITE_MEMBER,
            facets_dispatch::FACETS_SPACES_REMOVE_MEMBER,
            facets_dispatch::FACETS_SPACES_UPDATE_MEMBER_ROLE,
            facets_dispatch::FACETS_SPACES_APPROVE_MEMBER_RETURN,
            facets_dispatch::FACETS_SPACES_ACCEPT_INVITE,
            facets_dispatch::FACETS_SPACE_OPERATIONAL_SURFACE_APPLY_MUTATION,
            facets_dispatch::FACETS_FILES_CREATE_FOLDER,
            facets_dispatch::FACETS_FILES_RENAME_NODE,
            facets_dispatch::FACETS_FILES_MOVE_NODE,
            facets_dispatch::FACETS_FILES_MOVE_NODE_TO_TRASH,
            facets_dispatch::FACETS_FILES_RESTORE_NODE_FROM_TRASH,
            facets_dispatch::FACETS_FILES_REQUEST_PROJECT_FILE_UPLOAD,
            facets_dispatch::FACETS_FILES_ASSOCIATE_FILE_WITH_PROJECT,
            facets_dispatch::FACETS_FILES_REMOVE_FILE_FROM_PROJECT,
            facets_dispatch::FACETS_FILES_DELETE_PERMANENTLY,
            facets_dispatch::FACETS_DOCUMENTS_CREATE_PROJECT_DOCUMENT,
            facets_dispatch::FACETS_DOCUMENTS_SAVE_DOCUMENT_UPDATE,
            facets_dispatch::FACETS_DOCUMENTS_DELETE_PROJECT_DOCUMENT,
            facets_dispatch::FACETS_SHELL_MARK_NOTIFICATION_READ,
            facets_dispatch::FACETS_SHELL_DISMISS_QUICK_THOUGHT,
            facets_dispatch::FACETS_SUBMIT_CAPTURE,
            facets_dispatch::FACETS_CAPTURE_APPLY_VIA_SHELL,
        ] {
            assert!(
                changes_window(command),
                "{command} changes local data but leaves the open window stale"
            );
        }
        for command in [
            facets_dispatch::FACETS_BACKEND_STATUS,
            facets_dispatch::FACETS_ACCOUNT_QUERY_STATUS,
            facets_dispatch::FACETS_SYNC_STATUS,
            facets_dispatch::FACETS_RELAY_STATUS,
            facets_dispatch::FACETS_SHELL_QUERY_PROFILE,
            facets_dispatch::FACETS_HOME_READ_MODEL_QUERY,
            facets_dispatch::FACETS_SPACES_READ_MODEL_QUERY,
            facets_dispatch::FACETS_SPACES_PENDING_INVITES_QUERY,
            facets_dispatch::FACETS_SPACE_OPERATIONAL_SURFACES_LOAD,
            facets_dispatch::FACETS_FILES_QUERY_PROJECT_FILES,
            facets_dispatch::FACETS_FILES_QUERY_SPACE_FILES,
            facets_dispatch::FACETS_FILES_QUERY_TREE,
            facets_dispatch::FACETS_FILES_PREVIEW_DECISION,
            facets_dispatch::FACETS_FILES_PREPARE_DELETE,
            facets_dispatch::FACETS_DOCUMENTS_LIST_PROJECT_DOCUMENTS,
            facets_dispatch::FACETS_DOCUMENTS_GET_PROJECT_DOCUMENT,
        ] {
            assert!(
                !changes_window(command),
                "{command} only reads but would reread the open window"
            );
        }
    }

    #[test]
    fn grant_action_round_trips_without_losing_caller_facts() {
        let key = grant_key_for_request(
            facets_dispatch::FACETS_SPACES_READ_MODEL_QUERY,
            &serde_json::json!({ "spaceId": "space|%a" }),
            &session("/tmp/facets|cli"),
            AUTHORITY_A,
        )
        .expect("spaces query should require a read grant key");
        assert_eq!(
            parse_grant_action_key(
                &grant_action_key(&key),
                &facets_runtime::RuntimeDiagnosticsRecorder::default()
            ),
            Some(key)
        );
    }

    #[test]
    fn cli_grant_key_binds_runtime_authority_fingerprint() {
        let first = grant_key_for_request(
            facets_dispatch::FACETS_SPACES_READ_MODEL_QUERY,
            &serde_json::json!({ "spaceId": "space-a" }),
            &session("/Applications/Facets.app/Contents/MacOS/Facets"),
            AUTHORITY_A,
        )
        .expect("spaces query should require a read grant key");
        let second = grant_key_for_request(
            facets_dispatch::FACETS_SPACES_READ_MODEL_QUERY,
            &serde_json::json!({ "spaceId": "space-a" }),
            &session("/Applications/Facets.app/Contents/MacOS/Facets"),
            AUTHORITY_B,
        )
        .expect("spaces query should require a read grant key");

        assert_ne!(first, second);
        assert_ne!(grant_action_key(&first), grant_action_key(&second));
    }

    #[test]
    fn cli_grant_key_scopes_invite_accept_to_invite_id() {
        let first = grant_key_for_request(
            facets_dispatch::FACETS_SPACES_ACCEPT_INVITE,
            &serde_json::json!({ "inviteId": "invite-a" }),
            &session("/Applications/Facets.app/Contents/MacOS/Facets"),
            AUTHORITY_A,
        )
        .expect("invite accept should require a membership grant key");
        let second = grant_key_for_request(
            facets_dispatch::FACETS_SPACES_ACCEPT_INVITE,
            &serde_json::json!({ "inviteId": "invite-b" }),
            &session("/Applications/Facets.app/Contents/MacOS/Facets"),
            AUTHORITY_A,
        )
        .expect("invite accept should require a membership grant key");

        assert_eq!(first.scope, "space:all-spaces:invite:invite-a");
        assert_ne!(first, second);
    }
}
