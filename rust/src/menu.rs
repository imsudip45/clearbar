//! The menus. They never take the focus. A click elsewhere, Escape or another program coming to the front closes them.

use crate::{glass::{self, Ground}, pix::{Pix, Round}, screens::Screen, studio::{Studio, Style}, theme::Look, win::Sheet};
use std::{rc::Rc, time::Instant};
use windows::Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::*}};

/// Anything at all.
#[derive(Clone)] pub struct Job(pub Rc<dyn Fn(&mut crate::App)>);
impl std::fmt::Debug for Job { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("Job") } }
impl PartialEq for Job { fn eq(&self, o: &Job) -> bool { Rc::ptr_eq(&self.0, &o.0) } }
/// What a line does.
#[derive(Clone, Debug, PartialEq)] pub enum Act { Job(Job), None, Show(isize), Open(String), Reveal(String), Admin(String), Pin(Rc<str>), Close(Vec<isize>), Desktop, Run, EmptyBin, Lock, SwitchUser, SignOut, Sleep, Restart, ShutDown, Quit, Search, Launch(String), StartPins(Vec<String>), Dock(String), Go(String), Find(String) }
#[derive(Clone, Debug)] pub struct Line { pub text: String, pub icon: u16, pub act: Act, pub sub: Vec<Line>, pub ticked: bool }
impl Line { pub fn job(text: &str, icon: u16, f: impl Fn(&mut crate::App) + 'static) -> Line { Line::new(text, icon, Act::Job(Job(Rc::new(f)))) } pub fn new(text: &str, icon: u16, act: Act) -> Line { Line { text: text.into(), icon, act, sub: vec![], ticked: false } } pub fn rule() -> Line { Line::new("", 0, Act::None) } pub fn more(text: &str, icon: u16, sub: Vec<Line>) -> Line { Line { sub, ..Line::new(text, icon, Act::None) } } }

const AIR: f32 = 26.0; const PAD: f32 = 6.0; const ROW: f32 = 38.0; const RULE: f32 = 13.0;
struct Level { sheet: Sheet, lines: Vec<Line>, words: Pix, field: Pix, size: (f32, f32), over: Option<usize>, lights: Vec<f32>, open: Option<usize>, end: (i32, i32), slide: (f32, f32), shown: f32, leaves: bool, k: f32 }
/// Below something at the top of the screen, or above something at the bottom.
#[derive(Clone, Copy)] pub struct Spot { pub at: RECT, pub below: bool, pub gap: f32 }

#[derive(Default)] pub struct Menus { levels: Vec<Level>, leaving: Vec<Level>, front: isize, rested: Option<(Instant, usize)>, mouse: POINT, pub from: String, pub closed: Option<Instant>, screen: Option<Screen> }

fn mouse() -> POINT { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } p }
fn foreground() -> isize { unsafe { GetForegroundWindow() }.0 as isize }
pub fn pressed() -> bool { [1, 2, 4].iter().fold(false, |a, &b| a | (unsafe { GetAsyncKeyState(b) } != 0)) }

impl Menus {
    pub fn is_open(&self) -> bool { !self.levels.is_empty() }
    pub fn report(&self) -> serde_json::Value { self.levels.iter().map(|l| { let k = l.k; let (x, y) = (l.end.0 as f32 + AIR * k, l.end.1 as f32 + AIR * k); serde_json::json!({ "at": [x, y, x + l.size.0 * k, y + l.size.1 * k], "lines": l.lines.iter().enumerate().map(|(i, n)| serde_json::json!([n.text, y + (l.top(i) + ROW / 2.0) * k])).collect::<Vec<_>>() }) }).collect() }
    pub fn busy(&self) -> bool { !self.leaving.is_empty() || self.levels.iter().any(|l| l.shown < 1.0 || l.lights.iter().enumerate().any(|(i, &v)| v != if l.over == Some(i) { 1.0 } else { 0.0 })) }
    /// For screen readers: each window with its lines and where they are.
    pub fn named(&self) -> Vec<(HWND, Vec<(usize, String, RECT)>)> { self.levels.iter().map(|l| { let k = l.k; let (x, y) = (l.end.0 as f32 + AIR * k, l.end.1 as f32 + AIR * k); (l.sheet.window, l.lines.iter().enumerate().filter(|(_, n)| !n.text.is_empty()).map(|(i, n)| { let t = y + l.top(i) * k; (i, n.text.clone(), RECT { left: x as i32, right: (x + l.size.0 * k) as i32, top: t as i32, bottom: (t + ROW * k) as i32 }) }).collect()) }).collect() }
    /// The screen it was opened on last.
    pub fn bar(&self) -> usize { self.from.chars().next().and_then(|c| c.to_digit(10)).unwrap_or(0) as usize }
    pub fn owns(&self, w: HWND) -> bool { self.levels.iter().any(|l| l.sheet.window == w) }
    /// The press that ended on what it was opened from has closed it already.
    pub fn just_closed(&self, from: &str) -> bool { self.from == from && self.closed.is_some_and(|c| c.elapsed().as_millis() < 220) }

    pub fn open(&mut self, from: &str, lines: Vec<Line>, spot: Spot, screen: &Screen, look: &Look, ground: Option<&Ground>, studio: &Studio) {
        self.close(); self.from = from.into(); self.closed = None; self.front = foreground(); self.mouse = mouse(); self.screen = Some(screen.clone()); pressed(); let k = screen.dpi as f32 / 96.0; let (w, h) = Level::measure(&lines, studio);
        let (x, y) = if spot.below { (spot.at.left as f32, spot.at.bottom as f32 + 5.0 * k) } else { ((spot.at.left + spot.at.right) as f32 / 2.0 - w * k / 2.0, spot.at.top as f32 - spot.gap * k - h * k) };
        if let Some(l) = Level::new(lines, (w, h), x, y, (0.0, if spot.below { -8.0 } else { 12.0 }), screen, look, ground, studio) { self.levels.push(l); }
    }
    pub fn close(&mut self) { if self.is_open() { self.closed = Some(Instant::now()); } self.cut(0); self.rested = None; }
    fn cut(&mut self, to: usize) { while self.levels.len() > to { if let Some(mut l) = self.levels.pop() { l.leaves = true; self.leaving.push(l); } } if let Some(l) = self.levels.last_mut() { l.open = None; } }

    pub fn point(&mut self, w: HWND, y: i32) { if let Some(n) = self.levels.iter().position(|l| l.sheet.window == w) { let l = &mut self.levels[n]; l.sheet.watch(); let over = l.find(y as f32 / l.k); if over != l.over { l.over = over; self.rested = Some((Instant::now(), n)); } } }
    pub fn leave(&mut self, w: HWND) { if let Some(l) = self.levels.iter_mut().find(|l| l.sheet.window == w) { l.over = None; } }
    /// A line was chosen. Gives what it does.
    pub fn choose(&mut self, w: HWND, y: i32, look: &Look, ground: Option<&Ground>, studio: &Studio) -> Option<Act> {
        let n = self.levels.iter().position(|l| l.sheet.window == w)?; let l = &self.levels[n]; let i = l.find(y as f32 / l.k)?; if !l.lines[i].sub.is_empty() { self.sub(n, i, look, ground, studio); return None; } let act = l.lines[i].act.clone(); self.close(); Some(act)
    }
    fn sub(&mut self, n: usize, i: usize, look: &Look, ground: Option<&Ground>, studio: &Studio) {
        if self.levels[n].open == Some(i) { return; } self.cut(n + 1); let Some(screen) = self.screen.clone() else { return }; let l = &mut self.levels[n]; l.open = Some(i); l.paint(); let k = l.k; let lines = l.lines[i].sub.clone(); let size = Level::measure(&lines, studio);
        let (left, right) = (l.end.0 as f32 + AIR * k, l.end.0 as f32 + (AIR + l.size.0) * k); let top = l.end.1 as f32 + (AIR + l.top(i)) * k; let fits = right + (6.0 + size.0 + 8.0) * k <= screen.rect.right as f32;
        if let Some(s) = Level::new(lines, size, if fits { right + 6.0 * k } else { left - (6.0 + size.0) * k }, top - 6.0 * k, (if fits { -12.0 } else { 12.0 }, 0.0), &screen, look, ground, studio) { self.levels.push(s); }
    }

    /// Looks whether it should close, or open what lies behind a line the pointer rests on.
    pub fn look(&mut self, look: &Look, ground: Option<&Ground>, studio: &Studio) {
        if !self.is_open() { return; } let p = mouse(); let away = pressed() && !self.levels.iter().any(|l| l.covers(p)); let now = foreground();
        if away || unsafe { GetAsyncKeyState(0x1B) } < 0 || now != self.front && now != 0 { self.close(); return; }
        if let Some((since, n)) = self.rested { if since.elapsed().as_millis() > 150 { self.rested = None; if p != self.mouse && n < self.levels.len() { match self.levels[n].over { Some(i) if !self.levels[n].lines[i].sub.is_empty() => self.sub(n, i, look, ground, studio), Some(_) => { self.cut(n + 1); self.levels[n].paint(); } None => {} } } } }
    }
    pub fn frame(&mut self, ms: f32, time: f32) { for l in self.levels.iter_mut().chain(&mut self.leaving) { l.step(ms / time); } self.leaving.retain(|l| l.shown > 0.0); }
}

impl Level {
    fn style(c: u32) -> Style<'static> { Style::plain(14.0, c) }
    fn measure(lines: &[Line], s: &Studio) -> (f32, f32) {
        let w = lines.iter().map(|l| 52.0 + s.measure(&l.text, &Self::style(0)).0 + if l.sub.is_empty() { 0.0 } else { 28.0 } + if l.ticked { 32.0 } else { 0.0 }).fold(220.0, f32::max); (w.ceil() + 2.0 * PAD, 2.0 * PAD + lines.iter().map(|l| if l.text.is_empty() { RULE } else { ROW }).sum::<f32>())
    }
    #[allow(clippy::too_many_arguments)] fn new(lines: Vec<Line>, size: (f32, f32), x: f32, y: f32, slide: (f32, f32), screen: &Screen, look: &Look, ground: Option<&Ground>, studio: &Studio) -> Option<Level> {
        let k = screen.dpi as f32 / 96.0; let s = screen.rect; let edge = 8.0 * k; let x = x.min(s.right as f32 - edge - size.0 * k).max(s.left as f32 + edge); let y = y.min(s.bottom as f32 - edge - size.1 * k).max(s.top as f32 + edge);
        let mut sheet = Sheet::new("clearbar menu").ok()?; let (w, h) = (((size.0 + 2.0 * AIR) * k).ceil() as i32, ((size.1 + 2.0 * AIR) * k).ceil() as i32); sheet.size(w, h); let end = ((x - AIR * k) as i32, (y - AIR * k) as i32);
        let air = (AIR * k) as i32; let field = glass::field(ground, RECT { left: end.0, right: end.0 + w, top: end.1 + air, bottom: end.1 + h - air + 1 }, look.ink, look.panel.max(0.72), (size.1 * k) as i32);
        let mut l = Level { sheet, words: Pix::default(), field, size, over: None, lights: vec![0.0; lines.len()], lines, open: None, end, slide, shown: 0.0, leaves: false, k };
        l.words = studio.draw(w, h, k, |p| for (i, line) in l.lines.iter().enumerate() {
            let y = AIR + l.top(i); let (left, right) = (AIR + PAD, AIR + l.size.0 - PAD); if line.text.is_empty() { p.round(left + 12.0, y + 6.0, right - left - 24.0, 1.0, 0.0, crate::studio::Fill::One(0x24FF_FFFF)); continue; }
            let m = y + ROW / 2.0; if line.icon != 0 { p.icon(line.icon, left + 20.0, m, 18.0, 0xFFFF_FFFF); } p.text(&line.text, left + 41.0, m, &Self::style(0xFFFF_FFFF)); if !line.sub.is_empty() { p.icon(0xE76C, right - 17.0, m, 12.0, 0xFFFF_FFFF); } if line.ticked { p.icon(0xE73E, right - 19.0, m, 16.0, look.light); }
        });
        l.step(8.0); Some(l)
    }
    fn top(&self, i: usize) -> f32 { PAD + self.lines[..i].iter().map(|l| if l.text.is_empty() { RULE } else { ROW }).sum::<f32>() }
    fn find(&self, y: f32) -> Option<usize> { let y = y - AIR; (0..self.lines.len()).find(|&i| !self.lines[i].text.is_empty() && y >= self.top(i) && y < self.top(i) + ROW) }
    fn covers(&self, p: POINT) -> bool { let k = self.k; let (x, y) = (self.end.0 as f32 + AIR * k, self.end.1 as f32 + AIR * k); let (px, py) = (p.x as f32, p.y as f32); px >= x && py >= y && px < x + self.size.0 * k && py < y + self.size.1 * k }

    fn step(&mut self, ms: f32) {
        for i in 0..self.lights.len() { let want = if self.over == Some(i) { 1.0 } else { 0.0 }; let v = &mut self.lights[i]; *v = if want > *v { (*v + ms / 80.0).min(1.0) } else { (*v - ms / 180.0).max(want) }; }
        self.shown = if self.leaves { (self.shown - ms / 120.0).max(0.0) } else { (self.shown + ms / 190.0).min(1.0) }; self.paint();
    }
    fn paint(&mut self) {
        let k = self.k; let glass = Round { x: AIR * k, y: (AIR * k).floor(), w: self.size.0 * k, h: self.size.1 * k, r: 18.0 * k }; let tops: Vec<f32> = (0..self.lines.len()).map(|i| self.top(i)).collect();
        let mut v = self.sheet.view(); v.clear(); v.shadow(glass, k); v.glass(&self.field, (AIR * k) as i32, glass, k.max(1.0));
        for (i, &light) in self.lights.iter().enumerate() { let r = Round { x: (AIR + PAD) * k, y: (AIR + tops[i]) * k, w: (self.size.0 - 2.0 * PAD) * k, h: ROW * k, r: 12.0 * k }; if self.open == Some(i) { v.round(r, 0x1AFF_FFFF, 1.0); } if light > 0.0 { v.round(r, 0x26FF_FFFF, light); } }
        v.put(&self.words, 0, 0); let gone = if self.leaves { 0.0 } else { (1.0 - self.shown).powi(3) }; self.sheet.x = self.end.0 + (self.slide.0 * gone * k) as i32; self.sheet.y = self.end.1 + (self.slide.1 * gone * k) as i32; self.sheet.show(self.shown, None);
    }
}

#[cfg(test)] mod readme {
    use super::*;
    #[test] #[ignore] fn pictures_of_the_menu_for_the_readme() { use crate::scene; let s = scene::begin(); let l = scene::look(); let mut m = Menus::default(); let at = RECT { left: scene::LEFT + 40, right: scene::LEFT + 90, top: 0, bottom: 42 }; m.open("0logo", crate::App::own_lines(0, false, true), Spot { at, below: true, gap: 0.0 }, &scene::screen(), &l, Some(&scene::ground()), &s); for _ in 0..30 { m.frame(16.0, 1.0); } let v = &mut m.levels[0]; let k = v.k; let (x, y) = (v.end.0 + (AIR * k) as i32, v.end.1 + (AIR * k) as i32); let part = RECT { left: x - 30, top: y - 30, right: x + (v.size.0 * k) as i32 + 30, bottom: y + (v.size.1 * k) as i32 + 30 }; scene::photo("menu", part, None, &mut [&mut v.sheet]); }
}
