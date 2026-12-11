use super::{AuthorityChecksRuntimeHost, RuntimeAuthorityChecks};
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::FilesAuthorityError;
use facets_runtime_foundation::membership_policy::MembershipLifecycle;

pub(super) use facets_runtime_foundation::runtime_authority::FileAuthorityContext;
use facets_runtime_foundation::runtime_authority::FileAuthorityPurpose;

impl<H: AuthorityChecksRuntimeHost + ?Sized> RuntimeAuthorityChecks<'_, H> {
    pub fn current_file_authority_context_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<FileAuthorityContext, FilesAuthorityError> {
        self.current_file_authority_context_for_path(
            Some(space_id),
            None,
            FileAuthorityPurpose::Act,
        )
    }

    pub fn current_file_authority_context(
        &self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<FileAuthorityContext, FilesAuthorityError> {
        self.current_file_authority_context_for_path(
            None,
            Some(scope_id),
            FileAuthorityPurpose::Act,
        )
    }

    pub fn current_file_read_authority_context(
        &self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<FileAuthorityContext, FilesAuthorityError> {
        self.current_file_authority_context_for_path(
            None,
            Some(scope_id),
            FileAuthorityPurpose::Read,
        )
    }

    fn current_file_authority_context_for_path(
        &self,
        expected_space_id: Option<&facets_sync::SpaceId>,
        expected_scope_id: Option<&facets_sync::ScopeId>,
        purpose: FileAuthorityPurpose,
    ) -> Result<FileAuthorityContext, FilesAuthorityError> {
        let requester = self.current_file_requester()?;
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error)
        })?;
        self.file_authority_context_in_store(
            store.as_mut(),
            &requester,
            expected_space_id,
            expected_scope_id,
            purpose,
        )
    }

    pub fn file_authority_context_for_scope_in_store(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        requester: &(RuntimeAccountBinding, String),
        scope_id: &facets_sync::ScopeId,
        purpose: FileAuthorityPurpose,
    ) -> Result<FileAuthorityContext, FilesAuthorityError> {
        self.file_authority_context_in_store(store, requester, None, Some(scope_id), purpose)
    }

    pub fn current_file_requester(
        &self,
    ) -> Result<(RuntimeAccountBinding, String), FilesAuthorityError> {
        let state = self
            .authority
            .lock_state()
            .map_err(|std::sync::PoisonError { .. }| {
                FilesAuthorityError::RuntimeUnavailable(
                    crate::SyncGateRefusal::RuntimeStateUnavailable,
                )
            })?;
        let state = match state.provider_available_or_lock_state(self.host) {
            Ok(state) => state,
            Err((_, reason)) => {
                return Err(match reason {
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::ProviderUnavailable,
                    ) => FilesAuthorityError::ProviderUnavailable,
                    reason => FilesAuthorityError::RuntimeUnavailable(reason),
                });
            }
        };
        if *state == LocalRuntimeState::Locked {
            return Err(FilesAuthorityError::LocalUnlockRequired);
        }
        if *state == LocalRuntimeState::Error {
            return Err(FilesAuthorityError::RuntimeUnavailable(
                crate::SyncGateRefusal::RuntimeError,
            ));
        }
        drop(state);

        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(|error| FilesAuthorityError::AccountVerificationRequired(error.into()))?;
        let binding = current_file_binding(
            &self
                .authority
                .lock_account_binding()
                .map_err(|std::sync::PoisonError { .. }| {
                    FilesAuthorityError::AccountBindingRequired
                })?
                .clone(),
        )?;
        let state = self
            .authority
            .lock_state()
            .map_err(|std::sync::PoisonError { .. }| {
                FilesAuthorityError::RuntimeUnavailable(
                    crate::SyncGateRefusal::RuntimeStateUnavailable,
                )
            })?;
        let state = match state.provider_available_or_lock_state(self.host) {
            Ok(state) => state,
            Err((_, reason)) => {
                return Err(match reason {
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::ProviderUnavailable,
                    ) => FilesAuthorityError::ProviderUnavailable,
                    reason => FilesAuthorityError::RuntimeUnavailable(reason),
                });
            }
        };
        if *state == LocalRuntimeState::Locked {
            return Err(FilesAuthorityError::LocalUnlockRequired);
        }
        if *state == LocalRuntimeState::Error {
            return Err(FilesAuthorityError::RuntimeUnavailable(
                crate::SyncGateRefusal::RuntimeError,
            ));
        }
        let current_state = *state;
        drop(state);

        if !matches!(
            current_state,
            LocalRuntimeState::LocalStoreOpen
                | LocalRuntimeState::SyncEnrolled
                | LocalRuntimeState::RuntimeMaterialReady
        ) {
            return Err(FilesAuthorityError::LocalStoreRequired(current_state));
        }
        let provider_context = self
            .host
            .authority_checks_provider_context()
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_AUTHORITY_FILES_PROVIDER_CONTEXT, error.security_failure_diagnostic_class(), false); FilesAuthorityError::ProviderUnavailable })?;
        if provider_context.account_subject != binding.account_id {
            return Err(FilesAuthorityError::AccountBindingRequired);
        }
        Ok((binding, provider_context.device_binding_id))
    }

    fn file_authority_context_in_store(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        (binding, device_binding_id): &(RuntimeAccountBinding, String),
        expected_space_id: Option<&facets_sync::SpaceId>,
        expected_scope_id: Option<&facets_sync::ScopeId>,
        purpose: FileAuthorityPurpose,
    ) -> Result<FileAuthorityContext, FilesAuthorityError> {
        if expected_space_id.is_none() && expected_scope_id.is_none() {
            return Err(FilesAuthorityError::SpaceGrantRequired);
        }
        let grant = self.stored_space_grant_for_files(
            &mut *store,
            binding,
            expected_space_id,
            expected_scope_id,
        )?;
        let space_authority = store
            .load_space_authority_record(&grant.space_id)
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_AUTHORITY_FILES_SPACE_RECORD_LOAD, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false);
                FilesAuthorityError::RuntimeUnavailable(crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::StoreUnavailable,
                ))
            })?
            .ok_or(FilesAuthorityError::SpaceGrantRequired)?;
        if space_authority.sync_scope_id != grant.scope_id
            || space_authority.sync_stream_id != grant.stream_id
        {
            return Err(self.space_grant_mismatch(
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_ROUTE_MISMATCH,
            ));
        }
        if space_authority.accepted_epoch < grant.accepted_epoch {
            return Err(self.space_grant_mismatch(
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_EPOCH_MISMATCH,
            ));
        }
        if purpose == FileAuthorityPurpose::Read
            && space_authority.authority_state == facets_store::SpaceAuthorityState::Closed
        {
            let read = self
                .host
                .local_space_read_grant_in_store(
                    &mut *store,
                    binding,
                    device_binding_id,
                    &grant.space_id,
                    LocalRuntimeState::LocalStoreOpen,
                )
                .map_err(|error| file_authority_error_from_space_grant_reason(error.into()))?;
            if read.access_kind
                != crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind::ClosedSpace
                || read.grant != grant
            {
                return Err(FilesAuthorityError::MemberRevoked);
            }
            return Ok(
                FileAuthorityContext::mint_closed_space_read_only_by_authority_checks(
                    binding.clone(),
                    device_binding_id.clone(),
                    grant,
                ),
            );
        }
        let latest_authority_epoch = space_authority.accepted_epoch;
        let member = store
            .load_space_member_authority_record(&grant.space_id, &grant.participant_id)
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_AUTHORITY_FILES_MEMBER_RECORD_LOAD, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false);
                FilesAuthorityError::RuntimeUnavailable(crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::StoreUnavailable,
                ))
            })?
            .ok_or_else(|| {
                self.space_grant_mismatch(
                    crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_PARTICIPANT_MISSING,
                )
            })?;
        let access =
            MembershipLifecycle::resolve_member_access(&member, &member, latest_authority_epoch);
        if !access.can_read || access.account_subject != binding.account_id {
            return Err(FilesAuthorityError::MemberRevoked);
        }
        let device = store
            .load_space_device_authority_record(&grant.space_id, &grant.device_id)
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_AUTHORITY_FILES_DEVICE_RECORD_LOAD, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false);
                FilesAuthorityError::RuntimeUnavailable(crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::StoreUnavailable,
                ))
            })?
            .ok_or_else(|| {
                self.space_grant_mismatch(
                    crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_AUTHORIZED_DEVICE_MISSING,
                )
            })?;
        if device.device_state != facets_store::SpaceDeviceState::Active
            || device.account_subject != binding.account_id
            || device.device_binding_id != *device_binding_id
            || !MembershipLifecycle::epoch_is_active(
                device.admitted_at_epoch,
                device.revoked_at_epoch,
                latest_authority_epoch,
            )
        {
            return Err(FilesAuthorityError::DeviceRevoked);
        }
        self.host
            .held_store_space_authority(
                &mut *store,
                binding,
                Some(device_binding_id),
                crate::runtime_foundation::space_grant_contracts::SpaceAuthorityAction::StoredGrant {
                    scope_id: &grant.scope_id,
                    stream_id: &grant.stream_id,
                },
            )
            .space_authority_grant()
            .map_err(|reason| file_authority_error_from_space_grant_reason(reason.into()))?;

        Ok(FileAuthorityContext::mint_by_authority_checks(
            binding.clone(),
            device_binding_id.clone(),
            grant,
            access.can_publish,
            access.can_permanently_delete_files,
            access.can_manage_roster,
        ))
    }

    fn stored_space_grant_for_files(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        binding: &RuntimeAccountBinding,
        expected_space_id: Option<&facets_sync::SpaceId>,
        expected_scope_id: Option<&facets_sync::ScopeId>,
    ) -> Result<crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant, FilesAuthorityError>
    {
        let load_failed = |error: facets_store::StoreError| {
            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_AUTHORITY_FILES_GRANT_RECORD_LOAD, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false);
            FilesAuthorityError::RuntimeUnavailable(crate::SyncGateRefusal::Security(
                crate::SecurityFailureCode::StoreUnavailable,
            ))
        };
        let held_for_expected_space = |stored: &facets_store::StoredSpaceGrantRecord| {
            stored.account_subject == binding.account_id
                && expected_space_id
                    .is_none_or(|space_id| stored.space_id.as_ref() == Some(space_id))
                && expected_scope_id.is_none_or(|scope_id| stored.scope_id == *scope_id)
        };
        let structure_scope_id = expected_scope_id
            .cloned()
            .or_else(|| expected_space_id.map(facets_sync::ScopeId::for_space));
        let structure_grant = match structure_scope_id {
            Some(scope_id) => store
                .load_space_grant_record(
                    &binding.vault_id,
                    &scope_id,
                    facets_sync::SPACE_AUTHORITY_STREAM_ID,
                )
                .map_err(load_failed)?
                .filter(held_for_expected_space),
            None => None,
        };
        let stored_grant = match structure_grant {
            Some(stored_grant) => stored_grant,
            None => {
                let mut stored_grants = store
                    .load_space_grant_records(&binding.vault_id)
                    .map_err(load_failed)?
                    .into_iter()
                    .filter(&held_for_expected_space)
                    .collect::<Vec<_>>();
                let structure_grants = stored_grants
                    .iter()
                    .filter(|stored| stored.stream_id == facets_sync::SPACE_AUTHORITY_STREAM_ID)
                    .count();
                match (structure_grants, stored_grants.len()) {
                    (0, 0) => return Err(FilesAuthorityError::SpaceGrantRequired),
                    (1, _) => stored_grants
                        .into_iter()
                        .find(|stored| stored.stream_id == facets_sync::SPACE_AUTHORITY_STREAM_ID),
                    (0, 1) => stored_grants.pop(),
                    _ => None,
                }
                .ok_or_else(|| {
                    self.space_grant_mismatch(
                        crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_AMBIGUOUS,
                    )
                })?
            }
        };
        self.host
            .authority_checks_space_grant_from_stored(stored_grant)
            .map_err(|error| file_authority_error_from_space_grant_reason(error.into()))
    }

    fn space_grant_mismatch(
        &self,
        error_class: crate::RuntimeDiagnosticErrorClass,
    ) -> FilesAuthorityError {
        self.diagnostics.record_runtime_local_failure(
            "files-operation",
            crate::RuntimeDiagnosticStage::SPACE_GRANT_AUTHORITY,
            error_class,
            false,
        );
        FilesAuthorityError::SpaceGrantMismatch
    }
}

pub(crate) use facets_runtime_foundation::runtime_foundation::files_contracts::file_authority_error_from_space_grant_reason;

fn current_file_binding(
    binding: &Option<RuntimeAccountBinding>,
) -> Result<RuntimeAccountBinding, FilesAuthorityError> {
    binding
        .clone()
        .ok_or(FilesAuthorityError::AccountBindingRequired)
}
