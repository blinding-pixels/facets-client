use crate::{FacetsRuntime, RuntimeBootstrapSecretPort, RuntimeBootstrapSecretSlot};
use facets_crypto::{BackgroundOpenKey, Zeroizing};
use std::sync::Arc;

const SLOT: RuntimeBootstrapSecretSlot = RuntimeBootstrapSecretSlot::BackgroundOpenKey;

pub(crate) struct BackgroundOpenKeychain(Arc<dyn RuntimeBootstrapSecretPort + Send + Sync>);

impl crate::BackgroundOpenKeyring for BackgroundOpenKeychain {
    fn load_key(&self) -> Result<Option<BackgroundOpenKey>, crate::RuntimeDiagnosticErrorClass> {
        match self.0.load(SLOT).map_err(|failure| failure.diagnostic)? {
            Some(bytes) => BackgroundOpenKey::from_bytes(&bytes)
                .map(Some)
                .map_err(|failure| {
                    crate::diagnostics::runtime_vault_provider_diagnostic_class(
                        failure.diagnostic_class(),
                    )
                }),
            None => Ok(None),
        }
    }

    fn store_key(&self, key: &BackgroundOpenKey) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        self.delete_key()?;
        match self
            .0
            .add_if_absent(SLOT, Zeroizing::new(key.expose_bytes().to_vec()))
            .map_err(|failure| failure.diagnostic)?
        {
            Some(_) => Ok(()),
            None => Err(crate::RuntimeDiagnosticErrorClass::BACKGROUND_OPEN_KEY_ADD),
        }
    }

    fn delete_key(&self) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        self.0.delete(SLOT).map_err(|failure| failure.diagnostic)
    }
}

impl FacetsRuntime {
    pub(crate) fn remove_background_wrap(&self) -> Result<(), crate::SecurityFailure> {
        match self.background_open_keychain() {
            Some(keychain) => self.security.remove_background_wrap(
                &self.store,
                &self.vault_bootstrap_store,
                &keychain,
            ),
            None => Ok(()),
        }
    }

    pub(crate) fn background_open_keychain(&self) -> Option<BackgroundOpenKeychain> {
        self.authority
            .keeps_background_work_behind_presentation_lock()
            .then(|| self.device_secret_port.clone())
            .flatten()
            .map(BackgroundOpenKeychain)
    }
}

impl FacetsRuntime {
    pub(crate) fn ensure_background_wrap_for_open_data(&self) {
        let Some(keychain) = self.background_open_keychain() else {
            return;
        };
        let record = |class| {
            self.diagnostics.record_runtime_local_failure(
                "background-wrap",
                crate::RuntimeDiagnosticStage::BACKGROUND_WRAP,
                class,
                false,
            );
        };
        let inputs = match self.security.background_wrap_inputs(
            &self.store,
            &self.vault_bootstrap_store,
            &keychain,
        ) {
            Ok(Some(inputs)) => inputs,
            Ok(None) => return,
            Err(failure) => return record(failure.security_failure_diagnostic_class()),
        };
        let planned = match self
            .account()
            .with_host_local_root(|root| self.security.plan_background_wrap(&inputs, root))
        {
            Ok(Ok(planned)) => planned,
            Ok(Err(failure)) => return record(failure.security_failure_diagnostic_class()),
            Err(unavailable) => return record(unavailable.reason.diagnostic_class()),
        };
        if let Err(failure) = self.security.apply_background_wrap(
            &self.store,
            &self.vault_bootstrap_store,
            &keychain,
            inputs,
            planned,
        ) {
            record(failure.security_failure_diagnostic_class());
        }
    }
}
