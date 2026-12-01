use crate::digest::{purpose_sha256_hasher, sha256, sha256_hex};

purpose_sha256_hasher!(SyncEnvelopeContentIdentityHasher);

purpose_sha256_hasher!(SyncProtectedBodyHasher);

purpose_sha256_hasher!(OpaqueUpdateCompactionHasher);

pub fn membership_reconciliation_proof_sha256(encoded: &[u8]) -> [u8; 32] {
    sha256(encoded)
}

pub fn space_admission_document_part_sha256(sealed_part: &[u8]) -> [u8; 32] {
    sha256(sealed_part)
}

pub fn authority_frontier_metadata_sha256_hex(canonical_metadata_json: &[u8]) -> String {
    sha256_hex(canonical_metadata_json)
}

pub fn opaque_update_sha256_hex(update_bytes: &[u8]) -> String {
    sha256_hex(update_bytes)
}

pub fn document_search_part_sha256_hex(part_text: &[u8]) -> String {
    sha256_hex(part_text)
}

pub fn document_lane_update_sha256(update_bytes: &[u8]) -> [u8; 32] {
    sha256(update_bytes)
}

pub fn structure_snapshot_content_sha256(content: &[u8]) -> [u8; 32] {
    sha256(content)
}

pub fn structure_snapshot_content_sha256_hex(content: &[u8]) -> String {
    sha256_hex(content)
}

pub fn structure_snapshot_origin_sha256_hex(coordinates: &str) -> String {
    sha256_hex(coordinates.as_bytes())
}
