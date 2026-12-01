use crate::MlsArtifactReadFuture;
use facets_sync::{CompositeRelayClient, HttpRelayClient};
use facets_sync::{
    ReadMlsArtifactsForDeviceRequest, ReadMlsArtifactsForDeviceResponse, RelayClientError,
};
pub trait MlsArtifactReadTransport {
    fn read_mls_artifacts_for_device(
        &mut self,
        request: ReadMlsArtifactsForDeviceRequest,
    ) -> Result<ReadMlsArtifactsForDeviceResponse, RelayClientError>;

    fn devices_admitted_for_invite_envelope(
        &mut self,
        envelope_id: &str,
    ) -> Result<Vec<String>, RelayClientError>;

    fn relay_reachable(&mut self) -> Result<(), RelayClientError>;
}

pub trait AsyncMlsArtifactReadTransport {
    fn read_mls_artifacts_for_device_async<'a>(
        &'a mut self,
        request: ReadMlsArtifactsForDeviceRequest,
    ) -> MlsArtifactReadFuture<'a, ReadMlsArtifactsForDeviceResponse>;
}

impl AsyncMlsArtifactReadTransport for HttpRelayClient {
    fn read_mls_artifacts_for_device_async<'a>(
        &'a mut self,
        request: ReadMlsArtifactsForDeviceRequest,
    ) -> MlsArtifactReadFuture<'a, ReadMlsArtifactsForDeviceResponse> {
        Box::pin(HttpRelayClient::read_mls_artifacts_for_device_async(
            self, request,
        ))
    }
}

impl AsyncMlsArtifactReadTransport for CompositeRelayClient {
    fn read_mls_artifacts_for_device_async<'a>(
        &'a mut self,
        request: ReadMlsArtifactsForDeviceRequest,
    ) -> MlsArtifactReadFuture<'a, ReadMlsArtifactsForDeviceResponse> {
        Box::pin(CompositeRelayClient::read_device_mls_artifacts_via_http_async(self, request))
    }
}
