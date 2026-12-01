use crate::*;
use facets_crypto::SpaceDocumentEpochKey;
use facets_store::StoreError;
use facets_store::{IdempotentOpaqueUpdateAppend, StoredSyncOutboxItem};

pub struct JoinBundleSealer {
    epoch_key: SpaceDocumentEpochKey,
    signer: facets_crypto::OpenMlsDeviceSigningKeyPair,
    author_device_id: String,
    scope_id: facets_sync::ScopeId,
    target_epoch: u64,
}

impl JoinBundleSealer {
    pub fn seal_epoch(&self) -> u64 {
        self.target_epoch
    }

    pub fn seal_encoded_parts(
        &self,
        document_id: &str,
        full_state: Vec<u8>,
    ) -> Result<Vec<Vec<u8>>, StoreError> {
        facets_crypto::seal_document_join_bundle(
            &self.epoch_key,
            &self.signer,
            &self.author_device_id,
            self.scope_id.as_str(),
            self.target_epoch,
            facets_sync::MAX_SEALED_BODY_BYTES,
            &facets_crypto::DocumentJoinBundleBody {
                document_id: document_id.to_string(),
                full_state,
            },
        )
        .map(|parts| {
            parts
                .iter()
                .map(facets_crypto::encode_document_join_bundle_part)
                .collect()
        })
        .map_err(|error| StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::JoinBundleSeal(error),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentLaneAuthorshipError {
    Authorship(RuntimeStoreAccessError),
}

impl DocumentLaneAuthorshipError {
    pub fn reason(&self) -> &'static str {
        match self {
            Self::Authorship(error) => error.reason(),
        }
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::Authorship(error) => error.diagnostic_class(),
        }
    }
}

impl From<RuntimeStoreAccessError> for DocumentLaneAuthorshipError {
    fn from(error: RuntimeStoreAccessError) -> Self {
        Self::Authorship(error)
    }
}

impl From<StoreError> for DocumentLaneAuthorshipError {
    fn from(error: StoreError) -> Self {
        Self::Authorship(RuntimeStoreAccessError::Store(error))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentLaneAuthorship {
    pub append: IdempotentOpaqueUpdateAppend,
    pub outbox: Vec<StoredSyncOutboxItem>,
}
impl JoinBundleSealer {
    pub fn from_persisted_join_epoch_parts(
        epoch_key: SpaceDocumentEpochKey,
        signer: facets_crypto::OpenMlsDeviceSigningKeyPair,
        author_device_id: String,
        scope_id: facets_sync::ScopeId,
        target_epoch: u64,
    ) -> Self {
        Self {
            epoch_key,
            signer,
            author_device_id,
            scope_id,
            target_epoch,
        }
    }
}
