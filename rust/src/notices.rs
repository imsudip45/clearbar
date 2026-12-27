//! The notifications Windows keeps, by program. They are read by the interface Windows has for this, shown, and never stored or sent.
//! A click leads to what one is about, the cross takes it away.

use crate::{panel::{Area, Hit, Layer, Panel, Scroll}, panels::Which, status::ago, studio::{Fill, Studio, Style, BIG, QUIET, SMALL, TILE}, App};
use std::{sync::Mutex, collections::{HashMap, HashSet}, time::{Duration, Instant}};
use windows::{UI::Notifications::{Management::{UserNotificationListener, UserNotificationListenerAccessStatus}, NotificationKinds, UserNotification}, Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY}};

#[derive(Clone, PartialEq, Debug)] pub struct Notice { pub id: u32, pub app: String, pub app_id: String, pub title: String, pub body: String, pub when: u64 }
impl Notice { pub fn target(&self) -> Option<String> { if self.app_id.is_empty() { None } else { Some(format!("shell:AppsFolder\\{}", self.app_id)) } } }

fn listener() -> Option<UserNotificationListener> { let l = UserNotificationListener::Current().ok()?; let mut a = l.GetAccessStatus().ok()?; if a == UserNotificationListenerAccessStatus::Unspecified { a = l.RequestAccessAsync().ok()?.join().ok()?; } if a == UserNotificationListenerAccessStatus::Allowed { Some(l) } else { None } } // not asked yet: Windows asks, for the version from the Store
/// What was read last. Asking for the words of each one takes Windows far longer than telling which ones there are.
static READ: Mutex<Vec<Notice>> = Mutex::new(Vec::new());
/// Nothing when Windows does not let us read them. Takes a moment.
pub fn read() -> Option<Vec<Notice>> {
    let all = listener()?.GetNotificationsAsync(NotificationKinds::Toast).ok()?.join().ok()?; let old = READ.lock().map(|r| r.clone()).unwrap_or_default();
    let mut out: Vec<Notice> = all.into_iter().filter_map(|n| { let (id, when) = (n.Id().ok()?, n.CreationTime().ok()?.universal_time as u64); old.iter().find(|o| o.id == id && o.when == when).cloned().or_else(|| one(&n)) }).collect(); if let Ok(mut r) = READ.lock() { *r = out.clone(); }
    out.sort_by(|a, b| b.when.cmp(&a.when)); Some(out) }
/// One by one: the function for all of them fails outside of a package.
pub fn clear(ids: &[u32]) { if let Some(l) = listener() { for i in ids { let _ = l.RemoveNotification(*i); } } }
fn one(n: &UserNotification) -> Option<Notice> {
    let info = n.AppInfo().ok(); let app_id = info.as_ref().and_then(|i| i.AppUserModelId().ok()).map(|s| s.to_string_lossy()).unwrap_or_default(); let app = info.and_then(|i| i.DisplayInfo().ok()?.DisplayName().ok()).map(|s| s.to_string_lossy().trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Windows".into()); // its program may have been removed
    let mut lines: Vec<String> = n.Notification().ok().and_then(|n| n.Visual().ok()?.GetBinding(&"ToastGeneric".into()).ok()?.GetTextElements().ok()).map(|t| t.into_iter().take(6).filter_map(|t| Some(t.Text().ok()?.to_string_lossy().trim().to_string())).filter(|t| !t.is_empty()).collect()).unwrap_or_default();
    let title = if lines.is_empty() { app.clone() } else { lines.remove(0) }; Some(Notice { id: n.Id().ok()?, app, app_id, title, body: lines.join("\n"), when: n.CreationTime().ok()?.universal_time as u64 })
}

pub const WIDE: f32 = 380.0; pub const MOST: f32 = TOP + ROOM + 18.0; const TOP: f32 = 64.0; const ROOM: f32 = 530.0; const INK: u32 = 0xFFFF_FFFF; const WORDS: f32 = 289.0; const OUT: f32 = 220.0; const CLOSE: f32 = 230.0;

#[derive(Default)] pub struct Notices { now: Option<Vec<Notice>>, asked: bool, seen: HashSet<u32>, busy: bool, /// How long each has been on its way out, in milliseconds. Below nothing it still waits for its turn.
    going: HashMap<u32, f32>, all: bool, scroll: Scroll, words: HashMap<u32, Vec<String>>, next: Option<Instant> }
#[derive(PartialEq, Debug)] enum Block { Head(usize), Card(usize) }

fn ease(p: f32) -> f32 { 1.0 - (1.0 - p.clamp(0.0, 1.0)).powi(3) }
impl Notices {
    /// Whether there is something that has not been looked at.
    pub fn unread(&self) -> bool { self.now.iter().flatten().any(|n| !self.seen.contains(&n.id)) }
    fn see(&mut self) { if let Some(n) = &self.now { self.seen = n.iter().map(|n| n.id).collect(); } }
    /// The programs in the order of their latest, each with what it has to say.
    fn blocks(&self) -> Vec<Block> { let all = self.now.as_deref().unwrap_or(&[]); let mut out = Vec::new(); let mut done: Vec<&str> = Vec::new(); for (i, n) in all.iter().enumerate() { if done.contains(&n.app.as_str()) { continue; } done.push(&n.app); out.push(Block::Head(i)); out.extend(all.iter().enumerate().filter(|m| m.1.app == n.app).map(|m| Block::Card(m.0))); } out }
    /// How far something is on its way out. The name of a program goes with its last card.
    fn gone(&self, b: &Block) -> f32 { let all = self.now.as_deref().unwrap_or(&[]); match b { Block::Card(i) => self.going.get(&all[*i].id).copied().unwrap_or(f32::MIN), Block::Head(i) => all.iter().filter(|n| n.app == all[*i].app).map(|n| self.going.get(&n.id).copied().unwrap_or(f32::MIN)).fold(f32::MAX, f32::min) } }
    /// True while something moves.
    pub fn step(&mut self, ms: f32) -> (bool, bool) { let moved = self.scroll.step(ms); if self.going.is_empty() { return (moved, false); } for v in self.going.values_mut() { *v += ms; } let end = if self.all { OUT } else { OUT * 0.7 + CLOSE }; (true, self.going.values().all(|v| *v >= end)) }
    pub fn moves(&self) -> bool { !self.going.is_empty() || self.scroll.moves() }
    pub fn wheel(&mut self, by: f32) { self.scroll.wheel(by); }

    pub fn layers(&mut self, s: &Studio, look: &crate::theme::Look, lacks: &dyn Fn(&str) -> bool, p: &mut Panel) {
        let k = p.k; let mut out = Vec::new(); let all = self.now.clone().unwrap_or_default(); let some = !all.is_empty(); let (going, whole) = (!self.going.is_empty(), self.all); let fade = if going && whole { 1.0 - ease(self.going.values().fold(f32::MIN, |a, b| a.max(*b)) / OUT) } else { 1.0 }; let _ = look;
        out.push(Layer::new(s, k, Area::new(0.0, 0.0, WIDE - 130.0, TOP), false, |p, _| { p.text("Notifications", 22.0, 35.0, &Style { font: BIG, weight: 600, ..Style::plain(18.0, INK) }); }));
        if some { let st = Style::plain(13.0, INK); let w = s.measure("Clear all", &st).0 + 28.0; let x = WIDE - 18.0 - w; out.push(Layer::new(s, k, Area::new(x, 18.0, w, 34.0), false, |p, o| { o.spot(Hit::Clear, "Clear all", Area::new(x, 18.0, w, 34.0), 15.0, TILE); p.text("Clear all", x + 14.0, 35.0, &st); }).moved(0.0, 0.0, fade)); }
        if !some {
            let text = if self.now.is_none() && self.asked { "clearbar does not have permission to show notifications." } else { "No new notifications" }; let st = Style::plain(14.0, QUIET); let lines = s.lines(text, WIDE - 76.0, &st, 3); let h = 56.0 + 19.0 * lines.len() as f32; let allow = self.now.is_none() && self.asked;
            out.push(Layer::new(s, k, Area::new(0.0, TOP, WIDE, h + 40.0), true, |p, o| { for (i, l) in lines.iter().enumerate() { p.text(l, (WIDE - s.measure(l, &st).0) / 2.0, TOP + 35.0 + 19.0 * i as f32, &st); } if allow { let a = Area::new(18.0, TOP + h, WIDE - 36.0, 40.0); o.spot(Hit::Allow, "Open settings", a, 15.0, TILE); let st = Style::plain(14.0, INK); p.text("Open settings", (WIDE - s.measure("Open settings", &st).0) / 2.0, a.y + 20.0, &st); } }));
            p.grow(TOP + h + if allow { 58.0 } else { 0.0 }); p.fill(out); return;
        }
        let body = Style { font: SMALL, ..Style::plain(13.0, QUIET) }; self.words.retain(|id, _| all.iter().any(|n| n.id == *id)); for n in &all { self.words.entry(n.id).or_insert_with(|| s.lines(&n.body, WORDS, &body, 4)); }
        let blocks = self.blocks(); let tall = |b: &Block, first: bool| match b { Block::Head(_) => if first { 25.0 } else { 35.0 }, Block::Card(i) => { let n = self.words.get(&all[*i].id).map_or(0, |w| w.len()); 42.0 + if n > 0 { 3.0 + 18.0 * n as f32 } else { 0.0 } + 6.0 } };
        let part = |b: &Block| { let t = self.gone(b); if whole || t <= OUT * 0.7 { 1.0 } else { 1.0 - ease((t - OUT * 0.7) / CLOSE) } }; let heights: Vec<f32> = blocks.iter().enumerate().map(|(i, b)| tall(b, i == 0) * part(b)).collect(); let long: f32 = heights.iter().sum(); let room = long.min(ROOM); let over = p.over; let mut y = TOP; let mut scroll = self.scroll; scroll.fit(long, room);
        for (n, b) in blocks.iter().enumerate() {
            let h = tall(b, n == 0); let top = y - scroll.at; y += heights[n]; if top > TOP + room || top + h < TOP { continue; } let t = self.gone(b).max(0.0); let e = ease(t / OUT); let still = t <= 0.0;
            let layer = match b {
                Block::Head(i) => { let a = &all[*i]; let m = top + h - 16.0; Layer::new(s, k, Area::new(18.0, top, WIDE - 36.0, h), false, |p, o| { match a.target().filter(|t| !lacks(t)) { Some(t) => o.image(&t, 24.0, m - 9.0, 18.0), None => p.icon(0xEA8F, 33.0, m, 16.0, INK) } p.text(&a.app, 51.0, m, &Style { font: SMALL, weight: 600, most: WIDE - 90.0, ..Style::plain(12.0, QUIET) }); }) }
                Block::Card(i) => { let a = &all[*i]; let card = Area::new(18.0, top, WIDE - 36.0, h - 6.0); let lit = still && (over == Some(Hit::Notice(*i)) || over == Some(Hit::Cross(*i))); Layer::new(s, k, card, false, |p, o| {
                    if still { o.spot(Hit::Notice(*i), &a.title, card, 16.0, TILE); } else { p.round(card.x, card.y, card.w, card.h, 16.0, Fill::One(TILE)); } let (x, m) = (card.x + 14.0, card.y + 21.0); let when = ago(a.when); let st = Style { font: SMALL, ..Style::plain(12.0, QUIET) }; let w = s.measure(&when, &st).0; p.text(&when, x + WORDS - w, m, &st);
                    p.text(&a.title, x, m, &Style { weight: 600, most: WORDS - w - 10.0, ..Style::plain(14.0, INK) }); for (l, t) in self.words.get(&a.id).into_iter().flatten().enumerate() { p.text(t, x, card.y + 42.0 + 18.0 * l as f32, &Style { most: WORDS, ..body }); }
                    if still { let c = Area::new(card.x + card.w - 35.0, card.y + 8.0, 28.0, 28.0); o.spot(Hit::Cross(*i), &format!("Dismiss {}", a.title), c, 14.0, 0); if lit { p.icon(0xE711, c.x + 14.0, c.y + 14.0, 11.0, INK); } }
                }) }
            }; out.push(layer.moved(44.0 * e, 0.0, 1.0 - e).within(TOP, TOP + room));
        }
        if scroll.wheel_bar() && !going { out.push(Layer::new(s, k, Area::new(WIDE - 12.0, TOP, 8.0, room), false, |p, _| scroll.bar(p, WIDE - 10.0, TOP, room))); }
        self.scroll = scroll; if !(going && whole) { if going { p.tall(TOP + room + 18.0); } else { p.grow(TOP + room + 18.0); } } p.fill(out);
    }
}

impl App {
    pub fn notices_open(&self) -> bool { self.shown.as_ref().is_some_and(|s| s.which == Which::Notices) }
    pub fn notices_ready(&mut self) { self.notices.scroll = Scroll::default(); self.notices.see(); self.look_notices(); }
    pub fn next_notices(&self) -> Option<Instant> { self.notices.next }
    /// Looks every few seconds, but not while nobody is there.
    pub fn notices_due(&mut self) { if self.notices.next.is_none_or(|n| n <= Instant::now()) { self.notices.next = Some(Instant::now() + Duration::from_secs(5)); if !self.quiet || self.notices_open() { self.look_notices(); } } }
    pub fn look_notices(&mut self) { if self.notices.busy || !self.notices.going.is_empty() { return; } self.notices.busy = true; self.worker.later(|| { let n = read(); move |a: &mut App| a.new_notices(n) }); }
    fn new_notices(&mut self, next: Option<Vec<Notice>>) { let n = &mut self.notices; n.busy = false; if !n.going.is_empty() { return; } let same = n.asked && n.now == next; n.asked = true; n.now = next; let open = self.notices_open(); if open { self.notices.see(); } if !same { if open { self.redraw(); self.fetch_small(); } self.tell(); } } // what is being taken away would come back
    /// To what it is about, or at least to its program if that is still `there`. What was followed goes from the list.
    pub fn follow_notice(&mut self, n: Notice, there: bool, popup: isize) {
        unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); } // the program was asked for with this click, so it may come to the front
        self.worker.later(move || { let done = crate::click::go(&n, popup); if done || there { clear(&[n.id]); } move |a: &mut App| { if !done && there && let Some(t) = n.target() { a.worker.open(&t); } if done || there { if let Some(all) = &mut a.notices.now { all.retain(|o| o.id != n.id); } a.tell(); a.look_notices(); } } });
    }
    pub fn press_notice(&mut self, h: Hit) {
        let at = |a: &App, i: usize| a.notices.now.as_ref().and_then(|n| n.get(i)).cloned(); if !self.notices.going.is_empty() { return; }
        match h {
            Hit::Notice(i) => if let Some(n) = at(self, i) { let there = n.target().is_some_and(|t| !self.lacks(&t, 18.0)); self.dismiss(false); self.follow_notice(n, there, 0); }
            Hit::Cross(i) => if let Some(n) = at(self, i) { if self.notices.now.as_ref().is_some_and(|n| n.len() == 1) { self.press_notice(Hit::Clear); return; } self.notices.going.insert(n.id, 0.0); self.notices.all = false; self.worker.later(move || { clear(&[n.id]); |_: &mut App| {} }); self.redraw(); },
            Hit::Clear => { let ids: Vec<u32> = self.notices.now.iter().flatten().map(|n| n.id).collect(); if ids.is_empty() { return; } self.notices.all = true; let mut turn = 0; let blocks = self.notices.blocks(); for b in blocks { if let Block::Card(i) = b { let id = ids[i]; self.notices.going.insert(id, -45.0 * turn.min(9) as f32); turn += 1; } } self.worker.later(move || { clear(&ids); |_: &mut App| {} }); self.redraw(); }
            Hit::Allow => { self.dismiss(false); self.worker.open("ms-settings:privacy-notifications"); } _ => {}
        }
    }
    /// All that was on its way out has gone.
    pub fn notices_gone(&mut self) { let n = &mut self.notices; let going = std::mem::take(&mut n.going); if let Some(all) = &mut n.now { all.retain(|a| !going.contains_key(&a.id)); } let empty = n.now.as_ref().is_some_and(|a| a.is_empty()); self.redraw(); if empty { if let Some(s) = &mut self.shown { s.panel.turn(0.0); } } self.tell(); self.look_notices(); }
    pub fn lacks(&self, target: &str, size: f32) -> bool { let k = self.shown.as_ref().map_or(1.0, |s| s.panel.k); self.icons.lacks(target, (size * k).round() as i32) }
    /// How many, and nothing of what they say.
    pub fn notices_report(&self) -> serde_json::Value { serde_json::json!({ "count": self.notices.now.as_ref().map(|n| n.len()), "unread": self.notices.unread(), "asked": self.notices.asked }) }
}

#[cfg(test)] mod tests {
    use super::*;
    fn some() -> Notices { let n = |id, app: &str| Notice { id, app: app.into(), app_id: String::new(), title: "t".into(), body: String::new(), when: 100 - id as u64 }; Notices { now: Some(vec![n(1, "Mail"), n(2, "Calendar"), n(3, "Mail")]), ..Default::default() } }
    #[test] fn gathered_by_program() { assert_eq!(some().blocks(), [Block::Head(0), Block::Card(0), Block::Card(2), Block::Head(1), Block::Card(1)]); assert!(Notices::default().blocks().is_empty()); }
    #[test] fn a_name_goes_with_its_last_card() { let mut n = some(); n.going.insert(1, 50.0); assert_eq!(n.gone(&Block::Head(0)), f32::MIN); n.going.insert(3, 20.0); assert_eq!(n.gone(&Block::Head(0)), 20.0); assert_eq!(n.gone(&Block::Card(1)), f32::MIN); }
    #[test] #[ignore] fn pictures_of_notifications() {
        let _ = crate::win::register(); let s = Studio::new().unwrap(); let look = crate::theme::Settings::load(std::env::temp_dir().join("none such")).look; let icons = crate::icons::Icons::default(); let now = crate::status::now_filetime(); let min = 600_000_000u64;
        for (k, dpi) in [("1", 96), ("125", 120)] { let screen = crate::screens::Screen { rect: windows::Win32::Foundation::RECT { left: -20000, top: 0, right: -18080, bottom: 1080 }, dpi, ..crate::screens::all().remove(0) };
            let draw = |n: &mut Notices, name: &str| { let mut p = Panel::new("picture", (WIDE, 200.0), MOST, 26.0, crate::panel::Place::At(-19500, 40), &screen, &look, None, &s, false).unwrap(); n.layers(&s, &look, &|_| false, &mut p); p.over = Some(Hit::Notice(1)); n.layers(&s, &look, &|_| false, &mut p); p.picture(&look, &icons, &format!("{name}-{k}.bmp")); };
            let one = |id, app: &str, title: &str, body: &str, ago: u64| Notice { id, app: app.into(), app_id: String::new(), title: title.into(), body: body.into(), when: now - ago * min }; let long = "A long line of text, to see that it breaks into lines neatly and ends well. ".repeat(6);
            let mut n = Notices { asked: true, now: Some(vec![one(1, "Mail", "Sam Taylor", "Are we still on for lunch tomorrow?", 0), one(2, "Calendar", "Team meeting with a title that is far too long for one line", "In 15 minutes\nRoom 4", 5), one(3, "Mail", "Newsletter", &long, 130), one(4, "Windows", "Only a title", "", 3000)]), ..Default::default() }; draw(&mut n, "notices");
            if k == "1" { for (i, ms) in [80.0, 90.0, 90.0, 90.0].iter().enumerate() { if i == 0 { n.going.insert(3, 0.0); } n.step(*ms); draw(&mut n, &format!("away{i}")); } n.going = HashMap::from([(1, 0.0), (3, -45.0), (2, -90.0), (4, -135.0)]); n.all = true; for (i, ms) in [60.0, 60.0, 60.0, 100.0].iter().enumerate() { n.step(*ms); draw(&mut n, &format!("all{i}")); } n.going.clear(); n.all = false; }
            n.now = Some(vec![]); draw(&mut n, "notices-none"); n.now = None; draw(&mut n, "notices-blocked");
        }
    }
    #[test] #[ignore] fn how_long_reading_takes() { let cpu = || unsafe { use windows::Win32::{Foundation::*, System::Threading::*}; let mut t = [FILETIME::default(); 4]; let [a, b, c, d] = &mut t; let _ = GetProcessTimes(GetCurrentProcess(), a, b, c, d); (t[2].dwLowDateTime as u64 + t[3].dwLowDateTime as u64) as f64 / 1e4 }; for i in 0..4 { let (t, c) = (Instant::now(), cpu()); let n = read().map(|n| n.len()); println!("reading {i}: {n:?} in {:.0} ms, {:.0} ms of work", t.elapsed().as_secs_f64() * 1e3, cpu() - c); if i == 1 { READ.lock().unwrap().clear(); } } let (t, c) = (Instant::now(), cpu()); for _ in 0..20 { read(); } println!("20 more: {:.1} ms each, {:.1} ms of work each", t.elapsed().as_secs_f64() * 50.0, (cpu() - c) / 20.0); }
    #[test] fn unread_until_looked_at() { let mut n = some(); assert!(n.unread()); n.see(); assert!(!n.unread()); assert!(!Notices::default().unread()); }
    #[test] fn all_have_to_be_out() { let mut n = some(); n.all = true; n.going = HashMap::from([(1, 0.0), (2, -45.0)]); assert_eq!(n.step(230.0), (true, false)); assert_eq!(n.step(40.0), (true, true)); }
    #[test] #[ignore] fn pictures_of_notifications_for_the_readme() {
        use crate::scene; let s = scene::begin(); let l = scene::look(); let now = crate::status::now_filetime(); let one = |id, app: &str, title: &str, body: &str, ago: u64| Notice { id, app: app.into(), app_id: String::new(), title: title.into(), body: body.into(), when: now - ago * 600_000_000 };
        let mut n = Notices { asked: true, now: Some(vec![one(1, "Mail", "Sam Taylor", "Are we still on for lunch tomorrow?", 2), one(2, "Mail", "Library", "The book you reserved is ready to collect.", 48), one(3, "Calendar", "Team meeting", "In 15 minutes, Room 4", 5), one(4, "Photos", "New memories", "A year ago today: 12 pictures", 130)]), ..Default::default() };
        let mut p = scene::at("picture", (WIDE, 200.0), MOST, 26.0, 1290, 70, &l, &s); n.layers(&s, &l, &|_| false, &mut p); scene::panel(&mut p, &l, &Default::default(), "notifications");
    }
}
