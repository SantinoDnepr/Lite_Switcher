//! Thin wrappers over the standard Windows controls (user32, comctl32, comdlg32): no GPU, no OpenGL.
//!
//! The pages of the windows are made by [`Builder`]: it places the controls from top to bottom (and
//! left to right inside a line), gives each one a control id and remembers what the id means.

use std::path::{Path, PathBuf};

use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, DeleteObject, DrawTextW, GetDC, GetSysColor, GetSysColorBrush, ReleaseDC, SelectObject, SetBkColor,
    SetTextColor, COLOR_GRAYTEXT, DT_CALCRECT, DT_NOPREFIX, DT_SINGLELINE, DT_WORDBREAK, FW_BOLD, HBRUSH, HDC, HFONT, HGDIOBJ,
    SYS_COLOR_INDEX,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, EnumChildWindows, LoadCursorW, LoadIconW, LoadImageW, RegisterClassExW, CS_HREDRAW,
    CS_VREDRAW, HICON, IDC_ARROW, IMAGE_ICON, LR_DEFAULTCOLOR, LR_SHARED, WNDCLASSEXW, WNDPROC, GetWindowTextLengthW, GetWindowTextW, MessageBoxW, SendMessageW,
    SystemParametersInfoW, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_MULTILINE, BS_PUSHBUTTON, BS_RADIOBUTTON,
    CBS_DROPDOWNLIST, CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_NUMBER,
    ES_WANTRETURN, HMENU, MB_ICONERROR, MB_OK, NONCLIENTMETRICSW, SPI_GETNONCLIENTMETRICS, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WINDOW_EX_STYLE, WINDOW_STYLE, WM_SETFONT, WS_CHILD,
    WS_DISABLED, WS_EX_CLIENTEDGE, WS_GROUP, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

// The styles of the static control (they live in a module of the `windows` crate that is not needed otherwise).
pub const SS_LEFT: u32 = 0x0;
pub const SS_CENTER: u32 = 0x1;
pub const SS_ICON: u32 = 0x3;
pub const SS_ETCHEDHORZ: u32 = 0x10;
pub const SS_NOPREFIX: u32 = 0x80;
pub const SS_CENTERIMAGE: u32 = 0x200;

/// Process-wide settings made once, before any window: DPI awareness (without it Windows stretches the
/// windows on a high DPI screen and the text gets blurry) and the common controls (the tab control).
pub fn init_process() {
    use windows::Win32::UI::Controls::{InitCommonControlsEx, ICC_STANDARD_CLASSES, ICC_TAB_CLASSES, INITCOMMONCONTROLSEX};
    use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_SYSTEM_AWARE};
    // SAFETY: called once at the start, before any window exists.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
        let icc = INITCOMMONCONTROLSEX { dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_TAB_CLASSES | ICC_STANDARD_CLASSES };
        let _ = InitCommonControlsEx(&icc);
    }
}

/// The first control id of a page; the ids below are free for the fixed controls of a window.
pub const FIRST_ID: i32 = 1000;

pub fn instance() -> windows::Win32::Foundation::HINSTANCE {
    // SAFETY: the module handle of the running executable always exists.
    unsafe { GetModuleHandleW(None).map(|m| m.into()).unwrap_or_default() }
}

pub fn dpi_of(hwnd: HWND) -> u32 {
    // SAFETY: plain query; 0 for a bad window, then 96 is used.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 { 96 } else { dpi }
}

/// The fonts of a window: the message font of the system (Segoe UI 9 on a usual Windows) and its bold form.
pub struct Fonts {
    pub normal: HFONT,
    pub bold: HFONT,
    pub title: HFONT,
    pub dpi: u32,
}

impl Fonts {
    pub fn new(dpi: u32) -> Fonts {
        let mut metrics = NONCLIENTMETRICSW { cbSize: std::mem::size_of::<NONCLIENTMETRICSW>() as u32, ..Default::default() };
        // SAFETY: the structure is sized for the call; on failure the default font of the system is used.
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETNONCLIENTMETRICS,
                metrics.cbSize,
                Some(&mut metrics as *mut _ as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
            .is_ok()
        };
        let mut font = metrics.lfMessageFont;
        if !ok {
            font.lfHeight = -12;
            for (i, c) in "Segoe UI".encode_utf16().enumerate() {
                font.lfFaceName[i] = c;
            }
        }
        // the message font is for the DPI of the system; scale it to the DPI of the window
        let system = system_dpi();
        if system != dpi {
            font.lfHeight = font.lfHeight * dpi as i32 / system as i32;
        }
        let mut bold = font;
        bold.lfWeight = FW_BOLD.0 as i32;
        let mut title = bold;
        title.lfHeight = font.lfHeight * 3 / 2;
        // SAFETY: valid LOGFONTW structures.
        unsafe { Fonts { normal: CreateFontIndirectW(&font), bold: CreateFontIndirectW(&bold), title: CreateFontIndirectW(&title), dpi } }
    }

    /// `v` pixels at 96 DPI in pixels of this window.
    pub fn px(&self, v: i32) -> i32 {
        v * self.dpi as i32 / 96
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        // SAFETY: the fonts were created by this object and are no longer selected anywhere once it goes.
        unsafe {
            let _ = DeleteObject(HGDIOBJ(self.normal.0));
            let _ = DeleteObject(HGDIOBJ(self.bold.0));
            let _ = DeleteObject(HGDIOBJ(self.title.0));
        }
    }
}

fn system_dpi() -> u32 {
    use windows::Win32::Graphics::Gdi::{GetDeviceCaps, LOGPIXELSY};
    // SAFETY: the screen DC is released right after the query.
    unsafe {
        let dc = GetDC(None);
        let dpi = GetDeviceCaps(Some(dc), LOGPIXELSY);
        ReleaseDC(None, dc);
        if dpi > 0 { dpi as u32 } else { 96 }
    }
}

/// The size of `text` in `font`; wrapped at `width` when it is given.
pub fn text_size(font: HFONT, text: &str, width: Option<i32>) -> (i32, i32) {
    let mut buf: Vec<u16> = text.encode_utf16().collect();
    if buf.is_empty() {
        buf.push(' ' as u16);
    }
    let mut rect = RECT { left: 0, top: 0, right: width.unwrap_or(10_000), bottom: 0 };
    let format = DT_CALCRECT | DT_NOPREFIX | if width.is_some() { DT_WORDBREAK } else { DT_SINGLELINE };
    // SAFETY: the DC of the screen is used only to measure and is released; the font is restored.
    unsafe {
        let dc = GetDC(None);
        let old = SelectObject(dc, HGDIOBJ(font.0));
        DrawTextW(dc, &mut buf, &mut rect, format);
        SelectObject(dc, old);
        ReleaseDC(None, dc);
    }
    (rect.right - rect.left, rect.bottom - rect.top)
}

pub fn window_text(hwnd: HWND) -> String {
    // SAFETY: the buffer is one longer than the text, as the call needs.
    unsafe {
        let len = GetWindowTextLengthW(hwnd).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        let n = GetWindowTextW(hwnd, &mut buf).max(0) as usize;
        String::from_utf16_lossy(&buf[..n])
    }
}

pub fn is_checked(hwnd: HWND) -> bool {
    // SAFETY: a button message to a button.
    unsafe { SendMessageW(hwnd, BM_GETCHECK, None, None).0 == 1 }
}

pub fn combo_selection(hwnd: HWND) -> Option<usize> {
    // SAFETY: a combo box message to a combo box.
    let i = unsafe { SendMessageW(hwnd, CB_GETCURSEL, None, None).0 };
    usize::try_from(i).ok()
}

pub fn set_font(hwnd: HWND, font: HFONT) {
    // SAFETY: the font outlives the control (both belong to the same window).
    unsafe {
        SendMessageW(hwnd, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
    }
}

/// Destroys every child window of `parent`.
pub fn destroy_children(parent: HWND) {
    unsafe extern "system" fn collect(hwnd: HWND, list: LPARAM) -> windows::core::BOOL {
        // SAFETY: `list` is the vector passed below, alive for the whole enumeration.
        unsafe { (*(list.0 as *mut Vec<HWND>)).push(hwnd) };
        true.into()
    }
    let mut list: Vec<HWND> = Vec::new();
    // SAFETY: the callback only pushes into `list`; the windows are destroyed after the enumeration.
    unsafe {
        let _ = EnumChildWindows(Some(parent), Some(collect), LPARAM(&mut list as *mut _ as isize));
        for hwnd in list {
            let _ = DestroyWindow(hwnd);
        }
    }
}

pub fn error_box(owner: Option<HWND>, title: &str, text: &str) {
    // SAFETY: both strings live until the call returns.
    unsafe {
        MessageBoxW(owner, &HSTRING::from(text), &HSTRING::from(title), MB_OK | MB_ICONERROR);
    }
}

/// The standard "Open" dialog for one file of `extension`, starting in `dir`.
pub fn open_file(owner: HWND, title: &str, filter_name: &str, extension: &str, dir: Option<&Path>) -> Option<PathBuf> {
    let filter: Vec<u16> = format!("{filter_name} (*.{extension})\0*.{extension}\0\0").encode_utf16().collect();
    let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
    let dir: Option<Vec<u16>> = dir.map(|d| d.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect());
    let mut file = vec![0u16; 4096];
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        nFilterIndex: 1,
        lpstrFile: PWSTR(file.as_mut_ptr()),
        nMaxFile: file.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        lpstrInitialDir: dir.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    // SAFETY: every buffer the structure points to lives until the call returns.
    if !unsafe { GetOpenFileNameW(&mut ofn) }.as_bool() {
        return None;
    }
    let len = file.iter().position(|c| *c == 0).unwrap_or(file.len());
    Some(PathBuf::from(String::from_utf16_lossy(&file[..len])))
}

fn style(bits: i32) -> WINDOW_STYLE {
    WINDOW_STYLE(bits as u32)
}

/// Places controls on `parent` from top to bottom. `A` is what a control means to the window.
pub struct Builder<'a, A> {
    parent: HWND,
    fonts: &'a Fonts,
    left: i32,
    width: i32,
    y: i32,
    center: bool,
    /// The line being filled: its x and height.
    line: Option<(i32, i32)>,
    pub actions: Vec<A>,
    /// Statics drawn in the gray text color.
    pub weak: Vec<HWND>,
    /// Every control with an action and the action, to give the focus back after a rebuild.
    pub controls: Vec<(HWND, usize)>,
}

const GAP: i32 = 6;
const BUTTON_HEIGHT: i32 = 23;

impl<'a, A> Builder<'a, A> {
    pub fn new(parent: HWND, fonts: &'a Fonts, left: i32, top: i32, width: i32) -> Self {
        Builder { parent, fonts, left, width, y: top, center: false, line: None, actions: Vec::new(), weak: Vec::new(), controls: Vec::new() }
    }

    /// The items that take the whole width are centered (the About window).
    pub fn centered(mut self) -> Self {
        self.center = true;
        self
    }

    /// Where the next item starts: the height of the content so far.
    pub fn bottom(&self) -> i32 {
        self.y
    }

    /// `v` pixels at 96 DPI in pixels of the window.
    pub fn px(&self, v: i32) -> i32 {
        self.fonts.px(v)
    }

    fn create(&mut self, class: PCWSTR, text: &str, (bits, ex): (WINDOW_STYLE, WINDOW_EX_STYLE), rect: (i32, i32, i32, i32), action: Option<A>, font: HFONT) -> HWND {
        let id = match action {
            Some(a) => {
                self.actions.push(a);
                FIRST_ID + self.actions.len() as i32 - 1
            }
            None => 0,
        };
        // SAFETY: a child control of a live window; the text is copied by the call.
        let hwnd = unsafe {
            CreateWindowExW(
                ex,
                class,
                &HSTRING::from(text),
                WS_CHILD | WS_VISIBLE | bits,
                rect.0,
                rect.1,
                rect.2,
                rect.3,
                Some(self.parent),
                Some(HMENU(id as isize as *mut _)),
                Some(instance()),
                None,
            )
        }
        .unwrap_or_default();
        set_font(hwnd, font);
        if id != 0 {
            self.controls.push((hwnd, (id - FIRST_ID) as usize));
        }
        hwnd
    }

    /// Places an item of `w` x `h`: in the current line, or as a line of its own.
    fn place(&mut self, w: i32, h: i32) -> (i32, i32) {
        match &mut self.line {
            Some((x, height)) => {
                let at = (*x, self.y);
                *x += w + self.fonts.px(GAP);
                *height = (*height).max(h);
                at
            }
            None => {
                let at = (self.left, self.y);
                self.y += h + self.fonts.px(GAP);
                at
            }
        }
    }

    /// The width left in the current line.
    pub fn room(&self) -> i32 {
        match self.line {
            Some((x, _)) => self.left + self.width - x,
            None => self.width,
        }
    }

    pub fn line(&mut self) {
        self.line = Some((self.left, 0));
    }

    /// Ends the line; the items of different heights are not aligned, the line is as tall as the tallest.
    pub fn end_line(&mut self) {
        if let Some((_, h)) = self.line.take() {
            self.y += h + self.px(GAP);
        }
    }

    pub fn space(&mut self, v: i32) {
        self.y += self.px(v);
    }

    fn static_text(&mut self, text: &str, font: HFONT, weak: bool) -> HWND {
        let wrap = if self.line.is_some() { None } else { Some(self.width) };
        let (w, h) = text_size(font, text, wrap);
        let w = if self.line.is_some() { w } else if self.center { self.width } else { w.min(self.width) };
        // a text in a line stands level with the text of the buttons and boxes next to it
        let shift = if self.line.is_some() { self.px(4) } else { 0 };
        let (x, y) = self.place(w, h + shift);
        let y = y + shift;
        let align = if self.center && self.line.is_none() { SS_CENTER } else { SS_LEFT };
        let hwnd = self.create(w!("STATIC"), text, (WINDOW_STYLE(align | SS_NOPREFIX), WINDOW_EX_STYLE(0)), (x, y, w, h), None, font);
        if weak {
            self.weak.push(hwnd);
        }
        hwnd
    }

    /// A label in a line, as wide as its text.
    pub fn label(&mut self, text: &str) {
        let w = text_size(self.fonts.normal, text, None).0;
        self.label_width(text, w);
    }

    pub fn heading(&mut self, text: &str) {
        let font = self.fonts.bold;
        self.static_text(text, font, false);
    }

    pub fn title(&mut self, text: &str) {
        let font = self.fonts.title;
        self.static_text(text, font, false);
    }

    pub fn text(&mut self, text: &str) {
        let font = self.fonts.normal;
        self.static_text(text, font, false);
    }

    pub fn weak(&mut self, text: &str) {
        let font = self.fonts.normal;
        self.static_text(text, font, true);
    }

    pub fn strong(&mut self, text: &str) {
        let font = self.fonts.bold;
        self.static_text(text, font, false);
    }

    /// A label of a fixed width in a line (a column of labels).
    pub fn label_width(&mut self, text: &str, width: i32) {
        let font = self.fonts.normal;
        let h = text_size(font, text, None).1;
        let shift = if self.line.is_some() { self.px(4) } else { 0 };
        let (x, y) = self.place(width, h + shift);
        self.create(w!("STATIC"), text, (WINDOW_STYLE(SS_LEFT | SS_NOPREFIX), WINDOW_EX_STYLE(0)), (x, y + shift, width, h), None, font);
    }

    pub fn separator(&mut self) {
        self.space(2);
        let (x, y) = (self.left, self.y);
        let w = self.width;
        let font = self.fonts.normal;
        self.create(w!("STATIC"), "", (WINDOW_STYLE(SS_ETCHEDHORZ), WINDOW_EX_STYLE(0)), (x, y, w, 2), None, font);
        self.y += self.px(2 + GAP + 2);
    }

    fn check_like(&mut self, text: &str, checked: bool, action: A, kind: i32, group: bool) -> HWND {
        let font = self.fonts.normal;
        let box_w = self.px(20);
        let room = self.room();
        let (tw, th) = text_size(font, text, None);
        let (w, h, multi) = if tw + box_w <= room {
            (tw + box_w, th.max(self.px(17)), 0)
        } else {
            let (_, h) = text_size(font, text, Some(room - box_w));
            (room, h.max(self.px(17)), BS_MULTILINE)
        };
        let (x, y) = self.place(w, h);
        let extra = if group { WS_GROUP } else { WINDOW_STYLE(0) };
        let hwnd = self.create(w!("BUTTON"), text, (style(kind | multi) | WS_TABSTOP | extra, WINDOW_EX_STYLE(0)), (x, y, w, h), Some(action), font);
        // SAFETY: a button message to the button just created.
        unsafe {
            SendMessageW(hwnd, BM_SETCHECK, Some(WPARAM(usize::from(checked))), None);
        }
        hwnd
    }

    pub fn check(&mut self, text: &str, checked: bool, action: A) -> HWND {
        self.check_like(text, checked, action, BS_AUTOCHECKBOX, false)
    }

    /// A radio button that the window checks itself (it does not uncheck the others).
    pub fn radio(&mut self, text: &str, checked: bool, action: A) -> HWND {
        self.check_like(text, checked, action, BS_RADIOBUTTON, false)
    }

    pub fn button(&mut self, text: &str, enabled: bool, action: A) -> HWND {
        let font = self.fonts.normal;
        let w = (text_size(font, text, None).0 + self.px(20)).max(self.px(75));
        let h = self.px(BUTTON_HEIGHT);
        let (x, y) = self.place(w, h);
        let disabled = if enabled { WINDOW_STYLE(0) } else { WS_DISABLED };
        let x = if self.center && self.line.is_none() { self.left + (self.width - w) / 2 } else { x };
        self.create(w!("BUTTON"), text, (style(BS_PUSHBUTTON) | WS_TABSTOP | disabled, WINDOW_EX_STYLE(0)), (x, y, w, h), Some(action), font)
    }

    /// The width a button with this text takes.
    pub fn button_width(&self, text: &str) -> i32 {
        (text_size(self.fonts.normal, text, None).0 + self.px(20)).max(self.px(75)) + self.px(GAP)
    }

    pub fn combo(&mut self, items: &[String], selected: Option<usize>, width: i32, action: A) -> HWND {
        let font = self.fonts.normal;
        let h = self.px(BUTTON_HEIGHT);
        let (x, y) = self.place(width, h);
        let hwnd = self.create(w!("COMBOBOX"), "", (style(CBS_DROPDOWNLIST) | WS_TABSTOP | WS_VSCROLL, WINDOW_EX_STYLE(0)), (x, y, width, self.px(240)), Some(action), font);
        // SAFETY: combo box messages with strings that live during the calls.
        unsafe {
            for item in items {
                let text = HSTRING::from(item.as_str());
                SendMessageW(hwnd, CB_ADDSTRING, None, Some(LPARAM(text.as_ptr() as isize)));
            }
            if let Some(i) = selected {
                SendMessageW(hwnd, CB_SETCURSEL, Some(WPARAM(i)), None);
            }
        }
        hwnd
    }

    /// A one-line edit box (`number`: digits only).
    pub fn edit(&mut self, text: &str, width: i32, number: bool, action: A) -> HWND {
        let font = self.fonts.normal;
        let h = self.px(BUTTON_HEIGHT);
        let (x, y) = self.place(width, h);
        let digits = if number { ES_NUMBER } else { 0 };
        self.create(w!("EDIT"), text, (style(ES_AUTOHSCROLL | digits) | WS_TABSTOP, WS_EX_CLIENTEDGE), (x, y, width, h), Some(action), font)
    }

    /// A multi-line edit box over the whole width.
    pub fn edit_lines(&mut self, text: &str, rows: i32, action: A) -> HWND {
        let font = self.fonts.normal;
        let h = text_size(font, "Ag", None).1 * rows + self.px(8);
        let w = self.width;
        let (x, y) = self.place(w, h);
        self.create(w!("EDIT"), text, (style(ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) | WS_VSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE),
            (x, y, w, h),
            Some(action),
            font,
        )
    }
}

/// The colors of a static text or a check box: the background of the window it is on, and the gray
/// text color for the controls in `weak`. The answer to `WM_CTLCOLORSTATIC`.
pub fn static_colors(wparam: WPARAM, lparam: LPARAM, weak: &[HWND], background: SYS_COLOR_INDEX) -> LRESULT {
    let dc = HDC(wparam.0 as *mut _);
    let control = HWND(lparam.0 as *mut _);
    // SAFETY: the DC is the one the control paints with; the system brushes are never deleted.
    unsafe {
        SetBkColor(dc, COLORREF(GetSysColor(background)));
        if weak.contains(&control) {
            SetTextColor(dc, COLORREF(GetSysColor(COLOR_GRAYTEXT)));
        }
        LRESULT(GetSysColorBrush(background).0 as isize)
    }
}

/// Registers a window class with the icon of the program; `false` if it cannot be registered.
pub fn register_class(name: PCWSTR, proc: WNDPROC, background: SYS_COLOR_INDEX) -> bool {
    // SAFETY: the class structure is complete; the icon is the resource 1 of the executable.
    unsafe {
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: proc,
            hInstance: instance(),
            hIcon: LoadIconW(Some(instance()), PCWSTR(1 as _)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH((background.0 + 1) as isize as *mut _),
            lpszClassName: name,
            ..Default::default()
        };
        RegisterClassExW(&class) != 0
    }
}

/// The big icon of the program (the resource 1) at `size` pixels.
pub fn app_icon(size: i32) -> HICON {
    // SAFETY: loads a resource of the running executable; a shared icon needs no clean-up.
    unsafe {
        LoadImageW(Some(instance()), PCWSTR(1 as _), IMAGE_ICON, size, size, LR_DEFAULTCOLOR | LR_SHARED)
            .map(|h| HICON(h.0))
            .unwrap_or_default()
    }
}

/// The low and high words of a message parameter.
pub fn loword(v: usize) -> u32 {
    (v & 0xFFFF) as u32
}

pub fn hiword(v: usize) -> u32 {
    ((v >> 16) & 0xFFFF) as u32
}
