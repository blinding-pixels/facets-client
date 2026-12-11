use super::{FileAuthorityContext, FilesRuntimeError};
use crate::files::{FilesRuntimeHost, RuntimeFiles};
use crate::FilesFolderLinkV1;
use crate::{
    CreateFileFolderRequest, FileTreeMutationSummary, FileTreeProjection, MoveFileNodeRequest,
    MoveFileNodeToTrashRequest, QueryFileTreeRequest, RenameFileNodeRequest,
    RestoreFileNodeFromTrashRequest,
};
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication;
use facets_store::{ShellMutationRequest, StoreError};
use facets_sync::ReplayAppendOutcome;

use super::super::tree_sync_transport::ReceivedFileSearchRefresh;

use super::super::{
    permanent_delete_projection::PreparedPermanentFileDeleteProjection,
    tree::{
        CommittedFileTreeMutation, FileTreeCommit, FileTreeWriteBasis, PreparedFileTreeMutation,
        PreparedFileTreeOperation, RuntimeTreeMetadata, FILES_TREE_CREATE_FOLDER_MUTATION,
        FILES_TREE_MOVE_NODE_MUTATION, FILES_TREE_RENAME_NODE_MUTATION,
        FILES_TREE_RESTORE_NODE_MUTATION, FILES_TREE_TRASH_NODE_MUTATION,
    },
    tree_manifest_projection::FilesIndexEntryV1,
};

#[derive(Clone)]
enum FileTreeMutationRequest {
    CreateFolder(CreateFileFolderRequest),
    RenameNode(RenameFileNodeRequest),
    MoveNode(MoveFileNodeRequest),
    MoveNodeToTrash(MoveFileNodeToTrashRequest),
    RestoreNode(RestoreFileNodeFromTrashRequest),
}

impl FileTreeMutationRequest {
    fn space_id(&self) -> &facets_sync::SpaceId {
        match self {
            Self::CreateFolder(request) => &request.space_id,
            Self::RenameNode(request) => &request.space_id,
            Self::MoveNode(request) => &request.space_id,
            Self::MoveNodeToTrash(request) => &request.space_id,
            Self::RestoreNode(request) => &request.space_id,
        }
    }

    fn ledger_request(&self) -> Result<ShellMutationRequest, StoreError> {
        Ok(match self {
            Self::CreateFolder(request) => ShellMutationRequest::new(
                facets_store::ShellMutationScope::Space(request.space_id.clone()),
                crate::validate_host_client_mutation_id(&request.client_mutation_id)?,
                FILES_TREE_CREATE_FOLDER_MUTATION,
                serde_json::json!([
                    request.space_id,
                    request.parent_node_id,
                    request.display_name,
                    request.sibling_order_key,
                ]),
            ),
            Self::RenameNode(request) => ShellMutationRequest::new(
                facets_store::ShellMutationScope::Space(request.space_id.clone()),
                crate::validate_host_client_mutation_id(&request.client_mutation_id)?,
                FILES_TREE_RENAME_NODE_MUTATION,
                serde_json::json!([
                    request.space_id,
                    request.node_id,
                    request.display_name,
                    request.sibling_order_key,
                ]),
            ),
            Self::MoveNode(request) => ShellMutationRequest::new(
                facets_store::ShellMutationScope::Space(request.space_id.clone()),
                crate::validate_host_client_mutation_id(&request.client_mutation_id)?,
                FILES_TREE_MOVE_NODE_MUTATION,
                serde_json::json!([
                    request.space_id,
                    request.node_id,
                    request.new_parent_node_id,
                    request.sibling_order_key,
                ]),
            ),
            Self::MoveNodeToTrash(request) => ShellMutationRequest::new(
                facets_store::ShellMutationScope::Space(request.space_id.clone()),
                crate::validate_host_client_mutation_id(&request.client_mutation_id)?,
                FILES_TREE_TRASH_NODE_MUTATION,
                serde_json::json!([request.space_id, request.node_id]),
            ),
            Self::RestoreNode(request) => ShellMutationRequest::new(
                facets_store::ShellMutationScope::Space(request.space_id.clone()),
                crate::validate_host_client_mutation_id(&request.client_mutation_id)?,
                FILES_TREE_RESTORE_NODE_MUTATION,
                serde_json::json!([
                    request.space_id,
                    request.node_id,
                    request.restored_parent_node_id,
                    request.sibling_order_key,
                ]),
            ),
        })
    }

    fn prepare(
        self,
        files: &crate::FilesRuntime,
        context: &FileAuthorityContext,
        ledger_request: ShellMutationRequest,
    ) -> Result<PreparedFileTreeMutation, FilesRuntimeError> {
        match self {
            Self::CreateFolder(request) => {
                files.prepare_create_file_folder_mutation(request, context, ledger_request)
            }
            Self::RenameNode(request) => {
                files.prepare_rename_file_node_mutation(request, context, ledger_request)
            }
            Self::MoveNode(request) => {
                files.prepare_move_file_node_mutation(request, context, ledger_request)
            }
            Self::MoveNodeToTrash(request) => {
                files.prepare_move_file_node_to_trash_mutation(request, context, ledger_request)
            }
            Self::RestoreNode(request) => files.prepare_restore_file_node_from_trash_mutation(
                request,
                context,
                ledger_request,
            ),
        }
    }
}

impl<'a, H: FilesRuntimeHost + ?Sized> RuntimeFiles<'a, H> {
    pub fn query_file_tree(
        &self,
        request: QueryFileTreeRequest,
    ) -> Result<FileTreeProjection, FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        let read_grant = self
            .host
            .current_local_space_read_grant(&request.space_id)
            .map_err(super::super::errors::files_runtime_error_from_local_space_read)?;
        match read_grant.access_kind {
            crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind::ActiveMember => {
                self.ensure_file_tree_sync_stream_ready(&request.space_id)?;
                self.ensure_file_tree_projection(&request.space_id)
            }
            crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind::RemovedMember
            | crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind::ClosedSpace
            | crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind::RevokedDevice => {
                self.files
                    .file_tree_projection(&request.space_id)
            }
        }
    }

    pub fn create_file_folder_mutation(
        &self,
        request: CreateFileFolderRequest,
    ) -> Result<FileTreeMutationSummary, FilesRuntimeError> {
        self.apply_file_tree_mutation_request(FileTreeMutationRequest::CreateFolder(request))
    }

    pub fn rename_file_node_mutation(
        &self,
        request: RenameFileNodeRequest,
    ) -> Result<FileTreeMutationSummary, FilesRuntimeError> {
        self.apply_file_tree_mutation_request(FileTreeMutationRequest::RenameNode(request))
    }

    pub fn move_file_node_mutation(
        &self,
        request: MoveFileNodeRequest,
    ) -> Result<FileTreeMutationSummary, FilesRuntimeError> {
        self.apply_file_tree_mutation_request(FileTreeMutationRequest::MoveNode(request))
    }

    pub fn move_file_node_to_trash_mutation(
        &self,
        request: MoveFileNodeToTrashRequest,
    ) -> Result<FileTreeMutationSummary, FilesRuntimeError> {
        let node_id = request.node_id.clone();
        let scope_id = self
            .host
            .current_file_authority_context_for_space(&request.space_id)?
            .grant()
            .scope_id
            .clone();
        let summary = self
            .apply_file_tree_mutation_request(FileTreeMutationRequest::MoveNodeToTrash(request))?;
        let parents = summary
            .tree
            .nodes
            .iter()
            .map(|node| (node.node_id.clone(), node.parent_node_id.clone()))
            .collect::<std::collections::HashMap<_, _>>();
        let under_trashed_node = |node: &str| {
            let mut current = Some(node.to_owned());
            while let Some(id) = current {
                if id == node_id {
                    return true;
                }
                current = parents.get(&id).cloned().flatten();
            }
            false
        };
        for file_id in summary.tree.nodes.iter().filter_map(|node| {
            node.file_id
                .as_ref()
                .filter(|_| under_trashed_node(&node.node_id))
        }) {
            self.enqueue_file_share_revocation(
                &scope_id,
                facets_store::FileShareRevocationTarget::File(file_id.clone()),
            )?;
        }
        Ok(summary)
    }

    pub fn restore_file_node_from_trash_mutation(
        &self,
        request: RestoreFileNodeFromTrashRequest,
    ) -> Result<FileTreeMutationSummary, FilesRuntimeError> {
        self.apply_file_tree_mutation_request(FileTreeMutationRequest::RestoreNode(request))
    }

    pub(crate) fn ensure_linked_document_folder(
        &self,
        space_id: &facets_sync::SpaceId,
        project_id: &str,
        document_id: &str,
        document_title: &str,
    ) -> Result<String, FilesRuntimeError> {
        let context = self
            .host
            .current_file_authority_context_for_space(space_id)?;
        context.require_publish()?;
        let project_link = FilesFolderLinkV1::Project {
            project_id: project_id.to_string(),
        };
        let document_link = FilesFolderLinkV1::Document {
            project_id: project_id.to_string(),
            document_id: document_id.to_string(),
        };
        let document_node_id = document_link.node_id(space_id);
        let root_node_id = self.files.ensure_file_tree_root_node(space_id)?;
        let project_name = self.files.current_project_name(space_id, project_id)?;
        for (parent_node_id, link, display_name) in [
            (root_node_id, project_link.clone(), project_name),
            (
                project_link.node_id(space_id),
                document_link,
                document_title.to_string(),
            ),
        ] {
            let committed =
                self.files
                    .commit_file_tree_write_on_current_basis(space_id, |basis| {
                        let context = self
                            .host
                            .current_file_authority_context_for_space(space_id)?;
                        self.ensure_file_tree_projection_with_context(space_id, &context)?;
                        match self.files.prepare_linked_folder_mutation(
                            space_id,
                            &parent_node_id,
                            link.clone(),
                            display_name.clone(),
                            &context,
                        )? {
                            Some(mutation) => Ok(
                                match self.commit_file_tree_mutation_on_basis(mutation, basis)? {
                                    FileTreeCommit::Committed(committed) => {
                                        FileTreeCommit::Committed(Some(committed))
                                    }
                                    FileTreeCommit::BasisMoved => FileTreeCommit::BasisMoved,
                                },
                            ),
                            None => Ok(FileTreeCommit::Committed(None)),
                        }
                    })?;
            if let Some(committed) = committed {
                self.complete_committed_file_tree_mutation(committed)?;
            }
        }
        Ok(document_node_id)
    }

    fn apply_file_tree_mutation_request(
        &self,
        request: FileTreeMutationRequest,
    ) -> Result<FileTreeMutationSummary, FilesRuntimeError> {
        let result = self.apply_file_tree_mutation_request_inner(request);
        if let Err(error) = &result {
            super::report_files_failure(
                self,
                crate::RuntimeDiagnosticStage::TREE_MUTATION,
                error.gate_failure(),
            );
        }
        result
    }

    fn apply_file_tree_mutation_request_inner(
        &self,
        request: FileTreeMutationRequest,
    ) -> Result<FileTreeMutationSummary, FilesRuntimeError> {
        let space_id = request.space_id().clone();
        let context = self
            .host
            .current_file_authority_context_for_space(&space_id)?;
        let ledger_request = request.ledger_request()?;
        if let Some(generation) = self.load_replayed_files_mutation_generation(&ledger_request)? {
            let tree = self.ensure_file_tree_projection_with_context(&space_id, &context)?;
            return Ok(FileTreeMutationSummary { generation, tree });
        }

        let committed = self
            .files
            .commit_file_tree_write_on_current_basis(&space_id, |basis| {
                let context = self
                    .host
                    .current_file_authority_context_for_space(&space_id)?;
                self.ensure_file_tree_projection_with_context(&space_id, &context)?;
                let prepared =
                    request
                        .clone()
                        .prepare(self.files, &context, ledger_request.clone())?;
                self.commit_file_tree_mutation_on_basis(prepared, basis)
            })?;
        self.complete_committed_file_tree_mutation(committed)
    }

    fn commit_file_tree_mutation_on_basis(
        &self,
        mut prepared: PreparedFileTreeMutation,
        basis: FileTreeWriteBasis,
    ) -> Result<FileTreeCommit<CommittedFileTreeMutation>, FilesRuntimeError> {
        let prepared_publish = match prepared.operation_for_publish_mut() {
            Some(operation) => Some(self.prepare_file_tree_operation_publish(operation)?),
            None => None,
        };
        let commit_context = self
            .host
            .current_file_authority_context_for_space(prepared.space_id())?;
        self.files
            .commit_file_tree_mutation(prepared, prepared_publish, &commit_context, basis)
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_ensure_file_tree_projection_with_context(
        &self,
        space_id: &facets_sync::SpaceId,
        context: &FileAuthorityContext,
    ) -> Result<FileTreeProjection, FilesRuntimeError> {
        self.ensure_file_tree_projection_with_context(space_id, context)
    }
    fn complete_committed_file_tree_mutation(
        &self,
        committed: CommittedFileTreeMutation,
    ) -> Result<FileTreeMutationSummary, FilesRuntimeError> {
        self.repair_file_tree_projection_or_report_failure(&committed.space_id);
        self.reconcile_space_file_search_rows(&committed.space_id);
        let generation = self.record_applied_files_mutation_after_commit(committed.ledger_entry);
        let tree = self.files.file_tree_projection(&committed.space_id)?;
        Ok(FileTreeMutationSummary { generation, tree })
    }

    pub(super) fn ensure_file_tree_projection(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<FileTreeProjection, FilesRuntimeError> {
        let context = self
            .host
            .current_file_authority_context_for_space(space_id)?;
        self.ensure_file_tree_projection_with_context(space_id, &context)
    }

    fn ensure_file_tree_projection_with_context(
        &self,
        space_id: &facets_sync::SpaceId,
        context: &FileAuthorityContext,
    ) -> Result<FileTreeProjection, FilesRuntimeError> {
        self.ensure_file_tree_sync_stream_ready(space_id)?;
        self.files.repair_file_tree_projection(space_id, context)?;
        self.files.file_tree_projection(space_id)
    }

    pub(super) fn project_files_index_update_into_tree(
        &self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
        client_mutation_id: &str,
        mutation_kind: &str,
        file_index: FilesIndexEntryV1,
        basis: FileTreeWriteBasis,
    ) -> Result<FileTreeCommit<()>, FilesRuntimeError> {
        let context = self
            .host
            .current_file_authority_context_for_space(space_id)?;
        let prepared = self.files.prepare_files_index_tree_update(
            space_id,
            file_id,
            client_mutation_id,
            mutation_kind,
            file_index,
            &context,
        )?;
        self.commit_file_tree_operation_on_basis(space_id, prepared, basis)
    }

    pub(super) fn project_prepared_permanent_file_delete(
        &self,
        prepared: &PreparedPermanentFileDeleteProjection,
    ) -> Result<(), FilesRuntimeError> {
        let Some((space_id, file_id, revision_id, display_name)) = prepared.pending_details()
        else {
            return Ok(());
        };
        let space_id = facets_sync::SpaceId::from(space_id);
        self.files
            .commit_file_tree_write_on_current_basis(&space_id, |basis| {
                let context = self
                    .host
                    .current_file_authority_context_for_space(&space_id)?;
                self.ensure_file_tree_projection_with_context(&space_id, &context)?;
                let root_node_id = self.files.ensure_file_tree_root_node(&space_id)?;
                let trash_node_id = self.files.ensure_file_tree_trash_node(&space_id)?;
                let current = self.files.current_file_tree_file_node_or_manifest_display(
                    &space_id,
                    file_id,
                    display_name,
                    &root_node_id,
                )?;
                let prepared_operation = self.files.prepare_file_tree_operation(
                    &space_id,
                    &format!("permanent-delete:{file_id}:{revision_id}"),
                    "files.tree.file.permanent-delete",
                    &context,
                    &trash_node_id,
                    current.node_id,
                    RuntimeTreeMetadata {
                        kind: facets_store::FileTreeNodeKind::File,
                        display_name: current.display_name,
                        sibling_order_key: current.sibling_order_key,
                        file_index: None,
                        removal: Some(super::super::tree::FileNodeRemoval::PermanentDelete {
                            file_id: file_id.to_string(),
                            revision_id: revision_id.to_string(),
                        }),
                        link: None,
                    },
                )?;
                self.commit_file_tree_operation_on_basis(&space_id, prepared_operation, basis)
            })?;
        self.repair_file_tree_projection_or_report_failure(&space_id);
        Ok(())
    }

    fn commit_file_tree_operation_on_basis(
        &self,
        space_id: &facets_sync::SpaceId,
        mut prepared: PreparedFileTreeOperation,
        basis: FileTreeWriteBasis,
    ) -> Result<FileTreeCommit<()>, FilesRuntimeError> {
        let prepared_publish = match prepared.operation_for_publish_mut() {
            Some(operation) => Some(self.prepare_file_tree_operation_publish(operation)?),
            None => None,
        };
        let commit_context = self
            .host
            .current_file_authority_context_for_space(space_id)?;
        Ok(
            match self.files.commit_authorized_file_tree_operation(
                prepared,
                prepared_publish,
                &commit_context,
                basis,
            )? {
                FileTreeCommit::Committed(_) => FileTreeCommit::Committed(()),
                FileTreeCommit::BasisMoved => FileTreeCommit::BasisMoved,
            },
        )
    }

    pub fn repair_file_tree_projection_or_report_failure(&self, space_id: &facets_sync::SpaceId) {
        if let Err(error) = self.repair_file_tree_projection_for_space(space_id) {
            super::report_files_failure(
                self,
                crate::RuntimeDiagnosticStage::FILES_TREE_PROJECTION,
                error.gate_failure(),
            );
        }
    }

    pub(super) fn repair_file_tree_projection_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), FilesRuntimeError> {
        let context = self
            .host
            .current_file_authority_context_for_space(space_id)?;
        self.files.repair_file_tree_projection(space_id, &context)
    }

    pub(in crate::files) fn record_applied_files_mutation_after_commit(
        &self,
        entry: facets_store::NewShellMutationLedgerEntry,
    ) -> u64 {
        let generation = entry.shell_state_generation;
        if let Err(error) = self.files.record_files_mutation_entry(entry) {
            super::report_files_failure(
                self,
                crate::RuntimeDiagnosticStage::FILES_MUTATION_LEDGER,
                error.gate_failure(),
            );
        }
        generation
    }

    pub fn prepare_join_bundle_files_tree_state(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<u8>, FilesRuntimeError> {
        let (context, native_cursor) = self.files_baseline_source(space_id)?;
        self.files
            .prepare_files_join_state_content(space_id, &context, native_cursor)
    }

    fn files_baseline_source(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(FileAuthorityContext, u64), FilesRuntimeError> {
        self.ensure_file_tree_projection(space_id)?;
        let context = self
            .host
            .current_file_authority_context_for_space(space_id)?;
        self.host
            .current_local_surface_grant(space_id)
            .map_err(super::super::errors::files_runtime_error_from_local_space_read)?;
        let native_lane_id = self
            .host
            .native_outer_stream_id_for_space(space_id)
            .map_err(FilesRuntimeError::from)?;
        let native_cursor = self
            .files
            .store
            .files_store_handle_lock()?
            .load_sync_accepted_cursor_sequence(&context.grant().scope_id, &native_lane_id)?
            .unwrap_or(0);
        Ok((context, native_cursor))
    }

    pub fn install_join_bundle_files_tree_entry(
        &self,
        entry: facets_runtime_foundation::JoinBundleDomainEntry,
    ) -> Result<facets_store::DocumentJoinBundleInstallOutcome, FilesRuntimeError> {
        self.host.ensure_local_store_open()?;
        let space_id = entry.settlement.space_id.clone();
        let scope_id = facets_sync::ScopeId::for_space(&space_id);
        self.ensure_file_tree_projection(&space_id)?;
        let adoption = match self.files.prepare_join_bundle_files_baseline_adoption(
            entry.settlement,
            &scope_id,
            entry.seal_epoch,
            &entry.author_device_id,
            &entry.full_state,
        ) {
            Ok(adoption) => adoption,
            Err(super::super::tree_sync_transport::FilesBaselineAdoptionError::Refused(
                rejection,
            )) => {
                self.diagnostics.record_runtime_local_failure(
                    "join-bundle-install",
                    crate::RuntimeDiagnosticStage::FILES_BASELINE_ADOPTION,
                    rejection.error_class(),
                    false,
                );
                return Ok(facets_store::DocumentJoinBundleInstallOutcome::Refused(
                    facets_store::DocumentJoinBundleRefusal::FullStateInvalid { cause: None },
                ));
            }
            Err(super::super::tree_sync_transport::FilesBaselineAdoptionError::Store(
                error @ StoreError::InvalidEnvelope { .. },
            )) => {
                self.diagnostics.record_store_error_causes(
                    crate::RuntimeDiagnosticStage::FILES_BASELINE_ADOPTION,
                    &error,
                );
                return Ok(facets_store::DocumentJoinBundleInstallOutcome::Refused(
                    facets_store::DocumentJoinBundleRefusal::FullStateInvalid { cause: None },
                ));
            }
            Err(super::super::tree_sync_transport::FilesBaselineAdoptionError::Store(error)) => {
                return Err(error.into())
            }
        };
        match self
            .files
            .store
            .files_store_handle_lock()?
            .adopt_join_bundle_file_tree_baseline(adoption)
        {
            Ok(_) => {}
            Err(StoreError::InvalidEnvelope { .. }) => {
                return Ok(facets_store::DocumentJoinBundleInstallOutcome::Refused(
                    facets_store::DocumentJoinBundleRefusal::FullStateInvalid { cause: None },
                ))
            }
            Err(error) => return Err(error.into()),
        }
        self.reconcile_space_file_search_rows(&space_id);
        Ok(facets_store::DocumentJoinBundleInstallOutcome::Installed)
    }

    pub fn apply_received_openmls_files_tree_envelope(
        &self,
        public_data: &facets_sync::RelaySignedHeader,
        relay_sequence: u64,
        processed: ProcessedOpenMlsSyncApplication,
    ) -> Result<ReplayAppendOutcome, StoreError> {
        self.host.ensure_local_store_open().map_err(|error| {
            self.files
                .store
                .diagnostics()
                .record_store_access_error_causes(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    &error,
                );
            StoreError::StoreUnavailable {
                cause: facets_store::StoreUnavailableCause::Direct,
                prior_cause: None,
            }
        })?;
        let space_id = processed
            .payload()
            .stream_id
            .strip_prefix(facets_sync::FILES_TREE_STREAM_PREFIX)
            .map(facets_sync::SpaceId::from);
        let (outcome, search_refresh, rejection_diagnostic) = self
            .files
            .apply_received_openmls_files_tree_envelope(
                self.host,
                public_data,
                relay_sequence,
                processed,
            )?
            .into_parts();
        if let Some((stage, error_class)) = rejection_diagnostic {
            self.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "sync-cycle",
                    stage,
                    error_class,
                    outcome == ReplayAppendOutcome::Held,
                ),
            );
        }
        if let (Some(space_id), ReceivedFileSearchRefresh::File(file_id)) =
            (space_id.as_ref(), search_refresh)
        {
            self.refresh_file_search_rows_for_file(space_id, &file_id);
        }
        Ok(outcome)
    }
}
