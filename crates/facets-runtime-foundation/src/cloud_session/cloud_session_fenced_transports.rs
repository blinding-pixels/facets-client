use std::{future::Future, pin::Pin};

use facets_sync::{
    AsyncRelayTransport, EnsureRelayHistoryGenerationRequest, PublishEnvelopeRequest,
    PublishEnvelopeResponse, ReadMlsArtifactsForDeviceRequest, ReadMlsArtifactsForDeviceResponse,
    RelayClientError, RelayControlPlaneHeaders, RelayFailureClass, ReplayRequest, ReplayResponse,
    SpaceMembershipFreezeRequest, SpaceMembershipFreezeResponse,
    SpaceMembershipReconciliationRequest, SpaceMembershipReconciliationResponse,
    SpaceMembershipRosterResponse, StreamHeadRequest, StreamHeadResponse,
};

use crate::{
    AsyncMembershipReconciliationTransport, AsyncMlsArtifactReadTransport,
    RuntimeCloudSessionRequestFence,
};

use super::authority::CloudSessionAuthority;

pub use crate::runtime_foundation::cloud_session_fenced_sync_transport::{
    BlockingAdmissionDocumentPartsUploadTransport, BlockingEpochReservationTransport,
    BlockingMembershipPreflightTransport, BlockingMembershipReconciliationTransport,
    CloudSessionFencedSyncTransport,
};

pub struct CloudSessionFencedTransport<'a, T> {
    authority: &'a CloudSessionAuthority,
    fence: RuntimeCloudSessionRequestFence,
    inner: T,
}

impl<'a, T> CloudSessionFencedTransport<'a, T> {
    pub fn new(
        authority: &'a CloudSessionAuthority,
        fence: RuntimeCloudSessionRequestFence,
        inner: T,
    ) -> Self {
        Self {
            authority,
            fence,
            inner,
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn fence(&self) -> &RuntimeCloudSessionRequestFence {
        &self.fence
    }

    fn ensure_current(&self) -> Result<(), RelayClientError> {
        self.authority.ensure_relay_request_fence_current(
            &self.fence,
            crate::RuntimeDiagnosticErrorClass::SECURITY_CLOUD_ASYNC_REQUEST_FENCE,
        )
    }

    async fn finish_request<R>(
        authority: &CloudSessionAuthority,
        fence: &RuntimeCloudSessionRequestFence,
        result: Result<R, RelayClientError>,
    ) -> Result<R, RelayClientError> {
        authority.ensure_relay_request_fence_current(
            fence,
            crate::RuntimeDiagnosticErrorClass::SECURITY_CLOUD_ASYNC_RESPONSE_FENCE,
        )?;
        authority.clear_if_relay_rejected_session(fence, &result);
        result
    }
}

impl<T> AsyncRelayTransport for CloudSessionFencedTransport<'_, T>
where
    T: AsyncRelayTransport<Error = RelayClientError> + Send,
{
    type Error = RelayClientError;

    fn publish_async(
        &mut self,
        request: PublishEnvelopeRequest,
    ) -> Pin<Box<dyn Future<Output = Result<PublishEnvelopeResponse, Self::Error>> + Send + '_>>
    {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self.inner.publish_async(request).await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn head_async(
        &mut self,
        request: StreamHeadRequest,
    ) -> Pin<Box<dyn Future<Output = Result<StreamHeadResponse, Self::Error>> + Send + '_>> {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self.inner.head_async(request).await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn ensure_history_generation_async(
        &mut self,
        request: EnsureRelayHistoryGenerationRequest,
    ) -> Pin<Box<dyn Future<Output = Result<(), Self::Error>> + Send + '_>> {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self.inner.ensure_history_generation_async(request).await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }
    fn replay_async(
        &mut self,
        request: ReplayRequest,
    ) -> Pin<Box<dyn Future<Output = Result<ReplayResponse, Self::Error>> + Send + '_>> {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self.inner.replay_async(request).await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn last_history_generation(&self) -> Option<&str> {
        self.inner.last_history_generation()
    }

    fn set_history_generation(&mut self, history_generation: Option<&str>) {
        self.inner.set_history_generation(history_generation);
    }

    fn supports_history_generation(&self) -> bool {
        self.inner.supports_history_generation()
    }

    fn classify_publish_error(&self, error: &Self::Error) -> RelayFailureClass {
        if matches!(error.public_parent(), RelayClientError::RequestInvalidated) {
            RelayFailureClass::Retryable("cloud-session-changed".to_string())
        } else {
            self.inner.classify_publish_error(error)
        }
    }

    fn refused_as_relay_behind(&self, error: &Self::Error) -> bool {
        self.inner.refused_as_relay_behind(error)
    }
}

impl<T> AsyncMembershipReconciliationTransport for CloudSessionFencedTransport<'_, T>
where
    T: AsyncMembershipReconciliationTransport + Send,
{
    fn publish_envelope_async<'a>(
        &'a mut self,
        request: facets_sync::PublishEnvelopeRequest,
    ) -> Pin<
        Box<
            dyn Future<Output = Result<facets_sync::PublishEnvelopeResponse, RelayClientError>>
                + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self.inner.publish_envelope_async(request).await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn submit_scope_closed_notice_async<'a>(
        &'a mut self,
        scope_id: &'a facets_sync::ScopeId,
        bytes: &'a [u8],
    ) -> Pin<Box<dyn Future<Output = Result<(), RelayClientError>> + Send + 'a>> {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self
                .inner
                .submit_scope_closed_notice_async(scope_id, bytes)
                .await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn freeze_space_closure_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: facets_sync::SpaceClosureFreezeRequest,
    ) -> Pin<
        Box<
            dyn Future<Output = Result<SpaceMembershipFreezeResponse, RelayClientError>>
                + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self
                .inner
                .freeze_space_closure_async(space_id, request)
                .await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn reconcile_space_closure_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: facets_sync::SpaceClosureReconciliationRequest,
    ) -> Pin<
        Box<
            dyn Future<
                    Output = Result<
                        facets_sync::SpaceClosureReconciliationResponse,
                        RelayClientError,
                    >,
                > + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self
                .inner
                .reconcile_space_closure_async(space_id, request)
                .await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn freeze_space_member_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: SpaceMembershipFreezeRequest,
    ) -> Pin<
        Box<
            dyn Future<Output = Result<SpaceMembershipFreezeResponse, RelayClientError>>
                + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self
                .inner
                .freeze_space_member_async(space_id, request)
                .await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn reconcile_space_membership_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: SpaceMembershipReconciliationRequest,
    ) -> Pin<
        Box<
            dyn Future<Output = Result<SpaceMembershipReconciliationResponse, RelayClientError>>
                + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self
                .inner
                .reconcile_space_membership_async(space_id, request)
                .await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn space_members_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
    ) -> Pin<
        Box<
            dyn Future<Output = Result<SpaceMembershipRosterResponse, RelayClientError>>
                + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self.inner.space_members_async(space_id).await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn load_account_sealed_record_async<'a>(
        &'a mut self,
        kind: facets_sync::relay::transport::account_sealed_record::AccountSealedRecordKind,
    ) -> Pin<
        Box<
            dyn Future<
                    Output = Result<Option<facets_sync::relay::transport::account_sealed_record::AccountSealedRecord>, RelayClientError>,
                > + Send
                + 'a,
        >,
    >{
        Box::pin(async move {
            self.ensure_current()?;
            let result = self.inner.load_account_sealed_record_async(kind).await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn store_account_sealed_record_async<'a>(
        &'a mut self,
        kind: facets_sync::relay::transport::account_sealed_record::AccountSealedRecordKind,
        request: &'a facets_sync::relay::transport::account_sealed_record::StoreAccountSealedRecordRequest,
    ) -> Pin<
        Box<
            dyn Future<
                    Output = Result<
                        facets_sync::relay::transport::account_sealed_record::AccountSealedRecord,
                        RelayClientError,
                    >,
                > + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self
                .inner
                .store_account_sealed_record_async(kind, request)
                .await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn account_billing_status_async<'a>(
        &'a mut self,
    ) -> Pin<
        Box<
            dyn Future<Output = Result<facets_sync::AccountBillingStatusResponse, RelayClientError>>
                + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self.inner.account_billing_status_async().await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn paid_space_billing_status_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
    ) -> Pin<
        Box<
            dyn Future<
                    Output = Result<
                        Option<facets_sync::PaidSpaceBillingStatusResponse>,
                        RelayClientError,
                    >,
                > + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self.inner.paid_space_billing_status_async(space_id).await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn space_storage_usage_async<'a>(
        &'a mut self,
        scope_id: &'a facets_sync::ScopeId,
    ) -> crate::MembershipReconciliationFuture<
        'a,
        facets_sync::relay::transport::object_broker::SpaceStorageUsage,
    > {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self.inner.space_storage_usage_async(scope_id).await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn list_space_admission_document_parts_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: facets_sync::SpaceAdmissionDocumentPartsListRequest,
    ) -> Pin<
        Box<
            dyn Future<
                    Output = Result<
                        facets_sync::SpaceAdmissionDocumentPartsListResponse,
                        RelayClientError,
                    >,
                > + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self
                .inner
                .list_space_admission_document_parts_async(space_id, request)
                .await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn fetch_space_admission_document_parts_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: facets_sync::SpaceAdmissionDocumentPartsFetchRequest,
    ) -> Pin<
        Box<
            dyn Future<
                    Output = Result<
                        facets_sync::SpaceAdmissionDocumentPartsFetchResponse,
                        RelayClientError,
                    >,
                > + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self
                .inner
                .fetch_space_admission_document_parts_async(space_id, request)
                .await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn delete_account_async<'a>(
        &'a mut self,
        headers: &'a RelayControlPlaneHeaders,
        request: &'a facets_sync::relay::transport::account_deletion::AccountDeletionRequest,
    ) -> Pin<
        Box<
            dyn Future<
                    Output = Result<
                        facets_sync::relay::transport::account_deletion::AccountDeletionOutcome,
                        RelayClientError,
                    >,
                > + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self.inner.delete_account_async(headers, request).await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn sign_out_account_device_async<'a>(
        &'a mut self,
        device_id: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<(), RelayClientError>> + Send + 'a>> {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self.inner.sign_out_account_device_async(device_id).await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn solo_owned_spaces_async<'a>(
        &'a mut self,
        headers: &'a RelayControlPlaneHeaders,
    ) -> Pin<
        Box<
            dyn Future<
                    Output = Result<
                        facets_sync::relay::transport::account_deletion::SoloOwnedSpacesResponse,
                        RelayClientError,
                    >,
                > + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self.inner.solo_owned_spaces_async(headers).await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn close_solo_owned_space_async<'a>(
        &'a mut self,
        headers: &'a RelayControlPlaneHeaders,
        request: &'a facets_sync::relay::transport::account_deletion::CloseSoloOwnedSpaceRequest,
    ) -> Pin<
        Box<
            dyn Future<
                    Output = Result<
                        facets_sync::relay::transport::account_deletion::CloseSoloOwnedSpaceResponse,
                        RelayClientError,
                    >,
                > + Send
                + 'a,
        >,
    >{
        Box::pin(async move {
            self.ensure_current()?;
            let result = self
                .inner
                .close_solo_owned_space_async(headers, request)
                .await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }

    fn classify_reconciliation_error(&self, error: &RelayClientError) -> RelayFailureClass {
        if matches!(error.public_parent(), RelayClientError::RequestInvalidated) {
            RelayFailureClass::Retryable("cloud-session-changed".to_string())
        } else {
            self.inner.classify_reconciliation_error(error)
        }
    }
}

impl<T> AsyncMlsArtifactReadTransport for CloudSessionFencedTransport<'_, T>
where
    T: AsyncMlsArtifactReadTransport + Send,
{
    fn read_mls_artifacts_for_device_async<'a>(
        &'a mut self,
        request: ReadMlsArtifactsForDeviceRequest,
    ) -> Pin<
        Box<
            dyn Future<Output = Result<ReadMlsArtifactsForDeviceResponse, RelayClientError>>
                + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            self.ensure_current()?;
            let result = self
                .inner
                .read_mls_artifacts_for_device_async(request)
                .await;
            Self::finish_request(self.authority, &self.fence, result).await
        })
    }
}
