//! Pictures for the README: what clearbar draws, on a made-up desktop. Nothing of the real one is in them, and nothing shows on the screen.
//! cargo test --release pictures -- --ignored --test-threads=1

#![allow(clippy::field_reassign_with_default)]
use crate::{apps::{App, Apps}, dock::Dock, find::{Hit as Found, Kind}, glass::Ground, icons::Icons, panel::{Panel, Place}, parts::State, pix::Pix, screens::Screen, search::{self, Search}, start::{self, Start}, status::Net, studio::{Fill, Studio, Style}, theme::{Look, Settings}, top::{Facts, Shot, Top}, win::{self, Sheet}, worker};
use std::{path::PathBuf, rc::Rc};
use windows::{core::*, Win32::{Foundation::*, Graphics::Imaging::*, System::Com::*}};

const X: i32 = -20000; const W: i32 = 1920; const H: i32 = 1080; pub const K: f32 = 1.5;
pub fn screen() -> Screen { Screen { id: 1, name: "made up".into(), rect: RECT { left: X, top: 0, right: X + W, bottom: H }, first: true, dpi: 144 } }
/// Dark blue, with a blue-green light at the lower left and a violet one at the upper right.
fn colour(x: f32, y: f32) -> u32 {
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t); let glow = |cx: f32, cy: f32, r: f32| { let d = (((x - cx) * 1.78).powi(2) + (y - cy).powi(2)).sqrt() / r; (1.0 - d.min(1.0)).powi(2) * (1.0 + 2.0 * d.min(1.0)) };
    let c = mix([44.0, 68.0, 152.0], [17.0, 19.0, 50.0], ((x + y) / 1.35).min(1.0)); let c = mix(c, [42.0, 128.0, 156.0], glow(0.16, 0.86, 0.75) * 0.85); let c = mix(c, [134.0, 84.0, 178.0], glow(0.80, 0.22, 0.85) * 0.85); c.iter().fold(0xFF, |o, v| o << 8 | v.round() as u32)
}
fn wallpaper(w: i32, h: i32) -> Pix { let mut p = Pix::new(w, h); for y in 0..h { for x in 0..w { p.px[(y * w + x) as usize] = colour((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32); } } p }
pub fn ground() -> Ground { Ground { screen: screen().rect, image: wallpaper(W / 8, H / 8) } }
pub fn begin() -> Studio { let _ = win::register(); unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } Studio::new().unwrap() }
pub fn settings(json: &str) -> Settings { let f = std::env::temp_dir().join(format!("clearbar-scene-{}", std::process::id())); std::fs::create_dir_all(&f).unwrap(); std::fs::write(f.join("settings.json"), json).unwrap(); let s = Settings::load(f.clone()); let _ = std::fs::remove_file(f.join("settings.json")); let _ = std::fs::remove_dir(f); s }
pub fn look() -> Look { settings("{}").look }

/// These windows on the desktop, as much of it as lies in `part`. `more` draws something below them.
pub fn photo(name: &str, part: RECT, more: Option<&Pix>, sheets: &mut [&mut Sheet]) {
    let mut all = wallpaper(W, H); if let Some(m) = more { all.view().put(m, 0, 0); } for s in sheets { let (x, y) = (s.x - X, s.y); let v = s.view(); let p = Pix { w: v.w, h: v.h, px: v.px.to_vec() }; all.view().put(&p, x, y); }
    let (l, t, r, b) = ((part.left - X).max(0), part.top.max(0), (part.right - X).min(W), part.bottom.min(H)); let mut out = Pix::new(r - l, b - t); for y in t..b { let a = (y * W) as usize; out.px[((y - t) * (r - l)) as usize..((y - t + 1) * (r - l)) as usize].copy_from_slice(&all.px[a + l as usize..a + r as usize]); } save(&out, name).unwrap();
}
fn save(p: &Pix, name: &str) -> Result<()> { unsafe {
    let folder = std::env::temp_dir().join("clearbar-pictures").join("readme"); std::fs::create_dir_all(&folder).unwrap(); let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?; let s = f.CreateStream()?; s.InitializeFromFilename(&HSTRING::from(folder.join(format!("{name}.png")).as_os_str()), GENERIC_WRITE.0)?;
    let e = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?; e.Initialize(&s, WICBitmapEncoderNoCache)?; let mut frame = None; e.CreateNewFrame(&mut frame, std::ptr::null_mut())?; let frame = frame.unwrap(); frame.Initialize(None)?; frame.SetSize(p.w as u32, p.h as u32)?; let mut kind = GUID_WICPixelFormat24bppBGR; frame.SetPixelFormat(&mut kind)?;
    let bytes: Vec<u8> = p.px.iter().flat_map(|c| [*c as u8, (*c >> 8) as u8, (*c >> 16) as u8]).collect(); frame.WritePixels(p.h as u32, p.w as u32 * 3, &bytes)?; frame.Commit()?; e.Commit()
} }
/// The icons that were asked for, as Windows has them.
pub fn fetch(icons: &Icons) -> bool { let all = icons.wanted(); let any = !all.is_empty(); for (k, px) in all { let p = worker::icon(&k).map(|p| p.resized(px, px)); icons.put(k, px, p); } any }
/// A panel that has come in, with some of the desktop around it.
pub fn panel(p: &mut Panel, look: &Look, icons: &Icons, name: &str) { settle(p, look, icons); shoot(p, name); }
pub fn settle(p: &mut Panel, look: &Look, icons: &Icons) { let petals = look.pack.is_some(); for _ in 0..2 { for _ in 0..60 { p.frame(16.0, look, icons, 3.0, petals); } p.stale = true; if !fetch(icons) { break; } } for _ in 0..20 { p.frame(16.0, look, icons, 3.0, petals); } }
pub fn shoot(p: &mut Panel, name: &str) { let r = p.rect(); let o = 30; photo(name, RECT { left: r.left - o, top: r.top - o, right: r.right + o, bottom: r.bottom + o }, None, &mut [&mut p.sheet]); }

fn program(name: &str) -> String { let w = std::env::var("windir").unwrap(); if name == "explorer" { format!("{w}\\explorer.exe") } else { format!("{w}\\System32\\{name}.exe") } }
const PROGRAMS: [(&str, &str); 5] = [("File Explorer", "explorer"), ("Notepad", "notepad"), ("Character Map", "charmap"), ("Task Manager", "taskmgr"), ("Command Prompt", "cmd")];
/// Empty files, so that Windows shows the icons of their kinds.
fn files(names: &[&str]) -> Vec<PathBuf> { let f = std::env::temp_dir().join("clearbar-scene-files"); std::fs::create_dir_all(&f).unwrap(); names.iter().map(|n| { let p = f.join(n); std::fs::write(&p, "").unwrap(); p }).collect() }
fn away(files: Vec<PathBuf>) { for f in &files { let _ = std::fs::remove_file(f); } let _ = std::fs::remove_dir(std::env::temp_dir().join("clearbar-scene-files")); }

/// The line and the dock, with the pointer on one of the icons.
fn desktop(s: &Studio, look: &Look, over: Option<usize>, tray: Option<Vec<Shot>>, meter: bool) -> (Top, Dock) {
    let (sc, g) = (screen(), ground()); let mut top = Top::new(&sc).unwrap(); top.lay(&sc, look, Some(&g), s); let clock = ["Sun".into(), "27 December".into(), "4:40 PM".into()];
    top.tell(&Facts { meter: meter.then_some((24, 61)), timer: meter.then(|| ("25:00".into(), State::Waits)), unread: true, tray, name: "Notepad".into(), battery: Some((80, false)), net: Net::Wifi, sound: Some((40, false)), clock }, look, s); top.paint(3.0);
    let mut apps = Apps::default(); apps.all = PROGRAMS.iter().enumerate().map(|(i, p)| App { key: program(p.1).into(), name: p.0.into(), windows: if i < 3 { vec![1] } else { vec![] }, pinned: true, active: i == 1, calls: false }).collect();
    let mut dock = Dock::new(&sc).unwrap(); dock.stands_on(true, true); dock.follow(&apps, false); dock.lay(&sc, look, Some(&g), s); dock.start(look, s); for k in dock.lacks() { let from = if k == crate::dock::Kind::Downloads { std::env::var("USERPROFILE").unwrap() + "\\Downloads" } else { k.key().to_string() }; if let Some(p) = worker::icon(&from) { dock.icon(k.key(), &p); } }
    if let Some(i) = over { let kind = dock.kinds()[i].0.clone(); for _ in 0..5 { let x = dock.stands(&kind).0 - dock.sheet.x; dock.point(x); for _ in 0..30 { dock.frame(16.0, look, s, false, 3.0); } } } for _ in 0..30 { dock.frame(16.0, look, s, false, 3.0); } (top, dock)
}
fn dot(s: &Studio, light: u32, deep: u32, icon: u16) -> Rc<Pix> { let px = (16.0 * K) as i32; Rc::new(s.draw(px, px, K, |p| { p.round(0.0, 0.0, 16.0, 16.0, 5.0, Fill::Metal(light, deep)); p.icon(icon, 8.0, 8.0, 10.0, 0xFFFF_FFFF); })) }
fn mark(s: &Studio, icon: u16) -> Rc<Pix> { let px = (16.0 * K) as i32; Rc::new(s.draw(px, px, K, |p| p.icon(icon, 8.0, 8.0, 14.0, 0xFFFF_FFFF))) }

#[test] #[ignore] fn pictures_of_the_desktop() {
    let s = begin(); let mut open = Pix::new(W, H); open.view().put(&window(&s, 600.0, 420.0, K, "Trip plan", false), 510, 170);
    for (name, json) in [("bar", "{}"), ("christmas", r#"{"Pack":"christmas"}"#)] {
        let look = settings(json).look; let (mut top, mut dock) = desktop(&s, &look, Some(2), None, name == "bar"); photo(name, screen().rect, Some(&open), &mut [&mut top.sheet, &mut dock.sheet]);
    }
    let tray = vec![Shot(1, mark(&s, 0xE753)), Shot(2, dot(&s, 0xFF6E_D29A, 0xFF1F_8A5B, 0xE73E)), Shot(3, dot(&s, 0xFFFF_B36B, 0xFFD9_5F2B, 0xE8D6))]; let (mut top, _) = desktop(&s, &look(), None, Some(tray), true); photo("tray-icons", RECT { left: X + 1000, top: 0, right: X + W, bottom: 80 }, None, &mut [&mut top.sheet]);
}
#[test] #[ignore] fn pictures_of_start_and_search() {
    let s = begin(); let (l, g, sc, icons) = (look(), ground(), screen(), Icons::default()); let app = |p: &(&str, &str)| Found::new(p.0, "App", Kind::App, &program(p.1)); let made = files(&["Trip plan.docx", "Budget.xlsx", "Notes.txt", "Poster.png", "Notes from the garden.txt", "Notebook"]);
    let file = |i: usize, name: &str, detail: &str| Found::new(name, detail, Kind::File, &made[i].to_string_lossy());
    let mut st = Start::default(); st.pins = PROGRAMS.iter().map(app).chain([Found::new("Remote Desktop", "App", Kind::App, &program("mstsc")), Found::new("Resource Monitor", "App", Kind::App, &program("resmon")), Found::new("System Information", "App", Kind::App, &program("msinfo32")), Found::new("Disk Cleanup", "App", Kind::App, &program("cleanmgr"))].into_iter().filter(|f| std::path::Path::new(&f.target).exists())).collect(); st.recent = vec![file(0, "Trip plan.docx", "10:02"), file(1, "Budget.xlsx", "Yesterday"), file(2, "Notes.txt", "Yesterday"), file(3, "Poster.png", "21 December")]; st.name = "Alex".into();
    let mut p = Panel::new("picture", (start::WIDE, start::TALL), start::TALL, 28.0, Place::Above(X + W / 2, 1010), &sc, &l, Some(&g), &s, true).unwrap(); st.layers(&s, &l, &mut p); panel(&mut p, &l, &icons, "start");
    let mut q = Search::default(); q.ready = true; q.took = 2.4; q.edit.set("note"); let part = |mut f: Found, t: &'static str| { f.section = Some(t); f }; q.show(vec![part(app(&PROGRAMS[1]), "Top result"), part(file(4, "Notes from the garden.txt", "Documents"), "Files"), file(2, "Notes.txt", "Documents"), part(Found::new("note", "Search the web", Kind::Web, "https://duckduckgo.com/?q=note"), "Web")]);
    let mut p = Panel::new("picture", (search::WIDE, q.tall()), search::MOST, 26.0, Place::Middle(180), &sc, &l, Some(&g), &s, true).unwrap(); q.layers(&s, &l, &mut p); panel(&mut p, &l, &icons, "search"); away(made);
}
/// A panel with its upper left corner here.
pub fn at(title: &str, size: (f32, f32), most: f32, radius: f32, x: i32, y: i32, look: &Look, s: &Studio) -> Panel { Panel::new(title, size, most, radius, Place::At(X + x, y), &screen(), look, Some(&ground()), s, true).unwrap() }
pub const LEFT: i32 = X;
/// A window of a made-up program, for what lies on or beside windows. `k`: how many pixels one unit has.
pub fn window(s: &Studio, w: f32, h: f32, k: f32, title: &str, light: bool) -> Pix {
    let (paper, bar, ink, line) = if light { (0xFFFF_FFFFu32, 0xFFF3_F3F6u32, 0xFF20_2430u32, 0xFFDF_E2EAu32) } else { (0xFF23_2733, 0xFF1B_1E28, 0xFFF0_F2F8, 0xFF3A_4050) };
    s.draw((w * k) as i32, (h * k) as i32, k, |p| { p.round(0.0, 0.0, w, h, 8.0, Fill::One(paper)); p.round(0.0, 0.0, w, 40.0, 8.0, Fill::One(bar)); p.round(0.0, 30.0, w, 12.0, 0.0, Fill::One(bar)); p.text(title, 16.0, 20.0, &Style::plain(13.0, ink)); let mut y = 66.0; let mut i = 0; while y < h - 24.0 { let long = [0.44, 0.86, 0.79, 0.90, 0.62, 0.0, 0.83, 0.88, 0.71][i % 9]; if long > 0.0 { p.round(28.0, y, (w - 56.0) * long, if i == 0 { 12.0 } else { 7.0 }, 3.5, Fill::One(line)); } y += if i == 0 { 34.0 } else { 20.0 }; i += 1; } })
}
