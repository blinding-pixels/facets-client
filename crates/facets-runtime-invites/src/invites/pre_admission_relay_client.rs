use facets_sync::{RelayClientError, RelayControlPlaneHeaders};

use crate::{
    ClerkJwksTrustFetch, DeviceAdmissionRequestRelayPackage,
    DeviceAdmissionRequestRelayPackageUpload, IdentityAssertionPublicationTransport,
    InvitePackageRelayTransport, InviteRelayClaimPackage, InviteRelayClaimPackageUpload,
    InviteRelayEnvelopePackage, InviteRelayEnvelopePackageUpload, InviteRelayRecipientIdentity,
    RecipientKeyPackagePoolTransport, RuntimeConsumedRecipientKeyPackage,
    RuntimeIdentityAssertionPublicationUpload, RuntimeIdentityAssertionSessionContext,
    RuntimePublishedIdentityAssertion, RuntimeRecipientKeyPackagePoolStatus,
    RuntimeRecipientKeyPackagePublication,
};

pub struct PreAdmissionRelayClient<I, R> {
    assertions: I,
    invites: R,
}

impl<I, R> PreAdmissionRelayClient<I, R> {
    pub fn new(assertions: I, invites: R) -> Self {
        Self {
            assertions,
            invites,
        }
    }
}

impl<I, R> ClerkJwksTrustFetch<RelayClientError> for PreAdmissionRelayClient<I, R>
where
    I: IdentityAssertionPublicationTransport<Error = RelayClientError>
        + RecipientKeyPackagePoolTransport<Error = RelayClientError>,
    R: InvitePackageRelayTransport<Error = RelayClientError>,
{
    fn fetch_trusted_clerk_jwks(
        &mut self,
        expected_issuer_url: &str,
        diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    ) -> Result<Vec<u8>, RelayClientError> {
        self.assertions
            .fetch_trusted_clerk_jwks(expected_issuer_url, diagnostics)
    }
}

impl<I, R> IdentityAssertionPublicationTransport for PreAdmissionRelayClient<I, R>
where
    I: IdentityAssertionPublicationTransport<Error = RelayClientError>
        + RecipientKeyPackagePoolTransport<Error = RelayClientError>,
    R: InvitePackageRelayTransport<Error = RelayClientError>,
{
    type Error = RelayClientError;

    fn authenticated_identity_assertion_context(
        &mut self,
        headers: &RelayControlPlaneHeaders,
    ) -> Result<RuntimeIdentityAssertionSessionContext, Self::Error> {
        self.assertions
            .authenticated_identity_assertion_context(headers)
    }

    fn publish_identity_assertion(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        upload: RuntimeIdentityAssertionPublicationUpload,
    ) -> Result<RuntimePublishedIdentityAssertion, Self::Error> {
        self.assertions.publish_identity_assertion(headers, upload)
    }

    fn fetch_identity_assertion(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        facets_account_id: &str,
    ) -> Result<Option<RuntimePublishedIdentityAssertion>, Self::Error> {
        self.assertions
            .fetch_identity_assertion(headers, facets_account_id)
    }

    fn resolve_claim_handle_account(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        recipient_claim_handle: &str,
    ) -> Result<Option<String>, Self::Error> {
        self.assertions
            .resolve_claim_handle_account(headers, recipient_claim_handle)
    }
}

impl<I, R> RecipientKeyPackagePoolTransport for PreAdmissionRelayClient<I, R>
where
    I: IdentityAssertionPublicationTransport<Error = RelayClientError>
        + RecipientKeyPackagePoolTransport<Error = RelayClientError>,
    R: InvitePackageRelayTransport<Error = RelayClientError>,
{
    type Error = RelayClientError;

    fn publish_key_packages(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        key_packages: Vec<RuntimeRecipientKeyPackagePublication>,
    ) -> Result<RuntimeRecipientKeyPackagePoolStatus, Self::Error> {
        self.assertions.publish_key_packages(headers, key_packages)
    }

    fn consume_key_packages(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        owner: &crate::InviteEnvelopeOwnerSecret,
        target_facets_account_id: &str,
        envelope_id: &str,
        exclude_device_id: Option<&str>,
    ) -> Result<Vec<RuntimeConsumedRecipientKeyPackage>, Self::Error> {
        self.assertions.consume_key_packages(
            headers,
            owner,
            target_facets_account_id,
            envelope_id,
            exclude_device_id,
        )
    }

    fn recipient_key_package_pool_status(
        &mut self,
        headers: &RelayControlPlaneHeaders,
    ) -> Result<RuntimeRecipientKeyPackagePoolStatus, Self::Error> {
        self.assertions.recipient_key_package_pool_status(headers)
    }

    fn purge_recipient_key_package_pool(
        &mut self,
        headers: &RelayControlPlaneHeaders,
    ) -> Result<RuntimeRecipientKeyPackagePoolStatus, Self::Error> {
        self.assertions.purge_recipient_key_package_pool(headers)
    }

    fn devices_admitted_for_invite_envelope(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        envelope_id: &str,
    ) -> Result<Vec<String>, Self::Error> {
        self.assertions
            .devices_admitted_for_invite_envelope(headers, envelope_id)
    }
}

impl<I, R> InvitePackageRelayTransport for PreAdmissionRelayClient<I, R>
where
    I: IdentityAssertionPublicationTransport<Error = RelayClientError>
        + RecipientKeyPackagePoolTransport<Error = RelayClientError>,
    R: InvitePackageRelayTransport<Error = RelayClientError>,
{
    type Error = RelayClientError;

    fn upload_invite_envelope_package(
        &mut self,
        upload: InviteRelayEnvelopePackageUpload,
    ) -> Result<Option<InviteRelayEnvelopePackage>, Self::Error> {
        self.invites.upload_invite_envelope_package(upload)
    }

    fn invite_recipient_identity_for_envelope(
        &mut self,
        owner: &crate::InviteEnvelopeOwnerSecret,
        envelope_id: &str,
        recipient_claim_handle: &str,
    ) -> Result<Option<InviteRelayRecipientIdentity>, Self::Error> {
        self.invites.invite_recipient_identity_for_envelope(
            owner,
            envelope_id,
            recipient_claim_handle,
        )
    }

    fn invite_envelope_packages_for_claim_handle(
        &mut self,
        recipient_claim_handle: &str,
    ) -> Result<Vec<InviteRelayEnvelopePackage>, Self::Error> {
        self.invites
            .invite_envelope_packages_for_claim_handle(recipient_claim_handle)
    }

    fn invite_envelope_packages_for_current_account(
        &mut self,
    ) -> Result<Vec<InviteRelayEnvelopePackage>, Self::Error> {
        self.invites.invite_envelope_packages_for_current_account()
    }

    fn mark_invite_envelope_consumed(
        &mut self,
        envelope_id: &str,
    ) -> Result<Option<InviteRelayEnvelopePackage>, Self::Error> {
        self.invites.mark_invite_envelope_consumed(envelope_id)
    }

    fn complete_invite_envelope_admission(
        &mut self,
        envelope_id: &str,
    ) -> Result<bool, Self::Error> {
        self.invites.complete_invite_envelope_admission(envelope_id)
    }

    fn fetch_invite_admission_mailbox(
        &mut self,
        mailbox_capability: &str,
    ) -> Result<Option<Vec<u8>>, Self::Error> {
        self.invites
            .fetch_invite_admission_mailbox(mailbox_capability)
    }

    fn delete_invite_envelope_package(
        &mut self,
        owner: &crate::InviteEnvelopeOwnerSecret,
        envelope_id: &str,
    ) -> Result<bool, Self::Error> {
        self.invites
            .delete_invite_envelope_package(owner, envelope_id)
    }

    fn wake_invite_envelope_recipient(
        &mut self,
        owner: &crate::InviteEnvelopeOwnerSecret,
        envelope_id: &str,
    ) -> Result<bool, Self::Error> {
        self.invites
            .wake_invite_envelope_recipient(owner, envelope_id)
    }

    fn release_open_invite_seat(
        &mut self,
        space_id: &facets_sync::SpaceId,
        invite_label: &str,
    ) -> Result<(), Self::Error> {
        self.invites
            .release_open_invite_seat(space_id, invite_label)
    }

    fn upload_invite_claim_package(
        &mut self,
        upload: InviteRelayClaimPackageUpload,
    ) -> Result<InviteRelayClaimPackage, Self::Error> {
        self.invites.upload_invite_claim_package(upload)
    }

    fn invite_claim_packages_for_envelope(
        &mut self,
        owner: &crate::InviteEnvelopeOwnerSecret,
        envelope_id: &str,
    ) -> Result<Vec<InviteRelayClaimPackage>, Self::Error> {
        self.invites
            .invite_claim_packages_for_envelope(owner, envelope_id)
    }

    fn upload_device_admission_request_package(
        &mut self,
        space_id: &facets_sync::SpaceId,
        device_label: &str,
        upload: DeviceAdmissionRequestRelayPackageUpload,
    ) -> Result<DeviceAdmissionRequestRelayPackage, Self::Error> {
        self.invites
            .upload_device_admission_request_package(space_id, device_label, upload)
    }

    fn device_admission_request_packages_for_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<DeviceAdmissionRequestRelayPackage>, Self::Error> {
        self.invites
            .device_admission_request_packages_for_space(space_id)
    }

    fn space_directory(
        &mut self,
    ) -> Result<
        Option<facets_sync::relay::transport::account_sealed_record::AccountSealedRecord>,
        Self::Error,
    > {
        self.invites.space_directory()
    }

    fn member_return_space_roster(
        &mut self,
        space_id: &facets_sync::SpaceId,
        device_label: &str,
    ) -> Result<facets_sync::SpaceMembershipRosterResponse, Self::Error> {
        self.invites
            .member_return_space_roster(space_id, device_label)
    }

    fn mark_device_admission_request_package_consumed(
        &mut self,
        space_id: &facets_sync::SpaceId,
        request_id: &str,
    ) -> Result<Option<DeviceAdmissionRequestRelayPackage>, Self::Error> {
        self.invites
            .mark_device_admission_request_package_consumed(space_id, request_id)
    }
}
