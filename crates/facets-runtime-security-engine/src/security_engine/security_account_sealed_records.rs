use facets_crypto::{
    AccountSealedRecordError, AccountSealedRecordKind, LocalRootSecret, Zeroizing,
};

pub fn open_own_account_record(
    local_root: &LocalRootSecret,
    kind: AccountSealedRecordKind,
    revision: u64,
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, AccountSealedRecordError> {
    facets_crypto::open_account_record(local_root, kind, revision, sealed)
}

pub fn seal_own_account_record(
    local_root: &LocalRootSecret,
    kind: AccountSealedRecordKind,
    revision: u64,
    plaintext: &[u8],
) -> Result<Vec<u8>, AccountSealedRecordError> {
    facets_crypto::seal_account_record(local_root, kind, revision, plaintext)
}

pub fn own_account_record_locator(
    local_root: &LocalRootSecret,
    kind: AccountSealedRecordKind,
) -> Option<String> {
    facets_crypto::account_sealed_record_locator(local_root, kind)
}

pub fn own_account_record_client_mutation_id(
    local_root: &LocalRootSecret,
    kind: AccountSealedRecordKind,
    expected_revision: u64,
    plaintext: &[u8],
) -> String {
    facets_crypto::account_sealed_record_client_mutation_id(
        local_root,
        kind,
        expected_revision,
        plaintext,
    )
}
