//! One line across the top of a screen: at the left the menu of clearbar and the name of the program in front there,
//! at the right the status and the clock. Windows end below it.

use crate::{glass::{self, Ground}, ornament::Ornament, parts::State, pix::{Pix, Round}, screens::{wide, Screen, Strip}, status::{battery_icon, sound_icon, Net}, studio::{Fill, Studio, Style, QUIET, TEXT, TILE}, theme::Look, win::Sheet};
use std::rc::Rc;
use windows::{core::Result, Win32::{Foundation::*, UI::Shell::ABE_TOP}};

const TALL: f32 = 28.0; const INK: u32 = 0xFFFF_FFFF;
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Item { Tray(usize), More, Meter, Timer, Logo, Status, Search, Bell, Clock }
/// Everything it tells. Drawn again only when some of it is new.
#[derive(Clone, PartialEq, Debug)] pub struct Facts { pub meter: Option<(i32, i32)>, pub timer: Option<(String, State)>, pub unread: bool, /// The icons of programs in the background, while they are switched on. The numbers tell which are new.
    pub tray: Option<Vec<Shot>>, pub name: String, pub battery: Option<(i32, bool)>, pub net: Net, pub sound: Option<(i32, bool)>, pub clock: [String; 3] }

#[derive(Clone)] pub struct Shot(pub u64, pub Rc<Pix>);
impl std::fmt::Debug for Shot { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{}", self.0) } }
impl PartialEq for Shot { fn eq(&self, o: &Shot) -> bool { self.0 == o.0 } }

pub struct Top { strip: Strip, pub sheet: Sheet, screen: Screen, k: f32, field: Pix, front: Pix, seen: Vec<bool>, words: Pix, time: (Pix, i32), facts: Option<Facts>, items: Vec<(Item, f32, f32, f32)>, over: Option<Item>, ornament: Option<Ornament>, clock_wide: f32, pub covered: bool }

impl Top {
    pub fn new(screen: &Screen) -> Result<Top> { let sheet = Sheet::new("clearbar top")?; let strip = Strip::new(sheet.window, ABE_TOP); Ok(Top { sheet, strip, screen: screen.clone(), k: 1.0, field: Pix::default(), front: Pix::default(), seen: vec![], words: Pix::default(), time: Default::default(), facts: None, items: vec![], over: None, ornament: None, clock_wide: 0.0, covered: false }) }

    /// To its place, after the screen, the size, the theme or the wallpaper has changed.
    pub fn lay(&mut self, screen: &Screen, look: &Look, ground: Option<&Ground>, studio: &Studio) {
        self.screen = screen.clone(); self.k = screen.dpi as f32 / 96.0 * look.scale; let (w, h) = (wide(&screen.rect), (TALL * self.k).round() as i32); let r = self.strip.keep(&screen.rect, h);
        self.sheet.x = r.left; self.sheet.y = r.top; self.sheet.size(w, h); self.field = glass::field(ground, RECT { bottom: r.top + h, ..r }, look.ink, look.bar, h);
        self.ornament = look.pack.as_ref().map(|p| Ornament::new(p, studio, w as f32 / self.k, TALL, self.k, 0.0)); self.facts = None; self.clock_wide = 0.0;
    }
    pub fn place(&mut self) { let h = self.sheet.tall(); let r = self.screen.rect; self.strip.keep(&r, h); }
    pub fn forget(&mut self) { self.strip.forget(); }
    /// Where something is, in pixels on the screen, for what opens below it.
    pub fn at(&self, item: Item) -> RECT { let (x, w) = self.items.iter().find(|i| i.0 == item).map_or((0.0, 0.0), |i| (i.1, i.2)); RECT { left: self.sheet.x + (x * self.k) as i32, right: self.sheet.x + ((x + w) * self.k) as i32, top: self.sheet.y, bottom: self.sheet.y + self.sheet.tall() } }
    fn find(&self, x: i32) -> Option<Item> { let x = x as f32 / self.k; self.items.iter().find(|i| x >= i.1 && x < i.1 + i.2).map(|i| i.0) }
    pub fn report(&self) -> serde_json::Value { let r = |i: Item| { let a = self.at(i); serde_json::json!([a.left, a.top, a.right, a.bottom]) }; serde_json::json!({ "screen": self.screen.name, "top": [self.sheet.x, self.sheet.y, self.sheet.x + self.sheet.wide(), self.sheet.y + self.sheet.tall()], "covered": self.covered, "name": self.facts.as_ref().map(|f| f.name.clone()), "logo": r(Item::Logo), "status": r(Item::Status), "search": r(Item::Search), "clock": r(Item::Clock), "bell": r(Item::Bell), "more": r(Item::More), "meter": r(Item::Meter), "timer": r(Item::Timer), "parts": self.facts.as_ref().map(|f| serde_json::json!([f.meter, f.timer.as_ref().map(|t| t.0.clone())])), "unread": self.facts.as_ref().map(|f| f.unread), "lit": self.over.map(|i| format!("{i:?}")) }) }
    pub fn over(&self) -> Option<Item> { self.over }
    pub fn facts(&self) -> Option<&Facts> { self.facts.as_ref() }
    /// From left to right.
    pub fn all(&self) -> Vec<Item> { let mut all: Vec<_> = self.items.iter().map(|i| (i.1, i.0)).collect(); all.sort_by(|a, b| a.0.total_cmp(&b.0)); all.into_iter().map(|a| a.1).collect() }
    pub fn point(&mut self, at: Option<i32>) -> Option<Item> { if self.over.is_none() && at.is_some() { self.sheet.watch(); } self.over = at.and_then(|x| self.find(x)); self.over }

    /// True if there was anything new to draw.
    pub fn tell(&mut self, f: &Facts, look: &Look, studio: &Studio) -> bool {
        if self.facts.as_ref() == Some(f) { return false; }
        let c = &look.clock; let time = Style { font: c.font, size: c.size, weight: c.weight, colour: if c.highlight { look.light } else { INK }, most: 4000.0 }; let [day, date, now] = &f.clock;
        let size = |t: &str| studio.measure(t, &time).0; let (a, b, n) = (size(day), size(date), size(now)); let gap = if a > 0.0 && b > 0.0 { 5.0 } else { 0.0 }; let days = a + gap + b; let apart = if days > 0.0 { 10.0 } else { 0.0 };
        self.clock_wide = self.clock_wide.max(days + apart + n); // it may grow with the time but not shrink again, so that nothing twitches every second
        let charge = f.battery.map(|(p, _)| format!("{p}%")); let small = Style::plain(12.0, INK); let words = charge.as_ref().map_or(0.0, |t| studio.measure(t, &small).0 + 5.0 + 21.0 + 13.0);
        let name = Style::plain(11.0, QUIET); let two = studio.measure("88%", &small).0; let part = |t: &str, v: i32| (studio.measure(t, &name).0 + 5.0, studio.measure(&format!("{v}%"), &small).0.max(two)); let meter = f.meter.map(|(c, r)| (part("CPU", c), part("RAM", r))); // each name stands close to its number, with twice as much between the two
        let (w, k, old) = (self.sheet.wide() as f32 / self.k, self.k, std::mem::take(&mut self.items)); let mut x = w - 8.0; let mut items = vec![(Item::Logo, 8.0, 36.0, 0.0)];
        for (item, wide) in [(Item::Clock, self.clock_wide + 20.0), (Item::Bell, 34.0), (Item::Search, 34.0), (Item::Status, words + 43.0 + 20.0)].into_iter().chain(f.tray.iter().flat_map(|t| (0..t.len()).rev().map(|i| (Item::Tray(i), 28.0)).chain([(Item::More, 24.0)]))).chain(f.timer.iter().map(|t| (Item::Timer, studio.measure(&t.0, &small).0.max(34.0) + 40.0))).chain(meter.map(|(c, r)| (Item::Meter, 10.0 + c.0 + c.1 + 14.0 + r.0 + r.1 + 10.0))) { x -= wide; items.push((item, x, wide, 0.0)); }
        for i in &mut items { i.3 = old.iter().find(|o| o.0 == i.0).map_or(0.0, |o| o.3); } let at = |i: Item| items.iter().find(|j| j.0 == i).map_or(0.0, |j| j.1); let m = TALL / 2.0;
        let (from, wide) = ((at(Item::Clock) * k) as i32, ((self.clock_wide + 20.0) * k).ceil() as i32 + 1); self.time = (studio.draw(wide, self.sheet.tall(), k, |p| {
            let x = at(Item::Clock) + 10.0 - from as f32 / k; let (d, t) = if c.time_first { (x + n + apart, x) } else { (x, x + self.clock_wide - n) }; p.text(day, d, m, &time); p.text(date, d + a + gap, m, &time); p.text(now, t, m, &time);
        }), from);
        let same = self.facts.as_ref().is_some_and(|o| Facts { clock: f.clock.clone(), ..o.clone() } == *f) && old.len() == items.len() && old.iter().zip(&items).all(|(o, i)| o.1 == i.1); // most often only the time is new
        if !same { self.words = studio.draw(self.sheet.wide(), self.sheet.tall(), k, |p| {
            p.shape(&look.start, 26.0, m, 14.0, INK); p.text(&f.name, 52.0, m, &Style { font: TEXT, size: 13.0, weight: 700, colour: INK, most: 320.0 });
            if let (Some((cpu, memory)), Some((c, r))) = (f.meter, meter) { let mut x = at(Item::Meter) + 10.0; for (n, v, w) in [("CPU", cpu, c), ("RAM", memory, r)] { p.text(n, x, m, &name); p.text(&format!("{v}%"), x + w.0, m, &small); x += w.0 + w.1 + 14.0; } }
            if let Some((t, s)) = &f.timer { let (x, w) = (at(Item::Timer), items.iter().find(|i| i.0 == Item::Timer).map_or(0.0, |i| i.2)); if *s != State::Waits { p.round(x + 2.0, 3.0, w - 4.0, TALL - 6.0, 6.0, Fill::One(if *s == State::Runs { TILE } else { look.deep & 0xFF_FFFF | 0x5A00_0000 })); } p.icon(0xE916, x + 17.0, m, 14.0, INK); p.text(t, x + 30.0, m, &small); }
            let mut x = at(Item::Status) + 10.0; if let (Some(t), Some((n, on))) = (&charge, f.battery) { x += p.text(t, x, m, &small) + 5.0; p.icon(battery_icon(n, on), x + 10.5, m, 21.0, INK); x += 34.0; }
            p.icon(f.net.icon(), x + 7.5, m, 15.0, INK); p.icon(sound_icon(f.sound), x + 35.5, m, 15.0, INK); p.icon(0xE721, at(Item::Search) + 17.0, m, 14.0, INK); p.icon(0xEA8F, at(Item::Bell) + 17.0, m, 14.0, INK); if f.unread { p.dot(at(Item::Bell) + 23.0, m - 5.0, 3.0, 3.0, look.light); } if f.tray.is_some() { p.icon(0xE70D, at(Item::More) + 12.0, m, 10.0, INK); }
        }); let px = (16.0 * k).round() as i32; for (i, s) in f.tray.iter().flatten().enumerate() { let p = if s.1.w == px { (*s.1).clone() } else { s.1.resized(px, px) }; self.words.view().put(&p, ((at(Item::Tray(i)) + 14.0) * k).round() as i32 - px / 2, (m * k).round() as i32 - px / 2); } }
        self.items = items; self.facts = Some(f.clone()); true
    }

    /// Whether the light below the pointer is still coming or going.
    pub fn step(&mut self, ms: f32) -> bool { let mut busy = false; for i in &mut self.items { let want = if self.over == Some(i.0) { 1.0f32 } else { 0.0 }; if i.3 != want { busy = true; i.3 = if want > i.3 { (i.3 + ms / 90.0).min(1.0) } else { (i.3 - ms / 200.0).max(0.0) }; } } busy }
    pub fn moves(&self) -> bool { self.ornament.is_some() }

    pub fn paint(&mut self, t: f64) {
        let k = self.k; if self.words.px.len() != self.field.px.len() || self.sheet.view().px.len() != self.field.px.len() { return; } let mut v = if self.ornament.is_some() { if self.front.px.len() != self.field.px.len() { self.front = Pix::new(self.field.w, self.field.h); } let mut v = self.front.view(); v.clear(); v } else { let v = self.sheet.view(); v.px.copy_from_slice(&self.field.px); v };
        for &(_, x, w, light) in &self.items { if light > 0.0 { v.round(Round { x: x * k, y: 2.0 * k, w: w * k, h: (TALL - 4.0) * k, r: 6.0 * k }, 0x26FF_FFFF, light); } }
        v.put(&self.words, 0, 0); v.put(&self.time.0, self.time.1, 0); self.seen.clear(); if self.ornament.is_some() { self.petals(t); } else { self.sheet.show(1.0, None); }
    }
    /// Only what falls over it has moved.
    pub fn petals(&mut self, t: f64) { let Some(o) = &self.ornament else { return }; let mut v = self.sheet.view(); if self.front.px.len() != v.px.len() || self.field.px.len() != v.px.len() { return; } o.step(&mut v, &self.field.px, &self.front, 0, &mut self.seen, (0.0, 0.0, self.field.w as f32 / self.k, 0.0), t); self.sheet.show(1.0, None); }
    pub fn cover(&mut self, covered: bool) { if self.covered != covered { self.covered = covered; self.sheet.front(!covered); } }
}
