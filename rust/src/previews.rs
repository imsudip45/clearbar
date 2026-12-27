//! The open windows of a program, live, above its icon. They open when the pointer rests on the icon and never take the keyboard.
//! Windows itself draws the pictures, each into a small window of ours that lies on the glass and moves with it.

use crate::{apps::{self, hwnd}, dock::Kind, panel::{Area, Hit, Layer, Panel, Place}, studio::{Fill, Studio, Style, QUIET, TILE}, win::{self, Button, Cursor}, App};
use std::{rc::Rc, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, Graphics::Dwm::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*}};

const MOST: usize = 6; const TALL: f32 = 146.0; const WIDEST: f32 = 280.0; const LEAST: f32 = 130.0; const PAD: f32 = 7.0; const SIDE: f32 = 9.0; const HEAD: f32 = 42.0; const FOOT: f32 = 10.0; const REST: f32 = 76.0; const INK: u32 = 0xFFFF_FFFF;
const FIRST: u64 = 320; const NEXT: u64 = 40; const RISING: u64 = 130; const LOOK: u64 = 70; const GRACE: u128 = 200; // milliseconds

/// A live picture of another window.
struct Live { window: HWND, id: isize, of: isize, put: Option<(RECT, u8)> }
impl Live {
    /// Nothing for a minimised window, as Windows has no picture of it.
    fn new(of: isize) -> Option<Live> { unsafe {
        if IsIconic(hwnd(of)).as_bool() { return None; } // a "Static" window lets the pointer through to the glass below
        let window = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("Static"), w!(""), WS_POPUP, 0, 0, 1, 1, None, None, Some(GetModuleHandleW(None).ok()?.into()), None).ok()?; let mut l = Live { window, id: 0, of, put: None };
        let (round, none) = (DWMWCP_ROUND.0, 0xFFFF_FFFEu32); let _ = DwmSetWindowAttribute(window, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const _, 4); let _ = DwmSetWindowAttribute(window, DWMWA_BORDER_COLOR, &none as *const _ as *const _, 4);
        l.id = DwmRegisterThumbnail(window, hwnd(of)).ok()?; l.size().map(|_| l)
    } }
    fn size(&self) -> Option<(i32, i32)> { unsafe { DwmQueryThumbnailSourceSize(self.id) }.ok().filter(|s| s.cx > 0 && s.cy > 0).map(|s| (s.cx, s.cy)) }
    fn place(&mut self, r: RECT, light: u8) { if self.put == Some((r, light)) { return; } let first = self.put.is_none(); self.put = Some((r, light)); let (w, h) = (r.right - r.left, r.bottom - r.top); unsafe {
        let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY | DWM_TNP_VISIBLE, rcDestination: RECT { left: 0, top: 0, right: w, bottom: h }, opacity: light, fVisible: true.into(), ..Default::default() }; let _ = DwmUpdateThumbnailProperties(self.id, &p);
        let _ = SetWindowPos(self.window, Some(HWND_TOPMOST), r.left, r.top, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW | if first { SET_WINDOW_POS_FLAGS(0) } else { SWP_NOZORDER });
    } }
}
impl Drop for Live { fn drop(&mut self) { unsafe { if self.id != 0 { let _ = DwmUnregisterThumbnail(self.id); } let _ = DestroyWindow(self.window); } } }

/// One window: its title, and how large its picture is, in units of 1/96 inch. Without a picture it is minimised.
struct Card { window: isize, title: String, size: Option<(f32, f32)> }
struct Open { panel: Panel, bar: usize, key: Rc<str>, cards: Vec<Card>, plan: Plan, lives: Vec<Live>, all: Vec<isize>, sizes: Vec<Option<(i32, i32)>> }
impl Open {
    fn lay(&mut self) { let (k, light) = (self.panel.k, (self.panel.light() * 255.0) as u8); let (x, y) = self.panel.corner(); for l in &mut self.lives { let Some(i) = self.cards.iter().position(|c| c.window == l.of) else { continue }; let a = self.plan.picture(i); let p = |o: i32, v: f32| o + (v * k).round() as i32; l.place(RECT { left: p(x, a.x), top: p(y, a.y), right: p(x, a.x + a.w), bottom: p(y, a.y + a.h) }, light); } }
}
#[derive(Default)] pub struct Previews { open: Option<Open>, leaving: Vec<Open>, over: Option<(usize, Kind)>, wait: Option<Instant>, look: Option<Instant>, left: Option<Instant>, y: i32 }

/// Where everything goes. On a narrow screen all pictures get smaller first, and then fewer show.
#[derive(Debug, PartialEq, Clone, Default)] struct Plan { cards: Vec<(f32, f32)>, pictures: Vec<(f32, f32)>, tall: f32, wide: f32, rest: usize }
impl Plan {
    fn new(sizes: &[Option<(f32, f32)>], all: usize, room: f32) -> Plan {
        let mut n = sizes.len().min(MOST); loop { for part in [1.0, 0.88, 0.76, 0.64] { let p = Plan::of(&sizes[..n], all - n, part); if p.wide <= room || n <= 1 && part < 0.7 { return p; } } n -= 1; }
    }
    fn of(sizes: &[Option<(f32, f32)>], rest: usize, part: f32) -> Plan {
        let tall = TALL * part; let (mut cards, mut pictures, mut x) = (vec![], vec![], PAD);
        for s in sizes { let p = match s { Some((w, h)) => { let f = (WIDEST * part / w).min(tall / h).min(1.0); (w * f, h * f) } None => (210.0 * part, tall) }; let w = p.0.max(LEAST) + 2.0 * SIDE; cards.push((x, w)); pictures.push(p); x += w; }
        if rest > 0 { x += REST; } Plan { cards, pictures, tall, wide: x + PAD, rest }
    }
    fn high(&self) -> f32 { 2.0 * PAD + HEAD + self.tall + FOOT }
    fn card(&self, i: usize) -> Area { Area::new(self.cards[i].0, PAD, self.cards[i].1, self.high() - 2.0 * PAD) }
    fn picture(&self, i: usize) -> Area { let ((x, wide), (w, h)) = (self.cards[i], self.pictures[i]); Area::new(x + (wide - w) / 2.0, PAD + HEAD + (self.tall - h) / 2.0, w, h) }
}

fn layers(s: &Studio, k: f32, icon: &str, cards: &[Card], plan: &Plan) -> Vec<Layer> {
    vec![Layer::new(s, k, Area::new(0.0, 0.0, plan.wide, plan.high()), false, |p, o| {
        for (i, c) in cards.iter().enumerate() {
            let a = plan.card(i); o.spot(Hit::Window(i), &c.title, a, 16.0, 0); let m = a.y + 21.0; o.image(icon, a.x + SIDE + 3.0, m - 9.0, 18.0); p.text(&c.title, a.x + SIDE + 29.0, m, &Style { most: a.w - 2.0 * SIDE - 29.0 - 32.0, ..Style::plain(13.0, INK) });
            let x = a.x + a.w - SIDE - 28.0; o.spot(Hit::Cross(i), &format!("Close {}", c.title), Area::new(x, m - 14.0, 28.0, 28.0), 14.0, 0); p.icon(0xE711, x + 14.0, m, 12.0, INK);
            let b = plan.picture(i); p.round(b.x, b.y, b.w, b.h, 8.0, Fill::One(TILE)); if c.size.is_none() { let y = b.y + b.h / 2.0; o.image(icon, b.x + b.w / 2.0 - 23.0, y - 36.0, 46.0); let st = Style::plain(12.0, QUIET); p.text("Minimised", b.x + (b.w - s.measure("Minimised", &st).0) / 2.0, y + 29.0, &st); }
        }
        if plan.rest > 0 { let x = plan.wide - PAD - REST; let t = format!("{} more", plan.rest); o.spot(Hit::More, &t, Area::new(x, PAD, REST, plan.high() - 2.0 * PAD), 16.0, 0); let st = Style::plain(13.0, INK); p.text(&t, x + (REST - s.measure(&t, &st).0) / 2.0, plan.high() / 2.0, &st); }
    })]
}
fn title(h: isize, name: &str) -> String { let t = apps::text(hwnd(h)); if t.trim().is_empty() { name.into() } else { t } }

impl Previews {
    pub fn next(&self) -> Option<Instant> { [self.wait, self.look].into_iter().flatten().min() }
    /// The screen it is on, while one is open.
    pub fn bar(&self) -> Option<usize> { self.open.as_ref().map(|o| o.bar) }
    pub fn busy(&self) -> bool { !self.leaving.is_empty() || self.open.as_ref().is_some_and(|o| o.panel.busy()) }
    pub fn owns(&self, w: HWND) -> bool { self.open.as_ref().is_some_and(|o| o.panel.sheet.window == w) }
    /// An icon has come.
    pub fn stale(&mut self) { if let Some(o) = &mut self.open { o.panel.stale = true; } }
    /// All of it, at once, as when the screens change.
    pub fn drop_all(&mut self) { *self = Previews::default(); }
}

impl App {
    /// The pointer is over something in a dock, or over nothing there. The first previews wait a moment, and the next ones follow at once.
    pub fn preview_over(&mut self, n: usize, kind: Option<Kind>, y: i32) {
        let p = &mut self.previews; let now = kind.map(|k| (n, k)); let rising = y < p.y - 1; if (y - p.y).abs() > 1 { p.y = y; } if p.over == now { if rising && p.open.is_some() && p.wait.is_some() { p.wait = Some(Instant::now() + Duration::from_millis(RISING)); } return; } // on its way up to the glass, across other icons
        p.over = now.clone(); p.wait = None; let Some((_, kind)) = now else { return }; if self.held.is_some() || self.menus.is_open() || self.shown.is_some() { return; }
        let runs = if let Kind::App(k) = &kind { self.apps.find(k).is_some_and(|a| a.running()) } else { false }; if !runs { self.preview_close(); return; }
        if let Some(b) = self.bars.get(n) { let k = b.screen.dpi as f32 / 96.0; for s in [18.0, 46.0] { self.icons.get(kind.key(), (s * k).round() as i32); } } self.fetch_small(); // they come while we wait
        let p = &mut self.previews; let same = p.open.as_ref().is_some_and(|o| o.bar == n && *o.key == *kind.key()); if !same { p.wait = Some(Instant::now() + Duration::from_millis(if p.open.is_none() { FIRST } else if rising { RISING } else { NEXT })); }
    }
    pub fn preview_left(&mut self) { self.previews.over = None; self.previews.wait = None; }
    /// Fades out. The icon the pointer is on does not open them again until the pointer has been elsewhere.
    pub fn preview_close(&mut self) {
        let p = &mut self.previews; (p.wait, p.look, p.left) = (None, None, None); if let Some(mut o) = p.open.take() { o.panel.goes = (0.0, 8.0); o.panel.close(); p.leaving.push(o); win::cursor(Cursor::Arrow); } self.preview_names();
    }
    /// The name above an icon is not needed while its windows show.
    fn preview_names(&mut self) { let at = self.previews.open.as_ref().map(|o| o.bar); for (n, b) in self.bars.iter_mut().enumerate() { let quiet = at == Some(n); if b.dock.nameless != quiet { b.dock.nameless = quiet; b.dock.busy = true; } } }

    fn preview_open(&mut self, n: usize, key: Rc<str>) {
        let Some((name, all)) = self.apps.find(&key).filter(|a| a.running()).map(|a| (a.name.clone(), a.windows.clone())) else { self.preview_close(); return }; let Some(b) = self.bars.get(n).filter(|b| !b.dock.covered) else { self.preview_close(); return };
        let mut old = self.previews.open.take(); let again = old.as_ref().is_some_and(|o| o.bar == n && o.key == key); let screen = b.screen.clone(); let dpi = screen.dpi as f32 / 96.0; let kind = Kind::App(key.clone());
        let mut had = if again { old.as_mut().map(|o| std::mem::take(&mut o.lives)).unwrap_or_default() } else { vec![] }; let mut lives: Vec<Option<Live>> = all.iter().take(MOST).map(|&h| match had.iter().position(|l| l.of == h && !unsafe { IsIconic(hwnd(h)) }.as_bool()) { Some(i) => { let mut l = had.remove(i); l.put = None; Some(l) } None => Live::new(h) }).collect();
        let sizes: Vec<Option<(i32, i32)>> = lives.iter().map(|l| l.as_ref().and_then(|l| l.size())).collect(); let units: Vec<Option<(f32, f32)>> = sizes.iter().map(|s| s.map(|(w, h)| (w as f32 / dpi, h as f32 / dpi))).collect();
        let room = crate::screens::wide(&screen.rect) as f32 / dpi - 16.0; let plan = Plan::new(&units, all.len(), room); lives.truncate(plan.cards.len()); let cards: Vec<Card> = all.iter().take(plan.cards.len()).zip(&units).map(|(&h, s)| Card { window: h, title: title(h, &name), size: *s }).collect();
        let (x, top) = b.dock.stands(&kind); let gap = (if self.settings.look.magnify { 28.0 } else { 14.0 } * dpi) as i32; let (w, h) = (plan.wide, plan.high());
        let Ok(mut p) = Panel::floating("clearbar previews", (w, h), h, 22.0, Place::Above(x, top - gap), &screen, &self.settings.look, Self::ground(&self.grounds, &b.screen), &self.studio) else { self.preview_close(); return };
        if again { p.at_once(); } else if let Some(o) = old.as_mut().filter(|o| o.bar == n) { let (a, b) = (o.panel.rect(), p.rect()); let right = a.left + a.right < b.left + b.right; p.comes = (if right { -26.0 } else { 26.0 }, 0.0); o.panel.goes = (if right { 26.0 } else { -26.0 }, 0.0); o.panel.times.1 = 110.0; } else { p.comes = (0.0, 12.0); }
        p.fill(layers(&self.studio, p.k, &key, &cards, &plan)); p.frame(0.0, &self.settings.look, &self.icons, 0.0, false); let mut open = Open { panel: p, bar: n, key, cards, plan, lives: lives.into_iter().flatten().collect(), all, sizes }; open.lay(); self.bars[n].dock.sheet.front(true); // its icons grow into the shadow of the glass, and have to stay in reach
        if let Some(mut o) = old { if !again { o.panel.close(); self.previews.leaving.push(o); } } let p = &mut self.previews; p.open = Some(open); p.left = None; p.look = Some(Instant::now() + Duration::from_millis(LOOK)); self.preview_names(); self.fetch_small();
    }

    pub fn previews_due(&mut self) {
        let now = Instant::now(); if self.previews.wait.is_some_and(|w| w <= now) { self.previews.wait = None; if let Some((n, Kind::App(k))) = self.previews.over.clone() { self.preview_open(n, k); } }
        if self.previews.look.is_some_and(|l| l <= now) { self.previews.look = Some(now + Duration::from_millis(LOOK)); self.preview_look(); }
    }
    /// Whether the pointer is still there, and whether the windows are as they were.
    fn preview_look(&mut self) {
        let Some(o) = &self.previews.open else { self.previews.look = None; return }; let (n, key) = (o.bar, o.key.clone()); let Some(b) = self.bars.get(n) else { self.previews.drop_all(); return }; if b.dock.covered { self.preview_close(); return; }
        let mut c = POINT::default(); if unsafe { GetCursorPos(&mut c) }.is_ok() { let (g, i) = (o.panel.rect(), b.dock.bounds(&Kind::App(key.clone()))); let half = (i.right - i.left) * 3 / 4; let x = (i.left + i.right) / 2; let on = |l, t, r, b| c.x >= l && c.x < r && c.y >= t && c.y < b;
            if on(g.left, g.top, g.right, g.bottom) || on(x - half, g.bottom, x + half, i.bottom + 12) || self.previews.wait.is_some() { self.previews.left = None; } else { let since = *self.previews.left.get_or_insert_with(Instant::now); if since.elapsed().as_millis() > GRACE { self.preview_close(); return; } } }
        let Some((name, all)) = self.apps.find(&key).filter(|a| a.running()).map(|a| (a.name.clone(), a.windows.clone())) else { self.preview_close(); return }; let Some(o) = &mut self.previews.open else { return };
        let other = all != o.all || o.cards.iter().zip(&o.sizes).any(|(c, s)| { let away = unsafe { IsIconic(hwnd(c.window)) }.as_bool(); if away || s.is_none() { away != s.is_none() } else { o.lives.iter().find(|l| l.of == c.window).and_then(|l| l.size()) != *s } }); if other { self.preview_open(n, key); return; }
        let mut new = false; for c in &mut o.cards { let t = title(c.window, &name); if t != c.title { c.title = t; new = true; } } if new { let l = layers(&self.studio, o.panel.k, &o.key, &o.cards, &o.plan); o.panel.fill(l); }
    }

    pub fn preview_move(&mut self, x: i32, y: i32) { if let Some(o) = &mut self.previews.open { let h = o.panel.point(x, y); win::cursor(if h.is_some() { Cursor::Hand } else { Cursor::Arrow }); } }
    pub fn preview_leave(&mut self) { if let Some(o) = &mut self.previews.open { o.panel.leave(); o.panel.pressed = None; } win::cursor(Cursor::Arrow); }
    pub fn preview_down(&mut self, b: Button, x: i32, y: i32) { if let Some(o) = &mut self.previews.open { let h = o.panel.point(x, y); o.panel.pressed = if b == Button::Right { None } else { h }; o.panel.stale = true; } }
    /// Left goes to a window or closes it, and the middle button always closes it.
    pub fn preview_up(&mut self, b: Button, x: i32, y: i32) {
        let Some(o) = &mut self.previews.open else { return }; let was = o.panel.pressed.take(); let h = o.panel.point(x, y); o.panel.stale = true; let (Some(h), n, key) = (h.filter(|_| h == was), o.bar, o.key.clone()) else { return }; let window = |i: usize| o.cards.get(i).map(|c| c.window);
        match (b, h) { (Button::Left, Hit::Window(i)) => if let Some(w) = window(i) { self.preview_close(); apps::show(w); }, (Button::Left, Hit::Cross(i)) | (Button::Middle, Hit::Window(i) | Hit::Cross(i)) => if let Some(w) = window(i) { apps::close(w); }, (Button::Left, Hit::More) => { let Some(a) = self.apps.find(&key) else { return }; let l = App::windows(a); self.above(n, &Kind::App(key), l); } _ => {} }
    }
    pub fn previews_frame(&mut self, ms: f32) {
        let (look, icons, p) = (&self.settings.look, &self.icons, &mut self.previews); let gone = !p.leaving.is_empty(); for o in p.leaving.iter_mut().chain(p.open.as_mut()) { if o.panel.busy() { o.panel.frame(ms, look, icons, 0.0, false); o.lay(); } }
        p.leaving.retain(|o| !o.panel.gone()); if gone && p.leaving.is_empty() && p.open.is_none() { icons.trim(); if self.shown.is_none() { self.studio.rest(); } }
    }
    pub fn previews_report(&self) -> serde_json::Value { let p = &self.previews; p.open.as_ref().map_or(serde_json::Value::Null, |o| { let mut r = o.panel.report(); r["bar"] = o.bar.into(); r["windows"] = o.all.clone().into(); r["rest"] = o.plan.rest.into(); r["pictures"] = o.lives.iter().filter_map(|l| l.put.map(|(r, a)| serde_json::json!([l.of, r.left, r.top, r.right, r.bottom, a]))).collect(); r }) }
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn pictures_keep_their_shape_and_never_grow() { let p = Plan::new(&[Some((1920.0, 1080.0)), Some((400.0, 1200.0)), Some((90.0, 60.0)), None], 4, 1900.0); for ((w, h), (sw, sh)) in p.pictures.iter().zip([(1920.0, 1080.0), (400.0, 1200.0), (90.0, 60.0)]) { assert!((w / h - sw / sh).abs() < 0.01 && *w <= sw && *w <= WIDEST + 0.01 && *h <= TALL + 0.01, "{w} {h}"); } assert_eq!(p.pictures[2], (90.0, 60.0)); assert_eq!((p.pictures.len(), p.rest, p.tall), (4, 0, TALL)); }
    #[test] fn nothing_lies_over_anything_else() { let p = Plan::new(&[Some((1920.0, 1080.0)), Some((300.0, 900.0)), None], 3, 1900.0); let mut x = PAD; for i in 0..3 { let (c, a) = (p.card(i), p.picture(i)); assert!((c.x - x).abs() < 0.01 && a.x >= c.x + SIDE - 0.01 && a.x + a.w <= c.x + c.w - SIDE + 0.01 && a.y >= PAD + HEAD - 0.01 && a.y + a.h <= c.y + c.h - FOOT + 0.01); x += c.w; } assert!((x + PAD - p.wide).abs() < 0.01); }
    #[test] fn a_narrow_screen_gets_smaller_pictures_and_then_fewer() { let all = [Some((1920.0, 1080.0)); 6]; let wide = Plan::new(&all, 6, 1904.0); assert_eq!((wide.cards.len(), wide.tall), (6, TALL)); let mid = Plan::new(&all, 6, 1520.0); assert!(mid.cards.len() == 6 && mid.tall < TALL && mid.wide <= 1520.0); let slim = Plan::new(&all, 6, 784.0); assert!(slim.wide <= 784.0 && slim.cards.len() + slim.rest == 6 && slim.rest > 0); assert_eq!(Plan::new(&all[..1], 1, 50.0).cards.len(), 1); }
    #[test] fn more_than_six_are_counted() { let p = Plan::new(&[Some((800.0, 600.0)); 6], 9, 1904.0); assert_eq!((p.cards.len(), p.rest), (6, 3)); }
    /// cargo test --release pictures -- --ignored
    #[test] #[ignore] fn pictures_of_the_previews() {
        let _ = win::register(); let s = Studio::new().unwrap(); let icons = crate::icons::Icons::default(); let card = |t: &str, size| Card { window: 0, title: t.into(), size }; for px in [18, 23, 46, 58] { icons.put("app".into(), px, Some(s.draw(px, px, px as f32 / 46.0, |p| p.round(3.0, 3.0, 40.0, 40.0, 9.0, Fill::Metal(0xFF6E_8BFF, 0xFF32_46B4))))); }
        for (k, dpi) in [("1", 96), ("125", 120)] { let screen = crate::screens::Screen { rect: RECT { left: -20000, top: 0, right: -18080, bottom: 1080 }, dpi, ..crate::screens::all().remove(0) }; let look = crate::theme::Settings::load(std::env::temp_dir().join("none such")).look;
            for (name, cards, more) in [("one", vec![card("Report", Some((1200.0, 800.0)))], 0), ("three", vec![card("A document with a very long name that goes on and on", Some((1920.0, 1040.0))), card("Notes", None), card("Tall", Some((400.0, 900.0)))], 0), ("many", (0..6).map(|i| card(&format!("Window {}", i + 1), Some((1920.0, 1040.0)))).collect(), 3)] {
                let sizes: Vec<_> = cards.iter().map(|c| c.size).collect(); let plan = Plan::new(&sizes, cards.len() + more, 1920.0 * 96.0 / dpi as f32 - 16.0); let mut p = Panel::floating("picture", (plan.wide, plan.high()), plan.high(), 22.0, Place::At(-19990, 40), &screen, &look, None, &s).unwrap(); p.fill(layers(&s, p.k, "app", &cards[..plan.cards.len()], &plan)); p.over = Some(Hit::Cross(0)); p.picture(&look, &icons, &format!("previews-{name}-{k}.bmp"));
            } }
    }
    #[test] #[ignore] fn pictures_of_the_previews_for_the_readme() {
        use crate::scene; let s = scene::begin(); let l = scene::look(); let icons = crate::icons::Icons::default(); let sizes = [("Trip plan", (1200.0, 800.0)), ("Notes", (900.0, 760.0)), ("Shopping", (1100.0, 800.0))]; let cards: Vec<Card> = sizes.iter().map(|c| Card { window: 0, title: c.0.into(), size: Some(c.1) }).collect(); let plan = Plan::new(&cards.iter().map(|c| c.size).collect::<Vec<_>>(), 3, 1200.0); let app = format!("{}\\System32\\notepad.exe", std::env::var("windir").unwrap());
        let mut p = scene::at("picture", (plan.wide, plan.high()), plan.high(), 22.0, 300, 600, &l, &s); p.fill(layers(&s, p.k, &app, &cards, &plan)); p.over = Some(Hit::Window(1)); scene::settle(&mut p, &l, &icons); let (c, k) = (p.corner(), p.k);
        for (i, (t, size)) in sizes.iter().enumerate() { let a = plan.picture(i); let w = scene::window(&s, size.0 / 2.0, size.1 / 2.0, a.w * k / (size.0 / 2.0), t, i != 1); let (x, y) = (c.0 - p.sheet.x + (a.x * k) as i32, c.1 - p.sheet.y + (a.y * k) as i32); p.sheet.view().put(&w, x, y); } scene::shoot(&mut p, "previews");
    }
}
