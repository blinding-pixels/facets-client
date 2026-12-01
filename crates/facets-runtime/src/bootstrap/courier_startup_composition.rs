use crate::sync::courier_registry_receive_host::CourierRegistryReceiveHost;
use crate::FacetsRuntime;
use facets_runtime_foundation::runtime_foundation::runtime_control_contracts::ReceivedControlEnvelopeStep;
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication;
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProjectionReceiveOutcome;

impl CourierRegistryReceiveHost for FacetsRuntime {
    type DocumentPageParts = crate::project_documents::DocumentLanePageParts;
    fn refuse_native_row_from_removed_device(
        &self,
        authority: &facets_sync::SyncAuthorityState,
        envelope: &facets_sync::SyncEnvelope,
        relay_sequence: u64,
        native_receive: Option<&facets_store::NativeReceiveCoordinates>,
    ) -> Result<(), facets_store::StoreError> {
        self.sync_authority_progression()
            .refuse_native_row_from_removed_device(
                authority,
                envelope,
                relay_sequence,
                native_receive,
            )
    }
}

pub(crate) fn sync_courier_startup_registrations<
    H: CourierRegistryReceiveHost
        + crate::files::FilesCourierReceiveHost
        + crate::runtime_control::ControlCourierReceiveHost
        + crate::spaces::SpacesCourierReceiveHost<H::DocumentPageParts>
        + crate::project_documents::ProjectDocumentCourierReceiveHost<H::DocumentPageParts>,
>() -> Vec<crate::sync::courier_startup_registry::CourierRegisteredReceiver<H, H::DocumentPageParts>>
{
    let mut entries = Vec::new();
    crate::runtime_control::register_control_courier_receiver(&mut entries);
    crate::files::register_files_courier_receiver(&mut entries);
    crate::spaces::register_spaces_courier_receivers(&mut entries);
    crate::sync::protocol_cycle::register_native_courier_receivers(&mut entries);
    crate::project_documents::register_document_courier_receivers(&mut entries);
    entries
}

pub(crate) fn freeze_sync_courier_startup_registry<
    H: CourierRegistryReceiveHost
        + crate::files::FilesCourierReceiveHost
        + crate::runtime_control::ControlCourierReceiveHost
        + crate::spaces::SpacesCourierReceiveHost<H::DocumentPageParts>
        + crate::project_documents::ProjectDocumentCourierReceiveHost<H::DocumentPageParts>,
>() -> crate::sync::courier_startup_registry::CourierStartupRegistry<H> {
    crate::sync::courier_startup_registry::CourierStartupRegistry::freeze(
        sync_courier_startup_registrations(),
    )
    .expect("sync courier startup registrations must be valid")
}

pub fn render_sync_courier_registry_map() -> String {
    use std::fmt::Write;
    let registry = freeze_sync_courier_startup_registry::<crate::FacetsRuntime>();
    let mut output = String::from(
        "# Sync courier registry map\n\nStatic startup descriptors and port declarations. Live pushes only wake; they do not dispatch receivers. The opaque fallback runs only after all earlier native selectors and retains the existing MLS authority and binding checks. Document Snapshot is a registered refusal.\n\n| Owner feature | Selector | Envelope kinds | Body kinds | Outer lane | Phase | Precedence | Relay route templates |\n| --- | --- | --- | --- | --- | --- | --- | --- |\n",
    );
    for entry in registry.entries() {
        let descriptor = &entry.descriptor;
        writeln!(
            &mut output,
            "| {} | {:?} | {:?} | {:?} | {:?} | {:?} | {} | {} |",
            descriptor.owner_feature,
            descriptor.selector,
            descriptor.envelope_kinds,
            descriptor.body_kinds,
            descriptor.outer_lane,
            descriptor.phase,
            descriptor.precedence,
            descriptor.relay_routes.join("<br>")
        )
        .expect("writing the static courier map cannot fail");
    }
    output
}

impl crate::files::FilesCourierReceiveHost for FacetsRuntime {
    fn apply_received_openmls_files_tree_envelope(
        &self,
        public_data: &facets_sync::RelaySignedHeader,
        relay_sequence: u64,
        processed: ProcessedOpenMlsSyncApplication,
    ) -> Result<facets_sync::ReplayAppendOutcome, facets_store::StoreError> {
        self.files().apply_received_openmls_files_tree_envelope(
            public_data,
            relay_sequence,
            processed,
        )
    }
}

impl crate::runtime_control::ControlCourierReceiveHost for FacetsRuntime {
    fn apply_applied_openmls_control_cursor(
        &self,
        store: crate::bootstrap::main_store_access::MainStoreGuard<'_>,
        control: facets_sync::ReplayControlEnvelope,
        current_authority: facets_store::StoredSyncAuthorityState,
        author_signing_public_key: &[u8],
    ) -> Result<facets_sync::ReplayAppendOutcome, facets_store::StoreError> {
        self.runtime_control().apply_applied_openmls_control_cursor(
            store,
            control,
            current_authority,
            author_signing_public_key,
        )
    }
    fn apply_received_openmls_control_envelope(
        &self,
        control: facets_sync::ReplayControlEnvelope,
        processed: ProcessedOpenMlsSyncApplication,
    ) -> Result<ReceivedControlEnvelopeStep, facets_store::StoreError> {
        self.runtime_control()
            .apply_received_openmls_control_envelope(control, processed)
    }
}

impl crate::spaces::SpacesCourierReceiveHost<crate::project_documents::DocumentLanePageParts>
    for FacetsRuntime
{
    fn apply_received_openmls_projection_update(
        &self,
        space_id: &facets_sync::SpaceId,
        processed: ProcessedOpenMlsSyncApplication,
        relay_sequence: u64,
        origin_id: &str,
    ) -> Result<ProjectionReceiveOutcome, facets_store::StoreError> {
        self.spaces().apply_received_openmls_projection_update(
            space_id,
            processed,
            relay_sequence,
            origin_id,
        )
    }
}

impl
    crate::project_documents::ProjectDocumentCourierReceiveHost<
        crate::project_documents::DocumentLanePageParts,
    > for FacetsRuntime
{
    fn commit_received_document_lane_body(
        &self,
        authority: &facets_sync::SyncAuthorityState,
        envelope: &facets_sync::SyncEnvelope,
        public_data: &facets_sync::RelaySignedHeader,
        body: facets_crypto::ProjectDocumentEpochBody,
        relay_sequence: u64,
        removal_cutoff_replay: bool,
        page_parts: &mut crate::project_documents::DocumentLanePageParts,
    ) -> Result<crate::project_documents::DocumentLaneReplayReceipt, crate::RuntimeStoreAccessError>
    {
        self.project_documents().commit_received_document_lane_body(
            authority,
            envelope,
            public_data,
            body,
            relay_sequence,
            removal_cutoff_replay,
            page_parts,
        )
    }
}
