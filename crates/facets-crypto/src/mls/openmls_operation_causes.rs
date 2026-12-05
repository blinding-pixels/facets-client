use super::openmls_diagnostic_codes::{
    OpenMlsApplicationRejectionCode, OpenMlsCreateCommitFailure, OpenMlsCreateCommitFailureSite,
    OpenMlsCryptoFailureSite, OpenMlsExternalCommitValidationFailureSite,
    OpenMlsGroupContextExtensionsProposalValidationFailureSite, OpenMlsGroupStateFailureSite,
    OpenMlsInvalidExtensionFailureSite, OpenMlsLeafNodeValidationFailure,
    OpenMlsLeafNodeValidationFailureSite, OpenMlsLifetimeFailureSite,
    OpenMlsMemoryStorageFailureSite, OpenMlsProposalValidationFailure,
    OpenMlsProposalValidationFailureSite, OpenMlsPskFailureSite, OpenMlsPublicTreeFailure,
    OpenMlsPublicTreeFailureSite, OpenMlsSignatureFailureSite, OpenMlsTreeSyncAddLeafFailureSite,
    TlsCodecFailureSite,
};

#[derive(Clone, Copy)]
struct CreateCommitSites {
    own: OpenMlsCreateCommitFailureSite,
    psk: OpenMlsPskFailureSite,
    proposal_validation: ProposalValidationSites,
    signature: OpenMlsSignatureFailureSite,
    public_tree: PublicTreeSites,
    invalid_extension: OpenMlsInvalidExtensionFailureSite,
    group_context_extensions_proposal_validation:
        OpenMlsGroupContextExtensionsProposalValidationFailureSite,
    tree_sync_add_leaf: OpenMlsTreeSyncAddLeafFailureSite,
    invalid_external_commit: OpenMlsExternalCommitValidationFailureSite,
    leaf_node_validation: LeafNodeValidationSites,
}

#[derive(Clone, Copy)]
struct ProposalValidationSites {
    own: OpenMlsProposalValidationFailureSite,
    psk: OpenMlsPskFailureSite,
    leaf_node_validation: LeafNodeValidationSites,
}

#[derive(Clone, Copy)]
struct PublicTreeSites {
    own: OpenMlsPublicTreeFailureSite,
    signature: OpenMlsSignatureFailureSite,
}

#[derive(Clone, Copy)]
struct LeafNodeValidationSites {
    own: OpenMlsLeafNodeValidationFailureSite,
    lifetime: OpenMlsLifetimeFailureSite,
}

struct MergePendingCommitSites {
    group_state: OpenMlsGroupStateFailureSite,
    merge_library_error: OpenMlsApplicationRejectionCode,
    merge_storage: OpenMlsMemoryStorageFailureSite,
}

struct ExportSecretSites {
    library_error: OpenMlsApplicationRejectionCode,
    key_length_too_long: OpenMlsApplicationRejectionCode,
    group_state: OpenMlsGroupStateFailureSite,
}

struct SelfUpdateSites {
    library_error: OpenMlsApplicationRejectionCode,
    create_commit: CreateCommitSites,
    stage_library_error: OpenMlsApplicationRejectionCode,
    stage_key_store: OpenMlsMemoryStorageFailureSite,
    group_state: OpenMlsGroupStateFailureSite,
    storage: OpenMlsMemoryStorageFailureSite,
}

struct RemoveMembersSites {
    library_error: OpenMlsApplicationRejectionCode,
    empty_input_add_members: OpenMlsApplicationRejectionCode,
    empty_input_remove_members: OpenMlsApplicationRejectionCode,
    create_commit: CreateCommitSites,
    stage_library_error: OpenMlsApplicationRejectionCode,
    stage_key_store: OpenMlsMemoryStorageFailureSite,
    group_state: OpenMlsGroupStateFailureSite,
    unknown_member: OpenMlsApplicationRejectionCode,
    storage: OpenMlsMemoryStorageFailureSite,
}

impl OpenMlsApplicationRejectionCode {
    fn create_commit(sites: CreateCommitSites, error: openmls::prelude::CreateCommitError) -> Self {
        use openmls::prelude::CreateCommitError as Error;
        use OpenMlsCreateCommitFailure as Cause;
        let cause = match error {
            Error::LibraryError(..) => Cause::LibraryError,
            Error::OwnKeyNotFound => Cause::OwnKeyNotFound,
            Error::InvalidSignerCiphersuite => Cause::InvalidSignerCiphersuite,
            Error::ExternalCommitWithNewSigner => Cause::ExternalCommitWithNewSigner,
            Error::ExternalCommitCredentialMismatch => Cause::ExternalCommitCredentialMismatch,
            Error::CannotRemoveSelf => Cause::CannotRemoveSelf,
            Error::MissingProposal => Cause::MissingProposal,
            Error::WrongProposalSenderType => Cause::WrongProposalSenderType,
            Error::PskError(cause) => return sites.psk.rejection(cause),
            Error::ProposalValidationError(cause) => {
                return Self::proposal_validation(sites.proposal_validation, cause)
            }
            Error::SignatureError(cause) => return sites.signature.rejection(cause),
            Error::MissingCredential => Cause::MissingCredential,
            Error::PublicTreeError(cause) => return Self::public_tree(sites.public_tree, cause),
            Error::InvalidExtensionError(cause) => return sites.invalid_extension.rejection(cause),
            Error::GroupContextExtensionsProposalValidationError(cause) => {
                return sites
                    .group_context_extensions_proposal_validation
                    .rejection(cause)
            }
            Error::TreeSyncAddLeaf(cause) => return sites.tree_sync_add_leaf.rejection(cause),
            Error::InvalidLeafNodeParameters => Cause::InvalidLeafNodeParameters,
            Error::InvalidExternalCommit(cause) => {
                return sites.invalid_external_commit.rejection(cause)
            }
            Error::LeafNodeValidation(cause) => {
                return Self::leaf_node_validation(sites.leaf_node_validation, cause)
            }
        };
        sites.own.rejection(cause)
    }

    fn proposal_validation(
        sites: ProposalValidationSites,
        error: openmls::prelude::ProposalValidationError,
    ) -> Self {
        use openmls::prelude::ProposalValidationError as Error;
        use OpenMlsProposalValidationFailure as Cause;
        let cause = match error {
            Error::LibraryError(..) => Cause::LibraryError,
            Error::UnknownMember => Cause::UnknownMember,
            Error::DuplicateSignatureKey => Cause::DuplicateSignatureKey,
            Error::DuplicateEncryptionKey => Cause::DuplicateEncryptionKey,
            Error::DuplicateInitKey => Cause::DuplicateInitKey,
            Error::InitEncryptionKeyCollision => Cause::InitEncryptionKeyCollision,
            Error::DuplicateMemberRemoval => Cause::DuplicateMemberRemoval,
            Error::UnknownMemberRemoval => Cause::UnknownMemberRemoval,
            Error::UpdateFromNonMember => Cause::UpdateFromNonMember,
            Error::CommitterIncludedOwnUpdate => Cause::CommitterIncludedOwnUpdate,
            Error::InsufficientCapabilities => Cause::InsufficientCapabilities,
            Error::InvalidAddProposalCiphersuiteOrVersion => {
                Cause::InvalidAddProposalCiphersuiteOrVersion
            }
            Error::Psk(cause) => return sites.psk.rejection(cause),
            Error::UnsupportedProposalType => Cause::UnsupportedProposalType,
            Error::LeafNodeValidation(cause) => {
                return Self::leaf_node_validation(sites.leaf_node_validation, cause)
            }
            Error::ExternalInitProposalInRegularCommit => {
                Cause::ExternalInitProposalInRegularCommit
            }
        };
        sites.own.rejection(cause)
    }

    fn public_tree(
        sites: PublicTreeSites,
        error: openmls::treesync::errors::PublicTreeError,
    ) -> Self {
        use openmls::treesync::errors::PublicTreeError as Error;
        use OpenMlsPublicTreeFailure as Cause;
        let cause = match error {
            Error::LibraryError(..) => Cause::LibraryError,
            Error::PublicKeyMismatch => Cause::PublicKeyMismatch,
            Error::DuplicateKeyPackage => Cause::DuplicateKeyPackage,
            Error::MissingKeyPackage => Cause::MissingKeyPackage,
            Error::MalformedTree => Cause::MalformedTree,
            Error::InvalidParentHash => Cause::InvalidParentHash,
            Error::IdentityMismatch => Cause::IdentityMismatch,
            Error::SignatureError(cause) => return sites.signature.rejection(cause),
        };
        sites.own.rejection(cause)
    }

    fn leaf_node_validation(
        sites: LeafNodeValidationSites,
        error: openmls::treesync::errors::LeafNodeValidationError,
    ) -> Self {
        use openmls::treesync::errors::LeafNodeValidationError as Error;
        use OpenMlsLeafNodeValidationFailure as Cause;
        let cause = match error {
            Error::Lifetime(cause) => return sites.lifetime.rejection(cause),
            Error::UnsupportedExtensions => Cause::UnsupportedExtensions,
            Error::UnsupportedProposals => Cause::UnsupportedProposals,
            Error::UnsupportedCredentials => Cause::UnsupportedCredentials,
            Error::CredentialNotInCapabilities => Cause::CredentialNotInCapabilities,
            Error::ExtensionsNotInCapabilities => Cause::ExtensionsNotInCapabilities,
            Error::CiphersuiteNotInCapabilities => Cause::CiphersuiteNotInCapabilities,
            Error::SignatureKeyAlreadyInUse => Cause::SignatureKeyAlreadyInUse,
            Error::EncryptionKeyAlreadyInUse => Cause::EncryptionKeyAlreadyInUse,
            Error::InvalidLeafNodeSource => Cause::InvalidLeafNodeSource,
            Error::LeafNodeCredentialNotSupportedByMember => {
                Cause::LeafNodeCredentialNotSupportedByMember
            }
            Error::MemberCredentialNotSupportedByLeafNode => {
                Cause::MemberCredentialNotSupportedByLeafNode
            }
        };
        sites.own.rejection(cause)
    }

    fn merge_pending_commit(
        sites: MergePendingCommitSites,
        error: openmls::prelude::MergePendingCommitError<
            openmls_memory_storage::MemoryStorageError,
        >,
    ) -> Self {
        use openmls::prelude::{MergeCommitError, MergePendingCommitError as Error};
        match error {
            Error::MlsGroupStateError(cause) => sites.group_state.rejection(cause),
            Error::MergeCommitError(MergeCommitError::LibraryError(..)) => {
                sites.merge_library_error
            }
            Error::MergeCommitError(MergeCommitError::StorageError(cause)) => {
                sites.merge_storage.rejection(cause)
            }
        }
    }

    fn export_secret(sites: ExportSecretSites, error: openmls::prelude::ExportSecretError) -> Self {
        use openmls::prelude::ExportSecretError as Error;
        match error {
            Error::LibraryError(..) => sites.library_error,
            Error::KeyLengthTooLong => sites.key_length_too_long,
            Error::GroupStateError(cause) => sites.group_state.rejection(cause),
        }
    }

    fn self_update(
        sites: SelfUpdateSites,
        error: openmls::prelude::SelfUpdateError<openmls_memory_storage::MemoryStorageError>,
    ) -> Self {
        use openmls::prelude::{CommitBuilderStageError as Stage, SelfUpdateError as Error};
        match error {
            Error::LibraryError(..) => sites.library_error,
            Error::CreateCommitError(cause) => Self::create_commit(sites.create_commit, cause),
            Error::CommitBuilderStageError(Stage::LibraryError(..)) => sites.stage_library_error,
            Error::CommitBuilderStageError(Stage::KeyStoreError(cause)) => {
                sites.stage_key_store.rejection(cause)
            }
            Error::GroupStateError(cause) => sites.group_state.rejection(cause),
            Error::StorageError(cause) => sites.storage.rejection(cause),
        }
    }

    fn remove_members(
        sites: RemoveMembersSites,
        error: openmls::prelude::RemoveMembersError<openmls_memory_storage::MemoryStorageError>,
    ) -> Self {
        use openmls::prelude::{
            CommitBuilderStageError as Stage, EmptyInputError, RemoveMembersError as Error,
        };
        match error {
            Error::LibraryError(..) => sites.library_error,
            Error::EmptyInput(EmptyInputError::AddMembers) => sites.empty_input_add_members,
            Error::EmptyInput(EmptyInputError::RemoveMembers) => sites.empty_input_remove_members,
            Error::CreateCommitError(cause) => Self::create_commit(sites.create_commit, cause),
            Error::CommitBuilderStageError(Stage::LibraryError(..)) => sites.stage_library_error,
            Error::CommitBuilderStageError(Stage::KeyStoreError(cause)) => {
                sites.stage_key_store.rejection(cause)
            }
            Error::GroupStateError(cause) => sites.group_state.rejection(cause),
            Error::UnknownMember => sites.unknown_member,
            Error::StorageError(cause) => sites.storage.rejection(cause),
        }
    }

    pub(crate) fn crypto_initial_group_create(
        error: openmls::prelude::NewGroupError<openmls_memory_storage::MemoryStorageError>,
    ) -> Self {
        match error {
            openmls::prelude::NewGroupError::LibraryError(..) => {
                Self::CryptoInitialGroupCreateLibraryError
            }
            openmls::prelude::NewGroupError::NoMatchingKeyPackage => {
                Self::CryptoInitialGroupCreateNoMatchingKeyPackage
            }
            openmls::prelude::NewGroupError::StorageError(cause_0) => {
                OpenMlsMemoryStorageFailureSite::CryptoInitialGroupCreateStorageError
                    .rejection(cause_0)
            }
            openmls::prelude::NewGroupError::UnsupportedProposalType => {
                Self::CryptoInitialGroupCreateUnsupportedProposalType
            }
            openmls::prelude::NewGroupError::UnsupportedExtensionType => {
                Self::CryptoInitialGroupCreateUnsupportedExtensionType
            }
            openmls::prelude::NewGroupError::InvalidExtensions(cause_0) => {
                OpenMlsInvalidExtensionFailureSite::CryptoInitialGroupCreateInvalidExtensions
                    .rejection(cause_0)
            }
            openmls::prelude::NewGroupError::GroupAlreadyExists => {
                Self::CryptoInitialGroupCreateGroupAlreadyExists
            }
            openmls::prelude::NewGroupError::UnsupportedCiphersuite(..) => {
                Self::CryptoInitialGroupCreateUnsupportedCiphersuite
            }
        }
    }

    const INITIAL_GROUP_SELF_UPDATE_CREATE_COMMIT_ERROR_SITES: CreateCommitSites = CreateCommitSites {
        own: OpenMlsCreateCommitFailureSite::CryptoInitialGroupSelfUpdateCreateCommitError,
        psk: OpenMlsPskFailureSite::CryptoInitialGroupSelfUpdateCreateCommitErrorPskError,
        proposal_validation: ProposalValidationSites {
            own: OpenMlsProposalValidationFailureSite::CryptoInitialGroupSelfUpdateCreateCommitErrorProposalValidationError,
            psk: OpenMlsPskFailureSite::CryptoInitialGroupSelfUpdateCreateCommitErrorProposalValidationErrorPsk,
            leaf_node_validation: LeafNodeValidationSites {
                own: OpenMlsLeafNodeValidationFailureSite::CryptoInitialGroupSelfUpdateCreateCommitErrorProposalValidationErrorLeafNodeValidation,
                lifetime: OpenMlsLifetimeFailureSite::CryptoInitialGroupSelfUpdateCreateCommitErrorProposalValidationErrorLeafNodeValidationLifetime,
            },
        },
        signature: OpenMlsSignatureFailureSite::CryptoInitialGroupSelfUpdateCreateCommitErrorSignatureError,
        public_tree: PublicTreeSites {
            own: OpenMlsPublicTreeFailureSite::CryptoInitialGroupSelfUpdateCreateCommitErrorPublicTreeError,
            signature: OpenMlsSignatureFailureSite::CryptoInitialGroupSelfUpdateCreateCommitErrorPublicTreeErrorSignatureError,
        },
        invalid_extension: OpenMlsInvalidExtensionFailureSite::CryptoInitialGroupSelfUpdateCreateCommitErrorInvalidExtensionError,
        group_context_extensions_proposal_validation: OpenMlsGroupContextExtensionsProposalValidationFailureSite::CryptoInitialGroupSelfUpdateCreateCommitErrorGroupContextExtensionsProposalValidationError,
        tree_sync_add_leaf: OpenMlsTreeSyncAddLeafFailureSite::CryptoInitialGroupSelfUpdateCreateCommitErrorTreeSyncAddLeaf,
        invalid_external_commit: OpenMlsExternalCommitValidationFailureSite::CryptoInitialGroupSelfUpdateCreateCommitErrorInvalidExternalCommit,
        leaf_node_validation: LeafNodeValidationSites {
            own: OpenMlsLeafNodeValidationFailureSite::CryptoInitialGroupSelfUpdateCreateCommitErrorLeafNodeValidation,
            lifetime: OpenMlsLifetimeFailureSite::CryptoInitialGroupSelfUpdateCreateCommitErrorLeafNodeValidationLifetime,
        },
    };

    pub(crate) fn crypto_initial_group_self_update(
        error: openmls::prelude::SelfUpdateError<openmls_memory_storage::MemoryStorageError>,
    ) -> Self {
        Self::self_update(
            SelfUpdateSites {
                library_error: Self::CryptoInitialGroupSelfUpdateLibraryError,
                create_commit: Self::INITIAL_GROUP_SELF_UPDATE_CREATE_COMMIT_ERROR_SITES,
                stage_library_error: Self::CryptoInitialGroupSelfUpdateCommitBuilderStageErrorLibraryError,
                stage_key_store: OpenMlsMemoryStorageFailureSite::CryptoInitialGroupSelfUpdateCommitBuilderStageErrorKeyStoreError,
                group_state: OpenMlsGroupStateFailureSite::CryptoInitialGroupSelfUpdateGroupStateError,
                storage: OpenMlsMemoryStorageFailureSite::CryptoInitialGroupSelfUpdateStorageError,
            },
            error,
        )
    }

    pub(crate) fn crypto_initial_pending_commit_merge(
        error: openmls::prelude::MergePendingCommitError<
            openmls_memory_storage::MemoryStorageError,
        >,
    ) -> Self {
        Self::merge_pending_commit(
            MergePendingCommitSites {
                group_state: OpenMlsGroupStateFailureSite::CryptoInitialPendingCommitMergeMlsGroupStateError,
                merge_library_error: Self::CryptoInitialPendingCommitMergeMergeCommitErrorLibraryError,
                merge_storage: OpenMlsMemoryStorageFailureSite::CryptoInitialPendingCommitMergeMergeCommitErrorStorageError,
            },
            error,
        )
    }

    pub(crate) fn crypto_initial_exporter_secret(
        error: openmls::prelude::ExportSecretError,
    ) -> Self {
        Self::export_secret(
            ExportSecretSites {
                library_error: Self::CryptoInitialExporterSecretLibraryError,
                key_length_too_long: Self::CryptoInitialExporterSecretKeyLengthTooLong,
                group_state:
                    OpenMlsGroupStateFailureSite::CryptoInitialExporterSecretGroupStateError,
            },
            error,
        )
    }

    pub(crate) fn crypto_application_message_create(
        error: openmls::prelude::CreateMessageError,
    ) -> Self {
        match error {
            openmls::prelude::CreateMessageError::LibraryError(..) => {
                Self::CryptoApplicationMessageCreateLibraryError
            }
            openmls::prelude::CreateMessageError::GroupStateError(cause_0) => {
                OpenMlsGroupStateFailureSite::CryptoApplicationMessageCreateGroupStateError
                    .rejection(cause_0)
            }
        }
    }

    pub(crate) fn crypto_application_message_encode(
        error: openmls::framing::errors::MlsMessageError,
    ) -> Self {
        match error {
            openmls::framing::errors::MlsMessageError::UnableToDecode => {
                Self::CryptoApplicationMessageEncodeUnableToDecode
            }
            openmls::framing::errors::MlsMessageError::UnableToEncode => {
                Self::CryptoApplicationMessageEncodeUnableToEncode
            }
        }
    }

    const ADD_MEMBER_COMMIT_CREATE_CREATE_COMMIT_ERROR_SITES: CreateCommitSites = CreateCommitSites {
        own: OpenMlsCreateCommitFailureSite::CryptoAddMemberCommitCreateCreateCommitError,
        psk: OpenMlsPskFailureSite::CryptoAddMemberCommitCreateCreateCommitErrorPskError,
        proposal_validation: ProposalValidationSites {
            own: OpenMlsProposalValidationFailureSite::CryptoAddMemberCommitCreateCreateCommitErrorProposalValidationError,
            psk: OpenMlsPskFailureSite::CryptoAddMemberCommitCreateCreateCommitErrorProposalValidationErrorPsk,
            leaf_node_validation: LeafNodeValidationSites {
                own: OpenMlsLeafNodeValidationFailureSite::CryptoAddMemberCommitCreateCreateCommitErrorProposalValidationErrorLeafNodeValidation,
                lifetime: OpenMlsLifetimeFailureSite::CryptoAddMemberCommitCreateCreateCommitErrorProposalValidationErrorLeafNodeValidationLifetime,
            },
        },
        signature: OpenMlsSignatureFailureSite::CryptoAddMemberCommitCreateCreateCommitErrorSignatureError,
        public_tree: PublicTreeSites {
            own: OpenMlsPublicTreeFailureSite::CryptoAddMemberCommitCreateCreateCommitErrorPublicTreeError,
            signature: OpenMlsSignatureFailureSite::CryptoAddMemberCommitCreateCreateCommitErrorPublicTreeErrorSignatureError,
        },
        invalid_extension: OpenMlsInvalidExtensionFailureSite::CryptoAddMemberCommitCreateCreateCommitErrorInvalidExtensionError,
        group_context_extensions_proposal_validation: OpenMlsGroupContextExtensionsProposalValidationFailureSite::CryptoAddMemberCommitCreateCreateCommitErrorGroupContextExtensionsProposalValidationError,
        tree_sync_add_leaf: OpenMlsTreeSyncAddLeafFailureSite::CryptoAddMemberCommitCreateCreateCommitErrorTreeSyncAddLeaf,
        invalid_external_commit: OpenMlsExternalCommitValidationFailureSite::CryptoAddMemberCommitCreateCreateCommitErrorInvalidExternalCommit,
        leaf_node_validation: LeafNodeValidationSites {
            own: OpenMlsLeafNodeValidationFailureSite::CryptoAddMemberCommitCreateCreateCommitErrorLeafNodeValidation,
            lifetime: OpenMlsLifetimeFailureSite::CryptoAddMemberCommitCreateCreateCommitErrorLeafNodeValidationLifetime,
        },
    };

    pub(crate) fn crypto_add_member_commit_create(
        error: openmls::prelude::AddMembersError<openmls_memory_storage::MemoryStorageError>,
    ) -> Self {
        match error {
openmls::prelude::AddMembersError::LibraryError(..) => Self::CryptoAddMemberCommitCreateLibraryError,
openmls::prelude::AddMembersError::EmptyInput(cause_0) => match cause_0 {
openmls::prelude::EmptyInputError::AddMembers => Self::CryptoAddMemberCommitCreateEmptyInputAddMembers,
openmls::prelude::EmptyInputError::RemoveMembers => Self::CryptoAddMemberCommitCreateEmptyInputRemoveMembers,
},
openmls::prelude::AddMembersError::CreateCommitError(cause_0) => Self::create_commit(Self::ADD_MEMBER_COMMIT_CREATE_CREATE_COMMIT_ERROR_SITES, cause_0),
openmls::prelude::AddMembersError::CommitBuilderStageError(cause_0) => match cause_0 {
openmls::prelude::CommitBuilderStageError::LibraryError(..) => Self::CryptoAddMemberCommitCreateCommitBuilderStageErrorLibraryError,
openmls::prelude::CommitBuilderStageError::KeyStoreError(cause_1) => OpenMlsMemoryStorageFailureSite::CryptoAddMemberCommitCreateCommitBuilderStageErrorKeyStoreError.rejection(cause_1),
},
openmls::prelude::AddMembersError::GroupStateError(cause_0) => OpenMlsGroupStateFailureSite::CryptoAddMemberCommitCreateGroupStateError.rejection(cause_0),
openmls::prelude::AddMembersError::StorageError(cause_0) => OpenMlsMemoryStorageFailureSite::CryptoAddMemberCommitCreateStorageError.rejection(cause_0),
}
    }

    pub(crate) fn crypto_add_member_pending_commit_merge(
        error: openmls::prelude::MergePendingCommitError<
            openmls_memory_storage::MemoryStorageError,
        >,
    ) -> Self {
        Self::merge_pending_commit(
            MergePendingCommitSites {
                group_state: OpenMlsGroupStateFailureSite::CryptoAddMemberPendingCommitMergeMlsGroupStateError,
                merge_library_error: Self::CryptoAddMemberPendingCommitMergeMergeCommitErrorLibraryError,
                merge_storage: OpenMlsMemoryStorageFailureSite::CryptoAddMemberPendingCommitMergeMergeCommitErrorStorageError,
            },
            error,
        )
    }

    const WELCOME_GROUP_CREATE_LEAF_NODE_VALIDATION_SITES: LeafNodeValidationSites =
        LeafNodeValidationSites {
            own: OpenMlsLeafNodeValidationFailureSite::CryptoWelcomeGroupCreateLeafNodeValidation,
            lifetime:
                OpenMlsLifetimeFailureSite::CryptoWelcomeGroupCreateLeafNodeValidationLifetime,
        };

    const WELCOME_GROUP_CREATE_PUBLIC_GROUP_ERROR_LEAF_NODE_VALIDATION_SITES: LeafNodeValidationSites = LeafNodeValidationSites {
        own: OpenMlsLeafNodeValidationFailureSite::CryptoWelcomeGroupCreatePublicGroupErrorLeafNodeValidation,
        lifetime: OpenMlsLifetimeFailureSite::CryptoWelcomeGroupCreatePublicGroupErrorLeafNodeValidationLifetime,
    };

    const WELCOME_GROUP_CREATE_PUBLIC_GROUP_ERROR_TREE_SYNC_ERROR_PUBLIC_TREE_ERROR_SITES: PublicTreeSites = PublicTreeSites {
        own: OpenMlsPublicTreeFailureSite::CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorPublicTreeError,
        signature: OpenMlsSignatureFailureSite::CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorPublicTreeErrorSignatureError,
    };

    const WELCOME_GROUP_CREATE_PUBLIC_TREE_ERROR_SITES: PublicTreeSites = PublicTreeSites {
        own: OpenMlsPublicTreeFailureSite::CryptoWelcomeGroupCreatePublicTreeError,
        signature:
            OpenMlsSignatureFailureSite::CryptoWelcomeGroupCreatePublicTreeErrorSignatureError,
    };

    pub(crate) fn crypto_welcome_group_create(
        error: openmls::prelude::WelcomeError<openmls_memory_storage::MemoryStorageError>,
    ) -> Self {
        match error {
openmls::prelude::WelcomeError::GroupSecrets(cause_0) => match cause_0 {
openmls::messages::GroupSecretsError::DecryptionFailed => Self::CryptoWelcomeGroupCreateGroupSecretsDecryptionFailed,
openmls::messages::GroupSecretsError::Malformed => Self::CryptoWelcomeGroupCreateGroupSecretsMalformed,
},
openmls::prelude::WelcomeError::PrivateInitKeyNotFound => Self::CryptoWelcomeGroupCreatePrivateInitKeyNotFound,
openmls::prelude::WelcomeError::LibraryError(..) => Self::CryptoWelcomeGroupCreateLibraryError,
openmls::prelude::WelcomeError::CiphersuiteMismatch => Self::CryptoWelcomeGroupCreateCiphersuiteMismatch,
openmls::prelude::WelcomeError::UnsupportedCiphersuite(..) => Self::CryptoWelcomeGroupCreateUnsupportedCiphersuite,
openmls::prelude::WelcomeError::KeySchedule(cause_0) => match cause_0 {
openmls::schedule::errors::KeyScheduleError::LibraryError(..) => Self::CryptoWelcomeGroupCreateKeyScheduleLibraryError,
openmls::schedule::errors::KeyScheduleError::InvalidState(cause_1) => match cause_1 {
openmls::schedule::errors::ErrorState::Init => Self::CryptoWelcomeGroupCreateKeyScheduleInvalidStateInit,
openmls::schedule::errors::ErrorState::Context => Self::CryptoWelcomeGroupCreateKeyScheduleInvalidStateContext,
},
openmls::schedule::errors::KeyScheduleError::CryptoError(cause_1) => OpenMlsCryptoFailureSite::CryptoWelcomeGroupCreateKeyScheduleCryptoError.rejection(cause_1),
},
openmls::prelude::WelcomeError::GroupInfo(cause_0) => match cause_0 {
openmls::messages::group_info::GroupInfoError::DecryptionFailed => Self::CryptoWelcomeGroupCreateGroupInfoDecryptionFailed,
openmls::messages::group_info::GroupInfoError::Malformed => Self::CryptoWelcomeGroupCreateGroupInfoMalformed,
},
openmls::prelude::WelcomeError::JoinerSecretNotFound => Self::CryptoWelcomeGroupCreateJoinerSecretNotFound,
openmls::prelude::WelcomeError::MissingRatchetTree => Self::CryptoWelcomeGroupCreateMissingRatchetTree,
openmls::prelude::WelcomeError::ConfirmationTagMismatch => Self::CryptoWelcomeGroupCreateConfirmationTagMismatch,
openmls::prelude::WelcomeError::InvalidGroupInfoSignature => Self::CryptoWelcomeGroupCreateInvalidGroupInfoSignature,
openmls::prelude::WelcomeError::UnsupportedMlsVersion => Self::CryptoWelcomeGroupCreateUnsupportedMlsVersion,
openmls::prelude::WelcomeError::UnsupportedCapability => Self::CryptoWelcomeGroupCreateUnsupportedCapability,
openmls::prelude::WelcomeError::UnknownSender => Self::CryptoWelcomeGroupCreateUnknownSender,
openmls::prelude::WelcomeError::NotAWelcomeMessage => Self::CryptoWelcomeGroupCreateNotAWelcomeMessage,
openmls::prelude::WelcomeError::MalformedWelcomeMessage => Self::CryptoWelcomeGroupCreateMalformedWelcomeMessage,
openmls::prelude::WelcomeError::UnableToDecrypt => Self::CryptoWelcomeGroupCreateUnableToDecrypt,
openmls::prelude::WelcomeError::UnsupportedExtensions => Self::CryptoWelcomeGroupCreateUnsupportedExtensions,
openmls::prelude::WelcomeError::Psk(cause_0) => OpenMlsPskFailureSite::CryptoWelcomeGroupCreatePsk.rejection(cause_0),
openmls::prelude::WelcomeError::NoMatchingEncryptionKey => Self::CryptoWelcomeGroupCreateNoMatchingEncryptionKey,
openmls::prelude::WelcomeError::NoMatchingKeyPackage => Self::CryptoWelcomeGroupCreateNoMatchingKeyPackage,
openmls::prelude::WelcomeError::PublicTreeError(cause_0) => Self::public_tree(Self::WELCOME_GROUP_CREATE_PUBLIC_TREE_ERROR_SITES, cause_0),
openmls::prelude::WelcomeError::PublicGroupError(cause_0) => match cause_0 {
openmls::prelude::CreationFromExternalError::LibraryError(..) => Self::CryptoWelcomeGroupCreatePublicGroupErrorLibraryError,
openmls::prelude::CreationFromExternalError::UnsupportedCiphersuite(..) => Self::CryptoWelcomeGroupCreatePublicGroupErrorUnsupportedCiphersuite,
openmls::prelude::CreationFromExternalError::TreeSyncError(cause_1) => match cause_1 {
openmls::treesync::errors::TreeSyncFromNodesError::LibraryError(..) => Self::CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorLibraryError,
openmls::treesync::errors::TreeSyncFromNodesError::PublicTreeError(cause_2) => Self::public_tree(Self::WELCOME_GROUP_CREATE_PUBLIC_GROUP_ERROR_TREE_SYNC_ERROR_PUBLIC_TREE_ERROR_SITES, cause_2),
openmls::treesync::errors::TreeSyncFromNodesError::RatchetTreeError(cause_2) => match cause_2 {
openmls::treesync::RatchetTreeError::MissingNodes => Self::CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorRatchetTreeErrorMissingNodes,
openmls::treesync::RatchetTreeError::TrailingBlankNodes => Self::CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorRatchetTreeErrorTrailingBlankNodes,
openmls::treesync::RatchetTreeError::InvalidNodeSignature => Self::CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorRatchetTreeErrorInvalidNodeSignature,
openmls::treesync::RatchetTreeError::WrongNodeType => Self::CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorRatchetTreeErrorWrongNodeType,
},
},
openmls::prelude::CreationFromExternalError::UnknownSender => Self::CryptoWelcomeGroupCreatePublicGroupErrorUnknownSender,
openmls::prelude::CreationFromExternalError::InvalidGroupInfoSignature => Self::CryptoWelcomeGroupCreatePublicGroupErrorInvalidGroupInfoSignature,
openmls::prelude::CreationFromExternalError::TreeHashMismatch => Self::CryptoWelcomeGroupCreatePublicGroupErrorTreeHashMismatch,
openmls::prelude::CreationFromExternalError::UnsupportedMlsVersion => Self::CryptoWelcomeGroupCreatePublicGroupErrorUnsupportedMlsVersion,
openmls::prelude::CreationFromExternalError::LeafNodeValidation(cause_1) => Self::leaf_node_validation(Self::WELCOME_GROUP_CREATE_PUBLIC_GROUP_ERROR_LEAF_NODE_VALIDATION_SITES, cause_1),
openmls::prelude::CreationFromExternalError::WriteToStorageError(cause_1) => OpenMlsMemoryStorageFailureSite::CryptoWelcomeGroupCreatePublicGroupErrorWriteToStorageError.rejection(cause_1),
openmls::prelude::CreationFromExternalError::UnmergedLeafNotADescendant => Self::CryptoWelcomeGroupCreatePublicGroupErrorUnmergedLeafNotADescendant,
openmls::prelude::CreationFromExternalError::IntermediateNodeMissingUnmergedLeaf => Self::CryptoWelcomeGroupCreatePublicGroupErrorIntermediateNodeMissingUnmergedLeaf,
openmls::prelude::CreationFromExternalError::DuplicateEncryptionKey => Self::CryptoWelcomeGroupCreatePublicGroupErrorDuplicateEncryptionKey,
openmls::prelude::CreationFromExternalError::DuplicateSignatureKey => Self::CryptoWelcomeGroupCreatePublicGroupErrorDuplicateSignatureKey,
},
openmls::prelude::WelcomeError::LeafNodeValidation(cause_0) => Self::leaf_node_validation(Self::WELCOME_GROUP_CREATE_LEAF_NODE_VALIDATION_SITES, cause_0),
openmls::prelude::WelcomeError::StorageError(cause_0) => OpenMlsMemoryStorageFailureSite::CryptoWelcomeGroupCreateStorageError.rejection(cause_0),
openmls::prelude::WelcomeError::GroupAlreadyExists => Self::CryptoWelcomeGroupCreateGroupAlreadyExists,
}
    }

    pub(crate) fn crypto_welcome_key_package_hash(error: openmls::prelude::LibraryError) -> Self {
        {
            drop(error);
            Self::CryptoWelcomeKeyPackageHashLibraryOpaque
        }
    }

    pub(crate) fn crypto_received_commit_protocol_convert(
        error: openmls::framing::errors::ProtocolMessageError,
    ) -> Self {
        match error {
            openmls::framing::errors::ProtocolMessageError::WrongWireFormat => {
                Self::CryptoReceivedCommitProtocolConvertWrongWireFormat
            }
        }
    }

    const RECEIVED_COMMIT_PROCESS_INVALID_COMMIT_LEAF_NODE_VALIDATION_SITES: LeafNodeValidationSites = LeafNodeValidationSites {
        own: OpenMlsLeafNodeValidationFailureSite::CryptoReceivedCommitProcessInvalidCommitLeafNodeValidation,
        lifetime: OpenMlsLifetimeFailureSite::CryptoReceivedCommitProcessInvalidCommitLeafNodeValidationLifetime,
    };

    const RECEIVED_COMMIT_PROCESS_INVALID_COMMIT_PROPOSAL_VALIDATION_ERROR_SITES: ProposalValidationSites = ProposalValidationSites {
        own: OpenMlsProposalValidationFailureSite::CryptoReceivedCommitProcessInvalidCommitProposalValidationError,
        psk: OpenMlsPskFailureSite::CryptoReceivedCommitProcessInvalidCommitProposalValidationErrorPsk,
        leaf_node_validation: LeafNodeValidationSites {
            own: OpenMlsLeafNodeValidationFailureSite::CryptoReceivedCommitProcessInvalidCommitProposalValidationErrorLeafNodeValidation,
            lifetime: OpenMlsLifetimeFailureSite::CryptoReceivedCommitProcessInvalidCommitProposalValidationErrorLeafNodeValidationLifetime,
        },
    };

    pub(crate) fn crypto_received_commit_process(
        error: openmls::prelude::ProcessMessageError<openmls_memory_storage::MemoryStorageError>,
    ) -> Self {
        match error {
openmls::prelude::ProcessMessageError::LibraryError(..) => Self::CryptoReceivedCommitProcessLibraryError,
openmls::prelude::ProcessMessageError::StorageError(cause_0) => OpenMlsMemoryStorageFailureSite::CryptoReceivedCommitProcessStorageError.rejection(cause_0),
openmls::prelude::ProcessMessageError::IncompatibleWireFormat => Self::CryptoReceivedCommitProcessIncompatibleWireFormat,
openmls::prelude::ProcessMessageError::ValidationError(cause_0) => match cause_0 {
openmls::prelude::ValidationError::LibraryError(..) => Self::CryptoReceivedCommitProcessValidationErrorLibraryError,
openmls::prelude::ValidationError::WrongGroupId => Self::CryptoReceivedCommitProcessValidationErrorWrongGroupId,
openmls::prelude::ValidationError::WrongEpoch => Self::CryptoReceivedCommitProcessValidationErrorWrongEpoch,
openmls::prelude::ValidationError::NotACommit => Self::CryptoReceivedCommitProcessValidationErrorNotACommit,
openmls::prelude::ValidationError::NotAnExternalAddProposal => Self::CryptoReceivedCommitProcessValidationErrorNotAnExternalAddProposal,
openmls::prelude::ValidationError::NoPath => Self::CryptoReceivedCommitProcessValidationErrorNoPath,
openmls::prelude::ValidationError::UnencryptedApplicationMessage => Self::CryptoReceivedCommitProcessValidationErrorUnencryptedApplicationMessage,
openmls::prelude::ValidationError::UnknownMember => Self::CryptoReceivedCommitProcessValidationErrorUnknownMember,
openmls::prelude::ValidationError::MissingMembershipTag => Self::CryptoReceivedCommitProcessValidationErrorMissingMembershipTag,
openmls::prelude::ValidationError::InvalidMembershipTag => Self::CryptoReceivedCommitProcessValidationErrorInvalidMembershipTag,
openmls::prelude::ValidationError::MissingConfirmationTag => Self::CryptoReceivedCommitProcessValidationErrorMissingConfirmationTag,
openmls::prelude::ValidationError::WrongWireFormat => Self::CryptoReceivedCommitProcessValidationErrorWrongWireFormat,
openmls::prelude::ValidationError::InvalidSignature => Self::CryptoReceivedCommitProcessValidationErrorInvalidSignature,
openmls::prelude::ValidationError::NonMemberApplicationMessage => Self::CryptoReceivedCommitProcessValidationErrorNonMemberApplicationMessage,
openmls::prelude::ValidationError::UnableToDecrypt(cause_1) => match cause_1 {
openmls::framing::errors::MessageDecryptionError::LibraryError(..) => Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptLibraryError,
openmls::framing::errors::MessageDecryptionError::GenerationOutOfBound => Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptGenerationOutOfBound,
openmls::framing::errors::MessageDecryptionError::AeadError => Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptAeadError,
openmls::framing::errors::MessageDecryptionError::WrongWireFormat => Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptWrongWireFormat,
openmls::framing::errors::MessageDecryptionError::MalformedContent => Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptMalformedContent,
openmls::framing::errors::MessageDecryptionError::SecretTreeError(cause_2) => match cause_2 {
openmls::framing::errors::SecretTreeError::TooDistantInThePast => Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorTooDistantInThePast,
openmls::framing::errors::SecretTreeError::TooDistantInTheFuture => Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorTooDistantInTheFuture,
openmls::framing::errors::SecretTreeError::IndexOutOfBounds => Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorIndexOutOfBounds,
openmls::framing::errors::SecretTreeError::SecretReuseError => Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorSecretReuseError,
openmls::framing::errors::SecretTreeError::RatchetTypeError => Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorRatchetTypeError,
openmls::framing::errors::SecretTreeError::RatchetTooLong => Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorRatchetTooLong,
openmls::framing::errors::SecretTreeError::LibraryError => Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorLibraryError,
openmls::framing::errors::SecretTreeError::CodecError(cause_3) => TlsCodecFailureSite::CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorCodecError.rejection(cause_3),
openmls::framing::errors::SecretTreeError::CryptoError(cause_3) => OpenMlsCryptoFailureSite::CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorCryptoError.rejection(cause_3),
},
},
openmls::prelude::ValidationError::NoPastEpochData => Self::CryptoReceivedCommitProcessValidationErrorNoPastEpochData,
openmls::prelude::ValidationError::UnauthorizedExternalSender => Self::CryptoReceivedCommitProcessValidationErrorUnauthorizedExternalSender,
openmls::prelude::ValidationError::NoExternalSendersExtension => Self::CryptoReceivedCommitProcessValidationErrorNoExternalSendersExtension,
openmls::prelude::ValidationError::KeyPackageVerifyError(cause_1) => match cause_1 {
openmls::prelude::KeyPackageVerifyError::LibraryError(..) => Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorLibraryError,
openmls::prelude::KeyPackageVerifyError::LifetimeError(cause_2) => OpenMlsLifetimeFailureSite::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorLifetimeError.rejection(cause_2),
openmls::prelude::KeyPackageVerifyError::MissingLifetime => Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorMissingLifetime,
openmls::prelude::KeyPackageVerifyError::UnsupportedExtension => Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorUnsupportedExtension,
openmls::prelude::KeyPackageVerifyError::InvalidSignature => Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorInvalidSignature,
openmls::prelude::KeyPackageVerifyError::InvalidLeafNodeSignature => Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorInvalidLeafNodeSignature,
openmls::prelude::KeyPackageVerifyError::InvalidLeafNodeSourceType => Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorInvalidLeafNodeSourceType,
openmls::prelude::KeyPackageVerifyError::InitKeyEqualsEncryptionKey => Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorInitKeyEqualsEncryptionKey,
openmls::prelude::KeyPackageVerifyError::InvalidProtocolVersion => Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorInvalidProtocolVersion,
openmls::prelude::KeyPackageVerifyError::ExtensionTypeNotValidInKeyPackage(..) => Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorExtensionTypeNotValidInKeyPackage,
},
openmls::prelude::ValidationError::UpdatePathError(cause_1) => match cause_1 {
openmls::treesync::errors::UpdatePathError::InvalidType => Self::CryptoReceivedCommitProcessValidationErrorUpdatePathErrorInvalidType,
openmls::treesync::errors::UpdatePathError::SignatureError(cause_2) => OpenMlsSignatureFailureSite::CryptoReceivedCommitProcessValidationErrorUpdatePathErrorSignatureError.rejection(cause_2),
},
openmls::prelude::ValidationError::InvalidLeafNodeSignature => Self::CryptoReceivedCommitProcessValidationErrorInvalidLeafNodeSignature,
openmls::prelude::ValidationError::InvalidLeafNodeSourceType => Self::CryptoReceivedCommitProcessValidationErrorInvalidLeafNodeSourceType,
openmls::prelude::ValidationError::InvalidSenderType => Self::CryptoReceivedCommitProcessValidationErrorInvalidSenderType,
openmls::prelude::ValidationError::CommitterIncludedOwnUpdate => Self::CryptoReceivedCommitProcessValidationErrorCommitterIncludedOwnUpdate,
openmls::prelude::ValidationError::InvalidAddProposalCiphersuite => Self::CryptoReceivedCommitProcessValidationErrorInvalidAddProposalCiphersuite,
openmls::prelude::ValidationError::ExternalCommitValidation(cause_1) => OpenMlsExternalCommitValidationFailureSite::CryptoReceivedCommitProcessValidationErrorExternalCommitValidation.rejection(cause_1),
openmls::prelude::ValidationError::InvalidExtension(cause_1) => OpenMlsInvalidExtensionFailureSite::CryptoReceivedCommitProcessValidationErrorInvalidExtension.rejection(cause_1),
},
openmls::prelude::ProcessMessageError::GroupStateError(cause_0) => OpenMlsGroupStateFailureSite::CryptoReceivedCommitProcessGroupStateError.rejection(cause_0),
openmls::prelude::ProcessMessageError::InvalidCommit(cause_0) => match cause_0 {
openmls::prelude::StageCommitError::LibraryError(..) => Self::CryptoReceivedCommitProcessInvalidCommitLibraryError,
openmls::prelude::StageCommitError::EpochMismatch => Self::CryptoReceivedCommitProcessInvalidCommitEpochMismatch,
openmls::prelude::StageCommitError::OwnCommitMismatch => Self::CryptoReceivedCommitProcessInvalidCommitOwnCommitMismatch,
openmls::prelude::StageCommitError::WrongPlaintextContentType => Self::CryptoReceivedCommitProcessInvalidCommitWrongPlaintextContentType,
openmls::prelude::StageCommitError::PathLeafNodeVerificationFailure => Self::CryptoReceivedCommitProcessInvalidCommitPathLeafNodeVerificationFailure,
openmls::prelude::StageCommitError::RequiredPathNotFound => Self::CryptoReceivedCommitProcessInvalidCommitRequiredPathNotFound,
openmls::prelude::StageCommitError::ConfirmationTagMissing => Self::CryptoReceivedCommitProcessInvalidCommitConfirmationTagMissing,
openmls::prelude::StageCommitError::ConfirmationTagMismatch => Self::CryptoReceivedCommitProcessInvalidCommitConfirmationTagMismatch,
openmls::prelude::StageCommitError::AttemptedSelfRemoval => Self::CryptoReceivedCommitProcessInvalidCommitAttemptedSelfRemoval,
openmls::prelude::StageCommitError::MissingProposal => Self::CryptoReceivedCommitProcessInvalidCommitMissingProposal,
openmls::prelude::StageCommitError::OwnKeyNotFound => Self::CryptoReceivedCommitProcessInvalidCommitOwnKeyNotFound,
openmls::prelude::StageCommitError::InconsistentSenderIndex => Self::CryptoReceivedCommitProcessInvalidCommitInconsistentSenderIndex,
openmls::prelude::StageCommitError::SenderTypeExternal => Self::CryptoReceivedCommitProcessInvalidCommitSenderTypeExternal,
openmls::prelude::StageCommitError::SenderTypeNewMemberProposal => Self::CryptoReceivedCommitProcessInvalidCommitSenderTypeNewMemberProposal,
openmls::prelude::StageCommitError::TooManyNewMembers => Self::CryptoReceivedCommitProcessInvalidCommitTooManyNewMembers,
openmls::prelude::StageCommitError::ProposalValidationError(cause_1) => Self::proposal_validation(Self::RECEIVED_COMMIT_PROCESS_INVALID_COMMIT_PROPOSAL_VALIDATION_ERROR_SITES, cause_1),
openmls::prelude::StageCommitError::PskError(cause_1) => OpenMlsPskFailureSite::CryptoReceivedCommitProcessInvalidCommitPskError.rejection(cause_1),
openmls::prelude::StageCommitError::ExternalCommitValidation(cause_1) => OpenMlsExternalCommitValidationFailureSite::CryptoReceivedCommitProcessInvalidCommitExternalCommitValidation.rejection(cause_1),
openmls::prelude::StageCommitError::UpdatePathError(cause_1) => match cause_1 {
openmls::treesync::errors::ApplyUpdatePathError::LibraryError(..) => Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorLibraryError,
openmls::treesync::errors::ApplyUpdatePathError::PathLengthMismatch => Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorPathLengthMismatch,
openmls::treesync::errors::ApplyUpdatePathError::PathMismatch => Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorPathMismatch,
openmls::treesync::errors::ApplyUpdatePathError::ParentHashMismatch => Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorParentHashMismatch,
openmls::treesync::errors::ApplyUpdatePathError::MissingParentHash => Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorMissingParentHash,
openmls::treesync::errors::ApplyUpdatePathError::UnableToDecrypt => Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorUnableToDecrypt,
openmls::treesync::errors::ApplyUpdatePathError::MissingSender => Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorMissingSender,
openmls::treesync::errors::ApplyUpdatePathError::TreeFull => Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorTreeFull,
openmls::treesync::errors::ApplyUpdatePathError::InconsistentSenderIndex => Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorInconsistentSenderIndex,
openmls::treesync::errors::ApplyUpdatePathError::MissingOwnLeaf => Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorMissingOwnLeaf,
openmls::treesync::errors::ApplyUpdatePathError::MissingCiphertext => Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorMissingCiphertext,
},
openmls::prelude::StageCommitError::MissingDecryptionKey => Self::CryptoReceivedCommitProcessInvalidCommitMissingDecryptionKey,
openmls::prelude::StageCommitError::VerifiedUpdatePathError(cause_1) => match cause_1 {
openmls::treesync::errors::UpdatePathError::InvalidType => Self::CryptoReceivedCommitProcessInvalidCommitVerifiedUpdatePathErrorInvalidType,
openmls::treesync::errors::UpdatePathError::SignatureError(cause_2) => OpenMlsSignatureFailureSite::CryptoReceivedCommitProcessInvalidCommitVerifiedUpdatePathErrorSignatureError.rejection(cause_2),
},
openmls::prelude::StageCommitError::GroupContextExtensionsProposalValidationError(cause_1) => OpenMlsGroupContextExtensionsProposalValidationFailureSite::CryptoReceivedCommitProcessInvalidCommitGroupContextExtensionsProposalValidationError.rejection(cause_1),
openmls::prelude::StageCommitError::LeafNodeValidation(cause_1) => Self::leaf_node_validation(Self::RECEIVED_COMMIT_PROCESS_INVALID_COMMIT_LEAF_NODE_VALIDATION_SITES, cause_1),
openmls::prelude::StageCommitError::DuplicatePskId(..) => Self::CryptoReceivedCommitProcessInvalidCommitDuplicatePskId,
},
openmls::prelude::ProcessMessageError::UnauthorizedExternalApplicationMessage => Self::CryptoReceivedCommitProcessUnauthorizedExternalApplicationMessage,
openmls::prelude::ProcessMessageError::UnauthorizedExternalCommitMessage => Self::CryptoReceivedCommitProcessUnauthorizedExternalCommitMessage,
openmls::prelude::ProcessMessageError::UnsupportedProposalType => Self::CryptoReceivedCommitProcessUnsupportedProposalType,
}
    }

    pub(crate) fn crypto_received_commit_panic(error: Box<dyn std::any::Any + Send>) -> Self {
        {
            drop(error);
            Self::CryptoReceivedCommitPanicPanicPayload
        }
    }

    pub(crate) fn crypto_received_commit_merge(
        error: openmls::prelude::MergeCommitError<openmls_memory_storage::MemoryStorageError>,
    ) -> Self {
        match error {
            openmls::prelude::MergeCommitError::LibraryError(..) => {
                Self::CryptoReceivedCommitMergeLibraryError
            }
            openmls::prelude::MergeCommitError::StorageError(cause_0) => {
                OpenMlsMemoryStorageFailureSite::CryptoReceivedCommitMergeStorageError
                    .rejection(cause_0)
            }
        }
    }

    const TEST_TERMINAL_COMMIT_PSK_LOAD_SITES: CreateCommitSites = CreateCommitSites {
        own: OpenMlsCreateCommitFailureSite::CryptoTestTerminalCommitPskLoad,
        psk: OpenMlsPskFailureSite::CryptoTestTerminalCommitPskLoadPskError,
        proposal_validation: ProposalValidationSites {
            own: OpenMlsProposalValidationFailureSite::CryptoTestTerminalCommitPskLoadProposalValidationError,
            psk: OpenMlsPskFailureSite::CryptoTestTerminalCommitPskLoadProposalValidationErrorPsk,
            leaf_node_validation: LeafNodeValidationSites {
                own: OpenMlsLeafNodeValidationFailureSite::CryptoTestTerminalCommitPskLoadProposalValidationErrorLeafNodeValidation,
                lifetime: OpenMlsLifetimeFailureSite::CryptoTestTerminalCommitPskLoadProposalValidationErrorLeafNodeValidationLifetime,
            },
        },
        signature: OpenMlsSignatureFailureSite::CryptoTestTerminalCommitPskLoadSignatureError,
        public_tree: PublicTreeSites {
            own: OpenMlsPublicTreeFailureSite::CryptoTestTerminalCommitPskLoadPublicTreeError,
            signature: OpenMlsSignatureFailureSite::CryptoTestTerminalCommitPskLoadPublicTreeErrorSignatureError,
        },
        invalid_extension: OpenMlsInvalidExtensionFailureSite::CryptoTestTerminalCommitPskLoadInvalidExtensionError,
        group_context_extensions_proposal_validation: OpenMlsGroupContextExtensionsProposalValidationFailureSite::CryptoTestTerminalCommitPskLoadGroupContextExtensionsProposalValidationError,
        tree_sync_add_leaf: OpenMlsTreeSyncAddLeafFailureSite::CryptoTestTerminalCommitPskLoadTreeSyncAddLeaf,
        invalid_external_commit: OpenMlsExternalCommitValidationFailureSite::CryptoTestTerminalCommitPskLoadInvalidExternalCommit,
        leaf_node_validation: LeafNodeValidationSites {
            own: OpenMlsLeafNodeValidationFailureSite::CryptoTestTerminalCommitPskLoadLeafNodeValidation,
            lifetime: OpenMlsLifetimeFailureSite::CryptoTestTerminalCommitPskLoadLeafNodeValidationLifetime,
        },
    };

    pub(crate) fn crypto_test_terminal_commit_psk_load(
        error: openmls::prelude::CreateCommitError,
    ) -> Self {
        Self::create_commit(Self::TEST_TERMINAL_COMMIT_PSK_LOAD_SITES, error)
    }

    const TEST_TERMINAL_COMMIT_BUILD_SITES: CreateCommitSites = CreateCommitSites {
        own: OpenMlsCreateCommitFailureSite::CryptoTestTerminalCommitBuild,
        psk: OpenMlsPskFailureSite::CryptoTestTerminalCommitBuildPskError,
        proposal_validation: ProposalValidationSites {
            own: OpenMlsProposalValidationFailureSite::CryptoTestTerminalCommitBuildProposalValidationError,
            psk: OpenMlsPskFailureSite::CryptoTestTerminalCommitBuildProposalValidationErrorPsk,
            leaf_node_validation: LeafNodeValidationSites {
                own: OpenMlsLeafNodeValidationFailureSite::CryptoTestTerminalCommitBuildProposalValidationErrorLeafNodeValidation,
                lifetime: OpenMlsLifetimeFailureSite::CryptoTestTerminalCommitBuildProposalValidationErrorLeafNodeValidationLifetime,
            },
        },
        signature: OpenMlsSignatureFailureSite::CryptoTestTerminalCommitBuildSignatureError,
        public_tree: PublicTreeSites {
            own: OpenMlsPublicTreeFailureSite::CryptoTestTerminalCommitBuildPublicTreeError,
            signature: OpenMlsSignatureFailureSite::CryptoTestTerminalCommitBuildPublicTreeErrorSignatureError,
        },
        invalid_extension: OpenMlsInvalidExtensionFailureSite::CryptoTestTerminalCommitBuildInvalidExtensionError,
        group_context_extensions_proposal_validation: OpenMlsGroupContextExtensionsProposalValidationFailureSite::CryptoTestTerminalCommitBuildGroupContextExtensionsProposalValidationError,
        tree_sync_add_leaf: OpenMlsTreeSyncAddLeafFailureSite::CryptoTestTerminalCommitBuildTreeSyncAddLeaf,
        invalid_external_commit: OpenMlsExternalCommitValidationFailureSite::CryptoTestTerminalCommitBuildInvalidExternalCommit,
        leaf_node_validation: LeafNodeValidationSites {
            own: OpenMlsLeafNodeValidationFailureSite::CryptoTestTerminalCommitBuildLeafNodeValidation,
            lifetime: OpenMlsLifetimeFailureSite::CryptoTestTerminalCommitBuildLeafNodeValidationLifetime,
        },
    };

    pub(crate) fn crypto_test_terminal_commit_build(
        error: openmls::prelude::CreateCommitError,
    ) -> Self {
        Self::create_commit(Self::TEST_TERMINAL_COMMIT_BUILD_SITES, error)
    }

    pub(crate) fn crypto_test_terminal_commit_stage(
        error: openmls::prelude::CommitBuilderStageError<
            openmls_memory_storage::MemoryStorageError,
        >,
    ) -> Self {
        match error {
            openmls::prelude::CommitBuilderStageError::LibraryError(..) => {
                Self::CryptoTestTerminalCommitStageLibraryError
            }
            openmls::prelude::CommitBuilderStageError::KeyStoreError(cause_0) => {
                OpenMlsMemoryStorageFailureSite::CryptoTestTerminalCommitStageKeyStoreError
                    .rejection(cause_0)
            }
        }
    }

    pub(crate) fn crypto_membership_pending_commit_merge(
        error: openmls::prelude::MergePendingCommitError<
            openmls_memory_storage::MemoryStorageError,
        >,
    ) -> Self {
        Self::merge_pending_commit(
            MergePendingCommitSites {
                group_state: OpenMlsGroupStateFailureSite::CryptoMembershipPendingCommitMergeMlsGroupStateError,
                merge_library_error: Self::CryptoMembershipPendingCommitMergeMergeCommitErrorLibraryError,
                merge_storage: OpenMlsMemoryStorageFailureSite::CryptoMembershipPendingCommitMergeMergeCommitErrorStorageError,
            },
            error,
        )
    }

    const CLOSURE_SELF_UPDATE_CREATE_CREATE_COMMIT_ERROR_SITES: CreateCommitSites = CreateCommitSites {
        own: OpenMlsCreateCommitFailureSite::CryptoClosureSelfUpdateCreateCreateCommitError,
        psk: OpenMlsPskFailureSite::CryptoClosureSelfUpdateCreateCreateCommitErrorPskError,
        proposal_validation: ProposalValidationSites {
            own: OpenMlsProposalValidationFailureSite::CryptoClosureSelfUpdateCreateCreateCommitErrorProposalValidationError,
            psk: OpenMlsPskFailureSite::CryptoClosureSelfUpdateCreateCreateCommitErrorProposalValidationErrorPsk,
            leaf_node_validation: LeafNodeValidationSites {
                own: OpenMlsLeafNodeValidationFailureSite::CryptoClosureSelfUpdateCreateCreateCommitErrorProposalValidationErrorLeafNodeValidation,
                lifetime: OpenMlsLifetimeFailureSite::CryptoClosureSelfUpdateCreateCreateCommitErrorProposalValidationErrorLeafNodeValidationLifetime,
            },
        },
        signature: OpenMlsSignatureFailureSite::CryptoClosureSelfUpdateCreateCreateCommitErrorSignatureError,
        public_tree: PublicTreeSites {
            own: OpenMlsPublicTreeFailureSite::CryptoClosureSelfUpdateCreateCreateCommitErrorPublicTreeError,
            signature: OpenMlsSignatureFailureSite::CryptoClosureSelfUpdateCreateCreateCommitErrorPublicTreeErrorSignatureError,
        },
        invalid_extension: OpenMlsInvalidExtensionFailureSite::CryptoClosureSelfUpdateCreateCreateCommitErrorInvalidExtensionError,
        group_context_extensions_proposal_validation: OpenMlsGroupContextExtensionsProposalValidationFailureSite::CryptoClosureSelfUpdateCreateCreateCommitErrorGroupContextExtensionsProposalValidationError,
        tree_sync_add_leaf: OpenMlsTreeSyncAddLeafFailureSite::CryptoClosureSelfUpdateCreateCreateCommitErrorTreeSyncAddLeaf,
        invalid_external_commit: OpenMlsExternalCommitValidationFailureSite::CryptoClosureSelfUpdateCreateCreateCommitErrorInvalidExternalCommit,
        leaf_node_validation: LeafNodeValidationSites {
            own: OpenMlsLeafNodeValidationFailureSite::CryptoClosureSelfUpdateCreateCreateCommitErrorLeafNodeValidation,
            lifetime: OpenMlsLifetimeFailureSite::CryptoClosureSelfUpdateCreateCreateCommitErrorLeafNodeValidationLifetime,
        },
    };

    pub(crate) fn crypto_closure_self_update_create(
        error: openmls::prelude::SelfUpdateError<openmls_memory_storage::MemoryStorageError>,
    ) -> Self {
        Self::self_update(
            SelfUpdateSites {
                library_error: Self::CryptoClosureSelfUpdateCreateLibraryError,
                create_commit: Self::CLOSURE_SELF_UPDATE_CREATE_CREATE_COMMIT_ERROR_SITES,
                stage_library_error: Self::CryptoClosureSelfUpdateCreateCommitBuilderStageErrorLibraryError,
                stage_key_store: OpenMlsMemoryStorageFailureSite::CryptoClosureSelfUpdateCreateCommitBuilderStageErrorKeyStoreError,
                group_state: OpenMlsGroupStateFailureSite::CryptoClosureSelfUpdateCreateGroupStateError,
                storage: OpenMlsMemoryStorageFailureSite::CryptoClosureSelfUpdateCreateStorageError,
            },
            error,
        )
    }

    const CLOSURE_REMOVAL_CREATE_CREATE_COMMIT_ERROR_SITES: CreateCommitSites = CreateCommitSites {
        own: OpenMlsCreateCommitFailureSite::CryptoClosureRemovalCreateCreateCommitError,
        psk: OpenMlsPskFailureSite::CryptoClosureRemovalCreateCreateCommitErrorPskError,
        proposal_validation: ProposalValidationSites {
            own: OpenMlsProposalValidationFailureSite::CryptoClosureRemovalCreateCreateCommitErrorProposalValidationError,
            psk: OpenMlsPskFailureSite::CryptoClosureRemovalCreateCreateCommitErrorProposalValidationErrorPsk,
            leaf_node_validation: LeafNodeValidationSites {
                own: OpenMlsLeafNodeValidationFailureSite::CryptoClosureRemovalCreateCreateCommitErrorProposalValidationErrorLeafNodeValidation,
                lifetime: OpenMlsLifetimeFailureSite::CryptoClosureRemovalCreateCreateCommitErrorProposalValidationErrorLeafNodeValidationLifetime,
            },
        },
        signature: OpenMlsSignatureFailureSite::CryptoClosureRemovalCreateCreateCommitErrorSignatureError,
        public_tree: PublicTreeSites {
            own: OpenMlsPublicTreeFailureSite::CryptoClosureRemovalCreateCreateCommitErrorPublicTreeError,
            signature: OpenMlsSignatureFailureSite::CryptoClosureRemovalCreateCreateCommitErrorPublicTreeErrorSignatureError,
        },
        invalid_extension: OpenMlsInvalidExtensionFailureSite::CryptoClosureRemovalCreateCreateCommitErrorInvalidExtensionError,
        group_context_extensions_proposal_validation: OpenMlsGroupContextExtensionsProposalValidationFailureSite::CryptoClosureRemovalCreateCreateCommitErrorGroupContextExtensionsProposalValidationError,
        tree_sync_add_leaf: OpenMlsTreeSyncAddLeafFailureSite::CryptoClosureRemovalCreateCreateCommitErrorTreeSyncAddLeaf,
        invalid_external_commit: OpenMlsExternalCommitValidationFailureSite::CryptoClosureRemovalCreateCreateCommitErrorInvalidExternalCommit,
        leaf_node_validation: LeafNodeValidationSites {
            own: OpenMlsLeafNodeValidationFailureSite::CryptoClosureRemovalCreateCreateCommitErrorLeafNodeValidation,
            lifetime: OpenMlsLifetimeFailureSite::CryptoClosureRemovalCreateCreateCommitErrorLeafNodeValidationLifetime,
        },
    };

    pub(crate) fn crypto_closure_removal_create(
        error: openmls::prelude::RemoveMembersError<openmls_memory_storage::MemoryStorageError>,
    ) -> Self {
        Self::remove_members(
            RemoveMembersSites {
                library_error: Self::CryptoClosureRemovalCreateLibraryError,
                empty_input_add_members: Self::CryptoClosureRemovalCreateEmptyInputAddMembers,
                empty_input_remove_members: Self::CryptoClosureRemovalCreateEmptyInputRemoveMembers,
                create_commit: Self::CLOSURE_REMOVAL_CREATE_CREATE_COMMIT_ERROR_SITES,
                stage_library_error: Self::CryptoClosureRemovalCreateCommitBuilderStageErrorLibraryError,
                stage_key_store: OpenMlsMemoryStorageFailureSite::CryptoClosureRemovalCreateCommitBuilderStageErrorKeyStoreError,
                group_state: OpenMlsGroupStateFailureSite::CryptoClosureRemovalCreateGroupStateError,
                unknown_member: Self::CryptoClosureRemovalCreateUnknownMember,
                storage: OpenMlsMemoryStorageFailureSite::CryptoClosureRemovalCreateStorageError,
            },
            error,
        )
    }

    const MEMBER_REMOVAL_CREATE_CREATE_COMMIT_ERROR_SITES: CreateCommitSites = CreateCommitSites {
        own: OpenMlsCreateCommitFailureSite::CryptoMemberRemovalCreateCreateCommitError,
        psk: OpenMlsPskFailureSite::CryptoMemberRemovalCreateCreateCommitErrorPskError,
        proposal_validation: ProposalValidationSites {
            own: OpenMlsProposalValidationFailureSite::CryptoMemberRemovalCreateCreateCommitErrorProposalValidationError,
            psk: OpenMlsPskFailureSite::CryptoMemberRemovalCreateCreateCommitErrorProposalValidationErrorPsk,
            leaf_node_validation: LeafNodeValidationSites {
                own: OpenMlsLeafNodeValidationFailureSite::CryptoMemberRemovalCreateCreateCommitErrorProposalValidationErrorLeafNodeValidation,
                lifetime: OpenMlsLifetimeFailureSite::CryptoMemberRemovalCreateCreateCommitErrorProposalValidationErrorLeafNodeValidationLifetime,
            },
        },
        signature: OpenMlsSignatureFailureSite::CryptoMemberRemovalCreateCreateCommitErrorSignatureError,
        public_tree: PublicTreeSites {
            own: OpenMlsPublicTreeFailureSite::CryptoMemberRemovalCreateCreateCommitErrorPublicTreeError,
            signature: OpenMlsSignatureFailureSite::CryptoMemberRemovalCreateCreateCommitErrorPublicTreeErrorSignatureError,
        },
        invalid_extension: OpenMlsInvalidExtensionFailureSite::CryptoMemberRemovalCreateCreateCommitErrorInvalidExtensionError,
        group_context_extensions_proposal_validation: OpenMlsGroupContextExtensionsProposalValidationFailureSite::CryptoMemberRemovalCreateCreateCommitErrorGroupContextExtensionsProposalValidationError,
        tree_sync_add_leaf: OpenMlsTreeSyncAddLeafFailureSite::CryptoMemberRemovalCreateCreateCommitErrorTreeSyncAddLeaf,
        invalid_external_commit: OpenMlsExternalCommitValidationFailureSite::CryptoMemberRemovalCreateCreateCommitErrorInvalidExternalCommit,
        leaf_node_validation: LeafNodeValidationSites {
            own: OpenMlsLeafNodeValidationFailureSite::CryptoMemberRemovalCreateCreateCommitErrorLeafNodeValidation,
            lifetime: OpenMlsLifetimeFailureSite::CryptoMemberRemovalCreateCreateCommitErrorLeafNodeValidationLifetime,
        },
    };

    pub(crate) fn crypto_member_removal_create(
        error: openmls::prelude::RemoveMembersError<openmls_memory_storage::MemoryStorageError>,
    ) -> Self {
        Self::remove_members(
            RemoveMembersSites {
                library_error: Self::CryptoMemberRemovalCreateLibraryError,
                empty_input_add_members: Self::CryptoMemberRemovalCreateEmptyInputAddMembers,
                empty_input_remove_members: Self::CryptoMemberRemovalCreateEmptyInputRemoveMembers,
                create_commit: Self::MEMBER_REMOVAL_CREATE_CREATE_COMMIT_ERROR_SITES,
                stage_library_error: Self::CryptoMemberRemovalCreateCommitBuilderStageErrorLibraryError,
                stage_key_store: OpenMlsMemoryStorageFailureSite::CryptoMemberRemovalCreateCommitBuilderStageErrorKeyStoreError,
                group_state: OpenMlsGroupStateFailureSite::CryptoMemberRemovalCreateGroupStateError,
                unknown_member: Self::CryptoMemberRemovalCreateUnknownMember,
                storage: OpenMlsMemoryStorageFailureSite::CryptoMemberRemovalCreateStorageError,
            },
            error,
        )
    }

    const MEMBER_SELF_UPDATE_CREATE_CREATE_COMMIT_ERROR_SITES: CreateCommitSites = CreateCommitSites {
        own: OpenMlsCreateCommitFailureSite::CryptoMemberSelfUpdateCreateCreateCommitError,
        psk: OpenMlsPskFailureSite::CryptoMemberSelfUpdateCreateCreateCommitErrorPskError,
        proposal_validation: ProposalValidationSites {
            own: OpenMlsProposalValidationFailureSite::CryptoMemberSelfUpdateCreateCreateCommitErrorProposalValidationError,
            psk: OpenMlsPskFailureSite::CryptoMemberSelfUpdateCreateCreateCommitErrorProposalValidationErrorPsk,
            leaf_node_validation: LeafNodeValidationSites {
                own: OpenMlsLeafNodeValidationFailureSite::CryptoMemberSelfUpdateCreateCreateCommitErrorProposalValidationErrorLeafNodeValidation,
                lifetime: OpenMlsLifetimeFailureSite::CryptoMemberSelfUpdateCreateCreateCommitErrorProposalValidationErrorLeafNodeValidationLifetime,
            },
        },
        signature: OpenMlsSignatureFailureSite::CryptoMemberSelfUpdateCreateCreateCommitErrorSignatureError,
        public_tree: PublicTreeSites {
            own: OpenMlsPublicTreeFailureSite::CryptoMemberSelfUpdateCreateCreateCommitErrorPublicTreeError,
            signature: OpenMlsSignatureFailureSite::CryptoMemberSelfUpdateCreateCreateCommitErrorPublicTreeErrorSignatureError,
        },
        invalid_extension: OpenMlsInvalidExtensionFailureSite::CryptoMemberSelfUpdateCreateCreateCommitErrorInvalidExtensionError,
        group_context_extensions_proposal_validation: OpenMlsGroupContextExtensionsProposalValidationFailureSite::CryptoMemberSelfUpdateCreateCreateCommitErrorGroupContextExtensionsProposalValidationError,
        tree_sync_add_leaf: OpenMlsTreeSyncAddLeafFailureSite::CryptoMemberSelfUpdateCreateCreateCommitErrorTreeSyncAddLeaf,
        invalid_external_commit: OpenMlsExternalCommitValidationFailureSite::CryptoMemberSelfUpdateCreateCreateCommitErrorInvalidExternalCommit,
        leaf_node_validation: LeafNodeValidationSites {
            own: OpenMlsLeafNodeValidationFailureSite::CryptoMemberSelfUpdateCreateCreateCommitErrorLeafNodeValidation,
            lifetime: OpenMlsLifetimeFailureSite::CryptoMemberSelfUpdateCreateCreateCommitErrorLeafNodeValidationLifetime,
        },
    };

    pub(crate) fn crypto_member_self_update_create(
        error: openmls::prelude::SelfUpdateError<openmls_memory_storage::MemoryStorageError>,
    ) -> Self {
        Self::self_update(
            SelfUpdateSites {
                library_error: Self::CryptoMemberSelfUpdateCreateLibraryError,
                create_commit: Self::MEMBER_SELF_UPDATE_CREATE_CREATE_COMMIT_ERROR_SITES,
                stage_library_error: Self::CryptoMemberSelfUpdateCreateCommitBuilderStageErrorLibraryError,
                stage_key_store: OpenMlsMemoryStorageFailureSite::CryptoMemberSelfUpdateCreateCommitBuilderStageErrorKeyStoreError,
                group_state: OpenMlsGroupStateFailureSite::CryptoMemberSelfUpdateCreateGroupStateError,
                storage: OpenMlsMemoryStorageFailureSite::CryptoMemberSelfUpdateCreateStorageError,
            },
            error,
        )
    }

    pub(crate) fn crypto_key_package_generate(error: openmls::prelude::KeyPackageNewError) -> Self {
        match error {
            openmls::prelude::KeyPackageNewError::LibraryError(..) => {
                Self::CryptoKeyPackageGenerateLibraryError
            }
            openmls::prelude::KeyPackageNewError::CiphersuiteSignatureSchemeMismatch => {
                Self::CryptoKeyPackageGenerateCiphersuiteSignatureSchemeMismatch
            }
            openmls::prelude::KeyPackageNewError::UnsupportedCiphersuite(..) => {
                Self::CryptoKeyPackageGenerateUnsupportedCiphersuite
            }
            openmls::prelude::KeyPackageNewError::StorageError => {
                Self::CryptoKeyPackageGenerateStorageError
            }
            openmls::prelude::KeyPackageNewError::SignatureError(cause_0) => {
                OpenMlsSignatureFailureSite::CryptoKeyPackageGenerateSignatureError
                    .rejection(cause_0)
            }
        }
    }

    pub(crate) fn crypto_key_package_verify(
        error: openmls::prelude::KeyPackageVerifyError,
    ) -> Self {
        match error {
            openmls::prelude::KeyPackageVerifyError::LibraryError(..) => {
                Self::CryptoKeyPackageVerifyLibraryError
            }
            openmls::prelude::KeyPackageVerifyError::LifetimeError(cause) => {
                OpenMlsLifetimeFailureSite::CryptoKeyPackageVerifyLifetimeError.rejection(cause)
            }
            openmls::prelude::KeyPackageVerifyError::MissingLifetime => {
                Self::CryptoKeyPackageVerifyMissingLifetime
            }
            openmls::prelude::KeyPackageVerifyError::UnsupportedExtension => {
                Self::CryptoKeyPackageVerifyUnsupportedExtension
            }
            openmls::prelude::KeyPackageVerifyError::InvalidSignature => {
                Self::CryptoKeyPackageVerifyInvalidSignature
            }
            openmls::prelude::KeyPackageVerifyError::InvalidLeafNodeSignature => {
                Self::CryptoKeyPackageVerifyInvalidLeafNodeSignature
            }
            openmls::prelude::KeyPackageVerifyError::InvalidLeafNodeSourceType => {
                Self::CryptoKeyPackageVerifyInvalidLeafNodeSourceType
            }
            openmls::prelude::KeyPackageVerifyError::InitKeyEqualsEncryptionKey => {
                Self::CryptoKeyPackageVerifyInitKeyEqualsEncryptionKey
            }
            openmls::prelude::KeyPackageVerifyError::InvalidProtocolVersion => {
                Self::CryptoKeyPackageVerifyInvalidProtocolVersion
            }
            openmls::prelude::KeyPackageVerifyError::ExtensionTypeNotValidInKeyPackage(..) => {
                Self::CryptoKeyPackageVerifyExtensionTypeNotValidInKeyPackage
            }
        }
    }

    pub(crate) fn crypto_stream_exporter_secret(
        error: openmls::prelude::ExportSecretError,
    ) -> Self {
        Self::export_secret(
            ExportSecretSites {
                library_error: Self::CryptoStreamExporterSecretLibraryError,
                key_length_too_long: Self::CryptoStreamExporterSecretKeyLengthTooLong,
                group_state:
                    OpenMlsGroupStateFailureSite::CryptoStreamExporterSecretGroupStateError,
            },
            error,
        )
    }

    pub(crate) fn crypto_document_epoch_exporter_secret(
        error: openmls::prelude::ExportSecretError,
    ) -> Self {
        Self::export_secret(
            ExportSecretSites {
                library_error: Self::CryptoDocumentEpochExporterSecretLibraryError,
                key_length_too_long: Self::CryptoDocumentEpochExporterSecretKeyLengthTooLong,
                group_state:
                    OpenMlsGroupStateFailureSite::CryptoDocumentEpochExporterSecretGroupStateError,
            },
            error,
        )
    }

    pub(crate) fn crypto_document_epoch_key_derive(
        error: crate::DocumentEpochEnvelopeError,
    ) -> Self {
        match error {
            crate::DocumentEpochEnvelopeError::InvalidCoordinates => {
                Self::CryptoDocumentEpochKeyDeriveInvalidCoordinates
            }
            crate::DocumentEpochEnvelopeError::InvalidBody => {
                Self::CryptoDocumentEpochKeyDeriveInvalidBody
            }
            crate::DocumentEpochEnvelopeError::InvalidBodyUtf8InvalidSequence => {
                Self::CryptoDocumentEpochKeyDeriveInvalidBodyUtf8InvalidSequence
            }
            crate::DocumentEpochEnvelopeError::InvalidBodyUtf8IncompleteSequence => {
                Self::CryptoDocumentEpochKeyDeriveInvalidBodyUtf8IncompleteSequence
            }
            crate::DocumentEpochEnvelopeError::KeyDerivationFailed => {
                Self::CryptoDocumentEpochKeyDeriveKeyDerivationFailed
            }
            crate::DocumentEpochEnvelopeError::EncryptionFailed => {
                Self::CryptoDocumentEpochKeyDeriveEncryptionFailed
            }
            crate::DocumentEpochEnvelopeError::AuthenticationFailed => {
                Self::CryptoDocumentEpochKeyDeriveAuthenticationFailed
            }
            crate::DocumentEpochEnvelopeError::NonceMismatch => {
                Self::CryptoDocumentEpochKeyDeriveNonceMismatch
            }
            crate::DocumentEpochEnvelopeError::MalformedPadding => {
                Self::CryptoDocumentEpochKeyDeriveMalformedPadding
            }
        }
    }

    pub(crate) fn crypto_persisted_storage_u64_read(error: std::io::Error) -> Self {
        match error.kind() {
            std::io::ErrorKind::NotFound => Self::CryptoPersistedStorageU64ReadNotFound,
            std::io::ErrorKind::PermissionDenied => {
                Self::CryptoPersistedStorageU64ReadPermissionDenied
            }
            std::io::ErrorKind::ConnectionRefused => {
                Self::CryptoPersistedStorageU64ReadConnectionRefused
            }
            std::io::ErrorKind::ConnectionReset => {
                Self::CryptoPersistedStorageU64ReadConnectionReset
            }
            std::io::ErrorKind::HostUnreachable => {
                Self::CryptoPersistedStorageU64ReadHostUnreachable
            }
            std::io::ErrorKind::NetworkUnreachable => {
                Self::CryptoPersistedStorageU64ReadNetworkUnreachable
            }
            std::io::ErrorKind::ConnectionAborted => {
                Self::CryptoPersistedStorageU64ReadConnectionAborted
            }
            std::io::ErrorKind::NotConnected => Self::CryptoPersistedStorageU64ReadNotConnected,
            std::io::ErrorKind::AddrInUse => Self::CryptoPersistedStorageU64ReadAddrInUse,
            std::io::ErrorKind::AddrNotAvailable => {
                Self::CryptoPersistedStorageU64ReadAddrNotAvailable
            }
            std::io::ErrorKind::NetworkDown => Self::CryptoPersistedStorageU64ReadNetworkDown,
            std::io::ErrorKind::BrokenPipe => Self::CryptoPersistedStorageU64ReadBrokenPipe,
            std::io::ErrorKind::AlreadyExists => Self::CryptoPersistedStorageU64ReadAlreadyExists,
            std::io::ErrorKind::WouldBlock => Self::CryptoPersistedStorageU64ReadWouldBlock,
            std::io::ErrorKind::NotADirectory => Self::CryptoPersistedStorageU64ReadNotADirectory,
            std::io::ErrorKind::IsADirectory => Self::CryptoPersistedStorageU64ReadIsADirectory,
            std::io::ErrorKind::DirectoryNotEmpty => {
                Self::CryptoPersistedStorageU64ReadDirectoryNotEmpty
            }
            std::io::ErrorKind::ReadOnlyFilesystem => {
                Self::CryptoPersistedStorageU64ReadReadOnlyFilesystem
            }
            std::io::ErrorKind::StaleNetworkFileHandle => {
                Self::CryptoPersistedStorageU64ReadStaleNetworkFileHandle
            }
            std::io::ErrorKind::InvalidInput => Self::CryptoPersistedStorageU64ReadInvalidInput,
            std::io::ErrorKind::InvalidData => Self::CryptoPersistedStorageU64ReadInvalidData,
            std::io::ErrorKind::TimedOut => Self::CryptoPersistedStorageU64ReadTimedOut,
            std::io::ErrorKind::WriteZero => Self::CryptoPersistedStorageU64ReadWriteZero,
            std::io::ErrorKind::StorageFull => Self::CryptoPersistedStorageU64ReadStorageFull,
            std::io::ErrorKind::NotSeekable => Self::CryptoPersistedStorageU64ReadNotSeekable,
            std::io::ErrorKind::QuotaExceeded => Self::CryptoPersistedStorageU64ReadQuotaExceeded,
            std::io::ErrorKind::FileTooLarge => Self::CryptoPersistedStorageU64ReadFileTooLarge,
            std::io::ErrorKind::ResourceBusy => Self::CryptoPersistedStorageU64ReadResourceBusy,
            std::io::ErrorKind::ExecutableFileBusy => {
                Self::CryptoPersistedStorageU64ReadExecutableFileBusy
            }
            std::io::ErrorKind::Deadlock => Self::CryptoPersistedStorageU64ReadDeadlock,
            std::io::ErrorKind::CrossesDevices => Self::CryptoPersistedStorageU64ReadCrossesDevices,
            std::io::ErrorKind::TooManyLinks => Self::CryptoPersistedStorageU64ReadTooManyLinks,
            std::io::ErrorKind::InvalidFilename => {
                Self::CryptoPersistedStorageU64ReadInvalidFilename
            }
            std::io::ErrorKind::ArgumentListTooLong => {
                Self::CryptoPersistedStorageU64ReadArgumentListTooLong
            }
            std::io::ErrorKind::Interrupted => Self::CryptoPersistedStorageU64ReadInterrupted,
            std::io::ErrorKind::Unsupported => Self::CryptoPersistedStorageU64ReadUnsupported,
            std::io::ErrorKind::UnexpectedEof => Self::CryptoPersistedStorageU64ReadUnexpectedEof,
            std::io::ErrorKind::OutOfMemory => Self::CryptoPersistedStorageU64ReadOutOfMemory,
            std::io::ErrorKind::Other => Self::CryptoPersistedStorageU64ReadOther,
            _non_exhaustive_kind => Self::CryptoPersistedStorageU64ReadNonExhaustiveUnknown,
        }
    }

    pub(crate) fn crypto_persisted_storage_value_read(error: std::io::Error) -> Self {
        match error.kind() {
            std::io::ErrorKind::NotFound => Self::CryptoPersistedStorageValueReadNotFound,
            std::io::ErrorKind::PermissionDenied => {
                Self::CryptoPersistedStorageValueReadPermissionDenied
            }
            std::io::ErrorKind::ConnectionRefused => {
                Self::CryptoPersistedStorageValueReadConnectionRefused
            }
            std::io::ErrorKind::ConnectionReset => {
                Self::CryptoPersistedStorageValueReadConnectionReset
            }
            std::io::ErrorKind::HostUnreachable => {
                Self::CryptoPersistedStorageValueReadHostUnreachable
            }
            std::io::ErrorKind::NetworkUnreachable => {
                Self::CryptoPersistedStorageValueReadNetworkUnreachable
            }
            std::io::ErrorKind::ConnectionAborted => {
                Self::CryptoPersistedStorageValueReadConnectionAborted
            }
            std::io::ErrorKind::NotConnected => Self::CryptoPersistedStorageValueReadNotConnected,
            std::io::ErrorKind::AddrInUse => Self::CryptoPersistedStorageValueReadAddrInUse,
            std::io::ErrorKind::AddrNotAvailable => {
                Self::CryptoPersistedStorageValueReadAddrNotAvailable
            }
            std::io::ErrorKind::NetworkDown => Self::CryptoPersistedStorageValueReadNetworkDown,
            std::io::ErrorKind::BrokenPipe => Self::CryptoPersistedStorageValueReadBrokenPipe,
            std::io::ErrorKind::AlreadyExists => Self::CryptoPersistedStorageValueReadAlreadyExists,
            std::io::ErrorKind::WouldBlock => Self::CryptoPersistedStorageValueReadWouldBlock,
            std::io::ErrorKind::NotADirectory => Self::CryptoPersistedStorageValueReadNotADirectory,
            std::io::ErrorKind::IsADirectory => Self::CryptoPersistedStorageValueReadIsADirectory,
            std::io::ErrorKind::DirectoryNotEmpty => {
                Self::CryptoPersistedStorageValueReadDirectoryNotEmpty
            }
            std::io::ErrorKind::ReadOnlyFilesystem => {
                Self::CryptoPersistedStorageValueReadReadOnlyFilesystem
            }
            std::io::ErrorKind::StaleNetworkFileHandle => {
                Self::CryptoPersistedStorageValueReadStaleNetworkFileHandle
            }
            std::io::ErrorKind::InvalidInput => Self::CryptoPersistedStorageValueReadInvalidInput,
            std::io::ErrorKind::InvalidData => Self::CryptoPersistedStorageValueReadInvalidData,
            std::io::ErrorKind::TimedOut => Self::CryptoPersistedStorageValueReadTimedOut,
            std::io::ErrorKind::WriteZero => Self::CryptoPersistedStorageValueReadWriteZero,
            std::io::ErrorKind::StorageFull => Self::CryptoPersistedStorageValueReadStorageFull,
            std::io::ErrorKind::NotSeekable => Self::CryptoPersistedStorageValueReadNotSeekable,
            std::io::ErrorKind::QuotaExceeded => Self::CryptoPersistedStorageValueReadQuotaExceeded,
            std::io::ErrorKind::FileTooLarge => Self::CryptoPersistedStorageValueReadFileTooLarge,
            std::io::ErrorKind::ResourceBusy => Self::CryptoPersistedStorageValueReadResourceBusy,
            std::io::ErrorKind::ExecutableFileBusy => {
                Self::CryptoPersistedStorageValueReadExecutableFileBusy
            }
            std::io::ErrorKind::Deadlock => Self::CryptoPersistedStorageValueReadDeadlock,
            std::io::ErrorKind::CrossesDevices => {
                Self::CryptoPersistedStorageValueReadCrossesDevices
            }
            std::io::ErrorKind::TooManyLinks => Self::CryptoPersistedStorageValueReadTooManyLinks,
            std::io::ErrorKind::InvalidFilename => {
                Self::CryptoPersistedStorageValueReadInvalidFilename
            }
            std::io::ErrorKind::ArgumentListTooLong => {
                Self::CryptoPersistedStorageValueReadArgumentListTooLong
            }
            std::io::ErrorKind::Interrupted => Self::CryptoPersistedStorageValueReadInterrupted,
            std::io::ErrorKind::Unsupported => Self::CryptoPersistedStorageValueReadUnsupported,
            std::io::ErrorKind::UnexpectedEof => Self::CryptoPersistedStorageValueReadUnexpectedEof,
            std::io::ErrorKind::OutOfMemory => Self::CryptoPersistedStorageValueReadOutOfMemory,
            std::io::ErrorKind::Other => Self::CryptoPersistedStorageValueReadOther,
            _non_exhaustive_kind => Self::CryptoPersistedStorageValueReadNonExhaustiveUnknown,
        }
    }
}
