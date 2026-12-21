//! The settings window, made of the standard Windows controls: a tab control, a scrolled page under it
//! and the Save / Reload / Open config folder buttons with the status line at the bottom.
//!
//! The page is built again from the state of the form whenever something on it changes (a check
//! box shows or hides a hint, the order of the layouts changes, the language changes); the edit
//! boxes only copy their text into the form.

use std::cell::RefCell;
use std::process::Command;

use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{COLOR_BTNFACE, COLOR_WINDOW};
use windows::Win32::UI::Controls::{
    SetScrollInfo, NMHDR, TCIF_TEXT, TCITEMW,
    TCM_ADJUSTRECT, TCM_GETCURSEL, TCM_INSERTITEMW, TCM_SETCURSEL, TCM_SETITEMW, TCN_SELCHANGE, WC_TABCONTROLW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, GetKeyState, SetFocus, VK_CONTROL, VK_SHIFT, VK_TAB};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GetClientRect, GetMessageW, GetParent,
    GetScrollInfo, IsDialogMessageW, MoveWindow, PostMessageW, PostQuitMessage, ScrollWindowEx, SendMessageW,
    SetForegroundWindow, SetWindowTextW, ShowWindow, TranslateMessage, BN_CLICKED, CBN_SELCHANGE,
    CW_USEDEFAULT, EN_CHANGE, HMENU, MINMAXINFO, MSG, SB_BOTTOM, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN,
    SB_PAGEUP, SB_THUMBTRACK, SB_TOP, SB_VERT, SCROLLINFO, SIF_ALL, SIF_DISABLENOSCROLL, SIF_PAGE, SIF_POS, SIF_RANGE,
    SW_ERASE, SW_INVALIDATE, SW_RESTORE, SW_SCROLLCHILDREN, SW_SHOW, WINDOW_EX_STYLE, WM_APP, WM_CHAR, WM_CLOSE, WM_COMMAND,
    WM_CTLCOLORBTN, WM_CTLCOLORSTATIC, WM_DESTROY, WM_GETMINMAXINFO, WM_KEYDOWN, WM_KEYUP, WM_MOUSEWHEEL, WM_NOTIFY, WM_SIZE,
    WM_SYSCHAR, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_VSCROLL, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    WS_EX_CONTROLPARENT, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

use lite_switcher_core::config::Config;
use lite_switcher_core::hotkey::Hotkey;

use crate::model::{mode_text_key, Form, HotkeyField, Tab, LOG_LEVELS, MAX_KEY_DELAY, MODES, TABS};
use crate::capture;
use crate::win::{self, Builder, Fonts, FIRST_ID};

const CLASS: PCWSTR = w!("LiteSwitcher.Settings");
const PAGE_CLASS: PCWSTR = w!("LiteSwitcher.Settings.Page");

const ID_SAVE: i32 = 101;
const ID_RELOAD: i32 = 102;
const ID_FOLDER: i32 = 103;
const ID_TAB: i32 = 104;
const ID_STATUS: i32 = 105;

/// Posted to build the page again after the control that asked for it has finished its notification.
const WM_REBUILD: u32 = WM_APP + 1;
/// Posted by the capture hook with the typed hotkey (`capture::decode`).
const WM_HOTKEY_TYPED: u32 = WM_APP + 2;

/// The size of the window at 96 DPI, and the smallest one.
const SIZE: (i32, i32) = (560, 540);
const MIN_SIZE: (i32, i32) = (440, 380);
const MARGIN: i32 = 10;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    AutoLayouts,
    LayoutEnabled(usize),
    LayoutUp(usize),
    LayoutDown(usize),
    Mode,
    Autostart,
    ShowTray,
    KeepSpace,
    Language,
    Literary(usize),
    Programming(usize),
    HotkeyChange(HotkeyField),
    HotkeyCancel,
    HotkeyClear(HotkeyField),
    HotkeyDefault(HotkeyField),
    LogEnabled,
    LogLevel,
    KeyDelay,
    IgnoredApps,
    NoSwitch(usize),
    SoundEnabled,
    SoundPath,
    Browse,
    Play,
}

/// A new hotkey is being typed (`capture` has its keyboard hook meanwhile).
struct Capture {
    field: HotkeyField,
}

struct Window {
    form: Form,
    hwnd: HWND,
    tab: HWND,
    page: HWND,
    buttons: [HWND; 3],
    status: HWND,
    fonts: Fonts,
    actions: Vec<Action>,
    controls: Vec<(HWND, usize)>,
    scroll: i32,
    content: i32,
    capture: Option<Capture>,
}

thread_local! {
    static WINDOW: RefCell<Option<Window>> = const { RefCell::new(None) };
    /// The gray statics of the page; apart from the window so that painting never waits for it.
    static WEAK: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
}

/// Runs `f` with the window state. A message that arrives while the state is in use (a control
/// sends notifications while the page is being built) is left to the default handling.
fn with<R>(f: impl FnOnce(&mut Window) -> R) -> Option<R> {
    WINDOW.with(|w| w.try_borrow_mut().ok().and_then(|mut w| w.as_mut().map(f)))
}

/// If the settings window is open already, brings it to the front and returns `true`.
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

/// Opens the settings window and runs it until it is closed.
pub fn run() -> Result<(), String> {
    if !win::register_class(CLASS, Some(window_proc), COLOR_BTNFACE) || !win::register_class(PAGE_CLASS, Some(page_proc), COLOR_WINDOW) {
        return Err("cannot register the window classes".into());
    }
    let form = Form::new();
    let title = form.tr.t("app.title").to_string();
    // the size for the DPI of the system (the window is system DPI aware)
    let dpi = system_dpi_scale();
    // SAFETY: a top-level window of a registered class.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_CONTROLPARENT,
            CLASS,
            &HSTRING::from(title.as_str()),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            SIZE.0 * dpi / 96,
            SIZE.1 * dpi / 96,
            None,
            None,
            Some(win::instance()),
            None,
        )
    }
    .map_err(|e| format!("CreateWindowExW: {e}"))?;
    let fonts = Fonts::new(win::dpi_of(hwnd));
    let child = |class: PCWSTR, text: &str, style, ex, id: i32| -> HWND {
        // SAFETY: child controls of the window just created.
        let h = unsafe {
            CreateWindowExW(ex, class, &HSTRING::from(text), WS_CHILD | WS_VISIBLE | style, 0, 0, 10, 10, Some(hwnd), Some(HMENU(id as isize as *mut _)), Some(win::instance()), None)
        }
        .unwrap_or_default();
        win::set_font(h, fonts.normal);
        h
    };
    let tab = child(WC_TABCONTROLW, "", WS_TABSTOP | WS_CLIPSIBLINGS, WINDOW_EX_STYLE(0), ID_TAB);
    let page = child(PAGE_CLASS, "", WS_VSCROLL | WS_CLIPCHILDREN | WS_CLIPSIBLINGS, WS_EX_CONTROLPARENT, 0);
    // the page lies over the tab control: above it in the Z order, or the tab control paints over it
    // SAFETY: changes only the Z order of a child of this window.
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
            page,
            Some(windows::Win32::UI::WindowsAndMessaging::HWND_TOP),
            0,
            0,
            0,
            0,
            windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE | windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE,
        );
    }
    let buttons = [
        child(w!("BUTTON"), "", WS_TABSTOP, WINDOW_EX_STYLE(0), ID_SAVE),
        child(w!("BUTTON"), "", WS_TABSTOP, WINDOW_EX_STYLE(0), ID_RELOAD),
        child(w!("BUTTON"), "", WS_TABSTOP, WINDOW_EX_STYLE(0), ID_FOLDER),
    ];
    let status = child(w!("STATIC"), "", windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(win::SS_NOPREFIX), WINDOW_EX_STYLE(0), ID_STATUS);
    for (i, (_, key)) in TABS.iter().enumerate() {
        let mut text: Vec<u16> = form.tr.t(key).encode_utf16().chain([0]).collect();
        let item = TCITEMW { mask: TCIF_TEXT, pszText: PWSTR(text.as_mut_ptr()), ..Default::default() };
        // SAFETY: the text lives during the call; the control copies it.
        unsafe {
            SendMessageW(tab, TCM_INSERTITEMW, Some(WPARAM(i)), Some(LPARAM(&item as *const _ as isize)));
        }
    }
    WINDOW.with(|w| {
        *w.borrow_mut() = Some(Window {
            form,
            hwnd,
            tab,
            page,
            buttons,
            status,
            fonts,
            actions: Vec::new(),
            controls: Vec::new(),
            scroll: 0,
            content: 0,
            capture: None,
        })
    });
    with(|w| w.retext());
    // the page is built when the window is shown (WM_SIZE) and once more after it, for its final size
    // SAFETY: the window exists; the message loop below runs on the thread that created it.
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
    }
    with(|w| {
        w.layout();
        w.rebuild();
    });
    tracing::debug!("the window is created");
    message_loop(hwnd);
    WINDOW.with(|w| w.borrow_mut().take());
    Ok(())
}

fn system_dpi_scale() -> i32 {
    // the window does not exist yet: the DPI of the desktop window is the system DPI
    // SAFETY: plain query.
    let desktop = unsafe { windows::Win32::UI::WindowsAndMessaging::GetDesktopWindow() };
    win::dpi_of(desktop) as i32
}

fn message_loop(hwnd: HWND) {
    let mut msg = MSG::default();
    // SAFETY: the standard message loop of the thread that owns the window.
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let key = matches!(msg.message, WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP | WM_CHAR | WM_SYSCHAR);
            // while a hotkey is typed the keys must not press buttons or move the focus
            if key && with(|w| w.capture.is_some()).unwrap_or(false) {
                continue;
            }
            // Ctrl+Tab and Ctrl+Shift+Tab switch the tabs, like in the dialogs of Windows
            if msg.message == WM_KEYDOWN && msg.wParam.0 == VK_TAB.0 as usize && GetKeyState(VK_CONTROL.0 as i32) < 0 {
                let back = GetKeyState(VK_SHIFT.0 as i32) < 0;
                with(|w| w.next_tab(back));
                continue;
            }
            if IsDialogMessageW(hwnd, &msg).as_bool() {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = win::loword(wparam.0) as i32;
            let code = win::hiword(wparam.0);
            let control = HWND(lparam.0 as *mut _);
            if with(|w| w.command(id, code, control)).is_some() {
                return LRESULT(0);
            }
        }
        WM_NOTIFY => {
            // SAFETY: WM_NOTIFY carries a pointer to an NMHDR.
            let header = unsafe { &*(lparam.0 as *const NMHDR) };
            if header.idFrom == ID_TAB as usize && header.code == TCN_SELCHANGE {
                with(|w| w.tab_changed());
                return LRESULT(0);
            }
        }
        WM_SIZE => {
            with(|w| {
                w.layout();
                w.rebuild();
            });
            return LRESULT(0);
        }
        WM_GETMINMAXINFO => {
            let dpi = win::dpi_of(hwnd) as i32;
            // SAFETY: WM_GETMINMAXINFO carries a pointer to a MINMAXINFO.
            let info = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
            info.ptMinTrackSize.x = MIN_SIZE.0 * dpi / 96;
            info.ptMinTrackSize.y = MIN_SIZE.1 * dpi / 96;
            return LRESULT(0);
        }
        WM_HOTKEY_TYPED => {
            let hotkey = capture::decode(wparam, lparam);
            with(|w| w.hotkey_typed(hotkey));
            return LRESULT(0);
        }
        WM_REBUILD => {
            with(|w| w.rebuild());
            return LRESULT(0);
        }
        WM_CLOSE => {
            // SAFETY: the window of this procedure.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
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

unsafe extern "system" fn page_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        // the notifications of the controls go to the window, which knows what they mean
        WM_COMMAND => {
            // SAFETY: the page is a child of the settings window.
            if let Ok(parent) = unsafe { GetParent(hwnd) } {
                return unsafe { SendMessageW(parent, msg, Some(wparam), Some(lparam)) };
            }
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            return WEAK.with(|weak| win::static_colors(wparam, lparam, &weak.borrow(), COLOR_WINDOW));
        }
        WM_VSCROLL => {
            let request = win::loword(wparam.0) as i32;
            with(|w| {
                let line = w.fonts.px(20);
                let page = w.view_height() - line;
                let target = match request {
                    r if r == SB_LINEUP.0 => w.scroll - line,
                    r if r == SB_LINEDOWN.0 => w.scroll + line,
                    r if r == SB_PAGEUP.0 => w.scroll - page,
                    r if r == SB_PAGEDOWN.0 => w.scroll + page,
                    r if r == SB_TOP.0 => 0,
                    r if r == SB_BOTTOM.0 => w.content,
                    r if r == SB_THUMBTRACK.0 || r == 4 => {
                        let mut info = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL, ..Default::default() };
                        // SAFETY: reads the scroll bar of the page.
                        let _ = unsafe { GetScrollInfo(hwnd, SB_VERT, &mut info) };
                        info.nTrackPos
                    }
                    _ => w.scroll,
                };
                w.scroll_to(target);
            });
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            let delta = win::hiword(wparam.0) as u16 as i16 as i32;
            with(|w| {
                let step = w.fonts.px(20) * 3;
                w.scroll_to(w.scroll - delta * step / 120);
            });
            return LRESULT(0);
        }
        _ => {}
    }
    // SAFETY: the default handling of the message.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

impl Window {
    fn px(&self, v: i32) -> i32 {
        self.fonts.px(v)
    }

    fn client(hwnd: HWND) -> RECT {
        let mut rect = RECT::default();
        // SAFETY: a window of this program.
        let _ = unsafe { GetClientRect(hwnd, &mut rect) };
        rect
    }

    fn view_height(&self) -> i32 {
        let r = Self::client(self.page);
        r.bottom - r.top
    }

    /// The texts that do not belong to the page: the title, the tabs, the buttons, the status.
    fn retext(&mut self) {
        let tr = &self.form.tr;
        // SAFETY: the windows of this program; the texts live during the calls.
        unsafe {
            let _ = SetWindowTextW(self.hwnd, &HSTRING::from(tr.t("app.title")));
            for (i, (_, key)) in TABS.iter().enumerate() {
                let mut text: Vec<u16> = tr.t(key).encode_utf16().chain([0]).collect();
                let item = TCITEMW { mask: TCIF_TEXT, pszText: PWSTR(text.as_mut_ptr()), ..Default::default() };
                SendMessageW(self.tab, TCM_SETITEMW, Some(WPARAM(i)), Some(LPARAM(&item as *const _ as isize)));
            }
            for (button, key) in self.buttons.iter().zip(["buttons.save", "buttons.reload", "buttons.open_config_folder"]) {
                let _ = SetWindowTextW(*button, &HSTRING::from(tr.t(key)));
            }
        }
        self.update_status();
    }

    fn update_status(&self) {
        // SAFETY: the status static of this window.
        unsafe {
            let _ = SetWindowTextW(self.status, &HSTRING::from(self.form.status_text()));
        }
    }

    /// Places the tab control, the page, the buttons and the status in the client area.
    fn layout(&mut self) {
        let r = Self::client(self.hwnd);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let m = self.px(MARGIN);
        let button_h = self.px(25);
        let status_text = self.form.status_text();
        let status_h = win::text_size(self.fonts.normal, &status_text, Some(w - 2 * m)).1.max(win::text_size(self.fonts.normal, "Ag", None).1 * 2);
        let bottom_h = button_h + self.px(6) + status_h + m;
        let tab_h = (h - m - bottom_h - self.px(6)).max(self.px(100));
        // SAFETY: moves the child windows of this window.
        unsafe {
            let _ = MoveWindow(self.tab, m, m, w - 2 * m, tab_h, true);
            let mut page = RECT { left: m, top: m, right: w - m, bottom: m + tab_h };
            SendMessageW(self.tab, TCM_ADJUSTRECT, Some(WPARAM(0)), Some(LPARAM(&mut page as *mut _ as isize)));
            let _ = MoveWindow(self.page, page.left, page.top, page.right - page.left, page.bottom - page.top, true);
            let mut x = m;
            let y = m + tab_h + self.px(6);
            for button in self.buttons {
                let text = win::window_text(button);
                let bw = (win::text_size(self.fonts.normal, &text, None).0 + self.px(24)).max(self.px(90));
                let _ = MoveWindow(button, x, y, bw, button_h, true);
                x += bw + self.px(6);
            }
            let _ = MoveWindow(self.status, m, y + button_h + self.px(6), w - 2 * m, status_h, true);
        }
    }

    fn tab_changed(&mut self) {
        // SAFETY: a tab control message.
        let i = unsafe { SendMessageW(self.tab, TCM_GETCURSEL, None, None).0 };
        if let Some((tab, _)) = usize::try_from(i).ok().and_then(|i| TABS.get(i)) {
            self.form.tab = *tab;
            self.scroll = 0;
            self.rebuild();
        }
    }

    fn next_tab(&mut self, back: bool) {
        let i = TABS.iter().position(|(t, _)| *t == self.form.tab).unwrap_or(0);
        let n = TABS.len();
        let next = if back { (i + n - 1) % n } else { (i + 1) % n };
        // SAFETY: a tab control message.
        unsafe {
            SendMessageW(self.tab, TCM_SETCURSEL, Some(WPARAM(next)), None);
        }
        self.form.tab = TABS[next].0;
        self.scroll = 0;
        self.rebuild();
    }

    fn scroll_to(&mut self, target: i32) {
        let max = (self.content - self.view_height()).max(0);
        let target = target.clamp(0, max);
        if target != self.scroll {
            // SAFETY: moves the controls of the page and repaints it.
            unsafe {
                ScrollWindowEx(self.page, 0, self.scroll - target, None, None, None, None, SW_SCROLLCHILDREN | SW_INVALIDATE | SW_ERASE);
            }
            self.scroll = target;
        }
        self.update_scrollbar();
    }

    fn update_scrollbar(&self) {
        let info = SCROLLINFO {
            cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE | SIF_PAGE | SIF_POS | SIF_DISABLENOSCROLL,
            nMin: 0,
            nMax: (self.content - 1).max(0),
            nPage: self.view_height().max(0) as u32,
            nPos: self.scroll,
            nTrackPos: 0,
        };
        // SAFETY: the scroll bar of the page.
        unsafe {
            SetScrollInfo(self.page, SB_VERT, &info, true);
        }
    }

    /// Builds the page of the selected tab again from the state of the form.
    fn rebuild(&mut self) {
        // the control that had the focus gets it back if it is still there
        // SAFETY: plain query.
        let focused = unsafe { GetFocus() };
        let focus_action = self.controls.iter().find(|(h, _)| *h == focused).and_then(|(_, i)| self.actions.get(*i).copied());

        win::destroy_children(self.page);
        let r = Self::client(self.page);
        let m = self.px(MARGIN);
        let mut b = Builder::new(self.page, &self.fonts, m, m - self.scroll, (r.right - r.left - 2 * m).max(self.px(100)));
        build_page(&self.form, self.capture.as_ref(), &mut b);
        let content = b.bottom() + self.scroll + m;
        let (actions, controls, weak) = (b.actions, b.controls, b.weak);
        self.actions = actions;
        self.controls = controls;
        WEAK.with(|w| *w.borrow_mut() = weak);
        self.content = content;

        let max = (self.content - self.view_height()).max(0);
        if self.scroll > max {
            // the page got shorter (or the window taller): build it again from a valid position
            self.scroll = max;
            return self.rebuild();
        }
        self.update_scrollbar();
        if let Some(action) = focus_action {
            if let Some((hwnd, _)) = self.controls.iter().find(|(_, i)| self.actions.get(*i) == Some(&action)) {
                // SAFETY: a control of the page.
                let _ = unsafe { SetFocus(Some(*hwnd)) };
            }
        }
        self.update_status();
    }

    fn post_rebuild(&self) {
        // SAFETY: a message to this window.
        let _ = unsafe { PostMessageW(Some(self.hwnd), WM_REBUILD, WPARAM(0), LPARAM(0)) };
    }

    /// `WM_COMMAND`: the buttons of the window and the controls of the page.
    fn command(&mut self, id: i32, code: u32, control: HWND) {
        match id {
            ID_SAVE if code == BN_CLICKED => {
                self.form.save();
                self.update_status();
                self.layout();
            }
            ID_RELOAD if code == BN_CLICKED => {
                self.form.reload();
                self.retext();
                self.layout();
                self.rebuild();
            }
            ID_FOLDER if code == BN_CLICKED => {
                if let Err(e) = Command::new("explorer").arg(Config::dir()).spawn() {
                    tracing::warn!("cannot open the config folder: {e}");
                }
            }
            id if id >= FIRST_ID => {
                if let Some(action) = self.actions.get((id - FIRST_ID) as usize).copied() {
                    self.page_action(action, code, control);
                }
            }
            _ => {}
        }
    }

    fn page_action(&mut self, action: Action, code: u32, control: HWND) {
        let f = &mut self.form;
        let checked = || win::is_checked(control);
        let rebuild = match action {
            // edit boxes: only the text is copied
            Action::KeyDelay | Action::IgnoredApps | Action::SoundPath => {
                if code == EN_CHANGE {
                    let text = win::window_text(control);
                    match action {
                        Action::KeyDelay => f.cfg.troubleshooting.key_delay_ms = text.trim().parse::<u32>().unwrap_or(0).min(MAX_KEY_DELAY),
                        Action::IgnoredApps => f.ignored_text = text,
                        _ => f.cfg.sounds.on_convert = text,
                    }
                }
                false
            }
            // drop-down lists
            Action::Mode | Action::Language | Action::LogLevel => {
                if code != CBN_SELCHANGE {
                    return;
                }
                let Some(i) = win::combo_selection(control) else { return };
                match action {
                    Action::Mode => f.cfg.common.mode = MODES[i.min(MODES.len() - 1)],
                    Action::LogLevel => f.cfg.troubleshooting.log_level = LOG_LEVELS[i.min(LOG_LEVELS.len() - 1)].to_string(),
                    _ => {
                        if let Some(language) = f.languages.get(i) {
                            f.cfg.common.language = language.code.clone();
                            f.apply_language();
                            self.retext();
                            self.layout();
                        }
                    }
                }
                true
            }
            // check boxes, radio buttons and push buttons
            _ if code != BN_CLICKED => return,
            Action::AutoLayouts => {
                f.auto_layouts = checked();
                true
            }
            Action::LayoutEnabled(i) => {
                if let Some(row) = f.rows.get_mut(i) {
                    row.enabled = checked();
                }
                false
            }
            Action::LayoutUp(i) => {
                f.move_row(i, i.saturating_sub(1));
                true
            }
            Action::LayoutDown(i) => {
                f.move_row(i, i + 1);
                true
            }
            Action::Autostart => {
                f.cfg.common.autostart = checked();
                false
            }
            Action::ShowTray => {
                f.cfg.common.show_tray_icon = checked();
                false
            }
            Action::KeepSpace => {
                f.cfg.common.keep_trailing_space = checked();
                false
            }
            Action::Literary(i) => {
                if let Some(c) = f.literary_checked.get_mut(i) {
                    *c = checked();
                }
                true
            }
            Action::Programming(i) => {
                if let Some(info) = f.packs.programming.get(i) {
                    f.cfg.programming_language.selected = info.manifest.code.clone();
                }
                true
            }
            Action::HotkeyChange(field) => {
                match capture::start(self.hwnd, WM_HOTKEY_TYPED) {
                    Ok(()) => self.capture = Some(Capture { field }),
                    Err(e) => tracing::warn!("cannot wait for a hotkey: {e}"),
                }
                true
            }
            Action::HotkeyCancel => {
                self.stop_capture();
                true
            }
            Action::HotkeyClear(field) => {
                f.set_hotkey(field, None);
                true
            }
            Action::HotkeyDefault(field) => {
                f.set_hotkey(field, field.default_hotkey());
                true
            }
            Action::LogEnabled => {
                f.cfg.troubleshooting.log_enabled = checked();
                false
            }
            Action::NoSwitch(k) => {
                let ns = &mut f.cfg.troubleshooting.no_switch;
                let value = checked();
                match k {
                    0 => ns.backspace = value,
                    1 => ns.left = value,
                    2 => ns.right = value,
                    3 => ns.up = value,
                    4 => ns.down = value,
                    5 => ns.delete = value,
                    _ => ns.change_layout = value,
                }
                false
            }
            Action::SoundEnabled => {
                f.cfg.sounds.enabled = checked();
                false
            }
            Action::Browse => {
                self.choose_sound();
                true
            }
            Action::Play => {
                lite_switcher_core::sound::play(f.cfg.sounds.on_convert.trim());
                false
            }
        };
        if rebuild {
            self.post_rebuild();
        }
    }

    fn stop_capture(&mut self) {
        if self.capture.take().is_some() {
            capture::stop();
        }
    }

    /// The capture hook has the new hotkey.
    fn hotkey_typed(&mut self, hotkey: Hotkey) {
        let Some(capture) = &self.capture else { return };
        let field = capture.field;
        tracing::debug!("new hotkey {hotkey}");
        self.form.set_hotkey(field, Some(hotkey));
        self.stop_capture();
        self.rebuild();
    }

    /// The file dialog for the sound. It starts in the `sounds` folder; a file from there is stored by its
    /// name only, a file from another folder with its full path.
    fn choose_sound(&mut self) {
        let tr = &self.form.tr;
        let current = lite_switcher_core::sound::resolve(self.form.cfg.sounds.on_convert.trim());
        let dir = current.parent().filter(|d| d.is_dir()).map(std::path::PathBuf::from).or_else(lite_switcher_core::sound::sounds_dir);
        if let Some(file) = win::open_file(self.hwnd, tr.t("sounds.dialog_title"), tr.t("sounds.dialog_filter"), "wav", dir.as_deref()) {
            self.form.cfg.sounds.on_convert = lite_switcher_core::sound::setting_for(&file);
        }
    }
}

fn build_page(f: &Form, capture: Option<&Capture>, b: &mut Builder<Action>) {
    match f.tab {
        Tab::Common => common_tab(f, b),
        Tab::Literary => literary_tab(f, b),
        Tab::Programming => programming_tab(f, b),
        Tab::Hotkeys => hotkeys_tab(f, capture, b),
        Tab::Troubleshooting => troubleshooting_tab(f, b),
        Tab::Sounds => sounds_tab(f, b),
    }
}

fn common_tab(f: &Form, b: &mut Builder<Action>) {
    let tr = &f.tr;
    b.heading(tr.t("common.layouts_heading"));
    b.check(tr.t("common.all_layouts"), f.auto_layouts, Action::AutoLayouts);
    b.weak(if f.auto_layouts { tr.t("common.layouts_auto_hint") } else { tr.t("common.layouts_manual_hint") });
    let last = f.rows.len().saturating_sub(1);
    for (i, row) in f.rows.iter().enumerate() {
        b.line();
        if !f.auto_layouts {
            b.button(tr.t("buttons.up"), i > 0, Action::LayoutUp(i));
            b.button(tr.t("buttons.down"), i < last, Action::LayoutDown(i));
        }
        let mut label = format!("{}  {}", row.id, row.name);
        if !row.installed {
            label.push_str(&format!("  {}", tr.t("common.not_installed")));
        }
        b.check(&label, row.enabled, Action::LayoutEnabled(i));
        b.end_line();
    }
    b.separator();
    b.heading(tr.t("common.general_heading"));
    b.line();
    b.label(tr.t("common.mode"));
    let modes: Vec<String> = MODES.iter().map(|m| tr.t(mode_text_key(*m)).to_string()).collect();
    let mode = MODES.iter().position(|m| *m == f.cfg.common.mode);
    let width = b.room().min(b.px(260));
    b.combo(&modes, mode, width, Action::Mode);
    b.end_line();
    if !f.mode_has_pack() {
        b.weak(tr.t("common.mode_hint_no_packs"));
    }
    b.check(tr.t("common.autostart"), f.cfg.common.autostart, Action::Autostart);
    b.check(tr.t("common.show_tray_icon"), f.cfg.common.show_tray_icon, Action::ShowTray);
    b.check(tr.t("common.keep_trailing_space"), f.cfg.common.keep_trailing_space, Action::KeepSpace);
    b.line();
    b.label(tr.t("common.language"));
    let names: Vec<String> = f.languages.iter().map(|l| l.name.clone()).collect();
    let width = b.room().min(b.px(260));
    b.combo(&names, f.language_index(), width, Action::Language);
    b.end_line();
}

fn literary_tab(f: &Form, b: &mut Builder<Action>) {
    let (statuses, _) = f.pack_statuses();
    let tr = &f.tr;
    b.heading(tr.t("literary.heading"));
    let active = statuses.iter().filter(|s| s.active).count();
    b.text(&tr.tf("literary.summary", &[("found", &statuses.len().to_string()), ("active", &active.to_string())]));
    b.weak(tr.t("literary.hint"));
    for (i, (checked, status)) in f.literary_checked.iter().zip(&statuses).enumerate() {
        let m = &status.info.manifest;
        let mut label = format!("{} ({})", m.name, m.code);
        if status.enabled && !status.missing_layouts.is_empty() {
            label.push_str(&format!(" - {}", tr.t("packs.layout_missing")));
        }
        b.check(&label, *checked, Action::Literary(i));
    }
}

fn programming_tab(f: &Form, b: &mut Builder<Action>) {
    let (_, statuses) = f.pack_statuses();
    let tr = &f.tr;
    b.heading(tr.t("programming.heading"));
    b.weak(tr.t("programming.hint"));
    if f.packs.programming.is_empty() {
        b.text(tr.t("programming.none_found"));
    }
    for (i, status) in statuses.iter().enumerate() {
        let m = &status.info.manifest;
        let selected = f.cfg.programming_language.selected == m.code;
        b.radio(&format!("{} ({})", m.name, m.code), selected, Action::Programming(i));
        let mut note = tr.tf("packs.requires", &[("layouts", &m.layout_require.join(", "))]);
        if status.enabled && !status.missing_layouts.is_empty() {
            note.push_str(&format!(" - {}", tr.t("packs.layout_missing")));
        }
        b.weak(&format!("      {note}"));
    }
}

fn hotkeys_tab(f: &Form, capture: Option<&Capture>, b: &mut Builder<Action>) {
    let tr = &f.tr;
    b.heading(tr.t("hotkeys.heading"));
    let labels: Vec<String> = HotkeyField::ALL.iter().map(|field| format!("{}:", tr.t(field.label_key()))).collect();
    let column = labels.iter().map(|l| b.button_width(l)).max().unwrap_or(0);
    for (field, label) in HotkeyField::ALL.iter().zip(&labels) {
        let field = *field;
        b.line();
        b.label_width(label, column);
        if capture.is_some_and(|c| c.field == field) {
            b.strong(tr.t("hotkeys.press_new"));
            b.button(tr.t("buttons.cancel"), true, Action::HotkeyCancel);
        } else {
            match f.hotkey(field) {
                Some(hotkey) => b.strong(&hotkey.to_string()),
                None => b.weak(tr.t("hotkeys.not_set")),
            }
            let busy = capture.is_some();
            b.button(tr.t("buttons.change"), !busy, Action::HotkeyChange(field));
            if field.optional() && f.hotkey(field).is_some() {
                b.button(tr.t("buttons.clear"), !busy, Action::HotkeyClear(field));
            }
            if f.hotkey(field) != field.default_hotkey() {
                b.button(tr.t("buttons.default"), !busy, Action::HotkeyDefault(field));
            }
        }
        b.end_line();
    }
    b.separator();
    b.text(tr.t("hotkeys.note"));
}

fn troubleshooting_tab(f: &Form, b: &mut Builder<Action>) {
    let tr = &f.tr;
    let t = &f.cfg.troubleshooting;
    b.heading(tr.t("troubleshooting.heading"));
    b.check(tr.t("troubleshooting.log_enabled"), t.log_enabled, Action::LogEnabled);
    b.line();
    b.label(tr.t("troubleshooting.log_level"));
    let levels: Vec<String> = LOG_LEVELS.iter().map(|l| l.to_string()).collect();
    let width = b.px(110);
    b.combo(&levels, LOG_LEVELS.iter().position(|l| *l == t.log_level), width, Action::LogLevel);
    b.end_line();
    b.line();
    b.label(tr.t("troubleshooting.key_delay"));
    let width = b.px(60);
    b.edit(&t.key_delay_ms.to_string(), width, true, Action::KeyDelay);
    b.label(&format!("0..{MAX_KEY_DELAY}"));
    b.end_line();
    b.text(tr.t("troubleshooting.ignored_apps"));
    b.edit_lines(&f.ignored_text, 4, Action::IgnoredApps);
    b.separator();
    b.strong(tr.t("troubleshooting.no_switch_heading"));
    let ns = &t.no_switch;
    let keys = [
        ("troubleshooting.no_switch_backspace", ns.backspace),
        ("troubleshooting.no_switch_left", ns.left),
        ("troubleshooting.no_switch_right", ns.right),
        ("troubleshooting.no_switch_up", ns.up),
        ("troubleshooting.no_switch_down", ns.down),
        ("troubleshooting.no_switch_delete", ns.delete),
        ("troubleshooting.no_switch_change_layout", ns.change_layout),
    ];
    for (i, (key, value)) in keys.iter().enumerate() {
        b.check(tr.t(key), *value, Action::NoSwitch(i));
    }
    b.weak(tr.t("troubleshooting.no_switch_hint"));
}

fn sounds_tab(f: &Form, b: &mut Builder<Action>) {
    let tr = &f.tr;
    b.heading(tr.t("sounds.heading"));
    b.check(tr.t("sounds.enabled"), f.cfg.sounds.enabled, Action::SoundEnabled);
    b.text(tr.t("sounds.path"));
    b.line();
    let (browse, play) = (tr.t("sounds.browse"), tr.t("sounds.play"));
    let width = (b.room() - b.button_width(browse) - b.button_width(play) - b.px(6)).max(b.px(80));
    b.edit(&f.cfg.sounds.on_convert, width, false, Action::SoundPath);
    b.button(browse, true, Action::Browse);
    b.button(play, true, Action::Play);
    b.end_line();
}
