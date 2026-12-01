#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellMutationScope {
    Account,
    Space(facets_sync::SpaceId),
}

impl ShellMutationScope {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Account => "account",
            Self::Space(space_id) => space_id.as_str(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellMutationRequest {
    pub scope: ShellMutationScope,
    pub client_mutation_id: facets_crypto::ClientMutationId,
    pub mutation_kind: String,
    request_sha256: String,
}

impl ShellMutationRequest {
    pub fn new(
        scope: ShellMutationScope,
        client_mutation_id: facets_crypto::ClientMutationId,
        mutation_kind: impl Into<String>,
        request_content: serde_json::Value,
    ) -> Self {
        let mutation_kind = mutation_kind.into();
        Self {
            scope,
            client_mutation_id,
            request_sha256: facets_crypto::shell_mutation_request_sha256_hex(
                &mutation_kind,
                request_content.to_string().as_bytes(),
            ),
            mutation_kind,
        }
    }

    pub(crate) fn request_sha256(&self) -> &str {
        &self.request_sha256
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewShellMutationLedgerEntry {
    pub request: ShellMutationRequest,
    pub shell_state_generation: u64,
    pub response_envelope_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredShellMutationLedgerEntry {
    pub client_mutation_id: String,
    pub mutation_kind: String,
    pub shell_state_generation: u64,
    pub response_envelope_json: String,
    pub committed_at_unix_ms: u64,
}
