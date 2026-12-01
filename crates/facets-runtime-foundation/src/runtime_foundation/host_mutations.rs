use facets_store::{
    NewShellMutationLedgerEntry, ShellMutationLedgerStore, ShellMutationRequest, StoreError,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_HOST_MUTATION_GENERATION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostMutationEnvelope<TPayload> {
    pub status: String,
    pub client_mutation_id: String,
    pub mutation_kind: String,
    pub generation: u64,
    pub payload: Option<TPayload>,
    pub unavailable_reason: Option<String>,
}

pub fn next_host_mutation_generation() -> u64 {
    NEXT_HOST_MUTATION_GENERATION.fetch_add(1, Ordering::Relaxed)
}

pub fn validate_host_client_mutation_id(
    client_mutation_id: &str,
) -> Result<facets_crypto::ClientMutationId, StoreError> {
    let Ok(client_mutation_id) = facets_crypto::ClientMutationId::parse(client_mutation_id) else {
        return Err(StoreError::Validation(
            facets_store::StoreValidationFailure::HostClientMutationIdRequired,
        ));
    };
    Ok(client_mutation_id)
}

pub fn load_replayed_host_mutation_generation(
    store: &mut dyn ShellMutationLedgerStore,
    request: &ShellMutationRequest,
) -> Result<Option<u64>, StoreError> {
    Ok(store
        .load_shell_mutation_replay(request)?
        .map(|stored| stored.shell_state_generation))
}

pub fn load_replayed_host_mutation_payload<TPayload: DeserializeOwned>(
    store: &mut dyn ShellMutationLedgerStore,
    request: &ShellMutationRequest,
) -> Result<Option<TPayload>, StoreError> {
    let Some(stored) = store.load_shell_mutation_replay(request)? else {
        return Ok(None);
    };
    Ok(parse_host_mutation_envelope::<TPayload>(&stored.response_envelope_json)?.payload)
}

pub fn record_applied_host_mutation(
    store: &mut dyn ShellMutationLedgerStore,
    request: ShellMutationRequest,
) -> Result<u64, StoreError> {
    record_applied_host_mutation_with_payload::<()>(store, request, None)
}

pub fn record_applied_host_mutation_with_payload<TPayload: Serialize>(
    store: &mut dyn ShellMutationLedgerStore,
    request: ShellMutationRequest,
    payload: Option<TPayload>,
) -> Result<u64, StoreError> {
    let entry = new_applied_host_mutation_entry_with_payload(request, payload)?;
    let generation = entry.shell_state_generation;
    store.record_host_mutation_ledger_entry(entry)?;
    Ok(generation)
}

pub fn new_applied_host_mutation_entry(
    request: ShellMutationRequest,
) -> Result<NewShellMutationLedgerEntry, StoreError> {
    new_applied_host_mutation_entry_with_payload::<()>(request, None)
}

fn new_applied_host_mutation_entry_with_payload<TPayload: Serialize>(
    request: ShellMutationRequest,
    payload: Option<TPayload>,
) -> Result<NewShellMutationLedgerEntry, StoreError> {
    let generation = next_host_mutation_generation();
    let response_envelope_json = serialize_host_mutation_envelope(&HostMutationEnvelope {
        status: "applied".to_string(),
        client_mutation_id: request.client_mutation_id.as_str().to_owned(),
        mutation_kind: request.mutation_kind.clone(),
        generation,
        payload,
        unavailable_reason: None,
    })?;
    Ok(NewShellMutationLedgerEntry {
        request,
        shell_state_generation: generation,
        response_envelope_json,
    })
}

pub fn parse_host_mutation_envelope<TPayload: DeserializeOwned>(
    json: &str,
) -> Result<HostMutationEnvelope<TPayload>, StoreError> {
    serde_json::from_str(json).map_err(|_| {
        StoreError::Serialization(
            facets_store::StoreSerializationFailure::InvalidHostMutationEnvelopeJson,
        )
    })
}

pub fn serialize_host_mutation_envelope<TPayload: Serialize>(
    envelope: &HostMutationEnvelope<TPayload>,
) -> Result<String, StoreError> {
    serde_json::to_string(envelope).map_err(|_| {
        StoreError::Serialization(
            facets_store::StoreSerializationFailure::InvalidHostMutationEnvelopePayload,
        )
    })
}
