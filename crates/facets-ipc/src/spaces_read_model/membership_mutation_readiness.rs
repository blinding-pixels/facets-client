pub trait MembershipMutationHost: Send + Sync + 'static {
    fn runtime(&self) -> &facets_runtime::FacetsRuntime;

    fn publish_local_change(&self);

    fn record_membership_readiness_transition(
        &self,
        stage: facets_runtime::RuntimeDiagnosticStage,
        status: &'static str,
        detail: Option<&'static str>,
    );
}

pub async fn execute_membership_mutation<H: MembershipMutationHost>(
    host: H,
    client_mutation_id: String,
    mutation_kind: &'static str,
    recorded: impl FnOnce(&facets_runtime::FacetsRuntime) -> Option<crate::SpaceMembershipMutationResultDto>
        + Send
        + 'static,
    execute: impl FnOnce(&facets_runtime::FacetsRuntime) -> crate::SpaceMembershipMutationResultDto
        + Send
        + 'static,
) -> crate::SpaceMembershipMutationResultDto {
    let host = std::sync::Arc::new(host);
    let response = execute_membership_work(
        std::sync::Arc::clone(&host),
        client_mutation_id,
        mutation_kind,
        recorded,
        move |runtime| Ok(execute(runtime)),
    )
    .await
    .unwrap_or_else(|response| response);
    publish_membership_work(host.as_ref(), &response);
    response
}

pub async fn execute_invite_mutation<H: MembershipMutationHost>(
    host: H,
    client_mutation_id: String,
    mutation_kind: &'static str,
    recorded: impl FnOnce(&facets_runtime::FacetsRuntime) -> Option<crate::SpaceMembershipMutationResultDto>
        + Send
        + 'static,
    execute: impl FnOnce(&facets_runtime::FacetsRuntime) -> crate::SpaceMembershipMutationResultDto
        + Send
        + 'static,
) -> crate::SpaceMembershipMutationResultDto {
    let host = std::sync::Arc::new(host);
    let response = membership_work(
        std::sync::Arc::clone(&host),
        client_mutation_id,
        mutation_kind,
        recorded,
        MembershipConnection::NotNeeded,
        move |runtime| Ok(execute(runtime)),
    )
    .await
    .unwrap_or_else(|response| response);
    publish_membership_work(host.as_ref(), &response);
    response
}

pub async fn execute_membership_work<H: MembershipMutationHost, T: Send + 'static>(
    host: std::sync::Arc<H>,
    client_mutation_id: String,
    mutation_kind: &'static str,
    recorded: impl FnOnce(&facets_runtime::FacetsRuntime) -> Option<crate::SpaceMembershipMutationResultDto>
        + Send
        + 'static,
    execute: impl FnOnce(&facets_runtime::FacetsRuntime) -> Result<T, crate::SpaceMembershipMutationResultDto>
        + Send
        + 'static,
) -> Result<T, crate::SpaceMembershipMutationResultDto> {
    membership_work(
        host,
        client_mutation_id,
        mutation_kind,
        recorded,
        MembershipConnection::Required,
        execute,
    )
    .await
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MembershipConnection {
    Required,
    NotNeeded,
}

async fn membership_work<H: MembershipMutationHost, T: Send + 'static>(
    host: std::sync::Arc<H>,
    client_mutation_id: String,
    mutation_kind: &'static str,
    recorded: impl FnOnce(&facets_runtime::FacetsRuntime) -> Option<crate::SpaceMembershipMutationResultDto>
        + Send
        + 'static,
    connection: MembershipConnection,
    execute: impl FnOnce(&facets_runtime::FacetsRuntime) -> Result<T, crate::SpaceMembershipMutationResultDto>
        + Send
        + 'static,
) -> Result<T, crate::SpaceMembershipMutationResultDto> {
    H::record_membership_readiness_transition(
        &host,
        facets_runtime::RuntimeDiagnosticStage::GUARDED_MUTATION,
        "started",
        None,
    );
    let refused_client_mutation_id = client_mutation_id.clone();
    membership_work_on_blocking_thread(
        &host,
        client_mutation_id.clone(),
        mutation_kind,
        move |runtime| {
            if let Some(response) = recorded(runtime) {
                return Err(response);
            }
            if connection == MembershipConnection::NotNeeded {
                return Ok(());
            }
            offline_membership_change_refusal(runtime, refused_client_mutation_id, mutation_kind)
        },
    )
    .await??;
    let runtime = host.runtime();
    if connection == MembershipConnection::Required {
        let session = runtime
            .refuse_membership_change_without_cloud_session()
            .await;
        if let Err(error) = session {
            return Err(super::result_mapping::refused_space_mutation_result(
                Some(client_mutation_id),
                mutation_kind,
                crate::errors::space_authority_refusal(runtime, &error),
            ));
        }
    }
    let response =
        membership_work_on_blocking_thread(&host, client_mutation_id, mutation_kind, execute)
            .await?;
    H::record_membership_readiness_transition(
        &host,
        facets_runtime::RuntimeDiagnosticStage::GUARDED_MUTATION,
        "completed",
        None,
    );
    response
}

fn offline_membership_change_refusal(
    runtime: &facets_runtime::FacetsRuntime,
    client_mutation_id: String,
    mutation_kind: &str,
) -> Result<(), crate::SpaceMembershipMutationResultDto> {
    runtime
        .refuse_membership_change_while_offline()
        .map_err(|error| {
            super::result_mapping::refused_space_mutation_result(
                Some(client_mutation_id),
                mutation_kind,
                crate::errors::space_authority_refusal(runtime, &error),
            )
        })
}

async fn membership_work_on_blocking_thread<H: MembershipMutationHost, T: Send + 'static>(
    host: &std::sync::Arc<H>,
    client_mutation_id: String,
    mutation_kind: &'static str,
    work: impl FnOnce(&facets_runtime::FacetsRuntime) -> T + Send + 'static,
) -> Result<T, crate::SpaceMembershipMutationResultDto> {
    let runtime_host = std::sync::Arc::clone(host);
    tokio::task::spawn_blocking(
        facets_runtime::LocalBridgeDispatchAuthority::capture_current(move || {
            work(runtime_host.runtime())
        }),
    )
    .await
    .map_err(|error| {
        host.runtime()
            .runtime_diagnostics_recorder()
            .record_runtime_local_failure(
            "local-bridge-dispatch",
            facets_runtime::RuntimeDiagnosticStage::GUARDED_MUTATION,
            facets_runtime::RuntimeDiagnosticErrorClass::ipc_membership_work_join_diagnostic_class(
                &error,
            ),
            false,
        );
        H::record_membership_readiness_transition(
            host,
            facets_runtime::RuntimeDiagnosticStage::GUARDED_MUTATION,
            "failed",
            None,
        );
        unavailable_membership_host_task_result(client_mutation_id, mutation_kind)
    })
}

pub fn membership_readiness_transition_diagnostic(
    stage: facets_runtime::RuntimeDiagnosticStage,
    status: &'static str,
    detail: Option<&'static str>,
) -> facets_runtime::RuntimeOperationTransitionDiagnostic {
    facets_runtime::RuntimeOperationTransitionDiagnostic {
        operation: "membership-transition",
        stage,
        status,
        scope_kind: "space",
        grant_epoch: None,
        accepted_epoch: None,
        base_epoch: None,
        target_epoch: None,
        relay_head_sequence: None,
        accepted_cursor_sequence: None,
        detail,
    }
}

pub fn publish_membership_work<H: MembershipMutationHost>(
    host: &H,
    response: &crate::SpaceMembershipMutationResultDto,
) {
    if response.requests_sync() {
        host.publish_local_change();
    }
}

fn unavailable_membership_host_task_result(
    client_mutation_id: String,
    mutation_kind: &str,
) -> crate::SpaceMembershipMutationResultDto {
    crate::SpaceMembershipMutationResultDto {
        status: crate::SpaceMembershipMutationStatusDto::Unavailable,
        client_mutation_id: Some(client_mutation_id),
        mutation_kind: Some(mutation_kind.to_string()),
        unavailable_reason: Some(crate::SpaceRefusalReasonDto::Unavailable),
        denial_reason: None,
    }
}
