//! Lets the Win key open our Start instead of Windows' own, while clearbar stands in for the taskbar. Windows has no setting for this, so
//! its keyboard hook is needed. It looks at one thing only: whether Win was pressed and let go with no other key between. Which other key
//! it was is neither looked at nor kept.

use std::{cell::Cell, sync::atomic::{AtomicU32, AtomicU64, Ordering::SeqCst}, time::Duration};
use windows::Win32::{Foundation::*, System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount64, Threading::*}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

/// A key that no keyboard has. Win with it is registered as our shortcut, so Windows gives us the right to open a window.
pub const SIGNAL: u16 = 0xE8; pub const SHORTCUT: i32 = 0xE8;
/// Marks keys that clearbar itself sends.
pub const MINE: usize = 0x636C_6561;
static BEAT: AtomicU64 = AtomicU64::new(0); static THREAD: AtomicU32 = AtomicU32::new(0); thread_local! { static WATCH: Cell<Watch> = const { Cell::new(Watch { down: false, alone: false }) }; }
fn now() -> u64 { unsafe { GetTickCount64() } }
/// A sign of life. If clearbar hangs, the key is left to Windows.
pub fn beat() { BEAT.store(now(), SeqCst); }

/// Follows the keys. Only this decides, so that it can be tried out without a keyboard.
#[derive(Clone, Copy, Default)] struct Watch { down: bool, alone: bool }
impl Watch {
    /// True when Win has just been let go, and nothing else was pressed along with it.
    fn next(&mut self, win: bool, up: bool, others: bool) -> bool { if !win { if !up { self.alone = false; } return false; } if !up { if !self.down { *self = Watch { down: true, alone: !others }; } return false; } let pressed = self.down && self.alone; *self = Watch::default(); pressed }
}
fn held(k: VIRTUAL_KEY) -> bool { unsafe { GetAsyncKeyState(k.0 as i32) < 0 } }

/// It has a thread of its own: keys never wait for our drawing.
pub fn run(on: bool) {
    beat(); let id = THREAD.load(SeqCst); if on == (id != 0) { return; } if !on { THREAD.store(0, SeqCst); unsafe { let _ = PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)); } return; }
    let (say, heard) = std::sync::mpsc::channel(); let _ = std::thread::Builder::new().name("win key".into()).stack_size(256 * 1024).spawn(move || unsafe {
        let mut m = MSG::default(); let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE); let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL); let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key), GetModuleHandleW(None).ok().map(|m| m.into()), 0); let _ = say.send(if hook.is_ok() { GetCurrentThreadId() } else { 0 });
        if let Ok(h) = hook { while GetMessageW(&mut m, None, 0, 0).0 > 0 {} let _ = UnhookWindowsHookEx(h); }
    }); THREAD.store(heard.recv_timeout(Duration::from_secs(2)).unwrap_or(0), SeqCst);
}
unsafe extern "system" fn key(code: i32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    if code == 0 {
        let k = &*(l.0 as *const KBDLLHOOKSTRUCT); let win = matches!(k.vkCode, 0x5B | 0x5C); let up = k.flags.0 & 0x80 != 0; if k.dwExtraInfo != MINE && now() - BEAT.load(SeqCst) < 4000 {
            let mut s = WATCH.get(); let pressed = s.next(win, up, win && !up && (held(VK_SHIFT) || held(VK_CONTROL) || held(VK_MENU))); WATCH.set(s);
            // The signal goes in while Win is still down; then Win is let go. Windows sees a shortcut, and leaves its Start closed.
            if pressed { let one = |c: u16, f: KEYBD_EVENT_FLAGS| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(c), dwFlags: f, dwExtraInfo: MINE, ..Default::default() } } }; if SendInput(&[one(SIGNAL, KEYBD_EVENT_FLAGS(0)), one(SIGNAL, KEYEVENTF_KEYUP), one(k.vkCode as u16, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY)], size_of::<INPUT>() as i32) == 3 { return LRESULT(1); } }
        }
    }
    CallNextHookEx(None, code, w, l)
} }

#[cfg(test)] mod tests {
    use super::*;
    /// Keys as W (Win), S (Shift), x (another); large steps go down, those after a minus go up.
    fn goes(all: &[(bool, bool, bool)]) -> usize { let mut w = Watch::default(); all.iter().filter(|k| w.next(k.0, k.1, k.2)).count() }
    const DOWN: (bool, bool, bool) = (true, false, false); const UP: (bool, bool, bool) = (true, true, false); const X: (bool, bool, bool) = (false, false, false); const XUP: (bool, bool, bool) = (false, true, false);
    #[test] fn only_win_alone_counts() { assert_eq!(goes(&[DOWN, UP]), 1); assert_eq!(goes(&[DOWN, DOWN, DOWN, UP]), 1); assert_eq!(goes(&[DOWN, X, XUP, UP]), 0); assert_eq!(goes(&[DOWN, X, UP, XUP]), 0); assert_eq!(goes(&[X, DOWN, XUP, UP]), 1); assert_eq!(goes(&[(true, false, true), UP]), 0); assert_eq!(goes(&[UP]), 0); assert_eq!(goes(&[DOWN, UP, DOWN, UP]), 2); }
}
