use crate::validation::required_text_is_invalid;
use crate::StoreError;

pub const MAX_LOCAL_PROFILE_AVATAR_ORIGINAL_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, PartialEq, Eq)]
pub struct NewLocalProfileAvatarAsset {
    pub account_id: String,
    pub asset_id: String,
    pub original_media_type: String,
    pub original_bytes: Vec<u8>,
    pub normalized_media_type: String,
    pub normalized_bytes: Vec<u8>,
    pub normalized_sha256_hex: String,
    pub crop_x_bps: u16,
    pub crop_y_bps: u16,
    pub crop_size_bps: u16,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredLocalProfileAvatarAsset {
    pub account_id: String,
    pub asset_id: String,
    pub original_media_type: String,
    pub original_bytes: Vec<u8>,
    pub normalized_media_type: String,
    pub normalized_bytes: Vec<u8>,
    pub normalized_sha256_hex: String,
    pub crop_x_bps: u16,
    pub crop_y_bps: u16,
    pub crop_size_bps: u16,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

pub(crate) fn validate_new_local_profile_avatar_asset(
    asset: &NewLocalProfileAvatarAsset,
) -> Result<(), StoreError> {
    validate_profile_avatar_fields(
        &asset.account_id,
        &asset.asset_id,
        &asset.original_media_type,
        &asset.original_bytes,
        &asset.normalized_media_type,
        &asset.normalized_bytes,
        &asset.normalized_sha256_hex,
        asset.crop_x_bps,
        asset.crop_y_bps,
        asset.crop_size_bps,
    )
}

pub(crate) fn validate_loaded_local_profile_avatar_asset(
    asset: StoredLocalProfileAvatarAsset,
) -> Result<StoredLocalProfileAvatarAsset, StoreError> {
    validate_profile_avatar_fields(
        &asset.account_id,
        &asset.asset_id,
        &asset.original_media_type,
        &asset.original_bytes,
        &asset.normalized_media_type,
        &asset.normalized_bytes,
        &asset.normalized_sha256_hex,
        asset.crop_x_bps,
        asset.crop_y_bps,
        asset.crop_size_bps,
    )?;
    if asset.created_at_unix_ms == 0 || asset.updated_at_unix_ms < asset.created_at_unix_ms {
        return Err(StoreError::InvalidLocalAccountState);
    }
    Ok(asset)
}

#[allow(
    clippy::too_many_arguments,
    reason = "validates each persisted avatar column individually before the row is accepted"
)]
fn validate_profile_avatar_fields(
    account_id: &str,
    asset_id: &str,
    original_media_type: &str,
    original_bytes: &[u8],
    normalized_media_type: &str,
    normalized_bytes: &[u8],
    normalized_sha256_hex: &str,
    crop_x_bps: u16,
    crop_y_bps: u16,
    crop_size_bps: u16,
) -> Result<(), StoreError> {
    if required_text_is_invalid(account_id)
        || required_text_is_invalid(asset_id)
        || required_text_is_invalid(original_media_type)
        || original_bytes.is_empty()
        || original_bytes.len() > MAX_LOCAL_PROFILE_AVATAR_ORIGINAL_BYTES
        || normalized_media_type != "image/jpeg"
        || normalized_bytes.is_empty()
        || normalized_bytes.len() > facets_sync::account_picture::MAX_ACCOUNT_PICTURE_BYTES
        || facets_crypto::Sha256Hex::parse(normalized_sha256_hex).is_err()
        || crop_size_bps == 0
        || crop_x_bps > 10_000
        || crop_y_bps > 10_000
        || crop_size_bps > 10_000
    {
        return Err(StoreError::InvalidLocalAccountState);
    }
    Ok(())
}

impl std::fmt::Debug for NewLocalProfileAvatarAsset {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NewLocalProfileAvatarAsset")
            .field("account_id", &self.account_id)
            .field("asset_id", &self.asset_id)
            .field(
                "original_bytes",
                &format_args!("<redacted:{}>", self.original_bytes.len()),
            )
            .field(
                "normalized_bytes",
                &format_args!("<redacted:{}>", self.normalized_bytes.len()),
            )
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for StoredLocalProfileAvatarAsset {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredLocalProfileAvatarAsset")
            .field("account_id", &self.account_id)
            .field("asset_id", &self.asset_id)
            .field(
                "original_bytes",
                &format_args!("<redacted:{}>", self.original_bytes.len()),
            )
            .field(
                "normalized_bytes",
                &format_args!("<redacted:{}>", self.normalized_bytes.len()),
            )
            .finish_non_exhaustive()
    }
}
