pub(crate) struct InviteEnvelopeAdmissionAdapter(
    crate::identity::IdentityInviteEnvelopeAdmissionLookup,
    std::sync::Arc<crate::RuntimeDiagnosticsRecorder>,
);
impl crate::sync::space_membership_mls_artifact_transport::InviteEnvelopeAdmissionLookup
    for InviteEnvelopeAdmissionAdapter
{
    fn lookup(
        &self,
        config: facets_sync::RelayClientConfig,
        headers: &facets_sync::RelayControlPlaneHeaders,
        envelope_id: &str,
    ) -> Result<Vec<String>, facets_sync::RelayClientError> {
        self.0
            .lookup(config, headers, envelope_id, std::sync::Arc::clone(&self.1))
    }
}
impl crate::FacetsRuntime {
    pub(crate) fn configured_relay_mls_artifact_reader(
        &self,
        config: facets_sync::RelayClientConfig,
        headers: facets_sync::RelayControlPlaneHeaders,
    ) -> Result<crate::sync::RelayMlsArtifactReader, facets_sync::RelayClientError> {
        crate::sync::RelayMlsArtifactReader::new(
            config,
            headers,
            std::sync::Arc::new(InviteEnvelopeAdmissionAdapter(
                crate::identity::IdentityInviteEnvelopeAdmissionLookup,
                std::sync::Arc::clone(&self.diagnostics),
            )),
        )
    }
}
