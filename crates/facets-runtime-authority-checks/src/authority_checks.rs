#[path = "authority_checks/bridge_dispatch.rs"]
mod bridge_dispatch;
#[path = "authority_checks/files_authority.rs"]
mod files_authority;
#[path = "authority_checks/transition_guards.rs"]
mod transition_guards;
pub use bridge_dispatch::LocalBridgeDispatchAuthority;

pub struct RuntimeAuthorityChecks<'a, H: AuthorityChecksRuntimeHost + ?Sized> {
    authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    store: &'a crate::LocalStoreHandle,
    diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
    vault_bootstrap_store: &'a crate::VaultBootstrapStoreHandle,
    host: &'a H,
}

impl<'a, H: AuthorityChecksRuntimeHost + ?Sized> RuntimeAuthorityChecks<'a, H> {
    pub fn new(
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        store: &'a crate::LocalStoreHandle,
        diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
        vault_bootstrap_store: &'a crate::VaultBootstrapStoreHandle,
        host: &'a H,
    ) -> Self {
        Self {
            authority,
            store,
            diagnostics,
            vault_bootstrap_store,
            host,
        }
    }
}

pub trait AuthorityChecksRuntimeHost:
    Sync
    + crate::runtime_capabilities::RuntimeSpaceAccess
    + crate::runtime_capabilities::RuntimeProviderAvailability
    + crate::runtime_capabilities::RuntimeRemoteAccountAuthority
{
    fn authority_checks_provider_context(
        &self,
    ) -> Result<facets_crypto::VaultProviderContext, crate::SecurityFailure>;
    fn authority_checks_normalized_restore_phrase<W: AsRef<str>>(
        &self,
        words: &[(usize, W)],
    ) -> Result<facets_crypto::RecoveryPhraseWords, facets_crypto::VaultProviderFailure>;
    fn authority_checks_recovery_bootstrap(
        &self,
        store: &crate::LocalStoreHandle,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        provider: &facets_crypto::RecoveryPhraseVaultProvider,
        access: &crate::bootstrap::main_store_access::MainStoreTransitionAccess,
    ) -> Result<(), crate::SecurityFailure>;
    fn authority_checks_space_grant_from_stored(
        &self,
        stored: facets_store::StoredSpaceGrantRecord,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::SecurityFailure,
    >;
    fn authority_checks_keying_epoch_alignment(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), facets_store::StoreError>;
    fn ensure_active_space_capability(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), crate::RuntimeSyncStartError>;
    fn restore_bootstrap_provider_context(&self) -> Result<(), crate::RuntimeDiagnosticErrorClass>;
    fn background_enqueue_product_notification(
        &self,
        notification_id: String,
        space_id: Option<facets_sync::SpaceId>,
        route_path: Option<String>,
        title: String,
        body: String,
        invite_details: Option<crate::InviteHomeNotificationDetails>,
    ) -> Result<(), crate::BackgroundDenial>;
}

use crate::runtime_foundation::command_status::{LocalRuntimeState, RuntimeCommandReport};
use facets_store::SpaceGrantState;

impl<H: AuthorityChecksRuntimeHost + ?Sized> RuntimeAuthorityChecks<'_, H> {
    pub fn has_paused_space_grants(&self, vault_id: &str) -> Result<bool, RuntimeCommandReport> {
        self.host.ensure_local_store_open().map_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::APP_RUNTIME_SPACES_READ,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_AUTHORITY_PAUSED_GRANTS_OPEN,
                {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::APP_RUNTIME_SPACES_READ,
                        &error,
                    );
                    crate::RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(
                        &error,
                    )
                },
                false,
            );
            RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            )
        })?;
        let lock_error_state = self.authority.state();
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            {
                RuntimeCommandReport::unavailable(
                    LocalRuntimeState::Error,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                )
            }
        })?;
        let grants = store.load_space_grant_records(vault_id).map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::APP_RUNTIME_SPACES_READ, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_AUTHORITY_PAUSED_GRANTS_LOAD, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::APP_RUNTIME_SPACES_READ, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false);
            RuntimeCommandReport::unavailable(
                lock_error_state,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            )
        })?;
        Ok(grants
            .iter()
            .any(|grant| grant.grant_state == SpaceGrantState::Paused))
    }
}

impl<H: AuthorityChecksRuntimeHost + ?Sized> RuntimeAuthorityChecks<'_, H> {
    pub fn background_enqueue_invite_accepted_notification(
        &self,
        invite_id: &str,
        space_id: &facets_sync::SpaceId,
    ) {
        self.background_enqueue_recipient_invite_notification(
            invite_id,
            space_id,
            "Invite accepted",
            |display_space_name| {
                format!("{display_space_name} is waiting for Space authority processing.")
            },
        );
    }

    pub fn background_enqueue_invite_received_notification(&self, invite_id: &str) {
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            self.diagnostics.record_runtime_local_failure(
                "invite-discovery",
                crate::RuntimeDiagnosticStage::INVITE_NOTIFICATION_ENQUEUE,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                false,
            );
            return;
        };
        let inviter = match store.load_delivered_invite_relay_material(invite_id) {
            Ok(material) => material.and_then(|material| material.inviter_display_name),
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_NOTIFICATION_ENQUEUE, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_AUTHORITY_INVITE_RECEIVED_NOTIFICATION_RELAY_MATERIAL_LOAD, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_NOTIFICATION_ENQUEUE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false);
                None
            }
        };
        drop(store);
        if let Err(denial) = self.host.background_enqueue_product_notification(
            format!("space-invite-received:{invite_id}"),
            None,
            Some("/spaces".to_string()),
            inviter.map_or_else(
                || "You have a new invite".to_string(),
                |inviter| format!("{inviter} invited you to a Space"),
            ),
            "Open Facets to accept or decline.".to_string(),
            None,
        ) {
            self.diagnostics.record_runtime_local_failure(
                "invite-discovery",
                crate::RuntimeDiagnosticStage::INVITE_NOTIFICATION_ENQUEUE,
                denial.diagnostic_class(),
                false,
            );
        }
    }

    pub fn background_enqueue_invite_space_closed_notification(
        &self,
        invite_id: &str,
        space_id: &facets_sync::SpaceId,
    ) {
        self.background_enqueue_recipient_invite_notification(
            invite_id,
            space_id,
            "Space closed",
            |display_space_name| format!("{display_space_name} was closed before you joined."),
        );
    }

    fn background_enqueue_recipient_invite_notification(
        &self,
        invite_id: &str,
        space_id: &facets_sync::SpaceId,
        title: &str,
        body: impl FnOnce(&str) -> String,
    ) {
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            self.diagnostics.record_runtime_local_failure(
                "invite-recipient-acceptance",
                crate::RuntimeDiagnosticStage::INVITE_NOTIFICATION_ENQUEUE,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                false,
            );
            return;
        };
        let display_space_name =
            invite_notification_space_name(self.diagnostics, store.as_mut(), invite_id, space_id);
        drop(store);
        if let Err(denial) = self.host.background_enqueue_product_notification(
            format!("space-invite-accepted:{invite_id}"),
            None,
            Some("/spaces".to_string()),
            title.to_string(),
            body(&display_space_name),
            Some(InviteHomeNotificationDetails {
                display_space_name: Some(display_space_name),
                member_name: None,
            }),
        ) {
            self.diagnostics.record_runtime_local_failure(
                "invite-recipient-acceptance",
                crate::RuntimeDiagnosticStage::INVITE_NOTIFICATION_ENQUEUE,
                denial.diagnostic_class(),
                false,
            );
        }
    }

    pub fn background_enqueue_invite_processed_notification(&self, invite_id: &str) {
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            self.diagnostics.record_runtime_local_failure(
                "invite-claim-processing",
                crate::RuntimeDiagnosticStage::INVITE_NOTIFICATION_ENQUEUE,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                false,
            );
            return;
        };
        let Some(invite) = (match store.load_invite_authority_record(invite_id) {
            Ok(invite) => invite,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_NOTIFICATION_ENQUEUE, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_AUTHORITY_INVITE_AUTHORITY_NOTIFICATION_LOAD, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_NOTIFICATION_ENQUEUE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false);
                None
            }
        }) else {
            return;
        };
        let display_space_name = invite_notification_space_name(
            self.diagnostics,
            store.as_mut(),
            invite_id,
            &invite.space_id,
        );
        drop(store);
        let member_name = "New member".to_string();
        if let Err(denial) = self.host.background_enqueue_product_notification(
            format!("space-invite-processed:{invite_id}"),
            Some(invite.space_id.clone()),
            Some(format!("/spaces/{}/overview", invite.space_id)),
            "New member added".to_string(),
            format!("{member_name} can now access {display_space_name}."),
            Some(InviteHomeNotificationDetails {
                display_space_name: Some(display_space_name),
                member_name: Some(member_name),
            }),
        ) {
            self.diagnostics.record_runtime_local_failure(
                "invite-claim-processing",
                crate::RuntimeDiagnosticStage::INVITE_NOTIFICATION_ENQUEUE,
                denial.diagnostic_class(),
                false,
            );
        }
    }
}

fn invite_notification_space_name(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    store: &mut dyn crate::LocalRuntimeStore,
    invite_id: &str,
    space_id: &facets_sync::SpaceId,
) -> String {
    (match store.load_delivered_invite_relay_material(invite_id) { Ok(material) => material, Err(error) => { diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_NOTIFICATION_ENQUEUE, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_AUTHORITY_INVITE_NOTIFICATION_RELAY_MATERIAL_LOAD, { diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_NOTIFICATION_ENQUEUE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false); None } })
        .map(|material| material.space_display_name)
        .or_else(|| {
            (match store.load_host_space_structure_record(space_id) { Ok(space) => space, Err(error) => { diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_NOTIFICATION_ENQUEUE, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_AUTHORITY_INVITE_NOTIFICATION_SPACE_LOAD, { diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_NOTIFICATION_ENQUEUE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false); None } })
                .map(|space| space.display_name)
        })
        .unwrap_or_else(|| "Shared Space".to_string())
}
use crate::InviteHomeNotificationDetails;
