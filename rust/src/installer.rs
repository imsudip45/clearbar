//! clearbar-setup.exe is clearbar itself. Started under that name, it copies itself to the user's own programs folder, and adds a line to
//! the Start menu and one to Windows' list of installed apps. No administrator rights, and nothing outside the user's own part of Windows.

use crate::{glass, panel::{Area, Hit, Layer, Panel, Parts, Place}, place, quick::{toggle, HOVER, INK}, screens, startup, studio::{Fill, Pen, Studio, Style, BIG, QUIET, TILE}, theme::{Look, Settings}, tray, updates, win::{self, Button, Event}, worker};
use std::{io, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, Graphics::Dwm::DwmFlush, System::{Com::*, Registry::*, RemoteDesktop::ProcessIdToSessionId, Threading::*}, UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}}};

/// Where everything goes.
struct Spot { home: PathBuf, data: PathBuf, link: PathBuf, key: String }
impl Spot {
    fn real() -> Spot { Spot { home: place::home(), data: place::data(), link: place::known(&FOLDERID_Programs).join("clearbar.lnk"), key: "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\clearbar".into() } }
    fn exe(&self) -> PathBuf { self.home.join("clearbar.exe") } fn old(&self) -> PathBuf { self.home.join("clearbar.old.exe") }
}
const UP: PCWSTR = w!("Local\\clearbar-up"); const QUIT: PCWSTR = w!("Local\\clearbar-quit"); const QUIETLY: u32 = 0x0800_0000;
const OWN_FILES: [&str; 7] = ["settings.json", "pins.json", "tray.json", "packs.json", "files.list", "files.list.new", "clearbar.log"];

pub fn is_setup(args: &[String]) -> bool { args.iter().any(|a| a == "--install") || std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase())).is_some_and(|n| n.starts_with("clearbar-setup")) }
pub fn note(folder: &Path, what: &str) { use io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(folder.join("clearbar.log")) { let _ = writeln!(f, "{what}"); } }

// ---- installing ----

/// Gives whether clearbar was not here before. `before`: the folder of a clearbar that ran from elsewhere, whose look and pins are kept.
fn put(s: &Spot, from: &Path, before: Option<&Path>) -> io::Result<bool> {
    std::fs::create_dir_all(&s.data)?; std::fs::create_dir_all(&s.home)?; let known = s.data.join("settings.json").exists(); let again = s.exe().exists();
    if let (false, Some(b)) = (known, before) { for f in ["settings.json", "pins.json", "tray.json"] { if b.join(f).exists() { std::fs::copy(b.join(f), s.data.join(f))?; } } }
    let fresh = s.home.join("clearbar.exe.new"); std::fs::copy(from, &fresh)?; std::fs::rename(&fresh, s.exe())?; list(s)?; Ok(!(again && known))
}
fn write_value(key: &str, name: &str, v: std::result::Result<&str, u32>) { unsafe { let (k, n) = (HSTRING::from(key), HSTRING::from(name)); let _ = match v { Ok(t) => { let t: Vec<u16> = t.encode_utf16().chain([0]).collect(); RegSetKeyValueW(HKEY_CURRENT_USER, &k, &n, REG_SZ.0, Some(t.as_ptr() as *const _), t.len() as u32 * 2) } Err(d) => RegSetKeyValueW(HKEY_CURRENT_USER, &k, &n, REG_DWORD.0, Some(&d as *const _ as *const _), 4) }; } }
/// In the Start menu and in the list of installed apps.
fn list(s: &Spot) -> io::Result<()> {
    let exe = s.exe(); let link = || -> Result<()> { unsafe { let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; l.SetPath(&HSTRING::from(exe.as_os_str()))?; l.SetWorkingDirectory(&HSTRING::from(s.home.as_os_str()))?; l.SetDescription(w!("A menu bar and dock for Windows"))?; l.cast::<IPersistFile>()?.Save(&HSTRING::from(s.link.as_os_str()), true) } }; link().map_err(|e| io::Error::other(e.message()))?;
    let (e, h) = (exe.to_string_lossy().to_string(), s.home.to_string_lossy().to_string()); let (remove, silent) = (format!("\"{e}\" --uninstall"), format!("\"{e}\" --uninstall --quiet"));
    for (n, v) in [("DisplayName", "clearbar"), ("DisplayVersion", updates::MINE), ("Publisher", "The clearbar authors"), ("DisplayIcon", &e), ("InstallLocation", &h), ("UninstallString", &remove), ("QuietUninstallString", &silent), ("URLInfoAbout", "https://github.com/imsudip45/clearbar")] { write_value(&s.key, n, Ok(v)); }
    let size = std::fs::metadata(&exe).map_or(0, |m| (m.len() / 1024) as u32); for (n, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] { write_value(&s.key, n, Err(v)); } if worker::words(HKEY_CURRENT_USER, &s.key, "DisplayName").is_some() { Ok(()) } else { Err(io::Error::other("The list of installed apps could not be changed.")) }
}

/// Every other clearbar of this user.
fn running() -> Vec<u32> { unsafe { let session = |p: u32| { let mut s = u32::MAX; let _ = ProcessIdToSessionId(p, &mut s); s }; let own = GetCurrentProcessId(); tray::processes().into_iter().filter(|p| p.1.eq_ignore_ascii_case("clearbar.exe") && p.0 != own && session(p.0) == session(own)).map(|p| p.0).collect() } }
/// Asks a running clearbar to quit, which brings the Windows taskbar back, and waits for it.
fn stop_running() -> io::Result<()> { unsafe { if let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, QUIT) { let _ = SetEvent(h); let _ = CloseHandle(h); } } for _ in 0..80 { if running().is_empty() { return Ok(()); } std::thread::sleep(Duration::from_millis(100)); } Err(io::Error::other("clearbar is still running. Quit it, then try again.")) }
fn start(exe: &Path, args: &[&str]) -> io::Result<std::process::Child> { let mut c = Command::new(exe); if let Some(p) = exe.parent() { c.current_dir(p); } c.args(args).creation_flags(QUIETLY).spawn() }

pub fn install() -> io::Result<()> {
    let s = Spot::real(); let before = running().into_iter().filter_map(crate::apps::path).filter_map(|p| Path::new(&p).parent().map(PathBuf::from)).find(|p| !place::same(p, &s.home)); stop_running()?;
    let first = put(&s, &std::env::current_exe()?, before.as_deref())?; start(&s.exe(), if first { &["--first"] } else { &[] })?; Ok(())
}

// ---- removing ----

fn empty(folder: &Path) { let _ = std::fs::remove_dir(folder); } // only one with nothing left in it
fn take_away(s: &Spot, settings_too: bool, own: &Path) -> io::Result<()> {
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(s.key.as_str())) }; for f in [&s.link, &s.old(), &s.home.join("clearbar.exe.new")] { let _ = std::fs::remove_file(f); }
    if settings_too { for f in OWN_FILES { let _ = std::fs::remove_file(s.data.join(f)); } let _ = std::fs::remove_file(s.data.join("update").join("new.exe")); empty(&s.data.join("update")); empty(&s.data); }
    let exe = s.exe(); if place::same(own, &exe) { let name = format!("clearbar-removed-{}.exe", std::process::id()); std::fs::rename(&exe, std::env::temp_dir().join(&name))?; } else if exe.exists() { std::fs::remove_file(&exe)?; } // a running program can't delete its own file, but it can move it away. Windows clears that folder now and then
    let _ = std::env::set_current_dir(std::env::temp_dir()); empty(&s.home); Ok(())
}
pub fn remove(settings_too: bool) -> io::Result<()> { stop_running()?; startup::forget(&Spot::real().home); take_away(&Spot::real(), settings_too, &std::env::current_exe()?) }

// ---- updating ----

/// Puts the new version in place. The old one stays beside it, and watches over the new one's first seconds. After this clearbar has to quit.
pub fn swap(file: &Path) -> bool { let s = Spot::real(); change(&s, file).is_ok() && if start(&s.old(), &["--swap", &std::process::id().to_string()]).is_ok() { true } else { let _ = std::fs::rename(s.exe(), file); let _ = std::fs::rename(s.old(), s.exe()); false } }
fn change(s: &Spot, file: &Path) -> io::Result<()> { if !file.is_file() { return Err(io::ErrorKind::NotFound.into()); } std::fs::rename(s.exe(), s.old())?; std::fs::rename(file, s.exe()).inspect_err(|_| { let _ = std::fs::rename(s.old(), s.exe()); }) } // allowed while it runs
/// Runs in the old version: starts the new one, and goes back if that does not come up.
pub fn watch(pid: u32) { unsafe { if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) { WaitForSingleObject(p, 15_000); let _ = CloseHandle(p); } } let s = Spot::real(); if !comes_up(&s, &["--updated"], Duration::from_secs(40)) { go_back(&s); } }
fn comes_up(s: &Spot, args: &[&str], most: Duration) -> bool {
    let Ok(up) = (unsafe { CreateEventW(None, true, false, UP) }) else { return false }; let Ok(mut c) = start(&s.exe(), args) else { return false }; let since = Instant::now(); let mut good = false;
    while !good && since.elapsed() < most && matches!(c.try_wait(), Ok(None)) { good = unsafe { WaitForSingleObject(up, 200) } == WAIT_OBJECT_0; } good &= matches!(c.try_wait(), Ok(None)); if !good { let _ = c.kill(); let _ = c.wait(); } good
}
fn go_back(s: &Spot) { let v = worker::detail(&s.exe().to_string_lossy(), "FileVersion").and_then(|v| updates::version(&v)).map(updates::words).unwrap_or_default(); note(&s.data, &format!("version {v} did not start, so the one before is back")); let _ = std::fs::create_dir_all(s.data.join("update")); let _ = std::fs::rename(s.exe(), s.data.join("update").join("new.exe")); let _ = std::fs::rename(s.old(), s.exe()); let _ = start(&s.exe(), &["--skip", &v]); }
/// The new version tells the old one that it is up.
pub fn settle() { unsafe { if let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, UP) { let _ = SetEvent(h); let _ = CloseHandle(h); } } let _ = list(&Spot::real()); }
pub fn tidy() { let _ = std::fs::remove_file(Spot::real().old()); }

// ---- the window ----

const WIDE: f32 = 424.0; const PAD: f32 = 26.0;
struct Ask { remove: bool, there: bool, keep: bool, lit: f32, text: String, works: bool }
pub fn big_button(s: &Studio, p: &Pen, o: &mut Parts, hit: Hit, name: &str, a: Area, fill: u32, there: bool) { let st = Style { weight: 600, ..Style::plain(14.0, if there { INK } else { 0x80FF_FFFF }) }; if there { o.spot(hit, name, a, 15.0, fill); } else { p.round(a.x, a.y, a.w, a.h, 15.0, Fill::One(fill)); } p.text(name, a.x + (a.w - s.measure(name, &st).0) / 2.0, a.y + a.h / 2.0, &st); }
impl Ask {
    fn layers(&self, s: &Studio, look: &Look, p: &mut Panel) {
        let k = p.k; let st = Style::plain(14.0, QUIET); let lines = s.lines(&self.text, WIDE - 2.0 * PAD, &st, 6); let mut y = 72.0; let mut out = vec![Layer::new(s, k, Area::new(0.0, 0.0, WIDE, y + 21.0 * lines.len() as f32), false, |p, _| { p.text(if self.remove { "Remove clearbar?" } else { "clearbar" }, PAD, 42.0, &Style { font: BIG, weight: 600, ..Style::plain(26.0, INK) }); for (i, l) in lines.iter().enumerate() { p.text(l, PAD, y + 10.5 + 21.0 * i as f32, &st); } })];
        y += 21.0 * lines.len() as f32; if self.remove { y += 14.0; out.push(Layer::new(s, k, Area::new(PAD, y, WIDE - 2.0 * PAD, 44.0), false, |p, o| { o.spot(Hit::Switch(0), "Keep my settings", Area::new(PAD, y, WIDE - 2.0 * PAD, 44.0), 15.0, TILE); p.text("Keep my settings", PAD + 16.0, y + 22.0, &Style::plain(14.0, INK)); toggle(p, look, WIDE - PAD - 56.0, y + 22.0, self.lit, !self.works); })); y += 44.0; }
        y += 20.0; let yes = if self.remove { "Remove" } else if self.there { "Update" } else { "Install" }; out.push(Layer::new(s, k, Area::new(PAD, y, WIDE - 2.0 * PAD, 42.0), false, |p, o| { big_button(s, p, o, Hit::Connect, yes, Area::new(WIDE - PAD - 118.0, y, 118.0, 42.0), look.deep & 0xFF_FFFF | 0x5A00_0000, !self.works); big_button(s, p, o, Hit::Cancel, "Cancel", Area::new(WIDE - PAD - 244.0, y, 118.0, 42.0), HOVER, !self.works); }));
        p.grow(y + 42.0 + 22.0); p.fill(out);
    }
}
/// Asks before anything happens, and stays until it is done. Gives the number the process ends with.
pub fn ask(remove: bool) -> i32 {
    if win::register().is_err() { return 1; } let Ok(s) = Studio::new() else { return 1 }; let all = screens::all(); let Some(screen) = all.iter().find(|s| s.first).cloned() else { return 1 }; let look = Settings::load(place::data()).look; let ground = glass::load(std::slice::from_ref(&screen)).pop(); let there = Spot::real().exe().exists(); let icons = crate::icons::Icons::default();
    let text = if remove { "The Windows taskbar will be restored.".to_string() } else if there { format!("This updates clearbar to version {}. Your settings will be kept.", updates::MINE) } else { "clearbar replaces the Windows taskbar and opens when you sign in. You can change both in Settings at any time.".into() }; let mut a = Ask { remove, there, keep: true, lit: 1.0, text, works: false };
    let top = screen.rect.top + (screen.rect.bottom - screen.rect.top) * 34 / 100; let Ok(mut p) = Panel::new(if remove { "Remove clearbar" } else { "Install clearbar" }, (WIDE, 240.0), 360.0, 26.0, Place::Middle(top), &screen, &look, ground.as_ref(), &s, false) else { return 1 }; a.layers(&s, &look, &mut p); p.frame(0.0, &look, &icons, 0.0, false); p.sheet.take_keyboard();
    let (say, heard) = std::sync::mpsc::channel::<Option<String>>(); let mut at = Instant::now(); let mut code = 1;
    loop {
        unsafe { MsgWaitForMultipleObjectsEx(None, if p.busy() { 0 } else { 60 }, QS_ALLINPUT, MWMO_INPUTAVAILABLE); let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } } let mut chosen = None;
        while let Some(e) = win::next() { match e {
            Event::Move(_, x, y) => { let h = p.point(x, y); win::cursor(if h.is_some() { win::Cursor::Hand } else { win::Cursor::Arrow }); } Event::Leave(_) => p.leave(), Event::Down(_, Button::Left, x, y) => { p.pressed = p.point(x, y); p.focus = None; p.stale = true; } Event::Up(_, Button::Left, x, y) => { let was = p.pressed.take(); p.stale = true; if was.is_some() && p.point(x, y) == was { chosen = was; } }
            Event::Key(_, k) => match VIRTUAL_KEY(k) { VK_ESCAPE => chosen = Some(Hit::Cancel), VK_RETURN | VK_SPACE => chosen = p.focus.or((k == VK_RETURN.0).then_some(Hit::Connect)), VK_TAB => { p.step_to(0, 0, unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0); } VK_LEFT => { p.step_to(-1, 0, false); } VK_RIGHT => { p.step_to(1, 0, false); } VK_UP => { p.step_to(0, -1, false); } VK_DOWN => { p.step_to(0, 1, false); } _ => {} }, Event::Quit => return code, _ => {}
        } }
        match chosen.filter(|_| !a.works) {
            Some(Hit::Cancel) => p.close(), Some(Hit::Switch(_)) => { a.keep = !a.keep; a.lit = if a.keep { 1.0 } else { 0.0 }; a.layers(&s, &look, &mut p); }
            Some(Hit::Connect) => { a.works = true; a.text = if remove { "Removing…".into() } else { "Installing…".into() }; a.layers(&s, &look, &mut p); let (say, too) = (say.clone(), !a.keep); std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let r = if remove { self::remove(too) } else { install() }; let _ = say.send(r.err().map(|e| e.to_string())); }); } _ => {}
        }
        if let Ok(problem) = heard.try_recv() { a.works = false; match problem { None => { code = 0; p.close(); } Some(t) => { a.text = t; a.layers(&s, &look, &mut p); } } }
        let ms = at.elapsed().as_secs_f32() * 1000.0; at = Instant::now(); if p.busy() { p.frame(if ms > 50.0 { 8.0 } else { ms }, &look, &icons, 0.0, false); let _ = unsafe { DwmFlush() }; } if p.gone() { return code; }
    }
}

#[cfg(test)] mod tests {
    use super::*;
    fn spot(name: &str) -> Spot { let r = std::env::temp_dir().join(format!("clearbar-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&r); std::fs::create_dir_all(&r).unwrap(); Spot { home: r.join("home"), data: r.join("data"), link: r.join("clearbar.lnk"), key: format!("Software\\clearbar-test-{name}") } }
    fn there(s: &Spot) -> bool { worker::words(HKEY_CURRENT_USER, &s.key, "DisplayName").is_some() }
    fn com() { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } }
    #[test] fn it_is_put_in_place_and_taken_away_whole() {
        com(); let s = spot("whole"); let own = std::env::current_exe().unwrap(); let before = s.home.parent().unwrap().join("before"); std::fs::create_dir_all(&before).unwrap(); std::fs::write(before.join("pins.json"), "[]").unwrap(); std::fs::write(before.join("settings.json"), "{\"Size\":\"Large\"}").unwrap();
        assert!(put(&s, &own, Some(&before)).unwrap()); assert!(s.exe().exists() && s.link.exists() && there(&s)); assert_eq!(std::fs::read_to_string(s.data.join("settings.json")).unwrap(), "{\"Size\":\"Large\"}"); assert!(worker::words(HKEY_CURRENT_USER, &s.key, "UninstallString").unwrap().ends_with("clearbar.exe\" --uninstall"));
        std::fs::write(s.data.join("settings.json"), "{\"Size\":\"Compact\"}").unwrap(); assert!(!put(&s, &own, Some(&before)).unwrap()); assert!(std::fs::read_to_string(s.data.join("settings.json")).unwrap().contains("Compact")); // what is there already counts more
        take_away(&s, false, &own).unwrap(); assert!(!s.home.exists() && !s.link.exists() && !there(&s) && s.data.join("settings.json").exists()); put(&s, &own, None).unwrap(); std::fs::write(s.data.join("own words.txt"), "x").unwrap(); take_away(&s, true, &own).unwrap(); assert!(!s.data.join("settings.json").exists() && s.data.join("own words.txt").exists()); let _ = std::fs::remove_dir_all(s.home.parent().unwrap()); // nothing that is not ours is touched
    }
    #[test] fn an_update_changes_places_or_leaves_all_as_it_was() {
        let s = spot("swap"); std::fs::create_dir_all(&s.home).unwrap(); std::fs::write(s.exe(), "old").unwrap(); let new = s.home.parent().unwrap().join("new.exe"); assert!(change(&s, &new).is_err()); assert_eq!(std::fs::read_to_string(s.exe()).unwrap(), "old");
        std::fs::write(&new, "new").unwrap(); change(&s, &new).unwrap(); assert_eq!(std::fs::read_to_string(s.exe()).unwrap(), "new"); assert_eq!(std::fs::read_to_string(s.old()).unwrap(), "old"); assert!(!comes_up(&s, &[], Duration::from_secs(3))); let _ = std::fs::remove_dir_all(s.home.parent().unwrap()); // that is no program, so it does not start
    }
    #[test] #[ignore] fn pictures_of_the_installer() {
        win::register().ok(); let s = Studio::new().unwrap(); let look = Settings::load(std::env::temp_dir().join("clearbar-none")).look; let screen = screens::Screen { id: 1, name: "x".into(), rect: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, first: true, dpi: 120 };
        for (name, remove, text) in [("setup", false, "clearbar replaces the Windows taskbar and opens when you sign in. You can change both in Settings at any time."), ("remove", true, "The Windows taskbar will be restored.")] { let mut p = Panel::new("t", (WIDE, 240.0), 360.0, 26.0, Place::Middle(200), &screen, &look, None, &s, false).unwrap(); Ask { remove, there: false, keep: true, lit: 1.0, text: text.into(), works: false }.layers(&s, &look, &mut p); p.picture(&look, &Default::default(), &format!("{name}.bmp")); }
    }
}
