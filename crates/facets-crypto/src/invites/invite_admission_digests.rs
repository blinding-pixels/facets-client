use crate::digest::sha256_hex;

pub fn invite_package_sha256_hex(package_bytes: &[u8]) -> String {
    sha256_hex(package_bytes)
}

pub fn invite_admission_payload_binding_sha256_hex(canonical_payload_json: &str) -> String {
    sha256_hex(canonical_payload_json.as_bytes())
}
