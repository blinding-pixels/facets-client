pub struct InviteRelayPackageUploadSyncProgressOutcome {
    pub attempted: bool,
    pub handoff: crate::SyncProgressExecutorHandoff,
    pub cause: Option<crate::diagnostics::RuntimeOperationErrorDiagnostic>,
    pub cloud_session_expired: bool,
}
