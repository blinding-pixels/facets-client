use super::tree_sync_transport::FilesTreeOperationRejection;
use facets_runtime_foundation::membership_policy::MembershipLifecycle;
use facets_store::{NewFileTreeOperation, SyncDeviceAuthority, SyncStreamAuthorityState};

const FILE_TREE_OPERATION_AUTHOR_SIGNATURE_DOMAIN: &[u8] = b"facets.files.tree.operation.author.v3";

pub(crate) fn file_tree_operation_author_signing_message(
    operation: &NewFileTreeOperation,
) -> Vec<u8> {
    let authority_generation = operation.authority_generation.to_be_bytes();
    [
        FILE_TREE_OPERATION_AUTHOR_SIGNATURE_DOMAIN,
        operation.space_id.as_bytes(),
        operation.stream_id.as_bytes(),
        operation.operation_id.as_bytes(),
        operation.actor_id.as_bytes(),
        authority_generation.as_slice(),
        operation.parent_node_id.as_bytes(),
        operation.child_node_id.as_bytes(),
        operation.metadata_display_name.as_bytes(),
        operation.metadata_sibling_order_key.as_bytes(),
        operation.metadata_bytes.as_slice(),
    ]
    .into_iter()
    .flat_map(|part| {
        let length = (part.len() as u64).to_be_bytes();
        length.into_iter().chain(part.iter().copied())
    })
    .collect()
}

pub(crate) fn file_tree_operation_author_signature_rejection(
    store: &super::FilesStoreHandle,
    authority: &SyncStreamAuthorityState,
    operation: &NewFileTreeOperation,
) -> Option<FilesTreeOperationRejection> {
    let Some(signature) = operation
        .author_signature
        .as_deref()
        .filter(|signature| !signature.is_empty())
    else {
        return Some(FilesTreeOperationRejection::AuthorSignatureMissing);
    };
    let Some(author) = author_device_authority(
        authority,
        &operation.actor_id,
        operation.authority_generation,
    ) else {
        return Some(FilesTreeOperationRejection::AuthorDeviceUnknown);
    };
    facets_crypto::verify_openmls_device_authority(
        &author.signing_public_key,
        &file_tree_operation_author_signing_message(operation),
        signature,
    )
    .err()
    .map(|error| {
        store.record_failure(
            crate::RuntimeDiagnosticStage::FILES_TREE_OPERATION_BOUND,
            crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_OPERATION_AUTHOR_SIGNATURE_INVALID,
            facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
        );
        FilesTreeOperationRejection::AuthorSignatureInvalid
    })
}

fn author_device_authority<'authority>(
    authority: &'authority SyncStreamAuthorityState,
    actor_id: &str,
    epoch: u64,
) -> Option<&'authority SyncDeviceAuthority> {
    let mut granted = authority.devices.iter().filter(|device| {
        device.device_id == actor_id
            && !device.signing_public_key.is_empty()
            && MembershipLifecycle::epoch_is_active(
                device.granted_at_epoch,
                device.revoked_at_epoch,
                epoch,
            )
    });
    let device = granted.next()?;
    granted.next().is_none().then_some(device)
}
