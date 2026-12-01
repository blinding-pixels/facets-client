#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LocalChangeSyncWake {
    RefreshOnly,
    Lane {
        scope_id: facets_sync::ScopeId,
        stream_id: String,
    },
    AllScopes,
}

pub fn local_document_lane_sync_wake(
    runtime: &facets_runtime::FacetsRuntime,
    space_id: &facets_sync::SpaceId,
) -> LocalChangeSyncWake {
    let Ok(grant) = runtime.current_local_surface_grant(space_id) else {
        return LocalChangeSyncWake::RefreshOnly;
    };
    LocalChangeSyncWake::Lane {
        scope_id: grant.scope_id,
        stream_id: facets_runtime::space_document_lane_id(space_id),
    }
}

pub fn local_document_mutation_sync_wake(
    runtime: &facets_runtime::FacetsRuntime,
    response: &facets_ipc::DocumentMutationResultDto,
) -> LocalChangeSyncWake {
    if response.unavailable_reason.is_none() && response.stream_id.is_some() {
        local_document_lane_sync_wake(runtime, &response.space_id)
    } else {
        LocalChangeSyncWake::RefreshOnly
    }
}

pub fn local_created_document_sync_wake(
    runtime: &facets_runtime::FacetsRuntime,
    response: &facets_ipc::CreateProjectDocumentResponseDto,
) -> LocalChangeSyncWake {
    match response.document.as_ref() {
        Some(document) => local_document_lane_sync_wake(runtime, &document.space_id),
        None => LocalChangeSyncWake::RefreshOnly,
    }
}

pub fn local_bridge_change_sync_wake(
    runtime: &facets_runtime::FacetsRuntime,
    command: &str,
    response: &serde_json::Value,
) -> LocalChangeSyncWake {
    match command {
        crate::FACETS_ACCOUNT_SET_SETTING => LocalChangeSyncWake::RefreshOnly,
        crate::FACETS_DOCUMENTS_CREATE_PROJECT_DOCUMENT => {
            if let Ok(created) = serde_json::from_value(response.clone()) {
                return local_created_document_sync_wake(runtime, &created);
            }
            LocalChangeSyncWake::AllScopes
        }
        crate::FACETS_DOCUMENTS_SAVE_DOCUMENT_UPDATE
        | crate::FACETS_DOCUMENTS_DELETE_PROJECT_DOCUMENT => {
            if let Ok(mutation) = serde_json::from_value(response.clone()) {
                return local_document_mutation_sync_wake(runtime, &mutation);
            }
            LocalChangeSyncWake::AllScopes
        }
        _ => LocalChangeSyncWake::AllScopes,
    }
}

pub fn local_operational_change_sync_wake(
    response: &facets_ipc::SpaceOperationalSurfaceMutationResultDto,
    transport_grant: Option<facets_runtime::SpaceSyncGrant>,
) -> LocalChangeSyncWake {
    if response.unavailable_reason.is_some() {
        return LocalChangeSyncWake::RefreshOnly;
    }
    match transport_grant {
        Some(grant) if grant.space_id == response.space_id => LocalChangeSyncWake::Lane {
            scope_id: grant.scope_id,
            stream_id: grant.stream_id,
        },
        Some(_) | None => LocalChangeSyncWake::AllScopes,
    }
}
