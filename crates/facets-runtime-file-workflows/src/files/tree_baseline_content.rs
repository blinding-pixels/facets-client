use std::collections::BTreeMap;

use super::file_content_key_carriage::{
    read_baseline_key_map, write_baseline_key_map, CarriedBaselineKey,
};
use super::tree_manifest_projection::validate_file_tree_operation_metadata;
use super::tree_operation_wire_record::FileTreeOperationWireRecord;
use facets_crypto::FileContentKey;
use facets_files_tree::FacetsTreeBaseline;
use facets_store::{
    FileTreeAdmissionStatus, NewFileTreeOperation, StoreError, StoredFileTreeOperation,
};
use facets_sync::{LengthPrefixedFieldReader, LengthPrefixedFieldWriter};
use serde::{Deserialize, Serialize};

const FILE_TREE_JOIN_STATE_SCHEMA_VERSION: u64 = 2;
const FILE_TREE_CONFIRMED_STATE_SCHEMA_VERSION: u64 = 1;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ConfirmedFileTreeStateV1 {
    schema_version: u64,
    relay_sequence: u64,
    topology: FacetsTreeBaseline,
}

pub(crate) struct FileTreeJoinState {
    pub relay_sequence: u64,
    pub topology: Option<FacetsTreeBaseline>,
    pub operations: Vec<NewFileTreeOperation>,
    pub content_keys: BTreeMap<(String, String), FileContentKey>,
}

pub(crate) fn encode_file_tree_join_state(
    relay_sequence: u64,
    topology: Option<FacetsTreeBaseline>,
    witnesses: &[StoredFileTreeOperation],
    content_keys: &[CarriedBaselineKey],
) -> Result<Vec<u8>, StoreError> {
    if topology.is_some() != (relay_sequence > 0) {
        return Err(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        });
    }
    let mut writer = LengthPrefixedFieldWriter::new();
    writer.push_u64(FILE_TREE_JOIN_STATE_SCHEMA_VERSION);
    writer.push_u64(relay_sequence);
    match &topology {
        Some(topology) => {
            writer.push_u8(1);
            writer.push_field(&serde_json::to_vec(topology).map_err(|_| {
                StoreError::Serialization(
                    facets_store::StoreSerializationFailure::FileTreeJoinStateEncode,
                )
            })?);
        }
        None => writer.push_u8(0),
    }
    writer.push_u64(witnesses.len() as u64);
    for operation in witnesses {
        let relay_sequence_of_operation = operation
            .relay_sequence
            .filter(|position| *position <= relay_sequence)
            .ok_or(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            })?;
        writer.push_u64(relay_sequence_of_operation);
        FileTreeOperationWireRecord::from_signed_operation(
            &super::tree::new_file_tree_operation_from_stored(operation),
        )?
        .write_file_tree_operation_wire_record(&mut writer);
    }
    write_baseline_key_map(&mut writer, content_keys);
    Ok(writer.into_bytes())
}

pub(crate) fn decode_file_tree_join_state(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    space_id: &facets_sync::SpaceId,
    stream_id: &str,
    content: &[u8],
) -> Result<FileTreeJoinState, StoreError> {
    let mut reader = LengthPrefixedFieldReader::new(content);
    let schema_version = reader.read_u64()?;
    let relay_sequence = reader.read_u64()?;
    let topology = match reader.read_u8()? {
        0 => None,
        1 => Some(
            serde_json::from_slice::<FacetsTreeBaseline>(reader.read_field()?).map_err(
                |error| StoreError::InvalidEnvelope {
                    cause: facets_store::StoreEnvelopeCause::FilesJoinStateJsonDecode(
                        error.classify(),
                    ),
                },
            )?,
        ),
        _ => {
            return Err(StoreError::InvalidEnvelope {
                cause: facets_store::StoreEnvelopeCause::Direct,
            })
        }
    };
    let operation_count = reader.read_u64()?;
    let topology_matches_position = match &topology {
        Some(topology) => {
            relay_sequence > 0
                && topology.cut.counter() == relay_sequence
                && topology.tail.is_empty()
        }
        None => relay_sequence == 0 && operation_count == 0,
    };
    if schema_version != FILE_TREE_JOIN_STATE_SCHEMA_VERSION || !topology_matches_position {
        return Err(StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::Direct,
        });
    }
    let mut previous = 0;
    let mut operations = Vec::new();
    for _ in 0..operation_count {
        let operation_relay_sequence = reader.read_u64()?;
        let record =
            FileTreeOperationWireRecord::read_file_tree_operation_wire_record(&mut reader)?;
        if operation_relay_sequence <= previous || operation_relay_sequence > relay_sequence {
            return Err(StoreError::InvalidEnvelope {
                cause: facets_store::StoreEnvelopeCause::Direct,
            });
        }
        previous = operation_relay_sequence;
        let operation = NewFileTreeOperation {
            space_id: space_id.clone(),
            stream_id: stream_id.to_string(),
            operation_id: record.operation_id,
            actor_id: record.actor_id,
            local_order: None,
            relay_sequence: Some(operation_relay_sequence),
            authority_generation: record.authority_generation,
            admission_status: FileTreeAdmissionStatus::Received,
            parent_node_id: record.parent_node_id,
            child_node_id: record.child_node_id,
            metadata_kind: record.metadata_kind,
            metadata_display_name: record.metadata_display_name,
            metadata_sibling_order_key: record.metadata_sibling_order_key,
            metadata_bytes: record.metadata_bytes,
            author_signature: Some(record.author_signature),
            envelope_sequence: None,
        };
        validate_file_tree_operation_metadata(
            diagnostics,
            operation.metadata_kind,
            &operation.metadata_display_name,
            &operation.metadata_sibling_order_key,
            &operation.metadata_bytes,
        )?;
        operations.push(operation);
    }
    let content_keys = read_baseline_key_map(&mut reader)?;
    reader.finish()?;
    Ok(FileTreeJoinState {
        relay_sequence,
        topology,
        operations,
        content_keys,
    })
}

pub(crate) fn encode_confirmed_file_tree_state(
    relay_sequence: u64,
    topology: FacetsTreeBaseline,
) -> Result<Vec<u8>, StoreError> {
    serde_json::to_vec(&ConfirmedFileTreeStateV1 {
        schema_version: FILE_TREE_CONFIRMED_STATE_SCHEMA_VERSION,
        relay_sequence,
        topology,
    })
    .map_err(|_| {
        StoreError::Serialization(
            facets_store::StoreSerializationFailure::ConfirmedFileTreeStateEncode,
        )
    })
}

pub(crate) fn decode_confirmed_file_tree_state(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    relay_sequence: u64,
    bytes: &[u8],
) -> Result<FacetsTreeBaseline, StoreError> {
    let state: ConfirmedFileTreeStateV1 =
        serde_json::from_slice(bytes).map_err(|error| { diagnostics.record_runtime_local_cause(facets_runtime_foundation::RuntimeDiagnosticStage::FILES_TREE_ADMISSION, facets_runtime_foundation::RuntimeDiagnosticErrorClass::STORE_AUTHORITY_CONFIRMED_FILE_TREE_DECODE, crate::JsonFailureSite::SyncCauseJson.class(error.classify()), false); StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct } })?;
    if state.schema_version != FILE_TREE_CONFIRMED_STATE_SCHEMA_VERSION
        || state.relay_sequence != relay_sequence
        || state.topology.cut.counter() != relay_sequence
        || !state.topology.tail.is_empty()
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(state.topology)
}

pub(crate) fn stored_file_tree_operation_for_projection(
    operation: &NewFileTreeOperation,
) -> StoredFileTreeOperation {
    StoredFileTreeOperation {
        space_id: operation.space_id.clone(),
        stream_id: operation.stream_id.clone(),
        operation_id: operation.operation_id.clone(),
        actor_id: operation.actor_id.clone(),
        local_order: operation.local_order,
        relay_sequence: operation.relay_sequence,
        authority_generation: operation.authority_generation,
        admission_status: operation.admission_status,
        admitted_at_unix_ms: 0,
        parent_node_id: operation.parent_node_id.clone(),
        child_node_id: operation.child_node_id.clone(),
        metadata_kind: operation.metadata_kind,
        metadata_display_name: operation.metadata_display_name.clone(),
        metadata_sibling_order_key: operation.metadata_sibling_order_key.clone(),
        metadata_bytes: operation.metadata_bytes.clone(),
        author_signature: operation.author_signature.clone(),
        envelope_sequence: operation.envelope_sequence,
        applied_at_unix_ms: 0,
    }
}

#[cfg(any(test, feature = "test-support"))]
pub fn empty_file_tree_join_state_for_test(relay_sequence: u64) -> Vec<u8> {
    let publisher = facets_files_tree::FacetsActorId::new("device-a").unwrap();
    let topology = (relay_sequence > 0).then(|| {
        facets_files_tree::FacetsTree::new(publisher.clone()).confirmed_baseline(
            facets_files_tree::FacetsTimestamp::new(publisher, relay_sequence).unwrap(),
        )
    });
    encode_file_tree_join_state(relay_sequence, topology, &[], &[]).unwrap()
}
