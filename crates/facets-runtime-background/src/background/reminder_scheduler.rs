use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Condvar, Mutex, OnceLock};

use crate::RuntimeStoreAccessError;
use facets_store::{
    BackgroundNotificationState, NewBackgroundCleanupMarker, NewBackgroundNotificationRecord,
    NewReminderScheduleRegistration, ReminderScheduleRegistrationState,
    StoredReminderScheduleRegistration,
};

use super::authority::BackgroundWorkspaceAuthority;
use super::kernel::BackgroundKernel;
use super::store::BackgroundStoreGuard;
use super::types::{
    BackgroundPlatformAction, BackgroundReminderCancelRequest, BackgroundReminderScheduleRequest,
};

#[derive(Default)]
pub(super) struct ReminderRefreshCoordinator {
    state: Mutex<ReminderRefreshCoordinatorState>,
    changed: Condvar,
}

#[derive(Default)]
struct ReminderRefreshCoordinatorState {
    active_refreshes: BTreeSet<usize>,
    waiting_refreshes: BTreeMap<usize, usize>,
}

struct ReminderRefreshLease<'a> {
    coordinator: &'a ReminderRefreshCoordinator,
    key: usize,
}

const UPCOMING_REMINDER_OCCURRENCES: u16 = 64;

impl ReminderRefreshCoordinator {
    fn enter(&self, key: usize) -> ReminderRefreshLease<'_> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        while state.active_refreshes.contains(&key) {
            *state.waiting_refreshes.entry(key).or_default() += 1;
            self.changed.notify_all();
            state = self
                .changed
                .wait(state)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(waiting) = state.waiting_refreshes.get_mut(&key) {
                *waiting -= 1;
                if *waiting == 0 {
                    state.waiting_refreshes.remove(&key);
                }
            }
        }
        state.active_refreshes.insert(key);
        ReminderRefreshLease {
            coordinator: self,
            key,
        }
    }
}

pub(super) fn reminder_refresh_coordinator() -> &'static ReminderRefreshCoordinator {
    static COORDINATOR: OnceLock<ReminderRefreshCoordinator> = OnceLock::new();
    COORDINATOR.get_or_init(ReminderRefreshCoordinator::default)
}

impl Drop for ReminderRefreshLease<'_> {
    fn drop(&mut self) {
        let mut state = self
            .coordinator
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.active_refreshes.remove(&self.key);
        self.coordinator.changed.notify_all();
    }
}

impl BackgroundKernel {
    pub(super) fn collect_local_reminder_states(
        &self,
        authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
    ) -> Result<Vec<super::types::LocalReminderState>, RuntimeStoreAccessError> {
        let (intents, registrations, notifications) = {
            let mut store = self.store.background_store_handle_lock()?;
            let mut authorized_spaces = BTreeMap::new();
            let mut intents = Vec::new();
            for intent in store.list_all_background_reminder_intents()? {
                let authorized = authorized_spaces
                    .entry(intent.space_id.clone())
                    .or_insert_with(|| {
                        store
                            .available_space_grant_for_space(authority, &intent.space_id)
                            .map(|grant| grant.is_some())
                    });
                if *authorized.as_ref().map_err(Clone::clone)? {
                    intents.push(intent);
                }
            }
            (
                intents,
                store.list_all_reminder_schedule_registrations()?,
                store.list_all_background_notification_records()?,
            )
        };
        let snapshot =
            super::reminder_recurrence::ReminderOccurrenceSnapshot::from_reminder_history(
                &registrations,
                notifications,
                self.store.diagnostics(),
            )?;
        let mut states = Vec::new();
        for intent in intents {
            if let Some(notification) = snapshot.latest(&intent) {
                let next_remind_at = if intent.recurrence_json.is_some() {
                    snapshot.next_scheduled(&intent)
                } else {
                    None
                };
                states.push(super::types::LocalReminderState {
                    space_id: intent.space_id,
                    reminder_id: intent.reminder_id,
                    schedule_generation: intent.schedule_generation,
                    state: notification.notification_state,
                    next_remind_at,
                });
            }
        }
        Ok(states)
    }

    pub(super) fn reconcile_space_reminder_intents(
        &self,
        authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
        space_id: &facets_sync::SpaceId,
        source_sequence: u64,
        source_accepted_epoch: u64,
        client_mutation_id: &str,
        intents: Vec<super::types::SpaceReminderIntent>,
    ) -> Result<(), RuntimeStoreAccessError> {
        self.store
            .background_store_handle_lock()?
            .persist_space_reminder_intents(
                authority,
                space_id,
                source_sequence,
                source_accepted_epoch,
                client_mutation_id,
                intents,
            )
    }

    pub(super) fn refresh_reminders(
        &self,
        authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
    ) -> Result<(), RuntimeStoreAccessError> {
        self.refresh_reminders_with_native_timers(authority, None)
    }

    fn refresh_reminders_with_native_timers(
        &self,
        authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
        native_notification_ids: Option<&BTreeSet<String>>,
    ) -> Result<(), RuntimeStoreAccessError> {
        let _refresh_lease = reminder_refresh_coordinator().enter(self.store.allocation_identity());
        let (intents, existing, notifications) = {
            let mut store = self.store.background_store_handle_lock()?;
            let intents = store.list_all_background_reminder_intents()?;
            let existing = store.list_all_reminder_schedule_registrations()?;
            let notifications = store.list_all_background_notification_records()?;
            (intents, existing, notifications)
        };
        let snapshot =
            super::reminder_recurrence::ReminderOccurrenceSnapshot::from_reminder_history(
                &existing,
                notifications,
                self.store.diagnostics(),
            )?;
        let mut existing_by_id = BTreeMap::new();
        let mut existing_active_ids = BTreeSet::new();
        for registration in &existing {
            if registration.registration_state != ReminderScheduleRegistrationState::Cancelled {
                existing_active_ids.insert(registration.registration_id.clone());
            }
            existing_by_id.insert(registration.registration_id.clone(), registration.clone());
        }

        let authority_temporarily_unavailable = authority.binding_and_device().is_none();
        let mut desired_ids = existing_by_id
            .values()
            .filter(|registration| {
                authority_temporarily_unavailable
                    && registration.registration_state
                        != ReminderScheduleRegistrationState::Cancelled
            })
            .map(|registration| registration.registration_id.clone())
            .collect::<BTreeSet<_>>();
        let current_intents = intents
            .iter()
            .map(|intent| {
                (
                    intent.space_id.clone(),
                    intent.reminder_id.clone(),
                    intent.schedule_generation.clone(),
                    intent.grant_epoch,
                )
            })
            .collect::<BTreeSet<_>>();
        let mut first_error = None;
        let mut available_grants = BTreeMap::new();
        for intent in intents {
            if authority.binding_and_device().is_none() {
                continue;
            }
            let Some(remind_at) = super::reminder_recurrence::next_occurrence(&intent, &snapshot)?
            else {
                continue;
            };
            let mut store = self.store.background_store_handle_lock()?;
            let grant = match available_grants
                .entry(intent.space_id.clone())
                .or_insert_with(|| {
                    store.available_space_grant_for_space(authority, &intent.space_id)
                }) {
                Ok(Some(grant)) => grant,
                Ok(None) => continue,
                Err(error) => {
                    desired_ids.extend(
                        existing
                            .iter()
                            .filter(|registration| registration.space_id == intent.space_id)
                            .map(|registration| registration.registration_id.clone()),
                    );
                    first_error.get_or_insert(error.clone());
                    continue;
                }
            };
            if grant.grant_epoch != intent.grant_epoch {
                continue;
            }
            let registration_id = if intent.recurrence_json.is_some() {
                format!("{}:{remind_at}", intent.intent_id)
            } else {
                intent.intent_id.clone()
            };
            desired_ids.insert(registration_id.clone());
            if let Some(stored) = existing_by_id.get(&registration_id).filter(|stored| {
                stored.registration_state != ReminderScheduleRegistrationState::Cancelled
                    && stored.grant_epoch == intent.grant_epoch
            }) {
                if stored.registration_state == ReminderScheduleRegistrationState::Scheduled
                    && native_notification_ids
                        .is_some_and(|ids| !ids.contains(&stored.notification_id))
                    && store
                        .load_background_notification_record(&stored.notification_id)?
                        .is_some_and(|notification| {
                            notification.notification_state == BackgroundNotificationState::Pending
                        })
                {
                    drop(store);
                    self.enqueue_action(BackgroundPlatformAction::ScheduleReminder(
                        BackgroundReminderScheduleRequest {
                            registration_id: stored.registration_id.clone(),
                            notification_id: stored.notification_id.clone(),
                            title: intent.title.clone(),
                            body: intent.body.clone(),
                            remind_at: stored.remind_at.clone(),
                        },
                    ));
                }
                continue;
            }
            let notification_id = reminder_notification_id(&registration_id);
            if store
                .load_background_notification_record(&notification_id)?
                .is_some_and(|notification| {
                    matches!(
                        notification.notification_state,
                        BackgroundNotificationState::Clicked
                            | BackgroundNotificationState::Dismissed
                    )
                })
            {
                continue;
            }
            let route_path =
                reminder_route_path(&intent.space_id, intent.source_project_id.as_deref());
            store.schedule_background_reminder_occurrence(NewReminderScheduleRegistration {
                registration_id: registration_id.clone(),
                reminder_id: intent.reminder_id.clone(),
                notification_id: notification_id.clone(),
                space_id: intent.space_id.clone(),
                source_project_id: intent.source_project_id.clone(),
                route_path: route_path.clone(),
                remind_at: remind_at.clone(),
                schedule_generation: intent.schedule_generation.clone(),
                grant_epoch: intent.grant_epoch,
                read_model_generation: intent.intent_generation.clone(),
            })?;
            drop(store);
            self.enqueue_action(BackgroundPlatformAction::ScheduleReminder(
                BackgroundReminderScheduleRequest {
                    registration_id,
                    notification_id,
                    title: intent.title.clone(),
                    body: intent.body.clone(),
                    remind_at: remind_at.clone(),
                },
            ));
        }

        for registration_id in existing_active_ids.difference(&desired_ids) {
            if let Some(existing) = existing_by_id.get(registration_id).cloned() {
                let action = {
                    let mut store = self.store.background_store_handle_lock()?;
                    let intent_is_current = current_intents.contains(&(
                        existing.space_id.clone(),
                        existing.reminder_id.clone(),
                        existing.schedule_generation.clone(),
                        existing.grant_epoch,
                    ));
                    self.cancel_registration(
                        &mut store,
                        existing,
                        "intent-replaced",
                        intent_is_current,
                    )?
                };
                if let Some(action) = action {
                    self.enqueue_action(action);
                }
            }
        }

        let (reminder_scheduler_active, notification_router_active) = {
            let mut store = self.store.background_store_handle_lock()?;
            let registrations = store.list_all_reminder_schedule_registrations()?;
            let notifications = store.list_all_background_notification_records()?;
            (
                registrations.iter().any(|stored| {
                    !reminder_registration_state_is_terminal(stored.registration_state)
                }),
                notifications.iter().any(|stored| {
                    !matches!(
                        stored.notification_state,
                        BackgroundNotificationState::Dismissed
                            | BackgroundNotificationState::Clicked
                            | BackgroundNotificationState::Cancelled
                    )
                }),
            )
        };
        self.note_scheduler_flags(reminder_scheduler_active, notification_router_active);
        first_error.map_or(Ok(()), Err)
    }

    pub(super) fn collect_upcoming_reminders(
        &self,
        authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
    ) -> Result<Vec<super::types::UpcomingReminder>, RuntimeStoreAccessError> {
        let now = facets_clock_entropy::positive_unix_time_ms()
            .map(|now| {
                chrono::DateTime::<chrono::Utc>::from(
                    std::time::UNIX_EPOCH + std::time::Duration::from_millis(now),
                )
            })
            .ok_or(RuntimeStoreAccessError::Store(
                facets_store::StoreError::TimeFormat,
            ))?;
        let (intents, registrations, notifications, space_names) = {
            let mut store = self.store.background_store_handle_lock()?;
            let mut grant_epochs = BTreeMap::new();
            let mut intents = Vec::new();
            for intent in store.list_all_background_reminder_intents()? {
                let grant_epoch =
                    grant_epochs
                        .entry(intent.space_id.clone())
                        .or_insert_with(|| {
                            store
                                .available_space_grant_for_space(authority, &intent.space_id)
                                .map(|grant| grant.map(|grant| grant.grant_epoch))
                        });
                if *grant_epoch.as_ref().map_err(Clone::clone)? == Some(intent.grant_epoch) {
                    intents.push(intent);
                }
            }
            (
                intents,
                store.list_all_reminder_schedule_registrations()?,
                store.list_all_background_notification_records()?,
                store.list_reminder_space_names()?,
            )
        };
        let snapshot =
            super::reminder_recurrence::ReminderOccurrenceSnapshot::from_reminder_history(
                &registrations,
                notifications,
                self.store.diagnostics(),
            )?;
        let mut upcoming = Vec::new();
        for intent in intents {
            for remind_at in super::reminder_recurrence::upcoming_occurrences(
                &intent,
                &snapshot,
                now,
                UPCOMING_REMINDER_OCCURRENCES,
            )? {
                upcoming.push(super::types::UpcomingReminder {
                    reminder_id: intent.reminder_id.clone(),
                    space_id: intent.space_id.clone(),
                    space_name: space_names.get(&intent.space_id).cloned(),
                    source_project_id: intent.source_project_id.clone(),
                    title: intent.title.clone(),
                    fires_in_ms: (super::reminder_recurrence::instant(&remind_at)? - now)
                        .num_milliseconds()
                        .unsigned_abs(),
                    remind_at,
                });
            }
        }
        upcoming.sort_by(|left, right| left.remind_at.cmp(&right.remind_at));
        upcoming.truncate(usize::from(UPCOMING_REMINDER_OCCURRENCES));
        Ok(upcoming)
    }

    pub(super) fn reminder_occurrence(
        &self,
        notification_id: &str,
    ) -> Result<Option<(facets_sync::SpaceId, String, String)>, RuntimeStoreAccessError> {
        Ok(self
            .store
            .background_store_handle_lock()?
            .list_all_reminder_schedule_registrations()?
            .into_iter()
            .find(|registration| registration.notification_id == notification_id)
            .map(|registration| {
                (
                    registration.space_id,
                    registration.reminder_id,
                    registration.remind_at,
                )
            }))
    }

    pub(super) fn resume_reminders_after_unlock(
        &self,
        authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
    ) -> Result<(), RuntimeStoreAccessError> {
        self.reconcile_reminder_timers(authority, None)
    }

    pub(super) fn reconcile_reminder_timers(
        &self,
        authority: &BackgroundWorkspaceAuthority<'_, impl crate::BackgroundRuntimeHost + ?Sized>,
        native_notification_ids: Option<&BTreeSet<String>>,
    ) -> Result<(), RuntimeStoreAccessError> {
        self.refresh_reminders_with_native_timers(authority, native_notification_ids)
    }

    fn cancel_registration(
        &self,
        store: &mut BackgroundStoreGuard<'_>,
        existing: StoredReminderScheduleRegistration,
        reason: &'static str,
        intent_is_current: bool,
    ) -> Result<Option<BackgroundPlatformAction>, RuntimeStoreAccessError> {
        if existing.registration_state == ReminderScheduleRegistrationState::Delivered {
            return Ok(
                (!intent_is_current).then_some(BackgroundPlatformAction::CancelReminder(
                    BackgroundReminderCancelRequest {
                        notification_id: existing.notification_id,
                        cleanup_reason: reason,
                    },
                )),
            );
        }
        if reminder_registration_state_is_terminal(existing.registration_state) {
            return Ok(None);
        }
        let existing_notification =
            store.load_background_notification_record(&existing.notification_id)?;
        let cancelled_notification = match existing_notification {
            Some(notification) => cancelled_notification_record(notification)?,
            None => Some(NewBackgroundNotificationRecord {
                notification_id: existing.notification_id.clone(),
                reminder_id: Some(existing.reminder_id.clone()),
                space_id: Some(existing.space_id.clone()),
                source_project_id: existing.source_project_id.clone(),
                route_path: Some(existing.route_path.clone()),
                notification_state: BackgroundNotificationState::Cancelled,
                delivered_at: None,
                dismissed_at: None,
                clicked_at: None,
                cancelled_at: Some(
                    facets_clock_entropy::positive_unix_time_ms()
                        .ok_or(RuntimeStoreAccessError::Store(
                            facets_store::StoreError::StoreUnavailable {
                                cause: facets_store::StoreUnavailableCause::Direct,
                                prior_cause: None,
                            },
                        ))?
                        .to_string(),
                ),
            }),
        };
        if let Some(cancelled_notification) = cancelled_notification {
            store.upsert_background_notification_record(cancelled_notification)?;
        }
        store.upsert_background_cleanup_marker(NewBackgroundCleanupMarker {
            marker_id: format!("registration:{}", existing.registration_id),
            marker_kind: facets_store::BackgroundCleanupMarkerKind::ReminderRegistration,
            resource_id: existing.registration_id.clone(),
            cleanup_reason: reason.to_string(),
        })?;
        Ok(Some(BackgroundPlatformAction::CancelReminder(
            BackgroundReminderCancelRequest {
                notification_id: existing.notification_id,
                cleanup_reason: reason,
            },
        )))
    }
}

fn reminder_notification_id(intent_id: &str) -> String {
    format!("{}{intent_id}", super::types::REMINDER_NOTIFICATION_PREFIX)
}

fn reminder_route_path(space_id: &facets_sync::SpaceId, source_project_id: Option<&str>) -> String {
    match source_project_id {
        Some(source_project_id) => format!("/spaces/{space_id}/projects/{source_project_id}"),
        None => format!("/spaces/{space_id}/overview"),
    }
}

fn reminder_registration_state_is_terminal(state: ReminderScheduleRegistrationState) -> bool {
    matches!(
        state,
        ReminderScheduleRegistrationState::Dismissed
            | ReminderScheduleRegistrationState::Clicked
            | ReminderScheduleRegistrationState::Cancelled
    )
}

fn cancelled_notification_record(
    notification: facets_store::StoredBackgroundNotificationRecord,
) -> Result<Option<NewBackgroundNotificationRecord>, RuntimeStoreAccessError> {
    if matches!(
        notification.notification_state,
        BackgroundNotificationState::Dismissed
            | BackgroundNotificationState::Clicked
            | BackgroundNotificationState::Cancelled
    ) {
        return Ok(None);
    }
    Ok(Some(NewBackgroundNotificationRecord {
        notification_id: notification.notification_id,
        reminder_id: notification.reminder_id,
        space_id: notification.space_id,
        source_project_id: notification.source_project_id,
        route_path: notification.route_path,
        notification_state: BackgroundNotificationState::Cancelled,
        delivered_at: notification.delivered_at,
        dismissed_at: None,
        clicked_at: None,
        cancelled_at: Some(
            facets_clock_entropy::positive_unix_time_ms()
                .ok_or(RuntimeStoreAccessError::Store(
                    facets_store::StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    },
                ))?
                .to_string(),
        ),
    }))
}
