use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use facets_runtime::{
    BackgroundNotificationHandoff, BackgroundReminderDeliveryRequest,
    BackgroundReminderScheduleRequest, FacetsRuntime, NativeHostHandoffLease,
};
use tauri::{AppHandle, Manager, Wry};

use crate::shell::{
    emit_background_status, emit_runtime_status, route_background_notification_click,
};

pub(crate) type DesktopAppHandle = AppHandle<Wry>;

#[derive(Clone)]
pub(crate) struct BackgroundNotificationHost {
    inner: Arc<BackgroundNotificationHostInner>,
}

struct BackgroundNotificationHostInner {
    bridge: Arc<dyn BackgroundNotificationBridge>,
    wakeups: Mutex<Option<tokio::sync::mpsc::UnboundedSender<()>>>,
    held_actions: Mutex<Vec<(String, facets_ipc::ReminderAlertActionDto)>>,
}

pub(crate) use facets_runtime::BackgroundNotificationAuthorization as NotificationAuthorization;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NotificationDeliveryOutcome {
    Delivered,
    Finished,
    Retryable,
}

pub(crate) type AuthorizationAnswer = Box<dyn FnOnce(NotificationAuthorization) + Send>;

pub(crate) use super::background_notification_submission::SubmissionConfirmation;

pub(crate) trait BackgroundNotificationBridge: Send + Sync {
    fn authorize(&self, on_answer: AuthorizationAnswer) -> NotificationAuthorization;

    fn submit(
        &self,
        handoff: &NativeHostHandoffLease<'_>,
        content: &BackgroundReminderDeliveryRequest,
    ) -> Result<SubmissionConfirmation, &'static str>;

    fn withdraw_pending(&self);

    fn clear_reminder(&self, notification_id: &str) -> Result<(), &'static str>;

    fn time_zone(&self) -> String {
        "UTC".to_string()
    }

    fn twenty_four_hour(&self) -> bool {
        false
    }
}

impl BackgroundNotificationHost {
    pub(crate) fn new(app: &DesktopAppHandle) -> Result<Self, &'static str> {
        let bridge = build_background_notification_bridge(app)?;
        let withdrawing_bridge = Arc::clone(&bridge);
        app.state::<FacetsRuntime>()
            .background()
            .background_install_pending_notification_withdrawal(Arc::new(move || {
                withdrawing_bridge.withdraw_pending();
            }));
        Ok(Self {
            inner: Arc::new(BackgroundNotificationHostInner {
                bridge,
                wakeups: Mutex::new(None),
                held_actions: Mutex::new(Vec::new()),
            }),
        })
    }

    pub(crate) fn sync_runtime_actions<R: tauri::Runtime>(&self, app: &AppHandle<R>) {
        self.apply_held_actions(app);
        self.wake_worker(app);
    }

    fn held_actions(
        &self,
    ) -> std::sync::MutexGuard<'_, Vec<(String, facets_ipc::ReminderAlertActionDto)>> {
        self.inner
            .held_actions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn apply_held_actions<R: tauri::Runtime>(&self, app: &AppHandle<R>) {
        let held = std::mem::take(&mut *self.held_actions());
        let runtime = app.state::<FacetsRuntime>();
        if held.is_empty() {
            return;
        }
        if !runtime.main_store_is_open() || runtime.authority().presentation_locked() {
            self.held_actions().extend(held);
            return;
        }
        for (notification_id, action) in held {
            match runtime
                .background()
                .background_reminder_occurrence(&notification_id)
            {
                Ok(Some((space_id, reminder_id, occurrence))) => {
                    facets_ipc::apply_reminder_alert_action(
                        &runtime,
                        facets_ipc::ReminderAlertActionRequestDto {
                            space_id,
                            reminder_id,
                            occurrence,
                            action,
                        },
                    );
                }
                Ok(None) => {}
                Err(denied) => {
                    drop(denied);
                    self.held_actions().push((notification_id, action));
                }
            }
        }
    }

    pub(crate) fn handle_click(&self, app: &DesktopAppHandle, notification_id: &str) {
        let runtime = app.state::<FacetsRuntime>();
        let _ = route_background_notification_click(app, &runtime, notification_id);
        let _ = emit_background_status(app, &runtime);
        self.sync_runtime_actions(app);
    }

    pub(crate) fn handle_action<R: tauri::Runtime>(
        &self,
        app: &AppHandle<R>,
        notification_id: &str,
        action: facets_ipc::ReminderAlertActionDto,
    ) {
        self.held_actions()
            .push((notification_id.to_owned(), action));
        self.sync_runtime_actions(app);
        let _ = emit_background_status(app, &app.state::<FacetsRuntime>());
    }

    pub(crate) fn handle_dismiss<R: tauri::Runtime>(
        &self,
        app: &AppHandle<R>,
        notification_id: &str,
    ) {
        let runtime = app.state::<FacetsRuntime>();
        let _ = runtime
            .background()
            .background_notification_dismissed(notification_id);
        let _ = emit_background_status(app, &runtime);
        self.sync_runtime_actions(app);
    }

    pub(crate) fn ask_permission(&self, app: &DesktopAppHandle) {
        let (app, bridge) = (app.clone(), Arc::clone(&self.inner.bridge));
        facets_sync::run_blocking(move || {
            authorize_notification(
                &app.state::<FacetsRuntime>(),
                bridge.as_ref(),
                authorization_recorder(&app),
            );
        });
    }

    fn wake_worker<R: tauri::Runtime>(&self, app: &AppHandle<R>) {
        let mut sender = self.inner.wakeups.lock().unwrap_or_else(|poisoned| {
            app.state::<FacetsRuntime>()
                .runtime_diagnostics_recorder()
                .record_runtime_local_failure(
                "native-notification-worker",
                facets_runtime::RuntimeDiagnosticStage::NATIVE_NOTIFICATION_WORKER,
                facets_runtime::RuntimeDiagnosticErrorClass::NOTIFICATION_WORKER_WAKEUPS_POISONED,
                false,
            );
            poisoned.into_inner()
        });
        let sender = sender.get_or_insert_with(|| {
            let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
            let app = app.clone();
            let bridge = Arc::clone(&self.inner.bridge);
            facets_sync::launch(async move {
                worker::run_notification_worker(
                    &app,
                    bridge.as_ref(),
                    receiver,
                    &worker::SystemNotificationClock,
                )
                .await;
            });
            sender
        });
        if sender.send(()).is_err() {
            app.state::<FacetsRuntime>().runtime_diagnostics_recorder()
                .record_runtime_local_failure(
                    "native-notification-worker", facets_runtime::RuntimeDiagnosticStage::NATIVE_NOTIFICATION_WORKER,
                    facets_runtime::RuntimeDiagnosticErrorClass::NOTIFICATION_WORKER_WAKEUP_CHANNEL_CLOSED, false,
                );
        }
    }
}

#[path = "background_notification_worker.rs"]
mod worker;

fn authorization_recorder<R: tauri::Runtime>(app: &AppHandle<R>) -> AuthorizationAnswer {
    let app = app.clone();
    Box::new(move |answer| {
        let runtime = app.state::<FacetsRuntime>();
        if record_notification_authorization(&runtime, answer) {
            let _ = emit_runtime_status(&app, &runtime);
        }
        if answer == NotificationAuthorization::Granted {
            runtime
                .background()
                .request_background_reminder_reconciliation();
            if let Some(host) = app.try_state::<BackgroundNotificationHost>() {
                host.sync_runtime_actions(&app);
            }
        }
    })
}

fn record_notification_authorization(
    runtime: &FacetsRuntime,
    answer: NotificationAuthorization,
) -> bool {
    match answer {
        NotificationAuthorization::Granted => runtime
            .background()
            .background_note_notifications_blocked(false),
        NotificationAuthorization::Denied => runtime
            .background()
            .background_note_notifications_blocked(true),
        NotificationAuthorization::Unavailable => false,
    }
}

fn authorize_notification(
    runtime: &FacetsRuntime,
    bridge: &dyn BackgroundNotificationBridge,
    on_answer: AuthorizationAnswer,
) -> NotificationAuthorization {
    let diagnostics = runtime.runtime_diagnostics_recorder();
    let callback_diagnostics = Arc::clone(&diagnostics);
    let observed = Arc::new(Mutex::new((false, None)));
    let callback_observed = Arc::clone(&observed);
    let answer = bridge.authorize(Box::new(move |answer| {
        let mut state = callback_observed
            .lock()
            .unwrap_or_else(|poisoned| {
                callback_diagnostics.record_runtime_local_failure(
                    "native-notification-authorize", facets_runtime::RuntimeDiagnosticStage::NATIVE_NOTIFICATION_AUTHORIZE,
                    facets_runtime::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORIZE_CALLBACK_OBSERVATION_POISONED, false,
                );
                poisoned.into_inner()
            });
        if !state.0 {
            state.1 = Some(answer);
            return;
        }
        drop(state);
        on_answer(answer);
    }));
    let answer = {
        let mut state = observed
            .lock()
            .unwrap_or_else(|poisoned| {
                diagnostics.record_runtime_local_failure(
                    "native-notification-authorize", facets_runtime::RuntimeDiagnosticStage::NATIVE_NOTIFICATION_AUTHORIZE,
                    facets_runtime::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORIZE_ANSWER_OBSERVATION_POISONED, false,
                );
                poisoned.into_inner()
            });
        state.0 = true;
        state.1.unwrap_or(answer)
    };
    record_notification_authorization(runtime, answer);
    answer
}

fn denied_notification(
    runtime: &FacetsRuntime,
    notification_id: &str,
) -> NotificationDeliveryOutcome {
    if runtime
        .background()
        .background_notification_provider_denied(notification_id)
        .is_ok()
        && runtime.background().host_authority_live()
    {
        NotificationDeliveryOutcome::Finished
    } else {
        NotificationDeliveryOutcome::Retryable
    }
}

fn confirm_notification(
    runtime: &FacetsRuntime,
    bridge: &dyn BackgroundNotificationBridge,
    notification_id: &str,
    submitted: Result<SubmissionConfirmation, &'static str>,
    presentation: facets_runtime::BackgroundNotificationPresentation,
) -> NotificationDeliveryOutcome {
    remove_if_authority_lost(runtime, bridge, notification_id);
    let confirmed = submitted.and_then(|confirmation| confirmation());
    remove_if_authority_lost(runtime, bridge, notification_id);
    if confirmed.is_err()
        || runtime
            .background()
            .background_notification_delivered_for_presentation(notification_id, presentation)
            .is_err()
    {
        let _ = bridge.clear_reminder(notification_id);
        return NotificationDeliveryOutcome::Retryable;
    }
    if runtime.background().host_authority_live() {
        NotificationDeliveryOutcome::Delivered
    } else {
        NotificationDeliveryOutcome::Retryable
    }
}

fn deliver_reminder(
    runtime: &FacetsRuntime,
    bridge: &dyn BackgroundNotificationBridge,
    on_answer: AuthorizationAnswer,
    request: &BackgroundReminderScheduleRequest,
) -> NotificationDeliveryOutcome {
    match runtime.background().background_hand_off_reminder(
        &request.notification_id,
        &request.title,
        &facets_ipc::alert_clock(runtime, &bridge.time_zone(), bridge.twenty_four_hour()),
        || authorize_notification(runtime, bridge, on_answer),
        |handoff, delivery| bridge.submit(handoff, delivery),
    ) {
        BackgroundNotificationHandoff::HandedOff((delivery, submitted)) => confirm_notification(
            runtime,
            bridge,
            &delivery.notification_id,
            submitted,
            delivery.presentation,
        ),
        BackgroundNotificationHandoff::AuthorizationDenied => {
            denied_notification(runtime, &request.notification_id)
        }
        BackgroundNotificationHandoff::Obsolete => NotificationDeliveryOutcome::Finished,
        BackgroundNotificationHandoff::Refused
        | BackgroundNotificationHandoff::ProviderUnavailable => {
            let _ = bridge.clear_reminder(&request.notification_id);
            NotificationDeliveryOutcome::Retryable
        }
    }
}

fn deliver_notification(
    runtime: &FacetsRuntime,
    bridge: &dyn BackgroundNotificationBridge,
    on_answer: AuthorizationAnswer,
    request: &facets_runtime::BackgroundNotificationShowRequest,
) -> NotificationDeliveryOutcome {
    match runtime.background().background_hand_off_notification(
        &request.notification_id,
        || authorize_notification(runtime, bridge, on_answer),
        |handoff| {
            bridge.submit(
                handoff,
                &BackgroundReminderDeliveryRequest {
                    notification_id: request.notification_id.clone(),
                    title: request.words.title.clone(),
                    subtitle: request.words.subtitle.clone(),
                    body: request.words.body.clone(),
                    category: request.words.category,
                    presentation: facets_runtime::BackgroundNotificationPresentation::Full,
                },
            )
        },
    ) {
        BackgroundNotificationHandoff::HandedOff(submitted) => confirm_notification(
            runtime,
            bridge,
            &request.notification_id,
            submitted,
            facets_runtime::BackgroundNotificationPresentation::Full,
        ),
        BackgroundNotificationHandoff::AuthorizationDenied => {
            denied_notification(runtime, &request.notification_id)
        }
        BackgroundNotificationHandoff::Obsolete => NotificationDeliveryOutcome::Finished,
        BackgroundNotificationHandoff::Refused
        | BackgroundNotificationHandoff::ProviderUnavailable => {
            NotificationDeliveryOutcome::Retryable
        }
    }
}

fn remove_if_authority_lost(
    runtime: &FacetsRuntime,
    bridge: &dyn BackgroundNotificationBridge,
    notification_id: &str,
) {
    if !runtime.background().host_authority_live() {
        let _ = bridge.clear_reminder(notification_id);
    }
}

fn due_after(remind_at: &str, now: std::time::SystemTime) -> Duration {
    let Ok(remind_at) =
        time::OffsetDateTime::parse(remind_at, &time::format_description::well_known::Rfc3339)
    else {
        return Duration::ZERO;
    };
    let now = time::OffsetDateTime::from(now);
    if remind_at <= now {
        Duration::ZERO
    } else {
        (remind_at - now).try_into().unwrap_or(Duration::ZERO)
    }
}

#[cfg(not(target_os = "macos"))]
fn build_background_notification_bridge(
    app: &DesktopAppHandle,
) -> Result<Arc<dyn BackgroundNotificationBridge>, &'static str> {
    if let Some(bridge) = crate::native::build_background_notification_bridge(app) {
        return bridge;
    }
    Ok(Arc::new(NoopBackgroundNotificationBridge::new(
        app,
        facets_runtime::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORIZE_PLATFORM_UNSUPPORTED,
        facets_runtime::RuntimeDiagnosticErrorClass::NOTIFICATION_SUBMIT_PLATFORM_UNSUPPORTED,
    )))
}

struct NoopBackgroundNotificationBridge {
    diagnostics: Arc<facets_runtime::RuntimeDiagnosticsRecorder>,
    authorization_cause: facets_runtime::RuntimeDiagnosticErrorClass,
    submission_cause: facets_runtime::RuntimeDiagnosticErrorClass,
}

impl NoopBackgroundNotificationBridge {
    fn new(
        app: &DesktopAppHandle,
        authorization_cause: facets_runtime::RuntimeDiagnosticErrorClass,
        submission_cause: facets_runtime::RuntimeDiagnosticErrorClass,
    ) -> Self {
        Self {
            diagnostics: app.state::<FacetsRuntime>().runtime_diagnostics_recorder(),
            authorization_cause,
            submission_cause,
        }
    }
}

impl BackgroundNotificationBridge for NoopBackgroundNotificationBridge {
    fn authorize(&self, _on_answer: AuthorizationAnswer) -> NotificationAuthorization {
        self.diagnostics.record_runtime_local_failure(
            "native-notification-authorize",
            facets_runtime::RuntimeDiagnosticStage::NATIVE_NOTIFICATION_AUTHORIZE,
            self.authorization_cause,
            false,
        );
        NotificationAuthorization::Unavailable
    }

    fn submit(
        &self,
        _handoff: &NativeHostHandoffLease<'_>,
        _content: &BackgroundReminderDeliveryRequest,
    ) -> Result<SubmissionConfirmation, &'static str> {
        self.diagnostics.record_runtime_local_failure(
            "native-notification-submit",
            facets_runtime::RuntimeDiagnosticStage::NATIVE_NOTIFICATION_SUBMIT,
            self.submission_cause,
            false,
        );
        Err("background-notifications-unsupported")
    }

    fn withdraw_pending(&self) {}

    fn clear_reminder(&self, _notification_id: &str) -> Result<(), &'static str> {
        Ok(())
    }
}

#[cfg(target_os = "macos")]
fn build_background_notification_bridge(
    app: &DesktopAppHandle,
) -> Result<Arc<dyn BackgroundNotificationBridge>, &'static str> {
    let executable = match std::env::current_exe() {
        Ok(executable) => executable,
        Err(error) => {
            app.state::<FacetsRuntime>()
                .runtime_diagnostics_recorder()
                .record_runtime_local_failure(
                    "native-notification-init",
                    facets_runtime::RuntimeDiagnosticStage::NATIVE_NOTIFICATION_INIT,
                    facets_runtime::IoFailureSite::NotificationExecutableLookup.class(error.kind()),
                    false,
                );
            return Ok(Arc::new(NoopBackgroundNotificationBridge::new(
                app,
                facets_runtime::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORIZE_EXECUTABLE_UNAVAILABLE,
                facets_runtime::RuntimeDiagnosticErrorClass::NOTIFICATION_SUBMIT_EXECUTABLE_UNAVAILABLE,
            )));
        }
    };
    if !is_macos_app_bundle_executable(&executable) {
        return Ok(Arc::new(NoopBackgroundNotificationBridge::new(
            app,
            facets_runtime::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORIZE_NOT_APP_BUNDLE,
            facets_runtime::RuntimeDiagnosticErrorClass::NOTIFICATION_SUBMIT_NOT_APP_BUNDLE,
        )));
    }
    Ok(Arc::new(macos::MacosBackgroundNotificationBridge::new(
        app.clone(),
    )?))
}

#[cfg(target_os = "macos")]
fn is_macos_app_bundle_executable(path: &Path) -> bool {
    let mut components = path.components().rev();
    let _executable = components.next();
    let Some(macos_dir) = components
        .next()
        .and_then(|component| component.as_os_str().to_str())
    else {
        return false;
    };
    let Some(contents_dir) = components
        .next()
        .and_then(|component| component.as_os_str().to_str())
    else {
        return false;
    };
    let Some(app_dir) = components
        .next()
        .and_then(|component| component.as_os_str().to_str())
    else {
        return false;
    };
    macos_dir == "MacOS" && contents_dir == "Contents" && app_dir.ends_with(".app")
}

#[cfg(target_os = "macos")]
mod macos {
    use std::{
        sync::{mpsc, Mutex, OnceLock},
        time::Duration as StdDuration,
    };

    use block2::RcBlock;
    use objc2::{
        define_class, rc::Retained, runtime::ProtocolObject, DefinedClass, MainThreadOnly,
    };
    use objc2_foundation::{
        MainThreadMarker, NSArray, NSDateFormatter, NSError, NSLocale, NSObject, NSObjectProtocol,
        NSSet, NSString, NSTimeZone,
    };
    use objc2_user_notifications::{
        NSStringUNUserNotificationCenterSupport, UNAuthorizationOptions,
        UNMutableNotificationContent, UNNotification, UNNotificationAction,
        UNNotificationActionOptions, UNNotificationCategory, UNNotificationCategoryOptions,
        UNNotificationDefaultActionIdentifier, UNNotificationDismissActionIdentifier,
        UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
        UNNotificationSound, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
    };
    use tauri::Manager;

    use super::{
        AuthorizationAnswer, BackgroundNotificationBridge, DesktopAppHandle,
        NativeHostHandoffLease, NotificationAuthorization, SubmissionConfirmation,
    };

    pub(super) struct NotificationResponseHandler {
        pub(super) on_click: Box<dyn Fn(String) + Send + Sync>,
        pub(super) on_dismiss: Box<dyn Fn(String) + Send + Sync>,
        pub(super) on_action: Box<dyn Fn(String, facets_ipc::ReminderAlertActionDto) + Send + Sync>,
    }

    impl NotificationResponseHandler {
        pub(super) fn receive_response(&self, response: &UNNotificationResponse) {
            let notification_id = response.notification().request().identifier().to_string();
            let action_id = response.actionIdentifier().to_string();
            let dismiss_identifier = unsafe { UNNotificationDismissActionIdentifier }.to_string();
            let default_identifier = unsafe { UNNotificationDefaultActionIdentifier }.to_string();
            let response = facets_ipc::alert_response(
                &action_id,
                NSTimeZone::localTimeZone().name().to_string(),
            );
            if action_id == dismiss_identifier {
                (self.on_dismiss)(notification_id);
            } else if action_id == default_identifier
                || response == Some(facets_ipc::AlertResponseDto::Open)
            {
                (self.on_click)(notification_id);
            } else if let Some(facets_ipc::AlertResponseDto::Act { action }) = response {
                (self.on_action)(notification_id, action);
            }
        }
    }

    define_class!(
        #[unsafe(super = NSObject)]
        #[thread_kind = MainThreadOnly]
        #[ivars = NotificationResponseHandler]
        struct NotificationDelegate;

        unsafe impl NSObjectProtocol for NotificationDelegate {}

        unsafe impl UNUserNotificationCenterDelegate for NotificationDelegate {
            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn user_notification_center_will_present_notification_with_completion_handler(
                &self,
                _center: &UNUserNotificationCenter,
                _notification: &UNNotification,
                completion_handler: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
            ) {
                completion_handler.call((UNNotificationPresentationOptions::Banner
                    | UNNotificationPresentationOptions::List
                    | UNNotificationPresentationOptions::Sound,));
            }

            #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
            fn user_notification_center_did_receive_notification_response_with_completion_handler(
                &self,
                _center: &UNUserNotificationCenter,
                response: &UNNotificationResponse,
                completion_handler: &block2::DynBlock<dyn Fn()>,
            ) {
                self.ivars().receive_response(response);
                completion_handler.call(());
            }
        }
    );

    impl NotificationDelegate {
        fn new(mtm: MainThreadMarker, handler: NotificationResponseHandler) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(handler);
            unsafe { objc2::msg_send![super(this), init] }
        }
    }

    pub(super) fn notification_categories() -> Retained<NSSet<UNNotificationCategory>> {
        let categories = facets_runtime::AlertKind::categories()
            .map(|(id, choices, group)| {
                let actions = choices
                    .iter()
                    .map(|choice| {
                        UNNotificationAction::actionWithIdentifier_title_options(
                            &NSString::from_str(choice.id()),
                            &NSString::from_str(choice.title()),
                            if *choice == facets_runtime::AlertChoice::Open {
                                UNNotificationActionOptions::Foreground
                            } else {
                                UNNotificationActionOptions::empty()
                            },
                        )
                    })
                    .collect::<Vec<_>>();
                let placeholder = unsafe {
                    NSString::localizedUserNotificationStringForKey_arguments(
                        &NSString::from_str(&group.placeholder()),
                        None,
                    )
                };
                UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_hiddenPreviewsBodyPlaceholder_options(
                    &NSString::from_str(id),
                    &NSArray::from_retained_slice(&actions),
                    &NSArray::new(),
                    &placeholder,
                    UNNotificationCategoryOptions::CustomDismissAction,
                )
            })
            .collect::<Vec<_>>();
        NSSet::from_retained_slice(&categories)
    }

    pub(super) fn notification_request(
        delivery: &super::BackgroundReminderDeliveryRequest,
    ) -> Retained<UNNotificationRequest> {
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(&delivery.title));
        content.setSubtitle(&NSString::from_str(&delivery.subtitle));
        content.setBody(&NSString::from_str(&delivery.body));
        let sound = match facets_host::notification_sound() {
            Some(name) => UNNotificationSound::soundNamed(&NSString::from_str(name)),
            None => UNNotificationSound::defaultSound(),
        };
        content.setSound(Some(&sound));
        content.setCategoryIdentifier(&NSString::from_str(delivery.category));
        UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(&delivery.notification_id),
            &content,
            None,
        )
    }

    pub(super) struct MacosBackgroundNotificationBridge {
        diagnostics: std::sync::Arc<facets_runtime::RuntimeDiagnosticsRecorder>,
    }

    impl MacosBackgroundNotificationBridge {
        pub(super) fn new(app: DesktopAppHandle) -> Result<Self, &'static str> {
            let diagnostics = app
                .state::<facets_runtime::FacetsRuntime>()
                .runtime_diagnostics_recorder();
            let mtm = MainThreadMarker::new().ok_or_else(|| {
                super::super::background_notification_submission::record_authorization_failure(&diagnostics, facets_runtime::RuntimeDiagnosticErrorClass::NOTIFICATION_INIT_MAIN_THREAD_MISSING);
                "main-thread-unavailable"
            })?;
            static DELEGATE_INSTALLED: OnceLock<()> = OnceLock::new();
            DELEGATE_INSTALLED.get_or_init(|| {
                let center = UNUserNotificationCenter::currentNotificationCenter();
                let click_app = app.clone();
                let dismiss_app = app.clone();
                let action_app = app.clone();
                let delegate = NotificationDelegate::new(
                    mtm,
                    NotificationResponseHandler {
                        on_click: Box::new(move |notification_id| {
                            let host = click_app.state::<super::BackgroundNotificationHost>();
                            host.handle_click(&click_app, &notification_id);
                        }),
                        on_dismiss: Box::new(move |notification_id| {
                            let host = dismiss_app.state::<super::BackgroundNotificationHost>();
                            host.handle_dismiss(&dismiss_app, &notification_id);
                        }),
                        on_action: Box::new(move |notification_id, action| {
                            let host = action_app.state::<super::BackgroundNotificationHost>();
                            host.handle_action(&action_app, &notification_id, action);
                        }),
                    },
                );
                center.setNotificationCategories(&notification_categories());
                center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
                let leaked_delegate = Retained::into_raw(delegate);
                let _ = leaked_delegate;
            });
            Ok(Self { diagnostics })
        }
    }

    impl BackgroundNotificationBridge for MacosBackgroundNotificationBridge {
        fn authorize(&self, on_answer: AuthorizationAnswer) -> NotificationAuthorization {
            let center = UNUserNotificationCenter::currentNotificationCenter();
            let (auth_tx, auth_rx) = mpsc::channel();
            let on_answer = Mutex::new(Some(on_answer));
            let callback_diagnostics = std::sync::Arc::clone(&self.diagnostics);
            let request_authorization = RcBlock::new(
                move |granted: objc2::runtime::Bool, error: *mut NSError| {
                    let answer = if !error.is_null() {
                        let cause = super::super::background_notification_submission::notification_provider_causes(unsafe { &*error }).0;
                        super::super::background_notification_submission::record_authorization_failure(&callback_diagnostics, cause);
                        if cause == facets_runtime::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORIZE_NOT_ALLOWED {
                            NotificationAuthorization::Denied
                        } else {
                            NotificationAuthorization::Unavailable
                        }
                    } else if !bool::from(granted) {
                        NotificationAuthorization::Denied
                    } else {
                        NotificationAuthorization::Granted
                    };
                    if let Some(on_answer) = on_answer
                        .lock()
                        .unwrap_or_else(|poisoned| {
                            super::super::background_notification_submission::record_authorization_failure(&callback_diagnostics, facets_runtime::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORIZE_CALLBACK_POISONED);
                            poisoned.into_inner()
                        })
                        .take()
                    {
                        on_answer(answer);
                    }
                    if auth_tx.send(answer).is_err() {
                        super::super::background_notification_submission::record_authorization_failure(&callback_diagnostics, facets_runtime::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORIZE_ANSWER_CHANNEL_CLOSED);
                    }
                },
            );
            center.requestAuthorizationWithOptions_completionHandler(
                UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
                &request_authorization,
            );
            match auth_rx.recv_timeout(StdDuration::from_secs(5)) {
                Ok(answer) => answer,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    super::super::background_notification_submission::record_authorization_failure(&self.diagnostics, facets_runtime::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORIZE_ANSWER_TIMEOUT);
                    NotificationAuthorization::Unavailable
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    super::super::background_notification_submission::record_authorization_failure(&self.diagnostics, facets_runtime::RuntimeDiagnosticErrorClass::NOTIFICATION_AUTHORIZE_ANSWER_DISCONNECTED);
                    NotificationAuthorization::Unavailable
                }
            }
        }

        fn submit(
            &self,
            handoff: &NativeHostHandoffLease<'_>,
            content: &super::BackgroundReminderDeliveryRequest,
        ) -> Result<SubmissionConfirmation, &'static str> {
            let center = UNUserNotificationCenter::currentNotificationCenter();
            let request = notification_request(content);
            Ok(
                super::super::background_notification_submission::submit_notification(
                    handoff,
                    &center,
                    &request,
                    std::sync::Arc::clone(&self.diagnostics),
                ),
            )
        }

        fn withdraw_pending(&self) {
            UNUserNotificationCenter::currentNotificationCenter()
                .removeAllPendingNotificationRequests();
        }

        fn time_zone(&self) -> String {
            NSTimeZone::localTimeZone().name().to_string()
        }

        fn twenty_four_hour(&self) -> bool {
            NSDateFormatter::dateFormatFromTemplate_options_locale(
                &NSString::from_str("j"),
                0,
                Some(&NSLocale::autoupdatingCurrentLocale()),
            )
            .is_some_and(|format| !format.to_string().contains('a'))
        }

        fn clear_reminder(&self, notification_id: &str) -> Result<(), &'static str> {
            let center = UNUserNotificationCenter::currentNotificationCenter();
            super::super::background_notification_submission::clear_notification(
                &center,
                notification_id,
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use facets_runtime::{BackgroundReminderScheduleRequest, FacetsRuntime, LocalRuntimeState};

    use super::{
        deliver_reminder, due_after, record_notification_authorization, AuthorizationAnswer,
        BackgroundNotificationBridge, NativeHostHandoffLease, NotificationAuthorization,
        SubmissionConfirmation,
    };

    #[cfg(target_os = "macos")]
    mod native_response {
        use objc2::{define_class, rc::Retained, AnyThread, DefinedClass, Message};
        use objc2_foundation::{NSObject, NSObjectProtocol, NSString};
        use objc2_user_notifications::{
            UNNotification, UNNotificationRequest, UNNotificationResponse,
        };

        define_class!(
            #[unsafe(super(UNNotification, NSObject))]
            #[ivars = Retained<UNNotificationRequest>]
            struct PresentedNotification;
            unsafe impl NSObjectProtocol for PresentedNotification {}
            impl PresentedNotification {
                #[unsafe(method_id(request))]
                fn presented_request(&self) -> Retained<UNNotificationRequest> { self.ivars().clone() }
            }
        );
        struct ResponseFields {
            notification: Retained<PresentedNotification>,
            action: Retained<NSString>,
        }
        define_class!(
            #[unsafe(super(UNNotificationResponse, NSObject))]
            #[ivars = ResponseFields]
            struct PresentedResponse;
            unsafe impl NSObjectProtocol for PresentedResponse {}
            impl PresentedResponse {
                #[unsafe(method_id(notification))]
                fn presented_notification(&self) -> Retained<UNNotification> { self.ivars().notification.clone().into_super() }
                #[unsafe(method_id(actionIdentifier))]
                fn presented_action(&self) -> Retained<NSString> { self.ivars().action.clone() }
            }
        );
        pub(super) fn response(
            request: &UNNotificationRequest,
            action: &NSString,
        ) -> Retained<UNNotificationResponse> {
            let notification = PresentedNotification::alloc().set_ivars(request.retain());
            let notification = unsafe { objc2::msg_send![super(notification), init] };
            let response = PresentedResponse::alloc().set_ivars(ResponseFields {
                notification,
                action: action.retain(),
            });
            let response: Retained<PresentedResponse> =
                unsafe { objc2::msg_send![super(response), init] };
            response.into_super()
        }
    }

    type AuthorizeBehavior =
        Box<dyn Fn(AuthorizationAnswer) -> NotificationAuthorization + Send + Sync>;

    type HandoffHook = Box<dyn Fn() + Send + Sync>;

    struct ScriptedBridge {
        authorize: AuthorizeBehavior,
        submit_result: Result<(), &'static str>,
        transient_submission_failures: Mutex<usize>,
        transient_confirmation_failures: Mutex<usize>,
        submitted: Mutex<Vec<(String, String, String)>>,
        visible: Mutex<std::collections::BTreeMap<String, (String, String)>>,
        on_handoff: Option<HandoffHook>,
        withdrawals: AtomicUsize,
        confirmation_delay: Duration,
        reached_macos_at: Mutex<Vec<Instant>>,
        removed_at: Mutex<Vec<Instant>>,
    }

    impl ScriptedBridge {
        fn new(authorize: AuthorizeBehavior, submit_result: Result<(), &'static str>) -> Self {
            Self {
                authorize,
                submit_result,
                transient_submission_failures: Mutex::new(0),
                transient_confirmation_failures: Mutex::new(0),
                submitted: Mutex::new(Vec::new()),
                visible: Mutex::new(std::collections::BTreeMap::new()),
                on_handoff: None,
                withdrawals: AtomicUsize::new(0),
                confirmation_delay: Duration::ZERO,
                reached_macos_at: Mutex::new(Vec::new()),
                removed_at: Mutex::new(Vec::new()),
            }
        }

        fn confirming_after(mut self, confirmation_delay: Duration) -> Self {
            self.confirmation_delay = confirmation_delay;
            self
        }

        fn with_handoff(mut self, on_handoff: HandoffHook) -> Self {
            self.on_handoff = Some(on_handoff);
            self
        }

        fn granting(on_handoff: HandoffHook) -> Self {
            Self::new(
                Box::new(|on_answer| {
                    on_answer(NotificationAuthorization::Granted);
                    NotificationAuthorization::Granted
                }),
                Ok(()),
            )
            .with_handoff(on_handoff)
        }

        fn submitted(&self) -> Vec<(String, String)> {
            self.submitted
                .lock()
                .expect("submissions should lock")
                .iter()
                .map(|(_, title, body)| (title.clone(), body.clone()))
                .collect()
        }
    }

    impl BackgroundNotificationBridge for ScriptedBridge {
        fn authorize(&self, on_answer: AuthorizationAnswer) -> NotificationAuthorization {
            (self.authorize)(on_answer)
        }

        fn submit(
            &self,
            _handoff: &NativeHostHandoffLease<'_>,
            content: &facets_runtime::BackgroundReminderDeliveryRequest,
        ) -> Result<SubmissionConfirmation, &'static str> {
            let (notification_id, title, body) =
                (&content.notification_id, &content.title, &content.body);
            {
                let mut failures = self.transient_submission_failures.lock().unwrap();
                if *failures > 0 {
                    *failures -= 1;
                    return Err("background-notification-schedule-failed");
                }
            }
            if let Some(on_handoff) = &self.on_handoff {
                on_handoff();
            }
            self.submitted
                .lock()
                .expect("submissions should lock")
                .push((
                    notification_id.to_string(),
                    title.to_string(),
                    body.to_string(),
                ));
            self.visible.lock().unwrap().insert(
                notification_id.to_string(),
                (title.to_string(), body.to_string()),
            );
            self.reached_macos_at
                .lock()
                .expect("submission times should lock")
                .push(facets_clock_entropy::monotonic_now());
            let confirmed = {
                let mut failures = self.transient_confirmation_failures.lock().unwrap();
                if *failures > 0 {
                    *failures -= 1;
                    Err("background-notification-schedule-timeout")
                } else {
                    self.submit_result
                }
            };
            let confirmation_delay = self.confirmation_delay;
            Ok(Box::new(move || {
                if !confirmation_delay.is_zero() {
                    std::thread::sleep(confirmation_delay);
                }
                confirmed
            }))
        }

        fn withdraw_pending(&self) {
            self.withdrawals.fetch_add(1, Ordering::SeqCst);
        }

        fn clear_reminder(&self, notification_id: &str) -> Result<(), &'static str> {
            self.visible.lock().unwrap().remove(notification_id);
            self.removed_at
                .lock()
                .expect("removal times should lock")
                .push(facets_clock_entropy::monotonic_now());
            Ok(())
        }
    }

    fn withdrawals_reach(bridge: &ScriptedBridge, at_least: usize) -> bool {
        let deadline = facets_clock_entropy::monotonic_now() + Duration::from_secs(5);
        while facets_clock_entropy::monotonic_now() < deadline {
            if bridge.withdrawals.load(Ordering::SeqCst) >= at_least {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }

    fn install_withdrawal(runtime: &FacetsRuntime, bridge: &Arc<ScriptedBridge>) {
        let withdrawing_bridge = Arc::clone(bridge);
        runtime
            .background()
            .background_install_pending_notification_withdrawal(Arc::new(move || {
                withdrawing_bridge.withdraw_pending();
            }));
    }

    fn recorder(runtime: &Arc<FacetsRuntime>) -> AuthorizationAnswer {
        let runtime = Arc::clone(runtime);
        Box::new(move |answer| {
            record_notification_authorization(&runtime, answer);
        })
    }

    fn runtime_with_due_reminders(
        directory: &tempfile::TempDir,
        titles: &[&str],
    ) -> (Arc<FacetsRuntime>, Vec<BackgroundReminderScheduleRequest>) {
        let db_path = directory.path().join("reminders.sqlcipher");
        let (runtime, grant) = facets_runtime::ScriptedPlatformUnlockKey::new(95)
            .onboarded_runtime_with_space("Reminders", |provider| {
                FacetsRuntime::test_fixture_locked_with_persisted_store_provider_and_account_provider(
                    db_path,
                    provider,
                    facets_runtime::MockAccountVerificationProvider::verified(),
                )
                .expect("desktop persisted runtime should open")
            })
            .expect("scripted onboarding should complete");
        let reminders = titles
            .iter()
            .map(|title| (*title, "Private reminder body"))
            .collect::<Vec<_>>();
        let requests = runtime
            .test_fixture_schedule_due_reminders(&grant.space_id, grant.grant_epoch, &reminders)
            .expect("reminders should schedule while unlocked");
        assert_eq!(requests.len(), titles.len());
        (Arc::new(runtime), requests)
    }

    fn alerts_off(runtime: &FacetsRuntime) -> bool {
        facets_ipc::background_status_from_runtime(runtime).notifications_blocked
    }

    #[test]
    fn macos_permission_answers_are_recorded_even_late_or_when_scheduling_then_fails() {
        let directory = tempfile::tempdir().expect("runtime directory should exist");
        let (runtime, requests) =
            runtime_with_due_reminders(&directory, &["First reminder", "Second reminder"]);
        let pending_answer: Arc<Mutex<Option<AuthorizationAnswer>>> = Arc::new(Mutex::new(None));
        let held_answer = Arc::clone(&pending_answer);
        let unanswered = ScriptedBridge::new(
            Box::new(move |on_answer| {
                *held_answer.lock().expect("pending answer should lock") = Some(on_answer);
                NotificationAuthorization::Unavailable
            }),
            Ok(()),
        );

        deliver_reminder(&runtime, &unanswered, recorder(&runtime), &requests[0]);
        assert!(
            !alerts_off(&runtime),
            "an unanswered prompt is not a refusal"
        );
        let late_answer = pending_answer
            .lock()
            .expect("pending answer should lock")
            .take()
            .expect("the prompt should still be waiting for the person");
        late_answer(NotificationAuthorization::Denied);
        assert!(
            alerts_off(&runtime),
            "a refusal that arrives after the timeout must still turn alerts off"
        );

        let granted_then_unscheduled = ScriptedBridge::new(
            Box::new(|on_answer| {
                on_answer(NotificationAuthorization::Granted);
                NotificationAuthorization::Granted
            }),
            Err("background-notification-schedule-failed"),
        );
        deliver_reminder(
            &runtime,
            &granted_then_unscheduled,
            recorder(&runtime),
            &requests[1],
        );
        assert!(
            !alerts_off(&runtime),
            "a grant must clear the block even when scheduling then fails"
        );
    }

    #[cfg(target_os = "macos")]
    use super::is_macos_app_bundle_executable;
    #[cfg(target_os = "macos")]
    use std::path::Path;

    #[test]
    fn a_lock_that_begins_at_the_macos_handoff_completes_only_after_the_text_was_handed_over() {
        let directory = tempfile::tempdir().expect("runtime directory should exist");
        let (runtime, requests) =
            runtime_with_due_reminders(&directory, &["Call oncologist about biopsy results"]);
        let order = Arc::new(Mutex::new(Vec::<&'static str>::new()));
        let (at_handoff_tx, at_handoff_rx) = std::sync::mpsc::channel::<()>();
        let (lock_done_tx, lock_done_rx) = std::sync::mpsc::channel::<()>();
        let at_handoff_tx = Mutex::new(at_handoff_tx);
        let lock_done_rx = Mutex::new(lock_done_rx);
        let handoff_order = Arc::clone(&order);
        let bridge = Arc::new(ScriptedBridge::granting(Box::new(move || {
            let _ = at_handoff_tx.lock().expect("signal should lock").send(());
            let _ = lock_done_rx
                .lock()
                .expect("lock signal should lock")
                .recv_timeout(Duration::from_millis(150));
            handoff_order
                .lock()
                .expect("order should lock")
                .push("reminder text handed to macOS");
        })));
        install_withdrawal(&runtime, &bridge);
        let locking_runtime = Arc::clone(&runtime);
        let lock_order = Arc::clone(&order);
        let locker = std::thread::spawn(move || {
            if at_handoff_rx.recv().is_ok() {
                let _ = locking_runtime.vault_lock();
                lock_order
                    .lock()
                    .expect("order should lock")
                    .push("lock completed");
                let _ = lock_done_tx.send(());
            }
        });

        deliver_reminder(&runtime, bridge.as_ref(), recorder(&runtime), &requests[0]);
        locker.join().expect("locking thread should finish");

        assert_eq!(
            *order.lock().expect("order should lock"),
            vec!["reminder text handed to macOS", "lock completed"],
            "a lock that began during the handoff must not complete before it"
        );
        assert!(
            withdrawals_reach(&bridge, 1),
            "closing the handoff gate must withdraw requests macOS has not shown yet"
        );
    }

    #[test]
    fn a_stalled_macos_withdrawal_cannot_hold_off_the_lock() {
        let directory = tempfile::tempdir().expect("runtime directory should exist");
        let (runtime, _requests) = runtime_with_due_reminders(&directory, &["Reminder"]);
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        let release_rx = Mutex::new(release_rx);
        runtime
            .background()
            .background_install_pending_notification_withdrawal(Arc::new(move || {
                let _ = release_rx
                    .lock()
                    .expect("release should lock")
                    .recv_timeout(Duration::from_secs(10));
            }));

        let started = facets_clock_entropy::monotonic_now();
        let _ = runtime.vault_lock();
        let lock_took = started.elapsed();
        let _ = release_tx.send(());

        assert_eq!(runtime.authority().state(), LocalRuntimeState::Locked);
        assert!(
            lock_took < Duration::from_secs(1),
            "a stalled withdrawal held the lock for {lock_took:?}"
        );
    }

    #[test]
    fn a_handoff_stalled_in_the_permission_wait_neither_delays_the_lock_nor_submits_after_it() {
        let directory = tempfile::tempdir().expect("runtime directory should exist");
        let (runtime, requests) =
            runtime_with_due_reminders(&directory, &["Call oncologist about biopsy results"]);
        let (in_permission_wait_tx, in_permission_wait_rx) = std::sync::mpsc::channel::<()>();
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        let in_permission_wait_tx = Mutex::new(in_permission_wait_tx);
        let release_rx = Mutex::new(release_rx);
        let bridge = Arc::new(ScriptedBridge::new(
            Box::new(move |on_answer| {
                let _ = in_permission_wait_tx
                    .lock()
                    .expect("signal should lock")
                    .send(());
                let _ = release_rx
                    .lock()
                    .expect("release should lock")
                    .recv_timeout(Duration::from_secs(10));
                on_answer(NotificationAuthorization::Granted);
                NotificationAuthorization::Granted
            }),
            Ok(()),
        ));
        install_withdrawal(&runtime, &bridge);
        let delivering_runtime = Arc::clone(&runtime);
        let delivering_bridge = Arc::clone(&bridge);
        let request = requests[0].clone();
        let delivery = std::thread::spawn(move || {
            deliver_reminder(
                &delivering_runtime,
                delivering_bridge.as_ref(),
                Box::new(|_| {}),
                &request,
            );
        });
        in_permission_wait_rx
            .recv_timeout(Duration::from_secs(10))
            .expect("delivery should reach the permission wait");

        let started = facets_clock_entropy::monotonic_now();
        let _ = runtime.vault_lock();
        let lock_took = started.elapsed();
        assert_eq!(runtime.authority().state(), LocalRuntimeState::Locked);
        assert!(
            lock_took < Duration::from_secs(1),
            "a stalled handoff held the lock for {lock_took:?}"
        );
        release_tx
            .send(())
            .expect("handoff should still be waiting");
        delivery.join().expect("delivery thread should finish");

        assert!(
            bridge.submitted().is_empty(),
            "nothing may be handed to macOS once the lock has completed: {:?}",
            bridge.submitted()
        );
        assert!(
            withdrawals_reach(&bridge, 2),
            "the lock and the late handoff must each withdraw not-yet-shown requests"
        );
    }

    #[test]
    fn a_reminder_stalled_after_its_final_check_is_removed_from_macos_right_after_a_late_submission(
    ) {
        for confirmation in [Ok(()), Err("background-notification-schedule-failed")] {
            let directory = tempfile::tempdir().expect("runtime directory should exist");
            let (runtime, requests) =
                runtime_with_due_reminders(&directory, &["Call oncologist about biopsy results"]);
            let (at_handoff_tx, at_handoff_rx) = std::sync::mpsc::channel::<()>();
            let at_handoff_tx = Mutex::new(at_handoff_tx);
            let bridge = Arc::new(
                ScriptedBridge::new(
                    Box::new(|on_answer| {
                        on_answer(NotificationAuthorization::Granted);
                        NotificationAuthorization::Granted
                    }),
                    confirmation,
                )
                .with_handoff(Box::new(move || {
                    let _ = at_handoff_tx.lock().expect("signal should lock").send(());
                    std::thread::sleep(Duration::from_millis(400));
                }))
                .confirming_after(Duration::from_millis(300)),
            );
            let delivering_runtime = Arc::clone(&runtime);
            let delivering_bridge = Arc::clone(&bridge);
            let request = requests[0].clone();
            let delivery = std::thread::spawn(move || {
                deliver_reminder(
                    &delivering_runtime,
                    delivering_bridge.as_ref(),
                    Box::new(|_| {}),
                    &request,
                );
            });
            at_handoff_rx
                .recv_timeout(Duration::from_secs(10))
                .expect("delivery should pass its final check");

            let started = facets_clock_entropy::monotonic_now();
            let _ = runtime.vault_lock();
            let lock_completed_at = facets_clock_entropy::monotonic_now();
            delivery.join().expect("delivery thread should finish");

            let lock_took = lock_completed_at - started;
            assert_eq!(runtime.authority().state(), LocalRuntimeState::Locked);
            assert!(
                lock_took < Duration::from_secs(1),
                "the stalled delivery held the lock for {lock_took:?}"
            );
            let reached_macos_at = bridge.reached_macos_at.lock().expect("times should lock")[0];
            assert!(
                reached_macos_at > lock_completed_at,
                "this is the accepted residual: the submission lands after the lock"
            );
            let removed_at = bridge
                .removed_at
                .lock()
                .expect("times should lock")
                .iter()
                .copied()
                .find(|removed_at| *removed_at >= reached_macos_at)
                .expect("a late submission must be removed from macOS");
            let visible_for = removed_at - reached_macos_at;
            eprintln!(
                "late reminder visible window with confirmation {confirmation:?}: {visible_for:?} (lock took {lock_took:?})"
            );
            assert!(
                visible_for < Duration::from_millis(100),
                "the late reminder stayed in macOS for {visible_for:?} with confirmation {confirmation:?}"
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn reminders_recover_through_the_native_worker_after_lock_write_failure_and_lost_timers()
    {
        use facets_runtime::runtime_program_support::{
            BackgroundNotificationState, BackgroundOccurrenceFaultFixture,
        };
        use facets_runtime::BackgroundPlatformAction;
        use tauri::Manager;

        struct ObservedClock {
            wall_time: Arc<Mutex<std::time::SystemTime>>,
            checkpoints: tokio::sync::mpsc::UnboundedSender<Option<tokio::time::Instant>>,
        }
        #[async_trait::async_trait]
        impl super::worker::NotificationClock for ObservedClock {
            fn wall_time(&self) -> std::time::SystemTime {
                *self.wall_time.lock().unwrap()
            }
            fn now(&self) -> tokio::time::Instant {
                tokio::time::Instant::now()
            }
            async fn wait_until(&self, deadline: Option<tokio::time::Instant>) {
                if deadline.is_none_or(|deadline| deadline > self.now()) {
                    self.checkpoints.send(deadline).unwrap();
                }
                super::worker::NotificationClock::wait_until(
                    &super::worker::SystemNotificationClock,
                    deadline,
                )
                .await;
            }
        }
        async fn checkpoint(
            receiver: &mut tokio::sync::mpsc::UnboundedReceiver<Option<tokio::time::Instant>>,
        ) -> Option<tokio::time::Instant> {
            let now = tokio::time::Instant::now();
            let deadline = receiver
                .recv()
                .await
                .expect("the worker must remain available");
            assert_eq!(
                tokio::time::Instant::now(),
                now,
                "fresh work must not wait for an existing retry deadline"
            );
            deadline
        }
        async fn advance(
            receiver: &mut tokio::sync::mpsc::UnboundedReceiver<Option<tokio::time::Instant>>,
            deadline: &mut Option<tokio::time::Instant>,
            wall_time: &Mutex<std::time::SystemTime>,
            duration: Duration,
        ) {
            *wall_time.lock().unwrap() += duration;
            tokio::time::advance(duration).await;
            if deadline.is_some_and(|deadline| deadline <= tokio::time::Instant::now()) {
                *deadline = checkpoint(receiver).await;
            }
        }

        for mode in [
            "normal",
            "authority-read",
            #[cfg(target_os = "macos")]
            "native-dismiss",
            "dispatch-read",
            "product-dispatch-read",
            "reopened-during-cancel",
            "sleep",
            "permission-remove",
            "permission-replace",
            "delivered-remove",
            "recurring",
            "recurring-authorization-timeout",
            "missing-timers",
            "locked",
            "data-closed",
            "permission-lock",
            "receipt",
            "denied",
            "partial",
            "authorization-timeout",
            "submission-failure",
            "confirmation-timeout",
            "product-submission-failure",
            "product-consumed",
        ] {
            let product = mode.starts_with("product-");
            let recurring = mode.starts_with("recurring");
            let authorization_timeout = mode.ends_with("authorization-timeout");
            let directory = tempfile::tempdir().unwrap();
            let db_path = directory.path().join("worker.sqlcipher");
            let unlock_key = facets_runtime::ScriptedPlatformUnlockKey::new(95);
            let (runtime, grant) = unlock_key.onboarded_runtime_with_space("Reminders", |provider| {
                FacetsRuntime::test_fixture_locked_with_persisted_store_provider_and_account_provider(
                    db_path.clone(), provider, facets_runtime::MockAccountVerificationProvider::verified(),
                ).unwrap()
            }).unwrap();
            facets_sync::set_process_runtime(crate::hosts::tauri_runtime);
            let app = tauri::test::mock_app();
            app.manage(runtime);
            let runtime = app.state::<FacetsRuntime>();
            let wall_start = std::time::SystemTime::UNIX_EPOCH
                + Duration::from_secs(
                    facets_clock_entropy::wall_now()
                        .duration_since(std::time::SystemTime::UNIX_EPOCH)
                        .unwrap()
                        .as_secs(),
                );
            let wall_time = Arc::new(Mutex::new(wall_start));
            let now = || *wall_time.lock().unwrap();
            let due = time::OffsetDateTime::from(now() + Duration::from_secs(5))
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap();
            let mut intents = ["a", "b"]
                .map(|id| facets_runtime::SpaceReminderIntent {
                    reminder_id: id.into(),
                    source_project_id: None,
                    title: format!("Private {id}"),
                    remind_at: due.clone(),
                    schedule_generation: "worker-schedule".into(),
                    recurrence_json: recurring.then(|| {
                        serde_json::json!({
                            "rrule": "FREQ=MINUTELY;COUNT=2", "timezone": "UTC",
                            "label": "Twice", "exdates": []
                        })
                        .to_string()
                    }),
                })
                .to_vec();
            let project = |intents: Vec<facets_runtime::SpaceReminderIntent>, mutation: &str| {
                runtime
                    .background()
                    .background_replace_space_reminder_intents(
                        &grant.space_id,
                        0,
                        grant.accepted_epoch,
                        mutation,
                        intents,
                    )
                    .unwrap();
            };
            if product {
                intents.clear();
            }
            project(intents.clone(), "initial");
            if product {
                runtime
                    .background()
                    .background_enqueue_product_notification(
                        "product-retry".into(),
                        Some(grant.space_id.clone()),
                        Some("/home".into()),
                        facets_runtime::Notice::SyncConflict,
                        false,
                    )
                    .unwrap();
            }
            if mode.ends_with("dispatch-read") {
                if !product {
                    runtime.background().background_take_pending_actions();
                    runtime
                        .background()
                        .resume_background_reminders_after_unlock()
                        .unwrap();
                }
            }
            let mut fault =
                runtime.test_fixture_with_sqlcipher_inspection_config(db_path.clone(), |config| {
                    match mode {
                        "dispatch-read" | "product-dispatch-read" => Some(
                            BackgroundOccurrenceFaultFixture::fail_background_read(
                                config,
                                if product {
                                    "background_notification_journal"
                                } else {
                                    "background_reminder_schedule_registrations"
                                },
                            )
                            .unwrap(),
                        ),
                        "partial" => Some(
                            BackgroundOccurrenceFaultFixture::fail_occurrence_registration_except(
                                config, "a",
                            )
                            .unwrap(),
                        ),
                        "receipt" => Some(
                            BackgroundOccurrenceFaultFixture::fail_delivery_receipt(config)
                                .unwrap(),
                        ),
                        _ => None,
                    }
                });
            if mode == "missing-timers" {
                runtime
                    .background()
                    .resume_background_reminders_after_unlock()
                    .unwrap();
                runtime.background().background_take_pending_actions();
            }
            let locking_app = app.handle().clone();
            let lock_in_permission = std::sync::atomic::AtomicBool::new(mode == "permission-lock");
            let authorizations = Arc::new(AtomicUsize::new(0));
            let authorization_count = authorizations.clone();
            let permission_granted = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let permission = permission_granted.clone();
            let pending_answers = Arc::new(Mutex::new(Vec::<AuthorizationAnswer>::new()));
            let answers = pending_answers.clone();
            let edit_in_permission = std::sync::atomic::AtomicBool::new(
                mode.starts_with("permission-") && mode != "permission-lock",
            );
            let permission_intents = intents.clone();
            let permission_grant = grant.clone();
            let bridge = Arc::new(ScriptedBridge::new(
                Box::new(move |on_answer| {
                    authorization_count.fetch_add(1, Ordering::SeqCst);
                    if lock_in_permission.swap(false, Ordering::SeqCst) {
                        locking_app
                            .state::<FacetsRuntime>()
                            .authority()
                            .lock_presentation();
                    }
                    if edit_in_permission.swap(false, Ordering::SeqCst) {
                        let mut updated = permission_intents.clone();
                        if mode == "permission-remove" {
                            updated.retain(|intent| intent.reminder_id != "a");
                        } else {
                            updated[0].schedule_generation = "replacement".into();
                        }
                        locking_app
                            .state::<FacetsRuntime>()
                            .background()
                            .background_replace_space_reminder_intents(
                                &permission_grant.space_id,
                                0,
                                permission_grant.accepted_epoch,
                                "permission-edit",
                                updated,
                            )
                            .unwrap();
                    }
                    if authorization_timeout && !permission.load(Ordering::SeqCst) {
                        answers.lock().unwrap().push(on_answer);
                        NotificationAuthorization::Unavailable
                    } else if mode == "denied" {
                        on_answer(NotificationAuthorization::Denied);
                        NotificationAuthorization::Denied
                    } else {
                        on_answer(NotificationAuthorization::Granted);
                        NotificationAuthorization::Granted
                    }
                }),
                Ok(()),
            ));
            if mode == "submission-failure" || (product && mode != "product-dispatch-read") {
                *bridge.transient_submission_failures.lock().unwrap() = if product { 1 } else { 2 };
            }
            if mode == "confirmation-timeout" {
                *bridge.transient_confirmation_failures.lock().unwrap() = 2;
            }
            let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
            let (delayed_sender, mut delayed_receiver) = tokio::sync::mpsc::unbounded_channel();
            let forward_delayed = || {
                let mut signals = Vec::new();
                while let Ok(signal) = delayed_receiver.try_recv() {
                    signals.push(signal);
                }
                signals
            };
            let mut forward_delayed = forward_delayed;
            let host = super::BackgroundNotificationHost {
                inner: Arc::new(super::BackgroundNotificationHostInner {
                    bridge: bridge.clone(),
                    wakeups: Mutex::new(Some(if mode == "reopened-during-cancel" {
                        delayed_sender.clone()
                    } else {
                        sender.clone()
                    })),
                    held_actions: Mutex::new(Vec::new()),
                }),
            };
            app.manage(host.clone());
            let (checkpoint_sender, mut checkpoints) = tokio::sync::mpsc::unbounded_channel();
            let clock = ObservedClock {
                wall_time: wall_time.clone(),
                checkpoints: checkpoint_sender,
            };
            let worker_app = app.handle().clone();
            let worker_bridge = bridge.clone();
            let worker = tokio::spawn(async move {
                super::worker::run_notification_worker(
                    &worker_app,
                    worker_bridge.as_ref(),
                    receiver,
                    &clock,
                )
                .await;
            });
            host.sync_runtime_actions(app.handle());
            if !mode.ends_with("dispatch-read") {
                runtime
                    .background()
                    .request_background_reminder_reconciliation();
                host.sync_runtime_actions(app.handle());
            }
            for signal in forward_delayed() {
                sender.send(signal).unwrap();
            }
            let mut deadline = checkpoint(&mut checkpoints).await;
            assert!(
                deadline.is_some(),
                "a future reminder must have a native timer"
            );
            assert!(
                bridge.submitted().is_empty(),
                "{mode}: a future reminder must wait for its timer"
            );
            if mode == "authority-read" {
                let before = runtime
                    .test_fixture_with_local_store(|store| {
                        store.list_all_reminder_schedule_registrations()
                    })
                    .unwrap();
                assert_eq!(before.len(), 2);
                fault = Some(runtime.test_fixture_with_sqlcipher_inspection_config(
                    db_path.clone(),
                    |config| {
                        BackgroundOccurrenceFaultFixture::fail_background_read(
                            config,
                            "space_authority",
                        )
                        .unwrap()
                    },
                ));
                runtime
                    .background()
                    .request_background_reminder_reconciliation();
                host.sync_runtime_actions(app.handle());
                deadline = checkpoint(&mut checkpoints).await;
                let registrations = runtime
                    .test_fixture_with_local_store(|store| {
                        store.list_all_reminder_schedule_registrations()
                    })
                    .unwrap();
                assert_eq!(
                    registrations, before,
                    "unavailable authority must preserve legal pending occurrences"
                );
                assert!(deadline.is_some_and(|at| at < tokio::time::Instant::now() + Duration::from_secs(5)), "unavailable authority must retain a reconciliation retry");
            }
            if mode == "authority-read" || mode.ends_with("dispatch-read") {
                fault.take().unwrap().clear().unwrap();
            }
            if mode == "product-dispatch-read" {
                advance(
                    &mut checkpoints,
                    &mut deadline,
                    &wall_time,
                    Duration::from_secs(8),
                )
                .await;
                assert_eq!(
                    bridge.submitted().len(),
                    1,
                    "committed product work must survive a dispatch read failure"
                );
            }
            if mode == "reopened-during-cancel" {
                project(Vec::new(), "complete");
                let requests = runtime.background().background_take_pending_actions();
                assert!(requests
                    .iter()
                    .all(|action| matches!(action, BackgroundPlatformAction::ReconcileReminders)));
                runtime
                    .background()
                    .resume_background_reminders_after_unlock()
                    .unwrap();
                host.sync_runtime_actions(app.handle());
                let delayed = forward_delayed();
                assert!(!delayed.is_empty());
                project(intents.clone(), "reopen");
                host.sync_runtime_actions(app.handle());
                for signal in forward_delayed() {
                    sender.send(signal).unwrap();
                }
                deadline = checkpoint(&mut checkpoints).await;
                assert!(deadline.is_some());
                for signal in delayed {
                    sender.send(signal).unwrap();
                }
                deadline = checkpoint(&mut checkpoints).await;
                assert!(
                    deadline.is_some(),
                    "a delayed host refresh must not erase a reopened task's native timer"
                );
            }
            if mode == "sleep" {
                *wall_time.lock().unwrap() += Duration::from_secs(3 * 60 * 60);
                let before = tokio::time::Instant::now();
                runtime
                    .background()
                    .request_background_reminder_reconciliation();
                host.sync_runtime_actions(app.handle());
                deadline = checkpoint(&mut checkpoints).await;
                assert_eq!(tokio::time::Instant::now(), before);
                assert_eq!(bridge.submitted().len(), 2, "wake must deliver overdue reminders without waiting for stopped monotonic time");
            }
            if mode == "locked" {
                runtime.authority().lock_presentation();
            } else if mode == "data-closed" {
                runtime.vault_lock();
            }
            if !product {
                advance(
                    &mut checkpoints,
                    &mut deadline,
                    &wall_time,
                    Duration::from_secs(5),
                )
                .await;
            }
            if matches!(
                mode,
                "authorization-timeout"
                    | "recurring-authorization-timeout"
                    | "submission-failure"
                    | "confirmation-timeout"
                    | "product-submission-failure"
                    | "product-consumed"
            ) {
                let records = runtime
                    .test_fixture_with_local_store(|store| {
                        store.list_all_background_notification_records()
                    })
                    .unwrap();
                let relevant = records
                    .iter()
                    .filter(|row| {
                        row.reminder_id.is_some() || row.notification_id == "product-retry"
                    })
                    .collect::<Vec<_>>();
                assert_eq!(relevant.len(), if product { 1 } else { 2 });
                assert!(
                    relevant
                        .iter()
                        .all(|row| row.notification_state == BackgroundNotificationState::Pending),
                    "{mode}: transient provider failures must preserve Pending work"
                );
                assert!(
                    deadline.is_some(),
                    "{mode}: transient failures must retain a retry wakeup"
                );
                if authorization_timeout {
                    permission_granted.store(true, Ordering::SeqCst);
                    let answers = std::mem::take(&mut *pending_answers.lock().unwrap());
                    assert_eq!(answers.len(), 2);
                    for answer in answers {
                        answer(NotificationAuthorization::Granted);
                    }
                    deadline = checkpoint(&mut checkpoints).await;
                    assert!(
                        deadline.is_some() == recurring,
                        "Allow must recover pending deliveries and retain only future occurrences"
                    );
                } else {
                    if mode == "confirmation-timeout" {
                        assert_eq!(bridge.removed_at.lock().unwrap().len(), 2);
                    }
                    if mode == "product-consumed" {
                        runtime
                            .background()
                            .background_notification_dismissed("product-retry")
                            .unwrap();
                    }
                    advance(
                        &mut checkpoints,
                        &mut deadline,
                        &wall_time,
                        Duration::from_secs(8),
                    )
                    .await;
                }
                assert_eq!(
                    bridge.submitted().len(),
                    match mode {
                        "confirmation-timeout" => 4,
                        "product-submission-failure" => 1,
                        "product-consumed" => 0,
                        _ => 2,
                    },
                    "{mode}: failed deliveries must retry automatically"
                );
            } else if mode == "product-dispatch-read" {
                assert_eq!(bridge.submitted().len(), 1);
            } else if mode == "permission-remove" {
                assert_eq!(
                    bridge
                        .submitted()
                        .iter()
                        .map(|(title, _)| title.split(" at ").next().unwrap_or_default())
                        .collect::<Vec<_>>(),
                    vec!["Private b"],
                    "a removed intent must not cross the final permission handoff"
                );
            } else if matches!(mode, "locked" | "permission-lock" | "data-closed") {
                assert!(deadline.is_some(), "Lock must retain a recovery deadline");
                assert!(
                    bridge.submitted().is_empty(),
                    "{mode}: private text must stay behind Lock"
                );
                for delay in [2, 4, 8, 16, 32] {
                    advance(
                        &mut checkpoints,
                        &mut deadline,
                        &wall_time,
                        Duration::from_secs(delay),
                    )
                    .await;
                }
                if mode == "data-closed" {
                    let request = runtime.account().platform_unlock_unwrap_request().unwrap();
                    let response = unlock_key
                        .unwrap_response(&request, &runtime.runtime_diagnostics_recorder());
                    runtime
                        .account()
                        .vault_unlock_with_platform_unlock_response(&request, &response);
                } else {
                    let generation = runtime.authority().authority_generation();
                    let request = runtime
                        .account()
                        .platform_unlock_proof_request(
                            facets_runtime::RuntimePlatformUnlockPurpose::PresentationUnlock,
                        )
                        .unwrap();
                    let response = unlock_key.signed_challenge_response(&request);
                    runtime.unlock_presentation_with_platform_unlock_response(
                        request, &response, generation,
                    );
                }
                assert!(runtime.background().host_authority_live());
                if matches!(mode, "locked" | "data-closed") {
                    host.sync_runtime_actions(app.handle());
                    deadline = checkpoint(&mut checkpoints).await;
                    assert!(
                        deadline.is_none(),
                        "recovered receipts must finish their timers"
                    );
                    assert_eq!(
                        bridge.submitted().len(),
                        2,
                        "unlock alone must wake due reminders, without an edit or restart"
                    );
                }
                let fresh_due = time::OffsetDateTime::from(now() + Duration::from_secs(5))
                    .format(&time::format_description::well_known::Rfc3339)
                    .unwrap();
                intents.push(facets_runtime::SpaceReminderIntent {
                    reminder_id: "c".into(),
                    title: "Fresh c".into(),
                    remind_at: fresh_due,
                    ..intents[0].clone()
                });
                project(intents.clone(), "after-unlock");
                host.sync_runtime_actions(app.handle());
                deadline = checkpoint(&mut checkpoints).await;
                assert_eq!(bridge.submitted().len(), 2, "{mode}: unlock must recover due occurrences without restart or the old backoff");
                advance(
                    &mut checkpoints,
                    &mut deadline,
                    &wall_time,
                    Duration::from_secs(5),
                )
                .await;
                assert_eq!(
                    bridge.submitted().last().unwrap().0.split(" at ").next(),
                    Some("Fresh c"),
                    "fresh requests must interrupt a 32-second retry wait"
                );
            } else if mode == "denied" {
                assert!(
                    deadline.is_none(),
                    "persisted refusal must finish the timer"
                );
                assert!(bridge.submitted().is_empty());
                assert_eq!(authorizations.load(Ordering::SeqCst), 2);
                advance(
                    &mut checkpoints,
                    &mut deadline,
                    &wall_time,
                    Duration::from_secs(64),
                )
                .await;
                assert_eq!(
                    authorizations.load(Ordering::SeqCst),
                    2,
                    "a persisted provider refusal must not prompt again on a retry timer"
                );
            } else if mode == "partial" {
                assert_eq!(
                    bridge
                        .submitted()
                        .iter()
                        .map(|(title, _)| title.split(" at ").next().unwrap_or_default())
                        .collect::<Vec<_>>(),
                    vec!["Private a"],
                    "committed siblings must fire while another write keeps failing"
                );
                fault.take().unwrap().clear().unwrap();
                advance(
                    &mut checkpoints,
                    &mut deadline,
                    &wall_time,
                    Duration::from_secs(8),
                )
                .await;
                assert_eq!(
                    bridge.submitted().len(),
                    2,
                    "the failed sibling must recover without a new request"
                );
            } else if mode == "receipt" {
                assert!(
                    deadline.is_some(),
                    "failed receipts must retain a recovery deadline"
                );
                let records = runtime
                    .test_fixture_with_local_store(|store| {
                        store.list_all_background_notification_records()
                    })
                    .unwrap();
                assert_eq!(
                    records
                        .iter()
                        .filter(|row| row.reminder_id.is_some()
                            || row.notification_id == "product-retry")
                        .count(),
                    2
                );
                assert!(records
                    .iter()
                    .filter(
                        |row| row.reminder_id.is_some() || row.notification_id == "product-retry"
                    )
                    .all(|row| row.notification_state == BackgroundNotificationState::Pending));
                assert_eq!(bridge.submitted().len(), 2);
                assert_eq!(
                    bridge.removed_at.lock().unwrap().len(),
                    2,
                    "a failed receipt must withdraw its uncommitted presentation"
                );
                fault.take().unwrap().clear().unwrap();
                advance(
                    &mut checkpoints,
                    &mut deadline,
                    &wall_time,
                    Duration::from_secs(8),
                )
                .await;
                assert_eq!(
                    bridge.submitted().len(),
                    4,
                    "both failed receipts must recover automatically"
                );
            } else {
                assert_eq!(
                    bridge.submitted().len(),
                    2,
                    "{mode}: the native ScheduleReminder handler must deliver"
                );
            }
            if recurring {
                assert_eq!(
                    bridge.submitted().len(),
                    2,
                    "both first occurrences must fire through the worker"
                );
                assert!(
                    deadline.is_some(),
                    "COUNT=2 must retain its second native timer"
                );
                advance(
                    &mut checkpoints,
                    &mut deadline,
                    &wall_time,
                    Duration::from_secs(60),
                )
                .await;
                assert_eq!(
                    bridge.submitted().len(),
                    4,
                    "both second occurrences must fire through the worker"
                );
                for title in ["Private a", "Private b"] {
                    assert_eq!(
                        bridge
                            .submitted()
                            .iter()
                            .filter(|(submitted, _)| submitted.split(" at ").next() == Some(title))
                            .count(),
                        2
                    );
                }
                assert!(
                    deadline.is_none(),
                    "finite recurrence must exhaust after its final delivery"
                );
                let states = runtime
                    .background()
                    .background_local_reminder_states()
                    .unwrap();
                assert_eq!(states.len(), 2);
                assert!(states.iter().all(|state| state.next_remind_at.is_none()));
            }
            if mode == "delivered-remove" {
                project(
                    intents
                        .iter()
                        .filter(|intent| intent.reminder_id != "a")
                        .cloned()
                        .collect(),
                    "remove-delivered",
                );
                host.sync_runtime_actions(app.handle());
                deadline = checkpoint(&mut checkpoints).await;
                assert!(deadline.is_none());
            }
            #[cfg(target_os = "macos")]
            if mode == "native-dismiss" {
                let submitted = bridge.submitted.lock().unwrap()[0].clone();
                let request = super::macos::notification_request(
                    &facets_runtime::BackgroundReminderDeliveryRequest {
                        notification_id: submitted.0.clone(),
                        title: submitted.1,
                        subtitle: String::new(),
                        body: submitted.2,
                        category: facets_runtime::AlertKind::Reminder.category(),
                        presentation: facets_runtime::BackgroundNotificationPresentation::Full,
                    },
                );
                let categories = super::macos::notification_categories();
                assert!(categories.iter().any(|category| category.identifier() == request.content().categoryIdentifier()
                    && category.options().contains(objc2_user_notifications::UNNotificationCategoryOptions::CustomDismissAction)),
                    "native requests must select a registered category that delivers explicit dismissals");
                let dismiss_host = host.clone();
                let dismiss_app = app.handle().clone();
                let handler = super::macos::NotificationResponseHandler {
                    on_click: Box::new(|_| panic!("a dismissal must not route a click")),
                    on_dismiss: Box::new(move |id| dismiss_host.handle_dismiss(&dismiss_app, &id)),
                    on_action: Box::new(|_, _| {
                        panic!("a dismissal must not run a reminder action")
                    }),
                };
                let unknown = native_response::response(
                    &request,
                    &objc2_foundation::NSString::from_str("unknown-action"),
                );
                handler.receive_response(&unknown);
                assert!(runtime
                    .background()
                    .background_local_reminder_states()
                    .unwrap()
                    .iter()
                    .all(|row| row.state == BackgroundNotificationState::Delivered));
                bridge.visible.lock().unwrap().remove(&submitted.0);
                let dismissed = native_response::response(&request, unsafe {
                    objc2_user_notifications::UNNotificationDismissActionIdentifier
                });
                handler.receive_response(&dismissed);
                let states = runtime
                    .background()
                    .background_local_reminder_states()
                    .unwrap();
                assert_eq!(
                    states
                        .iter()
                        .filter(|row| row.state == BackgroundNotificationState::Dismissed)
                        .count(),
                    1,
                    "the native dismissal callback must commit a local dismissal receipt"
                );
                deadline = checkpoint(&mut checkpoints).await;
                assert!(deadline.is_none());
            }
            let records = runtime
                .test_fixture_with_local_store(|store| {
                    store.list_all_background_notification_records()
                })
                .unwrap();
            assert_eq!(
                records
                    .iter()
                    .filter(
                        |row| row.reminder_id.is_some() || row.notification_id == "product-retry"
                    )
                    .count(),
                if matches!(mode, "locked" | "permission-lock" | "data-closed") {
                    3
                } else if product {
                    1
                } else if mode == "permission-replace" {
                    3
                } else if recurring {
                    4
                } else {
                    2
                }
            );
            assert!(
                records
                    .iter()
                    .filter(
                        |row| row.reminder_id.is_some() || row.notification_id == "product-retry"
                    )
                    .all(|row| row.notification_state
                        == if mode == "denied"
                            || (mode == "permission-remove"
                                && row.reminder_id.as_deref() == Some("a"))
                            || (mode == "permission-replace"
                                && row.notification_state == BackgroundNotificationState::Cancelled)
                        {
                            BackgroundNotificationState::Cancelled
                        } else if mode == "product-consumed"
                            || (mode == "native-dismiss"
                                && row.notification_id == bridge.submitted.lock().unwrap()[0].0)
                        {
                            BackgroundNotificationState::Dismissed
                        } else {
                            BackgroundNotificationState::Delivered
                        }),
                "{mode}: native submission must commit its receipt"
            );
            let delivered_ids = records
                .iter()
                .filter(|row| row.delivered_at.is_some())
                .map(|row| row.notification_id.clone())
                .collect::<std::collections::BTreeSet<_>>();
            let submitted_ids = bridge
                .submitted
                .lock()
                .unwrap()
                .iter()
                .map(|(id, _, _)| id.clone())
                .collect::<std::collections::BTreeSet<_>>();
            assert_eq!(
                submitted_ids, delivered_ids,
                "{mode}: native occurrence ids must match durable receipts"
            );
            let visible_ids = bridge
                .visible
                .lock()
                .unwrap()
                .keys()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>();
            let expected_visible = records
                .iter()
                .filter(|row| {
                    row.notification_state == BackgroundNotificationState::Delivered
                        && !(mode == "delivered-remove" && row.reminder_id.as_deref() == Some("a"))
                })
                .map(|row| row.notification_id.clone())
                .collect();
            assert_eq!(
                visible_ids, expected_visible,
                "{mode}: replacement and clearing must use occurrence ids"
            );
            let delivered = bridge.submitted().len();
            runtime
                .background()
                .request_background_reminder_reconciliation();
            host.sync_runtime_actions(app.handle());
            for signal in forward_delayed() {
                sender.send(signal).unwrap();
            }
            deadline = checkpoint(&mut checkpoints).await;
            advance(
                &mut checkpoints,
                &mut deadline,
                &wall_time,
                Duration::from_secs(64),
            )
            .await;
            assert_eq!(
                bridge.submitted().len(),
                delivered,
                "{mode}: consumed occurrences must never be delivered twice"
            );
            host.inner.wakeups.lock().unwrap().take();
            drop(host);
            drop(sender);
            drop(delayed_sender);
            worker.await.unwrap();
        }
    }

    #[test]
    fn past_due_reminders_schedule_immediately() {
        assert!(due_after("2000-01-01T00:00:00.000Z", facets_clock_entropy::wall_now()).is_zero());
    }

    #[test]
    fn invalid_due_dates_fail_closed_to_immediate() {
        assert!(due_after("not-a-date", facets_clock_entropy::wall_now()).is_zero());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_app_bundle_executable_detection_requires_bundle_layout() {
        assert!(is_macos_app_bundle_executable(Path::new(
            "/Applications/Facets.app/Contents/MacOS/facets-desktop"
        )));
        assert!(!is_macos_app_bundle_executable(Path::new(
            "/Users/example/Facets-Tauri/target/debug/facets-desktop"
        )));
    }
}
