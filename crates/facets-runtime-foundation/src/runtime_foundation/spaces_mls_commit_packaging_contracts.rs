use facets_store::NewSyncAuthorityState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MlsCommitArtifactPackagingRejected {
    SpaceIdEmpty,
    ScopeIdEmpty,
    StreamIdEmpty,
    EpochZero,
    CommitBytesEmpty,
    WelcomeTargetDeviceIdEmpty,
    WelcomeBytesEmpty,
    RemovalManifestBytesEmpty,
}

impl MlsCommitArtifactPackagingRejected {
    pub fn diagnostic_class(self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::SpaceIdEmpty => crate::RuntimeDiagnosticErrorClass::MLS_COMMIT_PACKAGING_REJECTED_SPACE_ID_EMPTY,
            Self::ScopeIdEmpty => crate::RuntimeDiagnosticErrorClass::MLS_COMMIT_PACKAGING_REJECTED_SCOPE_ID_EMPTY,
            Self::StreamIdEmpty => crate::RuntimeDiagnosticErrorClass::MLS_COMMIT_PACKAGING_REJECTED_STREAM_ID_EMPTY,
            Self::EpochZero => crate::RuntimeDiagnosticErrorClass::MLS_COMMIT_PACKAGING_REJECTED_EPOCH_ZERO,
            Self::CommitBytesEmpty => crate::RuntimeDiagnosticErrorClass::MLS_COMMIT_PACKAGING_REJECTED_COMMIT_BYTES_EMPTY,
            Self::WelcomeTargetDeviceIdEmpty => crate::RuntimeDiagnosticErrorClass::MLS_COMMIT_PACKAGING_REJECTED_WELCOME_TARGET_DEVICE_ID_EMPTY,
            Self::WelcomeBytesEmpty => crate::RuntimeDiagnosticErrorClass::MLS_COMMIT_PACKAGING_REJECTED_WELCOME_BYTES_EMPTY,
            Self::RemovalManifestBytesEmpty => crate::RuntimeDiagnosticErrorClass::MLS_COMMIT_PACKAGING_REJECTED_REMOVAL_MANIFEST_BYTES_EMPTY,
        }
    }
}

pub struct MlsCommitStreamIdentity<'a> {
    pub space_id: &'a facets_sync::SpaceId,
    pub scope_id: &'a facets_sync::ScopeId,
    pub stream_id: &'a str,
    pub epoch: u64,
}

impl<'a> From<&'a NewSyncAuthorityState> for MlsCommitStreamIdentity<'a> {
    fn from(authority: &'a NewSyncAuthorityState) -> Self {
        Self {
            space_id: &authority.authority.space_id,
            scope_id: &authority.authority.scope_id,
            stream_id: &authority.authority.stream_id,
            epoch: authority.authority.accepted_epoch,
        }
    }
}

pub enum MlsCommitArtifactTrigger {
    AdmissionWelcome {
        welcome_target_device_id: String,
        welcome_bytes: Vec<u8>,
    },
    SelfUpdate,
    RevocationRemoval {
        removal_manifest_bytes: Vec<u8>,
    },
    SpaceClosure {
        removal_manifest_bytes: Vec<u8>,
    },
}
