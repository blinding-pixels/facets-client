pub trait RuntimeSyncProgressReportingAccess {
    fn sync_service_status(&self) -> crate::RuntimeSyncServiceStatus;
    fn record_runtime_store_access_error_causes(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: &crate::RuntimeStoreAccessError,
    ) {
        error.with_store_error(|source| self.record_runtime_store_error_causes(stage, source));
    }
    fn record_runtime_store_error_causes(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: &facets_store::StoreError,
    );
    fn record_runtime_operation_error(
        &self,
        event: crate::diagnostics::RuntimeOperationErrorDiagnostic,
    );
}

pub trait RuntimeRemoteChangePresentation {
    fn note_remote_change_pending_presentation(&self);
}

pub struct ReceivedSpacePage {
    pub operational_state_before: Option<Vec<u8>>,
    pub operational_authors: std::collections::BTreeSet<String>,
}

pub trait RuntimeReceivedSpaceUpdates {
    fn operational_state_before_receipt(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Option<Option<Vec<u8>>>;
    fn refresh_space_derived_records(
        &self,
        space_id: &facets_sync::SpaceId,
        received: Option<ReceivedSpacePage>,
    );
}
