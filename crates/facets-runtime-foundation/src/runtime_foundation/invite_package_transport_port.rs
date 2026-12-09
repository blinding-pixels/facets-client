use crate::runtime_foundation::identity_publication_contracts::RuntimePublishedIdentityAssertion;
use crate::runtime_foundation::identity_verification_contracts::ClerkJwksTrustFetch;
use facets_sync::relay::transport::account_sealed_record::AccountSealedRecord;
use facets_sync::relay::transport::invite_packages::InviteEnvelopeDeliveryState;
use facets_sync::SpaceMembershipRosterResponse;
use std::fmt;

#[derive(Clone, PartialEq, Eq)]
pub struct InviteEnvelopeOwnerSecret {
    secret: facets_crypto::Zeroizing<[u8; facets_crypto::INVITE_ENVELOPE_OWNER_SECRET_BYTES]>,
}

impl InviteEnvelopeOwnerSecret {
    pub fn from_secret_bytes(
        secret: facets_crypto::Zeroizing<[u8; facets_crypto::INVITE_ENVELOPE_OWNER_SECRET_BYTES]>,
    ) -> Self {
        Self { secret }
    }

    pub fn relay_presentation_bytes(&self) -> &[u8] {
        self.secret.as_slice()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct InviteRelayEnvelopePackageUpload {
    pub envelope_id: String,
    pub owner: InviteEnvelopeOwnerSecret,
    pub recipient_claim_handle: String,
    pub package_bytes: Vec<u8>,
    pub delivery_state: InviteEnvelopeDeliveryState,
    pub recipient_facets_account_id: Option<String>,
    pub recipient_authority_generation: Option<u64>,
    pub recipient_assertion_sha256: Option<String>,
    pub inviter_wake_address: Option<String>,
}

impl fmt::Debug for InviteRelayEnvelopePackageUpload {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InviteRelayEnvelopePackageUpload")
            .field("envelope_id", &self.envelope_id)
            .field("recipient_claim_handle", &"<redacted>")
            .field("delivery_state", &self.delivery_state)
            .field(
                "recipient_facets_account_id",
                &self.recipient_facets_account_id,
            )
            .field(
                "recipient_authority_generation",
                &self.recipient_authority_generation,
            )
            .field(
                "recipient_assertion_sha256",
                &self.recipient_assertion_sha256,
            )
            .field(
                "package_bytes",
                &format_args!("<redacted:{}>", self.package_bytes.len()),
            )
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct InviteRelayRecipientIdentity {
    pub facets_account_id: String,
    pub assertion_bytes: Vec<u8>,
    pub assertion_sha256: String,
    pub clerk_key_history_entry_id: String,
    pub clerk_issuer_url: String,
    pub clerk_jwks_snapshot_bytes: Vec<u8>,
    pub published_at_unix_ms: i64,
}

impl From<RuntimePublishedIdentityAssertion> for InviteRelayRecipientIdentity {
    fn from(assertion: RuntimePublishedIdentityAssertion) -> Self {
        Self {
            facets_account_id: assertion.facets_account_id,
            assertion_bytes: assertion.assertion_bytes,
            assertion_sha256: assertion.assertion_sha256,
            clerk_key_history_entry_id: assertion.clerk_key_history_entry_id,
            clerk_issuer_url: assertion.clerk_issuer_url,
            clerk_jwks_snapshot_bytes: assertion.clerk_jwks_snapshot_bytes,
            published_at_unix_ms: assertion.published_at_unix_ms,
        }
    }
}

impl fmt::Debug for InviteRelayRecipientIdentity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InviteRelayRecipientIdentity")
            .field("facets_account_id", &self.facets_account_id)
            .field(
                "assertion_bytes",
                &format_args!("<redacted:{}>", self.assertion_bytes.len()),
            )
            .field("assertion_sha256", &self.assertion_sha256)
            .field(
                "clerk_key_history_entry_id",
                &self.clerk_key_history_entry_id,
            )
            .field("clerk_issuer_url", &"<redacted>")
            .field(
                "clerk_jwks_snapshot_bytes",
                &format_args!("<redacted:{}>", self.clerk_jwks_snapshot_bytes.len()),
            )
            .field("published_at_unix_ms", &self.published_at_unix_ms)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct InviteRelayEnvelopePackage {
    pub admission_rejection_package_bytes: Option<Vec<u8>>,
    pub envelope_id: String,
    pub recipient_claim_handle: String,
    pub package_bytes: Vec<u8>,
    pub uploaded_at_unix_ms: i64,
    pub consumed_at_unix_ms: Option<i64>,
    pub pre_admitted: bool,
}

impl fmt::Debug for InviteRelayEnvelopePackage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InviteRelayEnvelopePackage")
            .field("envelope_id", &self.envelope_id)
            .field("recipient_claim_handle", &"<redacted>")
            .field(
                "package_bytes",
                &format_args!("<redacted:{}>", self.package_bytes.len()),
            )
            .field("uploaded_at_unix_ms", &self.uploaded_at_unix_ms)
            .field("consumed_at_unix_ms", &self.consumed_at_unix_ms)
            .field("pre_admitted", &self.pre_admitted)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct InviteRelayClaimPackageUpload {
    pub envelope_id: String,
    pub package_bytes: Vec<u8>,
}

impl fmt::Debug for InviteRelayClaimPackageUpload {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InviteRelayClaimPackageUpload")
            .field("envelope_id", &self.envelope_id)
            .field(
                "package_bytes",
                &format_args!("<redacted:{}>", self.package_bytes.len()),
            )
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct InviteRelayClaimPackage {
    pub relay_claim_package_id: i64,
    pub envelope_id: String,
    pub package_bytes: Vec<u8>,
    pub package_sha256: String,
    pub uploaded_at_unix_ms: i64,
}

impl fmt::Debug for InviteRelayClaimPackage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InviteRelayClaimPackage")
            .field("relay_claim_package_id", &self.relay_claim_package_id)
            .field("envelope_id", &self.envelope_id)
            .field(
                "package_bytes",
                &format_args!("<redacted:{}>", self.package_bytes.len()),
            )
            .field("package_sha256", &self.package_sha256)
            .field("uploaded_at_unix_ms", &self.uploaded_at_unix_ms)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct DeviceAdmissionRequestRelayPackageUpload {
    pub request_id: String,
    pub package_bytes: Vec<u8>,
}

impl fmt::Debug for DeviceAdmissionRequestRelayPackageUpload {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DeviceAdmissionRequestRelayPackageUpload")
            .field("request_id", &self.request_id)
            .field(
                "package_bytes",
                &format_args!("<redacted:{}>", self.package_bytes.len()),
            )
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct DeviceAdmissionRequestRelayPackage {
    pub request_id: String,
    pub package_bytes: Vec<u8>,
    pub package_sha256: String,
    pub uploaded_at_unix_ms: i64,
    pub consumed_at_unix_ms: Option<i64>,
}

impl fmt::Debug for DeviceAdmissionRequestRelayPackage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DeviceAdmissionRequestRelayPackage")
            .field("request_id", &self.request_id)
            .field(
                "package_bytes",
                &format_args!("<redacted:{}>", self.package_bytes.len()),
            )
            .field("package_sha256", &self.package_sha256)
            .field("uploaded_at_unix_ms", &self.uploaded_at_unix_ms)
            .field("consumed_at_unix_ms", &self.consumed_at_unix_ms)
            .finish()
    }
}

pub trait InvitePackageRelayTransport: ClerkJwksTrustFetch<Self::Error> {
    type Error;

    fn upload_invite_envelope_package(
        &mut self,
        upload: InviteRelayEnvelopePackageUpload,
    ) -> Result<Option<InviteRelayEnvelopePackage>, Self::Error>;

    fn invite_recipient_identity_for_envelope(
        &mut self,
        _owner: &InviteEnvelopeOwnerSecret,
        _envelope_id: &str,
        _recipient_claim_handle: &str,
    ) -> Result<Option<InviteRelayRecipientIdentity>, Self::Error> {
        Ok(None)
    }

    fn invite_envelope_packages_for_claim_handle(
        &mut self,
        recipient_claim_handle: &str,
    ) -> Result<Vec<InviteRelayEnvelopePackage>, Self::Error>;

    fn invite_envelope_packages_for_current_account(
        &mut self,
    ) -> Result<Vec<InviteRelayEnvelopePackage>, Self::Error>;

    fn mark_invite_envelope_consumed(
        &mut self,
        envelope_id: &str,
    ) -> Result<Option<InviteRelayEnvelopePackage>, Self::Error>;

    fn complete_invite_envelope_admission(
        &mut self,
        envelope_id: &str,
    ) -> Result<bool, Self::Error>;

    fn fetch_invite_admission_mailbox(
        &mut self,
        mailbox_capability: &str,
    ) -> Result<Option<Vec<u8>>, Self::Error>;

    fn delete_invite_envelope_package(
        &mut self,
        owner: &InviteEnvelopeOwnerSecret,
        envelope_id: &str,
    ) -> Result<bool, Self::Error>;

    fn wake_invite_envelope_recipient(
        &mut self,
        owner: &InviteEnvelopeOwnerSecret,
        envelope_id: &str,
    ) -> Result<bool, Self::Error>;

    fn release_open_invite_seat(
        &mut self,
        space_id: &facets_sync::SpaceId,
        invite_label: &str,
    ) -> Result<(), Self::Error>;

    fn upload_invite_claim_package(
        &mut self,
        upload: InviteRelayClaimPackageUpload,
    ) -> Result<InviteRelayClaimPackage, Self::Error>;

    fn invite_claim_packages_for_envelope(
        &mut self,
        owner: &InviteEnvelopeOwnerSecret,
        envelope_id: &str,
    ) -> Result<Vec<InviteRelayClaimPackage>, Self::Error>;

    fn upload_device_admission_request_package(
        &mut self,
        space_id: &facets_sync::SpaceId,
        device_label: &str,
        upload: DeviceAdmissionRequestRelayPackageUpload,
    ) -> Result<DeviceAdmissionRequestRelayPackage, Self::Error>;

    fn device_admission_request_packages_for_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<DeviceAdmissionRequestRelayPackage>, Self::Error>;

    fn space_directory(&mut self) -> Result<Option<AccountSealedRecord>, Self::Error> {
        Ok(None)
    }

    fn member_return_space_roster(
        &mut self,
        space_id: &facets_sync::SpaceId,
        device_label: &str,
    ) -> Result<SpaceMembershipRosterResponse, Self::Error>;

    fn mark_device_admission_request_package_consumed(
        &mut self,
        space_id: &facets_sync::SpaceId,
        request_id: &str,
    ) -> Result<Option<DeviceAdmissionRequestRelayPackage>, Self::Error>;
}
