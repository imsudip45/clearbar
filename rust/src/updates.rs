//! Looks once a day on clearbar's GitHub page for a newer version, and for new themes when the themes are opened. Nothing about you is sent.
//! An installed version can take an update by itself. The Store looks after its own version, and a copy from a folder stays as it is.
//! A second, short-lived clearbar goes to the internet, so that the first one stays small.

use crate::{installer, menu::Act, net, place::{self, From}, status, theme, worker, App};
use serde_json::Value;
use std::{io::{BufRead, Write}, os::windows::process::CommandExt, path::{Path, PathBuf}, process::{Command, Stdio}, time::{Duration, Instant}};

/// Another place to look at, only for trying it out: cargo build --features feed
#[cfg(feature = "feed")] const SITE: (&str, &str, &str) = ("http://127.0.0.1:8765/latest.json", "http://127.0.0.1:8765/catalogue.json", "http://127.0.0.1:8765/");
#[cfg(not(feature = "feed"))] const SITE: (&str, &str, &str) = ("https://api.github.com/repos/imsudip45/clearbar/releases/latest", "https://raw.githubusercontent.com/imsudip45/clearbar/main/packs/catalogue.json", "https://github.com/imsudip45/clearbar/releases/download/");
const PAGE: &str = "https://github.com/imsudip45/clearbar/releases/latest"; const FILE: &str = "clearbar-setup.exe"; const LARGEST: usize = 60_000_000;
/// Seconds after the start until the first look, and without anybody at the computer until an update is installed.
const FIRST: u64 = if cfg!(feature = "feed") { 6 } else { 120 }; const AWAY: u32 = if cfg!(feature = "feed") { 4 } else { 300 };
pub const MINE: &str = env!("CARGO_PKG_VERSION");

pub type Version = [u32; 3];
pub fn version(t: &str) -> Option<Version> { let mut out = [0; 3]; let t = t.trim().trim_start_matches('v'); if t.is_empty() { return None; } for (i, p) in t.split('.').enumerate() { let v = p.parse().ok()?; if i < 3 { out[i] = v; } } Some(out) }
pub fn words(v: Version) -> String { format!("{}.{}.{}", v[0], v[1], v[2]) }

#[derive(Clone, Copy, PartialEq, Debug, Default)] pub enum Step { #[default] Nothing, Looking, Newest, Found, Loading, Ready, Failed }
#[derive(Default)] pub struct Updates { step: Step, new: Version, url: String, hash: String, ready: PathBuf, percent: u32, busy: bool, next: Option<Instant>, themes: Option<Instant> }

impl Updates {
    /// The state in a few words, what can be done about it, and whether that is possible now.
    pub fn say(&self, from: From) -> (String, &'static str, bool) {
        if from == From::Store { return ("Updates are managed by the Microsoft Store".into(), "Open Store", true); } let v = words(self.new);
        match self.step { Step::Looking => ("Checking for updates…".into(), "Check", false), Step::Newest => ("clearbar is up to date".into(), "Check", true), Step::Found => (format!("Version {v} is available"), if from == From::Setup { "Update" } else { "Download" }, true), Step::Loading => (format!("Downloading version {v}, {}%", self.percent), "Update", false), Step::Ready => (format!("Version {v} is ready to install"), "Restart now", true), Step::Failed => ("Unable to check for updates. Try again later.".into(), "Check", true), Step::Nothing => (String::new(), "Check", true) }
    }
    pub fn report(&self) -> Value { serde_json::json!({ "step": format!("{:?}", self.step), "new": words(self.new) }) }
}

/// The newest version that was published, with the file to install and what GitHub says about it. No address means that there is only the page.
fn newest(json: &[u8], trusted: &str) -> Option<(Version, String, String)> {
    let all: Value = serde_json::from_slice(json).ok()?; let v = version(all["tag_name"].as_str()?)?;
    let file = all["assets"].as_array().into_iter().flatten().find_map(|a| { let (url, hash) = (a["browser_download_url"].as_str()?, a["digest"].as_str()?.strip_prefix("sha256:")?); (a["name"] == FILE && url.starts_with(trusted) && hash.len() == 64).then(|| (url.to_string(), hash.to_lowercase())) }).unwrap_or_default(); Some((v, file.0, file.1))
}

// ---- in the second process ----

/// Answers in lines. Gives the number the process ends with.
pub fn helper(args: &[String]) -> i32 {
    let say = |t: &str| { let mut o = std::io::stdout(); let _ = writeln!(o, "{t}"); let _ = o.flush(); }; let arg = |n: usize| args.get(n).map_or("", |a| a.as_str());
    match arg(0) {
        "--look" => match net::get(SITE.0, 2_000_000, |_| {}) { Ok((404, _)) => { say("none"); 0 } Ok((200, body)) => match newest(&body, SITE.2) { Some((v, url, hash)) => { say(&format!("found {} {url} {hash}", words(v))); 0 } None => 2 }, _ => 1 }, // 404: nothing has been published yet
        "--themes" => match net::get(SITE.1, 200_000, |_| {}) { Ok((200, body)) => { let text = String::from_utf8_lossy(&body); if theme::packs(&text).is_empty() { return 2; } i32::from(theme::write(&Path::new(arg(1)).join("packs.json"), &text).is_err()) } _ => 1 },
        "--load" => fetch(arg(1), arg(2), arg(3), Path::new(arg(4)), SITE.2, |p| say(&format!("at {p}"))), _ => 9
    }
}
/// It must be the very file GitHub says was published, and the version it claims to be.
fn fetch(url: &str, hash: &str, of: &str, file: &Path, trusted: &str, mut so_far: impl FnMut(u32)) -> i32 {
    if !url.starts_with(trusted) || hash.len() != 64 { return 3; } let mut last = 0; let Ok((200, body)) = net::get(url, LARGEST, |p| if p >= last + 5 { last = p; so_far(p); }) else { return 1 }; if net::hash(&body) != hash { return 4; }
    let _ = std::fs::remove_file(file); if file.parent().is_some_and(|f| std::fs::create_dir_all(f).is_err()) || std::fs::write(file, &body).is_err() { return 5; } if worker::detail(&file.to_string_lossy(), "FileVersion").and_then(|v| version(&v)) != version(of) { let _ = std::fs::remove_file(file); return 6; } 0
}

impl App {
    /// Runs a second clearbar, and passes on what it says and how it ended.
    fn ask_helper(&self, args: Vec<String>, line: impl Fn(&mut App, &str) + Send + Clone + 'static, end: impl FnOnce(&mut App, i32) + Send + 'static) {
        let w = self.worker.clone(); let _ = std::thread::Builder::new().stack_size(256 * 1024).spawn(move || {
            let run = || -> std::io::Result<i32> { let mut c = worker::with_us(Command::new(std::env::current_exe()?).args(&args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x0800_0000).spawn()?); if let Some(o) = c.stdout.take() { for l in std::io::BufReader::new(o).lines() { let (l, line) = (l?, line.clone()); w.say(move |a| line(a, &l)); } } Ok(c.wait()?.code().unwrap_or(1)) };
            let code = run().unwrap_or(1); w.say(move |a| end(a, code));
        });
    }
    fn update_step(&mut self, s: Step) { self.updates.step = s; self.options_again(); }

    /// Once a second. `free`: nothing is open, and no program fills a screen.
    pub fn updates_tick(&mut self, free: bool) {
        if place::from() == From::Store { return; } let now = Instant::now(); let next = *self.updates.next.get_or_insert(now + Duration::from_secs(FIRST)); if now >= next { self.updates.next = Some(now + Duration::from_secs(86_400)); self.updates_look(false); }
        if self.updates.step == Step::Ready && self.settings.or("AutoUpdate", true) && free && status::idle() > AWAY { self.updates_install(); }
    }
    pub fn updates_look(&mut self, asked: bool) {
        if self.updates.busy || self.updates.step == Step::Ready { return; } self.updates.busy = true; if asked { self.update_step(Step::Looking); }
        self.ask_helper(vec!["--look".into()], |a, l| { let p: Vec<&str> = l.split(' ').collect(); let Some(v) = p.get(1).and_then(|v| version(v)).filter(|_| p[0] == "found") else { return }; let mine = version(MINE).unwrap_or_default(); if v > mine { a.updates.new = v; a.updates.url = p.get(2).map_or(String::new(), |s| s.to_string()); a.updates.hash = p.get(3).map_or(String::new(), |s| s.to_string()); a.updates.step = Step::Found; } else { a.updates.step = Step::Newest; } },
            move |a, code| { a.updates.busy = false; if code != 0 { if asked { a.updates.step = Step::Failed; } else { a.updates.next = Some(Instant::now() + Duration::from_secs(3600)); } } else if a.updates.step == Step::Looking || a.updates.step == Step::Nothing { a.updates.step = Step::Newest; } a.options_again();
                if code == 0 && a.updates.step == Step::Found && place::from() == From::Setup && a.settings.or("AutoUpdate", true) && a.settings.value("SkipVersion").as_str() != Some(&words(a.updates.new)) { a.updates_load(false); } });
    }
    fn updates_load(&mut self, asked: bool) {
        if self.updates.url.is_empty() || place::from() != From::Setup { self.dismiss(false); self.worker.open(PAGE); return; } if self.updates.busy { return; } self.updates.busy = true; self.updates.percent = 0; let file = self.settings.folder.join("update").join("new.exe"); let u = &self.updates; let args = vec!["--load".into(), u.url.clone(), u.hash.clone(), words(u.new), file.to_string_lossy().to_string()]; self.update_step(Step::Loading);
        self.ask_helper(args, |a, l| if let Some(p) = l.strip_prefix("at ").and_then(|p| p.parse().ok()) { a.updates.percent = p; a.options_again(); }, move |a, code| { a.updates.busy = false; if code == 0 { a.updates.ready = file; a.update_step(Step::Ready); if asked { a.updates_install(); } } else { a.updates.next = Some(Instant::now() + Duration::from_secs(10_800)); a.update_step(if asked { Step::Failed } else { Step::Found }); } });
    }
    fn updates_install(&mut self) { if place::from() != From::Setup { return; } let file = self.updates.ready.clone(); if installer::swap(&file) { self.act(Act::Quit); } else { self.update_step(Step::Failed); } }
    /// The button beside the version.
    pub fn press_update(&mut self) { if place::from() == From::Store { self.dismiss(false); self.worker.open("ms-windows-store://downloadsandupdates"); return; } match self.updates.step { Step::Found => self.updates_load(true), Step::Ready => self.updates_install(), Step::Looking | Step::Loading => {} _ => self.updates_look(true) } }

    /// New themes come without a new version of clearbar.
    pub fn themes_look(&mut self) {
        if self.updates.themes.is_some_and(|t| t.elapsed().as_secs() < 6 * 3600) { return; } self.updates.themes = Some(Instant::now()); let f = self.settings.folder.to_string_lossy().to_string();
        self.ask_helper(vec!["--themes".into(), f], |_, _| {}, |a, code| if code == 0 && a.settings.packs_again() { a.restyle(); a.options_again(); });
    }
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn versions_are_compared_as_numbers() { assert!(version("v0.10.0") > version("0.9.9")); assert_eq!(version("0.7"), Some([0, 7, 0])); assert_eq!(version("1.2.3.4"), Some([1, 2, 3])); assert_eq!(version("next"), None); assert_eq!(version("v"), None); }
    fn answer(url: &str, hash: &str) -> Vec<u8> { serde_json::json!({ "tag_name": "v9.8.7", "assets": [{ "name": "other.zip", "digest": "sha256:x", "browser_download_url": url }, { "name": FILE, "digest": format!("sha256:{hash}"), "browser_download_url": url }] }).to_string().into_bytes() }
    #[test] fn only_files_from_the_right_place_are_taken() { let h = "A".repeat(64); assert_eq!(newest(&answer("https://x/y/f.exe", &h), "https://x/y/"), Some(([9, 8, 7], "https://x/y/f.exe".into(), "a".repeat(64)))); assert_eq!(newest(&answer("https://evil/f.exe", &h), "https://x/y/").unwrap().1, ""); assert_eq!(newest(&answer("https://x/y/f.exe", "12"), "https://x/y/").unwrap().1, ""); assert!(newest(b"{}", "").is_none() && newest(b"no", "").is_none()); }
    #[test] fn a_file_that_is_not_the_one_published_is_refused() {
        let own = std::fs::read(std::env::var("windir").unwrap() + "\\System32\\notepad.exe").unwrap(); let at = net::tests::serve(vec![("/f.exe", 200, own.clone())]); let f = std::env::temp_dir().join(format!("clearbar-load-{}", std::process::id())).join("new.exe"); let (url, hash) = (format!("{at}/f.exe"), net::hash(&own)); let real = words(version(&worker::detail(&(std::env::var("windir").unwrap() + "\\System32\\notepad.exe"), "FileVersion").unwrap().split(' ').next().unwrap()).unwrap()); let go = |url: &str, hash: &str, of: &str| fetch(url, hash, of, &f, &at, |_| {});
        assert_eq!(go(&url, &"0".repeat(64), &real), 4); assert!(!f.exists()); assert_eq!(go(&url, &hash, "9.9.9"), 6); assert!(!f.exists()); assert_eq!(go("http://elsewhere/f.exe", &hash, &real), 3); assert_eq!(go(&format!("{at}/none"), &hash, &real), 1); let _ = std::fs::remove_dir_all(f.parent().unwrap());
    }
    #[test] fn the_words_fit_the_state() { let mut u = Updates { new: [1, 2, 3], step: Step::Found, ..Default::default() }; assert_eq!(u.say(From::Setup).1, "Update"); assert_eq!(u.say(From::Folder), ("Version 1.2.3 is available".into(), "Download", true)); u.step = Step::Loading; assert!(!u.say(From::Setup).2); assert_eq!(u.say(From::Store).1, "Open Store"); }
}
