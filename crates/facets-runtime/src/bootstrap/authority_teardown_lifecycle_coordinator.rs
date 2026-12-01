use crate::FacetsRuntime;
impl FacetsRuntime {
    pub(crate) fn restore_bootstrap_provider_context(
        &self,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let manifest = {
            let mut bootstrap_store = self.vault_bootstrap_store.lock().map_err(
                |std::sync::PoisonError { .. }| {
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
                },
            )?;
            match bootstrap_store
                .load_pending_vault_bootstrap_manifest()
                .map_err(|error| {
                    self.diagnostics
                        .record_runtime_local_failure(
                            "native-account-ceremony",
                            crate::RuntimeDiagnosticStage::LOCAL_STORE,
                            { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_sync_store_error_class(&error) },
                            crate::RuntimeStoreAccessError::Store(error.clone())
                                .diagnostic_retryable(),
                        );
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.diagnostics
                        .record_runtime_local_cause(crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD, crate::RuntimeDiagnosticErrorClass::SECURITY_PROVIDER_RESTORE_PENDING_MANIFEST_LOAD, { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); error.diagnostic_class() }, error.diagnostic_retryable());
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
                })? {
                Some(pending) => Some(pending),
                None => bootstrap_store
                    .load_committed_vault_bootstrap_manifest()
                    .map_err(|error| {
                        self.diagnostics
                            .record_runtime_local_failure(
                                "native-account-ceremony",
                                crate::RuntimeDiagnosticStage::LOCAL_STORE,
                                { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_sync_store_error_class(&error) },
                                crate::RuntimeStoreAccessError::Store(error.clone())
                                    .diagnostic_retryable(),
                            );
                        let error = crate::RuntimeStoreAccessError::Store(error);
                        self.diagnostics
                            .record_runtime_local_cause(crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD, crate::RuntimeDiagnosticErrorClass::SECURITY_PROVIDER_RESTORE_MANIFEST_LOAD, { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); error.diagnostic_class() }, error.diagnostic_retryable());
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
                    })?,
            }
        };
        let Some(manifest) = manifest else {
            return Ok(());
        };
        self.security
            .set_bootstrap_context(&manifest.account_subject, &manifest.device_binding_id)
            .map_err(|error| error.security_failure_diagnostic_class())
    }

    pub(crate) fn close_teardown_gate_for_data_close(
        &self,
    ) -> crate::runtime_authority::TeardownGateClosed<'_> {
        self.sync.abort_detached_sync_work();
        let teardown_gate_closed = self.authority.close_teardown_gate();
        teardown_gate_closed.settle();
        teardown_gate_closed
    }
}
