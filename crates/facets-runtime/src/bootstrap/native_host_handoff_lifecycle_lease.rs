use crate::FacetsRuntime;
pub use facets_runtime_foundation::NativeHostHandoffLease;

impl FacetsRuntime {
    pub fn host_handoff(&self) -> Option<NativeHostHandoffLease<'_>> {
        let ticket = self.authority.enter_os_handoff()?;
        self.background()
            .require_live_host_authority()
            .map(Some)
            .unwrap_or_else(|error| {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_NATIVE_HANDOFF_LIVE_AUTHORITY,
                    error.diagnostic_class(),
                    false,
                );
                None
            })?;
        Some(NativeHostHandoffLease::new(self, ticket))
    }
}
