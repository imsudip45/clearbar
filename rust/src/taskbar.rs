//! Takes the place of the Windows taskbar, on every screen that has a dock of ours. Only its window is hidden: no setting of Windows is
//! changed, so there is nothing to undo but showing it again. Also here is the room that windows may use. The hidden taskbar still keeps
//! its strip free. With a dock that hides or floats over them, windows get that too, until Windows counts again.

use crate::{apps::hwnd, guard, screens::{self, Screen}, tray, winkey, App};
use std::{collections::HashMap, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, UI::{Shell::*, WindowsAndMessaging::*}}};

/// Those on the other screens. There are none where Windows is set to show only one.
fn others() -> Vec<HWND> { let mut all = vec![]; let mut w = None; while let Ok(h) = unsafe { FindWindowExW(None, w, w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) } { if h.is_invalid() { break; } w = Some(h); all.push(h); } all }
fn everyone() -> Vec<HWND> { let mut all = others(); let r = tray::real(); if !r.is_invalid() { all.insert(0, r); } all }
fn seen(w: HWND) -> bool { unsafe { IsWindowVisible(w) }.as_bool() }
fn set(w: HWND, hide: bool, was: bool) { let s = seen(w); unsafe { if hide && s { let _ = ShowWindowAsync(w, SW_HIDE); } else if !hide && !s && was { let _ = ShowWindowAsync(w, SW_SHOWNA); } } }
/// All of them, whatever the settings say. The guard and "--restore" use it too.
pub fn show() { let mut any = false; for w in everyone() { if !seen(w) { any = true; unsafe { let _ = ShowWindowAsync(w, SW_SHOWNA); } } } if any { recount(); } }

fn work(s: &Screen) -> RECT { unsafe { use windows::Win32::Graphics::Gdi::*; let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; if GetMonitorInfoW(HMONITOR(s.id as *mut _), &mut i).as_bool() { i.rcWork } else { s.rect } } }
fn place(w: HWND) -> RECT { let mut r = RECT::default(); let _ = unsafe { GetWindowRect(w, &mut r) }; r }
/// Whether what is kept free at the lower edge belongs to this taskbar alone. The room of other programs is left alone.
fn is_its_strip(screen: &RECT, work: &RECT, bar: &RECT) -> bool { work.bottom < screen.bottom && bar.bottom == screen.bottom && bar.left == screen.left && (work.bottom - bar.top).abs() <= 3 }
/// Gives the strip of the hidden taskbar on this screen to the windows.
fn open(s: &Screen) { let mut w = work(s); if everyone().iter().any(|b| is_its_strip(&s.rect, &w, &place(*b))) { w.bottom = s.rect.bottom; unsafe { let _ = SystemParametersInfoW(SPI_SETWORKAREA, 0, Some(&mut w as *mut _ as *mut _), SPIF_SENDCHANGE); } } }

/// Windows that are maximised already do not follow by themselves when the room grows. One that refuses is left alone.
fn stretch(s: &Screen, tried: &mut HashMap<isize, u32>) {
    if work(s).bottom < s.rect.bottom { return; } let mut all: Vec<isize> = vec![]; unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL { unsafe { if IsZoomed(h).as_bool() && IsWindowVisible(h).as_bool() { (*(l.0 as *mut Vec<isize>)).push(h.0 as isize); } } BOOL(1) } unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize)); }
    for h in all { if screens::of(hwnd(h)) != s.id { continue; } let r = place(hwnd(h)); let lack = s.rect.bottom - r.bottom; if lack <= 0 || lack > 260 { tried.remove(&h); continue; } let n = tried.entry(h).or_default(); if *n >= 3 { continue; } *n += 1;
        unsafe { let _ = SetWindowPos(hwnd(h), None, r.left, r.top, r.right - r.left, r.bottom - r.top + lack + (s.rect.left - r.left).max(0), SWP_ASYNCWINDOWPOS | SWP_NOZORDER | SWP_NOACTIVATE); } }
}
/// Lets Windows count again. It does so whenever a program takes a strip at an edge and gives it back.
pub fn recount() { for s in screens::all() { if work(&s).bottom < s.rect.bottom { continue; } unsafe {
    let Ok(h) = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("Static"), w!(""), WS_POPUP, s.rect.left, s.rect.bottom - 1, 1, 1, None, None, None, None) else { continue }; let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, uEdge: ABE_BOTTOM, ..Default::default() };
    SHAppBarMessage(ABM_NEW, &mut d); d.rc = RECT { top: s.rect.bottom - 1, ..s.rect }; SHAppBarMessage(ABM_QUERYPOS, &mut d); d.rc.top = d.rc.bottom - 1; SHAppBarMessage(ABM_SETPOS, &mut d); SHAppBarMessage(ABM_REMOVE, &mut d); let _ = DestroyWindow(h);
} } }

#[derive(Default)] pub struct Taskbar { /// Whether clearbar has the taskbar's place right now.
    pub gone: bool, tried: HashMap<isize, u32>, /// Until then it shows, as someone asked for it.
    until: Option<Instant> }

impl App {
    /// Windows may use the place of the dock as well.
    pub fn gives_room(&self) -> bool { self.settings.is("AutoHide") || self.settings.is("Floats") }
    /// Makes the screen agree with the switch. Called once a second, as Windows sometimes shows the taskbar by itself.
    pub fn keep_taskbar(&mut self) {
        let hide = self.settings.is("ReplaceTaskbar") && self.taskbar.until.is_none_or(|u| u <= Instant::now()) && guard::ready(self.hub); let was = self.taskbar.gone; if !hide && !was { return; } let r = tray::real(); if !r.is_invalid() { set(r, hide, was); } let every = self.settings.look.every_screen; for o in others() { set(o, hide && every, was); }
        self.taskbar.gone = hide; winkey::run(hide && self.settings.or("StartKey", true)); if hide != was { for b in &mut self.bars { b.dock.stands_on(hide, self.settings.is("AutoHide") || self.settings.is("Floats")); } self.lay(); if !hide { recount(); } } self.open_room();
    }
    /// Opens the room on every screen where it is not wanted for a dock.
    pub fn open_room(&mut self) { if !self.taskbar.gone { return; } let gives = self.gives_room(); for s in screens::all() { if gives || !self.bars.iter().any(|b| b.screen.id == s.id) { open(&s); stretch(&s, &mut self.taskbar.tried); } } }
    /// For the few things that only the taskbar of Windows has.
    pub fn show_taskbar(&mut self) { self.taskbar.until = Some(Instant::now() + Duration::from_secs(15)); self.keep_taskbar(); }
    pub fn replace_taskbar(&mut self, on: bool) {
        self.taskbar.until = None;
        self.settings.set("ReplaceTaskbar", on.into()); self.keep_taskbar(); if on && !self.settings.is("TrayIcons") { self.switch_tray(); } self.guard_goes(); self.options_again(); // the icons went away with the taskbar
    }
    /// Nobody needs it if the taskbar shows and tray icons go to Windows alone.
    pub fn guard_goes(&self) { if !self.taskbar.gone && !self.tray.on { guard::dismiss(); } }
    /// When clearbar ends in the ordinary way.
    pub fn release_taskbar(&mut self) { winkey::run(false); if std::mem::take(&mut self.taskbar.gone) { show(); } guard::dismiss(); }
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn only_the_strip_of_the_taskbar_is_given_away() {
        let r = |left, top, right, bottom| RECT { left, top, right, bottom }; let s = r(0, 0, 1920, 1080); let bar = r(0, 1032, 1920, 1080); assert!(is_its_strip(&s, &r(0, 28, 1920, 1032), &bar)); assert!(!is_its_strip(&s, &r(0, 28, 1920, 1080), &bar)); // nothing is kept free
        assert!(!is_its_strip(&s, &r(0, 0, 1920, 1000), &bar)); assert!(!is_its_strip(&r(-1920, 0, 0, 1080), &r(-1920, 0, 0, 1032), &bar)); // another program's, and another screen
    }
}
