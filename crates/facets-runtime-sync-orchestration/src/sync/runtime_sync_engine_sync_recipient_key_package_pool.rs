use facets_store::{openmls_key_package_content_identity, NewOpenMlsKeyPackageState};
use facets_sync::RelayControlPlaneHeaders;

use facets_runtime_foundation::CloudSessionFencedSyncTransport;

#[path = "recipient_key_package_pool/recipient_key_package_pool_transport.rs"]
mod recipient_key_package_pool_transport;
pub use recipient_key_package_pool_transport::{
    RecipientKeyPackagePoolTransport, RuntimeRecipientKeyPackagePoolStatus,
    RuntimeRecipientKeyPackagePublication,
};

pub const RECIPIENT_KEY_PACKAGE_POOL_OPERATION: &str = "recipient-key-package-pool";
const POOL_LOW_WATERMARK: u32 = 5;
const POOL_TARGET_DEPTH: u32 = 10;

pub use facets_runtime_foundation::runtime_foundation::recipient_admission_contracts::RecipientKeyPackagePoolReplenishmentReport;

struct GeneratedPoolKeyPackage {
    key_package_id: String,
    key_package_bytes: Vec<u8>,
    state: NewOpenMlsKeyPackageState,
}

impl<H: crate::sync::SyncAuthorityProgressionHost>
    crate::sync::RuntimeSyncAuthorityProgression<'_, H>
{
    pub fn replenish_recipient_key_package_pool_against_configured_relay(
        &self,
    ) -> RecipientKeyPackagePoolReplenishmentReport {
        let configured = match self.host.configured_cloud_relay_config_for_sync_context() {
            Ok(config) => config,
            Err(error) => {
                return RecipientKeyPackagePoolReplenishmentReport::unavailable(error.reason())
            }
        };
        let client = match self
            .host
            .configured_recipient_key_package_pool_transport(configured.relay_config)
        {
            Ok(client) => client,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                    crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_RECIPIENT_POOL_TRANSPORT_CONFIG,
                    crate::diagnostics::runtime_relay_diagnostic_class(
                        error.source_diagnostic_class(),
                    ),
                    false,
                );
                return RecipientKeyPackagePoolReplenishmentReport::unavailable(
                    "relay-config-invalid",
                );
            }
        };
        let mut transport = CloudSessionFencedSyncTransport::new(
            std::sync::Arc::clone(self.cloud_session_authority),
            configured.cloud_session_fence,
            client,
        );
        self.replenish_recipient_key_package_pool_with_transport(&mut transport)
    }

    pub fn replenish_recipient_key_package_pool_with_transport<T>(
        &self,
        transport: &mut T,
    ) -> RecipientKeyPackagePoolReplenishmentReport
    where
        T: RecipientKeyPackagePoolTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        let headers = match self.host.current_relay_control_plane_headers::<T::Error>() {
            Ok(headers) => headers,
            Err(error) => {
                return RecipientKeyPackagePoolReplenishmentReport::unavailable(error.reason())
            }
        };
        if !self.identity_assertion_is_published(&headers.facets_account_id) {
            return RecipientKeyPackagePoolReplenishmentReport::unavailable(
                "identity-assertion-publication-pending",
            );
        }
        match self.device_holds_no_published_key_package_state(&headers) {
            Err(reason) => return RecipientKeyPackagePoolReplenishmentReport::unavailable(reason),
            Ok(true) => {
                return self.purge_then_fill_recipient_key_package_pool(transport, &headers)
            }
            Ok(false) => {}
        }
        let relay_pool = match transport.recipient_key_package_pool_status(&headers) {
            Ok(status) => status,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                    crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_RECIPIENT_POOL_STATUS,
                    crate::diagnostics::runtime_relay_diagnostic_class(
                        error.source_diagnostic_class(),
                    ),
                    false,
                );
                return RecipientKeyPackagePoolReplenishmentReport::unavailable(
                    "relay-unavailable",
                );
            }
        };
        if let Some(reason) =
            self.unpublish_key_package_states_the_relay_never_accepted(&headers, &relay_pool)
        {
            return RecipientKeyPackagePoolReplenishmentReport::unavailable(reason);
        }
        let wanted = if relay_pool.unconsumed_count >= POOL_LOW_WATERMARK {
            0
        } else {
            POOL_TARGET_DEPTH - relay_pool.unconsumed_count
        };
        let last_resort_wanted = relay_pool.unclaimed_last_resort_key_package_id.is_none();
        if wanted == 0 && !last_resort_wanted {
            return RecipientKeyPackagePoolReplenishmentReport::published(0);
        }
        let generated = match self.generate_pool_key_packages(&headers, wanted, last_resort_wanted)
        {
            Ok(generated) => generated,
            Err(reason) => return RecipientKeyPackagePoolReplenishmentReport::unavailable(reason),
        };
        self.publish_generated_pool_key_packages(transport, &headers, generated)
    }

    fn device_holds_no_published_key_package_state(
        &self,
        headers: &RelayControlPlaneHeaders,
    ) -> Result<bool, &'static str> {
        self.store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                "store-unavailable"
            })?
            .count_published_key_package_states(&headers.facets_account_id, &headers.device_id)
            .map(|count| count == 0)
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_RECIPIENT_POOL_PUBLISHED_COUNT, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false); "store-unavailable" })
    }

    fn purge_then_fill_recipient_key_package_pool<T>(
        &self,
        transport: &mut T,
        headers: &RelayControlPlaneHeaders,
    ) -> RecipientKeyPackagePoolReplenishmentReport
    where
        T: RecipientKeyPackagePoolTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        if transport.purge_recipient_key_package_pool(headers).is_err() {
            return RecipientKeyPackagePoolReplenishmentReport::unavailable("relay-unavailable");
        }
        let generated = match self.generate_pool_key_packages(headers, POOL_TARGET_DEPTH, true) {
            Ok(generated) => generated,
            Err(reason) => return RecipientKeyPackagePoolReplenishmentReport::unavailable(reason),
        };
        self.publish_generated_pool_key_packages(transport, headers, generated)
    }

    fn unpublish_key_package_states_the_relay_never_accepted(
        &self,
        headers: &RelayControlPlaneHeaders,
        relay_pool: &RuntimeRecipientKeyPackagePoolStatus,
    ) -> Option<&'static str> {
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return Some("store-unavailable");
        };
        if store
            .delete_last_resort_key_package_states_not_held(
                &headers.facets_account_id,
                &headers.device_id,
                &relay_pool.held_key_package_ids,
            )
            .is_err()
        {
            return Some("store-unavailable");
        }
        let Ok(local_states) = store.list_published_unconsumed_key_package_states(
            &headers.facets_account_id,
            &headers.device_id,
        ) else {
            return Some("store-unavailable");
        };
        let abandoned = local_states
            .into_iter()
            .map(|state| state.key_package_sha256)
            .filter(|key_package_sha256| {
                !relay_pool
                    .held_key_package_ids
                    .iter()
                    .any(|held| held == key_package_sha256)
            })
            .collect::<Vec<_>>();
        if abandoned.is_empty() {
            return None;
        }
        store
            .mark_published_key_package_states_unpublished(&abandoned)
            .err()
            .map(|_| "store-unavailable")
    }

    fn identity_assertion_is_published(&self, account_subject: &str) -> bool {
        self.host
            .load_identity_assertion_publication_snapshot(account_subject)
            .map_or_else(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_RECIPIENT_POOL_IDENTITY_PUBLICATION, error.reason.unwrap_or(crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_COMMAND_REASON_MISSING), false); None }, Some)
            .flatten()
            .is_some_and(|snapshot| snapshot.state == "published")
    }

    fn generate_pool_key_packages(
        &self,
        headers: &RelayControlPlaneHeaders,
        wanted: u32,
        last_resort_wanted: bool,
    ) -> Result<Vec<GeneratedPoolKeyPackage>, &'static str> {
        let state = self.authority.state();
        let context = self
            .host
            .current_context()
            .map_err(|error| error.reason())?;
        let mut generated = Vec::with_capacity(wanted as usize + 1);
        for reuse in std::iter::repeat_n(facets_crypto::KeyPackageReuse::SingleUse, wanted as usize)
            .chain(last_resort_wanted.then_some(facets_crypto::KeyPackageReuse::LastResort))
        {
            let participant_id = facets_crypto::generate_prefixed_id("participant");
            let authority = self
                .host
                .load_local_certified_device_authority_for_participant(
                    &headers.facets_account_id,
                    &headers.device_id,
                    &context.device_binding_id,
                    &participant_id,
                    state,
                )
                .map_err(|error| error.reason())?;
            let (
                authority_mls_leaf_signing_public_key,
                authority_mls_leaf_signer,
                _,
                _,
                authority_device_identity_certificate_bytes,
                authority_mls_leaf_certificate_bytes,
            ) = authority.into_certified_device_authority_parts();

            let mut material = self
                .host
                .generate_invite_key_package_material(
                    &participant_id,
                    &authority_mls_leaf_signer,
                    authority_device_identity_certificate_bytes,
                    authority_mls_leaf_certificate_bytes,
                    reuse,
                )
                .map_err(|error| error.reason())?;
            let key_package_id = openmls_key_package_content_identity(&material.key_package_bytes)
                .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_RECIPIENT_POOL_KEY_PACKAGE_IDENTITY, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false); "recipient-key-package-generation-failed" })?;
            generated.push(GeneratedPoolKeyPackage {
                key_package_id,
                key_package_bytes: material.key_package_bytes.clone(),
                state: NewOpenMlsKeyPackageState {
                    account_subject: headers.facets_account_id.clone(),
                    device_id: headers.device_id.clone(),
                    device_binding_id: context.device_binding_id.clone(),
                    mls_leaf_signing_public_key: authority_mls_leaf_signing_public_key,
                    key_package_bytes: std::mem::take(&mut material.key_package_bytes),
                    provider_state_bytes: facets_crypto::Zeroizing::new(std::mem::take(
                        &mut material.provider_state_bytes,
                    )),
                },
            });
        }
        Ok(generated)
    }

    fn publish_generated_pool_key_packages<T>(
        &self,
        transport: &mut T,
        headers: &RelayControlPlaneHeaders,
        generated: Vec<GeneratedPoolKeyPackage>,
    ) -> RecipientKeyPackagePoolReplenishmentReport
    where
        T: RecipientKeyPackagePoolTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        let publications = generated
            .iter()
            .map(|package| RuntimeRecipientKeyPackagePublication {
                key_package_id: package.key_package_id.clone(),
                key_package_bytes: package.key_package_bytes.clone(),
            })
            .collect::<Vec<_>>();
        let states = generated
            .into_iter()
            .map(|package| package.state)
            .collect::<Vec<_>>();
        let published_count = u32::try_from(states.len()).unwrap_or(0);

        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return RecipientKeyPackagePoolReplenishmentReport::unavailable("store-unavailable");
        };
        if store.record_published_key_package_states(states).is_err() {
            return RecipientKeyPackagePoolReplenishmentReport::unavailable("store-unavailable");
        }
        drop(store);

        match transport.publish_key_packages(headers, publications) {
            Ok(_) => RecipientKeyPackagePoolReplenishmentReport::published(published_count),
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                    crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_RECIPIENT_POOL_PUBLISH,
                    crate::diagnostics::runtime_relay_diagnostic_class(
                        error.source_diagnostic_class(),
                    ),
                    false,
                );
                RecipientKeyPackagePoolReplenishmentReport::unavailable("relay-unavailable")
            }
        }
    }
}
