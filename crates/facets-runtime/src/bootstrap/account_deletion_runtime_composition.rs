use facets_store::{
    AccountDeletionState, SpaceAuthorityState, StoreError, StoredAccountDeletionRequest,
};
use facets_sync::relay::transport::account_deletion::AccountDeletionOutcome as RelayAccountDeletionOutcome;
use facets_sync::{
    AttemptReport, DataWait, ProcessWait, RelayControlPlaneHeaders, RelayFailureClass, Wait,
};

use crate::spaces::scope_closed_notice_delivery::NoticeDeliveryError;
use crate::{
    FacetsRuntime, FilesRuntimeError, RuntimeAccountBinding, RuntimeStoreAccessError,
    RuntimeSyncStartError,
};

const ACCOUNT_DELETION_RELAY_REFUSED_OUTCOME: &str = "in-open-spaces";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountDeletionBlockingSpace {
    pub space_id: facets_sync::SpaceId,
    pub display_name: String,
    pub owned: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountDeletionStillBilling {
    pub personal_storage: bool,
    pub space_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountDeletionProgress {
    NotLinked,
    Available,
    Blocked(Vec<AccountDeletionBlockingSpace>),
    Pending {
        state: AccountDeletionState,
        relay_refused: bool,
    },
    Deleted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountDeletionRequestOutcome {
    Requested(StoredAccountDeletionRequest),
    Replayed(StoredAccountDeletionRequest),
    Blocked(Vec<AccountDeletionBlockingSpace>),
    NotLinked,
    VaultKeyRequired,
}

#[derive(Debug)]
pub enum AccountDeletionRequestError {
    Store(RuntimeStoreAccessError),
    Signing(FilesRuntimeError),
    Account(crate::RuntimeCommandReport),
}

impl From<RuntimeStoreAccessError> for AccountDeletionRequestError {
    fn from(error: RuntimeStoreAccessError) -> Self {
        Self::Store(error)
    }
}

impl From<super::main_store_access::MainStoreAccessError> for AccountDeletionRequestError {
    fn from(error: super::main_store_access::MainStoreAccessError) -> Self {
        Self::Store(RuntimeStoreAccessError::from(error))
    }
}

impl From<StoreError> for AccountDeletionRequestError {
    fn from(error: StoreError) -> Self {
        Self::Store(RuntimeStoreAccessError::Store(error))
    }
}

impl FacetsRuntime {
    pub fn query_account_deletion(
        &self,
    ) -> Result<AccountDeletionProgress, RuntimeStoreAccessError> {
        self.ensure_local_store_open()?;
        let Some(binding) = self.account_deletion_binding() else {
            return Ok(AccountDeletionProgress::NotLinked);
        };
        if let Some(request) = self
            .store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?
            .load_account_deletion_request(&binding.account_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidFileMaterializationState { cause } = error {
                    if *cause != facets_store::StoreFileMaterializationCause::Direct {
                        self.diagnostics.record_runtime_local_failure(
                            "provider-cleanup",
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    error,
                                );
                                facets_runtime_foundation::runtime_sync_store_error_class(error)
                            },
                            false,
                        );
                    }
                }
            })?
        {
            return Ok(AccountDeletionProgress::of(&request));
        }
        if !self
            .account()
            .account_remote_authority_linked()
            .unwrap_or(true)
        {
            return Ok(AccountDeletionProgress::NotLinked);
        }
        let blocking = self.account_deletion_blocking_spaces(&binding.account_id)?;
        Ok(if blocking.is_empty() {
            AccountDeletionProgress::Available
        } else {
            AccountDeletionProgress::Blocked(blocking)
        })
    }

    pub fn request_account_deletion(
        &self,
        client_mutation_id: &facets_crypto::ClientMutationId,
        vault_key_proof: Option<&crate::RuntimeRecoveryPhraseFreshProof>,
    ) -> Result<AccountDeletionRequestOutcome, AccountDeletionRequestError> {
        self.ensure_local_store_open()?;
        let Some(binding) = self.account_deletion_binding() else {
            return Ok(AccountDeletionRequestOutcome::NotLinked);
        };
        if let Some(request) = self
            .store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?
            .load_account_deletion_request(&binding.account_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidFileMaterializationState { cause } = error {
                    if *cause != facets_store::StoreFileMaterializationCause::Direct {
                        self.diagnostics.record_runtime_local_failure(
                            "provider-cleanup",
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    error,
                                );
                                facets_runtime_foundation::runtime_sync_store_error_class(error)
                            },
                            false,
                        );
                    }
                }
            })?
        {
            return Ok(AccountDeletionRequestOutcome::Replayed(request));
        }
        if !self
            .account()
            .account_remote_authority_linked()
            .unwrap_or(true)
        {
            return Ok(AccountDeletionRequestOutcome::NotLinked);
        }
        let blocking = self.account_deletion_blocking_spaces(&binding.account_id)?;
        if !blocking.is_empty() {
            return Ok(AccountDeletionRequestOutcome::Blocked(blocking));
        }
        let purpose = self
            .account()
            .account_delete_fresh_proof_purpose(client_mutation_id.as_str())
            .map_err(AccountDeletionRequestError::Account)?;
        let proven = vault_key_proof.is_some_and(|proof| {
            proof.authorizes(&purpose)
                && proof.is_current_for_epoch(self.recovery_phrase_sessions.reveal_proof_epoch())
                && self
                    .recovery_phrase_sessions
                    .consume_fresh_proof(proof)
                    .is_ok()
        });
        if !proven {
            return Ok(AccountDeletionRequestOutcome::VaultKeyRequired);
        }
        let signed = self
            .files()
            .sign_account_backup_cleanup(client_mutation_id.as_str())
            .map_err(AccountDeletionRequestError::Signing)?;
        let requested_at_unix_ms =
            facets_clock_entropy::positive_unix_time_ms().ok_or(AccountDeletionRequestError::Store(
                RuntimeStoreAccessError::Store(StoreError::NumericRange {
                    field: facets_store::StoreNumericField::RuntimeBootstrapAccountDeletionRuntimeCompositionRequestAccountDeletionCheckClock, prior_cause: None }),
            ))?;
        let request = self
            .store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?
            .request_account_deletion(
                &binding.account_id,
                client_mutation_id,
                signed,
                requested_at_unix_ms,
            )
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidFileMaterializationState { cause } = error {
                    if *cause != facets_store::StoreFileMaterializationCause::Direct {
                        self.diagnostics.record_runtime_local_failure(
                            "provider-cleanup",
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    error,
                                );
                                facets_runtime_foundation::runtime_sync_store_error_class(error)
                            },
                            false,
                        );
                    }
                }
            })?;
        Ok(
            if request.client_mutation_id == client_mutation_id.as_str() {
                AccountDeletionRequestOutcome::Requested(request)
            } else {
                AccountDeletionRequestOutcome::Replayed(request)
            },
        )
    }

    pub(crate) fn runtime_pending_account_deletion_relay_step(
        &self,
        now_unix_ms: u64,
    ) -> Result<Option<(StoredAccountDeletionRequest, bool)>, NoticeDeliveryError> {
        let Some(binding) = self.account_deletion_binding() else {
            return Ok(None);
        };
        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?;
        let Some(request) = store
            .load_account_deletion_request(&binding.account_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidFileMaterializationState { cause } = error {
                    if *cause != facets_store::StoreFileMaterializationCause::Direct {
                        self.diagnostics.record_runtime_local_failure(
                            "provider-cleanup",
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    error,
                                );
                                facets_runtime_foundation::runtime_sync_store_error_class(error)
                            },
                            false,
                        );
                    }
                }
            })
            .map_err(NoticeDeliveryError::Store)?
            .filter(|request| {
                matches!(
                    request.state,
                    AccountDeletionState::Requested
                        | AccountDeletionState::BackupsDeleted
                        | AccountDeletionState::RelayDeleted
                )
            })
        else {
            return Ok(None);
        };
        let due = store
            .account_deletion_relay_step_due(&binding.account_id, now_unix_ms)
            .map_err(NoticeDeliveryError::Store)?;
        Ok(Some((request, due)))
    }

    pub(crate) fn runtime_record_account_deletion_relay_outcome(
        &self,
        request: &StoredAccountDeletionRequest,
        outcome: Result<RelayAccountDeletionOutcome, RelayFailureClass>,
        now_unix_ms: u64,
    ) -> Result<(), NoticeDeliveryError> {
        self.sync.note_account_settings_pending_presentation();
        match (request.state, outcome) {
            (AccountDeletionState::RelayDeleted, _) => {
                self.unlink_device_after_account_deletion(request)
            }
            (AccountDeletionState::Requested, Ok(RelayAccountDeletionOutcome::NoAccount)) => {
                self.finish_account_deletion_owing_backup_cleanup(request)
            }
            (
                _,
                Ok(RelayAccountDeletionOutcome::Deleted | RelayAccountDeletionOutcome::NoAccount),
            ) => {
                let relay_deleted = self.settle_account_deletion(
                    request,
                    AccountDeletionState::RelayDeleted,
                    "relay-deleted",
                )?;
                self.unlink_device_after_account_deletion(&relay_deleted)
            }
            (AccountDeletionState::Requested, Ok(RelayAccountDeletionOutcome::Started)) => self
                .settle_account_deletion(
                    request,
                    AccountDeletionState::DeletionStarted,
                    "deletion-started",
                )
                .map(|_| ()),
            (_, Ok(RelayAccountDeletionOutcome::UploadsOutstanding)) => self
                .retry_account_deletion_relay_step(
                    request,
                    now_unix_ms,
                    "uploads-outstanding",
                    AttemptReport::Waiting(Wait::Process(ProcessWait::UploadsOutstanding)),
                ),
            (_, Ok(RelayAccountDeletionOutcome::InOpenSpaces)) => self
                .retry_account_deletion_relay_step(
                    request,
                    now_unix_ms,
                    ACCOUNT_DELETION_RELAY_REFUSED_OUTCOME,
                    AttemptReport::Waiting(Wait::Data(DataWait::PersonClosesOpenSpaces)),
                ),
            (_, Err(RelayFailureClass::Retryable(_))) => self.retry_account_deletion_relay_step(
                request,
                now_unix_ms,
                "relay-unavailable",
                AttemptReport::RelayUnreachable,
            ),
            (_, Err(RelayFailureClass::Refused(failure_class))) => self
                .retry_account_deletion_relay_step(
                    request,
                    now_unix_ms,
                    &failure_class,
                    AttemptReport::RelayRefused,
                ),
            (_, Err(RelayFailureClass::RequestInvalid(failure_class))) => self
                .retry_account_deletion_relay_step(
                    request,
                    now_unix_ms,
                    &failure_class,
                    AttemptReport::RequestInvalid,
                ),
            (
                _,
                Ok(
                    RelayAccountDeletionOutcome::Started
                    | RelayAccountDeletionOutcome::NotDeleted
                    | RelayAccountDeletionOutcome::SignedOut,
                ),
            ) => self.retry_account_deletion_relay_step(
                request,
                now_unix_ms,
                "relay-refused",
                AttemptReport::RelayRefused,
            ),
        }
    }

    pub(crate) fn runtime_prepare_owned_space_closures(
        &self,
        facets_account_id: &str,
        spaces: &[facets_sync::relay::transport::account_deletion::SoloOwnedSpace],
    ) -> Result<Vec<facets_store::StoredOwnedSpaceClosure>, NoticeDeliveryError> {
        for space in spaces {
            let closure_epoch = space
                .current_epoch
                .checked_add(1)
                .ok_or(NoticeDeliveryError::Store(StoreError::NumericRange {
                    field: facets_store::StoreNumericField::RuntimeBootstrapAccountDeletionRuntimeCompositionRuntimePrepareOwnedSpaceClosuresCheckClosureEpoch, prior_cause: None }))?;
            let envelope = facets_crypto::ScopeClosedNotice {
                version: 1,
                scope_id: space.scope_id.clone(),
                closure_epoch,
                commit_identity: facets_crypto::mls_commit_sha256_hex(
                    format!(
                        "facets-account-originated-closure-v1\0{}\0{closure_epoch}",
                        space.scope_id
                    )
                    .as_bytes(),
                ),
                client_mutation_id: format!("owned-space-closure-{}", space.scope_id),
            };
            let notice =
                crate::spaces::SpacesMembershipRecoveryHost::sign_account_scope_closed_notice(
                    self, envelope,
                )??;
            let notice = serde_json::to_vec(&notice).map_err(scope_closed_notice_encode_failed)?;
            let cleanup = self
                .files()
                .sign_owned_space_cleanup(&space.scope_id)
                .map_err(|error| self.account_deletion_signing_failed(&error))?;
            self.store
                .main_store_handle_lock_or_record_failure(&self.diagnostics)?
                .record_owned_space_closure(&space.scope_id, facets_account_id, &notice, cleanup)
                .inspect_err(|error| {
                    if let facets_store::StoreError::InvalidFileMaterializationState { cause } =
                        error
                    {
                        if *cause != facets_store::StoreFileMaterializationCause::Direct {
                            self.diagnostics.record_runtime_local_failure(
                                "provider-cleanup",
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                {
                                    self.diagnostics.record_store_error_causes(
                                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                        error,
                                    );
                                    facets_runtime_foundation::runtime_sync_store_error_class(error)
                                },
                                false,
                            );
                        }
                    }
                })
                .map_err(NoticeDeliveryError::Store)?;
        }
        self.store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?
            .list_owned_space_closures(facets_account_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidFileMaterializationState { cause } = error {
                    if *cause != facets_store::StoreFileMaterializationCause::Direct {
                        self.diagnostics.record_runtime_local_failure(
                            "provider-cleanup",
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    error,
                                );
                                facets_runtime_foundation::runtime_sync_store_error_class(error)
                            },
                            false,
                        );
                    }
                }
            })
            .map_err(NoticeDeliveryError::Store)
    }

    pub(crate) fn runtime_mark_owned_space_closed(
        &self,
        scope_id: &str,
    ) -> Result<(), NoticeDeliveryError> {
        self.store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?
            .mark_owned_space_closed(scope_id)
            .map_err(NoticeDeliveryError::Store)
    }

    pub(crate) fn runtime_account_deletion_probe_due(
        &self,
    ) -> Result<Option<(String, u64)>, NoticeDeliveryError> {
        let Some(binding) = self.account_deletion_binding() else {
            return Ok(None);
        };
        let requested = self
            .store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?
            .load_account_deletion_request(&binding.account_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidFileMaterializationState { cause } = error {
                    if *cause != facets_store::StoreFileMaterializationCause::Direct {
                        self.diagnostics.record_runtime_local_failure(
                            "provider-cleanup",
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    error,
                                );
                                facets_runtime_foundation::runtime_sync_store_error_class(error)
                            },
                            false,
                        );
                    }
                }
            })
            .map_err(NoticeDeliveryError::Store)?
            .is_some();
        if requested
            || !self
                .account()
                .account_remote_authority_linked()
                .unwrap_or(true)
        {
            return Ok(None);
        }
        match self
            .cloud_session()
            .configured_cloud_relay_config_for_sync_context()
        {
            Ok(_) | Err(crate::RuntimeCloudRelayConfigError::MissingRelayConfig) => {
                self.sync.set_account_deletion_probe_backoff(0, 0);
                Ok(None)
            }
            Err(
                crate::RuntimeCloudRelayConfigError::RelayConfig(_)
                | crate::RuntimeCloudRelayConfigError::AccountVerification(_)
                | crate::RuntimeCloudRelayConfigError::CloudSession(_),
            ) => Ok(Some((
                binding.account_id,
                self.sync
                    .account_deletion_probe_backoff()
                    .map_or(0, |(_, due_at_unix_ms)| due_at_unix_ms),
            ))),
        }
    }

    pub(crate) fn runtime_record_account_deletion_probe(
        &self,
        facets_account_id: &str,
        outcome: Result<RelayAccountDeletionOutcome, RelayFailureClass>,
        now_unix_ms: u64,
    ) -> Result<(), NoticeDeliveryError> {
        let probe_attempt = match &outcome {
            Err(RelayFailureClass::Retryable(_)) => AttemptReport::RelayUnreachable,
            Err(RelayFailureClass::RequestInvalid(_)) => AttemptReport::RequestInvalid,
            Err(RelayFailureClass::Refused(_)) | Ok(_) => AttemptReport::RelayRefused,
        };
        match outcome {
            Ok(RelayAccountDeletionOutcome::Deleted) => {
                return self.record_account_deleted_on_relay(facets_account_id, now_unix_ms)
            }
            Ok(RelayAccountDeletionOutcome::SignedOut) => {
                return self.retire_this_device(
                    facets_account_id,
                    facets_store::DeviceRetirementReason::SignedOutOfAccount,
                )
            }
            _ => {}
        }
        let previous_attempts = self
            .sync
            .account_deletion_probe_backoff()
            .map_or(0, |(attempts, _)| attempts);
        let due_at_unix_ms =
            self.account_deletion_retry_at(now_unix_ms, previous_attempts, probe_attempt)?;
        self.sync.set_account_deletion_probe_backoff(
            previous_attempts.saturating_add(1),
            due_at_unix_ms,
        );
        Ok(())
    }

    fn record_account_deleted_on_relay(
        &self,
        facets_account_id: &str,
        now_unix_ms: u64,
    ) -> Result<(), NoticeDeliveryError> {
        let client_mutation_id = facets_store::validate_required_client_mutation_id(
            &facets_crypto::generate_prefixed_id("account-deletion"),
        )
        .map_err(NoticeDeliveryError::Store)?;
        let signed = self
            .files()
            .sign_account_backup_cleanup(client_mutation_id.as_str())
            .map_err(|error| self.account_deletion_signing_failed(&error))?;
        let request = self
            .store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?
            .request_account_deletion(facets_account_id, &client_mutation_id, signed, now_unix_ms)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidFileMaterializationState { cause } = error {
                    if *cause != facets_store::StoreFileMaterializationCause::Direct {
                        self.diagnostics.record_runtime_local_failure(
                            "provider-cleanup",
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    error,
                                );
                                facets_runtime_foundation::runtime_sync_store_error_class(error)
                            },
                            false,
                        );
                    }
                }
            })
            .map_err(NoticeDeliveryError::Store)?;
        self.sync.note_account_settings_pending_presentation();
        let relay_deleted = if request.state.relay_account_deleted() {
            request
        } else {
            self.settle_account_deletion(
                &request,
                AccountDeletionState::RelayDeleted,
                "relay-deleted",
            )?
        };
        self.unlink_device_after_account_deletion(&relay_deleted)
    }

    fn settle_account_deletion(
        &self,
        request: &StoredAccountDeletionRequest,
        next_state: AccountDeletionState,
        outcome: &str,
    ) -> Result<StoredAccountDeletionRequest, NoticeDeliveryError> {
        self.store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?
            .settle_account_deletion_step(request, next_state, outcome, None)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidFileMaterializationState { cause } = error {
                    if *cause != facets_store::StoreFileMaterializationCause::Direct {
                        self.diagnostics.record_runtime_local_failure(
                            "provider-cleanup",
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    error,
                                );
                                facets_runtime_foundation::runtime_sync_store_error_class(error)
                            },
                            false,
                        );
                    }
                }
            })
            .map_err(NoticeDeliveryError::Store)
    }

    fn retry_account_deletion_relay_step(
        &self,
        request: &StoredAccountDeletionRequest,
        now_unix_ms: u64,
        outcome: &str,
        attempt: AttemptReport,
    ) -> Result<(), NoticeDeliveryError> {
        let retry_at =
            self.account_deletion_retry_at(now_unix_ms, u64::from(request.attempt_count), attempt)?;
        self.store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?
            .settle_account_deletion_step(request, request.state, outcome, Some(retry_at))
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidFileMaterializationState { cause } = error {
                    if *cause != facets_store::StoreFileMaterializationCause::Direct {
                        self.diagnostics.record_runtime_local_failure(
                            "provider-cleanup",
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    error,
                                );
                                facets_runtime_foundation::runtime_sync_store_error_class(error)
                            },
                            false,
                        );
                    }
                }
            })
            .map_err(NoticeDeliveryError::Store)?;
        Ok(())
    }

    fn unlink_device_after_account_deletion(
        &self,
        request: &StoredAccountDeletionRequest,
    ) -> Result<(), NoticeDeliveryError> {
        self.retire_this_device(
            &request.facets_account_id,
            facets_store::DeviceRetirementReason::AccountDeleted,
        )?;
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(NoticeDeliveryError::Store(
            StoreError::NumericRange {
                field: facets_store::StoreNumericField::RuntimeBootstrapAccountDeletionRuntimeCompositionUnlinkDeviceAfterAccountDeletionCheckClock, prior_cause: None },
        ))?;
        self.store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?
            .settle_local_unlinked_owing_final_backup_sweep(request, "local-unlinked", now_unix_ms)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidFileMaterializationState { cause } = error {
                    if *cause != facets_store::StoreFileMaterializationCause::Direct {
                        self.diagnostics.record_runtime_local_failure(
                            "provider-cleanup",
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    error,
                                );
                                facets_runtime_foundation::runtime_sync_store_error_class(error)
                            },
                            false,
                        );
                    }
                }
            })
            .map(|_| ())
            .map_err(NoticeDeliveryError::Store)
    }

    fn finish_account_deletion_owing_backup_cleanup(
        &self,
        request: &StoredAccountDeletionRequest,
    ) -> Result<(), NoticeDeliveryError> {
        let retired_at_unix_ms = facets_clock_entropy::positive_unix_time_ms()
            .ok_or(NoticeDeliveryError::Store(StoreError::NumericRange {
                field: facets_store::StoreNumericField::RuntimeBootstrapAccountDeletionRuntimeCompositionFinishAccountDeletionOwingBackupCleanupCheckClock, prior_cause: None }))?;
        self.clear_account_diagnostics()?;
        self.store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?
            .record_account_deleted_owing_backup_cleanup(
                request,
                "no-account",
                retired_at_unix_ms,
                retired_device_never_sent_rows(retired_at_unix_ms),
            )
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidFileMaterializationState { cause } = error {
                    if *cause != facets_store::StoreFileMaterializationCause::Direct {
                        self.diagnostics.record_runtime_local_failure(
                            "provider-cleanup",
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    error,
                                );
                                facets_runtime_foundation::runtime_sync_store_error_class(error)
                            },
                            false,
                        );
                    }
                }
            })
            .map_err(NoticeDeliveryError::Store)?;
        self.end_retired_device_remote_authority()
    }

    fn retire_this_device(
        &self,
        facets_account_id: &str,
        reason: facets_store::DeviceRetirementReason,
    ) -> Result<(), NoticeDeliveryError> {
        let retired_at_unix_ms = facets_clock_entropy::positive_unix_time_ms()
            .ok_or(NoticeDeliveryError::Store(StoreError::NumericRange {
                field: facets_store::StoreNumericField::RuntimeBootstrapAccountDeletionRuntimeCompositionRetireThisDeviceCheckClock, prior_cause: None }))?;
        self.clear_account_diagnostics()?;
        self.store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?
            .record_device_retirement(
                facets_account_id,
                reason,
                retired_at_unix_ms,
                retired_device_never_sent_rows(retired_at_unix_ms),
            )
            .map_err(NoticeDeliveryError::Store)?;
        self.end_remote_authority_if_retired()
    }

    fn withdraw_background_access(&self) -> Result<(), NoticeDeliveryError> {
        self.remove_background_wrap().map_err(|failure| {
            self.diagnostics.record_runtime_local_failure(
                "background-wrap",
                crate::RuntimeDiagnosticStage::BACKGROUND_WRAP,
                failure.security_failure_diagnostic_class(),
                true,
            );
            NoticeDeliveryError::Store(StoreError::StoreUnavailable {
                cause: facets_store::StoreUnavailableCause::Direct,
                prior_cause: None,
            })
        })?;
        self.owe_push_registration_removal();
        Ok(())
    }

    fn clear_account_diagnostics(&self) -> Result<(), NoticeDeliveryError> {
        if let Some(sink) = self.diagnostics.runtime_diagnostics_handle() {
            sink.clear_local_diagnostics().map_err(|kind| {
                self.diagnostics.record_runtime_local_failure(
                    "diagnostic-export",
                    crate::RuntimeDiagnosticStage::ACCOUNT_DELETION_SUBMIT,
                    crate::IoFailureSite::DiagnosticExportDestinationWriteIo.class(kind),
                    false,
                );
                NoticeDeliveryError::Store(facets_store::StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                })
            })?;
        }

        Ok(())
    }

    pub(crate) fn end_remote_authority_if_retired(&self) -> Result<(), NoticeDeliveryError> {
        if self.account_deletion_binding().is_none() {
            return Ok(());
        }
        let retirement = self
            .store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?
            .device_retirement_in_effect()
            .map_err(NoticeDeliveryError::Store)?;
        match retirement {
            Some(_) => self.end_retired_device_remote_authority(),
            None => Ok(()),
        }
    }

    fn end_retired_device_remote_authority(&self) -> Result<(), NoticeDeliveryError> {
        self.withdraw_background_access()?;
        self.background().background_withdraw_all_reminders();
        self.sync.note_account_settings_pending_presentation();
        let _ = self.disconnect_live_sync_session();
        self.cloud_session().clear_cloud_session();
        self.account()
            .unlink_remote_authority_after_account_deletion()
            .map_err(|report| self.account_deletion_unlink_failed(&report))
    }

    pub(crate) fn runtime_account_deletion_control_plane_headers(
        &self,
        facets_account_id: &str,
    ) -> Result<RelayControlPlaneHeaders, NoticeDeliveryError> {
        let record = self
            .store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?
            .load_local_account_bootstrap_record(facets_account_id)
            .map_err(NoticeDeliveryError::Store)?
            .ok_or(NoticeDeliveryError::Start(
                RuntimeSyncStartError::AccountBindingRequired,
            ))?;
        Ok(RelayControlPlaneHeaders {
            facets_account_id: facets_account_id.to_string(),
            device_id: record.device_id,
            account_public_key: record.binding_public_key_base64.ok_or(
                NoticeDeliveryError::Start(RuntimeSyncStartError::AccountBindingRequired),
            )?,
        })
    }

    fn account_deletion_binding(&self) -> Option<RuntimeAccountBinding> {
        match self.authority.gate().lock_account_binding() {
            Ok(binding) => binding.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    fn account_deletion_retry_at(
        &self,
        now_unix_ms: u64,
        attempt_count: u64,
        attempt: AttemptReport,
    ) -> Result<u64, NoticeDeliveryError> {
        if attempt == AttemptReport::RequestInvalid {
            self.diagnostics.record_runtime_local_failure(
                "sync-own-request-invalid",
                crate::RuntimeDiagnosticStage::ACCOUNT_DELETION_SUBMIT,
                crate::RuntimeDiagnosticErrorClass::SYNC_OWN_REQUEST_INVALID,
                true,
            );
        }
        facets_sync::settle_attempt(attempt, attempt_count, now_unix_ms)
            .and_then(|settlement| settlement.next_attempt_unix_ms)
            .ok_or(
            NoticeDeliveryError::Store(StoreError::NumericRange {
                field: facets_store::StoreNumericField::RuntimeBootstrapAccountDeletionRuntimeCompositionAccountDeletionRetryAtCheckRange, prior_cause: None }),
        )
    }

    fn account_deletion_signing_failed(&self, error: &FilesRuntimeError) -> NoticeDeliveryError {
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                "account-deletion",
                crate::RuntimeDiagnosticStage::ACCOUNT_DELETION_SUBMIT,
                error.diagnostic_class(),
                true,
            ),
        );
        NoticeDeliveryError::Start(RuntimeSyncStartError::AccountVerificationUnavailable)
    }

    fn account_deletion_unlink_failed(
        &self,
        report: &crate::RuntimeCommandReport,
    ) -> NoticeDeliveryError {
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                "account-deletion",
                crate::RuntimeDiagnosticStage::ACCOUNT_DELETION_SUBMIT,
                report.reason.unwrap_or(
                    crate::RuntimeDiagnosticErrorClass::ACCOUNT_VERIFICATION_UNAVAILABLE,
                ),
                true,
            ),
        );
        NoticeDeliveryError::Start(RuntimeSyncStartError::AccountVerificationUnavailable)
    }

    pub fn account_deletion_still_billing(
        &self,
    ) -> Result<AccountDeletionStillBilling, RuntimeStoreAccessError> {
        self.ensure_local_store_open()?;
        let Some(binding) = self.account_deletion_binding() else {
            return Ok(AccountDeletionStillBilling::default());
        };
        let personal_storage = self
            .account()
            .account_billing_allowance()?
            .storage_limit_bytes
            .is_some_and(|limit| {
                i64::try_from(limit).map_or(true, |limit| {
                    limit > facets_sync::FREE_ACCOUNT_STORAGE_POOL_BYTES
                })
            });
        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?;
        let mut space_names = Vec::new();
        for authority in store.list_space_authority_records()? {
            let Some(structure) = store.load_host_space_structure_record(&authority.space_id)?
            else {
                continue;
            };
            if structure.owner_account_subject != binding.account_id {
                continue;
            }
            let billing = store.load_space_relay_billing_status(&authority.space_id)?;
            if billing.is_some_and(|status| {
                status.seat_limit.is_some()
                    && matches!(
                        status.freeze_reason,
                        None | Some(
                            facets_sync::RelayFreezeReason::SeatOverage
                                | facets_sync::RelayFreezeReason::StorageOverage
                        )
                    )
            }) {
                space_names.push(structure.display_name);
            }
        }
        Ok(AccountDeletionStillBilling {
            personal_storage,
            space_names,
        })
    }

    fn account_deletion_blocking_spaces(
        &self,
        account_id: &str,
    ) -> Result<Vec<AccountDeletionBlockingSpace>, RuntimeStoreAccessError> {
        let authorities = self
            .store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?
            .list_space_authority_records()?;
        let mut blocking = Vec::new();
        for authority in authorities {
            if !matches!(
                authority.authority_state,
                SpaceAuthorityState::Active
                    | SpaceAuthorityState::Paused
                    | SpaceAuthorityState::Unavailable
            ) || matches!(
                self.current_local_space_read_grant(&authority.space_id),
                Ok(crate::runtime_foundation::space_grant_contracts::LocalSpaceReadGrant {
                    access_kind: crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind::RemovedMember,
                    ..
                })
            ) {
                continue;
            }
            let structure = self
                .store
                .main_store_handle_lock_or_record_failure(&self.diagnostics)?
                .load_host_space_structure_record(&authority.space_id)?;
            blocking.push(AccountDeletionBlockingSpace {
                owned: structure
                    .as_ref()
                    .is_some_and(|space| space.owner_account_subject == account_id),
                display_name: structure
                    .map(|space| space.display_name)
                    .unwrap_or_default(),
                space_id: authority.space_id,
            });
        }
        Ok(blocking)
    }
}

impl AccountDeletionProgress {
    pub fn of(request: &StoredAccountDeletionRequest) -> Self {
        if request.state.relay_account_deleted() {
            Self::Deleted
        } else {
            Self::Pending {
                state: request.state,
                relay_refused: request.last_outcome.as_deref()
                    == Some(ACCOUNT_DELETION_RELAY_REFUSED_OUTCOME),
            }
        }
    }
}

fn scope_closed_notice_encode_failed(_: serde_json::Error) -> NoticeDeliveryError {
    NoticeDeliveryError::Store(StoreError::Serialization(
        facets_store::StoreSerializationFailure::ScopeClosedNoticeEncode,
    ))
}

fn retired_device_never_sent_rows(retired_at_unix_ms: u64) -> Option<facets_sync::RowSettlement> {
    facets_sync::settle_attempt(
        facets_sync::AttemptReport::ReasonGone(facets_sync::GoneReason::ActorLostAuthority),
        0,
        retired_at_unix_ms,
    )
}
