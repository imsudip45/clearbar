//! The programs in the dock: pinned, open, or both. Kept in step with the open windows.

use crate::{screens, theme, win::DONE};
use std::{collections::HashMap, path::{Path, PathBuf}, rc::Rc};
use windows::{core::*, Win32::{Foundation::*, Graphics::Dwm::*, Storage::Packaging::Appx::GetApplicationUserModelId, System::Threading::*, UI::WindowsAndMessaging::*}};

#[derive(Clone, Debug)] pub struct App { pub key: Rc<str>, pub name: String, pub windows: Vec<isize>, pub pinned: bool, pub active: bool, pub calls: bool }
impl App { pub fn running(&self) -> bool { !self.windows.is_empty() } }

#[derive(Default)] pub struct Apps { pub all: Vec<App>, pins: Vec<String>, folder: PathBuf, known: HashMap<isize, (u32, Rc<str>)>, front: HashMap<isize, Rc<str>>, filled: Vec<isize> }

/// The windows of a program in the order they were opened: those known stay in their places, and new ones follow, the one in front last.
fn in_order(known: &[isize], front_first: &[isize]) -> Vec<isize> { known.iter().filter(|w| front_first.contains(w)).chain(front_first.iter().rev().filter(|w| !known.contains(w))).copied().collect() }
fn eq(a: &str, b: &str) -> bool { a.eq_ignore_ascii_case(b) }
pub fn hwnd(h: isize) -> HWND { HWND(h as *mut _) }

impl Apps {
    pub fn load(folder: &Path) -> Apps {
        let pins = match std::fs::read_to_string(folder.join("pins.json")) { Ok(s) => serde_json::from_str::<Vec<String>>(s.trim_start_matches('\u{feff}')).unwrap_or_default(), Err(_) => pinned_in_windows() };
        Apps { pins: pins.into_iter().filter(|p| !p.is_empty()).collect(), folder: folder.into(), ..Default::default() }
    }

    /// Looks at all windows once. True if there is anything new.
    pub fn refresh(&mut self) -> bool {
        let mut seen: Vec<(isize, isize, bool)> = Vec::new(); // from front to back: window, screen, whether it is minimised
        unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL { unsafe { if is_app(h) { (*(l.0 as *mut Vec<(isize, isize, bool)>)).push((h.0 as isize, screens::of(h), IsIconic(h).as_bool())); } } BOOL(1) }
        unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut seen as *mut _ as isize)); }
        let mut known = HashMap::new(); let mut groups: Vec<(Rc<str>, Vec<isize>)> = Vec::new(); let mut front: HashMap<isize, Rc<str>> = HashMap::new(); let (mut looked, mut filled) = (Vec::new(), Vec::new());
        for &(h, screen, away) in &seen {
            if !away && !looked.contains(&screen) { looked.push(screen); if fills(hwnd(h)) { filled.push(screen); } }
            let mut pid = 0; unsafe { GetWindowThreadProcessId(hwnd(h), Some(&mut pid)); }
            let target = match self.known.get(&h) { Some((p, t)) if *p == pid => t.clone(), _ => match owner(hwnd(h), pid) { Some(t) => t.into(), None => continue } }; // whose window it is never changes
            let target = match groups.iter_mut().find(|g| eq(&g.0, &target)) { Some(g) => { g.1.push(h); g.0.clone() } None => { groups.push((target.clone(), vec![h])); target } };
            if !away { front.entry(screen).or_insert_with(|| target.clone()); } known.insert(h, (pid, target));
        }
        let mut new = self.front != front || self.filled != filled; (self.known, self.front, self.filled) = (known, front, filled);
        let before = self.all.len(); self.all.retain(|a| a.pinned || groups.iter().any(|g| eq(&g.0, &a.key))); new |= before != self.all.len();
        let mut at = 0; for pin in self.pins.clone() { match self.all.iter().position(|a| eq(&a.key, &pin)) { Some(i) => at = at.max(i + 1), None => if pin.starts_with("shell:") || Path::new(&pin).exists() { self.all.insert(at, App::new(pin.into(), true)); at += 1; new = true; } } }
        let active = unsafe { GetForegroundWindow() }.0 as isize; groups.reverse();
        for (key, windows) in groups {
            let i = self.all.iter().position(|a| eq(&a.key, &key)).unwrap_or_else(|| { self.all.push(App::new(key, false)); new = true; self.all.len() - 1 });
            let a = &mut self.all[i]; let windows = in_order(&a.windows, &windows); let on = windows.contains(&active); if on != a.active || windows != a.windows { a.windows = windows; a.active = on; new = true; } if on && a.calls { a.calls = false; new = true; }
        }
        let open: Vec<isize> = self.known.keys().copied().collect();
        for a in &mut self.all { if a.running() && !a.windows.iter().any(|w| open.contains(w)) { a.windows.clear(); a.active = false; a.calls = false; new = true; } }
        new
    }

    /// The program whose window lies in front on a screen.
    pub fn front(&self, screen: isize) -> Option<&App> { let key = self.front.get(&screen)?; self.find(key) }
    /// Whether the program in front on a screen fills all of it, such as a film or a game.
    pub fn covered(&self, screen: isize) -> bool { self.filled.contains(&screen) }
    pub fn find(&self, key: &str) -> Option<&App> { self.all.iter().find(|a| eq(&a.key, key)) }
    /// The windows of some processes.
    pub fn windows_of(&self, ids: &[u32]) -> Vec<isize> { self.known.iter().filter(|k| ids.contains(&k.1.0)).map(|k| *k.0).collect() }
    pub fn name(&mut self, key: &str, name: String) { if let Some(a) = self.all.iter_mut().find(|a| eq(&a.key, key)) { a.name = name; } }
    /// A program flashes one of its windows. Gives the program if this is news.
    pub fn flash(&mut self, window: isize) -> Option<Rc<str>> { let a = self.all.iter_mut().find(|a| a.windows.contains(&window))?; if a.active || a.calls { return None; } a.calls = true; Some(a.key.clone()) }

    pub fn toggle_pin(&mut self, key: &str) {
        let Some(i) = self.all.iter().position(|a| eq(&a.key, key)) else { return }; let mut a = self.all.remove(i); a.pinned = !a.pinned;
        if a.pinned { self.pins.push(a.key.to_string()); } else { self.pins.retain(|p| !eq(p, key)); }
        let at = self.all.iter().filter(|a| a.pinned).count(); self.all.insert(at, a); self.save();
    }
    /// One that need not be open.
    pub fn pin(&mut self, key: &str) { match self.find(key) { Some(a) if a.pinned => {} Some(_) => self.toggle_pin(key), None => { self.pins.push(key.into()); self.save(); } } }
    /// Puts a pinned program in another place among the pinned ones. True if it moved.
    pub fn reorder(&mut self, key: &str, to: usize) -> bool {
        let Some(from) = self.all.iter().position(|a| eq(&a.key, key)) else { return false }; let most = self.all.iter().filter(|a| a.pinned).count(); if !self.all[from].pinned || most == 0 { return false; }
        let to = to.min(most - 1); if to == from { return false; } let a = self.all.remove(from); self.all.insert(to, a);
        let mut order: Vec<String> = self.all.iter().filter(|a| a.pinned).map(|a| a.key.to_string()).collect(); order.extend(self.pins.iter().filter(|p| !order.iter().any(|o| eq(o, p))).cloned().collect::<Vec<_>>()); // some are pinned, but not installed at the moment
        self.pins = order; self.save(); true
    }
    fn save(&self) { let _ = theme::write(&self.folder.join("pins.json"), &serde_json::to_string_pretty(&self.pins).unwrap_or_default()); }
}
/// The first time, the dock begins with what is pinned to the Windows taskbar.
fn pinned_in_windows() -> Vec<String> {
    let folder = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"); let mut links: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))).collect(); links.sort(); let mut out: Vec<String> = vec![];
    for l in links { let own = l.file_name().is_some_and(|n| n.to_string_lossy().starts_with("File Explorer")); let t = crate::worker::leads_to(&l).filter(|t| !t.is_empty()).or_else(|| own.then(|| format!("{}\\explorer.exe", std::env::var("windir").unwrap_or_default()))); if let Some(t) = t.filter(|t| Path::new(t).is_file() && !out.iter().any(|o| eq(o, t))) { out.push(t); } } out
}
impl App { fn new(key: Rc<str>, pinned: bool) -> App { let name = Path::new(&*key).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(); App { key, name, windows: vec![], pinned, active: false, calls: false } } }

pub fn text(h: HWND) -> String { let mut b = [0u16; 512]; let n = unsafe { GetWindowTextW(h, &mut b) }; String::from_utf16_lossy(&b[..n.max(0) as usize]) }
pub fn class(h: HWND) -> String { let mut b = [0u16; 256]; let n = unsafe { GetClassNameW(h, &mut b) }; String::from_utf16_lossy(&b[..n.max(0) as usize]) }

/// Whether Windows would show it on its taskbar.
fn is_app(h: HWND) -> bool { unsafe {
    if !IsWindowVisible(h).as_bool() { return false; } let ex = WINDOW_EX_STYLE(GetWindowLongPtrW(h, GWL_EXSTYLE) as u32); let has = |s: WINDOW_EX_STYLE| ex.0 & s.0 != 0;
    if has(WS_EX_TOOLWINDOW) || has(WS_EX_NOACTIVATE) && !has(WS_EX_APPWINDOW) || !has(WS_EX_APPWINDOW) && GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()) { return false; }
    let mut cloaked = 0u32; if DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4).is_ok() && cloaked != 0 { return false; }
    let mut pid = 0; GetWindowThreadProcessId(h, Some(&mut pid)); pid != GetCurrentProcessId() && GetWindowTextLengthW(h) > 0 && !matches!(class(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd")
} }
/// Full screen. A maximised window with a title or a frame is not, even where it may use the whole screen.
fn fills(h: HWND) -> bool { unsafe {
    if IsZoomed(h).as_bool() && GetWindowLongPtrW(h, GWL_STYLE) as u32 & (WS_CAPTION.0 | WS_THICKFRAME.0) != 0 { return false; } let mut r = RECT::default(); if GetWindowRect(h, &mut r).is_err() { return false; }
    use windows::Win32::Graphics::Gdi::*; let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i).as_bool() { return false; }
    let s = i.rcMonitor; r.left <= s.left && r.top <= s.top && r.right >= s.right && r.bottom >= s.bottom
} }

/// Where the program of a process lies.
pub fn path(pid: u32) -> Option<String> { unsafe { let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?; let mut b = [0u16; 1024]; let mut n = 1024; let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok(); let _ = CloseHandle(p); if ok { Some(String::from_utf16_lossy(&b[..n as usize])) } else { None } } }
/// What Windows opens to start the program of a window: its path, or shell:AppsFolder\ and an id.
fn owner(h: HWND, pid: u32) -> Option<String> {
    let mut pid = pid;
    if class(h) == "ApplicationFrameWindow" { // apps from the Store draw inside a window of another program; the real one is within
        unsafe extern "system" fn each(c: HWND, l: LPARAM) -> BOOL { unsafe { let p = &mut *(l.0 as *mut (u32, u32)); let mut pid = 0; GetWindowThreadProcessId(c, Some(&mut pid)); if pid != p.0 { p.1 = pid; return BOOL(0); } } BOOL(1) }
        let mut p = (pid, 0u32); unsafe { let _ = EnumChildWindows(Some(h), Some(each), LPARAM(&mut p as *mut _ as isize)); } if p.1 == 0 { return None; } pid = p.1;
    }
    program(pid)
}
pub fn program(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?; let (mut path, mut id) = ([0u16; 1024], [0u16; 256]); let (mut n, mut m) = (1024, 256);
        let named = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut n).is_ok(); let store = GetApplicationUserModelId(p, &mut m, Some(PWSTR(id.as_mut_ptr()))) == ERROR_SUCCESS; let _ = CloseHandle(p);
        if store && m > 1 { Some(format!("shell:AppsFolder\\{}", String::from_utf16_lossy(&id[..m as usize - 1]))) } else if named { Some(String::from_utf16_lossy(&path[..n as usize])) } else { None }
    }
}

// ---- what can be done with them ----

pub fn show(h: isize) { unsafe { if IsIconic(hwnd(h)).as_bool() { let _ = ShowWindowAsync(hwnd(h), SW_RESTORE); } let _ = SetForegroundWindow(hwnd(h)); } }
pub fn minimise(h: isize) { unsafe { let _ = ShowWindowAsync(hwnd(h), SW_MINIMIZE); } }
pub fn close(h: isize) { unsafe { let _ = PostMessageW(Some(hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0)); } }
pub fn wake(hub: isize) { unsafe { let _ = PostMessageW(Some(hwnd(hub)), DONE, WPARAM(0), LPARAM(0)); } }

#[cfg(test)] mod tests {
    use super::*;
    fn some(names: &[(&str, bool)]) -> Apps { let folder = std::env::temp_dir().join(format!("clearbar-test-{}-{}", std::process::id(), names.len())); std::fs::create_dir_all(&folder).unwrap(); Apps { all: names.iter().map(|(n, p)| App::new((*n).into(), *p)).collect(), pins: names.iter().filter(|n| n.1).map(|n| n.0.to_string()).collect(), folder, ..Default::default() } }
    fn order(a: &Apps) -> Vec<&str> { a.all.iter().map(|a| &*a.key).collect() }
    #[test] fn pinned_ones_change_places_only_among_themselves() { let mut a = some(&[("a", true), ("b", true), ("c", true), ("d", false)]); assert!(a.reorder("a", 9)); assert_eq!(order(&a), ["b", "c", "a", "d"]); assert!(!a.reorder("d", 0)); assert!(!a.reorder("a", 2)); assert_eq!(a.pins, ["b", "c", "a"]); let _ = std::fs::remove_dir_all(&a.folder); }
    #[test] fn windows_stay_in_the_order_they_were_opened() { assert_eq!(in_order(&[], &[30, 10, 20]), [20, 10, 30]); assert_eq!(in_order(&[20, 10, 30], &[10, 30, 20]), [20, 10, 30]); assert_eq!(in_order(&[20, 10, 30], &[5, 30, 20]), [20, 30, 5]); }
    #[test] fn a_pin_goes_behind_the_others() { let mut a = some(&[("a", true), ("b", false), ("c", false), ("x", false), ("y", false)]); a.toggle_pin("c"); assert_eq!(order(&a), ["a", "c", "b", "x", "y"]); a.toggle_pin("A"); assert_eq!(a.pins, ["c"]); assert_eq!(order(&a)[0], "c"); let _ = std::fs::remove_dir_all(&a.folder); }
}
