//! Small extras for the line at the top, each switched on by itself under Components: processor and memory in numbers, and a timer that
//! counts down while you concentrate.

use crate::{menu::{Line, Spot}, panel::{Area, Hit, Layer, Panel}, panels::Which, quick::{quiet, INK}, studio::{Fill, Studio, Style, RULE}, theme::Look, top::Item, vitals, App};
use std::time::{Duration, Instant};
use windows::Win32::{Foundation::FILETIME, System::{Diagnostics::Debug::MessageBeep, SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX}, Threading::GetSystemTimes}, UI::WindowsAndMessaging::MB_ICONASTERISK};

pub const METER: &str = "meter"; pub const TIMER: &str = "timer";
#[derive(Clone, Copy, PartialEq, Debug, Default)] pub enum State { #[default] Waits, Runs, Done }
#[derive(Default)] pub struct Parts { times: Option<(u64, u64)>, pub now: Option<(i32, i32)>, /// Memory in use and all of it, and how many processes there are.
    memory: (f64, f64), processes: usize, end: Option<Instant>, left: Option<Duration> }

/// The part of the time in which the processor was not idle, in percent. The time of the system has the idle time in it.
fn busy(idle: u64, all: u64) -> i32 { if all == 0 { 0 } else { (100 - (idle.min(all) * 100 + all / 2) / all) as i32 } }
fn clock(d: Duration) -> String { let s = d.as_millis().div_ceil(1000); format!("{}:{:02}", s / 60, s % 60) }

impl Parts {
    fn look(&mut self) { unsafe {
        let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64; let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default()); if GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)).is_err() { return; } let new = (n(i), n(k) + n(u));
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() }; let _ = GlobalMemoryStatusEx(&mut m); self.memory = ((m.ullTotalPhys - m.ullAvailPhys) as f64, m.ullTotalPhys as f64); if let Some(o) = self.times { self.now = Some((busy(new.0.saturating_sub(o.0), new.1.saturating_sub(o.1)), m.dwMemoryLoad as i32)); } self.times = Some(new);
    } }
    fn state(&self) -> State { if self.end.is_some() { State::Runs } else if self.left == Some(Duration::ZERO) { State::Done } else { State::Waits } }
    fn left(&self, minutes: u64) -> Duration { match self.end { Some(e) => e.saturating_duration_since(Instant::now()), None => self.left.unwrap_or(Duration::from_secs(minutes * 60)) } }
    /// Goes on, stops, or begins again once it is over.
    fn press(&mut self, minutes: u64) { let left = self.left(minutes); match self.state() { State::Runs => { self.left = Some(left); self.end = None; } State::Done => self.left = None, State::Waits => self.end = Some(Instant::now() + left) } }
    fn over(&mut self) -> bool { if self.end.is_some_and(|e| e <= Instant::now()) { self.end = None; self.left = Some(Duration::ZERO); true } else { false } }
}

// ---- what opens below the numbers ----

pub const WIDE: f32 = 248.0; pub const TALL: f32 = 198.0;
impl Parts {
    pub fn count(&mut self) { self.processes = vitals::count(); }
    /// The two numbers once more, with what is behind them, and the way to the whole system monitor.
    pub fn layers(&self, s: &Studio, look: &Look, p: &mut Panel) {
        let (cpu, memory) = self.now.unwrap_or((0, 0)); let gb = |b: f64| b / 1073741824.0; let inner = WIDE - 36.0;
        p.fill(vec![Layer::new(s, p.k, Area::new(0.0, 0.0, WIDE, TALL), false, |p, o| {
            for (y, name, n, more) in [(0.0, "Processor", cpu, format!("{} processes", self.processes)), (67.0, "Memory", memory, format!("{:.1} of {:.1} GB", gb(self.memory.0), gb(self.memory.1)))] {
                p.text(name, 18.0, y + 27.0, &Style::plain(14.0, INK)); let v = format!("{n}%"); let st = Style { weight: 600, ..Style::plain(15.0, INK) }; p.text(&v, WIDE - 18.0 - s.measure(&v, &st).0, y + 27.0, &st);
                p.round(18.0, y + 42.0, inner, 4.0, 2.0, Fill::One(0x26FF_FFFF)); if n > 0 { p.round(18.0, y + 42.0, (inner * n as f32 / 100.0).clamp(4.0, inner), 4.0, 2.0, Fill::Metal(look.light, look.deep)); } p.text(&more, 18.0, y + 59.0, &quiet());
            }
            p.round(18.0, 146.0, inner, 1.0, 0.0, Fill::One(RULE)); o.spot(Hit::More, "Open system monitor", Area::new(8.0, 153.0, WIDE - 16.0, 37.0), 14.0, 0); p.icon(0xE9D9, 27.0, 171.5, 16.0, INK); p.text("Open system monitor", 46.0, 171.5, &Style::plain(13.5, INK));
        })]);
    }
}

impl App {
    fn has_part(&self, id: &str) -> bool { self.settings.list("Parts").is_some_and(|p| p.iter().any(|p| p == id)) }
    pub fn switch_part(&mut self, id: &str, on: bool) { let mut all = self.settings.list("Parts").unwrap_or_default(); all.retain(|p| p != id); if on { all.push(id.into()); } self.settings.set("Parts", all.into()); if id == TIMER { self.parts.end = None; self.parts.left = None; } self.parts_tick(true); self.tell(); }
    fn minutes(&self) -> u64 { self.settings.number("FocusMinutes", 25).clamp(1, 600) as u64 }
    /// What the line shows of them.
    pub fn parts_shown(&self) -> (Option<(i32, i32)>, Option<(String, State)>) { let s = self.parts.state(); (if self.has_part(METER) { Some(self.parts.now.unwrap_or((0, 0))) } else { None }, if self.has_part(TIMER) { Some((if s == State::Done { "Done".into() } else { clock(self.parts.left(self.minutes())) }, s)) } else { None }) }
    /// Once a second. The numbers change every second time.
    pub fn parts_tick(&mut self, now: bool) { if self.parts.over() { unsafe { let _ = MessageBeep(MB_ICONASTERISK); } } if (now || self.count.is_multiple_of(2)) && self.has_part(METER) { self.parts.look(); if self.shown.as_ref().is_some_and(|s| s.which == Which::Meter) { self.parts.count(); self.redraw(); } } }
    pub fn press_timer(&mut self) { let m = self.minutes(); self.parts.press(m); self.tell(); }
    pub fn timer_menu(&mut self, n: usize) {
        let now = self.minutes(); let lines = [5u64, 15, 25, 50].into_iter().map(|m| Line { ticked: m == now, ..Line::job(&format!("{m} minutes"), 0xE916, move |a| { a.settings.set("FocusMinutes", m.into()); a.parts.end = None; a.parts.left = None; a.tell(); }) }).collect(); let at = self.bars[n].top.at(Item::Timer); self.open(n, "timer", lines, Spot { at, below: true, gap: 0.0 });
    }
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn the_timer_goes_stops_and_begins_again() { let mut p = Parts::default(); assert_eq!((p.state(), clock(p.left(25))), (State::Waits, "25:00".into())); p.press(25); assert_eq!(p.state(), State::Runs); assert!(!p.over()); p.press(25); assert_eq!(p.state(), State::Waits); assert!(p.left(25) <= Duration::from_secs(1500) && p.left(25) > Duration::from_secs(1490)); p.end = Some(Instant::now()); assert!(p.over()); assert_eq!(p.state(), State::Done); p.press(5); assert_eq!((p.state(), clock(p.left(5))), (State::Waits, "5:00".into())); }
    #[test] #[ignore] fn pictures_of_the_numbers_for_the_readme() { use crate::scene; let s = scene::begin(); let l = scene::look(); let one = Parts { now: Some((24, 61)), memory: (9.8 * 1073741824.0, 16.0 * 1073741824.0), processes: 214, ..Default::default() }; let mut p = scene::at("picture", (WIDE, TALL), TALL, 22.0, 1000, 70, &l, &s); one.layers(&s, &l, &mut p); scene::panel(&mut p, &l, &Default::default(), "usage"); }
    #[test] fn how_busy_the_processor_is() { assert_eq!((busy(100, 100), busy(0, 100), busy(75, 100), busy(0, 0), busy(9, 5)), (0, 100, 25, 0, 0)); }
}
