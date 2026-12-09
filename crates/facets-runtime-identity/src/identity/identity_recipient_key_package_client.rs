use base64::{engine::general_purpose::STANDARD, Engine as _};
use facets_sync::relay::transport::recipient_key_packages::{
    ConsumedRecipientKeyPackageField, RecipientKeyPackageAdmittedDeviceRequest,
    RecipientKeyPackageAdmittedDeviceResponse, RecipientKeyPackageConsumeRequest,
    RecipientKeyPackageConsumeResponse, RecipientKeyPackagePoolStatusResponse,
    RecipientKeyPackagePublicationEntry, RecipientKeyPackagePublicationRequest,
    RecipientKeyPackagePurgeRequest,
};
use facets_sync::{validate_request_limit, RelayClientError, RelayControlPlaneHeaders};
use reqwest::header::CONTENT_TYPE;

use super::identity_assertion_publication::HttpIdentityAssertionPublicationClient;
use facets_runtime_foundation::runtime_foundation::recipient_admission_contracts::{
    RecipientKeyPackagePoolTransport, RuntimeConsumedRecipientKeyPackage,
    RuntimeRecipientKeyPackagePoolStatus, RuntimeRecipientKeyPackagePublication,
};

impl RecipientKeyPackagePoolTransport for HttpIdentityAssertionPublicationClient {
    type Error = RelayClientError;

    fn publish_key_packages(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        key_packages: Vec<RuntimeRecipientKeyPackagePublication>,
    ) -> Result<RuntimeRecipientKeyPackagePoolStatus, Self::Error> {
        let body = serde_json::to_vec(&RecipientKeyPackagePublicationRequest {
            device_id: headers.device_id.clone(),
            key_packages: key_packages
                .into_iter()
                .map(|publication| RecipientKeyPackagePublicationEntry {
                    key_package_id: publication.key_package_id,
                    key_package_bytes_base64: STANDARD.encode(publication.key_package_bytes),
                })
                .collect(),
        })
        .map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let request = self
            .client
            .post(format!(
                "{}/v1/control/recipient-key-packages",
                self.base_url
            ))
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        self.send_json::<RecipientKeyPackagePoolStatusResponse>(self.authorized(request, headers))
            .map(runtime_recipient_key_package_pool_status)
    }

    fn consume_key_packages(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        owner: &facets_runtime_foundation::InviteEnvelopeOwnerSecret,
        target_facets_account_id: &str,
        envelope_id: &str,
        exclude_device_id: Option<&str>,
    ) -> Result<Vec<RuntimeConsumedRecipientKeyPackage>, Self::Error> {
        let body = serde_json::to_vec(&RecipientKeyPackageConsumeRequest {
            target_facets_account_id: target_facets_account_id.to_string(),
            envelope_id: envelope_id.to_string(),
            exclude_device_id: exclude_device_id.map(str::to_string),
        })
        .map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let request = self
            .client
            .post(format!(
                "{}/v1/control/recipient-key-packages/consume",
                self.base_url
            ))
            .header(
                facets_sync::relay::transport::invite_packages::INVITE_ENVELOPE_OWNER_HEADER,
                facets_sync::relay::transport::invite_packages::invite_envelope_owner_header_value(
                    owner.relay_presentation_bytes(),
                ),
            )
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        let response = self
            .send_json::<RecipientKeyPackageConsumeResponse>(self.authorized(request, headers))?;
        response
            .key_packages
            .into_iter()
            .map(runtime_consumed_recipient_key_package)
            .collect()
    }

    fn recipient_key_package_pool_status(
        &mut self,
        headers: &RelayControlPlaneHeaders,
    ) -> Result<RuntimeRecipientKeyPackagePoolStatus, Self::Error> {
        let request = self.client.get(format!(
            "{}/v1/control/recipient-key-packages",
            self.base_url
        ));
        self.send_json::<RecipientKeyPackagePoolStatusResponse>(self.authorized(request, headers))
            .map(runtime_recipient_key_package_pool_status)
    }

    fn purge_recipient_key_package_pool(
        &mut self,
        headers: &RelayControlPlaneHeaders,
    ) -> Result<RuntimeRecipientKeyPackagePoolStatus, Self::Error> {
        let body = serde_json::to_vec(&RecipientKeyPackagePurgeRequest {
            device_id: headers.device_id.clone(),
        })
        .map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let request = self
            .client
            .post(format!(
                "{}/v1/control/recipient-key-packages/purge",
                self.base_url
            ))
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        self.send_json::<RecipientKeyPackagePoolStatusResponse>(self.authorized(request, headers))
            .map(runtime_recipient_key_package_pool_status)
    }

    fn devices_admitted_for_invite_envelope(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        envelope_id: &str,
    ) -> Result<Vec<String>, Self::Error> {
        let body = serde_json::to_vec(&RecipientKeyPackageAdmittedDeviceRequest {
            envelope_id: envelope_id.to_string(),
        })
        .map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let request = self
            .client
            .post(format!(
                "{}/v1/control/recipient-key-packages/admitted-device",
                self.base_url
            ))
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        Ok(self
            .send_json::<RecipientKeyPackageAdmittedDeviceResponse>(
                self.authorized(request, headers),
            )?
            .device_ids)
    }
}

fn runtime_recipient_key_package_pool_status(
    response: RecipientKeyPackagePoolStatusResponse,
) -> RuntimeRecipientKeyPackagePoolStatus {
    RuntimeRecipientKeyPackagePoolStatus {
        unconsumed_count: response.unconsumed_count,
        held_key_package_ids: response.held_key_package_ids,
        unclaimed_last_resort_key_package_id: response.unclaimed_last_resort_key_package_id,
    }
}

fn runtime_consumed_recipient_key_package(
    field: ConsumedRecipientKeyPackageField,
) -> Result<RuntimeConsumedRecipientKeyPackage, RelayClientError> {
    Ok(RuntimeConsumedRecipientKeyPackage {
        facets_account_id: field.facets_account_id,
        device_id: field.device_id,
        key_package_id: field.key_package_id,
        key_package_bytes: STANDARD
            .decode(field.key_package_bytes_base64)
            .map_err(|error| RelayClientError::Decode(error.into()))?,
    })
}

#[derive(Default)]
pub struct IdentityInviteEnvelopeAdmissionLookup;
impl IdentityInviteEnvelopeAdmissionLookup {
    pub fn lookup(
        &self,
        config: facets_sync::RelayClientConfig,
        client: std::sync::Arc<facets_sync::BlockingRelayHttp>,
        headers: &facets_sync::RelayControlPlaneHeaders,
        envelope_id: &str,
        diagnostics: std::sync::Arc<crate::RuntimeDiagnosticsRecorder>,
    ) -> Result<Vec<String>, facets_sync::RelayClientError> {
        use facets_runtime_foundation::RecipientKeyPackagePoolTransport;
        let mut client =
            super::HttpIdentityAssertionPublicationClient::new(config, client, diagnostics)?;
        client.devices_admitted_for_invite_envelope(headers, envelope_id)
    }
}
