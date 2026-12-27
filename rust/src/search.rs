//! The search: one line to type in, what most people open while nothing is typed, and what was found below it.

use crate::{edit::Edit, find::{Hit as Found, Kind}, panel::{Area, Hit, Layer, Panel}, studio::{Fill, Studio, Style, BIG, QUIET, RULE, SMALL, TILE}, theme::Look};

pub const WIDE: f32 = 720.0; const HEAD: f32 = 70.0; const ROW: f32 = 46.0; const NAME: f32 = 29.0; const FOOT: f32 = 38.0; const LIST: f32 = 530.0; const LEFT: f32 = 68.0; const RIGHT: f32 = 634.0;
pub const MOST: f32 = HEAD + 1.0 + 6.0 + LIST + 8.0 + FOOT;

#[derive(Default)] pub struct Search { pub edit: Edit, pub found: Vec<Found>, pub suggested: Vec<Found>, pub chosen: usize, scroll: f32, to: f32, shift: f32, pub ready: bool, pub took: f32 }

impl Search {
    fn typed(&self) -> bool { !self.edit.text().trim().is_empty() }
    fn long(&self) -> f32 { self.found.iter().map(|f| ROW + if f.section.is_some() { NAME } else { 0.0 }).sum() }
    fn list(&self) -> f32 { self.long().min(LIST) }
    pub fn tall(&self) -> f32 { let body = if self.typed() { 6.0 + self.list() + 8.0 } else { 38.0 + 98.0 * (self.suggested.len().div_ceil(6).max(1)) as f32 + 12.0 }; HEAD + 1.0 + body + if self.typed() || !self.ready { FOOT } else { 0.0 } }
    pub fn show(&mut self, found: Vec<Found>) { self.found = found; self.chosen = 0; self.scroll = 0.0; self.to = 0.0; }
    fn top(&self, n: usize) -> f32 { self.found[..n].iter().map(|f| ROW + if f.section.is_some() { NAME } else { 0.0 }).sum() }
    pub fn choose(&mut self, step: i32) {
        if self.found.is_empty() { return; } self.chosen = (self.chosen as i32 + step).clamp(0, self.found.len() as i32 - 1) as usize; let top = self.top(self.chosen); let bottom = top + ROW + if self.found[self.chosen].section.is_some() { NAME } else { 0.0 }; self.to = self.to.min(top).max(bottom - self.list()).clamp(0.0, (self.long() - self.list()).max(0.0));
    }
    pub fn wheel(&mut self, by: f32) { self.to = (self.to - by).clamp(0.0, (self.long() - self.list()).max(0.0)); }
    /// Glides on to where it was scrolled. True if the list has to be drawn again.
    pub fn step(&mut self, ms: f32) -> bool { if self.scroll == self.to { return false; } self.scroll += (self.to - self.scroll) * (1.0 - (-ms / 55.0).exp()); if (self.to - self.scroll).abs() < 0.4 { self.scroll = self.to; } true }
    pub fn moves(&self) -> bool { self.scroll != self.to }
    pub fn chosen(&self) -> Option<&Found> { if self.typed() { self.found.get(self.chosen) } else { None } }
    fn style(c: u32) -> Style<'static> { Style { font: BIG, ..Style::plain(25.0, c) } }
    /// The place between two letters that lies nearest.
    pub fn letter(&self, x: f32, s: &Studio) -> usize { let at = |n: usize| LEFT - self.shift + s.measure(&self.edit.before(n), &Self::style(0)).0; (0..=self.edit.len()).min_by(|&a, &b| (at(a) - x).abs().total_cmp(&(at(b) - x).abs())).unwrap_or(0) }

    pub fn layers(&mut self, s: &Studio, look: &Look, p: &mut Panel) {
        let k = p.k; let text = self.edit.text(); let (a, b) = self.edit.marked(); let wide = |n: usize| s.measure(&self.edit.before(n), &Self::style(0)).0; let caret = wide(self.edit.caret()); let room = RIGHT - LEFT;
        self.shift = self.shift.min(caret).max(caret - room).clamp(0.0, (wide(self.edit.len()) - room).max(0.0)); let shift = self.shift; let from = wide(a); let to = wide(b);
        p.caret = Some(Area::new(LEFT + caret - shift, 20.0, 1.5, 30.0)); let mut out = Vec::new(); let heading = Style { font: SMALL, weight: 600, ..Style::plain(12.0, QUIET) }; let small = |c| Style { font: SMALL, ..Style::plain(12.5, c) };
        out.push(Layer::new(s, k, Area::new(0.0, 0.0, WIDE, HEAD + 1.0), false, |p, _| { p.icon(0xE721, 37.0, 35.0, 26.0, 0xFFFF_FFFF); let (w, h) = s.measure("Esc", &heading); p.round(700.0 - w - 18.0, 35.0 - h / 2.0 - 4.0, w + 18.0, h + 8.0, 8.0, Fill::One(TILE)); p.text("Esc", 700.0 - w - 9.0, 35.0, &heading); p.round(0.0, HEAD, WIDE, 1.0, 0.0, Fill::One(RULE)); }));
        out.push(Layer::new(s, k, Area::new(LEFT - 2.0, 0.0, room + 6.0, HEAD), false, |p, o| { o.spot(Hit::Query, &text, Area::new(LEFT - 2.0, 0.0, room + 6.0, HEAD), 0.0, 0); if a != b { o.marks.push((Area::new(LEFT + from - shift, 19.0, to - from, 32.0), look.deep & 0xFF_FFFF | 0x8000_0000)); } if text.is_empty() { p.text("Search", LEFT, 35.0, &Self::style(QUIET)); } else { p.text(&text, LEFT - shift, 35.0, &Self::style(0xFFFF_FFFF)); } }));
        if !self.typed() {
            let all = &self.suggested; let rows = all.len().div_ceil(6).max(1) as f32; out.push(Layer::new(s, k, Area::new(0.0, HEAD + 1.0, WIDE, 38.0 + 98.0 * rows + 12.0), true, |p, o| {
                p.text("Suggested", 26.0, HEAD + 23.0, &heading); for (i, f) in all.iter().enumerate() { tile(s, p, o, Hit::Suggested(i), f, Area::new(14.0 + 115.33 * (i % 6) as f32, HEAD + 39.0 + 98.0 * (i / 6) as f32, 115.33, 98.0), 42.0); }
            }));
        } else {
            let place = Area::new(10.0, HEAD + 7.0, WIDE - 20.0, self.list()); let mut y = place.y - self.scroll; let (found, chosen) = (&self.found, self.chosen); out.push(Layer::new(s, k, place, false, |p, o| for (i, f) in found.iter().enumerate() {
                let head = if f.section.is_some() { NAME } else { 0.0 }; let top = y + head; let m = top + ROW / 2.0; y = top + ROW; if y < place.y || top - head > place.y + place.h { continue; } if let Some(t) = f.section { p.text(t, 24.0, top - 13.0, &heading); }
                o.spot(Hit::Row(i), &f.name, Area::new(10.0, top, WIDE - 20.0, ROW), 14.0, if i == chosen { 0x26FF_FFFF } else { 0 });
                if matches!(f.kind, Kind::Sum | Kind::Web) { p.round(23.0, m - 15.0, 30.0, 30.0, 9.0, Fill::One(look.deep & 0xFF_FFFF | 0x3D00_0000)); p.icon(if f.kind == Kind::Sum { 0xE8EF } else { 0xE774 }, 38.0, m, 18.0, look.light); } else { o.image(f.icon(), 23.0, m - 15.0, 30.0); }
                let d = small(QUIET); let d = Style { most: 260.0, ..d }; let (w, _) = s.measure(&f.detail, &d); p.text(&f.detail, WIDE - 23.0 - w, m, &d); let title = if f.kind == Kind::Sum { Style { weight: 600, ..Style::plain(21.0, 0xFFFF_FFFF) } } else { Style::plain(15.5, 0xFFFF_FFFF) }; p.text(&f.name, LEFT - 1.0, m, &Style { most: WIDE - 23.0 - w - 16.0 - LEFT, ..title });
            }));
        }
        if self.typed() || !self.ready { let y = self.tall() - FOOT; let (typed, ready) = (self.typed(), self.ready); out.push(Layer::new(s, k, Area::new(0.0, y, WIDE, FOOT), false, |p, _| { let st = Style { font: SMALL, ..Style::plain(12.0, QUIET) }; p.round(0.0, y, WIDE, 1.0, 0.0, Fill::One(RULE)); let m = y + FOOT / 2.0; if typed { p.text("↵  Open", 24.0, m, &st); p.text("Ctrl ↵  Show in folder", 96.0, m, &st); } if !ready { let t = "Preparing search…"; p.text(t, WIDE - 24.0 - s.measure(t, &st).0, m, &st); } })); }
        p.tall(self.tall()); p.fill(out);
    }
}


/// An icon with its name below.
pub fn tile(s: &Studio, p: &crate::studio::Pen, o: &mut crate::panel::Parts, hit: Hit, f: &Found, a: Area, size: f32) {
    let st = Style { font: SMALL, most: a.w - 12.0, ..Style::plain(12.5, 0xFFFF_FFFF) }; let (w, h) = s.measure(&f.name, &st); let top = a.y + (a.h - size - 9.0 - h) / 2.0; o.spot(hit, &f.name, a, 15.0, 0); o.image(f.icon(), a.x + (a.w - size) / 2.0, top, size); p.text(&f.name, a.x + (a.w - w) / 2.0, top + size + 9.0 + h / 2.0, &st);
}

#[cfg(test)] mod tests {
    use super::*;
    fn many(n: usize) -> Search { let mut s = Search { ready: true, ..Default::default() }; s.edit.set("a"); s.show((0..n).map(|i| Found { section: if i % 5 == 0 { Some("Apps") } else { None }, ..Found::new("x", "", Kind::App, "x") }).collect()); s }
    #[test] fn the_chosen_one_is_always_in_sight() { let mut s = many(16); for i in 1..16 { s.choose(1); s.step(9999.0); let (top, tall) = (s.top(i), ROW); let bottom = top + tall + if s.found[i].section.is_some() { NAME } else { 0.0 }; assert!(bottom - s.scroll <= s.list() + 0.5 && top - s.scroll >= -0.5, "{i}"); } s.choose(9); assert_eq!(s.chosen, 15); for _ in 0..20 { s.choose(-1); } s.step(9999.0); assert_eq!((s.chosen, s.scroll), (0, 0.0)); }
    #[test] fn never_higher_than_there_is_room() { assert!(many(60).tall() <= MOST); assert_eq!(many(1).tall(), HEAD + 1.0 + 6.0 + ROW + NAME + 8.0 + FOOT); }
}
