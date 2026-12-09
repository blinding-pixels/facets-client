use std::sync::Arc;

use crate::{
    CliGrantCapability, CliGrantRequirement, CommandEntry, CommandHandler, CommandRequirements,
    DispatchBodyRange, DispatchCommandRegistry, DispatchCommandTransport, DispatchRequest,
    DispatchResponse, HandlerError, HandlerResult, HostResources, InteractionPolicy,
    RuntimeContext, SpaceGrantRequirement, VaultRequirement,
};

#[cfg(test)]
use crate::HandlerErrorKind;

pub const FACETS_BACKEND_STATUS: &str = "facets_backend_status";
pub const FACETS_ACCOUNT_QUERY_STATUS: &str = "facets_account_query_status";
pub const FACETS_ACCOUNT_QUERY_SETTINGS: &str = "facets_account_query_settings";
pub const FACETS_ACCOUNT_QUERY_DEVICES: &str = "facets_account_query_devices";
pub const FACETS_ACCOUNT_QUERY_STORAGE: &str = "facets_account_query_storage";
pub const FACETS_BACKUP_QUERY_CLOUD_STATUS: &str = "facets_backup_query_cloud_status";
pub const FACETS_ACCOUNT_REMOVE_DEVICE: &str = "facets_account_remove_device";
pub const FACETS_ACCOUNT_SET_SETTING: &str = "facets_account_set_setting";
pub const FACETS_ACCOUNT_DELETE: &str = "facets_account_delete";
pub const FACETS_SYNC_STATUS: &str = "facets_sync_status";
pub const FACETS_RELAY_STATUS: &str = "facets_relay_status";
pub const FACETS_SHELL_QUERY_PROFILE: &str = "facets_shell_query_profile";
pub const FACETS_HOME_READ_MODEL_QUERY: &str = "facets_home_read_model_query";
pub const FACETS_SPACES_READ_MODEL_QUERY: &str = "facets_spaces_read_model_query";
pub const FACETS_SPACE_DETAIL_QUERY: &str = "facets_space_detail_query";
pub const FACETS_SPACES_PENDING_INVITES_QUERY: &str = "facets_spaces_pending_invites_query";
pub const FACETS_SPACES_CREATE_SPACE: &str = "facets_spaces_create_space";
pub const FACETS_SPACES_CREATE_PROJECT: &str = "facets_spaces_create_project";
pub const FACETS_SPACES_REORDER_PROJECTS: &str = "facets_spaces_reorder_projects";
pub const FACETS_SPACES_DELETE_PROJECT: &str = "facets_spaces_delete_project";
pub const FACETS_SPACES_FORGET_SPACE: &str = "facets_spaces_forget_space";
pub const FACETS_SPACES_DELETE_SPACE: &str = "facets_spaces_delete_space";
pub const FACETS_SPACES_INVITE_MEMBER: &str = "facets_spaces_invite_member";
pub const FACETS_SPACES_REMOVE_MEMBER: &str = "facets_spaces_remove_member";
pub const FACETS_SPACES_CANCEL_INVITE: &str = "facets_spaces_cancel_invite";
pub const FACETS_SPACES_UPDATE_MEMBER_ROLE: &str = "facets_spaces_update_member_role";
pub const FACETS_SPACES_ACCEPT_INVITE: &str = "facets_spaces_accept_invite";
pub const FACETS_SPACES_OWN_MEMBER_RETURNS_QUERY: &str = "facets_spaces_own_member_returns_query";
pub const FACETS_SPACES_MEMBER_RETURNS_QUERY: &str = "facets_spaces_member_returns_query";
pub const FACETS_SPACES_QUERY_STORAGE: &str = "facets_spaces_query_storage";
pub const FACETS_SPACES_APPROVE_MEMBER_RETURN: &str = "facets_spaces_approve_member_return";
pub const FACETS_SPACE_OPERATIONAL_SURFACES_LOAD: &str = "facets_space_operational_surfaces_load";
pub const FACETS_SPACE_OPERATIONAL_SURFACE_APPLY_MUTATION: &str =
    "facets_space_operational_surface_apply_mutation";
pub const FACETS_FILES_QUERY_PROJECT_FILES: &str = "facets_files_query_project_files";
pub const FACETS_FILES_QUERY_SPACE_FILES: &str = "facets_files_query_space_files";
pub const FACETS_FILES_QUERY_TREE: &str = "facets_files_query_tree";
pub const FACETS_FILES_CREATE_FOLDER: &str = "facets_files_create_folder";
pub const FACETS_FILES_RENAME_NODE: &str = "facets_files_rename_node";
pub const FACETS_FILES_MOVE_NODE: &str = "facets_files_move_node";
pub const FACETS_FILES_MOVE_NODE_TO_TRASH: &str = "facets_files_move_node_to_trash";
pub const FACETS_FILES_RESTORE_NODE_FROM_TRASH: &str = "facets_files_restore_node_from_trash";
pub const FACETS_FILES_REQUEST_PROJECT_FILE_UPLOAD: &str =
    "facets_files_request_project_file_upload";
pub const FACETS_FILES_PREVIEW_DECISION: &str = "facets_files_preview_decision";
pub const FACETS_FILES_ASSOCIATE_FILE_WITH_PROJECT: &str =
    "facets_files_associate_file_with_project";
pub const FACETS_FILES_REMOVE_FILE_FROM_PROJECT: &str = "facets_files_remove_file_from_project";
pub const FACETS_FILES_PREPARE_DELETE: &str = "facets_files_prepare_delete";
pub const FACETS_FILES_DELETE_PERMANENTLY: &str = "facets_files_delete_permanently";
pub const FACETS_DOCUMENTS_LIST_PROJECT_DOCUMENTS: &str = "facets_documents_list_project_documents";
pub const FACETS_DOCUMENTS_GET_PROJECT_DOCUMENT: &str = "facets_documents_get_project_document";
pub const FACETS_DOCUMENTS_CREATE_PROJECT_DOCUMENT: &str =
    "facets_documents_create_project_document";
pub const FACETS_DOCUMENTS_SAVE_DOCUMENT_UPDATE: &str = "facets_documents_save_document_update";
pub const FACETS_DOCUMENTS_DELETE_PROJECT_DOCUMENT: &str =
    "facets_documents_delete_project_document";
pub const FACETS_SHELL_MARK_NOTIFICATION_READ: &str = "facets_shell_mark_notification_read";
pub const FACETS_SHELL_DISMISS_QUICK_THOUGHT: &str = "facets_shell_dismiss_quick_thought";
pub const FACETS_SUBMIT_CAPTURE: &str = "facets_submit_capture";
pub const FACETS_RESOLVE_CAPTURE: &str = "facets_resolve_capture";
pub const FACETS_CAPTURE_APPLY_VIA_SHELL: &str = "facets_capture_apply_via_shell";

pub fn command_registry() -> DispatchCommandRegistry {
    DispatchCommandRegistry::new(vec![
        backend_status_entry(),
        account_query_status_entry(),
        account_query_settings_entry(),
        account_query_devices_entry(),
        account_query_storage_entry(),
        account_remove_device_entry(),
        account_set_setting_entry(),
        account_delete_entry(),
        sync_status_entry(),
        relay_status_entry(),
        shell_query_profile_entry(),
        home_read_model_query_entry(),
        spaces_read_model_query_entry(),
        read_entry(FACETS_SPACE_DETAIL_QUERY, Arc::new(SpaceDetailQueryHandler)),
        spaces_pending_invites_query_entry(),
        spaces_create_space_entry(),
        spaces_create_project_entry(),
        spaces_reorder_projects_entry(),
        spaces_delete_project_entry(),
        spaces_delete_space_entry(),
        spaces_forget_space_entry(),
        spaces_invite_member_entry(),
        spaces_remove_member_entry(),
        spaces_cancel_invite_entry(),
        spaces_update_member_role_entry(),
        spaces_accept_invite_entry(),
        spaces_own_member_returns_query_entry(),
        spaces_member_returns_query_entry(),
        read_entry(
            FACETS_SPACES_QUERY_STORAGE,
            Arc::new(SpacesQueryStorageHandler),
        ),
        read_entry(
            FACETS_BACKUP_QUERY_CLOUD_STATUS,
            Arc::new(BackupQueryCloudStatusHandler),
        ),
        spaces_approve_member_return_entry(),
        space_operational_surfaces_load_entry(),
        space_operational_surface_apply_mutation_entry(),
        files_query_project_files_entry(),
        files_query_space_files_entry(),
        files_query_tree_entry(),
        files_create_folder_entry(),
        files_rename_node_entry(),
        files_move_node_entry(),
        files_move_node_to_trash_entry(),
        files_restore_node_from_trash_entry(),
        files_request_project_file_upload_entry(),
        files_preview_decision_entry(),
        files_associate_file_with_project_entry(),
        files_remove_file_from_project_entry(),
        files_prepare_delete_entry(),
        files_delete_permanently_entry(),
        documents_list_project_documents_entry(),
        documents_get_project_document_entry(),
        documents_create_project_document_entry(),
        documents_save_document_update_entry(),
        documents_delete_project_document_entry(),
        shell_mark_notification_read_entry(),
        shell_dismiss_quick_thought_entry(),
        submit_capture_entry(),
        resolve_capture_entry(),
        capture_apply_via_shell_entry(),
    ])
    .expect("static command registry should be valid")
}

pub(crate) fn backend_status_entry() -> CommandEntry {
    CommandEntry {
        name: FACETS_BACKEND_STATUS,
        transports: vec![
            DispatchCommandTransport::Tauri,
            DispatchCommandTransport::LocalBridge,
        ],
        requirements: CommandRequirements {
            vault: VaultRequirement::Any,
            space_grant: SpaceGrantRequirement::None,
            cli_grant: CliGrantRequirement::None,
            interaction: InteractionPolicy::FailOnly,
        },
        handler: Arc::new(BackendStatusHandler),
    }
}

pub(crate) fn spaces_read_model_query_entry() -> CommandEntry {
    read_entry(
        FACETS_SPACES_READ_MODEL_QUERY,
        Arc::new(SpacesReadModelQueryHandler),
    )
}

fn status_entry(name: &'static str, handler: Arc<dyn CommandHandler>) -> CommandEntry {
    CommandEntry {
        name,
        transports: vec![
            DispatchCommandTransport::Tauri,
            DispatchCommandTransport::LocalBridge,
        ],
        requirements: CommandRequirements {
            vault: VaultRequirement::Any,
            space_grant: SpaceGrantRequirement::None,
            cli_grant: CliGrantRequirement::None,
            interaction: InteractionPolicy::FailOnly,
        },
        handler,
    }
}

fn read_entry(name: &'static str, handler: Arc<dyn CommandHandler>) -> CommandEntry {
    capability_entry(name, handler, CliGrantCapability::Read)
}

fn capability_entry(
    name: &'static str,
    handler: Arc<dyn CommandHandler>,
    capability: CliGrantCapability,
) -> CommandEntry {
    CommandEntry {
        name,
        transports: vec![
            DispatchCommandTransport::Tauri,
            DispatchCommandTransport::LocalBridge,
        ],
        requirements: CommandRequirements {
            vault: VaultRequirement::Unlocked,
            space_grant: SpaceGrantRequirement::Required,
            cli_grant: CliGrantRequirement::Required(vec![capability]),
            interaction: InteractionPolicy::CanPrompt,
        },
        handler,
    }
}

fn account_wide_membership_entry(
    name: &'static str,
    handler: Arc<dyn CommandHandler>,
) -> CommandEntry {
    let mut entry = multi_capability_entry(
        name,
        handler,
        vec![
            CliGrantCapability::MembershipAdmin,
            CliGrantCapability::SyncCloud,
        ],
    );
    entry.requirements.space_grant = SpaceGrantRequirement::None;
    entry
}

fn multi_capability_entry(
    name: &'static str,
    handler: Arc<dyn CommandHandler>,
    capabilities: Vec<CliGrantCapability>,
) -> CommandEntry {
    CommandEntry {
        name,
        transports: vec![
            DispatchCommandTransport::Tauri,
            DispatchCommandTransport::LocalBridge,
        ],
        requirements: CommandRequirements {
            vault: VaultRequirement::Unlocked,
            space_grant: SpaceGrantRequirement::Required,
            cli_grant: CliGrantRequirement::Required(capabilities),
            interaction: InteractionPolicy::CanPrompt,
        },
        handler,
    }
}

pub fn command_cli_grant_capability(command: &str) -> Option<CliGrantCapability> {
    command_cli_grant_capabilities(command).into_iter().next()
}

pub fn command_cli_grant_capabilities(command: &str) -> Vec<CliGrantCapability> {
    match command {
        FACETS_SHELL_QUERY_PROFILE
        | FACETS_ACCOUNT_QUERY_SETTINGS
        | FACETS_ACCOUNT_QUERY_DEVICES
        | FACETS_ACCOUNT_QUERY_STORAGE
        | FACETS_RESOLVE_CAPTURE
        | FACETS_HOME_READ_MODEL_QUERY
        | FACETS_SPACES_READ_MODEL_QUERY
        | FACETS_SPACE_DETAIL_QUERY
        | FACETS_SPACES_PENDING_INVITES_QUERY
        | FACETS_SPACES_OWN_MEMBER_RETURNS_QUERY
        | FACETS_SPACES_MEMBER_RETURNS_QUERY
        | FACETS_SPACES_QUERY_STORAGE
        | FACETS_BACKUP_QUERY_CLOUD_STATUS
        | FACETS_SPACE_OPERATIONAL_SURFACES_LOAD => vec![CliGrantCapability::Read],
        FACETS_FILES_QUERY_PROJECT_FILES
        | FACETS_FILES_QUERY_SPACE_FILES
        | FACETS_FILES_QUERY_TREE
        | FACETS_FILES_PREVIEW_DECISION
        | FACETS_FILES_PREPARE_DELETE => vec![CliGrantCapability::Files],
        FACETS_FILES_CREATE_FOLDER
        | FACETS_FILES_RENAME_NODE
        | FACETS_FILES_MOVE_NODE
        | FACETS_FILES_MOVE_NODE_TO_TRASH
        | FACETS_FILES_RESTORE_NODE_FROM_TRASH
        | FACETS_FILES_REQUEST_PROJECT_FILE_UPLOAD
        | FACETS_FILES_ASSOCIATE_FILE_WITH_PROJECT
        | FACETS_FILES_REMOVE_FILE_FROM_PROJECT => {
            vec![CliGrantCapability::Files, CliGrantCapability::Write]
        }
        FACETS_FILES_DELETE_PERMANENTLY => {
            vec![CliGrantCapability::Files, CliGrantCapability::FilesDelete]
        }
        FACETS_SPACES_CREATE_SPACE | FACETS_SPACES_FORGET_SPACE => {
            vec![CliGrantCapability::Write]
        }
        FACETS_SPACES_CREATE_PROJECT
        | FACETS_SPACES_REORDER_PROJECTS
        | FACETS_SPACES_DELETE_PROJECT => {
            vec![CliGrantCapability::Write]
        }
        FACETS_SPACES_INVITE_MEMBER | FACETS_SPACES_ACCEPT_INVITE => {
            vec![
                CliGrantCapability::MembershipAdmin,
                CliGrantCapability::SyncCloud,
            ]
        }
        FACETS_ACCOUNT_DELETE
        | FACETS_ACCOUNT_REMOVE_DEVICE
        | FACETS_SPACES_REMOVE_MEMBER
        | FACETS_SPACES_CANCEL_INVITE
        | FACETS_SPACES_UPDATE_MEMBER_ROLE
        | FACETS_SPACES_APPROVE_MEMBER_RETURN
        | FACETS_SPACES_DELETE_SPACE => {
            vec![
                CliGrantCapability::MembershipAdmin,
                CliGrantCapability::SyncCloud,
            ]
        }
        FACETS_DOCUMENTS_LIST_PROJECT_DOCUMENTS | FACETS_DOCUMENTS_GET_PROJECT_DOCUMENT => {
            vec![CliGrantCapability::Documents]
        }
        FACETS_DOCUMENTS_CREATE_PROJECT_DOCUMENT
        | FACETS_DOCUMENTS_SAVE_DOCUMENT_UPDATE
        | FACETS_DOCUMENTS_DELETE_PROJECT_DOCUMENT => {
            vec![CliGrantCapability::Documents, CliGrantCapability::Write]
        }
        FACETS_SHELL_MARK_NOTIFICATION_READ
        | FACETS_ACCOUNT_SET_SETTING
        | FACETS_SHELL_DISMISS_QUICK_THOUGHT
        | FACETS_SUBMIT_CAPTURE
        | FACETS_CAPTURE_APPLY_VIA_SHELL
        | FACETS_SPACE_OPERATIONAL_SURFACE_APPLY_MUTATION => vec![CliGrantCapability::Write],
        _ => Vec::new(),
    }
}

pub fn command_cli_grant_capabilities_for_payload(
    command: &str,
    payload: &serde_json::Value,
) -> Vec<CliGrantCapability> {
    let mut capabilities = command_cli_grant_capabilities(command);
    if command == FACETS_SPACES_CREATE_SPACE
        && payload.get("cloud").and_then(serde_json::Value::as_str) == Some("enabled")
        && !capabilities.contains(&CliGrantCapability::SyncCloud)
    {
        capabilities.push(CliGrantCapability::SyncCloud);
    }
    capabilities
}

pub(crate) fn account_query_status_entry() -> CommandEntry {
    status_entry(
        FACETS_ACCOUNT_QUERY_STATUS,
        Arc::new(AccountQueryStatusHandler),
    )
}

pub(crate) fn account_query_settings_entry() -> CommandEntry {
    read_entry(
        FACETS_ACCOUNT_QUERY_SETTINGS,
        Arc::new(AccountQuerySettingsHandler),
    )
}

pub(crate) fn account_query_devices_entry() -> CommandEntry {
    let mut entry = read_entry(
        FACETS_ACCOUNT_QUERY_DEVICES,
        Arc::new(AccountQueryDevicesHandler),
    );
    entry.requirements.space_grant = SpaceGrantRequirement::None;
    entry
}

pub(crate) fn account_query_storage_entry() -> CommandEntry {
    let mut entry = read_entry(
        FACETS_ACCOUNT_QUERY_STORAGE,
        Arc::new(AccountQueryStorageHandler),
    );
    entry.requirements.space_grant = SpaceGrantRequirement::None;
    entry
}

pub(crate) fn account_remove_device_entry() -> CommandEntry {
    account_wide_membership_entry(
        FACETS_ACCOUNT_REMOVE_DEVICE,
        Arc::new(AccountRemoveDeviceHandler),
    )
}

pub(crate) fn account_set_setting_entry() -> CommandEntry {
    capability_entry(
        FACETS_ACCOUNT_SET_SETTING,
        Arc::new(AccountSetSettingHandler),
        CliGrantCapability::Write,
    )
}

pub(crate) fn account_delete_entry() -> CommandEntry {
    account_wide_membership_entry(FACETS_ACCOUNT_DELETE, Arc::new(AccountDeleteHandler))
}

pub(crate) fn sync_status_entry() -> CommandEntry {
    status_entry(FACETS_SYNC_STATUS, Arc::new(SyncStatusHandler))
}

pub(crate) fn relay_status_entry() -> CommandEntry {
    status_entry(FACETS_RELAY_STATUS, Arc::new(RelayStatusHandler))
}

pub(crate) fn shell_query_profile_entry() -> CommandEntry {
    read_entry(
        FACETS_SHELL_QUERY_PROFILE,
        Arc::new(ShellQueryProfileHandler),
    )
}

pub(crate) fn home_read_model_query_entry() -> CommandEntry {
    read_entry(
        FACETS_HOME_READ_MODEL_QUERY,
        Arc::new(HomeReadModelQueryHandler),
    )
}

pub(crate) fn spaces_pending_invites_query_entry() -> CommandEntry {
    read_entry(
        FACETS_SPACES_PENDING_INVITES_QUERY,
        Arc::new(SpacesPendingInvitesQueryHandler),
    )
}

pub(crate) fn spaces_create_space_entry() -> CommandEntry {
    capability_entry(
        FACETS_SPACES_CREATE_SPACE,
        Arc::new(SpacesCreateSpaceHandler),
        CliGrantCapability::Write,
    )
}

pub(crate) fn spaces_create_project_entry() -> CommandEntry {
    capability_entry(
        FACETS_SPACES_CREATE_PROJECT,
        Arc::new(SpacesCreateProjectHandler),
        CliGrantCapability::Write,
    )
}

pub(crate) fn spaces_reorder_projects_entry() -> CommandEntry {
    capability_entry(
        FACETS_SPACES_REORDER_PROJECTS,
        Arc::new(SpacesReorderProjectsHandler),
        CliGrantCapability::Write,
    )
}

pub(crate) fn spaces_delete_project_entry() -> CommandEntry {
    capability_entry(
        FACETS_SPACES_DELETE_PROJECT,
        Arc::new(SpacesDeleteProjectHandler),
        CliGrantCapability::Write,
    )
}

pub(crate) fn spaces_forget_space_entry() -> CommandEntry {
    let mut entry = capability_entry(
        FACETS_SPACES_FORGET_SPACE,
        Arc::new(SpacesForgetSpaceHandler),
        CliGrantCapability::Write,
    );
    entry.requirements.space_grant = SpaceGrantRequirement::None;
    entry
}

pub(crate) fn spaces_invite_member_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_SPACES_INVITE_MEMBER,
        Arc::new(SpacesInviteMemberHandler),
        vec![
            CliGrantCapability::MembershipAdmin,
            CliGrantCapability::SyncCloud,
        ],
    )
}

pub(crate) fn spaces_remove_member_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_SPACES_REMOVE_MEMBER,
        Arc::new(SpacesRemoveMemberHandler),
        vec![
            CliGrantCapability::MembershipAdmin,
            CliGrantCapability::SyncCloud,
        ],
    )
}

pub(crate) fn spaces_cancel_invite_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_SPACES_CANCEL_INVITE,
        Arc::new(SpacesCancelInviteHandler),
        vec![
            CliGrantCapability::MembershipAdmin,
            CliGrantCapability::SyncCloud,
        ],
    )
}

pub(crate) fn spaces_delete_space_entry() -> CommandEntry {
    account_wide_membership_entry(
        FACETS_SPACES_DELETE_SPACE,
        Arc::new(SpacesDeleteSpaceHandler),
    )
}

pub(crate) fn spaces_update_member_role_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_SPACES_UPDATE_MEMBER_ROLE,
        Arc::new(SpacesUpdateMemberRoleHandler),
        vec![
            CliGrantCapability::MembershipAdmin,
            CliGrantCapability::SyncCloud,
        ],
    )
}

pub(crate) fn spaces_own_member_returns_query_entry() -> CommandEntry {
    read_entry(
        FACETS_SPACES_OWN_MEMBER_RETURNS_QUERY,
        Arc::new(SpacesOwnMemberReturnsQueryHandler),
    )
}

pub(crate) fn spaces_member_returns_query_entry() -> CommandEntry {
    read_entry(
        FACETS_SPACES_MEMBER_RETURNS_QUERY,
        Arc::new(SpacesMemberReturnsQueryHandler),
    )
}

pub(crate) fn spaces_approve_member_return_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_SPACES_APPROVE_MEMBER_RETURN,
        Arc::new(SpacesApproveMemberReturnHandler),
        vec![
            CliGrantCapability::MembershipAdmin,
            CliGrantCapability::SyncCloud,
        ],
    )
}

pub(crate) fn spaces_accept_invite_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_SPACES_ACCEPT_INVITE,
        Arc::new(SpacesAcceptInviteHandler),
        vec![
            CliGrantCapability::MembershipAdmin,
            CliGrantCapability::SyncCloud,
        ],
    )
}

pub(crate) fn files_query_project_files_entry() -> CommandEntry {
    capability_entry(
        FACETS_FILES_QUERY_PROJECT_FILES,
        Arc::new(FilesQueryProjectFilesHandler),
        CliGrantCapability::Files,
    )
}

pub(crate) fn files_query_space_files_entry() -> CommandEntry {
    capability_entry(
        FACETS_FILES_QUERY_SPACE_FILES,
        Arc::new(FilesQuerySpaceFilesHandler),
        CliGrantCapability::Files,
    )
}

pub(crate) fn files_query_tree_entry() -> CommandEntry {
    capability_entry(
        FACETS_FILES_QUERY_TREE,
        Arc::new(FilesQueryTreeHandler),
        CliGrantCapability::Files,
    )
}

pub(crate) fn files_create_folder_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_FILES_CREATE_FOLDER,
        Arc::new(FilesCreateFolderHandler),
        vec![CliGrantCapability::Files, CliGrantCapability::Write],
    )
}

pub(crate) fn files_rename_node_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_FILES_RENAME_NODE,
        Arc::new(FilesRenameNodeHandler),
        vec![CliGrantCapability::Files, CliGrantCapability::Write],
    )
}

pub(crate) fn files_move_node_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_FILES_MOVE_NODE,
        Arc::new(FilesMoveNodeHandler),
        vec![CliGrantCapability::Files, CliGrantCapability::Write],
    )
}

pub(crate) fn files_move_node_to_trash_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_FILES_MOVE_NODE_TO_TRASH,
        Arc::new(FilesMoveNodeToTrashHandler),
        vec![CliGrantCapability::Files, CliGrantCapability::Write],
    )
}

pub(crate) fn files_restore_node_from_trash_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_FILES_RESTORE_NODE_FROM_TRASH,
        Arc::new(FilesRestoreNodeFromTrashHandler),
        vec![CliGrantCapability::Files, CliGrantCapability::Write],
    )
}

pub(crate) fn files_request_project_file_upload_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_FILES_REQUEST_PROJECT_FILE_UPLOAD,
        Arc::new(FilesRequestProjectFileUploadHandler),
        vec![CliGrantCapability::Files, CliGrantCapability::Write],
    )
}

pub(crate) fn files_preview_decision_entry() -> CommandEntry {
    capability_entry(
        FACETS_FILES_PREVIEW_DECISION,
        Arc::new(FilesPreviewDecisionHandler),
        CliGrantCapability::Files,
    )
}

pub(crate) fn files_associate_file_with_project_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_FILES_ASSOCIATE_FILE_WITH_PROJECT,
        Arc::new(FilesAssociateFileWithProjectHandler),
        vec![CliGrantCapability::Files, CliGrantCapability::Write],
    )
}

pub(crate) fn files_remove_file_from_project_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_FILES_REMOVE_FILE_FROM_PROJECT,
        Arc::new(FilesRemoveFileFromProjectHandler),
        vec![CliGrantCapability::Files, CliGrantCapability::Write],
    )
}

pub(crate) fn files_prepare_delete_entry() -> CommandEntry {
    capability_entry(
        FACETS_FILES_PREPARE_DELETE,
        Arc::new(FilesPrepareDeleteHandler),
        CliGrantCapability::Files,
    )
}

pub(crate) fn files_delete_permanently_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_FILES_DELETE_PERMANENTLY,
        Arc::new(FilesDeletePermanentlyHandler),
        vec![CliGrantCapability::Files, CliGrantCapability::FilesDelete],
    )
}

pub(crate) fn documents_list_project_documents_entry() -> CommandEntry {
    capability_entry(
        FACETS_DOCUMENTS_LIST_PROJECT_DOCUMENTS,
        Arc::new(DocumentsListProjectDocumentsHandler),
        CliGrantCapability::Documents,
    )
}

pub(crate) fn documents_get_project_document_entry() -> CommandEntry {
    capability_entry(
        FACETS_DOCUMENTS_GET_PROJECT_DOCUMENT,
        Arc::new(DocumentsGetProjectDocumentHandler),
        CliGrantCapability::Documents,
    )
}

pub(crate) fn documents_create_project_document_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_DOCUMENTS_CREATE_PROJECT_DOCUMENT,
        Arc::new(DocumentsCreateProjectDocumentHandler),
        vec![CliGrantCapability::Documents, CliGrantCapability::Write],
    )
}

pub(crate) fn documents_save_document_update_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_DOCUMENTS_SAVE_DOCUMENT_UPDATE,
        Arc::new(DocumentsSaveDocumentUpdateHandler),
        vec![CliGrantCapability::Documents, CliGrantCapability::Write],
    )
}

pub(crate) fn documents_delete_project_document_entry() -> CommandEntry {
    multi_capability_entry(
        FACETS_DOCUMENTS_DELETE_PROJECT_DOCUMENT,
        Arc::new(DocumentsDeleteProjectDocumentHandler),
        vec![CliGrantCapability::Documents, CliGrantCapability::Write],
    )
}

pub(crate) fn shell_mark_notification_read_entry() -> CommandEntry {
    capability_entry(
        FACETS_SHELL_MARK_NOTIFICATION_READ,
        Arc::new(ShellMarkNotificationReadHandler),
        CliGrantCapability::Write,
    )
}

pub(crate) fn shell_dismiss_quick_thought_entry() -> CommandEntry {
    capability_entry(
        FACETS_SHELL_DISMISS_QUICK_THOUGHT,
        Arc::new(ShellDismissQuickThoughtHandler),
        CliGrantCapability::Write,
    )
}

pub(crate) fn submit_capture_entry() -> CommandEntry {
    capability_entry(
        FACETS_SUBMIT_CAPTURE,
        Arc::new(CaptureSubmitHandler),
        CliGrantCapability::Write,
    )
}

pub(crate) fn resolve_capture_entry() -> CommandEntry {
    read_entry(FACETS_RESOLVE_CAPTURE, Arc::new(CaptureResolveHandler))
}

pub(crate) fn capture_apply_via_shell_entry() -> CommandEntry {
    capability_entry(
        FACETS_CAPTURE_APPLY_VIA_SHELL,
        Arc::new(CaptureApplyViaShellHandler),
        CliGrantCapability::Write,
    )
}

pub(crate) fn space_operational_surfaces_load_entry() -> CommandEntry {
    read_entry(
        FACETS_SPACE_OPERATIONAL_SURFACES_LOAD,
        Arc::new(SpaceOperationalSurfacesLoadHandler),
    )
}

pub(crate) fn space_operational_surface_apply_mutation_entry() -> CommandEntry {
    capability_entry(
        FACETS_SPACE_OPERATIONAL_SURFACE_APPLY_MUTATION,
        Arc::new(SpaceOperationalSurfaceApplyMutationHandler),
        CliGrantCapability::Write,
    )
}

struct BackendStatusHandler;

#[async_trait::async_trait]
impl CommandHandler for AccountRemoveDeviceHandler {
    async fn handle(
        &self,
        request: DispatchRequest,
        _ctx: &RuntimeContext,
        resources: &HostResources<'_>,
    ) -> HandlerResult {
        let request = decode_request::<facets_ipc::RemoveAccountDeviceRequestDto>(
            request,
            "account-remove-device-request-invalid",
        )?;
        encode_response(
            facets_ipc::ipc_remove_account_device(resources.runtime()?, request).await,
            "account-remove-device-serialization-failed",
        )
    }
}

#[async_trait::async_trait]
impl CommandHandler for BackendStatusHandler {
    async fn handle(
        &self,
        _request: DispatchRequest,
        _ctx: &RuntimeContext,
        resources: &HostResources<'_>,
    ) -> HandlerResult {
        encode_response(
            facets_ipc::status_from_runtime(resources.runtime()?),
            "backend-status-serialization-failed",
        )
    }
}

struct SpacesReadModelQueryHandler;
struct SpaceDetailQueryHandler;

struct AccountQueryStatusHandler;
struct AccountQuerySettingsHandler;
struct AccountQueryDevicesHandler;
struct AccountQueryStorageHandler;
struct AccountRemoveDeviceHandler;
struct AccountSetSettingHandler;
struct AccountDeleteHandler;
struct CaptureResolveHandler;
struct SyncStatusHandler;
struct RelayStatusHandler;
struct ShellQueryProfileHandler;
struct HomeReadModelQueryHandler;
struct SpacesPendingInvitesQueryHandler;
struct SpacesCreateSpaceHandler;
struct SpacesCreateProjectHandler;
struct SpacesReorderProjectsHandler;
struct SpacesDeleteProjectHandler;
struct SpacesForgetSpaceHandler;
struct SpacesInviteMemberHandler;
struct SpacesRemoveMemberHandler;
struct SpacesCancelInviteHandler;
struct SpacesDeleteSpaceHandler;
struct SpacesUpdateMemberRoleHandler;
struct SpacesAcceptInviteHandler;
struct SpacesOwnMemberReturnsQueryHandler;
struct SpacesMemberReturnsQueryHandler;
struct SpacesQueryStorageHandler;
struct BackupQueryCloudStatusHandler;
struct SpacesApproveMemberReturnHandler;
struct SpaceOperationalSurfacesLoadHandler;
struct SpaceOperationalSurfaceApplyMutationHandler;
struct FilesQueryProjectFilesHandler;
struct FilesQuerySpaceFilesHandler;
struct FilesQueryTreeHandler;
struct FilesCreateFolderHandler;
struct FilesRenameNodeHandler;
struct FilesMoveNodeHandler;
struct FilesMoveNodeToTrashHandler;
struct FilesRestoreNodeFromTrashHandler;
struct FilesRequestProjectFileUploadHandler;
struct FilesPreviewDecisionHandler;
struct FilesAssociateFileWithProjectHandler;
struct FilesRemoveFileFromProjectHandler;
struct FilesPrepareDeleteHandler;
struct FilesDeletePermanentlyHandler;
struct DocumentsListProjectDocumentsHandler;
struct DocumentsGetProjectDocumentHandler;
struct DocumentsCreateProjectDocumentHandler;
struct DocumentsSaveDocumentUpdateHandler;
struct DocumentsDeleteProjectDocumentHandler;
struct ShellMarkNotificationReadHandler;
struct ShellDismissQuickThoughtHandler;
struct CaptureSubmitHandler;
struct CaptureApplyViaShellHandler;

#[async_trait::async_trait]
impl CommandHandler for CaptureApplyViaShellHandler {
    async fn handle(
        &self,
        request: DispatchRequest,
        _ctx: &RuntimeContext,
        _resources: &HostResources<'_>,
    ) -> HandlerResult {
        let _request = decode_request::<facets_ipc::CaptureSubmitRequestDto>(
            request,
            "capture-apply-request-invalid",
        )?;
        encode_response(
            facets_ipc::capture_shell_surface_unavailable_response(),
            "capture-apply-serialization-failed",
        )
    }
}

#[async_trait::async_trait]
impl CommandHandler for SpacesReadModelQueryHandler {
    async fn handle(
        &self,
        _request: DispatchRequest,
        _ctx: &RuntimeContext,
        resources: &HostResources<'_>,
    ) -> HandlerResult {
        let response =
            facets_ipc::query_spaces_read_model(resources.runtime()?).map_err(|error| {
                HandlerError::unavailable("spaces-read-model-unavailable")
                    .with_native_cause(error.diagnostic)
            })?;
        encode_response(response, "spaces-read-model-serialization-failed")
    }
}

#[async_trait::async_trait]
impl CommandHandler for SpaceDetailQueryHandler {
    async fn handle(
        &self,
        request: DispatchRequest,
        _ctx: &RuntimeContext,
        resources: &HostResources<'_>,
    ) -> HandlerResult {
        let request = decode_request::<facets_ipc::QuerySpaceDetailRequestDto>(
            request,
            "space-detail-request-invalid",
        )?;
        let response =
            facets_ipc::query_space_detail(resources.runtime()?, request).map_err(|error| {
                HandlerError::unavailable("space-detail-unavailable")
                    .with_native_cause(error.diagnostic)
            })?;
        encode_response(response, "space-detail-serialization-failed")
    }
}

fn decode_request<T: serde::de::DeserializeOwned>(
    request: DispatchRequest,
    reason: &'static str,
) -> Result<T, HandlerError> {
    serde_json::from_value::<T>(request.payload).map_err(|error| {
        HandlerError::invalid_request(reason).with_native_cause(
            facets_runtime::JsonFailureSite::DispatchRequestDecodeJson.class(error.classify()),
        )
    })
}

fn decode_body_request<T: serde::de::DeserializeOwned>(
    request: DispatchRequest,
    body_range: impl FnOnce(&T) -> DispatchBodyRange,
    reason: &'static str,
    body_reason: &'static str,
) -> Result<(T, Vec<u8>), HandlerError> {
    let DispatchRequest { payload, body } = request;
    let decoded = serde_json::from_value::<T>(payload).map_err(|error| {
        HandlerError::invalid_request(reason).with_native_cause(
            facets_runtime::JsonFailureSite::DispatchBodyRequestDecodeJson.class(error.classify()),
        )
    })?;
    let whole_body = DispatchBodyRange {
        body_offset: 0,
        body_length: body.len(),
    };
    if body_range(&decoded) != whole_body {
        return Err(HandlerError::invalid_request(body_reason));
    }
    Ok((decoded, body))
}

fn place_body_bytes(
    response: &mut DispatchResponse,
    pointer: &str,
    bytes: &[u8],
) -> Result<(), HandlerError> {
    let range = DispatchBodyRange::append(&mut response.body, bytes);
    let slot = response
        .payload
        .pointer_mut(pointer)
        .ok_or_else(|| HandlerError::internal("dispatch-body-slot-missing"))?;
    *slot = serde_json::to_value(range).map_err(|error| {
        HandlerError::internal("dispatch-body-range-invalid").with_native_cause(
            facets_runtime::JsonFailureSite::DispatchBodyRangeEncodeJson.class(error.classify()),
        )
    })?;
    Ok(())
}

fn encode_response<T: serde::Serialize>(response: T, reason: &'static str) -> HandlerResult {
    serde_json::to_value(response)
        .map(DispatchResponse::json)
        .map_err(|error| {
            HandlerError::internal(reason).with_native_cause(
                facets_runtime::JsonFailureSite::DispatchResponseEncodeJson.class(error.classify()),
            )
        })
}

fn unavailable_result<T: serde::Serialize>(
    result: Result<T, facets_ipc::OpaqueStoreErrorDto>,
    reason: &'static str,
    serialization_reason: &'static str,
) -> HandlerResult {
    match result {
        Ok(response) => encode_response(response, serialization_reason),
        Err(error) => Err(HandlerError::unavailable(reason).with_native_cause(error.diagnostic)),
    }
}

macro_rules! impl_status_handler {
    ($handler:ident, $call:expr, $reason:literal) => {
        #[async_trait::async_trait]
        impl CommandHandler for $handler {
            async fn handle(
                &self,
                _request: DispatchRequest,
                _ctx: &RuntimeContext,
                resources: &HostResources<'_>,
            ) -> HandlerResult {
                encode_response($call(resources.runtime()?), $reason)
            }
        }
    };
}

macro_rules! impl_request_handler {
    ($handler:ident, $request:ty, $call:expr, $invalid:literal, $serialize:literal) => {
        #[async_trait::async_trait]
        impl CommandHandler for $handler {
            async fn handle(
                &self,
                request: DispatchRequest,
                _ctx: &RuntimeContext,
                resources: &HostResources<'_>,
            ) -> HandlerResult {
                let request = decode_request::<$request>(request, $invalid)?;
                encode_response($call(resources.runtime()?, request), $serialize)
            }
        }
    };
}

macro_rules! impl_result_request_handler {
    ($handler:ident, $request:ty, $call:expr, $invalid:literal, $unavailable:literal) => {
        #[async_trait::async_trait]
        impl CommandHandler for $handler {
            async fn handle(
                &self,
                request: DispatchRequest,
                _ctx: &RuntimeContext,
                resources: &HostResources<'_>,
            ) -> HandlerResult {
                let request = decode_request::<$request>(request, $invalid)?;
                unavailable_result(
                    $call(resources.runtime()?, request),
                    $unavailable,
                    concat!($unavailable, "-serialization-failed"),
                )
            }
        }
    };
}

impl_status_handler!(
    AccountQueryStatusHandler,
    safe_account_status,
    "account-status-serialization-failed"
);
impl_status_handler!(
    BackupQueryCloudStatusHandler,
    facets_ipc::query_cloud_data_backup_status,
    "backup-cloud-status-serialization-failed"
);
impl_request_handler!(
    AccountQuerySettingsHandler,
    facets_ipc::QueryAccountSettingsRequestDto,
    facets_ipc::ipc_query_account_settings,
    "account-settings-request-invalid",
    "account-settings-serialization-failed"
);
impl_request_handler!(
    AccountQueryDevicesHandler,
    facets_ipc::QueryAccountDevicesRequestDto,
    facets_ipc::ipc_query_account_devices,
    "account-devices-request-invalid",
    "account-devices-serialization-failed"
);
impl_request_handler!(
    AccountQueryStorageHandler,
    facets_ipc::QueryAccountStorageRequestDto,
    facets_ipc::ipc_query_account_storage,
    "account-storage-request-invalid",
    "account-storage-serialization-failed"
);
impl_request_handler!(
    CaptureResolveHandler,
    facets_ipc::CaptureResolveRequestDto,
    facets_ipc::resolve_capture,
    "capture-resolve-request-invalid",
    "capture-resolve-serialization-failed"
);
impl_request_handler!(
    AccountSetSettingHandler,
    facets_ipc::SetAccountSettingRequestDto,
    facets_ipc::ipc_set_account_setting,
    "account-set-setting-request-invalid",
    "account-set-setting-serialization-failed"
);
impl_status_handler!(
    SyncStatusHandler,
    facets_ipc::sync_status_from_runtime,
    "sync-status-serialization-failed"
);

#[async_trait::async_trait]
impl CommandHandler for RelayStatusHandler {
    async fn handle(
        &self,
        _request: DispatchRequest,
        _ctx: &RuntimeContext,
        resources: &HostResources<'_>,
    ) -> HandlerResult {
        encode_response(
            facets_ipc::relay_status_from_runtime(resources.runtime()?),
            "relay-status-serialization-failed",
        )
    }
}

impl_result_request_handler!(
    ShellQueryProfileHandler,
    facets_ipc::QueryShellProfileRequestDto,
    facets_ipc::query_shell_profile,
    "shell-profile-request-invalid",
    "shell-profile-unavailable"
);
impl_result_request_handler!(
    HomeReadModelQueryHandler,
    facets_ipc::QueryHomeReadModelRequestDto,
    facets_ipc::query_home_read_model,
    "home-read-model-request-invalid",
    "home-read-model-unavailable"
);
impl_result_request_handler!(
    SpacesOwnMemberReturnsQueryHandler,
    facets_ipc::QueryOwnMemberReturnRequestsRequestDto,
    facets_ipc::ipc_query_own_member_return_requests,
    "spaces-own-member-returns-request-invalid",
    "spaces-own-member-returns-unavailable"
);
impl_result_request_handler!(
    SpacesMemberReturnsQueryHandler,
    facets_ipc::QuerySpaceMemberReturnRequestsRequestDto,
    facets_ipc::ipc_query_space_member_return_requests,
    "spaces-member-returns-request-invalid",
    "spaces-member-returns-unavailable"
);
impl_result_request_handler!(
    SpacesQueryStorageHandler,
    facets_ipc::QuerySpaceStorageRequestDto,
    facets_ipc::query_space_storage,
    "spaces-query-storage-request-invalid",
    "spaces-query-storage-unavailable"
);
impl_result_request_handler!(
    SpacesPendingInvitesQueryHandler,
    facets_ipc::QueryPendingSpaceInvitesRequestDto,
    facets_ipc::query_pending_space_invites,
    "spaces-pending-invites-request-invalid",
    "spaces-pending-invites-unavailable"
);

#[async_trait::async_trait]
impl CommandHandler for SpacesCreateSpaceHandler {
    async fn handle(
        &self,
        request: DispatchRequest,
        ctx: &RuntimeContext,
        resources: &HostResources<'_>,
    ) -> HandlerResult {
        if request
            .payload
            .get("cloud")
            .and_then(serde_json::Value::as_str)
            == Some("enabled")
        {
            if !ctx_has_cli_capability(ctx, CliGrantCapability::SyncCloud) {
                return Ok(DispatchResponse::json(serde_json::json!({
                    "status": "denied",
                    "spaceId": null,
                    "unavailableReason": null,
                    "denialReason": "sync-cloud-grant-required",
                })));
            }
            return Ok(DispatchResponse::json(serde_json::json!({
                "status": "denied",
                "spaceId": null,
                "unavailableReason": null,
                "denialReason": "cloud-space-create-unavailable",
            })));
        }
        let mut request = request;
        if let Some(object) = request.payload.as_object_mut() {
            object.remove("cloud");
        }
        let request = decode_request::<facets_ipc::CreateSpaceRequestDto>(
            request,
            "spaces-create-space-request-invalid",
        )?;
        let response = match (
            ctx.transport == DispatchCommandTransport::LocalBridge,
            ctx.local_bridge_authority_fingerprint.as_deref(),
        ) {
            (true, Some(expected_authority_fingerprint)) => {
                facets_ipc::create_space_for_local_bridge(
                    resources.runtime()?,
                    request,
                    expected_authority_fingerprint,
                )
            }
            _ => facets_ipc::create_space(resources.runtime()?, request),
        };
        encode_response(response, "spaces-create-space-serialization-failed")
    }
}

fn ctx_has_cli_capability(ctx: &RuntimeContext, capability: CliGrantCapability) -> bool {
    ctx.cli_grant
        .as_ref()
        .is_some_and(|grant| grant.capabilities.contains(&capability))
}

impl_request_handler!(
    SpacesCreateProjectHandler,
    facets_ipc::CreateProjectRequestDto,
    facets_ipc::create_project,
    "spaces-create-project-request-invalid",
    "spaces-create-project-serialization-failed"
);
impl_request_handler!(
    SpacesReorderProjectsHandler,
    facets_ipc::ReorderSpaceProjectsRequestDto,
    facets_ipc::reorder_projects,
    "spaces-reorder-projects-request-invalid",
    "spaces-reorder-projects-serialization-failed"
);
impl_request_handler!(
    SpacesDeleteProjectHandler,
    facets_ipc::DeleteProjectRequestDto,
    facets_ipc::delete_project,
    "spaces-delete-project-request-invalid",
    "spaces-delete-project-serialization-failed"
);
impl_request_handler!(
    SpacesForgetSpaceHandler,
    facets_ipc::ForgetSpaceRequestDto,
    facets_ipc::forget_space,
    "spaces-forget-space-request-invalid",
    "spaces-forget-space-serialization-failed"
);
#[async_trait::async_trait]
impl CommandHandler for SpacesInviteMemberHandler {
    async fn handle(
        &self,
        request: DispatchRequest,
        _ctx: &RuntimeContext,
        _resources: &HostResources<'_>,
    ) -> HandlerResult {
        let request = decode_request::<facets_ipc::InviteSpaceMemberRequestDto>(
            request,
            "spaces-invite-member-request-invalid",
        )?;
        host_executed_membership_response(
            request.client_mutation_id,
            "spaces.invite-member",
            "spaces-invite-member-serialization-failed",
        )
    }
}
fn host_executed_membership_response(
    client_mutation_id: String,
    mutation_kind: &'static str,
    serialization_failure: &'static str,
) -> HandlerResult {
    encode_response(
        facets_ipc::sync_service_unavailable_membership_mutation_result(
            client_mutation_id,
            mutation_kind,
        ),
        serialization_failure,
    )
}
#[async_trait::async_trait]
impl CommandHandler for SpacesRemoveMemberHandler {
    async fn handle(
        &self,
        request: DispatchRequest,
        _ctx: &RuntimeContext,
        _resources: &HostResources<'_>,
    ) -> HandlerResult {
        let request = decode_request::<facets_ipc::RemoveSpaceMemberRequestDto>(
            request,
            "spaces-remove-member-request-invalid",
        )?;
        host_executed_membership_response(
            request.client_mutation_id,
            "spaces.remove-member",
            "spaces-remove-member-serialization-failed",
        )
    }
}
impl_request_handler!(
    SpacesCancelInviteHandler,
    facets_ipc::CancelSpaceInviteRequestDto,
    facets_ipc::ipc_cancel_space_invite,
    "spaces-cancel-invite-request-invalid",
    "spaces-cancel-invite-serialization-failed"
);
#[async_trait::async_trait]
impl CommandHandler for SpacesUpdateMemberRoleHandler {
    async fn handle(
        &self,
        request: DispatchRequest,
        _ctx: &RuntimeContext,
        _resources: &HostResources<'_>,
    ) -> HandlerResult {
        let request = decode_request::<facets_ipc::UpdateSpaceMemberRoleRequestDto>(
            request,
            "spaces-update-member-role-request-invalid",
        )?;
        host_executed_membership_response(
            request.client_mutation_id,
            "spaces.update-member-role",
            "spaces-update-member-role-serialization-failed",
        )
    }
}
#[async_trait::async_trait]
impl CommandHandler for SpacesApproveMemberReturnHandler {
    async fn handle(
        &self,
        request: DispatchRequest,
        _ctx: &RuntimeContext,
        _resources: &HostResources<'_>,
    ) -> HandlerResult {
        let request = decode_request::<facets_ipc::ApproveSpaceMemberReturnRequestDto>(
            request,
            "spaces-approve-member-return-request-invalid",
        )?;
        host_executed_membership_response(
            request.client_mutation_id,
            "spaces.approve-member-return",
            "spaces-approve-member-return-serialization-failed",
        )
    }
}
#[async_trait::async_trait]
impl CommandHandler for AccountDeleteHandler {
    async fn handle(
        &self,
        request: DispatchRequest,
        _ctx: &RuntimeContext,
        _resources: &HostResources<'_>,
    ) -> HandlerResult {
        let request = decode_request::<facets_ipc::DeleteAccountRequestDto>(
            request,
            "account-delete-request-invalid",
        )?;
        encode_response(
            facets_ipc::delete_account_unavailable(
                &request,
                facets_ipc::SpaceRefusalReasonDto::NativeUnlockKeyRequired,
            ),
            "account-delete-serialization-failed",
        )
    }
}
#[async_trait::async_trait]
impl CommandHandler for SpacesDeleteSpaceHandler {
    async fn handle(
        &self,
        request: DispatchRequest,
        _ctx: &RuntimeContext,
        _resources: &HostResources<'_>,
    ) -> HandlerResult {
        let request = decode_request::<facets_ipc::DeleteSpaceRequestDto>(
            request,
            "spaces-delete-space-request-invalid",
        )?;
        encode_response(
            facets_ipc::unavailable_space_deletion_result(
                request.client_mutation_id,
                facets_ipc::SpaceRefusalReasonDto::NativeUnlockKeyRequired,
            ),
            "spaces-delete-space-serialization-failed",
        )
    }
}
#[async_trait::async_trait]
impl CommandHandler for SpacesAcceptInviteHandler {
    async fn handle(
        &self,
        request: DispatchRequest,
        ctx: &RuntimeContext,
        resources: &HostResources<'_>,
    ) -> HandlerResult {
        let request = decode_request::<facets_ipc::AcceptSpaceInviteRequestDto>(
            request,
            "spaces-accept-invite-request-invalid",
        )?;
        let response = match (
            ctx.transport == DispatchCommandTransport::LocalBridge,
            ctx.local_bridge_authority_fingerprint.as_deref(),
        ) {
            (true, Some(expected_authority_fingerprint)) => {
                facets_ipc::accept_space_invite_for_local_bridge(
                    resources.runtime()?,
                    request,
                    expected_authority_fingerprint,
                )
            }
            (true, None) => {
                return Err(HandlerError::unavailable(
                    "local-bridge-authority-fingerprint-required",
                ));
            }
            (false, _) => facets_ipc::accept_space_invite(resources.runtime()?, request),
        };
        encode_response(response, "spaces-accept-invite-serialization-failed")
    }
}
impl_request_handler!(
    FilesQueryProjectFilesHandler,
    facets_ipc::QueryProjectFilesRequestDto,
    facets_ipc::query_project_files,
    "files-project-query-request-invalid",
    "files-project-query-serialization-failed"
);
impl_request_handler!(
    SpaceOperationalSurfacesLoadHandler,
    facets_ipc::QuerySpaceOperationalSurfacesRequestDto,
    facets_ipc::load_space_operational_surfaces,
    "space-operational-surfaces-load-request-invalid",
    "space-operational-surfaces-load-serialization-failed"
);

#[async_trait::async_trait]
impl CommandHandler for SpaceOperationalSurfaceApplyMutationHandler {
    async fn handle(
        &self,
        request: DispatchRequest,
        ctx: &RuntimeContext,
        resources: &HostResources<'_>,
    ) -> HandlerResult {
        let request = decode_request::<facets_ipc::ApplySpaceOperationalMutationRequestDto>(
            request,
            "space-operational-surface-apply-request-invalid",
        )?;
        let runtime = resources.runtime()?;
        let response = match (
            ctx.transport == DispatchCommandTransport::LocalBridge,
            ctx.local_bridge_authority_fingerprint.as_deref(),
        ) {
            (true, Some(expected_authority_fingerprint)) => {
                facets_ipc::apply_space_operational_mutation_for_local_bridge(
                    runtime,
                    request,
                    expected_authority_fingerprint,
                )
            }
            (true, None) => {
                return Err(HandlerError::unavailable(
                    "local-bridge-authority-fingerprint-required",
                ));
            }
            (false, _) => facets_ipc::apply_space_operational_mutation(runtime, request),
        };
        encode_response(
            response,
            "space-operational-surface-apply-serialization-failed",
        )
    }
}
impl_request_handler!(
    FilesQuerySpaceFilesHandler,
    facets_ipc::QuerySpaceFilesRequestDto,
    facets_ipc::query_space_files,
    "files-space-query-request-invalid",
    "files-space-query-serialization-failed"
);
impl_request_handler!(
    FilesQueryTreeHandler,
    facets_ipc::QueryFileTreeRequestDto,
    facets_ipc::query_file_tree,
    "files-tree-query-request-invalid",
    "files-tree-query-serialization-failed"
);
impl_request_handler!(
    FilesCreateFolderHandler,
    facets_ipc::CreateFileFolderRequestDto,
    facets_ipc::create_file_folder,
    "files-tree-create-folder-request-invalid",
    "files-tree-create-folder-serialization-failed"
);
impl_request_handler!(
    FilesRenameNodeHandler,
    facets_ipc::RenameFileNodeRequestDto,
    facets_ipc::rename_file_node,
    "files-tree-rename-node-request-invalid",
    "files-tree-rename-node-serialization-failed"
);
impl_request_handler!(
    FilesMoveNodeHandler,
    facets_ipc::MoveFileNodeRequestDto,
    facets_ipc::move_file_node,
    "files-tree-move-node-request-invalid",
    "files-tree-move-node-serialization-failed"
);
impl_request_handler!(
    FilesMoveNodeToTrashHandler,
    facets_ipc::MoveFileNodeToTrashRequestDto,
    facets_ipc::move_file_node_to_trash,
    "files-tree-move-node-to-trash-request-invalid",
    "files-tree-move-node-to-trash-serialization-failed"
);
impl_request_handler!(
    FilesRestoreNodeFromTrashHandler,
    facets_ipc::RestoreFileNodeFromTrashRequestDto,
    facets_ipc::restore_file_node_from_trash,
    "files-tree-restore-node-request-invalid",
    "files-tree-restore-node-serialization-failed"
);
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LocalBridgeProjectUploadRequest {
    space_id: facets_sync::SpaceId,
    source_project_id: String,
    client_mutation_id: String,
    native_path: std::path::PathBuf,
}

#[async_trait::async_trait]
impl CommandHandler for FilesRequestProjectFileUploadHandler {
    async fn handle(
        &self,
        request: DispatchRequest,
        ctx: &RuntimeContext,
        resources: &HostResources<'_>,
    ) -> HandlerResult {
        let response = if ctx.transport == DispatchCommandTransport::LocalBridge {
            let request = decode_request::<LocalBridgeProjectUploadRequest>(
                request,
                "files-project-upload-request-invalid",
            )?;
            let expected = ctx
                .local_bridge_authority_fingerprint
                .as_deref()
                .ok_or_else(|| {
                    HandlerError::unavailable("local-bridge-authority-fingerprint-required")
                })?;
            facets_ipc::request_project_file_upload_from_local_bridge_path(
                resources.runtime()?,
                facets_ipc::RequestProjectFileUploadRequestDto {
                    space_id: request.space_id,
                    source_project_id: request.source_project_id,
                    client_mutation_id: request.client_mutation_id,
                },
                request.native_path,
                expected,
            )
        } else {
            let request = decode_request::<facets_ipc::RequestProjectFileUploadRequestDto>(
                request,
                "files-project-upload-request-invalid",
            )?;
            facets_ipc::request_project_file_upload(resources.runtime()?, request)
        };
        encode_response(response, "files-project-upload-serialization-failed")
    }
}
impl_request_handler!(
    FilesPreviewDecisionHandler,
    facets_ipc::FilesPreviewDecisionRequestDto,
    facets_ipc::preview_decision,
    "files-preview-decision-request-invalid",
    "files-preview-decision-serialization-failed"
);
impl_request_handler!(
    FilesAssociateFileWithProjectHandler,
    facets_ipc::AssociateFileWithProjectRequestDto,
    facets_ipc::associate_file_with_project,
    "files-associate-project-request-invalid",
    "files-associate-project-serialization-failed"
);
impl_request_handler!(
    FilesRemoveFileFromProjectHandler,
    facets_ipc::RemoveFileFromProjectRequestDto,
    facets_ipc::remove_file_from_project,
    "files-remove-project-request-invalid",
    "files-remove-project-serialization-failed"
);
impl_request_handler!(
    FilesPrepareDeleteHandler,
    facets_ipc::PrepareDeleteRequestDto,
    facets_ipc::prepare_delete,
    "files-prepare-delete-request-invalid",
    "files-prepare-delete-serialization-failed"
);
impl_request_handler!(
    FilesDeletePermanentlyHandler,
    facets_ipc::FilesDeleteRequestDto,
    facets_ipc::delete_file,
    "files-delete-permanently-request-invalid",
    "files-delete-permanently-serialization-failed"
);
impl_request_handler!(
    DocumentsListProjectDocumentsHandler,
    facets_ipc::QueryProjectDocumentsRequestDto,
    facets_ipc::list_project_documents,
    "documents-list-request-invalid",
    "documents-list-serialization-failed"
);
#[async_trait::async_trait]
impl CommandHandler for DocumentsGetProjectDocumentHandler {
    async fn handle(
        &self,
        request: DispatchRequest,
        _ctx: &RuntimeContext,
        resources: &HostResources<'_>,
    ) -> HandlerResult {
        let request = decode_request::<facets_ipc::QueryProjectDocumentRequestDto>(
            request,
            "documents-get-request-invalid",
        )?;
        let mut response = facets_ipc::get_project_document(resources.runtime()?, request);
        let state = response
            .document
            .as_mut()
            .and_then(|document| document.state.take());
        let mut response = encode_response(response, "documents-get-serialization-failed")?;
        if let Some(state) = state {
            place_body_bytes(&mut response, "/document/state", &state)?;
        }
        Ok(response)
    }
}
impl_request_handler!(
    DocumentsCreateProjectDocumentHandler,
    facets_ipc::QueryProjectDocumentsRequestDto,
    facets_ipc::create_project_document,
    "documents-create-request-invalid",
    "documents-create-serialization-failed"
);
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LocalBridgeDocumentUpdateRequest {
    space_id: facets_sync::SpaceId,
    source_project_id: String,
    document_id: String,
    client_mutation_id: String,
    update: DispatchBodyRange,
}

#[async_trait::async_trait]
impl CommandHandler for DocumentsSaveDocumentUpdateHandler {
    fn accepts_body(&self) -> bool {
        true
    }

    async fn handle(
        &self,
        request: DispatchRequest,
        _ctx: &RuntimeContext,
        resources: &HostResources<'_>,
    ) -> HandlerResult {
        let (request, update_bytes) = decode_body_request::<LocalBridgeDocumentUpdateRequest>(
            request,
            |request| request.update,
            "documents-save-request-invalid",
            "documents-save-body-range-invalid",
        )?;
        encode_response(
            facets_ipc::save_document_update_bytes(
                resources.runtime()?,
                facets_ipc::ProjectDocumentScopeDto {
                    space_id: request.space_id,
                    source_project_id: request.source_project_id,
                    document_id: request.document_id,
                },
                request.client_mutation_id,
                update_bytes,
            ),
            "documents-save-serialization-failed",
        )
    }
}
impl_request_handler!(
    DocumentsDeleteProjectDocumentHandler,
    facets_ipc::DeleteProjectDocumentRequestDto,
    facets_ipc::delete_project_document,
    "documents-delete-request-invalid",
    "documents-delete-serialization-failed"
);
impl_request_handler!(
    ShellMarkNotificationReadHandler,
    facets_ipc::MarkShellNotificationReadRequestDto,
    facets_ipc::mark_shell_notification_read,
    "shell-mark-notification-read-request-invalid",
    "shell-mark-notification-read-serialization-failed"
);
impl_request_handler!(
    ShellDismissQuickThoughtHandler,
    facets_ipc::DismissShellQuickThoughtRequestDto,
    facets_ipc::dismiss_shell_quick_thought,
    "shell-dismiss-quick-thought-request-invalid",
    "shell-dismiss-quick-thought-serialization-failed"
);
impl_request_handler!(
    CaptureSubmitHandler,
    facets_ipc::CaptureSubmitRequestDto,
    facets_ipc::submit_capture,
    "capture-submit-request-invalid",
    "capture-submit-serialization-failed"
);

fn safe_account_status(runtime: &facets_runtime::FacetsRuntime) -> serde_json::Value {
    let status = facets_ipc::query_account_status(runtime);
    serde_json::json!({
        "localBootstrapState": status.local_bootstrap_state,
        "onboardingComplete": status.onboarding_complete,
        "account": status.account,
        "bindingStatementAvailable": status.binding_statement.is_some(),
        "accountLink": status.account_link,
        "identityAssertion": status.identity_assertion,
        "profile": status.profile,
        "retirementReason": status.retirement_reason,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::{dispatch_with_resources, DispatchResult, RuntimeContext};

    #[tokio::test]
    async fn backend_status_dispatches_through_runtime_resource() {
        let runtime = facets_runtime::FacetsRuntime::unavailable();
        let registry = command_registry();
        let result = dispatch_with_resources(
            &registry,
            FACETS_BACKEND_STATUS,
            DispatchRequest::default(),
            &RuntimeContext::tauri_for_runtime(&runtime),
            &HostResources {
                runtime: Some(&runtime),
                ..Default::default()
            },
        )
        .await;

        let DispatchResult::Handled(DispatchResponse { payload, .. }) = result else {
            panic!("backend status should be handled");
        };
        assert_eq!(payload["backend"], json!("security-engine"));
        assert!(payload.get("localStore").is_some());
    }

    #[tokio::test]
    async fn membership_dispatch_leaves_execution_to_the_host_and_returns_typed_unavailable() {
        let runtime = facets_runtime::FacetsRuntime::unavailable();
        let registry = command_registry();
        for (command, payload, mutation_id) in [
            (
                FACETS_SPACES_REMOVE_MEMBER,
                json!({
                    "spaceId": "space-a",
                    "memberId": "participant-b",
                    "clientMutationId": "remove-without-readiness",
                }),
                "remove-without-readiness",
            ),
            (
                FACETS_SPACES_UPDATE_MEMBER_ROLE,
                json!({
                    "spaceId": "space-a",
                    "memberId": "participant-b",
                    "role": "viewer",
                    "clientMutationId": "role-without-readiness",
                }),
                "role-without-readiness",
            ),
        ] {
            let result = dispatch_with_resources(
                &registry,
                command,
                DispatchRequest::json(payload),
                &RuntimeContext::tauri(),
                &HostResources {
                    runtime: Some(&runtime),
                    ..Default::default()
                },
            )
            .await;
            let DispatchResult::Handled(DispatchResponse {
                payload: response, ..
            }) = result
            else {
                panic!(
                    "membership dispatch must produce the typed product result without executing"
                );
            };
            assert_eq!(response["status"], json!("unavailable"));
            assert_eq!(
                response["unavailableReason"],
                json!("sync-service-unavailable")
            );
            assert_eq!(response["clientMutationId"], json!(mutation_id));
        }
    }

    #[tokio::test]
    async fn relay_status_distinguishes_missing_configuration_from_stopped_service() {
        const CHILD_CASE: &str = "FACETS_DISPATCH_RELAY_STATUS_CASE";
        let expected = match std::env::var(CHILD_CASE).ok().as_deref() {
            Some("unconfigured") => facets_ipc::RelayReadinessStateDto::Unconfigured,
            Some("configured") => facets_ipc::RelayReadinessStateDto::Unavailable,
            Some(case) => panic!("unknown relay status case: {case}"),
            None => {
                let test_name = std::thread::current()
                    .name()
                    .expect("the test thread must identify its production-boundary scenario")
                    .to_owned();
                for (case, relay_url) in [
                    ("unconfigured", ""),
                    ("configured", "https://relay.example.invalid"),
                ] {
                    let output = std::process::Command::new(
                        std::env::current_exe().expect("the test executable must resolve"),
                    )
                    .args(["--exact", &test_name, "--nocapture"])
                    .env(CHILD_CASE, case)
                    .env(facets_sync::FACETS_RELAY_URL_ENV, relay_url)
                    .output()
                    .expect("the isolated relay status scenario must run");
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    assert!(output.status.success(), "{case}: {stdout}\n{stderr}");
                    assert!(
                        stdout.contains("test result: ok. 1 passed;"),
                        "{case}: the isolated scenario must execute: {stdout}"
                    );
                }
                return;
            }
        };
        let runtime = facets_runtime::FacetsRuntime::default();
        let registry = command_registry();
        let result = dispatch_with_resources(
            &registry,
            FACETS_RELAY_STATUS,
            DispatchRequest::default(),
            &RuntimeContext::tauri_for_runtime(&runtime),
            &HostResources {
                runtime: Some(&runtime),
                ..Default::default()
            },
        )
        .await;

        let DispatchResult::Handled(DispatchResponse { payload, .. }) = result else {
            panic!("relay status should be handled");
        };
        assert_eq!(
            payload["state"],
            serde_json::to_value(expected).expect("the public relay state must serialize"),
            "missing configuration and a stopped service need different user-facing states"
        );
    }

    #[tokio::test]
    async fn files_upload_command_dispatches_and_requires_cli_grant_over_local_bridge() {
        let runtime = facets_runtime::FacetsRuntime::default();
        let registry = command_registry();
        let ctx = RuntimeContext::tauri();
        let resources = HostResources {
            runtime: Some(&runtime),
            ..Default::default()
        };

        let upload = dispatch_with_resources(
            &registry,
            FACETS_FILES_REQUEST_PROJECT_FILE_UPLOAD,
            DispatchRequest::json(json!({
                "spaceId": "space-a",
                "sourceProjectId": "project-a",
                "clientMutationId": "upload-command-1"
            })),
            &ctx,
            &resources,
        )
        .await;
        let DispatchResult::Handled(DispatchResponse {
            payload: upload_payload,
            ..
        }) = upload
        else {
            panic!("Files upload command should dispatch through the registry");
        };
        assert_eq!(upload_payload["status"], json!("unavailable"));
        assert_eq!(upload_payload["file"], serde_json::Value::Null);
        assert_eq!(
            upload_payload["mutationKind"],
            json!("files.project.upload")
        );
        let local_bridge_upload = dispatch_with_resources(
            &registry,
            FACETS_FILES_REQUEST_PROJECT_FILE_UPLOAD,
            DispatchRequest::json(json!({
                "spaceId": "space-a",
                "sourceProjectId": "project-a",
                "clientMutationId": "upload-command-bridge-denied"
            })),
            &RuntimeContext::local_bridge(),
            &resources,
        )
        .await;
        assert_eq!(
            local_bridge_upload,
            DispatchResult::Blocked(crate::DispatchRequirementBlockedState::CliGrantRequired),
            "an upload without the Files and Write grant must fail before path ingestion"
        );
    }

    #[test]
    fn registry_excludes_search_until_side_effect_review() {
        let names = command_registry().command_names();
        assert!(names.contains(&FACETS_BACKEND_STATUS));
        assert!(names.contains(&FACETS_SPACES_READ_MODEL_QUERY));
        assert!(!names.contains(&"facets_search_query"));
    }

    #[test]
    fn registry_excludes_secret_bearing_account_commands_from_local_bridge() {
        let names = command_registry().command_names();
        let desktop_only_account_commands = [
            "facets_account_begin_bootstrap",
            "facets_account_create_unlock_key",
            "facets_account_reveal_recovery_phrase",
            "facets_account_save_profile_intent",
            "facets_account_open_sync_link",
            "facets_account_poll_sync_link_outcome",
        ];

        assert!(names.contains(&FACETS_ACCOUNT_QUERY_STATUS));
        for command in desktop_only_account_commands {
            assert!(
                !names.contains(&command),
                "{command} must remain desktop/web IPC only until a CLI-safe host contract exists"
            );
            assert!(
                command_cli_grant_capabilities(command).is_empty(),
                "{command} must not silently gain CLI grant capability"
            );
        }
    }

    #[test]
    fn local_bridge_account_status_preserves_safe_account_link_shape() {
        let runtime = facets_runtime::FacetsRuntime::default();
        let payload = safe_account_status(&runtime);

        assert_eq!(payload["bindingStatementAvailable"], json!(false));
        assert_eq!(
            payload["accountLink"],
            json!({
                "state": "not-linked",
                "unavailableReason": null,
                "linkedAt": null
            })
        );
        assert_eq!(payload["identityAssertion"], json!(null));
        assert!(payload.get("bindingStatement").is_none());
    }

    #[test]
    fn command_registry_preserves_fail_closed_requirements() {
        let registry = command_registry();
        let status = registry
            .get(FACETS_BACKEND_STATUS)
            .expect("backend status command should be registered");
        assert_eq!(status.requirements.vault, VaultRequirement::Any);
        assert_eq!(status.requirements.space_grant, SpaceGrantRequirement::None);
        assert_eq!(status.requirements.cli_grant, CliGrantRequirement::None);
        assert!(status
            .transports
            .contains(&DispatchCommandTransport::LocalBridge));

        let spaces = registry
            .get(FACETS_SPACES_READ_MODEL_QUERY)
            .expect("spaces read-model command should be registered");
        assert_eq!(spaces.requirements.vault, VaultRequirement::Unlocked);
        assert_eq!(
            spaces.requirements.space_grant,
            SpaceGrantRequirement::Required
        );
        assert_eq!(
            spaces.requirements.cli_grant,
            CliGrantRequirement::Required(vec![CliGrantCapability::Read])
        );
        assert_eq!(
            spaces.requirements.interaction,
            InteractionPolicy::CanPrompt
        );
        assert!(spaces
            .transports
            .contains(&DispatchCommandTransport::LocalBridge));

        let create_space = registry
            .get(FACETS_SPACES_CREATE_SPACE)
            .expect("create Space command should be registered");
        assert_eq!(
            create_space.requirements.cli_grant,
            CliGrantRequirement::Required(vec![CliGrantCapability::Write])
        );

        let delete_space = registry.get(FACETS_SPACES_DELETE_SPACE).unwrap();
        assert_eq!(
            delete_space.requirements.space_grant,
            SpaceGrantRequirement::None
        );
        assert_eq!(
            delete_space.requirements.cli_grant,
            CliGrantRequirement::Required(vec![
                CliGrantCapability::MembershipAdmin,
                CliGrantCapability::SyncCloud
            ])
        );
        assert!(delete_space
            .transports
            .contains(&DispatchCommandTransport::LocalBridge));

        let associate_file = registry
            .get(FACETS_FILES_ASSOCIATE_FILE_WITH_PROJECT)
            .expect("file association command should be registered");
        assert_eq!(
            associate_file.requirements.cli_grant,
            CliGrantRequirement::Required(vec![
                CliGrantCapability::Files,
                CliGrantCapability::Write,
            ])
        );

        let query_tree = registry
            .get(FACETS_FILES_QUERY_TREE)
            .expect("file tree query command should be registered");
        assert_eq!(
            query_tree.requirements.cli_grant,
            CliGrantRequirement::Required(vec![CliGrantCapability::Files])
        );
        assert!(query_tree
            .transports
            .contains(&DispatchCommandTransport::LocalBridge));

        for command_name in [
            FACETS_FILES_CREATE_FOLDER,
            FACETS_FILES_RENAME_NODE,
            FACETS_FILES_MOVE_NODE,
            FACETS_FILES_MOVE_NODE_TO_TRASH,
            FACETS_FILES_RESTORE_NODE_FROM_TRASH,
        ] {
            let entry = registry
                .get(command_name)
                .expect("file tree mutation command should be registered");
            assert_eq!(
                entry.requirements.cli_grant,
                CliGrantRequirement::Required(vec![
                    CliGrantCapability::Files,
                    CliGrantCapability::Write,
                ])
            );
            assert!(entry
                .transports
                .contains(&DispatchCommandTransport::LocalBridge));
        }

        assert!(
            registry
                .get("facets_files_materialize")
                .is_none_or(|entry| !entry
                    .transports
                    .contains(&DispatchCommandTransport::LocalBridge)),
            "Tauri-native file materialization must not be LocalBridge reachable"
        );
        assert!(
            command_cli_grant_capabilities("facets_files_materialize").is_empty(),
            "Tauri-native file materialization must not appear CLI eligible"
        );

        let project_upload = registry
            .get(FACETS_FILES_REQUEST_PROJECT_FILE_UPLOAD)
            .expect("file upload command should be registered");
        assert_eq!(
            project_upload.requirements.cli_grant,
            CliGrantRequirement::Required(vec![
                CliGrantCapability::Files,
                CliGrantCapability::Write,
            ])
        );
        assert!(project_upload
            .transports
            .contains(&DispatchCommandTransport::LocalBridge));
        assert_eq!(
            command_cli_grant_capabilities(FACETS_FILES_REQUEST_PROJECT_FILE_UPLOAD),
            vec![CliGrantCapability::Files, CliGrantCapability::Write],
            "the explicit-path CLI adapter must retain both file and write authority"
        );

        let remove_member = registry
            .get(FACETS_SPACES_REMOVE_MEMBER)
            .expect("remove member command should be registered");
        assert_eq!(
            remove_member.requirements.cli_grant,
            CliGrantRequirement::Required(vec![
                CliGrantCapability::MembershipAdmin,
                CliGrantCapability::SyncCloud,
            ])
        );

        let update_member_role = registry
            .get(FACETS_SPACES_UPDATE_MEMBER_ROLE)
            .expect("update member role command should be registered");
        assert_eq!(
            update_member_role.requirements.cli_grant,
            CliGrantRequirement::Required(vec![
                CliGrantCapability::MembershipAdmin,
                CliGrantCapability::SyncCloud,
            ])
        );

        let delete_file = registry
            .get(FACETS_FILES_DELETE_PERMANENTLY)
            .expect("file delete command should be registered");
        assert_eq!(
            delete_file.requirements.cli_grant,
            CliGrantRequirement::Required(vec![
                CliGrantCapability::Files,
                CliGrantCapability::FilesDelete,
            ])
        );

        let document_save = registry
            .get(FACETS_DOCUMENTS_SAVE_DOCUMENT_UPDATE)
            .expect("document save command should be registered");
        assert_eq!(
            document_save.requirements.cli_grant,
            CliGrantRequirement::Required(vec![
                CliGrantCapability::Documents,
                CliGrantCapability::Write,
            ])
        );

        let document_delete = registry
            .get(FACETS_DOCUMENTS_DELETE_PROJECT_DOCUMENT)
            .expect("document delete command should be registered");
        assert_eq!(
            document_delete.requirements.cli_grant,
            CliGrantRequirement::Required(vec![
                CliGrantCapability::Documents,
                CliGrantCapability::Write,
            ])
        );

        let capture_submit = registry
            .get(FACETS_SUBMIT_CAPTURE)
            .expect("capture submit command should be registered");
        assert_eq!(
            capture_submit.requirements.cli_grant,
            CliGrantRequirement::Required(vec![CliGrantCapability::Write])
        );

        let capture_apply = registry
            .get(FACETS_CAPTURE_APPLY_VIA_SHELL)
            .expect("capture apply command should be registered");
        assert_eq!(
            capture_apply.requirements.cli_grant,
            CliGrantRequirement::Required(vec![CliGrantCapability::Write])
        );
    }

    #[test]
    fn space_create_capabilities_add_sync_cloud_only_for_cloud_payloads() {
        assert_eq!(
            command_cli_grant_capabilities_for_payload(
                FACETS_SPACES_CREATE_SPACE,
                &json!({ "name": "Local" })
            ),
            vec![CliGrantCapability::Write]
        );
        assert_eq!(
            command_cli_grant_capabilities_for_payload(
                FACETS_SPACES_CREATE_SPACE,
                &json!({ "name": "Cloud", "cloud": "enabled" })
            ),
            vec![CliGrantCapability::Write, CliGrantCapability::SyncCloud]
        );
    }

    #[tokio::test]
    async fn privileged_bridge_command_without_session_is_denied() {
        let runtime = facets_runtime::FacetsRuntime::unavailable();
        let mut ctx = RuntimeContext::local_bridge();
        ctx.vault_locked = false;
        ctx.space_grant_present = true;
        ctx.cli_session = None;
        ctx.cli_grant = Some(crate::CliGrantInfo {
            capabilities: vec![crate::CliGrantCapability::Read],
        });

        let result = dispatch_with_resources(
            &command_registry(),
            FACETS_SPACES_READ_MODEL_QUERY,
            DispatchRequest::json(json!({})),
            &ctx,
            &HostResources {
                runtime: Some(&runtime),
                ..Default::default()
            },
        )
        .await;

        assert_eq!(
            result,
            DispatchResult::Denied(crate::DispatchRequirementDeniedReason::CliSessionRequired)
        );
    }

    #[tokio::test]
    async fn local_bridge_space_deletion_requires_native_unlock_key() {
        let mut ctx = RuntimeContext::local_bridge();
        ctx.cli_grant = Some(crate::CliGrantInfo {
            capabilities: vec![
                CliGrantCapability::MembershipAdmin,
                CliGrantCapability::SyncCloud,
            ],
        });
        let result = dispatch_with_resources(
            &command_registry(),
            FACETS_SPACES_DELETE_SPACE,
            DispatchRequest::json(
                json!({ "spaceId": "space-a", "clientMutationId": "delete-space-native-only" }),
            ),
            &ctx,
            &HostResources::default(),
        )
        .await;
        let DispatchResult::Handled(DispatchResponse { payload, .. }) = result else {
            panic!("delete Space should return its native unlock key requirement: {result:?}");
        };
        assert_eq!(payload["status"], json!("unavailable"));
        assert_eq!(
            payload["unavailableReason"],
            json!("native-unlock-key-required")
        );
    }

    #[tokio::test]
    async fn local_bridge_membership_commands_fail_closed_outside_the_host_readiness_path() {
        let mut ctx = RuntimeContext::local_bridge();
        ctx.space_grant_present = true;
        ctx.cli_grant = Some(crate::CliGrantInfo {
            capabilities: vec![
                crate::CliGrantCapability::MembershipAdmin,
                crate::CliGrantCapability::SyncCloud,
            ],
        });
        let registry = command_registry();
        let resources = HostResources::default();
        let host_executed = [
            (
                FACETS_SPACES_INVITE_MEMBER,
                "spaces.invite-member",
                json!({
                    "spaceId": "space-a",
                    "email": "member@example.com",
                    "role": "member",
                    "clientMutationId": "mutation-invite",
                }),
            ),
            (
                FACETS_SPACES_REMOVE_MEMBER,
                "spaces.remove-member",
                json!({
                    "spaceId": "space-a",
                    "memberId": "member-a",
                    "clientMutationId": "mutation-remove",
                }),
            ),
            (
                FACETS_SPACES_UPDATE_MEMBER_ROLE,
                "spaces.update-member-role",
                json!({
                    "spaceId": "space-a",
                    "memberId": "member-a",
                    "role": "viewer",
                    "clientMutationId": "mutation-role",
                }),
            ),
        ];

        for (command, mutation_kind, payload) in host_executed {
            let client_mutation_id = payload["clientMutationId"].clone();
            let DispatchResult::Handled(DispatchResponse {
                payload: response, ..
            }) = dispatch_with_resources(
                &registry,
                command,
                DispatchRequest::json(payload),
                &ctx,
                &resources,
            )
            .await
            else {
                panic!("{command}: a registry dispatch must answer without executing");
            };
            assert_eq!(response["status"], "unavailable", "{command}");
            assert_eq!(
                response["unavailableReason"], "sync-service-unavailable",
                "{command}: only the host readiness path may execute a membership mutation"
            );
            assert_eq!(
                response["clientMutationId"], client_mutation_id,
                "{command}"
            );
            assert_eq!(response["mutationKind"], mutation_kind, "{command}");
        }

        let DispatchResult::HandlerError(error) = dispatch_with_resources(
            &registry,
            FACETS_SPACES_ACCEPT_INVITE,
            DispatchRequest::json(json!({ "inviteId": "invite-a" })),
            &ctx,
            &resources,
        )
        .await
        else {
            panic!("bridge invite acceptance must fail closed without fingerprint");
        };
        assert_eq!(error.kind, HandlerErrorKind::Unavailable);
        assert_eq!(
            error.native_diagnostic,
            "local-bridge-authority-fingerprint-required"
        );
    }
}
