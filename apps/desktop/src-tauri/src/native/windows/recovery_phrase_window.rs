use std::cell::RefCell;
use std::ffi::{c_char, c_void, CStr};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{LocalFree, HLOCAL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, GetStockObject, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    COLOR_WINDOW, DEFAULT_CHARSET, DEFAULT_GUI_FONT, FF_DONTCARE, HFONT, HGDIOBJ,
    OUT_DEFAULT_PRECIS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{LocalAlloc, LMEM_FIXED};
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::UI::Controls::Dialogs::{GetSaveFileNameW, OFN_OVERWRITEPROMPT, OPENFILENAMEW};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::native::windows::{read_edit_text, record_window_outcome, DEADLINE_TIMER};

const WM_CEREMONY_CANCEL: u32 = WM_APP + 1;
const ID_DISMISS: i32 = 100;
const ID_EXPORT: i32 = 101;
const ID_ANALOG_NEXT: i32 = 102;
const ID_BACK_TO_WORDS: i32 = 103;
const ID_CONFIRM: i32 = 104;
const ID_FIRST_ENTRY: i32 = 200;
const MANUAL_TIMEOUT: &str = "native-manual-verification-window-timeout";
const MANUAL_CANCELLED_INDEX: usize = 4;
const CANCEL_REASONS: [&str; 5] = [
    "native-recovery-window-vault-locked",
    "native-recovery-window-logged-out",
    "native-recovery-window-quit",
    "native-recovery-window-authority-lost",
    "native-manual-verification-window-cancelled",
];
const WINDOW_UNAVAILABLE: &str = "native-recovery-window-unavailable";
const INVALID_INPUT: &str = "invalid-native-recovery-window-input";
const EN_CHANGE_CODE: u16 = 0x0300;

struct Observation {
    ceremony_id: u64,
    context: usize,
    callback: extern "C" fn(*const c_void, u64, u32),
}

static OBSERVATION: Mutex<Option<Observation>> = Mutex::new(None);

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveWindow {
    Recovery(u64),
    ManualVerification(u64),
}

static ACTIVE_WINDOW: Mutex<Option<(ActiveWindow, isize)>> = Mutex::new(None);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChallengeSlot {
    position: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ShowRequest {
    ceremony_id: u64,
    words: Vec<zeroize::Zeroizing<String>>,
    challenge_slots: Vec<ChallengeSlot>,
    valid_words: Vec<String>,
    replaces_earlier_phrase: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RestoreRequest {
    ceremony_id: u64,
    purpose: String,
    word_count: usize,
    valid_words: Vec<String>,
}

type Outcome = Result<Option<Vec<(usize, zeroize::Zeroizing<String>)>>, &'static str>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum WindowMode {
    TwoStepReveal,
    EntryOnly,
    ManualVerify,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RevealStep {
    Words,
    Confirm,
}

struct Ceremony {
    mode: WindowMode,
    step: RevealStep,
    words: Vec<zeroize::Zeroizing<String>>,
    entry_positions: Vec<usize>,
    valid_words: Vec<String>,
    word_step_controls: Vec<HWND>,
    word_labels: Vec<HWND>,
    confirm_step_controls: Vec<HWND>,
    entries: Vec<HWND>,
    validation: HWND,
    primary_word_button: HWND,
    outcome: Option<Outcome>,
    font: HFONT,
    title_font: HFONT,
    deadline_unix_ms: Option<u64>,
    updating_entries: bool,
}

thread_local! {
    static CEREMONY: RefCell<Option<Ceremony>> = const { RefCell::new(None) };
}

pub(crate) fn native_response_alloc(bytes: &[u8]) -> *mut c_char {
    let raw = unsafe { LocalAlloc(LMEM_FIXED, bytes.len() + 1) };
    let Ok(memory) = raw else {
        return std::ptr::null_mut();
    };
    let pointer = memory.0.cast::<u8>();
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), pointer, bytes.len());
        *pointer.add(bytes.len()) = 0;
    }
    pointer.cast::<c_char>()
}

pub(crate) unsafe fn native_response_free(response_json: *mut c_char) {
    if response_json.is_null() {
        return;
    }
    unsafe {
        let len = CStr::from_ptr(response_json).to_bytes().len();
        std::ptr::write_bytes(response_json.cast::<u8>(), 0, len + 1);
        let _ = LocalFree(Some(HLOCAL(response_json.cast())));
    }
}

pub(crate) unsafe fn facets_native_recovery_phrase_begin_lifecycle_observation(
    ceremony_id: u64,
    context: *const c_void,
    callback: Option<extern "C" fn(*const c_void, u64, u32)>,
) -> u8 {
    let Some(callback) = callback else {
        return 0;
    };
    *OBSERVATION.lock().unwrap_or_else(PoisonError::into_inner) = Some(Observation {
        ceremony_id,
        context: context as usize,
        callback,
    });
    1
}

pub(crate) unsafe fn facets_native_recovery_phrase_end_lifecycle_observation(ceremony_id: u64) {
    let mut guard = OBSERVATION.lock().unwrap_or_else(PoisonError::into_inner);
    if guard
        .as_ref()
        .is_some_and(|active| active.ceremony_id == ceremony_id)
    {
        *guard = None;
    }
}

pub(crate) unsafe fn facets_native_recovery_phrase_show(
    request_json: *const c_char,
    diagnostic_callback: Option<extern "C" fn(u32)>,
) -> *mut c_char {
    let stage = |code: u32| {
        if let Some(callback) = diagnostic_callback {
            callback(code);
        }
    };
    let Some(request) = (unsafe { parse::<ShowRequest>(request_json) }) else {
        return respond(Err(INVALID_INPUT));
    };
    if request.ceremony_id == 0
        || request.words.len() != facets_runtime::RECOVERY_PHRASE_WORD_COUNT
        || request.challenge_slots.len() != facets_runtime::RECOVERY_PHRASE_WORD_COUNT
        || request.valid_words.len() != 2048
    {
        return respond(Err(INVALID_INPUT));
    }
    stage(1);
    let positions: Vec<usize> = request
        .challenge_slots
        .iter()
        .map(|slot| slot.position)
        .collect();
    let expected_positions: Vec<usize> = (1..=facets_runtime::RECOVERY_PHRASE_WORD_COUNT).collect();
    if positions != expected_positions {
        return respond(Err(INVALID_INPUT));
    }
    let instructions = if request.replaces_earlier_phrase {
        "This new phrase replaces your earlier one, which no longer works. Write these 24 words down in order and keep them somewhere safe."
    } else {
        "Write these 24 words down in order and keep them somewhere safe. If you lose this phrase, we cannot help you recover your data."
    };
    stage(2);
    let outcome = run_window(
        ActiveWindow::Recovery(request.ceremony_id),
        "Your recovery phrase",
        instructions,
        "Confirm recovery phrase",
        Ceremony::new(
            WindowMode::TwoStepReveal,
            request.words,
            positions,
            request.valid_words,
        ),
        &stage,
    );
    stage(5);
    respond(outcome)
}

pub(crate) unsafe fn facets_native_recovery_phrase_restore(
    request_json: *const c_char,
) -> *mut c_char {
    let Some(request) = (unsafe { parse::<RestoreRequest>(request_json) }) else {
        return respond(Err(INVALID_INPUT));
    };
    if request.ceremony_id == 0
        || request.word_count != facets_runtime::RECOVERY_PHRASE_WORD_COUNT
        || request.valid_words.len() != 2048
    {
        return respond(Err(INVALID_INPUT));
    }
    let (title, instructions, confirm_label) = match request.purpose.as_str() {
        "backup-save" => (
            "Save encrypted backup",
            "Enter the recovery phrase to authorize this local encrypted backup. The words are not sent to the webview.",
            "Authorize backup",
        ),
        "backup-restore" => (
            "Restore encrypted backup",
            "Enter the recovery phrase to unlock this local encrypted backup. The words are not sent to the webview.",
            "Unlock backup",
        ),
        "account-deletion" => (
            "Delete your account",
            "Enter the recovery phrase to delete your account and its backups from Facets' servers. Your data on this PC stays. The words are not sent to the webview.",
            "Delete account",
        ),
        _ => (
            "Restore local access",
            "Enter the recovery phrase in this native window. The words are not sent to the webview.",
            "Restore local access",
        ),
    };
    let positions: Vec<usize> = (1..=request.word_count).collect();
    let outcome = run_window(
        ActiveWindow::Recovery(request.ceremony_id),
        title,
        instructions,
        confirm_label,
        Ceremony::new(
            WindowMode::EntryOnly,
            Vec::new(),
            positions,
            request.valid_words,
        ),
        &|_| {},
    );
    respond(outcome)
}

pub(crate) unsafe fn facets_native_recovery_phrase_cancel(ceremony_id: u64, reason_code: u32) {
    let handle = ACTIVE_WINDOW
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .filter(|(active, _)| *active == ActiveWindow::Recovery(ceremony_id))
        .map(|(_, hwnd)| hwnd);
    if let Some(hwnd) = handle {
        let index = usize::try_from(reason_code)
            .unwrap_or(1)
            .saturating_sub(1)
            .min(3);
        unsafe {
            let _ = PostMessageW(
                Some(HWND(hwnd as *mut c_void)),
                WM_CEREMONY_CANCEL,
                WPARAM(index),
                LPARAM(0),
            );
        }
    }
}

pub(crate) unsafe fn facets_native_recovery_phrase_free_string(response_json: *mut c_char) {
    unsafe { native_response_free(response_json) }
}

unsafe fn parse<T: for<'a> Deserialize<'a>>(request_json: *const c_char) -> Option<T> {
    if request_json.is_null() {
        return None;
    }
    let bytes = unsafe { CStr::from_ptr(request_json) }.to_bytes();
    match serde_json::from_slice(bytes) {
        Ok(parsed) => Some(parsed),
        Err(error) => {
            drop(error);
            None
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ResponseWire<'a> {
    status: &'static str,
    confirmed_words: Option<Vec<ConfirmedWordWire<'a>>>,
    error_code: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConfirmedWordWire<'a> {
    position: usize,
    word: &'a str,
}

fn respond(outcome: Outcome) -> *mut c_char {
    let response = match &outcome {
        Ok(Some(words)) => ResponseWire {
            status: "confirmed",
            confirmed_words: Some(
                words
                    .iter()
                    .map(|(position, word)| ConfirmedWordWire {
                        position: *position,
                        word: word.as_str(),
                    })
                    .collect(),
            ),
            error_code: None,
        },
        Ok(None) => ResponseWire {
            status: "dismissed",
            confirmed_words: None,
            error_code: None,
        },
        Err(code) => ResponseWire {
            status: "failed",
            confirmed_words: None,
            error_code: Some(code),
        },
    };
    match serde_json::to_vec(&response) {
        Ok(encoded) => native_response_alloc(zeroize::Zeroizing::new(encoded).as_slice()),
        Err(error) => {
            drop(error);
            std::ptr::null_mut()
        }
    }
}

impl Ceremony {
    fn new(
        mode: WindowMode,
        words: Vec<zeroize::Zeroizing<String>>,
        entry_positions: Vec<usize>,
        valid_words: Vec<String>,
    ) -> Self {
        let step = match mode {
            WindowMode::TwoStepReveal | WindowMode::ManualVerify => RevealStep::Words,
            WindowMode::EntryOnly => RevealStep::Confirm,
        };
        Self {
            mode,
            step,
            words,
            entry_positions,
            valid_words,
            word_step_controls: Vec::new(),
            word_labels: Vec::new(),
            confirm_step_controls: Vec::new(),
            entries: Vec::new(),
            validation: HWND::default(),
            primary_word_button: HWND::default(),
            outcome: None,
            font: HFONT::default(),
            title_font: HFONT::default(),
            deadline_unix_ms: None,
            updating_entries: false,
        }
    }

    fn show_step(&mut self, step: RevealStep) {
        self.step = step;
        let words_cmd = if step == RevealStep::Words {
            SW_SHOW
        } else {
            SW_HIDE
        };
        let confirm_cmd = if step == RevealStep::Confirm {
            SW_SHOW
        } else {
            SW_HIDE
        };
        if step == RevealStep::Words {
            for (index, label) in self.word_labels.iter().enumerate() {
                if let Some(word) = self.words.get(index) {
                    let text = zeroize::Zeroizing::new(format!("{}. {}", index + 1, word.as_str()));
                    unsafe { drop(SetWindowTextW(*label, &HSTRING::from(text.as_str()))) };
                }
            }
        } else {
            for label in &self.word_labels {
                unsafe { drop(SetWindowTextW(*label, w!(""))) };
            }
        }
        for control in &self.word_step_controls {
            unsafe {
                let _ = ShowWindow(*control, words_cmd);
            }
        }
        for control in &self.confirm_step_controls {
            unsafe {
                let _ = ShowWindow(*control, confirm_cmd);
            }
        }
        unsafe { drop(SetWindowTextW(self.validation, w!(""))) };
        let focus_target = match step {
            RevealStep::Words => {
                (self.primary_word_button.0 as usize != 0).then_some(self.primary_word_button)
            }
            RevealStep::Confirm => self.entries.first().copied(),
        };
        if let Some(target) = focus_target {
            unsafe { drop(SetFocus(Some(target))) };
        }
    }

    fn handle_entry_change(&mut self, control_id: i32) {
        if self.updating_entries {
            return;
        }
        let index = usize::try_from(control_id - ID_FIRST_ENTRY).unwrap_or(usize::MAX);
        let Some(&entry) = self.entries.get(index) else {
            return;
        };
        unsafe { drop(SetWindowTextW(self.validation, w!(""))) };
        let raw = read_edit_text(entry);
        let tokens: Vec<&str> = raw.split_whitespace().collect();
        if tokens.len() != self.entries.len() {
            return;
        }
        self.updating_entries = true;
        for (slot_index, word) in tokens.iter().enumerate() {
            if let Some(&target) = self.entries.get(slot_index) {
                let normalized = zeroize::Zeroizing::new(word.trim().to_lowercase());
                unsafe { drop(SetWindowTextW(target, &HSTRING::from(normalized.as_str()))) };
            }
        }
        self.updating_entries = false;
    }

    fn confirm(&mut self) {
        if self.mode == WindowMode::ManualVerify {
            self.outcome = Some(Ok(Some(Vec::new())));
            return;
        }
        let mut confirmed = Vec::new();
        for (index, position) in self.entry_positions.iter().copied().enumerate() {
            let entry = self.entries[index];
            let typed = zeroize::Zeroizing::new(read_edit_text(entry).trim().to_lowercase());
            let message = if typed.is_empty() {
                Some(format!("Enter word {position}."))
            } else if !self.valid_words.iter().any(|word| word == typed.as_str()) {
                Some(format!(
                    "Word {position} doesn't look right. Check what you wrote down and try again."
                ))
            } else if self
                .words
                .get(position - 1)
                .is_some_and(|expected| expected.as_str() != typed.as_str())
            {
                Some(format!(
                    "Word {position} doesn't match. Check what you wrote down and try again."
                ))
            } else {
                None
            };
            if let Some(message) = message {
                unsafe {
                    drop(SetWindowTextW(self.validation, &HSTRING::from(message)));
                    drop(SetFocus(Some(entry)));
                }
                return;
            }
            confirmed.push((position, typed));
        }
        self.outcome = Some(Ok(Some(confirmed)));
    }

    fn confirm_from_exported_pdf(&mut self) {
        let confirmed: Vec<(usize, zeroize::Zeroizing<String>)> = self
            .words
            .iter()
            .enumerate()
            .map(|(index, word)| (index + 1, word.clone()))
            .collect();
        self.outcome = Some(Ok(Some(confirmed)));
    }

    fn clear(&self) {
        for control in self.entries.iter().chain(self.word_labels.iter()) {
            unsafe { drop(SetWindowTextW(*control, w!(""))) };
        }
    }
}

fn run_window(
    active: ActiveWindow,
    title: &str,
    instructions: &str,
    confirm_label: &str,
    ceremony: Ceremony,
    stage: &dyn Fn(u32),
) -> Outcome {
    let mode = ceremony.mode;
    let deadline_unix_ms = ceremony.deadline_unix_ms;
    CEREMONY.with(|slot| *slot.borrow_mut() = Some(ceremony));
    let hwnd = match unsafe { build_window(mode, title, instructions, confirm_label) } {
        Some(hwnd) => hwnd,
        None => {
            CEREMONY.with(|slot| slot.borrow_mut().take());
            return Err(WINDOW_UNAVAILABLE);
        }
    };
    stage(3);
    let mut affinity = 0u32;
    let excluded = unsafe {
        SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE).is_ok()
            && GetWindowDisplayAffinity(hwnd, &mut affinity).is_ok()
            && affinity == WDA_EXCLUDEFROMCAPTURE.0
    };
    if !excluded {
        finish(Err(WINDOW_UNAVAILABLE));
    } else {
        *ACTIVE_WINDOW.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((active, hwnd.0 as isize));
        stage(4);
        if let Some(deadline_unix_ms) = deadline_unix_ms {
            let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().unwrap_or(u64::MAX);
            let remaining = deadline_unix_ms
                .saturating_sub(now_unix_ms)
                .min(u32::MAX as u64);
            unsafe { SetTimer(Some(hwnd), DEADLINE_TIMER, remaining as u32, None) };
        }
        unsafe {
            drop(WTSRegisterSessionNotification(
                hwnd,
                NOTIFY_FOR_THIS_SESSION,
            ));
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
        CEREMONY.with(|slot| {
            if let Some(ceremony) = slot.borrow_mut().as_mut() {
                let initial = ceremony.step;
                ceremony.show_step(initial);
            }
        });
        let mut message = MSG::default();
        while CEREMONY.with(|slot| {
            slot.borrow()
                .as_ref()
                .is_some_and(|ceremony| ceremony.outcome.is_none())
        }) {
            if !unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
                break;
            }
            unsafe {
                if !IsDialogMessageW(hwnd, &message).as_bool() {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
        }
    }
    *ACTIVE_WINDOW.lock().unwrap_or_else(PoisonError::into_inner) = None;
    let outcome = CEREMONY
        .with(|slot| slot.borrow_mut().take())
        .and_then(|mut ceremony| {
            ceremony.clear();
            unsafe {
                let _ = DeleteObject(HGDIOBJ(ceremony.font.0));
                let _ = DeleteObject(HGDIOBJ(ceremony.title_font.0));
            }
            ceremony.outcome.take()
        });
    unsafe {
        let _ = KillTimer(Some(hwnd), DEADLINE_TIMER);
        drop(WTSUnRegisterSessionNotification(hwnd));
        drop(DestroyWindow(hwnd));
    }
    outcome.unwrap_or(Err(WINDOW_UNAVAILABLE))
}

fn finish(outcome: Outcome) {
    CEREMONY.with(|slot| record_window_outcome(slot, |ceremony| &mut ceremony.outcome, outcome));
}

fn notify_lifecycle(reason: u32) {
    if let Some(active) = OBSERVATION
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
    {
        (active.callback)(active.context as *const c_void, active.ceremony_id, reason);
    }
}

unsafe extern "system" fn window_procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_COMMAND => {
            let control_id = (wparam.0 & 0xffff) as i32;
            let notify_code = ((wparam.0 >> 16) & 0xffff) as u16;
            if notify_code == EN_CHANGE_CODE && control_id >= ID_FIRST_ENTRY {
                CEREMONY.with(|slot| {
                    if let Some(ceremony) = slot.borrow_mut().as_mut() {
                        ceremony.handle_entry_change(control_id);
                    }
                });
                return LRESULT(0);
            }
            match control_id {
                ID_DISMISS | 2 => finish(Ok(None)),
                ID_ANALOG_NEXT => CEREMONY.with(|slot| {
                    if let Some(ceremony) = slot.borrow_mut().as_mut() {
                        ceremony.show_step(RevealStep::Confirm);
                    }
                }),
                ID_BACK_TO_WORDS => CEREMONY.with(|slot| {
                    if let Some(ceremony) = slot.borrow_mut().as_mut() {
                        ceremony.show_step(RevealStep::Words);
                    }
                }),
                ID_CONFIRM => CEREMONY.with(|slot| {
                    if let Some(ceremony) = slot.borrow_mut().as_mut() {
                        ceremony.confirm();
                    }
                }),
                ID_EXPORT => {
                    let words = CEREMONY.with(|slot| {
                        slot.borrow()
                            .as_ref()
                            .map(|ceremony| ceremony.words.clone())
                    });
                    if let Some(words) = words {
                        if export_pdf(hwnd, &words) {
                            CEREMONY.with(|slot| {
                                if let Some(ceremony) = slot.borrow_mut().as_mut() {
                                    ceremony.confirm_from_exported_pdf();
                                }
                            });
                        }
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            finish(Ok(None));
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == DEADLINE_TIMER => {
            finish(Err(MANUAL_TIMEOUT));
            LRESULT(0)
        }
        WM_CEREMONY_CANCEL => {
            finish(Err(CANCEL_REASONS[wparam.0.min(CANCEL_REASONS.len() - 1)]));
            LRESULT(0)
        }
        WM_WTSSESSION_CHANGE if wparam.0 == WTS_SESSION_LOCK as usize => {
            notify_lifecycle(1);
            finish(Err("native-recovery-window-vault-locked"));
            LRESULT(0)
        }
        WM_POWERBROADCAST if wparam.0 == PBT_APMSUSPEND as usize => {
            notify_lifecycle(1);
            finish(Err("native-recovery-window-vault-locked"));
            LRESULT(1)
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

unsafe fn build_window(
    mode: WindowMode,
    title: &str,
    instructions: &str,
    confirm_label: &str,
) -> Option<HWND> {
    let scale = |value: i32| value * unsafe { GetDpiForSystem() } as i32 / 96;
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else {
        return None;
    };
    let class = w!("FacetsRecoveryPhraseWindow");
    let registration = WNDCLASSW {
        lpfnWndProc: Some(window_procedure),
        hInstance: instance.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH((COLOR_WINDOW.0 + 1) as *mut c_void),
        lpszClassName: class,
        ..Default::default()
    };
    unsafe { RegisterClassW(&registration) };

    let font = unsafe {
        CreateFontW(
            -scale(14),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            FF_DONTCARE.0 as u32,
            w!("Segoe UI"),
        )
    };
    let font = if font.0.is_null() {
        HFONT(unsafe { GetStockObject(DEFAULT_GUI_FONT) }.0)
    } else {
        font
    };
    let title_font = unsafe {
        CreateFontW(
            -scale(20),
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            FF_DONTCARE.0 as u32,
            w!("Segoe UI"),
        )
    };
    let title_font = if title_font.0.is_null() {
        font
    } else {
        title_font
    };

    let (words, positions) = CEREMONY.with(|slot| {
        let borrow = slot.borrow();
        let ceremony = borrow.as_ref().expect("ceremony state initialized");
        (ceremony.words.clone(), ceremony.entry_positions.clone())
    });

    let width = 720;
    let height = match mode {
        WindowMode::ManualVerify => 420,
        WindowMode::TwoStepReveal | WindowMode::EntryOnly => 560,
    };

    let mut rect = windows::Win32::Foundation::RECT {
        left: 0,
        top: 0,
        right: scale(width),
        bottom: scale(height),
    };
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
    let _ = unsafe { AdjustWindowRectEx(&mut rect, style, false, WS_EX_DLGMODALFRAME) };
    let window_w = rect.right - rect.left;
    let window_h = rect.bottom - rect.top;
    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let hwnd = match unsafe {
        CreateWindowExW(
            WS_EX_DLGMODALFRAME,
            class,
            &HSTRING::from(title),
            style,
            ((screen_w - window_w) / 2).max(0),
            ((screen_h - window_h) / 2).max(0),
            window_w,
            window_h,
            None,
            None,
            Some(instance.into()),
            None,
        )
    } {
        Ok(hwnd) => hwnd,
        Err(error) => {
            drop(error);
            return None;
        }
    };

    let add = |class_name: PCWSTR,
               text: &str,
               control_style: WINDOW_STYLE,
               ex_style: WINDOW_EX_STYLE,
               x: i32,
               y: i32,
               w: i32,
               h: i32,
               id: i32,
               control_font: HFONT| {
        let child = match unsafe {
            CreateWindowExW(
                ex_style,
                class_name,
                &HSTRING::from(text),
                WS_CHILD | WS_VISIBLE | control_style,
                scale(x),
                scale(y),
                scale(w),
                scale(h),
                Some(hwnd),
                Some(HMENU(id as isize as *mut c_void)),
                Some(instance.into()),
                None,
            )
        } {
            Ok(child) => child,
            Err(error) => {
                drop(error);
                return None;
            }
        };
        unsafe {
            SendMessageW(
                child,
                WM_SETFONT,
                Some(WPARAM(control_font.0 as usize)),
                Some(LPARAM(1)),
            );
        }
        Some(child)
    };

    let mut word_step_controls = Vec::new();
    let mut word_labels = Vec::new();
    let mut confirm_step_controls = Vec::new();
    let mut entries = Vec::new();
    let mut primary_word_button = HWND::default();

    match mode {
        WindowMode::ManualVerify => {
            word_step_controls.push(add(
                w!("STATIC"),
                title,
                WINDOW_STYLE(0),
                WINDOW_EX_STYLE(0),
                24,
                20,
                672,
                30,
                0,
                title_font,
            )?);
            word_step_controls.push(add(
                w!("STATIC"),
                instructions,
                WINDOW_STYLE(0),
                WINDOW_EX_STYLE(0),
                24,
                56,
                672,
                44,
                0,
                font,
            )?);
            let cols = 3;
            for (index, word) in words.iter().enumerate() {
                let col = (index % cols) as i32;
                let row = (index / cols) as i32;
                let label_text = format!("{}. {}", index + 1, word.as_str());
                let label = add(
                    w!("STATIC"),
                    &label_text,
                    WINDOW_STYLE(0),
                    WINDOW_EX_STYLE(0),
                    24 + col * 224,
                    114 + row * 28,
                    212,
                    22,
                    0,
                    font,
                )?;
                word_labels.push(label);
                word_step_controls.push(label);
            }
            let btn = add(
                w!("BUTTON"),
                confirm_label,
                WS_TABSTOP | WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
                WINDOW_EX_STYLE(0),
                24,
                height - 56,
                160,
                34,
                ID_CONFIRM,
                font,
            )?;
            primary_word_button = btn;
            word_step_controls.push(btn);
            word_step_controls.push(add(
                w!("BUTTON"),
                "Dismiss",
                WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
                WINDOW_EX_STYLE(0),
                198,
                height - 56,
                110,
                34,
                ID_DISMISS,
                font,
            )?);
        }
        WindowMode::TwoStepReveal => {
            word_step_controls.push(add(
                w!("STATIC"),
                title,
                WINDOW_STYLE(0),
                WINDOW_EX_STYLE(0),
                24,
                20,
                672,
                30,
                0,
                title_font,
            )?);
            word_step_controls.push(add(
                w!("STATIC"),
                instructions,
                WINDOW_STYLE(0),
                WINDOW_EX_STYLE(0),
                24,
                56,
                672,
                44,
                0,
                font,
            )?);
            let cols = 4;
            for index in 0..words.len() {
                let col = (index % cols) as i32;
                let row = (index / cols) as i32;
                let label = add(
                    w!("STATIC"),
                    "",
                    WINDOW_STYLE(0),
                    WINDOW_EX_STYLE(0),
                    36 + col * 166,
                    118 + row * 34,
                    156,
                    24,
                    0,
                    font,
                )?;
                word_labels.push(label);
                word_step_controls.push(label);
            }
            let export_btn = add(
                w!("BUTTON"),
                "Save the PDF and continue \u{2014} Keep it digital",
                WS_TABSTOP | WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
                WINDOW_EX_STYLE(0),
                24,
                356,
                672,
                38,
                ID_EXPORT,
                font,
            )?;
            primary_word_button = export_btn;
            word_step_controls.push(export_btn);
            word_step_controls.push(add(
                w!("BUTTON"),
                "I'm analog, I'll write these words down and enter them on the next screen",
                WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
                WINDOW_EX_STYLE(0),
                24,
                404,
                672,
                38,
                ID_ANALOG_NEXT,
                font,
            )?);
            word_step_controls.push(add(
                w!("BUTTON"),
                "Dismiss",
                WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
                WINDOW_EX_STYLE(0),
                24,
                492,
                110,
                34,
                ID_DISMISS,
                font,
            )?);

            confirm_step_controls.push(add(
                w!("STATIC"),
                "Confirm your phrase",
                WINDOW_STYLE(0),
                WINDOW_EX_STYLE(0),
                24,
                20,
                672,
                30,
                0,
                title_font,
            )?);
            confirm_step_controls.push(add(
                w!("STATIC"),
                "Type the 24 words you wrote down in order to confirm you have them.",
                WINDOW_STYLE(0),
                WINDOW_EX_STYLE(0),
                24,
                56,
                672,
                30,
                0,
                font,
            )?);
            let entry_cols = 3;
            for (index, position) in positions.iter().copied().enumerate() {
                let col = (index % entry_cols) as i32;
                let row = (index / entry_cols) as i32;
                let x = 24 + col * 228;
                let y = 98 + row * 38;
                confirm_step_controls.push(add(
                    w!("STATIC"),
                    &format!("Word {position}"),
                    WINDOW_STYLE(0),
                    WINDOW_EX_STYLE(0),
                    x,
                    y + 4,
                    66,
                    22,
                    0,
                    font,
                )?);
                let field = add(
                    w!("EDIT"),
                    "",
                    WS_TABSTOP | WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                    WS_EX_CLIENTEDGE,
                    x + 70,
                    y,
                    146,
                    28,
                    ID_FIRST_ENTRY + index as i32,
                    font,
                )?;
                entries.push(field);
                confirm_step_controls.push(field);
            }
            confirm_step_controls.push(add(
                w!("BUTTON"),
                confirm_label,
                WS_TABSTOP | WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
                WINDOW_EX_STYLE(0),
                24,
                492,
                210,
                34,
                ID_CONFIRM,
                font,
            )?);
            confirm_step_controls.push(add(
                w!("BUTTON"),
                "Back to words",
                WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
                WINDOW_EX_STYLE(0),
                246,
                492,
                130,
                34,
                ID_BACK_TO_WORDS,
                font,
            )?);
            confirm_step_controls.push(add(
                w!("BUTTON"),
                "Dismiss",
                WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
                WINDOW_EX_STYLE(0),
                388,
                492,
                110,
                34,
                ID_DISMISS,
                font,
            )?);
        }
        WindowMode::EntryOnly => {
            confirm_step_controls.push(add(
                w!("STATIC"),
                title,
                WINDOW_STYLE(0),
                WINDOW_EX_STYLE(0),
                24,
                20,
                672,
                30,
                0,
                title_font,
            )?);
            confirm_step_controls.push(add(
                w!("STATIC"),
                instructions,
                WINDOW_STYLE(0),
                WINDOW_EX_STYLE(0),
                24,
                56,
                672,
                36,
                0,
                font,
            )?);
            let entry_cols = 3;
            for (index, position) in positions.iter().copied().enumerate() {
                let col = (index % entry_cols) as i32;
                let row = (index / entry_cols) as i32;
                let x = 24 + col * 228;
                let y = 102 + row * 38;
                confirm_step_controls.push(add(
                    w!("STATIC"),
                    &format!("Word {position}"),
                    WINDOW_STYLE(0),
                    WINDOW_EX_STYLE(0),
                    x,
                    y + 4,
                    66,
                    22,
                    0,
                    font,
                )?);
                let field = add(
                    w!("EDIT"),
                    "",
                    WS_TABSTOP | WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                    WS_EX_CLIENTEDGE,
                    x + 70,
                    y,
                    146,
                    28,
                    ID_FIRST_ENTRY + index as i32,
                    font,
                )?;
                entries.push(field);
                confirm_step_controls.push(field);
            }
            confirm_step_controls.push(add(
                w!("BUTTON"),
                confirm_label,
                WS_TABSTOP | WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
                WINDOW_EX_STYLE(0),
                24,
                492,
                200,
                34,
                ID_CONFIRM,
                font,
            )?);
            confirm_step_controls.push(add(
                w!("BUTTON"),
                "Dismiss",
                WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
                WINDOW_EX_STYLE(0),
                236,
                492,
                110,
                34,
                ID_DISMISS,
                font,
            )?);
        }
    }

    let validation = add(
        w!("STATIC"),
        "",
        WINDOW_STYLE(0),
        WINDOW_EX_STYLE(0),
        24,
        if mode == WindowMode::ManualVerify {
            height - 90
        } else {
            452
        },
        672,
        28,
        0,
        font,
    )?;

    CEREMONY.with(|slot| {
        if let Some(ceremony) = slot.borrow_mut().as_mut() {
            ceremony.word_step_controls = word_step_controls;
            ceremony.word_labels = word_labels;
            ceremony.confirm_step_controls = confirm_step_controls;
            ceremony.entries = entries;
            ceremony.validation = validation;
            ceremony.primary_word_button = primary_word_button;
            ceremony.font = font;
            ceremony.title_font = title_font;
        }
    });
    Some(hwnd)
}

fn pdf_escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('(', "\\(")
        .replace(')', "\\)")
}

fn recovery_pdf(words: &[zeroize::Zeroizing<String>]) -> zeroize::Zeroizing<Vec<u8>> {
    let mut stream = zeroize::Zeroizing::new(String::from(
        "BT /F1 18 Tf 72 736 Td (Facets Recovery Phrase) Tj ET\n",
    ));
    stream.push_str(
        "BT /F1 11 Tf 72 712 Td (Anyone with this document can access your vault. Store it securely.) Tj ET\n",
    );
    let half = words.len().div_ceil(2);
    for (index, word) in words.iter().enumerate() {
        let col = index / half;
        let row = index % half;
        let x = 72 + col * 240;
        let y = 668 - (row as i32) * 26;
        stream.push_str(&format!(
            "BT /F1 13 Tf {x} {y} Td ({}. {}) Tj ET\n",
            index + 1,
            pdf_escape(word.as_str())
        ));
    }
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>".to_string(),
        format!(
            "<< /Length {} >>\nstream\n{}endstream",
            stream.len(),
            stream.as_str()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    let mut pdf = zeroize::Zeroizing::new(b"%PDF-1.4\n".to_vec());
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, object).as_bytes());
    }
    let table = pdf.len();
    pdf.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    pdf
}

fn export_pdf(owner: HWND, words: &[zeroize::Zeroizing<String>]) -> bool {
    let mut path = [0u16; 1024];
    for (slot, unit) in path
        .iter_mut()
        .zip("Facets Recovery Phrase.pdf".encode_utf16())
    {
        *slot = unit;
    }
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: w!("PDF document\0*.pdf\0\0"),
        lpstrFile: windows::core::PWSTR(path.as_mut_ptr()),
        nMaxFile: path.len() as u32,
        lpstrTitle: w!("Export recovery phrase"),
        lpstrDefExt: w!("pdf"),
        Flags: OFN_OVERWRITEPROMPT,
        ..Default::default()
    };
    if !unsafe { GetSaveFileNameW(&mut dialog) }.as_bool() {
        return false;
    }
    let length = path
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(path.len());
    let target = String::from_utf16_lossy(&path[..length]);
    let pdf = recovery_pdf(words);
    let written = std::fs::write(&target, pdf.as_slice())
        .and_then(|()| std::fs::metadata(&target))
        .is_ok_and(|meta| meta.len() > 0);
    if !written {
        unsafe {
            MessageBoxW(
                Some(owner),
                w!("The recovery phrase PDF could not be exported. Choose another location and try again."),
                w!("Export recovery phrase"),
                MB_OK | MB_ICONWARNING,
            );
        }
        return false;
    }
    true
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManualVerificationRequest {
    peer_display_name: String,
    algorithm_id: String,
    words: Vec<zeroize::Zeroizing<String>>,
    checksum_word: zeroize::Zeroizing<String>,
    expires_at_unix_ms: u64,
}

pub(crate) unsafe fn facets_native_manual_verification_show(
    request_json: *const c_char,
    cancel_epoch: u64,
) -> *mut c_char {
    let Some(request) = (unsafe { parse::<ManualVerificationRequest>(request_json) }) else {
        return respond(Err("invalid-native-manual-verification-input"));
    };
    if request.peer_display_name.is_empty()
        || request.algorithm_id.is_empty()
        || request.words.is_empty()
        || request.checksum_word.is_empty()
    {
        return respond(Err("invalid-native-manual-verification-input"));
    }
    let mut words = request.words;
    words.push(zeroize::Zeroizing::new(format!(
        "checksum: {}",
        request.checksum_word.as_str()
    )));
    let instructions = format!(
        "Compare these words aloud with {}. Confirm only if every word and the checksum match.",
        request.peer_display_name
    );
    let mut ceremony = Ceremony::new(WindowMode::ManualVerify, words, Vec::new(), Vec::new());
    ceremony.deadline_unix_ms = Some(request.expires_at_unix_ms);
    let outcome = run_window(
        ActiveWindow::ManualVerification(cancel_epoch),
        "Verify security words",
        &instructions,
        "Words match",
        ceremony,
        &|_| {},
    );
    respond(outcome)
}

pub(crate) unsafe fn facets_native_manual_verification_cancel_before(cancel_epoch: u64) {
    let handle = ACTIVE_WINDOW
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .filter(|(active, _)| match active {
            ActiveWindow::ManualVerification(epoch) => *epoch < cancel_epoch,
            ActiveWindow::Recovery(_) => false,
        })
        .map(|(_, hwnd)| hwnd);
    if let Some(hwnd) = handle {
        unsafe {
            let _ = PostMessageW(
                Some(HWND(hwnd as *mut c_void)),
                WM_CEREMONY_CANCEL,
                WPARAM(MANUAL_CANCELLED_INDEX),
                LPARAM(0),
            );
        }
    }
}
