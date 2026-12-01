use std::sync::Arc;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;

use super::client::RelayClientError;
use crate::{
    SpaceMemberRequestSignature, RELAY_SPACE_DEVICE_HEADER, RELAY_SPACE_MEMBER_HEADER,
    RELAY_SPACE_MEMBER_PUBLIC_KEY_HEADER, RELAY_SPACE_SIGNATURE_HEADER,
};

pub struct SignedSpaceRequest {
    pub signature: SpaceMemberRequestSignature,
    pub member_public_key: [u8; facets_crypto::SPACE_MEMBER_PUBLIC_KEY_BYTES],
}

pub trait SpaceRequestSigner: Send + Sync {
    fn sign_space_request(
        &self,
        space_id: &str,
        device_label: Option<&str>,
        method: &str,
        path_and_query: &str,
        body: &[u8],
    ) -> Result<SignedSpaceRequest, RelayClientError>;

    fn sign_space_subscription(
        &self,
        space_id: &str,
        scope_id: &str,
        stream_id: &str,
    ) -> Result<SpaceMemberRequestSignature, RelayClientError>;
}

pub type SharedSpaceRequestSigner = Arc<dyn SpaceRequestSigner>;

pub fn space_request_headers(
    signed: &SignedSpaceRequest,
    include_founder_key: bool,
) -> Vec<(&'static str, String)> {
    let mut headers = vec![
        (
            RELAY_SPACE_MEMBER_HEADER,
            signed.signature.member_key_id.clone(),
        ),
        (
            RELAY_SPACE_DEVICE_HEADER,
            signed.signature.device_label.clone(),
        ),
        (
            RELAY_SPACE_SIGNATURE_HEADER,
            URL_SAFE_NO_PAD.encode(&signed.signature.signature),
        ),
    ];
    if include_founder_key {
        headers.push((
            RELAY_SPACE_MEMBER_PUBLIC_KEY_HEADER,
            URL_SAFE_NO_PAD.encode(signed.member_public_key),
        ));
    }
    headers
}
