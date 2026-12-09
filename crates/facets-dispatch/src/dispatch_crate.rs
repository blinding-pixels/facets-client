#![deny(unreachable_pub)]
#[path = "command_registry.rs"]
mod command_registry;
#[path = "dispatch_error.rs"]
mod error;
#[path = "handler.rs"]
mod handler;
#[path = "local_bridge_membership_mutation.rs"]
mod local_bridge_membership_mutation;
#[path = "local_change_sync_wake.rs"]
mod local_change_sync_wake;
#[path = "registry.rs"]
mod registry;
#[path = "requirements.rs"]
mod requirements;
#[path = "dispatch_transport.rs"]
mod transport;

pub use command_registry::{
    command_cli_grant_capabilities, command_cli_grant_capabilities_for_payload,
    command_cli_grant_capability, command_registry, FACETS_ACCOUNT_DELETE,
    FACETS_ACCOUNT_QUERY_DEVICES, FACETS_ACCOUNT_QUERY_SETTINGS, FACETS_ACCOUNT_QUERY_STATUS,
    FACETS_ACCOUNT_QUERY_STORAGE, FACETS_ACCOUNT_REMOVE_DEVICE, FACETS_ACCOUNT_SET_SETTING,
    FACETS_BACKEND_STATUS, FACETS_BACKUP_QUERY_CLOUD_STATUS, FACETS_CAPTURE_APPLY_VIA_SHELL,
    FACETS_DOCUMENTS_CREATE_PROJECT_DOCUMENT, FACETS_DOCUMENTS_DELETE_PROJECT_DOCUMENT,
    FACETS_DOCUMENTS_GET_PROJECT_DOCUMENT, FACETS_DOCUMENTS_LIST_PROJECT_DOCUMENTS,
    FACETS_DOCUMENTS_SAVE_DOCUMENT_UPDATE, FACETS_FILES_ASSOCIATE_FILE_WITH_PROJECT,
    FACETS_FILES_CREATE_FOLDER, FACETS_FILES_DELETE_PERMANENTLY, FACETS_FILES_MOVE_NODE,
    FACETS_FILES_MOVE_NODE_TO_TRASH, FACETS_FILES_PREPARE_DELETE, FACETS_FILES_PREVIEW_DECISION,
    FACETS_FILES_QUERY_PROJECT_FILES, FACETS_FILES_QUERY_SPACE_FILES, FACETS_FILES_QUERY_TREE,
    FACETS_FILES_REMOVE_FILE_FROM_PROJECT, FACETS_FILES_RENAME_NODE,
    FACETS_FILES_REQUEST_PROJECT_FILE_UPLOAD, FACETS_FILES_RESTORE_NODE_FROM_TRASH,
    FACETS_HOME_READ_MODEL_QUERY, FACETS_RELAY_STATUS, FACETS_RESOLVE_CAPTURE,
    FACETS_SHELL_DISMISS_QUICK_THOUGHT, FACETS_SHELL_MARK_NOTIFICATION_READ,
    FACETS_SHELL_QUERY_PROFILE, FACETS_SPACES_ACCEPT_INVITE, FACETS_SPACES_APPROVE_MEMBER_RETURN,
    FACETS_SPACES_CANCEL_INVITE, FACETS_SPACES_CREATE_PROJECT, FACETS_SPACES_CREATE_SPACE,
    FACETS_SPACES_DELETE_PROJECT, FACETS_SPACES_DELETE_SPACE, FACETS_SPACES_FORGET_SPACE,
    FACETS_SPACES_INVITE_MEMBER, FACETS_SPACES_MEMBER_RETURNS_QUERY,
    FACETS_SPACES_OWN_MEMBER_RETURNS_QUERY, FACETS_SPACES_PENDING_INVITES_QUERY,
    FACETS_SPACES_QUERY_STORAGE, FACETS_SPACES_READ_MODEL_QUERY, FACETS_SPACES_REMOVE_MEMBER,
    FACETS_SPACES_REORDER_PROJECTS, FACETS_SPACES_UPDATE_MEMBER_ROLE, FACETS_SPACE_DETAIL_QUERY,
    FACETS_SPACE_OPERATIONAL_SURFACES_LOAD, FACETS_SPACE_OPERATIONAL_SURFACE_APPLY_MUTATION,
    FACETS_SUBMIT_CAPTURE, FACETS_SYNC_STATUS,
};
#[cfg(test)]
pub(crate) use error::HandlerErrorKind;
pub use error::{DispatchFailureClass, DispatchResult, HandlerError};
pub(crate) use handler::{CommandHandler, HandlerResult};
pub use handler::{DispatchBodyRange, DispatchRequest, DispatchResponse, HostResources};
pub use local_bridge_membership_mutation::{
    execute_local_bridge_membership_mutation, LocalBridgeMembershipMutation,
    LocalBridgeMembershipOutcome,
};
pub use local_change_sync_wake::{
    local_bridge_change_sync_wake, local_created_document_sync_wake, local_document_lane_sync_wake,
    local_document_mutation_sync_wake, local_operational_change_sync_wake, LocalChangeSyncWake,
};
pub(crate) use registry::{CommandEntry, DispatchCommandRegistry};
pub use requirements::{
    evaluate_requirements, CliGrantCapability, CliGrantInfo, CliSessionInfo,
    DispatchRequirementBlockedState, DispatchRequirementEvalResult, RuntimeContext,
};
pub(crate) use requirements::{
    CliGrantRequirement, CommandRequirements, DispatchRequirementDeniedReason, InteractionPolicy,
    SpaceGrantRequirement, VaultRequirement,
};
pub use transport::DispatchCommandTransport;

pub async fn dispatch_with_resources(
    registry: &DispatchCommandRegistry,
    command_name: &str,
    request: DispatchRequest,
    ctx: &RuntimeContext,
    resources: &HostResources<'_>,
) -> DispatchResult {
    let Some(entry) = registry.get(command_name) else {
        return DispatchResult::Denied(DispatchRequirementDeniedReason::UnknownCommand);
    };
    match evaluate_requirements(&entry.requirements, &entry.transports, ctx) {
        DispatchRequirementEvalResult::Allowed
            if !request.body.is_empty() && !entry.handler.accepts_body() =>
        {
            DispatchResult::HandlerError(HandlerError::invalid_request("dispatch-body-unexpected"))
        }
        DispatchRequirementEvalResult::Allowed => {
            match entry.handler.handle(request, ctx, resources).await {
                Ok(response) => DispatchResult::Handled(response),
                Err(error) => {
                    if let (Some(cause), Some(runtime)) = (error.native_cause, resources.runtime) {
                        runtime
                            .runtime_diagnostics_recorder()
                            .record_runtime_local_failure(
                                error.native_diagnostic,
                                facets_runtime::RuntimeDiagnosticStage::DISPATCH_HANDLER,
                                cause,
                                false,
                            );
                    }
                    DispatchResult::HandlerError(error)
                }
            }
        }
        DispatchRequirementEvalResult::Blocked(reason) => DispatchResult::Blocked(reason),
        DispatchRequirementEvalResult::Denied(reason) => DispatchResult::Denied(reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn dispatch_returns_denied_for_unknown_command() {
        let registry = command_registry();
        let result = dispatch_with_resources(
            &registry,
            "facets_missing",
            DispatchRequest::default(),
            &RuntimeContext::tauri(),
            &HostResources::default(),
        )
        .await;

        assert_eq!(
            result,
            DispatchResult::Denied(DispatchRequirementDeniedReason::UnknownCommand)
        );
    }
}
