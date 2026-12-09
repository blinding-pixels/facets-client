use crate::MembershipReconciliationFuture;
use facets_sync::*;

pub trait AsyncMembershipReconciliationTransport {
    fn publish_envelope_async<'a>(
        &'a mut self,
        request: PublishEnvelopeRequest,
    ) -> MembershipReconciliationFuture<'a, PublishEnvelopeResponse>;

    fn submit_scope_closed_notice_async<'a>(
        &'a mut self,
        scope_id: &'a facets_sync::ScopeId,
        bytes: &'a [u8],
    ) -> MembershipReconciliationFuture<'a, ()>;

    fn freeze_space_closure_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: facets_sync::SpaceClosureFreezeRequest,
    ) -> MembershipReconciliationFuture<'a, SpaceMembershipFreezeResponse>;

    fn reconcile_space_closure_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: facets_sync::SpaceClosureReconciliationRequest,
    ) -> MembershipReconciliationFuture<'a, facets_sync::SpaceClosureReconciliationResponse>;

    fn freeze_space_member_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: SpaceMembershipFreezeRequest,
    ) -> MembershipReconciliationFuture<'a, SpaceMembershipFreezeResponse>;

    fn reconcile_space_membership_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: SpaceMembershipReconciliationRequest,
    ) -> MembershipReconciliationFuture<'a, SpaceMembershipReconciliationResponse>;

    fn space_members_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
    ) -> MembershipReconciliationFuture<'a, SpaceMembershipRosterResponse>;

    fn paid_space_billing_status_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
    ) -> MembershipReconciliationFuture<'a, Option<PaidSpaceBillingStatusResponse>>;

    fn space_storage_usage_async<'a>(
        &'a mut self,
        scope_id: &'a facets_sync::ScopeId,
    ) -> MembershipReconciliationFuture<
        'a,
        facets_sync::relay::transport::object_broker::SpaceStorageUsage,
    >;

    fn account_billing_status_async<'a>(
        &'a mut self,
    ) -> MembershipReconciliationFuture<'a, AccountBillingStatusResponse>;

    fn load_account_sealed_record_async<'a>(
        &'a mut self,
        kind: facets_sync::relay::transport::account_sealed_record::AccountSealedRecordKind,
    ) -> MembershipReconciliationFuture<
        'a,
        Option<facets_sync::relay::transport::account_sealed_record::AccountSealedRecord>,
    >;

    fn store_account_sealed_record_async<'a>(
        &'a mut self,
        kind: facets_sync::relay::transport::account_sealed_record::AccountSealedRecordKind,
        request: &'a facets_sync::relay::transport::account_sealed_record::StoreAccountSealedRecordRequest,
    ) -> MembershipReconciliationFuture<
        'a,
        facets_sync::relay::transport::account_sealed_record::AccountSealedRecord,
    >;

    fn list_space_admission_document_parts_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: facets_sync::SpaceAdmissionDocumentPartsListRequest,
    ) -> MembershipReconciliationFuture<'a, facets_sync::SpaceAdmissionDocumentPartsListResponse>;

    fn fetch_space_admission_document_parts_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: facets_sync::SpaceAdmissionDocumentPartsFetchRequest,
    ) -> MembershipReconciliationFuture<'a, facets_sync::SpaceAdmissionDocumentPartsFetchResponse>;

    fn delete_account_async<'a>(
        &'a mut self,
        headers: &'a RelayControlPlaneHeaders,
        request: &'a facets_sync::relay::transport::account_deletion::AccountDeletionRequest,
    ) -> MembershipReconciliationFuture<
        'a,
        facets_sync::relay::transport::account_deletion::AccountDeletionOutcome,
    >;

    fn solo_owned_spaces_async<'a>(
        &'a mut self,
        headers: &'a RelayControlPlaneHeaders,
    ) -> MembershipReconciliationFuture<
        'a,
        facets_sync::relay::transport::account_deletion::SoloOwnedSpacesResponse,
    >;

    fn sign_out_account_device_async<'a>(
        &'a mut self,
        device_id: &'a str,
    ) -> MembershipReconciliationFuture<'a, ()>;

    fn close_solo_owned_space_async<'a>(
        &'a mut self,
        headers: &'a RelayControlPlaneHeaders,
        request: &'a facets_sync::relay::transport::account_deletion::CloseSoloOwnedSpaceRequest,
    ) -> MembershipReconciliationFuture<
        'a,
        facets_sync::relay::transport::account_deletion::CloseSoloOwnedSpaceResponse,
    >;

    fn classify_reconciliation_error(&self, error: &RelayClientError) -> RelayFailureClass;
}

impl AsyncMembershipReconciliationTransport for HttpRelayClient {
    fn publish_envelope_async<'a>(
        &'a mut self,
        request: PublishEnvelopeRequest,
    ) -> MembershipReconciliationFuture<'a, PublishEnvelopeResponse> {
        Box::pin(facets_sync::AsyncRelayTransport::publish_async(
            self, request,
        ))
    }

    fn submit_scope_closed_notice_async<'a>(
        &'a mut self,
        scope_id: &'a facets_sync::ScopeId,
        bytes: &'a [u8],
    ) -> MembershipReconciliationFuture<'a, ()> {
        Box::pin(HttpRelayClient::submit_scope_closed_notice_async(
            self, scope_id, bytes,
        ))
    }

    fn freeze_space_closure_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: facets_sync::SpaceClosureFreezeRequest,
    ) -> MembershipReconciliationFuture<'a, SpaceMembershipFreezeResponse> {
        Box::pin(HttpRelayClient::freeze_space_closure_async(
            self, space_id, request,
        ))
    }

    fn reconcile_space_closure_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: facets_sync::SpaceClosureReconciliationRequest,
    ) -> MembershipReconciliationFuture<'a, facets_sync::SpaceClosureReconciliationResponse> {
        Box::pin(HttpRelayClient::reconcile_space_closure_async(
            self, space_id, request,
        ))
    }

    fn freeze_space_member_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: SpaceMembershipFreezeRequest,
    ) -> MembershipReconciliationFuture<'a, SpaceMembershipFreezeResponse> {
        Box::pin(HttpRelayClient::freeze_space_member_async(
            self, space_id, request,
        ))
    }

    fn reconcile_space_membership_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: SpaceMembershipReconciliationRequest,
    ) -> MembershipReconciliationFuture<'a, SpaceMembershipReconciliationResponse> {
        Box::pin(HttpRelayClient::reconcile_space_membership_async(
            self, space_id, request,
        ))
    }

    fn space_members_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
    ) -> MembershipReconciliationFuture<'a, SpaceMembershipRosterResponse> {
        Box::pin(HttpRelayClient::space_members_async(self, space_id))
    }

    fn paid_space_billing_status_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
    ) -> MembershipReconciliationFuture<'a, Option<PaidSpaceBillingStatusResponse>> {
        Box::pin(HttpRelayClient::paid_space_billing_status_async(
            self, space_id,
        ))
    }

    fn space_storage_usage_async<'a>(
        &'a mut self,
        scope_id: &'a facets_sync::ScopeId,
    ) -> MembershipReconciliationFuture<
        'a,
        facets_sync::relay::transport::object_broker::SpaceStorageUsage,
    > {
        Box::pin(HttpRelayClient::space_storage_usage_async(self, scope_id))
    }

    fn account_billing_status_async<'a>(
        &'a mut self,
    ) -> MembershipReconciliationFuture<'a, AccountBillingStatusResponse> {
        Box::pin(HttpRelayClient::account_billing_status_async(self))
    }

    fn load_account_sealed_record_async<'a>(
        &'a mut self,
        kind: facets_sync::relay::transport::account_sealed_record::AccountSealedRecordKind,
    ) -> MembershipReconciliationFuture<
        'a,
        Option<facets_sync::relay::transport::account_sealed_record::AccountSealedRecord>,
    > {
        Box::pin(HttpRelayClient::load_account_sealed_record_async(
            self, kind,
        ))
    }

    fn store_account_sealed_record_async<'a>(
        &'a mut self,
        kind: facets_sync::relay::transport::account_sealed_record::AccountSealedRecordKind,
        request: &'a facets_sync::relay::transport::account_sealed_record::StoreAccountSealedRecordRequest,
    ) -> MembershipReconciliationFuture<
        'a,
        facets_sync::relay::transport::account_sealed_record::AccountSealedRecord,
    > {
        Box::pin(HttpRelayClient::store_account_sealed_record_async(
            self, kind, request,
        ))
    }

    fn list_space_admission_document_parts_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: facets_sync::SpaceAdmissionDocumentPartsListRequest,
    ) -> MembershipReconciliationFuture<'a, facets_sync::SpaceAdmissionDocumentPartsListResponse>
    {
        Box::pin(HttpRelayClient::list_space_admission_document_parts_async(
            self, space_id, request,
        ))
    }

    fn fetch_space_admission_document_parts_async<'a>(
        &'a mut self,
        space_id: &'a facets_sync::SpaceId,
        request: facets_sync::SpaceAdmissionDocumentPartsFetchRequest,
    ) -> MembershipReconciliationFuture<'a, facets_sync::SpaceAdmissionDocumentPartsFetchResponse>
    {
        Box::pin(HttpRelayClient::fetch_space_admission_document_parts_async(
            self, space_id, request,
        ))
    }

    fn delete_account_async<'a>(
        &'a mut self,
        headers: &'a RelayControlPlaneHeaders,
        request: &'a facets_sync::relay::transport::account_deletion::AccountDeletionRequest,
    ) -> MembershipReconciliationFuture<
        'a,
        facets_sync::relay::transport::account_deletion::AccountDeletionOutcome,
    > {
        Box::pin(HttpRelayClient::delete_account_async(
            self, headers, request,
        ))
    }

    fn sign_out_account_device_async<'a>(
        &'a mut self,
        device_id: &'a str,
    ) -> MembershipReconciliationFuture<'a, ()> {
        Box::pin(HttpRelayClient::sign_out_account_device_async(
            self, device_id,
        ))
    }

    fn solo_owned_spaces_async<'a>(
        &'a mut self,
        headers: &'a RelayControlPlaneHeaders,
    ) -> MembershipReconciliationFuture<
        'a,
        facets_sync::relay::transport::account_deletion::SoloOwnedSpacesResponse,
    > {
        Box::pin(HttpRelayClient::solo_owned_spaces_async(self, headers))
    }

    fn close_solo_owned_space_async<'a>(
        &'a mut self,
        headers: &'a RelayControlPlaneHeaders,
        request: &'a facets_sync::relay::transport::account_deletion::CloseSoloOwnedSpaceRequest,
    ) -> MembershipReconciliationFuture<
        'a,
        facets_sync::relay::transport::account_deletion::CloseSoloOwnedSpaceResponse,
    > {
        Box::pin(HttpRelayClient::close_solo_owned_space_async(
            self, headers, request,
        ))
    }

    fn classify_reconciliation_error(&self, error: &RelayClientError) -> RelayFailureClass {
        classify_relay_client_error(error)
    }
}

pub async fn publish_own_account_record<P, H, T>(
    authority: &crate::runtime_authority::RuntimeAuthorityGate<'_>,
    publication: &P,
    host: &H,
    diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    transport: &mut T,
) -> Result<crate::AccountRecordPublished, crate::AccountSealedRecordPublicationError>
where
    P: crate::AccountRecordPublication + ?Sized,
    H: crate::runtime_capabilities::RuntimeAccountRecordSealing + ?Sized,
    T: AsyncMembershipReconciliationTransport + ?Sized,
{
    if authority.required_account_binding().is_err() {
        return Ok(crate::AccountRecordPublished::Settled);
    }
    publish_account_record(publication, host, diagnostics, transport).await
}

pub async fn publish_account_record<P, H, T>(
    publication: &P,
    host: &H,
    diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    transport: &mut T,
) -> Result<crate::AccountRecordPublished, crate::AccountSealedRecordPublicationError>
where
    P: crate::AccountRecordPublication + ?Sized,
    H: crate::runtime_capabilities::RuntimeAccountRecordSealing + ?Sized,
    T: AsyncMembershipReconciliationTransport + ?Sized,
{
    let kind = publication.kind();
    let held = transport.load_account_sealed_record_async(kind).await?;
    let Some(upload) =
        crate::runtime_foundation::account_sealed_record_contract::seal_account_record_upload(
            publication,
            host,
            diagnostics,
            held,
        )?
    else {
        return Ok(crate::AccountRecordPublished::Settled);
    };
    match transport
        .store_account_sealed_record_async(kind, &upload.request)
        .await
    {
        Ok(_) => {
            publication.stored(&upload.local)?;
            Ok(crate::AccountRecordPublished::Settled)
        }
        Err(error) if account_sealed_record_revision_moved(&error) => {
            Ok(crate::AccountRecordPublished::RelayMoved)
        }
        Err(error) => Err(error.into()),
    }
}

fn account_sealed_record_revision_moved(error: &RelayClientError) -> bool {
    error
        .relay_error()
        .is_some_and(|relay| relay.code == RelayErrorCode::HeadMoved)
}
