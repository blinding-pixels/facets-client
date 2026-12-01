use facets_store::{AuthorityGrantSourceKind, StoreError};

pub(crate) fn authority_grant_source_already_applied(
    store: &mut dyn crate::LocalRuntimeStore,
    space_id: &facets_sync::SpaceId,
    source_kind: AuthorityGrantSourceKind,
    source_record_id: &str,
) -> Result<bool, StoreError> {
    if source_record_id.trim().is_empty() {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: facets_store::StoreInviteAdmissionCause::Direct,
        });
    }
    Ok(store
        .load_authority_grant_provenance_records(space_id)?
        .into_iter()
        .any(|record| {
            record.source_kind == source_kind && record.source_record_id == source_record_id
        }))
}

pub(crate) fn member_return_approval_id(request_id: &str) -> String {
    format!(
        "{}{request_id}",
        facets_store::DEVICE_ADMISSION_APPROVAL_ID_PREFIX
    )
}

pub(crate) fn member_return_request_already_applied(
    store: &mut dyn crate::LocalRuntimeStore,
    request: &facets_store::StoredDeviceAdmissionRequestRecord,
) -> Result<bool, StoreError> {
    authority_grant_source_already_applied(
        store,
        &request.space_id,
        AuthorityGrantSourceKind::DeviceAdmissionApproval,
        &member_return_approval_id(&request.request_id),
    )
}
