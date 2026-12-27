//! Opens and closes the panels, and passes on what is typed and pressed there.

use crate::{corner, monitor, parts, welcome, notices, options, quick::{self, Page}, top::Item, edit::{Edit, Go}, files::{self, Files}, find::{self, Hit as Found, Kind as What}, menu::{Act, Line, Spot}, panel::{Hit, Panel, Place}, search, start, win::{self, Button, Cursor}, worker::{self, Ask, Done}, App};
use std::time::{Duration, Instant};
use windows::Win32::{Foundation::*, System::{DataExchange::*, Memory::*}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Which { Search, Start, Quick, Notices, Calendar, Tray, Options, Monitor, Meter, Welcome }
impl Which { pub fn name(self) -> &'static str { match self { Which::Search => "Search", Which::Start => "Start", Which::Quick => "Quick settings", Which::Notices => "Notifications", Which::Calendar => "Calendar", Which::Tray => "Hidden icons", Which::Options => "Settings", Which::Monitor => "System monitor", Which::Meter => "Processor and memory", Which::Welcome => "Welcome to clearbar" } } }
pub struct Shown { pub which: Which, pub panel: Panel, pub bar: usize, /// Since when it waits for the keyboard. Nothing once it has had it.
    waits: Option<Instant>, asked: Instant }

fn held(k: VIRTUAL_KEY) -> bool { unsafe { GetKeyState(k.0 as i32) < 0 } }
const TEXT: u32 = 13;
fn copy(t: &str) { unsafe { if OpenClipboard(None).is_err() { return; } let _ = EmptyClipboard(); let units: Vec<u16> = t.encode_utf16().chain([0]).collect(); if let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) { let p = GlobalLock(m) as *mut u16; if !p.is_null() { std::ptr::copy_nonoverlapping(units.as_ptr(), p, units.len()); let _ = GlobalUnlock(m); let _ = SetClipboardData(TEXT, Some(HANDLE(m.0))); } } let _ = CloseClipboard(); } }
fn paste() -> Option<String> { unsafe { OpenClipboard(None).ok()?; let out = GetClipboardData(TEXT).ok().and_then(|h| { let m = HGLOBAL(h.0); let p = GlobalLock(m) as *const u16; if p.is_null() { return None; } let most = GlobalSize(m) / 2; let all = std::slice::from_raw_parts(p, most); let n = all.iter().position(|&c| c == 0).unwrap_or(most).min(4000); let s = String::from_utf16_lossy(&all[..n]); let _ = GlobalUnlock(m); Some(s) }); let _ = CloseClipboard(); out } }

impl App {
    // ---- made ready ahead of time ----

    /// The programs and the account, soon after clearbar has begun, and the icons most likely to be seen first.
    pub fn prepare(&mut self) { self.programs_soon(); self.popups_on(); self.tray_on(); self.notices_due(); if self.settings.is("Night") { self.warm(); } self.worker.aside(|| { let (n, p) = worker::who(); Some(Done::Who(n, p)) }); if std::fs::metadata(files::place(&self.settings.folder)).ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_none_or(|e| e.as_secs() > 600) { self.renew(); } self.search.ready = self.has_files(); }
    fn has_files(&self) -> bool { Files::open(&files::place(&self.settings.folder)).is_some() }
    fn programs_soon(&mut self) { if self.listed.is_none_or(|l| l.elapsed().as_secs() > 20) { self.listed = Some(Instant::now()); self.worker.aside(|| Some(Done::Programs(worker::programs()))); } }
    /// Lets a second clearbar ask Windows for new files.
    fn renew(&mut self) {
        if self.renewing || self.renewed.is_some_and(|r| r.elapsed().as_secs() < 60) { return; } (self.renewing, self.renewed) = (true, Some(Instant::now())); let folder = self.settings.folder.clone();
        self.worker.aside(move || { use std::os::windows::process::CommandExt; let code = std::env::current_exe().ok().and_then(|exe| std::process::Command::new(exe).arg("--index").arg(folder).creation_flags(0x0800_4000).spawn().ok()).and_then(|c| crate::worker::with_us(c).wait().ok()).and_then(|s| s.code()).unwrap_or(1); Some(Done::Files(code)) });
    }
    /// What the second clearbar, or another helper, has found.
    pub fn found(&mut self, d: Done) { match d {
        Done::Programs(p) => { if !p.is_empty() { self.programs = p; } self.start.apps = self.programs.clone(); self.suggest(); self.pins(); self.ready_icons(); self.redraw(); }
        Done::Recent(r) => if self.start.recent != r { self.start.recent = r; self.redraw(); }, Done::Small(k, px, p) => { self.icons.put(k, px, p); self.previews.stale(); if let Some(s) = &mut self.shown { s.panel.stale = true; } }
        Done::Who(name, face) => { self.start.name = name; if let Some(f) = &face { for b in &self.bars { let px = (32.0 * b.screen.dpi as f32 / 96.0).round() as i32; self.icons.put("face".into(), px, Some(f.resized(px, px))); } } self.start.face = face; }
        Done::Files(code) => { self.renewing = false; if code == 0 { let open = self.files.take().is_some(); files::swap(&self.settings.folder); if open { self.files = Files::open(&files::place(&self.settings.folder)); } } let ready = self.has_files() || code != 0; if ready != self.search.ready || code == 0 { self.search.ready = ready; if self.shown.as_ref().is_some_and(|s| s.which == Which::Search) { let at = self.search.chosen; self.look_up(); self.search.choose(at as i32); self.redraw(); } } }
        _ => {}
    } }
    fn dock(&self) -> Vec<Found> { self.apps.all.iter().map(|a| Found::new(&a.name, "", What::App, &a.key)).collect() }
    fn suggest(&mut self) { self.search.suggested = find::suggested(&self.programs, &self.settings.recent(), &self.dock(), 12); }
    fn pins(&mut self) { self.start.pins = match self.settings.list("StartPins") { Some(own) => own.iter().filter_map(|t| self.programs.iter().find(|p| p.target.eq_ignore_ascii_case(t)).cloned().or_else(|| self.dock().into_iter().find(|d| d.target.eq_ignore_ascii_case(t)))).collect(), None => find::suggested(&self.programs, &self.settings.recent(), &self.dock(), 18) }; }
    fn ready_icons(&mut self) { for b in &self.bars { let k = b.screen.dpi as f32 / 96.0; for h in &self.search.suggested { self.icons.get(h.icon(), (42.0 * k).round() as i32); } for h in &self.start.pins { self.icons.get(h.icon(), (40.0 * k).round() as i32); } } self.fetch_small(); }
    pub fn fetch_small(&mut self) { for (k, px) in self.icons.wanted() { if k != "face" { self.worker.ask(Ask::Small(k, px)); } } }

    // ---- opening and closing ----

    pub fn above_dock(&self, bar: usize) -> Option<Place> { let b = self.bars.get(bar)?; let r = b.screen.rect; Some(Place::Above((r.left + r.right) / 2, b.dock.bounds(&crate::dock::Kind::Start).top - (12.0 * b.screen.dpi as f32 / 96.0) as i32)) }

    /// The screen in use.
    pub fn active(&self) -> usize { let s = crate::screens::of(unsafe { GetForegroundWindow() }); self.bars.iter().position(|b| b.screen.id == s).unwrap_or(0) }
    pub fn toggle(&mut self, which: Which, bar: usize, begin: &str) {
        self.preview_close(); self.menus.close(); if let Some(s) = &self.shown { if s.which == which && s.bar == bar { self.dismiss(true); return; } } if self.lost.is_some_and(|(w, b, at)| w == which && b == bar && at.elapsed().as_millis() < 300) { self.lost = None; return; } // this very click has just closed it
        let from = self.shown.is_some(); self.dismiss(false); if !from { self.before = unsafe { GetForegroundWindow() }.0 as isize; } let (Some(b), Some(above)) = (self.bars.get(bar), self.above_dock(bar)) else { return }; let screen = b.screen.clone(); let r = screen.rect; let k = screen.dpi as f32 / 96.0; let below = |i: Item| { let a = b.top.at(i); Place::Below((a.left + a.right) / 2, a.bottom + (8.0 * k) as i32) }; let (status, bell, clock, more, meter) = (below(Item::Status), below(Item::Bell), below(Item::Clock), below(Item::More), below(Item::Meter)); if matches!(which, Which::Search | Which::Start) { self.programs_soon(); }
        let (title, size, most, radius, place) = match which {
            Which::Search => { self.search.edit.set(begin); self.files = Files::open(&files::place(&self.settings.folder)); self.search.ready = self.files.is_some() || self.search.ready && !self.renewing; self.renew(); self.suggest(); self.look_up(); let top = r.top + (((r.bottom - r.top) as f32 * 0.17) as i32).max((10.0 * k) as i32); ("clearbar search", (search::WIDE, self.search.tall()), search::MOST, 26.0, Place::Middle(top)) }
            Which::Start => { self.start.page(false); self.pins(); self.worker.aside(|| Some(Done::Recent(worker::recent()))); ("clearbar start", (start::WIDE, start::TALL), start::TALL, 28.0, above) }
            Which::Quick => { self.quick_ready(((r.bottom - r.top) as f32 / k) as i32); ("clearbar quick settings", (quick::WIDE, 300.0), quick::MOST, 26.0, status) }
            Which::Notices => { self.notices_ready(); ("clearbar notifications", (notices::WIDE, 200.0), notices::MOST, 26.0, bell) }
            Which::Calendar => { self.calendar.ready(); ("clearbar calendar", corner::DAYS, corner::DAYS.1, 26.0, clock) }
            Which::Options => ("clearbar settings", (options::WIDE, options::TALL), options::TALL, 26.0, above),
            Which::Monitor => { self.monitor_ready(); ("clearbar system monitor", (monitor::WIDE, monitor::TALL), monitor::TALL, 26.0, above) }
            Which::Meter => { self.parts.count(); ("clearbar usage", (parts::WIDE, parts::TALL), parts::TALL, 22.0, meter) }
            Which::Welcome => ("clearbar welcome", (welcome::WIDE, welcome::TALL), welcome::TALL, 26.0, above),
            Which::Tray => ("clearbar tray", (corner::ICONS, corner::icons_tall(self.tray.in_panel.len())), corner::icons_tall(self.tray.in_panel.len().max(20)), 22.0, more),
        };
        let look = &self.settings.look; let ground = Self::ground(&self.grounds, &screen); let Ok(p) = Panel::new(title, size, most, radius, place, &screen, look, ground, &self.studio, matches!(which, Which::Start | Which::Quick | Which::Notices)) else { return };
        let k = p.k; crate::menu::pressed(); self.shown = Some(Shown { which, panel: p, bar, waits: Some(Instant::now()), asked: Instant::now() }); if which == Which::Options { self.options_fill(k); if let Some(s) = &mut self.shown { s.panel.reaches = true; } } self.typed = Instant::now(); self.redraw(); if let Some(s) = &mut self.shown { s.panel.frame(0.0, &self.settings.look, &self.icons, 0.0, false); s.panel.sheet.take_keyboard(); let (x, y) = ((98.0 * s.panel.k) as i32, (52.0 * s.panel.k) as i32); if which == Which::Search { s.panel.sheet.writes_at(x, y); } } self.fetch_small(); for b in &mut self.bars { b.dock.busy = true; }
    }
    /// Sometimes Windows does not hand over the keyboard, such as while Explorer holds on to it. Then nothing tells a panel that something else was pressed, so it looks for itself.
    pub fn panel_waits(&self) -> bool { self.shown.as_ref().is_some_and(|s| s.waits.is_some()) }
    pub fn panel_look(&mut self) {
        let Some(s) = &mut self.shown else { return }; let Some(since) = s.waits else { return }; let own = s.panel.sheet.window; if unsafe { GetForegroundWindow() } == own { s.waits = None; return; }
        if crate::menu::pressed() { let mut p = POINT::default(); let mut pid = 0; unsafe { let _ = GetCursorPos(&mut p); GetWindowThreadProcessId(WindowFromPoint(p), Some(&mut pid)); } if pid != std::process::id() { self.dismiss(false); } return; }
        if since.elapsed().as_millis() < 1500 && s.asked.elapsed().as_millis() > 80 { s.asked = Instant::now(); s.panel.sheet.take_keyboard(); }
    }
    /// With `back`, the window in use before gets the keyboard again.
    pub fn dismiss(&mut self, back: bool) {
        self.no_name(); let Some(mut s) = self.shown.take() else { return }; if back && self.before != 0 && unsafe { GetForegroundWindow() } == s.panel.sheet.window { unsafe { let _ = SetForegroundWindow(crate::apps::hwnd(self.before)); } }
        s.panel.close(); self.leaving.push(s.panel); self.files = None; self.pulling = false; self.sliding = None; self.quick.editing = false; self.quick.asks = None; self.quick.edit.set(""); if s.which == Which::Options { self.options.rest(); } if s.which == Which::Monitor { self.monitor_rest(); } self.search.show(vec![]); win::cursor(Cursor::Arrow); self.icons.trim(); self.studio.rest(); for b in &mut self.bars { b.dock.busy = true; }
    }
    pub fn lost(&mut self, w: HWND) { if let Some(s) = &self.shown { if s.panel.sheet.window == w { self.lost = Some((s.which, s.bar, Instant::now())); self.dismiss(false); } } }
    pub fn redraw(&mut self) { let Some(s) = &mut self.shown else { return }; if s.which == Which::Tray { self.tray_layers(); return; } let look = &self.settings.look; match s.which { Which::Search => self.search.layers(&self.studio, look, &mut s.panel), Which::Start => self.start.layers(&self.studio, look, &mut s.panel), Which::Quick => self.quick.layers(&self.studio, look, &mut s.panel), Which::Options => self.options.layers(&self.studio, look, &mut s.panel), Which::Calendar => self.calendar.layers(&self.studio, look, &mut s.panel), Which::Tray => {} Which::Monitor => self.monitor.layers(&self.studio, look, &mut s.panel), Which::Meter => self.parts.layers(&self.studio, look, &mut s.panel), Which::Welcome => { let keys = match self.shortcut { 1 => "Alt+Space", 2 => "Ctrl+Space", 3 => "Ctrl+Shift+Space", _ => "Search icon" }; welcome::layers(&self.studio, look, keys, &mut s.panel) }
        Which::Notices => { let px = (18.0 * s.panel.k).round() as i32; let icons = &self.icons; self.notices.layers(&self.studio, look, &|t| icons.lacks(t, px), &mut s.panel); } } }
    pub fn calendar_tick(&mut self) { if self.shown.as_ref().is_some_and(|s| s.which == Which::Calendar) && self.calendar.old() { self.redraw(); } }
    fn look_up(&mut self) { let t = self.search.edit.text(); let recent = self.settings.recent(); let since = Instant::now(); self.search.show(find::find(&t, &self.programs, &recent, self.files.as_ref())); self.search.took = since.elapsed().as_secs_f32() * 1000.0; }

    // ---- what is typed ----

    /// What is being typed into right now, if anything.
    fn field(&mut self) -> Option<&mut Edit> { match self.shown.as_ref()?.which { Which::Search => Some(&mut self.search.edit), Which::Quick if self.quick.asks.is_some() => Some(&mut self.quick.edit), _ => None } }
    fn edited(&mut self) { if self.quick.asks.is_some() { self.moved_caret(); return; } if let Some(s) = &mut self.shown { s.panel.focus = None; } self.look_up(); self.moved_caret(); }
    fn moved_caret(&mut self) { self.typed = Instant::now(); if let Some(s) = &mut self.shown { s.panel.blink = true; } self.redraw(); self.fetch_small(); }
    /// Puts these words where something can be typed.
    pub fn write(&mut self, t: &str) { if let Some(e) = self.field() { e.set(t); self.edited(); } }
    pub fn letter(&mut self, w: HWND, u: u16) {
        let Some(s) = &self.shown else { return }; if s.panel.sheet.window != w || u < 32 || u == 127 { return; } self.menus.close();
        match s.which { Which::Search => if self.search.edit.unit(u) { self.edited(); }, Which::Start => if u != 32 && !(0xD800..0xE000).contains(&u) { let bar = s.bar; let t = String::from_utf16_lossy(&[u]); self.toggle(Which::Search, bar, &t); }, _ => if self.field().is_some_and(|e| e.unit(u)) { self.edited(); } }
    }
    pub fn key(&mut self, w: HWND, key: u16) {
        let (ctrl, shift) = (held(VK_CONTROL) && !held(VK_MENU), held(VK_SHIFT)); let Some(which) = self.shown.as_ref().filter(|s| s.panel.sheet.window == w).map(|s| s.which) else { return }; if !matches!(which, Which::Search | Which::Start) { self.other_key(which, VIRTUAL_KEY(key), ctrl, shift); return; } let Some(s) = &mut self.shown else { return }; let searching = which == Which::Search; let typed = searching && !self.search.edit.text().trim().is_empty(); let focus = s.panel.focus; let e = &mut self.search.edit;
        match VIRTUAL_KEY(key) {
            VK_ESCAPE => if self.menus.is_open() { self.menus.close(); } else if searching && !e.is_empty() { e.set(""); self.edited(); } else if !searching && self.start.all { self.page(false); } else { self.dismiss(true); },
            VK_TAB => { s.panel.step_to(0, 0, shift); }
            VK_RETURN | VK_SPACE if focus.is_some() && (key == VK_RETURN.0 || !searching) => if let Some(f) = focus { self.press_on(f, ctrl); },
            VK_RETURN => if searching { if let Some(f) = self.search.chosen().cloned() { self.open_found(f, ctrl); } },
            VK_DOWN | VK_UP if typed => { self.search.choose(if key == VK_DOWN.0 { 1 } else { -1 }); s.panel.focus = None; self.redraw(); self.fetch_small(); }
            VK_NEXT | VK_PRIOR if typed => { self.search.choose(if key == VK_NEXT.0 { 6 } else { -6 }); self.redraw(); self.fetch_small(); }
            VK_DOWN | VK_UP if !searching && self.start.all && focus.is_none_or(|f| matches!(f, Hit::App(_))) => { let by = if key == VK_DOWN.0 { 1 } else { -1 }; let n = self.start.apps.len() as i32; let i = match focus { Some(Hit::App(i)) => (i as i32 + by).clamp(0, n - 1), _ => 0 }; self.start.reach(i as usize); s.panel.focus = Some(Hit::App(i as usize)); self.redraw(); self.fetch_small(); }
            VK_DOWN | VK_UP => { s.panel.step_to(0, if key == VK_DOWN.0 { 1 } else { -1 }, false); }
            VK_LEFT | VK_RIGHT if !searching || focus.is_some() && !typed => { s.panel.step_to(if key == VK_RIGHT.0 { 1 } else { -1 }, 0, false); }
            VK_LEFT => { e.go(if ctrl { Go::WordLeft } else { Go::Left }, shift); self.moved_caret(); } VK_RIGHT => { e.go(if ctrl { Go::WordRight } else { Go::Right }, shift); self.moved_caret(); }
            VK_HOME if searching => { e.go(Go::Home, shift); self.moved_caret(); } VK_END if searching => { e.go(Go::End, shift); self.moved_caret(); }
            VK_BACK if searching => { e.erase(if ctrl { Go::WordLeft } else { Go::Left }); self.edited(); } VK_DELETE if searching => { e.erase(if ctrl { Go::WordRight } else { Go::Right }); self.edited(); }
            VK_A if searching && ctrl => { e.all(); self.moved_caret(); } VK_C if searching && ctrl => { let t = e.copy(); if !t.is_empty() { copy(&t); } } VK_X if searching && ctrl => { let t = e.copy(); if !t.is_empty() { copy(&t); e.put(""); self.edited(); } } VK_V if searching && ctrl => if let Some(t) = paste() { e.put(&t); self.edited(); },
            _ => {}
        }
    }

    /// In the panels at the top.
    fn other_key(&mut self, which: Which, key: VIRTUAL_KEY, ctrl: bool, shift: bool) {
        let focus = self.shown.as_ref().and_then(|s| s.panel.focus);
        if key == VK_ESCAPE { if self.menus.is_open() { self.menus.close(); } else if self.quick.asks.is_some() { self.press_quick(Hit::Cancel); } else if which == Which::Quick && self.quick.page != Page::Main { self.quick_page(Page::Main); } else if self.quick.editing { self.press_quick(Hit::Edit); } else { self.dismiss(true); } return; }
        if focus.is_none() && self.quick.asks.is_some() {
            if key == VK_RETURN { self.join_with_password(); return; } let Some(e) = self.field() else { return }; let to = if ctrl { (Go::Home, Go::End) } else { (Go::Left, Go::Right) }; // words in a password are nobody's business
            match key { VK_LEFT => e.go(to.0, shift), VK_RIGHT => e.go(to.1, shift), VK_HOME => e.go(Go::Home, shift), VK_END => e.go(Go::End, shift), VK_BACK => { e.erase(to.0); } VK_DELETE => { e.erase(to.1); } VK_A if ctrl => e.all(), VK_V if ctrl => if let Some(t) = paste() { e.put(t.lines().next().unwrap_or("")); }, VK_TAB => { if let Some(s) = &mut self.shown { s.panel.step_to(0, 0, shift); } return; } _ => return } self.moved_caret(); return;
        }
        match (key, focus) {
            (VK_TAB, _) if ctrl && which == Which::Options => { self.options_step(if shift { -1 } else { 1 }); return; } (VK_NEXT | VK_PRIOR, _) if which == Which::Options => { self.options.wheel(if key == VK_NEXT { -400.0 } else { 400.0 }); return; }
            (VK_LEFT | VK_DOWN, Some(Hit::Slide(n))) if key == VK_LEFT => { self.slide_by(n, -2); self.settle(); } (VK_RIGHT, Some(Hit::Slide(n))) => { self.slide_by(n, 2); self.settle(); }
            (VK_RETURN | VK_SPACE, Some(Hit::Slide(_))) => {} (VK_RETURN | VK_SPACE, Some(h)) => self.press_on(h, ctrl), (VK_PRIOR, _) if which == Which::Calendar => self.press_on(Hit::Previous, false), (VK_NEXT, _) if which == Which::Calendar => self.press_on(Hit::Next, false),
            _ => if let Some(s) = &mut self.shown { match key { VK_TAB => { s.panel.step_to(0, 0, shift); } VK_DOWN => { s.panel.step_to(0, 1, false); } VK_UP => { s.panel.step_to(0, -1, false); } VK_LEFT => { s.panel.step_to(-1, 0, false); } VK_RIGHT => { s.panel.step_to(1, 0, false); } _ => {} } }
        }
        if let Some((Hit::Tab(_) | Hit::Choice(..) | Hit::Switch(_) | Hit::Theme(_), s)) = self.shown.as_ref().and_then(|s| Some((s.panel.focus?, s))) { if let Some((h, a)) = s.panel.focus.and_then(|h| Some((h, s.panel.area(h)?))) { self.options.reveal(h, a); } }
    }
    /// Writes down where a slider was left.
    pub fn settle(&mut self) { let w = self.settings.value("Warmth").clone(); if !w.is_null() { self.settings.set("Warmth", w); } }

    // ---- what is pressed ----

    pub fn on_panel(&self, w: HWND) -> bool { self.shown.as_ref().is_some_and(|s| s.panel.sheet.window == w) }
    pub fn panel_move(&mut self, x: i32, y: i32) { if self.sliding.is_some() { self.slide_to(x, y); return; } let Some(s) = &mut self.shown else { return }; let old = s.panel.over; let h = s.panel.point(x, y); if s.which == Which::Quick && self.quick.editing { let (gx, gy) = s.panel.on_glass(x, y); self.drag(gx, gy); win::cursor(if h.is_some() { Cursor::Hand } else { Cursor::Arrow }); self.no_name(); return; }
        let named = h.filter(|&h| matches!(h, Hit::Tray(_)) || s.which == Which::Quick && self.quick.unsaid(h) || s.which == Which::Options && self.options.tip(h)).and_then(|h| Some((format!("{h:?}"), s.panel.name(h)?, s.panel.bounds(h)))); let bar = s.bar; let crossing = s.which == Which::Notices && h != old; if let (Some(Hit::Tray(i)), true) = (h, h != old) { let at = s.panel.bounds(Hit::Tray(i)); self.over_tray(Err(i), at); } self.name_of(bar, named); win::cursor(match h { None => Cursor::Arrow, Some(Hit::Query | Hit::Password) => Cursor::Text, _ => Cursor::Hand }); if crossing { self.redraw(); } if let (true, Some(s)) = (self.pulling, &self.shown) { let (gx, _) = s.panel.on_glass(x, y); let n = self.search.letter(gx, &self.studio); self.search.edit.at(n, true); self.moved_caret(); } }
    fn slide_to(&mut self, x: i32, y: i32) { let Some(n) = self.sliding else { return }; let Some(p) = self.shown.as_ref().and_then(|s| Some(quick::percent_at(&s.panel.area(Hit::Slide(n))?, s.panel.on_glass(x, y).0))) else { return }; self.slide(n, p); }
    pub fn panel_leave(&mut self) { if self.sliding.is_some() { return; } self.no_name(); if let Some(s) = &mut self.shown { s.panel.leave(); s.panel.pressed = None; } win::cursor(Cursor::Arrow); if self.notices_open() { self.redraw(); } }
    pub fn panel_down(&mut self, b: Button, x: i32, y: i32) { self.pops_down(); let Some(s) = &mut self.shown else { return }; let h = s.panel.point(x, y); if b != Button::Left { return; } if let Some(Hit::Slide(n)) = h { s.panel.focus = None; win::hold_pointer(Some(s.panel.sheet.window)); self.sliding = Some(n); self.slide_to(x, y); return; }
        if let (Which::Quick, Some(h)) = (s.which, h) { let (gx, gy) = s.panel.on_glass(x, y); s.panel.focus = None; s.panel.pressed = Some(h); s.panel.stale = true; if self.quick.editing { win::hold_pointer(Some(s.panel.sheet.window)); self.grab(h, gx, gy); } return; } s.panel.focus = None; s.panel.stale = true; if h == Some(Hit::Query) { let (gx, _) = s.panel.on_glass(x, y); let n = self.search.letter(gx, &self.studio); let twice = self.pressed_at.is_some_and(|p| p.elapsed().as_millis() < 400); self.pressed_at = Some(Instant::now()); if twice { self.search.edit.all(); } else { self.search.edit.at(n, held(VK_SHIFT)); self.pulling = true; } self.moved_caret(); } else { s.panel.pressed = h; } }
    pub fn panel_up(&mut self, b: Button, x: i32, y: i32) { self.pulling = false; if b == Button::Left && self.sliding.take().is_some() { win::hold_pointer(None); self.settle(); return; } if b == Button::Left && self.quick.editing { win::hold_pointer(None); self.drop_tile(); } let Some(s) = &mut self.shown else { return }; let bar = s.bar; if let (Which::Tray, Some(Hit::Tray(i))) = (s.which, s.panel.point(x, y)) { s.panel.pressed = None; s.panel.stale = true; let at = s.panel.bounds(Hit::Tray(i)); self.press_tray(bar, Err(i), b, at); return; } let was = s.panel.pressed.take(); let h = s.panel.point(x, y); s.panel.stale = true; let Some(h) = h else { return }; match b { Button::Left if was == Some(h) => self.press_on(h, held(VK_CONTROL)), Button::Right => if let Hit::Process(_) = h { self.press_on(h, false) } else { self.menu_on(h) }, _ => {} } }
    pub fn panel_wheel(&mut self, by: i32) { if let Some(s) = &self.shown { let by = by as f32 / 120.0 * 92.0; match s.which { Which::Search => self.search.wheel(by), Which::Start => self.start.wheel(by), Which::Notices => self.notices.wheel(by), Which::Options => self.options.wheel(by), Which::Calendar => { if by != 0.0 { self.press_on(if by > 0.0 { Hit::Previous } else { Hit::Next }, false); } } Which::Tray | Which::Monitor | Which::Meter | Which::Welcome => {}
        Which::Quick => { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } let y = (p.y - s.panel.rect().top) as f32 / s.panel.k; self.quick.wheel(y, by); } } } }

    fn page(&mut self, all: bool) { self.start.page(all); self.redraw(); if let Some(s) = &mut self.shown { s.panel.focus = None; s.panel.turn(if all { 26.0 } else { -26.0 }); } self.fetch_small(); }
    fn thing(&self, h: Hit) -> Option<Found> { match h { Hit::Row(i) => self.search.found.get(i), Hit::Suggested(i) => self.search.suggested.get(i), Hit::Pin(i) => self.start.pins.get(i), Hit::Recent(i) => self.start.recent.get(i), Hit::App(i) => self.start.apps.get(i), _ => None }.cloned() }
    pub fn press_on(&mut self, h: Hit, ctrl: bool) {
        if let Some(f) = self.thing(h) { self.open_found(f, ctrl); return; } let Some(s) = &self.shown else { return }; let bar = s.bar; let go = |a: &mut Self, t: &str| { a.dismiss(false); a.worker.open(t); };
        let which = s.which; match h {
            Hit::Notice(_) | Hit::Cross(_) | Hit::Clear | Hit::Allow => self.press_notice(h), Hit::Next | Hit::Previous => { let by = if h == Hit::Next { 1 } else { -1 }; self.calendar.turn(by); self.redraw(); if let Some(s) = &mut self.shown { s.panel.turn(18.0 * by as f32); } }
            Hit::Tab(_) | Hit::Choice(..) | Hit::Switch(_) | Hit::Theme(_) => self.press_option(h), Hit::Settings if which == Which::Quick => self.open_options(bar, options::Page::Look),
            _ if which == Which::Monitor => self.press_monitor(h), _ if which == Which::Meter => self.open_monitor(bar), _ if which == Which::Welcome => self.press_welcome(h),
            _ if which == Which::Quick && !matches!(h, Hit::Power | Hit::Settings) => self.press_quick(h),
            Hit::Search => self.toggle(Which::Search, bar, ""), Hit::All => self.page(true), Hit::Back => self.page(false), Hit::Settings => go(self, "ms-settings:"), Hit::Documents => go(self, "shell:Personal"), Hit::Downloads => { let d = self.downloads.clone(); go(self, &d); }
            Hit::Power | Hit::User => { let name = if h == Hit::Power { "power" } else { "user" }; if self.menus.just_closed(&format!("{bar}{name}")) { return; } let mut l = App::power().sub; if h == Hit::User { l.truncate(3); } self.beside(h, name, l, 16.0); } _ => {}
        }
    }
    pub fn beside(&mut self, h: Hit, name: &str, lines: Vec<Line>, gap: f32) { let Some(s) = &self.shown else { return }; let (at, bar) = (s.panel.bounds(h), s.bar); self.open(bar, name, lines, Spot { at, below: false, gap }); }
    fn open_found(&mut self, f: Found, ctrl: bool) {
        if f.kind == What::Sum { self.dismiss(true); copy(&f.target); return; } if ctrl && matches!(f.kind, What::File | What::Folder) { self.dismiss(false); self.worker.reveal(&f.target); return; } self.launch(&f.target, f.kind == What::App);
    }
    pub fn launch(&mut self, target: &str, program: bool) { self.dismiss(false); if program { self.settings.remember(target); } self.worker.open(target); }

    fn menu_on(&mut self, h: Hit) {
        if self.shown.as_ref().is_some_and(|s| s.which == Which::Quick) { self.quick_menu(h); return; }
        let Some(f) = self.thing(h) else { return }; let t = f.target.clone(); let mut l = Vec::new(); if matches!(f.kind, What::Sum | What::Web | What::Setting) { return; }
        l.push(Line::new("Open", 0xE8A7, if f.kind == What::App { Act::Launch(t.clone()) } else { Act::Go(t.clone()) }));
        if f.kind != What::App { l.push(Line::new("Open file location", 0xE838, Act::Find(t))); } else {
            let mut now: Vec<String> = self.start.pins.iter().map(|p| p.target.clone()).collect(); if now.is_empty() { self.pins(); now = self.start.pins.iter().map(|p| p.target.clone()).collect(); } let there = now.iter().position(|p| p.eq_ignore_ascii_case(&t));
            match there { Some(i) => { let mut less = now.clone(); less.remove(i); let mut first = less.clone(); first.insert(0, t.clone()); l.push(Line::new("Unpin from Start", 0xE77A, Act::StartPins(less))); if i > 0 { l.push(Line::new("Move to front", 0xE70E, Act::StartPins(first))); } } None => { now.push(t.clone()); l.push(Line::new("Pin to Start", 0xE718, Act::StartPins(now))); } }
            if t.contains('!') && !self.apps.find(&t).is_some_and(|a| a.pinned) { l.push(Line::new("Pin to Dock", 0xE718, Act::Dock(t))); }
        }
        self.beside(h, "item", l, 4.0);
    }
    /// The first change makes the list your own. Until then it follows what you use.
    pub fn pin_start(&mut self, all: Vec<String>) { self.settings.set("StartPins", all.into()); self.pins(); self.redraw(); self.fetch_small(); }

    // ---- time ----

    pub fn panels_busy(&self) -> bool { self.quick.slid || !self.leaving.is_empty() || self.shown.as_ref().is_some_and(|s| s.panel.busy()) || self.search.moves() || self.start.moves() || match self.shown.as_ref().map(|s| s.which) { Some(Which::Quick) => self.quick.moves(), Some(Which::Notices) => self.notices.moves(), Some(Which::Options) => self.options.moves(), _ => false } }
    /// The caret goes on and off.
    pub fn next_blink(&self) -> Option<Instant> { self.shown.as_ref().filter(|s| s.which == Which::Search || self.quick.asks.is_some())?; let n = self.typed.elapsed().as_millis() as u64 / 530 + 1; Some(self.typed + Duration::from_millis(n * 530 + 2)) }
    pub fn panels_frame(&mut self, ms: f32, t: f64, petals: bool) {
        if std::mem::take(&mut self.quick.slid) { self.tell(); self.redraw(); }
        if petals && !self.settings.look.still { if let Some(s) = &mut self.shown { if s.which == Which::Options { let over = s.panel.over; self.options.play(over, t, &mut s.panel); } } }
        if let Some(s) = &mut self.shown { let moved = match s.which { Which::Options => self.options.step(ms), Which::Search => self.search.step(ms), Which::Start => self.start.step(ms), Which::Quick => { let moved = self.quick.step(ms); self.drag_on(); moved } Which::Notices => { let (moved, over) = self.notices.step(ms); if over { self.notices_gone(); } moved } _ => false }; if moved { self.redraw(); } }
        if let Some(s) = &mut self.shown { if s.which == Which::Search || self.quick.asks.is_some() { let on = (self.typed.elapsed().as_millis() / 530).is_multiple_of(2); if on != s.panel.blink { s.panel.blink = on; s.panel.stale = true; } } if s.panel.busy() || petals && s.panel.moves() { s.panel.frame(ms, &self.settings.look, &self.icons, t, petals); } }
        for p in &mut self.leaving { p.frame(ms, &self.settings.look, &self.icons, t, false); } self.leaving.retain(|p| !p.gone()); self.fetch_small();
    }
    pub fn panel_report(&self) -> serde_json::Value { self.shown.as_ref().map_or(serde_json::Value::Null, |s| { let mut r = s.panel.report(); r["which"] = format!("{:?}", s.which).into(); r["screen"] = s.panel.screen().name.clone().into(); if s.which == Which::Search { r["text"] = self.search.edit.text().into(); } r["all"] = self.start.all.into(); r["took"] = self.search.took.into(); r["ready"] = self.search.ready.into(); r["found"] = self.search.found.iter().map(|f| serde_json::json!([f.section, f.name, f.detail])).collect(); r["chosen"] = self.search.chosen.into(); r["files"] = self.files.as_ref().map_or(0, |f| f.count()).into(); r }) }
}
