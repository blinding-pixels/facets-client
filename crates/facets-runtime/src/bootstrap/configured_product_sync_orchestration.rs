use facets_sync::{
    run_blocking_in_place, DrainError, HttpRelayClient, HttpRelayClientFactory, RelayClientError,
    ReplayApplyError,
};

use crate::sync::product_sync_progress::DetachedSyncWork;
use crate::{
    cloud_session::RuntimeCloudRelayConfig, sync::configured_relay_sync::ConfiguredRelaySyncError,
    CloudSessionFencedTransport, FacetsRuntime, RuntimeSyncCycleError,
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeProductSyncPassReport {
    pub configured_transport_unavailable: bool,
    pub follow_up_scheduled: bool,
    pub continue_now: bool,
    pub work_progressed: bool,
    pub found_work: Vec<&'static str>,
}

pub trait ProductSyncRuntimeHandle: Clone + Send + Sync + 'static {
    fn product_sync_runtime(&self) -> &FacetsRuntime;
}

impl ProductSyncRuntimeHandle for std::sync::Arc<FacetsRuntime> {
    fn product_sync_runtime(&self) -> &FacetsRuntime {
        self
    }
}

struct ConfiguredSyncProgressTransportProvider<'a> {
    runtime: &'a FacetsRuntime,
    availability: std::sync::Arc<ConfiguredSyncProgressTransportAvailability>,
}

struct ConfiguredSpaceReconcileSpawner<R> {
    runtime: R,
    availability: std::sync::Arc<ConfiguredSyncProgressTransportAvailability>,
    wake_sync: crate::sync::product_sync_progress::ProductSyncWake,
}

impl<R: ProductSyncRuntimeHandle> crate::sync::product_sync_progress::SpaceReconcileSpawner
    for ConfiguredSpaceReconcileSpawner<R>
{
    fn spawn_space_reconcile(
        &self,
        space: crate::sync::product_sync_progress::SpaceToReconcile,
        now_unix_ms: u64,
        pass_deadline: tokio::time::Instant,
    ) -> crate::sync::product_sync_progress::DetachedSyncTask<
        crate::sync::product_sync_progress::SpaceReconcileReport,
    > {
        let runtime = self.runtime.clone();
        let availability = std::sync::Arc::clone(&self.availability);
        let wake_sync = std::sync::Arc::clone(&self.wake_sync);
        let wake_lane = (
            space.membership.scope_id.clone(),
            space.membership.stream_id.clone(),
        );
        let completion = crate::sync::product_sync_progress::DetachedSyncCompletion::new();
        let finished = completion.clone();
        let task = facets_sync::launch(
            crate::LocalBridgeDispatchAuthority::capture_current_future(async move {
                let this = runtime.product_sync_runtime();
                let provider = ConfiguredSyncProgressTransportProvider {
                    runtime: this,
                    availability,
                };
                let report = crate::sync::product_sync_progress::SyncProgressCoordinator::new(
                    this.courier_service(),
                )
                .reconcile_space_within_scoped_bound(space, now_unix_ms, &provider, pass_deadline)
                .await;
                if finished.detached_sync_work_finished_wakes_sync() {
                    wake_sync(Some(wake_lane));
                }
                report
            }),
        );
        crate::sync::product_sync_progress::DetachedSyncTask { task, completion }
    }
}

enum ConfiguredSyncProgressTransportAvailability {
    Available {
        configured: Box<RuntimeCloudRelayConfig>,
        relay_client_factory: HttpRelayClientFactory,
    },
    Unavailable(crate::sync::product_sync_progress::SyncProgressExecutorHandoff),
}

impl ConfiguredSyncProgressTransportProvider<'_> {
    fn available(
        &self,
    ) -> Result<
        (&RuntimeCloudRelayConfig, &HttpRelayClientFactory),
        crate::sync::product_sync_progress::SyncProgressExecutorHandoff,
    > {
        match &*self.availability {
            ConfiguredSyncProgressTransportAvailability::Available {
                configured,
                relay_client_factory,
            } => Ok((configured, relay_client_factory)),
            ConfiguredSyncProgressTransportAvailability::Unavailable(handoff) => {
                Err(handoff.clone())
            }
        }
    }

    fn configured_transport_error_to_sync_progress_handoff(
        &self,
        configured: &RuntimeCloudRelayConfig,
        error: ConfiguredRelaySyncError,
    ) -> crate::sync::product_sync_progress::SyncProgressExecutorHandoff {
        self.runtime
            .clear_cloud_session_if_auth_rejected(Some(&error), &configured.cloud_session_fence);
        error.into_configured_sync_progress_handoff(&self.runtime.courier_service())
    }
}

impl<'a> crate::sync::product_sync_progress::SyncProgressTransportProvider
    for ConfiguredSyncProgressTransportProvider<'a>
{
    type ProductTransport = CloudSessionFencedTransport<'a, HttpRelayClient>;
    type InviteTransport =
        crate::CloudSessionFencedSyncTransport<crate::HttpInvitePackageRelayClient>;

    fn product_transport(
        &self,
    ) -> Result<
        crate::sync::product_sync_progress::SyncProgressProductTransport<Self::ProductTransport>,
        crate::sync::product_sync_progress::SyncProgressExecutorHandoff,
    > {
        let (configured, relay_client_factory) = self.available()?;
        let relay_client = relay_client_factory.client();
        Ok(
            crate::sync::product_sync_progress::SyncProgressProductTransport {
                transport: CloudSessionFencedTransport::new(
                    &self.runtime.cloud_session_authority,
                    configured.cloud_session_fence.clone(),
                    relay_client,
                ),
                cloud_session_fence: Some(configured.cloud_session_fence.clone()),
            },
        )
    }

    fn sessionless_control_transport(
        &self,
    ) -> Result<Option<HttpRelayClient>, facets_sync::RelayClientError> {
        let Some(config) =
            crate::runtime_capabilities::RuntimeRelayAccess::configured_sessionless_relay_config(
                self.runtime,
            )?
        else {
            return Ok(None);
        };
        self.runtime
            .sync
            .configured_relay_http_client_factory(config)
            .map(|factory| Some(factory.client()))
    }

    fn invite_transport(
        &self,
        timeout: std::time::Duration,
    ) -> Result<
        crate::sync::product_sync_progress::SyncProgressInviteTransport<Self::InviteTransport>,
        crate::sync::product_sync_progress::SyncProgressExecutorHandoff,
    > {
        let (configured, _) = self.available()?;
        let mut relay_config = configured.relay_config.clone();
        relay_config.timeout = relay_config.timeout.min(timeout);
        let relay = self
            .runtime
            .sync
            .configured_invite_relay_http_client(
                relay_config,
                crate::bootstrap::invite_relay_jwks_fetch(),
                std::sync::Arc::clone(&self.runtime.diagnostics),
            )
            .map_err(ConfiguredRelaySyncError::RelayConfig)
            .map_err(|error| {
                self.configured_transport_error_to_sync_progress_handoff(configured, error)
            })?;
        Ok(
            crate::sync::product_sync_progress::SyncProgressInviteTransport {
                transport: crate::CloudSessionFencedSyncTransport::new(
                    std::sync::Arc::clone(&self.runtime.cloud_session_authority),
                    configured.cloud_session_fence.clone(),
                    relay,
                ),
                cloud_session_fence: Some(configured.cloud_session_fence.clone()),
            },
        )
    }
}

enum AccountSyncThisPass {
    Finished(crate::sync::product_sync_progress::AccountSyncWorkOutcome),
    StillRunning,
    Started,
}

fn pass_found_work(
    progress: &crate::sync::product_sync_progress::SyncProgressPassReport,
    account_sync: &Option<crate::sync::product_sync_progress::AccountSyncWorkOutcome>,
    invite_obligations: facets_runtime_foundation::AccountInviteObligationsReport,
) -> Vec<&'static str> {
    let mut found = std::collections::BTreeSet::new();
    for space in &progress.spaces {
        for step in &space.progressed_steps {
            found.insert(step.label());
        }
        if space.lanes.iter().any(|lane| {
            lane.cycle
                .as_ref()
                .is_ok_and(|cycle| cycle.replay.appended > 0)
        }) {
            found.insert("lane-records");
        }
    }
    if account_sync.as_ref().is_some_and(|outcome| {
        outcome.steps.iter().any(|step| {
            matches!(
                step,
                facets_runtime_foundation::SpaceSyncStep::Progressed { .. }
            )
        })
    }) {
        found.insert("account-steps");
    }
    if invite_obligations.durable_work_created {
        found.insert("account-inbox");
    }
    found.into_iter().collect()
}

fn account_sync_work_plan_for_pass(
    runtime: &FacetsRuntime,
    scope_selection: &crate::ConfiguredSyncProgressScopeSelection,
    now_unix_ms: u64,
) -> crate::sync::product_sync_progress::AccountSyncWorkPlan {
    let courier = runtime.courier_service();
    crate::sync::product_sync_progress::AccountSyncWorkPlan {
        run_account_invite_obligations: courier
            .account_check_due(facets_store::AccountCheck::InviteInbox, now_unix_ms),
        run_member_return: courier
            .account_check_due(facets_store::AccountCheck::MemberReturn, now_unix_ms),
        run_recovery_notices: courier
            .account_check_due(facets_store::AccountCheck::RecoveryNotices, now_unix_ms),
        run_member_profiles: courier
            .account_check_due(facets_store::AccountCheck::MemberProfiles, now_unix_ms),
        run_cloud_backups: courier
            .account_check_due(facets_store::AccountCheck::CloudBackups, now_unix_ms),
        run_pending_join: match runtime
            .invites()
            .recipient_claimed_invite_join_attention_unix_ms(now_unix_ms)
        {
            Ok(Some(deadline)) => deadline <= now_unix_ms,
            Ok(None) => false,
            Err(error) => {
                runtime.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_PRODUCT_JOIN_ATTENTION_LOAD,
                    error,
                    false,
                );
                true
            }
        },
        run_global_invite_uploads: scope_selection.selects_global_invite_package_uploads(),
    }
}

fn spawn_account_sync_work<R: ProductSyncRuntimeHandle>(
    runtime: R,
    availability: std::sync::Arc<ConfiguredSyncProgressTransportAvailability>,
    wake_sync: crate::sync::product_sync_progress::ProductSyncWake,
    plan: crate::sync::product_sync_progress::AccountSyncWorkPlan,
    now_unix_ms: u64,
) -> crate::sync::product_sync_progress::DetachedSyncTask<
    crate::sync::product_sync_progress::AccountSyncWorkOutcome,
> {
    let completion = crate::sync::product_sync_progress::DetachedSyncCompletion::new();
    let finished = completion.clone();
    let task = facets_sync::launch(crate::LocalBridgeDispatchAuthority::capture_current_future(
        async move {
            let this = runtime.product_sync_runtime();
            let outcome = facets_clock_entropy::timeout(
                crate::SCOPED_SYNC_TIMEOUT,
                run_account_sync_work(this, availability, plan, now_unix_ms),
            )
            .await
            .unwrap_or_else(|_| {
                this.record_product_sync_retrying("sync-pass-timeout");
                Default::default()
            });
            if finished.detached_sync_work_finished_wakes_sync() {
                wake_sync(None);
            }
            outcome
        },
    ));
    crate::sync::product_sync_progress::DetachedSyncTask { task, completion }
}

async fn run_account_sync_work(
    this: &FacetsRuntime,
    availability: std::sync::Arc<ConfiguredSyncProgressTransportAvailability>,
    plan: crate::sync::product_sync_progress::AccountSyncWorkPlan,
    now_unix_ms: u64,
) -> crate::sync::product_sync_progress::AccountSyncWorkOutcome {
    {
        if plan.run_pending_join && plan.run_account_invite_obligations.is_none() {
            run_blocking_in_place(|| {
                let invites = this.invites();
                let discovery = invites
                    .discover_delivered_space_invites_from_configured_relay_for_verified_claim_handles();
                if let Some(reason) =
                    invites.account_invite_discovery_unavailable_reason(&discovery)
                {
                    this.record_product_sync_waiting_for_relay(reason);
                }
            });
        }
        let unexpected_join_reason =
            if plan.run_account_invite_obligations.is_some() || plan.run_pending_join {
                let join_report = this
                    .invites()
                    .process_recipient_claimed_invite_joins_from_configured_relay_async(now_unix_ms)
                    .await;
                if join_report.status
                    == crate::runtime_foundation::command_status::RuntimeCommandStatus::Unavailable
                {
                    match join_report.reason {
                        Some(crate::RuntimeDiagnosticErrorClass::INVITE_ADMISSION_PENDING)
                        | None => None,
                        Some(reason) => {
                            this.record_product_sync_waiting_for_relay(reason.as_str());
                            Some(reason)
                        }
                    }
                } else {
                    None
                }
            } else {
                None
            };
        let courier = this.courier_service();
        let invite_obligations = if let Some(owed_mark) = plan.run_account_invite_obligations {
            let report = run_blocking_in_place(|| this.run_account_invite_obligations());
            courier.settle_account_check(
                facets_store::AccountCheck::InviteInbox,
                owed_mark,
                report.retry,
                now_unix_ms,
            );
            report
        } else {
            Default::default()
        };
        if let Some(reason) = invite_obligations.first_unexpected_unavailable_reason {
            this.record_product_sync_waiting_for_relay(reason);
        }
        if let Some(owed_mark) = plan.run_member_return {
            let (report, admissions) = run_blocking_in_place(|| {
                let invites = this.invites();
                let report =
                    invites.prepare_member_return_requests_from_configured_relay(now_unix_ms);
                (report, invites.admit_member_returns())
            });
            let retry = facets_runtime_invites::account_check_retries(report.reason);
            if let Some(reason) = report.reason {
                this.diagnostics.record_runtime_local_failure(
                    "member-return",
                    crate::RuntimeDiagnosticStage::REQUEST_PACKAGE_LIST,
                    reason,
                    retry,
                );
            }
            let admission_retry = admissions.unwrap_or_else(|reason| {
                let retry =
                    facets_runtime_invites::account_check_retries(Some(reason.diagnostic_class()));
                this.diagnostics.record_runtime_local_failure(
                    "device-admission",
                    crate::RuntimeDiagnosticStage::DEVICE_ADMISSION,
                    reason.diagnostic_class(),
                    retry,
                );
                retry
            });
            courier.settle_account_check(
                facets_store::AccountCheck::MemberReturn,
                owed_mark,
                retry || admission_retry,
                now_unix_ms,
            );
        }
        if let Some(owed_mark) = plan.run_recovery_notices {
            let retry = this
                .account()
                .sync_account_recovery_notices_against_configured_relay()
                .await
                .is_err_and(|error| error.retryable());
            courier.settle_account_check(
                facets_store::AccountCheck::RecoveryNotices,
                owed_mark,
                retry,
                now_unix_ms,
            );
        }
        if let Some(owed_mark) = plan.run_member_profiles {
            let fetched = this.identity().fetch_member_profiles(now_unix_ms).await;
            if let Ok(changed) = &fetched {
                if !changed.is_empty() {
                    crate::runtime_capabilities::RuntimeRemoteChangePresentation::note_remote_change_pending_presentation(this);
                    run_blocking_in_place(|| {
                        this.runtime_authority()
                            .background_enqueue_named_joiner_notifications(changed)
                    });
                }
            }
            courier.settle_account_check(
                facets_store::AccountCheck::MemberProfiles,
                owed_mark,
                fetched.is_err(),
                now_unix_ms,
            );
        }
        if let Some(owed_mark) = plan.run_cloud_backups {
            let listed = this.backup().list_cloud_data_backups(now_unix_ms).await;
            if listed {
                this.sync.note_account_settings_pending_presentation();
            }
            courier.settle_account_check(
                facets_store::AccountCheck::CloudBackups,
                owed_mark,
                !listed,
                now_unix_ms,
            );
        }
        let steps = if plan.run_global_invite_uploads {
            let provider = ConfiguredSyncProgressTransportProvider {
                runtime: this,
                availability,
            };
            crate::sync::product_sync_progress::SyncProgressCoordinator::new(this.courier_service())
                .reconcile_account_relay_work(
                    now_unix_ms,
                    &provider,
                    crate::sync::product_sync_progress::SyncProgressBudget::default(),
                )
                .await
        } else {
            Vec::new()
        };
        crate::sync::product_sync_progress::AccountSyncWorkOutcome {
            ran_account_invite_obligations: plan.run_account_invite_obligations.is_some(),
            invite_obligations,
            unexpected_join_reason,
            steps,
        }
    }
}

impl FacetsRuntime {
    pub async fn reconcile_product_sync_against_configured_relay_async<R>(
        runtime: R,
        scope_selection: crate::ConfiguredSyncProgressScopeSelection,
        now_unix_ms: u64,
        wake_sync: crate::sync::product_sync_progress::ProductSyncWake,
    ) -> Result<RuntimeProductSyncPassReport, ConfiguredRelaySyncError>
    where
        R: ProductSyncRuntimeHandle,
    {
        let this = runtime.product_sync_runtime();
        this.ensure_local_store_open().map_err(|error| {
            ConfiguredRelaySyncError::Cycle(RuntimeSyncCycleError::Start(error.into()))
        })?;
        let availability = match async {
            let configured = this
                .cloud_session()
                .configured_cloud_relay_config_with_fence()
                .await
                .map_err(ConfiguredRelaySyncError::from_cloud_relay_config_error)?;
            let relay_client_factory = this
                .sync
                .configured_relay_http_client_factory(configured.relay_config.clone())
                .map_err(ConfiguredRelaySyncError::RelayConfig)?;
            Ok::<_, ConfiguredRelaySyncError>((configured, relay_client_factory))
        }
        .await
        {
            Ok((configured, relay_client_factory)) => {
                ConfiguredSyncProgressTransportAvailability::Available {
                    configured: Box::new(configured),
                    relay_client_factory,
                }
            }
            Err(error) => ConfiguredSyncProgressTransportAvailability::Unavailable(
                error.into_configured_sync_progress_handoff(&this.courier_service()),
            ),
        };
        let transport_outcome = match &availability {
            ConfiguredSyncProgressTransportAvailability::Available { .. } => {
                crate::sync::product_sync_progress::ProductSyncTransportOutcome::Available
            }
            ConfiguredSyncProgressTransportAvailability::Unavailable(_) => {
                crate::sync::product_sync_progress::ProductSyncTransportOutcome::Unavailable
            }
        };
        let configured_transport_unavailable = transport_outcome
            == crate::sync::product_sync_progress::ProductSyncTransportOutcome::Unavailable;
        let availability = std::sync::Arc::new(availability);
        let budget = crate::sync::product_sync_progress::SyncProgressBudget::default();
        let account_sync_deadline = tokio::time::Instant::now() + budget.max_elapsed;
        if scope_selection.selects_account_invite_obligations() {
            this.reread_billing_observed_before(now_unix_ms);
        }
        let account_sync_work = this.sync.account_sync_work_in_flight();
        let plan = account_sync_work_plan_for_pass(this, &scope_selection, now_unix_ms);
        let due_account_sync_work = || {
            Some(plan.merged_with(this.sync.take_owed_account_sync_work()))
                .filter(|plan| plan.has_account_sync_work())
                .map(|plan| {
                    spawn_account_sync_work(
                        runtime.clone(),
                        std::sync::Arc::clone(&availability),
                        std::sync::Arc::clone(&wake_sync),
                        plan,
                        now_unix_ms,
                    )
                })
        };
        let account_sync_this_pass = match account_sync_work.detached_sync_work(&()).await {
            DetachedSyncWork::Finished(outcome) => {
                if let Some(task) = due_account_sync_work() {
                    if account_sync_work.start_detached_sync_work_woken_on_finish((), task) {
                        wake_sync(None);
                    }
                }
                AccountSyncThisPass::Finished(outcome)
            }
            DetachedSyncWork::Running => {
                this.sync.owe_account_sync_work(plan);
                AccountSyncThisPass::StillRunning
            }
            DetachedSyncWork::Idle => match due_account_sync_work() {
                Some(task) => {
                    account_sync_work.start_detached_sync_work((), task);
                    AccountSyncThisPass::Started
                }
                None => AccountSyncThisPass::Finished(Default::default()),
            },
        };
        let spawner = ConfiguredSpaceReconcileSpawner {
            runtime: runtime.clone(),
            availability: std::sync::Arc::clone(&availability),
            wake_sync,
        };
        let coordinator = crate::sync::product_sync_progress::SyncProgressCoordinator::new(
            this.courier_service(),
        );
        let mut progress = coordinator
            .reconcile_configured_pass_once(scope_selection, now_unix_ms, &spawner, budget)
            .await;
        let account_sync = match account_sync_this_pass {
            AccountSyncThisPass::Finished(outcome) => Some(outcome),
            AccountSyncThisPass::StillRunning => None,
            AccountSyncThisPass::Started => match account_sync_work
                .await_detached_sync_work_until(&(), account_sync_deadline)
                .await
            {
                DetachedSyncWork::Finished(outcome) => Some(outcome),
                DetachedSyncWork::Running | DetachedSyncWork::Idle => None,
            },
        };
        if let Some(outcome) = &account_sync {
            progress.merge_account_sync_work(outcome);
            progress.follow_up_scheduled |= this.sync.account_sync_work_is_owed();
        }
        let invite_obligations = account_sync
            .as_ref()
            .map(|outcome| outcome.invite_obligations)
            .unwrap_or_default();
        this.record_relay_device_relink_denial(&availability, &progress);
        let join_attention_unix_ms = this
            .invites()
            .claimed_invite_join_attention_or_retry(now_unix_ms);
        progress.follow_up_scheduled |= join_attention_unix_ms
            .is_some_and(|attention_unix_ms| attention_unix_ms <= now_unix_ms);
        let follow_up = coordinator.product_sync_follow_up(&progress, invite_obligations);
        let continue_now = follow_up.immediate_continuation_reason.is_some();
        if account_sync.as_ref().is_some_and(|outcome| {
            outcome.ran_account_invite_obligations && outcome.unexpected_join_reason.is_none()
        }) && !configured_transport_unavailable
            && !progress.global_retry()
            && invite_obligations
                .first_unexpected_unavailable_reason
                .is_none()
        {
            this.settle_product_sync_ready_pass();
        }
        this.diagnostics.record_runtime_sync_pass_summary(
            crate::diagnostics::RuntimeSyncPassSummaryDiagnostic {
                space_count: progress.spaces.len() as u64,
                waiting_space_count: progress
                    .spaces
                    .iter()
                    .filter(|space| !space.waits.is_empty())
                    .count() as u64,
                transport_unavailable: configured_transport_unavailable,
                follow_up_scheduled: progress.follow_up_scheduled,
                work_progressed: progress.work_progressed,
                obligations_durable_work_created: invite_obligations.durable_work_created,
                obligations_unexpected_reason: invite_obligations
                    .first_unexpected_unavailable_reason,
                join_attention_delay_ms: join_attention_unix_ms
                    .map(|deadline| deadline.saturating_sub(now_unix_ms)),
                pass_attention_delay_ms: None,
                final_attention_delay_ms: continue_now.then_some(0),
                selected_attention_source: follow_up.source,
                immediate_continuation_reason: follow_up.immediate_continuation_reason,
            },
        );
        let found_work = pass_found_work(&progress, &account_sync, invite_obligations);
        Ok(RuntimeProductSyncPassReport {
            configured_transport_unavailable,
            follow_up_scheduled: progress.follow_up_scheduled,
            continue_now,
            work_progressed: progress.work_progressed,
            found_work,
        })
    }

    fn record_relay_device_relink_denial(
        &self,
        availability: &ConfiguredSyncProgressTransportAvailability,
        progress: &crate::sync::product_sync_progress::SyncProgressPassReport,
    ) {
        let ConfiguredSyncProgressTransportAvailability::Available { configured, .. } =
            availability
        else {
            return;
        };
        let relink_denied = progress.spaces.iter().any(|space| {
            space.lanes.iter().any(|lane| {
                matches!(&lane.cycle, Err(error) if sync_cycle_error_is_device_relink_denial(error))
            })
        });
        if !relink_denied
            || self
                .cloud_session_authority
                .ensure_request_fence_current(&configured.cloud_session_fence)
                .is_err()
        {
            return;
        }
        self.diagnostics.record_runtime_local_failure(
            "product-sync",
            crate::RuntimeDiagnosticStage::DEVICE_RELINK,
            crate::RuntimeDiagnosticErrorClass::DEVICE_RELINK_REQUIRED,
            true,
        );
    }
}

fn sync_cycle_error_is_device_relink_denial(
    error: &RuntimeSyncCycleError<RelayClientError>,
) -> bool {
    match error {
        RuntimeSyncCycleError::Drain(DrainError::Transport(error))
        | RuntimeSyncCycleError::Replay(ReplayApplyError::Transport(error)) => error
            .relay_error()
            .is_some_and(|error| error.code == facets_sync::RelayErrorCode::DeviceRelinkRequired),
        _ => false,
    }
}
