use std::collections::{BTreeMap, BTreeSet};

use facets_files_tree::{
    FacetsActorId, FacetsNodeId, FacetsNodeKind, FacetsTimestamp, FacetsTree, FacetsTreeError,
    FacetsTreeMetadata, FacetsTreeOperation,
};
use facets_store::{
    FileTreeAdmissionStatus, FileTreeNodeKind, NewFileTreeFileNodeMapping, NewFileTreeNode,
    NewFileTreeOperation, ShellMutationRequest, StoreError, StoredFileTreeNode,
    StoredFileTreeOperation,
};

use crate::{
    CreateFileFolderRequest, FileAction, FileAuthorityContext, FileTreeNodeSummary,
    FileTreeProjection, FilesRuntime, FilesRuntimeError, MoveFileNodeRequest,
    MoveFileNodeToTrashRequest, PreparedLocalOpaquePublish, RenameFileNodeRequest,
    RestoreFileNodeFromTrashRequest,
};

use super::tree_manifest_projection::{
    build_files_index_entry, collect_remote_files_index_projections,
    encode_runtime_tree_linked_folder_metadata, encode_runtime_tree_metadata,
    encode_runtime_tree_permanent_delete_metadata, file_tree_operation_manifest_object_binding,
    CollectedFilesIndexProjections, FilesFolderLinkV1, FilesIndexEntryV1,
};

pub(crate) const FILES_TREE_CREATE_FOLDER_MUTATION: &str = "files.tree.folder.create";
pub(crate) const FILES_TREE_RENAME_NODE_MUTATION: &str = "files.tree.node.rename";
pub(super) const FILES_TREE_MOVE_NODE_MUTATION: &str = "files.tree.node.move";
pub(super) const FILES_TREE_TRASH_NODE_MUTATION: &str = "files.tree.node.trash";
pub(super) const FILES_TREE_RESTORE_NODE_MUTATION: &str = "files.tree.node.restore";
const FILES_TREE_CREATE_LINKED_FOLDER_MUTATION: &str = "files.tree.folder.create-linked";

impl FilesRuntime {
    pub(super) fn prepare_create_file_folder_mutation(
        &self,
        request: CreateFileFolderRequest,
        context: &FileAuthorityContext,
        ledger_request: ShellMutationRequest,
    ) -> Result<PreparedFileTreeMutation, FilesRuntimeError> {
        self.prepare_file_tree_mutation(
            ledger_request,
            &request.space_id,
            context,
            &request.parent_node_id,
            deterministic_runtime_tree_node_id(
                "folder",
                &request.space_id,
                &request.client_mutation_id,
            ),
            RuntimeTreeMetadata {
                kind: FileTreeNodeKind::Folder,
                display_name: request.display_name,
                sibling_order_key: request.sibling_order_key,
                file_index: None,
                removal: None,
                link: None,
            },
            true,
        )
    }

    pub(super) fn prepare_rename_file_node_mutation(
        &self,
        request: RenameFileNodeRequest,
        context: &FileAuthorityContext,
        ledger_request: ShellMutationRequest,
    ) -> Result<PreparedFileTreeMutation, FilesRuntimeError> {
        ensure_context_matches_space(context, &request.space_id)?;
        let node = self.file_tree_node(&request.space_id, &request.node_id)?;
        reject_file_tree_mutation_target(&node)?;
        self.ensure_file_node_action_permitted(&node, FileAction::Rename, context)?;
        let parent_node_id = node.parent_node_id.clone().ok_or(FilesRuntimeError::Store(
            StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            },
        ))?;
        let metadata = self.mutation_metadata_from_node(
            &node,
            request.display_name,
            request.sibling_order_key,
        )?;
        self.prepare_file_tree_mutation(
            ledger_request,
            &request.space_id,
            context,
            &parent_node_id,
            request.node_id,
            metadata,
            false,
        )
    }

    pub(super) fn prepare_move_file_node_mutation(
        &self,
        request: MoveFileNodeRequest,
        context: &FileAuthorityContext,
        ledger_request: ShellMutationRequest,
    ) -> Result<PreparedFileTreeMutation, FilesRuntimeError> {
        self.prepare_reparent_file_node_mutation(
            FileAction::Move,
            &request.space_id,
            request.node_id,
            &request.new_parent_node_id,
            request.sibling_order_key,
            context,
            ledger_request,
        )
    }

    fn prepare_reparent_file_node_mutation(
        &self,
        action: FileAction,
        space_id: &facets_sync::SpaceId,
        node_id: String,
        parent_node_id: &str,
        sibling_order_key: String,
        context: &FileAuthorityContext,
        ledger_request: ShellMutationRequest,
    ) -> Result<PreparedFileTreeMutation, FilesRuntimeError> {
        ensure_context_matches_space(context, space_id)?;
        let node = self.file_tree_node(space_id, &node_id)?;
        reject_file_tree_mutation_target(&node)?;
        self.ensure_file_node_action_permitted(&node, action, context)?;
        reject_file_parent(&self.file_tree_node(space_id, parent_node_id)?)?;
        let metadata =
            self.mutation_metadata_from_node(&node, node.display_name.clone(), sibling_order_key)?;
        self.prepare_file_tree_mutation(
            ledger_request,
            space_id,
            context,
            parent_node_id,
            node_id,
            metadata,
            false,
        )
    }

    pub(super) fn prepare_move_file_node_to_trash_mutation(
        &self,
        request: MoveFileNodeToTrashRequest,
        context: &FileAuthorityContext,
        ledger_request: ShellMutationRequest,
    ) -> Result<PreparedFileTreeMutation, FilesRuntimeError> {
        ensure_context_matches_space(context, &request.space_id)?;
        let trash_node_id = self.ensure_file_tree_trash_node(&request.space_id)?;
        let node = self.file_tree_node(&request.space_id, &request.node_id)?;
        reject_file_tree_mutation_target(&node)?;
        self.ensure_file_node_action_permitted(&node, FileAction::Trash, context)?;
        let metadata = self.mutation_metadata_from_node(
            &node,
            node.display_name.clone(),
            node.sibling_order_key.clone(),
        )?;
        self.prepare_file_tree_mutation(
            ledger_request,
            &request.space_id,
            context,
            &trash_node_id,
            request.node_id,
            metadata,
            false,
        )
    }

    pub(super) fn prepare_restore_file_node_from_trash_mutation(
        &self,
        request: RestoreFileNodeFromTrashRequest,
        context: &FileAuthorityContext,
        ledger_request: ShellMutationRequest,
    ) -> Result<PreparedFileTreeMutation, FilesRuntimeError> {
        self.prepare_reparent_file_node_mutation(
            FileAction::Restore,
            &request.space_id,
            request.node_id,
            &request.restored_parent_node_id,
            request.sibling_order_key,
            context,
            ledger_request,
        )
    }

    pub(super) fn prepare_file_entry_publication(
        &self,
        space_id: &facets_sync::SpaceId,
        parent_node_id: Option<&str>,
        display_name: &str,
        rendition: facets_store::FileRevisionRendition,
        file_index: FilesIndexEntryV1,
        context: &FileAuthorityContext,
    ) -> Result<Option<NewFileTreeOperation>, FilesRuntimeError> {
        ensure_context_matches_space(context, space_id)?;
        let root_node_id = self.ensure_file_tree_root_node(space_id)?;
        self.ensure_file_tree_trash_node(space_id)?;
        let file_id = file_index.file_id.clone();
        let create_operation_id =
            file_create_operation_id(space_id, &file_id, &context.grant().device_id);
        let created = self
            .store
            .files_store_handle_lock()?
            .list_file_tree_operations(space_id, &facets_sync::files_tree_stream_id(space_id))?
            .iter()
            .any(|operation| operation.operation_id == create_operation_id);
        let prepared = if created {
            self.prepare_files_index_tree_update(
                space_id,
                &file_id,
                &format!("bind-{}:{file_id}", rendition.as_str()),
                FILES_TREE_FILE_BIND_MUTATION,
                file_index,
                context,
            )?
        } else {
            self.prepare_file_tree_operation(
                space_id,
                &format!("create-file:{file_id}"),
                FILES_TREE_FILE_CREATE_MUTATION,
                context,
                parent_node_id.unwrap_or(&root_node_id),
                deterministic_file_tree_node_id(space_id, &file_id),
                RuntimeTreeMetadata {
                    kind: FileTreeNodeKind::File,
                    display_name: display_name.to_string(),
                    sibling_order_key: display_name.to_string(),
                    file_index: Some(file_index),
                    removal: None,
                    link: None,
                },
            )?
        };
        Ok(prepared.stored.is_none().then_some(prepared.operation))
    }

    pub(super) fn prepare_files_index_tree_update(
        &self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
        client_mutation_id: &str,
        mutation_kind: &str,
        file_index: FilesIndexEntryV1,
        context: &FileAuthorityContext,
    ) -> Result<PreparedFileTreeOperation, FilesRuntimeError> {
        ensure_context_matches_space(context, space_id)?;
        let manifest = self
            .load_file_manifest_row(file_id)?
            .ok_or(FilesRuntimeError::MissingFileMetadata(
            crate::RuntimeDiagnosticErrorClass::FILES_METADATA_PREPARE_FILES_INDEX_TREE_UPDATE_1,
        ))?;
        if manifest.space_id != *space_id {
            return Err(FilesRuntimeError::Store(
                StoreError::InvalidFileMaterializationState {
                    cause: facets_store::StoreFileMaterializationCause::Direct,
                },
            ));
        }
        let root_node_id = self.ensure_file_tree_root_node(space_id)?;
        self.ensure_file_tree_trash_node(space_id)?;
        let current = self.current_file_tree_file_node_or_manifest_display(
            space_id,
            file_id,
            &manifest.display_name,
            &root_node_id,
        )?;
        let metadata = RuntimeTreeMetadata {
            kind: FileTreeNodeKind::File,
            display_name: current.display_name,
            sibling_order_key: current.sibling_order_key,
            file_index: Some(file_index),
            removal: None,
            link: None,
        };
        self.prepare_file_tree_operation(
            space_id,
            client_mutation_id,
            mutation_kind,
            context,
            &current.parent_node_id,
            current.node_id,
            metadata,
        )
    }

    pub(super) fn prepare_file_tree_operation(
        &self,
        space_id: &facets_sync::SpaceId,
        client_mutation_id: &str,
        mutation_kind: &str,
        context: &FileAuthorityContext,
        requested_parent_node_id: &str,
        child_node_id: String,
        metadata: RuntimeTreeMetadata,
    ) -> Result<PreparedFileTreeOperation, FilesRuntimeError> {
        ensure_context_matches_space(context, space_id)?;
        let stream_id = facets_sync::files_tree_stream_id(space_id);
        let operation_id = deterministic_file_tree_operation_id(
            &context.grant().device_id,
            space_id,
            mutation_kind,
            client_mutation_id,
        );
        self.prepare_or_load_file_tree_operation(
            space_id,
            &stream_id,
            operation_id,
            &context.grant().device_id,
            context.grant().accepted_epoch,
            requested_parent_node_id,
            &child_node_id,
            &metadata,
        )
    }

    fn prepare_file_tree_mutation(
        &self,
        ledger_request: ShellMutationRequest,
        space_id: &facets_sync::SpaceId,
        context: &FileAuthorityContext,
        parent_node_id: &str,
        child_node_id: String,
        metadata: RuntimeTreeMetadata,
        validate_parent: bool,
    ) -> Result<PreparedFileTreeMutation, FilesRuntimeError> {
        ensure_context_matches_space(context, space_id)?;
        if validate_parent {
            reject_file_parent(&self.file_tree_node(space_id, parent_node_id)?)?;
        }
        let operation = self.prepare_file_tree_operation(
            space_id,
            ledger_request.client_mutation_id.as_str(),
            &ledger_request.mutation_kind,
            context,
            parent_node_id,
            child_node_id,
            metadata,
        )?;
        Ok(PreparedFileTreeMutation {
            space_id: space_id.clone(),
            ledger_request,
            operation,
        })
    }

    fn ensure_file_node_action_permitted(
        &self,
        node: &StoredFileTreeNode,
        action: FileAction,
        context: &FileAuthorityContext,
    ) -> Result<(), FilesRuntimeError> {
        match node.file_id.as_deref() {
            Some(file_id) => self.ensure_file_action_permitted(file_id, action, context),
            None => Ok(()),
        }
    }

    fn mutation_metadata_from_node(
        &self,
        node: &StoredFileTreeNode,
        display_name: String,
        sibling_order_key: String,
    ) -> Result<RuntimeTreeMetadata, FilesRuntimeError> {
        Ok(RuntimeTreeMetadata {
            kind: node.node_kind,
            display_name,
            sibling_order_key,
            file_index: node
                .file_id
                .as_deref()
                .map(|file_id| self.files_index_entry_for_sync(file_id))
                .transpose()?,
            removal: None,
            link: None,
        })
    }

    pub(super) fn commit_file_tree_operation(
        &self,
        prepared_operation: PreparedFileTreeOperation,
        prepared_publish: Option<PreparedLocalOpaquePublish>,
        basis: FileTreeWriteBasis,
    ) -> Result<FileTreeCommit<StoredFileTreeOperation>, FilesRuntimeError> {
        if let Some(stored) = prepared_operation.stored {
            if prepared_publish.is_some() {
                return Err(FilesRuntimeError::Store(
                    StoreError::InvalidAuthorityState {
                        cause: facets_store::StoreSyncAuthorityCause::Direct,
                    },
                ));
            }
            return Ok(FileTreeCommit::Committed(stored));
        }
        let mut operation = prepared_operation.operation;
        let mut store = self.store.files_store_handle_lock()?;
        if let Some((file_id, revision_id, revision_object_id, preview_object_id)) =
            file_tree_operation_manifest_object_binding(self.store.diagnostics(), &operation)?
        {
            let manifest = store.load_file_manifest_row(&file_id)?.ok_or(
                StoreError::InvalidFileMaterializationState {
                    cause: facets_store::StoreFileMaterializationCause::Direct,
                },
            )?;
            if manifest.revision_id != revision_id
                || manifest.revision_object_id != revision_object_id
                || manifest.preview_relay_object_id != preview_object_id
            {
                return Err(FilesRuntimeError::Store(
                    StoreError::InvalidFileMaterializationState {
                        cause: facets_store::StoreFileMaterializationCause::Direct,
                    },
                ));
            }
        }
        let (prepared_update, prepared_outbox_item) = prepared_publish
            .ok_or(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            })?
            .into_parts();
        operation.envelope_sequence =
            Some(prepared_outbox_item.authorship.envelope().lane_sequence);
        Ok(store.append_file_tree_operation_with_sync_publish(
            operation,
            prepared_update,
            prepared_outbox_item,
            basis,
        )?)
    }

    pub(super) fn commit_authorized_file_tree_operation(
        &self,
        prepared_operation: PreparedFileTreeOperation,
        prepared_publish: Option<PreparedLocalOpaquePublish>,
        context: &FileAuthorityContext,
        basis: FileTreeWriteBasis,
    ) -> Result<FileTreeCommit<StoredFileTreeOperation>, FilesRuntimeError> {
        ensure_prepared_file_tree_operation_matches_context(&prepared_operation, context)?;
        self.commit_file_tree_operation(prepared_operation, prepared_publish, basis)
    }

    pub(super) fn commit_file_tree_mutation(
        &self,
        prepared_mutation: PreparedFileTreeMutation,
        prepared_publish: Option<PreparedLocalOpaquePublish>,
        context: &FileAuthorityContext,
        basis: FileTreeWriteBasis,
    ) -> Result<FileTreeCommit<CommittedFileTreeMutation>, FilesRuntimeError> {
        ensure_prepared_file_tree_operation_matches_context(&prepared_mutation.operation, context)?;
        let ledger_entry =
            crate::new_applied_host_mutation_entry(prepared_mutation.ledger_request)?;
        Ok(
            match self.commit_file_tree_operation(
                prepared_mutation.operation,
                prepared_publish,
                basis,
            )? {
                FileTreeCommit::Committed(_) => {
                    FileTreeCommit::Committed(CommittedFileTreeMutation {
                        space_id: prepared_mutation.space_id,
                        ledger_entry,
                    })
                }
                FileTreeCommit::BasisMoved => FileTreeCommit::BasisMoved,
            },
        )
    }

    pub(super) fn commit_file_tree_write_on_current_basis<T>(
        &self,
        space_id: &facets_sync::SpaceId,
        mut commit: impl FnMut(FileTreeWriteBasis) -> Result<FileTreeCommit<T>, FilesRuntimeError>,
    ) -> Result<T, FilesRuntimeError> {
        let stream_id = facets_sync::files_tree_stream_id(space_id);
        loop {
            let basis = self
                .store
                .files_store_handle_lock()?
                .load_file_tree_write_basis(space_id, &stream_id)?;
            if let FileTreeCommit::Committed(committed) = commit(basis)? {
                return Ok(committed);
            }
        }
    }

    pub(super) fn repair_file_tree_projection_from_operations(
        &self,
        space_id: &facets_sync::SpaceId,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        local_actor_id: &str,
        root_node_id: &str,
        trash_node_id: &str,
    ) -> Result<(), FilesRuntimeError> {
        let source = self
            .store
            .files_store_handle_lock()?
            .load_file_tree_projection_source(space_id, stream_id)?;
        if source.operations.is_empty() {
            return Ok(());
        }
        let confirmed = source
            .confirmed
            .map(|snapshot| {
                super::tree_baseline_content::decode_confirmed_file_tree_state(
                    self.store.diagnostics(),
                    snapshot.relay_sequence,
                    &snapshot.confirmed_state,
                )
            })
            .transpose()?;
        let prepared = self.prepare_file_tree_projection_adoption(
            space_id,
            stream_id,
            scope_id,
            local_actor_id,
            root_node_id,
            trash_node_id,
            source.operations,
            confirmed,
        )?;
        let projected = self
            .store
            .files_store_handle_lock()?
            .replace_file_tree_projection_at_revision(
                space_id,
                stream_id,
                source.operations_revision,
                &prepared.files_index.active,
                prepared.projected_nodes,
                prepared.file_node_mappings,
                &prepared.retained_node_ids,
            )?;
        if projected {
            for deletion in prepared.files_index.permanently_deleted {
                self.apply_received_permanent_file_delete(space_id, deletion)?;
            }
        }
        Ok(())
    }

    pub(super) fn load_confirmed_file_tree_topology(
        &self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
    ) -> Result<Option<facets_files_tree::FacetsTreeBaseline>, FilesRuntimeError> {
        let Some(snapshot) = self
            .store
            .files_store_handle_lock()?
            .load_latest_file_tree_snapshot(space_id, stream_id)?
        else {
            return Ok(None);
        };
        Ok(Some(
            super::tree_baseline_content::decode_confirmed_file_tree_state(
                self.store.diagnostics(),
                snapshot.relay_sequence,
                &snapshot.confirmed_state,
            )?,
        ))
    }

    pub(super) fn fold_file_tree_operations(
        &self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
        scope_id: &facets_sync::ScopeId,
        local_actor_id: &str,
        operations: &[StoredFileTreeOperation],
        confirmed: Option<facets_files_tree::FacetsTreeBaseline>,
    ) -> Result<FoldedFileTree, FilesRuntimeError> {
        let files_index = collect_remote_files_index_projections(
            self, space_id, scope_id, stream_id, operations,
        )?;
        let confirmed_floor = confirmed.as_ref().map(|baseline| baseline.cut.counter());
        let mut child_node_ids = confirmed
            .as_ref()
            .map(|baseline| {
                baseline
                    .nodes
                    .iter()
                    .map(|node| node.node_id.as_str().to_string())
                    .collect::<BTreeSet<_>>()
            })
            .unwrap_or_default();
        let mut tree = match confirmed {
            Some(baseline) => {
                FacetsTree::from_authenticated_baseline(facets_actor_id(local_actor_id)?, baseline)
                    .map_err(file_tree_error)?
            }
            None => FacetsTree::new(facets_actor_id(local_actor_id)?),
        };
        for operation in operations {
            child_node_ids.insert(operation.child_node_id.clone());
            if files_index
                .excluded_operation_ids
                .contains(&operation.operation_id)
                || confirmed_floor.is_some_and(|floor| {
                    operation
                        .relay_sequence
                        .is_some_and(|relay_sequence| relay_sequence <= floor)
                })
            {
                continue;
            }
            if let Ok(operation) = facets_operation_from_stored(operation) {
                let _ = tree.apply_operation(operation);
            }
        }
        Ok(FoldedFileTree {
            tree,
            files_index,
            child_node_ids,
        })
    }

    pub(super) fn prepare_file_tree_projection_adoption(
        &self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
        scope_id: &facets_sync::ScopeId,
        local_actor_id: &str,
        root_node_id: &str,
        trash_node_id: &str,
        operations: Vec<StoredFileTreeOperation>,
        confirmed: Option<facets_files_tree::FacetsTreeBaseline>,
    ) -> Result<PreparedFileTreeProjectionAdoption, FilesRuntimeError> {
        let FoldedFileTree {
            tree,
            files_index,
            child_node_ids,
        } = self.fold_file_tree_operations(
            space_id,
            stream_id,
            scope_id,
            local_actor_id,
            &operations,
            confirmed,
        )?;
        let deleted_file_ids = files_index
            .permanently_deleted
            .iter()
            .map(|deletion| deletion.file_id.as_str())
            .collect::<BTreeSet<_>>();
        let mut file_ids_by_node_id = self
            .store
            .files_store_handle_lock()
            .map_err(|error| {
                self.store.diagnostics().record_store_error_causes(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    &error,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?
            .list_file_manifest_rows()?
            .into_iter()
            .filter(|manifest| {
                manifest.space_id == *space_id
                    && !deleted_file_ids.contains(manifest.file_id.as_str())
            })
            .map(|manifest| {
                (
                    deterministic_file_tree_node_id(space_id, &manifest.file_id),
                    manifest.file_id,
                )
            })
            .collect::<BTreeMap<_, _>>();
        for projection in &files_index.active {
            file_ids_by_node_id.insert(
                deterministic_file_tree_node_id(space_id, &projection.manifest.file_id),
                projection.manifest.file_id.clone(),
            );
        }

        let mut projected_nodes = Vec::new();
        for child_node_id in child_node_ids {
            if child_node_id == root_node_id || child_node_id == trash_node_id {
                continue;
            }
            let Ok(child_node_id) = facets_node_id(&child_node_id) else {
                continue;
            };
            let Some(projected) = tree.node(&child_node_id) else {
                continue;
            };
            let projected_metadata = projected.metadata();
            let projected_kind = store_kind_from_facets(projected_metadata.kind());
            let file_id = match projected_kind {
                FileTreeNodeKind::File => {
                    let Some(file_id) = file_ids_by_node_id
                        .get(projected.node_id().as_str())
                        .cloned()
                    else {
                        continue;
                    };
                    Some(file_id)
                }
                _ => None,
            };
            projected_nodes.push(ProjectedRuntimeTreeNode {
                node_id: projected.node_id().as_str().to_string(),
                parent_node_id: projected.parent_id().as_str().to_string(),
                node_kind: projected_kind,
                file_id,
                display_name: projected_metadata.display_name().to_string(),
                sibling_order_key: projected_metadata.sibling_order_key().to_string(),
            });
        }

        let mut parent_node_ids =
            BTreeSet::from([root_node_id.to_string(), trash_node_id.to_string()]);
        let mut retained_node_ids = parent_node_ids.clone();
        let mut pending = projected_nodes
            .into_iter()
            .filter(|node| {
                !matches!(
                    node.node_kind,
                    FileTreeNodeKind::SpaceRoot | FileTreeNodeKind::Trash
                )
            })
            .collect::<Vec<_>>();
        let mut ordered_projected_nodes = Vec::with_capacity(pending.len());
        while let Some(position) = pending
            .iter()
            .position(|node| parent_node_ids.contains(&node.parent_node_id))
        {
            let projected = pending.remove(position);
            let node_id = projected.node_id.clone();
            if projected.node_kind != FileTreeNodeKind::File {
                parent_node_ids.insert(node_id.clone());
            }
            retained_node_ids.insert(node_id);
            ordered_projected_nodes.push(projected);
        }

        let mut projected_store_nodes = Vec::with_capacity(ordered_projected_nodes.len());
        let mut projected_file_mappings = Vec::new();
        for projected in ordered_projected_nodes {
            let node_id = projected.node_id;
            if let Some(file_id) = projected.file_id.clone() {
                projected_file_mappings.push(NewFileTreeFileNodeMapping {
                    space_id: space_id.clone(),
                    file_id,
                    node_id: node_id.clone(),
                });
            }
            projected_store_nodes.push(NewFileTreeNode {
                space_id: space_id.clone(),
                node_id,
                parent_node_id: Some(projected.parent_node_id),
                node_kind: projected.node_kind,
                file_id: projected.file_id,
                legacy_folder_id: None,
                display_name: projected.display_name,
                sibling_order_key: projected.sibling_order_key,
            });
        }

        Ok(PreparedFileTreeProjectionAdoption {
            files_index,
            projected_nodes: projected_store_nodes,
            file_node_mappings: projected_file_mappings,
            retained_node_ids: retained_node_ids.into_iter().collect(),
        })
    }

    fn prepare_or_load_file_tree_operation(
        &self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
        operation_id: String,
        actor_id: &str,
        authority_generation: u64,
        parent_node_id: &str,
        child_node_id: &str,
        metadata: &RuntimeTreeMetadata,
    ) -> Result<PreparedFileTreeOperation, FilesRuntimeError> {
        let metadata_bytes = metadata.metadata_bytes()?;
        let (local_order, existing) = {
            let mut store = self.store.files_store_handle_lock().map_err(|error| {
                self.store.diagnostics().record_store_error_causes(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    &error,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?;
            let existing_operations = store.list_file_tree_operations(space_id, stream_id)?;
            let existing = existing_operations
                .iter()
                .find(|operation| operation.operation_id == operation_id)
                .cloned();
            let local_order = existing_operations
                .iter()
                .filter_map(|operation| operation.local_order)
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .filter(|order| *order <= MAX_FILE_TREE_LOCAL_ORDER)
                .ok_or(FilesRuntimeError::Store(
                    StoreError::InvalidAuthorityState {
                        cause: facets_store::StoreSyncAuthorityCause::Direct,
                    },
                ))?;
            (local_order, existing)
        };
        if let Some(stored) = existing {
            ensure_stored_file_tree_operation_matches_request(
                &stored,
                space_id,
                stream_id,
                &operation_id,
                parent_node_id,
                child_node_id,
                metadata,
                &metadata_bytes,
            )?;
            return Ok(PreparedFileTreeOperation {
                operation: new_file_tree_operation_from_stored(&stored),
                stored: Some(stored),
            });
        }
        let operation = NewFileTreeOperation {
            space_id: space_id.clone(),
            stream_id: stream_id.to_string(),
            operation_id,
            actor_id: actor_id.to_string(),
            local_order: Some(local_order),
            relay_sequence: None,
            authority_generation,
            admission_status: FileTreeAdmissionStatus::Local,
            parent_node_id: parent_node_id.to_string(),
            child_node_id: child_node_id.to_string(),
            metadata_kind: metadata.kind,
            metadata_display_name: metadata.display_name.clone(),
            metadata_sibling_order_key: metadata.sibling_order_key.clone(),
            metadata_bytes,
            author_signature: None,
            envelope_sequence: None,
        };
        Ok(PreparedFileTreeOperation {
            operation,
            stored: None,
        })
    }

    pub(super) fn repair_file_tree_projection(
        &self,
        space_id: &facets_sync::SpaceId,
        context: &FileAuthorityContext,
    ) -> Result<(), FilesRuntimeError> {
        ensure_context_matches_space(context, space_id)?;
        let root_node_id = self.ensure_file_tree_root_node(space_id)?;
        let trash_node_id = self.ensure_file_tree_trash_node(space_id)?;
        let stream_id = facets_sync::files_tree_stream_id(space_id);
        self.repair_file_tree_projection_from_operations(
            space_id,
            &context.grant().scope_id,
            &stream_id,
            &context.grant().device_id,
            &root_node_id,
            &trash_node_id,
        )
    }

    pub(super) fn file_tree_projection(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<FileTreeProjection, FilesRuntimeError> {
        let root_node_id = self.ensure_file_tree_root_node(space_id)?;
        let trash_node_id = self.ensure_file_tree_trash_node(space_id)?;
        let nodes = {
            let mut store = self.store.files_store_handle_lock().map_err(|error| {
                self.store.diagnostics().record_store_error_causes(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    &error,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?;
            let nodes = store.list_file_tree_nodes(space_id)?;
            let mut visible_nodes = Vec::with_capacity(nodes.len());
            for node in nodes {
                if node.node_kind == FileTreeNodeKind::File {
                    let Some(file_id) = node.file_id.as_deref() else {
                        continue;
                    };
                    if store.load_file_manifest_row(file_id)?.is_none() {
                        continue;
                    }
                }
                visible_nodes.push(node);
            }
            visible_nodes
        };
        let links = self.linked_folder_summaries(space_id, &nodes)?;
        let summaries = projected_tree_summaries(nodes, &trash_node_id, links)?;
        Ok(FileTreeProjection {
            space_id: space_id.clone(),
            root_node_id,
            trash_node_id,
            nodes: summaries,
        })
    }

    fn linked_folder_summaries(
        &self,
        space_id: &facets_sync::SpaceId,
        nodes: &[StoredFileTreeNode],
    ) -> Result<BTreeMap<String, (FilesFolderLinkV1, Option<String>)>, FilesRuntimeError> {
        let linked = nodes
            .iter()
            .filter(|node| is_linked_folder_node_id(&node.node_id))
            .map(|node| node.node_id.as_str())
            .collect::<BTreeSet<_>>();
        if linked.is_empty() {
            return Ok(BTreeMap::new());
        }
        let mut store = self.store.files_store_handle_lock()?;
        let mut links = BTreeMap::new();
        for operation in store
            .list_file_tree_operations(space_id, &facets_sync::files_tree_stream_id(space_id))?
        {
            if !linked.contains(operation.child_node_id.as_str())
                || links.contains_key(&operation.child_node_id)
            {
                continue;
            }
            let Some(link) = super::tree_manifest_projection::file_tree_folder_link(
                space_id,
                operation.metadata_kind,
                &operation.child_node_id,
                &operation.metadata_bytes,
                &self.store,
            ) else {
                continue;
            };
            let current_name = match &link {
                FilesFolderLinkV1::Project { project_id } => store
                    .load_host_project_in_space(space_id, project_id)?
                    .map(|project| project.display_name),
                FilesFolderLinkV1::Document { .. } => None,
            };
            links.insert(operation.child_node_id.clone(), (link, current_name));
        }
        Ok(links)
    }

    pub(super) fn prepare_linked_folder_mutation(
        &self,
        space_id: &facets_sync::SpaceId,
        parent_node_id: &str,
        link: FilesFolderLinkV1,
        display_name: String,
        context: &FileAuthorityContext,
    ) -> Result<Option<PreparedFileTreeMutation>, FilesRuntimeError> {
        let node_id = link.node_id(space_id);
        if self.file_tree_node(space_id, &node_id).is_ok() {
            return Ok(None);
        }
        let client_mutation_id =
            crate::validate_host_client_mutation_id(&format!("link-folder:{node_id}"))?;
        let operation = self.prepare_file_tree_operation(
            space_id,
            client_mutation_id.as_str(),
            FILES_TREE_CREATE_LINKED_FOLDER_MUTATION,
            context,
            parent_node_id,
            node_id,
            RuntimeTreeMetadata {
                kind: FileTreeNodeKind::Folder,
                display_name,
                sibling_order_key: "a0".to_string(),
                file_index: None,
                removal: None,
                link: Some(link),
            },
        )?;
        Ok(Some(PreparedFileTreeMutation {
            space_id: space_id.clone(),
            ledger_request: ShellMutationRequest::new(
                facets_store::ShellMutationScope::Space(space_id.clone()),
                client_mutation_id,
                FILES_TREE_CREATE_LINKED_FOLDER_MUTATION,
                serde_json::Value::Null,
            ),
            operation,
        }))
    }

    pub(super) fn current_project_name(
        &self,
        space_id: &facets_sync::SpaceId,
        project_id: &str,
    ) -> Result<String, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()?
            .load_host_project_in_space(space_id, project_id)?
            .map(|project| project.display_name)
            .ok_or(FilesRuntimeError::Store(
                StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                },
            ))
    }

    pub(super) fn ensure_file_tree_root_node(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<String, FilesRuntimeError> {
        let existing = self
            .store
            .files_store_handle_lock()
            .map_err(|error| {
                self.store.diagnostics().record_store_error_causes(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    &error,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?
            .list_file_tree_nodes(space_id)?
            .into_iter()
            .find(|node| node.node_kind == FileTreeNodeKind::SpaceRoot);
        if let Some(root) = existing {
            return Ok(root.node_id);
        }
        self.load_space_file_root_folder(space_id)?;
        let node_id = file_tree_root_node_id(space_id);
        let stored = self
            .store
            .files_store_handle_lock()
            .map_err(|error| {
                self.store.diagnostics().record_store_error_causes(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    &error,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?
            .upsert_projected_file_tree_node(NewFileTreeNode {
                space_id: space_id.clone(),
                node_id,
                parent_node_id: None,
                node_kind: FileTreeNodeKind::SpaceRoot,
                file_id: None,
                legacy_folder_id: None,
                display_name: "Space root".to_string(),
                sibling_order_key: "00000000000000000000".to_string(),
            })?;
        Ok(stored.node_id)
    }

    pub(super) fn ensure_file_tree_trash_node(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<String, FilesRuntimeError> {
        let existing = self
            .store
            .files_store_handle_lock()
            .map_err(|error| {
                self.store.diagnostics().record_store_error_causes(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    &error,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?
            .list_file_tree_nodes(space_id)?
            .into_iter()
            .find(|node| node.node_kind == FileTreeNodeKind::Trash);
        if let Some(trash) = existing {
            return Ok(trash.node_id);
        }
        let node_id = file_tree_trash_node_id(space_id);
        let stored = self
            .store
            .files_store_handle_lock()
            .map_err(|error| {
                self.store.diagnostics().record_store_error_causes(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    &error,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?
            .upsert_projected_file_tree_node(NewFileTreeNode {
                space_id: space_id.clone(),
                node_id,
                parent_node_id: None,
                node_kind: FileTreeNodeKind::Trash,
                file_id: None,
                legacy_folder_id: None,
                display_name: "Trash".to_string(),
                sibling_order_key: "trash".to_string(),
            })?;
        Ok(stored.node_id)
    }

    fn file_tree_node(
        &self,
        space_id: &facets_sync::SpaceId,
        node_id: &str,
    ) -> Result<StoredFileTreeNode, FilesRuntimeError> {
        self.store
            .files_store_handle_lock()
            .map_err(|error| {
                self.store.diagnostics().record_store_error_causes(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    &error,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?
            .list_file_tree_nodes(space_id)?
            .into_iter()
            .find(|node| node.node_id == node_id)
            .ok_or(FilesRuntimeError::Store(
                StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                },
            ))
    }

    fn files_index_entry_for_sync(
        &self,
        file_id: &str,
    ) -> Result<FilesIndexEntryV1, FilesRuntimeError> {
        build_files_index_entry(self, file_id)
    }

    pub(super) fn current_file_tree_file_node_or_manifest_display(
        &self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
        display_name: &str,
        root_node_id: &str,
    ) -> Result<RuntimeTreeNodeMetadata, FilesRuntimeError> {
        let node_id = deterministic_file_tree_node_id(space_id, file_id);
        let mapping = self
            .store
            .files_store_handle_lock()
            .map_err(|error| {
                self.store.diagnostics().record_store_error_causes(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    &error,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?
            .load_file_tree_node_for_file(space_id, file_id)?;
        let Some(mapping) = mapping else {
            return Ok(RuntimeTreeNodeMetadata {
                node_id,
                parent_node_id: root_node_id.to_string(),
                display_name: display_name.to_string(),
                sibling_order_key: display_name.to_string(),
            });
        };
        let node = self.file_tree_node(space_id, &mapping.node_id)?;
        Ok(RuntimeTreeNodeMetadata {
            node_id: node.node_id,
            parent_node_id: node
                .parent_node_id
                .unwrap_or_else(|| root_node_id.to_string()),
            display_name: node.display_name,
            sibling_order_key: node.sibling_order_key,
        })
    }
}

pub(super) use facets_store::{FileTreeCommit, FileTreeWriteBasis};

pub(super) struct PreparedFileTreeOperation {
    operation: NewFileTreeOperation,
    stored: Option<StoredFileTreeOperation>,
}

pub(crate) struct PreparedFileTreeProjectionAdoption {
    pub(super) files_index: CollectedFilesIndexProjections,
    pub(super) projected_nodes: Vec<NewFileTreeNode>,
    pub(super) file_node_mappings: Vec<NewFileTreeFileNodeMapping>,
    pub(super) retained_node_ids: Vec<String>,
}

impl PreparedFileTreeOperation {
    pub(crate) fn operation_for_publish_mut(&mut self) -> Option<&mut NewFileTreeOperation> {
        self.stored.is_none().then_some(&mut self.operation)
    }
}

pub(super) fn ensure_prepared_file_tree_operation_matches_context(
    prepared: &PreparedFileTreeOperation,
    context: &FileAuthorityContext,
) -> Result<(), FilesRuntimeError> {
    let operation = &prepared.operation;
    let grant = context.grant();
    if operation.space_id != grant.space_id {
        return Err(FilesRuntimeError::Store(
            StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            },
        ));
    }
    if prepared.stored.is_some() {
        return Ok(());
    }
    if operation.stream_id != facets_sync::files_tree_stream_id(&grant.space_id)
        || operation.actor_id != grant.device_id
    {
        return Err(FilesRuntimeError::Store(
            StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            },
        ));
    }
    Ok(())
}

fn ensure_stored_file_tree_operation_matches_request(
    stored: &StoredFileTreeOperation,
    space_id: &facets_sync::SpaceId,
    stream_id: &str,
    operation_id: &str,
    parent_node_id: &str,
    child_node_id: &str,
    metadata: &RuntimeTreeMetadata,
    metadata_bytes: &[u8],
) -> Result<(), FilesRuntimeError> {
    if stored.space_id != *space_id
        || stored.stream_id != stream_id
        || stored.operation_id != operation_id
        || stored.admission_status != FileTreeAdmissionStatus::Local
        || stored.parent_node_id != parent_node_id
        || stored.child_node_id != child_node_id
        || stored.metadata_kind != metadata.kind
        || stored.metadata_display_name != metadata.display_name
        || stored.metadata_sibling_order_key != metadata.sibling_order_key
        || stored.metadata_bytes != metadata_bytes
    {
        return Err(FilesRuntimeError::Store(
            StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            },
        ));
    }
    Ok(())
}

#[cfg(any(test, feature = "test-support"))]
impl FilesRuntime {
    pub fn file_tree_node_count_for_test(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<usize, StoreError> {
        self.store
            .files_store_handle_lock()?
            .list_file_tree_nodes(space_id)
            .map(|nodes| nodes.len())
    }
}

pub(crate) struct PreparedFileTreeMutation {
    space_id: facets_sync::SpaceId,
    ledger_request: ShellMutationRequest,
    operation: PreparedFileTreeOperation,
}

impl PreparedFileTreeMutation {
    pub(crate) fn operation_for_publish_mut(&mut self) -> Option<&mut NewFileTreeOperation> {
        self.operation.operation_for_publish_mut()
    }

    pub(super) fn space_id(&self) -> &facets_sync::SpaceId {
        &self.space_id
    }
}

pub(crate) struct CommittedFileTreeMutation {
    pub(super) space_id: facets_sync::SpaceId,
    pub(super) ledger_entry: facets_store::NewShellMutationLedgerEntry,
}

#[derive(Clone)]
pub(super) struct RuntimeTreeMetadata {
    pub(super) kind: FileTreeNodeKind,
    pub(super) display_name: String,
    pub(super) sibling_order_key: String,
    pub(super) file_index: Option<FilesIndexEntryV1>,
    pub(super) removal: Option<FileNodeRemoval>,
    pub(super) link: Option<FilesFolderLinkV1>,
}

#[derive(Clone)]
pub(super) enum FileNodeRemoval {
    PermanentDelete {
        file_id: String,
        revision_id: String,
    },
}

pub(super) struct RuntimeTreeNodeMetadata {
    pub(super) node_id: String,
    pub(super) parent_node_id: String,
    pub(super) display_name: String,
    pub(super) sibling_order_key: String,
}

#[derive(Debug, Clone)]
struct ProjectedRuntimeTreeNode {
    node_id: String,
    parent_node_id: String,
    node_kind: FileTreeNodeKind,
    file_id: Option<String>,
    display_name: String,
    sibling_order_key: String,
}

impl RuntimeTreeMetadata {
    fn metadata_bytes(&self) -> Result<Vec<u8>, FilesRuntimeError> {
        match self.removal.as_ref() {
            Some(FileNodeRemoval::PermanentDelete {
                file_id,
                revision_id,
            }) => {
                return encode_runtime_tree_permanent_delete_metadata(
                    &self.display_name,
                    &self.sibling_order_key,
                    file_id,
                    revision_id,
                );
            }
            None => {}
        }
        if let Some(link) = &self.link {
            return encode_runtime_tree_linked_folder_metadata(
                &self.display_name,
                &self.sibling_order_key,
                link.clone(),
            );
        }
        encode_runtime_tree_metadata(
            self.kind,
            &self.display_name,
            &self.sibling_order_key,
            self.file_index.clone(),
        )
    }
}

fn ensure_context_matches_space(
    context: &FileAuthorityContext,
    space_id: &facets_sync::SpaceId,
) -> Result<(), FilesRuntimeError> {
    if context.grant().space_id != *space_id {
        return Err(FilesRuntimeError::Store(
            StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            },
        ));
    }
    Ok(())
}

pub(crate) fn new_file_tree_operation_from_stored(
    operation: &StoredFileTreeOperation,
) -> NewFileTreeOperation {
    NewFileTreeOperation {
        space_id: operation.space_id.clone(),
        stream_id: operation.stream_id.clone(),
        operation_id: operation.operation_id.clone(),
        actor_id: operation.actor_id.clone(),
        local_order: operation.local_order,
        relay_sequence: operation.relay_sequence,
        authority_generation: operation.authority_generation,
        admission_status: operation.admission_status,
        parent_node_id: operation.parent_node_id.clone(),
        child_node_id: operation.child_node_id.clone(),
        metadata_kind: operation.metadata_kind,
        metadata_display_name: operation.metadata_display_name.clone(),
        metadata_sibling_order_key: operation.metadata_sibling_order_key.clone(),
        metadata_bytes: operation.metadata_bytes.clone(),
        author_signature: operation.author_signature.clone(),
        envelope_sequence: operation.envelope_sequence,
    }
}

fn projected_tree_summaries(
    nodes: Vec<StoredFileTreeNode>,
    trash_node_id: &str,
    mut links: BTreeMap<String, (FilesFolderLinkV1, Option<String>)>,
) -> Result<Vec<FileTreeNodeSummary>, FilesRuntimeError> {
    let by_id = nodes
        .iter()
        .map(|node| (node.node_id.clone(), node))
        .collect::<BTreeMap<_, _>>();
    let mut summaries = Vec::new();
    for node in &nodes {
        let (link, current_name) = links
            .remove(&node.node_id)
            .map_or((None, None), |(link, name)| (Some(link), name));
        summaries.push(FileTreeNodeSummary {
            space_id: node.space_id.clone(),
            node_id: node.node_id.clone(),
            parent_node_id: node.parent_node_id.clone(),
            kind: node.node_kind,
            file_id: node.file_id.clone(),
            display_name: current_name.unwrap_or_else(|| node.display_name.clone()),
            link,
            sibling_order_key: node.sibling_order_key.clone(),
            trashed: node.node_id == trash_node_id
                || has_trash_ancestor(node, trash_node_id, &by_id),
        });
    }
    summaries.sort_by(|left, right| {
        left.parent_node_id
            .cmp(&right.parent_node_id)
            .then_with(|| left.sibling_order_key.cmp(&right.sibling_order_key))
            .then_with(|| left.display_name.cmp(&right.display_name))
            .then_with(|| left.node_id.cmp(&right.node_id))
    });
    Ok(summaries)
}

fn has_trash_ancestor(
    node: &StoredFileTreeNode,
    trash_node_id: &str,
    by_id: &BTreeMap<String, &StoredFileTreeNode>,
) -> bool {
    let mut seen = BTreeSet::new();
    let mut current = node.parent_node_id.as_deref();
    while let Some(parent_id) = current {
        if parent_id == trash_node_id {
            return true;
        }
        if !seen.insert(parent_id.to_string()) {
            return false;
        }
        current = by_id
            .get(parent_id)
            .and_then(|parent| parent.parent_node_id.as_deref());
    }
    false
}

pub(super) struct FoldedFileTree {
    pub(super) tree: FacetsTree,
    pub(super) files_index: CollectedFilesIndexProjections,
    pub(super) child_node_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum FileTreeFoldPosition {
    Confirmed(u64),
    Unsent(u64),
}

impl FileTreeFoldPosition {
    const UNSENT_KERNEL_COUNTER_BASE: u64 = 1 << 63;

    pub(super) fn kernel_counter(self) -> u64 {
        match self {
            Self::Confirmed(relay_sequence) => relay_sequence,
            Self::Unsent(local_order) => {
                Self::UNSENT_KERNEL_COUNTER_BASE.saturating_add(local_order)
            }
        }
    }
}

pub(super) fn file_tree_operation_fold_position(
    operation: &StoredFileTreeOperation,
) -> FileTreeFoldPosition {
    match (operation.relay_sequence, operation.local_order) {
        (Some(relay_sequence), _) => FileTreeFoldPosition::Confirmed(relay_sequence),
        (None, local_order) => FileTreeFoldPosition::Unsent(local_order.unwrap_or(0)),
    }
}

pub(crate) fn facets_operation_from_stored(
    operation: &StoredFileTreeOperation,
) -> Result<FacetsTreeOperation, FilesRuntimeError> {
    FacetsTreeOperation::received(
        FacetsTimestamp::new(
            facets_actor_id(&operation.actor_id)?,
            file_tree_operation_fold_position(operation).kernel_counter(),
        )
        .map_err(file_tree_error)?,
        facets_node_id(&operation.parent_node_id)?,
        FacetsTreeMetadata::new(
            facets_kind_from_store(operation.metadata_kind),
            operation.metadata_display_name.clone(),
            operation.metadata_sibling_order_key.clone(),
        )
        .map_err(file_tree_error)?,
        facets_node_id(&operation.child_node_id)?,
    )
    .map_err(file_tree_error)
}

pub(super) fn facets_actor_id(value: &str) -> Result<FacetsActorId, FilesRuntimeError> {
    FacetsActorId::new(value.to_string()).map_err(file_tree_error)
}

fn facets_node_id(value: &str) -> Result<FacetsNodeId, FilesRuntimeError> {
    FacetsNodeId::new(value.to_string()).map_err(file_tree_error)
}

fn facets_kind_from_store(kind: FileTreeNodeKind) -> FacetsNodeKind {
    match kind {
        FileTreeNodeKind::SpaceRoot | FileTreeNodeKind::Folder => FacetsNodeKind::Folder,
        FileTreeNodeKind::File => FacetsNodeKind::File,
        FileTreeNodeKind::Trash => FacetsNodeKind::Trash,
    }
}

fn store_kind_from_facets(kind: &FacetsNodeKind) -> FileTreeNodeKind {
    match kind {
        FacetsNodeKind::Folder => FileTreeNodeKind::Folder,
        FacetsNodeKind::File => FileTreeNodeKind::File,
        FacetsNodeKind::Trash => FileTreeNodeKind::Trash,
    }
}

fn reject_file_parent(parent: &StoredFileTreeNode) -> Result<(), FilesRuntimeError> {
    if matches!(
        parent.node_kind,
        FileTreeNodeKind::File | FileTreeNodeKind::Trash
    ) {
        return Err(FilesRuntimeError::Store(
            StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            },
        ));
    }
    Ok(())
}

fn reject_file_tree_mutation_target(node: &StoredFileTreeNode) -> Result<(), FilesRuntimeError> {
    if matches!(
        node.node_kind,
        FileTreeNodeKind::SpaceRoot | FileTreeNodeKind::Trash
    ) || is_linked_folder_node_id(&node.node_id)
    {
        return Err(FilesRuntimeError::Store(
            StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            },
        ));
    }
    Ok(())
}

const FILE_TREE_FILE_NODE_PREFIX: &str = "file-tree-node:file:";
const FILES_TREE_FILE_CREATE_MUTATION: &str = "files.tree.file.create";
const FILES_TREE_FILE_BIND_MUTATION: &str = "files.tree.file.bind";
pub(super) const MAX_FILE_TREE_LOCAL_ORDER: u64 = i64::MAX as u64 - 1;

pub(crate) fn deterministic_file_tree_node_id(
    space_id: &facets_sync::SpaceId,
    file_id: &str,
) -> String {
    format!(
        "{FILE_TREE_FILE_NODE_PREFIX}{}",
        facets_crypto::file_tree_identifier_sha256_hex(&format!("{space_id}:{file_id}"))
    )
}

pub(super) fn is_file_tree_file_node_id(node_id: &str) -> bool {
    node_id.starts_with(FILE_TREE_FILE_NODE_PREFIX)
}

pub(super) fn file_tree_root_node_id(space_id: &facets_sync::SpaceId) -> String {
    deterministic_runtime_tree_node_id("space-root", space_id, "root")
}

pub(super) fn file_tree_trash_node_id(space_id: &facets_sync::SpaceId) -> String {
    deterministic_runtime_tree_node_id("trash", space_id, "root")
}

const LINKED_FOLDER_NODE_PREFIXES: [&str; 2] = [
    "file-tree-node:project-folder:",
    "file-tree-node:document-folder:",
];

pub(super) fn is_linked_folder_node_id(node_id: &str) -> bool {
    LINKED_FOLDER_NODE_PREFIXES
        .iter()
        .any(|prefix| node_id.starts_with(prefix))
}

pub(super) fn linked_folder_node_id(
    space_id: &facets_sync::SpaceId,
    link: &super::tree_manifest_projection::FilesFolderLinkV1,
) -> String {
    use super::tree_manifest_projection::FilesFolderLinkV1;
    match link {
        FilesFolderLinkV1::Project { project_id } => {
            deterministic_runtime_tree_node_id("project-folder", space_id, project_id)
        }
        FilesFolderLinkV1::Document {
            project_id,
            document_id,
        } => deterministic_runtime_tree_node_id(
            "document-folder",
            space_id,
            &format!("{project_id}:{document_id}"),
        ),
    }
}

fn deterministic_runtime_tree_node_id(
    kind: &str,
    space_id: &facets_sync::SpaceId,
    seed: &str,
) -> String {
    format!(
        "file-tree-node:{kind}:{}",
        facets_crypto::file_tree_identifier_sha256_hex(&format!("{space_id}:{seed}"))
    )
}

pub(crate) fn file_create_operation_id(
    space_id: &facets_sync::SpaceId,
    file_id: &str,
    actor_id: &str,
) -> String {
    deterministic_file_tree_operation_id(
        actor_id,
        space_id,
        FILES_TREE_FILE_CREATE_MUTATION,
        &format!("create-file:{file_id}"),
    )
}

const FILE_TREE_OPERATION_ID_MARKER: &str = ":file-tree-op:";

pub(crate) fn deterministic_file_tree_operation_id(
    actor_id: &str,
    space_id: &facets_sync::SpaceId,
    mutation_kind: &str,
    client_mutation_id: &str,
) -> String {
    format!(
        "{actor_id}{FILE_TREE_OPERATION_ID_MARKER}{}",
        facets_crypto::file_tree_identifier_sha256_hex(&format!(
            "{space_id}:{space_id}:{mutation_kind}:{client_mutation_id}"
        ))
    )
}

pub(super) fn file_tree_operation_id_in_author_namespace(
    operation_id: &str,
    actor_id: &str,
) -> bool {
    operation_id
        .rsplit_once(FILE_TREE_OPERATION_ID_MARKER)
        .is_some_and(|(namespace, key)| {
            namespace == actor_id
                && key.len() == 64
                && key
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
}

pub(super) fn file_tree_error(_error: FacetsTreeError) -> FilesRuntimeError {
    FilesRuntimeError::Store(StoreError::InvalidAuthorityState {
        cause: facets_store::StoreSyncAuthorityCause::Direct,
    })
}
