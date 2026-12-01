use reqwest::{header::CONTENT_TYPE, RequestBuilder, Url};

use crate::relay::transport::account_recovery::{
    AccountRecoveryConfirmationRequest, AccountRecoveryConfirmationResponse,
    AccountRecoveryNoticePage, AccountRecoveryWrapResponse, AccountRecoveryWrapUploadRequest,
};
use crate::relay::transport::vault_backups::{
    VaultBackupRecoveryLinkStatusResponse, VAULT_BACKUP_RECOVERY_LINK_CHALLENGE_HEADER,
    VAULT_BACKUP_RECOVERY_LINK_CODE_HEADER, VAULT_BACKUP_RECOVERY_LINK_NONCE_HEADER,
};
use crate::{validate_request_limit, RelayClientError};

use super::HttpRelayClient;

impl HttpRelayClient {
    pub async fn upload_account_recovery_wrap_async(
        &self,
        expected_facets_account_id: &str,
        request: &AccountRecoveryWrapUploadRequest,
    ) -> Result<AccountRecoveryWrapResponse, RelayClientError> {
        let body =
            serde_json::to_vec(request).map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let url = format!("{}/v1/account-recovery/wrap", self.base_url);
        let http_request = self
            .async_client
            .put(url)
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        let http_request = self.with_configured_control_plane_headers_async(http_request);
        let response: AccountRecoveryWrapResponse = self
            .send_json_async(self.authorized_async(http_request))
            .await?;
        if response.facets_account_id != expected_facets_account_id
            || response.vault_id != request.vault_id
            || response.wrap_id != request.wrap_id
            || response.root_generation != request.root_generation
            || response.wrapped_root_base64 != request.wrapped_root_base64
            || response.recovery_root_binding_mac_base64 != request.recovery_root_binding_mac_base64
            || response.public_metadata_json != request.public_metadata_json
        {
            return Err(RelayClientError::Protocol(
                "account recovery wrap response mismatch",
            ));
        }
        Ok(response)
    }

    pub async fn account_recovery_link_status_async(
        &self,
        challenge_id: &str,
        short_code: &str,
        challenge_nonce: &str,
    ) -> Result<VaultBackupRecoveryLinkStatusResponse, RelayClientError> {
        let request = self.account_recovery_link_request(
            self.async_client
                .get(format!("{}/v1/account-recovery/link/status", self.base_url)),
            challenge_id,
            short_code,
            challenge_nonce,
        );
        self.send_json_async(self.authorized_async(request)).await
    }

    pub async fn fetch_account_recovery_wrap_async(
        &self,
        challenge_id: &str,
        short_code: &str,
        challenge_nonce: &str,
    ) -> Result<AccountRecoveryWrapResponse, RelayClientError> {
        let request = self.account_recovery_link_request(
            self.async_client
                .get(format!("{}/v1/account-recovery/wrap", self.base_url)),
            challenge_id,
            short_code,
            challenge_nonce,
        );
        self.send_json_async(self.authorized_async(request)).await
    }

    pub async fn confirm_account_recovery_async(
        &self,
        request: &AccountRecoveryConfirmationRequest,
    ) -> Result<AccountRecoveryConfirmationResponse, RelayClientError> {
        let body =
            serde_json::to_vec(request).map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let http_request = self
            .async_client
            .post(format!("{}/v1/account-recovery/confirm", self.base_url))
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        let response: AccountRecoveryConfirmationResponse = self
            .send_json_async(self.authorized_async(http_request))
            .await?;
        if response.notice.notice_id.trim().is_empty() {
            return Err(RelayClientError::Protocol(
                "account recovery confirmation omitted notice id",
            ));
        }
        Ok(response)
    }

    pub async fn list_account_recovery_notices_async(
        &self,
        before_notice_id: Option<&str>,
    ) -> Result<AccountRecoveryNoticePage, RelayClientError> {
        let mut url = Url::parse(&format!("{}/v1/account-recovery/notices", self.base_url))
            .map_err(|error| RelayClientError::Decode(crate::RelayFailureDetail::Url(error)))?;
        if let Some(before_notice_id) = before_notice_id {
            url.query_pairs_mut()
                .append_pair("beforeNoticeId", before_notice_id);
        }
        let request = self.with_configured_control_plane_headers_async(self.async_client.get(url));
        self.send_json_async(self.authorized_async(request)).await
    }

    pub(super) fn account_recovery_link_request(
        &self,
        request: RequestBuilder,
        challenge_id: &str,
        short_code: &str,
        challenge_nonce: &str,
    ) -> RequestBuilder {
        request
            .header(VAULT_BACKUP_RECOVERY_LINK_CHALLENGE_HEADER, challenge_id)
            .header(VAULT_BACKUP_RECOVERY_LINK_CODE_HEADER, short_code)
            .header(VAULT_BACKUP_RECOVERY_LINK_NONCE_HEADER, challenge_nonce)
    }
}
