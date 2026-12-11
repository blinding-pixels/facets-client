#![cfg_attr(not(test), deny(clippy::panic))]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::print_stderr))]
#![cfg_attr(not(test), deny(clippy::print_stdout))]
#![deny(unreachable_pub)]
mod digest;
mod file_frame_crypto;
mod file_frame_layout;
mod file_share_link;
mod keys;
mod length_prefixed;
#[cfg(all(feature = "browser", target_arch = "wasm32"))]
mod share_page_exports;

pub use file_frame_crypto::{
    FileFrameCipher, FileFrameCryptoError, FileFrameLabel, FileRevisionRendition,
};
pub use file_frame_layout::{
    encrypted_file_revision_size, file_encryption_record_count, file_encryption_record_layout,
    file_encryption_record_range_from_object_size, pad_plaintext_frame, unpadded_plaintext_frame,
    FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES, FILE_ENCRYPTION_FRAME_NONCE_BYTES,
    FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES, FULL_FILE_ENCRYPTION_RECORD_BYTES,
    MAX_ENCRYPTED_FILE_FRAME_BYTES,
};
pub use file_share_link::{
    ShareId, ShareLinkAddress, ShareLinkAuth, ShareLinkError, ShareLinkKeys, ShareLinkMode,
    SharePayload, SHARE_LINK_ORIGIN, SHARE_SEALED_PAYLOAD_MAX_BYTES,
};
pub use keys::file_content_key::{FileContentKey, FileKeyCommitment, FILE_CONTENT_KEY_BYTES};
pub use zeroize::{Zeroize, Zeroizing};

macro_rules! device {
    ($($item:item)*) => { $(#[cfg(feature = "device")] $item)* };
}

device! {
pub use digest::Sha256Hmac;
mod client_mutation_id;
mod envelope;
mod errors;
mod files_integrity_digests;
mod identity;
mod invites;
mod local_integrity_digests;
mod member_display_name;
mod mls;
mod padme_padding;
mod relay_tls;
mod secret_wire_bytes;
mod sha256_hex;
mod sync_message;
mod tls_exact_bytes_decoding;
mod vault;

pub use client_mutation_id::{ClientMutationId, ClientMutationIdError};
pub use envelope::document_epoch::{
    certified_device_signing_key_sha256, document_epoch_max_payload_bytes,
    open_project_document_epoch_body, open_removal_manifest_authorship,
    project_document_epoch_body_sha256, seal_project_document_epoch_body,
    seal_removal_manifest_authorship, DocumentEpochCoordinates, DocumentEpochEnvelopeError,
    EncryptedDocumentEpochBody, OpenedProjectDocumentEpochBody, ProjectDocumentBodyKind,
    ProjectDocumentEpochBody, SpaceDocumentEpochKey, DOCUMENT_EPOCH_AUTHOR_SIGNATURE_BYTES,
    SPACE_DOCUMENT_KEY_BYTES, SPACE_DOCUMENT_NONCE_BYTES,
};
pub use envelope::document_join_bundle::{
    open_document_join_bundle, seal_document_join_bundle, verify_document_join_bundle_part,
    DocumentJoinBundleBody, DocumentJoinBundleError, DocumentJoinBundlePartHeader,
    SealedDocumentJoinBundlePart, DOCUMENT_JOIN_BUNDLE_PART_SIGNATURE_BYTES,
};
pub use envelope::document_join_bundle_part_encoding::{
    decode_document_join_bundle_part, encode_document_join_bundle_part,
    DOCUMENT_JOIN_BUNDLE_PART_ENCODING_VERSION,
};
pub use envelope::space_document_relay_label::space_document_relay_label;
pub use errors::{EnvelopeCryptoError, EnvelopeShapeError, TlsCodecFailure};
pub use files_integrity_digests::{
    content_addressed_file_id, file_content_sha256_hex, file_storage_path_segment_sha256_hex,
    file_tree_identifier_sha256_hex, files_tree_snapshot_sha256,
    object_edge_request_body_sha256_hex, FileContentHasher, FileContentIdentity,
    FilePreviewIdentity,
};
pub use identity::account_binding::{
    account_binding_public_key_bytes, sign_account_binding_statement,
    sign_cloud_session_refresh_proof, sign_recovery_succession_proof,
    sign_sync_link_challenge_response, verify_account_binding_statement,
    AccountBindingStatementPayload, AccountBindingStatementVerificationError,
    CloudSessionRefreshProofPayload, CloudSessionRefreshProofSigningError,
    RecoveryProofArtifactVerificationError, RecoverySuccessionProofPayload,
    SignedAccountBindingStatement, SignedCloudSessionRefreshProof, SignedRecoverySuccessionProof,
    SignedSyncLinkChallengeResponse, SyncLinkChallengeResponsePayload,
    ACCOUNT_BINDING_STATEMENT_VERSION, CLOUD_SESSION_REFRESH_PROOF_PAYLOAD_TYPE,
    CLOUD_SESSION_REFRESH_PROOF_VERSION, SYNC_LINK_CHALLENGE_RESPONSE_VERSION,
};
pub use identity::account_subject::{
    validate_account_subject, AccountSubjectValidationError, MAX_ACCOUNT_SUBJECT_BYTES,
};
pub use identity::b2_cleanup_envelope::{
    sign_b2_cleanup_envelope, verify_b2_cleanup_envelope, B2CleanupEnvelope,
    B2CleanupEnvelopeError, B2CleanupOperation, B2CleanupSigner, SignedB2CleanupEnvelope,
};
pub use identity::b2_space_namespace::{
    b2_backup_namespace, b2_backup_namespace_from_commitment, b2_revision_object_key,
    b2_space_namespace, b2_space_namespace_from_commitment, validate_b2_cleanup_namespace,
    validate_b2_revision_object_id, validate_b2_space_namespace, B2SpaceNamespaceError,
};
pub use identity::identity_assertion::{
    attach_clerk_countersignature_to_identity_assertion,
    clerk_counter_jwt_claims_from_compact_token, clerk_counter_jwt_field_from_compact_token,
    clerk_counter_jwt_issuer_url_from_compact_token, clerk_counter_jwt_key_history_entry_id,
    clerk_jwks_issuer_sha256_hex, clerk_jwks_snapshot_sha256_hex,
    identity_assertion_account_binding_public_key_sha256_base64url,
    identity_assertion_digest_input, identity_assertion_empty_countersignature_digest_definition,
    identity_assertion_invite_inbox_public_key_sha256_base64url, identity_assertion_sha256_hex,
    issue_self_signed_identity_assertion, recovered_account_authority_generation,
    self_signed_identity_assertion_authority, verify_countersigned_identity_assertion,
    ArchivedClerkCounterJwtJwk, ClerkCounterJwtAuthorizedParty, ClerkCounterJwtClaims,
    ClerkCounterJwtField, ClerkCounterJwtKeyHistory, IdentityAssertionDigestInput,
    IdentityAssertionIssueRequest, IdentityAssertionVerificationError,
    RecoveredAuthorityGenerationRefusal, SelfSignedIdentityAssertionAuthority,
    VerifiedIdentityAssertion, FACETS_CLERK_COUNTER_JWT_AUDIENCE,
    FACETS_CLERK_COUNTER_JWT_BINDING_MODE, FACETS_CLERK_COUNTER_JWT_FORMAT_TAG,
    FACETS_CLERK_COUNTER_JWT_SCHEMA, FACETS_IDENTITY_ASSERTION_CANONICALIZATION_ID,
    FACETS_IDENTITY_ASSERTION_DIGEST_SUITE, FACETS_IDENTITY_ASSERTION_SCHEMA_VERSION,
};
#[cfg(feature = "test-support")]
pub use identity::identity_assertion::{
    test_clerk_counter_signing_key,
    verify_countersigned_identity_assertion_with_fixture_authorized_party,
    FixtureAuthorizedPartyExactly, LinkCountersignatureClaimsFixture, TestClerkCounterSigningKey,
    FIXTURE_COUNTER_JWT_AUTHORIZED_PARTY,
};
pub use identity::manual_verification::{
    derive_manual_verification_fingerprint, derive_member_return_verification_words,
    manual_verification_commit_challenge_sha256_hex, member_return_verification_words_match,
    ManualVerificationFingerprint, ManualVerificationFingerprintError, ManualVerificationPartyKey,
    MemberReturnVerificationInput, FACETS_MANUAL_VERIFICATION_FINGERPRINT_DOMAIN,
    FACETS_MANUAL_VERIFICATION_WORD_ALGORITHM_ID, FACETS_MEMBER_RETURN_VERIFICATION_DOMAIN,
    FACETS_MEMBER_RETURN_VERIFICATION_WORD_ALGORITHM_ID,
};
pub use identity::public_key_commitments::{
    account_public_key_commitment, device_public_key_commitment, space_member_public_key_commitment,
};
pub use identity::scope_closed_notice::{
    sign_scope_closed_notice, verify_scope_closed_notice, ScopeClosedNotice,
    ScopeClosedNoticeError, SignedScopeClosedNotice,
};
pub use identity::space_member_key::{
    sign_space_member_payload, sign_space_request, sign_space_subscribe, space_member_key_id,
    space_member_public_key, verify_space_member_payload, verify_space_request,
    verify_space_subscribe, SpaceRequestSignatureError, SpaceRequestSigningInput,
    SpaceSubscribeSigningInput, INITIAL_SPACE_MEMBER_KEY_GENERATION, SPACE_MEMBER_PUBLIC_KEY_BYTES,
    SPACE_REQUEST_SIGNATURE_BYTES,
};
pub use identity::space_member_registration::{
    invited_member_open_seat_label, invited_member_processing_event_id, invited_space_device_label,
    invited_space_member_key_generation, invited_space_participant_id,
    returning_space_device_label, space_member_registration_commitment,
    space_member_registration_token, SPACE_DEVICE_LABEL_PREFIX,
    SPACE_MEMBER_REGISTRATION_TOKEN_BYTES,
};
#[cfg(feature = "test-support")]
pub use identity::sync_link_callback_mac::sync_link_callback_mac;
pub use identity::sync_link_callback_mac::{
    verify_sync_link_callback_mac, SYNC_LINK_CALLBACK_SECRET_BYTES,
};
pub use invites::claim_handle::email_claim_handle_for_address;
pub use invites::cross_account_claim::{
    encode_cross_account_claim_package, issue_cross_account_claim_package,
    parse_cross_account_claim_package, verify_cross_account_claim_package_signature,
    CrossAccountClaimPackage, CrossAccountClaimPackageError, CrossAccountClaimPackageIssueRequest,
    FACETS_CROSS_ACCOUNT_CLAIM_PACKAGE_SCHEMA_VERSION,
};
pub use invites::delivered_invite_material::{
    encode_delivered_invite_envelope_package, parse_delivered_invite_envelope_package,
    DeliveredInviteEnvelopePackage, DeliveredInviteMaterialError, InviteEnvelopeLifecycleState,
    FACETS_DELIVERED_INVITE_ENVELOPE_PACKAGE_SCHEMA_VERSION,
};
pub use invites::invite_admission_digests::{
    invite_admission_payload_binding_sha256_hex, invite_package_sha256_hex,
};
#[cfg(feature = "test-support")]
pub use invites::invite_admission_mailbox::mailbox_welcome_opens_under_a_registration_token_derived_key_for_test;
pub use invites::invite_admission_mailbox::{
    invite_admission_mailbox_capability, open_invite_admission_mailbox_welcome,
    seal_invite_admission_mailbox_welcome, InviteAdmissionMailboxError, InviteAdmissionWelcome,
};
pub use invites::invite_envelope_owner::{
    invite_envelope_owner_commitment, invite_envelope_owner_key, InviteEnvelopeOwnerKey,
    INVITE_ENVELOPE_OWNER_SECRET_BYTES,
};
pub use invites::invite_inbox::{
    invite_inbox_public_key_bytes, open_invite_capsule, seal_invite_capsule, InviteCapsuleRouting,
    InviteInboxCryptoError, OpenInviteCapsuleRequest, SealInviteCapsuleRequest,
    FACETS_SEALED_INVITE_CAPSULE_SCHEMA_VERSION,
};
pub use invites::signed_invite_envelope::{
    claim_secret_commitment_sha256, generate_invite_claim_secret_preimage,
    invite_space_display_name_is_valid, issue_signed_invite_envelope,
    issue_signed_invite_withdrawal, unverified_routing_fields_from_signed_invite_envelope,
    validate_invite_envelope_claim_lifecycle, verify_signed_invite_envelope,
    verify_signed_invite_withdrawal, SignedInviteEnvelopeError, SignedInviteEnvelopeIssueRequest,
    SignedInviteEnvelopeValidationContext, UnverifiedSignedInviteEnvelopeRoutingFields,
    VerifiedSignedInviteEnvelope, FACETS_INVITE_CLAIM_SECRET_COMMITMENT_SUITE,
    FACETS_PENDING_INVITE_EXPIRY_MS, FACETS_SIGNED_INVITE_ENVELOPE_SCHEMA_VERSION,
};
pub use keys::sqlcipher_passphrase::{
    derive_sqlcipher_database_key, generate_sqlcipher_bootstrap_passphrase, SqlcipherDatabaseKey,
};
pub use local_integrity_digests::{
    account_billing_key, account_billing_key_bytes, account_picture_sha256_hex,
    account_recovery_notice_client_mutation_id_sha256_hex,
    account_recovery_wrap_client_mutation_id_sha256_hex,
    conflicting_carrier_notification_key_sha256_hex, home_rollup_read_model_generation_sha256_hex,
    membership_client_mutation_id, paid_space_billing_key, paid_space_billing_key_bytes,
    platform_notification_tag_sha256_hex, shell_mutation_request_sha256_hex,
    space_invite_client_mutation_id_sha256_hex, space_structure_client_mutation_id_sha256_hex,
    store_migration_sql_sha256_hex, windows_hello_gesture_message_sha256,
    BridgeAuthorityFingerprintHasher,
};
pub use member_display_name::{
    is_hidden_direction_mark, MemberDisplayName, MemberDisplayNameError,
};
pub use mls::mls_application_message::{
    issue_mls_application_message, issue_mls_sync_application_payload,
    unverified_mls_sync_application_payload,
    unverified_routing_fields_from_mls_application_message, verify_mls_application_message,
    verify_mls_sync_application_payload, MlsApplicationMessageError,
    MlsApplicationMessageIssueRequest, MlsSyncApplicationPayloadIssueRequest,
    UnverifiedMlsApplicationMessageRoutingFields, UnverifiedMlsSyncApplicationPayload,
    VerifiedMlsApplicationMessage, VerifiedMlsSyncApplicationPayload,
    FACETS_MLS_APPLICATION_MESSAGE_CANONICALIZATION_ID,
    FACETS_MLS_APPLICATION_MESSAGE_SCHEMA_VERSION, FACETS_SYNC_MLS_APPLICATION_MESSAGE_TYPE,
    FACETS_SYNC_MLS_APPLICATION_PAYLOAD_SCHEMA_VERSION,
    MAX_MLS_SYNC_APPLICATION_SEAL_OVERHEAD_BYTES,
};
pub use mls::mls_artifact_digests::{mls_commit_sha256_hex, mls_key_package_sha256_hex};
pub use mls::mls_identity_certificate::{
    decode_facets_mls_credential_chain, encode_facets_mls_credential_chain,
    issue_device_identity_certificate, issue_mls_leaf_certificate,
    unverified_identity_from_facets_mls_credential_chain, verify_device_identity_certificate,
    verify_facets_mls_credential_chain, verify_mls_leaf_certificate,
    DeviceIdentityCertificateIssueRequest, FacetsMlsCertificateError, FacetsMlsCredentialChain,
    FacetsMlsCredentialChainValidationContext, MlsLeafCertificateIssueRequest,
    UnverifiedFacetsMlsCredentialIdentity, VerifiedDeviceIdentityCertificate,
    VerifiedFacetsMlsCredentialChain, VerifiedMlsLeafCertificate,
    FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1, FACETS_MLS_CERTIFICATE_SCHEMA_VERSION,
    FACETS_MLS_CREDENTIAL_TYPE_ID,
};
pub use mls::openmls::{
    add_member_to_openmls_group, add_members_to_openmls_group, close_openmls_group,
    create_openmls_application_message_with_persisted_state,
    create_openmls_application_message_with_persisted_state_for_bound_leaf,
    create_openmls_initial_epoch_for_certified_device, generate_openmls_key_package_bytes,
    generate_openmls_key_package_bytes_for_certified_device,
    generate_openmls_key_package_bytes_for_device_signer, generate_openmls_key_package_material,
    generate_openmls_key_package_material_for_certified_device,
    generate_openmls_key_package_material_for_device_signer, join_openmls_group_from_welcome,
    merge_validated_openmls_commit, openmls_key_package_leaf_hpke_public_key,
    openmls_key_package_terms, openmls_leaf_hpke_public_key_for_signing_key,
    openmls_welcome_references_key_package,
    process_openmls_application_message_with_persisted_state, remove_members_from_openmls_group,
    self_update_openmls_group, unverified_identity_from_openmls_key_package,
    validate_openmls_commit, validate_openmls_key_package_facets_credential_chain,
    validate_openmls_key_package_signing_public_key, KeyPackageReuse, OpenMlsAddMemberResult,
    OpenMlsApplicationMessageRejection, OpenMlsApplicationRejectionCode,
    OpenMlsAuthenticatedSpaceClosure, OpenMlsCanonicalGroupState, OpenMlsExporterSecret,
    OpenMlsJoinedWelcome, OpenMlsKeyPackageCredentialVerification, OpenMlsKeyPackageMaterial,
    OpenMlsKeyPackageTerms, OpenMlsLifecycleProof, OpenMlsOpenedApplicationMessage,
    OpenMlsPersistedEpoch, OpenMlsProcessedCommit, OpenMlsRelayHeaderAuthenticatedData,
    OpenMlsRemovalProposal, OpenMlsRemoveMembersResult, OpenMlsSelfUpdateResult,
    OpenMlsSpaceClosureMarker, OpenMlsValidatedCommit, FACETS_OPENMLS_MAXIMUM_FORWARD_DISTANCE,
    FACETS_OPENMLS_OUT_OF_ORDER_TOLERANCE,
};
#[cfg(feature = "test-support")]
pub use mls::openmls::{
    create_openmls_application_message_with_persisted_state_for_test,
    generate_openmls_certified_key_package_material_for_test,
    generate_openmls_certified_key_package_material_for_test_identity,
    OpenMlsCertifiedKeyPackageTestRequest,
};
#[cfg(any(test, feature = "test-support"))]
pub use mls::openmls::{
    process_openmls_commit, run_openmls_lifecycle_proof,
    run_openmls_lifecycle_proof_with_device_signers, test_facets_account_binding_public_key,
    test_facets_credential_identity, test_facets_local_root_for_account,
    test_support_openmls_commit_with_terminal_aad,
};
pub use mls::openmls_device_signing::{
    export_openmls_device_signing_key_pair_bytes, generate_openmls_device_signing_key_pair,
    openmls_device_signing_key_pair_from_bytes, relay_sealed_author_signature_message,
    removal_manifest_message, sign_openmls_device_authority, verify_openmls_device_authority,
    OpenMlsDeviceSigningKeyPair, RemovalManifestRelayHead,
};
pub(crate) use mls::openmls_diagnostic_codes::{
    EnvelopeShapeFailureSite, JsonFailureSite, OpenMlsCryptoFailureSite,
    OpenMlsMemoryStorageFailureSite, TlsCodecFailureSite,
};
pub use mls::openmls_epoch_advance::{verify_openmls_epoch_advance, OpenMlsVerifiedEpochAdvance};
pub use mls::openmls_group_state::{
    load_openmls_group_from_canonical_state, load_openmls_group_from_persisted_epoch,
    openmls_member_leaf_hpke_public_key, openmls_own_leaf_hpke_public_key, openmls_own_leaf_signer,
    openmls_persisted_epoch_contains_member_signature_key,
    space_document_epoch_key_from_canonical_state, validate_openmls_canonical_group_state,
    validate_openmls_persisted_epoch, ReloadedOpenMlsGroupState,
};
pub use mls::openmls_merged_commit_preview::{
    openmls_group_leaf_identities, preview_merged_openmls_commit, OpenMlsLeafIdentity,
    OpenMlsMergedCommitPreview,
};
pub use mls::space_member_return_recipient::{
    open_member_return_request, seal_member_return_request, sealed_member_return_request_epoch,
    space_member_return_recipient_from_canonical_state, SpaceMemberReturnRecipient,
};
pub use padme_padding::{padme_pad, padme_unpad, PadmePaddingError};
pub use relay_tls::relay_tls_client_config;
pub use sha256_hex::{Sha256Hex, Sha256HexError};
pub use sync_message::envelope_types::{
    is_valid_relay_path_id, validate_sync_locator_ids, validate_sync_scope_id,
    validate_sync_stream_id, EnvelopeHeadAttestation, EnvelopeKind,
    MAX_HEAD_ATTESTATION_DEVICE_ID_BYTES, MAX_HEAD_ATTESTATION_ENTRIES, MAX_PUBLIC_DATA_JSON_BYTES,
    MAX_SYNC_LOCATOR_ID_BYTES, U64_MAX_DECIMAL_DIGITS,
};
pub use sync_message::sync_digests::{
    authority_frontier_metadata_sha256_hex, document_lane_update_sha256,
    document_search_part_sha256_hex, membership_reconciliation_proof_sha256,
    opaque_update_sha256_hex, space_admission_document_part_sha256,
    structure_snapshot_content_sha256, structure_snapshot_content_sha256_hex,
    structure_snapshot_origin_sha256_hex, OpaqueUpdateCompactionHasher,
    SyncEnvelopeContentIdentityHasher, SyncProtectedBodyHasher,
};
pub use vault::account_sealed_record::{
    account_sealed_record_client_mutation_id, account_sealed_record_locator,
    account_sealed_record_padded_len, open_account_record, open_profile_record,
    seal_account_record, AccountSealedRecordError, AccountSealedRecordKind, OpenedProfileRecord,
    ProfileKey, ACCOUNT_SEALED_RECORD_BUCKET_BYTES, ACCOUNT_SEALED_RECORD_MAX_PLAINTEXT_BYTES,
    ACCOUNT_SEALED_RECORD_VERSION, PROFILE_KEY_BYTES,
};
pub use vault::backup_envelope::{
    create_vault_backup_root, derive_vault_backup_root, open_vault_backup_envelope_with_root,
    open_vault_backup_root_with_vault_root, seal_vault_backup_envelope_with_root,
    sign_vault_backup_artifact, vault_backup_ciphertext_len,
    vault_backup_recovery_link_nonce_sha256_hex, verify_vault_backup_artifact,
    SignedVaultBackupArtifact, VaultBackupEnvelope, VaultBackupEnvelopeError,
    VaultBackupEnvelopeHeader, VaultBackupOpenExpectation, VaultBackupPredecessor,
    VaultBackupRootContext, VaultBackupRootKey, VaultBackupRootSealRequest, VaultBackupRootWrap,
    VaultBackupRootWrapKind, VaultBackupRootWrapSet, VAULT_BACKUP_AAD_CONTEXT,
    VAULT_BACKUP_DEVICE_SIGNATURE_CONTEXT, VAULT_BACKUP_ENVELOPE_VERSION,
    VAULT_BACKUP_IMAGE_KEY_CONTEXT, VAULT_BACKUP_NONCE_LEN, VAULT_BACKUP_ROOT_LEN,
    VAULT_BACKUP_ROOT_VAULT_WRAP_CONTEXT, VAULT_BACKUP_ROOT_WRAP_AAD_CONTEXT,
    VAULT_BACKUP_ROOT_WRAP_SET_DIGEST_CONTEXT, VAULT_BACKUP_ROOT_WRAP_VERSION,
};
pub use vault::device_link::{
    DeviceLinkAccount, DeviceLinkClerkKey, DeviceLinkCode, DeviceLinkCountersignature,
    DeviceLinkError, DeviceLinkGrant, DeviceLinkKeys, DeviceLinkPayload, DeviceLinkRecoveryWrap,
    DeviceLinkVaultProvider, DEVICE_LINK_CLERK_KEYS_MAX,
};
pub use vault::push_wake::{
    base64url_digest_is_valid, push_wake_address_is_valid, PushWakeSecret, PUSH_WAKE_SECRET_BYTES,
};
pub use vault::recovery::{recovery_phrase_public_key, RECOVERY_PHRASE_PUBLIC_KEY_BYTES};
pub use vault::recovery_phrase::{
    generate_recovery_phrase, RecoveryPhraseWords, RECOVERY_PHRASE_WORD_COUNT,
};
#[cfg(feature = "test-support")]
pub use vault::TestVaultProvider;
pub use vault::{
    compute_recovery_root_binding_mac, compute_vault_lineage_id, generate_prefixed_id,
    generate_vault_id, platform_unlock_challenge_answer_from_response,
    platform_unlock_key_creation_from_response, platform_unlock_unwrap_from_response,
    unwrap_local_root_with_background_open_key, unwrap_local_root_with_recovery_phrase,
    unwrap_local_root_with_recovery_phrase_words, validate_portable_recovery_wrap_metadata,
    verify_recovery_root_binding_mac, wrap_local_root_for_background_open_key,
    wrap_local_root_for_platform_unlock_key, wrap_local_root_with_recovery_phrase,
    wrap_local_root_with_recovery_phrase_words, AndroidUnlockWrapEnvelope, BackgroundOpenKey,
    BackgroundOpenVaultProvider, LocalRootSecret, PlatformUnlockChallenge,
    PlatformUnlockDerivation, PlatformUnlockKeyCreation, PlatformUnlockMaterialSource,
    PlatformUnlockPeer, PlatformUnlockProviderConfig, PlatformUnlockPublicKey,
    PlatformUnlockSecret, PlatformUnlockVaultProvider, RecoveryPhraseVaultProvider,
    UnavailableVaultProvider, VaultDenialCategory, VaultPortabilityClass, VaultProviderContext,
    VaultProviderDiagnosticClass, VaultProviderFailure, VaultProviderKind, VaultWrapMetadata,
    VaultWrapProvider, VaultWrapRequest, WrappedLocalRoot, PLATFORM_UNLOCK_PUBLIC_KEY_LEN,
    RECOVERY_ROOT_BINDING_MAC_LEN,
};

#[cfg(test)]
mod tests;

pub use file_frame_crypto::{file_session_suffix, fill_file_frame_nonce, FileObjectUploadHasher};

#[cfg(any(test, feature = "test-support"))]
pub use file_frame_crypto::file_object_upload_sha1_hex;
}
