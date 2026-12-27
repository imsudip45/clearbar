//! Two small panels: the calendar, and the tray icons that are not in the line itself.

use crate::{menu::{Act, Line}, panel::{Area, Hit, Layer, Panel}, panels::Which, status::{self, date, day_number, short_time, weekday}, studio::{Fill, Studio, Style, BIG, QUIET, RULE, SMALL}, theme::Look, top::Item, App};
use std::rc::Rc;
use windows::Win32::{Foundation::*, System::SystemInformation::*, UI::Input::KeyboardAndMouse::GetDoubleClickTime};

pub const DAYS: (f32, f32) = (340.0, 434.0); pub const ICONS: f32 = 250.0; const INK: u32 = 0xFFFF_FFFF;

/// Months are counted from the year 0.
#[derive(Default)] pub struct Calendar { month: i32, shown: String }
fn first(month: i32) -> SYSTEMTIME { SYSTEMTIME { wYear: month.div_euclid(12) as u16, wMonth: month.rem_euclid(12) as u16 + 1, wDay: 1, ..Default::default() } }
/// How many days of the month before come first, and how many days this one has.
fn grid(month: i32, week: i64) -> (i64, i64, i64) { let a = first(month); let days = |m: i32| day_number(&first(m + 1)) - day_number(&first(m)); ((weekday(&a) - week).rem_euclid(7), days(month), days(month - 1)) }

impl Calendar {
    pub fn ready(&mut self) { let t = unsafe { GetLocalTime() }; self.month = t.wYear as i32 * 12 + t.wMonth as i32 - 1; self.shown = short_time(&t); }
    pub fn turn(&mut self, by: i32) { self.month = (self.month + by).clamp(1602 * 12, 9998 * 12); }
    /// True when the time it shows is no longer right.
    pub fn old(&mut self) -> bool { let now = short_time(&unsafe { GetLocalTime() }); let old = now != self.shown; self.shown = now; old }
    pub fn layers(&self, s: &Studio, look: &Look, p: &mut Panel) {
        let k = p.k; let now = unsafe { GetLocalTime() }; let week = status::first_weekday(); let (before, days, last) = grid(self.month, week); let today = if now.wYear as i32 * 12 + now.wMonth as i32 - 1 == self.month { now.wDay as i64 } else { 0 }; let cell = 300.0 / 7.0; let mut out = Vec::new(); let m = 133.0;
        out.push(Layer::new(s, k, Area::new(0.0, 0.0, DAYS.0, 112.0), false, |p, _| { p.text(&date(&now, Some("dddd, d MMMM yyyy")), 24.0, 29.5, &Style::plain(14.0, QUIET)); p.text(&self.shown, 23.0, 65.0, &Style { font: BIG, weight: 600, ..Style::plain(42.0, INK) }); p.round(20.0, 104.0, 300.0, 1.0, 0.0, Fill::One(RULE)); }));
        out.push(Layer::new(s, k, Area::new(20.0, 115.0, 306.0, 66.0), false, |p, o| {
            p.text(&date(&first(self.month), Some("MMMM yyyy")), 24.0, m, &Style { weight: 600, ..Style::plain(16.0, INK) }); for (hit, name, icon, x) in [(Hit::Previous, "Previous month", 0xE76B, 254.0), (Hit::Next, "Next month", 0xE76C, 290.0)] { o.spot(hit, name, Area::new(x, m - 18.0, 36.0, 36.0), 15.0, 0); p.icon(icon, x + 18.0, m, 15.0, INK); }
            let st = Style { font: SMALL, weight: 600, ..Style::plain(12.0, QUIET) }; for i in 0..7 { let d = SYSTEMTIME { wYear: 2024, wMonth: 1, wDay: 1 + ((week + i) % 7) as u16, ..Default::default() }; let t: String = date(&d, Some("ddd")).chars().take(2).collect(); p.text(&t, 20.0 + cell * (i as f32 + 0.5) - s.measure(&t, &st).0 / 2.0, 168.0, &st); } // that month began on a Monday
        }));
        out.push(Layer::new(s, k, Area::new(20.0, 183.0, 300.0, 230.0), true, |p, _| for i in 0..42i64 {
            let d = i - before + 1; let (n, own) = if d < 1 { (d + last, false) } else if d > days { (d - days, false) } else { (d, true) }; let (x, y) = (20.0 + cell * ((i % 7) as f32 + 0.5), 185.0 + 38.0 * ((i / 7) as f32 + 0.5)); let on = own && d == today; if on { p.round(x - 18.0, y - 18.0, 36.0, 36.0, 18.0, Fill::Metal(look.light, look.deep)); }
            let st = Style { weight: if on { 600 } else { 400 }, ..Style::plain(14.0, if on { 0xFF10_151F } else if own { INK } else { 0x73FF_FFFF }) }; let t = n.to_string(); p.text(&t, x - s.measure(&t, &st).0 / 2.0, y, &st);
        }));
        p.fill(out);
    }
}

// ---- tray icons ----

pub fn icons_tall(n: usize) -> f32 { if n == 0 { 60.0 } else { 20.0 + 46.0 * n.div_ceil(5) as f32 } }
impl App {
    /// A program sent something about its icon.
    pub fn tray_news(&mut self, n: crate::tray::News, image: Option<crate::pix::Pix>, program: (u32, String)) { if self.tray.news(n, image, program) { self.arrange_tray(); } }
    pub fn arrange_tray(&mut self) { let own = self.settings.value("TrayShown").clone(); self.tray.arrange(&own); self.tell(); if self.options.page == crate::options::Page::Tray { self.options_again(); } if self.shown.as_ref().is_some_and(|s| s.which == Which::Tray) { self.redraw(); } }
    pub fn tray_on(&mut self) { if self.tray.on || !self.settings.is("TrayIcons") { return; } self.tray.on = crate::tray::start(self.worker.clone(), self.hub); if self.tray.on { for ms in [2500, 9000] { self.after(ms, |a| a.seek_tray()); } } self.tell(); }
    /// Adds the icons nobody sent us. A little later than the rest, as programs need a moment to answer.
    fn seek_tray(&mut self) { if !self.tray.on { return; } let have = self.tray.have(); self.worker.later(move || { let f = crate::tray::seek(have); move |a: &mut App| if a.tray.on && !f.is_empty() { a.tray.add(f); a.arrange_tray(); } }); }
    pub fn tray_off(&mut self) { if self.tray.on { crate::tray::stop(); let f = self.settings.folder.clone(); self.tray = crate::tray::Tray::load(&f); self.guard_goes(); self.tell(); } }
    pub fn switch_tray(&mut self) { let on = !self.settings.is("TrayIcons"); self.settings.set("TrayIcons", on.into()); if on { self.tray_on(); } else { self.tray_off(); if self.shown.as_ref().is_some_and(|s| s.which == Which::Tray) { self.dismiss(true); } } }
    /// Looks for icons whose program has gone, and now and then for another choice in the settings of Windows.
    pub fn tray_tick(&mut self, choices: bool) { if !self.tray.on { return; } if self.tray.sweep() { self.arrange_tray(); } else if choices { let own = self.settings.value("TrayShown").clone(); if self.tray.arrange(&own) { self.tell(); if self.shown.as_ref().is_some_and(|s| s.which == Which::Tray) { self.redraw(); } } } }

    pub fn tray_layers(&mut self) {
        let Some(sh) = &mut self.shown else { return }; let n = self.tray.in_panel.len(); let k = sh.panel.k; sh.panel.grow(icons_tall(n));
        let l = Layer::new(&self.studio, k, Area::new(0.0, 0.0, ICONS, icons_tall(n)), false, |p, o| { if n == 0 { p.text("No hidden icons", 22.0, 30.0, &Style::plain(14.0, QUIET)); } for (i, key) in self.tray.in_panel.iter().enumerate() { let Some(icon) = self.tray.find(key) else { continue }; let a = Area::new(12.0 + 46.0 * (i % 5) as f32, 12.0 + 46.0 * (i / 5) as f32, 42.0, 42.0); o.spot(Hit::Tray(i), &icon.label(), a, 15.0, 0); let size = if icon.image.as_ref().is_some_and(|p| p.w <= 16) { 16.0 } else { 18.0 }; o.image(&format!("tray {} {}", icon.stamp, icon.key), a.x + (42.0 - size) / 2.0, a.y + (42.0 - size) / 2.0, size); let px = (size * k).round() as i32; if let Some(p) = &icon.image { self.icons.put(format!("tray {} {}", icon.stamp, icon.key), px, Some(p.resized(px, px))); } } });
        sh.panel.fill(vec![l]);
    }
    fn key_of(&self, item: Result<usize, usize>) -> Option<String> { match item { Ok(i) => self.tray.on_bar.get(i), Err(i) => self.tray.in_panel.get(i) }.cloned() }
    /// `item`: the number in the line, or else the one in the panel. `at` is where it is.
    pub fn press_tray(&mut self, n: usize, item: Result<usize, usize>, button: crate::win::Button, at: RECT) {
        use crate::win::Button::*; let Some(key) = self.key_of(item) else { return }; let now = unsafe { GetTickCount64() }; let double = unsafe { GetDoubleClickTime() } as u64; let twice = button == Left && self.tray.last.as_ref().is_some_and(|l| l.0 == key && now - l.1 <= double); self.tray.last = if button == Left && !twice { Some((key.clone(), now)) } else { None };
        let Some(i) = self.tray.find(&key) else { return }; i.mark(at); if i.silent() && button != Middle { if i.update() && button == Left { self.dismiss(false); self.worker.open("ms-settings:windowsupdate"); return; } let lines = self.for_unknown(&key); if item.is_ok() { self.open(n, &key, lines, crate::menu::Spot { at, below: true, gap: 0.0 }); } else if let Err(i) = item { self.beside(Hit::Tray(i), "tray", lines, 4.0); } return; }
        match button { Left => i.left(twice), Right => i.right(), Middle => i.middle() } if item.is_err() && button == Left { if twice { self.dismiss(false); } else { let turn = self.tray.last.clone(); self.after(double + 30, move |a| if a.tray.last == turn && a.shown.as_ref().is_some_and(|s| s.which == Which::Tray) { a.dismiss(false); }); } } // after one click the panel stays for as long as a second may follow
    }
    /// Until we have heard how a program wants its clicks, we offer what its icon stands for.
    fn for_unknown(&self, key: &str) -> Vec<Line> { let Some(i) = self.tray.find(key) else { return vec![] }; if i.update() { return vec![Line::new("Windows Update", 0xE777, Act::Go("ms-settings:windowsupdate".into()))]; } let label = i.label(); let word = label.split(' ').next().unwrap_or("").to_lowercase(); let mut l: Vec<Line> = self.programs.iter().filter(|p| word.len() > 1 && p.name.to_lowercase().split(' ').any(|w| w == word)).take(4).map(|p| Line::new(&p.name, 0xE8A7, Act::Launch(p.target.clone()))).collect(); if l.is_empty() { l.push(Line::new(&label, 0xE946, Act::None)); } l }
    pub fn over_tray(&mut self, item: Result<usize, usize>, at: RECT) { if let Some(i) = self.key_of(item).and_then(|k| self.tray.find(&k)) { i.mark(at); i.over(); } }
    pub fn tray_shown(&self) -> Option<Vec<(u64, Rc<crate::pix::Pix>)>> { if !self.tray.on { return None; } Some(self.tray.on_bar.iter().filter_map(|k| { let i = self.tray.find(k)?; Some((i.stamp, i.image.clone()?)) }).collect()) }
    pub fn tray_report(&self) -> serde_json::Value { serde_json::json!({ "on": self.tray.on, "bar": self.tray.on_bar.iter().filter_map(|k| self.tray.find(k)).map(|i| i.label()).collect::<Vec<_>>(), "panel": self.tray.in_panel.iter().filter_map(|k| self.tray.find(k)).map(|i| i.label()).collect::<Vec<_>>(), "places": (0..self.tray.on_bar.len()).map(|n| { let a = self.bars[self.main_bar()].top.at(Item::Tray(n)); [(a.left + a.right) / 2, (a.top + a.bottom) / 2] }).collect::<Vec<_>>(), "all": self.tray.all.len() }) }
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn months_begin_on_the_right_day() { let m = |y: i32, n: i32| y * 12 + n - 1; assert_eq!(grid(m(2026, 12), 0), (1, 31, 30)); assert_eq!(grid(m(2026, 12), 6), (2, 31, 30)); assert_eq!(grid(m(2024, 2), 0), (3, 29, 31)); assert_eq!(grid(m(2027, 1), 0), (4, 31, 31)); assert_eq!((first(m(2027, 1)).wYear, first(m(2027, 1)).wMonth), (2027, 1)); }
    #[test] #[ignore] fn pictures_of_the_calendar() {
        let _ = crate::win::register(); let s = Studio::new().unwrap(); let look = crate::theme::Settings::load(std::env::temp_dir().join("none such")).look; let icons = crate::icons::Icons::default(); for (k, dpi) in [("1", 96), ("125", 120)] { let screen = crate::screens::Screen { rect: RECT { left: -20000, top: 0, right: -18080, bottom: 1080 }, dpi, ..crate::screens::all().remove(0) };
            let mut p = Panel::new("picture", DAYS, DAYS.1, 26.0, crate::panel::Place::At(-19500, 40), &screen, &look, None, &s, false).unwrap(); let mut c = Calendar::default(); c.ready(); c.layers(&s, &look, &mut p); p.picture(&look, &icons, &format!("calendar-{k}.bmp")); }
    }
    #[test] fn rows_of_five() { assert_eq!([0, 1, 5, 6].map(icons_tall), [60.0, 66.0, 66.0, 112.0]); }
    #[test] #[ignore] fn pictures_of_the_calendar_for_the_readme() { use crate::scene; let s = scene::begin(); let l = scene::look(); let mut p = scene::at("picture", DAYS, DAYS.1, 26.0, 1290, 70, &l, &s); let mut c = Calendar::default(); c.ready(); c.layers(&s, &l, &mut p); scene::panel(&mut p, &l, &Default::default(), "calendar"); }
}
