//! The "About" window (`lite-switcher-settings.exe --about`, started from the tray menu).

use std::cell::RefCell;

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::COLOR_BTNFACE;
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GetMessageW,
    GetSystemMetrics, IsDialogMessageW, PostQuitMessage, SendMessageW, SetForegroundWindow, SetWindowPos, ShowWindow,
    TranslateMessage, HMENU, IDCANCEL, MSG, SM_CXSCREEN, SM_CYSCREEN, STM_SETICON,
    SWP_NOZORDER, SW_RESTORE, SW_SHOW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_CTLCOLORSTATIC, WM_DESTROY,
    WS_CAPTION, WS_CHILD, WS_EX_CONTROLPARENT, WS_EX_DLGMODALFRAME, WS_SYSMENU, WS_VISIBLE,
};

use lite_switcher_core::config::Config;
use lite_switcher_core::i18n::Translator;

use crate::win::{self, Builder, Fonts, FIRST_ID};

const CLASS: PCWSTR = w!("LiteSwitcher.About");
const WIDTH: i32 = 400;
const ICON: i32 = 64;

thread_local! {
    static WEAK: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
}

/// If the About window is open already, brings it to the front and returns `true`.
pub fn activate_existing() -> bool {
    // SAFETY: looks up a top-level window by its class and shows it.
    unsafe {
        match FindWindowW(CLASS, PCWSTR::null()) {
            Ok(hwnd) if !hwnd.is_invalid() => {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
                true
            }
            _ => false,
        }
    }
}

pub fn run() -> Result<(), String> {
    if !win::register_class(CLASS, Some(about_proc), COLOR_BTNFACE) {
        return Err("cannot register the window class".into());
    }
    let language = Config::load_or_create().map(|c| c.common.language).unwrap_or_else(|_| "en".into());
    let tr = Translator::new(&language);
    let style = WS_CAPTION | WS_SYSMENU;
    let ex = WS_EX_CONTROLPARENT | WS_EX_DLGMODALFRAME;
    // SAFETY: a top-level window of a registered class; it is sized after its content is built.
    let hwnd = unsafe {
        CreateWindowExW(ex, CLASS, &HSTRING::from(tr.t("about.title")), style, 0, 0, 100, 100, None, None, Some(win::instance()), None)
    }
    .map_err(|e| format!("CreateWindowExW: {e}"))?;
    let fonts = Fonts::new(win::dpi_of(hwnd));
    let (m, width, icon) = (fonts.px(16), fonts.px(WIDTH), fonts.px(ICON));

    // SAFETY: the icon static is a child of the window just created; the icon is a shared resource.
    unsafe {
        let image = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(win::SS_ICON | win::SS_CENTERIMAGE),
            (width - icon) / 2,
            m,
            icon,
            icon,
            Some(hwnd),
            Some(HMENU(std::ptr::null_mut())),
            Some(win::instance()),
            None,
        )
        .unwrap_or_default();
        SendMessageW(image, STM_SETICON, Some(WPARAM(win::app_icon(icon).0 as usize)), None);
    }
    let mut b: Builder<()> = Builder::new(hwnd, &fonts, m, m + icon + fonts.px(8), width - 2 * m).centered();
    b.title("Lite Switcher");
    b.text(&tr.tf("about.version", &[("version", env!("CARGO_PKG_VERSION"))]));
    b.space(6);
    b.text(tr.t("about.description"));
    b.space(6);
    b.text(tr.t("about.copyright"));
    b.weak(tr.t("about.license"));
    b.space(6);
    b.button(tr.t("buttons.close"), true, ());
    let height = b.bottom() + m - fonts.px(6);
    WEAK.with(|w| *w.borrow_mut() = b.weak.clone());

    // the window around the content, in the middle of the screen
    let mut rect = RECT { left: 0, top: 0, right: width, bottom: height };
    // SAFETY: sizes and shows the window of this program.
    unsafe {
        let _ = AdjustWindowRectEx(&mut rect, style, false, ex);
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let _ = SetWindowPos(hwnd, None, (sw - w) / 2, (sh - h) / 2, w, h, SWP_NOZORDER);
        let _ = ShowWindow(hwnd, SW_SHOW);
    }
    tracing::debug!("the About window is created");

    let mut msg = MSG::default();
    // SAFETY: the message loop of the thread that owns the window.
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if IsDialogMessageW(hwnd, &msg).as_bool() {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    drop(fonts);
    Ok(())
}

unsafe extern "system" fn about_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        // the Close button, Esc and Enter close the window
        WM_COMMAND => {
            let id = win::loword(wparam.0) as i32;
            if id == FIRST_ID || id == IDCANCEL.0 || id == 1 {
                // SAFETY: the window of this procedure.
                let _ = unsafe { DestroyWindow(hwnd) };
            }
            return LRESULT(0);
        }
        WM_CTLCOLORSTATIC => {
            return WEAK.with(|weak| win::static_colors(wparam, lparam, &weak.borrow(), COLOR_BTNFACE));
        }
        WM_CLOSE => {
            // SAFETY: the window of this procedure.
            let _ = unsafe { DestroyWindow(hwnd) };
            return LRESULT(0);
        }
        WM_DESTROY => {
            // SAFETY: ends the message loop of this thread.
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        _ => {}
    }
    // SAFETY: the default handling of the message.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
