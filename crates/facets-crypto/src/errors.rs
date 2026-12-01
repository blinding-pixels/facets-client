#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TlsCodecFailure {
    EncodingError,
    InvalidVectorLength,
    InvalidWriteLength,
    InvalidInput,
    DecodingError,
    EndOfStream,
    TrailingData,
    UnknownValue,
    LibraryError,
}

impl From<tls_codec::Error> for TlsCodecFailure {
    fn from(error: tls_codec::Error) -> Self {
        match error {
            tls_codec::Error::EncodingError(_) => Self::EncodingError,
            tls_codec::Error::InvalidVectorLength => Self::InvalidVectorLength,
            tls_codec::Error::InvalidWriteLength(_) => Self::InvalidWriteLength,
            tls_codec::Error::InvalidInput => Self::InvalidInput,
            tls_codec::Error::DecodingError(_) => Self::DecodingError,
            tls_codec::Error::EndOfStream => Self::EndOfStream,
            tls_codec::Error::TrailingData => Self::TrailingData,
            tls_codec::Error::UnknownValue(_) => Self::UnknownValue,
            tls_codec::Error::LibraryError => Self::LibraryError,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeShapeError {
    EmptyScopeId,
    EmptyStreamId,
    EmptyFileId,
    EmptyRevisionId,
    ScopeIdTooLong,
    StreamIdTooLong,
    InvalidScopeId,
    InvalidStreamId,
    InvalidEpoch,
    InvalidSequence,
    EmptyProtectedBody,
    ProtectedBodyTooLong,
    EmptyPublicData,
    PublicDataTooLong,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvelopeCryptoError {
    EmptyScopeId,
    EmptyStreamId,
    ScopeIdTooLong,
    StreamIdTooLong,
    InvalidScopeId,
    InvalidStreamId,
    EmptyPayload,
    EmptyPublicData,
    PublicDataTooLong,
    EmptyKeyMaterial,
    InvalidEpoch,
    InvalidSequence,
    InvalidEnvelopeShape(EnvelopeShapeError),
    KeyDerivationFailed,
    SignatureMismatch,
    InvalidPublicData,
    InvalidHeadAttestation,
    ParticipantNotGranted,
    EmptyParticipantId,
    EmptySerializedGroupState,
    InvalidSerializedGroupState,
    InvalidKeyPackageBinding,
    WelcomeNotAddressed,
    WelcomeScopeMismatch,
    OpenMlsOwnLeafSigningKeyMismatch,
    OpenMlsLifecycleFailed,
    MlsLifecycleFailure(crate::OpenMlsApplicationRejectionCode),
    MlsInvalidSerializedGroupState(crate::OpenMlsApplicationRejectionCode),
    MlsEmptyScopeId(crate::OpenMlsApplicationRejectionCode),
    MlsInvalidKeyPackageBinding(crate::OpenMlsApplicationRejectionCode),
    MlsSignatureMismatch(crate::OpenMlsApplicationRejectionCode),
    MlsInitialCredentialChainEncoding(Box<crate::FacetsMlsCertificateError>),
    MlsFixtureDeviceCertificateIssue(Box<crate::FacetsMlsCertificateError>),
    MlsFixtureLeafCertificateIssue(Box<crate::FacetsMlsCertificateError>),
    MlsTestIdentityDeviceCertificateIssue(Box<crate::FacetsMlsCertificateError>),
    MlsTestIdentityLeafCertificateIssue(Box<crate::FacetsMlsCertificateError>),
    MlsCertifiedKeyPackageCredentialChainEncoding(Box<crate::FacetsMlsCertificateError>),
    MlsKeyPackageCredentialIdentityDecode(Box<crate::FacetsMlsCertificateError>),
    MlsFixtureLocalRoot(crate::VaultProviderFailure),
    HeadAttestationJsonIo,
    HeadAttestationJsonSyntax,
    HeadAttestationJsonData,
    HeadAttestationJsonEof,
}

impl EnvelopeCryptoError {
    pub fn public_projection(&self) -> Self {
        match self {
            Self::MlsLifecycleFailure(_) => Self::OpenMlsLifecycleFailed,
            Self::MlsInvalidSerializedGroupState(_) => Self::InvalidSerializedGroupState,
            Self::MlsEmptyScopeId(_) => Self::EmptyScopeId,
            Self::MlsInvalidKeyPackageBinding(_) => Self::InvalidKeyPackageBinding,
            Self::MlsSignatureMismatch(_) => Self::SignatureMismatch,
            Self::MlsInitialCredentialChainEncoding(_) => Self::InvalidKeyPackageBinding,
            Self::MlsFixtureDeviceCertificateIssue(_) => Self::OpenMlsLifecycleFailed,
            Self::MlsFixtureLeafCertificateIssue(_) => Self::OpenMlsLifecycleFailed,
            Self::MlsTestIdentityDeviceCertificateIssue(_) => Self::OpenMlsLifecycleFailed,
            Self::MlsTestIdentityLeafCertificateIssue(_) => Self::OpenMlsLifecycleFailed,
            Self::MlsCertifiedKeyPackageCredentialChainEncoding(_) => {
                Self::InvalidKeyPackageBinding
            }
            Self::MlsKeyPackageCredentialIdentityDecode(_) => Self::InvalidKeyPackageBinding,
            Self::MlsFixtureLocalRoot(_) => Self::OpenMlsLifecycleFailed,
            Self::HeadAttestationJsonIo
            | Self::HeadAttestationJsonSyntax
            | Self::HeadAttestationJsonData
            | Self::HeadAttestationJsonEof => Self::InvalidHeadAttestation,
            Self::EmptyScopeId
            | Self::EmptyStreamId
            | Self::ScopeIdTooLong
            | Self::StreamIdTooLong
            | Self::InvalidScopeId
            | Self::InvalidStreamId
            | Self::EmptyPayload
            | Self::EmptyPublicData
            | Self::PublicDataTooLong
            | Self::EmptyKeyMaterial
            | Self::InvalidEpoch
            | Self::InvalidSequence
            | Self::KeyDerivationFailed
            | Self::SignatureMismatch
            | Self::InvalidPublicData
            | Self::InvalidHeadAttestation
            | Self::ParticipantNotGranted
            | Self::EmptyParticipantId
            | Self::EmptySerializedGroupState
            | Self::InvalidSerializedGroupState
            | Self::InvalidKeyPackageBinding
            | Self::WelcomeNotAddressed
            | Self::WelcomeScopeMismatch
            | Self::OpenMlsOwnLeafSigningKeyMismatch
            | Self::OpenMlsLifecycleFailed => self.clone(),
            Self::InvalidEnvelopeShape(shape) => Self::InvalidEnvelopeShape(*shape),
        }
    }
    pub fn mls_diagnostic_code(&self) -> Option<crate::OpenMlsApplicationRejectionCode> {
        match self {
            Self::MlsLifecycleFailure(code)
            | Self::MlsInvalidSerializedGroupState(code)
            | Self::MlsEmptyScopeId(code)
            | Self::MlsInvalidKeyPackageBinding(code)
            | Self::MlsSignatureMismatch(code) => Some(*code),
            Self::EmptyScopeId
            | Self::EmptyStreamId
            | Self::ScopeIdTooLong
            | Self::StreamIdTooLong
            | Self::InvalidScopeId
            | Self::InvalidStreamId
            | Self::EmptyPayload
            | Self::EmptyPublicData
            | Self::PublicDataTooLong
            | Self::EmptyKeyMaterial
            | Self::InvalidEpoch
            | Self::InvalidSequence
            | Self::KeyDerivationFailed
            | Self::SignatureMismatch
            | Self::InvalidPublicData
            | Self::InvalidHeadAttestation
            | Self::ParticipantNotGranted
            | Self::EmptyParticipantId
            | Self::EmptySerializedGroupState
            | Self::InvalidSerializedGroupState
            | Self::InvalidKeyPackageBinding
            | Self::WelcomeNotAddressed
            | Self::WelcomeScopeMismatch
            | Self::OpenMlsOwnLeafSigningKeyMismatch
            | Self::OpenMlsLifecycleFailed
            | Self::InvalidEnvelopeShape(_)
            | Self::MlsInitialCredentialChainEncoding(_)
            | Self::MlsFixtureDeviceCertificateIssue(_)
            | Self::MlsFixtureLeafCertificateIssue(_)
            | Self::MlsTestIdentityDeviceCertificateIssue(_)
            | Self::MlsTestIdentityLeafCertificateIssue(_)
            | Self::MlsCertifiedKeyPackageCredentialChainEncoding(_)
            | Self::MlsKeyPackageCredentialIdentityDecode(_)
            | Self::MlsFixtureLocalRoot(_)
            | Self::HeadAttestationJsonIo
            | Self::HeadAttestationJsonSyntax
            | Self::HeadAttestationJsonData
            | Self::HeadAttestationJsonEof => None,
        }
    }
}
