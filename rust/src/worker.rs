//! What takes a moment, such as icons, names and wallpapers, is done beside everything else, so nothing ever waits for it.

use crate::{apps::wake, find::{by_name, Hit, Kind}, place, glass::{self, Ground}, pix::Pix, screens::Screen};
use std::{path::{Path, PathBuf}, sync::{mpsc::{channel, Sender}, Arc, Mutex}};
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::*, Security::Authentication::Identity::*, Storage::FileSystem::*, System::{Com::*, Registry::*}, UI::{Shell::*, WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY, SW_SHOWNORMAL}}}};

pub const BIN: &str = "shell:RecycleBinFolder";
pub enum Ask { App(String), Icon(String), Small(String, i32), Grounds(Vec<Screen>), Bin }
pub type Job = Box<dyn FnOnce(&mut crate::App) + Send>;
pub enum Done { Do(Job), App { key: String, name: String, icon: Option<Pix> }, Icon { key: String, icon: Option<Pix> }, Grounds(Vec<Ground>), Bin { full: bool }, Small(String, i32, Option<Pix>), Programs(Vec<Hit>), Recent(Vec<Hit>), Who(String, Option<Pix>), Files(i32), Downloads(Vec<(String, String, bool)>) }

#[derive(Clone)] pub struct Worker { ask: Sender<Ask>, done: Arc<Mutex<Vec<Done>>>, hub: isize }
impl Worker {
    pub fn new(hub: isize) -> Worker {
        let (ask, asked) = channel(); let done: Arc<Mutex<Vec<Done>>> = Default::default(); let out = done.clone();
        let _ = std::thread::Builder::new().stack_size(512 * 1024).spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
            while let Ok(a) = asked.recv() {
                let d = match a {
                    Ask::App(key) => Done::App { name: name(&key), icon: icon(&key), key },
                    Ask::Small(key, px) => Done::Small(key.clone(), px, small(&key, px)),
                    Ask::Icon(key) => Done::Icon { icon: icon(&key), key },
                    Ask::Grounds(s) => Done::Grounds(glass::load(&s)),
                    Ask::Bin => { let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() }; Done::Bin { full: unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut i) }.is_ok() && i.i64NumItems > 0 } }
                };
                if let Ok(mut o) = out.lock() { o.push(d); } wake(hub);
            }
        });
        Worker { ask, done, hub }
    }
    pub fn ask(&self, a: Ask) { let _ = self.ask.send(a); }
    pub fn take(&self) -> Vec<Done> { self.done.lock().map(|mut d| std::mem::take(&mut *d)).unwrap_or_default() }
    /// Something that can take long, or ask something, on its own.
    pub fn aside(&self, run: impl FnOnce() -> Option<Done> + Send + 'static) { let (done, hub) = (self.done.clone(), self.hub); let _ = std::thread::Builder::new().stack_size(512 * 1024).spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); } if let Some(d) = run() { if let Ok(mut o) = done.lock() { o.push(d); } wake(hub); } unsafe { CoUninitialize(); } }); }
    /// Something to be done where all is kept, from any thread.
    pub fn say(&self, f: impl FnOnce(&mut crate::App) + Send + 'static) { if let Ok(mut o) = self.done.lock() { o.push(Done::Do(Box::new(f))); } wake(self.hub); }
    /// Asks Windows something that takes a moment, and then does something with the answer.
    pub fn later<G: FnOnce(&mut crate::App) + Send + 'static>(&self, run: impl FnOnce() -> G + Send + 'static) { let w = self.clone(); let _ = std::thread::Builder::new().stack_size(512 * 1024).spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } w.say(run()); unsafe { CoUninitialize(); } }); }
    pub fn open(&self, target: &str) { self.start("", target, ""); }
    pub fn start(&self, verb: &str, target: &str, with: &str) {
        unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); } // what opens may come to the front, also when it takes a while
        let (verb, target, with) = (verb.to_string(), target.to_string(), with.to_string());
        self.aside(move || { if place::from() == place::From::Store && by_explorer(&target, &with, &verb).is_ok() { return None; } let (v, t, p) = (HSTRING::from(verb), HSTRING::from(target), HSTRING::from(with)); unsafe { ShellExecuteW(None, if v.is_empty() { PCWSTR::null() } else { PCWSTR(v.as_ptr()) }, &t, &p, PCWSTR::null(), SW_SHOWNORMAL); } None });
    }
    /// Windows itself asks first.
    pub fn empty_bin(&self) { self.aside(|| { unsafe { let _ = SHEmptyRecycleBinW(None, PCWSTR::null(), 0); } None }); }
    pub fn downloads(&self) { self.aside(|| Some(Done::Downloads(newest(&downloads())))); }
    pub fn reveal(&self, path: &str) { self.start("", "explorer.exe", &format!("/select,\"{path}\"")); }
}

/// Has Explorer start a program, as if it had been opened from the desktop. What a Store app starts itself counts as a part of that app: its
/// settings would land in clearbar's private folder, and be gone when clearbar is removed.
pub fn by_explorer(target: &str, with: &str, verb: &str) -> Result<()> { unsafe {
    use windows::Win32::System::Variant::VARIANT; let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?; let mut w = 0; let desk = all.FindWindowSW(&VARIANT::from(0), &VARIANT::default(), SWC_DESKTOP, &mut w, SWFO_NEEDDISPATCH)?; let browser: IShellBrowser = desk.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
    let view: IDispatch = browser.QueryActiveShellView()?.GetItemObject(SVGIO_BACKGROUND)?; let view: IShellFolderViewDual = view.cast()?; let shell: IShellDispatch2 = view.Application()?.cast()?; let t = |s: &str| VARIANT::from(BSTR::from(s)); shell.ShellExecute(&BSTR::from(target), &t(with), &t(""), &t(verb), &VARIANT::from(SW_SHOWNORMAL.0))
} }
/// A second process that helps for a moment. Windows ends it when we end, however that happens: it would keep its file from being removed or replaced.
pub fn with_us(c: std::process::Child) -> std::process::Child { unsafe {
    use std::os::windows::io::AsRawHandle; use windows::Win32::System::JobObjects::*; static JOB: std::sync::OnceLock<isize> = std::sync::OnceLock::new();
    let job = *JOB.get_or_init(|| { let Ok(j) = CreateJobObjectW(None, PCWSTR::null()) else { return 0 }; let mut l = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default(); l.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE; let _ = SetInformationJobObject(j, JobObjectExtendedLimitInformation, &l as *const _ as *const _, size_of_val(&l) as u32); j.0 as isize });
    if job != 0 { let _ = AssignProcessToJobObject(HANDLE(job as *mut _), HANDLE(c.as_raw_handle())); } c
} }
pub fn downloads() -> PathBuf { unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) }.ok().and_then(|p| { let s = unsafe { p.to_string() }.ok(); unsafe { CoTaskMemFree(Some(p.0 as _)); } s }).map(PathBuf::from).unwrap_or_default() }
/// What came last, the newest first: name, path and whether it is a folder.
fn newest(folder: &Path) -> Vec<(String, String, bool)> {
    use std::os::windows::fs::MetadataExt;
    let mut all: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|e| { let m = e.metadata().ok()?; let n = e.file_name().to_string_lossy().to_string(); let low = n.to_lowercase(); if m.file_attributes() & 6 != 0 || [".tmp", ".crdownload", ".part"].iter().any(|x| low.ends_with(x)) { return None; } Some((m.last_write_time(), n, e.path().to_string_lossy().to_string(), m.is_dir())) }).collect();
    all.sort_by(|a, b| b.0.cmp(&a.0)); all.into_iter().take(9).map(|(_, n, p, d)| (n, p, d)).collect()
}

/// For a list: as large as it will be shown.
fn small(path: &str, px: i32) -> Option<Pix> { let p = if px > 64 { icon(path) } else { load(path, 64) }?; Some(p.resized(px, px)) }

/// All programs that Windows knows, as in its own Start.
pub fn programs() -> Vec<Hit> { unsafe {
    let list = || -> Result<Vec<Hit>> {
        let all: IEnumShellItems = item::<IShellItem>("shell:AppsFolder")?.BindToHandler(None, &BHID_EnumItems)?; let mut out = Vec::new(); let text = |p: PWSTR| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s };
        loop { let mut one = [None]; let mut n = 0; if all.Next(&mut one, Some(&mut n)).is_err() || n == 0 { break; } let Some(i) = &one[0] else { break }; let (Ok(name), Ok(path)) = (i.GetDisplayName(SIGDN_NORMALDISPLAY).map(text), i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).map(text)) else { continue }; if !name.is_empty() && !path.to_lowercase().starts_with("http") { out.push(Hit::new(&name, "App", Kind::App, &format!("shell:AppsFolder\\{path}"))); } }
        Ok(out)
    };
    let mut all = list().unwrap_or_default(); all.sort_by(by_name); all
} }

/// The files used last, from the list Windows keeps, unless it was told not to.
pub fn recent() -> Vec<Hit> {
    if number(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", "Start_TrackDocs") == Some(0) { return vec![]; } use std::os::windows::fs::MetadataExt; let Some(folder) = std::env::var_os("APPDATA") else { return vec![] };
    let mut links: Vec<(u64, PathBuf)> = std::fs::read_dir(PathBuf::from(folder).join("Microsoft\\Windows\\Recent")).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk"))).filter_map(|e| Some((e.metadata().ok()?.last_write_time(), e.path()))).collect(); links.sort_by(|a, b| b.0.cmp(&a.0)); let mut out: Vec<Hit> = Vec::new();
    for (at, link) in links.into_iter().take(40) { let Some(file) = leads_to(&link) else { continue }; if file.len() < 4 || file.starts_with("\\\\") || !Path::new(&file).is_file() || out.iter().any(|h| h.target.eq_ignore_ascii_case(&file)) { continue; } out.push(Hit::new(file.rsplit('\\').next().unwrap_or(""), &crate::status::when(at), Kind::File, &file)); if out.len() == 4 { break; } } // a network may be slow to answer
    out
}
pub fn leads_to(link: &Path) -> Option<String> { unsafe { let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?; l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(link.as_os_str()), STGM_READ).ok()?; let mut b = [0u16; 1024]; l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?; let n = b.iter().position(|&c| c == 0)?; Some(String::from_utf16_lossy(&b[..n])) } }

fn value(root: HKEY, key: &str, name: &str, kind: REG_ROUTINE_FLAGS, room: &mut [u8]) -> Option<usize> { let mut n = room.len() as u32; unsafe { RegGetValueW(root, &HSTRING::from(key), &HSTRING::from(name), kind, None, Some(room.as_mut_ptr() as *mut _), Some(&mut n)) }.ok().ok()?; Some(n as usize) }
pub fn number(root: HKEY, key: &str, name: &str) -> Option<u32> { let mut b = [0u8; 4]; value(root, key, name, RRF_RT_REG_DWORD, &mut b)?; Some(u32::from_le_bytes(b)) }
pub fn bytes(root: HKEY, key: &str, name: &str) -> Option<Vec<u8>> { let mut b = vec![0u8; 256 * 1024]; let n = value(root, key, name, RRF_RT_REG_BINARY, &mut b)?; b.truncate(n); Some(b) }
pub fn words(root: HKEY, key: &str, name: &str) -> Option<String> { let mut b = vec![0u8; 2048]; let n = value(root, key, name, RRF_RT_REG_SZ, &mut b)?; Some(String::from_utf16_lossy(&b[..n].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect::<Vec<_>>())) }

/// The name of the account, and its picture if it has one.
pub fn who() -> (String, Option<Pix>) { unsafe {
    let mut b = [0u16; 256]; let mut n = 256; let name = if GetUserNameExW(NameDisplay, Some(PWSTR(b.as_mut_ptr())), &mut n) != 0 && n > 0 { String::from_utf16_lossy(&b[..n as usize]).trim_end_matches('\0').to_string() } else { std::env::var("USERNAME").unwrap_or_default() };
    let picture = sid().and_then(|s| words(HKEY_LOCAL_MACHINE, &format!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\AccountPicture\\Users\\{s}"), "Image96")).filter(|f| Path::new(f).is_file()).and_then(|f| glass::square(&f, 96)); (name, picture)
} }
fn sid() -> Option<String> { unsafe {
    use windows::Win32::{Security::{Authorization::ConvertSidToStringSidW, *}, System::Threading::*}; let mut t = HANDLE::default(); OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).ok()?; let mut room = [0u64; 32]; let mut n = 0; let ok = GetTokenInformation(t, TokenUser, Some(room.as_mut_ptr() as *mut _), 256, &mut n).is_ok(); let _ = CloseHandle(t); if !ok { return None; }
    let mut s = PWSTR::null(); ConvertSidToStringSidW((*(room.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s).ok()?; let out = s.to_string().ok(); let _ = LocalFree(Some(HLOCAL(s.0 as _))); out
} }

fn item<T: Interface>(path: &str) -> Result<T> { unsafe { SHCreateItemFromParsingName(&HSTRING::from(path), None) } }

/// As Windows shows it, in 144 pixels. A small picture lost in a large one is no use, so then the usual size is taken.
pub fn icon(path: &str) -> Option<Pix> { let big = load(path, 144); match big { Some(b) if filled(&b) => Some(b), other => load(path, 64).or(other) } }
fn filled(p: &Pix) -> bool { let (mut l, mut r, mut t, mut b) = (p.w, -1, p.h, -1); for y in 0..p.h { for x in 0..p.w { if p.px[(y * p.w + x) as usize] >> 24 > 24 { l = l.min(x); r = r.max(x); t = t.min(y); b = b.max(y); } } } (r - l).max(b - t) as f32 > 0.6 * p.w as f32 }
fn load(path: &str, size: i32) -> Option<Pix> { unsafe {
    let h = item::<IShellItemImageFactory>(path).ok()?.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY).ok()?; let mut d = DIBSECTION::default();
    let ok = GetObjectW(h.into(), size_of::<DIBSECTION>() as i32, Some(&mut d as *mut _ as *mut _)) != 0 && !d.dsBm.bmBits.is_null() && d.dsBm.bmBitsPixel == 32; let mut out = None;
    if ok { let (w, tall) = (d.dsBm.bmWidth, d.dsBm.bmHeight.abs()); let mut p = Pix::new(w, tall); let stride = d.dsBm.bmWidthBytes as isize; let base = d.dsBm.bmBits as *const u8;
        for y in 0..tall { let from = if d.dsBmih.biHeight > 0 { tall - 1 - y } else { y }; std::ptr::copy_nonoverlapping(base.offset(from as isize * stride) as *const u32, p.px.as_mut_ptr().add((y * w) as usize), w as usize); } for c in &mut p.px { let a = *c >> 24; *c = (0..3).fold(a << 24, |o, n| o | ((*c >> (n * 8)) & 255).min(a) << (n * 8)); } out = Some(p); } // some are brighter than their own opacity allows
    let _ = DeleteObject(h.into()); out
} }

pub fn name(target: &str) -> String {
    let file = Path::new(target); if file.file_name().is_some_and(|f| f.eq_ignore_ascii_case("explorer.exe")) { return "File Explorer".into(); }
    if !target.starts_with("shell:") { if let Some(d) = description(target) { return d; } }
    let shown = unsafe { item::<IShellItem>(target).and_then(|i| i.GetDisplayName(SIGDN_NORMALDISPLAY)) }.ok().and_then(|p| unsafe { let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s });
    shown.unwrap_or_else(|| file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default())
}
fn description(file: &str) -> Option<String> { detail(file, "FileDescription") }
/// What a program says about itself, such as its version.
pub fn detail(file: &str, what: &str) -> Option<String> { unsafe {
    let f = HSTRING::from(file); let size = GetFileVersionInfoSizeW(&f, None); if size == 0 { return None; } let mut room = vec![0u8; size as usize]; GetFileVersionInfoW(&f, None, size, room.as_mut_ptr() as *mut _).ok()?;
    let ask = |what: &str| { let (mut p, mut n) = (std::ptr::null_mut(), 0u32); if VerQueryValueW(room.as_ptr() as *const _, &HSTRING::from(what), &mut p, &mut n).as_bool() && n > 0 { Some((p as *const u16, n as usize)) } else { None } };
    let mut languages = vec![(0x409u16, 1200u16), (0x409, 1252), (0, 1200)]; if let Some((p, n)) = ask("\\VarFileInfo\\Translation") { if n >= 4 { languages.insert(0, (*p, *p.add(1))); } }
    languages.into_iter().find_map(|(l, c)| { let (p, n) = ask(&format!("\\StringFileInfo\\{l:04x}{c:04x}\\{what}"))?; let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n)).trim_end_matches('\0').trim().to_string(); if s.is_empty() { None } else { Some(s) } })
} }

#[cfg(test)] mod tests {
    use super::*;
    /// As the version from the Store does it: cargo test --release by_way_of -- --ignored
    #[test] #[ignore] fn by_way_of_explorer() { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let f = std::env::temp_dir().join("clearbar-by-explorer.txt"); let _ = std::fs::remove_file(&f); by_explorer("cmd.exe", &format!("/c echo ok> \"{}\"", f.display()), "").unwrap(); let mut there = false; for _ in 0..50 { std::thread::sleep(std::time::Duration::from_millis(100)); there = f.exists(); if there { break; } } let _ = std::fs::remove_file(&f); assert!(there); }
}
