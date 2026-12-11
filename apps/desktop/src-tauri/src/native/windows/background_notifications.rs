use std::sync::{Arc, OnceLock};

use facets_runtime::{
    AlertChoice, AlertKind, BackgroundReminderDeliveryRequest, NativeHostHandoffLease,
    RuntimeDiagnosticErrorClass as Class, RuntimeDiagnosticStage,
};
use tauri::Manager;
use windows::core::{implement, Ref, GUID, HSTRING, PCWSTR};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::Win32::System::Com::{
    CoRegisterClassObject, IClassFactory, IClassFactory_Impl, CLSCTX_LOCAL_SERVER,
    REGCLS_MULTIPLEUSE,
};
use windows::Win32::UI::Notifications::{
    INotificationActivationCallback, INotificationActivationCallback_Impl,
    NOTIFICATION_USER_INPUT_DATA,
};
use windows::UI::Notifications::{
    NotificationSetting, ToastDismissalReason, ToastNotification, ToastNotificationManager,
    ToastNotifier,
};

use crate::hosts::{
    AuthorizationAnswer, BackgroundNotificationBridge, BackgroundNotificationHost,
    DesktopAppHandle, NotificationAuthorization, SubmissionConfirmation,
};

const APP_USER_MODEL_ID: &str = "app.facets";
const TOAST_GROUP: &str = "facets";
const TOAST_ACTIVATOR_CLSID: GUID = GUID::from_u128(0x5c12ac28_7eef_40f3_8cdd_e764ced2cbf3);
const PACKAGED_SOUND_RELATIVE_PATH: &str = "Assets\\facets-notification.wav";
const PACKAGED_SOUND_URI: &str = "ms-appx:///Assets/facets-notification.wav";
const SNOOZE_INPUT_ID: &str = "snoozeChoice";
const SNOOZE_INPUT_ACTION: &str = "@input:snoozeChoice";
const ARGS_PREFIX: &str = "v1|";

pub(crate) struct WindowsBackgroundNotificationBridge {
    app: DesktopAppHandle,
    diagnostics: Arc<facets_runtime::RuntimeDiagnosticsRecorder>,
}

impl WindowsBackgroundNotificationBridge {
    pub(crate) fn new(app: DesktopAppHandle) -> Self {
        let diagnostics = app
            .state::<facets_runtime::FacetsRuntime>()
            .runtime_diagnostics_recorder();
        static ACTIVATOR_REGISTERED: OnceLock<()> = OnceLock::new();
        ACTIVATOR_REGISTERED.get_or_init(|| {
            let factory: IClassFactory = ToastActivatorFactory { app: app.clone() }.into();
            if let Err(error) = unsafe {
                CoRegisterClassObject(
                    &TOAST_ACTIVATOR_CLSID,
                    &factory,
                    CLSCTX_LOCAL_SERVER,
                    REGCLS_MULTIPLEUSE,
                )
            } {
                drop(error);
                diagnostics.record_runtime_local_failure(
                    "native-notification-activator",
                    RuntimeDiagnosticStage::NATIVE_NOTIFICATION_AUTHORIZE,
                    Class::NOTIFICATION_WINDOWS_TOAST_ACTIVATOR_UNAVAILABLE,
                    false,
                );
            }
        });
        Self { app, diagnostics }
    }

    fn record(&self, operation: &'static str, stage: RuntimeDiagnosticStage, class: Class) {
        self.diagnostics
            .record_runtime_local_failure(operation, stage, class, false);
    }

    fn show(&self, content: &BackgroundReminderDeliveryRequest) -> windows::core::Result<()> {
        let document = XmlDocument::new()?;
        let xml = build_toast_xml(content, use_facets_notification_sound());
        document.LoadXml(&HSTRING::from(xml))?;
        let toast = ToastNotification::CreateToastNotification(&document)?;
        toast.SetTag(&toast_tag(&content.notification_id))?;
        toast.SetGroup(&HSTRING::from(TOAST_GROUP))?;
        let dismiss_app = self.app.clone();
        let dismissed_id = content.notification_id.clone();
        toast.Dismissed(&TypedEventHandler::new(
            move |_,
                  arguments: windows::core::Ref<
                '_,
                windows::UI::Notifications::ToastDismissedEventArgs,
            >| {
                if arguments.as_ref().is_some_and(|arguments| {
                    arguments
                        .Reason()
                        .is_ok_and(|reason| reason == ToastDismissalReason::UserCanceled)
                }) {
                    dismiss_app
                        .state::<BackgroundNotificationHost>()
                        .handle_dismiss(&dismiss_app, &dismissed_id);
                }
                Ok(())
            },
        ))?;
        create_toast_notifier()?.Show(&toast)
    }
}

fn create_toast_notifier() -> windows::core::Result<ToastNotifier> {
    ToastNotificationManager::CreateToastNotifier().or_else(|_| {
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_USER_MODEL_ID))
    })
}

fn packaged_sound_asset_exists() -> bool {
    let Ok(executable) = std::env::current_exe() else {
        return false;
    };
    executable
        .parent()
        .is_some_and(|dir| dir.join(PACKAGED_SOUND_RELATIVE_PATH).is_file())
}

fn use_facets_notification_sound() -> bool {
    facets_host::notification_sound().is_some() && packaged_sound_asset_exists()
}

fn toast_tag(notification_id: &str) -> HSTRING {
    HSTRING::from(facets_runtime::platform_notification_tag_sha256_hex(
        notification_id,
    ))
}

fn encode_toast_args(action: &str, notification_id: &str) -> String {
    format!("{ARGS_PREFIX}{action}|{notification_id}")
}

fn decode_toast_args(raw: &str) -> (&str, &str) {
    if let Some(rest) = raw.strip_prefix(ARGS_PREFIX) {
        if let Some((action, notification_id)) = rest.split_once('|') {
            return (action, notification_id);
        }
    }
    ("", raw)
}

fn is_snooze_choice(choice: AlertChoice) -> bool {
    matches!(
        choice,
        AlertChoice::SnoozeFifteenMinutes
            | AlertChoice::SnoozeInAnHour
            | AlertChoice::SnoozeTomorrow
    )
}

fn build_toast_xml(content: &BackgroundReminderDeliveryRequest, custom_sound: bool) -> String {
    let mut xml = String::new();
    let launch = encode_toast_args("", &content.notification_id);
    xml.push_str("<toast launch=\"");
    xml.push_str(&xml_text(&launch));
    xml.push_str("\"><visual><binding template=\"ToastGeneric\"><text>");
    xml.push_str(&xml_text(&content.title));
    xml.push_str("</text>");
    if !content.subtitle.is_empty() {
        xml.push_str("<text>");
        xml.push_str(&xml_text(&content.subtitle));
        xml.push_str("</text>");
    }
    if !content.body.is_empty() {
        xml.push_str("<text>");
        xml.push_str(&xml_text(&content.body));
        xml.push_str("</text>");
    }
    xml.push_str("</binding></visual>");
    if custom_sound {
        xml.push_str("<audio src=\"");
        xml.push_str(PACKAGED_SOUND_URI);
        xml.push_str("\"/>");
    }
    let choices = AlertKind::categories()
        .find_map(|(id, choices, _)| (id == content.category).then_some(choices))
        .unwrap_or(&[]);
    if !choices.is_empty() {
        xml.push_str("<actions>");
        let snooze_choices: Vec<AlertChoice> = choices
            .iter()
            .copied()
            .filter(|choice| is_snooze_choice(*choice))
            .collect();
        if let Some(first_snooze) = snooze_choices.first() {
            xml.push_str("<input id=\"");
            xml.push_str(SNOOZE_INPUT_ID);
            xml.push_str("\" type=\"selection\" defaultInput=\"");
            xml.push_str(&xml_text(first_snooze.id()));
            xml.push_str("\">");
            for choice in &snooze_choices {
                xml.push_str("<selection id=\"");
                xml.push_str(&xml_text(choice.id()));
                xml.push_str("\" content=\"");
                xml.push_str(&xml_text(choice.title()));
                xml.push_str("\"/>");
            }
            xml.push_str("</input>");
        }
        for choice in choices
            .iter()
            .copied()
            .filter(|choice| !is_snooze_choice(*choice) && *choice != AlertChoice::Open)
        {
            let arguments = encode_toast_args(choice.id(), &content.notification_id);
            xml.push_str("<action content=\"");
            xml.push_str(&xml_text(choice.title()));
            xml.push_str("\" arguments=\"");
            xml.push_str(&xml_text(&arguments));
            xml.push_str("\"/>");
        }
        if !snooze_choices.is_empty() {
            let arguments = encode_toast_args(SNOOZE_INPUT_ACTION, &content.notification_id);
            xml.push_str("<action content=\"Snooze\" arguments=\"");
            xml.push_str(&xml_text(&arguments));
            xml.push_str("\"/>");
        }
        if choices.contains(&AlertChoice::Open) {
            let arguments = encode_toast_args(AlertChoice::Open.id(), &content.notification_id);
            xml.push_str("<action content=\"");
            xml.push_str(&xml_text(AlertChoice::Open.title()));
            xml.push_str("\" arguments=\"");
            xml.push_str(&xml_text(&arguments));
            xml.push_str("\"/>");
        }
        xml.push_str("</actions>");
    }
    xml.push_str("</toast>");
    xml
}

fn local_time_zone() -> String {
    iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".to_owned())
}

#[implement(IClassFactory)]
struct ToastActivatorFactory {
    app: DesktopAppHandle,
}

impl IClassFactory_Impl for ToastActivatorFactory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<'_, windows::core::IUnknown>,
        interface: *const GUID,
        object: *mut *mut core::ffi::c_void,
    ) -> windows::core::Result<()> {
        if outer.is_some() {
            return Err(windows::Win32::Foundation::CLASS_E_NOAGGREGATION.into());
        }
        let activator: INotificationActivationCallback = ToastActivator {
            app: self.app.clone(),
        }
        .into();
        let answer = unsafe { windows::core::Interface::query(&activator, interface, object) };
        if answer.is_ok() {
            Ok(())
        } else {
            Err(answer.into())
        }
    }

    fn LockServer(&self, _lock: windows::core::BOOL) -> windows::core::Result<()> {
        Ok(())
    }
}

#[implement(INotificationActivationCallback)]
struct ToastActivator {
    app: DesktopAppHandle,
}

impl INotificationActivationCallback_Impl for ToastActivator_Impl {
    fn Activate(
        &self,
        _app_user_model_id: &PCWSTR,
        invoked_args: &PCWSTR,
        data: *const NOTIFICATION_USER_INPUT_DATA,
        count: u32,
    ) -> windows::core::Result<()> {
        let raw_args = if invoked_args.is_null() {
            String::new()
        } else {
            unsafe { invoked_args.to_string() }.unwrap_or_default()
        };
        let (action_spec, notification_id) = decode_toast_args(&raw_args);
        let selected_action = if action_spec == SNOOZE_INPUT_ACTION {
            read_user_input(data, count, SNOOZE_INPUT_ID)
                .unwrap_or_else(|| AlertChoice::SnoozeFifteenMinutes.id().to_owned())
        } else {
            action_spec.to_owned()
        };
        let response = if selected_action.is_empty() {
            None
        } else {
            facets_ipc::alert_response(&selected_action, local_time_zone())
        };
        if let Some(facets_ipc::AlertResponseDto::Act { action }) = response {
            if !notification_id.is_empty() {
                self.app
                    .state::<BackgroundNotificationHost>()
                    .handle_action(&self.app, notification_id, action);
            }
            return Ok(());
        }
        crate::hosts::open_urls(&self.app, &[]);
        if !notification_id.is_empty() {
            self.app
                .state::<BackgroundNotificationHost>()
                .handle_click(&self.app, notification_id);
        }
        Ok(())
    }
}

fn read_user_input(
    data: *const NOTIFICATION_USER_INPUT_DATA,
    count: u32,
    target_key: &str,
) -> Option<String> {
    if data.is_null() || count == 0 {
        return None;
    }
    let items = unsafe { std::slice::from_raw_parts(data, count as usize) };
    for item in items {
        if item.Key.is_null() || item.Value.is_null() {
            continue;
        }
        let Ok(key) = (unsafe { item.Key.to_string() }) else {
            return None;
        };
        if key == target_key {
            return match unsafe { item.Value.to_string() } {
                Ok(value) => Some(value),
                Err(error) => {
                    drop(error);
                    None
                }
            };
        }
    }
    None
}

fn xml_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

impl BackgroundNotificationBridge for WindowsBackgroundNotificationBridge {
    fn authorize(&self, on_answer: AuthorizationAnswer) -> NotificationAuthorization {
        let answer = match create_toast_notifier().and_then(|notifier| notifier.Setting()) {
            Ok(NotificationSetting::Enabled) => NotificationAuthorization::Granted,
            Ok(_) => NotificationAuthorization::Denied,
            Err(error) => {
                drop(error);
                self.record(
                    "native-notification-authorize",
                    RuntimeDiagnosticStage::NATIVE_NOTIFICATION_AUTHORIZE,
                    Class::NOTIFICATION_AUTHORIZE_WINDOWS_TOAST_SETTING_UNAVAILABLE,
                );
                NotificationAuthorization::Unavailable
            }
        };
        on_answer(answer);
        answer
    }

    fn submit(
        &self,
        _handoff: &NativeHostHandoffLease<'_>,
        content: &BackgroundReminderDeliveryRequest,
    ) -> Result<SubmissionConfirmation, &'static str> {
        match self.show(content) {
            Ok(()) => Ok(Box::new(|| Ok(()))),
            Err(error) => {
                drop(error);
                self.record(
                    "native-notification-submit",
                    RuntimeDiagnosticStage::NATIVE_NOTIFICATION_SUBMIT,
                    Class::NOTIFICATION_SUBMIT_WINDOWS_TOAST_FAILED,
                );
                Err("background-notification-submit-failed")
            }
        }
    }

    fn withdraw_pending(&self) {}

    fn clear_reminder(&self, notification_id: &str) -> Result<(), &'static str> {
        let tag = toast_tag(notification_id);
        let group = HSTRING::from(TOAST_GROUP);
        ToastNotificationManager::History()
            .and_then(|history| {
                history.RemoveGroupedTag(&tag, &group).or_else(|_| {
                    history.RemoveGroupedTagWithId(&tag, &group, &HSTRING::from(APP_USER_MODEL_ID))
                })
            })
            .map_err(|error| {
                drop(error);
                "background-notification-clear-failed"
            })
    }

    fn time_zone(&self) -> String {
        local_time_zone()
    }
}
