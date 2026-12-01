use crate::validation::required_text_is_invalid;
use std::collections::BTreeSet;

use serde::{de::DeserializeOwned, Deserialize, Serialize};

pub const STRUCTURE_SNAPSHOT_SCHEMA_V2: &str = "facets.space-project-structure.snapshot.v2";
pub const PROJECT_DOCUMENT_BINDING_PREFIX: &str = "project-document:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureSnapshotV2CodecError {
    Malformed {
        cause: StructureSnapshotV2MalformedCause,
    },
    WrongSchema,
    ScopeMismatch,
    ZeroEpoch,
    EpochMismatch,
    InvalidGeneration,
    InvalidProject,
    InvalidBinding,
    DuplicateBinding,
    InvalidDocumentSet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureSnapshotV2MalformedCause {
    Direct,
    Encode(serde_json::error::Category),
    Decode(serde_json::error::Category),
    ClaimedCarrierDecode(serde_json::error::Category),
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StructureSnapshotSpaceV1 {
    pub space_id: facets_sync::SpaceId,
    pub display_name: String,
    pub color_tone: String,
    pub is_visible: bool,
    pub owner_account_subject: String,
}

impl std::fmt::Debug for StructureSnapshotSpaceV1 {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StructureSnapshotSpaceV1")
            .field("space_id", &self.space_id)
            .field("display_name", &self.display_name)
            .field("color_tone", &self.color_tone)
            .field("is_visible", &self.is_visible)
            .field("owner_account_subject", &"redacted")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StructureSnapshotProjectV1 {
    pub project_id: String,
    pub space_id: facets_sync::SpaceId,
    pub display_name: String,
    pub is_pinned: bool,
    pub is_accessible: bool,
    pub visible_order: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StructureSnapshotSurfaceBindingV1 {
    pub binding_key: String,
    pub stream_id: String,
    pub display_id: String,
    pub source_project_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StructureSnapshotV2 {
    pub schema: String,
    pub space_id: facets_sync::SpaceId,
    pub snapshot_epoch: u64,
    pub native_history_generation: String,
    pub native_receive_cursor: u64,
    pub space: StructureSnapshotSpaceV1,
    pub projects: Vec<StructureSnapshotProjectV1>,
    pub surface_bindings: Vec<StructureSnapshotSurfaceBindingV1>,
    pub document_baseline: StructureSnapshotDocumentBaselineV2,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StructureSnapshotDocumentBaselineV2 {
    pub epoch: u64,
    pub document_history_generation: String,
    pub receive_cursor: u64,
    pub document_ids: Vec<String>,
}

pub fn encode_structure_snapshot_v2(
    snapshot: &StructureSnapshotV2,
) -> Result<Vec<u8>, StructureSnapshotV2CodecError> {
    validate_structure_snapshot_v2(snapshot)?;
    serde_json::to_vec(snapshot).map_err(|error| StructureSnapshotV2CodecError::Malformed {
        cause: StructureSnapshotV2MalformedCause::Encode(error.classify()),
    })
}

pub fn decode_structure_snapshot_v2(
    expected_space_id: &facets_sync::SpaceId,
    encoded: &[u8],
) -> Result<StructureSnapshotV2, StructureSnapshotV2CodecError> {
    let snapshot = decode_structure_snapshot_v2_carrier(encoded)?;
    if snapshot.space_id != *expected_space_id {
        return Err(StructureSnapshotV2CodecError::ScopeMismatch);
    }
    Ok(snapshot)
}

pub fn decode_structure_snapshot_v2_carrier(
    encoded: &[u8],
) -> Result<StructureSnapshotV2, StructureSnapshotV2CodecError> {
    let snapshot = serde_json::from_slice::<StructureSnapshotV2>(encoded).map_err(|error| {
        StructureSnapshotV2CodecError::Malformed {
            cause: StructureSnapshotV2MalformedCause::Decode(error.classify()),
        }
    })?;
    validate_structure_snapshot_v2(&snapshot)?;
    Ok(snapshot)
}

pub fn decode_structure_snapshot_v2_carrier_if_present(
    encoded: &[u8],
) -> Result<Option<StructureSnapshotV2>, StructureSnapshotV2CodecError> {
    let value = match serde_json::from_slice::<serde_json::Value>(encoded) {
        Ok(value) => value,
        Err(error) => {
            if claims_structure_snapshot_v2(encoded) {
                return Err(StructureSnapshotV2CodecError::Malformed {
                    cause: StructureSnapshotV2MalformedCause::ClaimedCarrierDecode(
                        error.classify(),
                    ),
                });
            }
            return Ok(None);
        }
    };
    if value.get("schema").and_then(serde_json::Value::as_str) != Some(STRUCTURE_SNAPSHOT_SCHEMA_V2)
    {
        return Ok(None);
    }
    decode_structure_snapshot_v2_carrier(encoded).map(Some)
}

fn claims_structure_snapshot_v2(mut encoded: &[u8]) -> bool {
    encoded = trim_json_whitespace(encoded);
    if encoded.first() != Some(&b'{') {
        return false;
    }
    encoded = &encoded[1..];
    loop {
        encoded = trim_json_whitespace(encoded);
        if encoded.first() == Some(&b'}') {
            return false;
        }
        let Some((key, key_bytes)) = decode_json_prefix::<String>(encoded) else {
            return false;
        };
        encoded = trim_json_whitespace(&encoded[key_bytes..]);
        if encoded.first() != Some(&b':') {
            return false;
        }
        encoded = trim_json_whitespace(&encoded[1..]);
        if key == "schema" {
            return decode_json_prefix::<String>(encoded)
                .is_some_and(|(schema, _)| schema == STRUCTURE_SNAPSHOT_SCHEMA_V2);
        }
        let Some((_, value_bytes)) = decode_json_prefix::<serde_json::Value>(encoded) else {
            return false;
        };
        encoded = trim_json_whitespace(&encoded[value_bytes..]);
        if encoded.first() != Some(&b',') {
            return false;
        }
        encoded = &encoded[1..];
    }
}

fn decode_json_prefix<T: DeserializeOwned>(encoded: &[u8]) -> Option<(T, usize)> {
    let mut values = serde_json::Deserializer::from_slice(encoded).into_iter::<T>();
    match values.next()? {
        Ok(value) => Some((value, values.byte_offset())),
        Err(serde_json::Error { .. }) => None,
    }
}

fn trim_json_whitespace(mut encoded: &[u8]) -> &[u8] {
    while matches!(encoded.first(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
        encoded = &encoded[1..];
    }
    encoded
}

pub fn validate_structure_snapshot_v2(
    snapshot: &StructureSnapshotV2,
) -> Result<(), StructureSnapshotV2CodecError> {
    if snapshot.schema != STRUCTURE_SNAPSHOT_SCHEMA_V2 {
        return Err(StructureSnapshotV2CodecError::WrongSchema);
    }
    if snapshot.snapshot_epoch == 0 || snapshot.document_baseline.epoch == 0 {
        return Err(StructureSnapshotV2CodecError::ZeroEpoch);
    }
    if snapshot.snapshot_epoch != snapshot.document_baseline.epoch {
        return Err(StructureSnapshotV2CodecError::EpochMismatch);
    }
    if required_text_is_invalid(&snapshot.native_history_generation)
        || required_text_is_invalid(&snapshot.document_baseline.document_history_generation)
    {
        return Err(StructureSnapshotV2CodecError::InvalidGeneration);
    }
    if snapshot.space.display_name.contains('\0')
        || snapshot.space.color_tone.contains('\0')
        || snapshot.space.owner_account_subject.contains('\0')
    {
        return Err(StructureSnapshotV2CodecError::Malformed {
            cause: StructureSnapshotV2MalformedCause::Direct,
        });
    }
    if snapshot.space_id.contains('\0')
        || snapshot.space.space_id.contains('\0')
        || snapshot.space_id != snapshot.space.space_id
    {
        return Err(StructureSnapshotV2CodecError::ScopeMismatch);
    }
    let mut project_ids = BTreeSet::new();
    for project in &snapshot.projects {
        if project.space_id != snapshot.space_id
            || required_text_is_invalid(&project.project_id)
            || project.display_name.contains('\0')
            || !project_ids.insert(project.project_id.as_str())
        {
            return Err(StructureSnapshotV2CodecError::InvalidProject);
        }
    }
    let mut binding_keys = BTreeSet::new();
    let mut bound_document_ids = Vec::new();
    for binding in &snapshot.surface_bindings {
        validate_structure_snapshot_surface_binding(
            &facets_sync::ScopeId::for_space(&snapshot.space_id),
            binding,
        )?;
        if !project_ids.contains(binding.source_project_id.as_str()) {
            return Err(StructureSnapshotV2CodecError::InvalidBinding);
        }
        if !binding_keys.insert(binding.binding_key.as_str()) {
            return Err(StructureSnapshotV2CodecError::DuplicateBinding);
        }
        if binding
            .binding_key
            .starts_with(PROJECT_DOCUMENT_BINDING_PREFIX)
        {
            bound_document_ids.push(binding.stream_id.clone());
        }
    }
    bound_document_ids.sort();
    if bound_document_ids.windows(2).any(|pair| pair[0] == pair[1])
        || snapshot.document_baseline.document_ids != bound_document_ids
        || snapshot
            .document_baseline
            .document_ids
            .iter()
            .any(|document_id| required_text_is_invalid(document_id))
    {
        return Err(StructureSnapshotV2CodecError::InvalidDocumentSet);
    }
    Ok(())
}

pub fn validate_structure_snapshot_surface_binding(
    scope_id: &facets_sync::ScopeId,
    binding: &StructureSnapshotSurfaceBindingV1,
) -> Result<(), StructureSnapshotV2CodecError> {
    let expected_stream_prefix = format!("local-surface:{scope_id}:");
    let mut parts = binding.binding_key.split(':');
    let family = parts.next();
    let binding_space_id = parts.next();
    let source_project_id = parts.next();
    let display_id = parts.next();
    if family != Some("project-document")
        || binding_space_id != Some(scope_id)
        || source_project_id != Some(binding.source_project_id.as_str())
        || display_id != Some(binding.display_id.as_str())
        || parts.next().is_some()
        || binding.binding_key.contains('\0')
        || binding.stream_id.contains('\0')
        || required_text_is_invalid(&binding.source_project_id)
        || required_text_is_invalid(&binding.display_id)
        || !binding.stream_id.starts_with(&expected_stream_prefix)
        || binding.stream_id.len() == expected_stream_prefix.len()
    {
        return Err(StructureSnapshotV2CodecError::InvalidBinding);
    }
    Ok(())
}
