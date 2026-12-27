//! Glass in place of two things Windows shows by itself: new notifications, and the level when a volume or brightness key is pressed.
//! Windows still decides whether and when. Its own window only goes out of sight, and stays when we have nothing to put in its place.
//! So Do not disturb and the choices for each program count as before, and without clearbar all is as it was.

use crate::{apps::{class, hwnd, path, text}, dock::Kind, notices::{self, Notice}, panel::{Area, Hit, Layer, Panel, Place}, panels::Which, status::sound_icon, studio::{Fill, Studio, Style, QUIET, SMALL}, theme::Look, App};
use std::{collections::HashSet, time::{Duration, Instant}};
use windows::Win32::{Foundation::*, Globalization::GetUserDefaultUILanguage, Graphics::Dwm::*, System::SystemInformation::GetTickCount64, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

const AWAY: i32 = -32000; const KEYS: [u16; 3] = [0xAD, 0xAE, 0xAF]; const WIDE: f32 = 380.0; const INK: u32 = 0xFFFF_FFFF;
fn now() -> u64 { unsafe { GetTickCount64() } }
struct Toast { panel: Panel, notice: Notice, until: u64, born: u64, original: bool, over: bool }
#[derive(Default)] pub struct Popups {
    on: bool, ready: bool, level: Option<Panel>, level_end: u64, /// The name of what the pointer rests on, for things without words.
    tip: Option<Panel>, named: Option<String>, tip_turn: u32, volume: Option<(i32, bool)>, volume_at: u64, light: i32, light_at: u64, shown_at: u64, toast: isize, toast_place: RECT, flyout: isize, flyout_place: RECT, flyout_at: u64, hold: Option<Instant>, hold_until: u64,
    known: HashSet<u32>, looking: bool, look_at: u64, shown: Vec<Toast>, going: Vec<Panel>, /// Windows shows several one after the other in the same window, long after we have shown them all. This many are still to come.
    owed: i32, came_at: u64, gone_at: u64, left: isize, life: Option<Instant>, corner: (i32, i32),
}

fn place(h: isize) -> RECT { let mut r = RECT::default(); unsafe { let _ = GetWindowRect(hwnd(h), &mut r); } r }
fn there(h: isize) -> bool { let mut c = 0u32; unsafe { IsWindowVisible(hwnd(h)).as_bool() && DwmGetWindowAttribute(hwnd(h), DWMWA_CLOAKED, &mut c as *mut _ as *mut _, 4).is_ok() && c == 0 } }
fn move_to(h: isize, x: i32, y: i32) { unsafe { let _ = SetWindowPos(hwnd(h), None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); } }
fn send_away(h: isize) { let r = place(h); if r.left > AWAY { move_to(h, AWAY, r.top); } }
fn is_toast(h: isize) -> bool { let mut pid = 0; unsafe { GetWindowThreadProcessId(hwnd(h), Some(&mut pid)); } path(pid).is_some_and(|p| p.to_lowercase().ends_with("\\shellexperiencehost.exe")) && (text(hwnd(h)) == "New notification" || unsafe { GetUserDefaultUILanguage() } & 0x3FF != 9 && unsafe { GetForegroundWindow() } != hwnd(h)) } // other windows of the same program open because somebody wants to use them, and come to the front
/// The small one with a level. The same kind of window also shows the open windows on Alt+Tab, which is much larger.
fn is_flyout(h: isize) -> bool { let r = place(h); let (w, t) = (r.right - r.left, r.bottom - r.top); w > 60 && w < 620 && t > 20 && t < 170 }
/// Whether a window that has just appeared could be one of the two.
pub fn could_be(h: HWND) -> bool { matches!(class(h).as_str(), "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow") }

impl Popups {
    /// The level display is made anew next time, in the look that was chosen since.
    pub fn new_look(&mut self) { if self.level_end == 0 { self.level = None; } }
    pub fn next(&self) -> Option<Instant> { [self.hold, self.life, if self.level.is_some() && self.level_end > 0 { Some(Instant::now() + Duration::from_millis(self.level_end.saturating_sub(now()))) } else { None }].into_iter().flatten().min() }
    pub fn busy(&self) -> bool { self.tip.as_ref().is_some_and(|t| t.busy()) || !self.going.is_empty() || self.level.as_ref().is_some_and(|l| l.busy()) || self.shown.iter().any(|t| t.panel.busy()) }
    pub fn toasts(&self) -> impl Iterator<Item = &Panel> { self.shown.iter().map(|t| &t.panel) }
    pub fn moves(&self) -> bool { self.level.as_ref().is_some_and(|l| l.moves()) || self.shown.iter().any(|t| t.panel.moves()) }
}

/// Fills a toast, and gives its height.
fn fill(s: &Studio, k: f32, n: &Notice, original: bool, bell: bool) -> (Vec<Layer>, f32) {
    let head = Style { font: SMALL, most: 236.0, ..Style::plain(12.5, QUIET) }; let title = Style { weight: 600, ..Style::plain(15.0, INK) }; let body = Style::plain(13.5, QUIET); let inner = WIDE - 36.0; let (a, b) = (s.lines(&n.title, inner, &title, 2), s.lines(&n.body, inner, &body, 4)); let low = 44.0 + 20.0 * a.len() as f32 + if b.is_empty() { 0.0 } else { 4.0 + 19.0 * b.len() as f32 }; let h = low + 16.0;
    let l = Layer::new(s, k, Area::new(0.0, 0.0, WIDE, h), false, |p, o| {
        o.still(Hit::Toast, &n.title, Area::new(0.0, 0.0, WIDE, h)); let m = 25.0; match n.target().filter(|_| !bell) { Some(t) => o.image(&t, 18.0, m - 9.0, 18.0), None => p.icon(0xEA8F, 26.0, m, 16.0, INK) } p.text(&n.app, 46.0, m, &head); let mut x = WIDE - 42.0; o.spot(Hit::Cross(0), "Close", Area::new(x, 10.0, 30.0, 30.0), 15.0, 0); p.icon(0xE711, x + 15.0, m, 12.0, INK); if original { x -= 30.0; o.spot(Hit::Original, "Show actions", Area::new(x, 10.0, 30.0, 30.0), 15.0, 0); p.icon(0xE712, x + 15.0, m, 12.0, INK); }
        for (i, t) in a.iter().enumerate() { p.text(t, 18.0, 54.0 + 20.0 * i as f32, &Style { most: inner, ..title }); } let y = 44.0 + 20.0 * a.len() as f32 + 4.0; for (i, t) in b.iter().enumerate() { p.text(t, 18.0, y + 9.5 + 19.0 * i as f32, &Style { most: inner, ..body }); }
    }); (vec![l], h)
}
fn level(s: &Studio, look: &Look, k: f32, icon: u16, percent: i32) -> Vec<Layer> { const LONG: f32 = 170.0; vec![Layer::new(s, k, Area::new(0.0, 0.0, 296.0, 54.0), false, |p, _| { let x = (296.0 - 21.0 - 16.0 - LONG - 10.0 - 34.0) / 2.0; p.icon(icon, x + 10.5, 27.0, 21.0, INK); let t = x + 37.0; p.round(t, 24.0, LONG, 6.0, 3.0, Fill::One(0x26FF_FFFF)); if percent > 0 { p.round(t, 24.0, (LONG * percent as f32 / 100.0).max(6.0), 6.0, 3.0, Fill::Metal(look.light, look.deep)); } let st = Style { weight: 600, ..Style::plain(14.0, INK) }; let w = percent.to_string(); p.text(&w, t + LONG + 44.0 - s.measure(&w, &st).0, 27.0, &st); })] }

impl App {
    pub fn popups_on(&mut self) {
        let on = self.settings.or("Popups", true); if on == self.pops.on { return; } self.pops.on = on; if !on { self.popups_off(); return; } for k in KEYS { unsafe { let _ = RegisterHotKey(Some(self.hub), k as i32, HOT_KEY_MODIFIERS(0), k as u32); } }
        self.pops.volume = self.sound.read(); self.pops.light = -1; crate::win::watch_light(self.hub); self.worker.later(|| { let n = notices::read(); move |a: &mut App| { a.pops.known.extend(n.into_iter().flatten().map(|n| n.id)); a.pops.ready = a.pops.on; } });
    }
    /// Gives everything back to Windows.
    pub fn popups_off(&mut self) { for k in KEYS { unsafe { let _ = UnregisterHotKey(Some(self.hub), k as i32); } } self.give_back(true); self.give_back(false); self.pops.on = false; self.pops.ready = false; self.pops.shown.clear(); self.pops.going.clear(); self.pops.level = None; }

    // ---- volume and brightness ----

    /// One of the volume keys. True if it was ours.
    pub fn volume_key(&mut self, id: i32) -> bool {
        if !KEYS.iter().any(|k| *k as i32 == id) { return false; } let Some((mut v, mut silent)) = self.sound.read() else { return true };
        if id == 0xAD { silent = !silent; self.sound.mute(silent); } else { v = (v + if id == 0xAF { 2 } else { -2 }).clamp(0, 100); if silent && id == 0xAF { silent = false; self.sound.mute(false); } self.volume_to(v); }
        self.pops.volume = self.sound.read(); self.tell(); self.quick_tick(); self.show_level(sound_icon(Some((v, silent))), if silent { 0 } else { v }); true
    }
    /// Windows tells how bright the screen is, at first and after each change.
    pub fn light(&mut self, n: i32) { let p = &mut self.pops; if p.light >= 0 && n != p.light { p.light_at = now(); } p.light = n; if now() - p.flyout_at < 1500 { self.show_level(0xE706, n); } } // the key's own window came first
    fn show_level(&mut self, icon: u16, percent: i32) {
        self.pops.shown_at = now(); self.pops.level_end = now() + 1700; let n = self.active(); let Some(b) = self.bars.get(n) else { return }; let look = &self.settings.look; let k = b.screen.dpi as f32 / 96.0; let r = b.screen.rect; let (w, h) = ((296.0 * k) as i32, (54.0 * k) as i32); let y = b.dock.bounds(&Kind::Start).top - (14.0 * k) as i32 - h;
        if self.pops.level.as_ref().is_none_or(|l| l.screen().id != b.screen.id) { self.pops.level = Panel::new("clearbar level", (296.0, 54.0), 54.0, 27.0, Place::At((r.left + r.right - w) / 2, y), &b.screen, look, Self::ground(&self.grounds, &b.screen), &self.studio, true).ok(); if let Some(l) = &mut self.pops.level { l.comes = (0.0, 14.0); l.goes = (0.0, 12.0); l.times = (230.0, 320.0); l.sheet.through(); } }
        if let Some(l) = &mut self.pops.level { l.back_in(); l.fill(level(&self.studio, look, l.k, icon, percent)); }
    }
    fn end_level(&mut self) { if self.pops.level_end > 0 && now() >= self.pops.level_end { self.pops.level_end = 0; if let Some(l) = &mut self.pops.level { l.close(); } } }

    // ---- the windows of Windows ----

    /// A window has just appeared, somewhere in Windows.
    pub fn seen(&mut self, h: HWND) { let p = &self.pops; let w = h.0 as isize; if !p.on || !p.ready || !unsafe { IsWindowVisible(h) }.as_bool() { return; } if w == p.toast || w == p.flyout { self.hold(); return; } match class(h).as_str() { "Windows.UI.Core.CoreWindow" if w != p.toast && w != p.left && is_toast(w) && there(w) => self.toast_came(w), "XamlExplorerHostIslandWindow" if w != p.flyout && is_flyout(w) => self.flyout_came(w), _ => {} } }
    fn flyout_came(&mut self, h: isize) {
        let t = now(); self.pops.flyout_at = t; let v = self.sound.read(); let p = &mut self.pops; let louder = v.is_some() && (v != p.volume || t - p.volume_at < 1500); let lighter = t - p.light_at < 1500; if !louder && !lighter && t - p.shown_at > 2500 { return; } // about something else, such as flight mode
        p.flyout = h; p.flyout_place = place(h); if louder { p.volume = v; self.tell(); if let Some((l, m)) = v { self.show_level(sound_icon(v), if m { 0 } else { l }); } } else if lighter { let l = self.pops.light; self.show_level(0xE706, l); } else { p.level_end = t + 1700; } self.keep(3000);
    }
    fn keep(&mut self, ms: u64) { self.pops.hold_until = self.pops.hold_until.max(now() + ms); self.hold(); }
    /// Windows places its window again while it opens.
    fn hold(&mut self) {
        let p = &mut self.pops; if p.flyout != 0 { if there(p.flyout) { send_away(p.flyout); } else { p.flyout = 0; } } if p.toast != 0 { if there(p.toast) { let r = place(p.toast); if r.left > AWAY && r.bottom > r.top { p.toast_place = r; } send_away(p.toast); } else { p.toast = 0; p.gone_at = now(); } }
        p.hold = if p.flyout == 0 && p.toast == 0 { p.hold_until = 0; None } else { Some(Instant::now() + Duration::from_millis(if now() < p.hold_until { 15 } else { 60 })) };
    }
    fn give_back(&mut self, toast: bool) { let p = &mut self.pops; let (h, r) = if toast { (std::mem::take(&mut p.toast), p.toast_place) } else { (std::mem::take(&mut p.flyout), p.flyout_place) }; if h != 0 && r.right > r.left { move_to(h, r.left, r.top); } }

    // ---- notifications ----

    fn toast_came(&mut self, h: isize) { let t = now(); let p = &mut self.pops; if t - p.gone_at > 4000 { p.owed = 0; } p.toast = h; p.came_at = t; p.toast_place = place(h); self.keep(1500); self.pops.life = Some(Instant::now()); self.look_new(Some((h, 0))); }
    /// Looks for new ones. `trying` is the window of Windows this is about, and how often it was tried.
    fn look_new(&mut self, trying: Option<(isize, u32)>) {
        if self.pops.looking { if let Some((h, n)) = trying { self.after(50, move |a| a.not_yet(h, n)); } return; } self.pops.looking = true; self.pops.look_at = now();
        self.worker.later(move || { let all = notices::read(); move |a: &mut App| { a.pops.looking = false; let mut fresh: Vec<Notice> = all.into_iter().flatten().filter(|n| a.pops.known.insert(n.id)).collect(); fresh.sort_by_key(|n| n.when); let some = a.pops.on && !fresh.is_empty(); if some { a.pops.owed += fresh.len() as i32; let from = fresh.len().saturating_sub(3); for n in fresh.drain(from..) { a.show_toast(n); } a.look_notices(); } if let Some((h, n)) = trying { if some { a.pops.owed -= 1; } else { a.not_yet(h, n); } } } });
    }
    fn not_yet(&mut self, h: isize, n: u32) { if self.pops.toast != h { return; } if self.pops.owed > 0 { self.pops.owed -= 1; return; } if n < 8 { self.after(50, move |a| if a.pops.toast == h { a.look_new(Some((h, n + 1))) }); return; } self.give_back(true); self.pops.left = h; } // not one that Windows lets us read: its own window shows it

    fn show_toast(&mut self, n: Notice) {
        while self.pops.shown.len() >= 3 { let mut t = self.pops.shown.remove(0); t.panel.close(); self.pops.going.push(t.panel); } let Some(b) = self.bars.get(self.main_bar()) else { return }; let k = b.screen.dpi as f32 / 96.0; let (layers, h) = fill(&self.studio, k, &n, false, false); let mut secs = 5i32; unsafe { let _ = SystemParametersInfoW(SPI_GETMESSAGEDURATION, 0, Some(&mut secs as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); } if !(5..=300).contains(&secs) { secs = 5; }
        let (x, y) = self.toast_corner(); let b = &self.bars[self.main_bar()]; let Ok(mut p) = Panel::new("clearbar toast", (WIDE, h), h, 22.0, Place::At(x, y), &b.screen, &self.settings.look, Self::ground(&self.grounds, &b.screen), &self.studio, true) else { return }; p.comes = (44.0, 0.0); p.goes = (72.0, 0.0); p.times = (230.0, 320.0); p.fill(layers);
        if crate::access::wanted() { crate::access::announce(p.sheet.window, &format!("{}: {}. {}", n.app, n.title, n.body)); } self.pops.shown.push(Toast { panel: p, notice: n, until: now() + secs as u64 * 1000, born: now(), original: false, over: false }); self.arrange_toasts(); self.fetch_small(); self.pops.life = Some(Instant::now() + Duration::from_millis(250));
    }
    /// The one on the main screen.
    pub fn main_bar(&self) -> usize { self.bars.iter().position(|b| b.screen.first).unwrap_or(0) }
    /// Where new notifications go: below the line at the top, and beside a panel that is open there.
    fn toast_corner(&self) -> (i32, i32) { let b = &self.bars[self.main_bar()]; let k = b.screen.dpi as f32 / 96.0; let r = b.screen.rect; let y = if b.top.covered { r.top + (16.0 * k) as i32 } else { b.top.at(crate::top::Item::Clock).bottom + (10.0 * k) as i32 }; let mut right = r.right - (16.0 * k) as i32; let w = (WIDE * k) as i32; if let Some(s) = &self.shown { let p = s.panel.rect(); if s.bar == self.main_bar() && !matches!(s.which, Which::Search | Which::Start | Which::Options) && p.right > right - w && p.left > r.left + (420.0 * k) as i32 { right = right.min(p.left - (12.0 * k) as i32); } } (right - w, y) }
    /// The newest on top.
    fn arrange_toasts(&mut self) { if self.bars.is_empty() { return; } let (x, mut y) = self.toast_corner(); self.pops.corner = (x, y); for t in self.pops.shown.iter_mut().rev() { t.panel.move_to(x, y); y += ((t.panel.high() + 10.0) * t.panel.k) as i32; } }
    fn drop_toast(&mut self, i: usize) { if i >= self.pops.shown.len() { return; } let mut t = self.pops.shown.remove(i); t.panel.close(); self.pops.going.push(t.panel); let ms = (190.0 * self.settings.look.time) as u64; self.after(ms, |a| a.arrange_toasts()); } // the others close up once it has made way
    fn live(&mut self) {
        let t = now(); let still = self.pops.toast != 0; if !self.pops.shown.is_empty() && !self.bars.is_empty() && self.toast_corner() != self.pops.corner { self.arrange_toasts(); } let last = self.pops.shown.len(); let (owed, came) = (self.pops.owed, self.pops.came_at); let mut end = Vec::new(); // a panel came or went
        for i in 0..last { let bell = self.pops.shown[i].notice.target().is_none_or(|g| self.icons.lacks(&g, (18.0 * self.pops.shown[i].panel.k).round() as i32)); let w = &mut self.pops.shown[i]; let original = still && owed <= 0 && i + 1 == last && w.born.abs_diff(came) < 2000; if original != w.original || bell && w.notice.target().is_some() && !w.over { w.original = original; let (l, _) = fill(&self.studio, w.panel.k, &w.notice, original, bell); w.panel.fill(l); } if w.over { w.until = w.until.max(t + 1500); } else if t > w.until && !original { end.push(i); } } // an alarm or a call stays for as long as Windows keeps it
        for i in end.into_iter().rev() { self.drop_toast(i); } if still && t - self.pops.look_at > 700 { self.look_new(None); } // the next one uses the same window
        self.pops.life = if self.pops.shown.is_empty() && self.pops.toast == 0 { None } else { Some(Instant::now() + Duration::from_millis(250)) };
    }
    pub fn popups_due(&mut self) { let n = Instant::now(); if self.pops.hold.is_some_and(|h| h <= n) { self.hold(); } if self.pops.life.is_some_and(|l| l <= n) { self.live(); } self.end_level(); }
    /// Once a second. A window that was left to Windows has gone.
    pub fn popups_tick(&mut self) { if !self.pops.on { return; } let v = self.sound.read(); if v != self.pops.volume { self.pops.volume = v; self.pops.volume_at = now(); } if self.pops.left != 0 && !there(self.pops.left) { self.pops.left = 0; } }

    pub fn popups_frame(&mut self, ms: f32, t: f64, petals: bool) {
        let look = &self.settings.look; let p = &mut self.pops; for w in &mut p.shown { if w.panel.busy() || petals { w.panel.frame(ms, look, &self.icons, t, petals); } } for w in &mut p.going { w.frame(ms, look, &self.icons, t, false); } p.going.retain(|w| !w.gone());
        if let Some(t) = &mut p.tip { if t.busy() { t.frame(ms, look, &self.icons, 0.0, false); } }
        if let Some(l) = &mut p.level { if l.busy() || petals { l.frame(ms, look, &self.icons, t, petals); } if l.gone() { p.level = None; } }
    }
    /// The pointer came over something, or left it. `id` tells one from another.
    pub fn name_of(&mut self, n: usize, what: Option<(String, String, RECT)>) {
        let p = &mut self.pops; if p.named.as_deref() == what.as_ref().map(|w| w.0.as_str()) { return; } p.tip_turn += 1; if let Some(mut t) = p.tip.take() { t.close(); p.going.push(t); } p.named = what.as_ref().map(|w| w.0.clone());
        if let Some((_, text, at)) = what { let turn = p.tip_turn; if !text.trim().is_empty() { self.after(480, move |a| if a.pops.tip_turn == turn && !a.menus.is_open() { a.show_name(n, &text, at); }); } }
    }
    /// Something was pressed. Its name goes, and does not come again until the pointer has been elsewhere.
    pub fn pops_down(&mut self) { let p = &mut self.pops; p.tip_turn += 1; if let Some(mut t) = p.tip.take() { t.close(); p.going.push(t); } }
    pub fn no_name(&mut self) { self.name_of(0, None); }
    fn show_name(&mut self, n: usize, text: &str, at: RECT) {
        let Some(b) = self.bars.get(n) else { return }; let k = b.screen.dpi as f32 / 96.0; let st = Style { most: 320.0, ..Style::plain(13.0, INK) }; let text = text.lines().next().unwrap_or(""); let w = (self.studio.measure(text, &st).0 + 24.0).ceil(); let r = b.screen.rect; let edge = (8.0 * k) as i32; let long = (w * k) as i32;
        let x = ((at.left + at.right - long) / 2).clamp(r.left + edge, (r.right - edge - long).max(r.left + edge)); let y = at.bottom + (6.0 * k) as i32; let Ok(mut p) = Panel::new("clearbar name", (w, 30.0), 30.0, 10.0, Place::At(x, y), &b.screen, &self.settings.look, Self::ground(&self.grounds, &b.screen), &self.studio, false) else { return };
        p.comes = (0.0, -4.0); p.goes = (0.0, 0.0); p.times = (140.0, 110.0); p.sheet.through(); let k = p.k; p.fill(vec![Layer::new(&self.studio, k, Area::new(0.0, 0.0, w, 30.0), false, |p, _| { p.text(text, 12.0, 15.0, &st); })]); self.pops.tip = Some(p);
    }
    pub fn on_toast(&self, w: HWND) -> Option<usize> { self.pops.shown.iter().position(|t| t.panel.sheet.window == w) }
    pub fn toast_move(&mut self, i: usize, x: i32, y: i32) { let t = &mut self.pops.shown[i]; t.over = true; t.panel.point(x, y); crate::win::cursor(crate::win::Cursor::Hand); }
    pub fn toast_leave(&mut self, i: usize) { let t = &mut self.pops.shown[i]; t.over = false; t.panel.leave(); crate::win::cursor(crate::win::Cursor::Arrow); }
    pub fn toast_up(&mut self, i: usize, x: i32, y: i32) { if let Some(h) = self.pops.shown[i].panel.point(x, y) { self.toast_press(i, h); } }
    pub fn toast_press(&mut self, i: usize, h: Hit) {
        match Some(h) { Some(Hit::Cross(_)) => self.drop_toast(i), Some(Hit::Original) => { self.give_back(true); self.drop_toast(i); } Some(Hit::Toast) => { let n = self.pops.shown[i].notice.clone(); let k = self.pops.shown[i].panel.k; let there = n.target().is_some_and(|t| !self.icons.lacks(&t, (18.0 * k).round() as i32)); let popup = self.pops.toast; self.drop_toast(i); self.follow_notice(n, there, popup); } _ => {} }
    }
    pub fn popups_report(&self) -> serde_json::Value { let p = &self.pops; let r = |q: &Panel| { let a = q.rect(); serde_json::json!([a.left, a.top, a.right, a.bottom]) }; serde_json::json!({ "on": p.on, "ready": p.ready, "toasts": p.shown.iter().map(|t| r(&t.panel)).collect::<Vec<_>>(), "level": p.level.as_ref().map(&r), "name": p.tip.is_some(), "holds": [p.toast != 0, p.flyout != 0], "known": p.known.len() }) }
}

#[cfg(test)] mod readme {
    use super::*;
    #[test] #[ignore] fn pictures_of_pop_ups_for_the_readme() {
        use crate::scene; let s = scene::begin(); let l = scene::look(); let icons = crate::icons::Icons::default(); let n = Notice { id: 1, app: "Mail".into(), app_id: String::new(), title: "Sam Taylor".into(), body: "Are we still on for lunch tomorrow? I found a new place by the river.".into(), when: now() }; let (layers, h) = fill(&s, scene::K, &n, false, false);
        let mut p = scene::at("picture", (WIDE, h), h, 22.0, 1290, 70, &l, &s); p.fill(layers); scene::panel(&mut p, &l, &icons, "toast"); let mut p = scene::at("picture", (296.0, 54.0), 54.0, 27.0, 740, 880, &l, &s); p.fill(level(&s, &l, scene::K, 0xE767, 40)); scene::panel(&mut p, &l, &icons, "level");
    }
}
