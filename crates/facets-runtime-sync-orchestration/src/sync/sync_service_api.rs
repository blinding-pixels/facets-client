use crate::{RuntimeSyncServiceStatus, RuntimeSyncWait};

impl<H: crate::sync::CourierServiceRuntimeHost> crate::sync::RuntimeCourierService<'_, H> {
    pub fn sync_service_status(&self) -> RuntimeSyncServiceStatus {
        let mut status = self.sync.product_service_status();
        let join_publication_unavailable_scopes = self.sync.join_publication_unavailable_scopes();
        let authority_catchup_scopes = self.sync.product_service_authority_catchup_scopes();
        if self.host.ensure_local_store_open().is_err() {
            return status;
        }
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return status;
        };
        let Ok(lifecycles) = store.list_membership_lifecycle_evidence() else {
            return status;
        };
        let Ok(outbox_waits) = store.list_sync_outbox_space_waits() else {
            return status;
        };
        let Ok(relay_history_stops) = store.load_relay_history_stops() else {
            return status;
        };
        let mut stopped_scopes = std::collections::BTreeMap::<
            facets_sync::ScopeId,
            (u64, facets_store::RelayHistoryStopKind),
        >::new();
        for (scope_id, since_unix_ms, kind) in relay_history_stops
            .into_iter()
            .map(|stop| (stop.scope_id, stop.since_unix_ms, stop.kind))
            .chain(join_publication_unavailable_scopes.into_iter().map(
                |(scope_id, since_unix_ms)| {
                    (
                        scope_id,
                        since_unix_ms,
                        facets_store::RelayHistoryStopKind::Behind,
                    )
                },
            ))
        {
            let stopped = stopped_scopes
                .entry(scope_id)
                .or_insert((since_unix_ms, kind));
            stopped.0 = stopped.0.min(since_unix_ms);
            if kind == facets_store::RelayHistoryStopKind::Forked {
                stopped.1 = kind;
            }
        }
        let scope_waits = stopped_scopes
            .into_iter()
            .map(|(scope_id, (since_unix_ms, kind))| (scope_id, since_unix_ms, kind.wait_class()))
            .chain(
                authority_catchup_scopes
                    .into_iter()
                    .map(|(scope_id, since_unix_ms)| {
                        (scope_id, since_unix_ms, "authority-catching-up")
                    }),
            )
            .collect::<Vec<_>>();
        let relay_history_stopped_spaces = if scope_waits.is_empty() {
            Vec::new()
        } else {
            let Ok(authorities) = store.list_space_authority_records() else {
                return status;
            };
            scope_waits
                .into_iter()
                .flat_map(|(scope_id, since_unix_ms, class)| {
                    authorities
                        .iter()
                        .filter(move |authority| authority.sync_scope_id == scope_id)
                        .map(move |authority| RuntimeSyncWait {
                            space_id: authority.space_id.as_str().to_string(),
                            class,
                            since_unix_ms,
                            epoch: authority.accepted_epoch,
                        })
                })
                .collect::<Vec<_>>()
        };
        drop(store);
        status
            .waits
            .extend(outbox_waits.into_iter().map(|wait| RuntimeSyncWait {
                space_id: wait.space_id.as_str().to_string(),
                class: wait.cause.as_str(),
                since_unix_ms: wait.since_unix_ms,
                epoch: wait.epoch,
            }));
        status.waits.extend(
            lifecycles
                .into_iter()
                .filter(|evidence| {
                    evidence.observer_role
                        == facets_store::MembershipLifecycleObserverRole::Recipient
                        && !facets_runtime_foundation::membership_policy::MembershipLifecycle::recipient_lifecycle_is_terminal(
                            evidence,
                            &evidence.space_id,
                            None,
                            evidence.admitted_at_epoch,
                        )
                })
                .map(|evidence| RuntimeSyncWait {
                    space_id: evidence.space_id.as_str().to_string(),
                    class: "admission-baseline-pending",
                    since_unix_ms: evidence.created_at_unix_ms,
                    epoch: evidence.admitted_at_epoch,
                }),
        );
        status.waits.extend(relay_history_stopped_spaces);
        status
    }

    pub fn stop_product_sync_service(&self, reason: &'static str) -> RuntimeSyncServiceStatus {
        self.sync.stop_product_service(reason)
    }

    pub fn resume_product_sync_service_after_cancelled_exit(&self) -> RuntimeSyncServiceStatus {
        let live_session_connected = self.configured_live_sync_session_connected();
        self.sync
            .resume_product_service_after_cancelled_exit(live_session_connected)
    }

    pub fn product_sync_service_generation_matches(&self, generation: u64) -> bool {
        self.sync.product_service_generation_matches(generation)
    }

    pub fn record_product_sync_waiting_for_relay(
        &self,
        reason: &'static str,
    ) -> RuntimeSyncServiceStatus {
        self.sync.record_product_service_waiting_for_relay(reason)
    }

    pub fn record_product_sync_retrying(&self, reason: &'static str) -> RuntimeSyncServiceStatus {
        self.sync.record_product_service_retrying(reason)
    }

    pub fn settle_product_sync_ready_pass(&self) -> RuntimeSyncServiceStatus {
        self.sync.settle_product_service_ready_pass()
    }
}
