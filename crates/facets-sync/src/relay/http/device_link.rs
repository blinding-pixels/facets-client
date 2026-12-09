use base64::{engine::general_purpose::STANDARD, Engine as _};
use reqwest::{header::CONTENT_TYPE, RequestBuilder};

use crate::relay::transport::device_link::{
    AccountDeviceSignOutRequest, DeviceLinkGrantRequest, DeviceLinkMessage,
    DeviceLinkRedeemRequest, DeviceLinkSlot, DeviceLinkTakeRequest, ACCOUNT_DEVICE_SIGN_OUT_ROUTE,
    DEVICE_LINK_GRANT_ROUTE, DEVICE_LINK_REDEEM_ROUTE,
};
use crate::{validate_request_limit, RelayClientError};

use super::HttpRelayClient;

impl HttpRelayClient {
    fn device_link_request(&self, request: RequestBuilder) -> RequestBuilder {
        self.authorized_async(self.with_configured_control_plane_headers_async(request))
    }

    async fn post_device_link_json<T: serde::Serialize>(
        &self,
        route: &str,
        body: &T,
    ) -> Result<(), RelayClientError> {
        let body =
            serde_json::to_vec(body).map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let request = self
            .http
            .post(format!("{}{route}", self.base_url))
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        self.send_json_async::<serde_json::Value>(self.device_link_request(request))
            .await
            .map(drop)
    }

    pub async fn issue_device_link_grant_async(
        &self,
        grant_sha256: &str,
    ) -> Result<(), RelayClientError> {
        self.post_device_link_json(
            DEVICE_LINK_GRANT_ROUTE,
            &DeviceLinkGrantRequest {
                grant_sha256: grant_sha256.to_string(),
            },
        )
        .await
    }

    pub async fn redeem_device_link_grant_async(
        &self,
        redeem: &DeviceLinkRedeemRequest,
    ) -> Result<(), RelayClientError> {
        self.post_device_link_json(DEVICE_LINK_REDEEM_ROUTE, redeem)
            .await
    }

    pub async fn put_device_link_message_async(
        &self,
        slot: DeviceLinkSlot,
        mailbox_address: &str,
        sealed_message: &[u8],
    ) -> Result<(), RelayClientError> {
        let message = DeviceLinkMessage {
            mailbox_address: mailbox_address.to_string(),
            sealed_message_base64: STANDARD.encode(sealed_message),
        };
        let body =
            serde_json::to_vec(&message).map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let request = self
            .http
            .put(format!("{}{}", self.base_url, slot.route()))
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        let stored: DeviceLinkMessage = self
            .send_json_async(self.device_link_request(request))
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
    ) -> Result<Option<Vec<u8>>, RelayClientError> {
        let body = serde_json::to_vec(&DeviceLinkTakeRequest {
            mailbox_address: mailbox_address.to_string(),
        })
        .map_err(|error| RelayClientError::Decode(error.into()))?;
        let request = self
            .http
            .post(format!("{}{}/take", self.base_url, slot.route()))
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        match self
            .send_json_async::<DeviceLinkMessage>(self.device_link_request(request))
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
            .http
            .post(format!(
                "{}{}",
                self.base_url, ACCOUNT_DEVICE_SIGN_OUT_ROUTE
            ))
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        let echoed: AccountDeviceSignOutRequest = self
            .send_json_async(self.device_link_request(request))
            .await?;
        if echoed != sign_out {
            return Err(RelayClientError::Protocol(
                "device sign-out response mismatch",
            ));
        }
        Ok(())
    }
}
