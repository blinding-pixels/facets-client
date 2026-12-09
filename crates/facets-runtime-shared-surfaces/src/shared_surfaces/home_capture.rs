use crate::shared_surfaces::SharedSurfacesRuntimeHost;
pub use facets_runtime_foundation::runtime_foundation::home_surface_contracts::{
    CaptureDraft, CaptureScope, SubmitCaptureRequest,
};
#[path = "home_capture/home_notification_read_mutation.rs"]
mod home_notification_read_mutation;
#[path = "home_capture/home_shell_profile_query.rs"]
mod home_shell_profile_query;

pub use home_notification_read_mutation::MarkShellNotificationReadRequest;
pub use home_shell_profile_query::ShellProfileSnapshot;

use std::sync::atomic::{AtomicU64, Ordering};

use facets_capture_parser::{
    resolve_event_end, resolve_event_schedule, resolve_reminder_trigger, resolve_task_due,
    CaptureScheduleError,
};
pub use facets_capture_parser::{CaptureEventSchedule, CaptureTaskDue};
use facets_store::{
    NewShellMutationLedgerEntry, QuickThought, ShellMutationRequest, ShellMutationScope, StoreError,
};
use serde::{Deserialize, Serialize};
use time::format_description::well_known::Rfc3339;
use time::OffsetDateTime;

use crate::{RuntimeSharedSurfaces, RuntimeStoreAccessError};
use facets_runtime_foundation::runtime_foundation::account_settings_registry::{
    load_account_settings, AccountSettings,
};

static NEXT_SHELL_STATE_GENERATION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DismissShellQuickThoughtRequest {
    pub item_id: String,
    pub client_mutation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedCapture {
    Task {
        title: String,
        due: Option<CaptureTaskDue>,
        priority: Option<String>,
    },
    Reminder {
        title: String,
        remind_at: String,
        location: Option<String>,
    },
    Event {
        title: String,
        schedule: CaptureEventSchedule,
        location: Option<String>,
    },
    Thought {
        text: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureResolutionWarning {
    DateNotUnderstood,
    SavedAsTask,
    EndTimeNotUnderstood,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedCaptureDraft {
    pub parsed: ParsedCapture,
    pub warnings: Vec<CaptureResolutionWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpaceScopedParsedCapture {
    Task {
        title: String,
        due: Option<CaptureTaskDue>,
        priority: Option<String>,
    },
    Reminder {
        title: String,
        remind_at: String,
        location: Option<String>,
    },
    Event {
        title: String,
        schedule: CaptureEventSchedule,
        location: Option<String>,
    },
}

impl TryFrom<ParsedCapture> for SpaceScopedParsedCapture {
    type Error = crate::SyncGateRefusal;

    fn try_from(parsed: ParsedCapture) -> Result<Self, Self::Error> {
        match parsed {
            ParsedCapture::Task {
                title,
                due,
                priority,
            } => Ok(Self::Task {
                title,
                due,
                priority,
            }),
            ParsedCapture::Reminder {
                title,
                remind_at,
                location,
            } => Ok(Self::Reminder {
                title,
                remind_at,
                location,
            }),
            ParsedCapture::Event {
                title,
                schedule,
                location,
            } => Ok(Self::Event {
                title,
                schedule,
                location,
            }),
            ParsedCapture::Thought { .. } => {
                Err(crate::SyncGateRefusal::CaptureThoughtIsNotSpaceScoped)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolveCaptureRequest {
    pub source_text: String,
    pub draft: CaptureDraft,
    pub now_iso: Option<String>,
    pub timezone: String,
    pub scope: CaptureScope,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCapture {
    pub space_id: facets_sync::SpaceId,
    pub source_project_id: Option<String>,
    pub timezone: String,
    pub parsed: SpaceScopedParsedCapture,
    pub warnings: Vec<CaptureResolutionWarning>,
}

impl ResolvedCapture {
    pub fn operational_mutation(
        &self,
        recurrence_json: Option<String>,
        client_mutation_id: &str,
        assignee_ids: Vec<String>,
    ) -> super::OperationalMutation {
        let entity_id = |kind: &str| {
            super::operational_entity_id_for_client_mutation(
                kind,
                self.space_id.as_str(),
                self.source_project_id.as_deref(),
                client_mutation_id,
            )
        };
        let source_project_id = self.source_project_id.clone();
        match &self.parsed {
            SpaceScopedParsedCapture::Task {
                title,
                due,
                priority,
            } => super::OperationalMutation::CreateTask {
                item_id: entity_id("task"),
                source_project_id,
                title: title.clone(),
                priority: priority.clone(),
                due: due.as_ref().map(|due| match due {
                    CaptureTaskDue::At(at) => super::OperationalTaskDue::At { at: at.clone() },
                    CaptureTaskDue::Date(date) => {
                        super::OperationalTaskDue::Date { date: date.clone() }
                    }
                }),
                recurrence_json,
                assignee_ids,
            },
            SpaceScopedParsedCapture::Event {
                title,
                schedule,
                location,
            } => super::OperationalMutation::CreateEvent {
                item_id: entity_id("event"),
                source_project_id,
                title: title.clone(),
                schedule: match schedule {
                    CaptureEventSchedule::At { start_at, end_at } => {
                        super::OperationalEventSchedule::At {
                            start_at: start_at.clone(),
                            end_at: end_at.clone(),
                            timezone: Some(self.timezone.clone()),
                        }
                    }
                    CaptureEventSchedule::Date {
                        start_date,
                        end_date,
                    } => super::OperationalEventSchedule::Date {
                        start_date: start_date.clone(),
                        end_date: end_date.clone(),
                    },
                },
                recurrence_json,
                location: location.clone(),
                assignee_ids,
            },
            SpaceScopedParsedCapture::Reminder {
                title,
                remind_at,
                location,
            } => {
                let reminder_id = entity_id("reminder");
                super::OperationalMutation::CreateReminder {
                    schedule_generation: format!("schedule:{reminder_id}:{remind_at}"),
                    reminder_id,
                    source_project_id,
                    title: title.clone(),
                    remind_at: remind_at.clone(),
                    recurrence_json,
                    location: location.clone(),
                    assignee_ids,
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordCaptureSpaceRequest {
    pub space_id: facets_sync::SpaceId,
}

pub use facets_runtime_foundation::runtime_foundation::home_surface_contracts::{
    CaptureSubmission, HomeRead, ShellStateSnapshot,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredShellMutationEnvelope {
    kind: Option<String>,
    message: String,
}

impl<H: SharedSurfacesRuntimeHost + ?Sized> RuntimeSharedSurfaces<'_, H> {
    pub fn dismiss_shell_quick_thought(
        &self,
        request: DismissShellQuickThoughtRequest,
    ) -> Result<ShellMutationSubmission, RuntimeStoreAccessError> {
        let client_mutation_id = validate_client_mutation_id(&request.client_mutation_id)?;
        let readable_space_ids = self.readable_space_ids()?;
        let ledger_request = ShellMutationRequest::new(
            ShellMutationScope::Account,
            client_mutation_id,
            "shell.quick-thought.dismiss",
            serde_json::json!([request.item_id]),
        );
        let mut store = self.quick_thought_store_lock()?;
        if let Some(stored) = store
            .load_shell_mutation_replay(&ledger_request)
            .map_err(RuntimeStoreAccessError::from)?
        {
            let stored_envelope =
                parse_stored_shell_mutation_envelope(&stored.response_envelope_json)?;
            return Ok(ShellMutationSubmission {
                message: stored_envelope.message,
                shell_state: self.shell_state_in_store(
                    store.as_mut(),
                    &readable_space_ids,
                    stored.shell_state_generation,
                )?,
            });
        }
        let generation = next_shell_state_generation();
        let now = current_iso_timestamp()?;
        let message = "Quick thought dismissed.";
        store
            .dismiss_quick_thought_with_shell_mutation(
                &request.item_id,
                &now,
                NewShellMutationLedgerEntry {
                    request: ledger_request,
                    shell_state_generation: generation,
                    response_envelope_json: stored_shell_mutation_envelope_json(None, message)?,
                },
            )
            .map_err(RuntimeStoreAccessError::from)?;
        Ok(ShellMutationSubmission {
            message: message.to_string(),
            shell_state: self.shell_state_in_store(
                store.as_mut(),
                &readable_space_ids,
                generation,
            )?,
        })
    }

    pub fn submit_capture(
        &self,
        request: SubmitCaptureRequest,
    ) -> Result<CaptureSubmission, RuntimeStoreAccessError> {
        let client_mutation_id = validate_client_mutation_id(&request.client_mutation_id)?;
        let readable_space_ids = self.readable_space_ids()?;
        let ledger_request = ShellMutationRequest::new(
            ShellMutationScope::Account,
            client_mutation_id,
            "shell.capture.submit",
            serde_json::json!([request.source_text, request.draft, request.scope]),
        );
        let mut store = self.quick_thought_store_lock()?;
        if let Some(stored) = store
            .load_shell_mutation_replay(&ledger_request)
            .map_err(RuntimeStoreAccessError::from)?
        {
            let stored_envelope =
                parse_stored_shell_mutation_envelope(&stored.response_envelope_json)?;
            return Ok(CaptureSubmission {
                kind: stored_envelope
                    .kind
                    .unwrap_or_else(|| "thought".to_string()),
                message: stored_envelope.message,
                shell_state: self.shell_state_in_store(
                    store.as_mut(),
                    &readable_space_ids,
                    stored.shell_state_generation,
                )?,
            });
        }
        let now = match request.now_iso {
            Some(now_iso) => {
                validate_rfc3339(&now_iso)?;
                now_iso
            }
            None => current_iso_timestamp()?,
        };
        let settings =
            load_account_settings(store.as_mut()).map_err(RuntimeStoreAccessError::from)?;
        let ParsedCapture::Thought { text } = parse_capture_draft(
            request.draft,
            &request.source_text,
            &now,
            &request.timezone,
            &settings,
            &|diagnostic_discard_error| {
                let diagnostic_discard_cause =
                    facets_runtime_foundation::RuntimeDiagnosticErrorClass::capture_schedule_error_diagnostic_class(
                        diagnostic_discard_error,
                    );
                self.diagnostics
                    .record_runtime_local_failure(
                        diagnostic_discard_cause.as_str(),
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        diagnostic_discard_cause,
                        false,
                    );
            },
        )?
        .parsed
        else {
            return Err(StoreError::Validation(
                facets_store::StoreValidationFailure::CaptureKindRequiresSpaceTarget,
            )
            .into());
        };
        let thought = QuickThought {
            thought_id: facets_crypto::generate_prefixed_id("thought"),
            text,
            created_at: now,
            dismissed_at: None,
        };
        let held = store
            .list_quick_thoughts()
            .map_err(RuntimeStoreAccessError::from)?;
        let fits_the_account_record = facets_runtime_foundation::AccountRecordContents::encode(
            &facets_runtime_foundation::QuickThoughtsContents::from_thoughts(
                held.into_iter().chain(std::iter::once(thought.clone())),
            ),
        )
        .is_ok_and(|encoded| {
            encoded.len() <= facets_crypto::ACCOUNT_SEALED_RECORD_MAX_PLAINTEXT_BYTES
        });
        if !fits_the_account_record {
            return Err(
                StoreError::Validation(facets_store::StoreValidationFailure::TooLong(
                    facets_store::StoreValidationField::Text,
                ))
                .into(),
            );
        }
        let generation = next_shell_state_generation();
        let kind = "thought";
        let message = "Captured quick thought.";
        store
            .capture_quick_thought_with_shell_mutation(
                thought,
                NewShellMutationLedgerEntry {
                    request: ledger_request,
                    shell_state_generation: generation,
                    response_envelope_json: stored_shell_mutation_envelope_json(
                        Some(kind),
                        message,
                    )?,
                },
            )
            .map_err(RuntimeStoreAccessError::from)?;
        Ok(CaptureSubmission {
            kind: kind.to_string(),
            message: message.to_string(),
            shell_state: self.shell_state_in_store(
                store.as_mut(),
                &readable_space_ids,
                generation,
            )?,
        })
    }

    fn quick_thought_store_lock(
        &self,
    ) -> Result<
        facets_runtime_foundation::bootstrap::main_store_access::MainStoreGuard<'_>,
        RuntimeStoreAccessError,
    > {
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)
    }

    fn readable_space_ids(
        &self,
    ) -> Result<std::collections::BTreeSet<facets_sync::SpaceId>, RuntimeStoreAccessError> {
        self.host.ensure_local_store_open()?;
        self.host.readable_space_ids()
    }

    pub fn load_home_read(&self) -> Result<HomeRead, RuntimeStoreAccessError> {
        let readable_space_ids = self.readable_space_ids()?;
        home_read_in_store(
            self.quick_thought_store_lock()?.as_mut(),
            &readable_space_ids,
        )
    }

    fn shell_state_in_store(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        readable_space_ids: &std::collections::BTreeSet<facets_sync::SpaceId>,
        shell_state_generation: u64,
    ) -> Result<ShellStateSnapshot, RuntimeStoreAccessError> {
        Ok(ShellStateSnapshot {
            shell_state_generation,
            home: home_read_in_store(store, readable_space_ids)?,
        })
    }

    pub fn resolve_capture(
        &self,
        request: ResolveCaptureRequest,
    ) -> Result<ResolvedCapture, RuntimeStoreAccessError> {
        self.host.ensure_local_store_open()?;
        let now = match request.now_iso {
            Some(now_iso) => {
                validate_rfc3339(&now_iso)?;
                now_iso
            }
            None => current_iso_timestamp()?,
        };
        let settings = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(RuntimeStoreAccessError::Store)?;
            load_account_settings(store.as_mut()).map_err(RuntimeStoreAccessError::from)?
        };
        let timezone = settings.effective_time_zone(&request.timezone);
        let ParsedCaptureDraft { parsed, warnings } = parse_capture_draft(
            request.draft,
            &request.source_text,
            &now,
            &request.timezone,
            &settings,
            &|diagnostic_discard_error| {
                let diagnostic_discard_cause =
                    facets_runtime_foundation::RuntimeDiagnosticErrorClass::capture_schedule_error_diagnostic_class(
                        diagnostic_discard_error,
                    );
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_cause.as_str(),
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_cause,
                    false,
                );
            },
        )?;
        let parsed = SpaceScopedParsedCapture::try_from(parsed).map_err(|reason| {
            RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason,
            }
        })?;
        let target = self.resolve_operational_capture_target(&request.scope)?;
        self.authorize_capture_target(&target)?;
        Ok(ResolvedCapture {
            space_id: target.space_id,
            source_project_id: target.source_project_id,
            timezone,
            parsed,
            warnings,
        })
    }

    pub fn record_capture_into_space(
        &self,
        request: RecordCaptureSpaceRequest,
    ) -> Result<(), RuntimeStoreAccessError> {
        self.host.ensure_local_store_open()?;
        let target = CaptureTarget {
            space_id: request.space_id,
            source_project_id: None,
        };
        self.authorize_capture_target(&target)?;
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .record_capture_into_space(&target.space_id)
            .map_err(RuntimeStoreAccessError::from)
    }

    fn resolve_operational_capture_target(
        &self,
        scope: &CaptureScope,
    ) -> Result<CaptureTarget, RuntimeStoreAccessError> {
        match scope {
            CaptureScope::Space { space_id } => Ok(CaptureTarget {
                space_id: space_id.clone(),
                source_project_id: None,
            }),
            CaptureScope::Project {
                space_id,
                project_id,
            } => Ok(CaptureTarget {
                space_id: space_id.clone(),
                source_project_id: Some(project_id.clone()),
            }),
            CaptureScope::DefaultSpace => Ok(CaptureTarget {
                space_id: self.capture_default_space()?.ok_or_else(|| {
                    RuntimeStoreAccessError::SyncGateFailed {
                        state: self.authority.state(),
                        reason: crate::SyncGateRefusal::CaptureDefaultSpaceUnavailable,
                    }
                })?,
                source_project_id: None,
            }),
        }
    }

    pub fn capture_default_space(
        &self,
    ) -> Result<Option<facets_sync::SpaceId>, RuntimeStoreAccessError> {
        let publishable = self
            .host
            .capture_target_spaces_read_model()?
            .spaces
            .into_iter()
            .filter(|space| space.can_publish)
            .map(|space| space.space_id)
            .collect::<Vec<_>>();
        let most_recent_first = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .list_capture_spaces_most_recent_first()
            .map_err(RuntimeStoreAccessError::from)?;
        Ok(most_recent_first
            .into_iter()
            .map(facets_sync::SpaceId::from)
            .find(|space_id| publishable.contains(space_id)))
    }

    fn authorize_capture_target(
        &self,
        target: &CaptureTarget,
    ) -> Result<(), RuntimeStoreAccessError> {
        self.host.authorize_local_binding_scope(&target.space_id)?;
        let Some(project_id) = target.source_project_id.as_deref() else {
            return Ok(());
        };
        facets_store::require_host_project_in_space(
            &mut **self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(RuntimeStoreAccessError::Store)?,
            &target.space_id,
            project_id,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CaptureTarget {
    space_id: facets_sync::SpaceId,
    source_project_id: Option<String>,
}

fn parse_capture_draft(
    draft: CaptureDraft,
    source_text: &str,
    now_iso: &str,
    device_timezone: &str,
    settings: &AccountSettings,
    observe_schedule_failure: &dyn Fn(CaptureScheduleError),
) -> Result<ParsedCaptureDraft, RuntimeStoreAccessError> {
    parse_rfc3339_timestamp(now_iso)?;
    let timezone = settings.effective_time_zone(device_timezone);
    let timezone = timezone.as_str();
    let resolver_settings = &settings.capture_settings();
    let understood = |parsed| {
        Ok(ParsedCaptureDraft {
            parsed,
            warnings: Vec::new(),
        })
    };
    match draft {
        CaptureDraft::Thought { text } => {
            let text = trimmed_required(&text).or_else(|_| trimmed_required(source_text))?;
            understood(ParsedCapture::Thought { text })
        }
        CaptureDraft::Task {
            title,
            due_at,
            due_date,
            due_date_text,
            due_time_text,
            priority,
        } => {
            let title = trimmed_required(&title)?;
            let priority = normalize_priority(priority)?;
            match resolve_task_due(
                due_at.as_deref(),
                due_date.as_deref(),
                due_date_text.as_deref(),
                due_time_text.as_deref(),
                Some(now_iso),
                timezone,
                resolver_settings,
                observe_schedule_failure,
            ) {
                Ok(due) => understood(ParsedCapture::Task {
                    title,
                    due,
                    priority,
                }),
                Err(CaptureScheduleError::TextNotUnderstood) => Ok(ParsedCaptureDraft {
                    parsed: ParsedCapture::Task {
                        title: title_keeping_unread_text(
                            title,
                            &[due_date_text.as_deref(), due_time_text.as_deref()],
                        ),
                        due: None,
                        priority,
                    },
                    warnings: vec![CaptureResolutionWarning::DateNotUnderstood],
                }),
                Err(error) => Err(capture_schedule_error(error)),
            }
        }
        CaptureDraft::Reminder {
            title,
            remind_at,
            remind_at_text,
            location,
        } => {
            let title = trimmed_required(&title)?;
            match resolve_reminder_trigger(
                remind_at.as_deref(),
                remind_at_text.as_deref(),
                Some(now_iso),
                timezone,
                resolver_settings,
                observe_schedule_failure,
            ) {
                Ok(remind_at) => understood(ParsedCapture::Reminder {
                    title,
                    remind_at,
                    location: trim_optional(location),
                }),
                Err(
                    CaptureScheduleError::TextNotUnderstood
                    | CaptureScheduleError::TimestampRequired,
                ) => Ok(saved_as_task(
                    title_keeping_unread_text(
                        title,
                        &[remind_at_text.as_deref(), location.as_deref()],
                    ),
                    Vec::new(),
                )),
                Err(error) => Err(capture_schedule_error(error)),
            }
        }
        CaptureDraft::Event {
            title,
            start_at,
            end_at,
            start_date,
            end_date,
            date_text,
            time_text,
            end_time_text,
            duration_minutes,
            location,
        } => {
            let title = trimmed_required(&title)?;
            let schedule = match resolve_event_schedule(
                start_at.as_deref(),
                start_date.as_deref(),
                end_date.as_deref(),
                date_text.as_deref(),
                time_text.as_deref(),
                Some(now_iso),
                timezone,
                resolver_settings,
                observe_schedule_failure,
            ) {
                Ok(schedule) => schedule,
                Err(
                    CaptureScheduleError::TextNotUnderstood
                    | CaptureScheduleError::TimestampRequired,
                ) => {
                    return Ok(saved_as_task(
                        title_keeping_unread_text(
                            title,
                            &[
                                date_text.as_deref(),
                                time_text.as_deref(),
                                end_time_text.as_deref(),
                                location.as_deref(),
                            ],
                        ),
                        Vec::new(),
                    ))
                }
                Err(error) => return Err(capture_schedule_error(error)),
            };
            let unread_end = || {
                (
                    title_keeping_unread_text(title.clone(), &[end_time_text.as_deref()]),
                    vec![CaptureResolutionWarning::EndTimeNotUnderstood],
                )
            };
            let (title, schedule, warnings) = match schedule {
                CaptureEventSchedule::At { start_at, .. } => match resolve_event_end(
                    end_at.as_deref(),
                    end_time_text.as_deref(),
                    duration_minutes,
                    &start_at,
                    timezone,
                    resolver_settings,
                    observe_schedule_failure,
                ) {
                    Ok(end_at) => (
                        title,
                        CaptureEventSchedule::At { start_at, end_at },
                        Vec::new(),
                    ),
                    Err(CaptureScheduleError::TextNotUnderstood) => {
                        let (title, warnings) = unread_end();
                        (
                            title,
                            CaptureEventSchedule::At {
                                start_at,
                                end_at: None,
                            },
                            warnings,
                        )
                    }
                    Err(error) => return Err(capture_schedule_error(error)),
                },
                all_day @ CaptureEventSchedule::Date { .. } => {
                    if end_time_text
                        .as_deref()
                        .is_some_and(|text| !text.trim().is_empty())
                    {
                        let (title, warnings) = unread_end();
                        (title, all_day, warnings)
                    } else {
                        (title, all_day, Vec::new())
                    }
                }
            };
            Ok(ParsedCaptureDraft {
                parsed: ParsedCapture::Event {
                    title,
                    schedule,
                    location: trim_optional(location),
                },
                warnings,
            })
        }
    }
}

fn saved_as_task(title: String, mut warnings: Vec<CaptureResolutionWarning>) -> ParsedCaptureDraft {
    warnings.push(CaptureResolutionWarning::SavedAsTask);
    ParsedCaptureDraft {
        parsed: ParsedCapture::Task {
            title,
            due: None,
            priority: None,
        },
        warnings,
    }
}

fn title_keeping_unread_text(title: String, unread: &[Option<&str>]) -> String {
    unread
        .iter()
        .flatten()
        .map(|text| text.trim())
        .filter(|text| !text.is_empty() && !title.contains(*text))
        .fold(title.clone(), |kept, text| format!("{kept} {text}"))
}

fn trimmed_required(value: &str) -> Result<String, RuntimeStoreAccessError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(StoreError::Validation(
            facets_store::StoreValidationFailure::CaptureTextRequired,
        )
        .into());
    }
    Ok(trimmed.to_string())
}

fn trim_optional(value: Option<String>) -> Option<String> {
    value.and_then(|text| {
        let trimmed = text.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    })
}

fn normalize_priority(value: Option<String>) -> Result<Option<String>, RuntimeStoreAccessError> {
    let Some(priority) = trim_optional(value) else {
        return Ok(None);
    };
    match priority.as_str() {
        "high" | "medium" | "low" => Ok(Some(priority)),
        _ => Err(StoreError::Validation(
            facets_store::StoreValidationFailure::CapturePriorityInvalid,
        )
        .into()),
    }
}

fn capture_schedule_error(error: CaptureScheduleError) -> RuntimeStoreAccessError {
    let failure = match error {
        CaptureScheduleError::TimestampRequired => {
            facets_store::StoreValidationFailure::CaptureTimestampRequired
        }
        CaptureScheduleError::TimestampInvalid
        | CaptureScheduleError::DateParse(_)
        | CaptureScheduleError::Rfc3339Probe(_)
        | CaptureScheduleError::PreviewTaskDate(_)
        | CaptureScheduleError::PreviewReminderLocal(_)
        | CaptureScheduleError::TimezoneUnknown
        | CaptureScheduleError::UtcYearOutOfRange
        | CaptureScheduleError::DateYearOutOfRange
        | CaptureScheduleError::EventEndBeforeStart => {
            facets_store::StoreValidationFailure::CaptureTimestampInvalid
        }
        CaptureScheduleError::TextNotUnderstood | CaptureScheduleError::WallClockDstGap => {
            facets_store::StoreValidationFailure::CaptureScheduleTextNotUnderstood
        }
    };
    StoreError::Validation(failure).into()
}

fn parse_rfc3339_timestamp(value: &str) -> Result<OffsetDateTime, RuntimeStoreAccessError> {
    OffsetDateTime::parse(value, &Rfc3339).map_err(|_| {
        StoreError::Validation(facets_store::StoreValidationFailure::CaptureNowInvalid).into()
    })
}

fn validate_rfc3339(value: &str) -> Result<(), RuntimeStoreAccessError> {
    OffsetDateTime::parse(value, &Rfc3339)
        .map(|_| ())
        .map_err(|_| {
            StoreError::Validation(facets_store::StoreValidationFailure::CaptureTimestampInvalid)
                .into()
        })
}

fn validate_client_mutation_id(
    value: &str,
) -> Result<facets_crypto::ClientMutationId, RuntimeStoreAccessError> {
    let Ok(client_mutation_id) = facets_crypto::ClientMutationId::parse(value) else {
        return Err(StoreError::EmptyClientMutationId.into());
    };
    Ok(client_mutation_id)
}

fn current_iso_timestamp() -> Result<String, StoreError> {
    OffsetDateTime::from(facets_clock_entropy::wall_now())
        .format(&Rfc3339)
        .map_err(|_| StoreError::TimeFormat)
}

fn stored_shell_mutation_envelope_json(
    kind: Option<&str>,
    message: &str,
) -> Result<String, RuntimeStoreAccessError> {
    serde_json::to_string(&StoredShellMutationEnvelope {
        kind: kind.map(str::to_string),
        message: message.to_string(),
    })
    .map_err(|_| {
        StoreError::Serialization(
            facets_store::StoreSerializationFailure::ShellMutationEnvelopeEncode,
        )
        .into()
    })
}

fn parse_stored_shell_mutation_envelope(
    value: &str,
) -> Result<StoredShellMutationEnvelope, RuntimeStoreAccessError> {
    serde_json::from_str(value).map_err(|_| {
        StoreError::Serialization(
            facets_store::StoreSerializationFailure::ShellMutationEnvelopeDecode,
        )
        .into()
    })
}

fn next_shell_state_generation() -> u64 {
    NEXT_SHELL_STATE_GENERATION
        .fetch_add(1, Ordering::Relaxed)
        .saturating_add(1)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellMutationSubmission {
    pub message: String,
    pub shell_state: ShellStateSnapshot,
}

fn home_read_in_store(
    store: &mut dyn crate::LocalRuntimeStore,
    readable_space_ids: &std::collections::BTreeSet<facets_sync::SpaceId>,
) -> Result<HomeRead, RuntimeStoreAccessError> {
    Ok(HomeRead {
        notifications: store
            .list_account_notifications()
            .map_err(RuntimeStoreAccessError::from)?
            .into_iter()
            .filter(|notification| {
                notification
                    .space_id
                    .as_ref()
                    .is_none_or(|space_id| readable_space_ids.contains(space_id))
            })
            .collect(),
        quick_thoughts: store
            .list_quick_thoughts()
            .map_err(RuntimeStoreAccessError::from)?
            .into_iter()
            .filter(|thought| thought.dismissed_at.is_none())
            .collect(),
    })
}
