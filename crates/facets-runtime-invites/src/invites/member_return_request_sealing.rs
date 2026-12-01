use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};

pub(super) fn seal_member_return_package(
    recipient: &facets_crypto::SpaceMemberReturnRecipient,
    space_id: &facets_sync::SpaceId,
    request_id: &str,
    plaintext: &[u8],
) -> Result<Vec<u8>, facets_crypto::EnvelopeCryptoError> {
    facets_crypto::seal_member_return_request(recipient, space_id, request_id, plaintext)
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub(super) fn open_member_return_package(
        &self,
        space_id: &facets_sync::SpaceId,
        request_id: &str,
        sealed: &[u8],
    ) -> Option<Result<Vec<u8>, crate::RuntimeDiagnosticErrorClass>> {
        let Some(epoch) = facets_crypto::sealed_member_return_request_epoch(sealed) else {
            return Some(Err(
                crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_PACKAGE_JSON_INVALID,
            ));
        };
        let held = match self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        {
            Ok(mut store) => {
                store.load_sync_mls_group_epoch(&facets_sync::ScopeId::for_space(space_id), epoch)
            }
            Err(error) => {
                return Some(Err(crate::runtime_sync_access_error_class(
                    &crate::RuntimeStoreAccessError::from(error),
                )))
            }
        };
        let held = match held {
            Ok(Some(held)) => held,
            Ok(None) => return None,
            Err(error) => {
                return Some(Err({
                    self.diagnostics.record_store_error_causes(
                        crate::RuntimeDiagnosticStage::DEVICE_ADMISSION,
                        &error,
                    );
                    crate::runtime_sync_store_error_class(&error)
                }))
            }
        };
        Some(
            facets_crypto::open_member_return_request(&held.group, space_id, request_id, sealed)
                .map_err(|error| {
                    self.diagnostics.record_runtime_local_failure(
                        "device-admission",
                        crate::RuntimeDiagnosticStage::DEVICE_ADMISSION,
                        crate::diagnostics::runtime_envelope_crypto_error_class(&error),
                        false,
                    );
                    crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_PACKAGE_JSON_INVALID
                }),
        )
    }
}
