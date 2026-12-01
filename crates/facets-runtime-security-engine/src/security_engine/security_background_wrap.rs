use super::{
    recovery::new_wrap_from_stored, status::map_provider_failure, status::map_store_failure,
    SecurityEngine, SecurityFailure,
};
use crate::LocalStoreHandle;
use facets_crypto::{
    compute_vault_lineage_id, unwrap_local_root_with_background_open_key,
    wrap_local_root_for_background_open_key, BackgroundOpenKey, BackgroundOpenVaultProvider,
    LocalRootSecret, VaultProviderKind, VaultWrapMetadata,
};
use facets_store::{
    NewVaultBootstrapManifest, NewVaultRootWrap, StoredVaultBootstrapManifest, StoredVaultRootWrap,
    VaultBootstrapLifecycle,
};

pub struct BackgroundWrapInputs {
    committed: StoredVaultBootstrapManifest,
    stored_key: Option<BackgroundOpenKey>,
}

pub struct PlannedBackgroundWrap {
    key: BackgroundOpenKey,
    wrap: NewVaultRootWrap,
}

pub trait BackgroundOpenKeyring: Send + Sync {
    fn load_key(&self) -> Result<Option<BackgroundOpenKey>, crate::RuntimeDiagnosticErrorClass>;

    fn store_key(&self, key: &BackgroundOpenKey) -> Result<(), crate::RuntimeDiagnosticErrorClass>;

    fn delete_key(&self) -> Result<(), crate::RuntimeDiagnosticErrorClass>;
}

fn is_background(wrap: &StoredVaultRootWrap) -> bool {
    wrap.provider_kind == VaultProviderKind::BackgroundKey
}

fn metadata_of(wrap: &StoredVaultRootWrap) -> VaultWrapMetadata {
    VaultWrapMetadata {
        vault_id: wrap.vault_id.clone(),
        wrap_id: wrap.wrap_id.clone(),
        provider_kind: wrap.provider_kind,
        portability_class: wrap.portability_class,
        root_generation: wrap.root_generation,
        public_metadata_json: wrap.public_metadata_json.clone(),
    }
}

impl SecurityEngine {
    fn keyring_failure(&self, class: crate::RuntimeDiagnosticErrorClass) -> SecurityFailure {
        self.record_runtime_local_failure(
            "background-wrap",
            crate::RuntimeDiagnosticStage::BACKGROUND_WRAP,
            class,
            false,
        );
        SecurityFailure::new(crate::SecurityFailureCode::BackgroundOpenKeyringUnavailable)
    }

    fn bootstrap_lock<'a>(
        bootstrap_store: &'a crate::VaultBootstrapStoreHandle,
        poisoned: crate::SecurityFailureCode,
    ) -> Result<
        std::sync::MutexGuard<'a, Box<dyn facets_store::VaultBootstrapAuthorityStore>>,
        SecurityFailure,
    > {
        bootstrap_store
            .lock()
            .map_err(|std::sync::PoisonError { .. }| SecurityFailure::new(poisoned))
    }

    fn committed_manifest(
        &self,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
    ) -> Result<Option<StoredVaultBootstrapManifest>, SecurityFailure> {
        Self::bootstrap_lock(
            bootstrap_store,
            crate::SecurityFailureCode::VaultBootstrapBackgroundWrapPoisoned,
        )?
        .load_committed_vault_bootstrap_manifest()
        .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))
    }

    pub(super) fn discard_unapplied_manifest(
        &self,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        generation: u64,
    ) -> Result<(), SecurityFailure> {
        Self::bootstrap_lock(
            bootstrap_store,
            crate::SecurityFailureCode::VaultBootstrapUnlockPendingDiscardPoisoned,
        )?
        .discard_unapplied_vault_bootstrap_manifest(generation)
        .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))
    }

    pub(super) fn ensure_background_wrap(
        &self,
        store: &LocalStoreHandle,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        local_root: &LocalRootSecret,
        keyring: &dyn BackgroundOpenKeyring,
    ) -> Result<(), SecurityFailure> {
        let Some(inputs) = self.background_wrap_inputs(store, bootstrap_store, keyring)? else {
            return Ok(());
        };
        let planned = self.plan_background_wrap(&inputs, local_root)?;
        self.apply_background_wrap(store, bootstrap_store, keyring, inputs, planned)
    }

    pub fn background_wrap_inputs(
        &self,
        store: &LocalStoreHandle,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        keyring: &dyn BackgroundOpenKeyring,
    ) -> Result<Option<BackgroundWrapInputs>, SecurityFailure> {
        let retired = store
            .main_store_handle_lock()
            .map_err(|error| {
                self.record_runtime_operation_error(error.diagnostic());
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            })?
            .device_retirement_in_effect()
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?;
        if retired.is_some() {
            return Ok(None);
        }
        let Some(committed) = self
            .committed_manifest(bootstrap_store)?
            .filter(|manifest| {
                manifest.lifecycle == VaultBootstrapLifecycle::Onboarded && !manifest.revoked
            })
        else {
            return Ok(None);
        };
        let stored_key = keyring
            .load_key()
            .map_err(|class| self.keyring_failure(class))?;
        Ok(Some(BackgroundWrapInputs {
            committed,
            stored_key,
        }))
    }

    pub fn plan_background_wrap(
        &self,
        inputs: &BackgroundWrapInputs,
        local_root: &LocalRootSecret,
    ) -> Result<Option<PlannedBackgroundWrap>, SecurityFailure> {
        let committed = &inputs.committed;
        let current = committed
            .wraps
            .iter()
            .filter(|wrap| is_background(wrap))
            .collect::<Vec<_>>();
        if let (Some(key), [wrap]) = (inputs.stored_key.as_ref(), current.as_slice()) {
            let opens = unwrap_local_root_with_background_open_key(
                key,
                &metadata_of(wrap),
                &wrap.wrapped_root,
                &committed.account_subject,
                &committed.device_binding_id,
            )
            .is_ok_and(|opened| {
                compute_vault_lineage_id(&opened) == compute_vault_lineage_id(local_root)
            });
            if opens {
                return Ok(None);
            }
        }
        let key = BackgroundOpenKey::generate();
        let root_generation = committed
            .wraps
            .iter()
            .filter(|wrap| wrap.provider_kind == VaultProviderKind::LocalDevice)
            .map(|wrap| wrap.root_generation)
            .max()
            .unwrap_or(0);
        let (wrapped_root, metadata) = wrap_local_root_for_background_open_key(
            &key,
            &committed.account_subject,
            &committed.device_binding_id,
            &committed.vault_id,
            root_generation,
            local_root,
        )
        .map_err(|error| map_provider_failure(self, error))?;
        Ok(Some(PlannedBackgroundWrap {
            key,
            wrap: NewVaultRootWrap {
                vault_id: metadata.vault_id,
                wrap_id: metadata.wrap_id,
                provider_kind: metadata.provider_kind,
                portability_class: metadata.portability_class,
                root_generation: metadata.root_generation,
                wrapped_root,
                recovery_root_binding_mac: None,
                public_metadata_json: metadata.public_metadata_json,
            },
        }))
    }

    pub fn apply_background_wrap(
        &self,
        store: &LocalStoreHandle,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        keyring: &dyn BackgroundOpenKeyring,
        inputs: BackgroundWrapInputs,
        planned: Option<PlannedBackgroundWrap>,
    ) -> Result<(), SecurityFailure> {
        let Some(planned) = planned else {
            return Ok(());
        };
        keyring
            .store_key(&planned.key)
            .map_err(|class| self.keyring_failure(class))?;
        self.replace_background_wraps(store, bootstrap_store, inputs.committed, Some(planned.wrap))
    }

    pub fn remove_background_wrap(
        &self,
        store: &LocalStoreHandle,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        keyring: &dyn BackgroundOpenKeyring,
    ) -> Result<(), SecurityFailure> {
        keyring
            .delete_key()
            .map_err(|class| self.keyring_failure(class))?;
        match self.committed_manifest(bootstrap_store)? {
            Some(committed) if committed.wraps.iter().any(is_background) => {
                self.replace_background_wraps(store, bootstrap_store, committed, None)
            }
            _ => Ok(()),
        }
    }

    pub fn background_open_provider(
        &self,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        keyring: &dyn BackgroundOpenKeyring,
    ) -> Result<Option<BackgroundOpenVaultProvider>, SecurityFailure> {
        let Some(committed) = self.committed_manifest(bootstrap_store)? else {
            return Ok(None);
        };
        if !committed.wraps.iter().any(is_background) {
            return Ok(None);
        }
        Ok(keyring
            .load_key()
            .map_err(|class| self.keyring_failure(class))?
            .map(|key| {
                BackgroundOpenVaultProvider::new(
                    key,
                    &committed.account_subject,
                    &committed.device_binding_id,
                )
            }))
    }

    fn replace_background_wraps(
        &self,
        store: &LocalStoreHandle,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        committed: StoredVaultBootstrapManifest,
        background: Option<NewVaultRootWrap>,
    ) -> Result<(), SecurityFailure> {
        let mut wraps = committed
            .wraps
            .iter()
            .filter(|wrap| !is_background(wrap))
            .map(|wrap| new_wrap_from_stored(self, wrap))
            .collect::<Result<Vec<_>, _>>()?;
        wraps.extend(background);
        let staged = Self::bootstrap_lock(
            bootstrap_store,
            crate::SecurityFailureCode::VaultBootstrapBackgroundWrapPoisoned,
        )?
        .stage_vault_bootstrap_manifest(NewVaultBootstrapManifest {
            lifecycle: committed.lifecycle,
            vault_id: committed.vault_id.clone(),
            account_subject: committed.account_subject,
            device_binding_id: committed.device_binding_id,
            lineage_id: committed.lineage_id,
            revoked: committed.revoked,
            wraps,
        })
        .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?
        .generation;
        self.record_runtime_operation_transition(
            crate::diagnostics::RuntimeOperationTransitionDiagnostic {
                operation: "background-wrap",
                stage: crate::RuntimeDiagnosticStage::BACKGROUND_WRAP,
                status: "staged",
                scope_kind: "vault",
                grant_epoch: None,
                accepted_epoch: None,
                base_epoch: Some(committed.generation),
                target_epoch: Some(staged),
                relay_head_sequence: None,
                accepted_cursor_sequence: None,
                detail: None,
            },
        );
        let advanced = store
            .main_store_handle_lock()
            .map_err(|error| {
                self.record_runtime_operation_error(error.diagnostic());
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            })
            .and_then(|mut main| {
                main.advance_vault_bootstrap_manifest_generation(
                    &committed.vault_id,
                    committed.generation,
                    staged,
                )
                .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))
            });
        if let Err(failure) = advanced {
            self.discard_unapplied_manifest(bootstrap_store, staged)?;
            return Err(failure);
        }
        let mut bootstrap = Self::bootstrap_lock(
            bootstrap_store,
            crate::SecurityFailureCode::VaultBootstrapBackgroundWrapPoisoned,
        )?;
        bootstrap
            .mark_pending_vault_bootstrap_manifest_main_store_applied(staged)
            .and_then(|()| bootstrap.commit_vault_bootstrap_manifest(staged))
            .map(|_| ())
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))
    }
}
