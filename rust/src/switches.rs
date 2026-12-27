//! Switches of Windows that are as simple as a single value, and how bright and how warm the screen is.

use crate::{files::Thing, worker::number};
use std::{sync::atomic::{AtomicBool, AtomicI32, Ordering::SeqCst}, time::Duration};
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, Power::*, Registry::*, Variant::*}, UI::{Magnification::*, WindowsAndMessaging::*}}};

const THEMES: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
pub fn dark() -> bool { number(HKEY_CURRENT_USER, THEMES, "AppsUseLightTheme") == Some(0) }
/// Tells all programs, which can take a moment.
pub fn set_dark(on: bool) { unsafe {
    let value = u32::from(!on); for name in ["AppsUseLightTheme", "SystemUsesLightTheme"] { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(THEMES), &HSTRING::from(name), REG_DWORD.0, Some(&value as *const _ as *const _), 4); }
    SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("ImmersiveColorSet").0 as isize), SMTO_ABORTIFHUNG, 1000, None);
} }

/// Neither the screen nor the computer goes to sleep by itself while this is on. It ends with clearbar.
pub fn awake(on: bool) { unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS }); } }

/// A warmer screen for the evening. Windows has no way for others to switch its own night light, so this is clearbar's: the documented
/// colour filter of the Magnifier functions. It ends when clearbar does.
pub fn warm(ready: &mut bool, on: bool, warmth: i32) { unsafe {
    if !on && !*ready { return; } if !*ready { *ready = MagInitialize().as_bool(); } if !*ready { return; } let [green, blue] = tint(on, warmth);
    let mut e = MAGCOLOREFFECT { transform: [0.0; 25] }; for i in 0..5 { e.transform[i * 6] = [1.0, green, blue, 1.0, 1.0][i]; } let _ = MagSetFullscreenColorEffect(&e);
} }
fn tint(on: bool, warmth: i32) -> [f32; 2] { let w = if on { 0.15 + warmth.clamp(0, 100) as f32 / 100.0 * 0.85 } else { 0.0 }; [1.0 - 0.32 * w, 1.0 - 0.68 * w] }

// ---- brightness of the built-in screen. Outside screens do not answer to this ----

/// Windows now and then refuses a call that follows closely on another, so each gets a few tries.
fn ask<T>(what: &str, tries: u64, then: impl Fn(&Thing) -> Result<T>) -> Option<T> {
    let once = || -> Result<T> {
        let s = Thing(IDispatch::try_from(&Thing::new("WbemScripting.SWbemLocator")?.call("ConnectServer", DISPATCH_METHOD, &mut [VARIANT::from("."), VARIANT::from("root\\wmi")])?)?);
        let all = Thing(IDispatch::try_from(&s.call("ExecQuery", DISPATCH_METHOD, &mut [VARIANT::from(format!("SELECT * FROM {what} WHERE Active=TRUE").as_str())])?)?); then(&Thing(IDispatch::try_from(&all.call("ItemIndex", DISPATCH_METHOD, &mut [VARIANT::from(0i32)])?)?))
    };
    for n in 1..=tries { if let Ok(t) = once() { return Some(t); } if n < tries { std::thread::sleep(Duration::from_millis(120 * n)); } } None
}
/// Nothing where there is no built-in screen. Takes a moment.
pub fn brightness() -> Option<i32> { ask("WmiMonitorBrightness", 3, |o| { let v = o.call("CurrentBrightness", DISPATCH_PROPERTYGET, &mut [])?; Ok(unsafe { v.Anonymous.Anonymous.Anonymous.bVal } as i32) }) }
static WANTED: AtomicI32 = AtomicI32::new(-1); static BUSY: AtomicBool = AtomicBool::new(false);
/// Only the latest wish counts, however fast they come.
pub fn set_brightness(percent: i32) {
    WANTED.store(percent, SeqCst); if BUSY.swap(true, SeqCst) { return; }
    std::thread::spawn(|| { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } loop {
        let mut done; loop { done = WANTED.load(SeqCst); ask("WmiMonitorBrightnessMethods", 5, |o| o.call("WmiSetBrightness", DISPATCH_METHOD, &mut [VARIANT::from(1i32), VARIANT::from(done)]).map(|_| ())); if done == WANTED.load(SeqCst) { break; } }
        BUSY.store(false, SeqCst); if done == WANTED.load(SeqCst) || BUSY.swap(true, SeqCst) { break; } // moved again just as we finished
    } unsafe { CoUninitialize(); } });
}

#[cfg(test)] mod tests { use super::*; #[test] fn warmer_means_less_blue() { assert_eq!(tint(false, 80), [1.0, 1.0]); let (a, b) = (tint(true, 0), tint(true, 100)); assert!(a[1] < 1.0 && b[1] < a[1] && b[0] < a[0] && b[1] > 0.3); } }
