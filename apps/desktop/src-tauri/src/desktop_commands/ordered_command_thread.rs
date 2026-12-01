use std::panic::AssertUnwindSafe;
use std::sync::{mpsc, Arc};

use tauri::ipc::Invoke;
use tauri::Runtime;

const MACOS_MAIN_THREAD_STACK_BYTES: usize = 8 * 1024 * 1024;

type OrderedWork = Box<dyn FnOnce() + Send>;

pub(crate) struct OrderedCommandThread {
    work: mpsc::Sender<OrderedWork>,
}

impl OrderedCommandThread {
    pub(crate) fn start() -> Self {
        let (work, receiver) = mpsc::channel::<OrderedWork>();
        std::thread::Builder::new()
            .name("facets-ordered-commands".to_string())
            .stack_size(MACOS_MAIN_THREAD_STACK_BYTES)
            .spawn(move || {
                for work in receiver {
                    std::panic::catch_unwind(AssertUnwindSafe(work))
                        .unwrap_or_else(|_| std::process::abort());
                }
            })
            .expect("spawn ordered command thread");
        Self { work }
    }

    pub(super) fn invoke_handler<R, H>(
        &self,
        handler: H,
    ) -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static
    where
        R: Runtime,
        H: Fn(Invoke<R>) -> bool + Send + Sync + 'static,
    {
        let handler = Arc::new(handler);
        let work = self.work.clone();
        move |invoke| {
            let handler = Arc::clone(&handler);
            run_in_order(
                &work,
                Box::new(move || {
                    let resolver = invoke.resolver.clone();
                    let command = invoke.message.command().to_string();
                    if !handler(invoke) {
                        resolver.reject(format!("Command {command} not found"));
                    }
                }),
            );
            true
        }
    }

    pub(crate) async fn accepted_commands_finished(&self) {
        let (finished, accepted_commands_finished) = tokio::sync::oneshot::channel();
        run_in_order(
            &self.work,
            Box::new(move || {
                let _ = finished.send(());
            }),
        );
        let _ = accepted_commands_finished.await;
    }
}

fn run_in_order(work: &mpsc::Sender<OrderedWork>, job: OrderedWork) {
    if let Err(mpsc::SendError(job)) = work.send(job) {
        job();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::time::Duration;
    use tauri::ipc::{InvokeResponse, InvokeResponseBody};
    use tauri::test::{mock_builder, mock_context, noop_assets, MockRuntime, INVOKE_KEY};
    use tauri::webview::InvokeRequest;
    use tauri::{Listener, Manager, WebviewWindowBuilder};

    const EXPORT_TO_NATIVE_FILE: &str = "facets_documents_export_markdown_to_native_file";
    const SAVE_DOCUMENT_UPDATE: &str = "facets_documents_save_document_update";
    const PENDING_SAVES_FLUSHED: &str = "facets_window_pending_saves_flushed";
    const WINDOW_ASKED_TO_SAVE: &str = "window asked to save";

    fn send(
        webview: &tauri::WebviewWindow<MockRuntime>,
        command: &str,
        body: serde_json::Value,
    ) -> mpsc::Receiver<InvokeResponse> {
        let (tx, rx) = mpsc::channel();
        webview.as_ref().clone().on_message(
            InvokeRequest {
                cmd: command.into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: "tauri://localhost".parse().unwrap(),
                body: tauri::ipc::InvokeBody::Json(body),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
            Box::new(move |_webview, _command, response, _callback, _error| {
                let _ = tx.send(response);
            }),
        );
        rx
    }

    fn answer(response: &mpsc::Receiver<InvokeResponse>) -> Result<String, String> {
        match response.recv_timeout(Duration::from_secs(5)).unwrap() {
            InvokeResponse::Ok(InvokeResponseBody::Json(json)) => Ok(json),
            InvokeResponse::Ok(InvokeResponseBody::Raw(raw)) => Ok(String::from_utf8(raw).unwrap()),
            InvokeResponse::Err(error) => Err(error.0.to_string()),
        }
    }

    #[test]
    fn commands_dialogs_quit_and_lock_are_served_in_arrival_order_without_blocking_the_delivering_thread(
    ) {
        let directory = tempfile::tempdir().expect("ordered command test directory should exist");
        let completed = Arc::new(Mutex::new(Vec::<(String, Option<String>)>::new()));
        let (release_slow, slow_gate) = mpsc::channel::<()>();
        let slow_gate = Mutex::new(slow_gate);
        let (slow_started, slow_running) = mpsc::channel::<()>();
        let record = {
            let completed = Arc::clone(&completed);
            move |command: &str, thread: Option<String>| {
                completed
                    .lock()
                    .unwrap()
                    .push((command.to_string(), thread));
            }
        };
        let handler_record = record.clone();
        let ordered = OrderedCommandThread::start();
        let app = mock_builder()
            .manage(super::super::tests::live_markdown_runtime(&directory))
            .manage(crate::shell::WindowSaveFlush::default())
            .invoke_handler(
                ordered.invoke_handler(super::super::refuse_commands_while_locked(
                    move |invoke: Invoke<MockRuntime>| {
                        let command = invoke.message.command().to_string();
                        let thread = std::thread::current().name().map(str::to_string);
                        match command.as_str() {
                            "slow_store_command" => {
                                let _ = slow_started.send(());
                                slow_gate.lock().unwrap().recv().expect("slow released");
                            }
                            "fast_store_command" | EXPORT_TO_NATIVE_FILE | SAVE_DOCUMENT_UPDATE => {
                            }
                            PENDING_SAVES_FLUSHED => {
                                handler_record(&command, thread);
                                let request_id = match invoke.message.payload() {
                                    tauri::ipc::InvokeBody::Json(body) => {
                                        body["requestId"].as_u64()
                                    }
                                    tauri::ipc::InvokeBody::Raw(_) => None,
                                }
                                .expect("the confirmation carries its request id");
                                invoke
                                    .message
                                    .webview_ref()
                                    .state::<crate::shell::WindowSaveFlush>()
                                    .confirm(request_id);
                                invoke.resolver.resolve(());
                                return true;
                            }
                            _ => return false,
                        }
                        handler_record(&command, thread);
                        invoke.resolver.resolve(command);
                        true
                    },
                )),
            )
            .manage(ordered)
            .build(mock_context(noop_assets()))
            .unwrap();
        let webview = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let window_saves = Arc::new(Mutex::new(Vec::new()));
        {
            let webview = webview.clone();
            let window_saves = Arc::clone(&window_saves);
            let record = record.clone();
            app.listen_any(crate::shell::FLUSH_PENDING_SAVES_EVENT, move |event| {
                let request_id: u64 =
                    serde_json::from_str(event.payload()).expect("the request id should be JSON");
                record(WINDOW_ASKED_TO_SAVE, None);
                window_saves.lock().unwrap().push((
                    send(&webview, SAVE_DOCUMENT_UPDATE, serde_json::Value::Null),
                    send(
                        &webview,
                        PENDING_SAVES_FLUSHED,
                        serde_json::json!({ "requestId": request_id }),
                    ),
                ));
            });
        }
        let quit = |app: &tauri::App<MockRuntime>| {
            let (saved, save_finished) = mpsc::channel();
            let app = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                crate::shell::save_window_batch_before_close(&app).await;
                let _ = saved.send(());
            });
            save_finished
        };

        let delivering_webview = webview.clone();
        let (delivered, deliveries) = mpsc::channel();
        std::thread::Builder::new()
            .name("ipc-delivery".to_string())
            .spawn(move || {
                for command in [
                    "slow_store_command",
                    "fast_store_command",
                    "missing_store_command",
                    EXPORT_TO_NATIVE_FILE,
                ] {
                    delivered
                        .send(send(&delivering_webview, command, serde_json::Value::Null))
                        .unwrap();
                }
            })
            .unwrap();
        let deliver = || {
            deliveries
                .recv_timeout(Duration::from_secs(5))
                .expect("the delivering thread returns while the slow store command still runs")
        };
        let slow = deliver();
        let fast = deliver();
        let unknown = deliver();
        let export = deliver();
        slow_running
            .recv_timeout(Duration::from_secs(5))
            .expect("the slow store command starts");
        let quit_saved = quit(&app);

        assert!(
            export.recv_timeout(Duration::from_millis(200)).is_err(),
            "a native-dialog command must not overtake an earlier command still running"
        );
        assert!(
            fast.try_recv().is_err() && quit_saved.try_recv().is_err(),
            "neither a later command nor quit may overtake an earlier command still running"
        );
        assert!(
            window_saves.lock().unwrap().is_empty(),
            "quit asks the window to save only after the accepted commands finish, so they cannot use up the window's time to confirm"
        );
        release_slow.send(()).unwrap();

        for (response, expected) in [
            (&slow, "slow_store_command"),
            (&fast, "fast_store_command"),
            (&export, EXPORT_TO_NATIVE_FILE),
        ] {
            assert_eq!(answer(response), Ok(format!("\"{expected}\"")));
        }
        assert!(answer(&unknown)
            .unwrap_err()
            .contains("missing_store_command not found"));
        quit_saved.recv_timeout(Duration::from_secs(2)).expect(
            "the window's confirmation reaches the waiting quit through the same queue, inside the 3 s limit",
        );

        let held = send(&webview, "slow_store_command", serde_json::Value::Null);
        let refused = send(&webview, "fast_store_command", serde_json::Value::Null);
        let allowed = send(&webview, SAVE_DOCUMENT_UPDATE, serde_json::Value::Null);
        slow_running
            .recv_timeout(Duration::from_secs(5))
            .expect("the held command starts before Lock");
        let runtime = app.state::<facets_runtime::FacetsRuntime>();
        assert_eq!(
            facets_host::UnlockOrchestrator::default()
                .lock_presentation(&runtime)
                .status,
            facets_runtime::RuntimeCommandStatus::Applied
        );
        assert!(runtime.authority().presentation_locked());
        release_slow.send(()).unwrap();
        assert_eq!(answer(&held), Ok("\"slow_store_command\"".to_string()));
        assert_eq!(
            answer(&refused),
            Err(format!("\"{}\"", facets_host::LOCKED_COMMAND_REFUSAL)),
            "a command accepted before Lock but run after it meets the Lock gate"
        );
        assert_eq!(answer(&allowed), Ok(format!("\"{SAVE_DOCUMENT_UPDATE}\"")));
        quit(&app).recv_timeout(Duration::from_secs(2)).expect(
            "behind Lock the window's saves and its confirmation still pass the gate, so quit is not held for the limit",
        );

        for (save, flushed) in window_saves.lock().unwrap().iter() {
            assert_eq!(answer(save), Ok(format!("\"{SAVE_DOCUMENT_UPDATE}\"")));
            assert_eq!(answer(flushed), Ok("null".to_string()));
        }
        assert_eq!(
            *completed.lock().unwrap(),
            [
                ("slow_store_command", true),
                ("fast_store_command", true),
                (EXPORT_TO_NATIVE_FILE, true),
                (WINDOW_ASKED_TO_SAVE, false),
                (SAVE_DOCUMENT_UPDATE, true),
                (PENDING_SAVES_FLUSHED, true),
                ("slow_store_command", true),
                (SAVE_DOCUMENT_UPDATE, true),
                (WINDOW_ASKED_TO_SAVE, false),
                (SAVE_DOCUMENT_UPDATE, true),
                (PENDING_SAVES_FLUSHED, true),
            ]
            .map(|(command, on_ordered_thread)| (
                command.to_string(),
                on_ordered_thread.then(|| "facets-ordered-commands".to_string())
            ))
        );
    }
}
