//! Our own minimise, maximise and close, a drop of glass that lies over those of the windows. Off unless switched on, and nothing is
//! changed inside of any program. A window is asked where its buttons are. One that does not say is left alone.

use crate::{apps::hwnd, keys, pix::{Pix, Round, View}, studio::{Fill, Memory, Studio}, theme::Look, win::{self, Button, Event, Sheet}, App};
use std::{cell::RefCell, collections::{HashMap, HashSet}, time::{Duration, Instant}};
use windows::{core::BOOL, Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, UI::{Accessibility::*, HiDpi::GetDpiForWindow, WindowsAndMessaging::*}}};

/// How large the place of the buttons is, in pixels from the upper right corner of what is seen of the window, and which there are besides close.
#[derive(Clone, Copy, PartialEq, Debug)] pub struct Place { w: i32, h: i32, min: bool, max: bool }
const CLIENT: i32 = 1; const MIN: i32 = 8; const MAX: i32 = 9; const CLOSE: i32 = 20; const ENOUGH: u32 = 6;

// ---- asking the window, not on our own thread ----

fn whole(h: HWND) -> RECT { let mut r = RECT::default(); let _ = unsafe { GetWindowRect(h, &mut r) }; r }
/// The window without the invisible frame around it.
fn seen(h: HWND) -> RECT { let mut r = RECT::default(); if unsafe { DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, 16) }.is_ok() { r } else { whole(h) } }
/// What a window says lies at this point. None if it does not answer, which is so for programs with more rights than ours.
fn ask(h: HWND, x: i32, y: i32) -> Option<i32> { let mut r = 0usize; if unsafe { SendMessageTimeoutW(h, WM_NCHITTEST, WPARAM(0), LPARAM((y << 16 | x & 0xFFFF) as isize), SMTO_ABORTIFHUNG, 60, Some(&mut r)) }.0 == 0 { None } else { Some(r as i32) } }

fn find(h: HWND, k: f32) -> Option<Place> { unsafe {
    let f = seen(h); let px = |v: f32| (v * k) as i32; if f.right - f.left < px(260.0) || f.bottom - f.top < px(80.0) { return None; } let (x, y) = (f.right - px(22.0), f.top + px(16.0)); let first = ask(h, x, y)?;
    if first == CLOSE {
        let mut own = RECT::default(); let r = whole(h); if DwmGetWindowAttribute(h, DWMWA_CAPTION_BUTTON_BOUNDS, &mut own as *mut _ as *mut _, 16).is_ok() && own.right - own.left > px(40.0) { // Windows says where they are
            let style = GetWindowLongPtrW(h, GWL_STYLE) as u32; let both = style & (WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0) != 0; let (right, w) = (r.left + own.right, f.right - (r.left + own.left)); return if right >= f.right - px(12.0) && w < px(240.0) { Some(Place { w, h: lower(|y| ask(h, x, f.top + y), (own.bottom - (f.top - r.top)).max(px(24.0)), px(64.0)), min: both, max: both }) } else { None };
        } return measure(h, &f, x, y, k);
    }
    if first != CLIENT { return None; } let mut parts: Vec<isize> = vec![]; unsafe extern "system" fn each(c: HWND, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<isize>)).push(c.0 as isize); } BOOL(1) } let _ = EnumChildWindows(Some(h), Some(each), LPARAM(&mut parts as *mut _ as isize)); // File Explorer and others have a part of their own for the title
    parts.into_iter().map(hwnd).filter(|c| { let r = whole(*c); IsWindowVisible(*c).as_bool() && r.left <= x && r.right >= x && r.top <= y && r.bottom >= y }).take(12).find_map(|c| if ask(c, x, y) == Some(CLOSE) { measure(c, &f, x, y, k) } else { None })
} }
/// Some, such as Edge, draw their buttons themselves and higher than Windows believes. So it goes on down as long as the window still says close.
fn lower(ask: impl Fn(i32) -> Option<i32>, h: i32, most: i32) -> i32 { (h..most).find(|y| ask(*y) != Some(CLOSE)).unwrap_or(h) }
fn measure(part: HWND, f: &RECT, x: i32, y: i32, k: f32) -> Option<Place> { measured(|x, y| ask(part, x, y), f, x, y, k) }
/// Goes left and down from the corner until the buttons end.
fn measured(ask: impl Fn(i32, i32) -> Option<i32>, f: &RECT, x: i32, y: i32, k: f32) -> Option<Place> {
    let px = |v: f32| (v * k) as i32; let step = px(3.0).max(2); let (mut left, mut at, mut min, mut max) = (x, x, false, false); while at > f.right - px(240.0) { let n = ask(at, y)?; if !matches!(n, CLOSE | MAX | MIN) { break; } left = at; min |= n == MIN; max |= n == MAX; at -= step; }
    let (mut bottom, mut at) = (y, y); while at < f.top + px(64.0) { if ask(x, at) != Some(CLOSE) { break; } bottom = at; at += step; } let (w, h) = (f.right - left, bottom + step - f.top); if w < px(30.0) || w > px(236.0) || h < px(22.0) { None } else { Some(Place { w, h, min, max }) }
}
/// One column of the title bar just left of the buttons, from top to bottom. None while something lies over it.
fn colours(p: Place, h: HWND, f: &RECT, k: f32) -> Option<Vec<u32>> { unsafe {
    let x = f.right - p.w - (4.0 * k).ceil() as i32; for y in [f.top + 3, f.top + p.h - 3] { if GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) != h { return None; } } let mut m = Memory::new(1, p.h).ok()?; let screen = GetDC(None); let ok = BitBlt(m.dc, 0, 0, 1, p.h, Some(screen), x, f.top, SRCCOPY); ReleaseDC(None, screen); ok.ok()?; let _ = GdiFlush(); Some(plain(m.px(), k))
} }
/// Without letters or icons that lie in the column.
fn plain(px: &[u32], k: f32) -> Vec<u32> { let last = px.len() - 1; let mut p: Vec<u32> = px.iter().map(|c| c | 0xFF00_0000).collect(); p[0] = p[2.min(last)]; let main = p[((5.0 * k) as usize).min(last)]; let far = |a: u32, b: u32| (0..3).map(|n| ((a >> (n * 8) & 255) as i32 - (b >> (n * 8) & 255) as i32).abs()).sum::<i32>(); for c in &mut p[..last.saturating_sub(2)] { if far(*c, main) > 60 { *c = main; } } p } // the lowest rows may be those below the title already

// ---- the drop ----

const FLARE: f32 = 11.0;
#[derive(Clone, Copy, PartialEq, Debug)] enum Does { Min, Max, Close }
fn cells(p: Place) -> Vec<Does> { let mut a = vec![]; if p.min { a.push(Does::Min); } if p.max { a.push(Does::Max); } a.push(Does::Close); a }
/// From where to where each one goes, and its middle. The outer ones also have the rim, so that the corner of the screen closes.
fn places(w: f32, n: usize) -> Vec<(f32, f32, f32)> { let inner = (w - 2.0 * FLARE - 8.0) / n as f32; (0..n).map(|i| { let x = FLARE + 4.0 + inner * i as f32; (if i == 0 { 0.0 } else { x }, if i + 1 == n { w } else { x + inner }, x + inner / 2.0) }).collect() }
fn drop_of(w: f32, top: f32, tall: f32) -> String { let (l, e, b) = (0.5, w - 0.5, tall - 0.5); let r = (tall * 0.5 - 1.0).min(15.0); let f = FLARE; format!("M{l},{top} C{},{top} {},{} {},{} V{} A{r},{r} 0 0 0 {},{b} H{} A{r},{r} 0 0 0 {},{} V{} C{},{} {},{top} {e},{top}", l + f * 0.62, l + f, top + f * 0.35, l + f, top + f, b - r, l + f + r, e - f - r, e - f, b - r, top + f, e - f, top + f * 0.35, e - f * 0.62) }

struct One { sheet: Sheet, place: Option<Place>, seen: RECT, zoomed: bool, k: f32, colours: Vec<u32>, tries: u32, asked: bool, moving: bool, busy: bool, again: bool, changed: Option<Instant>, hook: HWINEVENTHOOK, here: bool, shown: f32, stale: bool, dressed: Option<(Place, bool, Vec<u32>)>, base: Pix, signs: Pix, cross: Pix, light: bool, lit: Vec<f32>, over: Option<usize>, pressed: Option<usize> }
impl Drop for One { fn drop(&mut self) { unsafe { let _ = UnhookWinEvent(self.hook); } } }
impl One {
    fn hide(&mut self) { self.here = false; self.shown = 0.0; self.over = None; self.pressed = None; self.sheet.hide(); }
    /// Draws it for its window. Nothing happens if it looks like that already.
    fn dress(&mut self, p: Place, look: &Look, s: &Studio) {
        let new = Some((p, self.zoomed, self.colours.clone())); if self.dressed == new { return; } self.dressed = new; let k = self.k; let (w, h) = (p.w as f32 / k, p.h as f32 / k); let edge = if self.zoomed { 0.0 } else { 1.0 / k }; let main = self.colours[self.colours.len() / 2]; let part = |n: u32| (main >> n & 255) as f32; self.light = part(16) * 0.3 + part(8) * 0.59 + part(0) * 0.11 > 140.0;
        self.sheet.size(p.w, p.h); self.base = Pix::new(p.w, p.h); for (row, c) in self.base.px.chunks_exact_mut(p.w as usize).zip(&self.colours) { row.fill(*c); } if !self.zoomed { let mask = s.draw(p.w, p.h, k, |p| p.round(-20.0, edge, w + 20.0 - edge, h + 40.0, 7.0, Fill::One(0xFFFF_FFFF))); self.base.view().keep_within(&mask); }
        let tall = (h - 4.0).clamp(24.0, 37.0); let shape = drop_of(w, edge, tall); let over = [0.0, 0.0, 0.0, tall]; let (glass, rim) = if self.light { (Fill::Metal(0x50FF_FFFF, 0xC8FF_FFFF), Fill::Metal(0x081E_2D46, 0x301E_2D46)) } else { (Fill::Metal(0x0CFF_FFFF, 0x24FF_FFFF), Fill::Metal(0x0AFF_FFFF, 0x4CFF_FFFF)) };
        let mut g = s.draw(p.w, p.h, k, |p| { p.path(&shape, 0.0, 0.0, 1.0, 0.0, over, glass); p.path(&shape, 0.0, 0.0, 1.0, 1.0, over, rim); }); if !self.zoomed { let mask = s.draw(p.w, p.h, k, |p| p.round(-20.0, 0.0, w + 20.0, h + 40.0, 8.0, Fill::One(0xFFFF_FFFF))); g.view().keep_within(&mask); } self.base.view().put(&g, 0, 0);
        let all = cells(p); let at = places(w, all.len()); let ink = if self.light { 0xC418_1E26 } else { 0xDCFF_FFFF }; let sign = |d: Does| match d { Does::Min => "M0,5.5 H10", Does::Max if self.zoomed => "M2,2.5 H6 A1.5,1.5 0 0 1 7.5,4 V8 A1.5,1.5 0 0 1 6,9.5 H2 A1.5,1.5 0 0 1 0.5,8 V4 A1.5,1.5 0 0 1 2,2.5 Z M2.8,0.5 H7.5 A2,2 0 0 1 9.5,2.5 V7.2", Does::Max => "M2,0.5 H8 A1.5,1.5 0 0 1 9.5,2 V8 A1.5,1.5 0 0 1 8,9.5 H2 A1.5,1.5 0 0 1 0.5,8 V2 A1.5,1.5 0 0 1 2,0.5 Z", Does::Close => "M0.5,0.5 L9.5,9.5 M9.5,0.5 L0.5,9.5" };
        let draw = |which: &dyn Fn(Does) -> bool, c: u32| s.draw(p.w, p.h, k, |p| for (d, a) in all.iter().zip(&at) { if which(*d) { p.path(sign(*d), ((a.2 - 5.0) * k).round() / k, ((tall / 2.0 - 5.0) * k).round() / k, 1.0, 1.0, [0.0; 4], Fill::One(c)); } }); self.signs = draw(&|_| true, ink); self.cross = draw(&|d| d == Does::Close, 0xFF10_151F); let _ = look; self.lit = vec![0.0; all.len()]; self.stale = true;
    }
    fn tall(&self) -> f32 { self.place.map_or(24.0, |p| (p.h as f32 / self.k - 4.0).clamp(24.0, 37.0)) }
    fn paint(&mut self, look: &Look) {
        let Some(p) = self.place else { return }; let k = self.k; let tall = self.tall(); let at = places(p.w as f32 / k, self.lit.len()); let n = at.len(); let inner = (p.w as f32 / k - 2.0 * FLARE - 8.0) / n as f32; let (w, h) = ((inner - 4.0).min(30.0), (tall - 6.0).min(22.0)); let mut v = self.sheet.view(); if v.px.len() != self.base.px.len() { return; } v.px.copy_from_slice(&self.base.px);
        for (i, a) in at.iter().enumerate() { let l = self.lit[i] * if self.pressed == Some(i) { 0.7 } else { 1.0 }; if l > 0.0 { let c = if i + 1 == n { look.deep } else if self.light { 0x1C14_2846 } else { 0x30FF_FFFF }; v.round(Round { x: ((a.2 - w / 2.0) * k).round(), y: ((tall - h) / 2.0 * k).round(), w: w * k, h: h * k, r: 8.0 * k }, c, l); } }
        let close = self.lit.last().copied().unwrap_or(0.0); let from = (at[n - 1].0 * k) as i32; let put = |v: &mut View, p: &Pix, a: i32, b: i32, o: f32| v.put_cut(p, 0, 0, o, [a, 0, b, i32::MAX]); put(&mut v, &self.signs, 0, from, 1.0); put(&mut v, &self.signs, from, i32::MAX, 1.0 - close); put(&mut v, &self.cross, from, i32::MAX, close); self.sheet.show(self.shown, None);
    }
    fn moves(&self) -> bool { self.here && (self.stale || self.shown < 1.0 || self.lit.iter().enumerate().any(|(i, l)| *l != if self.over == Some(i) { 1.0 } else { 0.0 })) }
    fn frame(&mut self, ms: f32, look: &Look) { if !self.moves() { return; } self.stale = false; self.shown = (self.shown + ms / (150.0 * look.time)).min(1.0); for (i, l) in self.lit.iter_mut().enumerate() { let on = self.over == Some(i); *l = if on { (*l + ms / (130.0 * look.time)).min(1.0) } else { (*l - ms / (130.0 * look.time)).max(0.0) }; } self.paint(look); }
    fn at(&self, x: i32) -> Option<usize> { let p = self.place?; places(p.w as f32 / self.k, self.lit.len()).iter().position(|a| { let x = x as f32 / self.k; x >= a.0 && x < a.1 }) }
}

// ---- in step with the windows ----

#[derive(Default)] pub struct Keys { pub on: bool, all: HashMap<isize, One>, hooks: Vec<HWINEVENTHOOK>, soon: Option<Instant> }
thread_local! { static OURS: RefCell<HashSet<isize>> = RefCell::default(); }
/// Only what is about a window as a whole, and one we know, or one that has just come.
unsafe extern "system" fn heard(_: HWINEVENTHOOK, e: u32, h: HWND, what: i32, child: i32, _: u32, _: u32) { if what != 0 || child != 0 { return; } let h = h.0 as isize; if OURS.with(|o| o.borrow().contains(&h)) || matches!(e, EVENT_SYSTEM_FOREGROUND | EVENT_OBJECT_SHOW | EVENT_OBJECT_UNCLOAKED | EVENT_SYSTEM_MINIMIZEEND) { win::tell(Event::Frame(h, e)); } }
fn in_sight(h: HWND) -> bool { unsafe { let mut c = 0u32; IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && !(DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut _ as *mut _, 4).is_ok() && c != 0) } }

/// Directly above its window, and below everything that lies above that.
fn order(mine: HWND, h: HWND) { unsafe {
    let top = |w: HWND| GetWindowLongPtrW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0; let before = |w: HWND| GetWindow(w, GW_HWNDPREV).unwrap_or_default(); let put = |after: HWND| { let _ = SetWindowPos(mine, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); };
    let mut over = before(h); while !over.is_invalid() && over != mine && !IsWindowVisible(over).as_bool() { over = before(over); } if over == mine { return; }
    if top(h) { put(if over.is_invalid() || !top(over) { HWND_TOPMOST } else { over }); } else if !over.is_invalid() && !top(over) { put(over); } else { put(HWND_TOPMOST); put(HWND_NOTOPMOST); } // to the front of the ordinary windows
} }

impl Keys {
    pub fn next(&self) -> Option<Instant> { self.all.values().filter_map(|o| o.changed).map(|c| c + Duration::from_millis(130)).chain(self.soon).min() }
    pub fn busy(&self) -> bool { self.all.values().any(|o| o.moves()) }
    pub fn owns(&self, w: HWND) -> Option<isize> { self.all.iter().find(|o| o.1.sheet.window == w).map(|o| *o.0) }
    /// Whether windows say where their buttons are. None as long as that is not known.
    pub fn knows(&self, windows: &[isize]) -> Option<bool> { let all: Vec<&One> = windows.iter().filter_map(|w| self.all.get(w)).filter(|o| o.place.is_some() || o.tries >= ENOUGH).collect(); if all.is_empty() { None } else { Some(all.iter().any(|o| o.place.is_some())) } }
    /// For screen readers: the window of the drop, and each button with its name and place.
    pub fn named(&self) -> Vec<(HWND, Vec<(String, RECT)>)> { self.all.values().filter(|o| o.here).filter_map(|o| { let p = o.place?; Some((o.sheet.window, cells(p).into_iter().zip(places(p.w as f32 / o.k, o.lit.len())).map(|(d, a)| (match d { Does::Min => "Minimise", Does::Max if o.zoomed => "Restore", Does::Max => "Maximise", Does::Close => "Close" }.into(), RECT { left: o.sheet.x + (a.0 * o.k) as i32, right: o.sheet.x + (a.1 * o.k) as i32, top: o.sheet.y, bottom: o.sheet.y + p.h })).collect())) }).collect() }
    pub fn report(&self) -> serde_json::Value { serde_json::json!({ "on": self.on, "all": self.all.iter().map(|(h, o)| serde_json::json!({ "window": h, "here": o.here, "own": o.sheet.window.0 as isize, "place": o.place.map(|p| [p.w, p.h]), "min": o.place.is_some_and(|p| p.min), "max": o.place.is_some_and(|p| p.max), "zoomed": o.zoomed, "tries": o.tries, "at": [o.sheet.x, o.sheet.y], "middles": o.place.map(|p| places(p.w as f32 / o.k, o.lit.len()).iter().map(|a| o.sheet.x + (a.2 * o.k) as i32).collect::<Vec<_>>()) })).collect::<Vec<_>>() }) }
}

impl App {
    /// Begins or ends, as the switch says.
    pub fn keys_on(&mut self) {
        let on = self.settings.is("WindowKeys"); if on == self.keys.on { return; } if !on { for h in &self.keys.hooks { unsafe { let _ = UnhookWinEvent(*h); } } self.keys = Keys::default(); OURS.with(|o| o.borrow_mut().clear()); return; } self.keys.on = true;
        for (from, to) in [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND), (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND), (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE), (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED)] { self.keys.hooks.push(unsafe { SetWinEventHook(from, to, None, Some(heard), 0, 0, WINEVENT_OUTOFCONTEXT) }); } self.keys_sync();
    }
    pub fn keys_allow(&mut self, key: &str, on: bool) { let mut not = self.settings.list("KeysNot").unwrap_or_default(); not.retain(|k| !k.eq_ignore_ascii_case(key)); if !on { not.push(key.into()); } self.settings.set("KeysNot", not.into()); self.keys_sync(); }
    fn keys_later(&mut self) { if self.keys.soon.is_none() { self.keys.soon = Some(Instant::now() + Duration::from_millis(140)); } }
    pub fn keys_heard(&mut self, h: isize, e: u32) {
        if !self.keys.on { return; } let Some(o) = self.keys.all.get_mut(&h) else { self.keys_later(); return };
        match e {
            EVENT_SYSTEM_MOVESIZESTART => { o.moving = true; o.hide(); } EVENT_SYSTEM_MOVESIZEEND => { o.moving = false; o.hide(); o.changed = Some(Instant::now()); } EVENT_SYSTEM_MINIMIZESTART | EVENT_OBJECT_DESTROY | EVENT_OBJECT_HIDE | EVENT_OBJECT_CLOAKED => { o.hide(); self.keys_later(); }
            EVENT_SYSTEM_FOREGROUND => { if o.here { order(o.sheet.window, hwnd(h)); } self.keys_look(h, true); self.keys_colour(h); self.keys_later(); } EVENT_OBJECT_LOCATIONCHANGE if o.moving || seen(hwnd(h)) == o.seen => {} _ => { o.hide(); let grows = unsafe { IsZoomed(hwnd(h)) }.as_bool() != o.zoomed; o.changed = Some(Instant::now() + Duration::from_millis(if grows { 170 } else { 0 })); } // until Windows has finished enlarging it, something else shows in its place
        }
    }
    /// A title bar glides to another colour as its window comes to the front, so it is looked at once more.
    fn keys_colour(&mut self, h: isize) { self.after(380, move |a| a.keys_look(h, true)); }
    /// Once a window has come to rest, its buttons are put in place.
    pub fn keys_due(&mut self) {
        let now = Instant::now(); if self.keys.soon.is_some_and(|s| s <= now) { self.keys.soon = None; self.keys_sync(); } let due: Vec<isize> = self.keys.all.iter().filter(|o| o.1.changed.is_some_and(|c| c + Duration::from_millis(130) <= now)).map(|o| *o.0).collect(); for h in due { if let Some(o) = self.keys.all.get_mut(&h) { o.changed = None; } self.keys_look(h, false); }
    }
    pub fn keys_tick(&mut self) { if !self.keys.on { return; } self.keys_sync(); let f = unsafe { GetForegroundWindow() }.0 as isize; if self.keys.all.contains_key(&f) { self.keys_look(f, true); } }
    /// One for each window that is in the dock and in sight.
    fn keys_sync(&mut self) {
        if !self.keys.on { return; } let not = self.settings.list("KeysNot").unwrap_or_default(); let want: HashSet<isize> = self.apps.all.iter().filter(|a| !not.iter().any(|n| n.eq_ignore_ascii_case(&a.key))).flat_map(|a| a.windows.iter().copied()).collect(); self.keys.all.retain(|h, _| want.contains(h)); let mut look = vec![];
        for h in want { let w = hwnd(h); let there = in_sight(w); match self.keys.all.get_mut(&h) {
            None => if there { let Ok(sheet) = Sheet::among("clearbar window buttons") else { continue }; let mut pid = 0; let hook = unsafe { let t = GetWindowThreadProcessId(w, Some(&mut pid)); SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(heard), pid, t, WINEVENT_OUTOFCONTEXT) };
                self.keys.all.insert(h, One { sheet, place: None, seen: RECT::default(), zoomed: false, k: 1.0, colours: vec![], tries: 0, asked: false, moving: false, busy: false, again: false, changed: None, hook, here: false, shown: 0.0, stale: false, dressed: None, base: Pix::default(), signs: Pix::default(), cross: Pix::default(), light: false, lit: vec![], over: None, pressed: None }); look.push(h); },
            Some(o) if !there => o.hide(), Some(o) => if !o.moving && o.changed.is_none() { if !o.here || seen(w) != o.seen { look.push(h); } else { order(o.sheet.window, w); } }
        } } OURS.with(|o| *o.borrow_mut() = self.keys.all.keys().copied().collect()); for h in look { self.keys_look(h, false); }
    }
    /// Finds out where the buttons are and which colour lies behind them, and then lays ours over them.
    fn keys_look(&mut self, h: isize, colour_only: bool) {
        let w = hwnd(h); let Some(o) = self.keys.all.get_mut(&h) else { return }; if o.busy { o.again |= !colour_only; return; } if o.moving || !in_sight(w) { return; } let s = seen(w); let zoomed = unsafe { IsZoomed(w) }.as_bool(); if o.asked && o.here && zoomed != o.zoomed { o.hide(); o.changed = Some(Instant::now() + Duration::from_millis(170)); return; } let k = unsafe { GetDpiForWindow(w) } as f32 / 96.0; if k <= 0.0 { return; }
        let size = |r: &RECT| (r.right - r.left, r.bottom - r.top); let alike = o.asked && (zoomed, k) == (o.zoomed, o.k) && size(&s) == size(&o.seen); if !alike { o.tries = 0; } let same = alike && (o.place.is_some() || o.tries >= ENOUGH); if (colour_only || o.tries >= ENOUGH) && (!same || o.place.is_none()) { return; } // a new window may not have built its title yet
        o.busy = true; let known = o.place; self.worker.later(move || { let w = hwnd(h); if colour_only { std::thread::sleep(Duration::from_millis(60)); } let place = if same { known } else { find(w, k) }; let c = place.and_then(|p| colours(p, w, &s, k)); move |a: &mut App| a.keys_found(h, (s, zoomed, k), place, c, colour_only) });
    }
    fn keys_found(&mut self, h: isize, (s, zoomed, k): (RECT, bool, f32), place: Option<Place>, c: Option<Vec<u32>>, colour_only: bool) {
        let w = hwnd(h); let Some(o) = self.keys.all.get_mut(&h) else { return }; o.busy = false; if std::mem::take(&mut o.again) { o.changed = Some(Instant::now()); } if o.moving || !in_sight(w) || seen(w) != s { if !colour_only && !o.moving { o.changed = Some(Instant::now()); } return; }
        (o.asked, o.place, o.zoomed, o.k, o.seen) = (true, place, zoomed, k, s); if place.is_none() { o.tries += 1; } if let Some(c) = c { o.colours = c; } let Some(p) = place.filter(|p| o.colours.len() == p.h as usize) else { o.hide(); return };
        o.dress(p, &self.settings.look, &self.studio); (o.sheet.x, o.sheet.y) = (s.right - p.w, s.top); if !o.here { o.here = true; o.shown = if self.settings.look.still { 1.0 } else { 0.05 }; } o.stale = false; o.paint(&self.settings.look); order(o.sheet.window, w); if !colour_only { self.keys_colour(h); }
    }
    pub fn keys_frame(&mut self, ms: f32) { let look = &self.settings.look; for o in self.keys.all.values_mut() { o.frame(ms, look); } }

    // ---- the pointer ----

    pub fn keys_event(&mut self, h: isize, e: &Event) {
        let Some(o) = self.keys.all.get_mut(&h) else { return }; match *e {
            Event::Move(_, x, _) => { win::cursor(win::Cursor::Arrow); if o.over.is_none() { o.sheet.watch(); } o.over = o.at(x); } Event::Leave(_) => { o.over = None; o.pressed = None; o.stale = true; } Event::Down(_, Button::Left, x, _) => { o.pressed = o.at(x); o.stale = true; }
            Event::Up(_, b, x, _) => { let (was, now) = (o.pressed.take(), o.at(x)); o.stale = true; let Some(i) = now else { return }; let does = o.place.and_then(|p| cells(p).get(i).copied()); if b == Button::Left && was == now { self.keys_press(h, i); } else if b == Button::Right && does == Some(Does::Max) { unsafe { let _ = SetForegroundWindow(hwnd(h)); } self.after(30, |_| keys(&[0x5B, b'Z' as u16])); } } _ => {}
        }
    }
    /// Windows drops the usual message for these if the menu of the window has not been brought up to date, so maximising goes the direct way.
    /// Minimising asks first, because some programs go to the tray instead.
    pub fn keys_press(&mut self, h: isize, i: usize) { let Some(o) = self.keys.all.get(&h) else { return }; let w = hwnd(h); let Some(d) = o.place.and_then(|p| cells(p).get(i).copied()) else { return }; unsafe { match d {
        Does::Max => { let _ = ShowWindowAsync(w, if o.zoomed { SW_RESTORE } else { SW_MAXIMIZE }); } Does::Close => { let _ = PostMessageW(Some(w), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0)); }
        Does::Min => { let _ = PostMessageW(Some(w), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0)); self.after(150, move |_| if IsWindowVisible(hwnd(h)).as_bool() && !IsIconic(hwnd(h)).as_bool() { let _ = ShowWindowAsync(hwnd(h), SW_MINIMIZE); }); }
    } } }
    /// The screens changed: every place may be another one.
    pub fn keys_again(&mut self) { for o in self.keys.all.values_mut() { o.hide(); o.changed = Some(Instant::now()); } }
}

#[cfg(test)] mod tests {
    use super::*;
    /// A title bar 46 high, with three buttons of 46 each at its right end.
    fn bar(x: i32, y: i32) -> Option<i32> { Some(if !(0..46).contains(&y) { CLIENT } else { match x { 954..1000 => CLOSE, 908..954 => MAX, 862..908 => MIN, _ => 2 } }) }
    #[test] fn buttons_that_are_higher_than_windows_says() { let to = |end: i32| move |y: i32| Some(if y < end { CLOSE } else { CLIENT }); assert_eq!(lower(to(40), 24, 64), 40); assert_eq!(lower(to(23), 24, 64), 24); assert_eq!(lower(to(24), 24, 64), 24); assert_eq!(lower(to(500), 24, 64), 24); assert_eq!(lower(|_| None, 24, 64), 24); }
    #[test] fn the_buttons_of_a_window_are_measured() { let f = RECT { left: 0, top: 0, right: 1000, bottom: 700 }; let p = measured(bar, &f, 978, 16, 1.0).unwrap(); assert!((p.w - 138).abs() < 4 && (p.h - 46).abs() < 4 && p.min && p.max, "{p:?}"); let only = |x, y| bar(x, y).map(|n| if n == CLOSE { n } else { 2 }); let p = measured(only, &f, 978, 16, 1.0).unwrap(); assert!(!p.min && !p.max && (p.w - 46).abs() < 4); assert_eq!(measured(|_, _| None, &f, 978, 16, 1.0), None); assert_eq!(measured(|_, _| Some(CLOSE), &f, 978, 16, 1.0), None); }
    #[test] fn the_places_fill_the_drop() { for n in 1..4 { let a = places(138.0, n); assert_eq!((a[0].0, a[n - 1].1), (0.0, 138.0)); assert!(a.windows(2).all(|w| w[0].1 == w[1].0) && a.iter().all(|p| p.2 > p.0 && p.2 < p.1)); } }
    #[test] fn letters_in_the_column_are_left_out() { let mut c = vec![0x20_2020; 30]; c[0] = 0xFF_FFFF; c[12] = 0xEE_EEEE; c[13] = 0x22_2222; let p = plain(&c, 1.0); assert_eq!((p[0], p[12], p[13]), (0xFF20_2020, 0xFF20_2020, 0xFF22_2222)); }
    #[test] #[ignore] fn pictures_of_the_buttons() {
        crate::win::register().ok(); let s = Studio::new().unwrap(); let look = crate::theme::Settings::load(std::env::temp_dir().join("clearbar-none")).look;
        for (name, ground, zoomed) in [("keys-dark.bmp", 0xFF20_2428u32, false), ("keys-light.bmp", 0xFFF3_F3F3, true)] { let p = Place { w: 207, h: 69, min: true, max: true }; let mut o = One { sheet: Sheet::among("t").unwrap(), place: Some(p), seen: RECT::default(), zoomed, k: 1.5, colours: vec![ground; 69], tries: 0, asked: true, moving: false, busy: false, again: false, changed: None, hook: HWINEVENTHOOK::default(), here: true, shown: 1.0, stale: false, dressed: None, base: Pix::default(), signs: Pix::default(), cross: Pix::default(), light: false, lit: vec![], over: None, pressed: None }; o.sheet.x = -20000; o.dress(p, &look, &s); o.lit = vec![0.0, 1.0, 1.0]; o.paint(&look); o.sheet.save(name); }
    }
    #[test] #[ignore] fn pictures_of_the_buttons_for_the_readme() {
        use crate::scene; let s = scene::begin(); let l = scene::look(); let k = scene::K; let mut under = Pix::new(1920, 1080); let mut all = vec![]; for (i, (light, ground)) in [(true, 0xFFF3_F3F6u32), (false, 0xFF1B_1E28)].into_iter().enumerate() {
            let (x, y) = (300 + 690 * i as i32, 420); under.view().put(&scene::window(&s, 440.0, 220.0, k, "Notes", light), x, y); let p = Place { w: 207, h: 60, min: true, max: true }; let mut o = One { sheet: Sheet::among("t").unwrap(), place: Some(p), seen: RECT::default(), zoomed: false, k, colours: vec![ground; 60], tries: 0, asked: true, moving: false, busy: false, again: false, changed: None, hook: HWINEVENTHOOK::default(), here: true, shown: 1.0, stale: false, dressed: None, base: Pix::default(), signs: Pix::default(), cross: Pix::default(), light: false, lit: vec![], over: None, pressed: None };
            o.dress(p, &l, &s); o.lit = vec![0.0, if i == 0 { 0.0 } else { 1.0 }, 0.0]; (o.sheet.x, o.sheet.y) = (scene::LEFT + x + 660 - 207, y); o.paint(&l); all.push(o);
        } let mut sheets: Vec<&mut Sheet> = all.iter_mut().map(|o| &mut o.sheet).collect(); scene::photo("window-buttons", RECT { left: scene::LEFT + 270, top: 390, right: scene::LEFT + 1680, bottom: 780 }, Some(&under), &mut sheets);
    }
}
