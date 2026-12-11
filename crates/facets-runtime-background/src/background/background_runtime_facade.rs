use super::{BackgroundRuntimeHost, RuntimeBackground};
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::{NativeHostHandoffLease, RuntimeStoreAccessError, RuntimeSyncStartError};

use super::authority::BackgroundWorkspaceAuthority;
use super::types::{
    BackgroundKernelStatus, BackgroundNotificationAuthorization, BackgroundNotificationHandoff,
    BackgroundNotificationPresentation, BackgroundPlatformAction,
    BackgroundReminderDeliveryRequest,
};
use super::{BackgroundDenial, BackgroundNotificationRoute, ConflictingCarrierNotificationDetails};

impl<H: BackgroundRuntimeHost + ?Sized> RuntimeBackground<'_, H> {
    pub fn background_local_reminder_states(
        &self,
    ) -> Result<Vec<super::types::LocalReminderState>, BackgroundDenial> {
        self.read_local_reminders(|kernel, authority| {
            kernel.collect_local_reminder_states(authority)
        })
    }

    pub fn background_upcoming_reminders(
        &self,
    ) -> Result<Vec<super::types::UpcomingReminder>, BackgroundDenial> {
        self.read_local_reminders(|kernel, authority| kernel.collect_upcoming_reminders(authority))
    }

    pub fn background_reminder_occurrence(
        &self,
        notification_id: &str,
    ) -> Result<Option<(facets_sync::SpaceId, String, String)>, BackgroundDenial> {
        if let Some((space_id, alert_id)) = crate::AlertKind::of_activity(notification_id) {
            return Ok(Some((space_id, alert_id.to_string(), String::new())));
        }
        self.read_local_reminders(|kernel, _| kernel.reminder_occurrence(notification_id))
    }

    pub fn background_snooze_alert(
        &self,
        space_id: &facets_sync::SpaceId,
        alert_id: &str,
        until: &str,
    ) -> Result<bool, BackgroundDenial> {
        self.read_local_reminders(|kernel, authority| {
            kernel.snooze_alert(authority, space_id, alert_id, until)
        })
    }

    fn read_local_reminders<T>(
        &self,
        read: impl FnOnce(
            &super::kernel::BackgroundKernel,
            &BackgroundWorkspaceAuthority<'_, H>,
        ) -> Result<T, RuntimeStoreAccessError>,
    ) -> Result<T, BackgroundDenial> {
        let _ticket = self.authority.enter_store_access().ok_or_else(|| {
            self.diagnostics.record_runtime_local_failure(
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_LOCAL_REMINDERS_STORE_GATE_CLOSED
                    .as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_LOCAL_REMINDERS_STORE_GATE_CLOSED,
                false,
            );
            BackgroundDenial::Locked
        })?;
        if self.authority.presentation_lock_pauses_background_work()
            || self.authority.state() == LocalRuntimeState::Locked
        {
            return Err({
                self.diagnostics.record_runtime_local_failure(
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_LOCAL_REMINDERS_LOCKED
                        .as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_LOCAL_REMINDERS_LOCKED,
                    false,
                );
                BackgroundDenial::Locked
            });
        }
        self.host.ensure_local_store_open().map_err(|error| {
            self.diagnostics.record_runtime_local_failure(
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_LOCAL_REMINDERS_STORE_OPEN_FAILED
                    .as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_LOCAL_REMINDERS_STORE_OPEN_FAILED,
                false,
            );
            self.diagnostics.record_runtime_local_failure(
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_LOCAL_REMINDERS_STORE_OPEN_FAILED
                    .as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        &error,
                    );
                    error.diagnostic_class()
                },
                false,
            );
            BackgroundDenial::Unavailable
        })?;
        let authority = self.background_workspace_authority()?;
        read(&self.background_kernel, &authority).map_err(|error| {
            self.diagnostics.record_runtime_local_failure(
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_LOCAL_REMINDERS_COLLECT_FAILED
                    .as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_LOCAL_REMINDERS_COLLECT_FAILED,
                false,
            );
            self.diagnostics.record_runtime_local_failure(
                crate::RuntimeDiagnosticErrorClass::NOTIFICATION_LOCAL_REMINDERS_COLLECT_FAILED
                    .as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        &error,
                    );
                    error.diagnostic_class()
                },
                false,
            );
            BackgroundDenial::Unavailable
        })
    }

    pub fn background_replace_space_reminder_intents(
        &self,
        space_id: &facets_sync::SpaceId,
        source_sequence: u64,
        source_accepted_epoch: u64,
        client_mutation_id: &str,
        intents: Vec<super::types::SpaceReminderIntent>,
    ) -> Result<(), RuntimeStoreAccessError> {
        let _ticket = self
            .authority
            .enter_store_access()
            .ok_or(RuntimeStoreAccessError::Store(
                facets_store::StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                },
            ))?;
        self.host.ensure_local_store_open()?;
        let authority = self.background_workspace_authority().map_err(|denial| {
            RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: denial.into(),
            }
        })?;
        let intents = intents
            .into_iter()
            .filter_map(|mut intent| {
                match super::reminder_recurrence::ExecutableReminderSchedule::from_capture(
                    &intent.remind_at,
                    intent.recurrence_json.as_deref(),
                ) {
                    Ok(schedule) => {
                        intent.recurrence_json = schedule.normalized_json();
                        Some(intent)
                    }
                    Err(error) => { self.diagnostics.record_runtime_local_failure("space-reminder-projection",crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                        self.diagnostics
                            .record_runtime_local_failure(
                                "space-reminder-projection",
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                crate::RuntimeDiagnosticErrorClass::REMINDER_SCHEDULE_INVALID,
                                false,
                            );
                        None
                    }
                }
            })
            .collect();
        self.background_kernel.reconcile_space_reminder_intents(
            &authority,
            space_id,
            source_sequence,
            source_accepted_epoch,
            client_mutation_id,
            intents,
        )?;
        self.background_kernel
            .enqueue_action(BackgroundPlatformAction::ReconcileReminders);
        Ok(())
    }

    fn background_workspace_authority(
        &self,
    ) -> Result<BackgroundWorkspaceAuthority<'_, H>, BackgroundDenial> {
        let runtime_state = self.authority.state();
        let account_binding = match self.authority.required_account_binding() {
            Ok(binding) => Some(binding),
            Err(RuntimeSyncStartError::AccountBindingRequired) => None,
            Err(error) => {
                return Err({
                    self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_WORKSPACE_AUTHORITY_ACCOUNT_BINDING_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_WORKSPACE_AUTHORITY_ACCOUNT_BINDING_FAILED, false);
                    self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_WORKSPACE_AUTHORITY_ACCOUNT_BINDING_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error.diagnostic_class(), false);
                    BackgroundDenial::AccountBindingUnavailable
                });
            }
        };
        let current_device_binding_id = match account_binding.as_ref() {
            None => None,
            Some(binding) => match self.host.background_provider_context() {
                Ok(context) => (binding.account_id == context.account_subject)
                    .then_some(context.device_binding_id),
                Err(error) => {
                    return Err({
                        self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_WORKSPACE_AUTHORITY_PROVIDER_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_WORKSPACE_AUTHORITY_PROVIDER_FAILED, false);
                        self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_WORKSPACE_AUTHORITY_PROVIDER_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error.security_failure_diagnostic_class(), false);
                        BackgroundDenial::ProviderUnavailable
                    });
                }
            },
        };
        Ok(BackgroundWorkspaceAuthority::new(
            runtime_state,
            account_binding,
            current_device_binding_id,
            self.host,
        ))
    }

    pub fn refresh_background_reminders(&self) -> Result<(), RuntimeStoreAccessError> {
        self.host.ensure_local_store_open()?;
        let authority = self.background_workspace_authority().map_err(|denial| {
            RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: denial.into(),
            }
        })?;
        self.background_kernel.refresh_reminders(&authority)
    }

    pub fn background_withdraw_all_reminders(&self) {
        self.background_kernel
            .enqueue_action(BackgroundPlatformAction::WithdrawAllReminders);
    }

    pub fn request_background_reminder_reconciliation(&self) {
        self.background_kernel
            .enqueue_action(BackgroundPlatformAction::ReconcileReminders);
    }

    pub fn resume_background_reminders_after_unlock(&self) -> Result<(), RuntimeStoreAccessError> {
        self.reconcile_background_reminder_timers(None)
    }

    pub fn reconcile_background_reminder_timers(
        &self,
        native_notification_ids: Option<&std::collections::BTreeSet<String>>,
    ) -> Result<(), RuntimeStoreAccessError> {
        if self.authority.state() == LocalRuntimeState::Locked
            || self.authority.presentation_lock_pauses_background_work()
        {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: LocalRuntimeState::Locked,
                reason: BackgroundDenial::Locked.into(),
            });
        }
        let _ticket = self
            .authority
            .enter_store_access()
            .ok_or(RuntimeStoreAccessError::Store(
                facets_store::StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                },
            ))?;
        self.host.ensure_local_store_open()?;
        let authority = self.background_workspace_authority().map_err(|denial| {
            RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: denial.into(),
            }
        })?;
        self.background_kernel
            .reconcile_reminder_timers(&authority, native_notification_ids)
    }

    pub fn background_enqueue_product_notification(
        &self,
        notification_id: String,
        space_id: Option<facets_sync::SpaceId>,
        route_path: Option<String>,
        notice: crate::Notice,
        bell: bool,
    ) -> Result<(), BackgroundDenial> {
        if self.authority.state() == LocalRuntimeState::Locked {
            return Err({
                self.diagnostics.record_runtime_local_failure(
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_PRODUCT_LOCKED
                        .as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_PRODUCT_LOCKED,
                    false,
                );
                BackgroundDenial::Locked
            });
        }
        let authority = self.background_workspace_authority()?;
        self.background_kernel.enqueue_product_notification(
            &authority,
            notification_id,
            space_id,
            route_path,
            notice,
            bell,
        )
    }

    pub fn background_enqueue_membership_retry_notification(
        &self,
        notification_id: String,
        space_id: facets_sync::SpaceId,
        route_path: String,
        action: String,
        action_id: String,
    ) -> Result<(), BackgroundDenial> {
        if self.authority.state() == LocalRuntimeState::Locked {
            return Err({
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_MEMBERSHIP_RETRY_LOCKED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_MEMBERSHIP_RETRY_LOCKED, false);
                BackgroundDenial::Locked
            });
        }
        let authority = self.background_workspace_authority()?;
        self.background_kernel.enqueue_product_notification(
            &authority,
            notification_id,
            Some(space_id),
            Some(route_path),
            crate::Notice::Member(crate::MemberNotice::ChangeNotApplied { action, action_id }),
            true,
        )
    }

    pub fn background_enqueue_membership_removal_stuck_notification(
        &self,
        space_id: facets_sync::SpaceId,
        removal_job_id: &str,
    ) -> Result<(), BackgroundDenial> {
        if self.authority.state() == LocalRuntimeState::Locked {
            return Err({
                self.diagnostics.record_runtime_local_failure(
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_REMOVAL_STUCK_LOCKED
                        .as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_REMOVAL_STUCK_LOCKED,
                    false,
                );
                BackgroundDenial::Locked
            });
        }
        let authority = self.background_workspace_authority()?;
        let notification_id = format!("membership-removal-stuck:{removal_job_id}");
        if self
            .background_kernel
            .background_notification_record_exists(&notification_id)?
        {
            return Ok(());
        }
        self.background_kernel.enqueue_product_notification(
            &authority,
            notification_id,
            Some(space_id.clone()),
            Some(format!("/spaces/{space_id}/overview")),
            crate::Notice::Member(crate::MemberNotice::RemovalStuck),
            true,
        )
    }

    pub fn background_enqueue_invite_not_sent_notification(
        &self,
        space_id: &facets_sync::SpaceId,
        invite_id: &str,
        recipient_email: Option<&str>,
    ) -> Result<(), BackgroundDenial> {
        if self.authority.state() == LocalRuntimeState::Locked {
            return Err({
                self.diagnostics.record_runtime_local_failure(
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_PRODUCT_LOCKED
                        .as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_PRODUCT_LOCKED,
                    false,
                );
                BackgroundDenial::Locked
            });
        }
        let authority = self.background_workspace_authority()?;
        let notification_id = format!("space-invite-not-sent:{invite_id}");
        if self
            .background_kernel
            .background_notification_record_exists(&notification_id)?
        {
            return Ok(());
        }
        self.background_kernel.enqueue_product_notification(
            &authority,
            notification_id,
            Some(space_id.clone()),
            Some(format!("/spaces/{space_id}/overview")),
            crate::Notice::Invite(crate::InviteNotice::NotSent {
                recipient: recipient_email.map(str::to_string),
            }),
            true,
        )
    }

    pub fn background_enqueue_linked_file_deleted_notification(
        &self,
        space_id: facets_sync::SpaceId,
        file_id: &str,
        document_id: &str,
        document_title: &str,
        deleted_by: Option<&str>,
    ) -> Result<(), BackgroundDenial> {
        if self.authority.state() == LocalRuntimeState::Locked {
            return Err({
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_LINKED_FILE_DELETED_LOCKED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_LINKED_FILE_DELETED_LOCKED, false);
                BackgroundDenial::Locked
            });
        }
        let authority = self.background_workspace_authority()?;
        self.background_kernel.enqueue_product_notification(
            &authority,
            format!("file-deleted-before-attach:{file_id}:{document_id}"),
            Some(space_id),
            Some("/home".to_string()),
            crate::Notice::FileDeleted {
                document: document_title.to_string(),
                by: deleted_by.map(str::to_string),
            },
            true,
        )
    }

    pub fn background_enqueue_conflicting_carrier_notification(
        &self,
        space_id: facets_sync::SpaceId,
        details: ConflictingCarrierNotificationDetails,
    ) -> Result<(), BackgroundDenial> {
        if self.authority.state() == LocalRuntimeState::Locked {
            return Err({
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_CONFLICTING_CARRIER_LOCKED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_CONFLICTING_CARRIER_LOCKED, false);
                BackgroundDenial::Locked
            });
        }
        let authority = self.background_workspace_authority()?;
        if details.author_device_id.trim().is_empty() {
            return Err({
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_CONFLICTING_CARRIER_AUTHOR_DEVICE_MISSING.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_CONFLICTING_CARRIER_AUTHOR_DEVICE_MISSING, false);
                BackgroundDenial::Unavailable
            });
        }
        let notification_id = format!(
            "sync-conflicting-carrier:{}",
            facets_crypto::conflicting_carrier_notification_key_sha256_hex(
                space_id.as_ref(),
                &details.author_device_id,
                details.epoch,
                details.lane_sequence,
            )
        );
        self.background_kernel.enqueue_product_notification(
            &authority,
            notification_id,
            Some(space_id),
            Some("/home".to_string()),
            crate::Notice::SyncConflict,
            true,
        )
    }

    pub fn background_enqueue_teammate_activity_notification(
        &self,
        space_id: facets_sync::SpaceId,
        source_project_id: Option<String>,
        activity: crate::Activity,
    ) -> Result<(), BackgroundDenial> {
        if self.authority.state() == LocalRuntimeState::Locked {
            return Err({
                let class = crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_PRODUCT_LOCKED;
                self.diagnostics.record_runtime_local_failure(
                    class.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    class,
                    false,
                );
                BackgroundDenial::Locked
            });
        }
        let authority = self.background_workspace_authority()?;
        let verb = if activity.assigned_you {
            "assigned"
        } else {
            "added"
        };
        self.background_kernel.enqueue_product_notification(
            &authority,
            activity
                .item
                .activity_id(verb, &space_id, &activity.item_id),
            Some(space_id.clone()),
            Some(
                activity
                    .item
                    .route(&space_id, source_project_id.as_deref(), &activity.item_id),
            ),
            crate::Notice::Activity(activity),
            true,
        )
    }

    pub fn background_enqueue_account_recovery_notification(
        &self,
        notification_id: String,
    ) -> Result<(), BackgroundDenial> {
        if self.authority.state() == LocalRuntimeState::Locked {
            return Err({
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_ACCOUNT_RECOVERY_LOCKED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_ENQUEUE_ACCOUNT_RECOVERY_LOCKED, false);
                BackgroundDenial::Locked
            });
        }
        let authority = self.background_workspace_authority()?;
        self.background_kernel.enqueue_product_notification(
            &authority,
            notification_id,
            None,
            Some("/home".to_string()),
            crate::Notice::AccountRecovered,
            true,
        )
    }

    pub fn background_notification_delivered(
        &self,
        notification_id: &str,
    ) -> Result<(), BackgroundDenial> {
        self.background_notification_delivered_for_presentation(
            notification_id,
            BackgroundNotificationPresentation::Full,
        )
    }

    pub fn background_notification_delivered_for_presentation(
        &self,
        notification_id: &str,
        presentation: BackgroundNotificationPresentation,
    ) -> Result<(), BackgroundDenial> {
        self.background_notification_delivered_at(
            notification_id,
            presentation,
            facets_clock_entropy::positive_unix_time_ms_result().map_err(|error| { let cause = match error { facets_clock_entropy::PositiveUnixTimeError::BeforeUnixEpoch => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_DELIVERY_CLOCK_BEFORE_UNIX_EPOCH,facets_clock_entropy::PositiveUnixTimeError::NumericRange => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_DELIVERY_CLOCK_NUMERIC_RANGE,facets_clock_entropy::PositiveUnixTimeError::NotPositive => crate::RuntimeDiagnosticErrorClass::NOTIFICATION_DELIVERY_CLOCK_NOT_POSITIVE, }; self.diagnostics.record_runtime_local_failure(cause.as_str(),crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,cause,false); BackgroundDenial::Unavailable })?,
        )
    }

    pub fn background_notification_delivered_at(
        &self,
        notification_id: &str,
        presentation: BackgroundNotificationPresentation,
        delivered_at_unix_ms: u64,
    ) -> Result<(), BackgroundDenial> {
        if delivered_at_unix_ms == 0 {
            return Err({
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_DELIVERY_RECEIPT_ZERO_DELIVERY_TIME.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_DELIVERY_RECEIPT_ZERO_DELIVERY_TIME, false);
                BackgroundDenial::Unavailable
            });
        }
        let Some(_store_ticket) = self.authority.enter_store_access() else {
            return Ok(());
        };
        if self.authority.state() == LocalRuntimeState::Locked {
            return Ok(());
        }
        let authority = self.background_workspace_authority()?;
        self.background_kernel
            .notification_delivered_for_presentation(
                &authority,
                notification_id,
                presentation,
                delivered_at_unix_ms,
            )?;
        self.advance_consumed_reminders(&authority);
        Ok(())
    }

    pub fn background_reminder_delivery_request(
        &self,
        notification_id: &str,
        title: &str,
        clock: &crate::AlertClock,
    ) -> Result<Option<BackgroundReminderDeliveryRequest>, BackgroundDenial> {
        let Some(_store_ticket) = self.authority.enter_store_access() else {
            return Err({
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_READINESS_STORE_GATE_CLOSED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_READINESS_STORE_GATE_CLOSED, false);
                BackgroundDenial::Locked
            });
        };
        if self.authority.state() == LocalRuntimeState::Locked {
            return Err({
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_READINESS_RUNTIME_LOCKED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_READINESS_RUNTIME_LOCKED, false);
                BackgroundDenial::Locked
            });
        }
        let authority = self.background_workspace_authority()?;
        self.background_kernel
            .reminder_delivery_request(&authority, notification_id, title, clock)
    }

    pub fn background_install_pending_notification_withdrawal(
        &self,
        withdraw: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) {
        self.host.install_pending_notification_withdrawal(withdraw);
    }

    pub fn background_hand_off_reminder<R>(
        &self,
        notification_id: &str,
        title: &str,
        clock: &crate::AlertClock,
        authorize: impl FnOnce() -> BackgroundNotificationAuthorization,
        hand_off: impl FnOnce(&NativeHostHandoffLease<'_>, &BackgroundReminderDeliveryRequest) -> R,
    ) -> BackgroundNotificationHandoff<(BackgroundReminderDeliveryRequest, R)> {
        let Some(handoff) = self.host.host_handoff() else {
            return {
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_LEASE_UNAVAILABLE.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_LEASE_UNAVAILABLE, false);
                BackgroundNotificationHandoff::Refused
            };
        };
        match self.background_reminder_delivery_request(notification_id, title, clock) {
            Ok(Some(_)) => {}
            Ok(None) => return BackgroundNotificationHandoff::Obsolete,
            Err(error) => {
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_BEFORE_AUTHORIZATION_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_BEFORE_AUTHORIZATION_FAILED, false);
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_BEFORE_AUTHORIZATION_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error.diagnostic_class(), false);
                return BackgroundNotificationHandoff::Refused;
            }
        }
        match authorize() {
            BackgroundNotificationAuthorization::Granted => {}
            BackgroundNotificationAuthorization::Denied => {
                return {
                    self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_AUTHORIZATION_DENIED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_AUTHORIZATION_DENIED, false);
                    BackgroundNotificationHandoff::AuthorizationDenied
                }
            }
            BackgroundNotificationAuthorization::Unavailable => {
                return {
                    self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_AUTHORIZATION_UNAVAILABLE.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_AUTHORIZATION_UNAVAILABLE, false);
                    BackgroundNotificationHandoff::ProviderUnavailable
                }
            }
        }
        let delivery = match self.background_reminder_delivery_request(
            notification_id,
            title,
            clock,
        ) {
            Ok(Some(delivery)) => delivery,
            Ok(None) => return BackgroundNotificationHandoff::Obsolete,
            Err(error) => {
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_AFTER_AUTHORIZATION_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_AFTER_AUTHORIZATION_FAILED, false);
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_AFTER_AUTHORIZATION_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error.diagnostic_class(), false);
                return BackgroundNotificationHandoff::Refused;
            }
        };
        if !handoff.still_live() {
            return {
                self.diagnostics.record_runtime_local_failure(
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_LEASE_CLOSED
                        .as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_REMINDER_HANDOFF_LEASE_CLOSED,
                    false,
                );
                BackgroundNotificationHandoff::Refused
            };
        }
        let handed_off = hand_off(&handoff, &delivery);
        BackgroundNotificationHandoff::HandedOff((delivery, handed_off))
    }

    pub fn background_hand_off_notification<R>(
        &self,
        notification_id: &str,
        authorize: impl FnOnce() -> BackgroundNotificationAuthorization,
        hand_off: impl FnOnce(&NativeHostHandoffLease<'_>) -> R,
    ) -> BackgroundNotificationHandoff<R> {
        let Some(handoff) = self.host.host_handoff() else {
            return {
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_LEASE_UNAVAILABLE.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_LEASE_UNAVAILABLE, false);
                BackgroundNotificationHandoff::Refused
            };
        };
        match self.background_product_notification_ready(notification_id) {
            Ok(true) => {}
            Ok(false) => return BackgroundNotificationHandoff::Obsolete,
            Err(error) => {
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_BEFORE_AUTHORIZATION_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_BEFORE_AUTHORIZATION_FAILED, false);
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_BEFORE_AUTHORIZATION_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error.diagnostic_class(), false);
                return BackgroundNotificationHandoff::Refused;
            }
        }
        match authorize() {
            BackgroundNotificationAuthorization::Granted => {}
            BackgroundNotificationAuthorization::Denied => {
                return {
                    self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_AUTHORIZATION_DENIED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_AUTHORIZATION_DENIED, false);
                    BackgroundNotificationHandoff::AuthorizationDenied
                }
            }
            BackgroundNotificationAuthorization::Unavailable => {
                return {
                    self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_AUTHORIZATION_UNAVAILABLE.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_AUTHORIZATION_UNAVAILABLE, false);
                    BackgroundNotificationHandoff::ProviderUnavailable
                }
            }
        }
        match self.background_product_notification_ready(notification_id) {
            Ok(true) => {}
            Ok(false) => return BackgroundNotificationHandoff::Obsolete,
            Err(error) => {
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_AFTER_AUTHORIZATION_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_AFTER_AUTHORIZATION_FAILED, false);
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_AFTER_AUTHORIZATION_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error.diagnostic_class(), false);
                return BackgroundNotificationHandoff::Refused;
            }
        }
        if !handoff.still_live() {
            return {
                self.diagnostics.record_runtime_local_failure(
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_LEASE_CLOSED
                        .as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_HANDOFF_LEASE_CLOSED,
                    false,
                );
                BackgroundNotificationHandoff::Refused
            };
        }
        BackgroundNotificationHandoff::HandedOff(hand_off(&handoff))
    }

    fn background_product_notification_ready(
        &self,
        notification_id: &str,
    ) -> Result<bool, BackgroundDenial> {
        let _ticket = self
            .authority
            .enter_store_access()
            .ok_or_else(|| { self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_READINESS_STORE_GATE_CLOSED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PRODUCT_READINESS_STORE_GATE_CLOSED, false); BackgroundDenial::Locked })?;
        self.require_live_host_authority()?;
        let authority = self.background_workspace_authority()?;
        self.background_kernel
            .product_notification_ready(&authority, notification_id)
    }

    pub fn host_authority_live(&self) -> bool {
        self.require_live_host_authority().is_ok()
    }

    pub fn require_live_host_authority(&self) -> Result<(), BackgroundDenial> {
        if self.authority.presentation_locked() {
            return Err({
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_PRESENTATION_LOCKED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_PRESENTATION_LOCKED, false);
                BackgroundDenial::Locked
            });
        }
        match self.authority.state() {
            LocalRuntimeState::Locked => {
                return Err({
                    self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_RUNTIME_LOCKED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_RUNTIME_LOCKED, false);
                    BackgroundDenial::Locked
                })
            }
            LocalRuntimeState::Error => {
                return Err({
                    self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_RUNTIME_ERROR.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_RUNTIME_ERROR, false);
                    BackgroundDenial::Unavailable
                })
            }
            _ => {}
        }
        let binding = self
            .authority
            .required_account_binding()
            .map_err(|error| {  self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_ACCOUNT_BINDING_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_ACCOUNT_BINDING_FAILED, false);self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_ACCOUNT_BINDING_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error.diagnostic_class(), false); BackgroundDenial::AccountBindingUnavailable })?;
        match self.host.background_provider_context() {
            Ok(context) if context.account_subject == binding.account_id => Ok(()),
            Ok(_) => Err({
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_PROVIDER_ACCOUNT_MISMATCH.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_PROVIDER_ACCOUNT_MISMATCH, false);
                BackgroundDenial::Unavailable
            }),
            Err(error) => Err({
                self.diagnostics.record_runtime_local_failure(
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_PROVIDER_FAILED
                        .as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_PROVIDER_FAILED,
                    false,
                );
                self.diagnostics.record_runtime_local_failure(
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_HOST_AUTHORITY_PROVIDER_FAILED
                        .as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error.security_failure_diagnostic_class(),
                    false,
                );
                BackgroundDenial::ProviderUnavailable
            }),
        }
    }

    pub fn background_notification_provider_denied(
        &self,
        notification_id: &str,
    ) -> Result<(), BackgroundDenial> {
        let Some(_store_ticket) = self.authority.enter_store_access() else {
            return Ok(());
        };
        if self.authority.state() == LocalRuntimeState::Locked {
            return Ok(());
        }
        self.background_kernel
            .notification_provider_denied(notification_id)
    }

    pub fn background_notification_dismissed(
        &self,
        notification_id: &str,
    ) -> Result<(), BackgroundDenial> {
        let Some(_store_ticket) = self.authority.enter_store_access() else {
            return Ok(());
        };
        if self.authority.state() == LocalRuntimeState::Locked {
            return Ok(());
        }
        let authority = self.background_workspace_authority()?;
        self.background_kernel
            .notification_dismissed(notification_id)?;
        self.advance_consumed_reminders(&authority);
        Ok(())
    }

    pub fn background_notification_clicked(
        &self,
        notification_id: &str,
    ) -> Result<BackgroundNotificationRoute, BackgroundDenial> {
        let Some(_store_ticket) = self.authority.enter_store_access() else {
            return Err({
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_REQUEST_STORE_GATE_CLOSED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_REQUEST_STORE_GATE_CLOSED, false);
                BackgroundDenial::Locked
            });
        };
        if self.authority.state() == LocalRuntimeState::Locked {
            return Err({
                self.diagnostics.record_runtime_local_failure(
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_REQUEST_RUNTIME_LOCKED
                        .as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_CLICK_REQUEST_RUNTIME_LOCKED,
                    false,
                );
                BackgroundDenial::Locked
            });
        }
        let authority = self.background_workspace_authority()?;
        let route = self
            .background_kernel
            .notification_clicked(&authority, notification_id)?;
        self.advance_consumed_reminders(&authority);
        Ok(route)
    }

    fn advance_consumed_reminders(&self, authority: &BackgroundWorkspaceAuthority<'_, H>) {
        if let Err(error) = self
            .background_kernel
            .resume_reminders_after_unlock(authority)
        {
            self.background_kernel
                .enqueue_action(BackgroundPlatformAction::ReconcileReminders);
            self.diagnostics.record_runtime_local_failure(
                "consumed-reminder-advancement",
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::diagnostics::runtime_sync_access_error_class(&error),
                true,
            );
        }
    }

    pub fn reconcile_background_restart_state(&self) -> Result<(), BackgroundDenial> {
        if self.authority.state() == LocalRuntimeState::Locked {
            return Ok(());
        }
        self.background_kernel.reconcile_restart_state()
    }

    pub fn background_kernel_status(&self) -> Result<BackgroundKernelStatus, BackgroundDenial> {
        let state = self.authority.state();
        let inputs =
            self.background_runtime_authority_live(state)
                .and_then(|runtime_authority_live| {
                    let selection = self
                        .authority
                        .lock_runtime_selection()
                        .map_err(|error| { drop(error); self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_KERNEL_STATUS_SELECTION_POISONED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_KERNEL_STATUS_SELECTION_POISONED, false); BackgroundDenial::Unavailable })?;
                    let sync_ready = selection
                        .runtime_material()
                        .is_some()
                        || selection
                            .space_runtime_projections()
                            .values()
                            .any(|projection| {
                                projection
                                    .runtime_material()
                                    .is_some()
                            });
                    Ok((runtime_authority_live, sync_ready))
                });
        match inputs {
            Ok((runtime_authority_live, sync_ready)) => Ok(self
                .background_kernel
                .status(runtime_authority_live, sync_ready)),
            Err(denial) => {
                self.diagnostics.record_runtime_local_failure(
                    "background-kernel-status",
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    denial.diagnostic_class(),
                    false,
                );
                Err(denial)
            }
        }
    }

    pub fn background_attach_window(&self, window_id: &str) {
        self.background_kernel.attach_window(window_id);
    }

    pub fn background_detach_window(&self, window_id: &str) {
        self.background_kernel.detach_window(window_id);
    }

    pub fn background_note_notifications_blocked(&self, blocked: bool) -> bool {
        self.background_kernel.set_notifications_blocked(blocked)
    }

    pub fn occurrences_between(
        &self,
        start: &str,
        recurrence_json: Option<&str>,
        from: chrono::DateTime<chrono::Utc>,
        to: chrono::DateTime<chrono::Utc>,
    ) -> Result<Vec<chrono::DateTime<chrono::Utc>>, facets_store::StoreError> {
        super::reminder_recurrence::occurrences_between(start, recurrence_json, from, to)
    }

    pub fn schedule_instant(
        &self,
        text: &str,
    ) -> Result<chrono::DateTime<chrono::Utc>, facets_store::StoreError> {
        super::reminder_recurrence::instant(text)
    }

    pub fn schedule_date(&self, text: &str) -> Result<chrono::NaiveDate, facets_store::StoreError> {
        super::reminder_recurrence::schedule_date(text)
    }

    pub fn dates_between(
        &self,
        start: chrono::NaiveDate,
        recurrence_json: &str,
        from: chrono::NaiveDate,
        to: chrono::NaiveDate,
    ) -> Result<Vec<chrono::NaiveDate>, facets_store::StoreError> {
        super::reminder_recurrence::dates_between(start, recurrence_json, from, to)
    }

    pub fn next_task_due(
        &self,
        due: &str,
        recurrence_json: &str,
        after: &str,
    ) -> Result<Option<(String, u32)>, facets_store::StoreError> {
        super::reminder_recurrence::next_task_due(due, recurrence_json, after)
    }

    pub fn background_take_reminders_changed(&self) -> bool {
        self.background_kernel.take_reconcile_reminders()
    }

    pub fn background_take_pending_actions(&self) -> Vec<BackgroundPlatformAction> {
        match self.authority.state() {
            LocalRuntimeState::Locked => {
                return self.background_kernel.take_pending_actions_while_locked();
            }
            LocalRuntimeState::Error => {
                return self.background_kernel.take_pending_actions_without_store();
            }
            _ => {}
        }
        self.background_kernel.take_pending_actions()
    }

    pub fn background_runtime_authority_live(
        &self,
        state: LocalRuntimeState,
    ) -> Result<bool, BackgroundDenial> {
        if matches!(state, LocalRuntimeState::Locked | LocalRuntimeState::Error) {
            return Ok(false);
        }
        let binding = match self.authority.required_account_binding() {
            Ok(binding) => binding,
            Err(RuntimeSyncStartError::AccountBindingRequired) => return Ok(false),
            Err(error) => {
                return Err({
                    self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_RUNTIME_AUTHORITY_ACCOUNT_BINDING_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_RUNTIME_AUTHORITY_ACCOUNT_BINDING_FAILED, false);
                    self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_RUNTIME_AUTHORITY_ACCOUNT_BINDING_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error.diagnostic_class(), false);
                    BackgroundDenial::AccountBindingUnavailable
                });
            }
        };
        match self.host.background_provider_context() {
            Ok(context) => Ok(binding.account_id == context.account_subject),
            Err(error) => {
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_RUNTIME_AUTHORITY_PROVIDER_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_RUNTIME_AUTHORITY_PROVIDER_FAILED, false);
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_RUNTIME_AUTHORITY_PROVIDER_FAILED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error.security_failure_diagnostic_class(), false);
                Err(self.lock_after_background_provider_loss())
            }
        }
    }

    fn lock_after_background_provider_loss(&self) -> BackgroundDenial {
        let state = match self.authority.lock_state() {
            Ok(state) => state,
            Err(error) => {
                drop(error);
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PROVIDER_LOSS_AUTHORITY_STATE_POISONED.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NOTIFICATION_PROVIDER_LOSS_AUTHORITY_STATE_POISONED, false);
                return BackgroundDenial::Unavailable;
            }
        };
        match state.provider_available_or_lock_state(self.host) {
            Ok(state) => drop(state),
            Err((_closed_state, _teardown_reason)) => {}
        }
        BackgroundDenial::ProviderUnavailable
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn background_note_scheduler_flags(
        &self,
        reminder_scheduler_active: bool,
        notification_router_active: bool,
    ) {
        self.background_kernel
            .note_scheduler_flags(reminder_scheduler_active, notification_router_active);
    }

    pub fn background_take_home_read_model_dirty(&self) -> bool {
        self.background_kernel.take_home_read_model_dirty()
    }

    pub fn background_note_space_local_work_retracted(&self, space_id: facets_sync::SpaceId) {
        self.background_kernel
            .note_space_local_work_retracted(space_id);
    }

    pub fn background_take_retracted_space_ids(&self) -> Vec<facets_sync::SpaceId> {
        let spaces = self.background_kernel.take_retracted_space_ids();
        if !spaces.is_empty() {
            if let Err(error) = self.refresh_background_reminders() {
                self.diagnostics.record_runtime_local_failure(
                    "retracted-reminder-projection",
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::diagnostics::runtime_sync_access_error_class(&error),
                    true,
                );
            }
        }
        spaces
    }
}
