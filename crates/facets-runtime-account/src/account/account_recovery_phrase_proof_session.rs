use facets_store::StoredLocalAccountBootstrapRecord;

impl<H: crate::account::AccountRuntimeHost + ?Sized> crate::account::RuntimeAccount<'_, H> {
    pub(crate) fn prepare_recovery_phrase_proof_session(
        &self,
        snapshot: &StoredLocalAccountBootstrapRecord,
        display_session_id: u64,
        confirmed_at_unix_ms: u64,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let Some(vault_lineage_id) = snapshot.vault_lineage_id.clone() else {
            return Err(crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY);
        };
        self.recovery_phrase_sessions.prepare_proof_session(
            vault_lineage_id,
            display_session_id,
            confirmed_at_unix_ms,
        )
    }
}
