use super::store_access::validate_runtime_sync_locator;
use crate::bootstrap::store_access::space_authority_in_store;
use crate::bootstrap::store_access::SelectedSpaceGrantAuthority;
use crate::bootstrap::store_access::SpaceGrantAuthorityError;
use crate::cloud_session::{RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError};
use crate::diagnostics::RuntimeOperationErrorDiagnostic;
use crate::runtime_capabilities::RuntimeSpaceAccess;
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind;
use crate::runtime_foundation::space_grant_contracts::{LocalSpaceReadGrant, SpaceSyncGrant};
use crate::sync::product_sync_progress::SyncProgressCoordinator;
use crate::FacetsRuntime;
use crate::RuntimeStoreAccessError;
use crate::RuntimeSyncConfig;
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication;
use facets_store::{OpaqueUpdateCompaction, OpaqueUpdateCompactionReport};
use facets_store::{SpaceAuthorityState, SpaceDeviceState, SpaceGrantState, SpaceMembershipState};

impl facets_runtime_foundation::RuntimeSpaceAuthorityGuard for FacetsRuntime {
    fn held_store_space_authority(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        binding: &RuntimeAccountBinding,
        device_binding_id: Option<&str>,
        action: crate::runtime_foundation::space_grant_contracts::SpaceAuthorityAction<'_>,
    ) -> crate::runtime_foundation::space_grant_contracts::SpaceAuthorityAnswer {
        space_authority_in_store(&self.security, store, binding, device_binding_id, action)
    }
    fn ensure_stream_authority_by_authority(
        &self,
        authority: &facets_sync::SyncAuthorityState,
        check: facets_runtime_foundation::StreamAuthorityCheck,
    ) -> Result<(), facets_runtime_foundation::StreamAuthorityRefusal> {
        self.sync_authority_progression()
            .ensure_stream_authority(authority, check)
    }
}

impl RuntimeSpaceAccess for FacetsRuntime {
    fn authorized_space_grant_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<crate::SpaceSyncGrant, crate::RuntimeStoreAccessError> {
        validate_runtime_sync_locator(&facets_sync::ScopeId::for_space(space_id), space_id)?;
        let state = self.authority.state();
        let (binding, current_device_binding_id) =
            self.space_grant_authority_context().map_err(|reason| {
                RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: reason.into(),
                }
            })?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        self.authorized_space_grant_for_space_in_store(
            store.as_mut(),
            &binding,
            &current_device_binding_id,
            space_id,
            state,
        )
    }
    fn persisted_active_space_grants(
        &self,
    ) -> Result<Vec<SpaceSyncGrant>, crate::RuntimeSyncStartError> {
        self.courier_service().persisted_active_space_grants()
    }

    fn locally_authorized_space_grants(
        &self,
    ) -> Result<
        Vec<crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant>,
        crate::RuntimeSyncStartError,
    > {
        self.locally_authorized_space_grants()
    }

    fn readable_space_ids(
        &self,
    ) -> Result<std::collections::BTreeSet<facets_sync::SpaceId>, RuntimeStoreAccessError> {
        self.readable_space_ids()
    }
    fn ensure_local_store_open(&self) -> Result<(), RuntimeStoreAccessError> {
        self.ensure_local_store_open()
    }
    fn sync_egress_stopped(&self) -> bool {
        self.sync.product_service_is_stopped()
    }

    fn current_space_grant(
        &self,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        RuntimeStoreAccessError,
    > {
        self.current_space_grant()
    }

    fn selected_space_grant_authority(
        &self,
    ) -> Result<SelectedSpaceGrantAuthority, RuntimeStoreAccessError> {
        let grant = self.authority.selected_space_grant()?;
        let (binding, current_device_binding_id) =
            self.space_grant_authority_context().map_err(|reason| {
                RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: reason.into(),
                }
            })?;
        Ok(SelectedSpaceGrantAuthority::from_selected_grant(
            grant,
            binding,
            current_device_binding_id,
        ))
    }

    fn selected_space_grant_in_store(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        authority: SelectedSpaceGrantAuthority,
        state: LocalRuntimeState,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        RuntimeStoreAccessError,
    > {
        let (grant, binding, current_device_binding_id) = authority.into_parts();
        space_authority_in_store(
            &self.security,
            store,
            &binding,
            Some(&current_device_binding_id),
            crate::runtime_foundation::space_grant_contracts::SpaceAuthorityAction::StoredGrant {
                scope_id: &grant.scope_id,
                stream_id: &grant.stream_id,
            },
        )
        .space_authority_grant()
        .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
            state,
            reason: reason.into(),
        })
    }

    fn persisted_active_space_grant_for_stream(
        &self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
    ) -> Result<Option<SpaceSyncGrant>, RuntimeStoreAccessError> {
        self.persisted_active_space_grant_for_stream(space_id, stream_id)
    }

    fn space_grant_authority_context(
        &self,
    ) -> Result<(RuntimeAccountBinding, String), SpaceGrantAuthorityError> {
        self.space_grant_authority_context()
    }

    fn current_local_surface_grant(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        RuntimeStoreAccessError,
    > {
        self.current_local_surface_grant(space_id)
    }

    fn current_local_space_read_grant(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<LocalSpaceReadGrant, RuntimeStoreAccessError> {
        self.current_local_space_read_grant(space_id)
    }

    fn authorize_local_binding_scope(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), RuntimeStoreAccessError> {
        self.authorized_space_grant_for_space(space_id).map(|_| ())
    }

    fn authorize_local_opaque_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<(), RuntimeStoreAccessError> {
        self.authorize_local_opaque_path(scope_id, stream_id)
    }

    fn authorize_local_ydoc_stream_read(
        &self,
        space_id: &facets_sync::SpaceId,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<(), RuntimeStoreAccessError> {
        let access_kind = self.authorize_local_opaque_read_path(space_id, scope_id, stream_id)?;
        let binding = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)?
            .load_surface_binding_by_stream(scope_id, stream_id)
            .map_err(RuntimeStoreAccessError::from)?;
        if access_kind == LocalSpaceReadAccessKind::ActiveMember
            && binding.as_ref().is_some_and(|binding| {
                crate::spaces::projection_snapshots::source_project_id_from_binding(
                    scope_id, binding,
                )
                .is_some()
            })
        {
            self.spaces()
                .ensure_project_document_baseline_ready(space_id)?;
            if self
                .project_documents()
                .arriving_join_document_ids(space_id)?
                .contains(stream_id)
            {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::Store(
                        facets_store::SyncGateReason::DocumentArriving,
                        facets_store::StoreSyncGateCause::Direct,
                    ),
                });
            }
        }
        Ok(())
    }

    fn local_space_read_grant_in_store(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        binding: &RuntimeAccountBinding,
        current_device_binding_id: &str,
        space_id: &facets_sync::SpaceId,
        state: LocalRuntimeState,
    ) -> Result<LocalSpaceReadGrant, RuntimeStoreAccessError> {
        if let Ok(grant) = self.active_space_grant_for_space_in_store(
            store,
            binding,
            current_device_binding_id,
            space_id,
            state,
        ) {
            if store
                .load_document_join_install(space_id)
                .map_err(RuntimeStoreAccessError::from)?
                .is_some_and(|install| {
                    install.joins_space_first_held_at(grant.grant_epoch)
                        && install.space_entries_pending()
                })
            {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: crate::SyncGateRefusal::Store(
                        facets_store::SyncGateReason::SpaceJoining,
                        facets_store::StoreSyncGateCause::Direct,
                    ),
                });
            }
            return Ok(LocalSpaceReadGrant {
                grant,
                access_kind: LocalSpaceReadAccessKind::ActiveMember,
            });
        }

        let authority = store
            .load_space_authority_record(space_id)
            .map_err(RuntimeStoreAccessError::from)?
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantRequired,
            })?;
        let stored = store
            .load_space_grant_record(
                &binding.vault_id,
                &authority.sync_scope_id,
                &authority.sync_stream_id,
            )
            .map_err(RuntimeStoreAccessError::from)?
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantRequired,
            })?;
        if authority.space_id != *space_id
            || stored.space_id.as_deref() != Some(space_id)
            || stored.account_subject != binding.account_id
        {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            });
        }
        let member = store
            .load_space_member_authority_record(space_id, &stored.participant_id)
            .map_err(RuntimeStoreAccessError::from)?
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            })?;
        let device = store
            .load_space_device_authority_record(space_id, &stored.space_device_label)
            .map_err(RuntimeStoreAccessError::from)?
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            })?;
        if member.account_subject != binding.account_id
            || member.participant_id != stored.participant_id
            || device.account_subject != binding.account_id
            || device.device_binding_id != current_device_binding_id
            || device.participant_id != stored.participant_id
        {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            });
        }
        let grant_state = stored.grant_state;
        let grant =
            facets_runtime_security_engine::runtime_grant_from_stored(stored).map_err(|error| {
                RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: error.into(),
                }
            })?;
        if authority.authority_state == SpaceAuthorityState::Closed {
            return Ok(LocalSpaceReadGrant {
                grant,
                access_kind: LocalSpaceReadAccessKind::ClosedSpace,
            });
        }
        let access_kind = match (
            member.membership_state,
            member.revoked_at_epoch,
            device.device_state,
            device.revoked_at_epoch,
            grant_state,
            grant.grant_epoch,
        ) {
            (_, _, _, _, SpaceGrantState::RemovalPending, _) => {
                LocalSpaceReadAccessKind::RemovedMember
            }
            (
                SpaceMembershipState::Revoked,
                Some(member_revoked_at_epoch),
                SpaceDeviceState::Revoked,
                Some(device_revoked_at_epoch),
                SpaceGrantState::Revoked,
                _,
            ) if member_revoked_at_epoch == authority.current_epoch
                && device_revoked_at_epoch == member_revoked_at_epoch
                && grant.grant_epoch <= member_revoked_at_epoch =>
            {
                LocalSpaceReadAccessKind::RemovedMember
            }
            (
                SpaceMembershipState::Active,
                None,
                SpaceDeviceState::Revoked,
                Some(device_revoked_at_epoch),
                SpaceGrantState::Active | SpaceGrantState::Revoked,
                _,
            ) if device_revoked_at_epoch <= authority.current_epoch => {
                LocalSpaceReadAccessKind::RevokedDevice
            }
            _ => {
                let reason = if member.membership_state == SpaceMembershipState::Revoked {
                    crate::SyncGateRefusal::MemberRevoked
                } else if device.device_state == SpaceDeviceState::Revoked {
                    crate::SyncGateRefusal::DeviceRevoked
                } else {
                    crate::SyncGateRefusal::SpaceGrantMismatch
                };
                return Err(RuntimeStoreAccessError::SyncGateFailed { state, reason });
            }
        };
        Ok(LocalSpaceReadGrant { grant, access_kind })
    }
}

impl crate::runtime_capabilities::RuntimeHostLocalRoot for crate::FacetsRuntime {
    fn with_host_local_root<T>(
        &self,
        operation: impl FnOnce(&facets_crypto::LocalRootSecret) -> T,
    ) -> Result<T, crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable>
    {
        self.account().with_host_local_root(operation)
    }
}

impl facets_runtime_foundation::runtime_capabilities::RuntimeInvitedParticipantDerivation
    for crate::FacetsRuntime
{
    fn invited_participant_id(&self, member_registration_token: &[u8]) -> Option<String> {
        facets_runtime_security_engine::invited_participant_id_for_token(member_registration_token)
    }
}

impl facets_runtime_foundation::runtime_capabilities::RuntimeAccountRecordSealing
    for crate::FacetsRuntime
{
    fn open_own_account_record(
        &self,
        kind: facets_crypto::AccountSealedRecordKind,
        revision: u64,
        sealed: &[u8],
    ) -> Result<
        Result<facets_crypto::Zeroizing<Vec<u8>>, facets_crypto::AccountSealedRecordError>,
        crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable,
    > {
        self.account().with_host_local_root(|root| {
            facets_runtime_security_engine::open_own_account_record(root, kind, revision, sealed)
        })
    }
    fn seal_own_account_record(
        &self,
        kind: facets_crypto::AccountSealedRecordKind,
        revision: u64,
        plaintext: &[u8],
    ) -> Result<
        Result<Vec<u8>, facets_crypto::AccountSealedRecordError>,
        crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable,
    > {
        self.account().with_host_local_root(|root| {
            facets_runtime_security_engine::seal_own_account_record(root, kind, revision, plaintext)
        })
    }
    fn own_account_record_locator(
        &self,
        kind: facets_crypto::AccountSealedRecordKind,
    ) -> Result<
        Option<String>,
        crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable,
    > {
        self.account().with_host_local_root(|root| {
            facets_runtime_security_engine::own_account_record_locator(root, kind)
        })
    }
    fn own_account_record_client_mutation_id(
        &self,
        kind: facets_crypto::AccountSealedRecordKind,
        expected_revision: u64,
        plaintext: &[u8],
    ) -> Result<
        String,
        crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable,
    > {
        self.account().with_host_local_root(|root| {
            facets_runtime_security_engine::own_account_record_client_mutation_id(
                root,
                kind,
                expected_revision,
                plaintext,
            )
        })
    }
}

impl crate::runtime_capabilities::RuntimeAccountBootstrapRead for crate::FacetsRuntime {
    fn query_account_bootstrap(
        &self,
    ) -> Result<Option<crate::RuntimeAccountBootstrapSnapshot>, crate::RuntimeStoreAccessError>
    {
        self.account().query_account_bootstrap()
    }
    fn query_account_bootstrap_record(
        &self,
    ) -> Result<
        Option<facets_store::StoredLocalAccountBootstrapRecord>,
        crate::RuntimeStoreAccessError,
    > {
        self.account().query_account_bootstrap_record()
    }
    fn read_stable_bootstrap_manifest(
        &self,
    ) -> Result<Option<facets_store::StoredVaultBootstrapManifest>, crate::RuntimeStoreAccessError>
    {
        self.account().read_stable_bootstrap_manifest()
    }
    fn require_recovery_phrase_record(
        &self,
    ) -> Result<
        facets_store::StoredLocalAccountBootstrapRecord,
        crate::runtime_foundation::command_status::RuntimeCommandReport,
    > {
        self.account().require_recovery_phrase_record()
    }
}

impl crate::runtime_capabilities::RuntimeRelayAccess for crate::FacetsRuntime {
    fn configured_cloud_relay_config_for_sync_context(
        &self,
    ) -> Result<RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError> {
        self.cloud_session()
            .configured_cloud_relay_config_for_sync_context()
    }
    fn configured_sessionless_relay_config(
        &self,
    ) -> Result<Option<facets_sync::RelayClientConfig>, facets_sync::RelayClientError> {
        crate::cloud_session::configured_account_recovery_relay_config()
    }
    fn configured_cloud_relay_config_with_fence(
        &self,
    ) -> impl std::future::Future<
        Output = Result<RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError>,
    > + Send {
        async {
            self.cloud_session()
                .configured_cloud_relay_config_with_fence()
                .await
        }
    }
    fn current_relay_control_plane_headers<E>(
        &self,
    ) -> Result<
        facets_sync::RelayControlPlaneHeaders,
        crate::RuntimeIdentityAssertionPublicationError<E>,
    > {
        self.identity().current_relay_control_plane_headers()
    }
    fn record_runtime_relay_failure(
        &self,
        operation: &'static str,
        stage: crate::RuntimeDiagnosticStage,
        error: &impl crate::InvitePackageRelayFailure,
    ) {
        self.diagnostics.record_runtime_operation_error(
            RuntimeOperationErrorDiagnostic::from_relay_failure_for_operation(
                operation, stage, error,
            ),
        );
    }
    fn configured_relay_http_client(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<facets_sync::HttpRelayClient, facets_sync::RelayClientError> {
        self.sync.configured_relay_http_client(config)
    }
    fn relay_blocking_http_client(
        &self,
    ) -> Result<std::sync::Arc<facets_sync::BlockingRelayHttp>, facets_sync::RelayClientError> {
        self.sync.relay_blocking_http_client()
    }
}

impl crate::runtime_capabilities::RuntimeRemoteAccountAuthority for crate::FacetsRuntime {
    fn ensure_verified_account_for_remote_authority(
        &self,
    ) -> Result<(), crate::RuntimeSyncStartError> {
        self.account()
            .ensure_verified_account_for_remote_authority()
    }
    fn account_over_device_limit(&self) -> bool {
        matches!(self.account().account_over_device_limit(), Ok(true))
    }
}

impl crate::runtime_capabilities::RuntimeProviderAvailability for crate::FacetsRuntime {
    fn provider_available_or_lock_state<'a>(
        &self,
        state: std::sync::MutexGuard<
            'a,
            crate::runtime_foundation::command_status::LocalRuntimeState,
        >,
    ) -> Result<
        std::sync::MutexGuard<'a, crate::runtime_foundation::command_status::LocalRuntimeState>,
        (
            crate::runtime_foundation::command_status::LocalRuntimeState,
            crate::SyncGateRefusal,
        ),
    > {
        self.provider_available_or_lock_state(state)
    }
}

impl crate::runtime_capabilities::RuntimeHostHandoff for crate::FacetsRuntime {
    fn host_handoff_authority_is_live(&self) -> bool {
        self.background().require_live_host_authority().is_ok()
    }

    fn host_handoff(&self) -> Option<crate::NativeHostHandoffLease<'_>> {
        self.host_handoff()
    }
}

impl crate::runtime_capabilities::RuntimeFileCloudSessionFence for crate::FacetsRuntime {
    fn file_cloud_session_fence_verifier<'a>(
        &'a self,
        fence: &'a crate::cloud_session::RuntimeCloudSessionRequestFence,
    ) -> crate::cloud_session::RuntimeCloudSessionFenceVerifier<'a> {
        self.cloud_session()
            .file_cloud_session_fence_verifier(fence)
    }
}

impl crate::runtime_capabilities::RuntimeDeviceAuthorityAccess for crate::FacetsRuntime {
    fn load_local_certified_device_authority_for_participant(
        &self,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
        participant_id: &str,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Result<
        crate::mls::device_authority::LocalCertifiedDeviceAuthority,
        crate::RuntimeStoreAccessError,
    > {
        self.mls()
            .load_local_certified_device_authority_for_participant(
                account_subject,
                device_id,
                device_binding_id,
                participant_id,
                state,
            )
    }

    fn current_local_device_id_for_state(
        &self,
        account_subject: &str,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Result<String, crate::RuntimeStoreAccessError> {
        self.mls()
            .current_local_device_id_for_state(account_subject, state)
    }
    fn load_local_device_authority_signer(
        &self,
        account_subject: &str,
        device_binding_id: &str,
        scope_id: &facets_sync::ScopeId,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Result<(Vec<u8>, facets_crypto::OpenMlsDeviceSigningKeyPair), crate::RuntimeStoreAccessError>
    {
        self.mls().load_local_device_authority_signer(
            account_subject,
            device_binding_id,
            scope_id,
            state,
        )
    }
}

impl crate::runtime_capabilities::RuntimeLocalOpaquePublicationAccess for crate::FacetsRuntime {
    fn prepare_publish_authorized_local_opaque_update(
        &self,
        update: facets_store::NewOpaqueUpdate,
    ) -> Result<crate::mls::local_publish::PreparedLocalOpaquePublish, crate::RuntimeStoreAccessError>
    {
        self.mls()
            .prepare_publish_authorized_local_opaque_update(update)
    }
}

impl crate::runtime_capabilities::RuntimeDerivedStreamAccess for crate::FacetsRuntime {
    fn enroll_derived_sync_stream(
        &self,
        space_id: &facets_sync::SpaceId,
        derived_stream_id: &str,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::RuntimeStoreAccessError,
    > {
        self.enroll_derived_sync_stream(space_id, derived_stream_id)
    }
    fn list_local_surface_bindings(
        &self,
        space_id: &facets_sync::SpaceId,
        binding_key_prefix: &str,
    ) -> Result<Vec<facets_store::StoredSurfaceBinding>, crate::RuntimeStoreAccessError> {
        self.list_local_surface_bindings(space_id, binding_key_prefix)
    }
}

impl crate::runtime_capabilities::RuntimeIdentityAssertionAccess for crate::FacetsRuntime {
    fn countersigned_identity_assertion_bytes_for_runtime(
        &self,
        account_subject: &str,
    ) -> Result<
        Vec<u8>,
        crate::RuntimeIdentityAssertionPublicationError<facets_sync::RelayClientError>,
    > {
        self.identity()
            .countersigned_identity_assertion_bytes_for_runtime(account_subject)
    }
    fn fetch_published_countersigned_identity_assertion_with_transport<T>(
        &self,
        transport: &mut T,
        account_subject: &str,
    ) -> Result<Vec<u8>, crate::RuntimeIdentityAssertionPublicationError<T::Error>>
    where
        T: crate::IdentityAssertionPublicationTransport + ?Sized,
    {
        self.identity()
            .fetch_published_countersigned_identity_assertion_with_transport(
                transport,
                account_subject,
            )
    }
}

impl crate::runtime_capabilities::RuntimeMlsApplicationCommitAccess for crate::FacetsRuntime {
    fn commit_generic_openmls_sync_application(
        &self,
        processed: ProcessedOpenMlsSyncApplication,
        relay_sequence: u64,
        origin_id: &str,
    ) -> Result<facets_store::ReceivedMlsApplicationOutcome, facets_store::StoreError> {
        self.mls()
            .commit_generic_openmls_sync_application(processed, relay_sequence, origin_id)
    }
    fn commit_openmls_sync_application_without_effect(
        &self,
        processed: ProcessedOpenMlsSyncApplication,
        relay_sequence: u64,
    ) -> Result<facets_store::ReceivedMlsApplicationOutcome, facets_store::StoreError> {
        self.mls()
            .commit_openmls_sync_application_without_effect(processed, relay_sequence)
    }
}

impl crate::runtime_capabilities::RuntimeYdocMaintenanceAccess for FacetsRuntime {
    fn maintain_local_ydoc_history_after_save(&self, saved: &facets_store::StoredOpaqueUpdate) {
        let request = OpaqueUpdateCompaction {
            scope_id: saved.scope_id.clone(),
            stream_id: saved.stream_id.clone(),
        };
        match self.compact_opaque_update_history(request) {
            Err(error) => {
                if let crate::RuntimeStoreAccessError::Store(
                    store_error @ facets_store::StoreError::Validation(
                        facets_store::StoreValidationFailure::OpaqueUpdateBaselinePrefixInvalid {
                            cause,
                        },
                    ),
                ) = &error
                {
                    if *cause != facets_store::StoreOpaqueBaselineSequenceCause::Direct {
                        self.diagnostics.record_runtime_local_failure(
                            "product-sync",
                            crate::RuntimeDiagnosticStage::YDOC_LOCAL_COMPACTION,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::YDOC_LOCAL_COMPACTION,
                                    store_error,
                                );
                                facets_runtime_foundation::runtime_sync_store_error_class(
                                    store_error,
                                )
                            },
                            false,
                        );
                    }
                }
                self.diagnostics.record_runtime_sync_transition(
                    crate::RuntimeDiagnosticStage::YDOC_LOCAL_COMPACTION,
                    error.reason(),
                );
            }
            Ok(OpaqueUpdateCompactionReport::QuarantinedComposition(quarantine)) => {
                if let Some(error) = &quarantine.composition_failure {
                    self.diagnostics.record_runtime_local_failure(
                        "product-sync",
                        crate::RuntimeDiagnosticStage::YDOC_LOCAL_COMPOSITION_QUARANTINE,
                        {
                            self.diagnostics.record_store_error_causes(
                                crate::RuntimeDiagnosticStage::YDOC_LOCAL_COMPOSITION_QUARANTINE,
                                error,
                            );
                            facets_runtime_foundation::runtime_sync_store_error_class(error)
                        },
                        false,
                    );
                }
                self.diagnostics.record_runtime_sync_transition(
                    crate::RuntimeDiagnosticStage::YDOC_LOCAL_COMPOSITION_QUARANTINE,
                    quarantine.reason.unwrap_or("ydoc-baseline-unverifiable"),
                );
            }
            Ok(OpaqueUpdateCompactionReport::NotDue)
            | Ok(OpaqueUpdateCompactionReport::Applied(_)) => {}
        }
    }
}

impl crate::runtime_capabilities::RuntimeReplayDiagnosticsAccess for FacetsRuntime {
    fn diagnose_replay_store_result<T, E: Clone + Into<crate::RuntimeStoreAccessError>>(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        result: Result<T, E>,
        context: crate::RuntimeDiagnosticErrorClass,
    ) -> Result<T, E> {
        if let Err(error) = &result {
            let error: crate::RuntimeStoreAccessError = error.clone().into();
            self.diagnostics
                .record_store_access_error_causes(stage, &error);
            self.diagnostics.record_runtime_local_cause(
                stage,
                context,
                crate::RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(
                    &error,
                ),
                false,
            );
            self.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::from_sync_store_failure(
                    stage, &error,
                ),
            );
        }
        result
    }
}

impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess for FacetsRuntime {
    fn sync_service_status(&self) -> crate::RuntimeSyncServiceStatus {
        self.sync_service_status()
    }
    fn record_runtime_store_error_causes(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: &facets_store::StoreError,
    ) {
        self.diagnostics.record_store_error_causes(stage, error);
    }
    fn record_runtime_operation_error(
        &self,
        event: crate::diagnostics::RuntimeOperationErrorDiagnostic,
    ) {
        self.diagnostics.record_runtime_operation_error(event)
    }
}

impl crate::runtime_capabilities::RuntimeRemoteChangePresentation for FacetsRuntime {
    fn note_remote_change_pending_presentation(&self) {
        self.sync.note_remote_change_pending_presentation()
    }
}

impl facets_runtime_foundation::runtime_capabilities::RuntimeOwnDeviceSignOutAccess
    for FacetsRuntime
{
    fn devices_this_device_is_removing(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
    ) -> Result<Vec<String>, facets_store::StoreError> {
        crate::sync::own_device_sign_out::devices_this_device_is_removing(store)
    }
    fn owe_account_checks_in(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        checks: &[facets_store::AccountCheck],
    ) -> Result<(), facets_store::StoreError> {
        crate::sync::own_device_sign_out::owe_account_checks_in(store, checks)
    }
    fn sign_out_removed_device<'a, T>(
        &self,
        transport: &'a mut T,
        device_id: &'a str,
    ) -> facets_runtime_foundation::MembershipReconciliationFuture<'a, ()>
    where
        T: crate::AsyncMembershipReconciliationTransport + ?Sized,
    {
        crate::sync::own_device_sign_out::sign_out_removed_device(transport, device_id)
    }
}

impl crate::runtime_capabilities::RuntimeSyncProgressCourierAccess for FacetsRuntime {
    fn set_periodic_pull_deadline(&self, config: &RuntimeSyncConfig, deadline_unix_ms: u64) {
        SyncProgressCoordinator::new((self).courier_service())
            .set_periodic_pull_deadline(config, deadline_unix_ms)
    }
}
