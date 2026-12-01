use rand_core::{OsRng, RngCore};

use super::{LocalRootDerivation, LocalRootSecret};

pub fn compute_vault_lineage_id(local_root: &LocalRootSecret) -> String {
    let digest = local_root.derive(LocalRootDerivation::VaultLineageId);
    let mut lineage_id = String::from("lineage-");
    for byte in digest.iter() {
        lineage_id.push_str(&format!("{byte:02x}"));
    }
    lineage_id
}

pub fn generate_vault_id() -> String {
    generate_prefixed_id("vault")
}

pub fn generate_prefixed_id(prefix: &str) -> String {
    let mut bytes = [0_u8; 16];
    OsRng.fill_bytes(&mut bytes);
    let mut id = format!("{prefix}-");
    for byte in bytes {
        id.push_str(&format!("{byte:02x}"));
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_lineage_id_is_the_tagged_hkdf_of_the_local_root() {
        let local_root = LocalRootSecret::from_bytes(vec![7_u8; 32]).expect("test root");
        let lineage_id = compute_vault_lineage_id(&local_root);

        assert_eq!(
            lineage_id,
            "lineage-6a606429a5415a3ec6bb1dc491afc94523c7c494673282468ed2bd7f5f5ac228"
        );
        assert_ne!(
            lineage_id,
            "lineage-50fe151ccd00ef0695f7a9c36287582a4c22a0214d7dcf00610b4e8170aef477"
        );
    }
}
