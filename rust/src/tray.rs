//! The icons that programs in the background put into the tray. Off unless switched on.
//!
//! Programs send their icons to the window with the class name of the taskbar. While this is on, a hidden window of ours stands before it:
//! it passes every message on to Windows unchanged and gives back Windows' answer, and only then looks at it. So Windows' own tray stays
//! complete, and carries on by itself when clearbar ends, however that happens. Microsoft has not documented these messages. The window has
//! its own thread, so that a busy clearbar holds nobody up, and a second, small process ends clearbar should that thread ever stop answering.

use crate::{apps::{class, hwnd}, pix::Pix, studio::Memory, worker::{self, Worker}};
use serde_json::Value;
use std::{cell::RefCell, collections::HashMap, path::{Path, PathBuf}, rc::Rc, sync::{atomic::{AtomicIsize, AtomicU64, Ordering::SeqCst}, Mutex}, time::Duration};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Gdi::*, Imaging::*}, System::{Com::*, DataExchange::COPYDATASTRUCT, Diagnostics::ToolHelp::*, LibraryLoader::GetModuleHandleW, Registry::*, RemoteDesktop::ProcessIdToSessionId, SystemInformation::GetTickCount64, Threading::*}, UI::{Shell::*, WindowsAndMessaging::*}}};

const MARK: PCWSTR = w!("clearbar"); const TASKBAR: PCWSTR = w!("Shell_TrayWnd");
static WINDOW: AtomicIsize = AtomicIsize::new(0); static ASKED: AtomicU64 = AtomicU64::new(0);
#[derive(Clone, Copy)] struct Spot { window: u32, id: u32, guid: GUID, at: RECT, time: u64 }
static SPOT: Mutex<Option<Spot>> = Mutex::new(None);
thread_local! { static OUT: RefCell<Option<Worker>> = const { RefCell::new(None) }; static CHILD: std::cell::Cell<isize> = const { std::cell::Cell::new(0) }; }

fn now() -> u64 { unsafe { GetTickCount64() } }
/// Whether we have just asked all programs for their icons. That message looks as if Explorer had begun anew.
pub fn asked_lately() -> bool { let a = ASKED.load(SeqCst); a != 0 && now() - a < 3000 }

/// The windows of the taskbar's class: Windows' own, or with `mark` our stand-in.
pub fn find(mark: bool, of: Option<u32>) -> HWND { unsafe { let mut w = None; while let Ok(h) = FindWindowExW(None, w, TASKBAR, PCWSTR::null()) { if h.is_invalid() { break; } w = Some(h); let mut pid = 0; GetWindowThreadProcessId(h, Some(&mut pid)); if GetPropW(h, MARK).is_invalid() != mark && of.is_none_or(|p| p == pid) { return h; } } HWND::default() } }
pub fn real() -> HWND { find(false, None) }

// ---- the window, on its own thread ----

pub fn start(worker: Worker, hub: HWND) -> bool {
    if WINDOW.load(SeqCst) != 0 { return true; } if !crate::guard::ready(hub) { return false; } let (say, heard) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().name("tray".into()).stack_size(512 * 1024).spawn(move || unsafe {
        OUT.with(|o| *o.borrow_mut() = Some(worker)); let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL); let Ok(own) = GetModuleHandleW(None) else { return };
        for name in [TASKBAR, w!("TrayNotifyWnd")] { RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(hear), hInstance: own.into(), lpszClassName: name, ..Default::default() }); }
        let Ok(w) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, TASKBAR, w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(own.into()), None) else { let _ = say.send(false); return }; WINDOW.store(w.0 as isize, SeqCst); let _ = SetPropW(w, MARK, Some(HANDLE(1 as *mut _)));
        if let Ok(c) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("TrayNotifyWnd"), w!(""), WS_CHILD, 0, 0, 0, 0, Some(w), None, Some(own.into()), None) { CHILD.with(|n| n.set(c.0 as isize)); } // some programs look for it
        let _ = ChangeWindowMessageFilterEx(w, WM_COPYDATA, MSGFLT_ALLOW, None); lead(); SetTimer(Some(w), 1, 300, None); ASKED.store(now(), SeqCst); let _ = say.send(true); // programs with fewer rights have icons too
        let _ = SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0)); // asks every program to send its icon again
        let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).0 > 0 { DispatchMessageW(&m); } WINDOW.store(0, SeqCst);
    }); heard.recv_timeout(Duration::from_secs(3)).unwrap_or(false)
}
pub fn stop() { let w = WINDOW.load(SeqCst); if w == 0 { return; } unsafe { let _ = PostMessageW(Some(hwnd(w)), WM_CLOSE, WPARAM(0), LPARAM(0)); } for _ in 0..75 { if WINDOW.load(SeqCst) == 0 { break; } std::thread::sleep(Duration::from_millis(20)); } }

/// Programs find the frontmost window of this class, so ours has to be before the real one, and in the same place.
fn lead() { unsafe {
    let (own, real) = (hwnd(WINDOW.load(SeqCst)), real()); let (mut r, mut n) = (RECT::default(), RECT::default()); let _ = GetWindowRect(real, &mut r); let _ = GetWindowRect(own, &mut n);
    if FindWindowW(TASKBAR, PCWSTR::null()).is_ok_and(|f| f == own) && (real.is_invalid() || r == n) { return; } let (w, h) = (r.right - r.left, r.bottom - r.top);
    let _ = SetWindowPos(own, Some(HWND_TOPMOST), r.left, r.top, w, h, SWP_NOACTIVATE); let _ = SetWindowPos(hwnd(CHILD.with(|c| c.get())), None, (w - 300).max(0), 0, 300, h, SWP_NOACTIVATE | SWP_NOZORDER);
} }
unsafe extern "system" fn hear(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    if h.0 as isize == WINDOW.load(SeqCst) { match m {
        WM_TIMER => { lead(); return LRESULT(0); } WM_CLOSE => { let _ = DestroyWindow(h); PostQuitMessage(0); return LRESULT(0); }
        WM_COPYDATA if l.0 != 0 => return LRESULT(on_data(w, l)), WM_COMMAND | WM_SYSCOMMAND | 0x400..0xC000 => return LRESULT(pass_on(m, w, l)), _ => {}
    } }
    DefWindowProcW(h, m, w, l)
} }
fn pass_on(m: u32, w: WPARAM, l: LPARAM) -> isize { let mut r = 0; let to = real(); if to.is_invalid() { return 0; } unsafe { if SendMessageTimeoutW(to, m, w, l, SMTO_ABORTIFHUNG, 3000, Some(&mut r)).0 != 0 { r as isize } else { 0 } } }

fn on_data(w: WPARAM, l: LPARAM) -> isize { unsafe {
    let d = *(l.0 as *const COPYDATASTRUCT); let (n, p) = (d.cbData as usize, d.lpData as *const u8); if p.is_null() { return pass_on(WM_COPYDATA, w, l); } let data = std::slice::from_raw_parts(p, n);
    if d.dwData == 3 && n >= 40 { if let Some(a) = place(data) { return a; } } let mut from = 0; GetWindowThreadProcessId(HWND(w.0 as *mut _), Some(&mut from)); if d.dwData == 0 && n >= 60 && from == GetCurrentProcessId() { return own_space(&d, data, w); }
    let mut answer = pass_on(WM_COPYDATA, w, l); if d.dwData != 1 || n < 32 || u32_at(data, 0) != 0x3475_3423 { return answer; } let what = u32_at(data, 4);
    if what == 0 && answer == 0 { let mut copy = data.to_vec(); copy[4..8].copy_from_slice(&1u32.to_le_bytes()); let again = COPYDATASTRUCT { lpData: copy.as_mut_ptr() as *mut _, ..d }; answer = pass_on(WM_COPYDATA, w, LPARAM(&again as *const _ as isize)); } // Windows has this icon already, as we asked for all of them again. It takes the news as a change instead
    if let Some(news) = read(&data[8..], what, answer != 0) { let picture = news.icon.and_then(|i| picture_of(HICON(i as usize as *mut _))); let program = file_of(news.window); OUT.with(|o| if let Some(o) = &*o.borrow() { o.say(move |a| a.tray_news(news, picture, program)); }); } answer
} }
fn u32_at(b: &[u8], at: usize) -> u32 { b.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) }
fn guid_at(b: &[u8], at: usize) -> GUID { b.get(at..at + 16).map_or(GUID::zeroed(), |b| { let d = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]); let mut e = [0; 8]; e.copy_from_slice(&b[8..16]); GUID::from_values(u32_at(b, 0), d(4), d(6), e) }) }

/// The bar's own wish for space at the edge of the screen. It comes with memory that Windows shares with the receiver. As that is
/// ourselves here, it is a plain address that Explorer can't read. So it gets shared once more, with Explorer.
fn own_space(d: &COPYDATASTRUCT, data: &[u8], w: WPARAM) -> isize { unsafe {
    const SIZE: u32 = 40; const SHARED: usize = 48; const OWNER: usize = 56; let mut explorer = 0; if GetWindowThreadProcessId(real(), Some(&mut explorer)) == 0 { return 0; } let mut copy = data.to_vec();
    let send = |copy: &mut Vec<u8>| { let again = COPYDATASTRUCT { lpData: copy.as_mut_ptr() as *mut _, ..*d }; pass_on(WM_COPYDATA, w, LPARAM(&again as *const _ as isize)) }; let mut eight = [0; 8]; eight.copy_from_slice(&copy[SHARED..SHARED + 8]); let handle = usize::from_le_bytes(eight);
    let mine = if handle == 0 { std::ptr::null_mut() } else { SHLockShared(HANDLE(handle as *mut _), u32_at(&copy, OWNER)) }; if mine.is_null() { return send(&mut copy); }
    let theirs = SHAllocShared(Some(mine), SIZE, explorer); let mut answer = 0; if !theirs.0.is_null() {
        copy[SHARED..SHARED + 8].copy_from_slice(&(theirs.0 as usize).to_le_bytes()); copy[OWNER..OWNER + 4].copy_from_slice(&explorer.to_le_bytes()); answer = send(&mut copy);
        let back = SHLockShared(theirs, explorer); if !back.is_null() { std::ptr::copy_nonoverlapping(back as *const u8, mine as *mut u8, SIZE as usize); let _ = SHUnlockShared(back); } let _ = SHFreeShared(theirs, explorer);
    } let _ = SHUnlockShared(mine); answer
} }

/// What a program says about its icon.
#[derive(Clone, Debug, PartialEq)] pub struct News { pub key: String, pub what: u32, pub window: u32, pub id: u32, pub guid: GUID, pub callback: Option<u32>, pub tip: Option<String>, pub hidden: Option<bool>, pub icon: Option<u32>, pub version: i32 }
fn windows_own(g: &GUID) -> bool { g.data1 >> 4 == 0x0782_0AE7 } // network, sound and battery of Windows. The line shows these itself
fn key(window: u32, id: u32, guid: &GUID) -> String { if *guid != GUID::zeroed() { format!("{guid:?}").to_lowercase() } else { format!("{window}/{id}") } }
/// The layout is that of 32-bit programs, whatever the program is.
fn read(p: &[u8], what: u32, accepted: bool) -> Option<News> {
    let flags = u32_at(p, 12); let has = |f: u32| flags & f != 0; let guid = if has(0x20) && p.len() >= 952 { guid_at(p, 936) } else { GUID::zeroed() }; if windows_own(&guid) || !matches!(what, 0 | 1 | 2 | 4) || what == 1 && !accepted { return None; } let (window, id) = (u32_at(p, 4), u32_at(p, 8));
    let tip = if has(4) && p.len() >= 280 { Some(p[24..280].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect::<Vec<_>>()) } else { None };
    Some(News { key: key(window, id, &guid), what, window, id, guid, callback: if has(1) { Some(u32_at(p, 16)) } else { None }, tip: tip.map(|t| String::from_utf16_lossy(&t)), hidden: if has(8) && u32_at(p, 284) & 1 != 0 { Some(u32_at(p, 280) & 1 != 0) } else { None }, icon: if has(2) && u32_at(p, 20) != 0 { Some(u32_at(p, 20)) } else { None }, version: u32_at(p, 800) as i32 })
}

/// Remembers where an icon is, for programs that ask, to open their window beside it.
fn place(p: &[u8]) -> Option<isize> { let s = (*SPOT.lock().ok()?)?; if now() - s.time > 3000 { return None; } let guid = guid_at(p, 24); if if guid != GUID::zeroed() { guid != s.guid } else { (u32_at(p, 16), u32_at(p, 20)) != (s.window, s.id) } { return None; } match u32_at(p, 4) { 1 => Some(pair(s.at.left, s.at.top)), 2 => Some(pair(s.at.right - s.at.left, s.at.bottom - s.at.top)), _ => None } }
fn pair(low: i32, high: i32) -> isize { (high << 16 | low & 0xFFFF) as isize }

// ---- pictures ----

fn picture_of(icon: HICON) -> Option<Pix> { unsafe {
    let mut i = ICONINFO::default(); GetIconInfo(icon, &mut i).ok()?; let mut b = BITMAP::default(); let from = if i.hbmColor.is_invalid() { i.hbmMask } else { i.hbmColor }; GetObjectW(from.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut _)); let (w, h) = (b.bmWidth, if i.hbmColor.is_invalid() { b.bmHeight / 2 } else { b.bmHeight });
    let _ = DeleteObject(i.hbmMask.into()); if !i.hbmColor.is_invalid() { let _ = DeleteObject(i.hbmColor.into()); } if !(1..=512).contains(&w) || !(1..=512).contains(&h) { return None; }
    let draw = |back: u32| -> Option<Vec<u32>> { let mut m = Memory::new(w, h).ok()?; m.px().fill(back); DrawIconEx(m.dc, 0, 0, icon, w, h, 0, None, DI_NORMAL).ok()?; let _ = GdiFlush(); Some(m.px().to_vec()) };
    let (dark, bright) = (draw(0)?, draw(0x00FF_FFFF)?); let mut out = Pix::new(w, h); for ((o, d), l) in out.px.iter_mut().zip(dark).zip(bright) { let a = 255 - ((l & 255) as i32 - (d & 255) as i32).clamp(0, 255) as u32; *o = a << 24 | (0..3).fold(0, |c, n| c | (d >> (n * 8) & 255).min(a) << (n * 8)); } Some(lighten(out)) // how much of the ground shows through tells how solid each point is
} }
/// Some programs send a black drawing, meant for a light taskbar. On dark glass it has to be white.
fn lighten(mut p: Pix) -> Pix {
    let bright = |c: u32| { let a = c >> 24; (0..3).map(|n| (c >> (n * 8) & 255) * 255 / a.max(1)).max().unwrap_or(0) }; let solid: Vec<u32> = p.px.iter().copied().filter(|c| c >> 24 > 100).collect(); let dark = solid.iter().filter(|&&c| bright(c) < 70).count();
    if solid.is_empty() || (dark as f32) < solid.len() as f32 * 0.95 { return p; } for c in &mut p.px { let a = *c >> 24; *c = a << 24 | (0..3).fold(0, |o, n| o | (a - (*c >> (n * 8) & 255).min(a)) << (n * 8)); } p
}
fn png(bytes: &[u8]) -> Option<Pix> { unsafe {
    let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?; let s = f.CreateStream().ok()?; s.InitializeFromMemory(bytes).ok()?; let frame = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
    let c = f.CreateFormatConverter().ok()?; c.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?; let (mut w, mut h) = (0, 0); c.GetSize(&mut w, &mut h).ok()?; if !(1..=512).contains(&w) || !(1..=512).contains(&h) { return None; }
    let mut b = vec![0u8; (w * h * 4) as usize]; c.CopyPixels(std::ptr::null(), w * 4, &mut b).ok()?; Some(lighten(Pix { w: w as i32, h: h as i32, px: b.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect() }))
} }

// ---- programs ----

pub fn processes() -> Vec<(u32, String)> { unsafe { let mut out = Vec::new(); let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out }; let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() }; let mut more = Process32FirstW(s, &mut e).is_ok(); while more { let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(0); out.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..n]))); more = Process32NextW(s, &mut e).is_ok(); } let _ = CloseHandle(s); out } }
/// Windows does not tell the path of protected programs, such as NVIDIA's. Their name it does tell.
fn file_of(window: u32) -> (u32, String) { let mut pid = 0; unsafe { GetWindowThreadProcessId(hwnd(window as i32 as isize), Some(&mut pid)); } if pid == 0 { return (0, String::new()); } (pid, crate::apps::path(pid).unwrap_or_else(|| processes().into_iter().find(|p| p.0 == pid).map_or(String::new(), |p| p.1))) }
fn file(path: &str) -> String { path.rsplit('\\').next().unwrap_or("").to_lowercase() }

const KEPT: &str = "Control Panel\\NotifyIconSettings";
fn kept() -> Vec<String> { unsafe { let mut k = HKEY::default(); let mut out = Vec::new(); if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(KEPT), None, KEY_READ, &mut k).is_err() { return out; } loop { let mut b = [0u16; 256]; let mut n = 256; if RegEnumKeyExW(k, out.len() as u32, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() { break; } out.push(format!("{KEPT}\\{}", String::from_utf16_lossy(&b[..n as usize]))); } let _ = RegCloseKey(k); out } }
/// Which icons Windows' own settings show beside the clock. Only read.
fn choices() -> Vec<(String, u32, bool)> { kept().iter().filter_map(|k| Some((file(&worker::words(HKEY_CURRENT_USER, k, "ExecutablePath")?), worker::number(HKEY_CURRENT_USER, k, "UID").unwrap_or(u32::MAX), worker::number(HKEY_CURRENT_USER, k, "IsPromoted") == Some(1)))).collect() }

pub struct Found { window: u32, process: u32, id: u32, guid: GUID, program: String, tip: String, image: Pix }
/// Finds the icons of programs that do not send them again when asked. Windows keeps a picture and a name of every tray icon it has seen.
/// Whether one is there at this moment, and which window it belongs to, Windows tells when asked for its place. This only reads.
pub fn seek(have: Vec<(String, u32, GUID)>) -> Vec<Found> { unsafe {
    let all = processes(); let session = |p: u32| { let mut s = 0; let _ = ProcessIdToSessionId(p, &mut s); s }; let own = session(GetCurrentProcessId()); let mut out = Vec::new();
    for k in kept() {
        let Some(program) = worker::words(HKEY_CURRENT_USER, &k, "ExecutablePath") else { continue }; let guid = worker::words(HKEY_CURRENT_USER, &k, "IconGuid").and_then(|g| guid_from(&g)).unwrap_or(GUID::zeroed()); let id = worker::number(HKEY_CURRENT_USER, &k, "UID"); let whole = guid != GUID::zeroed(); if id.is_none() && !whole || windows_own(&guid) { continue; } let (id, name) = (id.unwrap_or(0), file(&program));
        if have.iter().any(|h| h.0 == name && if whole { h.2 == guid } else { h.1 == id }) { continue; } let mut picture = None;
        for (pid, _) in all.iter().filter(|p| p.1.to_lowercase() == name && session(p.0) == own) { let Some(w) = owner(*pid, id, guid) else { continue }; if picture.is_none() { picture = worker::bytes(HKEY_CURRENT_USER, &k, "IconSnapshot").and_then(|b| png(&b)); } let Some(image) = picture.take() else { break };
            out.push(Found { window: w.0 as usize as u32, process: *pid, id, guid, program: program.clone(), tip: worker::words(HKEY_CURRENT_USER, &k, "InitialTooltip").unwrap_or_default(), image }); break; }
    } out
} }
fn guid_from(t: &str) -> Option<GUID> { let h: String = t.chars().filter(|c| c.is_ascii_hexdigit()).collect(); if h.len() != 32 { return None; } u128::from_str_radix(&h, 16).ok().map(GUID::from_u128) }
fn owner(pid: u32, id: u32, guid: GUID) -> Option<HWND> { unsafe {
    for parent in [None, Some(HWND_MESSAGE)] { let mut w = None; while let Ok(h) = FindWindowExW(parent, w, PCWSTR::null(), PCWSTR::null()) { if h.is_invalid() { break; } w = Some(h); let mut of = 0; GetWindowThreadProcessId(h, Some(&mut of)); if of != pid || matches!(class(h).as_str(), "IME" | "MSCTFIME UI") { continue; } // ordinary windows, then those that only take messages
        if Shell_NotifyIconGetRect(&NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: h, uID: id, guidItem: guid }).is_ok() { return Some(h); } } } None
} }

// ---- what the line and the panel show ----

pub struct Icon { pub key: String, window: u32, id: u32, callback: u32, process: u32, guid: GUID, version: i32, hidden: bool, pub promoted: bool, program: String, pub tip: String, pub image: Option<Rc<Pix>>, pub stamp: u64 }
impl Icon {
    /// For the settings and for tray.json.
    pub fn name(&self) -> String { format!("{} {}", file(&self.program), if self.guid != GUID::zeroed() { format!("{:?}", self.guid).to_lowercase() } else { self.id.to_string() }) }
    pub fn update(&self) -> bool { file(&self.program) == "monotificationux.exe" }
    pub fn label(&self) -> String { let t = self.tip.lines().next().unwrap_or("").trim(); if !t.is_empty() { t.into() } else if self.update() { "Windows Update".into() } else { Path::new(&self.program).file_stem().map_or(String::new(), |s| s.to_string_lossy().to_string()) } }
    /// Until we have heard how a program wants its clicks, there is nothing to send.
    pub fn silent(&self) -> bool { self.callback == 0 }
    pub fn mark(&self, at: RECT) { if let Ok(mut s) = SPOT.lock() { *s = Some(Spot { window: self.window, id: self.id, guid: self.guid, at, time: now() }); } }
    fn send(&self, all: &[u32]) { unsafe {
        let w = hwnd(self.window as i32 as isize); if self.callback == 0 || !IsWindow(Some(w)).as_bool() { return; } let _ = AllowSetForegroundWindow(self.process); let mut c = POINT::default(); let _ = GetCursorPos(&mut c); // so that its menu or window can come to the front
        for &m in all { let _ = if self.version >= 4 { PostMessageW(Some(w), self.callback, WPARAM(pair(c.x, c.y) as u32 as usize), LPARAM(pair(m as i32, self.id as i32))) } else { PostMessageW(Some(w), self.callback, WPARAM(self.id as usize), LPARAM(m as isize)) }; }
    } }
    // From version 3 on, programs also get the meaning of the click: chosen (0x400), menu wanted (0x7B).
    pub fn left(&self, twice: bool) { self.send(if twice { &[0x203, 0x202] } else if self.version >= 3 { &[0x201, 0x202, 0x400] } else { &[0x201, 0x202] }); }
    pub fn right(&self) { self.send(if self.version >= 3 { &[0x204, 0x205, 0x7B] } else { &[0x204, 0x205] }); }
    pub fn middle(&self) { self.send(&[0x207, 0x208]); }
    pub fn over(&self) { self.send(&[0x200]); }
}

#[derive(Default)] pub struct Tray { pub on: bool, pub all: Vec<Icon>, pub on_bar: Vec<String>, pub in_panel: Vec<String>, ways: HashMap<String, (u32, i32)>, folder: PathBuf, stamp: u64, pub last: Option<(String, u64)> }
impl Tray {
    pub fn load(folder: &Path) -> Tray { let ways = std::fs::read_to_string(folder.join("tray.json")).ok().and_then(|s| serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')).ok()).and_then(|v| Some(v.as_object()?.iter().map(|(k, v)| (k.clone(), (v["Callback"].as_u64().unwrap_or(0) as u32, v["Version"].as_i64().unwrap_or(0) as i32))).collect())).unwrap_or_default(); Tray { ways, folder: folder.into(), ..Default::default() } }
    pub fn find(&self, key: &str) -> Option<&Icon> { self.all.iter().find(|i| i.key == key) }
    /// Which message a program wants for clicks is only said when it sends its icon. It is the same every time, so it is kept.
    fn learn(&mut self, at: usize) {
        let i = &self.all[at]; if i.callback == 0 || i.callback >= 0xC000 || i.program.is_empty() { return; } let (n, way) = (i.name(), (i.callback, i.version)); if self.ways.get(&n) == Some(&way) { return; } self.ways.insert(n, way); // from 0xC000 on, Windows hands the numbers out anew each time
        let all: serde_json::Map<String, Value> = self.ways.iter().map(|(k, w)| (k.clone(), serde_json::json!({ "Callback": w.0, "Version": w.1 }))).collect(); let _ = crate::theme::write(&self.folder.join("tray.json"), &serde_json::to_string_pretty(&all).unwrap_or_default());
    }
    /// True if there is something new to show.
    pub fn news(&mut self, n: News, image: Option<Pix>, (process, program): (u32, String)) -> bool {
        if !self.on { return false; } let at = self.all.iter().position(|i| i.key == n.key);
        match (n.what, at) {
            (2, Some(i)) => { self.all.remove(i); return true; } (4, Some(i)) => { self.all[i].version = n.version; self.learn(i); return false; } (2 | 4, None) => return false, (_, None) if n.window == 0 => return false, // a change to an icon we were never told about
            (_, None) => self.all.push(Icon { key: n.key.clone(), window: 0, id: n.id, callback: 0, process, guid: n.guid, version: 0, hidden: false, promoted: false, program, tip: String::new(), image: None, stamp: 0 }), (0, Some(i)) => self.all[i].version = 0, _ => {}
        }
        let at = at.unwrap_or(self.all.len() - 1); self.stamp += 1; let i = &mut self.all[at]; if n.window != 0 { (i.window, i.id, i.process) = (n.window, n.id, process); } // with an id of its own, an icon can be changed without naming the window
        if let Some(c) = n.callback { i.callback = c; } if let Some(t) = n.tip { i.tip = t; } if let Some(h) = n.hidden { i.hidden = h; } if let Some(p) = image { i.image = Some(Rc::new(p)); i.stamp = self.stamp; } self.learn(at); true
    }
    pub fn have(&self) -> Vec<(String, u32, GUID)> { self.all.iter().map(|i| (file(&i.program), i.id, i.guid)).collect() }
    pub fn add(&mut self, found: Vec<Found>) { for f in found { let key = key(f.window, f.id, &f.guid); if self.find(&key).is_some() { continue; } self.stamp += 1; let mut i = Icon { key, window: f.window, id: f.id, callback: 0, process: f.process, guid: f.guid, version: 0, hidden: false, promoted: false, program: f.program, tip: f.tip, image: Some(Rc::new(f.image)), stamp: self.stamp }; if let Some(w) = self.ways.get(&i.name()) { (i.callback, i.version) = *w; } self.all.push(i); } }
    /// Icons whose program is gone.
    pub fn sweep(&mut self) -> bool { let n = self.all.len(); self.all.retain(|i| unsafe { IsWindow(Some(hwnd(i.window as i32 as isize))) }.as_bool()); n != self.all.len() }
    /// Which icons go where. What was chosen here counts more than the choice in Windows' settings.
    pub fn arrange(&mut self, own: &Value) -> bool { self.sort(own, &choices()) }
    fn sort(&mut self, own: &Value, theirs: &[(String, u32, bool)]) -> bool {
        for i in &mut self.all { let f = file(&i.program); let of: Vec<_> = theirs.iter().filter(|c| c.0 == f).collect(); i.promoted = own[i.name()].as_bool().unwrap_or_else(|| of.iter().find(|c| c.1 == i.id).map_or(of.iter().any(|c| c.2), |c| c.2)); }
        let (mut bar, mut panel) = (vec![], vec![]); for i in self.all.iter().filter(|i| !i.hidden && i.image.is_some()) { if i.promoted && bar.len() < 6 { bar.push(i.key.clone()); } else { panel.push(i.key.clone()); } } let new = bar != self.on_bar || panel != self.in_panel; (self.on_bar, self.in_panel) = (bar, panel); new
    }
}

#[cfg(test)] mod tests {
    use super::*;
    fn message(flags: u32, guid: Option<u128>) -> Vec<u8> { let mut p = vec![0u8; 956]; let mut put = |at: usize, v: u32| p[at..at + 4].copy_from_slice(&v.to_le_bytes()); put(4, 77); put(8, 5); put(12, flags); put(16, 0x8001); put(20, 0x1234); put(280, 1); put(284, 1); put(800, 4); for (i, c) in "Mail\n3 new".encode_utf16().enumerate() { p[24 + i * 2..26 + i * 2].copy_from_slice(&c.to_le_bytes()); } if let Some(g) = guid { let g = GUID::from_u128(g); p[936..940].copy_from_slice(&g.data1.to_le_bytes()); p[940..942].copy_from_slice(&g.data2.to_le_bytes()); p[942..944].copy_from_slice(&g.data3.to_le_bytes()); p[944..952].copy_from_slice(&g.data4); } p }
    const G: u128 = 0x11223344_5566_7788_99aa_bbccddeeff00;
    #[test] fn what_programs_send_is_understood() { let n = read(&message(0xF, None), 0, true).unwrap(); assert_eq!((n.key.as_str(), n.callback, n.tip.as_deref(), n.hidden, n.icon), ("77/5", Some(0x8001), Some("Mail\n3 new"), Some(true), Some(0x1234))); let n = read(&message(0x21, Some(G)), 1, true).unwrap(); assert_eq!((n.key.as_str(), n.tip, n.icon), ("11223344-5566-7788-99aa-bbccddeeff00", None, None)); }
    #[test] fn odd_messages_do_no_harm() { assert!(read(&message(1, None), 1, false).is_none()); assert!(read(&message(1, None), 9, true).is_none()); assert!(read(&message(0x20, Some(0x7820ae73_23e3_4229_82c1_e41cb67d5b9c)), 0, true).is_none()); for n in [24, 100, 279, 300, 951] { assert!(read(&message(0x3F, Some(G))[..n], 0, true).is_some()); } }
    fn some() -> Tray { let mut t = Tray { on: true, folder: std::env::temp_dir().join("none such"), ..Default::default() }; for (n, f) in [(1, "a.exe"), (2, "b.exe"), (3, "c.exe")] { let news = News { key: format!("{n}/1"), what: 0, window: n, id: 1, guid: GUID::zeroed(), callback: Some(0x500), tip: Some(format!("Tip {n}")), hidden: None, icon: None, version: 0 }; assert!(t.news(news, Some(Pix::new(2, 2)), (9, format!("C:\\{f}")))); } t }
    #[test] fn what_was_chosen_here_counts_more() { let mut t = some(); let theirs = [("a.exe".to_string(), 1, true), ("b.exe".to_string(), 7, true), ("c.exe".to_string(), 1, true)]; assert!(t.sort(&serde_json::json!({ "c.exe 1": false }), &theirs)); assert_eq!((t.on_bar.clone(), t.in_panel.clone()), (vec!["1/1".to_string(), "2/1".into()], vec!["3/1".to_string()])); assert!(!t.sort(&serde_json::json!({ "c.exe 1": false }), &theirs)); }
    #[test] fn an_icon_can_change_and_go() { let mut t = some(); let n = |what, tip: Option<&str>| News { key: "2/1".into(), what, window: 2, id: 1, guid: GUID::zeroed(), callback: None, tip: tip.map(String::from), hidden: None, icon: None, version: 4 }; assert!(!t.news(n(4, None), None, (9, String::new()))); assert_eq!(t.find("2/1").unwrap().version, 4); assert!(t.news(n(1, Some("New")), None, (9, String::new()))); let i = t.find("2/1").unwrap(); assert_eq!((i.label(), i.callback, i.version), ("New".into(), 0x500, 4)); t.news(n(2, None), None, (0, String::new())); assert!(t.find("2/1").is_none()); assert!(!t.news(News { window: 0, ..n(1, None) }, None, (0, String::new()))); }
    #[test] fn black_drawings_turn_white() { let p = lighten(Pix { w: 2, h: 1, px: vec![0xFF00_0000, 0] }); assert_eq!(p.px, [0xFFFF_FFFF, 0]); let p = lighten(Pix { w: 2, h: 1, px: vec![0xFF00_00FF, 0xFF00_0000] }); assert_eq!(p.px[1], 0xFF00_0000); }
    #[test] fn ids_from_the_registry() { assert_eq!(guid_from("{11223344-5566-7788-99AA-BBCCDDEEFF00}"), Some(GUID::from_u128(G))); assert_eq!(guid_from("x"), None); }
}
