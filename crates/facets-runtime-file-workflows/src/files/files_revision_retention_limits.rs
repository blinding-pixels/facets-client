pub const MAX_ENCRYPTED_FILE_FRAME_BYTES: usize =
    facets_crypto::MAX_ENCRYPTED_FILE_FRAME_BYTES as usize;
pub const MAX_CLOUD_FILE_REVISION_BYTES: usize =
    facets_sync::relay::transport::object_broker::MAX_CLOUD_FILE_REVISION_BYTES as usize;
pub(crate) const FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES: usize =
    facets_crypto::FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES as usize;
pub(crate) const FILE_ENCRYPTION_FRAME_NONCE_BYTES: usize =
    facets_crypto::FILE_ENCRYPTION_FRAME_NONCE_BYTES as usize;
pub(crate) const FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES: usize =
    facets_crypto::FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES as usize;

pub(crate) fn file_fits_cloud_revision_limit(file_plaintext_size_bytes: u64) -> bool {
    facets_crypto::encrypted_file_revision_size(file_plaintext_size_bytes).is_some_and(|size| {
        size <= facets_sync::relay::transport::object_broker::MAX_CLOUD_FILE_REVISION_BYTES
    })
}
