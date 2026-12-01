use facets_sync::SPACE_DOCUMENT_LANE_STREAM_PREFIX;

pub fn space_document_lane_id(space_id: &facets_sync::SpaceId) -> String {
    facets_sync::space_document_lane_stream_id(space_id)
}

pub fn space_document_lane_space_id(lane_id: &str) -> Option<facets_sync::SpaceId> {
    lane_id
        .strip_prefix(SPACE_DOCUMENT_LANE_STREAM_PREFIX)
        .map(facets_sync::SpaceId::from)
}

pub fn removal_freeze_head_stream_ids(
    space_id: &facets_sync::SpaceId,
    native_stream_id: &str,
) -> [String; 2] {
    [
        native_stream_id.to_string(),
        space_document_lane_id(space_id),
    ]
}

use crate::*;
use facets_store::StoreError;
use facets_sync::RelayClientError;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DocumentJoinBundleInstallReport {
    pub installed_documents: u64,
    pub installed_space_entries: u64,
    pub refused_parts: u64,
    pub refused_bundles: u64,
    pub publication_unavailable: bool,
}

pub struct JoinBundleDomainEntry {
    pub settlement: facets_store::JoinBundleEntrySettlement,
    pub seal_epoch: u64,
    pub author_device_id: String,
    pub full_state: Vec<u8>,
}

impl std::fmt::Debug for JoinBundleDomainEntry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("JoinBundleDomainEntry")
            .field("settlement", &self.settlement)
            .field("seal_epoch", &self.seal_epoch)
            .field("author_device_id", &self.author_device_id)
            .field("full_state", &"redacted")
            .finish()
    }
}

#[derive(Debug)]
pub enum DocumentJoinBundleInstallError {
    Store(Box<RuntimeStoreAccessError>),
    Relay(Box<RelayClientError>),
}

impl DocumentJoinBundleInstallError {
    pub fn document_join_bundle_install_source_cause_diagnostic_class(
        &self,
    ) -> RuntimeDiagnosticErrorClass {
        match self {
            Self::Store(error) => {
                RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(error)
            }
            Self::Relay(error) => {
                crate::diagnostics::runtime_relay_diagnostic_class(error.diagnostic_class())
            }
        }
    }
}

impl From<StoreError> for DocumentJoinBundleInstallError {
    fn from(error: StoreError) -> Self {
        Self::Store(Box::new(RuntimeStoreAccessError::Store(error)))
    }
}

impl From<RuntimeStoreAccessError> for DocumentJoinBundleInstallError {
    fn from(error: RuntimeStoreAccessError) -> Self {
        Self::Store(Box::new(error))
    }
}
