use crate::StoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalBootstrapState {
    Uninitialized,
    CreatingLocalAccount,
    BindingUnlockKey,
    GeneratingRecoveryPhrase,
    ConfirmingRecoveryPhrase,
    BootstrapComplete,
    BootstrapFailed,
}

impl LocalBootstrapState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Uninitialized => "uninitialized",
            Self::CreatingLocalAccount => "creating-local-account",
            Self::BindingUnlockKey => "binding-unlock-key",
            Self::GeneratingRecoveryPhrase => "generating-recovery-phrase",
            Self::ConfirmingRecoveryPhrase => "confirming-recovery-phrase",
            Self::BootstrapComplete => "bootstrap-complete",
            Self::BootstrapFailed => "bootstrap-failed",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "uninitialized" => Ok(Self::Uninitialized),
            "creating-local-account" => Ok(Self::CreatingLocalAccount),
            "binding-unlock-key" => Ok(Self::BindingUnlockKey),
            "generating-recovery-phrase" => Ok(Self::GeneratingRecoveryPhrase),
            "confirming-recovery-phrase" => Ok(Self::ConfirmingRecoveryPhrase),
            "bootstrap-complete" => Ok(Self::BootstrapComplete),
            "bootstrap-failed" => Ok(Self::BootstrapFailed),
            _ => Err(StoreError::InvalidLocalAccountState),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstRunStep {
    Notifications,
    FirstSpace,
}

impl FirstRunStep {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Notifications => "notifications",
            Self::FirstSpace => "first-space",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "notifications" => Ok(Self::Notifications),
            "first-space" => Ok(Self::FirstSpace),
            _ => Err(StoreError::InvalidLocalAccountState),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewLocalAccountBootstrapRecord {
    pub facets_account_id: String,
    pub device_id: String,
    pub vault_id: String,
    pub bootstrap_state: LocalBootstrapState,
    pub profile_first_name: Option<String>,
    pub profile_last_name: Option<String>,
    pub profile_email: Option<String>,
    pub profile_picture_ref: Option<String>,
    pub vault_lineage_id: Option<String>,
    pub platform_unlock_key_id: Option<String>,
    pub platform_unlock_public_key: Option<String>,
    pub binding_public_key_base64: Option<String>,
    pub binding_payload_base64: Option<String>,
    pub binding_signature_base64: Option<String>,
    pub binding_created_at_unix_ms: Option<u64>,
    pub recovery_phrase_revealed_at_unix_ms: Option<u64>,
    pub recovery_phrase_confirmed_at_unix_ms: Option<u64>,
    pub onboarding_completed_at_unix_ms: Option<u64>,
    pub account_recovery_completed_at_unix_ms: Option<u64>,
    pub device_transfer_completed_at_unix_ms: Option<u64>,
    pub device_link_completed_at_unix_ms: Option<u64>,
    pub first_run_step: Option<FirstRunStep>,
}

fn joined_existing_account(
    recovery: Option<u64>,
    transfer: Option<u64>,
    link: Option<u64>,
) -> bool {
    recovery.is_some() || transfer.is_some() || link.is_some()
}

impl NewLocalAccountBootstrapRecord {
    pub fn joined_existing_account(&self) -> bool {
        joined_existing_account(
            self.account_recovery_completed_at_unix_ms,
            self.device_transfer_completed_at_unix_ms,
            self.device_link_completed_at_unix_ms,
        )
    }
}

impl StoredLocalAccountBootstrapRecord {
    pub fn joined_existing_account(&self) -> bool {
        joined_existing_account(
            self.account_recovery_completed_at_unix_ms,
            self.device_transfer_completed_at_unix_ms,
            self.device_link_completed_at_unix_ms,
        )
    }
}

impl std::fmt::Debug for NewLocalAccountBootstrapRecord {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NewLocalAccountBootstrapRecord")
            .field("facets_account_id", &"redacted")
            .field("device_id", &"redacted")
            .field("vault_id", &self.vault_id)
            .field("bootstrap_state", &self.bootstrap_state)
            .field(
                "profile_first_name",
                &self.profile_first_name.as_ref().map(|_| "redacted"),
            )
            .field(
                "profile_last_name",
                &self.profile_last_name.as_ref().map(|_| "redacted"),
            )
            .field(
                "profile_email",
                &self.profile_email.as_ref().map(|_| "redacted"),
            )
            .field(
                "profile_picture_ref",
                &self.profile_picture_ref.as_ref().map(|_| "redacted"),
            )
            .field("vault_lineage_id", &"redacted")
            .field("platform_unlock_key_id", &self.platform_unlock_key_id)
            .field("platform_unlock_public_key", &"redacted")
            .field("binding_public_key_base64", &"redacted")
            .field("binding_payload_base64", &"redacted")
            .field("binding_signature_base64", &"redacted")
            .field(
                "binding_created_at_unix_ms",
                &self.binding_created_at_unix_ms,
            )
            .field(
                "recovery_phrase_revealed_at_unix_ms",
                &self.recovery_phrase_revealed_at_unix_ms,
            )
            .field(
                "recovery_phrase_confirmed_at_unix_ms",
                &self.recovery_phrase_confirmed_at_unix_ms,
            )
            .field(
                "onboarding_completed_at_unix_ms",
                &self.onboarding_completed_at_unix_ms,
            )
            .field(
                "account_recovery_completed_at_unix_ms",
                &self.account_recovery_completed_at_unix_ms,
            )
            .field(
                "device_transfer_completed_at_unix_ms",
                &self.device_transfer_completed_at_unix_ms,
            )
            .field(
                "device_link_completed_at_unix_ms",
                &self.device_link_completed_at_unix_ms,
            )
            .field("first_run_step", &self.first_run_step)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredLocalAccountBootstrapRecord {
    pub facets_account_id: String,
    pub device_id: String,
    pub vault_id: String,
    pub bootstrap_state: LocalBootstrapState,
    pub profile_first_name: Option<String>,
    pub profile_last_name: Option<String>,
    pub profile_email: Option<String>,
    pub profile_picture_ref: Option<String>,
    pub vault_lineage_id: Option<String>,
    pub platform_unlock_key_id: Option<String>,
    pub platform_unlock_public_key: Option<String>,
    pub binding_public_key_base64: Option<String>,
    pub binding_payload_base64: Option<String>,
    pub binding_signature_base64: Option<String>,
    pub binding_created_at_unix_ms: Option<u64>,
    pub recovery_phrase_revealed_at_unix_ms: Option<u64>,
    pub recovery_phrase_confirmed_at_unix_ms: Option<u64>,
    pub onboarding_completed_at_unix_ms: Option<u64>,
    pub account_recovery_completed_at_unix_ms: Option<u64>,
    pub device_transfer_completed_at_unix_ms: Option<u64>,
    pub device_link_completed_at_unix_ms: Option<u64>,
    pub first_run_step: Option<FirstRunStep>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

impl std::fmt::Debug for StoredLocalAccountBootstrapRecord {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredLocalAccountBootstrapRecord")
            .field("facets_account_id", &"redacted")
            .field("device_id", &"redacted")
            .field("vault_id", &self.vault_id)
            .field("bootstrap_state", &self.bootstrap_state)
            .field(
                "profile_first_name",
                &self.profile_first_name.as_ref().map(|_| "redacted"),
            )
            .field(
                "profile_last_name",
                &self.profile_last_name.as_ref().map(|_| "redacted"),
            )
            .field(
                "profile_email",
                &self.profile_email.as_ref().map(|_| "redacted"),
            )
            .field(
                "profile_picture_ref",
                &self.profile_picture_ref.as_ref().map(|_| "redacted"),
            )
            .field("vault_lineage_id", &"redacted")
            .field("platform_unlock_key_id", &self.platform_unlock_key_id)
            .field("platform_unlock_public_key", &"redacted")
            .field("binding_public_key_base64", &"redacted")
            .field("binding_payload_base64", &"redacted")
            .field("binding_signature_base64", &"redacted")
            .field(
                "binding_created_at_unix_ms",
                &self.binding_created_at_unix_ms,
            )
            .field(
                "recovery_phrase_revealed_at_unix_ms",
                &self.recovery_phrase_revealed_at_unix_ms,
            )
            .field(
                "recovery_phrase_confirmed_at_unix_ms",
                &self.recovery_phrase_confirmed_at_unix_ms,
            )
            .field(
                "onboarding_completed_at_unix_ms",
                &self.onboarding_completed_at_unix_ms,
            )
            .field(
                "account_recovery_completed_at_unix_ms",
                &self.account_recovery_completed_at_unix_ms,
            )
            .field(
                "device_transfer_completed_at_unix_ms",
                &self.device_transfer_completed_at_unix_ms,
            )
            .field(
                "device_link_completed_at_unix_ms",
                &self.device_link_completed_at_unix_ms,
            )
            .field("first_run_step", &self.first_run_step)
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .field("updated_at_unix_ms", &self.updated_at_unix_ms)
            .finish()
    }
}
