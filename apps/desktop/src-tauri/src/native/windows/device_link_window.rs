use std::cell::RefCell;
use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use qrcodegen::{QrCode, QrCodeEcc};
use serde::{Deserialize, Serialize};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, EndPaint, FillRect, GetStockObject,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_WINDOW, DEFAULT_CHARSET, DEFAULT_GUI_FONT,
    FF_DONTCARE, HBRUSH, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::native::windows::{read_edit_text, record_window_outcome, DEADLINE_TIMER};

const WM_DEVICE_LINK_CANCEL: u32 = WM_APP + 2;
const ID_CANCEL: i32 = 100;
const ID_USE_CODE: i32 = 101;
const ID_CODE_EDIT: i32 = 102;

static CANCEL_BEFORE: AtomicU64 = AtomicU64::new(0);
static ACTIVE_LINK_WINDOW: Mutex<Option<(u64, isize)>> = Mutex::new(None);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeviceLinkRequest {
    code_text: Option<zeroize::Zeroizing<String>>,
    expires_at_unix_ms: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeviceLinkResponse<'a> {
    status: &'static str,
    code_text: Option<&'a str>,
}

enum DeviceLinkOutcome {
    Entered(zeroize::Zeroizing<String>),
    Expired,
    Cancelled,
    Unavailable,
}

struct DeviceLinkState {
    entering: bool,
    qr: Option<QrCode>,
    qr_rect: RECT,
    code_edit: HWND,
    status_label: HWND,
    outcome: Option<DeviceLinkOutcome>,
    font: HFONT,
    mono_font: HFONT,
}

thread_local! {
    static STATE: RefCell<Option<DeviceLinkState>> = const { RefCell::new(None) };
}

pub(crate) unsafe fn facets_native_device_link_show(
    request_json: *const c_char,
    cancel_epoch: u64,
) -> *mut c_char {
    unsafe { run_device_link(request_json, cancel_epoch, false) }
}

pub(crate) unsafe fn facets_native_device_link_enter(
    request_json: *const c_char,
    cancel_epoch: u64,
) -> *mut c_char {
    unsafe { run_device_link(request_json, cancel_epoch, true) }
}

pub(crate) unsafe fn facets_native_device_link_cancel_before(cancel_epoch: u64) {
    CANCEL_BEFORE.fetch_max(cancel_epoch, Ordering::SeqCst);
    let handle = ACTIVE_LINK_WINDOW
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .filter(|(epoch, _)| *epoch < cancel_epoch)
        .map(|(_, hwnd)| hwnd);
    if let Some(hwnd) = handle {
        unsafe {
            let _ = PostMessageW(
                Some(HWND(hwnd as *mut c_void)),
                WM_DEVICE_LINK_CANCEL,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

unsafe fn run_device_link(
    request_json: *const c_char,
    cancel_epoch: u64,
    entering: bool,
) -> *mut c_char {
    if request_json.is_null() {
        return respond(DeviceLinkOutcome::Unavailable);
    }
    let bytes = unsafe { CStr::from_ptr(request_json) }.to_bytes();
    let Ok(request) = serde_json::from_slice::<DeviceLinkRequest>(bytes) else {
        return respond(DeviceLinkOutcome::Unavailable);
    };
    if !entering
        && request
            .code_text
            .as_ref()
            .is_none_or(|code| code.trim().is_empty())
    {
        return respond(DeviceLinkOutcome::Unavailable);
    }
    if cancel_epoch < CANCEL_BEFORE.load(Ordering::SeqCst) {
        return respond(DeviceLinkOutcome::Cancelled);
    }

    let qr = if !entering {
        request.code_text.as_ref().and_then(|code| {
            match QrCode::encode_text(code.as_str(), QrCodeEcc::Medium) {
                Ok(encoded) => Some(encoded),
                Err(error) => {
                    drop(error);
                    None
                }
            }
        })
    } else {
        None
    };

    let code_for_display = request.code_text.as_deref().map(String::as_str);
    STATE.with(|slot| {
        *slot.borrow_mut() = Some(DeviceLinkState {
            entering,
            qr,
            qr_rect: RECT::default(),
            code_edit: HWND::default(),
            status_label: HWND::default(),
            outcome: None,
            font: HFONT::default(),
            mono_font: HFONT::default(),
        });
    });

    let hwnd = match unsafe { build_window(entering, code_for_display) } {
        Some(hwnd) => hwnd,
        None => {
            STATE.with(|slot| slot.borrow_mut().take());
            return respond(DeviceLinkOutcome::Unavailable);
        }
    };

    let mut affinity = 0u32;
    let excluded = unsafe {
        SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE).is_ok()
            && GetWindowDisplayAffinity(hwnd, &mut affinity).is_ok()
            && affinity == WDA_EXCLUDEFROMCAPTURE.0
    };
    if !excluded {
        finish(DeviceLinkOutcome::Unavailable);
    } else if cancel_epoch < CANCEL_BEFORE.load(Ordering::SeqCst) {
        finish(DeviceLinkOutcome::Cancelled);
    } else {
        *ACTIVE_LINK_WINDOW
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some((cancel_epoch, hwnd.0 as isize));
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().unwrap_or(u64::MAX);
        let remaining = request
            .expires_at_unix_ms
            .saturating_sub(now_unix_ms)
            .min(u32::MAX as u64);
        if remaining == 0 {
            finish(DeviceLinkOutcome::Expired);
        } else {
            unsafe {
                SetTimer(Some(hwnd), DEADLINE_TIMER, remaining as u32, None);
                drop(WTSRegisterSessionNotification(
                    hwnd,
                    NOTIFY_FOR_THIS_SESSION,
                ));
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SetForegroundWindow(hwnd);
                if entering {
                    let edit = STATE.with(|slot| slot.borrow().as_ref().map(|s| s.code_edit));
                    if let Some(edit) = edit {
                        drop(SetFocus(Some(edit)));
                    }
                }
            }
            let mut message = MSG::default();
            while STATE.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .is_some_and(|state| state.outcome.is_none())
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
    }

    *ACTIVE_LINK_WINDOW
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = None;
    let outcome = STATE
        .with(|slot| slot.borrow_mut().take())
        .and_then(|mut state| {
            if state.code_edit.0 as usize != 0 {
                unsafe { drop(SetWindowTextW(state.code_edit, w!(""))) };
            }
            unsafe {
                let _ = DeleteObject(HGDIOBJ(state.font.0));
                let _ = DeleteObject(HGDIOBJ(state.mono_font.0));
            }
            state.outcome.take()
        })
        .unwrap_or(DeviceLinkOutcome::Unavailable);
    unsafe {
        let _ = KillTimer(Some(hwnd), DEADLINE_TIMER);
        drop(WTSUnRegisterSessionNotification(hwnd));
        drop(DestroyWindow(hwnd));
    }
    respond(outcome)
}

fn respond(outcome: DeviceLinkOutcome) -> *mut c_char {
    let response = match &outcome {
        DeviceLinkOutcome::Entered(code) => DeviceLinkResponse {
            status: "entered",
            code_text: Some(code.as_str()),
        },
        DeviceLinkOutcome::Expired => DeviceLinkResponse {
            status: "expired",
            code_text: None,
        },
        DeviceLinkOutcome::Cancelled => DeviceLinkResponse {
            status: "cancelled",
            code_text: None,
        },
        DeviceLinkOutcome::Unavailable => DeviceLinkResponse {
            status: "native-device-link-window-unavailable",
            code_text: None,
        },
    };
    match serde_json::to_vec(&response) {
        Ok(encoded) => crate::native::windows::native_response_alloc(
            zeroize::Zeroizing::new(encoded).as_slice(),
        ),
        Err(error) => {
            drop(error);
            std::ptr::null_mut()
        }
    }
}

fn finish(outcome: DeviceLinkOutcome) {
    STATE.with(|slot| record_window_outcome(slot, |state| &mut state.outcome, outcome));
}

unsafe extern "system" fn window_procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let hdc = unsafe { BeginPaint(hwnd, &mut paint) };
            STATE.with(|slot| {
                if let Some(state) = slot.borrow().as_ref() {
                    if let Some(qr) = state.qr.as_ref() {
                        draw_qr(hdc, qr, &state.qr_rect);
                    }
                }
            });
            let _ = unsafe { EndPaint(hwnd, &paint) };
            LRESULT(0)
        }
        WM_COMMAND => {
            match (wparam.0 & 0xffff) as i32 {
                ID_CANCEL | 2 => finish(DeviceLinkOutcome::Cancelled),
                ID_USE_CODE => STATE.with(|slot| {
                    if let Some(state) = slot.borrow_mut().as_mut() {
                        if !state.entering {
                            return;
                        }
                        let raw = read_edit_text(state.code_edit);
                        let trimmed = zeroize::Zeroizing::new(raw.trim().to_string());
                        if trimmed.is_empty() {
                            unsafe {
                                drop(SetWindowTextW(
                                    state.status_label,
                                    w!("Paste or type the link code from your other device."),
                                ));
                                drop(SetFocus(Some(state.code_edit)));
                            }
                        } else {
                            state.outcome = Some(DeviceLinkOutcome::Entered(trimmed));
                        }
                    }
                }),
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            finish(DeviceLinkOutcome::Cancelled);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == DEADLINE_TIMER => {
            finish(DeviceLinkOutcome::Expired);
            LRESULT(0)
        }
        WM_DEVICE_LINK_CANCEL => {
            finish(DeviceLinkOutcome::Cancelled);
            LRESULT(0)
        }
        WM_WTSSESSION_CHANGE if wparam.0 == WTS_SESSION_LOCK as usize => {
            finish(DeviceLinkOutcome::Cancelled);
            LRESULT(0)
        }
        WM_POWERBROADCAST if wparam.0 == PBT_APMSUSPEND as usize => {
            finish(DeviceLinkOutcome::Cancelled);
            LRESULT(1)
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

fn draw_qr(hdc: windows::Win32::Graphics::Gdi::HDC, qr: &QrCode, target: &RECT) {
    let white = unsafe { CreateSolidBrush(COLORREF(0x00FF_FFFF)) };
    let black = unsafe { CreateSolidBrush(COLORREF(0x0000_0000)) };
    unsafe { FillRect(hdc, target, white) };
    let modules = qr.size();
    let quiet = 4;
    let total = modules + quiet * 2;
    let available = (target.right - target.left).min(target.bottom - target.top);
    let cell = (available / total).max(1);
    let side = cell * total;
    let origin_x = target.left + (target.right - target.left - side) / 2;
    let origin_y = target.top + (target.bottom - target.top - side) / 2;
    for y in 0..modules {
        for x in 0..modules {
            if qr.get_module(x, y) {
                let left = origin_x + (x + quiet) * cell;
                let top = origin_y + (y + quiet) * cell;
                let module_rect = RECT {
                    left,
                    top,
                    right: left + cell,
                    bottom: top + cell,
                };
                unsafe { FillRect(hdc, &module_rect, black) };
            }
        }
    }
    unsafe {
        let _ = DeleteObject(HGDIOBJ(white.0));
        let _ = DeleteObject(HGDIOBJ(black.0));
    }
}

unsafe fn build_window(entering: bool, code_text: Option<&str>) -> Option<HWND> {
    let scale = |value: i32| value * unsafe { GetDpiForSystem() } as i32 / 96;
    let Ok(instance) = (unsafe { GetModuleHandleW(None) }) else {
        return None;
    };
    let class = w!("FacetsDeviceLinkWindow");
    let registration = WNDCLASSW {
        lpfnWndProc: Some(window_procedure),
        hInstance: instance.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as *mut c_void),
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
    let mono_font = unsafe {
        CreateFontW(
            -scale(13),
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
            w!("Consolas"),
        )
    };
    let mono_font = if mono_font.0.is_null() {
        font
    } else {
        mono_font
    };

    let width = 460;
    let height = if entering { 290 } else { 520 };
    let mut rect = RECT {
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
    let title = if entering {
        "Link this PC"
    } else {
        "Add a device"
    };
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

    let code_edit;
    let mut status_label = HWND::default();
    let mut qr_rect = RECT::default();

    if entering {
        add(
            w!("STATIC"),
            "Paste or type the link code shown on your other device.",
            WINDOW_STYLE(0),
            WINDOW_EX_STYLE(0),
            24,
            20,
            412,
            34,
            0,
            font,
        )?;
        code_edit = add(
            w!("EDIT"),
            "",
            WS_TABSTOP
                | WS_BORDER
                | WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32),
            WS_EX_CLIENTEDGE,
            24,
            60,
            412,
            116,
            ID_CODE_EDIT,
            mono_font,
        )?;
        status_label = add(
            w!("STATIC"),
            "",
            WINDOW_STYLE(0),
            WINDOW_EX_STYLE(0),
            24,
            184,
            412,
            28,
            0,
            font,
        )?;
        add(
            w!("BUTTON"),
            "Use this code",
            WS_TABSTOP | WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
            WINDOW_EX_STYLE(0),
            24,
            226,
            140,
            34,
            ID_USE_CODE,
            font,
        )?;
        add(
            w!("BUTTON"),
            "Cancel",
            WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
            WINDOW_EX_STYLE(0),
            176,
            226,
            110,
            34,
            ID_CANCEL,
            font,
        )?;
    } else {
        add(
            w!("STATIC"),
            "On your other device, scan this code or type the text below.",
            WINDOW_STYLE(0),
            WINDOW_EX_STYLE(0),
            24,
            20,
            412,
            34,
            0,
            font,
        )?;
        qr_rect = RECT {
            left: scale(90),
            top: scale(62),
            right: scale(370),
            bottom: scale(342),
        };
        code_edit = add(
            w!("EDIT"),
            code_text.unwrap_or(""),
            WS_TABSTOP
                | WS_BORDER
                | WINDOW_STYLE((ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32),
            WS_EX_CLIENTEDGE,
            24,
            356,
            412,
            92,
            ID_CODE_EDIT,
            mono_font,
        )?;
        add(
            w!("BUTTON"),
            "Cancel",
            WS_TABSTOP | WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
            WINDOW_EX_STYLE(0),
            24,
            462,
            110,
            34,
            ID_CANCEL,
            font,
        )?;
    }

    STATE.with(|slot| {
        if let Some(state) = slot.borrow_mut().as_mut() {
            state.qr_rect = qr_rect;
            state.code_edit = code_edit;
            state.status_label = status_label;
            state.font = font;
            state.mono_font = mono_font;
        }
    });
    Some(hwnd)
}
