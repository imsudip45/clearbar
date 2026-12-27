//! Quick settings: tiles that can be arranged, sliders, and pages for sound, Wi-Fi and Bluetooth.

use crate::{edit::Edit, keys, menu::Line, panel::{Area, Hit, Layer, Panel, Parts, Scroll}, panels::Which, radio::{self, Device, Kind, Network, Wifi}, sound::{self, Output, Program}, status::{self, battery_icon, sound_icon, Net}, studio::{Fill, Pen, Studio, Style, BIG, QUIET, RULE, SMALL, TILE}, switches, theme::Look, App};
use std::{collections::HashMap, time::{Duration, Instant}};

pub const WIDE: f32 = 380.0; pub const MOST: f32 = 800.0; const PAD: f32 = 18.0; const INNER: f32 = WIDE - 2.0 * PAD; const FLOW: f32 = 356.0; const CELL: f32 = 78.0; pub const INK: u32 = 0xFFFF_FFFF; const DARK: u32 = 0xFF10_151F; pub const HOVER: u32 = 0x26FF_FFFF;

// ---- what a tile can be for ----

/// Id, name, icon, and whether it opens a list. One that does is switched by its round icon.
const ALL: [(&str, &str, u16, bool); 20] = [("wifi", "Wi-Fi", 0xE701, true), ("bluetooth", "Bluetooth", 0xE702, true), ("sound", "Sound", 0xE767, true), ("night", "Night light", 0xF08C, false), ("mic", "Microphone", 0xE720, false), ("dark", "Dark mode", 0xE708, false), ("awake", "Keep awake", 0xEC32, false), ("flight", "Flight mode", 0xE709, false), ("snip", "Screenshot", 0xE7A8, false),
    ("project", "Project screen", 0xEBC6, false), ("cast", "Cast", 0xEC15, false), ("clipboard", "Clipboard", 0xE77F, false), ("emoji", "Emoji", 0xE76E, false), ("keys", "Keyboard", 0xE765, false), ("calculator", "Calculator", 0xE8EF, false), ("monitor", "System monitor", 0xE9D9, false), ("files", "File Explorer", 0xE838, false), ("desktop", "Show desktop", 0xE7F4, false), ("lock", "Lock", 0xE72E, false), ("hide", "Auto-hide", 0xE74B, false)];
const FIRST: [&str; 6] = ["wifi", "bluetooth", "sound", "mic", "night", "dark"];
fn plain(entry: &str) -> &str { entry.strip_suffix("|small").unwrap_or(entry) }
fn small(entry: &str) -> bool { entry.ends_with("|small") }
fn shows(entry: &str) -> bool { let id = plain(entry); id.strip_prefix("app:").map_or(ALL.iter().any(|a| a.0 == id), |t| !t.is_empty()) }
/// Those that were chosen, each once, without what does not exist.
fn chosen(list: Option<Vec<String>>) -> Vec<String> { let mut out: Vec<String> = Vec::new(); for e in list.unwrap_or_else(|| FIRST.iter().map(|s| s.to_string()).collect()) { if shows(&e) && !out.iter().any(|o| plain(o) == plain(&e)) { out.push(e); } } out }
/// Where each tile goes, and how high they are together.
fn flow(wide: impl Iterator<Item = f32>, room: f32, tall: f32) -> (Vec<(f32, f32)>, f32) { let (mut x, mut y, mut out) = (0.0, 0.0, Vec::new()); for w in wide { if x > 0.0 && x + w > room + 0.1 { x = 0.0; y += tall; } out.push((x, y)); x += w; } let h = if out.is_empty() { 0.0 } else { y + tall }; (out, h) }
fn wide(entry: &str) -> f32 { if small(entry) { 88.5 } else { 177.0 } }

#[derive(Clone, Copy, PartialEq, Default, Debug)] pub enum Page { #[default] Main, Sound, Wifi, Blue }
#[derive(Clone, PartialEq, Default)] struct Facts { net: Option<Net>, sound: Option<(i32, bool)>, mic: Option<bool>, battery: Option<(i32, bool)>, dark: bool, night: bool, away: bool, warmth: i32, hides: Vec<String> }
struct Held { id: String, from: (f32, f32), moved: bool, /// Where it was while the tiles were still on their way. Looked at again once they are there.
    waits: Option<(f32, f32)> }

#[derive(Default)] pub struct Quick {
    pub page: Page, pub editing: bool, tiles: Vec<String>, names: HashMap<String, String>, room: f32, now: Facts, wifi_on: Option<bool>, blue_on: Option<bool>, bright: Option<i32>, awake: bool, warm_ready: bool, says: HashMap<&'static str, &'static str>, lit: HashMap<String, f32>, glides: HashMap<String, (f32, f32, f32)>, held: Option<Held>,
    tiles_scroll: Scroll, chips_scroll: Scroll, list_scroll: Scroll, chips: Vec<String>, outputs: Vec<Output>, programs: Vec<Program>, wifi: Wifi, asked: bool, devices: Vec<Device>, found: Vec<Device>, nearby: bool, working: Option<String>, problem: Option<&'static str>, pub asks: Option<Network>, pub edit: Edit, /// A slider was moved. Shown with the next frame, however many times it moves until then.
    pub slid: bool, turn: u32, look: Option<Instant>,
}

/// A track with what is set, and a knob. The knob is 20 wide.
fn slider(p: &Pen, look: &Look, a: &Area, percent: i32, on: bool) { let m = a.y + a.h / 2.0; let x = a.x + (a.w - 20.0) * percent.clamp(0, 100) as f32 / 100.0; let f = |c: u32| if on { c } else { faded(c) }; p.round(a.x, m - 4.0, a.w, 8.0, 4.0, Fill::One(0x33FF_FFFF)); p.round(a.x, m - 4.0, x - a.x + 11.0, 8.0, 4.0, Fill::Metal(f(look.light), f(look.deep))); p.round(x - 0.5, m - 10.5, 21.0, 21.0, 10.5, Fill::One(0x5910_1826)); p.round(x + 0.5, m - 9.5, 19.0, 19.0, 9.5, Fill::One(f(INK))); }
pub fn percent_at(a: &Area, x: f32) -> i32 { ((x - a.x - 10.0) / (a.w - 20.0) * 100.0).round().clamp(0.0, 100.0) as i32 }
/// A switch, 44 wide, from its left end. `lit` goes from 0 to 1 while it turns on.
pub fn toggle(p: &Pen, look: &Look, x: f32, m: f32, lit: f32, there: bool) {
    let f = |c: u32| if there { c } else { faded(c) }; p.round(x, m - 12.0, 44.0, 24.0, 12.0, Fill::One(f(HOVER))); p.frame(x, m - 12.0, 44.0, 24.0, 12.0, RULE); if lit > 0.0 { p.round(x, m - 12.0, 44.0, 24.0, 12.0, Fill::Metal(clear(look.light, lit), clear(look.deep, lit))); }
    let t = 1.0 - (1.0 - lit).powi(3); p.dot(x + 12.0 + 20.0 * t, m, 8.0, 8.0, f(between(INK, DARK, lit)));
}
fn faded(c: u32) -> u32 { c & 0xFF_FFFF | (c >> 25) << 24 }
fn clear(c: u32, part: f32) -> u32 { c & 0xFF_FFFF | (((c >> 24) as f32 * part) as u32) << 24 }
fn between(a: u32, b: u32, t: f32) -> u32 { (0..4).fold(0, |o, n| { let f = |c: u32| (c >> (n * 8) & 255) as f32; o | ((f(a) + (f(b) - f(a)) * t) as u32) << (n * 8) }) }
pub fn heading() -> Style<'static> { Style { font: SMALL, weight: 600, ..Style::plain(12.0, QUIET) } }
pub fn quiet() -> Style<'static> { Style { font: SMALL, ..Style::plain(12.0, QUIET) } }
fn title() -> Style<'static> { Style { font: BIG, weight: 600, ..Style::plain(18.0, INK) } }

impl Quick {
    /// Whether a tile is on. None for one that only opens something.
    pub fn on(&self, i: usize, by_icon: bool) -> Option<bool> { let t = self.tiles.get(i)?; let id = plain(t); let lists = ["wifi", "bluetooth", "sound"].contains(&id); if lists && !small(t) && !by_icon || !lists && !["night", "mic", "dark", "awake", "flight", "hide"].contains(&id) { return None; } Some(self.state(id).0) }
    pub fn radio(&self) -> bool { self.radio_on() }
    /// On or not, a word about it, whether it is there at all, and its icon.
    fn state(&self, id: &str) -> (bool, &'static str, bool, u16) {
        let n = &self.now; let icon = ALL.iter().find(|a| a.0 == id).map_or(0xE8A7, |a| a.2); let on_off = |on: bool| (on, if on { "On" } else { "Off" }, true, icon); let radio = |on: Option<bool>, yes: &'static str| (on == Some(true), match on { Some(true) => yes, Some(false) => "Off", None => "Not available" }, on.is_some(), icon);
        let s = match id {
            "wifi" => radio(self.wifi_on, match n.net { Some(Net::Wifi) => "Connected", Some(Net::Cable) => "Ethernet", _ => "Not connected" }), "bluetooth" => radio(self.blue_on, "On"), "night" => on_off(n.night), "dark" => on_off(n.dark), "awake" => on_off(self.awake), "hide" => on_off(n.away),
            "sound" => (matches!(n.sound, Some((_, false))), match n.sound { None => "No device", Some((_, true)) => "Muted", _ => "On" }, n.sound.is_some(), sound_icon(n.sound)), "mic" => (n.mic == Some(false), match n.mic { None => "Not found", Some(true) => "Muted", _ => "On" }, n.mic.is_some(), if n.mic == Some(true) { 0xEC54 } else { icon }),
            "flight" => { let on = self.wifi_on != Some(true) && self.blue_on != Some(true); (on, if on { "On" } else { "Off" }, self.wifi_on.is_some() || self.blue_on.is_some(), icon) } _ => (false, "", true, icon),
        }; (s.0, self.says.get(id).copied().unwrap_or(s.1), s.2, s.3)
    }
    fn name(&self, id: &str) -> String { ALL.iter().find(|a| a.0 == id).map_or_else(|| self.names.get(id).cloned().unwrap_or_default(), |a| a.1.to_string()) }

    /// Lights that come and go, tiles on their way, lists that still scroll. True if the panel has to be drawn again.
    pub fn step(&mut self, ms: f32) -> bool {
        let mut busy = self.tiles_scroll.step(ms) | self.chips_scroll.step(ms) | self.list_scroll.step(ms); let mut wants: Vec<(String, bool)> = self.tiles.iter().map(|t| (plain(t).to_string(), self.state(plain(t)).0)).collect(); wants.push(("radio".into(), self.radio_on()));
        for (id, on) in wants { let v = self.lit.entry(id).or_insert(if on { 1.0 } else { 0.0 }); let to = if on { 1.0 } else { 0.0 }; if *v != to { *v = if on { (*v + ms / 160.0).min(1.0) } else { (*v - ms / 200.0).max(0.0) }; busy = true; } }
        for g in self.glides.values_mut() { g.2 -= ms / 220.0; busy = true; } self.glides.retain(|_, g| g.2 > 0.0); busy
    }
    pub fn moves(&self) -> bool { !self.glides.is_empty() || self.tiles_scroll.moves() || self.chips_scroll.moves() || self.list_scroll.moves() || self.lit.get("radio").is_some_and(|v| *v != if self.radio_on() { 1.0 } else { 0.0 }) || self.tiles.iter().any(|t| self.lit.get(plain(t)).is_none_or(|v| *v != if self.state(plain(t)).0 { 1.0 } else { 0.0 })) }
    fn radio_on(&self) -> bool { match self.page { Page::Blue => self.blue_on == Some(true), _ => self.wifi_on == Some(true) } }
    pub fn wheel(&mut self, y: f32, by: f32) { match self.page { Page::Main if self.editing && y > PAD + self.room => self.chips_scroll.wheel(by), Page::Main => self.tiles_scroll.wheel(by), _ => self.list_scroll.wheel(by) } }
    /// Its name, if no words on it say so already.
    pub fn unsaid(&self, h: Hit) -> bool { match h { Hit::Tile(i) => !self.editing && self.tiles.get(i).is_some_and(|t| small(t)), Hit::Edit => !self.editing, Hit::Power | Hit::Settings | Hit::Mixer | Hit::Remove(_) | Hit::Size(_) => true, _ => false } }
    pub fn next_look(&self) -> Option<Instant> { self.look }

    // ---- drawing ----

    pub fn layers(&mut self, s: &Studio, look: &Look, p: &mut Panel) { let mut out = Vec::new(); let h = match self.page { Page::Main => self.main(s, look, p, &mut out), Page::Sound => self.mixer(s, look, p.k, &mut out), _ => self.list(s, look, p, &mut out) }; if self.asks.is_none() { p.caret = None; } p.grow(h); p.fill(out); }

    fn main(&mut self, s: &Studio, look: &Look, panel: &Panel, out: &mut Vec<Layer>) -> f32 {
        let k = panel.k; let (at, long) = flow(self.tiles.iter().map(|t| wide(t)), FLOW, CELL); let room = long.min(self.room); self.tiles_scroll.fit(long, room); let left = PAD - 5.0; let top = PAD - 5.0;
        for (i, t) in self.tiles.iter().enumerate() {
            let id = plain(t); let (dx, dy, _) = self.glides.get(id).map_or((0.0, 0.0, 0.0), |g| { let e = g.2.powi(3); (g.0 * e, g.1 * e, 0.0) }); let place = Area::new(left + at[i].0, top + at[i].1 - self.tiles_scroll.at, wide(t), CELL); if place.y + CELL < top || place.y > top + room { continue; }
            let held = self.held.as_ref().is_some_and(|h| h.moved && h.id == id); let light = if held { 0.7 } else { 1.0 }; out.push(Layer::new(s, k, place, true, |p, o| self.tile(s, look, p, o, i, place)).moved(dx, dy, light).within(top, top + room));
        }
        if self.tiles_scroll.wheel_bar() { out.push(Layer::new(s, k, Area::new(WIDE - 10.0, top, 8.0, room), true, |p, _| self.tiles_scroll.bar(p, WIDE - 8.0, top + 5.0, room - 10.0))); }
        let mut y = top + room + 9.0; if self.editing { y = self.chips(s, k, y, out); } else { y = self.sliders(s, look, k, y, out); }
        let foot = y + 12.0; let right = WIDE - PAD + 4.0; let battery = self.now.battery.filter(|_| !self.editing && !self.hides("battery"));
        out.push(Layer::new(s, k, Area::new(0.0, foot, WIDE, 42.0), true, |p, o| {
            let m = foot + 21.0; if let Some((n, on)) = battery { p.icon(battery_icon(n, on), PAD + 16.0, m, 24.0, INK); p.text(&format!("{n}%"), PAD + 36.0, m, &Style::plain(14.0, INK)); } let mut button = |hit, name: &str, icon, n: f32, size| { let x = right - 42.0 * n; o.spot(hit, name, Area::new(x, foot, 42.0, 42.0), 15.0, 0); p.icon(icon, x + 21.0, m, size, INK); };
            if !self.editing { button(Hit::Power, "Power", 0xE7E8, 1.0, 20.0); button(Hit::Settings, "Settings", 0xE713, 2.0, 20.0); button(Hit::Edit, "Customise", 0xE70F, 3.0, 18.0); return; }
            let st = Style::plain(14.0, INK); let mut x = right - 4.0; for (hit, name, pad, fill) in [(Hit::Edit, "Done", 18.0, HOVER), (Hit::Reset, "Reset", 16.0, 0)] { let w = s.measure(name, &st).0 + 2.0 * pad; x -= w; o.spot(hit, name, Area::new(x, foot + 2.0, w, 38.0), 15.0, fill); p.text(name, x + pad, m, &st); x -= 4.0; }
        })); foot + 42.0 - 6.0 + PAD
    }
    fn tiles_room(&self) -> f32 { flow(self.tiles.iter().map(|t| wide(t)), FLOW, CELL).1.min(self.room) }
    fn hides(&self, what: &str) -> bool { self.now.hides.iter().any(|h| h == what) }

    fn tile(&self, s: &Studio, look: &Look, p: &Pen, o: &mut Parts, i: usize, a: Area) {
        let t = &self.tiles[i]; let (id, little) = (plain(t), small(t)); let (_, says, there, icon) = self.state(id); let name = self.name(id); let lists = ALL.iter().any(|k| k.0 == id && k.3); let target = id.strip_prefix("app:"); let ink = |c: u32| if there { c } else { faded(c) }; let body = Area::new(a.x + 5.0, a.y + 5.0, a.w - 10.0, 68.0);
        let word = if little || says.is_empty() { name.clone() } else { format!("{name}, {says}") }; o.spot(Hit::Tile(i), &word, body, 18.0, TILE); p.frame(body.x, body.y, body.w, body.h, 18.0, RULE);
        let (cx, m) = (if little { a.x + a.w / 2.0 } else { body.x + 32.0 }, body.y + 34.0); if let Some(t) = target { o.image(t, cx - 12.0, m - 12.0, 24.0); } else { let l = self.lit.get(id).copied().unwrap_or(0.0); p.dot(cx, m, 19.0, 19.0, HOVER); if l > 0.0 { p.round(cx - 19.0, m - 19.0, 38.0, 38.0, 19.0, Fill::Metal(clear(look.light, l), clear(look.deep, l))); } p.icon(icon, cx, m, 19.0, ink(between(INK, DARK, l))); }
        if !little {
            let x = body.x + 62.0; let most = body.x + body.w - x - if lists { 27.0 } else { 10.0 }; let st = Style { weight: 600, most, ..Style::plain(14.0, ink(INK)) }; if says.is_empty() { p.text(&name, x, m, &st); } else { p.text(&name, x, m - 8.5, &st); p.text(says, x, m + 9.0, &Style { most, colour: ink(QUIET), ..quiet() }); }
            if lists { p.icon(0xE76C, body.x + body.w - 16.0, m, 9.0, clear(INK, 0.6)); if there && !self.editing { o.ring(Hit::TileSwitch(i), &format!("{name} on or off"), Area::new(body.x, body.y, 54.0, 68.0), Area::new(cx - 22.0, m - 22.0, 44.0, 44.0)); } }
        }
        if self.editing { let mut handle = |hit, name: &str, icon, x: f32, y: f32| { p.round(x - 11.0, y - 11.0, 22.0, 22.0, 11.0, Fill::Metal(look.light, look.deep)); p.icon(icon, x, y, 10.0, DARK); o.spot(hit, name, Area::new(x - 13.0, y - 13.0, 26.0, 26.0), 13.0, 0); }; handle(Hit::Remove(i), "Remove", 0xE738, a.x + 13.0, a.y + 13.0); handle(Hit::Size(i), if little { "Make wider" } else { "Make smaller" }, 0xE740, a.x + a.w - 13.0, a.y + a.h - 13.0); } let _ = s;
    }

    fn sliders(&self, s: &Studio, look: &Look, k: f32, y: f32, out: &mut Vec<Layer>) -> f32 {
        let mut all = Vec::new(); if !self.hides("volume") { all.push((0, "Volume", self.now.sound.map(|v| v.0))); } if let (Some(b), false) = (self.bright, self.hides("brightness")) { all.push((1, "Brightness", Some(b))); } if self.now.night { all.push((2, "Warmth", Some(self.now.warmth))); } if all.is_empty() { return y - 9.0; }
        let h = 24.0 + 52.0 * all.len() as f32 + 10.0 * (all.len() - 1) as f32; out.push(Layer::new(s, k, Area::new(PAD, y, INNER, h), true, |p, _| { p.round(PAD, y, INNER, h, 18.0, Fill::One(TILE)); p.frame(PAD, y, INNER, h, 18.0, RULE); })); let mut t = y + 13.0;
        for (n, name, value) in &all { // each on its own, so that only the one that moves is drawn again
            out.push(Layer::new(s, k, Area::new(PAD + 6.0, t - 5.0, INNER - 12.0, 58.0), true, |p, o| { let m = t + 9.5; p.text(name, PAD + 17.0, m, &Style::plain(14.0, INK)); let st = Style { weight: 600, ..Style::plain(14.0, INK) }; let v = format!("{}%", value.unwrap_or(0)); let mut right = PAD + INNER - 17.0; if *n == 0 { let x = right - 24.0; o.spot(Hit::Mixer, "Sound output", Area::new(x, m - 14.0, 32.0, 28.0), 15.0, 0); p.icon(0xE76C, x + 16.0, m, 13.0, INK); right = x - 8.0; }
                p.text(&v, right - s.measure(&v, &st).0, m, &st); let a = Area::new(PAD + 17.0, t + 24.0, INNER - 34.0, 28.0); slider(p, look, &a, value.unwrap_or(0), value.is_some()); if value.is_some() { o.still(Hit::Slide(*n), name, a); } })); t += 62.0;
        } y + h
    }

    fn chips(&mut self, s: &Studio, k: f32, y: f32, out: &mut Vec<Layer>) -> f32 {
        let st = Style::plain(13.0, INK); let long = |n: &str, icon: f32| 12.0 + icon + 8.0 + s.measure(n, &st).0 + 14.0; self.chips = ALL.iter().map(|a| a.0).filter(|id| !self.tiles.iter().any(|t| plain(t) == *id)).map(String::from).chain(["app".to_string()]).collect();
        let names: Vec<(String, u16)> = self.chips.iter().map(|c| ALL.iter().find(|a| a.0 == c).map_or(("App".to_string(), 0xE710), |a| (a.1.to_string(), a.2))).collect(); let (at, all) = flow(names.iter().map(|n| long(&n.0, 14.0) + 6.0), INNER + 4.0, 42.0); let room = all.min(210.0 + (self.room - self.tiles_room()).max(0.0)); self.chips_scroll.fit(all, room); let top = y + 27.0;
        out.push(Layer::new(s, k, Area::new(PAD, y, INNER, 27.0), true, |p, _| { p.text("Add tiles", PAD + 4.0, y + 10.0, &heading()); }));
        out.push(Layer::new(s, k, Area::new(PAD, top, INNER + 10.0, room), true, |p, o| { for (i, (n, icon)) in names.iter().enumerate() { let a = Area::new(PAD + at[i].0, top + at[i].1 - self.chips_scroll.at, long(n, 14.0), 36.0); o.spot(Hit::Chip(i), n, a, 15.0, TILE); p.icon(*icon, a.x + 19.0, a.y + 18.0, 14.0, INK); p.text(n, a.x + 34.0, a.y + 18.0, &st); } self.chips_scroll.bar(p, WIDE - PAD + 4.0, top, room); }).within(top, top + room));
        let low = top + room; let charge = self.now.battery.map_or(0xE858, |b| battery_icon(b.0, false)); out.push(Layer::new(s, k, Area::new(PAD, low, INNER, 76.0), true, |p, o| {
            p.text("Other controls", PAD + 4.0, low + 18.0, &heading()); let mut x = PAD; for (i, (id, n, icon, size)) in [("volume", "Volume", 0xE767, 14.0), ("brightness", "Brightness", 0xE706, 14.0), ("battery", "Battery", charge, 19.0)].into_iter().enumerate() { let on = !self.hides(id); let w = long(n, size); let c = if on { INK } else { clear(INK, 0.45) }; o.spot(Hit::Section(i), n, Area::new(x, low + 33.0, w, 36.0), 15.0, if on { HOVER } else { TILE }); p.icon(icon, x + 12.0 + size / 2.0, low + 51.0, size, c); p.text(n, x + 20.0 + size, low + 51.0, &Style { colour: c, ..st }); x += w + 6.0; }
        })); low + 75.0
    }

    /// The way back, and what the page is called.
    fn head(p: &Pen, o: &mut Parts, name: &str) { o.spot(Hit::Back, "Back", Area::new(PAD - 6.0, PAD - 6.0, 40.0, 40.0), 15.0, 0); p.icon(0xE76B, PAD + 14.0, PAD + 14.0, 16.0, INK); p.text(name, PAD + 40.0, PAD + 14.0, &title()); }
    /// One thing in a list: a network, a device. A tick marks the one in use.
    #[allow(clippy::too_many_arguments)] fn row(p: &Pen, o: &mut Parts, hit: Hit, a: Area, icon: (u16, u16), name: &str, state: &str, used: bool) {
        let m = a.y + a.h / 2.0; let x = a.x + 12.0; if hit != Hit::Password { o.spot(hit, name, a, 15.0, 0); } if icon.1 != 0 { p.icon(icon.1, x + 9.5, m, 19.0, clear(INK, 0.32)); } p.icon(icon.0, x + 9.5, m, 19.0, INK); if used { p.icon(0xE73E, a.x + a.w - 19.5, m, 15.0, INK); }
        let st = Style { weight: if used { 600 } else { 400 }, most: a.w - 56.0 - if used { 20.0 } else { 0.0 }, ..Style::plain(14.0, INK) }; if state.is_empty() { p.text(name, x + 32.0, m, &st); } else { p.text(name, x + 32.0, m - 8.5, &st); p.text(state, x + 32.0, m + 9.0, &quiet()); }
    }

    fn mixer(&mut self, s: &Studio, look: &Look, k: f32, out: &mut Vec<Layer>) -> f32 {
        let (n, m) = (self.outputs.len() as f32, self.programs.len() as f32); let mut y = PAD + 42.0; let rows = y + 20.0; let apps = rows + 42.0 * n + 12.0; let below = apps + 18.0; let end = if self.programs.is_empty() { below + 43.0 } else { below + 58.0 * m };
        out.push(Layer::new(s, k, Area::new(0.0, 0.0, WIDE, end), true, |p, o| {
            Self::head(p, o, "Sound"); p.text("Output", PAD + 4.0, y + 8.0, &heading()); y = rows; for (i, d) in self.outputs.iter().enumerate() { let icon = if d.name.to_lowercase().contains("head") { 0xE7F6 } else { 0xE7F5 }; Self::row(p, o, Hit::Output(i), Area::new(PAD - 4.0, y, INNER + 8.0, 42.0), (icon, 0), &d.name, "", d.used); y += 42.0; }
            p.text("Apps", PAD + 4.0, apps + 8.0, &heading()); if self.programs.is_empty() { p.text("No apps are playing sound", PAD + 4.0, below + 20.0, &Style::plain(14.0, QUIET)); }
        }));
        for (i, a) in self.programs.iter().enumerate() { let y = below + 58.0 * i as f32; out.push(Layer::new(s, k, Area::new(PAD, y, INNER, 58.0), true, |p, o| { o.image(&a.target, PAD + 2.0, y + 13.0, 32.0); p.text(&a.name, PAD + 48.0, y + 15.0, &Style { most: INNER - 48.0, ..Style::plain(14.0, INK) }); let area = Area::new(PAD + 48.0, y + 25.0, INNER - 48.0, 28.0); slider(p, look, &area, a.percent, true); o.still(Hit::Slide(10 + i), &a.name, area); })); } end + PAD
    }

    fn list(&mut self, s: &Studio, look: &Look, panel: &mut Panel, out: &mut Vec<Layer>) -> f32 {
        let k = panel.k; let wifi = self.page == Page::Wifi; let name = if wifi { "Wi-Fi" } else { "Bluetooth" }; let lit = self.lit.get("radio").copied().unwrap_or(0.0); let there = if wifi { self.wifi.card } else { self.blue_on.is_some() }; let top = PAD + 42.0;
        out.push(Layer::new(s, k, Area::new(0.0, 0.0, WIDE, top), true, |p, o| {
            Self::head(p, o, name); if self.asked { let (x, m) = (WIDE - PAD - 44.0, PAD + 14.0); toggle(p, look, x, m, lit, there); if there { o.spot(Hit::Radio, &format!("{name} on"), Area::new(x, m - 12.0, 44.0, 24.0), 12.0, 0); } }
        }));
        if let Some(n) = &self.asks {
            let y = top + 56.0; let text = "•".repeat(self.edit.len()); let st = Style::plain(14.0, INK); let half = (INNER - 24.0) / 2.0; let (a, b) = self.edit.marked(); let dot = s.measure("•", &st).0; let left = PAD + 23.0; let shift = (self.edit.caret() as f32 * dot - (INNER - 46.0)).max(0.0);
            out.push(Layer::new(s, k, Area::new(0.0, top, WIDE, 146.0), true, |p, o| {
                Self::row(p, o, Hit::Password, Area::new(PAD - 4.0, top, INNER + 8.0, 52.0), (0xE701, 0), &n.name, "Password", false); p.round(PAD + 12.0, y, INNER - 24.0, 38.0, 12.0, Fill::One(TILE)); p.frame(PAD + 12.0, y, INNER - 24.0, 38.0, 12.0, look.light); o.still(Hit::Password, "Password", Area::new(PAD + 12.0, y, INNER - 24.0, 38.0)); if a != b { p.round(left + a as f32 * dot - shift, y + 9.0, (b - a) as f32 * dot, 20.0, 2.0, Fill::One(clear(look.deep, 0.5))); }
                for (hit, t, x) in [(Hit::Cancel, "Cancel", PAD + 12.0), (Hit::Connect, "Connect", PAD + 16.0 + half)] { let a = Area::new(x, y + 46.0, half - 4.0, 38.0); o.spot(hit, t, a, 15.0, TILE); p.text(t, a.x + (a.w - s.measure(t, &st).0) / 2.0, a.y + 19.0, &st); }
            }));
            out.push(Layer::new(s, k, Area::new(left - 2.0, y, INNER - 42.0, 38.0), true, |p, _| { p.text(&text, left - shift, y + 19.0, &st); })); panel.caret = Some(Area::new(left + self.edit.caret() as f32 * dot - shift, y + 10.0, 1.0, 18.0)); return y + 84.0 + PAD;
        }
        let rows: Vec<(u16, u16, String, &str, bool)> = if wifi { if self.wifi_on != Some(true) { vec![] } else { self.wifi.networks.iter().map(|n| { let used = self.wifi.connected.as_deref() == Some(&n.name); let icon = if !n.near || n.signal > 75 { 0xE701 } else if n.signal > 50 { 0xE874 } else if n.signal > 25 { 0xE873 } else { 0xE872 }; (icon, 0xE701, n.name.clone(), if self.working.as_deref() == Some(&n.name) { "Connecting…" } else if used { "Connected" } else if n.saved() { "Saved" } else if n.locked() { "Secured" } else { "Open" }, used) }).collect() } }
            else if self.blue_on != Some(true) { vec![] } else { self.all_devices().iter().map(|d| (if d.sound() { 0xE7F6 } else { 0xE702 }, 0, d.name.clone(), if self.working.as_deref() == Some(&d.name) { "Please wait…" } else if d.connected { "Connected" } else if d.paired { "Paired" } else { "New" }, d.connected)).collect() };
        let long = 52.0 * rows.len() as f32; let room = long.min(372.0); self.list_scroll.fit(long, room); let scroll = self.list_scroll;
        out.push(Layer::new(s, k, Area::new(PAD - 4.0, top, INNER + 14.0, room), true, |p, o| { for (i, (icon, behind, name, state, used)) in rows.iter().enumerate() { let y = top + 52.0 * i as f32 - scroll.at; if y + 52.0 >= top && y <= top + room { Self::row(p, o, Hit::Device(i), Area::new(PAD - 4.0, y, INNER + 8.0, 52.0), (*icon, *behind), name, state, *used); } } scroll.bar(p, WIDE - PAD + 5.0, top, room); }).within(top, top + room));
        let (note, more) = if !self.asked { (None, None) } else if wifi { (if !there { Some("No Wi-Fi adapter found") } else if self.wifi_on != Some(true) { Some("Wi-Fi is turned off") } else { self.problem.or(if self.wifi.needs_location { Some("Only saved networks are listed. Turn on location in Windows to see all networks.") } else { None }) }, if self.wifi_on == Some(true) && self.wifi.needs_location { Some("Open location settings") } else { None }) }
            else { (match self.blue_on { None => Some("No Bluetooth adapter found"), Some(false) => Some("Bluetooth is turned off"), _ => self.problem.or(if rows.is_empty() { Some("No paired devices") } else { None }) }, if self.blue_on == Some(true) { Some(if self.nearby { "Searching for devices…" } else { "Add a device" }) } else { None }) };
        let mut y = top + room; if let Some(t) = note { let st = Style::plain(14.0, QUIET); let lines = s.lines(t, INNER - 8.0, &st, 4); let h = 12.0 + 19.0 * lines.len() as f32; out.push(Layer::new(s, k, Area::new(PAD, y, INNER, h), true, |p, _| for (i, l) in lines.iter().enumerate() { p.text(l, PAD + 4.0, y + 17.5 + 19.0 * i as f32, &st); })); y += h; }
        if let Some(t) = more { out.push(Layer::new(s, k, Area::new(PAD - 4.0, y + 2.0, INNER + 8.0, 40.0), true, |p, o| { o.spot(Hit::More, t, Area::new(PAD - 4.0, y + 2.0, INNER + 8.0, 40.0), 15.0, 0); p.text(t, PAD + 8.0, y + 22.0, &Style::plain(14.0, INK)); })); y += 36.0; } y + PAD
    }
    fn all_devices(&self) -> Vec<Device> { self.devices.iter().chain(self.found.iter().filter(|f| !self.devices.iter().any(|d| d.address == f.address))).cloned().collect() }
}

impl App {
    fn quick_open(&self) -> bool { self.shown.as_ref().is_some_and(|s| s.which == Which::Quick) }
    /// What is known at once. True if some of it is new.
    fn quick_facts(&mut self) -> bool { let new = Facts { net: Some(self.net), sound: self.sound.read(), mic: sound::mic_muted(), battery: status::battery().0, dark: switches::dark(), night: self.settings.is("Night"), away: self.settings.is("AutoHide"), warmth: self.settings.number("Warmth", 45).clamp(0, 100) as i32, hides: self.settings.list("QuickHides").unwrap_or_default() }; let other = new != self.quick.now; self.quick.now = new; other }
    pub fn quick_ready(&mut self, high: i32) {
        self.quick.page = Page::Main; self.quick.editing = false; self.quick.asks = None; self.quick.look = None; self.quick.held = None; self.quick.room = (high as f32 - 470.0).clamp(160.0, 4.0 * CELL + 2.0); self.quick_facts(); self.fill_tiles(); self.ask_radios();
        self.worker.later(|| { let b = switches::brightness(); move |a: &mut App| if a.quick.bright != b { a.quick.bright = b; if a.quick_open() { a.redraw(); } } });
    }
    fn fill_tiles(&mut self) { self.quick.tiles = chosen(self.settings.list("Tiles")); for t in self.quick.tiles.clone() { let id = plain(&t).to_string(); if let Some(target) = id.strip_prefix("app:") { if !self.quick.names.contains_key(&id) { let n = self.programs.iter().find(|p| p.target.eq_ignore_ascii_case(target)).map(|p| p.name.clone()).or_else(|| self.apps.find(target).map(|a| a.name.clone())).unwrap_or_else(|| crate::worker::name(target)); self.quick.names.insert(id, n); } } } }
    /// Asking takes a moment, so the panel opens with what it knew, and is set right as soon as the answers are in.
    fn ask_radios(&mut self) { self.worker.later(|| { let (w, b) = (radio::is_on(Kind::Wifi), radio::is_on(Kind::Bluetooth)); move |a: &mut App| a.radios(w, b) }); }
    fn radios(&mut self, wifi: Option<bool>, blue: Option<bool>) { let wifi = wifi.or(if self.net == Net::Wifi { Some(true) } else { None }); let new = (wifi, blue) != (self.quick.wifi_on, self.quick.blue_on); (self.quick.wifi_on, self.quick.blue_on) = (wifi, blue); if new && self.quick_open() { self.redraw(); } }
    fn quick_again(&mut self) { self.quick_facts(); self.tell(); if self.quick_open() { self.redraw(); } self.ask_radios(); }
    /// Once a second: someone may have changed the volume elsewhere.
    pub fn quick_tick(&mut self) { if self.quick_open() && self.sliding.is_none() && self.quick_facts() { self.redraw(); } }
    /// While a list of networks or devices shows, it is looked at again every few seconds.
    pub fn quick_look(&mut self) { if self.quick.look.is_some_and(|l| l <= Instant::now()) { self.quick.look = None; if self.quick_open() && matches!(self.quick.page, Page::Wifi | Page::Blue) { self.show_devices(); } } }

    // ---- what is pressed ----

    pub fn press_quick(&mut self, h: Hit) {
        let tile = |q: &Quick, i: usize| q.tiles.get(i).map(|t| plain(t).to_string());
        match h {
            Hit::Tile(_) if self.quick.editing => {} Hit::Tile(i) => { let Some(id) = tile(&self.quick, i) else { return }; match id.as_str() { "wifi" | "bluetooth" | "sound" if !small(&self.quick.tiles[i]) => self.open_list(&id), _ => self.do_tile(&id) } } Hit::TileSwitch(i) => if let Some(id) = tile(&self.quick, i) { self.do_tile(&id); },
            Hit::Edit => { self.quick.editing = !self.quick.editing; self.quick.held = None; self.quick_facts(); self.redraw(); } Hit::Reset => { self.settings.set("Tiles", serde_json::Value::Null); self.settings.set("QuickHides", serde_json::json!([])); self.quick_facts(); self.fill_tiles(); self.redraw(); self.fetch_small(); }
            Hit::Remove(i) => if i < self.quick.tiles.len() { self.rearrange(|t| { t.remove(i); }); }, Hit::Size(i) => if i < self.quick.tiles.len() { self.rearrange(|t| { let e = t[i].clone(); t[i] = if small(&e) { plain(&e).into() } else { format!("{e}|small") }; }); },
            Hit::Chip(i) => match self.quick.chips.get(i).cloned() { Some(c) if c == "app" => self.choose_app(h), Some(c) => self.add_tile(c), None => {} },
            Hit::Section(i) => { let id = ["volume", "brightness", "battery"][i.min(2)].to_string(); let mut all = self.quick.now.hides.clone(); if all.contains(&id) { all.retain(|a| *a != id); } else { all.push(id); } self.settings.set("QuickHides", all.into()); self.quick_facts(); self.redraw(); }
            Hit::Mixer => self.open_list("sound"), Hit::Back => self.quick_page(Page::Main), Hit::Output(i) => if let Some(o) = self.quick.outputs.get(i) { sound::choose(&o.id); self.sound.again(); self.fill_sound(); self.quick_again(); },
            Hit::Radio => { let k = if self.quick.page == Page::Blue { Kind::Bluetooth } else { Kind::Wifi }; let on = !self.quick.radio_on(); self.flip(k, on); }
            Hit::Device(i) => self.press_device(i, h), Hit::Cancel => { self.quick.asks = None; self.show_devices(); self.redraw(); } Hit::Connect => self.join_with_password(),
            Hit::More => if self.quick.page == Page::Wifi { self.dismiss(false); self.worker.open("ms-settings:privacy-location"); } else if !self.quick.nearby { self.quick.nearby = true; self.quick.found.clear(); self.redraw(); self.worker.later(|| { let f = radio::devices(true); move |a: &mut App| { a.quick.found = f; a.quick.nearby = false; if a.quick.page == Page::Blue && a.quick_open() { a.redraw(); } } }); },
            _ => {}
        }
    }
    pub fn quick_menu(&mut self, h: Hit) { match h { Hit::Tile(i) | Hit::TileSwitch(i) if !self.quick.editing => if let Some(id) = self.quick.tiles.get(i).map(|t| plain(t).to_string()) { if ["wifi", "bluetooth", "sound"].contains(&id.as_str()) { self.open_list(&id); } }, Hit::Device(i) => { let l = self.choices(i); if !l.is_empty() { self.beside(h, "device", l, 4.0); } } _ => {} } }
    fn open_list(&mut self, id: &str) { self.quick_page(match id { "wifi" => Page::Wifi, "bluetooth" => Page::Blue, _ => Page::Sound }); }
    pub fn quick_page(&mut self, page: Page) {
        let back = page == Page::Main; let q = &mut self.quick; q.page = page; q.asks = None; q.problem = None; q.look = None; q.list_scroll = Scroll::default(); let on = q.radio_on(); q.lit.insert("radio".into(), if on { 1.0 } else { 0.0 });
        match page { Page::Sound => self.fill_sound(), Page::Wifi | Page::Blue => { self.quick.asked = false; self.quick.found.clear(); self.show_devices(); if page == Page::Wifi { self.worker.later(|| { radio::scan(); |_: &mut App| {} }); } } Page::Main => { self.quick_facts(); self.ask_radios(); } }
        self.redraw(); if let Some(s) = &mut self.shown { s.panel.focus = None; s.panel.turn(if back { -22.0 } else { 22.0 }); } self.fetch_small();
    }
    fn fill_sound(&mut self) { self.quick.outputs = sound::outputs(); self.quick.programs = sound::programs(); self.quick.programs.truncate(5); }

    fn do_tile(&mut self, id: &str) {
        if let Some(t) = id.strip_prefix("app:") { let t = t.to_string(); self.launch(&t, false); return; } let win = |a: &mut App, k: u16| a.leave(move |_| keys(&[0x5B, k])); let open = |a: &mut App, t: &str| { a.dismiss(false); a.worker.open(t); };
        match id {
            "wifi" => { let on = self.quick.wifi_on != Some(true); self.flip(Kind::Wifi, on); return; } "bluetooth" => { let on = self.quick.blue_on != Some(true); self.flip(Kind::Bluetooth, on); return; }
            "sound" => { let silent = matches!(self.sound.read(), Some((_, false))); self.sound.mute(silent); } "mic" => sound::mute_mic(self.quick.now.mic == Some(false)), "night" => { let on = !self.quick.now.night; self.settings.set("Night", on.into()); self.warm(); }
            "dark" => { let on = !self.quick.now.dark; self.worker.later(move || { switches::set_dark(on); |a: &mut App| a.quick_again() }); return; } "awake" => { self.quick.awake = !self.quick.awake; switches::awake(self.quick.awake); } "hide" => { let on = !self.settings.is("AutoHide"); self.auto_hide(on); } "flight" => { self.flight(); return; }
            "snip" => { self.leave(|a| a.worker.open("ms-screenclip:")); return; } "project" => { win(self, b'P' as u16); return; } "cast" => { win(self, b'K' as u16); return; } "clipboard" => { win(self, b'V' as u16); return; } "emoji" => { win(self, 0xBE); return; } "desktop" => { win(self, b'D' as u16); return; }
            "keys" => { open(self, "osk.exe"); return; } "calculator" => { open(self, "calc.exe"); return; } "files" => { open(self, "explorer.exe"); return; } "monitor" => { let n = self.shown.as_ref().map_or(0, |s| s.bar); self.open_monitor(n); return; } "lock" => { self.leave(|a| a.act(crate::menu::Act::Lock)); return; } _ => return,
        } self.quick_again();
    }
    /// The window in use before gets the keyboard back first, as what follows is meant for it.
    fn leave(&mut self, then: impl FnOnce(&mut App) + 'static) { self.dismiss(true); self.after(120, then); }
    pub fn warm(&mut self) { switches::warm(&mut self.quick.warm_ready, self.settings.is("Night"), self.settings.number("Warmth", 45) as i32); }

    /// Moves one of the sliders.
    pub fn slide(&mut self, n: usize, percent: i32) {
        match n { 0 => { self.volume_to(percent); if let Some((_, m)) = self.quick.now.sound { self.quick.now.sound = Some((percent, m)); } } 1 => { switches::set_brightness(percent); self.quick.bright = Some(percent); } 2 => { self.quick.now.warmth = percent; self.settings.hold("Warmth", percent.into()); self.warm(); } n => if let Some(p) = self.quick.programs.get_mut(n - 10) { p.set(percent); } } self.quick.slid = true;
    }
    /// What a slider stands at.
    pub fn slider(&self, n: usize) -> i32 { match n { 0 => self.quick.now.sound.map(|s| s.0), 1 => self.quick.bright, 2 => Some(self.quick.now.warmth), n => self.quick.programs.get(n - 10).map(|p| p.percent) }.unwrap_or(0) }
    pub fn slide_by(&mut self, n: usize, by: i32) { let now = match n { 0 => self.quick.now.sound.map(|s| s.0), 1 => self.quick.bright, 2 => Some(self.quick.now.warmth), n => self.quick.programs.get(n - 10).map(|p| p.percent) }; if let Some(p) = now { self.slide(n, (p + by).clamp(0, 100)); } }

    // ---- arranging the tiles ----

    /// Makes a change, and lets all tiles glide to their new places.
    fn rearrange(&mut self, change: impl FnOnce(&mut Vec<String>)) {
        let q = &mut self.quick; let spots = |t: &[String]| -> HashMap<String, (f32, f32)> { t.iter().map(|t| plain(t).to_string()).zip(flow(t.iter().map(|t| wide(t)), FLOW, CELL).0).collect() }; let old = spots(&q.tiles); change(&mut q.tiles); for (id, now) in spots(&q.tiles) { if let Some(o) = old.get(&id) { if *o != now { q.glides.insert(id, (o.0 - now.0, o.1 - now.1, 1.0)); } } }
        let all = q.tiles.clone(); self.settings.set("Tiles", all.into()); self.redraw(); self.fetch_small();
    }
    pub fn add_tile(&mut self, id: String) { self.rearrange(|t| t.push(id)); self.fill_tiles(); self.quick.tiles_scroll.last(); self.redraw(); self.fetch_small(); }
    fn choose_app(&mut self, h: Hit) { let mut l: Vec<Line> = self.apps.all.iter().filter(|a| !self.quick.tiles.iter().any(|t| plain(t).strip_prefix("app:").is_some_and(|t| t.eq_ignore_ascii_case(&a.key)))).take(14).map(|a| { let id = format!("app:{}", a.key); Line::job(&a.name, 0xE8A7, move |a| a.add_tile(id.clone())) }).collect(); if l.is_empty() { l.push(Line::new("No other apps in the Dock", 0xE946, crate::menu::Act::None)); } self.beside(h, "app", l, 4.0); }
    pub fn grab(&mut self, h: Hit, x: f32, y: f32) { if let (Hit::Tile(i), true) = (h, self.quick.editing) { self.quick.held = self.quick.tiles.get(i).map(|t| Held { id: plain(t).into(), from: (x, y), moved: false, waits: None }); } }
    pub fn drag(&mut self, x: f32, y: f32) {
        let q = &mut self.quick; let Some(h) = &mut q.held else { return }; if !h.moved && (x - h.from.0).hypot(y - h.from.1) < 6.0 { return; } let first = !h.moved; h.moved = true; let id = h.id.clone(); let (px, py) = (x - PAD + 5.0, y - PAD + 5.0 + q.tiles_scroll.at); let at = flow(q.tiles.iter().map(|t| wide(t)), FLOW, CELL).0;
        let over = q.tiles.iter().zip(&at).position(|(t, a)| px >= a.0 && px < a.0 + wide(t) && py >= a.1 && py < a.1 + CELL); let from = q.tiles.iter().position(|t| plain(t) == id); if q.glides.contains_key(&id) { if let Some(h) = &mut q.held { h.waits = Some((x, y)); } return; } match (from, over) { (Some(f), Some(to)) if f != to => self.rearrange(|t| { let e = t.remove(f); t.insert(to, e); }), _ => if first { self.redraw(); } }
    }
    pub fn drag_on(&mut self) { let q = &mut self.quick; if let Some(h) = &mut q.held { if h.waits.is_some() && !q.glides.contains_key(&h.id) { if let Some((x, y)) = h.waits.take() { self.drag(x, y); } } } }
    pub fn drop_tile(&mut self) { self.quick.glides.clear(); self.drag_on(); if self.quick.held.take().is_some_and(|h| h.moved) { self.redraw(); } }

    // ---- switching radios ----

    /// Says how it goes until Windows is done.
    fn flip(&mut self, k: Kind, on: bool) {
        let id = if k == Kind::Wifi { "wifi" } else { "bluetooth" }; if self.quick.says.contains_key(id) { return; } self.quick.says.insert(id, if on { "Turning on…" } else { "Turning off…" }); self.redraw();
        self.worker.later(move || { let ok = radio::switch(k, on); move |a: &mut App| if ok { a.wait_for(k, id, on, 0); } else { a.quick.says.insert(id, "Blocked by Windows"); if a.quick.page != Page::Main { a.quick.problem = Some("Windows blocked this change"); } a.redraw(); a.after(1800, move |a| a.flipped(id)); } });
    }
    /// Wi-Fi also needs a moment to find its network again.
    fn wait_for(&mut self, k: Kind, id: &'static str, on: bool, n: u32) { self.after(400, move |a| a.worker.later(move || { let (w, b, net) = (radio::is_on(Kind::Wifi), radio::is_on(Kind::Bluetooth), status::network()); move |a: &mut App| {
        a.net = net; a.radios(w, b); let now = (if k == Kind::Wifi { w } else { b }) == Some(on); if n >= 20 || now && (k != Kind::Wifi || !on || net == Net::Wifi) { a.flipped(id); return; } if now { a.quick.says.insert(id, "Connecting…"); a.redraw(); } a.wait_for(k, id, on, n + 1);
    } })); }
    fn flipped(&mut self, id: &str) { self.quick.says.remove(id); if self.quick_open() && matches!(self.quick.page, Page::Wifi | Page::Blue) { self.show_devices(); } self.quick_again(); }
    fn flight(&mut self) { if self.quick.says.contains_key("flight") { return; } let on = self.quick.wifi_on != Some(true) && self.quick.blue_on != Some(true); self.quick.says.insert("flight", if on { "Turning off…" } else { "Turning on…" }); self.redraw(); self.worker.later(move || { radio::switch(Kind::Wifi, on); radio::switch(Kind::Bluetooth, on); std::thread::sleep(Duration::from_millis(700)); |a: &mut App| a.flipped("flight") }); }

    // ---- networks and devices ----

    fn show_devices(&mut self) {
        self.quick.turn += 1; let turn = self.quick.turn; self.quick.look = Some(Instant::now() + Duration::from_secs(4));
        if self.quick.page == Page::Wifi { self.worker.later(move || { let (on, w) = (radio::is_on(Kind::Wifi), radio::wifi()); move |a: &mut App| if a.quick.turn == turn { let on = on.or(if w.card { Some(true) } else { None }); let q = &mut a.quick; let new = !q.asked || q.wifi != w || q.wifi_on != on; q.asked = true; q.wifi = w; q.wifi_on = on; if new && q.asks.is_none() && a.quick_open() { a.redraw(); } } }); }
        else { self.worker.later(move || { let (on, d) = (radio::is_on(Kind::Bluetooth), radio::devices(false)); move |a: &mut App| if a.quick.turn == turn { let q = &mut a.quick; let new = !q.asked || q.devices != d || q.blue_on != on; q.asked = true; q.devices = d; q.blue_on = on; if new && a.quick_open() { a.redraw(); } } }); }
    }
    fn press_device(&mut self, i: usize, h: Hit) {
        if self.quick.page == Page::Wifi { let Some(n) = self.quick.wifi.networks.get(i).cloned() else { return }; if self.quick.wifi.connected.as_deref() == Some(&n.name) { let l = self.choices(i); self.beside(h, "device", l, 4.0); } else { self.join(n); } return; }
        let Some(d) = self.quick.all_devices().get(i).cloned() else { return }; if !d.paired { self.pair(d); } else if d.sound() { let on = !d.connected; let name = d.name.clone(); self.with_device(d, move || if sound::bluetooth(&name, on) { None } else { Some("Unable to connect to this device") }); } else { self.quick.problem = if d.connected { None } else { Some("Turn on the device and it will connect automatically") }; self.redraw(); }
    }
    fn choices(&self, i: usize) -> Vec<Line> {
        if self.quick.page == Page::Wifi { let Some(n) = self.quick.wifi.networks.get(i).cloned() else { return vec![] }; let mut l = vec![if self.quick.wifi.connected.as_deref() == Some(&n.name) { Line::job("Disconnect", 0xE711, |a| a.worker.later(|| { radio::disconnect(); std::thread::sleep(Duration::from_millis(400)); |a: &mut App| { a.show_devices(); a.quick_again(); } })) } else { let n = n.clone(); Line::job("Connect", 0xE701, move |a| a.join(n.clone())) }]; if n.saved() { let p = n.profile; l.push(Line::job("Forget", 0xE77A, move |a| { let p = p.clone(); a.worker.later(move || { radio::forget(&p); |a: &mut App| a.show_devices() }); })); } return l; }
        let Some(d) = self.quick.all_devices().get(i).cloned() else { return vec![] }; vec![if d.paired { Line::job("Remove", 0xE77A, move |a| { let e = d.clone(); a.with_device(d.clone(), move || { radio::remove(&e); None }); }) } else { Line::job("Pair", 0xE702, move |a| a.pair(d.clone())) }]
    }
    fn join(&mut self, n: Network) { if self.quick.working.is_some() { return; } if n.work() && !n.saved() { self.dismiss(false); self.worker.open("ms-settings:network-wifi"); return; } if n.locked() && !n.saved() { self.quick.edit.set(""); self.quick.asks = Some(n); self.typed = Instant::now(); if let Some(s) = &mut self.shown { s.panel.focus = None; s.panel.blink = true; } self.redraw(); } else { self.connect(n, None); } } // user names and certificates: only Windows' own page asks for these
    pub fn join_with_password(&mut self) { if self.quick.edit.is_empty() { return; } if let Some(n) = self.quick.asks.take() { let p = self.quick.edit.text(); self.quick.edit.set(""); self.connect(n, Some(p)); } }
    fn connect(&mut self, n: Network, password: Option<String>) { self.quick.problem = None; self.quick.working = Some(n.name.clone()); self.redraw(); self.worker.later(move || { let p = radio::connect(&n, password.as_deref()); move |a: &mut App| { a.quick.working = None; a.quick.problem = p; a.quick.asked = false; a.show_devices(); a.net = status::network(); a.quick_again(); } }); }
    fn pair(&mut self, d: Device) { let owner = self.shown.as_ref().map_or(0, |s| s.panel.sheet.window.0 as isize); let e = d.clone(); self.with_device(d, move || if radio::pair(&e, owner) { None } else { Some("Unable to pair with this device") }); }
    fn with_device(&mut self, d: Device, act: impl FnOnce() -> Option<&'static str> + Send + 'static) { if self.quick.working.is_some() { return; } self.quick.problem = None; self.quick.working = Some(d.name); self.redraw(); self.worker.later(move || { let p = act(); std::thread::sleep(Duration::from_millis(1200)); move |a: &mut App| { a.quick.working = None; a.quick.problem = p; a.quick.asked = false; a.show_devices(); a.quick_again(); } }); } // Windows needs a moment to notice
    pub fn quick_report(&self) -> serde_json::Value { let q = &self.quick; serde_json::json!({ "page": format!("{:?}", q.page), "editing": q.editing, "tiles": q.tiles, "states": q.tiles.iter().map(|t| { let s = q.state(plain(t)); serde_json::json!([plain(t), s.0, s.1, s.2]) }).collect::<Vec<_>>(), "bright": q.bright, "volume": q.now.sound, "outputs": q.outputs.len(), "programs": q.programs.len(), "networks": q.wifi.networks.len(), "devices": q.devices.len(), "asked": q.asked }) }
}

#[cfg(test)] mod tests {
    use super::*;
    fn list(t: &[&str]) -> Option<Vec<String>> { Some(t.iter().map(|s| s.to_string()).collect()) }
    #[test] fn only_tiles_that_exist_and_each_once() { assert_eq!(chosen(None).len(), 6); assert_eq!(chosen(list(&["wifi|small", "none such", "wifi", "app:", "app:x.exe", "hide", "dark"])), ["wifi|small", "app:x.exe", "hide", "dark"]); assert!(chosen(list(&[])).is_empty()); }
    #[test] fn tiles_flow_into_rows() { let (at, h) = flow([177.0, 88.5, 88.5, 88.5, 177.0].into_iter(), FLOW, CELL); assert_eq!(at, [(0.0, 0.0), (177.0, 0.0), (265.5, 0.0), (0.0, 78.0), (88.5, 78.0)]); assert_eq!(h, 156.0); assert_eq!(flow([].into_iter(), FLOW, CELL).1, 0.0); }
    #[test] fn the_knob_follows_the_pointer() { let a = Area::new(100.0, 0.0, 220.0, 28.0); assert_eq!([90.0, 110.0, 210.0, 310.0, 999.0].map(|x| percent_at(&a, x)), [0, 0, 50, 100, 100]); }
    /// Not a check but pictures to look at: cargo test --release pictures -- --ignored
    #[test] #[ignore] fn pictures_of_quick_settings() {
        let _ = crate::win::register(); let s = Studio::new().unwrap(); let look = crate::theme::Settings::load(std::env::temp_dir().join("none such")).look; let icons = crate::icons::Icons::default();
        for (k, dpi) in [("1", 96), ("125", 120)] { let screen = crate::screens::Screen { rect: windows::Win32::Foundation::RECT { left: -20000, top: 0, right: -18080, bottom: 1080 }, dpi, ..crate::screens::all().remove(0) };
            let draw = |q: &mut Quick, name: &str| { let mut p = Panel::new("picture", (WIDE, 300.0), MOST, 26.0, crate::panel::Place::At(-19500, 40), &screen, &look, None, &s, false).unwrap(); q.room = 314.0; for _ in 0..30 { q.step(16.0); } q.layers(&s, &look, &mut p); p.picture(&look, &icons, &format!("{name}-{k}.bmp")); };
            let mut q = Quick { tiles: chosen(list(&["wifi", "bluetooth", "sound", "mic", "night|small", "dark|small", "snip|small", "awake|small"])), wifi_on: Some(true), blue_on: Some(false), bright: Some(60), asked: true, ..Default::default() }; q.now = Facts { net: Some(Net::Wifi), sound: Some((40, false)), mic: Some(true), battery: Some((78, true)), night: true, warmth: 45, ..Default::default() };
            draw(&mut q, "main"); q.editing = true; draw(&mut q, "edit"); q.editing = false; let net = |n: &str, saved: bool, signal, security| Network { name: n.into(), profile: if saved { n.into() } else { String::new() }, signal, security, near: true };
            q.page = Page::Wifi; q.wifi = Wifi { card: true, needs_location: false, connected: Some("Home".into()), networks: vec![net("Home", true, 90, 7), net("Library with a very long name that goes on and on", false, 60, 1), net("Neighbour", false, 30, 7), net("Cafe", true, 10, 7)] }; draw(&mut q, "wifi"); q.asks = Some(net("Neighbour", false, 30, 7)); q.edit.set("12345678"); draw(&mut q, "password"); q.asks = None; q.edit.set("");
            q.wifi.needs_location = true; q.wifi.networks.truncate(1); draw(&mut q, "location"); q.page = Page::Blue; q.blue_on = Some(true); q.devices = vec![Device { name: "Headphones".into(), address: 1, kind: 4 << 8, connected: true, paired: true }, Device { name: "Mouse".into(), address: 2, kind: 0, connected: false, paired: true }]; draw(&mut q, "blue"); q.blue_on = Some(false); draw(&mut q, "blue-off");
            q.page = Page::Sound; q.outputs = vec![Output { id: "a".into(), name: "Speakers (Realtek Audio)".into(), used: true }, Output { id: "b".into(), name: "Headphones".into(), used: false }]; draw(&mut q, "sound");
        }
    }
    #[test] #[ignore] fn how_long_a_slider_takes() {
        let _ = crate::win::register(); let s = Studio::new().unwrap(); let look = crate::theme::Settings::load(std::env::temp_dir().join("none such")).look; let icons = crate::icons::Icons::default(); let screen = crate::screens::Screen { rect: windows::Win32::Foundation::RECT { left: -20000, top: 0, right: -18080, bottom: 1080 }, dpi: 96, ..crate::screens::all().remove(0) };
        let mut p = Panel::new("measure", (WIDE, 300.0), MOST, 26.0, crate::panel::Place::At(-19500, 40), &screen, &look, None, &s, false).unwrap(); let mut q = Quick { tiles: chosen(None), wifi_on: Some(true), blue_on: Some(true), bright: Some(60), room: 314.0, ..Default::default() }; q.now.sound = Some((40, false)); for _ in 0..60 { q.step(16.0); q.layers(&s, &look, &mut p); p.frame(16.0, &look, &icons, 0.0, false); }
        let (mut a, mut b) = (0.0, 0.0); for i in 0..200 { q.now.sound = Some((i % 100, false)); let t = Instant::now(); q.layers(&s, &look, &mut p); a += t.elapsed().as_secs_f64(); let t = Instant::now(); p.frame(16.0, &look, &icons, 0.0, false); b += t.elapsed().as_secs_f64(); } let t = Instant::now(); for _ in 0..200 { s.draw(177, 78, 1.0, |_| {}); } println!("an empty layer {:.3} ms", t.elapsed().as_secs_f64() * 5.0); let t = Instant::now(); for _ in 0..200 { s.draw(177, 78, 1.0, |p| { p.icon(0xE701, 40.0, 40.0, 19.0, INK); }); } println!("with an icon {:.3} ms", t.elapsed().as_secs_f64() * 5.0); let t = Instant::now(); for _ in 0..200 { s.draw(177, 78, 1.0, |p| { p.text("Bluetooth", 40.0, 40.0, &Style::plain(14.0, INK)); }); } println!("with words {:.3} ms", t.elapsed().as_secs_f64() * 5.0); let t = Instant::now(); for _ in 0..200 { s.draw(177, 78, 1.0, |p| { p.round(5.0, 5.0, 160.0, 68.0, 18.0, Fill::Metal(INK, DARK)); }); } println!("with a round {:.3} ms", t.elapsed().as_secs_f64() * 5.0); println!("layers {:.2} ms, frame {:.2} ms", a * 5.0, b * 5.0); let t = Instant::now(); let mut x = 0; for i in 0..100 { x += s.measure(&format!("Volume {i}"), &Style::plain(14.0, INK)).0 as i32; } println!("a measure {:.3} ms ({x})", t.elapsed().as_secs_f64() * 10.0);
    }
    #[test] fn words_on_the_tiles() { let mut q = Quick { wifi_on: Some(true), ..Default::default() }; q.now.net = Some(Net::Cable); assert_eq!(q.state("wifi").1, "Ethernet"); assert_eq!(q.state("bluetooth"), (false, "Not available", false, 0xE702)); assert_eq!(q.state("flight").1, "Off"); q.wifi_on = Some(false); assert!(q.state("flight").0); q.says.insert("wifi", "Turning on…"); assert_eq!(q.state("wifi").1, "Turning on…"); assert_eq!(q.state("app:x").1, ""); }
    #[test] #[ignore] fn pictures_of_quick_settings_for_the_readme() {
        use crate::scene; let s = scene::begin(); let l = scene::look(); let icons = crate::icons::Icons::default(); let draw = |q: &mut Quick, name: &str| { let mut p = scene::at("picture", (WIDE, 300.0), MOST, 26.0, 1290, 70, &l, &s); q.room = 314.0; for _ in 0..30 { q.step(16.0); } q.layers(&s, &l, &mut p); scene::panel(&mut p, &l, &icons, name); };
        let mut q = Quick { tiles: chosen(list(&["wifi", "bluetooth", "sound", "night", "dark|small", "awake|small", "snip|small", "hide|small"])), wifi_on: Some(true), blue_on: Some(true), bright: Some(70), asked: true, ..Default::default() }; q.now = Facts { net: Some(Net::Wifi), sound: Some((40, false)), mic: Some(true), battery: Some((80, false)), night: false, dark: true, warmth: 45, ..Default::default() };
        draw(&mut q, "quick-settings"); q.editing = true; draw(&mut q, "arrange"); q.editing = false; let net = |n: &str, saved: bool, signal, security| Network { name: n.into(), profile: if saved { n.into() } else { String::new() }, signal, security, near: true };
        q.page = Page::Wifi; q.wifi = Wifi { card: true, needs_location: false, connected: Some("Home".into()), networks: vec![net("Home", true, 92, 7), net("Studio", true, 74, 7), net("Library", false, 60, 1), net("Coffee house", false, 42, 7), net("Neighbour", false, 24, 7)] }; draw(&mut q, "wifi");
    }
}
