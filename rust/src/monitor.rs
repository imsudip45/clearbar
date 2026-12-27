//! The system monitor: processor, memory, disk, network and graphics over the last minute, and the busiest programs.

use crate::{apps, menu::Line, panel::{Area, Hit, Layer, Panel, Parts}, panels::Which, pix::{over, pre, Pix}, quick::{heading, quiet, HOVER, INK}, studio::{Fill, Pen, Studio, Style, BIG, QUIET, TILE}, theme::Look, vitals::{Busy, Reading, Vitals}, App};
use std::{collections::VecDeque, rc::Rc, sync::{atomic::{AtomicBool, Ordering}, Arc}, time::Duration};
use windows::Win32::{Foundation::CloseHandle, System::{SystemInformation::GetTickCount64, Threading::*}};

pub const WIDE: f32 = 460.0; pub const TALL: f32 = 658.0; const PAD: f32 = 18.0; const INNER: f32 = WIDE - 2.0 * PAD; const POINTS: usize = 60; const ROW: f32 = 40.0; const ROWS: usize = 5; const HALF: f32 = (INNER - 8.0) / 2.0;

#[derive(Default)] pub struct Monitor { now: Option<Reading>, past: [VecDeque<f32>; 5], pub by_memory: bool, rows: Vec<Busy>, stop: Option<Arc<AtomicBool>> }

fn speed(b: f64) -> String { if b >= 1e6 { format!("{:.1} MB/s", b / 1e6) } else { format!("{:.0} KB/s", b / 1e3) } }
fn bits(b: f64) -> String { let b = b * 8.0; if b >= 1e6 { format!("{:.1} Mbit/s", b / 1e6) } else { format!("{:.0} Kbit/s", b / 1e3) } }
fn size(b: u64) -> String { let b = b as f64 / 1048576.0; if b >= 1024.0 { format!("{:.1} GB", b / 1024.0) } else { format!("{b:.0} MB") } }
fn since(ms: u64) -> String { let m = ms / 60_000; if m >= 1440 { format!("{} d {} h", m / 1440, m / 60 % 24) } else { format!("{} h {} min", m / 60, m % 60) } }

/// A line over the last minute, with light below it. The newest value is at the right. `top` is the value at the upper edge.
fn chart(values: &VecDeque<f32>, top: f32, w: i32, h: i32, k: f32, colour: u32) -> Pix {
    let mut p = Pix::new(w, h); if values.len() < 2 { return p; } let step = (w - 1) as f32 / (POINTS - 1) as f32; let from = (w - 1) as f32 - (values.len() - 1) as f32 * step; let (line, light) = (0.8 * k, pre(colour & 0xFF_FFFF | 0x2900_0000, 1.0)); let room = h as f32 - 2.0 * line - 1.0;
    let at = |i: usize| line + 0.5 + room * (1.0 - (values[i.min(values.len() - 1)] / top).clamp(0.0, 1.0));
    for x in from.ceil().max(0.0) as i32..w {
        let u = (x as f32 - from) / step; let (a, b) = (at(u as usize), at(u as usize + 1)); let y = a + (b - a) * u.fract(); let lean = ((b - a) / step).hypot(1.0);
        for row in 0..h { let d = row as f32 + 0.5 - y; let part = (line + 0.5 - d.abs() / lean).clamp(0.0, 1.0); let c = &mut p.px[(row * w + x) as usize]; if d > 0.0 { *c = light; } if part > 0.0 { *c = over(*c, pre(colour, part)); } }
    } p
}

impl Monitor {
    fn take(&mut self, r: Reading) {
        for (past, v) in self.past.iter_mut().zip([r.cpu, 100.0 * r.used / r.all, r.disk, r.down, r.gpu.unwrap_or(0.0)]) { past.push_back(v as f32); while past.len() > POINTS { past.pop_front(); } } self.now = Some(r); self.sort();
    }
    fn sort(&mut self) {
        let Some(r) = &self.now else { return }; let mut all: Vec<&Busy> = r.programs.iter().collect(); let key = |b: &Busy| (b.cpu * 10.0).round() as i64;
        if self.by_memory { all.sort_by_key(|b| std::cmp::Reverse(b.memory)); } else { all.sort_by_key(|b| std::cmp::Reverse((key(b), b.memory))); } self.rows = all.into_iter().take(ROWS).cloned().collect();
    }
    fn tall(&self) -> f32 { if self.now.as_ref().is_some_and(|r| r.gpu.is_none()) { TALL - 93.0 } else { TALL } }

    #[allow(clippy::too_many_arguments)] fn card(s: &Studio, k: f32, look: &Look, a: Area, name: &str, value: &str, more: Option<&str>, past: &VecDeque<f32>, top: f32) -> Layer {
        let y = a.y + if more.is_some() { 63.0 } else { 40.0 }; let h = a.y + a.h - 13.0 - y; let w = a.w - 30.0; let picture = Rc::new(chart(past, top, (w * k).round() as i32, (h * k).round() as i32, k, look.light));
        Layer::new(s, k, a, false, |p, o| {
            p.round(a.x, a.y, a.w, a.h, 18.0, Fill::One(TILE)); let m = a.y + 24.0; p.text(name, a.x + 15.0, m, &Style::plain(12.5, QUIET)); let st = Style { font: BIG, weight: 600, ..Style::plain(21.0, INK) }; p.text(value, a.x + a.w - 15.0 - s.measure(value, &st).0, m, &st); if let Some(t) = more { p.text(t, a.x + 15.0, a.y + 46.0, &quiet()); } o.picture(&picture, a.x + 15.0, y);
        })
    }
    fn row(s: &Studio, p: &Pen, o: &mut Parts, i: usize, a: Area, b: &Busy) {
        let m = a.y + a.h / 2.0; let (cpu, memory) = (format!("{:.1}%", b.cpu), size(b.memory)); o.spot(Hit::Process(i), &format!("{}, {cpu}, {memory}", b.name), a, 15.0, 0);
        if b.path.is_empty() { p.icon(0xE9D9, a.x + 21.0, m, 18.0, QUIET); } else { o.image(&b.path, a.x + 10.0, m - 11.0, 22.0); } p.text(&b.name, a.x + 45.0, m, &Style { most: a.w - 45.0 - 150.0, ..Style::plain(14.0, INK) });
        let right = |t: &str, x: f32, c: u32| { let st = Style::plain(14.0, c); p.text(t, x - s.measure(t, &st).0, m, &st); }; right(&cpu, a.x + a.w - 88.0, INK); right(&memory, a.x + a.w - 10.0, QUIET);
    }
    pub fn layers(&self, s: &Studio, look: &Look, p: &mut Panel) {
        let k = p.k; let r = self.now.clone().unwrap_or(Reading { all: 1.0, ..Default::default() }); let gb = |b: f64| b / 1073741824.0; let mut out = Vec::new(); let none = self.now.is_none(); let v = |t: String| if none { "–".to_string() } else { t }; let most = |i: usize, least: f32| self.past[i].iter().fold(least, |a, &b| a.max(b * 1.15));
        let (x2, y2) = (PAD + HALF + 8.0, PAD + 123.0); let words = |t: String| if none { String::new() } else { t }; let card = |x, y| Area::new(x, y, HALF, 115.0);
        out.push(Self::card(s, k, look, card(PAD, PAD), "Processor", &v(format!("{:.0}%", r.cpu)), Some(&words(if r.ghz > 0.0 { format!("{:.1} GHz", r.ghz) } else { String::new() })), &self.past[0], 100.0));
        out.push(Self::card(s, k, look, card(x2, PAD), "Memory", &v(format!("{:.0}%", 100.0 * r.used / r.all)), Some(&words(format!("{:.1} of {:.1} GB", gb(r.used), gb(r.all)))), &self.past[1], 100.0));
        out.push(Self::card(s, k, look, card(PAD, y2), "Disk", &v(format!("{:.0}%", r.disk)), Some(&words(speed(r.disk_speed))), &self.past[2], 100.0));
        out.push(Self::card(s, k, look, card(x2, y2), "Network", &v(bits(r.down)), Some(&words(format!("Sending {}", bits(r.up)))), &self.past[3], most(3, 100_000.0)));
        let mut y = PAD + 246.0; if none || r.gpu.is_some() { out.push(Self::card(s, k, look, Area::new(PAD, y, INNER, 85.0), "Graphics", &v(format!("{:.0}%", r.gpu.unwrap_or(0.0))), None, &self.past[4], 100.0)); y += 93.0; } y += 6.0;
        out.push(Layer::new(s, k, Area::new(PAD, y, INNER, 36.0), false, |p, o| {
            let m = y + 15.0; p.text("Sort by", PAD + 4.0, m, &heading()); let st = Style::plain(12.5, INK); let mut x = PAD + INNER; for (i, t) in [(1, "Memory"), (0, "Processor")] { let w = s.measure(t, &st).0 + 24.0; x -= w; o.spot(Hit::Sort(i), t, Area::new(x, y, w, 30.0), 13.0, if (i == 1) == self.by_memory { HOVER } else { 0 }); p.text(t, x + 12.0, m, &st); x -= 4.0; }
        })); y += 36.0;
        for (i, b) in self.rows.iter().enumerate() { let a = Area::new(PAD, y + ROW * i as f32, INNER, ROW); out.push(Layer::new(s, k, a, false, |p, o| Self::row(s, p, o, i, a, b))); } y += ROW * ROWS as f32 + 10.0;
        out.push(Layer::new(s, k, Area::new(PAD, y, INNER, 34.0), false, |p, o| {
            let m = y + 15.0; if !none { p.text(&format!("{} processes, on for {}", r.processes, since(if cfg!(test) { 11_520_000 } else { unsafe { GetTickCount64() } })), PAD + 6.0, m, &quiet()); } let st = Style::plain(12.5, INK); let w = s.measure("Task Manager", &st).0 + 24.0; o.spot(Hit::More, "Task Manager", Area::new(PAD + INNER - w, y, w, 30.0), 13.0, TILE); p.text("Task Manager", PAD + INNER - w + 12.0, m, &st);
        }));
        p.grow(self.tall()); p.fill(out);
    }
    pub fn report(&self) -> serde_json::Value { serde_json::json!({ "points": self.past[0].len(), "by_memory": self.by_memory, "rows": self.rows.iter().map(|b| serde_json::json!({ "ids": b.ids, "cpu": b.cpu, "memory": b.memory })).collect::<Vec<_>>(), "gpu": self.now.as_ref().map(|r| r.gpu), "watched": self.stop.is_some() }) }
}

/// Windows itself does not work without these, and most of them it would refuse to end anyway.
fn of_windows(path: &str) -> bool { let own = std::env::var("windir").unwrap_or("C:\\Windows".into()).to_lowercase() + "\\"; path.is_empty() || path.to_lowercase().starts_with(&own) && !path.to_lowercase().ends_with("\\notepad.exe") }
fn end(ids: &[u32], path: &str) { for &id in ids { if apps::path(id).is_some_and(|p| p.eq_ignore_ascii_case(path)) { unsafe { if let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, id) { let _ = TerminateProcess(p, 1); let _ = CloseHandle(p); } } } } } // an id can belong to another program by now

impl App {
    /// Looks once a second for as long as the page is open, beside everything else.
    pub fn monitor_ready(&mut self) {
        self.monitor_rest(); let by_memory = self.monitor.by_memory; self.monitor = Monitor { by_memory, ..Default::default() }; let stop = Arc::new(AtomicBool::new(false)); self.monitor.stop = Some(stop.clone()); let w = self.worker.clone();
        let _ = std::thread::Builder::new().stack_size(512 * 1024).spawn(move || {
            unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); } let mut v = Vitals::new(); v.look(); std::thread::sleep(Duration::from_millis(350));
            while !stop.load(Ordering::Relaxed) { let r = v.look(); let of = stop.clone(); w.say(move |a| a.monitor_news(r, &of)); for _ in 0..10 { if stop.load(Ordering::Relaxed) { break; } std::thread::sleep(Duration::from_millis(100)); } }
        });
    }
    pub fn monitor_rest(&mut self) { if let Some(s) = self.monitor.stop.take() { s.store(true, Ordering::Relaxed); self.monitor.now = None; self.monitor.rows.clear(); } }
    fn monitor_news(&mut self, r: Reading, from: &Arc<AtomicBool>) { if self.monitor.stop.as_ref().is_some_and(|s| Arc::ptr_eq(s, from)) && !self.menus.is_open() { self.monitor.take(r); self.redraw(); self.fetch_small(); } } // a row whose menu is open stays where it is
    pub fn open_monitor(&mut self, bar: usize) { self.toggle(Which::Monitor, bar, ""); }

    pub fn press_monitor(&mut self, h: Hit) { match h {
        Hit::Sort(i) => { self.monitor.by_memory = i == 1; self.monitor.sort(); self.redraw(); self.fetch_small(); }
        Hit::More => { self.dismiss(false); self.worker.open("taskmgr.exe"); }
        Hit::Process(i) => { let Some(b) = self.monitor.rows.get(i).cloned() else { return }; let name = format!("process {}", b.path); let bar = self.shown.as_ref().map_or(0, |s| s.bar); if self.menus.just_closed(&format!("{bar}{name}")) { return; } let l = self.can_do(b); self.beside(h, &name, l, 4.0); } _ => {}
    } }
    fn can_do(&self, b: Busy) -> Vec<Line> {
        let mut l = Vec::new(); if b.path.is_empty() { l.push(Line::new("Windows component", 0xE946, crate::menu::Act::None)); return l; } l.push(Line::new("Open file location", 0xE838, crate::menu::Act::Find(b.path.clone()))); if of_windows(&b.path) || b.ids.contains(&std::process::id()) { return l; }
        let open = self.apps.windows_of(&b.ids); if !open.is_empty() { l.push(Line::new("Close", 0xE711, crate::menu::Act::Close(open))); } l.push(Line::job("End task without saving", 0xE7E8, move |_| end(&b.ids, &b.path))); l
    }
}

#[cfg(test)] mod tests {
    use super::*;
    fn busy(name: &str, cpu: f64, memory: u64) -> Busy { Busy { path: format!("C:\\{name}.exe"), name: name.into(), ids: vec![1], cpu, memory } }
    #[test] fn the_busiest_come_first() { let mut m = Monitor::default(); m.take(Reading { all: 1.0, programs: vec![busy("a", 1.0, 5), busy("b", 9.0, 1), busy("c", 1.02, 9)], ..Default::default() }); let names = |m: &Monitor| m.rows.iter().map(|r| r.name.clone()).collect::<String>(); assert_eq!(names(&m), "bca"); m.by_memory = true; m.sort(); assert_eq!(names(&m), "cab"); }
    #[test] fn windows_itself_is_never_ended() { let w = std::env::var("windir").unwrap(); assert!(of_windows("") && of_windows(&format!("{w}\\explorer.exe").to_uppercase()) && !of_windows(&format!("{w}\\System32\\notepad.exe")) && !of_windows("C:\\Programs\\a.exe") && !of_windows(&format!("{w}s\\a.exe"))); }
    #[test] fn numbers_in_words() { assert_eq!(speed(2_500_000.0), "2.5 MB/s"); assert_eq!(bits(1000.0), "8 Kbit/s"); assert_eq!(size(3 << 29), "1.5 GB"); assert_eq!(since(93_600_000), "1 d 2 h"); assert_eq!(since(3_660_000), "1 h 1 min"); }
    #[test] fn a_chart_ends_at_the_right() { let v: VecDeque<f32> = [0.0, 100.0, 100.0].into(); let p = chart(&v, 100.0, 120, 40, 1.0, 0xFFFF_FFFF); assert!(p.px[..60].iter().all(|&c| c == 0)); assert!(p.px[120 + 119] >> 24 > 100 && p.px[39 * 120 + 119] >> 24 > 20); }
    #[test] #[ignore] fn pictures_of_the_monitor() {
        crate::win::register().ok(); let s = Studio::new().unwrap(); let look = crate::theme::Settings::load(std::env::temp_dir().join("clearbar-none")).look; let screen = crate::screens::Screen { id: 1, name: "x".into(), rect: windows::Win32::Foundation::RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, first: true, dpi: 120 };
        let mut m = Monitor::default(); for i in 0..60 { let w = i as f64 * 0.23; m.take(Reading { cpu: 26.0 + 13.0 * w.sin(), ghz: 3.4, used: 9.8 * 1073741824.0, all: 16.0 * 1073741824.0, disk: (14.0 * (w * 1.7).sin() + 5.0).max(0.0), disk_speed: 6.2e6, down: 2.6e6 + 1.9e6 * (w * 0.8).sin(), up: 240e3, gpu: Some(12.0 + 4.0 * (w * 2.0).cos()), processes: 214, programs: vec![busy("Sample", 11.4, 412 << 20), busy("A program with a name that is much too long to fit into its place", 4.2, 3 << 30), Busy { path: String::new(), ..busy("System", 1.6, 96 << 20) }, busy("Other", 0.3, 12 << 20)] }); }
        let mut p = Panel::new("t", (WIDE, TALL), TALL, 26.0, crate::panel::Place::Above(960, 980), &screen, &look, None, &s, false).unwrap(); m.layers(&s, &look, &mut p); p.picture(&look, &Default::default(), "monitor.bmp");
        let mut p = Panel::new("t", (WIDE, TALL), TALL, 26.0, crate::panel::Place::Above(960, 980), &screen, &look, None, &s, false).unwrap(); Monitor::default().layers(&s, &look, &mut p); p.picture(&look, &Default::default(), "monitor-first.bmp");
    }
    #[test] #[ignore] fn pictures_of_the_monitor_for_the_readme() {
        use crate::scene; let s = scene::begin(); let l = scene::look(); let icons = crate::icons::Icons::default(); let w = std::env::var("windir").unwrap(); let one = |n: &str, f: &str, cpu, mb: u64| Busy { path: format!("{w}\\{f}.exe"), name: n.into(), ids: vec![1], cpu, memory: mb << 20 };
        let mut m = Monitor::default(); for i in 0..60 { let w = i as f64 * 0.23; m.take(Reading { cpu: 24.0 + 11.0 * w.sin() + 4.0 * (w * 2.7).sin(), ghz: 3.4, used: 9.8 * 1073741824.0, all: 16.0 * 1073741824.0, disk: 9.0 + 6.0 * (w * 1.7).sin(), disk_speed: 6.2e6, down: 2.6e6 + 1.9e6 * (w * 0.8).sin(), up: 240e3, gpu: Some(12.0 + 4.0 * (w * 2.0).cos()), processes: 214, programs: vec![one("Notepad", "System32\\notepad", 11.4, 412), one("File Explorer", "explorer", 4.2, 186), one("Task Manager", "System32\\taskmgr", 1.6, 96), one("Command Prompt", "System32\\cmd", 0.8, 24), one("Character Map", "System32\\charmap", 0.3, 12)] }); }
        let mut p = scene::at("picture", (WIDE, TALL), TALL, 26.0, 600, 50, &l, &s); m.layers(&s, &l, &mut p); scene::panel(&mut p, &l, &icons, "monitor");
    }
}
