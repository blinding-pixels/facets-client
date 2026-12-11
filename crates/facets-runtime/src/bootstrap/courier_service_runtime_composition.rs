use crate::sync::CourierServiceRuntimeHost;
impl crate::FacetsRuntime {
    pub(crate) fn courier_service(&self) -> crate::sync::RuntimeCourierService<'_, Self> {
        crate::sync::RuntimeCourierService::new(
            &self.sync,
            self.authority.gate(),
            &self.store,
            &self.diagnostics,
            &self.cloud_session_authority,
            &self.live_sync_session,
            self,
        )
    }
    pub fn sync_service_status(&self) -> crate::RuntimeSyncServiceStatus {
        self.courier_service().sync_service_status()
    }
    pub fn stop_product_sync_service(
        &self,
        reason: &'static str,
    ) -> crate::RuntimeSyncServiceStatus {
        self.courier_service().stop_product_sync_service(reason)
    }
    pub fn resume_product_sync_service_after_cancelled_exit(
        &self,
    ) -> crate::RuntimeSyncServiceStatus {
        self.courier_service()
            .resume_product_sync_service_after_cancelled_exit()
    }
    pub(crate) fn product_sync_service_generation_matches(&self, generation: u64) -> bool {
        self.courier_service()
            .product_sync_service_generation_matches(generation)
    }
    pub fn record_product_sync_waiting_for_relay(
        &self,
        reason: &'static str,
    ) -> crate::RuntimeSyncServiceStatus {
        self.courier_service()
            .record_product_sync_waiting_for_relay(reason)
    }
    pub fn record_product_sync_retrying(
        &self,
        reason: &'static str,
    ) -> crate::RuntimeSyncServiceStatus {
        self.courier_service().record_product_sync_retrying(reason)
    }
    pub(crate) fn settle_product_sync_ready_pass(&self) -> crate::RuntimeSyncServiceStatus {
        self.courier_service().settle_product_sync_ready_pass()
    }
    pub fn locally_authorized_product_sync_contexts(
        &self,
    ) -> Vec<Result<crate::RuntimeProductSyncContext, crate::RuntimeSyncStartError>> {
        self.courier_service()
            .locally_authorized_product_sync_contexts()
    }
    pub fn locally_authorized_sync_route_count(&self) -> usize {
        self.courier_service().locally_authorized_sync_route_count()
    }

    pub(crate) fn locally_authorized_space_grants(
        &self,
    ) -> Result<
        Vec<crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant>,
        crate::RuntimeSyncStartError,
    > {
        self.courier_service().locally_authorized_space_grants()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn complete_self_removal_with_relay_config_async(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
        relay_config: facets_sync::RelayClientConfig,
    ) -> Result<bool, crate::sync::configured_relay_sync::ConfiguredRelaySyncError> {
        self.courier_service()
            .complete_self_removal_with_relay_config_async(
                scope_id,
                stream_id,
                accepted_epoch,
                relay_config,
            )
            .await
    }
    pub(crate) fn clear_cloud_session_if_auth_rejected(
        &self,
        error: Option<&crate::sync::configured_relay_sync::ConfiguredRelaySyncError>,
        cloud_session_fence: &crate::RuntimeCloudSessionRequestFence,
    ) {
        self.courier_service()
            .clear_cloud_session_if_auth_rejected(error, cloud_session_fence)
    }

    pub(crate) fn lock_live_sync_session(
        &self,
    ) -> std::sync::MutexGuard<'_, crate::sync::live::RuntimeLiveSyncSessionSlot> {
        self.courier_service().lock_live_sync_session()
    }

    pub async fn connect_configured_live_sync_session_with_activity_callback_async(
        &self,
        activity_callback: Option<facets_sync::RelayActivityCallback>,
        now_unix_ms: u64,
    ) -> Result<(), crate::RuntimeLiveSyncError> {
        self.courier_service()
            .connect_configured_live_sync_session_with_activity_callback_async(
                activity_callback,
                now_unix_ms,
            )
            .await
    }
    pub fn configured_live_sync_session_connected(&self) -> bool {
        self.courier_service()
            .configured_live_sync_session_connected()
    }

    pub fn disconnect_live_sync_session(&self) -> Result<(), crate::RuntimeLiveSyncError> {
        self.courier_service().disconnect_live_sync_session()
    }
    pub async fn subscribe_live_sync_inbox_async(&self) -> Result<(), crate::RuntimeLiveSyncError> {
        self.courier_service()
            .subscribe_live_sync_inbox_async()
            .await
    }
    pub(crate) fn live_sync_scope_is_subscribed(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> bool {
        self.courier_service()
            .live_sync_scope_is_subscribed(scope_id, stream_id)
    }
    pub async fn drain_live_sync_push_messages_async(
        &self,
        now_unix_ms: u64,
    ) -> Result<crate::RuntimeLiveSyncDrain, crate::RuntimeLiveSyncError> {
        self.courier_service()
            .drain_live_sync_push_messages_async(now_unix_ms)
            .await
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn detached_sync_work_running(&self) -> bool {
        self.sync.space_reconciles_in_flight().any_running()
            || self.sync.account_sync_work_in_flight().any_running()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn run_lane_exchange_async<T>(
        &self,
        transport: &mut T,
        config: crate::RuntimeSyncConfig,
        now_unix_ms: u64,
    ) -> Result<
        crate::RuntimeSyncCycleReport,
        crate::RuntimeSyncCycleError<facets_sync::RelayClientError>,
    >
    where
        T: facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        self.courier_service()
            .run_lane_exchange_async(
                transport,
                config,
                now_unix_ms,
                crate::sync::protocol_cycle::LaneExchangePlan::RECEIVE_AND_SEND,
                None,
            )
            .await
    }

    pub fn unsent_work(
        &self,
    ) -> Result<crate::RuntimeUnsentWork, crate::RuntimeDiagnosticErrorClass> {
        self.courier_service().unsent_work()
    }
    pub fn has_unsent_retryable_work(&self) -> bool {
        self.courier_service().has_unsent_retryable_work()
    }
    pub fn next_due_work_unix_ms(
        &self,
        now_unix_ms: u64,
        after_unix_ms: Option<u64>,
    ) -> Option<u64> {
        self.courier_service()
            .next_due_work_unix_ms(now_unix_ms, after_unix_ms)
    }
    pub fn request_every_lane_pull(&self, now_unix_ms: u64) {
        self.courier_service().request_every_lane_pull(now_unix_ms)
    }
    pub fn request_lane_pulls<'a>(
        &self,
        lanes: impl IntoIterator<Item = (&'a facets_sync::ScopeId, &'a str)>,
        now_unix_ms: u64,
    ) {
        self.courier_service()
            .request_lane_pulls(lanes, now_unix_ms)
    }
    pub fn record_unsent_retryable_work(&self) {
        self.courier_service().record_unsent_retryable_work()
    }
    pub(crate) fn request_document_dependency_catchup(
        &self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        observed_through_relay_sequence: u64,
    ) {
        self.courier_service().request_document_dependency_catchup(
            scope_id,
            lane_id,
            observed_through_relay_sequence,
        )
    }

    pub(crate) fn request_space_catch_up_pulls(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) {
        for (scope_id, stream_id) in self
            .courier_service()
            .request_space_frozen_head_catch_up_pulls(space_id, now_unix_ms)
        {
            self.sync_service_host()
                .request_sync_scope(&scope_id, &stream_id);
        }
    }

    pub fn new_paid_space_billing_intent_id(&self) -> String {
        facets_crypto::generate_prefixed_id("intent").replacen('-', "_", 1)
    }

    pub fn reread_paid_space_billing_on_return(&self) {
        let Some(now_unix_ms) = facets_clock_entropy::positive_unix_time_ms() else {
            return;
        };
        if self.reread_billing_observed_before(now_unix_ms) {
            self.sync_service_host().request_sync();
        }
    }

    pub(crate) fn reread_billing_observed_before(&self, observed_before_unix_ms: u64) -> bool {
        [
            (
                self.spaces()
                    .reread_paid_space_billing_observed_before(observed_before_unix_ms),
                crate::RuntimeDiagnosticStage::PAID_SPACE_BILLING_STATUS,
            ),
            (
                self.account()
                    .reread_account_billing_observed_before(observed_before_unix_ms),
                crate::RuntimeDiagnosticStage::ACCOUNT_BILLING_STATUS,
            ),
        ]
        .into_iter()
        .fold(false, |marked, (reread, stage)| match reread {
            Ok(reread) => marked || reread,
            Err(error) => {
                self.diagnostics.record_runtime_local_failure(
                    "product-sync",
                    stage,
                    error.diagnostic_class(),
                    error.diagnostic_retryable(),
                );
                marked
            }
        })
    }

    pub(crate) fn request_space_invite_admission(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) {
        self.courier_service()
            .request_space_frozen_head_catch_up_pulls(space_id, now_unix_ms);
        if let Err(error) = self.mark_space_invite_admissions_due(space_id, now_unix_ms) {
            self.diagnostics.record_runtime_local_failure(
                "invite-membership-admission",
                crate::RuntimeDiagnosticStage::ADMISSION_SYNC_RESERVATION,
                {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::ADMISSION_SYNC_RESERVATION,
                        &error,
                    );
                    error.diagnostic_class()
                },
                true,
            );
        }
    }

    fn mark_space_invite_admissions_due(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<(), crate::RuntimeStoreAccessError> {
        Ok(self
            .store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?
            .mark_space_invite_admissions_due(space_id, now_unix_ms)?)
    }
}
impl CourierServiceRuntimeHost for crate::FacetsRuntime {
    fn runtime_grant_from_stored(
        &self,
        grant: facets_store::StoredSpaceGrantRecord,
    ) -> Result<crate::SpaceSyncGrant, crate::SecurityFailure> {
        facets_runtime_security_engine::runtime_grant_from_stored(grant)
    }
    fn native_outer_stream_id_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<String, crate::RuntimeStoreAccessError> {
        self.mls().native_outer_stream_id_for_space(space_id)
    }
    fn projected_document_lane_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<crate::SpaceSyncGrant>, crate::RuntimeStoreAccessError> {
        self.projected_document_lane_grant_for_sync_path(scope_id, stream_id)
    }
    fn ensure_product_service_sync_gates(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), crate::RuntimeSyncStartError> {
        self.ensure_product_service_sync_gates(scope_id, stream_id, accepted_epoch)
    }
    fn ensure_membership_lifecycle_sync_gates(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), crate::RuntimeSyncStartError> {
        self.sync_authority_progression()
            .ensure_membership_lifecycle_sync_gates(scope_id, stream_id, accepted_epoch)
    }
    fn report_product_sync_keying_mismatch(&self, stage: crate::RuntimeDiagnosticStage) {
        self.sync_authority_progression()
            .report_product_sync_keying_mismatch(stage)
    }
    fn current_persisted_space_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::RuntimeSyncStartError,
    > {
        self.sync_authority_progression()
            .current_persisted_space_grant_for_sync_path(scope_id, stream_id)
    }
    fn persisted_active_space_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<
        Option<crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant>,
        crate::RuntimeStoreAccessError,
    > {
        self.persisted_active_space_grant_for_sync_path(scope_id, stream_id)
    }
    fn clear_cloud_session_if_fence_current(
        &self,
        fence: &crate::cloud_session::RuntimeCloudSessionRequestFence,
    ) {
        self.cloud_session()
            .clear_cloud_session_if_fence_current(fence)
    }
    fn ensure_cloud_session_request_fence_current(
        &self,
        fence: &crate::cloud_session::RuntimeCloudSessionRequestFence,
    ) -> Result<(), crate::cloud_session::RuntimeCloudSessionError> {
        self.cloud_session()
            .ensure_cloud_session_request_fence_current(fence)
    }
    fn ensure_product_service_sync_can_start(
        &self,
        config: &crate::RuntimeSyncConfig,
    ) -> Result<(), crate::RuntimeSyncStartError> {
        self.ordered_lane_engine()
            .ensure_product_service_sync_can_start(config)
    }
    async fn run_sync_cycle_for_service_generation_async<T>(
        &self,
        transport: &mut T,
        config: crate::RuntimeSyncConfig,
        now_unix_ms: u64,
        generation: u64,
        max_consecutive_drain_batches: usize,
        plan: crate::sync::protocol_cycle::LaneExchangePlan,
    ) -> Result<crate::RuntimeSyncCycleReport, crate::RuntimeSyncCycleError<T::Error>>
    where
        T: facets_sync::AsyncRelayTransport + ?Sized,
    {
        self.run_sync_cycle_for_service_generation_async(
            transport,
            config,
            now_unix_ms,
            generation,
            max_consecutive_drain_batches,
            plan,
        )
        .await
    }
    fn join_bundle_send_activity(
        &self,
    ) -> Result<Vec<crate::RuntimeJoinBundleSendActivity>, facets_store::StoreError> {
        self.spaces().join_bundle_send_activity()
    }
    fn main_store_is_open(&self) -> bool {
        self.main_store_is_open()
    }
    fn due_scope_closed_notice(
        &self,
        now_unix_ms: u64,
    ) -> Result<
        Option<facets_store::StoredScopeClosedNotice>,
        crate::spaces::scope_closed_notice_delivery::NoticeDeliveryError,
    > {
        self.due_scope_closed_notice(now_unix_ms)
    }
    async fn drain_scope_closed_notice_with_transport_async<
        T: crate::AsyncMembershipReconciliationTransport + ?Sized,
    >(
        &self,
        transport: &mut T,
        now_unix_ms: u64,
    ) -> Result<bool, crate::spaces::scope_closed_notice_delivery::NoticeDeliveryError> {
        self.drain_scope_closed_notice_with_transport_async(transport, now_unix_ms)
            .await
    }
    fn pending_account_deletion_relay_step(
        &self,
        now_unix_ms: u64,
    ) -> Result<
        Option<(facets_store::StoredAccountDeletionRequest, bool)>,
        crate::spaces::scope_closed_notice_delivery::NoticeDeliveryError,
    > {
        self.runtime_pending_account_deletion_relay_step(now_unix_ms)
    }
    fn process_identity_assertion_publication(&self, now_unix_ms: u64) -> Option<u64> {
        let report = self
            .identity()
            .process_pending_identity_assertion_publication_against_configured_relay(now_unix_ms);
        if report.state_changed {
            self.sync.note_identity_publication_pending_presentation();
        }
        report.next_attempt_unix_ms
    }
    fn account_deletion_control_plane_headers(
        &self,
        facets_account_id: &str,
    ) -> Result<
        facets_sync::RelayControlPlaneHeaders,
        crate::spaces::scope_closed_notice_delivery::NoticeDeliveryError,
    > {
        self.runtime_account_deletion_control_plane_headers(facets_account_id)
    }
    fn account_deletion_probe_due(
        &self,
    ) -> Result<
        Option<(String, u64)>,
        crate::spaces::scope_closed_notice_delivery::NoticeDeliveryError,
    > {
        self.runtime_account_deletion_probe_due()
    }
    fn record_account_deletion_probe(
        &self,
        facets_account_id: &str,
        outcome: Result<
            facets_sync::relay::transport::account_deletion::AccountDeletionOutcome,
            facets_sync::RelayFailureClass,
        >,
        now_unix_ms: u64,
    ) -> Result<(), crate::spaces::scope_closed_notice_delivery::NoticeDeliveryError> {
        self.runtime_record_account_deletion_probe(facets_account_id, outcome, now_unix_ms)
    }
    fn record_account_deletion_relay_outcome(
        &self,
        request: &facets_store::StoredAccountDeletionRequest,
        outcome: Result<
            facets_sync::relay::transport::account_deletion::AccountDeletionOutcome,
            facets_sync::RelayFailureClass,
        >,
        now_unix_ms: u64,
    ) -> Result<(), crate::spaces::scope_closed_notice_delivery::NoticeDeliveryError> {
        self.runtime_record_account_deletion_relay_outcome(request, outcome, now_unix_ms)
    }
    fn prepare_owned_space_closures(
        &self,
        facets_account_id: &str,
        spaces: &[facets_sync::relay::transport::account_deletion::SoloOwnedSpace],
    ) -> Result<
        Vec<facets_store::StoredOwnedSpaceClosure>,
        crate::spaces::scope_closed_notice_delivery::NoticeDeliveryError,
    > {
        self.runtime_prepare_owned_space_closures(facets_account_id, spaces)
    }
    fn mark_owned_space_closed(
        &self,
        scope_id: &str,
    ) -> Result<(), crate::spaces::scope_closed_notice_delivery::NoticeDeliveryError> {
        self.runtime_mark_owned_space_closed(scope_id)
    }
    fn document_lane_admission_facts(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<
        crate::spaces::projection_snapshots::DocumentLaneAdmissionFacts,
        crate::RuntimeStoreAccessError,
    > {
        self.spaces().document_lane_admission_facts(space_id)
    }
    async fn install_document_join_bundles_async<T>(
        &self,
        transport: &mut T,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<crate::project_documents::project_document_join_installation::DocumentJoinBundleInstallReport, crate::project_documents::project_document_join_installation::DocumentJoinBundleInstallError>
    where
    T: crate::AsyncMembershipReconciliationTransport + facets_sync::AsyncRelayTransport + ?Sized,{
        let installed = self
            .project_documents()
            .install_document_join_bundles_async(transport, space_id, now_unix_ms)
            .await;
        if installed.is_ok() {
            crate::runtime_capabilities::RuntimeReceivedSpaceUpdates::refresh_space_derived_records(
                self, space_id, None,
            );
        }
        installed
    }
    fn request_space_catch_up_read(&self, space_id: &facets_sync::SpaceId, now_unix_ms: u64) {
        self.request_space_catch_up_pulls(space_id, now_unix_ms);
    }
    fn request_account_inbox_check(&self) {
        self.sync_service_host().request_account_inbox();
    }
    async fn publish_account_sealed_record_async<T>(
        &self,
        kind: facets_crypto::AccountSealedRecordKind,
        transport: &mut T,
        now_unix_ms: u64,
    ) -> Result<
        facets_runtime_foundation::AccountRecordPublished,
        facets_runtime_foundation::AccountSealedRecordPublicationError,
    >
    where
        T: crate::AsyncMembershipReconciliationTransport + Send + ?Sized,
    {
        match kind {
            facets_crypto::AccountSealedRecordKind::SpaceDirectory => {
                self.spaces()
                    .publish_space_directory_async(transport, now_unix_ms)
                    .await
            }
            facets_crypto::AccountSealedRecordKind::QuickThoughts => {
                self.shared_surfaces()
                    .publish_quick_thoughts_async(transport)
                    .await
            }
            facets_crypto::AccountSealedRecordKind::Notices => {
                self.shared_surfaces()
                    .publish_notices_async(transport)
                    .await
            }
            facets_crypto::AccountSealedRecordKind::DeviceList => {
                let published = self.account().publish_device_list_async(transport).await;
                self.sync.note_account_settings_pending_presentation();
                if let Err(error) = self.end_remote_authority_if_retired() {
                    error.record_diagnostic(
                        self,
                        crate::RuntimeDiagnosticStage::ACCOUNT_DELETION_SUBMIT,
                    );
                }
                published
            }
            facets_crypto::AccountSealedRecordKind::TrustDecisions => {
                self.account()
                    .publish_trust_decisions_async(transport)
                    .await
            }
            facets_crypto::AccountSealedRecordKind::Invites => {
                self.invites()
                    .publish_account_invites_async(transport, now_unix_ms)
                    .await
            }
            facets_crypto::AccountSealedRecordKind::Profile => {
                self.account().publish_profile_async(transport).await
            }
        }
    }

    fn paid_space_billing_refresh_due(
        &self,
        membership: &crate::SpaceSyncGrant,
    ) -> Result<bool, crate::RuntimeStoreAccessError> {
        self.spaces().paid_space_billing_refresh_due(membership)
    }
    fn record_paid_space_billing_status(
        &self,
        space_id: &facets_sync::SpaceId,
        freeze_reason: Option<facets_sync::RelayFreezeReason>,
        seat_limit: Option<u64>,
        observed_at_unix_ms: u64,
    ) -> Result<bool, crate::RuntimeStoreAccessError> {
        self.spaces().save_paid_space_billing_observation(
            space_id,
            freeze_reason,
            seat_limit,
            observed_at_unix_ms,
        )
    }
    fn space_storage_usage_refresh_due(
        &self,
        membership: &crate::SpaceSyncGrant,
    ) -> Result<bool, crate::RuntimeStoreAccessError> {
        self.spaces().space_storage_usage_refresh_due(membership)
    }
    fn record_space_storage_usage(
        &self,
        space_id: &facets_sync::SpaceId,
        usage: &facets_sync::relay::transport::object_broker::SpaceStorageUsage,
        observed_at_unix_ms: u64,
    ) -> Result<(), crate::RuntimeStoreAccessError> {
        self.spaces()
            .save_space_storage_usage(space_id, usage, observed_at_unix_ms)
    }
    fn account_billing_refresh_due(&self) -> Result<bool, crate::RuntimeStoreAccessError> {
        self.account().account_billing_refresh_due()
    }
    fn record_account_billing_status(
        &self,
        status: facets_sync::AccountBillingStatusResponse,
        observed_at_unix_ms: u64,
    ) -> Result<bool, crate::RuntimeStoreAccessError> {
        let changed = self
            .account()
            .save_account_billing_observation(status, observed_at_unix_ms)?;
        if changed {
            self.sync.note_account_settings_pending_presentation();
        }
        Ok(changed)
    }
    async fn probe_pruned_history_snapshot_async<T>(
        &self,
        transport: &mut T,
        space_id: &facets_sync::SpaceId,
    ) -> Result<
        Option<facets_runtime_foundation::PrunedHistorySnapshot>,
        crate::project_documents::project_document_join_installation::DocumentJoinBundleInstallError,
    >
    where
        T: crate::AsyncMembershipReconciliationTransport + ?Sized,
{
        self.project_documents()
            .probe_pruned_history_snapshot_async(transport, space_id)
            .await
    }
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
    > {
        self.spaces().membership_lifecycle_spaces()
    }
    fn retry_revoked_scope_plaintext_cleanup(
        &self,
    ) -> Result<(), facets_runtime_foundation::FilesRuntimeError> {
        self.files().retry_revoked_scope_plaintext_cleanup()
    }
    async fn catch_up_removed_member<T>(
        &self,
        transport: &mut T,
        config: &crate::RuntimeSyncConfig,
        now_unix_ms: u64,
    ) -> crate::sync::product_sync_progress::SpaceSyncStep
    where
        T: facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + crate::AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        Box::pin(
            self.spaces()
                .catch_up_removed_member(transport, config, now_unix_ms),
        )
        .await
    }
    async fn advance_space_authority<T>(
        &self,
        transport: &mut T,
        config: &crate::RuntimeSyncConfig,
        now_unix_ms: u64,
    ) -> crate::sync::product_sync_progress::SpaceSyncStep
    where
        T: facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + crate::AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        Box::pin(
            self.spaces()
                .advance_space_authority(transport, config, now_unix_ms),
        )
        .await
    }
    async fn step_space_membership_change<T>(
        &self,
        transport: &mut T,
        config: &crate::RuntimeSyncConfig,
        now_unix_ms: u64,
    ) -> crate::sync::product_sync_progress::SpaceSyncStep
    where
        T: facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + crate::AsyncMembershipReconciliationTransport
            + Send
            + ?Sized,
    {
        Box::pin(
            self.spaces()
                .step_space_membership_change(transport, config, now_unix_ms),
        )
        .await
    }
    async fn step_membership_commit_reupload<T>(
        &self,
        transport: &mut T,
        config: &crate::RuntimeSyncConfig,
    ) -> crate::sync::product_sync_progress::SpaceSyncStep
    where
        T: facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + crate::AsyncMembershipReconciliationTransport
            + Send
            + ?Sized,
    {
        Box::pin(
            self.spaces()
                .reupload_retained_membership_commits(transport, config),
        )
        .await
    }
    async fn upload_space_invite<P>(
        &self,
        provider: &P,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> crate::sync::product_sync_progress::SpaceSyncStep
    where
        P: crate::sync::product_sync_progress::SyncProgressTransportProvider,
    {
        let step = self
            .spaces()
            .upload_space_invite(provider, space_id, now_unix_ms)
            .await;
        if matches!(
            step,
            crate::sync::product_sync_progress::SpaceSyncStep::Progressed { .. }
        ) {
            crate::runtime_capabilities::RuntimeRemoteChangePresentation::note_remote_change_pending_presentation(self);
        }
        step
    }
    async fn upload_invite_without_active_space_grant<P>(
        &self,
        now_unix_ms: u64,
        provider: &P,
    ) -> Option<crate::sync::product_sync_progress::SpaceSyncStep>
    where
        P: crate::sync::product_sync_progress::SyncProgressTransportProvider,
    {
        self.invites()
            .upload_invite_without_active_space_grant(now_unix_ms, provider)
            .await
    }
    fn settle_next_expired_invite_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
        space_read_through_unix_ms: Option<u64>,
    ) -> crate::runtime_authority::ExpiredInviteSettlementOutcome {
        facets_sync::run_blocking_in_place(|| {
            self.invites().settle_next_expired_invite_for_space(
                space_id,
                now_unix_ms,
                space_read_through_unix_ms,
            )
        })
    }
    fn deliver_unsent_space_invites(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> crate::sync::product_sync_progress::SpaceSyncStep {
        facets_sync::run_blocking_in_place(|| {
            self.invites()
                .deliver_unsent_space_invites_for_sync_progress(space_id, now_unix_ms)
        })
    }
    fn admit_claimed_space_invites(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> crate::sync::product_sync_progress::SpaceSyncStep {
        facets_sync::run_blocking_in_place(|| {
            self.invites()
                .admit_claimed_space_invites_for_sync_progress(space_id, now_unix_ms)
        })
    }
    fn member_return_awaits_admission(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, crate::sync::product_sync_progress::SpaceSyncStep> {
        facets_sync::run_blocking_in_place(|| {
            self.invites().member_return_awaits_admission(space_id)
        })
    }
    fn refresh_device_key_when_due(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        now_unix_ms: u64,
    ) -> bool {
        self.spaces()
            .refresh_device_key_when_due(scope_id, stream_id, now_unix_ms)
    }
    fn device_key_refresh_due(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        now_unix_ms: u64,
    ) -> bool {
        self.spaces()
            .device_key_refresh_due(scope_id, stream_id, now_unix_ms)
            .is_ok_and(|grant| grant.is_some())
    }
    fn reconcile_own_entry_when_due(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> bool {
        self.spaces()
            .reconcile_own_entry_when_due(scope_id, stream_id)
    }
    fn own_entry_reconcile_due(&self, scope_id: &facets_sync::ScopeId, stream_id: &str) -> bool {
        self.spaces()
            .own_entry_reconcile_due(scope_id, stream_id)
            .is_ok_and(|due| due.is_some())
    }
    fn pre_admitted_invite_expiry_removal_pending(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<bool, crate::RuntimeStoreAccessError> {
        self.invites()
            .pre_admitted_invite_expiry_removal_pending(space_id, now_unix_ms)
    }
    fn document_join_install_attempt_unix_ms(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Option<u64>, crate::RuntimeStoreAccessError> {
        self.project_documents()
            .document_join_install_attempt_unix_ms(space_id, now_unix_ms)
    }
    fn document_join_publication_overdue(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<bool, crate::RuntimeStoreAccessError> {
        self.project_documents()
            .document_join_publication_overdue(space_id, now_unix_ms)
    }
    fn load_sync_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        expected_epoch: Option<u64>,
    ) -> Result<facets_sync::SyncAuthorityState, facets_store::StoreError> {
        self.load_sync_authority(scope_id, stream_id, expected_epoch)
    }
    fn list_file_upload_jobs(
        &self,
    ) -> Result<Vec<facets_store::StoredFileUploadJob>, crate::FilesRuntimeError> {
        self.files.list_file_upload_jobs()
    }
    fn load_file_manifest_row(
        &self,
        file_id: &str,
    ) -> Result<Option<facets_store::StoredFileManifestRow>, crate::FilesRuntimeError> {
        self.files.load_file_manifest_row(file_id)
    }
    fn file_upload_progress_percent(
        &self,
        upload_job: &facets_store::StoredFileUploadJob,
    ) -> Option<u8> {
        self.files.upload_progress_percent(upload_job)
    }
    fn observe_sync_progress_membership(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<
        crate::sync::membership_authority_catchup::MembershipSyncProgressObservation,
        crate::RuntimeSyncStartError,
    > {
        crate::sync::RuntimeSyncAuthorityProgression::lifecycle_observe_sync_progress_membership(
            &(self).sync_authority_progression(),
            scope_id,
            stream_id,
        )
    }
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
            crate::spaces::removed_member_catchup::RemovedMemberCatchupProgress,
            crate::sync::membership_authority_catchup::MembershipAuthorityCatchupError,
        >,
    >
    where
        T: facets_sync::AsyncRelayTransport<Error = facets_sync::RelayClientError>
            + crate::AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        async move {
            crate::spaces::RuntimeSpaces::lifecycle_complete_removed_member_catchup_with_transport_async(&self.spaces(), transport, scope_id, stream_id, accepted_epoch, live_generation).await
        }
    }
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
            + ?Sized,
    {
        async move {
            crate::sync::RuntimeSyncAuthorityProgression::lifecycle_complete_required_authority_catchup_for_sync_progress_with_transport_within_async(&(self).sync_authority_progression(), transport, config, report, budget).await
        }
    }
}
