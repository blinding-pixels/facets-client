use crate::invites::invite_admission_composition::{
    record_verified_delivered_invite_acceptance_intent_to_connection,
    save_invite_authority_record_with_relay_package_upload_to_connection,
    save_member_return_device_admission_request_with_relay_package_upload_to_connection,
};
use crate::invites::invite_relay_package_upload_sql::{
    append_invite_relay_package_upload_to_connection,
    claim_next_invite_relay_package_upload_for_space_from_connection,
    claim_next_invite_relay_package_upload_from_connection,
    claim_next_invite_relay_package_upload_without_active_space_grant_from_connection,
    claim_unsent_invite_envelope_upload_for_space_from_connection,
    defer_invite_first_contact_in_connection, invite_first_contact_wait_from_connection,
    list_invite_relay_package_uploads_for_invite_from_connection,
    load_invite_ids_awaiting_first_contact_for_space_from_connection,
    load_superseded_invite_id_last_sent_to_claim_handle_from_connection,
    mark_invite_relay_package_upload_accepted_in_connection,
    mark_invite_relay_package_upload_awaiting_recipient_in_connection,
    mark_invite_relay_package_upload_failure_in_connection,
    owe_invite_relay_package_uploads_awaiting_recipient_in_connection,
    space_has_unsent_open_invite_seat_release_from_connection, start_invite_delivery_in_connection,
};
use crate::{
    advance_vault_bootstrap_manifest_generation_to_connection,
    align_account_authority_to_pinned_generation_in_connection,
    another_membership_change_holds_space_epoch_in_connection,
    append_direct_clerk_key_history_entry_to_connection,
    append_idempotent_document_update_and_sync_outbox_item_to_connection,
    append_idempotent_update_and_sync_outbox_item_to_connection,
    append_idempotent_update_to_connection, append_sync_outbox_item_to_connection,
    append_update_and_sync_outbox_item_to_connection, append_update_to_connection,
    apply_local_self_removal_to_connection,
    attach_sealed_admission_welcome_to_delivered_material_in_connection,
    bump_account_authority_generation_in_connection,
    claim_document_sync_outbox_item_for_owner_from_connection,
    claim_invite_authority_in_connection,
    claim_next_space_membership_reconciliation_job_from_connection,
    claim_next_sync_outbox_item_for_owner_and_stream_from_connection,
    claim_next_sync_outbox_item_for_owner_from_connection,
    commit_claimed_sync_outbox_document_message_in_connection,
    commit_claimed_sync_outbox_native_message_in_connection,
    commit_document_route_receipt_to_connection, commit_exact_native_receive_cursor_to_connection,
    commit_received_document_route_body_to_connection,
    commit_received_mls_authority_transition_with_derived_fanout_to_connection,
    commit_received_mls_joiner_authority_bootstrap_to_connection,
    commit_received_mls_opaque_snapshot_to_connection,
    commit_received_mls_opaque_update_to_connection,
    commit_replayed_published_envelope_receipt_in_connection,
    commit_unverified_document_route_refusal_to_connection,
    compact_opaque_update_history_to_connection,
    create_host_space_structure_with_authority_and_space_grant_to_connection,
    create_host_space_structure_with_authority_and_sync_records_to_connection,
    create_host_space_structure_with_authority_records_to_connection,
    create_surface_binding_and_sync_outbox_item_to_connection,
    delete_space_local_authority_graph_to_connection,
    delete_surface_binding_stream_and_append_update_to_connection,
    enroll_derived_sync_stream_to_connection,
    ensure_identity_assertion_publication_intent_in_connection,
    ensure_trust_dependent_operations_allowed_in_connection,
    envelope_published_locally_in_connection, expire_invite_authority_record_in_connection,
    expire_member_return_request_to_connection, insert_shell_mutation_ledger_entry_in_transaction,
    introduce_or_confirm_trust_pin_to_connection, is_deleted_surface_stream_in_connection,
    list_capture_spaces_most_recent_first_from_connection,
    list_host_project_structure_records_from_connection,
    list_native_receive_lane_frontiers_from_connection,
    list_space_authority_records_from_connection,
    list_space_membership_reconciliation_jobs_from_connection,
    list_stalled_membership_lifecycle_evidence_from_connection,
    list_surface_bindings_from_connection,
    list_visible_host_space_structure_records_from_connection,
    load_account_authority_binding_public_key_from_connection,
    load_account_authority_generation_from_connection, load_active_trust_pin_from_connection,
    load_active_trust_pins_for_owner_from_connection, load_any_vault_metadata_from_connection,
    load_applied_removal_frozen_heads_from_connection,
    load_authority_grant_provenance_records_from_connection,
    load_claimed_invite_authority_summaries_for_inviter_account_from_connection,
    load_claimed_invite_authority_summaries_for_recipient_account_from_connection,
    load_deleted_surface_stream_by_binding_key_from_connection,
    load_delivered_invite_relay_material_from_connection,
    load_device_admission_approval_record_from_connection,
    load_device_admission_request_record_from_connection,
    load_document_lane_authority_view_from_connection, load_document_route_cursor_from_connection,
    load_expired_invite_authority_records_for_space_from_connection,
    load_host_project_structure_record_from_connection,
    load_host_space_structure_record_from_connection,
    load_identity_assertion_publication_state_from_connection,
    load_invite_authority_record_from_connection,
    load_invite_authority_records_awaiting_claim_for_inviter_account_from_connection,
    load_join_bundle_structure_source_from_connection,
    load_latest_sync_keying_epoch_from_connection,
    load_local_device_identity_certificate_record_from_connection,
    load_native_receive_frontier_from_connection, load_native_receive_receipt_from_connection,
    load_own_member_return_requests_for_device_from_connection,
    load_pending_delivered_invite_authority_records_from_connection,
    load_pending_invite_authority_records_for_claim_handles_from_connection,
    load_pending_member_return_requests_for_device_from_connection,
    load_pending_member_return_requests_for_space_from_connection,
    load_pending_removal_surface_binding_from_connection, load_shell_mutation_replay,
    load_space_authority_record_by_sync_from_connection,
    load_space_authority_record_from_connection,
    load_space_capability_snapshot_by_sync_from_connection,
    load_space_capability_snapshot_from_connection,
    load_space_device_authority_record_from_connection,
    load_space_device_authority_records_from_connection, load_space_grant_record_from_connection,
    load_space_grant_records_from_connection, load_space_member_authority_record_from_connection,
    load_space_member_authority_records_from_connection,
    load_space_membership_epoch_transition_candidate_from_connection,
    load_space_membership_relay_roster_projection_from_connection,
    load_surface_binding_by_stream_from_connection, load_surface_binding_from_connection,
    load_sync_accepted_cursor_sequence_from_connection, load_sync_authority_state_from_connection,
    load_sync_keying_epoch_from_connection, load_sync_lane_sender_state_from_connection,
    load_sync_mls_group_epoch_from_connection,
    load_sync_mls_processed_commit_evidence_from_connection,
    load_sync_outbox_stream_state_from_connection,
    load_sync_relay_history_generation_from_connection,
    load_trust_pin_alarm_events_from_connection, load_trust_pin_history_from_connection,
    load_trust_recovery_notices_from_connection, load_vault_account_binding_from_connection,
    load_vault_bootstrap_manifest_state_from_connection, load_vault_device_binding_from_connection,
    load_vault_metadata_from_connection, load_vault_session_checkpoint_from_connection,
    lookup_clerk_jwks_by_issuer_and_kid_from_connection,
    mark_delivered_invite_relay_material_admission_completed_in_connection,
    mark_delivered_invite_relay_material_consumed_in_connection,
    mark_identity_assertion_publication_failed_in_connection,
    mark_identity_assertion_publication_published_in_connection,
    mark_local_removal_pending_to_connection,
    mark_space_membership_reconciliation_accepted_in_connection,
    mark_space_membership_reconciliation_failure_in_connection,
    mark_sync_outbox_published_with_relay_receipt_in_connection,
    max_native_lane_durable_evidence_relay_sequence_from_connection,
    next_document_lane_sequence_from_connection, next_native_lane_sequence_from_connection,
    prepare_fresh_rejoin_admission_to_connection, prepare_sync_outbox_transmission_in_connection,
    promote_space_membership_epoch_transition_candidate_to_connection,
    prune_settled_sync_outbox_rows_from_connection, read_head_sequence,
    reapprove_quarantined_trust_pin_to_connection,
    record_authenticated_native_lane_observations_to_connection,
    record_capture_into_space_to_connection, record_link_minted_countersignature_in_connection,
    record_manual_verification_trust_pin_to_connection,
    record_pending_link_countersignature_request_in_connection,
    refresh_space_membership_removal_manifest_in_connection,
    release_delivered_invite_pre_admission_in_connection, release_sync_outbox_claim_in_connection,
    reorder_host_project_structure_records_to_connection, replay_idempotent_update_from_connection,
    replay_updates_from_connection, requeue_claimed_sync_outbox_update_for_reauthor_in_connection,
    reset_sync_outbox_claims_for_owner_in_connection,
    save_account_authority_binding_public_key_to_connection,
    save_account_bootstrap_manifest_transition_to_connection,
    save_authority_grant_provenance_record_to_connection,
    save_device_admission_approval_record_to_connection,
    save_device_admission_request_record_to_connection, save_invite_authority_record_to_connection,
    save_local_device_identity_certificate_record_to_connection,
    save_peer_member_return_request_record_to_connection,
    save_recovered_unlock_key_bootstrap_to_connection, save_space_authority_record_to_connection,
    save_space_device_authority_record_to_connection, save_space_grant_record_to_connection,
    save_space_member_authority_record_to_connection, save_sync_authority_state_to_connection,
    save_sync_epoch_transition_with_derived_fanout_to_connection,
    save_sync_keying_epoch_and_authority_to_connection,
    save_sync_keying_epoch_and_outbox_item_to_connection,
    save_sync_keying_epoch_authority_and_outbox_item_to_connection,
    save_sync_keying_epoch_authority_outbox_item_and_grant_provenance_to_connection,
    save_sync_keying_epoch_to_connection, save_sync_mls_group_epoch_to_connection,
    save_sync_relay_history_generation_to_connection, save_trust_recovery_notice_to_connection,
    save_vault_account_binding_to_connection, save_vault_authority_bootstrap_to_connection,
    save_vault_device_binding_to_connection, save_vault_metadata_to_connection,
    save_vault_session_checkpoint_to_connection,
    save_verified_delivered_invite_authority_record_to_connection,
    save_verified_delivered_invite_authority_record_with_relay_material_to_connection,
    set_invite_expected_joiner_bootstrap_control_event_id_in_connection,
    settle_document_route_multipart_for_arrival_to_connection,
    settle_pre_admitted_invite_as_claimed_for_participant_in_connection,
    stage_space_membership_epoch_transition_candidate_to_connection,
    staged_space_membership_commit_is_held_in_connection,
    terminalize_space_membership_epoch_transition_candidate_to_connection,
    update_sync_accepted_cursor_sequence_in_connection,
    upsert_host_project_structure_record_and_sync_outbox_item_to_connection,
    upsert_host_project_structure_record_to_connection,
    upsert_host_space_project_structure_records_and_append_update_to_connection,
    upsert_host_space_structure_record_to_connection,
    upsert_space_membership_relay_roster_projection_to_connection,
    upsert_surface_binding_and_append_update_to_connection, upsert_surface_binding_to_connection,
    verify_clerk_jwks_snapshot_sha256_from_connection, ClerkKeyHistoryStore, DocumentPlaintextRow,
    DocumentSearchStore, FileSearchRow, FileSearchRowCount, FileSearchStore,
    FreshRejoinAdmissionPreparation, IdempotentOpaqueUpdateAppend,
    IdentityAssertionPublicationStore, InviteAdmissionError, InviteAdmissionStore,
    InviteRelayPackageUploadFailure, InviteRelayPackageUploadStatus, LocalDeviceAuthorityStore,
    LocalRemovalPendingTransition, LocalSelfRemovalTransition, MainStoreBootstrapTransitionStore,
    MembershipLifecycleEvidenceStore, MembershipLifecycleStore, NewAuthorityGrantProvenanceRecord,
    NewClerkKeyHistoryEntry, NewDeliveredInviteRelayMaterial, NewDerivedSyncStreamEnrollment,
    NewDeviceAdmissionApprovalRecord, NewDeviceAdmissionRequestRecord, NewFileFolderNode,
    NewHostProjectStructureRecord, NewHostSpaceStructureRecord,
    NewIdentityAssertionPublicationIntent, NewInviteAuthorityRecord, NewInviteRelayPackageUpload,
    NewLocalAccountBootstrapRecord, NewLocalDeviceIdentityCertificateRecord, NewOpaqueUpdate,
    NewShellMutationLedgerEntry, NewSpaceAuthorityRecord, NewSpaceDeviceAuthorityRecord,
    NewSpaceGrantRecord, NewSpaceMemberAuthorityRecord, NewSpaceMembershipRelayRosterProjection,
    NewSurfaceBinding, NewSyncAuthorityState, NewSyncEpochTransition, NewSyncKeyingEpoch,
    NewSyncMlsGroupEpoch, NewSyncOutboxItem, NewTrustPin, NewTrustRecoveryNotice,
    NewVaultAccountBinding, NewVaultAuthorityBootstrap, NewVaultDeviceBinding, NewVaultMetadata,
    NewVaultSessionCheckpoint, OpaqueUpdateCompaction, OpaqueUpdateCompactionReport,
    OpaqueUpdateStore, PublishedEnvelopeReplayReceiptOutcome, ReceivedMlsApplicationOutcome,
    ReceivedMlsAuthorityTransition, ReceivedMlsJoinerAuthorityBootstrap, ReceivedMlsOpaqueUpdate,
    SearchIndexQuery, SearchIndexResultRow, SearchIndexRowCount, SearchIndexStore,
    SearchMetadataRow, ShellMutationLedgerStore, SpaceCapabilityStore, SpaceDeletionReport,
    SpaceDeletionStore, SpaceMembershipEpochTransition, SpaceMembershipReconciliationFailure,
    SpaceMembershipReconciliationStatus, SpaceMembershipReconciliationStore,
    SpaceProjectStructureStore, StoreError, StoredAuthorityGrantProvenanceRecord,
    StoredClaimedInviteAuthoritySummary, StoredClerkJwkFromHistory, StoredClerkKeyHistoryEntry,
    StoredDeliveredInviteAcceptanceIntent, StoredDeliveredInviteRelayMaterial,
    StoredDerivedSyncStreamEnrollment, StoredDeviceAdmissionApprovalRecord,
    StoredDeviceAdmissionRequestRecord, StoredHostProjectStructureRecord,
    StoredHostSpaceStructureRecord, StoredIdentityAssertionPublicationState,
    StoredInviteAuthorityRecord, StoredInviteRelayPackageUpload,
    StoredLocalDeviceIdentityCertificateRecord, StoredMembershipLifecycleEvidence,
    StoredOpaqueUpdate, StoredShellMutationLedgerEntry, StoredSpaceAuthorityRecord,
    StoredSpaceCapabilitySnapshot, StoredSpaceDeviceAuthorityRecord, StoredSpaceGrantRecord,
    StoredSpaceMemberAuthorityRecord, StoredSpaceMembershipReconciliationJob,
    StoredSpaceMembershipRelayRosterProjection, StoredSurfaceBinding, StoredSyncAuthorityState,
    StoredSyncEpochTransition, StoredSyncKeyingEpoch, StoredSyncMlsGroupEpoch,
    StoredSyncMlsProcessedCommitEvidence, StoredSyncOutboxItem, StoredTrustPinAlarmEvent,
    StoredTrustPinEntry, StoredTrustRecoveryNotice, StoredVaultAccountBinding,
    StoredVaultBootstrapManifestState, StoredVaultDeviceBinding, StoredVaultMetadata,
    StoredVaultSessionCheckpoint, SurfaceBindingStore, SyncAuthorityStore, SyncKeyingStateStore,
    SyncOutboxNativeAuthoringOutcome, SyncOutboxPruneReport, SyncOutboxStore,
    SyncOutboxStreamState, TrustDependentOperationsRefusal, TrustPinProvenance, TrustPinStore,
    TrustPinStoreError, TrustPinWriteOutcome, TrustRecoveryNoticeStore, VaultAuthorityStore,
    VerifiedDeliveredInviteAcceptanceIntent, VerifiedInviteMembershipActiveObservation,
};

use super::SqlcipherLocalUpdateStore;

impl OpaqueUpdateStore for SqlcipherLocalUpdateStore {
    fn mark_opaque_update_alerts_members(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        client_mutation_id: &str,
        only_accounts: &[String],
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::sync::mark_opaque_update_alerts_members_in_connection(
            &self.connection,
            scope_id,
            stream_id,
            client_mutation_id,
            only_accounts,
        )
    }

    fn append_update(&mut self, update: NewOpaqueUpdate) -> Result<StoredOpaqueUpdate, StoreError> {
        measure_store_call!();
        append_update_to_connection(&mut self.connection, update)
    }

    fn commit_received_mls_opaque_update(
        &mut self,
        received: ReceivedMlsOpaqueUpdate,
    ) -> Result<ReceivedMlsApplicationOutcome, StoreError> {
        measure_store_call!();
        commit_received_mls_opaque_update_to_connection(&mut self.connection, received)
    }

    fn commit_received_mls_opaque_snapshot(
        &mut self,
        received: ReceivedMlsOpaqueUpdate,
    ) -> Result<ReceivedMlsApplicationOutcome, StoreError> {
        measure_store_call!();
        commit_received_mls_opaque_snapshot_to_connection(&mut self.connection, received)
    }

    fn commit_received_mls_application_without_effect(
        &mut self,
        state: crate::ReceivedMlsApplicationState,
    ) -> Result<ReceivedMlsApplicationOutcome, StoreError> {
        measure_store_call!();
        crate::commit_received_mls_application_without_effect_to_connection(
            &mut self.connection,
            state,
        )
    }

    fn append_idempotent_update(
        &mut self,
        update: NewOpaqueUpdate,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<IdempotentOpaqueUpdateAppend, StoreError> {
        measure_store_call!();
        append_idempotent_update_to_connection(&mut self.connection, update, client_mutation_id)
    }

    fn append_idempotent_ydoc_update(
        &mut self,
        update: NewOpaqueUpdate,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<IdempotentOpaqueUpdateAppend, StoreError> {
        measure_store_call!();
        crate::append_idempotent_ydoc_update_to_connection(
            &mut self.connection,
            update,
            client_mutation_id,
        )
    }

    fn replay_idempotent_update(
        &mut self,
        update: &NewOpaqueUpdate,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<Option<IdempotentOpaqueUpdateAppend>, StoreError> {
        measure_store_call!();
        replay_idempotent_update_from_connection(&mut self.connection, update, client_mutation_id)
    }

    fn load_idempotent_update(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<Option<StoredOpaqueUpdate>, StoreError> {
        measure_store_call!();
        crate::load_idempotent_update_from_connection(
            &mut self.connection,
            scope_id,
            stream_id,
            client_mutation_id,
        )
    }

    fn load_confirmed_local_updates(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Vec<StoredOpaqueUpdate>, StoreError> {
        measure_store_call!();
        crate::load_confirmed_local_updates_from_connection(
            &mut self.connection,
            scope_id,
            stream_id,
        )
    }

    fn compact_opaque_update_history(
        &mut self,
        compaction: OpaqueUpdateCompaction,
    ) -> Result<OpaqueUpdateCompactionReport, StoreError> {
        measure_store_call!();
        compact_opaque_update_history_to_connection(&mut self.connection, compaction)
    }

    fn refuse_local_document_growth_past_ceiling(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        update_bytes: &[u8],
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::sync::refuse_local_document_growth_past_ceiling_in_connection(
            &mut self.connection,
            &mut self.document_character_counts,
            scope_id,
            stream_id,
            update_bytes,
        )
    }

    fn append_update_and_sync_outbox_item(
        &mut self,
        update: NewOpaqueUpdate,
        outbox_item: NewSyncOutboxItem,
    ) -> Result<(StoredOpaqueUpdate, StoredSyncOutboxItem), StoreError> {
        measure_store_call!();
        append_update_and_sync_outbox_item_to_connection(&mut self.connection, update, outbox_item)
    }

    fn append_idempotent_update_and_sync_outbox_item(
        &mut self,
        update: NewOpaqueUpdate,
        outbox_item: NewSyncOutboxItem,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<(IdempotentOpaqueUpdateAppend, Option<StoredSyncOutboxItem>), StoreError> {
        measure_store_call!();
        append_idempotent_update_and_sync_outbox_item_to_connection(
            &mut self.connection,
            update,
            outbox_item,
            client_mutation_id,
        )
    }

    fn append_idempotent_document_update_and_sync_outbox_item(
        &mut self,
        update: NewOpaqueUpdate,
        outbox: crate::DocumentSaveOutbox,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<(IdempotentOpaqueUpdateAppend, Vec<StoredSyncOutboxItem>), StoreError> {
        measure_store_call!();
        append_idempotent_document_update_and_sync_outbox_item_to_connection(
            &mut self.connection,
            update,
            outbox,
            client_mutation_id,
        )
    }

    fn document_save_placement(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        logical_document_id: &str,
        lane_id: &str,
        author_device_id: &str,
        update_bytes: &[u8],
        merge_within_bytes: Option<usize>,
    ) -> Result<crate::DocumentSavePlacement, StoreError> {
        measure_store_call!();
        crate::document_save_placement_from_connection(
            &mut self.connection,
            scope_id,
            logical_document_id,
            lane_id,
            author_device_id,
            update_bytes,
            merge_within_bytes,
        )
    }

    fn head_sequence(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<u64>, StoreError> {
        measure_store_call!();
        crate::validate_locator(scope_id, stream_id)?;
        read_head_sequence(&self.connection, scope_id, stream_id)
    }

    fn load_composed_ydoc_state(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        held_version: Option<&str>,
    ) -> Result<crate::ComposedYdocState, StoreError> {
        measure_store_call!();
        crate::load_composed_ydoc_state_to_connection(
            &mut self.connection,
            scope_id,
            stream_id,
            held_version,
        )
    }

    fn replay_updates(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        after_sequence: Option<u64>,
        limit: Option<usize>,
    ) -> Result<Vec<StoredOpaqueUpdate>, StoreError> {
        measure_store_call!();
        replay_updates_from_connection(
            &mut self.connection,
            scope_id,
            stream_id,
            after_sequence,
            limit,
        )
    }

    fn load_opaque_update_shapes(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Vec<crate::OpaqueUpdateShape>, StoreError> {
        measure_store_call!();
        crate::validate_locator(scope_id, stream_id)?;
        crate::sync::load_opaque_update_shapes_from_connection(
            &self.connection,
            scope_id,
            stream_id,
        )
    }
}

impl SurfaceBindingStore for SqlcipherLocalUpdateStore {
    fn upsert_surface_binding(
        &mut self,
        binding: crate::NewSurfaceBinding,
    ) -> Result<StoredSurfaceBinding, StoreError> {
        measure_store_call!();
        upsert_surface_binding_to_connection(&mut self.connection, binding)
    }

    fn create_surface_binding_and_sync_outbox_item(
        &mut self,
        space_id: Option<&facets_sync::SpaceId>,
        binding: crate::NewSurfaceBinding,
        update: NewOpaqueUpdate,
        outbox_item: NewSyncOutboxItem,
    ) -> Result<
        (
            StoredSurfaceBinding,
            StoredOpaqueUpdate,
            StoredSyncOutboxItem,
        ),
        StoreError,
    > {
        measure_store_call!();
        create_surface_binding_and_sync_outbox_item_to_connection(
            &mut self.connection,
            space_id,
            binding,
            update,
            outbox_item,
        )
    }

    fn upsert_surface_binding_and_append_update(
        &mut self,
        space_id: Option<&facets_sync::SpaceId>,
        binding: crate::NewSurfaceBinding,
        update: NewOpaqueUpdate,
    ) -> Result<(StoredSurfaceBinding, StoredOpaqueUpdate), StoreError> {
        measure_store_call!();
        upsert_surface_binding_and_append_update_to_connection(
            &mut self.connection,
            space_id,
            binding,
            update,
        )
    }

    fn commit_received_mls_surface_binding_announcement(
        &mut self,
        space_id: Option<&facets_sync::SpaceId>,
        state: crate::ReceivedMlsApplicationState,
        source_project_id: &str,
        binding: crate::NewSurfaceBinding,
        update: NewOpaqueUpdate,
    ) -> Result<crate::ReceivedMlsApplicationOutcome, StoreError> {
        measure_store_call!();
        crate::commit_received_mls_surface_binding_announcement_to_connection(
            &mut self.connection,
            space_id,
            state,
            source_project_id,
            binding,
            update,
        )
    }

    fn delete_surface_binding_stream_and_append_update(
        &mut self,
        space_id: &facets_sync::SpaceId,
        binding: NewSurfaceBinding,
        update: NewOpaqueUpdate,
        outbox_item: NewSyncOutboxItem,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<StoredOpaqueUpdate, StoreError> {
        measure_store_call!();
        delete_surface_binding_stream_and_append_update_to_connection(
            &mut self.connection,
            space_id,
            binding,
            update,
            outbox_item,
            client_mutation_id,
        )
    }

    fn commit_received_mls_surface_binding_deletion(
        &mut self,
        space_id: Option<&facets_sync::SpaceId>,
        state: crate::ReceivedMlsApplicationState,
        binding: NewSurfaceBinding,
        update: NewOpaqueUpdate,
    ) -> Result<crate::ReceivedMlsApplicationOutcome, StoreError> {
        measure_store_call!();
        crate::commit_received_mls_surface_binding_deletion_to_connection(
            &mut self.connection,
            space_id,
            state,
            binding,
            update,
        )
    }

    #[cfg(any(test, feature = "test-support"))]
    fn finalize_surface_binding_deletion_for_test(
        &mut self,
        binding: NewSurfaceBinding,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        let transaction = self.connection.transaction()?;
        crate::apply_surface_binding_deletion_in_transaction(
            &transaction,
            &binding,
            facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncSpaceAuthorityChangeDeliveryReplayLanePageTowardRemovalCutoffAsyncCheckClock, prior_cause: None })?,
        )?;
        transaction.commit()?;
        Ok(())
    }

    fn is_deleted_surface_stream(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        is_deleted_surface_stream_in_connection(&self.connection, scope_id, stream_id)
    }

    fn load_deleted_surface_stream_by_binding_key(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        binding_key: &str,
    ) -> Result<Option<crate::StoredDeletedSurfaceStream>, StoreError> {
        measure_store_call!();
        load_deleted_surface_stream_by_binding_key_from_connection(
            &self.connection,
            scope_id,
            binding_key,
        )
    }

    fn load_surface_binding(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        binding_key: &str,
    ) -> Result<Option<StoredSurfaceBinding>, StoreError> {
        measure_store_call!();
        load_surface_binding_from_connection(&self.connection, scope_id, binding_key)
    }

    fn load_pending_removal_surface_binding(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        binding_key: &str,
    ) -> Result<Option<StoredSurfaceBinding>, StoreError> {
        measure_store_call!();
        load_pending_removal_surface_binding_from_connection(
            &self.connection,
            scope_id,
            binding_key,
        )
    }

    fn load_surface_binding_by_stream(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSurfaceBinding>, StoreError> {
        measure_store_call!();
        load_surface_binding_by_stream_from_connection(&self.connection, scope_id, stream_id)
    }

    fn list_surface_bindings(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        binding_key_prefix: &str,
    ) -> Result<Vec<StoredSurfaceBinding>, StoreError> {
        measure_store_call!();
        list_surface_bindings_from_connection(&self.connection, scope_id, binding_key_prefix)
    }

    fn authored_surface_binding_keys(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        binding_key_prefix: &str,
    ) -> Result<std::collections::BTreeSet<String>, StoreError> {
        measure_store_call!();
        crate::sync::authored_surface_binding_keys_from_connection(
            &self.connection,
            scope_id,
            binding_key_prefix,
        )
    }
}

impl TrustPinStore for SqlcipherLocalUpdateStore {
    fn local_trust_decisions(
        &mut self,
        owner_account_subject: &str,
    ) -> Result<crate::TrustDecisionsContents, StoreError> {
        measure_store_call!();
        Ok(
            crate::trust::trust_decisions::trust_decisions_from_pins_in_connection(
                &self.connection,
                owner_account_subject,
            )?
            .union(
                &crate::trust::trust_decisions::held_trust_decisions_in_connection(
                    &self.connection,
                )?,
            ),
        )
    }

    fn apply_trust_decisions(
        &mut self,
        owner_account_subject: &str,
        contents: &crate::TrustDecisionsContents,
    ) -> Result<(), TrustPinStoreError> {
        measure_store_call!();
        crate::trust::apply_trust_decisions_to_connection(
            &mut self.connection,
            owner_account_subject,
            contents,
        )
    }

    fn introduce_or_confirm_trust_pin(
        &mut self,
        pin: NewTrustPin,
    ) -> Result<TrustPinWriteOutcome, TrustPinStoreError> {
        measure_store_call!();
        #[cfg(feature = "test-support")]
        if self.test_fixture_trust_pin_writes_unavailable {
            return Err(StoreError::Sqlite(crate::SqliteFailure::Io, None).into());
        }
        introduce_or_confirm_trust_pin_to_connection(&mut self.connection, pin)
    }

    fn reapprove_quarantined_trust_pin(
        &mut self,
        pin: NewTrustPin,
    ) -> Result<StoredTrustPinEntry, TrustPinStoreError> {
        measure_store_call!();
        reapprove_quarantined_trust_pin_to_connection(&mut self.connection, pin)
    }

    fn record_manual_verification_trust_pin(
        &mut self,
        owner_account_subject: &str,
        subject_account_id: &str,
        entry_id: String,
        expected_active_entry_id: &str,
        expected_account_binding_public_key: &[u8],
        provenance: TrustPinProvenance,
    ) -> Result<StoredTrustPinEntry, TrustPinStoreError> {
        measure_store_call!();
        record_manual_verification_trust_pin_to_connection(
            &mut self.connection,
            owner_account_subject,
            subject_account_id,
            entry_id,
            expected_active_entry_id,
            expected_account_binding_public_key,
            provenance,
        )
    }

    fn load_active_trust_pin(
        &mut self,
        owner_account_subject: &str,
        subject_account_id: &str,
    ) -> Result<Option<StoredTrustPinEntry>, StoreError> {
        measure_store_call!();
        #[cfg(feature = "test-support")]
        if self.test_fixture_trust_pin_reads_unavailable {
            return Err(StoreError::Sqlite(crate::SqliteFailure::Io, None));
        }
        load_active_trust_pin_from_connection(
            &self.connection,
            owner_account_subject,
            subject_account_id,
        )
    }

    fn load_active_trust_pins_for_owner(
        &mut self,
        owner_account_subject: &str,
    ) -> Result<Vec<StoredTrustPinEntry>, StoreError> {
        measure_store_call!();
        load_active_trust_pins_for_owner_from_connection(&self.connection, owner_account_subject)
    }

    #[cfg(feature = "test-support")]
    fn test_fixture_make_trust_pin_reads_unavailable(&mut self) -> Result<(), StoreError> {
        measure_store_call!();
        self.test_fixture_trust_pin_reads_unavailable = true;
        Ok(())
    }

    #[cfg(feature = "test-support")]
    fn test_fixture_fail_trust_pin_writes(&mut self) -> Result<(), StoreError> {
        measure_store_call!();
        self.test_fixture_trust_pin_writes_unavailable = true;
        Ok(())
    }

    fn load_trust_pin_history(
        &mut self,
        owner_account_subject: &str,
        subject_account_id: &str,
    ) -> Result<Vec<StoredTrustPinEntry>, StoreError> {
        measure_store_call!();
        load_trust_pin_history_from_connection(
            &self.connection,
            owner_account_subject,
            subject_account_id,
        )
    }

    fn load_trust_pin_alarm_events(
        &mut self,
        owner_account_subject: &str,
        subject_account_id: &str,
    ) -> Result<Vec<StoredTrustPinAlarmEvent>, StoreError> {
        measure_store_call!();
        load_trust_pin_alarm_events_from_connection(
            &self.connection,
            owner_account_subject,
            subject_account_id,
        )
    }

    fn ensure_trust_dependent_operations_allowed(
        &mut self,
        owner_account_subject: &str,
        subject_account_id: &str,
    ) -> Result<(), TrustDependentOperationsRefusal> {
        measure_store_call!();
        #[cfg(feature = "test-support")]
        if self.test_fixture_trust_pin_reads_unavailable {
            return Err(TrustDependentOperationsRefusal::PinHistoryUnreadable(
                StoreError::Sqlite(crate::SqliteFailure::Io, None),
            ));
        }
        ensure_trust_dependent_operations_allowed_in_connection(
            &self.connection,
            owner_account_subject,
            subject_account_id,
        )
    }
}

impl TrustRecoveryNoticeStore for SqlcipherLocalUpdateStore {
    fn save_trust_recovery_notice(
        &mut self,
        notice: NewTrustRecoveryNotice,
    ) -> Result<StoredTrustRecoveryNotice, StoreError> {
        measure_store_call!();
        save_trust_recovery_notice_to_connection(&mut self.connection, notice)
    }

    fn load_trust_recovery_notices(
        &mut self,
        owner_account_subject: &str,
        subject_account_id: &str,
    ) -> Result<Vec<StoredTrustRecoveryNotice>, StoreError> {
        measure_store_call!();
        load_trust_recovery_notices_from_connection(
            &self.connection,
            owner_account_subject,
            subject_account_id,
        )
    }
}

impl ClerkKeyHistoryStore for SqlcipherLocalUpdateStore {
    fn append_direct_clerk_key_history_entry(
        &mut self,
        entry: NewClerkKeyHistoryEntry,
    ) -> Result<StoredClerkKeyHistoryEntry, StoreError> {
        measure_store_call!();
        append_direct_clerk_key_history_entry_to_connection(&mut self.connection, entry)
    }

    fn load_directly_trusted_clerk_key_history(
        &mut self,
        limit: usize,
    ) -> Result<Vec<NewClerkKeyHistoryEntry>, StoreError> {
        measure_store_call!();
        crate::trust::clerk_key_history_sql::load_directly_trusted_clerk_key_history_from_connection(
            &self.connection,
            limit,
        )
    }

    fn lookup_clerk_jwks_by_issuer_and_kid(
        &mut self,
        issuer_url: &str,
        kid: &str,
    ) -> Result<Vec<StoredClerkJwkFromHistory>, StoreError> {
        measure_store_call!();
        lookup_clerk_jwks_by_issuer_and_kid_from_connection(&self.connection, issuer_url, kid)
    }

    fn verify_clerk_jwks_snapshot_sha256(
        &mut self,
        entry_id: &str,
        presented_jwks_snapshot_sha256: &str,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        verify_clerk_jwks_snapshot_sha256_from_connection(
            &self.connection,
            entry_id,
            presented_jwks_snapshot_sha256,
        )
    }
}

impl SpaceProjectStructureStore for SqlcipherLocalUpdateStore {
    fn load_join_bundle_structure_source(
        &mut self,
        vault_id: &str,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<crate::DerivedStructureSnapshotPublicationSource>, StoreError> {
        measure_store_call!();
        load_join_bundle_structure_source_from_connection(&mut self.connection, vault_id, space_id)
    }

    fn load_installed_structure_snapshot(
        &mut self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<Option<crate::StructureSnapshotV2>, StoreError> {
        measure_store_call!();
        crate::load_installed_structure_snapshot_from_connection(&self.connection, scope_id)
    }

    fn load_structure_publication_fold(
        &mut self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<crate::StructurePublicationFold, StoreError> {
        measure_store_call!();
        crate::load_structure_publication_fold_from_connection(&mut self.connection, scope_id)
    }

    fn create_host_space_structure_with_authority_records(
        &mut self,
        authority: NewSpaceAuthorityRecord,
        member: NewSpaceMemberAuthorityRecord,
        device: NewSpaceDeviceAuthorityRecord,
        structure: NewHostSpaceStructureRecord,
        root_folder: NewFileFolderNode,
    ) -> Result<StoredHostSpaceStructureRecord, StoreError> {
        measure_store_call!();
        create_host_space_structure_with_authority_records_to_connection(
            &mut self.connection,
            authority,
            member,
            device,
            structure,
            root_folder,
        )
    }

    fn create_host_space_structure_with_authority_and_sync_records(
        &mut self,
        authority: NewSpaceAuthorityRecord,
        member: NewSpaceMemberAuthorityRecord,
        device: NewSpaceDeviceAuthorityRecord,
        structure: NewHostSpaceStructureRecord,
        root_folder: NewFileFolderNode,
        sync_keying_epoch: NewSyncKeyingEpoch,
        sync_authority: NewSyncAuthorityState,
    ) -> Result<StoredHostSpaceStructureRecord, StoreError> {
        measure_store_call!();
        create_host_space_structure_with_authority_and_sync_records_to_connection(
            &mut self.connection,
            authority,
            member,
            device,
            structure,
            root_folder,
            sync_keying_epoch,
            sync_authority,
        )
    }

    fn create_host_space_structure_with_authority_and_space_grant(
        &mut self,
        authority: NewSpaceAuthorityRecord,
        member: NewSpaceMemberAuthorityRecord,
        device: NewSpaceDeviceAuthorityRecord,
        structure: NewHostSpaceStructureRecord,
        root_folder: NewFileFolderNode,
        space_grant: NewSpaceGrantRecord,
        sync_keying_epoch: NewSyncKeyingEpoch,
        sync_authority: NewSyncAuthorityState,
        initial_control_outbox: NewSyncOutboxItem,
    ) -> Result<StoredHostSpaceStructureRecord, StoreError> {
        measure_store_call!();
        create_host_space_structure_with_authority_and_space_grant_to_connection(
            &mut self.connection,
            authority,
            member,
            device,
            structure,
            root_folder,
            space_grant,
            sync_keying_epoch,
            sync_authority,
            initial_control_outbox,
        )
    }

    fn upsert_host_space_structure_record(
        &mut self,
        record: NewHostSpaceStructureRecord,
    ) -> Result<StoredHostSpaceStructureRecord, StoreError> {
        measure_store_call!();
        upsert_host_space_structure_record_to_connection(&mut self.connection, record)
    }

    fn load_host_space_structure_record(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<StoredHostSpaceStructureRecord>, StoreError> {
        measure_store_call!();
        load_host_space_structure_record_from_connection(&self.connection, space_id)
    }

    fn list_visible_host_space_structure_records(
        &mut self,
    ) -> Result<Vec<StoredHostSpaceStructureRecord>, StoreError> {
        measure_store_call!();
        list_visible_host_space_structure_records_from_connection(&self.connection)
    }

    fn upsert_host_project_structure_record(
        &mut self,
        record: NewHostProjectStructureRecord,
    ) -> Result<StoredHostProjectStructureRecord, StoreError> {
        measure_store_call!();
        upsert_host_project_structure_record_to_connection(&mut self.connection, record)
    }

    fn upsert_host_project_structure_record_and_sync_outbox_item(
        &mut self,
        record: NewHostProjectStructureRecord,
        update: NewOpaqueUpdate,
        outbox_item: NewSyncOutboxItem,
    ) -> Result<
        (
            StoredHostProjectStructureRecord,
            StoredOpaqueUpdate,
            StoredSyncOutboxItem,
        ),
        StoreError,
    > {
        measure_store_call!();
        upsert_host_project_structure_record_and_sync_outbox_item_to_connection(
            &mut self.connection,
            record,
            update,
            outbox_item,
        )
    }

    fn upsert_host_space_project_structure_records_and_append_update(
        &mut self,
        parent_structure: NewHostSpaceStructureRecord,
        child_structure: NewHostProjectStructureRecord,
        update: NewOpaqueUpdate,
    ) -> Result<
        (
            StoredHostSpaceStructureRecord,
            StoredHostProjectStructureRecord,
            StoredOpaqueUpdate,
        ),
        StoreError,
    > {
        measure_store_call!();
        upsert_host_space_project_structure_records_and_append_update_to_connection(
            &mut self.connection,
            parent_structure,
            child_structure,
            update,
        )
    }

    fn commit_received_mls_space_project_structure_records(
        &mut self,
        state: crate::ReceivedMlsApplicationState,
        parent_structure: NewHostSpaceStructureRecord,
        child_structure: NewHostProjectStructureRecord,
        update: NewOpaqueUpdate,
    ) -> Result<crate::ReceivedMlsApplicationOutcome, StoreError> {
        measure_store_call!();
        crate::commit_received_mls_space_project_structure_records_to_connection(
            &mut self.connection,
            state,
            parent_structure,
            child_structure,
            update,
        )
    }

    fn install_join_bundle_structure(
        &mut self,
        install: crate::JoinBundleStructureInstall,
    ) -> Result<crate::DocumentJoinBundleInstallOutcome, StoreError> {
        measure_store_call!();
        crate::install_join_bundle_structure_to_connection(&mut self.connection, install)
    }

    fn load_host_project_structure_record(
        &mut self,
        project_id: &str,
    ) -> Result<Option<StoredHostProjectStructureRecord>, StoreError> {
        measure_store_call!();
        load_host_project_structure_record_from_connection(&self.connection, project_id)
    }

    fn list_host_project_structure_records(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<StoredHostProjectStructureRecord>, StoreError> {
        measure_store_call!();
        list_host_project_structure_records_from_connection(&self.connection, space_id)
    }

    fn reorder_host_project_structure_records(
        &mut self,
        space_id: &facets_sync::SpaceId,
        ordered_project_ids: &[String],
    ) -> Result<Vec<StoredHostProjectStructureRecord>, StoreError> {
        measure_store_call!();
        reorder_host_project_structure_records_to_connection(
            &mut self.connection,
            space_id,
            ordered_project_ids,
        )
    }

    fn list_capture_spaces_most_recent_first(&mut self) -> Result<Vec<String>, StoreError> {
        measure_store_call!();
        list_capture_spaces_most_recent_first_from_connection(&self.connection)
    }

    fn record_capture_into_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        record_capture_into_space_to_connection(&mut self.connection, space_id)
    }
}

impl LocalDeviceAuthorityStore for SqlcipherLocalUpdateStore {
    fn save_local_device_identity_certificate_record(
        &mut self,
        record: NewLocalDeviceIdentityCertificateRecord,
    ) -> Result<StoredLocalDeviceIdentityCertificateRecord, StoreError> {
        measure_store_call!();
        save_local_device_identity_certificate_record_to_connection(&mut self.connection, record)
    }

    fn load_local_device_identity_certificate_record(
        &mut self,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
    ) -> Result<Option<StoredLocalDeviceIdentityCertificateRecord>, StoreError> {
        measure_store_call!();
        load_local_device_identity_certificate_record_from_connection(
            &self.connection,
            account_subject,
            device_id,
            device_binding_id,
        )
    }

    fn load_account_authority_generation(
        &mut self,
        account_subject: &str,
    ) -> Result<u64, StoreError> {
        measure_store_call!();
        load_account_authority_generation_from_connection(&self.connection, account_subject)
    }

    fn bump_account_authority_generation(
        &mut self,
        account_subject: &str,
    ) -> Result<u64, StoreError> {
        measure_store_call!();
        bump_account_authority_generation_in_connection(&self.connection, account_subject)
    }

    fn save_account_authority_binding_public_key(
        &mut self,
        account_subject: &str,
        account_binding_public_key: Vec<u8>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        save_account_authority_binding_public_key_to_connection(
            &self.connection,
            account_subject,
            account_binding_public_key,
        )
    }

    fn align_account_authority_to_pinned_generation(
        &mut self,
        account_subject: &str,
        account_binding_public_key: Vec<u8>,
        pinned_authority_generation: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        align_account_authority_to_pinned_generation_in_connection(
            &mut self.connection,
            account_subject,
            account_binding_public_key,
            pinned_authority_generation,
        )
    }

    fn load_account_authority_binding_public_key(
        &mut self,
        account_subject: &str,
    ) -> Result<Option<Vec<u8>>, StoreError> {
        measure_store_call!();
        load_account_authority_binding_public_key_from_connection(&self.connection, account_subject)
    }
}

impl SyncOutboxStore for SqlcipherLocalUpdateStore {
    fn owed_push_wakes(
        &mut self,
        own_account_subject: &str,
    ) -> Result<Option<crate::OwedPushWakes>, StoreError> {
        measure_store_call!();
        crate::sync::owed_push_wakes_from_connection(&self.connection, own_account_subject)
    }

    fn clear_owed_push_wakes(&mut self, through_owed_id: u64) -> Result<(), StoreError> {
        measure_store_call!();
        crate::sync::clear_owed_push_wakes_in_connection(&self.connection, through_owed_id)
    }

    fn load_document_route_cursor(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
    ) -> Result<Option<crate::DocumentRouteCursor>, StoreError> {
        measure_store_call!();
        load_document_route_cursor_from_connection(&self.connection, scope_id, lane_id)
    }

    fn document_lane_holds_whole_group_before_epoch(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        epoch: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::sync::document_lane_holds_whole_group_before_epoch_from_connection(
            &self.connection,
            scope_id,
            lane_id,
            epoch,
        )
    }

    fn own_publications_fill_relay_range(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        after_relay_sequence: u64,
        through_relay_sequence: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::sync::own_publications_fill_relay_range_from_connection(
            &self.connection,
            scope_id,
            lane_id,
            after_relay_sequence,
            through_relay_sequence,
        )
    }

    fn own_native_publication_confirmed(
        &mut self,
        publication: &crate::OwnNativePublication<'_>,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::sync::own_native_publication_confirmed_from_connection(&self.connection, publication)
    }

    fn load_document_route_resume_sequence(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
    ) -> Result<Option<u64>, StoreError> {
        measure_store_call!();
        crate::load_document_route_resume_sequence_from_connection(
            &self.connection,
            scope_id,
            lane_id,
        )
    }

    fn load_complete_document_route_part_groups(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
    ) -> Result<Vec<crate::DocumentRoutePartGroup>, StoreError> {
        measure_store_call!();
        crate::load_complete_document_route_part_groups_from_connection(
            &self.connection,
            scope_id,
            lane_id,
        )
    }

    fn commit_document_route_receipt(
        &mut self,
        receipt: crate::DocumentRouteReceipt,
    ) -> Result<crate::DocumentRouteReceiptCommitOutcome, StoreError> {
        measure_store_call!();
        commit_document_route_receipt_to_connection(&mut self.connection, receipt)
    }

    fn commit_unverified_document_route_refusal(
        &mut self,
        receipt: crate::DocumentRouteReceipt,
    ) -> Result<crate::DocumentRouteReceiptCommitOutcome, StoreError> {
        measure_store_call!();
        commit_unverified_document_route_refusal_to_connection(&mut self.connection, receipt)
    }

    fn commit_received_document_route_body(
        &mut self,
        body: crate::ReceivedDocumentRouteBody,
    ) -> Result<crate::ReceivedDocumentRouteOutcome, StoreError> {
        measure_store_call!();
        commit_received_document_route_body_to_connection(&mut self.connection, body)
    }

    fn settle_document_route_multipart_for_arrival(
        &mut self,
        settlement: crate::DocumentRouteMultipartSettlement,
    ) -> Result<crate::DocumentRouteMultipartSettlementOutcome, StoreError> {
        measure_store_call!();
        settle_document_route_multipart_for_arrival_to_connection(&mut self.connection, settlement)
    }

    fn append_sync_outbox_item(
        &mut self,
        item: NewSyncOutboxItem,
    ) -> Result<StoredSyncOutboxItem, StoreError> {
        measure_store_call!();
        append_sync_outbox_item_to_connection(&mut self.connection, item)
    }

    fn load_sync_outbox_stream_state(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<SyncOutboxStreamState, StoreError> {
        measure_store_call!();
        load_sync_outbox_stream_state_from_connection(&self.connection, scope_id, stream_id)
    }

    fn next_document_lane_sequence(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        author_device_id: &str,
    ) -> Result<u64, StoreError> {
        measure_store_call!();
        next_document_lane_sequence_from_connection(
            &self.connection,
            scope_id,
            lane_id,
            author_device_id,
        )
    }

    fn next_native_lane_sequence(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        epoch: u64,
        author_device_id: &str,
    ) -> Result<u64, StoreError> {
        measure_store_call!();
        next_native_lane_sequence_from_connection(
            &self.connection,
            scope_id,
            lane_id,
            epoch,
            author_device_id,
        )
    }

    fn load_sync_lane_sender_state(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        protection_profile: facets_sync::SyncProtectionProfile,
        generation_epoch: u64,
        author_device_id: &str,
    ) -> Result<Option<crate::SyncLaneSenderState>, StoreError> {
        measure_store_call!();
        load_sync_lane_sender_state_from_connection(
            &self.connection,
            scope_id,
            lane_id,
            protection_profile,
            generation_epoch,
            author_device_id,
        )
    }

    fn load_native_receive_frontier(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        epoch: u64,
        author_device_id: &str,
    ) -> Result<Option<crate::NativeReceiveFrontier>, StoreError> {
        measure_store_call!();
        load_native_receive_frontier_from_connection(
            &self.connection,
            scope_id,
            lane_id,
            epoch,
            author_device_id,
        )
    }

    fn list_native_receive_lane_frontiers(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        epoch: u64,
    ) -> Result<Vec<crate::NativeReceiveFrontier>, StoreError> {
        measure_store_call!();
        list_native_receive_lane_frontiers_from_connection(
            &self.connection,
            scope_id,
            lane_id,
            epoch,
        )
    }

    fn record_authenticated_native_lane_observations(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        epoch: u64,
        observations: &[(String, u64)],
    ) -> Result<(), StoreError> {
        measure_store_call!();
        record_authenticated_native_lane_observations_to_connection(
            &mut self.connection,
            scope_id,
            lane_id,
            epoch,
            observations,
        )
    }

    fn load_native_receive_receipt(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        epoch: u64,
        author_device_id: &str,
        lane_sequence: u64,
    ) -> Result<Option<crate::NativeReceiveReceipt>, StoreError> {
        measure_store_call!();
        load_native_receive_receipt_from_connection(
            &self.connection,
            scope_id,
            lane_id,
            epoch,
            author_device_id,
            lane_sequence,
        )
    }

    #[cfg(any(test, feature = "test-support"))]
    fn seed_native_lane_join_position_for_test(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        relay_sequence: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        let transaction = self.connection.transaction()?;
        crate::pin_native_lane_join_position_in_transaction(
            &transaction,
            scope_id,
            lane_id,
            relay_sequence,
        )?;
        transaction.commit()?;
        Ok(())
    }

    fn load_native_receive_epoch_at(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        relay_sequence: u64,
    ) -> Result<Option<u64>, StoreError> {
        measure_store_call!();
        crate::load_native_receive_epoch_at_from_connection(
            &self.connection,
            scope_id,
            lane_id,
            relay_sequence,
        )
    }

    fn max_native_lane_durable_evidence_relay_sequence(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
    ) -> Result<Option<u64>, StoreError> {
        measure_store_call!();
        max_native_lane_durable_evidence_relay_sequence_from_connection(
            &self.connection,
            scope_id,
            lane_id,
        )
    }

    fn cross_relay_history_gone_before_removal_cutoff(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        through_relay_sequence: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        if lane_id.starts_with(facets_sync::SPACE_DOCUMENT_LANE_STREAM_PREFIX) {
            crate::sync::cross_document_route_history_gone_before_removal_cutoff_to_connection(
                &mut self.connection,
                scope_id,
                lane_id,
                through_relay_sequence,
            )
        } else {
            crate::sync::raise_native_accepted_cursor_past_removed_history_to_connection(
                &mut self.connection,
                scope_id,
                lane_id,
                through_relay_sequence,
            )
        }
    }

    fn commit_exact_native_receive_cursor(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        authority_epoch: u64,
        message_epoch: u64,
        author_device_id: &str,
        lane_sequence: u64,
        relay_sequence: u64,
        body_identity: &str,
        safe_cursor_sequence: Option<u64>,
    ) -> Result<crate::NativeSettlementProgress, StoreError> {
        measure_store_call!();
        commit_exact_native_receive_cursor_to_connection(
            &mut self.connection,
            scope_id,
            lane_id,
            authority_epoch,
            message_epoch,
            author_device_id,
            lane_sequence,
            relay_sequence,
            body_identity,
            safe_cursor_sequence,
        )
    }

    fn commit_refused_native_receive_receipt(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        authority_epoch: u64,
        message_epoch: u64,
        author_device_id: &str,
        lane_sequence: u64,
        relay_sequence: u64,
        body_identity: &str,
        safe_cursor_sequence: Option<u64>,
    ) -> Result<crate::NativeSettlementProgress, StoreError> {
        measure_store_call!();
        crate::commit_refused_native_receive_receipt_to_connection(
            &mut self.connection,
            scope_id,
            lane_id,
            authority_epoch,
            message_epoch,
            author_device_id,
            lane_sequence,
            relay_sequence,
            body_identity,
            safe_cursor_sequence,
        )
    }

    #[cfg(any(test, feature = "test-support"))]
    fn list_published_sync_outbox_items_for_epoch_for_test(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        epoch: u64,
    ) -> Result<Vec<StoredSyncOutboxItem>, StoreError> {
        measure_store_call!();
        crate::list_published_sync_outbox_items_for_epoch_for_test_from_connection(
            &self.connection,
            scope_id,
            stream_id,
            epoch,
        )
    }

    fn load_native_local_update_publication(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        local_update_sequence: u64,
    ) -> Result<Option<crate::SyncOutboxLocalUpdatePublication>, StoreError> {
        measure_store_call!();
        crate::load_native_local_update_publication_from_connection(
            &self.connection,
            scope_id,
            stream_id,
            local_update_sequence,
        )
    }

    fn claim_next_sync_outbox_item_for_owner(
        &mut self,
        now_unix_ms: u64,
        claim_owner_id: &str,
    ) -> Result<Option<StoredSyncOutboxItem>, StoreError> {
        measure_store_call!();
        claim_next_sync_outbox_item_for_owner_from_connection(
            &mut self.connection,
            now_unix_ms,
            claim_owner_id,
        )
    }

    fn claim_next_sync_outbox_item_for_owner_and_stream(
        &mut self,
        now_unix_ms: u64,
        claim_owner_id: &str,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSyncOutboxItem>, StoreError> {
        measure_store_call!();
        claim_next_sync_outbox_item_for_owner_and_stream_from_connection(
            &mut self.connection,
            now_unix_ms,
            claim_owner_id,
            scope_id,
            stream_id,
        )
    }

    fn claim_membership_control_prerequisite(
        &mut self,
        now_unix_ms: u64,
        claim_owner_id: &str,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSyncOutboxItem>, StoreError> {
        measure_store_call!();
        crate::claim_membership_control_prerequisite_from_connection(
            &mut self.connection,
            now_unix_ms,
            claim_owner_id,
            scope_id,
            stream_id,
        )
    }

    fn claim_document_sync_outbox_item_for_owner(
        &mut self,
        now_unix_ms: u64,
        claim_owner_id: &str,
        outbox_id: u64,
    ) -> Result<Option<StoredSyncOutboxItem>, StoreError> {
        measure_store_call!();
        claim_document_sync_outbox_item_for_owner_from_connection(
            &mut self.connection,
            now_unix_ms,
            claim_owner_id,
            outbox_id,
        )
    }

    fn reset_sync_outbox_claims_for_owner(
        &mut self,
        claim_owner_id: &str,
        now_unix_ms: u64,
    ) -> Result<u64, StoreError> {
        measure_store_call!();
        reset_sync_outbox_claims_for_owner_in_connection(
            &mut self.connection,
            claim_owner_id,
            now_unix_ms,
        )
    }

    fn release_sync_outbox_claim(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        wait_kind: Option<&str>,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        release_sync_outbox_claim_in_connection(
            &mut self.connection,
            outbox_id,
            claim_owner_id,
            wait_kind,
            now_unix_ms,
        )
    }

    fn requeue_claimed_sync_outbox_update_for_reauthor(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        rebound_epoch: u64,
        reseal: crate::SyncOutboxReseal,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        requeue_claimed_sync_outbox_update_for_reauthor_in_connection(
            &mut self.connection,
            outbox_id,
            claim_owner_id,
            rebound_epoch,
            reseal,
            now_unix_ms,
        )
    }

    fn prepare_sync_outbox_transmission(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        sent_retry: bool,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        prepare_sync_outbox_transmission_in_connection(
            &mut self.connection,
            outbox_id,
            claim_owner_id,
            sent_retry,
            now_unix_ms,
        )
    }

    fn mark_sync_outbox_published_with_relay_receipt(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        expected_epoch: u64,
        relay_sequence: u64,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        mark_sync_outbox_published_with_relay_receipt_in_connection(
            &mut self.connection,
            outbox_id,
            claim_owner_id,
            scope_id,
            stream_id,
            expected_epoch,
            relay_sequence,
            now_unix_ms,
        )
    }

    fn envelope_published_locally(
        &mut self,
        envelope: &facets_sync::SyncEnvelope,
        relay_sequence: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        envelope_published_locally_in_connection(&self.connection, envelope, relay_sequence)
    }

    fn commit_replayed_published_envelope_receipt(
        &mut self,
        envelope: &facets_sync::SyncEnvelope,
        relay_sequence: u64,
        accepted_authority_epoch: u64,
        native_receive: Option<&crate::NativeReceiveCoordinates>,
        now_unix_ms: u64,
    ) -> Result<PublishedEnvelopeReplayReceiptOutcome, StoreError> {
        measure_store_call!();
        commit_replayed_published_envelope_receipt_in_connection(
            &mut self.connection,
            envelope,
            relay_sequence,
            accepted_authority_epoch,
            native_receive,
            now_unix_ms,
        )
    }

    fn commit_replayed_published_document_lane_receipt(
        &mut self,
        envelope: &facets_sync::SyncEnvelope,
        relay_sequence: u64,
        accepted_history_generation: &str,
        now_unix_ms: u64,
    ) -> Result<crate::ReplayedDocumentLanePublicationOutcome, StoreError> {
        measure_store_call!();
        crate::commit_replayed_published_document_lane_receipt_in_connection(
            &mut self.connection,
            envelope,
            relay_sequence,
            accepted_history_generation,
            now_unix_ms,
        )
    }

    fn mark_sync_outbox_waiting(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        next_retry_unix_ms: Option<u64>,
        wait_kind: Option<&str>,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::mark_sync_outbox_waiting_in_connection(
            &mut self.connection,
            outbox_id,
            claim_owner_id,
            next_retry_unix_ms,
            wait_kind,
            now_unix_ms,
        )
    }

    fn wake_sent_sync_outbox_rows_awaiting_lane_read_through(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::wake_sent_sync_outbox_rows_awaiting_lane_read_through_in_connection(
            &mut self.connection,
            scope_id,
            stream_id,
            now_unix_ms,
        )
    }

    fn refuse_claimed_sync_outbox_for_lost_publish(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        next_retry_unix_ms: u64,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::refuse_claimed_sync_outbox_for_lost_publish_in_connection(
            &mut self.connection,
            outbox_id,
            claim_owner_id,
            false,
            next_retry_unix_ms,
            now_unix_ms,
        )
    }

    fn retract_claimed_sent_sync_outbox_row_that_never_landed(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        next_retry_unix_ms: u64,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::refuse_claimed_sync_outbox_for_lost_publish_in_connection(
            &mut self.connection,
            outbox_id,
            claim_owner_id,
            true,
            next_retry_unix_ms,
            now_unix_ms,
        )
    }

    fn list_sync_outbox_space_waits(
        &mut self,
    ) -> Result<Vec<crate::SyncOutboxSpaceWait>, StoreError> {
        measure_store_call!();
        crate::list_sync_outbox_space_waits_from_connection(&self.connection)
    }

    fn space_membership_change_holds_sends(
        &mut self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::space_membership_change_holds_sends_in_connection(&self.connection, scope_id)
    }

    fn commit_claimed_sync_outbox_native_message(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        now_unix_ms: u64,
        expected_epoch: facets_crypto::OpenMlsPersistedEpoch,
        updated_epoch: facets_crypto::OpenMlsPersistedEpoch,
        envelope: facets_sync::SyncEnvelope,
    ) -> Result<SyncOutboxNativeAuthoringOutcome, StoreError> {
        measure_store_call!();
        commit_claimed_sync_outbox_native_message_in_connection(
            &mut self.connection,
            outbox_id,
            claim_owner_id,
            now_unix_ms,
            expected_epoch,
            updated_epoch,
            envelope,
        )
    }

    fn commit_claimed_sync_outbox_document_message(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        now_unix_ms: u64,
        envelope: facets_sync::SyncEnvelope,
    ) -> Result<crate::SyncOutboxDocumentAuthoringOutcome, StoreError> {
        measure_store_call!();
        commit_claimed_sync_outbox_document_message_in_connection(
            &mut self.connection,
            outbox_id,
            claim_owner_id,
            now_unix_ms,
            envelope,
        )
    }

    fn prune_settled_sync_outbox_rows(
        &mut self,
        now_unix_ms: u64,
        batch_size: u64,
    ) -> Result<SyncOutboxPruneReport, StoreError> {
        measure_store_call!();
        prune_settled_sync_outbox_rows_from_connection(
            &mut self.connection,
            now_unix_ms,
            batch_size,
        )
    }
}

impl MembershipLifecycleStore for SqlcipherLocalUpdateStore {
    fn next_scope_closed_notice(
        &mut self,
        owner_account_id: &str,
    ) -> Result<Option<crate::StoredScopeClosedNotice>, StoreError> {
        measure_store_call!();
        crate::next_scope_closed_notice_from_connection(&self.connection, owner_account_id)
    }
    fn next_due_scope_closed_notice(
        &mut self,
        owner_account_id: &str,
        now_unix_ms: u64,
    ) -> Result<Option<crate::StoredScopeClosedNotice>, StoreError> {
        measure_store_call!();
        crate::next_due_scope_closed_notice_from_connection(
            &self.connection,
            owner_account_id,
            now_unix_ms,
        )
    }
    fn store_scope_closed_notice(
        &mut self,
        owner_account_id: &str,
        space_id: &facets_sync::SpaceId,
        bytes: &[u8],
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::store_scope_closed_notice_to_connection(
            &self.connection,
            owner_account_id,
            space_id,
            bytes,
        )
    }
    fn settle_scope_closed_notice(
        &mut self,
        space_id: &facets_sync::SpaceId,
        bytes: &[u8],
        settlement: crate::ScopeClosedNoticeSettlement,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::settle_scope_closed_notice_to_connection(
            &self.connection,
            space_id,
            bytes,
            settlement,
        )
    }

    fn mark_local_removal_pending(
        &mut self,
        transition: LocalRemovalPendingTransition,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        mark_local_removal_pending_to_connection(&mut self.connection, transition)
    }

    fn apply_local_self_removal(
        &mut self,
        transition: LocalSelfRemovalTransition,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        apply_local_self_removal_to_connection(&mut self.connection, transition)
    }

    fn apply_local_space_closure(
        &mut self,
        transition: crate::LocalSpaceClosureTransition,
    ) -> Result<crate::SpaceClosureOutcome, StoreError> {
        measure_store_call!();
        crate::apply_local_space_closure_to_connection(&mut self.connection, transition)
    }

    fn record_received_space_closure(
        &mut self,
        transition: LocalSelfRemovalTransition,
        stream_id: &str,
        evidence: StoredSyncMlsProcessedCommitEvidence,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::record_received_space_closure_to_connection(
            &mut self.connection,
            transition,
            stream_id,
            evidence,
        )
    }

    fn prepare_fresh_rejoin_admission(
        &mut self,
        preparation: FreshRejoinAdmissionPreparation,
    ) -> Result<crate::FreshRejoinAdmissionPreparationOutcome, StoreError> {
        measure_store_call!();
        prepare_fresh_rejoin_admission_to_connection(&mut self.connection, preparation)
    }
}

#[cfg(any(test, feature = "test-support"))]
impl crate::SpaceCapabilityTestStore for SqlcipherLocalUpdateStore {
    fn test_fixture_forget_space_member_projection(
        &mut self,
        space_id: &facets_sync::SpaceId,
        participant_id: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::spaces::forget_space_member_projection_to_connection(
            &mut self.connection,
            space_id,
            participant_id,
        )
    }

    fn test_fixture_total_changes(&mut self) -> Result<u64, StoreError> {
        Ok(self.connection.total_changes())
    }
}

#[cfg(any(test, feature = "test-support"))]
impl crate::SpaceMembershipReconciliationTestStore for SqlcipherLocalUpdateStore {
    fn test_fixture_discard_unpublishable_space_work(
        &mut self,
        space_id: &facets_sync::SpaceId,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let groups =
            crate::unpublished_logical_update_groups_in_transaction(&transaction, scope_id, false)?;
        crate::discard_unpublishable_space_work_in_transaction(
            &transaction,
            space_id,
            scope_id,
            &groups,
        )?;
        transaction.commit()?;
        Ok(())
    }

    fn test_fixture_insert_space_membership_reconciliation_job(
        &mut self,
        job: crate::NewSpaceMembershipReconciliationJob,
    ) -> Result<StoredSpaceMembershipReconciliationJob, StoreError> {
        measure_store_call!();
        crate::insert_space_membership_reconciliation_job_in_connection(&self.connection, job)
    }

    fn test_fixture_duplicate_sync_outbox_control_for_epoch(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        epoch: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        let changed = self.connection.execute(
            "INSERT INTO sync_outbox
               (scope_id, stream_id, epoch, lane_sequence, envelope_kind,
                protection_profile, protected_body, relay_signed_header_json,
                author_device_id, status, attempt_count, created_at_unix_ms,
                updated_at_unix_ms)
             SELECT scope_id, stream_id, epoch, lane_sequence + 100, envelope_kind,
                    protection_profile, protected_body, relay_signed_header_json,
                    author_device_id, 'waiting', 0, created_at_unix_ms,
                    updated_at_unix_ms
             FROM sync_outbox
             WHERE scope_id = ?1
               AND stream_id = ?2
               AND epoch = ?3
               AND envelope_kind = 'control'
             ORDER BY id
             LIMIT 1",
            rusqlite::params![
                scope_id.as_str(),
                stream_id,
                i64::try_from(epoch).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentLaneReceiveSqlRefuseAuthorPendingPartGroupsInTransactionWriteEpoch, prior_cause: None })?
            ],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        Ok(())
    }
}

impl SpaceMembershipReconciliationStore for SqlcipherLocalUpdateStore {
    fn local_publish_denied(
        &mut self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::local_publish_denied_in_connection(&self.connection, scope_id)
    }

    fn stage_space_membership_reconciliation_intent(
        &mut self,
        job: crate::NewSpaceMembershipReconciliationJob,
        mutation: Option<crate::NewShellMutationLedgerEntry>,
    ) -> Result<StoredSpaceMembershipReconciliationJob, StoreError> {
        measure_store_call!();
        crate::stage_space_membership_reconciliation_intent_in_connection(
            &mut self.connection,
            job,
            mutation,
        )
    }

    fn stage_space_membership_epoch_transition_candidate(
        &mut self,
        transition: SpaceMembershipEpochTransition,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        stage_space_membership_epoch_transition_candidate_to_connection(
            &mut self.connection,
            transition,
        )
    }

    fn another_membership_change_holds_space_epoch(
        &mut self,
        space_id: &facets_sync::SpaceId,
        client_mutation_id: &str,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        another_membership_change_holds_space_epoch_in_connection(
            &self.connection,
            space_id,
            client_mutation_id,
        )
    }

    fn load_space_membership_epoch_transition_candidate(
        &mut self,
        job_id: &str,
    ) -> Result<Option<SpaceMembershipEpochTransition>, StoreError> {
        measure_store_call!();
        load_space_membership_epoch_transition_candidate_from_connection(&self.connection, job_id)
    }

    fn load_retained_authored_membership_commits(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<crate::RetainedAuthoredMembershipCommit>, StoreError> {
        measure_store_call!();
        crate::load_retained_authored_membership_commits_from_connection(&self.connection, space_id)
    }

    fn staged_space_membership_commit_is_held(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        epoch: u64,
        commit_bytes: &[u8],
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        staged_space_membership_commit_is_held_in_connection(
            &self.connection,
            scope_id,
            epoch,
            commit_bytes,
        )
    }

    fn refresh_space_membership_removal_manifest(
        &mut self,
        job_id: &str,
        removal_manifest_bytes: Vec<u8>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        refresh_space_membership_removal_manifest_in_connection(
            &mut self.connection,
            job_id,
            removal_manifest_bytes,
        )
    }

    fn promote_space_membership_epoch_transition_candidate(
        &mut self,
        job_id: &str,
        control_relay_sequence: u64,
    ) -> Result<StoredSyncEpochTransition, StoreError> {
        measure_store_call!();
        promote_space_membership_epoch_transition_candidate_to_connection(
            &mut self.connection,
            job_id,
            control_relay_sequence,
        )
    }

    fn start_space_membership_job_send(
        &mut self,
        job_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::sync::start_space_membership_job_send_to_connection(
            &mut self.connection,
            job_id,
            now_unix_ms,
        )
    }

    fn space_membership_job_send_started(&mut self, job_id: &str) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::sync::space_membership_job_send_started_from_connection(&self.connection, job_id)
    }

    fn terminalize_space_membership_epoch_transition_candidate(
        &mut self,
        job_id: &str,
        failure: SpaceMembershipReconciliationFailure,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        terminalize_space_membership_epoch_transition_candidate_to_connection(
            &mut self.connection,
            job_id,
            failure,
        )
    }

    fn reset_queued_membership_intent_after_epoch_conflict(
        &mut self,
        job_id: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::reset_queued_membership_intent_after_epoch_conflict_to_connection(
            &mut self.connection,
            job_id,
        )
    }

    fn reset_expired_space_admission_candidate(
        &mut self,
        job_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::reset_expired_space_admission_candidate_to_connection(
            &mut self.connection,
            job_id,
            now_unix_ms,
        )
    }

    fn claim_next_space_membership_reconciliation_job(
        &mut self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Option<StoredSpaceMembershipReconciliationJob>, StoreError> {
        measure_store_call!();
        claim_next_space_membership_reconciliation_job_from_connection(
            &mut self.connection,
            space_id,
            now_unix_ms,
        )
    }

    fn mark_space_membership_reconciliation_accepted(
        &mut self,
        job_id: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        mark_space_membership_reconciliation_accepted_in_connection(&mut self.connection, job_id)
    }

    fn mark_space_membership_reconciliation_retryable_failure(
        &mut self,
        job_id: &str,
        failure: SpaceMembershipReconciliationFailure,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        mark_space_membership_reconciliation_failure_in_connection(
            &mut self.connection,
            job_id,
            failure,
            SpaceMembershipReconciliationStatus::FailedRetryable,
            None,
        )
    }

    fn mark_space_membership_reconciliation_waiting(
        &mut self,
        job_id: &str,
        error_class: &str,
        wait_kind: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        mark_space_membership_reconciliation_failure_in_connection(
            &mut self.connection,
            job_id,
            SpaceMembershipReconciliationFailure {
                error_class: error_class.to_string(),
                next_retry_unix_ms: None,
            },
            SpaceMembershipReconciliationStatus::Pending,
            Some(wait_kind),
        )
    }

    fn mark_space_membership_reconciliation_terminal_failure(
        &mut self,
        job_id: &str,
        failure: SpaceMembershipReconciliationFailure,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        mark_space_membership_reconciliation_failure_in_connection(
            &mut self.connection,
            job_id,
            failure,
            SpaceMembershipReconciliationStatus::FailedTerminal,
            None,
        )
    }

    fn list_space_membership_reconciliation_jobs(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<StoredSpaceMembershipReconciliationJob>, StoreError> {
        measure_store_call!();
        list_space_membership_reconciliation_jobs_from_connection(&self.connection, space_id)
    }

    fn upsert_space_membership_relay_roster_projection(
        &mut self,
        projection: NewSpaceMembershipRelayRosterProjection,
    ) -> Result<StoredSpaceMembershipRelayRosterProjection, StoreError> {
        measure_store_call!();
        upsert_space_membership_relay_roster_projection_to_connection(
            &mut self.connection,
            projection,
        )
    }

    fn load_space_membership_relay_roster_projection(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<StoredSpaceMembershipRelayRosterProjection>, StoreError> {
        measure_store_call!();
        load_space_membership_relay_roster_projection_from_connection(
            &mut self.connection,
            space_id,
        )
    }
}

impl SyncKeyingStateStore for SqlcipherLocalUpdateStore {
    fn save_sync_mls_group_epoch(
        &mut self,
        group: NewSyncMlsGroupEpoch,
    ) -> Result<StoredSyncMlsGroupEpoch, StoreError> {
        measure_store_call!();
        save_sync_mls_group_epoch_to_connection(&mut self.connection, group)
    }

    fn load_sync_mls_group_epoch(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        epoch: u64,
    ) -> Result<Option<StoredSyncMlsGroupEpoch>, StoreError> {
        measure_store_call!();
        load_sync_mls_group_epoch_from_connection(&mut self.connection, scope_id, epoch)
    }

    fn load_sync_mls_processed_commit_evidence(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        epoch: u64,
    ) -> Result<Option<StoredSyncMlsProcessedCommitEvidence>, StoreError> {
        measure_store_call!();
        load_sync_mls_processed_commit_evidence_from_connection(
            &self.connection,
            scope_id,
            stream_id,
            epoch,
        )
    }

    fn load_applied_removal_frozen_heads(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        removal_epoch: u64,
    ) -> Result<Vec<facets_sync::ScopeFrozenRelayHead>, StoreError> {
        measure_store_call!();
        load_applied_removal_frozen_heads_from_connection(&self.connection, scope_id, removal_epoch)
    }

    fn save_sync_keying_epoch(
        &mut self,
        epoch: NewSyncKeyingEpoch,
    ) -> Result<StoredSyncKeyingEpoch, StoreError> {
        measure_store_call!();
        save_sync_keying_epoch_to_connection(&mut self.connection, epoch)
    }

    fn load_sync_keying_epoch(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        epoch: u64,
    ) -> Result<Option<StoredSyncKeyingEpoch>, StoreError> {
        measure_store_call!();
        load_sync_keying_epoch_from_connection(&mut self.connection, scope_id, stream_id, epoch)
    }

    fn load_latest_sync_keying_epoch(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSyncKeyingEpoch>, StoreError> {
        measure_store_call!();
        load_latest_sync_keying_epoch_from_connection(&mut self.connection, scope_id, stream_id)
    }

    fn enroll_derived_sync_stream(
        &mut self,
        enrollment: NewDerivedSyncStreamEnrollment,
    ) -> Result<StoredDerivedSyncStreamEnrollment, StoreError> {
        measure_store_call!();
        enroll_derived_sync_stream_to_connection(&mut self.connection, enrollment)
    }

    fn save_sync_keying_epoch_and_outbox_item(
        &mut self,
        epoch: NewSyncKeyingEpoch,
        item: NewSyncOutboxItem,
    ) -> Result<(StoredSyncKeyingEpoch, StoredSyncOutboxItem), StoreError> {
        measure_store_call!();
        save_sync_keying_epoch_and_outbox_item_to_connection(&mut self.connection, epoch, item)
    }

    fn save_sync_keying_epoch_and_authority(
        &mut self,
        epoch: NewSyncKeyingEpoch,
        authority: NewSyncAuthorityState,
    ) -> Result<(StoredSyncKeyingEpoch, StoredSyncAuthorityState), StoreError> {
        measure_store_call!();
        save_sync_keying_epoch_and_authority_to_connection(&mut self.connection, epoch, authority)
    }

    fn save_sync_keying_epoch_authority_and_outbox_item(
        &mut self,
        epoch: NewSyncKeyingEpoch,
        authority: NewSyncAuthorityState,
        item: NewSyncOutboxItem,
    ) -> Result<
        (
            StoredSyncKeyingEpoch,
            StoredSyncAuthorityState,
            StoredSyncOutboxItem,
        ),
        StoreError,
    > {
        measure_store_call!();
        save_sync_keying_epoch_authority_and_outbox_item_to_connection(
            &mut self.connection,
            epoch,
            authority,
            item,
        )
    }

    fn save_sync_keying_epoch_authority_outbox_item_and_grant_provenance(
        &mut self,
        epoch: NewSyncKeyingEpoch,
        authority: NewSyncAuthorityState,
        item: NewSyncOutboxItem,
        provenance: NewAuthorityGrantProvenanceRecord,
    ) -> Result<
        (
            StoredSyncKeyingEpoch,
            StoredSyncAuthorityState,
            StoredSyncOutboxItem,
            StoredAuthorityGrantProvenanceRecord,
        ),
        StoreError,
    > {
        measure_store_call!();
        save_sync_keying_epoch_authority_outbox_item_and_grant_provenance_to_connection(
            &mut self.connection,
            epoch,
            authority,
            item,
            provenance,
        )
    }

    fn save_sync_epoch_transition_with_derived_fanout(
        &mut self,
        transition: NewSyncEpochTransition,
    ) -> Result<StoredSyncEpochTransition, StoreError> {
        measure_store_call!();
        save_sync_epoch_transition_with_derived_fanout_to_connection(
            &mut self.connection,
            transition,
        )
    }

    fn commit_received_mls_authority_transition_with_derived_fanout(
        &mut self,
        transition: ReceivedMlsAuthorityTransition,
    ) -> Result<crate::ReceivedMlsAuthorityTransitionOutcome, TrustPinStoreError> {
        measure_store_call!();
        commit_received_mls_authority_transition_with_derived_fanout_to_connection(
            &mut self.connection,
            transition,
        )
    }

    fn commit_received_mls_joiner_authority_bootstrap(
        &mut self,
        bootstrap: ReceivedMlsJoinerAuthorityBootstrap,
    ) -> Result<crate::ReceivedMlsAuthorityTransitionOutcome, TrustPinStoreError> {
        measure_store_call!();
        commit_received_mls_joiner_authority_bootstrap_to_connection(
            &mut self.connection,
            bootstrap,
        )
    }
}

impl SyncAuthorityStore for SqlcipherLocalUpdateStore {
    fn save_sync_authority_state(
        &mut self,
        authority: NewSyncAuthorityState,
    ) -> Result<StoredSyncAuthorityState, StoreError> {
        measure_store_call!();
        save_sync_authority_state_to_connection(&mut self.connection, authority)
    }

    fn load_sync_authority_state(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSyncAuthorityState>, StoreError> {
        measure_store_call!();
        load_sync_authority_state_from_connection(&mut self.connection, scope_id, stream_id)
    }
    fn load_sync_accepted_cursor_sequence(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<u64>, StoreError> {
        measure_store_call!();
        load_sync_accepted_cursor_sequence_from_connection(
            &mut self.connection,
            scope_id,
            stream_id,
        )
    }

    fn load_document_baseline_epoch_author_binding(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        native_stream_id: &str,
    ) -> Result<Option<crate::DocumentBaselineEpochAuthorBinding>, StoreError> {
        measure_store_call!();
        crate::load_document_baseline_epoch_author_binding_from_connection(
            &self.connection,
            scope_id,
            native_stream_id,
        )
    }

    fn load_document_lane_authority_view(
        &mut self,
        vault_id: &str,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<crate::DocumentLaneAuthorityView>, StoreError> {
        measure_store_call!();
        load_document_lane_authority_view_from_connection(&mut self.connection, vault_id, space_id)
    }

    #[cfg(any(test, feature = "test-support"))]
    fn seed_document_baseline_epoch_author_binding_for_test(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        native_stream_id: &str,
        binding: crate::DocumentBaselineEpochAuthorBinding,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        let transaction = self.connection.transaction()?;
        crate::record_document_baseline_epoch_author_binding_in_transaction(
            &transaction,
            scope_id,
            native_stream_id,
            &binding,
        )?;
        transaction.commit()?;
        Ok(())
    }

    fn update_sync_accepted_cursor_sequence(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        expected_epoch: u64,
        lane_sequence: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        update_sync_accepted_cursor_sequence_in_connection(
            &mut self.connection,
            scope_id,
            stream_id,
            expected_epoch,
            lane_sequence,
        )
    }

    fn load_sync_relay_history_generation(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<String>, StoreError> {
        measure_store_call!();
        load_sync_relay_history_generation_from_connection(
            &mut self.connection,
            scope_id,
            stream_id,
        )
    }

    fn save_sync_relay_history_generation(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        history_generation: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        save_sync_relay_history_generation_to_connection(
            &mut self.connection,
            scope_id,
            stream_id,
            history_generation,
        )
    }

    fn load_relay_history_token(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<crate::RelayHistoryToken, StoreError> {
        measure_store_call!();
        crate::sync::load_relay_history_token_from_connection(&self.connection, scope_id, stream_id)
    }

    fn stage_relay_row_identities(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        fetched_rows: &[(u64, String)],
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::sync::stage_relay_row_identities_to_connection(
            &self.connection,
            scope_id,
            stream_id,
            fetched_rows,
        )
    }

    fn record_relay_history_stop(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        kind: crate::RelayHistoryStopKind,
        stopped_at_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::sync::record_relay_history_stop_to_connection(
            &self.connection,
            scope_id,
            stream_id,
            kind,
            stopped_at_unix_ms,
        )
    }

    fn clear_relay_history_stop(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        kind: crate::RelayHistoryStopKind,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::sync::clear_relay_history_stop_to_connection(
            &self.connection,
            scope_id,
            stream_id,
            kind,
        )
    }

    fn reanchor_relay_history(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        restored_from_generation: &str,
        history_generation: &str,
        restored_head_relay_sequence: u64,
    ) -> Result<crate::RelayHistoryReanchor, StoreError> {
        measure_store_call!();
        crate::sync::reanchor_relay_history_to_connection(
            &mut self.connection,
            scope_id,
            stream_id,
            restored_from_generation,
            history_generation,
            restored_head_relay_sequence,
        )
    }

    fn load_relay_history_stops(&mut self) -> Result<Vec<crate::RelayHistoryStop>, StoreError> {
        measure_store_call!();
        crate::sync::load_relay_history_stops_from_connection(&self.connection)
    }
}

impl SpaceCapabilityStore for SqlcipherLocalUpdateStore {
    fn prepare_space_cleanup_request(
        &mut self,
        space_id: &facets_sync::SpaceId,
        request: crate::SignedProviderCleanupRequest,
    ) -> Result<crate::StoredSpaceCleanupRequest, StoreError> {
        measure_store_call!();
        crate::prepare_space_cleanup_request_to_connection(&mut self.connection, space_id, request)
    }
    fn load_space_cleanup_request(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<crate::StoredSpaceCleanupRequest>, StoreError> {
        measure_store_call!();
        crate::load_space_cleanup_request_from_connection(&self.connection, space_id)
    }
    fn list_due_space_cleanup_ids(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Vec<facets_sync::SpaceId>, StoreError> {
        measure_store_call!();
        crate::list_due_space_cleanup_ids_from_connection(&self.connection, now_unix_ms)
    }
    fn next_space_cleanup_due_unix_ms(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Option<u64>, StoreError> {
        measure_store_call!();
        crate::next_space_cleanup_due_unix_ms_from_connection(&self.connection, now_unix_ms)
    }
    fn update_space_cleanup_request(
        &mut self,
        expected: &crate::StoredSpaceCleanupRequest,
        state: crate::SpaceCleanupState,
        outcome: crate::ProviderCleanupOutcome,
        next_retry_unix_ms: Option<u64>,
    ) -> Result<crate::StoredSpaceCleanupRequest, StoreError> {
        measure_store_call!();
        crate::update_space_cleanup_request_to_connection(
            &mut self.connection,
            expected,
            state,
            outcome,
            next_retry_unix_ms,
        )
    }
    fn ensure_space_not_closed(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::reject_admission_to_closed_space(&self.connection, Some(space_id), None)
    }

    fn ensure_space_scope_not_closed(
        &mut self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::reject_admission_to_closed_space(&self.connection, None, Some(scope_id))
    }

    fn save_space_authority_record(
        &mut self,
        record: NewSpaceAuthorityRecord,
    ) -> Result<StoredSpaceAuthorityRecord, StoreError> {
        measure_store_call!();
        save_space_authority_record_to_connection(&mut self.connection, record)
    }

    fn load_space_authority_record(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<StoredSpaceAuthorityRecord>, StoreError> {
        measure_store_call!();
        load_space_authority_record_from_connection(&self.connection, space_id)
    }

    fn load_space_authority_record_by_sync(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSpaceAuthorityRecord>, StoreError> {
        measure_store_call!();
        load_space_authority_record_by_sync_from_connection(&self.connection, scope_id, stream_id)
    }

    fn list_space_authority_records(
        &mut self,
    ) -> Result<Vec<StoredSpaceAuthorityRecord>, StoreError> {
        measure_store_call!();
        list_space_authority_records_from_connection(&self.connection)
    }

    fn save_space_member_authority_record(
        &mut self,
        record: NewSpaceMemberAuthorityRecord,
    ) -> Result<StoredSpaceMemberAuthorityRecord, StoreError> {
        measure_store_call!();
        save_space_member_authority_record_to_connection(&mut self.connection, record)
    }

    fn save_space_relay_billing_status(
        &mut self,
        space_id: &facets_sync::SpaceId,
        freeze_reason: Option<facets_sync::RelayFreezeReason>,
        seat_limit: Option<u64>,
        observed_at_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::save_space_relay_billing_status_to_connection(
            &mut self.connection,
            space_id,
            freeze_reason,
            seat_limit,
            observed_at_unix_ms,
        )
    }

    fn load_space_relay_billing_status(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<crate::StoredSpaceRelayBillingStatus>, StoreError> {
        measure_store_call!();
        crate::load_space_relay_billing_status_from_connection(&self.connection, space_id)
    }

    fn mark_space_relay_billing_refresh_due(
        &mut self,
        observed_before_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::mark_space_relay_billing_refresh_due_to_connection(
            &self.connection,
            observed_before_unix_ms,
        )
    }

    fn save_space_storage_usage(
        &mut self,
        space_id: &facets_sync::SpaceId,
        usage: &facets_sync::relay::transport::object_broker::SpaceStorageUsage,
        observed_at_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::spaces::space_storage_usage_sql::save_space_storage_usage_to_connection(
            &self.connection,
            space_id,
            usage,
            observed_at_unix_ms,
        )
    }

    fn load_space_storage_usage(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<crate::StoredSpaceStorageUsage>, StoreError> {
        measure_store_call!();
        crate::spaces::space_storage_usage_sql::load_space_storage_usage_from_connection(
            &self.connection,
            space_id,
        )
    }

    fn load_account_pool_storage_used(&mut self) -> Result<Option<u64>, StoreError> {
        measure_store_call!();
        crate::spaces::space_storage_usage_sql::load_account_pool_storage_used_from_connection(
            &self.connection,
        )
    }

    fn space_storage_usage_refresh_due(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::spaces::space_storage_usage_sql::space_storage_usage_refresh_due_from_connection(
            &self.connection,
            space_id,
        )
    }

    fn mark_space_storage_usage_due(
        &mut self,
        space_id: &facets_sync::SpaceId,
        observed_before_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::spaces::space_storage_usage_sql::mark_space_storage_usage_due_in_connection(
            &self.connection,
            space_id.as_str(),
            observed_before_unix_ms,
        )
    }

    fn space_has_seat_parked_invite(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::spaces::space_relay_billing_sql::space_has_seat_parked_invite_from_connection(
            &self.connection,
            space_id,
        )
    }

    fn load_space_member_key_generation(
        &mut self,
        vault_id: &str,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<u64>, StoreError> {
        measure_store_call!();
        crate::spaces::space_member_key_generation_sql::load_space_member_key_generation_from_connection(
            &self.connection,
            vault_id,
            space_id,
        )
    }

    fn save_space_member_key_generation(
        &mut self,
        vault_id: &str,
        space_id: &facets_sync::SpaceId,
        member_key_generation: u64,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::spaces::space_member_key_generation_sql::save_space_member_key_generation_to_connection(
            &self.connection,
            vault_id,
            space_id,
            member_key_generation,
            now_unix_ms,
        )
    }

    fn record_space_membership_ended(
        &mut self,
        vault_id: &str,
        space_id: &facets_sync::SpaceId,
        member_key_generation: u64,
        ended: crate::SpaceAuthorityState,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        let transaction = self.connection.transaction()?;
        crate::spaces::space_member_key_generation_sql::record_space_membership_ended_in_connection(
            &transaction,
            vault_id,
            space_id,
            member_key_generation,
            ended,
            now_unix_ms,
        )?;
        transaction.commit()?;
        Ok(())
    }

    fn load_ended_space_memberships(
        &mut self,
        vault_id: &str,
    ) -> Result<Vec<(facets_sync::SpaceId, crate::SpaceAuthorityState)>, StoreError> {
        measure_store_call!();
        crate::spaces::space_member_key_generation_sql::load_ended_space_memberships_from_connection(
            &self.connection,
            vault_id,
        )
    }

    fn load_space_directory_publication(
        &mut self,
        account_id: &str,
    ) -> Result<Option<crate::StoredSpaceDirectoryPublication>, StoreError> {
        measure_store_call!();
        crate::spaces::space_directory_publication_sql::load_space_directory_publication_from_connection(
            &self.connection,
            account_id,
        )
    }

    fn save_space_directory_publication(
        &mut self,
        account_id: &str,
        published_local_entries: &str,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::spaces::space_directory_publication_sql::save_space_directory_publication_to_connection(
            &self.connection,
            account_id,
            published_local_entries,
            now_unix_ms,
        )
    }

    fn space_relay_billing_refresh_due(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::space_relay_billing_refresh_due_from_connection(&self.connection, space_id)
    }

    fn load_space_member_authority_record(
        &mut self,
        space_id: &facets_sync::SpaceId,
        participant_id: &str,
    ) -> Result<Option<StoredSpaceMemberAuthorityRecord>, StoreError> {
        measure_store_call!();
        load_space_member_authority_record_from_connection(
            &self.connection,
            space_id,
            participant_id,
        )
    }

    fn load_space_member_authority_records(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<StoredSpaceMemberAuthorityRecord>, StoreError> {
        measure_store_call!();
        load_space_member_authority_records_from_connection(&self.connection, space_id)
    }

    fn settle_pre_admitted_space_member_acceptance(
        &mut self,
        space_id: &facets_sync::SpaceId,
        participant_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::spaces::settle_pre_admitted_space_member_acceptance_to_connection(
            &mut self.connection,
            space_id,
            participant_id,
            now_unix_ms,
        )
    }

    fn save_space_device_authority_record(
        &mut self,
        record: NewSpaceDeviceAuthorityRecord,
    ) -> Result<StoredSpaceDeviceAuthorityRecord, StoreError> {
        measure_store_call!();
        save_space_device_authority_record_to_connection(&mut self.connection, record)
    }

    fn load_space_device_authority_record(
        &mut self,
        space_id: &facets_sync::SpaceId,
        device_id: &str,
    ) -> Result<Option<StoredSpaceDeviceAuthorityRecord>, StoreError> {
        measure_store_call!();
        load_space_device_authority_record_from_connection(&self.connection, space_id, device_id)
    }

    fn load_space_device_authority_records(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<StoredSpaceDeviceAuthorityRecord>, StoreError> {
        measure_store_call!();
        load_space_device_authority_records_from_connection(&self.connection, space_id)
    }

    fn load_space_capability_snapshot(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<StoredSpaceCapabilitySnapshot>, StoreError> {
        measure_store_call!();
        load_space_capability_snapshot_from_connection(&mut self.connection, space_id)
    }

    fn load_space_capability_snapshot_by_sync(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSpaceCapabilitySnapshot>, StoreError> {
        measure_store_call!();
        load_space_capability_snapshot_by_sync_from_connection(
            &mut self.connection,
            scope_id,
            stream_id,
        )
    }
}

impl crate::MemberProfileStore for SqlcipherLocalUpdateStore {
    fn save_member_profile(
        &mut self,
        profile: crate::MemberProfile,
        fetched_at_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::save_member_profile_to_connection(&mut self.connection, profile, fetched_at_unix_ms)
    }

    fn load_member_profile(
        &mut self,
        account_subject: &str,
    ) -> Result<Option<crate::MemberProfile>, StoreError> {
        measure_store_call!();
        crate::load_member_profile_from_connection(&self.connection, account_subject)
    }

    fn member_profiles_to_fetch(
        &mut self,
        own_account_subject: &str,
        fetched_before_unix_ms: u64,
    ) -> Result<Vec<crate::MemberProfileToFetch>, StoreError> {
        measure_store_call!();
        crate::member_profiles_to_fetch_from_connection(
            &self.connection,
            own_account_subject,
            fetched_before_unix_ms,
        )
    }

    fn mark_space_member_profiles_due(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::mark_space_member_profiles_due_to_connection(&mut self.connection, space_id)
    }
}

impl crate::AccountSettingsStore for SqlcipherLocalUpdateStore {
    fn list_account_settings(&mut self) -> Result<Vec<crate::StoredAccountSetting>, StoreError> {
        measure_store_call!();
        crate::background::list_account_settings_from_connection(&self.connection)
    }

    fn write_account_setting(
        &mut self,
        setting: &str,
        value_json: Option<&str>,
        mutation: &crate::NewShellMutationLedgerEntry,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::background::write_account_setting_in_connection(
            &mut self.connection,
            setting,
            value_json,
            mutation,
        )
    }
}

impl crate::DeviceSettingsStore for SqlcipherLocalUpdateStore {
    fn device_settings(&mut self) -> Result<crate::DeviceSettings, StoreError> {
        measure_store_call!();
        crate::background::device_settings_from_connection(&self.connection)
    }

    fn save_device_settings(&mut self, settings: crate::DeviceSettings) -> Result<(), StoreError> {
        measure_store_call!();
        crate::background::save_device_settings_in_connection(&self.connection, settings)
    }
}

impl crate::AddDraftStore for SqlcipherLocalUpdateStore {
    fn add_draft(&mut self) -> Result<Option<crate::AddDraft>, StoreError> {
        measure_store_call!();
        crate::background::add_draft_from_connection(&self.connection)
    }

    fn save_add_draft(&mut self, draft: Option<crate::AddDraft>) -> Result<(), StoreError> {
        measure_store_call!();
        crate::background::save_add_draft_in_connection(&self.connection, draft.as_ref())
    }
}

impl crate::LocalProfileAvatarStore for SqlcipherLocalUpdateStore {
    fn save_local_profile_avatar_asset(
        &mut self,
        asset: crate::NewLocalProfileAvatarAsset,
    ) -> Result<crate::StoredLocalProfileAvatarAsset, StoreError> {
        measure_store_call!();
        crate::save_local_profile_avatar_asset_to_connection(&mut self.connection, asset)
    }

    fn load_local_profile_avatar_asset(
        &mut self,
        account_id: &str,
    ) -> Result<Option<crate::StoredLocalProfileAvatarAsset>, StoreError> {
        measure_store_call!();
        crate::load_local_profile_avatar_asset_from_connection(&self.connection, account_id)
    }

    fn delete_local_profile_avatar_asset(&mut self, account_id: &str) -> Result<(), StoreError> {
        measure_store_call!();
        crate::delete_local_profile_avatar_asset_from_connection(&self.connection, account_id)
    }
}

impl InviteAdmissionStore for SqlcipherLocalUpdateStore {
    fn save_invite_authority_record(
        &mut self,
        record: NewInviteAuthorityRecord,
    ) -> Result<StoredInviteAuthorityRecord, InviteAdmissionError> {
        measure_store_call!();
        save_invite_authority_record_to_connection(&mut self.connection, record)
    }

    fn save_verified_delivered_invite_authority_record(
        &mut self,
        record: NewInviteAuthorityRecord,
    ) -> Result<StoredInviteAuthorityRecord, InviteAdmissionError> {
        measure_store_call!();
        save_verified_delivered_invite_authority_record_to_connection(&mut self.connection, record)
    }

    fn save_verified_delivered_invite_authority_record_with_relay_material(
        &mut self,
        record: NewInviteAuthorityRecord,
        material: NewDeliveredInviteRelayMaterial,
    ) -> Result<
        (
            StoredInviteAuthorityRecord,
            StoredDeliveredInviteRelayMaterial,
        ),
        InviteAdmissionError,
    > {
        measure_store_call!();
        save_verified_delivered_invite_authority_record_with_relay_material_to_connection(
            &mut self.connection,
            record,
            material,
        )
    }

    fn save_invite_authority_record_with_relay_package_upload(
        &mut self,
        record: NewInviteAuthorityRecord,
        upload: NewInviteRelayPackageUpload,
        upload_status: InviteRelayPackageUploadStatus,
        now_unix_ms: u64,
    ) -> Result<(StoredInviteAuthorityRecord, StoredInviteRelayPackageUpload), InviteAdmissionError>
    {
        measure_store_call!();
        save_invite_authority_record_with_relay_package_upload_to_connection(
            &mut self.connection,
            record,
            upload,
            upload_status,
            now_unix_ms,
            crate::invites::PendingInviteAuthorization::LocalAdmin,
        )
    }

    fn adopt_sibling_issued_invite(
        &mut self,
        record: NewInviteAuthorityRecord,
        envelope: NewInviteRelayPackageUpload,
        now_unix_ms: u64,
    ) -> Result<StoredInviteAuthorityRecord, InviteAdmissionError> {
        measure_store_call!();
        save_invite_authority_record_with_relay_package_upload_to_connection(
            &mut self.connection,
            record,
            envelope,
            InviteRelayPackageUploadStatus::AwaitingRecipient,
            now_unix_ms,
            crate::invites::PendingInviteAuthorization::SiblingIssued,
        )
        .map(|(stored, _)| stored)
    }

    fn record_verified_delivered_invite_acceptance_intent(
        &mut self,
        intent: VerifiedDeliveredInviteAcceptanceIntent,
        now_unix_ms: u64,
    ) -> Result<StoredDeliveredInviteAcceptanceIntent, InviteAdmissionError> {
        measure_store_call!();
        record_verified_delivered_invite_acceptance_intent_to_connection(
            &mut self.connection,
            intent,
            now_unix_ms,
        )
    }

    fn record_invite_withdrawal(
        &mut self,
        local_account_subject: &str,
        invite_id: &str,
        signed_envelope_bytes: &[u8],
        withdrawal_bytes: &[u8],
        upload: Option<NewInviteRelayPackageUpload>,
        now_unix_ms: u64,
    ) -> Result<bool, crate::InviteAdmissionRejectionError> {
        measure_store_call!();
        crate::invites::invite_admission_composition::record_invite_withdrawal_to_connection(
            &mut self.connection,
            local_account_subject,
            invite_id,
            signed_envelope_bytes,
            withdrawal_bytes,
            upload,
            now_unix_ms,
        )
    }

    fn load_delivered_invite_authority_records_in_state(
        &mut self,
        invite_state: crate::InviteState,
    ) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError> {
        measure_store_call!();
        crate::invites::load_delivered_invite_authority_records_in_state_from_connection(
            &self.connection,
            invite_state,
        )
    }

    fn load_revoked_invite_ids_awaiting_withdrawal(
        &mut self,
        inviter_account_subject: &str,
    ) -> Result<Vec<String>, StoreError> {
        measure_store_call!();
        crate::invites::load_revoked_invite_ids_awaiting_withdrawal_from_connection(
            &self.connection,
            inviter_account_subject,
        )
    }

    fn load_invite_admission_rejection(
        &mut self,
        invite_id: &str,
    ) -> Result<Option<Vec<u8>>, StoreError> {
        measure_store_call!();
        crate::load_invite_admission_rejection_from_connection(&self.connection, invite_id)
    }

    fn load_invite_authority_record(
        &mut self,
        invite_id: &str,
    ) -> Result<Option<StoredInviteAuthorityRecord>, StoreError> {
        measure_store_call!();
        load_invite_authority_record_from_connection(&self.connection, invite_id)
    }

    fn load_expired_invite_authority_records_for_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError> {
        measure_store_call!();
        load_expired_invite_authority_records_for_space_from_connection(
            &self.connection,
            space_id,
            now_unix_ms,
        )
    }

    fn settle_pre_admitted_invite_as_claimed_for_participant(
        &mut self,
        space_id: &facets_sync::SpaceId,
        participant_id: &str,
        now_unix_ms: u64,
    ) -> Result<Option<String>, StoreError> {
        measure_store_call!();
        settle_pre_admitted_invite_as_claimed_for_participant_in_connection(
            &mut self.connection,
            space_id,
            participant_id,
            now_unix_ms,
        )
    }

    fn expire_invite_authority_record(
        &mut self,
        invite_id: &str,
        now_unix_ms: u64,
    ) -> Result<StoredInviteAuthorityRecord, StoreError> {
        measure_store_call!();
        expire_invite_authority_record_in_connection(&mut self.connection, invite_id, now_unix_ms)
    }

    fn set_invite_expected_joiner_bootstrap_control_event_id(
        &mut self,
        invite_id: &str,
        expected_event_id: &str,
    ) -> Result<StoredInviteAuthorityRecord, StoreError> {
        measure_store_call!();
        set_invite_expected_joiner_bootstrap_control_event_id_in_connection(
            &mut self.connection,
            invite_id,
            expected_event_id,
        )
    }

    fn append_invite_relay_package_upload(
        &mut self,
        upload: NewInviteRelayPackageUpload,
        now_unix_ms: u64,
    ) -> Result<StoredInviteRelayPackageUpload, StoreError> {
        measure_store_call!();
        append_invite_relay_package_upload_to_connection(&mut self.connection, upload, now_unix_ms)
    }

    fn claim_next_invite_relay_package_upload(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Option<StoredInviteRelayPackageUpload>, StoreError> {
        measure_store_call!();
        claim_next_invite_relay_package_upload_from_connection(&mut self.connection, now_unix_ms)
    }

    fn claim_next_invite_relay_package_upload_for_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Option<StoredInviteRelayPackageUpload>, StoreError> {
        measure_store_call!();
        claim_next_invite_relay_package_upload_for_space_from_connection(
            &mut self.connection,
            space_id,
            now_unix_ms,
        )
    }

    fn claim_unsent_invite_envelope_upload_for_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Option<StoredInviteRelayPackageUpload>, StoreError> {
        measure_store_call!();
        claim_unsent_invite_envelope_upload_for_space_from_connection(
            &mut self.connection,
            space_id,
            now_unix_ms,
        )
    }

    fn load_invite_ids_awaiting_first_contact_for_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Vec<String>, StoreError> {
        measure_store_call!();
        load_invite_ids_awaiting_first_contact_for_space_from_connection(
            &self.connection,
            space_id,
            now_unix_ms,
        )
    }

    fn start_invite_delivery(
        &mut self,
        upload: NewInviteRelayPackageUpload,
        expires_at_unix_ms: u64,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        start_invite_delivery_in_connection(
            &mut self.connection,
            upload,
            expires_at_unix_ms,
            now_unix_ms,
        )
    }

    fn defer_invite_first_contact(
        &mut self,
        invite_id: &str,
        attention_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        defer_invite_first_contact_in_connection(&self.connection, invite_id, attention_unix_ms)
    }

    fn invite_first_contact_wait(
        &mut self,
        invite_id: &str,
    ) -> Result<Option<crate::InviteFirstContactWait>, StoreError> {
        measure_store_call!();
        invite_first_contact_wait_from_connection(&self.connection, invite_id)
    }

    fn space_has_unsent_open_invite_seat_release(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        space_has_unsent_open_invite_seat_release_from_connection(&self.connection, space_id)
    }

    fn load_superseded_invite_id_last_sent_to_claim_handle(
        &mut self,
        space_id: &facets_sync::SpaceId,
        inviter_account_subject: &str,
        claim_handle: &str,
    ) -> Result<Option<String>, StoreError> {
        measure_store_call!();
        load_superseded_invite_id_last_sent_to_claim_handle_from_connection(
            &self.connection,
            space_id,
            inviter_account_subject,
            claim_handle,
        )
    }

    fn claim_next_invite_relay_package_upload_without_active_space_grant(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Option<StoredInviteRelayPackageUpload>, StoreError> {
        measure_store_call!();
        claim_next_invite_relay_package_upload_without_active_space_grant_from_connection(
            &mut self.connection,
            now_unix_ms,
        )
    }

    fn mark_invite_relay_package_upload_accepted(
        &mut self,
        upload_id: &str,
        relay_claim_package_id: Option<u64>,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        mark_invite_relay_package_upload_accepted_in_connection(
            &mut self.connection,
            upload_id,
            relay_claim_package_id,
            now_unix_ms,
        )
    }

    fn mark_invite_relay_package_upload_retryable_failure(
        &mut self,
        upload_id: &str,
        failure: InviteRelayPackageUploadFailure,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        mark_invite_relay_package_upload_failure_in_connection(
            &mut self.connection,
            upload_id,
            failure,
            InviteRelayPackageUploadStatus::FailedRetryable,
            now_unix_ms,
        )
    }

    fn mark_invite_relay_package_upload_awaiting_recipient(
        &mut self,
        upload_id: &str,
        next_retry_unix_ms: u64,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        mark_invite_relay_package_upload_awaiting_recipient_in_connection(
            &mut self.connection,
            upload_id,
            next_retry_unix_ms,
            now_unix_ms,
        )
    }

    fn owe_invite_relay_package_uploads_awaiting_recipient(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        owe_invite_relay_package_uploads_awaiting_recipient_in_connection(
            &mut self.connection,
            now_unix_ms,
        )
    }

    fn mark_invite_relay_package_upload_terminal_failure(
        &mut self,
        upload_id: &str,
        failure: InviteRelayPackageUploadFailure,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        mark_invite_relay_package_upload_failure_in_connection(
            &mut self.connection,
            upload_id,
            failure,
            InviteRelayPackageUploadStatus::FailedTerminal,
            now_unix_ms,
        )
    }

    fn list_invite_relay_package_uploads_for_invite(
        &mut self,
        invite_id: &str,
    ) -> Result<Vec<StoredInviteRelayPackageUpload>, StoreError> {
        measure_store_call!();
        list_invite_relay_package_uploads_for_invite_from_connection(&self.connection, invite_id)
    }

    fn load_delivered_invite_relay_material(
        &mut self,
        invite_id: &str,
    ) -> Result<Option<StoredDeliveredInviteRelayMaterial>, StoreError> {
        measure_store_call!();
        load_delivered_invite_relay_material_from_connection(&self.connection, invite_id)
    }

    fn mark_delivered_invite_relay_material_consumed(
        &mut self,
        invite_id: &str,
        consumed_at_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        mark_delivered_invite_relay_material_consumed_in_connection(
            &mut self.connection,
            invite_id,
            consumed_at_unix_ms,
        )
    }

    fn mark_delivered_invite_relay_material_admission_completed(
        &mut self,
        invite_id: &str,
        completed_at_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        mark_delivered_invite_relay_material_admission_completed_in_connection(
            &mut self.connection,
            invite_id,
            completed_at_unix_ms,
        )
    }

    fn attach_sealed_admission_welcome_to_delivered_material(
        &mut self,
        invite_id: &str,
        sealed_admission_welcome: &[u8],
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        attach_sealed_admission_welcome_to_delivered_material_in_connection(
            &mut self.connection,
            invite_id,
            sealed_admission_welcome,
        )
    }

    fn release_delivered_invite_pre_admission(
        &mut self,
        invite_id: &str,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        release_delivered_invite_pre_admission_in_connection(&mut self.connection, invite_id)
    }

    fn load_pending_invite_authority_records_for_claim_handles(
        &mut self,
        claim_handles: &[String],
    ) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError> {
        measure_store_call!();
        load_pending_invite_authority_records_for_claim_handles_from_connection(
            &self.connection,
            claim_handles,
        )
    }

    fn load_pending_delivered_invite_authority_records(
        &mut self,
    ) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError> {
        measure_store_call!();
        load_pending_delivered_invite_authority_records_from_connection(&self.connection)
    }

    fn load_open_invite_authority_records_for_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError> {
        measure_store_call!();
        crate::invites::load_open_invite_authority_records_for_space_from_connection(
            &self.connection,
            space_id,
            now_unix_ms,
        )
    }

    fn defer_invite_admission(
        &mut self,
        invite_id: &str,
        attention_unix_ms: Option<u64>,
        wait_kind: Option<&str>,
        wait_reason: Option<&str>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::invites::defer_invite_admission_in_connection(
            &self.connection,
            invite_id,
            attention_unix_ms,
            wait_kind,
            wait_reason,
        )
    }

    fn mark_space_invite_admissions_due(
        &mut self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::invites::mark_space_invite_admissions_due_in_connection(
            &self.connection,
            space_id,
            now_unix_ms,
        )
    }

    fn settle_invite_admission(&mut self, invite_id: &str) -> Result<(), StoreError> {
        measure_store_call!();
        crate::invites::settle_invite_admission_in_connection(&self.connection, invite_id)
    }

    fn load_invite_admission_seat_waits(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<(String, u64)>, StoreError> {
        measure_store_call!();
        crate::invites::load_invite_admission_seat_waits_from_connection(&self.connection, space_id)
    }

    fn load_invite_admission_attempt_count(
        &mut self,
        invite_id: &str,
    ) -> Result<Option<u64>, StoreError> {
        measure_store_call!();
        crate::invites::load_invite_admission_attempt_count_from_connection(
            &self.connection,
            invite_id,
        )
    }

    fn load_invite_ids_due_for_admission(
        &mut self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Vec<String>, StoreError> {
        measure_store_call!();
        crate::invites::load_invite_ids_due_for_admission_from_connection(
            &self.connection,
            space_id,
            now_unix_ms,
        )
    }

    fn cancel_invite_authority_record(
        &mut self,
        invite_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::invites::cancel_invite_authority_record_in_connection(
            &mut self.connection,
            invite_id,
            now_unix_ms,
        )
    }

    fn settle_recipient_invite_ended(
        &mut self,
        invite_id: &str,
        ended: crate::InviteState,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::invites::settle_recipient_invite_ended_in_connection(
            &mut self.connection,
            invite_id,
            ended,
            now_unix_ms,
        )
    }

    fn load_invite_id_claimed_by_participant(
        &mut self,
        space_id: &facets_sync::SpaceId,
        participant_id: &str,
    ) -> Result<Option<String>, StoreError> {
        measure_store_call!();
        crate::invites::load_invite_id_claimed_by_participant_from_connection(
            &self.connection,
            space_id,
            participant_id,
        )
    }

    fn load_issued_invite_authority_records(
        &mut self,
        inviter_account_subject: &str,
        expires_after_unix_ms: u64,
    ) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError> {
        measure_store_call!();
        crate::invites::load_issued_invite_authority_records_from_connection(
            &self.connection,
            inviter_account_subject,
            expires_after_unix_ms,
        )
    }

    fn load_invite_authority_records_awaiting_claim_for_inviter_account(
        &mut self,
        inviter_account_subject: &str,
    ) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError> {
        measure_store_call!();
        load_invite_authority_records_awaiting_claim_for_inviter_account_from_connection(
            &self.connection,
            inviter_account_subject,
        )
    }

    fn load_claimed_invite_authority_summaries_for_recipient_account(
        &mut self,
        recipient_account_subject: &str,
    ) -> Result<Vec<StoredClaimedInviteAuthoritySummary>, StoreError> {
        measure_store_call!();
        load_claimed_invite_authority_summaries_for_recipient_account_from_connection(
            &self.connection,
            recipient_account_subject,
        )
    }

    fn load_claimed_invite_authority_summaries_for_inviter_account(
        &mut self,
        inviter_account_subject: &str,
    ) -> Result<Vec<StoredClaimedInviteAuthoritySummary>, StoreError> {
        measure_store_call!();
        load_claimed_invite_authority_summaries_for_inviter_account_from_connection(
            &self.connection,
            inviter_account_subject,
        )
    }

    fn prune_invite_after_membership_active(
        &mut self,
        observation: &VerifiedInviteMembershipActiveObservation,
    ) -> Result<StoredInviteAuthorityRecord, StoreError> {
        measure_store_call!();
        crate::prune_invite_after_membership_active_in_connection(&mut self.connection, observation)
    }

    fn record_recipient_invite_membership_active(
        &mut self,
        recipient_account_subject: &str,
        space_id: &facets_sync::SpaceId,
        claimed_by_participant_id: &str,
        observed_at_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::record_recipient_invite_membership_active_in_connection(
            &mut self.connection,
            recipient_account_subject,
            space_id,
            claimed_by_participant_id,
            observed_at_unix_ms,
        )
    }

    fn save_device_admission_request_record(
        &mut self,
        record: NewDeviceAdmissionRequestRecord,
    ) -> Result<StoredDeviceAdmissionRequestRecord, InviteAdmissionError> {
        measure_store_call!();
        save_device_admission_request_record_to_connection(&mut self.connection, record)
    }

    fn save_peer_member_return_request_record(
        &mut self,
        owner_account_subject: &str,
        record: NewDeviceAdmissionRequestRecord,
    ) -> Result<StoredDeviceAdmissionRequestRecord, InviteAdmissionError> {
        measure_store_call!();
        save_peer_member_return_request_record_to_connection(
            &mut self.connection,
            owner_account_subject,
            record,
        )
    }

    fn save_member_return_device_admission_request_with_relay_package_upload(
        &mut self,
        expected_participant_id: &str,
        record: NewDeviceAdmissionRequestRecord,
        upload: NewInviteRelayPackageUpload,
        now_unix_ms: u64,
    ) -> Result<
        (
            StoredDeviceAdmissionRequestRecord,
            StoredInviteRelayPackageUpload,
        ),
        InviteAdmissionError,
    > {
        measure_store_call!();
        save_member_return_device_admission_request_with_relay_package_upload_to_connection(
            &mut self.connection,
            expected_participant_id,
            record,
            upload,
            now_unix_ms,
        )
    }

    fn load_device_admission_request_record(
        &mut self,
        request_id: &str,
    ) -> Result<Option<StoredDeviceAdmissionRequestRecord>, StoreError> {
        measure_store_call!();
        load_device_admission_request_record_from_connection(&self.connection, request_id)
    }

    fn load_own_member_return_requests_for_device(
        &mut self,
        account_subject: &str,
        device_binding_id: &str,
    ) -> Result<Vec<StoredDeviceAdmissionRequestRecord>, StoreError> {
        measure_store_call!();
        load_own_member_return_requests_for_device_from_connection(
            &self.connection,
            account_subject,
            device_binding_id,
        )
    }

    fn expire_member_return_request(
        &mut self,
        request_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        expire_member_return_request_to_connection(&self.connection, request_id, now_unix_ms)
    }

    fn load_pending_member_return_requests_for_device(
        &mut self,
        account_subject: &str,
        device_binding_id: &str,
        now_unix_ms: u64,
    ) -> Result<Vec<StoredDeviceAdmissionRequestRecord>, StoreError> {
        measure_store_call!();
        load_pending_member_return_requests_for_device_from_connection(
            &self.connection,
            account_subject,
            device_binding_id,
            now_unix_ms,
        )
    }

    fn load_pending_member_return_requests_for_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Vec<StoredDeviceAdmissionRequestRecord>, StoreError> {
        measure_store_call!();
        load_pending_member_return_requests_for_space_from_connection(
            &self.connection,
            space_id,
            now_unix_ms,
        )
    }

    fn mark_member_return_request_approved(
        &mut self,
        request_id: &str,
        now_unix_ms: u64,
    ) -> Result<StoredDeviceAdmissionRequestRecord, InviteAdmissionError> {
        measure_store_call!();
        crate::invites::invite_admission_sql::mark_member_return_request_approved_to_connection(
            &self.connection,
            request_id,
            now_unix_ms,
        )
    }

    fn withdraw_member_return_request_approval(
        &mut self,
        request_id: &str,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::invites::invite_admission_sql::withdraw_member_return_request_approval_to_connection(
            &self.connection,
            request_id,
        )
    }

    fn load_approved_member_return_requests(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Vec<StoredDeviceAdmissionRequestRecord>, StoreError> {
        measure_store_call!();
        crate::invites::invite_admission_sql::load_approved_member_return_requests_from_connection(
            &self.connection,
            now_unix_ms,
        )
    }

    fn save_device_admission_approval_record(
        &mut self,
        record: NewDeviceAdmissionApprovalRecord,
    ) -> Result<StoredDeviceAdmissionApprovalRecord, InviteAdmissionError> {
        measure_store_call!();
        save_device_admission_approval_record_to_connection(&mut self.connection, record)
    }

    fn load_device_admission_approval_record(
        &mut self,
        approval_id: &str,
    ) -> Result<Option<StoredDeviceAdmissionApprovalRecord>, StoreError> {
        measure_store_call!();
        load_device_admission_approval_record_from_connection(&self.connection, approval_id)
    }

    fn save_authority_grant_provenance_record(
        &mut self,
        record: NewAuthorityGrantProvenanceRecord,
    ) -> Result<StoredAuthorityGrantProvenanceRecord, InviteAdmissionError> {
        measure_store_call!();
        save_authority_grant_provenance_record_to_connection(&mut self.connection, record)
    }

    fn load_authority_grant_provenance_records(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<StoredAuthorityGrantProvenanceRecord>, StoreError> {
        measure_store_call!();
        load_authority_grant_provenance_records_from_connection(&self.connection, space_id)
    }

    fn claim_invite_authority(
        &mut self,
        request: crate::InviteClaimRequest,
        claim_target: crate::InviteClaimTarget,
    ) -> Result<crate::InviteClaimResult, InviteAdmissionError> {
        measure_store_call!();
        claim_invite_authority_in_connection(&mut self.connection, request, claim_target)
    }

    fn load_invite_claimant_profile_key(&mut self, invite_id: &str) -> Result<Vec<u8>, StoreError> {
        measure_store_call!();
        crate::invites::invite_admission_sql::load_invite_claimant_profile_key_from_connection(
            &self.connection,
            invite_id,
        )
    }

    fn load_invite_claim_sibling_devices(
        &mut self,
        invite_id: &str,
    ) -> Result<Vec<crate::InvitedSiblingDevice>, StoreError> {
        measure_store_call!();
        crate::invites::invite_admission_sql::load_invite_claim_sibling_devices_from_connection(
            &self.connection,
            invite_id,
        )
    }
}

impl MembershipLifecycleEvidenceStore for SqlcipherLocalUpdateStore {
    fn record_membership_lifecycle_evidence(
        &mut self,
        evidence: crate::NewMembershipLifecycleEvidence,
    ) -> Result<StoredMembershipLifecycleEvidence, StoreError> {
        measure_store_call!();
        crate::record_membership_lifecycle_evidence_to_connection(&mut self.connection, evidence)
    }

    fn list_membership_lifecycle_evidence(
        &mut self,
    ) -> Result<Vec<StoredMembershipLifecycleEvidence>, StoreError> {
        measure_store_call!();
        crate::list_membership_lifecycle_evidence_from_connection(&self.connection)
    }

    fn advance_membership_lifecycle_for_space_epoch(
        &mut self,
        space_id: &facets_sync::SpaceId,
        admitted_at_epoch: u64,
        observer_role: crate::MembershipLifecycleObserverRole,
        milestone: crate::MembershipLifecycleMilestone,
    ) -> Result<u64, StoreError> {
        measure_store_call!();
        crate::advance_membership_lifecycle_for_space_epoch_to_connection(
            &mut self.connection,
            space_id,
            admitted_at_epoch,
            observer_role,
            milestone,
        )
    }

    fn list_stalled_membership_lifecycle_evidence(
        &mut self,
        updated_before_unix_ms: u64,
    ) -> Result<Vec<StoredMembershipLifecycleEvidence>, StoreError> {
        measure_store_call!();
        list_stalled_membership_lifecycle_evidence_from_connection(
            &self.connection,
            updated_before_unix_ms,
        )
    }
}

impl VaultAuthorityStore for SqlcipherLocalUpdateStore {
    fn save_vault_authority_bootstrap(
        &mut self,
        bootstrap: NewVaultAuthorityBootstrap,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        save_vault_authority_bootstrap_to_connection(&mut self.connection, bootstrap)
    }

    fn save_vault_metadata(
        &mut self,
        metadata: NewVaultMetadata,
    ) -> Result<StoredVaultMetadata, StoreError> {
        measure_store_call!();
        save_vault_metadata_to_connection(&self.connection, metadata)
    }

    fn load_vault_metadata(
        &mut self,
        vault_id: &str,
    ) -> Result<Option<StoredVaultMetadata>, StoreError> {
        measure_store_call!();
        load_vault_metadata_from_connection(&self.connection, vault_id)
    }

    fn load_any_vault_metadata(&mut self) -> Result<Option<StoredVaultMetadata>, StoreError> {
        measure_store_call!();
        load_any_vault_metadata_from_connection(&self.connection)
    }

    fn save_vault_account_binding(
        &mut self,
        binding: NewVaultAccountBinding,
    ) -> Result<StoredVaultAccountBinding, StoreError> {
        measure_store_call!();
        save_vault_account_binding_to_connection(&self.connection, binding)
    }

    fn load_vault_account_binding(
        &mut self,
        vault_id: &str,
    ) -> Result<Option<StoredVaultAccountBinding>, StoreError> {
        measure_store_call!();
        load_vault_account_binding_from_connection(&self.connection, vault_id)
    }

    fn save_vault_device_binding(
        &mut self,
        binding: NewVaultDeviceBinding,
    ) -> Result<StoredVaultDeviceBinding, StoreError> {
        measure_store_call!();
        save_vault_device_binding_to_connection(&self.connection, binding)
    }

    fn load_vault_device_binding(
        &mut self,
        vault_id: &str,
    ) -> Result<Option<StoredVaultDeviceBinding>, StoreError> {
        measure_store_call!();
        load_vault_device_binding_from_connection(&self.connection, vault_id)
    }

    fn load_vault_bootstrap_manifest_state(
        &mut self,
        vault_id: &str,
    ) -> Result<Option<StoredVaultBootstrapManifestState>, StoreError> {
        measure_store_call!();
        load_vault_bootstrap_manifest_state_from_connection(&self.connection, vault_id)
    }

    fn advance_vault_bootstrap_manifest_generation(
        &mut self,
        vault_id: &str,
        expected_generation: u64,
        next_generation: u64,
    ) -> Result<StoredVaultBootstrapManifestState, StoreError> {
        measure_store_call!();
        advance_vault_bootstrap_manifest_generation_to_connection(
            &mut self.connection,
            vault_id,
            expected_generation,
            next_generation,
        )
    }

    fn save_space_grant_record(
        &mut self,
        grant: NewSpaceGrantRecord,
    ) -> Result<StoredSpaceGrantRecord, StoreError> {
        measure_store_call!();
        save_space_grant_record_to_connection(&mut self.connection, grant)
    }

    fn load_space_grant_record(
        &mut self,
        vault_id: &str,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSpaceGrantRecord>, StoreError> {
        measure_store_call!();
        load_space_grant_record_from_connection(&self.connection, vault_id, scope_id, stream_id)
    }

    fn load_space_grant_records(
        &mut self,
        vault_id: &str,
    ) -> Result<Vec<StoredSpaceGrantRecord>, StoreError> {
        measure_store_call!();
        load_space_grant_records_from_connection(&self.connection, vault_id)
    }

    fn save_vault_session_checkpoint(
        &mut self,
        checkpoint: NewVaultSessionCheckpoint,
    ) -> Result<StoredVaultSessionCheckpoint, StoreError> {
        measure_store_call!();
        save_vault_session_checkpoint_to_connection(&self.connection, checkpoint)
    }

    fn load_vault_session_checkpoint(
        &mut self,
        vault_id: &str,
    ) -> Result<Option<StoredVaultSessionCheckpoint>, StoreError> {
        measure_store_call!();
        load_vault_session_checkpoint_from_connection(&self.connection, vault_id)
    }
}

impl MainStoreBootstrapTransitionStore for SqlcipherLocalUpdateStore {
    fn save_account_bootstrap_manifest_transition(
        &mut self,
        vault_id: &str,
        expected_manifest_generation: u64,
        next_manifest_generation: u64,
        account_record: NewLocalAccountBootstrapRecord,
        expected_account_record: Option<&crate::StoredLocalAccountBootstrapRecord>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        save_account_bootstrap_manifest_transition_to_connection(
            &mut self.connection,
            vault_id,
            expected_manifest_generation,
            next_manifest_generation,
            account_record,
            expected_account_record,
        )
    }

    fn save_recovered_unlock_key_bootstrap(
        &mut self,
        vault_id: &str,
        expected_manifest_generation: u64,
        next_manifest_generation: u64,
        paused_space_grants: Vec<NewSpaceGrantRecord>,
        account_record: NewLocalAccountBootstrapRecord,
        expected_account_record: Option<&crate::StoredLocalAccountBootstrapRecord>,
        authority_replacement: Option<crate::VaultRecoveryAuthorityReplacement>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        save_recovered_unlock_key_bootstrap_to_connection(
            &mut self.connection,
            vault_id,
            expected_manifest_generation,
            next_manifest_generation,
            paused_space_grants,
            account_record,
            expected_account_record,
            authority_replacement,
        )
    }
}

impl crate::AccountNotificationStore for SqlcipherLocalUpdateStore {
    fn list_account_notifications(
        &mut self,
    ) -> Result<Vec<crate::AccountNotification>, StoreError> {
        measure_store_call!();
        crate::account_notifications::list_account_notifications_from_connection(&self.connection)
    }

    fn insert_account_notification(
        &mut self,
        notification: crate::AccountNotification,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::account_notifications::insert_account_notification_to_connection(
            &mut self.connection,
            &notification,
        )
    }

    fn mark_account_notification_read(
        &mut self,
        notification_id: &str,
        read_at: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::account_notifications::mark_account_notification_read_to_connection(
            &self.connection,
            notification_id,
            read_at,
        )
    }

    fn merge_account_notifications(
        &mut self,
        notifications: &[crate::AccountNotification],
    ) -> Result<(Vec<String>, bool), StoreError> {
        measure_store_call!();
        crate::account_notifications::merge_account_notifications_to_connection(
            &mut self.connection,
            notifications,
        )
    }
}

impl crate::SpaceDocumentJoinInstallStore for SqlcipherLocalUpdateStore {
    fn load_document_join_install(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<crate::DocumentJoinInstall>, StoreError> {
        measure_store_call!();
        crate::load_document_join_install_from_connection(&self.connection, space_id)
    }

    fn list_space_document_join_progress(
        &mut self,
    ) -> Result<Vec<(facets_sync::SpaceId, crate::SpaceDocumentJoinProgress)>, StoreError> {
        measure_store_call!();
        crate::list_space_document_join_progress_from_connection(&self.connection)
    }

    fn load_document_join_bundle_part_digests(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<std::collections::BTreeSet<[u8; 32]>, StoreError> {
        measure_store_call!();
        crate::load_document_join_bundle_part_digests_from_connection(&self.connection, space_id)
    }

    fn stage_document_join_bundle_parts(
        &mut self,
        space_id: &facets_sync::SpaceId,
        parts: Vec<crate::DocumentJoinBundleFetchedPart>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::stage_document_join_bundle_parts_to_connection(&mut self.connection, space_id, parts)
    }

    fn load_next_complete_document_join_bundle(
        &mut self,
        space_id: &facets_sync::SpaceId,
        held_bundle_ids: &std::collections::BTreeSet<[u8; 32]>,
    ) -> Result<Option<crate::CompleteDocumentJoinBundle>, StoreError> {
        measure_store_call!();
        crate::load_next_complete_document_join_bundle_from_connection(
            &self.connection,
            space_id,
            held_bundle_ids,
        )
    }

    fn refuse_document_join_bundle(
        &mut self,
        space_id: &facets_sync::SpaceId,
        bundle_id: &[u8; 32],
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::refuse_document_join_bundle_to_connection(&mut self.connection, space_id, bundle_id)
    }

    fn install_document_join_bundle(
        &mut self,
        install: crate::DocumentJoinBundleInstall,
    ) -> Result<crate::DocumentJoinBundleInstallOutcome, StoreError> {
        measure_store_call!();
        crate::install_document_join_bundle_to_connection(&mut self.connection, install)
    }

    fn finish_complete_document_join_install(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::sync::finish_complete_document_join_install_to_connection(
            &mut self.connection,
            space_id,
        )
    }

    fn begin_held_space_document_join_install(
        &mut self,
        space_id: &facets_sync::SpaceId,
        grant_epoch: u64,
        publication_epoch: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::sync::begin_held_space_document_join_install_to_connection(
            &mut self.connection,
            space_id,
            grant_epoch,
            publication_epoch,
        )
    }

    fn schedule_document_join_install_attempt(
        &mut self,
        space_id: &facets_sync::SpaceId,
        next_attempt_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::schedule_document_join_install_attempt_to_connection(
            &mut self.connection,
            space_id,
            next_attempt_unix_ms,
        )
    }

    fn request_join_bundle_send(
        &mut self,
        space_id: &facets_sync::SpaceId,
        target_epoch: u64,
        recipient: Option<&str>,
    ) -> Result<crate::JoinBundleSendState, StoreError> {
        measure_store_call!();
        crate::sync::request_join_bundle_send_in_connection(
            &mut self.connection,
            space_id,
            target_epoch,
            recipient,
        )
    }

    fn forget_join_bundle_send(
        &mut self,
        space_id: &facets_sync::SpaceId,
        target_epoch: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::sync::forget_join_bundle_send_in_connection(&self.connection, space_id, target_epoch)
    }

    fn upsert_join_bundle_send_obligation(
        &mut self,
        space_id: &facets_sync::SpaceId,
        target_epoch: u64,
        due_at_unix_ms: u64,
        now_unix_ms: u64,
        reverify_spacing_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::sync::upsert_join_bundle_send_obligation_in_connection(
            &mut self.connection,
            space_id,
            target_epoch,
            due_at_unix_ms,
            now_unix_ms,
            reverify_spacing_ms,
        )
    }

    fn join_bundle_reverify_due(&mut self, now_unix_ms: u64) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::sync::join_bundle_reverify_due_in_connection(&self.connection, now_unix_ms)
    }

    fn retire_join_bundle_sends_past_reverify(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::sync::retire_join_bundle_sends_past_reverify_in_connection(
            &self.connection,
            now_unix_ms,
        )
    }

    fn list_due_join_bundle_send_space_ids(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<std::collections::BTreeSet<facets_sync::SpaceId>, StoreError> {
        measure_store_call!();
        crate::sync::list_due_join_bundle_send_space_ids_from_connection(
            &self.connection,
            now_unix_ms,
        )
    }

    fn claim_due_join_bundle_sends(
        &mut self,
        now_unix_ms: u64,
        held_space_ids: &std::collections::BTreeSet<facets_sync::SpaceId>,
    ) -> Result<Vec<crate::StoredJoinBundleSend>, StoreError> {
        measure_store_call!();
        crate::sync::claim_due_join_bundle_sends_in_connection(
            &mut self.connection,
            now_unix_ms,
            held_space_ids,
        )
    }

    fn settle_join_bundle_send(
        &mut self,
        space_id: &facets_sync::SpaceId,
        target_epoch: u64,
        settlement: crate::JoinBundleSendSettlement,
        attempt_count: u64,
        refused_over_byte_cap: bool,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::sync::settle_join_bundle_send_in_connection(
            &self.connection,
            space_id,
            target_epoch,
            settlement,
            attempt_count,
            refused_over_byte_cap,
        )
    }

    fn list_shown_join_bundle_sends(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Vec<crate::StoredJoinBundleSend>, StoreError> {
        measure_store_call!();
        crate::sync::list_shown_join_bundle_sends_from_connection(&self.connection, now_unix_ms)
    }
}

impl crate::AccountRecordContentsStore for SqlcipherLocalUpdateStore {
    fn own_device_sign_out_owed(&mut self, device_id: &str) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::sqlite_stores::sync_step_retry_store::device_sign_out_owed_in_connection(
            &self.connection,
            device_id,
        )
    }

    fn load_recovery_phrase_public_key(
        &mut self,
        account_subject: &str,
    ) -> Result<Option<Vec<u8>>, StoreError> {
        measure_store_call!();
        crate::vault::recovery_phrase_public_key_sql::load_recovery_phrase_public_key_from_connection(
            &self.connection,
            account_subject,
        )
    }

    fn save_recovery_phrase_public_key(
        &mut self,
        account_subject: &str,
        public_key: &[u8],
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::vault::recovery_phrase_public_key_sql::save_recovery_phrase_public_key_in_connection(
            &self.connection,
            account_subject,
            public_key,
        )
    }

    fn load_account_record_contents(
        &mut self,
        kind: facets_crypto::AccountSealedRecordKind,
    ) -> Result<Option<String>, StoreError> {
        measure_store_call!();
        crate::account_record_contents_sql::load_account_record_contents_from_connection(
            &self.connection,
            kind,
        )
    }

    fn save_account_record_contents(
        &mut self,
        kind: facets_crypto::AccountSealedRecordKind,
        contents: &str,
        publication_owed: bool,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::account_record_contents_sql::save_account_record_contents_to_connection(
            &mut self.connection,
            kind,
            contents,
            publication_owed,
        )
    }

    fn own_device_removal(
        &mut self,
        device_id: &str,
        device_list: &str,
        retired_wake_address: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::account_record_contents_sql::own_device_removal_in_connection(
            &mut self.connection,
            device_id,
            device_list,
            retired_wake_address,
        )
    }

    fn save_merged_device_list(
        &mut self,
        device_list: &str,
        retired_wake_addresses: &[String],
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::account_record_contents_sql::save_merged_device_list_to_connection(
            &mut self.connection,
            device_list,
            retired_wake_addresses,
        )
    }

    fn save_device_signed_out(
        &mut self,
        device_id: &str,
        device_list: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::account_record_contents_sql::save_device_signed_out_to_connection(
            &mut self.connection,
            device_id,
            device_list,
        )
    }
}

impl crate::QuickThoughtsStore for SqlcipherLocalUpdateStore {
    fn list_quick_thoughts(&mut self) -> Result<Vec<crate::QuickThought>, StoreError> {
        measure_store_call!();
        crate::quick_thoughts::list_quick_thoughts_from_connection(&self.connection)
    }

    fn capture_quick_thought_with_shell_mutation(
        &mut self,
        thought: crate::QuickThought,
        mutation: NewShellMutationLedgerEntry,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::quick_thoughts::capture_quick_thought_with_shell_mutation_to_connection(
            &mut self.connection,
            &thought,
            &mutation,
        )
    }

    fn dismiss_quick_thought_with_shell_mutation(
        &mut self,
        thought_id: &str,
        dismissed_at: &str,
        mutation: NewShellMutationLedgerEntry,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::quick_thoughts::dismiss_quick_thought_with_shell_mutation_to_connection(
            &mut self.connection,
            thought_id,
            dismissed_at,
            &mutation,
        )
    }

    fn merge_quick_thoughts(
        &mut self,
        thoughts: Vec<crate::QuickThought>,
    ) -> Result<u64, StoreError> {
        measure_store_call!();
        crate::quick_thoughts::merge_quick_thoughts_to_connection(&mut self.connection, &thoughts)
    }
}

impl ShellMutationLedgerStore for SqlcipherLocalUpdateStore {
    fn load_shell_mutation_replay(
        &mut self,
        request: &crate::ShellMutationRequest,
    ) -> Result<Option<StoredShellMutationLedgerEntry>, StoreError> {
        measure_store_call!();
        load_shell_mutation_replay(&self.connection, request)
    }

    fn record_host_mutation_ledger_entry(
        &mut self,
        mutation: NewShellMutationLedgerEntry,
    ) -> Result<StoredShellMutationLedgerEntry, StoreError> {
        measure_store_call!();
        let transaction = self.connection.transaction()?;
        let stored = insert_shell_mutation_ledger_entry_in_transaction(&transaction, &mutation)?;
        transaction.commit()?;
        Ok(stored)
    }
}

impl SpaceDeletionStore for SqlcipherLocalUpdateStore {
    fn delete_space_local_authority_graph(
        &mut self,
        space_id: &facets_sync::SpaceId,
        mutation: Option<&crate::NewShellMutationLedgerEntry>,
    ) -> Result<SpaceDeletionReport, StoreError> {
        measure_store_call!();
        delete_space_local_authority_graph_to_connection(&mut self.connection, space_id, mutation)
    }
}

impl DocumentSearchStore for SqlcipherLocalUpdateStore {
    fn plan_document_search_parts(
        &mut self,
        prepared: &crate::PreparedDocumentSearchRow,
    ) -> Result<crate::DocumentSearchPartPlan, StoreError> {
        measure_store_call!();
        crate::search::plan_document_search_parts(&self.connection, prepared)
    }

    fn apply_document_search_part_batch(
        &mut self,
        prepared: &crate::PreparedDocumentSearchRow,
        batch: &crate::DocumentSearchPartBatch,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        crate::search::apply_document_search_part_batch(&mut self.connection, prepared, batch)
    }

    fn finish_document_search_row(
        &mut self,
        prepared: &crate::PreparedDocumentSearchRow,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::search::finish_document_search_row(&mut self.connection, prepared)
    }

    fn load_document_plaintext_rows(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<DocumentPlaintextRow>, StoreError> {
        measure_store_call!();
        crate::search::load_document_plaintext_rows(&mut self.connection, space_id)
    }

    fn load_stale_document_search_targets(
        &mut self,
    ) -> Result<Vec<crate::StaleDocumentSearchTarget>, StoreError> {
        measure_store_call!();
        crate::search::load_stale_document_search_targets(&self.connection)
    }
}

impl FileSearchStore for SqlcipherLocalUpdateStore {
    fn upsert_file_search_row(
        &mut self,
        row: FileSearchRow,
    ) -> Result<FileSearchRowCount, StoreError> {
        measure_store_call!();
        crate::search::upsert_file_search_row(&mut self.connection, row)
    }

    fn replace_file_search_rows(
        &mut self,
        space_id: &facets_sync::SpaceId,
        rows: Vec<FileSearchRow>,
    ) -> Result<FileSearchRowCount, StoreError> {
        measure_store_call!();
        crate::search::replace_file_search_rows(&mut self.connection, space_id, rows)
    }

    fn replace_file_search_rows_for_file(
        &mut self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
        rows: Vec<FileSearchRow>,
    ) -> Result<FileSearchRowCount, StoreError> {
        measure_store_call!();
        crate::search::replace_file_search_rows_for_file(
            &mut self.connection,
            space_id,
            file_id,
            rows,
        )
    }

    fn delete_file_search_rows_for_file_scope(
        &mut self,
        file_id: &str,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<FileSearchRowCount, StoreError> {
        measure_store_call!();
        crate::search::delete_file_search_rows_for_file_scope(
            &mut self.connection,
            file_id,
            scope_id,
        )
    }

    fn load_file_search_rows(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<FileSearchRow>, StoreError> {
        measure_store_call!();
        crate::search::load_file_search_rows(&mut self.connection, space_id)
    }
}

impl SearchIndexStore for SqlcipherLocalUpdateStore {
    fn replace_space_operational_search_metadata_rows(
        &mut self,
        space_id: &facets_sync::SpaceId,
        rows: Vec<SearchMetadataRow>,
    ) -> Result<SearchIndexRowCount, StoreError> {
        measure_store_call!();
        crate::search::replace_space_operational_search_metadata_rows(
            &mut self.connection,
            space_id,
            rows,
        )
    }

    fn replace_search_metadata_rows(
        &mut self,
        metadata_rows: Vec<SearchMetadataRow>,
    ) -> Result<SearchIndexRowCount, StoreError> {
        measure_store_call!();
        crate::search::replace_search_metadata_rows(&mut self.connection, metadata_rows)
    }

    fn load_search_space_ids(&mut self) -> Result<Vec<facets_sync::SpaceId>, StoreError> {
        measure_store_call!();
        crate::search::load_search_space_ids(&self.connection)
    }

    fn query_search_index(
        &mut self,
        query: SearchIndexQuery,
    ) -> Result<Vec<SearchIndexResultRow>, StoreError> {
        measure_store_call!();
        crate::search::query_search_index(&mut self.connection, query)
    }
}

impl IdentityAssertionPublicationStore for SqlcipherLocalUpdateStore {
    fn ensure_identity_assertion_publication_intent(
        &mut self,
        intent: NewIdentityAssertionPublicationIntent,
    ) -> Result<StoredIdentityAssertionPublicationState, StoreError> {
        measure_store_call!();
        ensure_identity_assertion_publication_intent_in_connection(&mut self.connection, intent)
    }

    fn load_identity_assertion_publication_state(
        &mut self,
        account_subject: &str,
    ) -> Result<Option<StoredIdentityAssertionPublicationState>, StoreError> {
        measure_store_call!();
        load_identity_assertion_publication_state_from_connection(&self.connection, account_subject)
    }

    fn mark_identity_assertion_publication_failed(
        &mut self,
        account_subject: &str,
        reason: &str,
        next_attempt_unix_ms: Option<u64>,
    ) -> Result<StoredIdentityAssertionPublicationState, StoreError> {
        measure_store_call!();
        mark_identity_assertion_publication_failed_in_connection(
            &mut self.connection,
            account_subject,
            reason,
            next_attempt_unix_ms,
        )
    }

    fn mark_identity_assertion_publication_published(
        &mut self,
        account_subject: &str,
        sent_link_challenge_id: Option<&str>,
        sent_compact_jws_token: Option<&str>,
    ) -> Result<Option<StoredIdentityAssertionPublicationState>, StoreError> {
        measure_store_call!();
        mark_identity_assertion_publication_published_in_connection(
            &mut self.connection,
            account_subject,
            sent_link_challenge_id,
            sent_compact_jws_token,
        )
    }

    fn record_pending_link_countersignature_request(
        &mut self,
        account_subject: &str,
        pending: &crate::PendingLinkCountersignature,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        record_pending_link_countersignature_request_in_connection(
            &mut self.connection,
            account_subject,
            pending,
        )
    }

    fn record_link_minted_countersignature(
        &mut self,
        account_subject: &str,
        link_challenge_id: &str,
        compact_jws_token: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        record_link_minted_countersignature_in_connection(
            &mut self.connection,
            account_subject,
            link_challenge_id,
            compact_jws_token,
        )
    }
}
