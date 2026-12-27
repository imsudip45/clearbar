//! The dock: icons that grow under the pointer, their names above them, and at the end the downloads and the recycle bin.

use crate::{apps::Apps, glass::{self, Ground}, ornament::Ornament, pix::{Ends, Pix, Round}, screens::{wide, Screen, Strip}, studio::{Fill, Studio, Style}, theme::Look, win::Sheet};
use std::{collections::HashMap, f32::consts::PI, rc::Rc, time::Instant};
use windows::{core::Result, Win32::{Foundation::*, UI::Shell::ABE_BOTTOM}};

const SLOT: f32 = 54.0; const ICON: f32 = 48.0; const MOST: f32 = 1.5; const REACH: f32 = 135.0; const TALL: f32 = 64.0; const PAD: f32 = 7.0; const LINE: f32 = 17.0;
pub const ROOM: f32 = 76.0; // the dock and the air around it
const WHOLE: f32 = 156.0; // and what the icons need to grow and hop, and their names

#[derive(Clone, PartialEq, Debug)] pub enum Kind { Start, App(Rc<str>), Line, Downloads, Bin }
impl Kind { pub fn key(&self) -> &str { match self { Kind::Start => "start", Kind::App(k) => k, Kind::Line => "", Kind::Downloads => "downloads", Kind::Bin => crate::worker::BIN } } }
struct Hop { from: Instant, times: u32, starting: bool }
struct Slot { kind: Kind, name: String, wide: f32, leaves: bool, dot: u8, hop: Option<Hop>, x: f32, size: f32 }
struct Icon { rest: Pix, big: Pix }

pub struct Dock {
    strip: Strip, pub sheet: Sheet, screen: Screen, k: f32, scale: f32, field: Pix, icons: HashMap<String, Icon>, slots: Vec<Slot>, ornament: Option<(Ornament, f32)>, tag: (String, Pix), tag_light: f32,
    level: f32, x: f32, to: f32, hot: bool, over: Option<Kind>, pub pressed: Option<Kind>, bottom: i32, pub busy: bool, pub covered: bool, /// The name of the icon under the pointer does not show.
    pub nameless: bool, /// The taskbar of Windows is gone, and whether windows may use the place of the dock.
    gone: bool, gives: bool, pub hide: crate::hide::Hide, new: bool, glass: Round, pub accent: u32, base: Vec<u32>, front: Pix, seen: Vec<bool>, ends: Ends,
}

/// How far each icon grows with the pointer at x, given where each begins and how wide it is; and how much of that lies left of the pointer.
pub fn grow(places: &[(f32, f32, bool)], x: f32, level: f32) -> (Vec<f32>, f32) {
    let mut before = 0.0;
    let more = places.iter().map(|&(left, wide, grows)| { let far = (left + wide / 2.0 - x).abs(); let m = if grows && far < REACH { let c = (PI / 2.0 * far / REACH).cos(); ICON * (MOST - 1.0) * level * c * c * (wide / SLOT).min(1.0) } else { 0.0 }; if wide > 0.0 { before += m * ((x - left) / wide).clamp(0.0, 1.0); } m }).collect(); (more, before)
}

impl Dock {
    pub fn new(screen: &Screen) -> Result<Dock> {
        let sheet = Sheet::new("clearbar dock")?; let strip = Strip::new(sheet.window, ABE_BOTTOM);
        Ok(Dock { sheet, strip, screen: screen.clone(), k: 1.0, scale: 1.0, field: Pix::default(), icons: HashMap::new(), slots: vec![], ornament: None, tag: Default::default(), tag_light: 0.0, level: 0.0, x: 0.0, to: 0.0, hot: false, over: None, pressed: None, bottom: 0, busy: true, covered: false, nameless: false, gone: false, gives: false, hide: Default::default(), new: true, glass: Round { x: 0.0, y: 0.0, w: 0.0, h: 0.0, r: 0.0 }, accent: 0xFFFF_FFFF, base: vec![], front: Pix::default(), seen: vec![], ends: Ends::default() })
    }
    fn row(&self) -> f32 { self.slots.iter().map(|s| s.wide).sum() }
    fn full(n: usize) -> f32 { 2.0 * PAD + LINE + SLOT * n as f32 }

    /// To its place, and as large as fits. The icons follow when they are ready.
    pub fn lay(&mut self, screen: &Screen, look: &Look, ground: Option<&Ground>, studio: &Studio) -> bool {
        self.screen = screen.clone(); let base = screen.dpi as f32 / 96.0 * look.scale; let n = self.slots.iter().filter(|s| s.kind != Kind::Line && !s.leaves).count(); let whole = wide(&screen.rect) as f32 / base;
        let k = base * ((whole - 110.0) / Self::full(n)).clamp(0.4, 1.0); let other = (k - self.k).abs() > 0.001; (self.k, self.scale) = (k, base); if other { self.icons.clear(); }
        self.bottom = self.strip.keep_low(&screen.rect, (ROOM * base).round() as i32, self.gone, self.gives);
        let w = ((((Self::full(n) * k + 250.0 * base) / 160.0) as i32 + 1) * 160).min(wide(&screen.rect)); let h = (WHOLE * base).round() as i32; self.sheet.size(w, h); self.sheet.x = screen.rect.left + (wide(&screen.rect) - w) / 2; self.sheet.y = self.bottom - h;
        let tall = (TALL * k).round() as i32; let top = self.top(); self.field = glass::field(ground, RECT { left: self.sheet.x, right: self.sheet.x + w, top: self.sheet.y + top, bottom: self.sheet.y + top + tall }, look.ink, look.bar, tall);
        self.ornament = look.pack.as_ref().map(|p| { let w = Self::full(n); (Ornament::new(p, studio, w, TALL, k, 20.0), w) }); self.tag = Default::default(); self.busy = true; self.new = true; other
    }
    pub fn place(&mut self) -> bool { let (r, h) = (self.screen.rect, (ROOM * self.scale).round() as i32); self.strip.keep_low(&r, h, self.gone, self.gives) != self.bottom }
    pub fn stands_on(&mut self, gone: bool, gives: bool) { (self.gone, self.gives) = (gone, gives); }
    /// The edge it stands on, and how high it is with the air around it.
    pub fn reach(&self) -> (i32, i32) { (self.bottom, (ROOM * self.scale).round() as i32) }
    pub fn hot(&self) -> bool { self.hot }
    pub fn kinds(&self) -> Vec<(Kind, String)> { self.slots.iter().filter(|s| s.kind != Kind::Line && !s.leaves).map(|s| (s.kind.clone(), s.name.clone())).collect() }
    /// Nobody can see it: a program fills the screen, or it has slid away.
    pub fn unseen(&self) -> bool { self.covered || self.hide.gone() }
    /// `at` goes from 0, where it stands, to 1, below the edge.
    pub fn slide(&mut self, at: f32, fade: f32) { self.sheet.down = (self.reach().1 as f32 * at).round() as i32; self.sheet.fade = fade; if self.hide.gone() { self.sheet.hide(); self.leave(); self.level = 0.0; self.tag_light = 0.0; } else if !self.busy { self.sheet.show(1.0, None); } self.busy |= !self.hide.moves() && !self.hide.away; }
    pub fn forget(&mut self) { self.strip.forget(); }
    /// The upper edge of the glass in the window.
    fn top(&self) -> i32 { self.sheet.tall() - (8.0 * self.scale).round() as i32 - (TALL * self.k).round() as i32 }

    /// In step with the programs. True if their number changed, and with it the size.
    pub fn follow(&mut self, apps: &Apps, animate: bool) -> bool {
        let before = self.slots.len(); let first = self.slots.is_empty(); let mut old: Vec<Slot> = std::mem::take(&mut self.slots); let make = |kind: Kind, name: &str, wide: f32| Slot { kind, name: name.into(), wide, leaves: false, dot: 0, hop: None, x: 0.0, size: ICON };
        let mut take = |kind: Kind, name: &str, wide: f32, grown: f32| { match old.iter().position(|s| s.kind == kind) { Some(i) => { let mut s = old.remove(i); s.leaves = false; s.name = name.into(); s } None => make(kind, name, if grown > 0.0 { grown } else { wide }) } };
        let mut all = vec![take(Kind::Start, "Start", SLOT, 0.0)];
        for a in &apps.all { let mut s = take(Kind::App(a.key.clone()), &a.name, SLOT, if first || !animate { 0.0 } else { 0.5 }); s.dot = if !a.running() { 0 } else if a.active || a.calls { 2 } else { 1 }; if a.running() && s.hop.as_ref().is_some_and(|h| h.starting) { if let Some(h) = &mut s.hop { h.times = h.times.min((h.from.elapsed().as_millis() / 520) as u32 + 1); h.starting = false; } } all.push(s); }
        all.push(take(Kind::Line, "", LINE, 0.0)); all.push(take(Kind::Downloads, "Downloads", SLOT, 0.0)); all.push(take(Kind::Bin, "Recycle Bin", SLOT, 0.0));
        if animate { for mut s in old { if s.wide > 1.0 { s.leaves = true; s.dot = 0; let at = all.iter().position(|a| a.kind == Kind::Line).unwrap_or(all.len()); all.insert(at, s); } } }
        self.slots = all; self.busy = true; self.new = true; before != self.slots.len()
    }
    /// Programs whose icons are not here yet.
    pub fn lacks(&self) -> Vec<Kind> { self.slots.iter().filter(|s| s.kind != Kind::Line && !self.icons.contains_key(s.kind.key())).map(|s| s.kind.clone()).collect() }
    pub fn icon(&mut self, key: &str, from: &Pix) { let px = |s: f32| (s * self.k).round() as i32; let i = Icon { rest: from.resized(px(46.0), px(46.0)), big: from.resized(px(46.0 * MOST), px(46.0 * MOST)) }; self.icons.insert(key.to_string(), i); self.busy = true; self.new = true; }
    /// The Start button, in the colours of the theme.
    pub fn start(&mut self, look: &Look, studio: &Studio) {
        let draw = |k: f32| { let px = (46.0 * k).round() as i32; let o = (px as f32 / k - 42.0) / 2.0; studio.draw(px, px, k, |p| { p.round(o, o, 42.0, 42.0, 10.5, Fill::Metal(look.light, look.deep)); p.frame(o, o, 42.0, 42.0, 10.5, 0x55FF_FFFF); p.shape(&look.start, o + 21.0, o + 21.0, 23.0, 0xFF10_151F); }) };
        let i = Icon { rest: draw(self.k), big: draw(self.k * MOST) }; self.icons.insert("start".into(), i); self.busy = true; self.new = true;
    }
    pub fn hop(&mut self, key: &str, times: u32, starting: bool) { if let Some(s) = self.slots.iter_mut().find(|s| s.kind.key() == key) { if s.hop.is_none() { s.hop = Some(Hop { from: Instant::now(), times, starting }); self.busy = true; } } }

    // ---- the pointer ----

    fn at(&self, x: i32) -> Option<&Slot> { let x = x as f32; self.slots.iter().filter(|s| s.kind != Kind::Line && !s.leaves).find(|s| (x - s.x).abs() <= (s.size / ICON * SLOT * self.k) / 2.0) }
    pub fn point(&mut self, x: i32) -> Option<Kind> {
        if !self.hot { self.sheet.watch(); } self.to = (x as f32 - self.left()) / self.k; if !self.hot && self.level < 0.05 { self.x = self.to; } self.hot = true; self.busy = true; self.over = self.at(x).map(|s| s.kind.clone()); self.over.clone()
    }
    pub fn leave(&mut self) { self.hot = false; self.over = None; self.busy = true; }
    /// The place among the programs that belongs to a point.
    pub fn place_of(&self, x: i32) -> usize { (((x as f32 - self.left()) / self.k - SLOT) / SLOT).max(0.0) as usize }
    /// Where an icon is, in pixels on the screen, for what opens above it.
    pub fn bounds(&self, kind: &Kind) -> RECT { let half = (ICON * self.k / 2.0) as i32; let x = self.sheet.x + self.slots.iter().find(|s| s.kind == *kind).map_or(self.sheet.wide() / 2, |s| s.x as i32); let top = self.sheet.y + self.top(); RECT { left: x - half, right: x + half, top, bottom: top + (TALL * self.k) as i32 } }
    /// Where an icon stands at rest: its middle, and the upper edge of the glass.
    pub fn stands(&self, kind: &Kind) -> (i32, i32) { let mut x = 0.0; for s in &self.slots { if s.kind == *kind { x += s.wide / 2.0; break; } x += s.wide; } (self.sheet.x + (self.left() + x * self.k) as i32, self.sheet.y + self.top()) }
    pub fn report(&self) -> serde_json::Value { let (x, y) = (self.sheet.x as f32, self.sheet.y as f32); serde_json::json!({ "glass": [x + self.glass.x, y + self.glass.y, x + self.glass.x + self.glass.w, y + self.glass.y + self.glass.h], "level": self.level, "tag": if self.tag_light > 0.5 { self.tag.0.as_str() } else { "" }, "slots": self.slots.iter().filter(|s| s.kind != Kind::Line).map(|s| serde_json::json!({ "key": s.kind.key(), "name": s.name, "x": x + s.x, "size": s.size, "dot": s.dot, "hops": s.hop.is_some() })).collect::<Vec<_>>() }) }
    fn left(&self) -> f32 { (self.sheet.wide() as f32 - (self.row() + 2.0 * PAD) * self.k) / 2.0 + PAD * self.k }

    /// Moves everything on by some milliseconds and draws it. While `still`, nothing grows and no name shows.
    pub fn frame(&mut self, ms: f32, look: &Look, studio: &Studio, still: bool, t: f64) {
        let want = if self.hot && look.magnify && !still { 1.0 } else { 0.0 }; self.level += (want - self.level) * (1.0 - (-ms / (58.0 * look.time)).exp()); self.x += (self.to - self.x) * (1.0 - (-ms / (24.0 * look.time)).exp());
        let mut rests = (want - self.level).abs() < 0.002 && (self.to - self.x).abs() < 0.2; if rests { (self.level, self.x) = (want, self.to); }
        for s in &mut self.slots { let to = if s.leaves { 0.0 } else if s.kind == Kind::Line { LINE } else { SLOT }; if s.wide != to { s.wide += (to - s.wide) * (1.0 - (-ms / (62.0 * look.time)).exp()); if (s.wide - to).abs() < 0.4 { s.wide = to; } rests = false; } if let Some(h) = &s.hop { rests = false; if h.from.elapsed().as_millis() as f32 >= h.times as f32 * 520.0 * look.time { s.hop = None; } } }
        self.slots.retain(|s| !(s.leaves && s.wide == 0.0));
        let named = self.over.as_ref().and_then(|o| self.slots.iter().find(|s| s.kind == *o)).map(|s| s.name.clone()); if let Some(n) = named { if self.tag.0 != n { let style = Style { most: 260.0, ..Style::plain(13.0, 0xFFFF_FFFF) }; let (w, h) = studio.measure(&n, &style); let (w, h) = (w.ceil() + 24.0, h.ceil() + 11.0); let k = self.scale; self.tag = (n.clone(), studio.draw((w * k).ceil() as i32, (h * k).ceil() as i32, k, |p| { p.round(0.0, 0.0, w, h, 8.0, Fill::One(0xEE1A_2130)); p.frame(0.0, 0.0, w, h, 8.0, 0x24FF_FFFF); p.text(&n, 12.0, h / 2.0 - 0.5, &style); })); } }
        let seen = if self.over.is_some() && !still && !self.nameless { 1.0 } else { 0.0 }; self.tag_light += (seen - self.tag_light) * (1.0 - (-ms / 45.0).exp()); if (seen - self.tag_light).abs() < 0.02 { self.tag_light = seen; } else { rests = false; }
        self.busy = !rests; self.paint(t, look.time, true);
    }

    /// Icons near the pointer grow, those beside them make room, and the glass goes along. What lies under the pointer stays there.
    pub fn paint(&mut self, t: f64, time: f32, whole: bool) {
        let (k, top, row, left) = (self.k, self.top(), self.row(), self.left()); let mut places = Vec::with_capacity(self.slots.len()); let mut x = 0.0; for s in &self.slots { places.push((x, s.wide, s.kind != Kind::Line)); x += s.wide; }
        let (more, before) = grow(&places, self.x, self.level); let sum: f32 = more.iter().sum(); let mut so_far = 0.0;
        for (i, s) in self.slots.iter_mut().enumerate() { s.x = left + (places[i].0 + s.wide / 2.0 + so_far + more[i] / 2.0 - before) * k; s.size = ICON + more[i]; so_far += more[i]; }
        let (gx, gw) = (left - (PAD + before) * k, (row + 2.0 * PAD + sum) * k); let tall = (TALL * k).round(); self.glass = Round { x: if self.busy { gx } else { gx.round() }, y: top as f32, w: gw, h: tall, r: 20.0 * k };
        // At rest only what falls over the glass moves: then the glass is taken as it was, and all around it stays.
        let rest = !self.busy && self.level == 0.0 && self.tag_light == 0.0; let (wide, a) = (self.sheet.wide(), (top * self.sheet.wide()) as usize); let b = a + (tall as i32 * wide) as usize; let again = rest && !whole && !self.new && self.base.len() == b - a;
        if !self.ends.fits(self.glass, k) { self.ends = Ends::new(self.glass, k); }
        let part = RECT { left: (self.glass.x as i32).max(0), top, right: ((self.glass.x + self.glass.w) as i32 + 1).min(self.sheet.wide()), bottom: top + tall as i32 }; let place = (self.glass.x, top as f32, self.glass.w / k, 20.0);
        if again && !self.seen.is_empty() { if let Some((o, _)) = &self.ornament { let mut v = self.sheet.view(); o.step(&mut v, &self.base, &self.front, top, &mut self.seen, place, t); self.sheet.show(1.0, Some(part)); return; } } self.seen.clear();
        // The next step needs what lies before the petals on its own.
        let apart = again && self.ornament.is_some(); if apart { self.front = Pix::new(wide, tall as i32); }
        let mut v = self.sheet.view(); if again { v.px[a..b].copy_from_slice(&self.base); } else { v.clear(); v.ends(&self.ends, self.glass); v.glass(&self.field, top, self.glass, k.max(1.0)); if rest { self.base = v.px[a..b].to_vec(); } }
        if let (Some((o, _)), false) = (&self.ornament, apart) { o.draw(&mut v, place.0, place.1, place.2, place.3, t); }
        let mut v = if apart { self.front.view() } else { v }; let top = if apart { 0 } else { top }; let floor = top as f32 + 54.0 * k; // where the icons stand
        for s in &self.slots {
            if s.kind == Kind::Line { v.round(Round { x: s.x.round() - k.max(1.0) / 2.0, y: (top as f32 + 11.0 * k).round(), w: k.max(1.0).round(), h: (42.0 * k).round(), r: 0.0 }, 0x24FF_FFFF, 1.0); continue; }
            let up = s.hop.as_ref().map_or(0.0, |h| { let c = (h.from.elapsed().as_secs_f32() * 1000.0 / (520.0 * time)).fract(); let c = 1.0 - (2.0 * c - 1.0).abs(); 22.0 * (1.0 - (1.0 - c) * (1.0 - c)) }); let part = (s.wide / SLOT).min(1.0); let g = s.size / ICON * part;
            let light = if self.pressed.as_ref() == Some(&s.kind) { 0.6 } else { 1.0 } * part; let side = 46.0 * k * g; let (ix, iy) = (s.x - side / 2.0, floor - (47.0 * g + up) * k);
            if self.level > 0.0 && s.size > ICON { let half = SLOT * k * g / 2.0; let (a, b) = (((s.x - half) as i32).max(0), ((s.x + half) as i32).min(v.w)); for y in (iy as i32).max(0)..top { for d in &mut v.px[(y * v.w + a) as usize..(y * v.w + b.max(a)) as usize] { if *d >> 24 == 0 { *d = 0x0100_0000; } } } } // so that the pointer finds the whole icon
            if let Some(i) = self.icons.get(s.kind.key()) { if g == 1.0 && up == 0.0 { v.put_faded(&i.rest, (s.x - i.rest.w as f32 / 2.0).round() as i32, iy.round() as i32, light); } else { v.put_scaled(&i.big, ix, iy, side, side, light); } }
            if s.dot > 0 { let r = 2.0 * k; v.round(Round { x: (s.x - r).round(), y: top as f32 + 56.0 * k, w: 2.0 * r, h: 2.0 * r, r }, if s.dot == 2 { self.accent } else { 0xD3FF_FFFF }, 1.0); }
        }
        if self.tag_light > 0.0 { if let Some(s) = self.over.as_ref().and_then(|o| self.slots.iter().find(|s| s.kind == *o)).or_else(|| self.slots.iter().find(|s| s.name == self.tag.0)) { let y = floor - s.size * k - 9.0 * k - self.tag.1.h as f32; let x = (s.x - self.tag.1.w as f32 / 2.0).clamp(0.0, (v.w - self.tag.1.w).max(0) as f32); v.put_faded(&self.tag.1, x.round() as i32, y.max(0.0).round() as i32, self.tag_light); } }
        if apart { let mut v = self.sheet.view(); if let Some((o, _)) = &self.ornament { o.step(&mut v, &self.base, &self.front, part.top, &mut self.seen, place, t); } } self.new = false; self.sheet.show(1.0, if again { Some(part) } else { None });
    }
    pub fn cover(&mut self, covered: bool) { if self.covered != covered { self.covered = covered; self.sheet.front(!covered); } }
}

#[cfg(test)] mod tests {
    use super::*;
    fn row() -> Vec<(f32, f32, bool)> { (0..8).map(|i| (i as f32 * SLOT, SLOT, true)).collect() }
    #[test] fn the_icon_under_the_pointer_is_the_largest() { let (m, _) = grow(&row(), 3.5 * SLOT, 1.0); assert!((m[3] - 24.0).abs() < 0.01); assert!(m[2] < m[3] && m[4] < m[3] && (m[2] - m[4]).abs() < 0.01); assert_eq!(m[7], 0.0); }
    #[test] fn what_lies_under_the_pointer_stays_there() { for x in [10.0f32, 100.0, 215.0, 400.0] { let r = row(); let (m, before) = grow(&r, x, 1.0); let mut sum = 0.0; for (i, &(left, wide, _)) in r.iter().enumerate() { if x >= left && x < left + wide { let share = (x - left) / wide; let now = left + sum - before + share * (wide + m[i]); assert!((now - x).abs() < 0.01, "{x} {now}"); } sum += m[i]; } } }
    #[test] fn nothing_grows_at_rest() { let (m, b) = grow(&row(), 100.0, 0.0); assert!(m.iter().all(|&v| v == 0.0) && b == 0.0); }
}
