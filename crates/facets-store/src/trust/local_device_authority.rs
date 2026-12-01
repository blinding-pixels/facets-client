use crate::StoreError;
use std::fmt;
use zeroize::Zeroizing;

#[derive(Clone, PartialEq, Eq)]
pub struct NewLocalDeviceIdentityCertificateRecord {
    pub account_subject: String,
    pub device_id: String,
    pub device_binding_id: String,
    pub account_binding_public_key: Vec<u8>,
    pub authority_generation: u64,
    pub device_identity_public_key: Vec<u8>,
    pub device_identity_private_key: Zeroizing<Vec<u8>>,
    pub device_identity_certificate_bytes: Vec<u8>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredLocalDeviceIdentityCertificateRecord {
    pub account_subject: String,
    pub device_id: String,
    pub device_binding_id: String,
    pub account_binding_public_key: Vec<u8>,
    pub authority_generation: u64,
    pub device_identity_public_key: Vec<u8>,
    pub device_identity_private_key: Zeroizing<Vec<u8>>,
    pub device_identity_certificate_bytes: Vec<u8>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

impl fmt::Debug for NewLocalDeviceIdentityCertificateRecord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NewLocalDeviceIdentityCertificateRecord")
            .field("account_subject", &redact_text(&self.account_subject))
            .field("device_id", &redact_text(&self.device_id))
            .field("device_binding_id", &redact_text(&self.device_binding_id))
            .field(
                "account_binding_public_key",
                &redact_bytes(&self.account_binding_public_key),
            )
            .field("authority_generation", &self.authority_generation)
            .field(
                "device_identity_public_key",
                &redact_bytes(&self.device_identity_public_key),
            )
            .field(
                "device_identity_private_key",
                &redact_bytes(&self.device_identity_private_key),
            )
            .field(
                "device_identity_certificate_bytes",
                &redact_bytes(&self.device_identity_certificate_bytes),
            )
            .finish()
    }
}

impl fmt::Debug for StoredLocalDeviceIdentityCertificateRecord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StoredLocalDeviceIdentityCertificateRecord")
            .field("account_subject", &redact_text(&self.account_subject))
            .field("device_id", &redact_text(&self.device_id))
            .field("device_binding_id", &redact_text(&self.device_binding_id))
            .field(
                "account_binding_public_key",
                &redact_bytes(&self.account_binding_public_key),
            )
            .field("authority_generation", &self.authority_generation)
            .field(
                "device_identity_public_key",
                &redact_bytes(&self.device_identity_public_key),
            )
            .field(
                "device_identity_private_key",
                &redact_bytes(&self.device_identity_private_key),
            )
            .field(
                "device_identity_certificate_bytes",
                &redact_bytes(&self.device_identity_certificate_bytes),
            )
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .field("updated_at_unix_ms", &self.updated_at_unix_ms)
            .finish()
    }
}

pub(crate) fn validate_new_local_device_identity_certificate_record(
    record: &NewLocalDeviceIdentityCertificateRecord,
) -> Result<(), StoreError> {
    validate_local_device_identity_certificate_fields(
        &record.account_subject,
        &record.device_id,
        &record.device_binding_id,
        record.authority_generation,
        &record.account_binding_public_key,
        &record.device_identity_public_key,
        &record.device_identity_private_key,
        &record.device_identity_certificate_bytes,
    )
}

pub(crate) fn validate_loaded_local_device_identity_certificate_record(
    record: StoredLocalDeviceIdentityCertificateRecord,
) -> Result<StoredLocalDeviceIdentityCertificateRecord, StoreError> {
    validate_local_device_identity_certificate_fields(
        &record.account_subject,
        &record.device_id,
        &record.device_binding_id,
        record.authority_generation,
        &record.account_binding_public_key,
        &record.device_identity_public_key,
        &record.device_identity_private_key,
        &record.device_identity_certificate_bytes,
    )?;
    Ok(record)
}

#[allow(
    clippy::too_many_arguments,
    reason = "validates each persisted certificate column individually before the row is accepted"
)]
fn validate_local_device_identity_certificate_fields(
    account_subject: &str,
    device_id: &str,
    device_binding_id: &str,
    authority_generation: u64,
    account_binding_public_key: &[u8],
    device_identity_public_key: &[u8],
    device_identity_private_key: &[u8],
    device_identity_certificate_bytes: &[u8],
) -> Result<(), StoreError> {
    crate::validation::validate_text(crate::StoreValidationField::AccountSubject, account_subject)?;
    if account_subject.trim().is_empty() {
        return Err(StoreError::EmptyAccountSubject);
    }
    crate::validate_device_id(device_id)?;
    crate::validate_device_binding_id(device_binding_id)?;
    if authority_generation == 0
        || account_binding_public_key.is_empty()
        || device_identity_public_key.is_empty()
        || device_identity_private_key.is_empty()
        || device_identity_certificate_bytes.is_empty()
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn redact_text(value: &str) -> String {
    if value.is_empty() {
        "<empty>".to_string()
    } else {
        "<redacted>".to_string()
    }
}

fn redact_bytes(value: &[u8]) -> String {
    format!("<redacted:{}>", value.len())
}
