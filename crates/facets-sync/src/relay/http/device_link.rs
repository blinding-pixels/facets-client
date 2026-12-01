use base64::{engine::general_purpose::STANDARD, Engine as _};
use reqwest::{header::CONTENT_TYPE, RequestBuilder};

use crate::relay::transport::device_link::{
    AccountDeviceSignOutRequest, DeviceLinkMessage, DeviceLinkSlot, DeviceLinkTakeRequest,
    ACCOUNT_DEVICE_SIGN_OUT_ROUTE,
};
use crate::{validate_request_limit, RelayClientError};

use super::HttpRelayClient;

#[derive(Clone, Copy)]
pub struct DeviceLinkRecoveryLink<'a> {
    pub challenge_id: &'a str,
    pub short_code: &'a str,
    pub challenge_nonce: &'a str,
}

impl HttpRelayClient {
    fn device_link_request(
        &self,
        request: RequestBuilder,
        recovery_link: Option<DeviceLinkRecoveryLink<'_>>,
    ) -> RequestBuilder {
        let request = match recovery_link {
            Some(link) => self.account_recovery_link_request(
                request,
                link.challenge_id,
                link.short_code,
                link.challenge_nonce,
            ),
            None => self.with_configured_control_plane_headers_async(request),
        };
        self.authorized_async(request)
    }

    pub async fn put_device_link_message_async(
        &self,
        slot: DeviceLinkSlot,
        mailbox_address: &str,
        sealed_message: &[u8],
        recovery_link: Option<DeviceLinkRecoveryLink<'_>>,
    ) -> Result<(), RelayClientError> {
        let message = DeviceLinkMessage {
            mailbox_address: mailbox_address.to_string(),
            sealed_message_base64: STANDARD.encode(sealed_message),
        };
        let body =
            serde_json::to_vec(&message).map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let request = self
            .async_client
            .put(format!("{}{}", self.base_url, slot.route()))
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        let stored: DeviceLinkMessage = self
            .send_json_async(self.device_link_request(request, recovery_link))
            .await?;
        if stored != message {
            return Err(RelayClientError::Protocol(
                "device link message response mismatch",
            ));
        }
        Ok(())
    }

    pub async fn take_device_link_message_async(
        &self,
        slot: DeviceLinkSlot,
        mailbox_address: &str,
        recovery_link: Option<DeviceLinkRecoveryLink<'_>>,
    ) -> Result<Option<Vec<u8>>, RelayClientError> {
        let body = serde_json::to_vec(&DeviceLinkTakeRequest {
            mailbox_address: mailbox_address.to_string(),
        })
        .map_err(|error| RelayClientError::Decode(error.into()))?;
        let request = self
            .async_client
            .post(format!("{}{}/take", self.base_url, slot.route()))
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        match self
            .send_json_async::<DeviceLinkMessage>(self.device_link_request(request, recovery_link))
            .await
        {
            Ok(message) if message.mailbox_address == mailbox_address => STANDARD
                .decode(&message.sealed_message_base64)
                .map(Some)
                .map_err(|error| RelayClientError::Decode(error.into())),
            Ok(_) => Err(RelayClientError::Protocol(
                "device link message for another mailbox",
            )),
            Err(error)
                if matches!(
                    error.public_parent(),
                    RelayClientError::Relay { status: 404, .. }
                ) =>
            {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    pub async fn sign_out_account_device_async(
        &self,
        device_id: &str,
    ) -> Result<(), RelayClientError> {
        let sign_out = AccountDeviceSignOutRequest {
            device_id: device_id.to_string(),
        };
        let body = serde_json::to_vec(&sign_out)
            .map_err(|error| RelayClientError::Decode(error.into()))?;
        let request = self
            .async_client
            .post(format!(
                "{}{}",
                self.base_url, ACCOUNT_DEVICE_SIGN_OUT_ROUTE
            ))
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        let echoed: AccountDeviceSignOutRequest = self
            .send_json_async(self.device_link_request(request, None))
            .await?;
        if echoed != sign_out {
            return Err(RelayClientError::Protocol(
                "device sign-out response mismatch",
            ));
        }
        Ok(())
    }
}
