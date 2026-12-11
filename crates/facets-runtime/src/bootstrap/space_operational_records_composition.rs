use crate::mls::RuntimeMls;
use crate::runtime_capabilities::{
    ReceivedSpacePage, RuntimeReceivedSpaceUpdates, RuntimeYdocMaintenanceAccess,
};
use crate::shared_surfaces::{
    apply_operational_mutation, operational_activity_alerting, operational_item_alerts_account,
    operational_mutation_alerts_members, operational_search_rows, project_operational_records,
    OperationalActivityVerb, OperationalEventSchedule, OperationalItemKind, OperationalMutation,
    OperationalMutationRefusal, OperationalRecords, OperationalTaskDue, OperationalTaskState,
};
use crate::{
    AlertKind, FacetsRuntime, ReplaceSpaceOperationalSearchRowsRequest, RuntimeStoreAccessError,
    SpaceReminderIntent,
};
use facets_store::{NewOpaqueUpdate, OpaqueUpdateAppendStatus, StoredOpaqueUpdate};
use facets_sync::{ScopeId, SpaceId};

pub enum OperationalMutationOutcome {
    Applied(StoredOpaqueUpdate),
    Replayed(StoredOpaqueUpdate),
    AppliedNoop,
}

pub enum OperationalMutationFailure {
    Refused(OperationalMutationRefusal),
    Store(RuntimeStoreAccessError),
}

impl From<RuntimeStoreAccessError> for OperationalMutationFailure {
    fn from(error: RuntimeStoreAccessError) -> Self {
        Self::Store(error)
    }
}

#[derive(Default)]
pub struct SpaceAssignees {
    pub space_name: String,
    pub members: Vec<crate::SpacesReadModelMember>,
}

impl SpaceAssignees {
    pub fn member(&self, account_subject: &str) -> Option<&crate::SpacesReadModelMember> {
        self.members
            .iter()
            .find(|member| member.account_subject == account_subject)
    }

    pub fn project(&self, state: Option<&[u8]>) -> OperationalRecords {
        project_operational_records(state)
            .for_active_members(|account| self.member(account).is_some())
    }

    pub fn alerts_me(&self, assignee_ids: &[String]) -> bool {
        let me = self.members.iter().find(|member| member.is_me);
        operational_item_alerts_account(
            assignee_ids,
            me.map_or("", |member| member.account_subject.as_str()),
        )
    }

    pub fn accounts(&self, member_ids: &[String]) -> Option<Vec<String>> {
        member_ids
            .iter()
            .map(|id| {
                self.members
                    .iter()
                    .find(|member| member.member_id == *id)
                    .map(|member| member.account_subject.clone())
            })
            .collect()
    }
}

impl FacetsRuntime {
    pub fn space_assignees_or_nobody(&self, space_id: &SpaceId) -> SpaceAssignees {
        match self.spaces_read_model().load_space_detail(space_id) {
            Ok(detail) => SpaceAssignees {
                space_name: detail.space.name,
                members: detail.members,
            },
            Err(unreadable) => {
                self.diagnostics.record_runtime_local_failure(
                    "space-assignees",
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    unreadable.diagnostic_class(),
                    unreadable.diagnostic_retryable(),
                );
                SpaceAssignees::default()
            }
        }
    }

    pub fn apply_space_operational_mutation(
        &self,
        space_id: &SpaceId,
        client_mutation_id: &str,
        authored_at: Option<&str>,
        mutation: &OperationalMutation,
    ) -> Result<OperationalMutationOutcome, OperationalMutationFailure> {
        let authored_at = match authored_at {
            Some(authored_at) => authored_at.to_string(),
            None => crate::unix_ms_to_iso(facets_clock_entropy::positive_unix_time_ms().ok_or(
                RuntimeStoreAccessError::Store(facets_store::StoreError::TimeFormat),
            )?),
        };
        let scope_id = ScopeId::for_space(space_id);
        let stream_id = facets_store::space_operational_stream_id(space_id);
        let outcome = self
            .operational_record_mutation
            .serialize(
                || -> Result<OperationalMutationOutcome, OperationalMutationFailure> {
                    if let Some(stored) = self.load_local_opaque_update_by_client_mutation(
                        space_id,
                        &scope_id,
                        &stream_id,
                        client_mutation_id,
                    )? {
                        return Ok(OperationalMutationOutcome::Replayed(stored));
                    }
                    let composed =
                        self.load_local_composed_ydoc_state(space_id, &scope_id, &stream_id, None)?;
                    let alerts_members =
                        operational_mutation_alerts_members(composed.state.as_deref(), mutation);
                    let Some(update_bytes) = apply_operational_mutation(
                        composed.state.as_deref(),
                        composed.writer_client_id,
                        &authored_at,
                        mutation,
                        &|due, recurrence, after| match self
                            .background()
                            .next_task_due(due, recurrence, after)
                        {
                            Ok(next) => next,
                            Err(unreadable) => {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::LOCAL_STORE,
                                    &unreadable,
                                );
                                None
                            }
                        },
                    )
                    .map_err(OperationalMutationFailure::Refused)?
                    else {
                        return Ok(OperationalMutationOutcome::AppliedNoop);
                    };
                    let stored = RuntimeMls::append_idempotent_local_opaque_update(
                        &self.mls(),
                        NewOpaqueUpdate {
                            scope_id: scope_id.clone(),
                            stream_id: stream_id.clone(),
                            expected_after_sequence: None,
                            update_bytes,
                            origin_id: None,
                        },
                        client_mutation_id,
                    )?;
                    self.maintain_local_ydoc_history_after_save(&stored.update);
                    if let (Some(only_accounts), OpaqueUpdateAppendStatus::Applied) =
                        (&alerts_members, &stored.status)
                    {
                        self.mark_mutation_alerts_members(
                            &scope_id,
                            &stream_id,
                            client_mutation_id,
                            only_accounts,
                        );
                    }
                    Ok(match stored.status {
                        OpaqueUpdateAppendStatus::Applied => {
                            OperationalMutationOutcome::Applied(stored.update)
                        }
                        OpaqueUpdateAppendStatus::Replayed => {
                            OperationalMutationOutcome::Replayed(stored.update)
                        }
                    })
                },
            )
            .map_err(RuntimeStoreAccessError::from)??;
        self.refresh_space_derived_records(space_id, None);
        Ok(outcome)
    }
}

impl RuntimeReceivedSpaceUpdates for FacetsRuntime {
    fn operational_state_before_receipt(&self, space_id: &SpaceId) -> Option<Option<Vec<u8>>> {
        match self.load_local_composed_ydoc_state(
            space_id,
            &ScopeId::for_space(space_id),
            &facets_store::space_operational_stream_id(space_id),
            None,
        ) {
            Ok(composed) => Some(composed.state),
            Err(error) => {
                self.record_space_derived_refresh_failure(&error);
                None
            }
        }
    }

    fn refresh_space_derived_records(
        &self,
        space_id: &SpaceId,
        received: Option<ReceivedSpacePage>,
    ) {
        let projected: Result<_, RuntimeStoreAccessError> = (|| {
            let read_grant = self.current_local_space_read_grant(space_id)?;
            let composed = self.load_local_composed_ydoc_state(
                space_id,
                &ScopeId::for_space(space_id),
                &facets_store::space_operational_stream_id(space_id),
                None,
            )?;
            let assignees = self.space_assignees_or_nobody(space_id);
            let records = assignees.project(composed.state.as_deref());
            if let Some(received) = received {
                self.register_teammate_activity(space_id, received, &records, &assignees);
            }
            Ok((
                read_grant.grant.accepted_epoch,
                composed.latest_sequence.unwrap_or(0),
                operational_reminder_intents(&records, &assignees),
                records,
            ))
        })();
        let (accepted_epoch, source_sequence, intents, records) = match projected {
            Ok(projected) => projected,
            Err(error) => return self.record_space_derived_refresh_failure(&error),
        };
        let searched = self.search().replace_space_operational_search_rows(
            ReplaceSpaceOperationalSearchRowsRequest {
                space_id: space_id.clone(),
                rows: operational_search_rows(space_id, &records),
            },
        );
        let reminded = self.background().background_replace_space_reminder_intents(
            space_id,
            source_sequence,
            accepted_epoch,
            &format!("reminder-intents:{source_sequence}"),
            intents,
        );
        for failed in [
            searched.err().map(RuntimeStoreAccessError::from),
            reminded.err(),
        ]
        .into_iter()
        .flatten()
        {
            self.record_space_derived_refresh_failure(&failed);
        }
    }
}

impl FacetsRuntime {
    fn register_teammate_activity(
        &self,
        space_id: &SpaceId,
        received: ReceivedSpacePage,
        records: &OperationalRecords,
        assignees: &SpaceAssignees,
    ) {
        let Some(me) = assignees.members.iter().find(|member| member.is_me) else {
            return;
        };
        let authors = &received.operational_authors;
        let author_name = match authors.iter().next() {
            None => return,
            Some(only) if authors.len() == 1 && *only == me.member_id => return,
            Some(only) if authors.len() == 1 => assignees
                .members
                .iter()
                .find(|member| member.member_id == *only)
                .map(|member| member.name.clone()),
            Some(_) => None,
        };
        let before = assignees.project(received.operational_state_before.as_deref());
        for activity in operational_activity_alerting(&before, records, &me.account_subject) {
            let enqueued = self
                .background()
                .background_enqueue_teammate_activity_notification(
                    space_id.clone(),
                    activity.source_project_id,
                    crate::Activity {
                        author: author_name.clone(),
                        assigned_you: activity.verb == OperationalActivityVerb::AssignedYou,
                        item: match activity.kind {
                            OperationalItemKind::Task => AlertKind::Task,
                            OperationalItemKind::Event => AlertKind::Event,
                            OperationalItemKind::Reminder => AlertKind::Reminder,
                        },
                        item_id: activity.item_id,
                        title: activity.title,
                        space: assignees.space_name.clone(),
                    },
                );
            if let Err(denial) = enqueued {
                self.diagnostics.record_runtime_local_failure(
                    "teammate-activity",
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    denial.diagnostic_class(),
                    false,
                );
            }
        }
    }

    fn record_space_derived_refresh_failure(&self, error: &RuntimeStoreAccessError) {
        self.diagnostics.record_runtime_local_failure(
            "space-reminder-projection",
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            error.diagnostic_class(),
            error.diagnostic_retryable(),
        );
    }
}

fn operational_reminder_intents(
    records: &OperationalRecords,
    assignees: &SpaceAssignees,
) -> Vec<SpaceReminderIntent> {
    let tasks = records.tasks.iter().filter_map(|task| match &task.due {
        Some(OperationalTaskDue::At { at })
            if task.status.status != OperationalTaskState::Done
                && assignees.alerts_me(&task.assignee_ids) =>
        {
            Some(SpaceReminderIntent {
                reminder_id: AlertKind::Task.alert_id(&task.id),
                source_project_id: task.source_project_id.clone(),
                title: task.title.clone(),
                remind_at: at.clone(),
                schedule_generation: format!("task:{}:{at}", task.id),
                recurrence_json: None,
            })
        }
        _ => None,
    });
    let events = records
        .events
        .iter()
        .filter_map(|event| match &event.schedule {
            OperationalEventSchedule::At { start_at, .. }
                if assignees.alerts_me(&event.assignee_ids) =>
            {
                let recurrence_json =
                    (!event.recurrence.is_null()).then(|| event.recurrence.to_string());
                Some(SpaceReminderIntent {
                    reminder_id: AlertKind::Event.alert_id(&event.id),
                    source_project_id: event.source_project_id.clone(),
                    title: event.title.clone(),
                    remind_at: start_at.clone(),
                    schedule_generation: format!(
                        "event:{}:{start_at}:{}",
                        event.id,
                        recurrence_json.as_deref().unwrap_or_default()
                    ),
                    recurrence_json,
                })
            }
            _ => None,
        });
    let reminders = records
        .reminders
        .iter()
        .filter(|reminder| {
            reminder.lifecycle.dismissed_at.is_none()
                && reminder.lifecycle.fired_at.is_none()
                && assignees.alerts_me(&reminder.assignee_ids)
        })
        .map(|reminder| SpaceReminderIntent {
            reminder_id: AlertKind::Reminder.alert_id(&reminder.id),
            source_project_id: reminder.source_project_id.clone(),
            title: reminder.title.clone(),
            remind_at: reminder
                .schedule
                .snoozed_until
                .clone()
                .unwrap_or_else(|| reminder.schedule.remind_at.clone()),
            schedule_generation: reminder.schedule.schedule_generation.clone(),
            recurrence_json: None,
        });
    tasks.chain(events).chain(reminders).collect()
}
