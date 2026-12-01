use facets_store::{FileTreeNodeKind, NewFileTreeOperation, StoreError};
use facets_sync::{LengthPrefixedFieldError, LengthPrefixedFieldReader, LengthPrefixedFieldWriter};

pub(super) struct FileTreeOperationWireRecord {
    pub(super) operation_id: String,
    pub(super) actor_id: String,
    pub(super) authority_generation: u64,
    pub(super) parent_node_id: String,
    pub(super) child_node_id: String,
    pub(super) metadata_kind: FileTreeNodeKind,
    pub(super) metadata_display_name: String,
    pub(super) metadata_sibling_order_key: String,
    pub(super) metadata_bytes: Vec<u8>,
    pub(super) author_signature: Vec<u8>,
}

impl std::fmt::Debug for FileTreeOperationWireRecord {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FileTreeOperationWireRecord")
            .field("operation_id", &self.operation_id)
            .field("actor_id", &self.actor_id)
            .field("authority_generation", &self.authority_generation)
            .field("metadata_kind", &self.metadata_kind)
            .field("metadata_bytes", &"<redacted>")
            .field("author_signature", &self.author_signature.len())
            .finish()
    }
}

impl FileTreeOperationWireRecord {
    pub(super) fn from_signed_operation(
        operation: &NewFileTreeOperation,
    ) -> Result<Self, StoreError> {
        let author_signature = operation
            .author_signature
            .clone()
            .filter(|signature| !signature.is_empty())
            .ok_or(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            })?;
        Ok(Self {
            operation_id: operation.operation_id.clone(),
            actor_id: operation.actor_id.clone(),
            authority_generation: operation.authority_generation,
            parent_node_id: operation.parent_node_id.clone(),
            child_node_id: operation.child_node_id.clone(),
            metadata_kind: operation.metadata_kind,
            metadata_display_name: operation.metadata_display_name.clone(),
            metadata_sibling_order_key: operation.metadata_sibling_order_key.clone(),
            metadata_bytes: operation.metadata_bytes.clone(),
            author_signature,
        })
    }

    pub(super) fn write_file_tree_operation_wire_record(
        &self,
        writer: &mut LengthPrefixedFieldWriter,
    ) {
        writer.push_field(self.operation_id.as_bytes());
        writer.push_field(self.actor_id.as_bytes());
        writer.push_u64(self.authority_generation);
        writer.push_field(self.parent_node_id.as_bytes());
        writer.push_field(self.child_node_id.as_bytes());
        writer.push_field(self.metadata_kind.as_storage_str().as_bytes());
        writer.push_field(self.metadata_display_name.as_bytes());
        writer.push_field(self.metadata_sibling_order_key.as_bytes());
        writer.push_field(&self.metadata_bytes);
        writer.push_field(&self.author_signature);
    }

    pub(super) fn read_file_tree_operation_wire_record(
        reader: &mut LengthPrefixedFieldReader<'_>,
    ) -> Result<Self, LengthPrefixedFieldError> {
        Ok(Self {
            operation_id: reader.read_text()?,
            actor_id: reader.read_text()?,
            authority_generation: reader.read_u64()?,
            parent_node_id: reader.read_text()?,
            child_node_id: reader.read_text()?,
            metadata_kind: FileTreeNodeKind::from_storage_str(&reader.read_text()?)
                .map_err(|_| LengthPrefixedFieldError)?,
            metadata_display_name: reader.read_text()?,
            metadata_sibling_order_key: reader.read_text()?,
            metadata_bytes: reader.read_field()?.to_vec(),
            author_signature: reader.read_field()?.to_vec(),
        })
    }
}
