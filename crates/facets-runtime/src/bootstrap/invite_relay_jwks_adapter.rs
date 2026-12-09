pub(crate) struct InviteRelayJwksAdapter(
    crate::identity::clerk_jwks_trust::ConfiguredClerkJwksFetcher,
);

impl crate::sync::InviteRelayJwksFetch for InviteRelayJwksAdapter {
    fn fetch(
        &self,
        client: &facets_sync::BlockingRelayHttp,
        expected_issuer_url: &str,
        limits: facets_sync::RelayPayloadLimits,
        diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    ) -> Result<Vec<u8>, facets_sync::RelayClientError> {
        self.0
            .fetch(client, expected_issuer_url, limits, diagnostics)
    }
}

pub(crate) fn invite_relay_jwks_fetch() -> std::sync::Arc<dyn crate::sync::InviteRelayJwksFetch> {
    std::sync::Arc::new(InviteRelayJwksAdapter(
        crate::identity::clerk_jwks_trust::ConfiguredClerkJwksFetcher,
    ))
}
