use crate::spaces::{RuntimeSpaces, SpacesRuntimeHost};
use facets_store::StoreError;

use crate::{SpaceProjectMutationRefusal, SpaceProjectMutationStatus};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteSpaceRequest {
    pub space_id: facets_sync::SpaceId,
    pub client_mutation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgetSpaceResult {
    pub status: SpaceProjectMutationStatus,
    pub refusal: Option<SpaceProjectMutationRefusal>,
}

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    pub(super) fn retire_local_space(
        &self,
        space_id: facets_sync::SpaceId,
        client_mutation_id: Option<String>,
        mutation_kind: &str,
        preflight: impl FnOnce(&Self, &str) -> Result<(), ForgetSpaceResult>,
    ) -> ForgetSpaceResult {
        let space_id = match normalize_space_id(&space_id) {
            Ok(space_id) => space_id,
            Err(reason) => return denied_delete_space(reason),
        };
        let Ok(client_mutation_id) = client_mutation_id
            .map(facets_crypto::ClientMutationId::try_from)
            .transpose()
        else {
            return denied_delete_space(SpaceProjectMutationRefusal::Store(
                StoreError::EmptyClientMutationId,
            ));
        };
        let ledger_request = client_mutation_id.map(|client_mutation_id| {
            facets_store::ShellMutationRequest::new(
                facets_store::ShellMutationScope::Space(space_id.clone()),
                client_mutation_id,
                mutation_kind,
                serde_json::Value::Null,
            )
        });
        let _store_access = match self.authority.enter_store_access() {
            Some(ticket) => ticket,
            None => {
                return unavailable_delete_space(SpaceProjectMutationRefusal::Busy(
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY,
                ))
            }
        };
        if let Err(error) = self.host.ensure_local_store_open() {
            return unavailable_delete_space(SpaceProjectMutationRefusal::Access(error));
        }
        if let Some(ledger_request) = &ledger_request {
            let replayed = match self.load_replayed_delete_space_generation(ledger_request) {
                Ok(replayed) => replayed,
                Err(error) => {
                    return unavailable_forget_space_for_store(
                        self,
                        crate::RuntimeDiagnosticStage::REPLAY,
                        &error,
                    )
                }
            };
            if replayed.is_some() {
                if let Err(reason) = self.host.dispatch_space_access_event(
                    facets_runtime_foundation::SpaceAccessEvent::Purged {
                        space_id: space_id.clone(),
                    },
                ) {
                    return unavailable_delete_space(SpaceProjectMutationRefusal::AccessEvent(
                        reason,
                    ));
                }
                return completed_delete_space(SpaceProjectMutationStatus::Replayed);
            }
        }

        if let Err(result) = preflight(self, &space_id) {
            return result;
        }
        let scope_id = match self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        {
            Ok(mut store) => match store.load_space_authority_record(&space_id) {
                Ok(authority) => authority.map_or_else(
                    || facets_sync::ScopeId::for_space(&space_id),
                    |authority| authority.sync_scope_id,
                ),
                Err(error) => {
                    return unavailable_forget_space_for_store(
                        self,
                        crate::RuntimeDiagnosticStage::AUTHORITY_TRANSITION,
                        &error,
                    )
                }
            },
            Err(diagnostic_discard_error) => {
                let diagnostic_discard_step =
                    crate::RuntimeDiagnosticErrorClass::SPACES_DELETE_REQUEST_STORE;
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_step,
                    false,
                );
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_error.diagnostic().error_class,
                    false,
                );
                return unavailable_delete_space(SpaceProjectMutationRefusal::Store(
                    StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    },
                ));
            }
        };
        if let Err(reason) = self.host.dispatch_space_access_event(
            facets_runtime_foundation::SpaceAccessEvent::Forgetting {
                space_id: space_id.clone(),
                scope_id,
            },
        ) {
            return unavailable_delete_space(SpaceProjectMutationRefusal::AccessEvent(reason));
        }

        let mutation = match ledger_request
            .map(crate::new_applied_host_mutation_entry)
            .transpose()
        {
            Ok(mutation) => mutation,
            Err(error) => {
                return unavailable_forget_space_for_store(
                    self,
                    crate::RuntimeDiagnosticStage::LOCAL_SAVE,
                    &error,
                )
            }
        };
        {
            let mut store = match self
                .store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
            {
                Ok(store) => store,
                Err(diagnostic_discard_error) => {
                    let diagnostic_discard_step =
                        crate::RuntimeDiagnosticErrorClass::SPACES_DELETE_AUTHOR_STORE;
                    self.diagnostics.record_runtime_local_failure(
                        diagnostic_discard_step.as_str(),
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        diagnostic_discard_step,
                        false,
                    );
                    self.diagnostics.record_runtime_local_failure(
                        diagnostic_discard_step.as_str(),
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        diagnostic_discard_error.diagnostic().error_class,
                        false,
                    );
                    return unavailable_delete_space(SpaceProjectMutationRefusal::Store(
                        StoreError::StoreUnavailable {
                            cause: facets_store::StoreUnavailableCause::Direct,
                            prior_cause: None,
                        },
                    ));
                }
            };
            match store.delete_space_local_authority_graph(&space_id, mutation.as_ref()) {
                Ok(_) => (),
                Err(StoreError::Validation(
                    facets_store::StoreValidationFailure::ActiveMembershipForgetDenied,
                )) => {
                    return denied_delete_space(
                        SpaceProjectMutationRefusal::ActiveMembershipForgetDenied,
                    );
                }
                Err(StoreError::Validation(
                    facets_store::StoreValidationFailure::SpaceCleanupInProgress,
                )) => {
                    return denied_delete_space(
                        SpaceProjectMutationRefusal::SpaceCleanupInProgress,
                    );
                }
                Err(error) => {
                    return unavailable_forget_space_for_store(
                        self,
                        crate::RuntimeDiagnosticStage::AUTHORITY_TRANSITION,
                        &error,
                    )
                }
            }
        };
        if let Err(reason) = self.host.dispatch_space_access_event(
            facets_runtime_foundation::SpaceAccessEvent::Purged {
                space_id: space_id.clone(),
            },
        ) {
            return unavailable_delete_space(SpaceProjectMutationRefusal::AccessEvent(reason));
        }

        completed_delete_space(SpaceProjectMutationStatus::Applied)
    }

    fn load_replayed_delete_space_generation(
        &self,
        ledger_request: &facets_store::ShellMutationRequest,
    ) -> Result<Option<u64>, StoreError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        crate::load_replayed_host_mutation_generation(&mut **store, ledger_request)
    }
}

fn normalize_space_id(value: &str) -> Result<facets_sync::SpaceId, SpaceProjectMutationRefusal> {
    let normalized = value.trim();
    if normalized.is_empty() {
        return Err(SpaceProjectMutationRefusal::Store(StoreError::EmptySpaceId));
    }
    Ok(normalized.to_string().into())
}

fn completed_delete_space(status: SpaceProjectMutationStatus) -> ForgetSpaceResult {
    ForgetSpaceResult {
        status,
        refusal: None,
    }
}

pub(super) fn denied_delete_space(refusal: SpaceProjectMutationRefusal) -> ForgetSpaceResult {
    ForgetSpaceResult {
        status: SpaceProjectMutationStatus::Denied,
        refusal: Some(refusal),
    }
}

pub(super) fn unavailable_delete_space(refusal: SpaceProjectMutationRefusal) -> ForgetSpaceResult {
    ForgetSpaceResult {
        status: SpaceProjectMutationStatus::Unavailable,
        refusal: Some(refusal),
    }
}

fn unavailable_forget_space_for_store(
    runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
    stage: crate::RuntimeDiagnosticStage,
    error: &StoreError,
) -> ForgetSpaceResult {
    if !matches!(error, StoreError::StoreUnavailable { .. }) {
        runtime
            .diagnostics
            .record_runtime_local_failure(
                "space-forget",
                stage,
                { runtime.diagnostics.record_store_error_causes(stage, error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error) },
                false,
            );
    }
    unavailable_delete_space(SpaceProjectMutationRefusal::Store(error.clone()))
}
