//! The settings of clearbar, a page for each subject, and the themes.

use crate::{ornament::Ornament, parts, place::{self, From}, panel::{Area, Hit, Layer, Panel, Parts, Scroll}, panels::Which, pix::Pix, quick::{heading, quiet, toggle, HOVER, INK}, startup, status, studio::{Fill, Pen, Studio, Style, BIG, RULE, TILE}, theme::{in_season, Clock, Look, Pack, Settings}, App};
use std::{collections::HashMap, rc::Rc};

pub const WIDE: f32 = 790.0; pub const TALL: f32 = 592.0;
const LEFT: f32 = 210.0; const TOP: f32 = 64.0; const END: f32 = TALL - 16.0; const ROW: f32 = 554.0; const GAP: f32 = 6.0; const TAB: f32 = 47.0; const CARD: (f32, f32) = (282.0, 146.0); const PICTURE: (f32, f32) = (254.0, 74.0); const ROUND: f32 = 14.0;

#[derive(Clone, Copy, PartialEq, Debug, Default)] pub enum Page { #[default] Look, Dock, Keys, Clock, Themes, Parts, Tray, About }
const PAGES: [(Page, &str, u16); 8] = [(Page::Look, "Appearance", 0xE790), (Page::Dock, "Dock", 0xE90E), (Page::Keys, "Window buttons", 0xE737), (Page::Clock, "Clock", 0xE823), (Page::Themes, "Themes", 0xE771), (Page::Parts, "Components", 0xE710), (Page::Tray, "System tray", 0xE70E), (Page::About, "About", 0xE946)];
const HIGHLIGHTS: [&str; 5] = ["Platinum", "Ice", "Sapphire", "Sage", "Rose gold"];

/// What happens when something in a row is chosen, with its number. A switch gives 1 when it goes on.
type Then = Rc<dyn Fn(&mut App, usize)>;
#[derive(Clone, PartialEq, Debug)] enum Sign { None, Icon(u16), Start, Image(String) }
#[derive(Clone, PartialEq, Debug)] enum Right { Heading, Nothing, Switch(bool), Pick(Vec<String>, usize), Dots(Option<usize>), Button(&'static str) }
struct Row { sign: Sign, name: String, about: String, right: Right, then: Then }
/// A theme to choose. Its picture shows what it brings.
struct Card { id: String, name: String, about: String, used: bool, back: Pix, front: Pix, ornament: Option<Ornament>, picture: Rc<Pix> }

#[derive(Default)] pub struct Options { pub page: Page, rows: Vec<Row>, cards: Vec<Card>, mask: Pix, k: f32, scroll: Scroll, lit: HashMap<String, f32>, clock: Option<([String; 3], Clock)> }

/// What the rows are made of, apart from the settings.
struct Facts { screens: usize, starts: bool, still: bool, tray: Vec<(String, String, String, bool)>, /// The programs that are open: target, name, whether our buttons are wanted there, and whether they can be.
    apps: Vec<(String, String, bool, bool)>, update: (String, &'static str, bool), from: From }
/// What a screen reader is told about something that can be chosen.
pub enum State { Plain, Switch(bool), Choice(bool) }

fn row(sign: Sign, name: &str, about: &str, right: Right, then: impl Fn(&mut App, usize) + 'static) -> Row { Row { sign, name: name.into(), about: about.into(), right, then: Rc::new(then) } }
fn heads(name: &str) -> Row { row(Sign::None, name, "", Right::Heading, |_, _| {}) }
fn switch(icon: u16, name: &str, about: &str, on: bool, then: impl Fn(&mut App, bool) + 'static) -> Row { row(Sign::Icon(icon), name, about, Right::Switch(on), move |a, n| then(a, n == 1)) }
fn button(name: &str, about: &str, word: &'static str, then: impl Fn(&mut App) + 'static) -> Row { row(Sign::None, name, about, Right::Button(word), move |a, _| then(a)) }
/// One of a few. The words shown can be others than those kept. Without a value that is known, the one named counts.
fn pick(name: &str, about: &str, kept: &[&'static str], shown: Vec<String>, now: &str, or: usize, then: impl Fn(&mut App, &'static str) + 'static) -> Row { let at = kept.iter().position(|v| *v == now).unwrap_or(or); let kept = kept.to_vec(); row(Sign::None, name, about, Right::Pick(shown, at), move |a, n| if let Some(v) = kept.get(n) { then(a, v) }) }
fn words(all: &[&str]) -> Vec<String> { all.iter().map(|s| s.to_string()).collect() }

fn rows(page: Page, s: &Settings, f: &Facts) -> Vec<Row> {
    let now = |n: &str| s.value(n).as_str().unwrap_or("").to_string(); let own = |key: &'static str| move |a: &mut App, v: &'static str| a.set_look(key, v.into());
    match page {
        Page::Look => {
            let at = HIGHLIGHTS.iter().position(|h| *h == now("Highlight")).unwrap_or(0); let pack = s.look.pack.as_ref();
            vec![
                pick("Transparency", "How much of the background shows through", &["Clear", "Balanced", "Deep"], words(&["High", "Medium", "Low"]), &now("Glass"), 1, own("Glass")),
                row(Sign::None, "Accent colour", &pack.map_or("Used for active items and switches".into(), |p| format!("Set by the {} theme", p.name)), Right::Dots(if pack.is_none() { Some(at) } else { None }), |a, n| if let Some(h) = HIGHLIGHTS.get(n) { a.set_look("Highlight", (*h).into()) }),
                pick("Size", "Size of the menu bar and dock", &["Compact", "Regular", "Large"], words(&["Compact", "Regular", "Large"]), &now("Size"), 1, |a, v| { a.set_look("Size", v.into()); a.after(150, |a| a.options_place()); }),
                pick("Animation speed", if f.still { "Animations are turned off in Windows settings" } else { "How fast panels open and close" }, &["Quick", "Smooth", "Soft"], words(&["Fast", "Normal", "Slow"]), &now("Motion"), 1, own("Motion")),
            ]
        }
        Page::Dock => {
            let mut all = vec![switch(0xE75B, "Replace the Windows taskbar", "Hides the Windows taskbar while clearbar is running", s.is("ReplaceTaskbar"), |a, on| a.replace_taskbar(on)),
                switch(0xE74B, "Automatically hide the dock", "Move the pointer to the bottom edge to show it", s.is("AutoHide"), |a, on| a.auto_hide(on)), switch(0xE737, "Show over maximised windows", "When off, maximised windows end above the dock", s.is("Floats"), |a, on| a.float(on)),
                switch(0xE8A3, "Magnification", "Icons grow under the pointer", s.or("Magnify", true), |a, on| a.set_look("Magnify", on.into()))];
            if f.screens > 1 { all.push(switch(0xE7F4, "Show on all displays", "When off, the menu bar and dock are on the main display only", s.or("EveryScreen", true), |a, on| a.every_screen(on))); }
            all.push(heads("General")); all.push(row(Sign::Start, "Start with Windows", "Opens clearbar when you sign in", Right::Switch(f.starts), |a, n| { startup::switch(n == 1, &a.settings.folder); a.options_again(); }));
            all.push(switch(0xE765, "Open Start with the Windows key", "Works while clearbar replaces the Windows taskbar", s.or("StartKey", true), |a, on| { a.settings.set("StartKey", on.into()); a.keep_taskbar(); a.options_again(); }));
            all.push(switch(0xEA8F, "Use clearbar notifications", "Includes the volume and brightness indicators", s.or("Popups", true), |a, on| { a.settings.set("Popups", on.into()); a.popups_on(); a.options_again(); }));
            all
        }
        Page::Clock => {
            let c = s.value("Clock"); let now = |n: &str| c[n].as_str().unwrap_or("").to_string(); let is = |n: &str, or: bool| c[n].as_bool().unwrap_or(or); let first = is("MonthFirst", false);
            let shows = |day: &str, date: &str| status::clock(&Clock { day: day.into(), date: date.into(), month_first: first, ..s.look.clock.clone() }); let own = |key: &'static str| move |a: &mut App, v: &'static str| a.set_clock(key, v.into()); let yes = |icon: u16, name: &str, key: &'static str, or: bool| switch(icon, name, "", is(key, or), move |a, on| a.set_clock(key, on.into()));
            vec![
                pick("Time format", "", &["Windows", "12", "24"], words(&["Windows default", "12-hour", "24-hour"]), &now("Hours"), 0, own("Hours")), yes(0xE823, "Show AM and PM", "Half", true), yes(0xE916, "Show seconds", "Seconds", false),
                pick("Day of the week", "", &["Off", "Short", "Full"], vec!["Off".into(), shows("Short", "Off")[0].clone(), shows("Full", "Off")[0].clone()], &now("Day"), 1, own("Day")),
                pick("Date format", "", &["Off", "Short", "Long", "Year", "Numbers"], ["Off", "Short", "Long", "Year", "Numbers"].iter().map(|d| if *d == "Off" { "Off".into() } else { shows("Off", d)[1].clone() }).collect(), &now("Date"), 1, own("Date")),
                yes(0xE787, "Show the month before the day", "MonthFirst", false), pick("Order", "", &["date", "time"], words(&["Date first", "Time first"]), if is("TimeFirst", false) { "time" } else { "date" }, 0, |a, v| a.set_clock("TimeFirst", (v == "time").into())),
                pick("Font", "", &["Modern", "Technical", "Classic", "Code"], words(&["Modern", "Technical", "Classic", "Code"]), &now("Font"), 0, own("Font")), pick("Font weight", "", &["Light", "Medium", "Bold"], words(&["Light", "Medium", "Bold"]), &now("Weight"), 1, own("Weight")),
                pick("Text size", "", &["Small", "Medium", "Large"], words(&["Small", "Medium", "Large"]), &now("Size"), 1, own("Size")), pick("Text colour", "", &["White", "Highlight"], words(&["White", "Accent"]), &now("Colour"), 0, own("Colour")),
            ]
        }
        Page::Themes => vec![],
        Page::Parts => { let has = |id: &str| s.list("Parts").is_some_and(|p| p.iter().any(|p| p == id)); let part = |icon, name: &str, about: &str, id: &'static str| switch(icon, name, about, has(id), move |a, on| { a.switch_part(id, on); a.options_again(); });
            vec![button("Quick settings", "Add, remove, resize or reorder tiles", "Customise", |a| a.arrange_tiles()), part(0xE9D9, "System monitor", "Shows processor and memory usage in the menu bar. Select it for details.", parts::METER), part(0xE916, "Focus timer", "Select it to start. Right-click it to set the duration.", parts::TIMER)] }
        Page::Keys => {
            let on = s.is("WindowKeys"); let mut all = vec![switch(0xE737, "Use clearbar window buttons", "Replaces minimise, maximise and close in supported apps", on, |a, on| { a.settings.set("WindowKeys", on.into()); a.keys_on(); a.options_again(); a.after(900, |a| a.options_again()); })]; if !on || f.apps.is_empty() { return all; }
            all.push(heads("Open apps")); for (key, name, wanted, can) in &f.apps { let own = key.clone(); all.push(row(Sign::Image(key.clone()), name, if *can { "" } else { "Not supported by this app" }, if *can { Right::Switch(*wanted) } else { Right::Nothing }, move |a, n| { a.keys_allow(&own, n == 1); a.options_again(); })); } all
        }
        Page::Tray => {
            let on = s.is("TrayIcons"); let mut all = vec![switch(0xE70E, "Show tray icons", "Icons of apps running in the background", on, |a, _| { a.switch_tray(); a.options_again(); })]; if !on || f.tray.is_empty() { return all; }
            all.push(heads("Always show these icons")); for (image, label, name, shown) in &f.tray { let name = name.clone(); all.push(row(Sign::Image(image.clone()), label, "", Right::Switch(*shown), move |a, n| { a.settings.set_in("TrayShown", &name, (n == 1).into()); a.arrange_tray(); a.options_again(); })); } all
        }
        Page::About => {
            let link = |name: &str, about: &str, word: &'static str, to: &'static str| button(name, about, word, move |a| { a.dismiss(false); a.worker.open(to); });
            let (say, act, can) = &f.update; let mut all = vec![row(Sign::Icon(0xE946), concat!("Version ", env!("CARGO_PKG_VERSION")), say, if *can { Right::Button(act) } else { Right::Nothing }, |a, _| a.press_update())]; if f.from != From::Store { let own = f.from == From::Setup; all.push(row(Sign::Icon(0xE895), "Automatic updates", if own { "Installed when you are not using the computer" } else { "Available in the installed version only" }, if own { Right::Switch(s.or("AutoUpdate", true)) } else { Right::Nothing }, |a, n| { a.settings.set("AutoUpdate", (n == 1).into()); if n == 1 { a.updates_look(false); } a.options_again(); })); }
            all.extend([link("Windows settings", "Open the Windows Settings app", "Open", "ms-settings:"), link("Source code", "Open source under the MIT licence", "View", "https://github.com/imsudip45/clearbar"),
                link("Privacy policy", "clearbar does not collect personal data", "View", "https://github.com/imsudip45/clearbar/blob/main/PRIVACY.md"), link("Report a problem", "Create an issue on GitHub", "Report", "https://github.com/imsudip45/clearbar/issues")]); all
        }
    }
}

/// The plain look first, then the one that follows the seasons, then what is in season now.
fn themes(all: &[Pack], used: &str, today: &str) -> Vec<(String, String, String, bool, Option<Pack>)> {
    let now = |p: &&Pack| in_season(&p.from, &p.until, today); let season = all.iter().find(now); let used = if used == "season" || all.iter().any(|p| p.id == used) { used } else { "" }; let one = |id: &str, name: &str, about: String, p: Option<&Pack>| (id.to_string(), name.to_string(), about, used == id, p.cloned());
    let mut out = vec![one("", "Default", "No theme".into(), None), one("season", "Seasonal", season.map_or("Changes with the season".into(), |p| format!("Current theme: {}", p.name)), season)];
    out.extend(all.iter().filter(now).chain(all.iter().filter(|p| !now(p))).map(|p| one(&p.id, &p.name, p.about.clone(), Some(p)))); out
}

fn blend(a: u32, b: u32) -> u32 { (0..3).fold(0xFF00_0000, |o, n| { let f = |c: u32| c >> (n * 8) & 255; o | ((f(a) * 3 + f(b)) / 4) << (n * 8) }) }
impl Card {
    fn new(s: &Studio, k: f32, (id, name, about, used, pack): (String, String, String, bool, Option<Pack>)) -> Card {
        let (light, deep, ink, start) = pack.as_ref().map_or((0xFFFF_FFFF, 0xFFC3_CCDA, 0xFF0C_121E, None), |p| (p.light, p.deep, p.ink, p.start.clone())); let (w, h) = PICTURE; let (pw, ph) = ((w * k).round() as i32, (h * k).round() as i32);
        let back = s.draw(pw, ph, k, |p| p.round(-1.0, -1.0, w + 2.0, h + 2.0, 0.0, Fill::Metal(blend(ink, deep), ink))); let front = s.draw(pw, ph, k, |p| { p.shape_in(start.as_deref().unwrap_or("start"), w / 2.0, h / 2.0, 24.0, Fill::Metal(light, deep)); p.frame(0.0, 0.0, w, h, ROUND, 0x40FF_FFFF); });
        Card { id, name, about, used, back, front, ornament: pack.map(|p| Ornament::new(&p, s, w, h, k, ROUND)), picture: Rc::default() }
    }
    fn draw(&mut self, mask: &Pix, t: f64) { let mut p = self.back.clone(); let mut v = p.view(); if let Some(o) = &self.ornament { o.draw(&mut v, 0.0, 0.0, PICTURE.0, ROUND, t); } v.put(&self.front, 0, 0); v.keep_within(mask); self.picture = Rc::new(p); }
}

impl Options {
    pub fn wheel(&mut self, by: f32) { self.scroll.wheel(by); }
    pub fn go(&mut self, page: Page) { self.page = page; self.scroll = Scroll::default(); self.lit.clear(); }
    /// Lets go of the pictures.
    pub fn rest(&mut self) { self.cards.clear(); self.rows.clear(); self.mask = Pix::default(); self.lit.clear(); self.clock = None; }
    fn want(r: &Row) -> Option<f32> { if let Right::Switch(on) = r.right { Some(if on { 1.0 } else { 0.0 }) } else { None } }
    pub fn moves(&self) -> bool { self.scroll.moves() || self.rows.iter().any(|r| Self::want(r).is_some_and(|w| self.lit.get(&r.name).is_some_and(|v| *v != w))) }
    pub fn step(&mut self, ms: f32) -> bool {
        let mut moved = self.scroll.step(ms); for r in &self.rows { if let Some(w) = Self::want(r) { let v = self.lit.entry(r.name.clone()).or_insert(w); if *v != w { *v = if w > *v { (*v + ms / 170.0).min(1.0) } else { (*v - ms / 190.0).max(0.0) }; moved = true; } } } moved
    }
    /// The page itself begins below the clock, where there is one.
    fn top(&self) -> f32 { if self.page == Page::Clock { TOP + 68.0 } else { TOP } }
    /// Whether a theme shows that has something to move: the one in use, or the one below the pointer.
    pub fn plays(&self, over: Option<Hit>) -> bool { self.page == Page::Themes && self.cards.iter().enumerate().any(|(i, c)| c.ornament.is_some() && (c.used || over == Some(Hit::Theme(i)))) }
    /// The next picture of those that move, straight into the panel.
    pub fn play(&mut self, over: Option<Hit>, t: f64, panel: &mut Panel) { let at = self.scroll.at; for (i, c) in self.cards.iter_mut().enumerate() { let y = CARD.1 * (i / 2) as f32 - at; if c.ornament.is_some() && (c.used || over == Some(Hit::Theme(i))) && y + CARD.1 > 0.0 && y < END - TOP { let old = c.picture.clone(); c.draw(&self.mask, t); panel.swap(&old, &c.picture); } } }
    /// Scrolls until something that the keyboard has reached is in sight.
    pub fn reveal(&mut self, h: Hit, a: Area) { if matches!(h, Hit::Tab(_)) { return; } let top = self.top(); let from = a.y - top + self.scroll.at; self.scroll.reveal(from - 10.0, from + a.h + 16.0, END - top); }
    pub fn tip(&self, h: Hit) -> bool { matches!(h, Hit::Choice(r, _) if self.rows.get(r).is_some_and(|r| matches!(r.right, Right::Dots(_)))) }

    fn fill(&mut self, s: &Settings, f: &Facts, studio: &Studio, k: f32) {
        self.rows = rows(self.page, s, f); self.clock = if self.page == Page::Clock { Some((status::clock(&s.look.clock), s.look.clock.clone())) } else { None }; for r in &self.rows { if let Some(w) = Self::want(r) { self.lit.entry(r.name.clone()).or_insert(w); } }
        if self.page != Page::Themes { self.cards.clear(); return; } let all = themes(s.packs(), s.value("Pack").as_str().unwrap_or(""), &status::today());
        if self.k == k && self.cards.len() == all.len() && self.cards.iter().zip(&all).all(|(c, a)| c.id == a.0 && c.about == a.2) { for (c, a) in self.cards.iter_mut().zip(all) { c.used = a.3; } return; }
        self.k = k; let (w, h) = PICTURE; self.mask = studio.draw((w * k).round() as i32, (h * k).round() as i32, k, |p| p.round(0.0, 0.0, w, h, ROUND, Fill::One(INK))); self.cards = all.into_iter().map(|a| { let mut c = Card::new(studio, k, a); c.draw(&self.mask, 3.0); c }).collect();
    }
    fn tick(&mut self) -> bool { if let Some((now, c)) = &mut self.clock { let new = status::clock(c); if new != *now { *now = new; return true; } } false }

    pub fn layers(&mut self, s: &Studio, look: &Look, p: &mut Panel) {
        let k = p.k; let mut out = Vec::new(); let page = PAGES.iter().position(|a| a.0 == self.page).unwrap_or(0); let top = self.top(); let room = END - top;
        out.push(Layer::new(s, k, Area::new(0.0, 0.0, LEFT - 9.0, TALL), false, |p, o| {
            p.text("Settings", 30.0, 34.0, &heading()); for (i, (_, name, icon)) in PAGES.iter().enumerate() { let y = 54.0 + TAB * i as f32; o.spot(Hit::Tab(i), name, Area::new(16.0, y, 176.0, 44.0), 15.0, if i == page { HOVER } else { 0 }); p.icon(*icon, 39.5, y + 22.0, 19.0, INK); p.text(name, 63.0, y + 22.0, &Style::plain(14.0, INK)); }
        }));
        out.push(Layer::new(s, k, Area::new(LEFT, 0.0, ROW, TOP), true, |p, _| { p.text(PAGES[page].1, LEFT + 6.0, 36.0, &Style { font: BIG, weight: 600, ..Style::plain(21.0, INK) }); }));
        if let Some(([day, date, now], c)) = &self.clock { out.push(Layer::new(s, k, Area::new(LEFT, TOP, ROW, 56.0), true, |p, _| {
            p.round(LEFT, TOP, ROW, 56.0, 20.0, Fill::One(look.ink & 0xFF_FFFF | ((look.bar * 255.0) as u32) << 24)); p.frame(LEFT, TOP, ROW, 56.0, 20.0, RULE); let st = Style { font: c.font, size: c.size, weight: c.weight, colour: if c.highlight { look.light } else { INK }, most: 4000.0 }; let days = [day.as_str(), date.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
            let all: Vec<&str> = if c.time_first { [now.as_str(), &days] } else { [&days, now.as_str()] }.into_iter().filter(|t| !t.is_empty()).collect(); let long: Vec<f32> = all.iter().map(|t| s.measure(t, &st).0).collect(); let mut x = LEFT + (ROW - long.iter().sum::<f32>() - 10.0 * (all.len() - 1) as f32) / 2.0; for (t, w) in all.iter().zip(&long) { p.text(t, x, TOP + 28.0, &st); x += w + 10.0; }
        })); }
        let shift = |at: f32| (at * k).round() / k; // whole pixels, so that a row that only moves need not be drawn again
        if self.page == Page::Themes {
            let long = CARD.1 * self.cards.len().div_ceil(2) as f32 - 4.0; self.scroll.fit(long, room); let at = shift(self.scroll.at);
            for (i, c) in self.cards.iter().enumerate() { let a = Area::new(LEFT + CARD.0 * (i % 2) as f32, top + CARD.1 * (i / 2) as f32 - at, 272.0, 136.0); let soft = look.deep & 0xFF_FFFF | 0x3D00_0000; let name = if c.used { format!("{}, in use", c.name) } else { c.name.clone() };
                out.push(Layer::when(s, k, a, a.y + a.h > top && a.y < END, |p, o| { o.spot(Hit::Theme(i), &name, a, 15.0, if c.used { soft } else { 0 }); o.picture(&c.picture, a.x + 9.0, a.y + 9.0); p.text(&c.name, a.x + 13.0, a.y + 100.5, &Style { weight: 600, ..Style::plain(14.0, INK) }); p.text(&c.about, a.x + 13.0, a.y + 118.5, &Style { most: 246.0, ..quiet() }); }).within(top, END)); }
        } else {
            let sizes: Vec<(f32, Vec<f32>)> = self.rows.iter().map(|r| r.size(s)).collect(); let long: f32 = sizes.iter().map(|z| z.0 + GAP).sum::<f32>() - GAP; self.scroll.fit(long, room); let mut y = top - shift(self.scroll.at);
            for (i, (r, (h, wide))) in self.rows.iter().zip(&sizes).enumerate() { let a = Area::new(LEFT, y, ROW, *h); y += h + GAP; let lit = self.lit.get(&r.name).copied().or(Self::want(r)).unwrap_or(0.0); out.push(Layer::when(s, k, a, a.y + a.h > top && a.y < END, |p, o| r.draw(s, look, p, o, i, a, wide, lit)).within(top, END)); }
        }
        if self.scroll.wheel_bar() { let scroll = self.scroll; out.push(Layer::new(s, k, Area::new(WIDE - 14.0, top, 6.0, room), true, |p, _| scroll.bar(p, WIDE - 13.0, top, room))); } p.fill(out);
    }
    pub fn state(&self, h: Hit) -> State { match h { Hit::Tab(i) => State::Choice(PAGES.get(i).is_some_and(|p| p.0 == self.page)), Hit::Switch(r) => match self.rows.get(r).map(|r| &r.right) { Some(Right::Switch(on)) => State::Switch(*on), _ => State::Plain }, Hit::Choice(r, n) => match self.rows.get(r).map(|r| &r.right) { Some(Right::Pick(_, at)) => State::Choice(*at == n), Some(Right::Dots(at)) => State::Choice(*at == Some(n)), _ => State::Plain }, _ => State::Plain } }
    pub fn report(&self) -> serde_json::Value { serde_json::json!({ "page": format!("{:?}", self.page), "scroll": self.scroll.at, "rows": self.rows.iter().map(|r| match &r.right { Right::Switch(on) => serde_json::json!(on), Right::Pick(_, n) => serde_json::json!(n), Right::Dots(n) => serde_json::json!(n), o => format!("{o:?}").into() }).collect::<Vec<_>>(), "themes": self.cards.iter().map(|c| serde_json::json!([c.id, c.used])).collect::<Vec<_>>() }) }
}

impl Row {
    /// How high it is, and how wide its choices are. Those that do not fit beside the name go below it.
    fn size(&self, s: &Studio) -> (f32, Vec<f32>) { match &self.right {
        Right::Heading => (34.0, vec![]), Right::Pick(all, _) => { let wide: Vec<f32> = all.iter().map(|t| (s.measure(t, &Style::plain(13.0, INK)).0 + 24.0).ceil().max(74.0)).collect(); let name = s.measure(&self.name, &Style::plain(14.0, INK)).0; let below = 16.0 + name + 12.0 + wide.iter().sum::<f32>() + 3.0 * wide.len() as f32 + 9.0 > ROW; (if below { 92.0 } else { 56.0 }, wide) } _ => (56.0, vec![]),
    } }
    #[allow(clippy::too_many_arguments)] fn draw(&self, s: &Studio, look: &Look, p: &Pen, o: &mut Parts, i: usize, a: Area, wide: &[f32], lit: f32) {
        if self.right == Right::Heading { p.text(&self.name, a.x + 6.0, a.y + 19.0, &heading()); return; } let m = a.y + 28.0; let right = a.x + a.w; let switch = matches!(self.right, Right::Switch(_)); if switch { o.spot(Hit::Switch(i), &self.name, a, 16.0, TILE); } else { p.round(a.x, a.y, a.w, a.h, 16.0, Fill::One(TILE)); }
        let x = a.x + if self.sign == Sign::None { 16.0 } else { 45.0 }; match &self.sign { Sign::None => {} Sign::Icon(c) => p.icon(*c, a.x + 21.5, m, 19.0, INK), Sign::Start => p.shape("start", a.x + 21.5, m, 17.0, INK), Sign::Image(key) => o.image(key, a.x + 12.5, m - 9.0, 18.0) }
        let used = match &self.right { Right::Switch(_) => 68.0, Right::Pick(..) if a.h < 60.0 => wide.iter().sum::<f32>() + 3.0 * wide.len() as f32 + 21.0, Right::Dots(_) => 41.0 * 5.0 + 21.0, Right::Button(_) => 110.0, _ => 12.0 }; let most = right - x - used;
        if self.about.is_empty() { p.text(&self.name, x, m, &Style { most, ..Style::plain(14.0, INK) }); } else { p.text(&self.name, x, m - 9.0, &Style { most, ..Style::plain(14.0, INK) }); p.text(&self.about, x, m + 9.5, &Style { most, ..quiet() }); }
        let word = |p: &Pen, t: &str, a: Area, size: f32| { let st = Style::plain(size, INK); p.text(t, a.x + (a.w - s.measure(t, &st).0) / 2.0, a.y + a.h / 2.0, &st); };
        match &self.right {
            Right::Switch(_) => toggle(p, look, right - 56.0, m, lit, true),
            Right::Pick(all, now) => { let (mut x, y) = if a.h > 60.0 { (a.x + 13.0, a.y + 48.0) } else { (right - 9.0 - wide.iter().sum::<f32>() - 3.0 * (wide.len() - 1) as f32, m - 17.0) }; for (n, t) in all.iter().enumerate() { let b = Area::new(x, y, wide[n], 34.0); x += wide[n] + 3.0; o.spot(Hit::Choice(i, n), t, b, 15.0, if n == *now { HOVER } else { 0 }); word(p, t, b, 13.0); } }
            Right::Dots(now) => for (n, name) in HIGHLIGHTS.iter().enumerate() { let b = Area::new(right - 9.0 - 41.0 * (5 - n) as f32 + 3.0, m - 19.0, 38.0, 38.0); let (light, deep) = Look::highlight(name); let f = |c: u32| if now.is_some() { c } else { c & 0xFF_FFFF | 0x6600_0000 }; if let Some(at) = now { o.spot(Hit::Choice(i, n), name, b, 15.0, if n == *at { HOVER } else { 0 }); } p.round(b.x + 9.0, b.y + 9.0, 20.0, 20.0, 10.0, Fill::Metal(f(light), f(deep))); },
            Right::Button(t) => { let w = (s.measure(t, &Style::plain(14.0, INK)).0 + 28.0).ceil().max(74.0); let b = Area::new(right - 9.0 - w, m - 17.0, w, 34.0); o.spot(Hit::Choice(i, 0), &self.name, b, 15.0, HOVER); word(p, t, b, 14.0); } _ => {}
        }
    }
}

impl App {
    fn options_open(&self) -> bool { self.shown.as_ref().is_some_and(|s| s.which == Which::Options) }
    pub fn open_options(&mut self, bar: usize, page: Page) { if self.options_open() && self.shown.as_ref().is_some_and(|s| s.bar == bar) { self.options_page(page); return; } self.options.go(page); self.toggle(Which::Options, bar, ""); if page == Page::Themes { self.themes_look(); } }
    pub fn options_page(&mut self, page: Page) {
        let place = |p: Page| PAGES.iter().position(|a| a.0 == p); let (old, new) = (place(self.options.page), place(page)); if old == new { return; } self.options.go(page); if page == Page::Themes { self.themes_look(); } self.options_again(); if let Some(s) = &mut self.shown { s.panel.turn_down(if new > old { 18.0 } else { -18.0 }); }
    }
    /// The next page, or the one before.
    pub fn options_step(&mut self, by: i32) { let at = PAGES.iter().position(|a| a.0 == self.options.page).unwrap_or(0) as i32; let n = (at + by).rem_euclid(PAGES.len() as i32) as usize; self.options_page(PAGES[n].0); if let Some(s) = &mut self.shown { s.panel.focus = Some(Hit::Tab(n)); } }
    pub fn options_fill(&mut self, k: f32) {
        let on: Vec<&str> = self.tray.on_bar.iter().chain(&self.tray.in_panel).map(|k| k.as_str()).collect(); let px = (18.0 * k).round() as i32; let mut tray = Vec::new();
        if self.options.page == Page::Tray { for i in self.tray.all.iter().filter(|i| on.contains(&i.key.as_str())) { let image = format!("tray {} {}", i.stamp, i.key); if let Some(p) = &i.image { self.icons.put(image.clone(), px, Some(p.resized(px, px))); } tray.push((image, i.label(), i.name(), i.promoted)); } tray.sort_by_key(|t| t.1.to_lowercase()); }
        let f = Facts { screens: crate::screens::all().len(), starts: self.options.page == Page::Dock && startup::on(&self.settings.folder), still: self.settings.look.still, tray, apps: if self.options.page == Page::Keys { let not = self.settings.list("KeysNot").unwrap_or_default(); let mut all: Vec<_> = self.apps.all.iter().filter(|a| a.running()).map(|a| { let wanted = !not.iter().any(|n| n.eq_ignore_ascii_case(&a.key)); (a.key.to_string(), a.name.clone(), wanted, !wanted || self.keys.knows(&a.windows) != Some(false)) }).collect(); all.sort_by_key(|a| a.1.to_lowercase()); all } else { vec![] }, update: self.updates.say(place::from()), from: place::from() }; self.options.fill(&self.settings, &f, &self.studio, k);
    }
    /// Shows what has changed.
    pub fn options_again(&mut self) { if !self.options_open() { return; } if let Some(k) = self.shown.as_ref().map(|s| s.panel.k) { self.options_fill(k); self.redraw(); } }
    /// Once a second.
    pub fn options_tick(&mut self) { if self.options_open() && self.options.tick() { self.redraw(); } }
    pub fn options_plays(&self) -> bool { !self.settings.look.still && self.shown.as_ref().is_some_and(|s| s.which == Which::Options && !s.panel.gone() && self.options.plays(s.panel.over)) }

    pub fn press_option(&mut self, h: Hit) { match h {
        Hit::Tab(i) => if let Some(p) = PAGES.get(i) { self.options_page(p.0); },
        Hit::Theme(i) => if let Some(id) = self.options.cards.get(i).map(|c| c.id.clone()) { self.set_look("Pack", id.into()); },
        Hit::Choice(r, n) => if let Some(t) = self.options.rows.get(r).map(|r| r.then.clone()) { t(self, n); },
        Hit::Switch(r) => if let Some((t, on)) = self.options.rows.get(r).and_then(|r| if let Right::Switch(on) = r.right { Some((r.then.clone(), on)) } else { None }) { t(self, usize::from(!on)); }, _ => {}
    } }

    // ---- what the choices do ----

    fn set_look(&mut self, key: &str, value: serde_json::Value) { self.settings.set(key, value); self.restyle(); }
    fn set_clock(&mut self, key: &str, value: serde_json::Value) { self.settings.set_in("Clock", key, value); self.restyle(); }
    /// Everything in the look that has just been chosen, the open panel included.
    pub fn restyle(&mut self) {
        self.pops.new_look(); self.lay(); if !self.options_open() { return; }
        let Some(s) = &mut self.shown else { return }; let Some(b) = self.bars.get(s.bar) else { return }; s.panel.dress(None, &self.settings.look, Self::ground(&self.grounds, &b.screen), &self.studio); self.options_again();
    }
    /// Above the dock again, once that has its new size.
    fn options_place(&mut self) { if !self.options_open() { return; } let Some(place) = self.shown.as_ref().and_then(|s| self.above_dock(s.bar)) else { return }; let Some(s) = &mut self.shown else { return }; let Some(b) = self.bars.get(s.bar) else { return }; s.panel.dress(Some(place), &self.settings.look, Self::ground(&self.grounds, &b.screen), &self.studio); self.options_again(); }
    fn every_screen(&mut self, on: bool) { self.settings.set("EveryScreen", on.into()); self.spread(); if self.options_open() { self.options_again(); } else { let (n, page) = (self.main_bar(), self.options.page); self.open_options(n, page); } }
    fn arrange_tiles(&mut self) { let Some(n) = self.shown.as_ref().map(|s| s.bar) else { return }; self.toggle(Which::Quick, n, ""); self.press_quick(Hit::Edit); }
}

#[cfg(test)] mod tests {
    use super::*;
    fn facts() -> Facts { Facts { screens: 2, starts: false, still: false, tray: vec![("tray 1".into(), "Mail".into(), "mail.exe 1".into(), true), ("tray 2".into(), "Backup of a very long name that goes on and on and does not end here either".into(), "backup.exe 1".into(), false)], apps: vec![("C:\\a.exe".into(), "Notes".into(), true, true), ("C:\\b.exe".into(), "Admin".into(), true, false)], update: ("clearbar is up to date".into(), "Check", true), from: From::Setup } }
    fn settings(json: &str) -> Settings { let f = std::env::temp_dir().join(format!("clearbar-options-{}", { static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0); N.fetch_add(1, std::sync::atomic::Ordering::SeqCst) })); std::fs::create_dir_all(&f).unwrap(); std::fs::write(f.join("settings.json"), json).unwrap(); let s = Settings::load(f.clone()); let _ = std::fs::remove_file(f.join("settings.json")); let _ = std::fs::remove_dir(f); s }
    #[test] fn rows_show_what_is_set() {
        let s = settings(r#"{"Glass":"Deep","Magnify":false,"Clock":{"Date":"Year","TimeFirst":true},"Motion":"nonsense"}"#); let r = rows(Page::Look, &s, &facts()); assert!(matches!(r[0].right, Right::Pick(_, 2))); assert_eq!(r[1].right, Right::Dots(Some(0))); assert!(matches!(r[3].right, Right::Pick(_, 1)));
        assert_eq!(rows(Page::Dock, &s, &facts())[3].right, Right::Switch(false)); let c = rows(Page::Clock, &s, &facts()); assert!(matches!(c[4].right, Right::Pick(_, 3))); assert!(matches!(c[6].right, Right::Pick(_, 1)));
    }
    #[test] fn one_screen_needs_no_choice_of_screens() { let s = settings("{}"); let n = |screens| rows(Page::Dock, &s, &Facts { screens, ..facts() }).len(); assert_eq!(n(1) + 1, n(2)); }
    #[test] fn a_theme_sets_the_accent() { let r = rows(Page::Look, &settings(r#"{"Pack":"blossom"}"#), &facts()); assert_eq!(r[1].right, Right::Dots(None)); assert!(r[1].about.starts_with("Set by the ")); }
    #[test] fn tray_icons_are_listed_only_while_they_show() { assert_eq!(rows(Page::Tray, &settings("{}"), &facts()).len(), 1); assert_eq!(rows(Page::Tray, &settings(r#"{"TrayIcons":true}"#), &facts()).len(), 4); }
    #[test] fn odd_clock_settings_do_no_harm() { let r = rows(Page::Clock, &settings(r#"{"Clock":7}"#), &facts()); assert_eq!(r.len(), 11); assert!(matches!(r[3].right, Right::Pick(_, 1))); }
    #[test] fn what_is_in_season_comes_first() { let s = settings("{}"); let t = themes(s.packs(), "", "12-10"); assert_eq!((t[0].1.as_str(), t[0].3, t[1].1.as_str()), ("Default", true, "Seasonal")); assert_eq!(t[2].0, "christmas"); assert_eq!(t.len(), s.packs().len() + 2); assert_eq!(t[1].2, "Current theme: Christmas"); assert!(themes(s.packs(), "gone", "12-10")[0].3); assert!(themes(s.packs(), "season", "12-10")[1].3); }
    #[test] fn choices_that_do_not_fit_go_below() { let s = Studio::new().unwrap(); let one = |n: usize| pick("Date format", "", &[], vec!["Wednesday 27 September 2026".into(); n], "", 0, |_, _| {}).size(&s).0; assert_eq!((one(1), one(3)), (56.0, 92.0)); }
    /// Not a check but pictures to look at: cargo test --release pictures -- --ignored
    #[test] #[ignore] fn pictures_of_the_settings() {
        let _ = crate::win::register(); let s = Studio::new().unwrap(); let icons = crate::icons::Icons::default(); for (k, dpi) in [("1", 96), ("125", 120)] { let screen = crate::screens::Screen { rect: windows::Win32::Foundation::RECT { left: -20000, top: 0, right: -18080, bottom: 1080 }, dpi, ..crate::screens::all().remove(0) };
            for (set, name) in [(settings(r#"{"TrayIcons":true}"#), "plain"), (settings(r#"{"Pack":"christmas","Glass":"Deep","TrayIcons":true}"#), "theme")] { for (page, title, _) in PAGES { let mut p = Panel::new("picture", (WIDE, TALL), TALL, 26.0, crate::panel::Place::At(-19500, 40), &screen, &set.look, None, &s, false).unwrap(); let mut o = Options { page, ..Default::default() }; o.fill(&set, &facts(), &s, p.k); o.layers(&s, &set.look, &mut p); p.picture(&set.look, &icons, &format!("options-{name}-{}-{k}.bmp", title.replace(' ', "-"))); } }
        }
    }
    #[test] #[ignore] fn pictures_of_the_settings_for_the_readme() {
        use crate::scene; let s = scene::begin(); let icons = crate::icons::Icons::default(); for (page, name, json) in [(Page::Dock, "settings", r#"{"ReplaceTaskbar":true}"#), (Page::Clock, "clock", "{}"), (Page::Themes, "packs", r#"{"Pack":"winter"}"#)] { let set = scene::settings(json); let mut p = scene::at("picture", (WIDE, TALL), TALL, 26.0, 360, 60, &set.look, &s); let mut o = Options { page, ..Default::default() }; o.fill(&set, &Facts { starts: true, ..facts() }, &s, p.k); o.layers(&s, &set.look, &mut p); scene::panel(&mut p, &set.look, &icons, name); }
    }
}
