pub(crate) struct InviteEnvelopeAdmissionAdapter(
    std::sync::Arc<facets_sync::BlockingRelayHttp>,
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
        crate::identity::IdentityInviteEnvelopeAdmissionLookup.lookup(
            config,
            std::sync::Arc::clone(&self.0),
            headers,
            envelope_id,
            std::sync::Arc::clone(&self.1),
        )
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
                self.sync.relay_blocking_http_client()?,
                std::sync::Arc::clone(&self.diagnostics),
            )),
        )
    }
}
