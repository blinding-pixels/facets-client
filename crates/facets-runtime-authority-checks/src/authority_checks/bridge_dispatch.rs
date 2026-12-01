use super::{AuthorityChecksRuntimeHost, RuntimeAuthorityChecks};
pub use facets_runtime_foundation::runtime_authority::LocalBridgeDispatchAuthority;
impl<H: AuthorityChecksRuntimeHost + ?Sized> RuntimeAuthorityChecks<'_, H> {
    pub fn pin_local_bridge_dispatch_authority(
        &self,
        expected_authority_fingerprint: &str,
    ) -> Result<LocalBridgeDispatchAuthority, RuntimeCommandReport> {
        let generation =
            match LocalBridgeDispatchAuthority::current_local_bridge_dispatch_authority() {
                Some(authority) => authority.store_access_generation_for_dispatch(self.store),
                None => Some(self.authority.store_access_generation()),
            };
        let (generation, _ticket) = generation
            .and_then(|generation| {
                self.authority
                    .enter_store_access_in_generation(generation)
                    .map(|ticket| (generation, ticket))
            })
            .ok_or_else(|| {
                report_local_bridge_dispatch_failure(
                    self,
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY,
                );
                RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY,
                )
            })?;
        if self.authority.local_bridge_authority_fingerprint() != expected_authority_fingerprint {
            report_local_bridge_dispatch_failure(
                self,
                crate::RuntimeDiagnosticErrorClass::CLI_GRANT_STALE,
            );
            return Err(RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::CLI_GRANT_STALE,
            ));
        }
        Ok(LocalBridgeDispatchAuthority::new(
            std::sync::Arc::clone(self.store),
            self.authority.store_access_gate(),
            generation,
        ))
    }
}

fn report_local_bridge_dispatch_failure(
    runtime: &RuntimeAuthorityChecks<'_, impl AuthorityChecksRuntimeHost + ?Sized>,
    error_class: crate::RuntimeDiagnosticErrorClass,
) {
    runtime.diagnostics.record_runtime_local_failure(
        "local-bridge-dispatch",
        crate::RuntimeDiagnosticStage::AUTHORITY_TRANSITION,
        error_class,
        error_class == crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY,
    );
}

use crate::runtime_foundation::command_status::RuntimeCommandReport;
