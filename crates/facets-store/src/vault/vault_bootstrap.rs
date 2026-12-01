use crate::NewVaultDeviceBinding;

#[derive(Clone, PartialEq, Eq)]
pub struct VaultRecoveryDeviceReplacement {
    pub expected_device_binding_id: String,
    pub replacement: NewVaultDeviceBinding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountJoin {
    Recovery { authority_generation: u64 },
    Transfer,
    Link { authority_generation: u64 },
}

#[derive(Clone, PartialEq, Eq)]
pub struct VaultRecoveryAuthorityReplacement {
    pub account_binding_public_key: Vec<u8>,
    pub device: Option<VaultRecoveryDeviceReplacement>,
    pub join: AccountJoin,
    pub device_list_contents: Option<String>,
    pub retired_wake_address: Option<String>,
    pub recovery_phrase_public_key: Option<Vec<u8>>,
    pub clerk_key_history: Vec<crate::NewClerkKeyHistoryEntry>,
}
