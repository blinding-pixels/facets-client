use crate::StoreError;
use crate::{NewLocalDeviceIdentityCertificateRecord, StoredLocalDeviceIdentityCertificateRecord};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait LocalDeviceAuthorityStore: Send {
    fn save_local_device_identity_certificate_record(
        &mut self,
        record: NewLocalDeviceIdentityCertificateRecord,
    ) -> Result<StoredLocalDeviceIdentityCertificateRecord, StoreError>;

    fn load_local_device_identity_certificate_record(
        &mut self,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
    ) -> Result<Option<StoredLocalDeviceIdentityCertificateRecord>, StoreError>;

    fn load_account_authority_generation(
        &mut self,
        account_subject: &str,
    ) -> Result<u64, StoreError>;

    fn bump_account_authority_generation(
        &mut self,
        account_subject: &str,
    ) -> Result<u64, StoreError>;

    fn save_account_authority_binding_public_key(
        &mut self,
        account_subject: &str,
        account_binding_public_key: Vec<u8>,
    ) -> Result<(), StoreError>;

    fn align_account_authority_to_pinned_generation(
        &mut self,
        account_subject: &str,
        account_binding_public_key: Vec<u8>,
        pinned_authority_generation: u64,
    ) -> Result<(), StoreError>;

    fn load_account_authority_binding_public_key(
        &mut self,
        account_subject: &str,
    ) -> Result<Option<Vec<u8>>, StoreError>;
}
}
