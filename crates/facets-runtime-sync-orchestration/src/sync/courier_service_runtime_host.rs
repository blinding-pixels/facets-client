pub trait CourierServiceRuntimeHost:
    facets_runtime_foundation::RuntimeSpaceAccess
    + facets_runtime_foundation::RuntimeRemoteAccountAuthority
    + facets_runtime_foundation::RuntimeRelayAccess
{
    fn runtime_grant_from_stored(
        &self,
        grant: facets_store::StoredSpaceGrantRecord,
    ) -> Result<crate::SpaceSyncGrant, crate::SecurityFailure>;

    fn native_outer_stream_id_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<String, crate::RuntimeStoreAccessError>;
    fn projected_document_lane_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<crate::SpaceSyncGrant>, crate::RuntimeStoreAccessError>;
    fn ensure_product_service_sync_gates(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), crate::RuntimeSyncStartError>;
    fn ensure_membership_lifecycle_sync_gates(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), crate::RuntimeSyncStartError>;
    fn report_product_sync_keying_mismatch(&self, stage: crate::RuntimeDiagnosticStage);
    fn current_persisted_space_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::RuntimeSyncStartError,
    >;
    fn persisted_active_space_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<
        Option<crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant>,
        crate::RuntimeStoreAccessError,
    >;
    fn clear_cloud_session_if_fence_current(
        &self,
        fence: &facets_runtime_foundation::cloud_session::types::RuntimeCloudSessionRequestFence,
    );
    fn ensure_cloud_session_request_fence_current(
        &self,
        fence: &facets_runtime_foundation::cloud_session::types::RuntimeCloudSessionRequestFence,
    ) -> Result<(), facets_runtime_foundation::cloud_session::types::RuntimeCloudSessionError>;
    fn ensure_product_service_sync_can_start(
        &self,
        config: &crate::RuntimeSyncConfig,
    ) -> Result<(), crate::RuntimeSyncStartError>;
    fn run_sync_cycle_for_service_generation_async<T>(
        &self,
        transport: &mut T,
        config: crate::RuntimeSyncConfig,
        now_unix_ms: u64,
        generation: u64,
        max_consecutive_drain_batches: usize,
        plan: crate::sync::protocol_cycle::LaneExchangePlan,
    ) -> impl std::future::Future<
        Output = Result<crate::RuntimeSyncCycleReport, crate::RuntimeSyncCycleError<T::Error>>,
    >
    where
        T: facets_sync::AsyncRelayTransport + ?Sized;
    fn join_bundle_send_activity(
        &self,
    ) -> Result<Vec<crate::RuntimeJoinBundleSendActivity>, facets_store::StoreError>;
    fn main_store_is_open(&self) -> bool;
    fn due_scope_closed_notice(
        &self,
        now_unix_ms: u64,
    ) -> Result<
        Option<facets_store::StoredScopeClosedNotice>,
        facets_runtime_foundation::NoticeDeliveryError,
    >;
    fn drain_scope_closed_notice_with_transport_async<
        T: crate::AsyncMembershipReconciliationTransport + ?Sized,
    >(
        &self,
        transport: &mut T,
        now_unix_ms: u64,
    ) -> impl std::future::Future<Output = Result<bool, facets_runtime_foundation::NoticeDeliveryError>>;
    fn pending_account_deletion_relay_step(
        &self,
        now_unix_ms: u64,
    ) -> Result<
        Option<(facets_store::StoredAccountDeletionRequest, bool)>,
        facets_runtime_foundation::NoticeDeliveryError,
    >;
    fn process_identity_assertion_publication(&self, now_unix_ms: u64) -> Option<u64>;
    fn account_deletion_control_plane_headers(
        &self,
        facets_account_id: &str,
    ) -> Result<facets_sync::RelayControlPlaneHeaders, facets_runtime_foundation::NoticeDeliveryError>;
    fn account_deletion_probe_due(
        &self,
    ) -> Result<Option<(String, u64)>, facets_runtime_foundation::NoticeDeliveryError>;
    fn record_account_deletion_probe(
        &self,
        facets_account_id: &str,
        outcome: Result<
            facets_sync::relay::transport::account_deletion::AccountDeletionOutcome,
            facets_sync::RelayFailureClass,
        >,
        now_unix_ms: u64,
    ) -> Result<(), facets_runtime_foundation::NoticeDeliveryError>;
    fn record_account_deletion_relay_outcome(
        &self,
        request: &facets_store::StoredAccountDeletionRequest,
        outcome: Result<
            facets_sync::relay::transport::account_deletion::AccountDeletionOutcome,
            facets_sync::RelayFailureClass,
        >,
        now_unix_ms: u64,
    ) -> Result<(), facets_runtime_foundation::NoticeDeliveryError>;
    fn prepare_owned_space_closures(
        &self,
        facets_account_id: &str,
        spaces: &[facets_sync::relay::transport::account_deletion::SoloOwnedSpace],
    ) -> Result<
        Vec<facets_store::StoredOwnedSpaceClosure>,
        facets_runtime_foundation::NoticeDeliveryError,
    >;
    fn mark_owned_space_closed(
        &self,
        scope_id: &str,
    ) -> Result<(), facets_runtime_foundation::NoticeDeliveryError>;
    fn document_lane_admission_facts(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<facets_runtime_foundation::DocumentLaneAdmissionFacts, crate::RuntimeStoreAccessError>;
    fn install_document_join_bundles_async<T>(
        &self,
        transport: &mut T,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> impl std::future::Future<
        Output = Result<
            facets_runtime_foundation::DocumentJoinBundleInstallReport,
            facets_runtime_foundation::DocumentJoinBundleInstallError,
        >,
    >
    where
        T: crate::AsyncMembershipReconciliationTransport
            + facets_sync::AsyncRelayTransport
            + ?Sized;
    fn request_space_catch_up_read(&self, space_id: &facets_sync::SpaceId, now_unix_ms: u64);
    fn request_account_inbox_check(&self);
    fn publish_account_sealed_record_async<T>(
        &self,
        kind: facets_crypto::AccountSealedRecordKind,
        transport: &mut T,
        now_unix_ms: u64,
    ) -> impl std::future::Future<
        Output = Result<crate::AccountRecordPublished, crate::AccountSealedRecordPublicationError>,
    > + Send
    where
        T: crate::AsyncMembershipReconciliationTransport + Send + ?Sized;

    fn paid_space_billing_refresh_due(
        &self,
        membership: &crate::SpaceSyncGrant,
    ) -> Result<bool, crate::RuntimeStoreAccessError>;
    fn record_paid_space_billing_status(
        &self,
        space_id: &facets_sync::SpaceId,
        freeze_reason: Option<facets_sync::RelayFreezeReason>,
        seat_limit: Option<u64>,
        observed_at_unix_ms: u64,
    ) -> Result<bool, crate::RuntimeStoreAccessError>;
    fn account_billing_refresh_due(&self) -> Result<bool, crate::RuntimeStoreAccessError>;
    fn record_account_billing_status(
        &self,
        status: facets_sync::AccountBillingStatusResponse,
        observed_at_unix_ms: u64,
    ) -> Result<bool, crate::RuntimeStoreAccessError>;
    fn space_storage_usage_refresh_due(
        &self,
        membership: &crate::SpaceSyncGrant,
    ) -> Result<bool, crate::RuntimeStoreAccessError>;
    fn record_space_storage_usage(
        &self,
        space_id: &facets_sync::SpaceId,
        usage: &facets_sync::relay::transport::object_broker::SpaceStorageUsage,
        observed_at_unix_ms: u64,
    ) -> Result<(), crate::RuntimeStoreAccessError>;
    fn probe_pruned_history_snapshot_async<T>(
        &self,
        transport: &mut T,
        space_id: &facets_sync::SpaceId,
    ) -> impl std::future::Future<
        Output = Result<
            Option<facets_runtime_foundation::PrunedHistorySnapshot>,
            facets_runtime_foundation::DocumentJoinBundleInstallError,
        >,
    >
    where
        T: crate::AsyncMembershipReconciliationTransport + ?Sized;
    fn membership_lifecycle_spaces(
        &self,
    ) -> Result<
        Vec<(
            facets_sync::SpaceId,
            Result<
                crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
                crate::RuntimeSyncStartError,
            >,
        )>,
        crate::RuntimeSyncStartError,
    >;
    fn retry_revoked_scope_plaintext_cleanup(
        &self,
    ) -> Result<(), facets_runtime_foundation::FilesRuntimeError>;
    fn catch_up_removed_member<T>(
        &self,
        transport: &mut T,
        config: &crate::RuntimeSyncConfig,
        now_unix_ms: u64,
    ) -> impl std::future::Future<Output = facets_runtime_foundation::SpaceSyncStep>
    where
        T: facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + crate::AsyncMlsArtifactReadTransport
            + Send
            + ?Sized;
    fn advance_space_authority<T>(
        &self,
        transport: &mut T,
        config: &crate::RuntimeSyncConfig,
        now_unix_ms: u64,
    ) -> impl std::future::Future<Output = facets_runtime_foundation::SpaceSyncStep>
    where
        T: facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + crate::AsyncMlsArtifactReadTransport
            + Send
            + ?Sized;
    fn step_space_membership_change<T>(
        &self,
        transport: &mut T,
        config: &crate::RuntimeSyncConfig,
        now_unix_ms: u64,
    ) -> impl std::future::Future<Output = facets_runtime_foundation::SpaceSyncStep>
    where
        T: facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + crate::AsyncMembershipReconciliationTransport
            + Send
            + ?Sized;
    fn step_membership_commit_reupload<T>(
        &self,
        transport: &mut T,
        config: &crate::RuntimeSyncConfig,
    ) -> impl std::future::Future<Output = facets_runtime_foundation::SpaceSyncStep>
    where
        T: facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + crate::AsyncMembershipReconciliationTransport
            + Send
            + ?Sized;
    fn upload_space_invite<P>(
        &self,
        provider: &P,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> impl std::future::Future<Output = facets_runtime_foundation::SpaceSyncStep>
    where
        P: crate::sync::product_sync_progress::SyncProgressTransportProvider;
    fn upload_invite_without_active_space_grant<P>(
        &self,
        now_unix_ms: u64,
        provider: &P,
    ) -> impl std::future::Future<Output = Option<facets_runtime_foundation::SpaceSyncStep>>
    where
        P: crate::sync::product_sync_progress::SyncProgressTransportProvider;
    fn settle_next_expired_invite_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
        space_read_through_unix_ms: Option<u64>,
    ) -> facets_runtime_foundation::ExpiredInviteSettlementOutcome;
    fn deliver_unsent_space_invites(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> facets_runtime_foundation::SpaceSyncStep;
    fn admit_claimed_space_invites(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> facets_runtime_foundation::SpaceSyncStep;
    fn member_return_awaits_admission(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, facets_runtime_foundation::SpaceSyncStep>;
    fn refresh_device_key_when_due(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        now_unix_ms: u64,
    ) -> bool;
    fn device_key_refresh_due(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        now_unix_ms: u64,
    ) -> bool;
    fn reconcile_own_entry_when_due(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> bool;
    fn own_entry_reconcile_due(&self, scope_id: &facets_sync::ScopeId, stream_id: &str) -> bool;
    fn pre_admitted_invite_expiry_removal_pending(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<bool, crate::RuntimeStoreAccessError>;
    fn document_join_install_attempt_unix_ms(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Option<u64>, crate::RuntimeStoreAccessError>;
    fn document_join_publication_overdue(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<bool, crate::RuntimeStoreAccessError>;
    fn load_sync_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        expected_epoch: Option<u64>,
    ) -> Result<facets_sync::SyncAuthorityState, facets_store::StoreError>;
    fn list_file_upload_jobs(
        &self,
    ) -> Result<Vec<facets_store::StoredFileUploadJob>, crate::FilesRuntimeError>;
    fn load_file_manifest_row(
        &self,
        file_id: &str,
    ) -> Result<Option<facets_store::StoredFileManifestRow>, crate::FilesRuntimeError>;
    fn file_upload_progress_percent(
        &self,
        upload_job: &facets_store::StoredFileUploadJob,
    ) -> Option<u8>;
    fn observe_sync_progress_membership(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<
        crate::sync::membership_authority_catchup::MembershipSyncProgressObservation,
        crate::RuntimeSyncStartError,
    >;
    #[cfg(any(test, feature = "test-support"))]
    fn complete_removed_member_catchup_with_transport_async<T>(
        &self,
        transport: &mut T,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
        live_generation: Option<u64>,
    ) -> impl std::future::Future<
        Output = Result<
            facets_runtime_foundation::RemovedMemberCatchupProgress,
            crate::sync::membership_authority_catchup::MembershipAuthorityCatchupError,
        >,
    >
    where
        T: facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + crate::AsyncMlsArtifactReadTransport
            + Send
            + ?Sized;
    fn complete_required_authority_catchup_for_sync_progress_with_transport_within_async<T>(
        &self,
        transport: &mut T,
        config: &crate::RuntimeSyncConfig,
        report: &mut crate::RuntimeSyncCycleReport,
        budget: &mut crate::sync::product_sync_progress::RecoveryWallBudget,
    ) -> impl std::future::Future<
        Output = Result<
            crate::sync::membership_authority_catchup::RequiredAuthorityCatchupOutcome,
            crate::sync::product_sync_progress::SyncProgressExecutorHandoff,
        >,
    >
    where
        T: facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + crate::AsyncMlsArtifactReadTransport
            + Send
            + ?Sized;
}
