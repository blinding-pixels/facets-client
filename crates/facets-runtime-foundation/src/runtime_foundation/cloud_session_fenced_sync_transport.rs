use std::sync::Arc;

use crate::{
    ClerkJwksTrustFetch, CloudSessionAuthority, DeviceAdmissionRequestRelayPackage,
    DeviceAdmissionRequestRelayPackageUpload, IdentityAssertionPublicationTransport,
    InviteEnvelopeOwnerSecret, InvitePackageRelayTransport, InviteRelayClaimPackage,
    InviteRelayClaimPackageUpload, InviteRelayEnvelopePackage, InviteRelayEnvelopePackageUpload,
    InviteRelayRecipientIdentity, RuntimeCloudSessionRequestFence,
    RuntimeIdentityAssertionPublicationUpload, RuntimeIdentityAssertionSessionContext,
    RuntimePublishedIdentityAssertion,
};
use facets_sync::{
    relay::transport::account_sealed_record::AccountSealedRecord, ReadMlsArtifactsForDeviceRequest,
    ReadMlsArtifactsForDeviceResponse, RelayClientError, RelayControlPlaneHeaders,
    SpaceMembershipReconciliationResponse, SpaceMembershipRosterResponse,
};

pub trait BlockingMembershipReconciliationTransport {
    fn reconcile_space_membership(
        self,
    ) -> Result<SpaceMembershipReconciliationResponse, RelayClientError>;
}

pub trait BlockingAdmissionDocumentPartsUploadTransport {
    fn upload_admission_document_parts(
        self,
    ) -> Result<facets_sync::SpaceAdmissionDocumentPartsUploadResponse, RelayClientError>;
}

pub trait BlockingMembershipPreflightTransport {
    fn preflight_space_admission(
        self,
    ) -> Result<facets_sync::SpaceAdmissionPreflightResponse, RelayClientError>;
}

pub trait BlockingEpochReservationTransport {
    fn reserve_scope_epoch(
        self,
    ) -> Result<facets_sync::ScopeEpochReservationResponse, RelayClientError>;
}

pub struct CloudSessionFencedSyncTransport<T> {
    authority: Arc<CloudSessionAuthority>,
    fence: RuntimeCloudSessionRequestFence,
    inner: T,
}

impl<T> CloudSessionFencedSyncTransport<T> {
    pub fn new(
        authority: Arc<CloudSessionAuthority>,
        fence: RuntimeCloudSessionRequestFence,
        inner: T,
    ) -> Self {
        Self {
            authority,
            fence,
            inner,
        }
    }

    fn ensure_current(&self) -> Result<(), RelayClientError> {
        self.authority.ensure_relay_request_fence_current(
            &self.fence,
            crate::RuntimeDiagnosticErrorClass::SECURITY_CLOUD_SYNC_REQUEST_FENCE,
        )
    }

    fn finish_request<R>(
        &self,
        result: Result<R, RelayClientError>,
    ) -> Result<R, RelayClientError> {
        self.ensure_current()?;
        self.authority
            .clear_if_relay_rejected_session(&self.fence, &result);
        result
    }

    pub fn within_session_fence<R>(
        &mut self,
        request: impl FnOnce(&mut T) -> Result<R, RelayClientError>,
    ) -> Result<R, RelayClientError> {
        self.ensure_current()?;
        let result = request(&mut self.inner);
        self.finish_request(result)
    }
}

impl<T> ClerkJwksTrustFetch<RelayClientError> for CloudSessionFencedSyncTransport<T>
where
    T: ClerkJwksTrustFetch<RelayClientError>,
{
    fn fetch_trusted_clerk_jwks(
        &mut self,
        expected_issuer_url: &str,
        diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    ) -> Result<Vec<u8>, RelayClientError> {
        self.ensure_current()?;
        let result = self
            .inner
            .fetch_trusted_clerk_jwks(expected_issuer_url, diagnostics);
        self.finish_request(result)
    }
}

impl<T> crate::MlsArtifactReadTransport for CloudSessionFencedSyncTransport<T>
where
    T: crate::MlsArtifactReadTransport,
{
    fn read_mls_artifacts_for_device(
        &mut self,
        request: ReadMlsArtifactsForDeviceRequest,
    ) -> Result<ReadMlsArtifactsForDeviceResponse, RelayClientError> {
        self.ensure_current()?;
        let result = self.inner.read_mls_artifacts_for_device(request);
        self.finish_request(result)
    }

    fn devices_admitted_for_invite_envelope(
        &mut self,
        envelope_id: &str,
    ) -> Result<Vec<String>, RelayClientError> {
        self.ensure_current()?;
        let result = self.inner.devices_admitted_for_invite_envelope(envelope_id);
        self.finish_request(result)
    }

    fn relay_reachable(&mut self) -> Result<(), RelayClientError> {
        self.inner.relay_reachable()
    }
}

impl<T> InvitePackageRelayTransport for CloudSessionFencedSyncTransport<T>
where
    T: InvitePackageRelayTransport<Error = RelayClientError>,
{
    type Error = RelayClientError;

    fn upload_invite_envelope_package(
        &mut self,
        upload: InviteRelayEnvelopePackageUpload,
    ) -> Result<Option<InviteRelayEnvelopePackage>, Self::Error> {
        self.ensure_current()?;
        let result = self.inner.upload_invite_envelope_package(upload);
        self.finish_request(result)
    }

    fn invite_recipient_identity_for_envelope(
        &mut self,
        owner: &InviteEnvelopeOwnerSecret,
        envelope_id: &str,
        recipient_claim_handle: &str,
    ) -> Result<Option<InviteRelayRecipientIdentity>, Self::Error> {
        self.ensure_current()?;
        let result = self.inner.invite_recipient_identity_for_envelope(
            owner,
            envelope_id,
            recipient_claim_handle,
        );
        self.finish_request(result)
    }

    fn invite_envelope_packages_for_claim_handle(
        &mut self,
        recipient_claim_handle: &str,
    ) -> Result<Vec<InviteRelayEnvelopePackage>, Self::Error> {
        self.ensure_current()?;
        let result = self
            .inner
            .invite_envelope_packages_for_claim_handle(recipient_claim_handle);
        self.finish_request(result)
    }

    fn invite_envelope_packages_for_current_account(
        &mut self,
    ) -> Result<Vec<InviteRelayEnvelopePackage>, Self::Error> {
        self.ensure_current()?;
        let result = self.inner.invite_envelope_packages_for_current_account();
        self.finish_request(result)
    }

    fn mark_invite_envelope_consumed(
        &mut self,
        envelope_id: &str,
    ) -> Result<Option<InviteRelayEnvelopePackage>, Self::Error> {
        self.ensure_current()?;
        let result = self.inner.mark_invite_envelope_consumed(envelope_id);
        self.finish_request(result)
    }

    fn complete_invite_envelope_admission(
        &mut self,
        envelope_id: &str,
    ) -> Result<bool, Self::Error> {
        self.ensure_current()?;
        let result = self.inner.complete_invite_envelope_admission(envelope_id);
        self.finish_request(result)
    }

    fn fetch_invite_admission_mailbox(
        &mut self,
        mailbox_capability: &str,
    ) -> Result<Option<Vec<u8>>, Self::Error> {
        self.inner
            .fetch_invite_admission_mailbox(mailbox_capability)
    }

    fn delete_invite_envelope_package(
        &mut self,
        owner: &InviteEnvelopeOwnerSecret,
        envelope_id: &str,
    ) -> Result<bool, Self::Error> {
        self.ensure_current()?;
        let result = self
            .inner
            .delete_invite_envelope_package(owner, envelope_id);
        self.finish_request(result)
    }

    fn wake_invite_envelope_recipient(
        &mut self,
        owner: &InviteEnvelopeOwnerSecret,
        envelope_id: &str,
    ) -> Result<bool, Self::Error> {
        self.ensure_current()?;
        let result = self
            .inner
            .wake_invite_envelope_recipient(owner, envelope_id);
        self.finish_request(result)
    }

    fn release_open_invite_seat(
        &mut self,
        space_id: &facets_sync::SpaceId,
        invite_label: &str,
    ) -> Result<(), Self::Error> {
        self.ensure_current()?;
        let result = self.inner.release_open_invite_seat(space_id, invite_label);
        self.finish_request(result)
    }

    fn upload_invite_claim_package(
        &mut self,
        upload: InviteRelayClaimPackageUpload,
    ) -> Result<InviteRelayClaimPackage, Self::Error> {
        self.ensure_current()?;
        let result = self.inner.upload_invite_claim_package(upload);
        self.finish_request(result)
    }

    fn invite_claim_packages_for_envelope(
        &mut self,
        owner: &InviteEnvelopeOwnerSecret,
        envelope_id: &str,
    ) -> Result<Vec<InviteRelayClaimPackage>, Self::Error> {
        self.ensure_current()?;
        let result = self
            .inner
            .invite_claim_packages_for_envelope(owner, envelope_id);
        self.finish_request(result)
    }

    fn upload_device_admission_request_package(
        &mut self,
        space_id: &facets_sync::SpaceId,
        device_label: &str,
        upload: DeviceAdmissionRequestRelayPackageUpload,
    ) -> Result<DeviceAdmissionRequestRelayPackage, Self::Error> {
        self.ensure_current()?;
        let result =
            self.inner
                .upload_device_admission_request_package(space_id, device_label, upload);
        self.finish_request(result)
    }

    fn device_admission_request_packages_for_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<DeviceAdmissionRequestRelayPackage>, Self::Error> {
        self.ensure_current()?;
        let result = self
            .inner
            .device_admission_request_packages_for_space(space_id);
        self.finish_request(result)
    }

    fn space_directory(&mut self) -> Result<Option<AccountSealedRecord>, Self::Error> {
        self.ensure_current()?;
        let result = self.inner.space_directory();
        self.finish_request(result)
    }

    fn member_return_space_roster(
        &mut self,
        space_id: &facets_sync::SpaceId,
        device_label: &str,
    ) -> Result<SpaceMembershipRosterResponse, Self::Error> {
        self.ensure_current()?;
        let result = self
            .inner
            .member_return_space_roster(space_id, device_label);
        self.finish_request(result)
    }

    fn mark_device_admission_request_package_consumed(
        &mut self,
        space_id: &facets_sync::SpaceId,
        request_id: &str,
    ) -> Result<Option<DeviceAdmissionRequestRelayPackage>, Self::Error> {
        self.ensure_current()?;
        let result = self
            .inner
            .mark_device_admission_request_package_consumed(space_id, request_id);
        self.finish_request(result)
    }
}

impl<T> IdentityAssertionPublicationTransport for CloudSessionFencedSyncTransport<T>
where
    T: IdentityAssertionPublicationTransport<Error = RelayClientError>,
{
    type Error = RelayClientError;

    fn authenticated_identity_assertion_context(
        &mut self,
        headers: &RelayControlPlaneHeaders,
    ) -> Result<RuntimeIdentityAssertionSessionContext, Self::Error> {
        self.ensure_current()?;
        let result = self.inner.authenticated_identity_assertion_context(headers);
        self.finish_request(result)
    }

    fn publish_identity_assertion(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        upload: RuntimeIdentityAssertionPublicationUpload,
    ) -> Result<RuntimePublishedIdentityAssertion, Self::Error> {
        self.ensure_current()?;
        let result = self.inner.publish_identity_assertion(headers, upload);
        self.finish_request(result)
    }

    fn fetch_identity_assertion(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        facets_account_id: &str,
    ) -> Result<Option<RuntimePublishedIdentityAssertion>, Self::Error> {
        self.ensure_current()?;
        let result = self
            .inner
            .fetch_identity_assertion(headers, facets_account_id);
        self.finish_request(result)
    }

    fn resolve_claim_handle_account(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        recipient_claim_handle: &str,
    ) -> Result<Option<String>, Self::Error> {
        self.ensure_current()?;
        let result = self
            .inner
            .resolve_claim_handle_account(headers, recipient_claim_handle);
        self.finish_request(result)
    }
}

impl<T> BlockingMembershipReconciliationTransport for CloudSessionFencedSyncTransport<T>
where
    T: BlockingMembershipReconciliationTransport,
{
    fn reconcile_space_membership(
        self,
    ) -> Result<SpaceMembershipReconciliationResponse, RelayClientError> {
        self.ensure_current()?;
        let Self {
            authority,
            fence,
            inner,
        } = self;
        let result = inner.reconcile_space_membership();
        authority.ensure_relay_request_fence_current(
            &fence,
            crate::RuntimeDiagnosticErrorClass::SECURITY_CLOUD_MEMBERSHIP_RESPONSE_FENCE,
        )?;
        result
    }
}

impl<T> BlockingAdmissionDocumentPartsUploadTransport for CloudSessionFencedSyncTransport<T>
where
    T: BlockingAdmissionDocumentPartsUploadTransport,
{
    fn upload_admission_document_parts(
        self,
    ) -> Result<facets_sync::SpaceAdmissionDocumentPartsUploadResponse, RelayClientError> {
        self.ensure_current()?;
        let Self {
            authority,
            fence,
            inner,
        } = self;
        let result = inner.upload_admission_document_parts();
        authority.ensure_relay_request_fence_current(
            &fence,
            crate::RuntimeDiagnosticErrorClass::SECURITY_CLOUD_ADMISSION_PARTS_RESPONSE_FENCE,
        )?;
        result
    }
}

impl<T> BlockingMembershipPreflightTransport for CloudSessionFencedSyncTransport<T>
where
    T: BlockingMembershipPreflightTransport,
{
    fn preflight_space_admission(
        self,
    ) -> Result<facets_sync::SpaceAdmissionPreflightResponse, RelayClientError> {
        self.ensure_current()?;
        let Self {
            authority,
            fence,
            inner,
        } = self;
        let result = inner.preflight_space_admission();
        authority.ensure_relay_request_fence_current(
            &fence,
            crate::RuntimeDiagnosticErrorClass::SECURITY_CLOUD_ADMISSION_PREFLIGHT_RESPONSE_FENCE,
        )?;
        result
    }
}

impl<T> BlockingEpochReservationTransport for CloudSessionFencedSyncTransport<T>
where
    T: BlockingEpochReservationTransport,
{
    fn reserve_scope_epoch(
        self,
    ) -> Result<facets_sync::ScopeEpochReservationResponse, RelayClientError> {
        self.ensure_current()?;
        let Self {
            authority,
            fence,
            inner,
        } = self;
        let result = inner.reserve_scope_epoch();
        authority.ensure_relay_request_fence_current(
            &fence,
            crate::RuntimeDiagnosticErrorClass::SECURITY_CLOUD_EPOCH_RESERVATION_RESPONSE_FENCE,
        )?;
        result
    }
}

use crate::runtime_foundation::recipient_admission_contracts::*;
impl<T> RecipientKeyPackagePoolTransport for CloudSessionFencedSyncTransport<T>
where
    T: RecipientKeyPackagePoolTransport<Error = RelayClientError>,
{
    type Error = RelayClientError;

    fn publish_key_packages(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        key_packages: Vec<RuntimeRecipientKeyPackagePublication>,
    ) -> Result<RuntimeRecipientKeyPackagePoolStatus, Self::Error> {
        self.within_session_fence(|inner| inner.publish_key_packages(headers, key_packages))
    }

    fn consume_key_packages(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        owner: &InviteEnvelopeOwnerSecret,
        target_facets_account_id: &str,
        envelope_id: &str,
        exclude_device_id: Option<&str>,
    ) -> Result<Vec<RuntimeConsumedRecipientKeyPackage>, Self::Error> {
        self.within_session_fence(|inner| {
            inner.consume_key_packages(
                headers,
                owner,
                target_facets_account_id,
                envelope_id,
                exclude_device_id,
            )
        })
    }

    fn recipient_key_package_pool_status(
        &mut self,
        headers: &RelayControlPlaneHeaders,
    ) -> Result<RuntimeRecipientKeyPackagePoolStatus, Self::Error> {
        self.within_session_fence(|inner| inner.recipient_key_package_pool_status(headers))
    }

    fn purge_recipient_key_package_pool(
        &mut self,
        headers: &RelayControlPlaneHeaders,
    ) -> Result<RuntimeRecipientKeyPackagePoolStatus, Self::Error> {
        self.within_session_fence(|inner| inner.purge_recipient_key_package_pool(headers))
    }

    fn devices_admitted_for_invite_envelope(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        envelope_id: &str,
    ) -> Result<Vec<String>, Self::Error> {
        self.within_session_fence(|inner| {
            inner.devices_admitted_for_invite_envelope(headers, envelope_id)
        })
    }
}
