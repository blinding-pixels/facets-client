#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    EmptyFileId,
    EmptyRevisionId,
    EmptyVaultId,
    EmptyAccountSubject,
    InvalidAccountSubject,
    EmptyDeviceBindingId,
    EmptyWrapId,
    EmptyWrappedRoot,
    EmptySpaceId,
    EmptyScopeId,
    EmptyStreamId,
    ScopeIdTooLong,
    StreamIdTooLong,
    EmptyParticipantId,
    EmptyDeviceId,
    EmptyUpdate,
    SyncPayloadTooLarge,
    EmptyClientMutationId,
    ClientMutationConflict,
    EmptyEncryptionKey,
    EncryptionUnavailable {
        cause: StoreEncryptionUnavailableCause,
    },
    InvalidEncryptionKey,
    InvalidEnvelope {
        cause: StoreEnvelopeCause,
    },
    InvalidEnvelopeScopeClosedNotice(facets_crypto::ScopeClosedNoticeError),
    RetainedPublicationMismatch,
    SyncGateFailed {
        reason: SyncGateReason,
        cause: StoreSyncGateCause,
    },
    DeletedSurfaceStream,
    SyncLaneWindowExhausted,
    SyncSparseReceiptLimitExceeded,
    HeadAttestationCoverageExceeded,
    JoinerBaselineCoverageInvalid,
    InvalidKeyingState,
    InvalidKeyingStateCrypto(facets_crypto::EnvelopeCryptoError),
    InvalidAuthorityState {
        cause: StoreSyncAuthorityCause,
    },
    DocumentLaneAuthorityGap(DocumentLaneAuthorityGap),
    RelayHistoryReplaced,
    InvalidFileMaterializationState {
        cause: StoreFileMaterializationCause,
    },
    InvalidFileMaterializationStateB2CleanupEnvelope(facets_crypto::B2CleanupEnvelopeError),
    InvalidFileMaterializationStateB2SpaceNamespace(facets_crypto::B2SpaceNamespaceError),
    InvalidFileAuthorityState,
    InvalidSpaceAuthorityState {
        cause: StoreSpaceAuthorityCause,
    },
    InvalidSpaceAuthorityStateScopeClosedNotice(facets_crypto::ScopeClosedNoticeError),
    InvalidSpaceMembershipState,
    InvalidSpaceRole,
    InvalidSpaceBillingState,
    InvalidSpaceDeviceState,
    InvalidInviteAdmissionState {
        cause: StoreInviteAdmissionCause,
    },
    InvalidInviteAdmissionStateCrypto(facets_crypto::EnvelopeCryptoError),
    InvalidInviteAdmissionStateDeliveredInviteMaterial(facets_crypto::DeliveredInviteMaterialError),
    InvalidInviteAdmissionStateCrossAccountClaimPackage(
        facets_crypto::CrossAccountClaimPackageError,
    ),
    InvalidTrustPinState,
    InvalidClerkKeyHistoryState {
        cause: StoreClerkKeyHistoryCause,
    },
    InvalidLocalAccountState,
    LocalAccountBootstrapConflict,
    InvalidVaultAuthorityState {
        cause: StoreVaultAuthorityCause,
    },
    DeviceRetired(crate::DeviceRetirementReason),
    SequenceConflict {
        expected: u64,
        actual: u64,
    },
    NumericRange {
        field: crate::StoreNumericField,
        prior_cause: Option<Box<StoreError>>,
    },
    SchemaRebaselineRequired,
    SchemaMigrationManifestInvalid,
    SchemaMigrationHistoryInvalid {
        cause: StoreSchemaHistoryCause,
    },
    SchemaMigrationVersionTooNew,
    StoreAlreadyExists,
    StoreMissing,
    StoreUnavailable {
        cause: StoreUnavailableCause,
        prior_cause: Option<Box<StoreError>>,
    },
    ProjectOutsideSpace,
    Sqlite(SqliteFailure, Option<Box<StoreError>>),
    Validation(crate::StoreValidationFailure),
    Serialization(crate::StoreSerializationFailure),
    Filesystem {
        operation: crate::StoreFilesystemOperation,
        failure: crate::StoreIoFailure,
    },
    TimeFormat,
    InvariantViolation(crate::StoreInvariantFailure),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreUnavailableCause {
    Direct,
    ProcessLock(crate::StoreIoFailure),
    SqliteBusy,
    SqliteLocked,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreSyncGateCause {
    Direct,
    DocumentReceiptShape(facets_crypto::EnvelopeShapeError),
    OutboxInsert {
        write: Box<StoreError>,
        inspection: Option<Box<StoreError>>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreInviteAdmissionCause {
    Direct,
    PendingClaimHandles(Box<crate::InviteAdmissionError>),
    LoadedProvenance(Box<crate::InviteAdmissionError>),
    LoadedInvite(Box<crate::InviteAdmissionError>),
    PrunedKeyPackageHash(Box<StoreError>),
    PrunedAssertionHash(Box<StoreError>),
    ClaimedSummaryHandle(Box<crate::InviteAdmissionError>),
    LoadedRequest(Box<crate::InviteAdmissionError>),
    LoadedApproval(Box<crate::InviteAdmissionError>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreSpaceAuthorityCause {
    Direct,
    DeviceGrantHistory(Box<StoreError>),
    ClosureNoticeDecode(serde_json::error::Category),
    SnapshotSyncLink(Box<StoreError>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreEnvelopeCause {
    Direct,
    FilesJoinStateJsonDecode(serde_json::error::Category),
    FilesOperationPayloadEncode(facets_sync::FilesTreeAdmissionError),
    FilesOperationRebindPayloadDecode(facets_sync::FilesTreeAdmissionError),
    JoinBundleSeal(facets_crypto::DocumentJoinBundleError),
    SnapshotSurfaceBindingValidation(crate::StructureSnapshotV2CodecError),
    SpaceStructureReplayJsonDecode(serde_json::error::Category),
    SpaceStructureReplayValidation(Box<StoreError>),
    HostInitialControlHeader(facets_sync::SyncAuthorityError),
    MembershipTransitionHeader(facets_sync::SyncAuthorityError),
    CandidateStageHeader(facets_sync::SyncAuthorityError),
    CandidateDiscardHeader(facets_sync::SyncAuthorityError),
    StructurePublicationFold(crate::StructureSnapshotV2CodecError),
    InstalledStructureCarrier(crate::StructureSnapshotV2CodecError),
    RetainedProjectionCarrier(crate::StructureSnapshotV2CodecError),
    NewSyncOutboxShape(facets_crypto::EnvelopeShapeError),
    NewDocumentOutboxShape(facets_crypto::EnvelopeShapeError),
    NewDocumentOutboxHeader(facets_sync::SyncAuthorityError),
    ComposedYdocRead(StoreYdocReadFailure),
    AdvanceWriterClocksRead(StoreYdocReadFailure),
    DocumentFileUseRead(StoreYdocReadFailure),
    EpochTransitionHeader(facets_sync::SyncAuthorityError),
    RouteReceiptHeader(facets_sync::SyncAuthorityError),
    RouteReceiptBodyCanonical(facets_crypto::EnvelopeCryptoError),
    RouteReceiptContentIdentity(facets_crypto::EnvelopeCryptoError),
    ReplayedPublicationShape(facets_crypto::EnvelopeShapeError),
    ConfirmLaneHeader(facets_sync::SyncAuthorityError),
    ConfirmLaneContentIdentity(facets_crypto::EnvelopeCryptoError),
    ClaimedNativeShape(facets_crypto::EnvelopeShapeError),
    ClaimedNativeHeader(facets_sync::SyncAuthorityError),
    ClaimedDocumentShape(facets_crypto::EnvelopeShapeError),
    ClaimedDocumentHeader(facets_sync::SyncAuthorityError),
    ReservedOutboxHeader(facets_sync::SyncAuthorityError),
    OutboxEnvelopeEncode(serde_json::error::Category),
    InsertOutboxHeader(facets_sync::SyncAuthorityError),
    BoundedYdocRead(StoreBoundedYdocReadFailure),
    DocumentSearchRead(StoreYdocReadFailure),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreBoundedYdocReadFailure {
    Read(StoreYdocReadFailure),
    ClientIdTooLarge,
    DeleteSetClientIdRead(StoreYdocReadFailure),
    DeleteSetClientIdTooLarge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreFileMaterializationCause {
    Direct,
    SignedCleanupRequestDecode(serde_json::error::Category),
    CleanupEnvelopeDecode(serde_json::error::Category),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreSyncAuthorityCause {
    Direct,
    DeviceGrantHistoryDuplicateGrant,
    DeviceGrantHistoryAccountMismatch,
    DeviceGrantHistoryBindingMismatch,
    DeviceGrantHistoryDeviceIntervalsOverlap,
    DeviceGrantHistoryBindingIntervalsOverlap,
    DeviceGrantHistorySigningKeyIntervalsOverlap,
    FrontierMetadataEncode(serde_json::error::Category),
    ParticipantRoleHistoryEncode(serde_json::error::Category),
    ParticipantRoleHistoryDecode(serde_json::error::Category),
    OutboxYdocRangeMerge(StoreYdocReadFailure),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreYdocReadFailure {
    InvalidVarInt,
    EndOfBuffer,
    UnexpectedValue,
    NotEnoughMemory,
    InvalidJson(serde_json::error::Category),
    TypeMismatch,
    Custom,
}

impl StoreYdocReadFailure {
    pub(crate) fn from_read_error(error: &yrs::encoding::read::Error) -> Self {
        match error {
            yrs::encoding::read::Error::InvalidVarInt => Self::InvalidVarInt,
            yrs::encoding::read::Error::EndOfBuffer(..) => Self::EndOfBuffer,
            yrs::encoding::read::Error::UnexpectedValue => Self::UnexpectedValue,
            yrs::encoding::read::Error::NotEnoughMemory(..) => Self::NotEnoughMemory,
            yrs::encoding::read::Error::InvalidJSON(error) => Self::InvalidJson(error.classify()),
            yrs::encoding::read::Error::TypeMismatch(..) => Self::TypeMismatch,
            yrs::encoding::read::Error::Custom(..) => Self::Custom,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreVaultAuthorityCause {
    Direct,
    LoadedMetadataValidation(StoreVaultValidationCause),
    LoadedAccountBindingValidation(StoreVaultValidationCause),
    LoadedDeviceBindingValidation(StoreVaultValidationCause),
    LoadedSessionCheckpointValidation(StoreVaultValidationCause),
    RootWrapMetadataDecode(serde_json::error::Category),
    RootWrapMetadataEncode(serde_json::error::Category),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreVaultValidationCause {
    VaultIdContainsNull,
    VaultIdEmpty,
    AccountSubject(facets_crypto::AccountSubjectValidationError),
    DeviceBindingIdContainsNull,
    DeviceBindingIdEmpty,
    MetadataSchemaVersionZero,
    CheckpointLockReasonInvalid,
}

impl From<StoreVaultValidationCause> for StoreError {
    fn from(cause: StoreVaultValidationCause) -> Self {
        match cause {
            StoreVaultValidationCause::VaultIdContainsNull => Self::Validation(
                crate::StoreValidationFailure::ContainsNull(crate::StoreValidationField::VaultId),
            ),
            StoreVaultValidationCause::VaultIdEmpty => Self::EmptyVaultId,
            StoreVaultValidationCause::AccountSubject(
                facets_crypto::AccountSubjectValidationError::Empty,
            ) => Self::EmptyAccountSubject,
            StoreVaultValidationCause::AccountSubject(
                facets_crypto::AccountSubjectValidationError::TooLong
                | facets_crypto::AccountSubjectValidationError::InvalidCharacter,
            ) => Self::InvalidAccountSubject,
            StoreVaultValidationCause::DeviceBindingIdContainsNull => {
                Self::Validation(crate::StoreValidationFailure::ContainsNull(
                    crate::StoreValidationField::DeviceBindingId,
                ))
            }
            StoreVaultValidationCause::DeviceBindingIdEmpty => Self::EmptyDeviceBindingId,
            StoreVaultValidationCause::MetadataSchemaVersionZero
            | StoreVaultValidationCause::CheckpointLockReasonInvalid => {
                Self::InvalidVaultAuthorityState {
                    cause: StoreVaultAuthorityCause::Direct,
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreClerkKeyHistoryCause {
    DirectSnapshotEmpty,
    LoadedCreationTimeInvalid,
    LoadedJwkFieldsInvalid,
    DigestShapeInvalid,
    DigestUppercase,
    EntryFieldsInvalid,
    EntryIdConflict,
    SnapshotHashConflict,
    InsertedEntryMissing,
    DirectTrustKeysEmpty,
    DirectTrustMarkerMismatch,
    IssuerInvalid,
    PresentedSnapshotBindingInvalid,
    LookupEntryIdInvalid,
    SnapshotKeysMissing,
    SnapshotKeyIdMissing,
    SnapshotDuplicateKeyId,
    LookupIssuerOrKeyIdInvalid,
    EntryJsonDecode(serde_json::error::Category),
    SnapshotJsonDecode(serde_json::error::Category),
    SnapshotKeyEncode(serde_json::error::Category),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreSchemaHistoryCause {
    JournalSqlMissing,
    JournalSchemaInvalid,
    VersionRead(SqliteFailure),
    NameRead(SqliteFailure),
    DigestRead(SqliteFailure),
    MigrationUnknown,
    VersionOrDigestMismatch,
    AppliedPrefixEmpty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreEncryptionUnavailableCause {
    ApplyKey(SqliteFailure),
    ReadCipherVersion(SqliteFailure),
    EmptyCipherVersion,
    FileCipherCreate,
    FileCipherEncrypt,
    FileCiphertextEmpty,
    FileNonceDrawExhausted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentLaneAuthorityGap {
    SpaceNotActive,
    LocalGrantNotEntitled,
    LocalMemberNotActive,
    NativeEpochMissing,
    LifecycleEpochDisagrees,
    GroupEpochDisagrees,
    FrontierEpochDisagrees,
    PublisherMissing,
    PublisherBindingEpochDisagrees,
    PublisherNotEligible,
    AccountBindingUnavailable,
    SpaceAuthorityMissing,
    LaneMismatch,
    NativeGrantMissing,
    RelayHeadersUnavailable,
    NativeAuthorityDisagrees,
    LocalGrantDisagrees,
    LocalParticipantDisagrees,
    LocalDeviceDisagrees,
    PublisherMemberUnmatched,
    PublisherDeviceUnmatched,
    NativeHistoryGenerationMissing,
    DocumentHistoryGenerationMissing,
    RetainedProjectionDisagrees,
    JoinBundleEpochDisagrees,
    FilesTreeAuthorityMissing,
    NativeJoinPositionMissing,
    FilesBaselineBeforeJoinPosition,
}

impl DocumentLaneAuthorityGap {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SpaceNotActive => "space-not-active",
            Self::LocalGrantNotEntitled => "local-grant-not-entitled",
            Self::LocalMemberNotActive => "local-member-not-active",
            Self::NativeEpochMissing => "native-epoch-missing",
            Self::LifecycleEpochDisagrees => "lifecycle-epoch-disagrees",
            Self::GroupEpochDisagrees => "group-epoch-disagrees",
            Self::FrontierEpochDisagrees => "frontier-epoch-disagrees",
            Self::PublisherMissing => "publisher-missing",
            Self::PublisherBindingEpochDisagrees => "publisher-binding-epoch-disagrees",
            Self::PublisherNotEligible => "publisher-not-eligible",
            Self::AccountBindingUnavailable => "account-binding-unavailable",
            Self::SpaceAuthorityMissing => "space-authority-missing",
            Self::LaneMismatch => "lane-mismatch",
            Self::NativeGrantMissing => "native-grant-missing",
            Self::RelayHeadersUnavailable => "relay-headers-unavailable",
            Self::NativeAuthorityDisagrees => "native-authority-disagrees",
            Self::LocalGrantDisagrees => "local-grant-disagrees",
            Self::LocalParticipantDisagrees => "local-participant-disagrees",
            Self::LocalDeviceDisagrees => "local-device-disagrees",
            Self::PublisherMemberUnmatched => "publisher-member-unmatched",
            Self::PublisherDeviceUnmatched => "publisher-device-unmatched",
            Self::NativeHistoryGenerationMissing => "native-history-generation-missing",
            Self::DocumentHistoryGenerationMissing => "document-history-generation-missing",
            Self::RetainedProjectionDisagrees => "retained-projection-disagrees",
            Self::JoinBundleEpochDisagrees => "join-bundle-epoch-disagrees",
            Self::FilesTreeAuthorityMissing => "files-tree-authority-missing",
            Self::NativeJoinPositionMissing => "native-join-position-missing",
            Self::FilesBaselineBeforeJoinPosition => "files-baseline-before-join-position",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqliteFailure {
    Constraint,
    Corrupt,
    NotADatabase,
    DiskFull,
    Io,
    ReadOnly,
    SchemaChanged,
    TooBig,
    Misuse,
    NoRows,
    ColumnType,
    Other,
}

impl SqliteFailure {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Constraint => "constraint",
            Self::Corrupt => "corrupt",
            Self::NotADatabase => "not-a-database",
            Self::DiskFull => "disk-full",
            Self::Io => "io",
            Self::ReadOnly => "read-only",
            Self::SchemaChanged => "schema-changed",
            Self::TooBig => "too-big",
            Self::Misuse => "misuse",
            Self::NoRows => "no-rows",
            Self::ColumnType => "column-type",
            Self::Other => "other",
        }
    }

    pub(crate) fn from_sqlite_error(error: &rusqlite::Error) -> Self {
        match error {
            rusqlite::Error::QueryReturnedNoRows => return Self::NoRows,
            rusqlite::Error::InvalidColumnType(..)
            | rusqlite::Error::IntegralValueOutOfRange(..) => return Self::ColumnType,
            rusqlite::Error::InvalidParameterCount(..)
            | rusqlite::Error::InvalidParameterName(..)
            | rusqlite::Error::InvalidColumnIndex(..)
            | rusqlite::Error::InvalidColumnName(..)
            | rusqlite::Error::InvalidQuery
            | rusqlite::Error::MultipleStatement
            | rusqlite::Error::ExecuteReturnedResults => return Self::Misuse,
            _ => {}
        }
        let failure = match error.sqlite_error_code() {
            Some(rusqlite::ErrorCode::ConstraintViolation) => Self::Constraint,
            Some(rusqlite::ErrorCode::DatabaseCorrupt) => Self::Corrupt,
            Some(rusqlite::ErrorCode::NotADatabase) => Self::NotADatabase,
            Some(rusqlite::ErrorCode::DiskFull) => Self::DiskFull,
            Some(
                rusqlite::ErrorCode::SystemIoFailure
                | rusqlite::ErrorCode::CannotOpen
                | rusqlite::ErrorCode::FileLockingProtocolFailed,
            ) => Self::Io,
            Some(rusqlite::ErrorCode::ReadOnly) => Self::ReadOnly,
            Some(rusqlite::ErrorCode::SchemaChanged) => Self::SchemaChanged,
            Some(rusqlite::ErrorCode::TooBig) => Self::TooBig,
            Some(rusqlite::ErrorCode::ApiMisuse | rusqlite::ErrorCode::ParameterOutOfRange) => {
                Self::Misuse
            }
            _ => Self::Other,
        };
        if matches!(failure, Self::Io | Self::DiskFull) {
            LOCAL_STORE_IO_FAILURES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        failure
    }
}

static LOCAL_STORE_IO_FAILURES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn local_store_io_failure_count() -> u64 {
    LOCAL_STORE_IO_FAILURES.load(std::sync::atomic::Ordering::Relaxed)
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyFileId => formatter.write_str("file_id is required"),
            Self::EmptyRevisionId => formatter.write_str("revision_id is required"),
            Self::EmptyVaultId => formatter.write_str("vault_id is required"),
            Self::EmptyAccountSubject => formatter.write_str("account_subject is required"),
            Self::InvalidAccountSubject => {
                formatter.write_str("account_subject has an invalid shape")
            }
            Self::EmptyDeviceBindingId => formatter.write_str("device_binding_id is required"),
            Self::EmptyWrapId => formatter.write_str("wrap_id is required"),
            Self::EmptyWrappedRoot => formatter.write_str("wrapped root bytes are required"),
            Self::EmptySpaceId => formatter.write_str("space_id must not be blank"),
            Self::EmptyScopeId => formatter.write_str("scope_id is required"),
            Self::EmptyStreamId => formatter.write_str("stream_id is required"),
            Self::ScopeIdTooLong => formatter.write_str("scope_id exceeds maximum length"),
            Self::StreamIdTooLong => formatter.write_str("stream_id exceeds maximum length"),
            Self::EmptyParticipantId => formatter.write_str("participant_id is required"),
            Self::EmptyDeviceId => formatter.write_str("device_id is required"),
            Self::EmptyUpdate => formatter.write_str("update bytes are required"),
            Self::SyncPayloadTooLarge => {
                formatter.write_str("local sync payload exceeds one relay envelope")
            }
            Self::EmptyClientMutationId => formatter.write_str("client_mutation_id is required"),
            Self::ClientMutationConflict => {
                formatter.write_str("client_mutation_id was reused for different content")
            }
            Self::EmptyEncryptionKey => formatter.write_str("SQLCipher key material is required"),
            Self::EncryptionUnavailable { .. } => {
                formatter.write_str("SQLCipher storage is not configured")
            }
            Self::InvalidEncryptionKey => {
                formatter.write_str("SQLCipher key material was rejected")
            }
            Self::InvalidEnvelope { .. } | Self::InvalidEnvelopeScopeClosedNotice(_) => {
                formatter.write_str("encrypted envelope shape is invalid")
            }
            Self::RetainedPublicationMismatch => formatter
                .write_str("replayed publication does not match this device's retained outbox row"),
            Self::SyncGateFailed { reason, .. } => {
                write!(formatter, "sync gate refused: {}", reason.as_str())
            }
            Self::DeletedSurfaceStream => formatter.write_str("surface stream has been deleted"),
            Self::SyncLaneWindowExhausted => {
                formatter.write_str("sync lane publication window is exhausted")
            }
            Self::SyncSparseReceiptLimitExceeded => {
                formatter.write_str("sync sparse receipt limit is exhausted")
            }
            Self::HeadAttestationCoverageExceeded => {
                formatter.write_str("active device count exceeds head attestation coverage")
            }
            Self::JoinerBaselineCoverageInvalid => {
                formatter.write_str("joiner lane baseline coverage is invalid")
            }
            Self::InvalidKeyingState | Self::InvalidKeyingStateCrypto(_) => {
                formatter.write_str("sync keying state is invalid")
            }
            Self::InvalidAuthorityState { .. } => {
                formatter.write_str("sync authority state is invalid")
            }
            Self::DocumentLaneAuthorityGap(gap) => {
                write!(
                    formatter,
                    "document lane authority is incomplete: {}",
                    gap.as_str()
                )
            }
            Self::RelayHistoryReplaced => formatter.write_str("relay history was replaced"),
            Self::InvalidFileMaterializationState { .. }
            | Self::InvalidFileMaterializationStateB2CleanupEnvelope(_)
            | Self::InvalidFileMaterializationStateB2SpaceNamespace(_) => {
                formatter.write_str("file materialization state is invalid")
            }
            Self::InvalidFileAuthorityState => {
                formatter.write_str("file authority state is invalid")
            }
            Self::InvalidSpaceAuthorityState { .. }
            | Self::InvalidSpaceAuthorityStateScopeClosedNotice(_) => {
                formatter.write_str("space_authority state is invalid")
            }
            Self::InvalidSpaceMembershipState => {
                formatter.write_str("space membership state is invalid")
            }
            Self::InvalidSpaceRole => formatter.write_str("space role is invalid"),
            Self::InvalidSpaceBillingState => formatter.write_str("space billing state is invalid"),
            Self::InvalidSpaceDeviceState => formatter.write_str("space device state is invalid"),
            Self::InvalidInviteAdmissionState { .. }
            | Self::InvalidInviteAdmissionStateCrypto(_)
            | Self::InvalidInviteAdmissionStateDeliveredInviteMaterial(_)
            | Self::InvalidInviteAdmissionStateCrossAccountClaimPackage(_) => {
                formatter.write_str("invite or admission authority state is invalid")
            }
            Self::InvalidTrustPinState => formatter.write_str("trust pin state is invalid"),
            Self::InvalidClerkKeyHistoryState { .. } => {
                formatter.write_str("Clerk key history state is invalid")
            }
            Self::LocalAccountBootstrapConflict => {
                formatter.write_str("local-account-bootstrap-conflict")
            }
            Self::InvalidLocalAccountState => {
                formatter.write_str("local account bootstrap state is invalid")
            }
            Self::InvalidVaultAuthorityState { .. } => {
                formatter.write_str("vault authority state is invalid")
            }
            Self::DeviceRetired(reason) => {
                write!(formatter, "this device is retired: {}", reason.as_str())
            }
            Self::SequenceConflict { expected, actual } => write!(
                formatter,
                "sequence conflict: expected head {expected}, found {actual}"
            ),
            Self::NumericRange { field, .. } => write!(
                formatter,
                "numeric value is outside storage range: {field:?}"
            ),
            Self::SchemaRebaselineRequired => formatter
                .write_str("local store requires recovery into the current schema baseline"),
            Self::SchemaMigrationManifestInvalid => {
                formatter.write_str("compiled local schema migration manifest is invalid")
            }
            Self::SchemaMigrationHistoryInvalid { .. } => {
                formatter.write_str("local schema migration history is invalid")
            }
            Self::SchemaMigrationVersionTooNew => {
                formatter.write_str("local schema migration version is newer than this app")
            }
            Self::StoreAlreadyExists => formatter.write_str("local update store already exists"),
            Self::StoreMissing => formatter.write_str("local update store is missing"),
            Self::StoreUnavailable { .. } => {
                formatter.write_str("local update store is unavailable")
            }
            Self::ProjectOutsideSpace => {
                formatter.write_str("project does not exist in the requested space")
            }
            Self::Sqlite(failure, ..) => {
                write!(
                    formatter,
                    "local update store SQLite failure: {}",
                    failure.as_str()
                )
            }
            Self::Validation(
                crate::StoreValidationFailure::OpaqueUpdateBaselinePrefixInvalid { .. },
            ) => formatter
                .write_str("local store validation failed: OpaqueUpdateBaselinePrefixInvalid"),
            Self::Validation(reason) => {
                write!(formatter, "local store validation failed: {reason:?}")
            }
            Self::Serialization(operation) => {
                write!(formatter, "local store serialization failed: {operation:?}")
            }
            Self::Filesystem { operation, failure } => write!(
                formatter,
                "local store filesystem failed: {operation:?} ({failure:?})"
            ),
            Self::TimeFormat => formatter.write_str("local store timestamp formatting failed"),
            Self::InvariantViolation(operation) => {
                write!(formatter, "local store invariant failed: {operation:?}")
            }
        }
    }
}

impl StoreError {
    pub(crate) fn with_ydoc_composition_failure(mut self, composition: StoreError) -> Self {
        match &mut self {
            Self::Sqlite(_, prior_cause)
            | Self::NumericRange { prior_cause, .. }
            | Self::StoreUnavailable { prior_cause, .. } => {
                *prior_cause = Some(Box::new(composition));
            }
            _ => {}
        }
        self
    }

    pub fn public_parent(&self) -> Self {
        match self {
            Self::Sqlite(failure, ..) => Self::Sqlite(*failure, None),
            Self::NumericRange { field, .. } => Self::NumericRange {
                field: *field,
                prior_cause: None,
            },
            Self::StoreUnavailable { .. } => Self::StoreUnavailable {
                cause: StoreUnavailableCause::Direct,
                prior_cause: None,
            },
            Self::SyncGateFailed { reason, .. } => Self::SyncGateFailed {
                reason: *reason,
                cause: StoreSyncGateCause::Direct,
            },
            Self::InvalidInviteAdmissionState { .. } => Self::InvalidInviteAdmissionState {
                cause: StoreInviteAdmissionCause::Direct,
            },
            Self::InvalidSpaceAuthorityState { .. } => Self::InvalidSpaceAuthorityState {
                cause: StoreSpaceAuthorityCause::Direct,
            },
            Self::InvalidEnvelope { .. } => Self::InvalidEnvelope {
                cause: StoreEnvelopeCause::Direct,
            },
            Self::InvalidAuthorityState { .. } => Self::InvalidAuthorityState {
                cause: StoreSyncAuthorityCause::Direct,
            },
            Self::InvalidFileMaterializationState { .. } => Self::InvalidFileMaterializationState {
                cause: StoreFileMaterializationCause::Direct,
            },
            Self::Validation(
                crate::StoreValidationFailure::OpaqueUpdateBaselinePrefixInvalid { .. },
            ) => Self::Validation(
                crate::StoreValidationFailure::OpaqueUpdateBaselinePrefixInvalid {
                    cause: crate::StoreOpaqueBaselineSequenceCause::Direct,
                },
            ),
            Self::InvalidVaultAuthorityState { .. } => Self::InvalidVaultAuthorityState {
                cause: StoreVaultAuthorityCause::Direct,
            },
            Self::InvalidEnvelopeScopeClosedNotice(_) => Self::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            },
            Self::InvalidKeyingStateCrypto(_) => Self::InvalidKeyingState,
            Self::InvalidFileMaterializationStateB2CleanupEnvelope(_)
            | Self::InvalidFileMaterializationStateB2SpaceNamespace(_) => {
                Self::InvalidFileMaterializationState {
                    cause: crate::StoreFileMaterializationCause::Direct,
                }
            }
            Self::InvalidSpaceAuthorityStateScopeClosedNotice(_) => {
                Self::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                }
            }
            Self::InvalidInviteAdmissionStateCrypto(_)
            | Self::InvalidInviteAdmissionStateDeliveredInviteMaterial(_)
            | Self::InvalidInviteAdmissionStateCrossAccountClaimPackage(_) => {
                Self::InvalidInviteAdmissionState {
                    cause: crate::StoreInviteAdmissionCause::Direct,
                }
            }
            error => error.clone(),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        let (carried, failure) = match error {
            rusqlite::Error::ToSqlConversionFailure(carried) => (carried, SqliteFailure::Misuse),
            rusqlite::Error::FromSqlConversionFailure(_, _, carried) => {
                (carried, SqliteFailure::ColumnType)
            }
            error => {
                return match error.sqlite_error_code() {
                    Some(rusqlite::ErrorCode::DatabaseBusy) => Self::StoreUnavailable {
                        cause: StoreUnavailableCause::SqliteBusy,
                        prior_cause: None,
                    },
                    Some(rusqlite::ErrorCode::DatabaseLocked) => Self::StoreUnavailable {
                        cause: StoreUnavailableCause::SqliteLocked,
                        prior_cause: None,
                    },
                    _ => Self::Sqlite(SqliteFailure::from_sqlite_error(&error), None),
                };
            }
        };
        carried
            .downcast::<StoreError>()
            .map_or(Self::Sqlite(failure, None), |carried| *carried)
    }
}

impl From<StoreError> for rusqlite::Error {
    fn from(error: StoreError) -> Self {
        rusqlite::Error::ToSqlConversionFailure(Box::new(error))
    }
}

impl From<facets_sync::LengthPrefixedFieldError> for StoreError {
    fn from(_: facets_sync::LengthPrefixedFieldError) -> Self {
        Self::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncGateReason {
    DocumentLaneReceiptEnvelopeShapeInvalid,
    DocumentLaneReceiptRetainedPublicationInvalid,
    DocumentArriving,
    DocumentFull,
    DocumentsNotYetAvailable,
    DuplicateLocator,
    PublicAuthorityMismatch,
    SpaceClosed,
    SpaceClosing,
    SpaceClosureArtifactConflict,
    SpaceJoining,
    StorageInspectionFailed,
    StorageWriteFailed,
    TerminalCommitAppliedPathDenied,
}

impl SyncGateReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DocumentLaneReceiptEnvelopeShapeInvalid => {
                "document-lane-receipt-envelope-shape-invalid"
            }
            Self::DocumentLaneReceiptRetainedPublicationInvalid => {
                "document-lane-receipt-retained-publication-invalid"
            }
            Self::DocumentArriving => "document-arriving",
            Self::DocumentFull => "document-full",
            Self::DocumentsNotYetAvailable => "documents-not-yet-available",
            Self::DuplicateLocator => "duplicate-locator",
            Self::PublicAuthorityMismatch => "public-authority-mismatch",
            Self::SpaceClosed => "space-closed",
            Self::SpaceClosing => "space-closing",
            Self::SpaceClosureArtifactConflict => "space-closure-artifact-conflict",
            Self::SpaceJoining => "space-joining",
            Self::StorageInspectionFailed => "storage-inspection-failed",
            Self::StorageWriteFailed => "storage-write-failed",
            Self::TerminalCommitAppliedPathDenied => "terminal-commit-applied-path-denied",
        }
    }
}
