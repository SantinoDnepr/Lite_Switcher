//! Typing a new hotkey in the settings.
//!
//! While a hotkey is typed the window has a low-level keyboard hook of its own. The hook installed
//! last is called first, so it sees the key before the daemon (or Punto Switcher) that would swallow
//! it as its own hotkey: without it Pause, Shift+Pause and Alt+Pause, the default hotkeys of the
//! running daemon, could not be typed at all. The key that becomes the hotkey is swallowed, so the
//! daemon does not convert anything meanwhile; the modifiers pass.

use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, PostMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, WH_KEYBOARD_LL, WM_KEYDOWN,
    WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use lite_switcher_core::hotkey::{hotkey_vk, vk_name, Hotkey};

struct State {
    hook: HHOOK,
    /// Where the typed hotkey is posted, and the message.
    window: HWND,
    message: u32,
    /// The keys that were down at the start (the Space or Enter that pressed the button): they are
    /// not the hotkey, even while they repeat.
    held: Vec<u32>,
    /// The key that was taken: its release is swallowed too.
    taken: Option<u32>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn is_down(vk: u32) -> bool {
    // SAFETY: plain key state query.
    unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 }
}

pub fn is_modifier(vk: u32) -> bool {
    (0x10..=0x12).contains(&vk) || matches!(vk, 0x5B | 0x5C | 0xA0..=0xA5)
}

/// The keys that can be a hotkey and are down now.
fn keys_down() -> Vec<u32> {
    (0x08u32..=0xFE).filter(|vk| !is_modifier(*vk) && vk_name(*vk).is_some() && is_down(*vk)).collect()
}

/// Starts waiting for a hotkey; it is posted to `window` as `message` (see [`decode`]).
pub fn start(window: HWND, message: u32) -> Result<(), String> {
    stop();
    // SAFETY: a hook of this thread's module; the thread runs a message loop, as low-level hooks need.
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), Some(crate::win::instance()), 0) }
        .map_err(|e| format!("SetWindowsHookExW: {e}"))?;
    STATE.with(|s| *s.borrow_mut() = Some(State { hook, window, message, held: keys_down(), taken: None }));
    Ok(())
}

pub fn stop() {
    if let Some(state) = STATE.with(|s| s.borrow_mut().take()) {
        // SAFETY: the hook installed by `start`.
        let _ = unsafe { UnhookWindowsHookEx(state.hook) };
    }
}

/// The hotkey of a posted message: the key in `wParam`, the modifiers as bits in `lParam`.
pub fn decode(wparam: WPARAM, lparam: LPARAM) -> Hotkey {
    let bits = lparam.0;
    Hotkey { ctrl: bits & 1 != 0, alt: bits & 2 != 0, shift: bits & 4 != 0, win: bits & 8 != 0, vk: wparam.0 as u32 }
}

fn encode(hotkey: &Hotkey) -> (WPARAM, LPARAM) {
    let bits = isize::from(hotkey.ctrl) | isize::from(hotkey.alt) << 1 | isize::from(hotkey.shift) << 2 | isize::from(hotkey.win) << 3;
    (WPARAM(hotkey.vk as usize), LPARAM(bits))
}

/// What the hook does with a key event: `true` swallows it.
fn on_key(state: &mut State, message: u32, vk: u32) -> bool {
    let vk = hotkey_vk(vk);
    let down = matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN);
    let up = matches!(message, WM_KEYUP | WM_SYSKEYUP);
    if up {
        state.held.retain(|k| *k != vk);
        if state.taken == Some(vk) {
            state.taken = None;
            return true;
        }
        return false;
    }
    if !down || is_modifier(vk) || state.held.contains(&vk) || vk_name(vk).is_none() {
        return false;
    }
    if state.taken.is_none() {
        let hotkey = Hotkey {
            ctrl: is_down(VK_CONTROL.0 as u32),
            alt: is_down(VK_MENU.0 as u32),
            shift: is_down(VK_SHIFT.0 as u32),
            win: is_down(VK_LWIN.0 as u32) || is_down(VK_RWIN.0 as u32),
            vk,
        };
        let (wparam, lparam) = encode(&hotkey);
        // SAFETY: a message to the settings window.
        let _ = unsafe { PostMessageW(Some(state.window), state.message, wparam, lparam) };
    }
    state.taken = Some(vk);
    true
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == 0 {
        // SAFETY: for WH_KEYBOARD_LL `lParam` points to a KBDLLHOOKSTRUCT.
        let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let swallow = STATE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(|s| on_key(s, wparam.0 as u32, kb.vkCode))));
        if swallow == Some(true) {
            return LRESULT(1);
        }
    }
    // SAFETY: passes the event to the next hook.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_modifiers_survive_the_message() {
        for (ctrl, alt, shift, win) in [(false, false, false, false), (true, false, true, false), (false, true, false, true), (true, true, true, true)] {
            let hotkey = Hotkey { ctrl, alt, shift, win, vk: 0x13 };
            let (w, l) = encode(&hotkey);
            assert_eq!(decode(w, l), hotkey);
        }
    }

    #[test]
    fn the_hook_takes_the_first_new_key_and_its_release() {
        let mut state = State { hook: HHOOK::default(), window: HWND::default(), message: 0, held: vec![0x20], taken: None };
        // the Space that pressed the button repeats: not the hotkey
        assert!(!on_key(&mut state, WM_KEYDOWN, 0x20));
        // a modifier passes
        assert!(!on_key(&mut state, WM_KEYDOWN, 0x10));
        // Pause is taken and swallowed (Ctrl+Pause comes as Break, VK_CANCEL)
        assert!(on_key(&mut state, WM_KEYDOWN, 0x03));
        assert_eq!(state.taken, Some(0x13));
        assert!(on_key(&mut state, WM_KEYUP, 0x13));
        assert!(!on_key(&mut state, WM_KEYUP, 0x10));
        assert!(!on_key(&mut state, WM_KEYUP, 0x20) && state.held.is_empty());
    }
}
