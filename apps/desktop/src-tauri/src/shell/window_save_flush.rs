use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, Runtime};

pub(crate) const FLUSH_PENDING_SAVES_EVENT: &str = "facets://flush-pending-saves";
const WINDOW_SAVE_FLUSH_LIMIT: Duration = Duration::from_secs(3);

#[derive(Default)]
pub(crate) struct WindowSaveFlush {
    next_request_id: AtomicU64,
    waiting: Mutex<HashMap<u64, tokio::sync::oneshot::Sender<()>>>,
}

impl WindowSaveFlush {
    fn begin(&self) -> (u64, tokio::sync::oneshot::Receiver<()>) {
        let request_id = self.next_request_id.fetch_add(1, Ordering::Relaxed) + 1;
        let (confirm, confirmed) = tokio::sync::oneshot::channel();
        self.waiting().insert(request_id, confirm);
        (request_id, confirmed)
    }

    pub(crate) fn confirm(&self, request_id: u64) {
        if let Some(confirm) = self.waiting().remove(&request_id) {
            let _ = confirm.send(());
        }
    }

    fn forget(&self, request_id: u64) {
        self.waiting().remove(&request_id);
    }

    fn waiting(&self) -> std::sync::MutexGuard<'_, HashMap<u64, tokio::sync::oneshot::Sender<()>>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(crate) async fn save_window_batch_before_close<R: Runtime>(app: &AppHandle<R>) {
    app.state::<crate::desktop_commands::OrderedCommandThread>()
        .accepted_commands_finished()
        .await;
    let Some(window) = app.get_webview_window(super::window_routing::MAIN_WINDOW_LABEL) else {
        return;
    };
    let flush = app.state::<WindowSaveFlush>();
    let (request_id, confirmed) = flush.begin();
    if window.emit(FLUSH_PENDING_SAVES_EVENT, request_id).is_ok() {
        let _ = facets_clock_entropy::timeout(WINDOW_SAVE_FLUSH_LIMIT, confirmed).await;
    }
    flush.forget(request_id);
}

pub(crate) async fn save_and_hide_main_window<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    save_window_batch_before_close(app).await;
    if let Some(window) = app.get_webview_window(super::window_routing::MAIN_WINDOW_LABEL) {
        window.hide()?;
        app.state::<facets_runtime::FacetsRuntime>()
            .background()
            .background_detach_window(window.label());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::Listener;

    #[tokio::test]
    async fn closing_waits_for_the_window_to_confirm_its_saves_and_never_past_the_limit() {
        let app = tauri::test::mock_app();
        app.manage(WindowSaveFlush::default());
        app.manage(crate::desktop_commands::OrderedCommandThread::start());
        let started = facets_clock_entropy::monotonic_now();
        save_window_batch_before_close(app.handle()).await;
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "with no window there is no batch to wait for"
        );

        let _window = tauri::WebviewWindowBuilder::new(
            &app,
            super::super::window_routing::MAIN_WINDOW_LABEL,
            tauri::WebviewUrl::default(),
        )
        .build()
        .expect("the main window should build");
        let started = facets_clock_entropy::monotonic_now();
        save_window_batch_before_close(app.handle()).await;
        let unanswered = started.elapsed();
        assert!(
            unanswered >= WINDOW_SAVE_FLUSH_LIMIT
                && unanswered < WINDOW_SAVE_FLUSH_LIMIT + Duration::from_secs(1),
            "a window that never confirms holds the close for the limit, no longer: {unanswered:?}"
        );

        let confirming = app.handle().clone();
        app.listen_any(FLUSH_PENDING_SAVES_EVENT, move |event| {
            let request_id: u64 =
                serde_json::from_str(event.payload()).expect("the request id should be JSON");
            confirming.state::<WindowSaveFlush>().confirm(request_id);
        });
        let directory = tempfile::tempdir().unwrap();
        let (runtime, grant) = facets_runtime::ScriptedPlatformUnlockKey::new(95)
            .onboarded_runtime_with_space("Reminders", |provider| {
                facets_runtime::FacetsRuntime::test_fixture_locked_with_persisted_store_provider_and_account_provider(
                    directory.path().join("hidden-projector.sqlcipher"), provider,
                    facets_runtime::MockAccountVerificationProvider::verified(),
                ).unwrap()
            }).unwrap();
        runtime.background().background_attach_window("main");
        app.manage(runtime);
        save_and_hide_main_window(app.handle()).await.unwrap();
        let hidden = app
            .get_webview_window("main")
            .expect("close must retain the projector's webview");
        assert_eq!(hidden.label(), "main");
        let runtime = app.state::<facets_runtime::FacetsRuntime>();
        assert!(runtime
            .background()
            .background_kernel_status()
            .unwrap()
            .attached_windows
            .is_empty());
        for intents in [
            vec![facets_runtime::SpaceReminderIntent {
                reminder_id: "peer-reminder".into(),
                source_project_id: None,
                title: "Peer reminder".into(),
                remind_at: "2026-11-02T14:00:00Z".into(),
                schedule_generation: "peer-generation".into(),
                recurrence_json: None,
            }],
            vec![],
        ] {
            let deleting = intents.is_empty();
            runtime
                .background()
                .background_replace_space_reminder_intents(
                    &grant.space_id,
                    0,
                    grant.accepted_epoch,
                    &format!("hidden-projection-{deleting}"),
                    intents,
                )
                .unwrap();
            runtime
                .background()
                .resume_background_reminders_after_unlock()
                .unwrap();
            let actions = runtime.background().background_take_pending_actions();
            assert!(actions.iter().any(|action| if deleting {
                matches!(
                    action,
                    facets_runtime::BackgroundPlatformAction::CancelReminder(_)
                )
            } else {
                matches!(
                    action,
                    facets_runtime::BackgroundPlatformAction::ScheduleReminder(_)
                )
            }));
        }
        save_window_batch_before_close(app.handle()).await;
        assert!(app.get_webview_window("main").is_some());
        assert!(app.state::<WindowSaveFlush>().waiting().is_empty());
    }
}
