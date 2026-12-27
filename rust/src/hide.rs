//! A dock that slides away when it is not needed, and comes back when the pointer rests at the lower edge of its screen.

use crate::{panels::Which, taskbar, App};
use std::time::{Duration, Instant};
use windows::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};

#[derive(Default)] pub struct Hide { pub away: bool, /// 0 while it is here, 1 when it is gone.
    at: f32, from: f32, done: f32, moving: bool, left: Option<Instant>, touched: Option<Instant> }

impl Hide {
    pub fn moves(&self) -> bool { self.moving }
    /// Nothing of it is on the screen.
    pub fn gone(&self) -> bool { self.away && !self.moving }
    fn go(&mut self, away: bool) { if self.away == away { return; } self.away = away; self.from = self.at; self.done = 0.0; self.moving = true; self.left = Some(Instant::now()); }
    /// Faster at the end on its way out, slower at the end on its way in.
    fn step(&mut self, ms: f32, time: f32) { let long = if self.away { 210.0 } else { 240.0 } * time; self.done = (self.done + ms / long).min(1.0); let p = self.done; let way = if self.away { p * p } else { 1.0 - (1.0 - p).powi(3) }; self.at = self.from + (if self.away { 1.0 } else { 0.0 } - self.from) * way; if p >= 1.0 { self.moving = false; } }
    /// Whether it should be away now. `wanted`: something is open on it or calls, or the pointer is over it.
    fn decide(&mut self, edge: bool, wanted: bool, held: bool, now: Instant) -> bool {
        if !edge { self.touched = None; } else if self.touched.is_none() { self.touched = Some(now); }
        if self.away { let rests = self.touched.is_some_and(|t| (now - t).as_millis() >= 90); !(held || rests) } else { if wanted || held { self.left = Some(now); } (now - *self.left.get_or_insert(now)).as_millis() > 650 }
    }
}

impl App {
    fn hides(&self) -> bool { self.settings.is("AutoHide") }
    /// When to look for the pointer next. Nobody moves it while the computer is left alone.
    pub fn next_edge(&self) -> Option<Instant> { if self.hides() && (!self.quiet || self.shown.is_none() && self.bars.iter().any(|b| !b.dock.hide.away && !b.dock.covered)) { Some(self.edge + Duration::from_millis(50)) } else { None } }
    pub fn watch_edge(&mut self) {
        let now = Instant::now(); if !self.hides() || now < self.edge + Duration::from_millis(50) { return; } self.edge = now; let mut p = POINT::default(); if unsafe { GetCursorPos(&mut p) }.is_err() { return; } let calls = self.apps.all.iter().any(|a| a.calls); let open = self.shown.as_ref().filter(|s| matches!(s.which, Which::Start | Which::Options | Which::Monitor | Which::Welcome)).map(|s| s.bar); let menu = if self.menus.is_open() { Some(self.menus.bar()) } else { None }; let preview = self.previews.bar(); let holds = self.held.is_some();
        for (n, b) in self.bars.iter_mut().enumerate() {
            let r = b.screen.rect; let here = p.x >= r.left && p.x < r.right && p.y < r.bottom && p.y >= r.top; let (bottom, tall) = b.dock.reach(); let edge = here && p.y >= bottom - 2; let over = here && p.y >= bottom - tall || b.dock.hot() && !b.dock.hide.away; let held = calls || [open, menu, preview].contains(&Some(n)); let away = b.dock.hide.decide(edge, over || holds, held && !b.dock.covered, now);
            if away || !b.dock.covered { b.dock.hide.go(away); }
        }
    }
    pub fn hide_frame(&mut self, ms: f32) { let time = self.settings.look.time; for b in &mut self.bars { if b.dock.hide.moving { b.dock.hide.step(ms, time); let (at, fade) = (b.dock.hide.at, if b.dock.hide.away { 1.0 - b.dock.hide.done } else { (b.dock.hide.done * 1.4).min(1.0) }); b.dock.slide(at, fade); } } }

    pub fn auto_hide(&mut self, on: bool) { self.settings.set("AutoHide", on.into()); if !on { for b in &mut self.bars { b.dock.hide.go(false); } } self.room_changed(); }
    pub fn float(&mut self, on: bool) { self.settings.set("Floats", on.into()); self.room_changed(); }
    fn room_changed(&mut self) { let gives = self.gives_room(); for b in &mut self.bars { b.dock.hide.left = Some(Instant::now()); b.dock.stands_on(self.taskbar.gone, gives); } self.lay(); if gives { self.open_room(); } else if self.taskbar.gone { taskbar::recount(); } self.options_again(); }
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn it_leaves_after_a_while_and_comes_when_asked() {
        let t = Instant::now(); let at = |ms| t + Duration::from_millis(ms); let mut h = Hide::default(); assert!(!h.decide(false, true, false, at(0))); assert!(!h.decide(false, false, false, at(600))); assert!(h.decide(false, false, false, at(700))); h.away = true;
        assert!(h.decide(true, true, false, at(800))); assert!(h.decide(false, false, false, at(850))); assert!(h.decide(true, true, false, at(900))); assert!(!h.decide(true, true, false, at(1000))); // a pointer that only passes by does not call it
        assert!(!h.decide(false, false, true, at(2000)));
    }
    #[test] fn it_turns_round_on_its_way() { let mut h = Hide::default(); h.go(true); h.step(105.0, 1.0); let half = h.at; assert!(half > 0.2 && half < 0.3 && h.moves()); h.go(false); h.step(0.0, 1.0); assert_eq!(h.at, half); h.step(240.0, 1.0); assert!(h.at == 0.0 && !h.moves() && !h.gone()); h.go(true); h.step(500.0, 1.0); assert!(h.gone()); }
}
