//! A piece of glass with things on it that can be chosen. It takes the keyboard, and fades and glides in and out as a finished picture.

use crate::{glass::{self, Ground}, icons::Icons, ornament::Ornament, pix::{Pix, Round}, screens::Screen, studio::{Pen, Studio}, theme::Look, win::Sheet};
use std::rc::Rc;
use windows::{core::Result, Win32::Foundation::*};

/// What a place on a panel stands for.
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Hit { Tile(usize), TileSwitch(usize), Remove(usize), Size(usize), Chip(usize), Section(usize), Slide(usize), Mixer, Edit, Reset, Radio, Output(usize), Device(usize), More, Password, Cancel, Connect, Notice(usize), Cross(usize), Clear, Allow, Next, Previous, Tray(usize), Toast, Original, Tab(usize), Choice(usize, usize), Switch(usize), Theme(usize), Window(usize), Process(usize), Sort(usize), Query, Row(usize), Suggested(usize), Search, All, Back, Pin(usize), Recent(usize), App(usize), Documents, Downloads, Settings, Power, User }
/// In units of 1/96 inch from the corner of the glass.
#[derive(Clone, Copy, PartialEq, Debug)] pub struct Area { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl Area { pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Area { Area { x, y, w, h } } fn has(&self, x: f32, y: f32) -> bool { x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h } fn middle(&self) -> (f32, f32) { (self.x + self.w / 2.0, self.y + self.h / 2.0) } }

pub struct Spot { pub hit: Hit, pub name: String, pub area: Area, pub r: f32, pub fill: u32, /// Where a ring lights up instead of the whole place.
    pub ring: Option<Area>, pub still: bool }
pub struct Image { pub key: String, pub x: f32, pub y: f32, pub size: f32 }
#[derive(Default)] pub struct Parts { pub spots: Vec<Spot>, pub images: Vec<Image>, pub pictures: Vec<(Rc<Pix>, f32, f32)>, pub marks: Vec<(Area, u32)> }
impl Parts {
    pub fn spot(&mut self, hit: Hit, name: &str, area: Area, r: f32, fill: u32) { self.spots.push(Spot { hit, name: name.into(), area, r, fill, ring: None, still: false }); }
    pub fn ring(&mut self, hit: Hit, name: &str, area: Area, ring: Area) { self.spots.push(Spot { hit, name: name.into(), area, r: 0.0, fill: 0, ring: Some(ring), still: false }); }
    /// One that does not light up.
    pub fn still(&mut self, hit: Hit, name: &str, area: Area) { self.spots.push(Spot { hit, name: name.into(), area, r: 0.0, fill: 0, ring: None, still: true }); }
    /// A finished picture, below the words.
    pub fn picture(&mut self, p: &Rc<Pix>, x: f32, y: f32) { self.pictures.push((p.clone(), x, y)); }
    pub fn image(&mut self, key: &str, x: f32, y: f32, size: f32) { self.images.push(Image { key: key.into(), x, y, size }); }
}
/// A part of a panel that is drawn on its own. Nothing of it shows outside its place.
pub struct Layer { place: Area, slides: bool, parts: Parts, words: Rc<Pix>, moved: (f32, f32), light: f32, cut: Option<(f32, f32)> }
impl Layer {
    pub fn new(s: &Studio, k: f32, place: Area, slides: bool, with: impl FnOnce(&Pen, &mut Parts)) -> Layer {
        let mut parts = Parts::default(); let (x, y) = ((place.x * k).round(), (place.y * k).round()); let words = s.part(x, y, (place.w * k).ceil() as i32, (place.h * k).ceil() as i32, k, |p| with(p, &mut parts)); Layer { place, slides, parts, words, moved: (0.0, 0.0), light: 1.0, cut: None }
    }
    /// Without `seen` nothing is drawn, but what can be chosen there is known, so that the keyboard can go there.
    pub fn when(s: &Studio, k: f32, place: Area, seen: bool, with: impl FnOnce(&Pen, &mut Parts)) -> Layer { if seen { return Layer::new(s, k, place, true, with); } let mut parts = Parts::default(); s.skip(k, |p| with(p, &mut parts)); parts.images.clear(); parts.pictures.clear(); Layer { place, slides: true, parts, words: Rc::new(Pix::new(1, 1)), moved: (0.0, 0.0), light: 1.0, cut: None } }
    /// Aside from its place, and fainter.
    pub fn moved(mut self, dx: f32, dy: f32, light: f32) -> Layer { self.moved = (dx, dy); self.light = light; self }
    /// Nothing of it shows above or below.
    pub fn within(mut self, top: f32, bottom: f32) -> Layer { self.cut = Some((top, bottom)); self }
}

const AIR: f32 = 30.0;
#[derive(Clone, Copy)] pub enum Place { /// Its upper edge is here, in the middle of the screen.
    Middle(i32), /// Its upper edge is below the middle of something in the line.
    Below(i32, i32), /// It is just here, and leaves the keyboard alone.
    At(i32, i32), /// Its lower edge is here, above the middle of something.
    Above(i32, i32) }

pub struct Panel {
    most: f32, place: Place, decorated: bool, /// The keyboard also goes to what a list has out of sight.
    pub reaches: bool, slide_y: f32,
    pub sheet: Sheet, pub k: f32, screen: Screen, size: (f32, f32), at: (i32, i32), radius: f32, field: Pix, base: Vec<u32>, front: Option<Pix>, seen: Vec<bool>, /// The only part that is new, in pixels of the window.
    patch: Option<[i32; 4]>, layers: Vec<Layer>, ornament: Option<Ornament>, pub caret: Option<Area>, pub blink: bool,
    lights: Vec<(Hit, f32)>, pub over: Option<Hit>, pub pressed: Option<Hit>, pub focus: Option<Hit>, shown: f32, since: f32, from: f32, leaves: bool, slide: (f32, f32), pub stale: bool, accent: u32,
    /// Where it comes from and goes to, and how long that takes.
    pub comes: (f32, f32), pub goes: (f32, f32), pub times: (f32, f32), moving: Option<((i32, i32), (i32, i32), f32)>, growing: Option<(f32, f32, f32)>,
}

/// A list that is longer than its place.
#[derive(Default, Clone, Copy)] pub struct Scroll { pub at: f32, to: f32, end: f32 }
impl Scroll {
    pub fn fit(&mut self, long: f32, room: f32) { self.end = (long - room).max(0.0); self.to = self.to.min(self.end); self.at = self.at.min(self.end); }
    pub fn wheel(&mut self, by: f32) { self.to = (self.to - by).clamp(0.0, self.end); }
    pub fn wheel_bar(&self) -> bool { self.end > 0.0 }
    pub fn last(&mut self) { self.to = f32::MAX; }
    /// As far as needed to have a part of the list in sight.
    pub fn reveal(&mut self, from: f32, until: f32, room: f32) { self.to = self.to.min(from).max(until - room).clamp(0.0, self.end); }
    pub fn moves(&self) -> bool { self.at != self.to.min(self.end) }
    pub fn step(&mut self, ms: f32) -> bool { self.to = self.to.min(self.end); if self.at == self.to { return false; } self.at += (self.to - self.at) * (1.0 - (-ms / 55.0).exp()); if (self.to - self.at).abs() < 0.4 { self.at = self.to; } true }
    /// A thin bar at the side, only where there is more than fits.
    pub fn bar(&self, p: &Pen, x: f32, y: f32, room: f32) { if self.end > 0.0 { let h = (room * room / (room + self.end)).max(28.0); p.round(x, y + (room - h) * self.at / self.end, 4.0, h, 2.0, crate::studio::Fill::One(0x5FFF_FFFF)); } }
}

impl Panel {
    /// `most` is the greatest height it can take. On a small screen all of it gets smaller, so that it fits.
    #[allow(clippy::too_many_arguments)] pub fn new(title: &str, size: (f32, f32), most: f32, radius: f32, place: Place, screen: &Screen, look: &Look, ground: Option<&Ground>, studio: &Studio, decorated: bool) -> Result<Panel> {
        let (k, at) = Self::fit(size, most, place, screen);
        let ornament = look.pack.as_ref().filter(|_| decorated).map(|p| Ornament::new(p, studio, size.0, size.1, k, radius));
        let mut p = Panel { most, place, decorated, reaches: false, slide_y: 0.0, sheet: if matches!(place, Place::At(..)) { Sheet::new(title)? } else { Sheet::focused(title)? }, k, screen: screen.clone(), size, at, radius, field: Pix::default(), base: vec![], front: None, seen: vec![], patch: None, layers: vec![], ornament, caret: None, blink: true, lights: vec![], over: None, pressed: None, focus: None, shown: 0.0, since: 0.0, from: 0.0, leaves: false, slide: (0.0, 0.0), stale: true, accent: look.light, comes: if matches!(place, Place::Below(..)) { (0.0, -16.0) } else { (0.0, 16.0) }, goes: if matches!(place, Place::Below(..)) { (0.0, -8.0) } else { (0.0, 8.0) }, times: (230.0, 150.0), moving: None, growing: None };
        p.back(look, ground); p.tall(size.1); Ok(p)
    }
    /// One that leaves the keyboard alone, wherever it is.
    #[allow(clippy::too_many_arguments)] pub fn floating(title: &str, size: (f32, f32), most: f32, radius: f32, place: Place, screen: &Screen, look: &Look, ground: Option<&Ground>, studio: &Studio) -> Result<Panel> { let (_, at) = Self::fit(size, most, place, screen); Self::new(title, size, most, radius, Place::At(at.0, at.1), screen, look, ground, studio, false) }
    /// There without coming in, in place of another one.
    pub fn at_once(&mut self) { self.since = 1.0e6; }
    /// Where the corner of its glass is at the moment, on its way in or out too, and how clearly it shows.
    pub fn corner(&self) -> (i32, i32) { (self.sheet.x + self.air(), self.sheet.y + self.air()) }
    pub fn light(&self) -> f32 { self.shown }
    /// The pointer is on it, or on the cross that lies on it.
    fn lit(&self, h: Hit) -> bool { self.over == Some(h) || matches!((self.over, h), (Some(Hit::Cross(a)), Hit::Window(b)) if a == b) }
    /// The look has changed, or its place, while it is open.
    pub fn dress(&mut self, place: Option<Place>, look: &Look, ground: Option<&Ground>, studio: &Studio) {
        if let Some(p) = place { self.place = p; } (self.k, self.at) = Self::fit(self.size, self.most, self.place, &self.screen); self.moving = None; self.accent = look.light;
        self.ornament = look.pack.as_ref().filter(|_| self.decorated).map(|p| Ornament::new(p, studio, self.size.0, self.size.1, self.k, self.radius)); self.back(look, ground); self.base.clear(); self.tall(self.size.1);
    }
    fn back(&mut self, look: &Look, ground: Option<&Ground>) { let (k, at) = (self.k, self.at); let (w, tall) = ((self.size.0 * k).round() as i32, (self.most * k).round() as i32); let air = self.air(); self.field = glass::field(ground, RECT { left: at.0 - air, right: at.0 + w + air, top: at.1, bottom: at.1 + tall }, look.ink, look.panel.max(0.72), tall); }
    /// How large, and where.
    fn fit(size: (f32, f32), most: f32, place: Place, screen: &Screen) -> (f32, (i32, i32)) {
        let s = screen.rect; let room = match place { Place::Middle(top) | Place::Below(_, top) | Place::At(_, top) => s.bottom - top, Place::Above(_, bottom) => bottom - s.top - (34.0 * screen.dpi as f32 / 96.0) as i32 } as f32; let k = (screen.dpi as f32 / 96.0).min(room / (most + 12.0)).max(0.5);
        let w = (size.0 * k).round() as i32; let tall = (most * k).round() as i32; let at = match place { Place::Middle(top) => (s.left + (s.right - s.left - w) / 2, top), Place::At(x, y) => (x, y), Place::Below(x, y) => ((x - w / 2).clamp(s.left + 12, (s.right - 12 - w).max(s.left + 12)), y), Place::Above(x, bottom) => ((x - w / 2).clamp(s.left + 8, (s.right - 8 - w).max(s.left + 8)), bottom - tall) }; (k, at)
    }
    pub fn screen(&self) -> &Screen { &self.screen }
    fn air(&self) -> i32 { (AIR * self.k).ceil() as i32 }
    /// Another height, at once while it is not seen yet.
    pub fn grow(&mut self, h: f32) { if self.shown <= 0.0 { self.tall(h); } else if self.growing.map_or(self.size.1, |g| g.1) != h { self.growing = Some((self.size.1, h, 0.0)); self.stale = true; } }
    pub fn high(&self) -> f32 { self.size.1 }
    /// The place its glass takes, in pixels on the screen.
    pub fn rect(&self) -> RECT { RECT { left: self.at.0, top: self.at.1, right: self.at.0 + (self.size.0 * self.k) as i32, bottom: self.at.1 + (self.size.1 * self.k) as i32 } }
    pub fn move_to(&mut self, x: i32, y: i32) { let to = self.moving.map_or(self.at, |m| m.1); if to == (x, y) { return; } if self.shown <= 0.0 { self.at = (x, y); } else { self.moving = Some((self.at, (x, y), 0.0)); } }
    /// Another height; the upper edge stays.
    pub fn tall(&mut self, h: f32) {
        if self.size.1 == h && !self.base.is_empty() { return; } self.size.1 = h; let (k, air) = (self.k, self.air()); let (w, h) = ((self.size.0 * k).round() as i32, (h * k).round() as i32); self.sheet.size(w + 2 * air, h + 2 * air);
        let r = Round { x: air as f32, y: air as f32, w: w as f32, h: h as f32, r: self.radius * k }; let mut v = self.sheet.view(); v.clear(); v.shadow(r, k); v.glass(&self.field, air, r, k.max(1.0)); self.base = v.px.to_vec(); self.stale = true;
    }
    pub fn fill(&mut self, layers: Vec<Layer>) { self.layers = layers; let layers = &self.layers; let there = |h: Hit| layers.iter().any(|l| l.parts.spots.iter().any(|s| s.hit == h)); if self.focus.is_some_and(|f| !there(f)) { self.focus = None; } if self.over.is_some_and(|o| !there(o)) { self.over = None; } self.lights.retain(|l| there(l.0)); self.stale = true; }
    /// The next content comes in from a side.
    pub fn turn(&mut self, dx: f32) { self.slide = (dx, 1.0); self.slide_y = 0.0; self.stale = true; }
    /// The same, from above or below.
    pub fn turn_down(&mut self, dy: f32) { self.slide = (0.0, 1.0); self.slide_y = dy; self.stale = true; }

    // ---- choosing ----

    /// From a place in the window to one on the glass.
    pub fn on_glass(&self, x: i32, y: i32) -> (f32, f32) { let a = self.air(); ((x - a) as f32 / self.k, (y - a) as f32 / self.k) }
    fn find(&self, x: f32, y: f32) -> Option<Hit> { self.layers.iter().rev().filter(|l| l.place.has(x, y) && l.cut.is_none_or(|c| y >= c.0 && y < c.1)).flat_map(|l| l.parts.spots.iter().rev()).find(|s| s.area.has(x, y)).map(|s| s.hit) }
    pub fn point(&mut self, x: i32, y: i32) -> Option<Hit> { let (gx, gy) = self.on_glass(x, y); let now = self.find(gx, gy); if self.over != now { self.over = now; self.stale = true; } self.sheet.watch(); now }
    pub fn leave(&mut self) { self.over = None; self.stale = true; }
    fn spot(&self, h: Hit) -> Option<&Spot> { self.layers.iter().flat_map(|l| &l.parts.spots).find(|s| s.hit == h) }
    /// All that can be chosen, each once.
    pub fn all(&self) -> Vec<(Hit, String)> { let mut out: Vec<(Hit, String)> = vec![]; for s in self.layers.iter().flat_map(|l| &l.parts.spots) { if !out.iter().any(|o| o.0 == s.hit) { out.push((s.hit, s.name.clone())); } } out }
    pub fn name(&self, h: Hit) -> Option<String> { self.spot(h).map(|s| s.name.clone()) }
    pub fn area(&self, h: Hit) -> Option<Area> { self.spot(h).map(|s| s.area) }
    /// Where something is, in pixels on the screen, for what opens beside it.
    pub fn bounds(&self, h: Hit) -> RECT { let a = self.spot(h).map_or(Area::new(0.0, 0.0, 0.0, 0.0), |s| s.area); let p = |v: f32, o: i32| o + (v * self.k) as i32; RECT { left: p(a.x, self.at.0), top: p(a.y, self.at.1), right: p(a.x + a.w, self.at.0), bottom: p(a.y + a.h, self.at.1) } }
    /// Moves the ring of the keyboard to the nearest in a direction, or, with (0, 0), to the next.
    pub fn step_to(&mut self, dx: i32, dy: i32, back: bool) -> bool {
        let all: Vec<(Hit, Area)> = self.layers.iter().flat_map(|l| l.parts.spots.iter().filter(|s| s.hit != Hit::Query && self.reaches || s.hit != Hit::Query && l.place.has(s.area.middle().0, s.area.middle().1) && l.cut.is_none_or(|c| s.area.middle().1 >= c.0 && s.area.middle().1 < c.1))).map(|s| (s.hit, s.area)).collect(); if all.is_empty() { return false; } let here = self.focus.and_then(|f| all.iter().position(|a| a.0 == f));
        let next = match here { None => Some(if back { all.len() - 1 } else { 0 }), Some(i) if dx == 0 && dy == 0 => Some((i + if back { all.len() - 1 } else { 1 }) % all.len()),
            Some(i) => { let (x, y) = all[i].1.middle(); let mut best = (f32::MAX, None); for (n, a) in all.iter().enumerate() { let (ax, ay) = a.1.middle(); let (along, aside) = if dx != 0 { ((ax - x) * dx as f32, (ay - y).abs()) } else { ((ay - y) * dy as f32, (ax - x).abs()) }; if n != i && along > 1.0 { let far = along + 3.0 * aside; if far < best.0 { best = (far, Some(n)); } } } best.1 } };
        if let Some(n) = next { self.focus = Some(all[n].0); self.stale = true; } next.is_some()
    }

    // ---- moving ----

    pub fn close(&mut self) { if !self.leaves { self.leaves = true; self.from = self.shown; self.since = 0.0; } }
    /// Stays, or comes again if it was on its way out.
    pub fn back_in(&mut self) { if self.leaves { self.leaves = false; self.since = self.shown * self.times.0 * 0.5; } }
    pub fn gone(&self) -> bool { self.leaves && self.shown <= 0.0 }
    pub fn busy(&self) -> bool { self.stale || self.patch.is_some() || self.leaves || self.shown < 1.0 || self.slide.1 > 0.0 || self.moving.is_some() || self.growing.is_some() || self.lights.iter().any(|l| l.1 < 1.0 || !self.lit(l.0)) || self.over.is_some_and(|o| !self.lights.iter().any(|l| l.0 == o)) }
    pub fn moves(&self) -> bool { self.ornament.is_some() && !self.leaves }

    pub fn frame(&mut self, ms: f32, look: &Look, icons: &Icons, t: f64, petals: bool) {
        if let Some(o) = self.over { if !self.lights.iter().any(|l| l.0 == o) { self.lights.push((o, 0.0)); } } let on: Vec<bool> = self.lights.iter().map(|l| self.lit(l.0)).collect(); for (l, on) in self.lights.iter_mut().zip(on) { let was = l.1; l.1 = if on { (l.1 + ms / 110.0).min(1.0) } else { l.1 - ms / 260.0 }; if was != l.1 { self.stale = true; } } self.lights.retain(|l| l.1 > 0.0);
        if self.slide.1 > 0.0 { self.slide.1 = (self.slide.1 - ms / (220.0 * look.time)).max(0.0); self.stale = true; }
        let ease = |p: f32| 1.0 - (1.0 - p).powi(3); if let Some((from, to, p)) = self.growing { let p = (p + ms / (240.0 * look.time)).min(1.0); let h = from + (to - from) * ease(p); self.tall(if p >= 1.0 { to } else { h }); self.growing = if p >= 1.0 { None } else { Some((from, to, p)) }; self.stale = true; }
        if let Some((from, to, p)) = self.moving { let p = (p + ms / (260.0 * look.time)).min(1.0); let on = |a: i32, b: i32| a + ((b - a) as f32 * ease(p)).round() as i32; self.at = (on(from.0, to.0), on(from.1, to.1)); self.moving = if p >= 1.0 { None } else { Some((from, to, p)) }; }
        if self.slide.1 > 0.0 || self.ornament.is_some() && self.patch.is_some() { self.stale = true; } let new = self.patch.filter(|_| !self.stale); if self.stale || new.is_some() || petals && self.ornament.is_some() { self.paint(icons, t); } self.stale = false; self.patch = None;
        let (air, k) = (self.air(), self.k); self.since += ms; let far = |v: f32| (v * k).round() as i32;
        let (level, part, way, done) = if self.leaves { let p = (self.since / (self.times.1 * look.time)).min(1.0); (self.from * (1.0 - (p * std::f32::consts::FRAC_PI_2).sin()), ease(p), self.goes, false) } else { let p = (self.since / (self.times.0 * look.time)).min(1.0); (1.0 - (1.0 - (p / 0.75).min(1.0)).powi(2), 1.0 - ease(p), self.comes, p >= 1.0) };
        if self.leaves && level <= 0.004 { self.shown = 0.0; } else { self.shown = if done { 1.0 } else { level.clamp(0.005, 0.999) }; }
        self.sheet.x = self.at.0 - air + far(way.0 * part); self.sheet.y = self.at.1 - air + far(way.1 * part); let new = new.filter(|_| done && self.moving.is_none()).map(|p| RECT { left: p[0].max(0), top: p[1].max(0), right: p[2].min(self.sheet.wide()), bottom: p[3].min(self.sheet.tall()) }); self.sheet.show(level, new);
    }

    /// Everything on the glass. While only petals move, it is put together once and then used again.
    fn paint(&mut self, icons: &Icons, t: f64) {
        let (k, air, size, radius) = (self.k, self.air(), self.size, self.radius); let mut v = self.sheet.view(); if v.px.len() != self.base.len() { return; } if let (false, Some(f), Some(o)) = (self.stale, &self.front, &self.ornament) { o.step(&mut v, &self.base, f, 0, &mut self.seen, (air as f32, air as f32, size.0, radius), t); return; } self.seen.clear(); let clip = if self.stale { None } else { self.patch }; match clip { None => v.px.copy_from_slice(&self.base), Some(c) => for y in c[1].max(0)..c[3].min(v.h) { let row = (y * v.w + c[0].max(0)) as usize..(y * v.w + c[2].min(v.w)) as usize; v.px[row.clone()].copy_from_slice(&self.base[row]); } } let clip = clip.unwrap_or([0, 0, i32::MAX, i32::MAX]); if let Some(o) = &self.ornament { o.draw(&mut v, air as f32, air as f32, size.0, radius, t); }
        if self.stale { self.front = None; } let mut apart = if self.stale { None } else { Some(Pix::new(v.w, v.h)) }; let mut sheet = v; let mut own = apart.as_mut().map(|a| a.view()); let v = own.as_mut().unwrap_or(&mut sheet);
        for l in &self.layers {
            let (ox, oy) = ((l.place.x * k).round(), (l.place.y * k).round()); let (dx, dy, light) = if l.slides && self.slide.1 > 0.0 { let p = self.slide.1; let far = |v: f32| (v * p.powi(5) * k) as i32; (far(self.slide.0), far(self.slide_y), ((1.0 - p) / 0.6).min(1.0)) } else { (0, 0, 1.0) }; if l.cut.is_some_and(|c| l.place.y >= c.1 + 20.0 || l.place.y + l.place.h <= c.0 - 20.0) { continue; } let far = |o: f32, long: i32, a: i32, b: i32| air as f32 + o + long as f32 <= a as f32 || air as f32 + o >= b as f32; if far(ox, l.words.w, clip[0], clip[2]) || far(oy, l.words.h, clip[1], clip[3]) { if clip[2] != i32::MAX { continue; } }
            let mut own = Pix::new(l.words.w, l.words.h); let mut o = own.view(); let round = |a: &Area, r: f32| Round { x: a.x * k - ox, y: a.y * k - oy, w: a.w * k, h: a.h * k, r: r * k };
            for (a, c) in &l.parts.marks { o.round(round(a, 2.0), *c, 1.0); }
            for s in &l.parts.spots { let r = round(&s.area, s.r); if s.fill != 0 { o.round(r, s.fill, 1.0); } if s.hit == Hit::Query || s.still { if self.focus == Some(s.hit) { o.ring(r, 2.0 * k, self.accent); } continue; } if let Some(a) = &s.ring { let r = round(a, a.h / 2.0); let on = self.lights.iter().find(|n| n.0 == s.hit).map_or(0.0, |n| n.1 * 0.75); let on = if self.pressed == Some(s.hit) || self.focus == Some(s.hit) { 1.0 } else { on }; if on > 0.0 { o.ring(r, 2.0 * k, self.accent & 0xFF_FFFF | ((on * 255.0) as u32) << 24); } continue; } if let Some(n) = self.lights.iter().find(|n| n.0 == s.hit) { o.round(r, 0x26FF_FFFF, n.1); } if self.pressed == Some(s.hit) { o.round(r, 0x1AFF_FFFF, 1.0); } if self.focus == Some(s.hit) { o.ring(r, 2.0 * k, self.accent); } }
            for i in &l.parts.images { let px = (i.size * k).round() as i32; if let Some(p) = icons.get(&i.key, px) { o.put(&p, (i.x * k - ox).round() as i32 + (px - p.w) / 2, (i.y * k - oy).round() as i32 + (px - p.h) / 2); } }
            for (p, x, y) in &l.parts.pictures { o.put(p, (x * k - ox).round() as i32, (y * k - oy).round() as i32); } o.put(&l.words, 0, 0); let (top, bottom) = l.cut.map_or((0.0, size.1), |c| (c.0, c.1.min(size.1))); v.put_cut(&own, air + ox as i32 + dx + (l.moved.0 * k) as i32, air + oy as i32 + dy + (l.moved.1 * k) as i32, light * l.light, [air.max(clip[0]), (air + (top * k).round() as i32).max(clip[1]), (air + (size.0 * k).round() as i32).min(clip[2]), (air + (bottom * k).round() as i32).min(clip[3])]);
        }
        if let (Some(c), true) = (self.caret, self.blink) { v.round(Round { x: (c.x * k).round() + air as f32, y: (c.y * k).round() + air as f32, w: (c.w * k).round().max(1.0), h: (c.h * k).round(), r: 0.0 }, self.accent, 1.0); }
        if let Some(a) = apart { self.sheet.view().put(&a, 0, 0); self.front = Some(a); }
    }
    /// Another picture in place of one that is there.
    pub fn swap(&mut self, old: &Rc<Pix>, new: &Rc<Pix>) { let (k, air) = (self.k, self.air()); for p in self.layers.iter_mut().flat_map(|l| &mut l.parts.pictures) { if Rc::ptr_eq(&p.0, old) { p.0 = new.clone(); let (x, y) = (air + (p.1 * k) as i32 - 1, air + (p.2 * k) as i32 - 1); let n = [x, y, x + new.w + 3, y + new.h + 3]; self.patch = Some(self.patch.map_or(n, |o| [o[0].min(n[0]), o[1].min(n[1]), o[2].max(n[2]), o[3].max(n[3])])); } } }
    /// For looking at a panel with made-up content: how it is when it has come to rest, on a plain ground.
    #[cfg(test)] pub fn picture(&mut self, look: &Look, icons: &Icons, name: &str) {
        for _ in 0..80 { self.frame(16.0, look, icons, 3.0, false); } let v = self.sheet.view(); let (w, h) = (v.w as u32, v.h as u32); let mut f = Vec::with_capacity((w * h * 4 + 54) as usize); f.extend(b"BM"); for n in [w * h * 4 + 54, 0, 54, 40, w, h.wrapping_neg(), 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend(n.to_le_bytes()); }
        for c in v.px.iter() { let a = 255 - (c >> 24); let ground = [0x6E, 0x50, 0x3C]; for n in 0..3 { f.push(((c >> (n * 8) & 255) + ground[n as usize] * a / 255).min(255) as u8); } f.push(255); } let folder = std::env::temp_dir().join("clearbar-pictures"); std::fs::create_dir_all(&folder).unwrap(); std::fs::write(folder.join(name), f).unwrap();
    }
    pub fn report(&self) -> serde_json::Value { serde_json::json!({ "at": [self.at.0, self.at.1, self.at.0 + (self.size.0 * self.k) as i32, self.at.1 + (self.size.1 * self.k) as i32], "k": self.k, "shown": self.shown, "focus": self.focus.map(|f| format!("{f:?}")),
        "spots": self.layers.iter().flat_map(|l| l.parts.spots.iter().map(|s| { let b = self.bounds(s.hit); let private = matches!(s.hit, Hit::Device(_) | Hit::Notice(_) | Hit::Cross(_) | Hit::Window(_) | Hit::Process(_)); serde_json::json!({ "hit": format!("{:?}", s.hit), "name": if private { "" } else { &s.name }, "x": (b.left + b.right) / 2, "y": (b.top + b.bottom) / 2 }) })).collect::<Vec<_>>() }) }
}
