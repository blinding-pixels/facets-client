#![deny(unreachable_pub)]
#![cfg_attr(not(test), deny(clippy::panic))]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::print_stderr))]
#![cfg_attr(not(test), deny(clippy::print_stdout))]
#[cfg(feature = "perf-observers")]
mod store_call_timing;
#[cfg(feature = "perf-observers")]
pub use store_call_timing::{
    current_store_call_capture, measure_store_calls, StoreCallCapture, StoreCallTiming,
};

macro_rules! measure_store_call {
    () => {
        #[cfg(feature = "perf-observers")]
        let _store_call_timing = crate::store_call_timing::StoreCallTimer::start();
    };
}

mod account_notifications;
mod account_record_contents_sql;
mod account_relay_billing_sql;
mod background;
mod durable_values;
mod errors;
mod files;
mod identity_assertion_publication_sql;
mod invite_admission_validation;
mod invites;
mod quick_thoughts;
mod schema;
mod search;
mod spaces;
mod sqlite_stores;
mod store_failure_details;
mod store_numeric_field;
mod store_traits;
mod sync;
mod trust;
mod validation;
mod vault;

pub use account_notifications::AccountNotification;
pub use account_relay_billing_sql::StoredAccountRelayBillingStatus;
pub use background::background_authority::{
    stored_background_reminder_intent_as_new, BackgroundCleanupMarkerKind,
    BackgroundNotificationState, NewBackgroundCleanupMarker, NewBackgroundNotificationRecord,
    NewBackgroundReminderIntent, NewReminderScheduleRegistration,
    ReminderScheduleRegistrationState, StoredBackgroundCleanupMarker,
    StoredBackgroundNotificationRecord, StoredBackgroundReminderIntent,
    StoredReminderScheduleRegistration,
};
pub(crate) use background::background_authority::{
    validate_background_notification_record,
    validate_background_reminder_intent_replacement_storage_batch,
    validate_reminder_schedule_registration,
};
#[cfg(feature = "test-support")]
pub use background::background_occurrence_fault_fixture::BackgroundOccurrenceFaultFixture;
pub(crate) use background::profile_avatar::{
    validate_loaded_local_profile_avatar_asset, validate_new_local_profile_avatar_asset,
};
pub use background::profile_avatar::{
    NewLocalProfileAvatarAsset, StoredLocalProfileAvatarAsset,
    MAX_LOCAL_PROFILE_AVATAR_ORIGINAL_BYTES,
};
#[cfg(feature = "test-support")]
pub use background::profile_avatar_save_fault_fixture::with_profile_avatar_save_failure;
pub use background::shell_mutation_ledger_types::{
    NewShellMutationLedgerEntry, ShellMutationRequest, ShellMutationScope,
    StoredShellMutationLedgerEntry,
};
pub use background::StoredAccountSetting;
pub use background::{AddDraft, AddDraftKind};
pub use background::{
    CloudBackupGeneration, CloudBackupObservation, CLOUD_BACKUP_STATUS_FRESHNESS_MS,
};
pub use background::{DeviceLockAfter, DeviceNotificationShow, DeviceSettings};
pub use errors::{
    local_store_io_failure_count, DocumentLaneAuthorityGap, SqliteFailure,
    StoreBoundedYdocReadFailure, StoreClerkKeyHistoryCause, StoreEncryptionUnavailableCause,
    StoreEnvelopeCause, StoreError, StoreFileMaterializationCause, StoreInviteAdmissionCause,
    StoreSchemaHistoryCause, StoreSpaceAuthorityCause, StoreSyncAuthorityCause, StoreSyncGateCause,
    StoreUnavailableCause, StoreVaultAuthorityCause, StoreVaultValidationCause,
    StoreYdocReadFailure, SyncGateReason,
};
pub use facets_sync::{
    space_operational_stream_id, SpaceRole, SyncDeviceState, SyncMemberState,
    SyncParticipantPublishAuthority, SPACE_OPERATIONAL_STREAM_PREFIX,
};
pub use files::files_authority::{
    FileAccessSessionKind, FileAccessSessionState, FileAuthorityState, FileRestoreState,
    NewFileAccessSession, NewFileAuthorityRecord, NewFileRestoreRecord, StoredFileAccessSession,
    StoredFileAuthorityRecord, StoredFileRestoreRecord, FILE_AUTHORITY_CLEANUP_REASON_PROCESS_EXIT,
    FILE_AUTHORITY_CLEANUP_REASON_VAULT_LOCKED,
};
pub(crate) use files::files_manifest::{
    validate_file_content_key, validate_file_encryption_frame, validate_file_folder_node,
    validate_file_manifest_tombstone, validate_file_upload_job,
    validate_remote_files_index_projection, validate_stored_file_encryption_frame,
    validate_stored_file_manifest_row, validate_stored_file_manifest_tombstone,
    validate_stored_file_upload_job,
};
pub use files::files_manifest::{validate_file_manifest_row, validate_file_project_association};
pub use files::files_manifest::{
    FileManifestTombstoneState, FileManifestTombstoneTarget, FilePreviewFacts,
    FileRevisionRendition, FileRevisionTombstoneTarget, FileTombstoneCleanupObject,
    FileUploadJobState, NewFileContentKey, NewFileEncryptionFrame, NewFileFolderNode,
    NewFileIngestBundle, NewFileManifestRow, NewFileManifestTombstone, NewFileProjectAssociation,
    NewFileUploadJob, NewRemoteFilesIndexProjection, StoredFileEncryptionFrame,
    StoredFileFolderNode, StoredFileManifestRow, StoredFileManifestTombstone,
    StoredFileProjectAssociation, StoredFileUploadJob, StoredTombstoneCleanupObject,
    FILE_PREVIEW_MAX_PLAINTEXT_BYTES,
};
pub use files::files_materialization::{
    FileJournalStage, FileMaterializationState, FileOperationKind, NewFileMaterializationJournal,
    NewFileMetadata, StoredFileMaterializationJournal, StoredFileMetadata,
};
pub(crate) use files::files_tree::{
    validate_new_file_tree_file_node_mapping, validate_new_file_tree_node,
};
pub use files::files_tree::{
    FileTreeAdmissionStatus, FileTreeCommit, FileTreeNodeKind, FileTreeOperationReseal,
    FileTreeOperationSyncPublishCancellation, FileTreeProjectionSource, FileTreeWriteBasis,
    NewFileTreeBaselineAdoption, NewFileTreeFileNodeMapping, NewFileTreeNode,
    NewFileTreeObjectBinding, NewFileTreeOperation, NewFileTreeSnapshot,
    StoredFileTreeFileNodeMapping, StoredFileTreeNode, StoredFileTreeOperation,
    StoredFileTreeSnapshot, UnpublishedPermanentFileDeleteDiscard,
    FILE_PERMANENT_DELETE_TOMBSTONE_REASON, FILE_TREE_OPERATION_ORIGIN,
};
pub use files::provider_cleanup::{
    ProviderCleanupDisposition, ProviderCleanupOutcome, SignedProviderCleanupRequest,
    SpaceCleanupState, StoredSpaceCleanupRequest,
};
pub use files::StoredLinkedFileDeletionNotice;
pub(crate) use files::{
    adopt_join_bundle_file_tree_baseline_to_connection,
    append_file_tree_operation_with_sync_publish_in_transaction,
    append_file_tree_operation_with_sync_publish_to_connection,
    apply_remote_files_index_projection_in_connection,
    apply_remote_files_index_projection_to_connection,
    bind_file_manifest_preview_object_id_in_connection,
    bind_file_manifest_revision_object_id_in_connection,
    cancel_claimed_file_tree_operation_sync_publish_to_connection,
    commit_received_mls_file_tree_operation_to_connection,
    compact_file_tree_at_checkpoint_to_connection,
    complete_file_upload_with_object_binding_to_connection,
    complete_tombstone_object_cleanup_to_connection, create_file_ingest_bundle_to_connection,
    create_file_root_folder_node_to_connection, delete_file_access_session_from_connection,
    delete_file_materialization_journal_attempt_from_connection,
    delete_file_materialization_journal_from_connection, delete_file_metadata_from_connection,
    delete_file_restore_record_from_connection,
    discard_abandoned_file_ingest_staging_to_connection,
    discard_staged_file_encryption_frames_to_connection,
    discard_unpublished_permanent_file_delete_to_connection, file_manifest_tombstones_due_sql,
    file_revision_ciphertext_size_from_connection,
    file_revision_encryption_frames_exist_from_connection, file_upload_job_due_at,
    file_upload_job_state_to_sql, file_upload_jobs_due_sql,
    gate_file_ingest_abandon_if_safe_to_connection,
    hide_file_manifest_for_pending_permanent_delete_from_connection,
    list_due_file_manifest_tombstone_ids_from_connection,
    list_due_file_upload_job_ids_from_connection, list_file_access_sessions_from_connection,
    list_file_authority_records_from_connection, list_file_manifest_rows_from_connection,
    list_file_manifest_tombstones_from_connection,
    list_file_materialization_journals_from_connection, list_file_metadata_from_connection,
    list_file_project_associations_from_connection, list_file_restore_records_from_connection,
    list_file_tree_nodes_from_connection, list_file_tree_operations_from_connection,
    list_file_upload_jobs_from_connection, list_project_file_manifest_rows_from_connection,
    list_space_file_manifest_rows_from_connection, load_file_access_session_from_connection,
    load_file_authority_record_from_connection, load_file_content_key_from_connection,
    load_file_encryption_frame_from_connection, load_file_folder_node_from_connection,
    load_file_manifest_row_from_connection, load_file_manifest_tombstone_from_connection,
    load_file_materialization_journal_from_connection, load_file_metadata_from_connection,
    load_file_restore_record_from_connection, load_file_root_folder_node_for_space_from_connection,
    load_file_tree_node_for_file_from_connection, load_file_tree_projection_source_from_connection,
    load_file_tree_write_basis_from_connection, load_file_upload_job_from_connection,
    load_latest_file_tree_snapshot_from_connection,
    load_provider_cleanup_tombstone_from_connection,
    mark_file_upload_job_failed_if_current_to_connection,
    read_file_revision_ciphertext_range_from_connection,
    rebind_file_authority_record_after_backup_recovery_to_connection,
    release_file_upload_jobs_parked_for_failure_to_connection,
    remove_file_manifest_state_for_tombstone_from_connection,
    remove_file_project_association_from_connection, replace_file_encryption_frames_to_connection,
    replace_file_tree_projection_at_revision_in_connection,
    reseal_file_tree_operation_in_transaction,
    reset_closed_file_upload_session_if_current_to_connection,
    rotate_file_authority_records_in_transaction, save_file_tree_snapshot_to_connection,
    save_tombstone_cleanup_request_to_connection,
    save_tombstone_object_cleanup_request_to_connection, stage_file_encryption_frame_to_connection,
    update_file_authority_record_if_current_to_connection,
    update_file_upload_job_if_current_to_connection, upsert_file_access_session_to_connection,
    upsert_file_authority_record_to_connection, upsert_file_content_key_to_connection,
    upsert_file_manifest_row_to_connection, upsert_file_manifest_tombstone_to_connection,
    upsert_file_materialization_journal_to_connection, upsert_file_metadata_to_connection,
    upsert_file_project_association_to_connection, upsert_file_restore_record_to_connection,
    upsert_file_upload_job_to_connection,
    upsert_projected_file_tree_file_node_mapping_to_connection,
    upsert_projected_file_tree_node_to_connection, validate_file_id, validate_file_journal,
    validate_file_metadata, validate_revision_id, validate_stored_file_journal,
    validate_stored_file_metadata,
};
pub(crate) use files::{
    enqueue_file_share_revocation_in_connection, file_share_links_due_at, file_share_work_due_at,
    forget_expired_made_share_links_in_connection, insert_file_share_link_in_connection,
    list_due_file_share_work_from_connection, list_file_share_link_ids_from_connection,
    list_file_share_revocation_targets_from_connection,
    load_file_share_link_secret_from_connection, settle_file_share_create_in_connection,
    settle_file_share_work_in_connection,
};
pub use files::{
    file_ingest_staging_id, recovery_disposition, validate_file_tree_operation,
    FileRecoveryDisposition, FileShareRevocationTarget, FileShareWork, NewFileShareLink,
    StoredFileShareLinkSecret,
};
pub use invite_admission_validation::find_active_member_for_account;
pub use invite_admission_validation::{
    bind_device_admission_approval_canonical_payload,
    bind_device_admission_request_canonical_payload, bind_invite_canonical_payload,
    invite_record_canonical_payload_hash,
};
pub(crate) use invites::invite_admission::{
    validate_admin_issued_device_admission_approval, validate_admin_issued_invite_record,
    validate_claimant_identity_for_invite, validate_email_claim_binding,
    validate_verified_delivered_invite_record, validate_verified_delivered_stored_invite_record,
};
pub use invites::invite_admission::{
    verify_invite_membership_active_observation, AdmissionState, AuthorityActorBinding,
    AuthorityGrantSourceKind, IntendedRecipientBinding, InviteAdminAuthorityCause,
    InviteAdmissionError, InviteAdmissionRejectionCause, InviteAdmissionRejectionError,
    InviteClaimRequest, InviteClaimResult, InviteClaimTarget, InviteInvalidCause,
    InviteRelayPackageUploadFailure, InviteRelayPackageUploadKind, InviteRelayPackageUploadStatus,
    InviteState, InvitedSiblingDevice, InviterAuthorityBinding, NewAuthorityGrantProvenanceRecord,
    NewDeliveredInviteRelayMaterial, NewDeviceAdmissionApprovalRecord,
    NewDeviceAdmissionRequestRecord, NewInviteAuthorityRecord, NewInviteRelayPackageUpload,
    StoredAuthorityGrantProvenanceRecord, StoredClaimedInviteAuthoritySummary,
    StoredDeliveredInviteAcceptanceIntent, StoredDeliveredInviteRelayMaterial,
    StoredDeviceAdmissionApprovalRecord, StoredDeviceAdmissionRequestRecord,
    StoredInviteAuthorityRecord, StoredInviteRelayPackageUpload,
    VerifiedDeliveredInviteAcceptanceIntent, VerifiedInviteMembershipActiveObservation,
    INVITE_MATERIAL_PRUNE_OUTCOME_MEMBERSHIP_ACTIVE, PENDING_EMAIL_INVITE_EXPIRY_MS,
};
pub(crate) use invites::{
    attach_sealed_admission_welcome_to_delivered_material_in_connection,
    claim_invite_authority_in_connection, expire_invite_authority_record_in_connection,
    expire_member_return_request_to_connection,
    load_authority_grant_provenance_records_from_connection,
    load_claimed_invite_authority_summaries_for_inviter_account_from_connection,
    load_claimed_invite_authority_summaries_for_recipient_account_from_connection,
    load_delivered_invite_relay_material_from_connection,
    load_device_admission_approval_record_from_connection,
    load_device_admission_request_record_from_connection,
    load_expired_invite_authority_records_for_space_from_connection,
    load_invite_admission_rejection_from_connection, load_invite_authority_record_from_connection,
    load_invite_authority_records_awaiting_claim_for_inviter_account_from_connection,
    load_own_member_return_requests_for_device_from_connection,
    load_pending_delivered_invite_authority_records_from_connection,
    load_pending_invite_authority_records_for_claim_handles_from_connection,
    load_pending_member_return_requests_for_device_from_connection,
    load_pending_member_return_requests_for_space_from_connection,
    mark_delivered_invite_relay_material_admission_completed_in_connection,
    mark_delivered_invite_relay_material_consumed_in_connection,
    prune_invite_after_membership_active_in_connection,
    record_recipient_invite_membership_active_in_connection,
    release_delivered_invite_pre_admission_in_connection,
    revoke_pending_invites_and_terminalize_envelope_uploads_for_removed_inviter_in_transaction,
    revoke_pending_invites_and_terminalize_envelope_uploads_in_transaction,
    revoke_pending_invites_for_inactive_space_grant_in_transaction,
    save_authority_grant_provenance_record_in_connection,
    save_authority_grant_provenance_record_to_connection,
    save_device_admission_approval_record_to_connection,
    save_device_admission_request_record_to_connection, save_invite_authority_record_to_connection,
    save_peer_member_return_request_record_to_connection,
    save_verified_delivered_invite_authority_record_to_connection,
    save_verified_delivered_invite_authority_record_with_relay_material_to_connection,
    set_invite_expected_joiner_bootstrap_control_event_id_in_connection,
    settle_pre_admitted_invite_as_claimed_for_participant_in_connection,
    validate_admission_key_package_credential_chain, AdmissionKeyPackageCredentialValidation,
};
pub use invites::{
    device_admission_generation_window, InviteFirstContactWait,
    DEVICE_ADMISSION_APPROVAL_ID_PREFIX, MEMBER_RETURN_REQUEST_ID_PREFIX,
};
pub use quick_thoughts::QuickThought;
#[cfg(any(test, feature = "test-support"))]
pub use search::index_document_plaintext_row_for_test;
pub(crate) use search::invalidate_discarded_search_projections_in_transaction;
pub use search::{
    document_search_text_in_ydoc_state, DocumentPlaintextRow, DocumentSearchPartBatch,
    DocumentSearchPartPlan, DocumentSearchStore, DocumentSearchText, FileSearchRow,
    FileSearchRowCount, FileSearchStore, PreparedDocumentSearchRow, SearchIndexQuery,
    SearchIndexQueryContext, SearchIndexResultRow, SearchIndexRowCount, SearchIndexStore,
    SearchMetadataRow, SearchResultSnippet, StaleDocumentSearchTarget,
};
pub use spaces::member_profiles::{
    MemberProfile, MemberProfileToFetch, MAX_MEMBER_VERIFIED_EMAIL_UTF8_BYTES,
    MEMBER_PROFILE_REFRESH_MS,
};
pub use spaces::membership_lifecycle::{
    FreshRejoinAdmissionPreparation, FreshRejoinAdmissionPreparationOutcome,
    LocalRemovalPendingTransition, LocalSelfRemovalTransition, LocalSpaceClosureTransition,
    MembershipLifecycleMilestone, MembershipLifecycleMilestones, MembershipLifecycleObserverRole,
    NewMembershipLifecycleEvidence, ScopeClosedNoticeSettlement, SpaceClosureOutcome,
    StoredMembershipLifecycleEvidence, StoredScopeClosedNotice,
};
pub(crate) use spaces::space_authority::{
    space_member_publish_denial_is_valid, space_role_from_str,
};
pub use spaces::space_authority::{
    NewSpaceAuthorityRecord, NewSpaceDeviceAuthorityRecord, NewSpaceMemberAuthorityRecord,
    SpaceAuthorityState, SpaceDeviceState, SpaceMembershipState, StoredSpaceAuthorityRecord,
    StoredSpaceCapabilitySnapshot, StoredSpaceDeviceAuthorityRecord,
    StoredSpaceMemberAuthorityRecord,
};
pub use spaces::space_deletion::SpaceDeletionReport;
pub use spaces::space_directory_publication_sql::StoredSpaceDirectoryPublication;
pub(crate) use spaces::space_membership_reconciliation::{
    validate_new_space_membership_reconciliation_job,
    validate_new_space_membership_relay_roster_projection,
    validate_space_membership_reconciliation_failure_for_status,
    StoredSpaceMembershipRelayRosterMember,
};
pub use spaces::space_membership_reconciliation::{
    NewSpaceMembershipReconciliationJob, NewSpaceMembershipRelayRosterMember,
    NewSpaceMembershipRelayRosterProjection, SpaceAdmissionEpochCandidate,
    SpaceMembershipEpochTransition, SpaceMembershipInviteAdmissionDelivery,
    SpaceMembershipReconciliationFailure, SpaceMembershipReconciliationOperation,
    SpaceMembershipReconciliationStatus, StoredSpaceMembershipReconciliationJob,
    StoredSpaceMembershipRelayRosterProjection, REMOVAL_FROZEN_HEAD_CATCH_UP_PENDING,
};
pub use spaces::space_project_structure::{
    load_host_project_in_space, require_host_project_in_space,
    DerivedStructureRetainedNativeUpdate, DerivedStructureRetainedProjectionEffect,
    DerivedStructureRetainedProjectionUpdate, DerivedStructureSnapshotPublicationSource,
    JoinBundleStructureInstall, NewHostProjectStructureRecord, NewHostSpaceStructureRecord,
    StoredHostProjectStructureRecord, StoredHostSpaceStructureRecord, StructurePublicationFold,
};
pub use spaces::space_relay_billing_sql::StoredSpaceRelayBillingStatus;
pub use spaces::space_storage_usage_sql::StoredSpaceStorageUsage;
pub use spaces::structure_snapshot_v2_codec::decode_structure_snapshot_v2_carrier_if_present;
pub(crate) use spaces::sync_participant_role_history::validate_participant_role_history;
pub use spaces::sync_participant_role_history::SyncParticipantRoleAssignment;
pub use spaces::{
    decode_structure_snapshot_v2, decode_structure_snapshot_v2_carrier,
    encode_structure_snapshot_v2, validate_new_host_project_structure_record,
    validate_new_host_space_structure_record, validate_structure_snapshot_surface_binding,
    validate_structure_snapshot_v2, RetainedAuthoredMembershipCommit,
    StructureSnapshotDocumentBaselineV2, StructureSnapshotProjectV1, StructureSnapshotSpaceV1,
    StructureSnapshotSurfaceBindingV1, StructureSnapshotV2, StructureSnapshotV2CodecError,
    StructureSnapshotV2MalformedCause, DELETE_SPACE_MUTATION_KIND, FORGET_SPACE_MUTATION_KIND,
    PROJECT_DOCUMENT_BINDING_PREFIX, STRUCTURE_SNAPSHOT_SCHEMA_V2,
};
pub use sqlite_stores::account_deletion_request_store::{
    AccountDeletionState, StoredAccountDeletionRequest,
};
pub use sqlite_stores::account_recovery_relay_work_store::{
    AccountRecoveryRelayWorkKind, AccountRecoveryRelayWorkState, StoredAccountRecoveryRelayWork,
};
pub use sqlite_stores::device_retirement_store::DeviceRetirementReason;
pub use sqlite_stores::owned_space_closure_store::StoredOwnedSpaceClosure;
pub use sqlite_stores::sync_step_retry_store::{AccountCheck, StoredSyncStepRetry, SyncStepKind};
pub use sqlite_stores::{
    remove_sqlite_database_files, LocalVaultExclusiveLease, SqlcipherLocalStoreOpener,
    SqlcipherLocalUpdateStore, SqlcipherStoreConfig, SqlcipherVaultBootstrapStore,
    SqlcipherVaultBootstrapStoreConfig,
};
pub use store_failure_details::{
    StoreFilesystemOperation, StoreInvariantFailure, StoreIoFailure,
    StoreOpaqueBaselineSequenceCause, StoreSerializationFailure, StoreValidationFailure,
    StoreValidationField,
};
pub use store_numeric_field::StoreNumericField;
#[cfg(any(test, feature = "test-support"))]
pub use store_traits::space_authority_store_trait::SpaceCapabilityTestStore;
#[cfg(any(test, feature = "test-support"))]
pub use store_traits::space_membership_reconciliation_store_trait::SpaceMembershipReconciliationTestStore;
pub use store_traits::unavailable_store::UnavailableStore;
pub use store_traits::{
    account_notification_store_trait::AccountNotificationStore,
    account_record_contents_store_trait::AccountRecordContentsStore,
    account_settings_store_trait::AccountSettingsStore,
    add_draft_store_trait::AddDraftStore,
    background_authority_store_trait::BackgroundAuthorityStore,
    clerk_key_history_store_trait::ClerkKeyHistoryStore,
    cloud_backup_observation_store_trait::CloudBackupObservationStore,
    device_settings_store_trait::DeviceSettingsStore,
    files_authority_store_trait::FilesAuthorityStore,
    files_manifest_store_trait::FilesManifestStore,
    files_materialization_store_trait::FilesMaterializationStore,
    files_tree_store_trait::FilesTreeStore,
    identity_assertion_publication_store_trait::IdentityAssertionPublicationStore,
    invite_admission_store_trait::InviteAdmissionStore,
    local_account_bootstrap_store_trait::LocalAccountBootstrapStore,
    local_device_authority_store_trait::LocalDeviceAuthorityStore,
    member_profile_store_trait::MemberProfileStore,
    membership_lifecycle_store_trait::MembershipLifecycleEvidenceStore,
    membership_lifecycle_store_trait::MembershipLifecycleStore,
    mls_artifact_transport_store_trait::SyncMlsArtifactTransportStore,
    opaque_updates_store_trait::OpaqueUpdateStore,
    profile_avatar_store_trait::LocalProfileAvatarStore,
    quick_thoughts_store_trait::QuickThoughtsStore,
    shell_mutation_ledger_store_trait::ShellMutationLedgerStore,
    space_authority_store_trait::SpaceCapabilityStore,
    space_deletion_store_trait::SpaceDeletionStore,
    space_document_join_install_store_trait::SpaceDocumentJoinInstallStore,
    space_membership_reconciliation_store_trait::SpaceMembershipReconciliationStore,
    space_project_structure_store_trait::SpaceProjectStructureStore,
    surface_binding_store_trait::SurfaceBindingStore,
    sync_authority_store_trait::SyncAuthorityStore,
    sync_keying_store_trait::SyncKeyingStateStore,
    sync_outbox_store_trait::SyncOutboxStore,
    sync_work_store_trait::SyncWorkObservationStore,
    trust_pin_store_trait::TrustPinStore,
    trust_recovery_store_trait::TrustRecoveryNoticeStore,
    vault_authority_store_trait::VaultAuthorityStore,
    vault_bootstrap_authority_store_trait::{
        UnavailableVaultBootstrapAuthorityStore, VaultBootstrapAuthorityStore,
    },
    vault_bootstrap_store_trait::MainStoreBootstrapTransitionStore,
};
#[cfg(any(test, feature = "test-support"))]
pub(crate) use sync::list_published_sync_outbox_items_for_epoch_for_test_from_connection;
pub(crate) use sync::opaque_updates_types::{
    BootstrapOpaqueSnapshot, OpaqueUpdateCompactionCandidate, OpaqueUpdateCompactionOutcome,
    OpaqueUpdateCompactionState, OpaqueUpdateCompositionQuarantine,
};
pub use sync::opaque_updates_types::{
    ComposedYdocState, IdempotentOpaqueUpdateAppend, NewOpaqueUpdate, OpaqueUpdateAppendStatus,
    OpaqueUpdateCompaction, OpaqueUpdateCompactionReport, OpaqueUpdateCompactionStatus,
    OpaqueUpdateCompactionView, OpaqueUpdateShape, ReceivedMlsOpaqueUpdate, StoredOpaqueUpdate,
};
pub use sync::surface_binding::{
    NewSurfaceBinding, StoredDeletedSurfaceStream, StoredSurfaceBinding, SurfaceBindingProvenance,
};
pub use sync::sync_authority::{
    DocumentBaselineEpochAuthorBinding, DocumentBaselineEpochAuthorSource, NewSyncAuthorityState,
    StoredSyncAuthorityState, SyncDeviceAuthority, SyncParticipantAuthority,
    SyncStreamAuthorityState,
};
pub use sync::sync_frontier::RecognizedAuthorityFrontierStatus;
pub(crate) use sync::sync_frontier::{
    CanonicalFrontierDeviceAuthorityEntryV1, CanonicalFrontierMemberAuthorityEntryV1,
    CanonicalFrontierMetadataV1, RecognizedAuthorityFrontier, CANONICAL_FRONTIER_NO_CLOSURE,
    CANONICAL_FRONTIER_SCHEMA_VERSION_V6, RETIRED_FRONTIER_REVOCATION_POLICY_V6,
};
pub use sync::sync_keying::{
    NewDerivedSyncStreamEnrollment, NewSpaceGrantBackupRecoveryCatchup,
    NewSpaceGrantDeviceAdmissionActivation, NewSyncAuthorityCapabilityProjection,
    NewSyncEpochTransition, NewSyncKeyingEpoch, NewSyncMlsGroupEpoch, NewSyncMlsKeyingTransition,
    PreAdmittedSpaceMemberDeadline, ReceivedMlsAuthorityTransition,
    ReceivedMlsAuthorityTransitionOutcome, ReceivedMlsJoinerAuthorityBootstrap,
    StoredDerivedSyncStreamEnrollment, StoredSyncEpochTransition, StoredSyncKeyingEpoch,
    StoredSyncMlsGroupEpoch, StoredSyncMlsProcessedCommitEvidence,
};
pub(crate) use sync::sync_keying::{
    StoredJoinerAuthorityBootstrap, StoredSyncAuthorityTransitionAfterMlsKeying,
};
pub use sync::sync_outbox::{
    DocumentSaveOutbox, DocumentSavePlacement, NewDocumentSyncOutboxItem, NewSyncOutboxItem,
    OwedMemberWake, OwedPushWakes, OwedSpaceWakes, PublishedEnvelopeReplayReceiptOutcome,
    ReplayedDocumentLanePublicationOutcome, StoredSyncOutboxItem, SyncOutboxAuthorship,
    SyncOutboxDocumentAuthoringOutcome, SyncOutboxDocumentMetadata, SyncOutboxFileLink,
    SyncOutboxFileLinkKind, SyncOutboxLocalUpdatePublication, SyncOutboxNativeAuthoringOutcome,
    SyncOutboxPruneReport, SyncOutboxReseal, SyncOutboxRowState, SyncOutboxSpaceWait,
    SyncOutboxStatus, SyncOutboxStreamState, SyncOutboxWaitCause, WaitingDocumentOutboxMerge,
    DEFAULT_SYNC_OUTBOX_CLAIM_OWNER_ID, SYNC_OUTBOX_ACKNOWLEDGED_RETENTION_MS,
    SYNC_OUTBOX_COMPACTION_BATCH_SIZE,
};
pub(crate) use sync::sync_outbox::{
    SyncOutboxWorkObservation, SYNC_OUTBOX_REFUSED_CONTROL_RETENTION_MS,
};
pub use sync::sync_work::{
    ScopedSyncWorkObservation, SyncWorkItemObservation, UnsentSyncWorkSummary,
};
#[cfg(any(test, feature = "test-support"))]
pub use sync::ydoc_test_fixtures::{
    canonical_ydoc_history_for_test, operational_records_for_test,
    operational_tasks_update_for_test, uncomposable_ydoc_update_pair_for_test,
    ydoc_baseline_carries_history_for_test, ydoc_client_ids_for_test, ydoc_test_payload_for_test,
    ydoc_test_payload_holds_key_for_test, ydoc_update_for_test,
    ydoc_updates_naming_client_id_for_test, ydoc_writer_clock_for_test,
    ydoc_writer_inserted_clock_range_for_test, ydoc_writer_update_for_test, DocumentHistoryForTest,
};
pub(crate) use sync::{
    advance_document_route_cursor_to_in_transaction,
    advance_local_ydoc_writer_clocks_in_transaction,
    advance_sync_lane_sender_settlement_frontier_in_transaction,
    append_idempotent_document_update_and_sync_outbox_item_to_connection,
    append_idempotent_update_and_sync_outbox_item_to_connection,
    append_idempotent_update_to_connection, append_idempotent_ydoc_update_to_connection,
    append_sync_outbox_item_to_connection, append_update_and_sync_outbox_item_to_connection,
    append_update_to_connection, apply_surface_binding_deletion_in_transaction,
    cancel_held_native_bindings_in_transaction,
    claim_document_sync_outbox_item_for_owner_from_connection,
    claim_membership_control_prerequisite_from_connection,
    claim_next_sync_outbox_item_for_owner_and_stream_from_connection,
    claim_next_sync_outbox_item_for_owner_from_connection,
    clear_sync_lane_exchange_attempts_in_connection,
    commit_claimed_sync_outbox_document_message_in_connection,
    commit_claimed_sync_outbox_native_message_in_connection,
    commit_document_route_receipt_to_connection, commit_exact_native_receive_cursor_to_connection,
    commit_joiner_native_receive_frontier_baseline_in_transaction,
    commit_native_receive_frontier_in_transaction,
    commit_received_document_route_body_to_connection,
    commit_received_mls_authority_transition_with_derived_fanout_to_connection,
    commit_received_mls_joiner_authority_bootstrap_to_connection,
    commit_received_mls_opaque_snapshot_to_connection,
    commit_received_mls_opaque_update_to_connection,
    commit_received_mls_surface_binding_announcement_to_connection,
    commit_received_mls_surface_binding_deletion_to_connection,
    commit_refused_native_receive_receipt_to_connection,
    commit_replayed_document_route_receipt_in_transaction,
    commit_replayed_published_document_lane_receipt_in_connection,
    commit_replayed_published_envelope_receipt_in_connection,
    commit_unverified_document_route_refusal_to_connection,
    compact_opaque_update_history_to_connection, confirm_lane_publication_in_transaction,
    confirm_outbox_lane_publication_in_transaction,
    create_surface_binding_and_sync_outbox_item_to_connection,
    delete_logical_document_sync_state_in_transaction,
    delete_opaque_update_and_mutation_ledger_in_transaction,
    delete_surface_binding_stream_and_append_update_to_connection,
    delete_surface_stream_local_rows_in_transaction, delete_sync_outbox_item_in_transaction,
    delete_sync_stream_authority_for_scope_in_connection,
    delete_sync_stream_authority_in_connection,
    delete_unacknowledged_sync_outbox_for_scope_in_transaction,
    discard_unpublished_logical_updates_in_transaction, document_is_arriving_in_connection,
    document_route_applied_through_in_connection, document_save_placement_from_connection,
    enroll_derived_sync_stream_to_connection, ensure_space_scope,
    envelope_published_locally_in_connection,
    finalize_receipted_surface_binding_removal_in_transaction,
    hold_native_receive_receipt_for_project_in_transaction,
    insert_bootstrap_snapshot_in_transaction, insert_document_sync_outbox_item_in_transaction,
    insert_lane_reserved_sync_outbox_item_in_transaction,
    insert_opaque_update_mutation_ledger_entry, insert_sync_outbox_item_for_update_in_transaction,
    insert_sync_outbox_item_in_transaction, insert_update_in_transaction,
    install_document_join_bundle_to_connection, is_deleted_surface_stream_in_connection,
    is_finally_deleted_surface_binding_in_transaction, join_bundle_entry_arrival_in_transaction,
    list_native_receive_lane_frontiers_from_connection,
    list_space_document_join_progress_from_connection, list_surface_bindings_from_connection,
    list_surface_bindings_query, list_sync_outbox_space_waits_from_connection,
    load_applied_removal_frozen_heads_from_connection,
    load_complete_document_route_part_groups_from_connection,
    load_composed_ydoc_state_to_connection, load_confirmed_local_updates_from_connection,
    load_deleted_surface_stream_by_binding_key_from_connection,
    load_document_baseline_epoch_author_binding_from_connection,
    load_document_join_bundle_part_digests_from_connection,
    load_document_join_install_from_connection, load_document_lane_authority_view_from_connection,
    load_document_lane_authority_view_from_transaction, load_document_route_cursor_from_connection,
    load_document_route_resume_sequence_from_connection,
    load_document_sync_outbox_item_for_local_update_from_connection,
    load_held_native_bindings_in_transaction, load_idempotent_update_from_connection,
    load_latest_sync_keying_epoch_from_connection, load_native_lane_join_position_from_connection,
    load_native_local_update_publication_from_connection,
    load_native_receive_epoch_at_from_connection, load_native_receive_frontier_from_connection,
    load_native_receive_receipt_from_connection,
    load_next_complete_document_join_bundle_from_connection,
    load_pending_removal_surface_binding_from_connection,
    load_surface_binding_by_stream_from_connection, load_surface_binding_from_connection,
    load_sync_accepted_cursor_sequence_from_connection, load_sync_authority_state_from_connection,
    load_sync_authority_state_from_transaction, load_sync_keying_epoch_from_connection,
    load_sync_keying_epoch_from_transaction,
    load_sync_lane_next_exchange_attempt_unix_ms_from_connection,
    load_sync_lane_sender_state_from_connection, load_sync_mls_group_epoch_from_connection,
    load_sync_mls_group_epoch_from_transaction,
    load_sync_mls_processed_commit_evidence_from_connection,
    load_sync_outbox_stream_state_from_connection,
    load_sync_relay_history_generation_from_connection, load_update_by_sequence,
    load_updates_through_sequence, mark_sync_outbox_published_in_transaction,
    mark_sync_outbox_published_with_relay_receipt_in_connection,
    mark_sync_outbox_waiting_in_connection,
    max_native_lane_durable_evidence_relay_sequence_from_connection,
    membership_candidate_owns_lane_in_transaction,
    merge_document_sync_outbox_item_into_waiting_head_in_transaction,
    mirrored_derived_keying_epoch, next_document_lane_sequence_from_connection,
    next_native_lane_sequence_from_connection, next_sync_work_attention_unix_ms_from_connection,
    observe_invite_relay_package_upload_work_without_active_space_grant_from_connection,
    observe_scoped_sync_work_from_connection, observe_sync_outbox_work_from_connection,
    pin_native_lane_join_position_in_transaction, prepare_join_bundle_arrivals_in_transaction,
    prepare_sync_outbox_transmission_in_connection, prune_settled_sync_outbox_rows_from_connection,
    read_head_sequence, record_authenticated_native_lane_observations_to_connection,
    record_document_baseline_epoch_author_binding_in_transaction,
    record_document_join_arrivals_in_transaction, record_opaque_update_provenance_in_transaction,
    record_pre_admitted_member_deadline_for_authority_in_transaction,
    record_sync_lane_exchange_failure_in_connection,
    record_sync_mls_processed_commit_evidence_in_transaction,
    refuse_claimed_sync_outbox_for_lost_publish_in_connection,
    refuse_document_join_bundle_to_connection, release_held_surface_bindings_in_transaction,
    release_sync_outbox_claim_in_connection, replace_opaque_update_bytes_in_transaction,
    replace_sync_authority_state_in_transaction, replay_idempotent_append,
    replay_idempotent_update_from_connection, replay_updates_from_connection,
    requeue_claimed_sync_outbox_update_for_reauthor_in_connection,
    reserve_atomic_membership_native_lane_range_in_transaction,
    reserve_document_lane_sequence_in_transaction, reserve_lane_ordinal_in_transaction,
    reset_sync_outbox_claims_for_owner_in_connection,
    restore_discarded_surface_binding_removals_in_transaction,
    rollback_unconfirmed_lane_reservation_in_transaction, rotated_derived_authority,
    save_staged_membership_sync_epoch_transition_in_transaction,
    save_sync_authority_state_to_connection,
    save_sync_epoch_transition_with_derived_fanout_in_transaction,
    save_sync_epoch_transition_with_derived_fanout_to_connection,
    save_sync_keying_epoch_and_authority_in_transaction,
    save_sync_keying_epoch_and_authority_to_connection,
    save_sync_keying_epoch_and_outbox_item_to_connection,
    save_sync_keying_epoch_authority_and_outbox_item_to_connection,
    save_sync_keying_epoch_authority_outbox_item_and_grant_provenance_to_connection,
    save_sync_keying_epoch_to_connection, save_sync_mls_group_epoch_to_connection,
    save_sync_relay_history_generation_to_connection,
    schedule_document_join_install_attempt_to_connection,
    seed_joiner_native_receive_lane_baseline_in_transaction, select_single_space_scoped_match,
    settle_document_route_multipart_for_arrival_to_connection,
    settle_held_native_binding_in_transaction, settle_join_bundle_entry_in_transaction,
    settle_unconfirmed_lane_debt_for_scope_in_transaction,
    space_join_install_pending_in_connection, space_membership_change_holds_sends_in_connection,
    stage_document_join_bundle_parts_to_connection, summarize_unsent_sync_work_from_connection,
    sync_mls_group_held_at_accepted_epoch_in_transaction,
    unpublished_logical_update_groups_in_transaction,
    unpublished_surface_binding_announcements_in_transaction,
    update_sync_accepted_cursor_sequence_in_connection,
    update_sync_accepted_cursor_sequence_in_transaction,
    upsert_surface_binding_and_append_update_to_connection, upsert_surface_binding_in_transaction,
    upsert_surface_binding_to_connection, validate_body_identity, validate_expected_after_sequence,
    validate_reserved_lane_ordinal_for_reauthor_in_transaction,
    validate_space_scoped_snapshot_link, validate_space_scoped_sync_authority_link,
    validate_sync_epoch_transition, validate_update_outbox_locator,
    verified_ydoc_update_is_redundant_against_history,
    wake_sent_sync_outbox_rows_awaiting_lane_read_through_in_connection, BindingVisibility,
    JoinBundleEntryArrival, NewDocumentJoinArrivals, OpaqueUpdateBody,
    UnpublishedLogicalUpdateGroup, DOCUMENT_SPARSE_ROW_LIMIT, SYNC_OUTBOX_ROW_UNRECEIPTED,
};
pub use sync::{
    canonical_frontier_metadata_v1, compute_authority_frontier_id_v1,
    operational_project_remap_updates, recognized_authority_frontiers_v1,
    validate_client_mutation_id, validate_restored_ydoc_history,
    validate_sync_authority_frontier_state, validate_ydoc_update, verified_ydoc_full_state,
    verified_ydoc_history_cuts, CompleteDocumentJoinBundle, DocumentJoinBundleFetchedPart,
    DocumentJoinBundleInstall, DocumentJoinBundleInstallOutcome, DocumentJoinBundleRefusal,
    DocumentJoinBundleStagedPart, DocumentJoinInstall, DocumentLaneAuthorityView,
    DocumentLaneEntitlement, DocumentPartGroupRefusalReason, DocumentRouteCursor,
    DocumentRouteHeldPart, DocumentRouteMultipartSettlement,
    DocumentRouteMultipartSettlementOutcome, DocumentRoutePartChunks, DocumentRoutePartGroup,
    DocumentRoutePendingPart, DocumentRouteReceipt, DocumentRouteReceiptCommitOutcome,
    DocumentUpdatePart, JoinBundleEntrySettlement, JoinBundleEntryStream,
    NativeReceiveCommitOutcome, NativeReceiveFrontier, NativeReceiveReceipt,
    NativeSettlementProgress, OwnNativePublication, ReceiptDependency, ReceiptSettlement,
    ReceivedDocumentRouteBody, ReceivedDocumentRouteOutcome, RelayHistoryReanchor,
    RelayHistoryStop, RelayHistoryStopKind, RelayHistoryToken, RestoredYdocDecodeCause,
    RestoredYdocError, SpaceDocumentJoinProgress, SyncLaneSenderState, DOCUMENT_SPARSE_BYTE_LIMIT,
    DOCUMENT_UPDATE_PART_MAX_COUNT, OPERATIONAL_EVENT_COLLECTION, OPERATIONAL_META_COLLECTION,
    OPERATIONAL_REMINDER_COLLECTION, OPERATIONAL_TASK_COLLECTION,
    SPACE_DOCUMENT_LANE_STREAM_PREFIX,
};
pub use sync::{
    document_file_use_in_ydoc_state, embedded_file_ids_in_ydoc_update,
    remap_embedded_file_ids_in_ydoc_update, DocumentFileUse,
};
pub use sync::{
    JoinBundleSendSettlement, JoinBundleSendState, StoreWorkChange, StoreWorkSignal,
    StoredJoinBundleSend, JOIN_BUNDLE_SEND_REVERIFY_SPACING_MS,
};
#[cfg(test)]
pub(crate) use sync::{
    OPAQUE_UPDATE_LOCAL_BASELINE_TRIGGER, YDOC_COMPOSITION_INVALID_PARENT_REASON,
    YDOC_ROW_UNDECODABLE_REASON,
};
pub use trust::clerk_key_history::{
    NewClerkKeyHistoryEntry, StoredClerkJwkFromHistory, StoredClerkKeyHistoryEntry,
};
pub use trust::identity_assertion_publication::{
    IdentityAssertionPublicationStatus, NewIdentityAssertionPublicationIntent,
    PendingLinkCountersignature, StoredIdentityAssertionPublicationState,
};
pub(crate) use trust::local_device_authority::{
    validate_loaded_local_device_identity_certificate_record,
    validate_new_local_device_identity_certificate_record,
};
pub use trust::local_device_authority::{
    NewLocalDeviceIdentityCertificateRecord, StoredLocalDeviceIdentityCertificateRecord,
};
pub(crate) use trust::mls_artifact_transport::{
    validate_new_openmls_key_package_state, validate_new_sync_mls_artifact_upload,
};
pub use trust::mls_artifact_transport::{
    NewOpenMlsKeyPackageState, NewSyncMlsArtifactUpload, StoredOpenMlsKeyPackageState,
};
pub use trust::openmls_key_package_content_identity;
pub use trust::received_mls_application::{
    NativeReceiveCoordinates, NativeReceiveLaneBaseline, ReceivedMlsApplicationOutcome,
    ReceivedMlsApplicationState,
};
pub use trust::trust_decisions::{TrustDecision, TrustDecisionsContents};
pub use trust::trust_pin::{
    NewTrustPin, StoredTrustPinAlarmEvent, StoredTrustPinEntry, TrustDependentOperationsRefusal,
    TrustPinAlarmKind, TrustPinEventKind, TrustPinProvenance, TrustPinSource, TrustPinStatus,
    TrustPinStoreError, TrustPinWriteOutcome,
};
pub use trust::trust_recovery::{
    NewTrustRecoveryNotice, StoredTrustRecoveryNotice, TrustRecoveryNoticeKind,
};
pub(crate) use trust::{
    align_account_authority_to_pinned_generation_in_connection,
    append_direct_clerk_key_history_entry_to_connection,
    bind_received_mls_application_effect_in_transaction,
    bump_account_authority_generation_in_connection,
    commit_received_mls_application_without_effect_to_connection,
    count_published_key_package_states_from_connection,
    delete_last_resort_key_package_states_not_held_in_connection,
    ensure_trust_dependent_operations_allowed_in_connection,
    finish_received_mls_application_coordinates_in_transaction,
    finish_received_mls_application_in_transaction,
    finish_received_mls_joiner_application_coordinates_in_transaction,
    introduce_or_confirm_trust_pin_to_connection,
    list_last_resort_key_package_states_from_connection,
    list_published_unconsumed_key_package_states_from_connection,
    load_account_authority_binding_public_key_from_connection,
    load_account_authority_generation_from_connection, load_active_trust_pin_from_connection,
    load_active_trust_pins_for_owner_from_connection,
    load_local_device_identity_certificate_record_from_connection,
    load_openmls_key_package_state_from_connection, load_trust_pin_alarm_events_from_connection,
    load_trust_pin_history_from_connection, load_trust_recovery_notices_from_connection,
    lookup_clerk_jwks_by_issuer_and_kid_from_connection,
    mark_key_package_state_relay_consumed_in_connection,
    mark_openmls_key_package_state_used_for_joiner_welcome_in_connection,
    mark_openmls_key_package_state_used_in_connection,
    mark_published_key_package_states_unpublished_in_connection,
    prepare_received_mls_application_in_transaction, reapprove_quarantined_trust_pin_to_connection,
    record_manual_verification_trust_pin_to_connection,
    record_published_key_package_states_in_connection,
    retire_recovery_bridge_device_if_unused_in_transaction,
    save_account_authority_binding_public_key_to_connection,
    save_local_device_identity_certificate_record_to_connection,
    save_openmls_key_package_state_to_connection, save_trust_recovery_notice_to_connection,
    verify_clerk_jwks_snapshot_sha256_from_connection,
};
pub use validation::{
    validate_local_native_sync_payload, validate_required_client_mutation_id,
    SPACE_EPOCH_REFRESH_INTERVAL_MS, SYNC_OUTBOX_PUBLISHING_LEASE_MS,
};
pub use vault::local_account_bootstrap::{
    FirstRunStep, LocalBootstrapState, NewLocalAccountBootstrapRecord,
    StoredLocalAccountBootstrapRecord,
};
pub use vault::root_wrap_metadata::RootWrapPublicMetadata;
pub use vault::vault_authority::{
    NewSpaceGrantRecord, NewVaultAccountBinding, NewVaultAuthorityBootstrap, NewVaultDeviceBinding,
    NewVaultMetadata, NewVaultRootWrap, NewVaultSessionCheckpoint, SpaceGrantState,
    StoredSpaceGrantRecord, StoredVaultAccountBinding, StoredVaultBootstrapManifestState,
    StoredVaultDeviceBinding, StoredVaultMetadata, StoredVaultRootWrap,
    StoredVaultSessionCheckpoint, VaultLockState,
};
pub use vault::vault_bootstrap::{
    AccountJoin, VaultRecoveryAuthorityReplacement, VaultRecoveryDeviceReplacement,
};
pub(crate) use vault::vault_bootstrap_authority::VAULT_BOOTSTRAP_SCHEMA_VERSION;
pub use vault::vault_bootstrap_authority::{
    NewVaultBootstrapManifest, NewVaultBootstrapProfile, StoredVaultBootstrapManifest,
    StoredVaultBootstrapProfile, VaultBootstrapLifecycle, VaultBootstrapManifestStatus,
};
pub(crate) use vault::*;

pub(crate) use account_relay_billing_sql::{
    account_relay_billing_refresh_due_from_connection,
    load_account_relay_billing_status_from_connection,
    mark_account_relay_billing_refresh_due_to_connection,
    save_account_relay_billing_status_to_connection,
};
pub(crate) use background::*;
pub(crate) use durable_values::*;
pub(crate) use identity_assertion_publication_sql::*;
pub use invite_admission_validation::AuthorityClaimEpochRejection;
pub(crate) use invite_admission_validation::{
    approval_binding_matches, invite_binding_matches, is_terminal_admission_state,
    is_terminal_invite_state, map_admission_terminal, map_invite_terminal,
    normalize_optional_claim_handle, request_binding_matches, validate_authority_claim_epoch,
    validate_authority_grant_provenance_record, validate_device_admission_approval_record,
    validate_device_admission_request_record, validate_invite_record,
    validate_space_snapshot_for_invite, AuthorityClaimEpochMode, AuthorityClaimRequestedDevice,
};
pub(crate) use invites::invite_admission::{
    validate_loaded_approval_record, validate_loaded_claimed_invite_summary,
    validate_loaded_invite_record, validate_loaded_request_record,
};
pub(crate) use invites::invite_admission_material_validation::{
    validate_invite_relay_package_upload_failure, validate_loaded_delivered_invite_relay_material,
    validate_loaded_invite_relay_package_upload, validate_new_delivered_invite_relay_material,
    validate_new_invite_relay_package_upload,
};
pub(crate) use schema::*;
pub(crate) use spaces::*;
pub(crate) use trust::clerk_key_history::{
    validate_loaded_clerk_jwk_from_history, validate_loaded_clerk_key_history_entry,
    validate_new_clerk_key_history_entry, validate_sha256_hex,
};
pub(crate) use trust::trust_pin::{
    validate_loaded_trust_pin_alarm_event, validate_loaded_trust_pin_entry, validate_new_trust_pin,
};
pub(crate) use trust::trust_recovery::{
    validate_loaded_trust_recovery_notice, validate_new_trust_recovery_notice,
};
pub(crate) use validation::*;
#[cfg(test)]
mod tests;
