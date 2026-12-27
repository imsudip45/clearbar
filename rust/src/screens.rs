//! The screens that are connected. Each can have a scale of its own.

use windows::{core::BOOL, Win32::{Foundation::*, Graphics::Gdi::*, UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*}}};

#[derive(Clone, Debug, PartialEq)] pub struct Screen { pub id: isize, pub name: String, pub rect: RECT, pub first: bool, pub dpi: u32 }

pub fn same(a: &RECT, b: &RECT) -> bool { a == b }
pub fn wide(r: &RECT) -> i32 { r.right - r.left }

pub fn all() -> Vec<Screen> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<HMONITOR>)).push(m); } BOOL(1) }
    let mut found: Vec<HMONITOR> = Vec::new(); unsafe { let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut found as *mut _ as isize)); }
    found.into_iter().filter_map(|m| unsafe {
        let mut i = MONITORINFOEXW::default(); i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32; if !GetMonitorInfoW(m, &mut i as *mut _ as *mut MONITORINFO).as_bool() { return None; }
        let (mut dpi, mut y) = (96, 96); let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut y); let r = i.monitorInfo.rcMonitor; if r.right <= r.left { return None; }
        Some(Screen { id: m.0 as isize, name: String::from_utf16_lossy(&i.szDevice).trim_end_matches('\0').to_string(), rect: r, first: i.monitorInfo.dwFlags & 1 != 0, dpi })
    }).collect()
}
/// Whether Windows itself draws without a graphics card, or over a network.
pub fn basic() -> bool { unsafe { if GetSystemMetrics(SM_REMOTESESSION) != 0 { return true; } let mut i = 0; let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() }; while EnumDisplayDevicesW(None, i, &mut d, 0).as_bool() { if d.StateFlags.0 & 1 != 0 { let n = String::from_utf16_lossy(&d.DeviceString); return n.contains("Microsoft Basic") || n.contains("Hyper-V"); } i += 1; } false } }
pub fn of(h: HWND) -> isize { unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize } }

/// A strip at an edge of a screen that Windows keeps free for us, the way it does for the taskbar.
pub struct Strip { window: HWND, edge: u32, kept: Option<RECT>, known: bool }
pub const CALL: u32 = WM_APP + 2;
impl Strip {
    pub fn new(window: HWND, edge: u32) -> Strip { Strip { window, edge, kept: None, known: false } }
    fn data(&self) -> APPBARDATA { APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.window, uCallbackMessage: CALL, uEdge: self.edge, ..Default::default() } }
    /// Asks for this much. Gives the place, which can be another one if something is there already, such as the taskbar.
    pub fn keep(&mut self, screen: &RECT, tall: i32) -> RECT { unsafe {
        if cfg!(test) { return RECT { bottom: screen.top + tall, ..*screen }; } // a test takes no room on the real screen
        let mut d = self.data(); if !self.known { SHAppBarMessage(ABM_NEW, &mut d); self.known = true; self.kept = None; }
        d.rc = *screen; if self.edge == ABE_TOP { d.rc.bottom = d.rc.top + tall; } else { d.rc.top = d.rc.bottom - tall; }
        SHAppBarMessage(ABM_QUERYPOS, &mut d); if self.edge == ABE_TOP { d.rc.top = screen.top; d.rc.bottom = d.rc.top + tall; } else { d.rc.top = d.rc.bottom - tall; }
        if self.kept != Some(d.rc) { self.kept = Some(d.rc); let r = d.rc; SHAppBarMessage(ABM_SETPOS, &mut d); return r; }
        d.rc
    } }
    /// The same at the lower edge. Beside the taskbar the dock stands on it. In its place the dock goes to the very bottom, and keeps only what the hidden taskbar
    /// does not keep already. One that `gives` its room keeps nothing. Gives the edge to stand on.
    pub fn keep_low(&mut self, screen: &RECT, tall: i32, gone: bool, gives: bool) -> i32 { unsafe {
        if cfg!(test) { return screen.bottom; }
        let mut d = self.data(); if !self.known { SHAppBarMessage(ABM_NEW, &mut d); self.known = true; self.kept = None; } d.rc = RECT { top: screen.bottom - tall, ..*screen }; SHAppBarMessage(ABM_QUERYPOS, &mut d);
        let bottom = if gone { screen.bottom } else { d.rc.bottom }; d.rc.top = if gives { d.rc.bottom } else { (bottom - tall).min(d.rc.bottom) }; if self.kept != Some(d.rc) { self.kept = Some(d.rc); SHAppBarMessage(ABM_SETPOS, &mut d); } bottom
    } }
    /// Explorer began anew and forgot us.
    pub fn forget(&mut self) { self.known = false; self.kept = None; }
}
impl Drop for Strip { fn drop(&mut self) { if self.known { let mut d = self.data(); unsafe { SHAppBarMessage(ABM_REMOVE, &mut d); } } } }
