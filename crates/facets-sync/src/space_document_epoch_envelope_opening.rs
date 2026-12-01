use facets_crypto::{
    open_project_document_epoch_body, DocumentEpochEnvelopeError, EncryptedDocumentEpochBody,
    OpenedProjectDocumentEpochBody, SpaceDocumentEpochKey,
};

use crate::{space_document_epoch_coordinates, ProtectedSyncBody, RelaySignedHeader, SyncEnvelope};

pub fn open_space_document_epoch_envelope(
    key: &SpaceDocumentEpochKey,
    envelope: &SyncEnvelope,
    header: &RelaySignedHeader,
) -> Result<OpenedProjectDocumentEpochBody, DocumentEpochEnvelopeError> {
    let ProtectedSyncBody::SpaceDocumentEpoch { nonce, ciphertext } = &envelope.protected_body
    else {
        return Err(DocumentEpochEnvelopeError::InvalidBody);
    };
    open_project_document_epoch_body(
        key,
        &space_document_epoch_coordinates(&envelope.scope_id, &envelope.stream_id, header),
        &EncryptedDocumentEpochBody {
            nonce: *nonce,
            ciphertext: ciphertext.clone(),
        },
    )
}
