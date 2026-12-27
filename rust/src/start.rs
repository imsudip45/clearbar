//! What the Start button opens: your programs, the files you used last, and the way out.

use crate::{find::Hit as Found, panel::{Area, Hit, Layer, Panel}, pix::Pix, search::tile, studio::{Fill, Studio, Style, QUIET, RULE, SMALL, TILE}, theme::Look};

pub const WIDE: f32 = 670.0; pub const TALL: f32 = 632.0; const TOP: f32 = 82.0; const LIST: f32 = 122.0; const END: f32 = 560.0; const FOOT: f32 = 568.0; const CELL: (f32, f32) = (105.0, 98.0); const ROW: f32 = 46.0; const LETTER: f32 = 31.0;

#[derive(Default)] pub struct Start { pub pins: Vec<Found>, pub recent: Vec<Found>, pub apps: Vec<Found>, pub all: bool, scroll: f32, to: f32, pub name: String, pub face: Option<Pix> }

fn letter(name: &str) -> char { name.chars().next().filter(|c| c.is_alphabetic()).and_then(|c| c.to_uppercase().next()).unwrap_or('#') }

impl Start {
    fn room(&self) -> f32 { if self.all { END - LIST } else if self.recent.is_empty() { 436.0 } else { 294.0 } }
    fn begins(&self, i: usize) -> bool { i == 0 || letter(&self.apps[i].name) != letter(&self.apps[i - 1].name) }
    fn long(&self) -> f32 { if self.all { (0..self.apps.len()).map(|i| ROW + if self.begins(i) { LETTER } else { 0.0 }).sum() } else { self.pins.len().div_ceil(6) as f32 * CELL.1 } }
    fn end(&self) -> f32 { (self.long() - self.room()).max(0.0) }
    pub fn page(&mut self, all: bool) { self.all = all; self.scroll = 0.0; self.to = 0.0; }
    pub fn wheel(&mut self, by: f32) { self.to = (self.to - by).clamp(0.0, self.end()); }
    pub fn moves(&self) -> bool { self.scroll != self.to.min(self.end()) }
    /// Scrolls until a program in the list of all is in sight.
    pub fn reach(&mut self, i: usize) { let top: f32 = (0..i).map(|n| ROW + if self.begins(n) { LETTER } else { 0.0 }).sum(); let bottom = top + ROW + if self.begins(i) { LETTER } else { 0.0 }; self.to = self.to.min(top).max(bottom - self.room()).clamp(0.0, self.end()); }
    pub fn step(&mut self, ms: f32) -> bool { self.to = self.to.min(self.end()); if self.scroll == self.to { return false; } self.scroll += (self.to - self.scroll) * (1.0 - (-ms / 55.0).exp()); if (self.to - self.scroll).abs() < 0.4 { self.scroll = self.to; } true }

    pub fn layers(&self, s: &Studio, look: &Look, p: &mut Panel) {
        let k = p.k; let ink = 0xFFFF_FFFF; let heading = Style { font: SMALL, weight: 600, ..Style::plain(12.0, QUIET) }; let inner = WIDE - 40.0; let mut out = Vec::new();
        out.push(Layer::new(s, k, Area::new(0.0, 0.0, WIDE, TOP - 8.0), false, |p, o| { o.spot(Hit::Search, "Search", Area::new(20.0, 20.0, inner, 48.0), 15.0, TILE); p.icon(0xE721, 47.0, 44.0, 18.0, ink); p.text("Type to search", 70.0, 44.0, &Style::plain(15.0, QUIET)); }));
        let place = Area::new(20.0, LIST, inner + 10.0, self.room());
        if self.all {
            out.push(Layer::new(s, k, Area::new(0.0, TOP, WIDE, 40.0), true, |p, o| { o.spot(Hit::Back, "Back", Area::new(20.0, TOP, 34.0, 34.0), 15.0, 0); p.icon(0xE76B, 37.0, TOP + 17.0, 14.0, ink); p.text("All apps", 62.0, TOP + 17.0, &Style { weight: 600, ..Style::plain(16.0, ink) }); }));
            out.push(Layer::new(s, k, place, true, |p, o| { let mut y = place.y - self.scroll; for (i, f) in self.apps.iter().enumerate() {
                let head = if self.begins(i) { LETTER } else { 0.0 }; let top = y + head; y = top + ROW; if y < place.y || top - head > place.y + place.h { continue; } if head > 0.0 { p.text(&letter(&f.name).to_string(), 34.0, top - 13.0, &heading); }
                let m = top + ROW / 2.0; o.spot(Hit::App(i), &f.name, Area::new(20.0, top, inner - 2.0, ROW), 15.0, 0); o.image(f.icon(), 32.0, m - 14.0, 28.0); p.text(&f.name, 74.0, m, &Style { most: inner - 80.0, ..Style::plain(14.5, ink) });
            } self.bar(p, place); }));
        } else {
            out.push(Layer::new(s, k, Area::new(0.0, TOP, WIDE, 40.0), true, |p, o| { p.text("Pinned", 26.0, TOP + 17.0, &heading); let st = Style::plain(13.0, ink); let w = s.measure("All apps", &st).0; let x = WIDE - 20.0 - w - 28.0; o.spot(Hit::All, "All apps", Area::new(x, TOP + 1.0, w + 28.0, 32.0), 15.0, TILE); p.text("All apps", x + 14.0, TOP + 17.0, &st); }));
            out.push(Layer::new(s, k, place, true, |p, o| { for (i, f) in self.pins.iter().enumerate() { let a = Area::new(20.0 + CELL.0 * (i % 6) as f32, place.y - self.scroll + CELL.1 * (i / 6) as f32, CELL.0, CELL.1); if a.y + a.h < place.y || a.y > place.y + place.h { continue; } tile(s, p, o, Hit::Pin(i), f, a, 40.0); } self.bar(p, place); }));
            if !self.recent.is_empty() { out.push(Layer::new(s, k, Area::new(0.0, 420.0, WIDE, END - 420.0), true, |p, o| {
                p.text("Recent", 26.0, 432.0, &heading); for (i, f) in self.recent.iter().enumerate() { let a = Area::new(20.0 + inner / 2.0 * (i % 2) as f32, 446.0 + 52.0 * (i / 2) as f32, inner / 2.0, 52.0); let m = a.y + 26.0; o.spot(Hit::Recent(i), &f.name, a, 15.0, 0); o.image(f.icon(), a.x + 12.0, m - 13.0, 26.0); let most = a.w - 62.0; p.text(&f.name, a.x + 50.0, m - 8.5, &Style { most, ..Style::plain(13.5, ink) }); p.text(&f.detail, a.x + 50.0, m + 8.5, &Style { most, ..Style::plain(12.0, QUIET) }); }
            })); }
        }
        out.push(Layer::new(s, k, Area::new(0.0, FOOT, WIDE, TALL - FOOT), false, |p, o| {
            p.round(0.0, FOOT, WIDE, 1.0, 0.0, Fill::One(RULE)); let m = FOOT + 32.5; let st = Style { most: 300.0, ..Style::plain(14.0, ink) }; let w = s.measure(&self.name, &st).0; o.spot(Hit::User, "Account", Area::new(18.0, m - 23.0, 8.0 + 32.0 + 12.0 + w + 16.0, 46.0), 15.0, 0);
            if self.face.is_some() { o.image("face", 26.0, m - 16.0, 32.0); } else { p.round(26.0, m - 16.0, 32.0, 32.0, 16.0, Fill::Metal(look.light, look.deep)); let i: String = self.name.chars().take(1).flat_map(|c| c.to_uppercase()).collect(); let st = Style { weight: 600, ..Style::plain(14.0, 0xFF10_151F) }; let w = s.measure(&i, &st).0; p.text(&i, 42.0 - w / 2.0, m, &st); } p.text(&self.name, 70.0, m, &st);
            for (i, (hit, name, icon)) in [(Hit::Documents, "Documents", 0xE838), (Hit::Downloads, "Downloads", 0xE896), (Hit::Settings, "Windows settings", 0xE713), (Hit::Power, "Power", 0xE7E8)].into_iter().enumerate() { let x = WIDE - 18.0 - 42.0 * (4 - i) as f32; o.spot(hit, name, Area::new(x, m - 21.0, 42.0, 42.0), 15.0, 0); p.icon(icon, x + 21.0, m, 19.0, ink); }
        }));
        p.fill(out);
    }
    /// A thin bar at the side, only where there is more than fits.
    fn bar(&self, p: &crate::studio::Pen, a: Area) { let (long, room) = (self.long(), self.room()); if long > room { let h = (room * room / long).max(28.0); p.round(a.x + a.w - 6.0, a.y + (room - h) * self.scroll / self.end(), 4.0, h, 2.0, Fill::One(0x5FFF_FFFF)); } }
}

#[cfg(test)] mod tests {
    use super::*; use crate::find::Kind;
    #[test] fn letters_stand_above_the_first_of_each() { let s = Start { apps: ["7-Zip", "Alarm", "Audio", "Éclair", "edge"].iter().map(|n| Found::new(n, "", Kind::App, n)).collect(), all: true, ..Default::default() }; assert_eq!((0..5).map(|i| s.begins(i)).collect::<Vec<_>>(), [true, true, false, true, true]); assert_eq!(s.long(), 5.0 * ROW + 4.0 * LETTER); }
    #[test] fn scrolling_ends_where_the_list_does() { let mut s = Start { pins: (0..30).map(|i| Found::new(&i.to_string(), "", Kind::App, "x")).collect(), ..Default::default() }; s.wheel(-9999.0); s.step(9999.0); assert_eq!(s.scroll, 5.0 * 98.0 - 436.0); s.pins.truncate(6); s.step(9999.0); assert_eq!(s.scroll, 0.0); }
}
