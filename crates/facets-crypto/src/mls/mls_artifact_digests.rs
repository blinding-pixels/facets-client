use crate::digest::sha256_hex;

pub fn mls_key_package_sha256_hex(key_package_bytes: &[u8]) -> String {
    sha256_hex(key_package_bytes)
}

pub fn mls_commit_sha256_hex(commit_bytes: &[u8]) -> String {
    sha256_hex(commit_bytes)
}
