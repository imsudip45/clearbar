#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
//! clearbar: a menu bar at the top and a dock at the bottom of every screen.

mod access; mod apps; mod buttons; mod click; mod corner; mod notices; mod popups; mod quick; #[cfg(test)] mod scene; mod radio; mod sound; mod switches; mod tray; mod dock; mod edit; mod files; mod find; mod glass; mod guard; mod hide; mod icons; mod installer; mod menu; mod monitor; mod net; mod options; mod ornament; mod panel; mod panels; mod parts; mod pix; mod place; mod previews; mod screens; mod search; mod shapes; mod start; mod startup; mod status; mod studio; mod taskbar; mod theme; mod top; mod updates; mod vitals; mod welcome; mod win; mod winkey; mod worker;

use apps::Apps; use dock::{Dock, Kind}; use panels::{Shown, Which}; use glass::Ground; use menu::{Act, Line, Menus, Spot}; use screens::Screen; use status::{Net, Sound}; use studio::Studio; use theme::Settings; use top::{Facts, Item, Top}; use win::{Button, Event}; use worker::{Ask, Done, Worker};
use std::{cell::RefCell, collections::HashSet, path::PathBuf, rc::Rc, time::{Duration, Instant, SystemTime}};
use windows::{core::*, Win32::{Foundation::*, Graphics::Dwm::DwmFlush, System::{Com::*, Power::SetSuspendState, RemoteDesktop::WTSDisconnectSession, Shutdown::*, Threading::*}, UI::{Accessibility::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}};

struct Bar { screen: Screen, top: Top, dock: Dock }
struct App {
    hub: HWND, settings: Settings, studio: Studio, worker: Worker, apps: Apps, bars: Vec<Bar>, grounds: Vec<Ground>, menus: Menus, sound: Sound, net: Net, asked: HashSet<String>, downloads: String,
    began: Instant, frame: Instant, moved: bool, second: Instant, petals: Instant, /// When a picture was last handed over, how long making one takes, and whether petals move at half the pace.
    given: Instant, painted: u32, cost: f32, slow: bool, basic: bool, soon: Option<Instant>, respread: Option<Instant>, renet: Option<Instant>, count: u64, quiet: bool, bin: Option<bool>, wallpaper: Option<SystemTime>, day: String,
    held: Option<(HWND, Rc<str>, i32, bool)>, wants: Option<usize>, quit: bool,
    shown: Option<Shown>, leaving: Vec<panel::Panel>, search: search::Search, start: start::Start, icons: icons::Icons, programs: Vec<find::Hit>, listed: Option<Instant>, files: Option<files::Files>, renewing: bool, renewed: Option<Instant>,
    before: isize, lost: Option<(Which, usize, Instant)>, typed: Instant, pulling: bool, pressed_at: Option<Instant>, readied: bool, anew: bool,
    quick: quick::Quick, notices: notices::Notices, calendar: corner::Calendar, tray: tray::Tray, pops: popups::Popups, sliding: Option<usize>, timers: Vec<(Instant, Then)>, options: options::Options, previews: previews::Previews, monitor: monitor::Monitor,
    taskbar: taskbar::Taskbar, updates: updates::Updates, keys: buttons::Keys, parts: parts::Parts, /// When the lower edge was looked at last, which shortcut opens Search, and whether something may be new for screen readers.
    edge: Instant, shortcut: i32, told: bool, /// Until then the screen is not waited for, as it is too slow.
    lazy: Option<Instant>,
}
type Then = Box<dyn FnOnce(&mut App)>;
thread_local! { static KNOWN: RefCell<HashSet<isize>> = RefCell::default(); }

/// Tells when program windows come, go or come to the front. Most of what is told is about parts inside of windows.
unsafe extern "system" fn heard(_: HWINEVENTHOOK, e: u32, h: HWND, what: i32, _: i32, _: u32, _: u32) {
    if what != 0 || e == EVENT_OBJECT_DESTROY && !KNOWN.with(|k| k.borrow().contains(&(h.0 as isize))) || matches!(e, EVENT_OBJECT_SHOW | EVENT_OBJECT_HIDE) && unsafe { GetAncestor(h, GA_ROOT) } != h { return; }
    if matches!(e, EVENT_OBJECT_SHOW | EVENT_OBJECT_UNCLOAKED) && popups::could_be(h) { win::tell(Event::Seen(h)); }
    win::tell(Event::Windows);
}

/// Presses a shortcut of Windows.
fn keys(all: &[u16]) { let one = |k: u16, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(k), dwFlags: KEYBD_EVENT_FLAGS(if k == 0x5B { 1 } else { 0 } | if up { 2 } else { 0 }), dwExtraInfo: winkey::MINE, ..Default::default() } } }; let list: Vec<INPUT> = all.iter().map(|&k| one(k, false)).chain(all.iter().rev().map(|&k| one(k, true))).collect(); unsafe { SendInput(&list, size_of::<INPUT>() as i32); } }

impl App {
    fn new(folder: PathBuf) -> Result<App> {
        win::register()?; let hub = win::hub()?; let now = Instant::now(); let worker = Worker::new(hub.0 as isize); let settings = Settings::load(folder.clone());
        let mut a = App { hub, settings, studio: Studio::new()?, worker, apps: Apps::load(&folder), bars: vec![], grounds: vec![], menus: Menus::default(), sound: Sound::default(), net: status::network(), asked: HashSet::new(), downloads: worker::downloads().to_string_lossy().to_string(),
            began: now, frame: now, moved: false, second: now, petals: now, given: now, painted: 0, cost: 0.0, slow: false, basic: screens::basic(), soon: None, respread: None, renet: None, count: 0, quiet: false, bin: None, wallpaper: stamp(), day: status::today(), held: None, wants: None, quit: false, shown: None, leaving: vec![], search: Default::default(), start: Default::default(), icons: Default::default(), programs: vec![], listed: None, files: None, renewing: false, renewed: None, before: 0, lost: None, typed: now, pulling: false, pressed_at: None, readied: false, anew: false,
            quick: Default::default(), notices: Default::default(), calendar: Default::default(), tray: tray::Tray::load(&folder), pops: Default::default(), sliding: None, timers: vec![], options: Default::default(), previews: Default::default(), monitor: Default::default(), taskbar: Default::default(), updates: Default::default(), keys: Default::default(), parts: Default::default(), edge: now, shortcut: 0, told: false, lazy: None };
        for (i, keys) in [(1, MOD_ALT), (2, MOD_CONTROL), (3, MOD_CONTROL | MOD_SHIFT)] { if unsafe { RegisterHotKey(Some(hub), i, keys | MOD_NOREPEAT, VK_SPACE.0 as u32) }.is_ok() { a.shortcut = i; break; } } // the first that no other program holds
        let _ = unsafe { RegisterHotKey(Some(hub), winkey::SHORTCUT, MOD_WIN | MOD_NOREPEAT, winkey::SIGNAL as u32) };
        unsafe { let _ = RegisterShellHookWindow(hub); for (from, to) in [(0x3, 0x3), (0x8001, 0x8003), (0x8017, 0x8018), (0xB, 0xB), (0x16, 0x17)] { let _ = SetWinEventHook(from, to, None, Some(heard), 0, 0, WINEVENT_OUTOFCONTEXT); } } // front window; closed, shown, hidden; cloaked; moved; minimised
        status::watch_network(hub); a.apps.refresh(); a.spread(); Ok(a)
    }

    fn volume_to(&mut self, percent: i32) { self.sound.set(percent); self.volume_sure(0); }
    fn volume_sure(&mut self, tries: u32) { let turn = self.sound.turn; self.after(160, move |a| if a.sound.turn == turn { if a.sound.check(tries >= 3) { a.volume_sure(tries + 1); } else { a.tell(); } }); }
    /// Does something a little later.
    fn after(&mut self, ms: u64, then: impl FnOnce(&mut App) + 'static) { self.timers.push((Instant::now() + Duration::from_millis(ms), Box::new(then))); }

    /// A line and a dock for each screen that is connected, and none for those that are gone.
    fn spread(&mut self) {
        let all: Vec<Screen> = screens::all().into_iter().filter(|s| s.first || self.settings.look.every_screen).collect(); if all.is_empty() { return; }
        let same = all.len() == self.bars.len() && all.iter().all(|s| self.bars.iter().any(|b| b.screen == *s)); if same && !std::mem::take(&mut self.anew) { return; } // a panel that opens on a screen of another scale is told so, and nothing has changed
        self.anew = false; self.menus.close(); self.previews.drop_all(); let stays = self.shown.as_ref().filter(|s| s.which == Which::Options && all.contains(s.panel.screen())).map(|s| s.panel.screen().name.clone()); if stays.is_none() { self.dismiss(false); } self.held = None; self.bars.retain(|b| all.iter().any(|s| s.name == b.screen.name)); let mut other = false;
        for s in &all { match self.bars.iter_mut().find(|b| b.screen.name == s.name) { Some(b) => if b.screen != *s { b.screen = s.clone(); other = true; }, None => if let (Ok(top), Ok(dock)) = (Top::new(s), Dock::new(s)) { self.bars.push(Bar { screen: s.clone(), top, dock }); other = true; } } }
        if let (Some(s), Some(name)) = (&mut self.shown, stays) { s.bar = self.bars.iter().position(|b| b.screen.name == name).unwrap_or(0); } if other { self.worker.ask(Ask::Grounds(all)); } self.lay();
    }
    fn ground<'a>(all: &'a [Ground], s: &Screen) -> Option<&'a Ground> { all.iter().find(|g| screens::same(&g.screen, &s.rect)) }
    /// Everything to its place and in the look that was chosen.
    fn lay(&mut self) {
        self.previews.drop_all(); let look = &self.settings.look;
        for b in &mut self.bars { let g = Self::ground(&self.grounds, &b.screen); b.top.lay(&b.screen, look, g, &self.studio); b.dock.accent = look.light; b.dock.follow(&self.apps, false); b.dock.lay(&b.screen, look, g, &self.studio); b.dock.start(look, &self.studio); }
        self.fetch(); self.tell();
    }
    /// Asks for the icons that are missing.
    fn fetch(&mut self) { for b in &self.bars { for k in b.dock.lacks() { let key = match &k { Kind::App(a) => a.to_string(), Kind::Downloads => self.downloads.clone(), Kind::Bin => worker::BIN.into(), _ => continue }; if self.asked.insert(key.clone()) { self.worker.ask(if matches!(k, Kind::App(_)) { Ask::App(key) } else { Ask::Icon(key) }); } } } }

    /// What the lines at the top tell.
    fn tell(&mut self) {
        let (unread, icons) = (self.notices.unread(), self.tray_shown().map(|t| t.into_iter().map(|(n, p)| top::Shot(n, p)).collect::<Vec<_>>())); let (meter, timer) = self.parts_shown(); let look = &self.settings.look; let (battery, clock, sound, t) = (status::battery().0, status::clock(&look.clock), self.sound.read(), self.began.elapsed().as_secs_f64() % 864000.0);
        for b in &mut self.bars { let f = Facts { meter, timer: timer.clone(), unread, tray: icons.clone(), name: self.apps.front(b.screen.id).map_or("Desktop".into(), |a| a.name.clone()), battery, net: self.net, sound, clock: clock.clone() }; if b.top.tell(&f, look, &self.studio) && !b.top.covered { b.top.paint(t); } }
    }

    fn refresh(&mut self) {
        let new = self.apps.refresh(); for b in &mut self.bars { let c = self.apps.covered(b.screen.id); b.top.cover(c); b.dock.cover(c); } if !new { return; }
        KNOWN.with(|k| *k.borrow_mut() = self.apps.all.iter().flat_map(|a| a.windows.iter().copied()).collect()); self.follow(); self.tell();
    }
    fn follow(&mut self) {
        let animate = self.began.elapsed().as_secs() > 2; let look = &self.settings.look;
        for b in &mut self.bars { if b.dock.follow(&self.apps, animate) { b.dock.lay(&b.screen, look, Self::ground(&self.grounds, &b.screen), &self.studio); if b.dock.lacks().contains(&Kind::Start) { b.dock.start(look, &self.studio); } } }
        self.fetch();
    }

    fn done(&mut self) {
        for d in self.worker.take() { match d {
            Done::Do(f) => f(self),
            Done::App { key, name, icon } => { self.asked.remove(&key); self.apps.name(&key, name); self.icon(&key.clone(), icon); for b in &mut self.bars { b.dock.follow(&self.apps, true); } self.tell(); }
            Done::Icon { key, icon } => { self.asked.remove(&key); let k = if key == self.downloads { "downloads".to_string() } else { key }; self.icon(&k, icon); }
            Done::Grounds(g) => { self.grounds = g; self.lay(); }
            Done::Bin { full } => if self.bin != Some(full) { let first = self.bin.is_none(); self.bin = Some(full); if !first { self.worker.ask(Ask::Icon(worker::BIN.into())); } },
            Done::Downloads(files) => if let Some(n) = self.wants.take() {
                let mut lines: Vec<Line> = files.into_iter().map(|(name, path, folder)| Line::new(&short(&name, 42), if folder { 0xE838 } else { 0xE7C3 }, Act::Open(path))).collect();
                if lines.is_empty() { lines.push(Line::new("No downloads", 0xE946, Act::None)); } lines.push(Line::rule()); lines.push(Line::new("Open Downloads", 0xE838, Act::Open(self.downloads.clone()))); self.above(n, &Kind::Downloads, lines);
            },
            other => self.found(other),
        } }
    }
    /// One that Windows has no icon for gets a plain window.
    fn icon(&mut self, key: &str, icon: Option<pix::Pix>) { let p = icon.unwrap_or_else(|| self.studio.draw(144, 144, 6.0, |p| { p.round(1.0, 1.0, 22.0, 22.0, 5.0, studio::Fill::One(0xFF3A_4356)); p.icon(0xE737, 12.0, 12.0, 11.0, 0xFFFF_FFFF); })); for b in &mut self.bars { b.dock.icon(key, &p); } }

    // ---- menus ----

    fn open(&mut self, n: usize, from: &str, lines: Vec<Line>, spot: Spot) { self.preview_close(); let Some(b) = self.bars.get(n) else { return }; self.menus.open(&format!("{n}{from}"), lines, spot, &b.screen, &self.settings.look, Self::ground(&self.grounds, &b.screen), &self.studio); }
    fn above(&mut self, n: usize, kind: &Kind, lines: Vec<Line>) { let at = self.bars[n].dock.bounds(kind); self.open(n, kind.key(), lines, Spot { at, below: false, gap: 16.0 }); }
    fn windows(a: &apps::App) -> Vec<Line> { let front = unsafe { GetForegroundWindow() }.0 as isize; a.windows.iter().map(|&h| Line { ticked: a.active && h == front, ..Line::new(&short(&apps::text(apps::hwnd(h)), 46), 0xE737, Act::Show(h)) }).collect() }
    fn power() -> Line { Line::more("Power", 0xE7E8, vec![Line::new("Lock", 0xE72E, Act::Lock), Line::new("Switch user", 0xE748, Act::SwitchUser), Line::new("Sign out", 0xF3B1, Act::SignOut), Line::rule(), Line::new("Sleep", 0xE708, Act::Sleep), Line::new("Restart", 0xE777, Act::Restart), Line::new("Shut down", 0xE7E8, Act::ShutDown)]) }
    /// The menu of clearbar itself.
    pub fn own_lines(n: usize, hides: bool, gone: bool) -> Vec<Line> {
        let open = |t: &str, i: u16, to: &str| Line::new(t, i, Act::Open(to.into()));
        vec![Line::new("Search", 0xE721, Act::Search), Line::rule(), Line::job("Themes", 0xE771, move |a| a.open_options(n, options::Page::Themes)), Line::job("Settings", 0xE713, move |a| a.open_options(n, options::Page::Look)), Line::rule(), Line { ticked: hides, ..Line::job("Automatically hide the dock", 0xE74B, move |a| a.auto_hide(!hides)) }, if gone { Line::job("Show Windows taskbar", 0xE75B, |a| a.show_taskbar()) } else { Line::job("Replace Windows taskbar", 0xE75B, |a| a.replace_taskbar(true)) }, Line::rule(), open("About this PC", 0xE946, "ms-settings:about"), Line::new("Show desktop", 0xE7F4, Act::Desktop), Line::rule(), Line::job("System monitor", 0xE9D9, move |a| a.open_monitor(n)), open("Windows settings", 0xE770, "ms-settings:"), Self::power(), Line::rule(), Line::new("Quit", 0xE711, Act::Quit)]
    }
    fn own_menu(&mut self, n: usize) {
        let lines = Self::own_lines(n, self.settings.is("AutoHide"), self.taskbar.gone); let at = self.bars[n].top.at(Item::Logo); self.open(n, "logo", lines, Spot { at, below: true, gap: 0.0 });
    }
    fn menu_of(&mut self, n: usize, kind: &Kind) {
        let open = |t: &str, i: u16, to: &str| Line::new(t, i, Act::Open(to.into()));
        let lines = match kind {
            Kind::Start => vec![open("Terminal", 0xE737, "wt.exe"), open("Task Manager", 0xE9D9, "taskmgr.exe"), open("File Explorer", 0xE838, "explorer.exe"), Line::new("Run", 0xE8A7, Act::Run), Line::rule(), open("Installed apps", 0xE713, "ms-settings:appsfeatures"), open("Device Manager", 0xE772, "devmgmt.msc"), open("Disk Management", 0xEDA2, "diskmgmt.msc"), open("About this PC", 0xE946, "ms-settings:about"), Line::rule(), Self::power()],
            Kind::App(key) => { let Some(a) = self.apps.find(key) else { return }; let on = a.running(); let mut l = Self::windows(a); if on { l.push(Line::rule()); }
                l.push(if on { open("New window", 0xE710, key) } else { open("Open", 0xE8A7, key) }); l.push(if a.pinned { Line::new("Unpin", 0xE77A, Act::Pin(key.clone())) } else { Line::new("Pin", 0xE718, Act::Pin(key.clone())) });
                if !key.starts_with("shell:") { l.push(Line::more("More", 0xE712, vec![Line::new("Run as administrator", 0xE7EF, Act::Admin(key.to_string())), Line::new("Open file location", 0xE838, Act::Reveal(key.to_string()))])); }
                if on { l.push(Line::rule()); l.push(Line::new(if a.windows.len() > 1 { "Close all" } else { "Close" }, 0xE711, Act::Close(a.windows.clone()))); } l }
            Kind::Downloads => vec![open("Open Downloads", 0xE838, &self.downloads)],
            Kind::Bin => { let mut l = vec![open("Open", 0xE8A7, worker::BIN)]; if self.bin == Some(true) { l.push(Line::new("Empty Recycle Bin", 0xE74D, Act::EmptyBin)); } l }
            Kind::Line => return,
        };
        self.above(n, kind, lines);
    }

    fn act(&mut self, a: Act) { unsafe { match a {
        Act::Job(j) => (j.0)(self), Act::None => {} Act::Show(h) => apps::show(h), Act::Open(t) => self.worker.open(&t), Act::Reveal(t) => self.worker.reveal(&t), Act::Admin(t) => self.worker.start("runas", &t, ""),
        Act::Pin(k) => { self.apps.toggle_pin(&k); self.refresh(); self.follow(); } Act::Close(all) => for h in all { apps::close(h); }, Act::Desktop => keys(&[0x5B, b'D' as u16]), Act::Run => keys(&[0x5B, b'R' as u16]), Act::EmptyBin => self.worker.empty_bin(),
        Act::Lock => { let _ = LockWorkStation(); } Act::SwitchUser => { let _ = WTSDisconnectSession(None, u32::MAX, false); } Act::SignOut => { let _ = ExitWindowsEx(EWX_LOGOFF, SHUTDOWN_REASON(0)); }
        Act::Sleep => { std::thread::spawn(|| { let _ = SetSuspendState(0, 0, 0); }); } Act::Restart => self.worker.start("", "shutdown.exe", "/r /t 0"), Act::ShutDown => self.worker.start("", "shutdown.exe", "/s /t 0"), Act::Quit => self.quit = true, Act::Search => { let n = self.menus.bar(); self.toggle(Which::Search, n, ""); }
        Act::Launch(t) => self.launch(&t, true), Act::Go(t) => self.launch(&t, false), Act::Find(t) => { self.dismiss(false); self.worker.reveal(&t); } Act::StartPins(all) => self.pin_start(all), Act::Dock(t) => { self.apps.pin(&t); self.refresh(); self.follow(); }
    } } }

    // ---- the pointer ----

    fn click(&mut self, n: usize, kind: &Kind) { match kind {
        Kind::Start => self.toggle(Which::Start, n, ""), Kind::Bin => self.worker.open(worker::BIN), Kind::Line => {}
        Kind::Downloads => if !self.menus.just_closed(&format!("{n}downloads")) { self.wants = Some(n); self.worker.downloads(); },
        Kind::App(key) => { let Some(a) = self.apps.find(key) else { return }; let front = unsafe { GetForegroundWindow() }.0 as isize;
            match a.windows[..] { [] => { self.worker.open(key); for b in &mut self.bars { b.dock.hop(key, 12, true); } } [h] => if h == front { apps::minimise(h) } else { apps::show(h) }, _ => if !self.menus.just_closed(&format!("{n}{key}")) { let l = Self::windows(a); self.above(n, kind, l); } } }
    } }
    fn press(&mut self, n: usize, i: Item) { match i { Item::Logo => if !self.menus.just_closed(&format!("{n}logo")) { self.own_menu(n) }, Item::Status => self.toggle(Which::Quick, n, ""), Item::Bell => self.toggle(Which::Notices, n, ""), Item::Clock => self.toggle(Which::Calendar, n, ""), Item::More => self.toggle(Which::Tray, n, ""), Item::Meter => self.toggle(Which::Meter, n, ""), Item::Timer => self.press_timer(), Item::Tray(_) => {} Item::Search => self.toggle(Which::Search, n, ""), } }

    fn on(&mut self, e: Event) {
        if !matches!(e, Event::Move(..) | Event::Frame(..)) { self.told = true; }
        if let Event::Move(w, ..) | Event::Leave(w) | Event::Down(w, ..) | Event::Up(w, ..) = e { if let Some(h) = self.keys.owns(w) { self.keys_event(h, &e); return; } }
        let soon = |ms| Some(Instant::now() + Duration::from_millis(ms));
        match e {
            Event::Windows => if self.soon.is_none() { self.soon = soon(70); }, Event::Screens => { self.respread = soon(200); self.keys_again(); } Event::Frame(h, e) => self.keys_heard(h, e), Event::Wish(w, id, what) => self.wish(w, id, what), Event::Net => self.renet = soon(300), Event::Settings => { self.settings.again(); self.worker.ask(Ask::Grounds(self.bars.iter().map(|b| b.screen.clone()).collect())); }
            Event::Strips => for i in 0..self.bars.len() { let b = &mut self.bars[i]; b.top.place(); if b.dock.place() { b.dock.lay(&b.screen, &self.settings.look, Self::ground(&self.grounds, &b.screen), &self.studio); self.fetch(); } },
            Event::Seen(h) => self.seen(h), Event::Light(n) => self.light(n), Event::Explorer if tray::asked_lately() => {}
            Event::Explorer => { for b in &mut self.bars { b.top.forget(); b.dock.forget(); } self.anew = true; self.respread = soon(500); self.keep_taskbar(); }
            Event::Flash(h) => if let Some(k) = self.apps.flash(h) { for b in &mut self.bars { b.dock.hop(&k, 3, false); } self.follow(); }, Event::Done => self.done(), Event::Quit => self.quit = true, Event::Report => self.report(),
            Event::Move(w, x, y) => {
                if self.menus.owns(w) { win::cursor(win::Cursor::Arrow); self.menus.point(w, y); return; } if self.previews.owns(w) { self.preview_move(x, y); return; } if self.on_panel(w) { self.panel_move(x, y); return; } if let Some(i) = self.on_toast(w) { self.toast_move(i, x, y); return; } win::cursor(win::Cursor::Arrow); let Some((n, dock)) = self.whose(w) else { return }; let b = &mut self.bars[n]; if !dock { let was = b.top.over(); let now = b.top.point(Some(x)); if now != was { let at = now.map(|i| b.top.at(i)).unwrap_or_default(); let open = self.shown.as_ref().is_some_and(|s| s.bar == n); let name = match now { Some(Item::Tray(i)) => self.tray.on_bar.get(i).and_then(|k| self.tray.find(k)).map(|i| i.label()), Some(Item::More) if !open => Some("Hidden icons".into()), Some(Item::Bell) if !open => Some("Notifications".into()), Some(Item::Meter) if !open => Some("Processor and memory".into()), Some(Item::Timer) if !open => Some("Focus timer".into()), Some(Item::Search) if !open => Some("Search".into()), _ => None }; self.name_of(n, name.map(|t| (format!("{n}{now:?}"), t, at))); }
                    let b = &self.bars[n]; if let Some(Item::Tray(i)) = now { if was != Some(Item::Tray(i)) { let at = b.top.at(Item::Tray(i)); self.over_tray(Ok(i), at); } } return; } let over = b.dock.point(x);
                if let Some((hw, key, from, dragged)) = &mut self.held { if *hw == w && (*dragged || (x - *from).abs() > 10) { if self.apps.find(key).is_some_and(|a| a.pinned) { *dragged = true; b.dock.pressed = None; let to = b.dock.place_of(x); let key = key.clone(); if self.apps.reorder(&key, to) { for b in &mut self.bars { b.dock.follow(&self.apps, false); } } } } }
                self.preview_over(n, over, y);
            }
            Event::Key(w, k) => self.key(w, k), Event::Letter(w, u) => self.letter(w, u), Event::Lost(w) => self.lost(w), Event::Shortcut(winkey::SHORTCUT) => { let n = self.shown.as_ref().filter(|s| s.which == Which::Start).map(|s| s.bar).unwrap_or_else(|| self.active()); self.toggle(Which::Start, n, ""); }
            Event::Shortcut(i) => if !self.volume_key(i) { let n = self.active(); let n = if let Some(s) = &self.shown { if s.which == Which::Search { s.bar } else { n } } else { n }; self.toggle(Which::Search, n, ""); }
            Event::Leave(w) => { if self.menus.owns(w) { self.menus.leave(w); return; } if self.previews.owns(w) { self.preview_leave(); return; } if self.on_panel(w) { self.panel_leave(); return; } if let Some(i) = self.on_toast(w) { self.toast_leave(i); return; } if let Some((n, dock)) = self.whose(w) { let b = &mut self.bars[n]; if dock { b.dock.leave(); if b.dock.pressed.take().is_some() { self.held = None; } self.preview_left(); } else { b.top.point(None); self.no_name(); } } }
            Event::Down(w, b, x, y) => if self.previews.owns(w) { self.preview_down(b, x, y); } else if !self.on_panel(w) && self.whose(w).is_some_and(|b| !b.1) { self.pops_down(); } else if self.on_panel(w) { self.panel_down(b, x, y); } else if let Some((n, true)) = self.whose(w) { self.preview_close(); let d = &mut self.bars[n].dock; let k = d.point(x); if b == Button::Left { d.pressed = k.clone(); if let Some(Kind::App(key)) = k { self.held = Some((w, key, x, false)); } } },
            Event::Up(w, b, x, y) => {
                if self.menus.owns(w) { if b != Button::Middle { let g = self.menus_ground(w); let act = self.menus.choose(w, y, &self.settings.look, g.as_ref(), &self.studio); if let Some(a) = act { self.act(a); } } return; } if self.previews.owns(w) { self.preview_up(b, x, y); return; } if self.on_panel(w) { self.panel_up(b, x, y); return; } if let Some(i) = self.on_toast(w) { if b == Button::Left { self.toast_up(i, x, y); } return; }
                let Some((n, dock)) = self.whose(w) else { return }; if !dock { let i = self.bars[n].top.point(Some(x)); match (b, i) { (_, Some(Item::Tray(i))) => { let at = self.bars[n].top.at(Item::Tray(i)); self.press_tray(n, Ok(i), b, at); } (Button::Left, Some(i)) => self.press(n, i), (Button::Right, Some(Item::Timer)) => if !self.menus.just_closed(&format!("{n}timer")) { self.timer_menu(n) }, (Button::Right, _) => self.own_menu(n), _ => {} } return; }
                let d = &mut self.bars[n].dock; let (was, now) = (d.pressed.take(), d.point(x)); d.busy = true; let dragged = self.held.take().is_some_and(|h| h.3); let Some(now) = now else { if b == Button::Right { self.own_menu(n); } return };
                match b { Button::Left => if !dragged && was.as_ref() == Some(&now) { self.click(n, &now); }, Button::Right => self.menu_of(n, &now), Button::Middle => if let Kind::App(k) = &now { self.worker.open(k); } }
            }
            Event::Wheel(w, by) => if self.on_panel(w) { self.panel_wheel(by); } else if let Some((n, false)) = self.whose(w) { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } let b = &mut self.bars[n]; if b.top.point(Some(p.x - b.top.sheet.x)) == Some(Item::Status) { if let Some((v, m)) = self.sound.read() { if m && by > 0 { self.sound.mute(false); } self.volume_to(v + by.signum() * 2); } self.tell(); } },
        }
    }
    fn whose(&self, w: HWND) -> Option<(usize, bool)> { self.bars.iter().enumerate().find_map(|(n, b)| if b.top.sheet.window == w { Some((n, false)) } else if b.dock.sheet.window == w { Some((n, true)) } else { None }) }
    fn menus_ground(&self, w: HWND) -> Option<Ground> { let id = screens::of(w); self.bars.iter().find(|b| b.screen.id == id).and_then(|b| Self::ground(&self.grounds, &b.screen)).cloned() }

    /// Where everything is. For tests, and only where a file for it lies ready.
    fn report(&self) { let f = self.settings.folder.join("report.json"); if f.exists() { let all: Vec<_> = self.bars.iter().map(|b| serde_json::json!({ "top": b.top.report(), "dock": b.dock.report() })).collect(); let _ = theme::write(&f, &serde_json::json!({ "bars": all, "menus": self.menus.report(), "panel": self.panel_report(), "quick": self.quick_report(), "notices": self.notices_report(), "options": self.options.report(), "monitor": self.monitor.report(), "previews": self.previews_report(), "pace": [self.count, self.slow, self.cost, self.painted], "popups": self.popups_report(), "busy": [self.quick.slid, !self.leaving.is_empty(), self.shown.as_ref().is_some_and(|s| s.panel.busy()), self.search.moves(), self.start.moves(), self.quick.moves(), self.notices.moves(), self.pops.busy(), self.menus.busy(), self.bars.iter().any(|b| b.dock.busy && !b.dock.unseen()), self.moved, self.previews.busy(), self.keys.busy()], "taskbar": [self.taskbar.gone, self.bars.iter().map(|b| b.dock.hide.away).collect::<Vec<_>>()], "updates": self.updates.report(), "keys": self.keys.report(), "shortcut": self.shortcut, "tray": self.tray_report() }).to_string()); } }

    // ---- time ----

    fn busy(&self) -> bool { self.panels_busy() || self.previews.busy() || self.pops.busy() || self.menus.busy() || self.bars.iter().any(|b| b.dock.busy && !b.dock.unseen() || b.dock.hide.moves()) || self.moved || self.keys.busy() }
    fn petals(&self) -> bool { !self.quiet && !self.settings.look.still && (self.options_plays() || self.bars.iter().any(|b| b.top.moves()) || self.pops.moves()) }
    /// In a panel petals fall fast. In the line and the dock they only drift, and half as many steps look the same there.
    fn hurries(&self) -> bool { self.options_plays() || self.pops.moves() || self.shown.as_ref().is_some_and(|s| s.panel.moves()) }
    /// How long there is nothing to do.
    fn wait(&self) -> u32 {
        if self.busy() || self.petals() || win::waiting() { return 0; } let now = Instant::now(); let mut next = self.second; for t in [self.soon, self.respread, self.renet, self.pops.next(), self.next_notices(), self.quick.next_look(), self.previews.next(), self.next_edge(), self.keys.next()].into_iter().flatten().chain(self.timers.iter().map(|t| t.0)) { next = next.min(t); } if let Some(b) = self.next_blink() { next = next.min(b); } if self.menus.is_open() || self.panel_waits() { next = next.min(now + Duration::from_millis(30)); }
        next.saturating_duration_since(now).as_millis() as u32
    }
    fn turn(&mut self) {
        let now = Instant::now(); let due = |t: &mut Option<Instant>| if t.is_some_and(|t| t <= now) { *t = None; true } else { false };
        if due(&mut self.soon) { self.refresh(); } if due(&mut self.respread) { self.spread(); } if due(&mut self.renet) { self.net = status::network(); self.tell(); }
        while let Some(i) = self.timers.iter().position(|t| t.0 <= now) { let t = self.timers.remove(i); (t.1)(self); } self.popups_due(); self.previews_due(); self.quick_look(); if self.next_notices().is_some() { self.notices_due(); } self.watch_edge(); self.keys_due();
        if self.second <= now { self.second = now + Duration::from_millis(status::rest_of_second()); self.each_second(); }
        if self.menus.is_open() { let g = self.menus_screen(); self.menus.look(&self.settings.look, g.as_ref(), &self.studio); }
        self.panel_look(); let plays = self.petals(); let petals = plays && (now - self.petals).as_millis() >= if self.slow || !self.hurries() { 29 } else { 13 }; if petals { self.petals = now; self.painted += 1; }
        if !self.readied && self.began.elapsed().as_millis() > 1200 { self.readied = true; self.prepare(); }
        let blink = self.shown.as_ref().is_some_and(|s| s.which == Which::Search && s.panel.blink != (self.typed.elapsed().as_millis() / 530).is_multiple_of(2)); let busy = self.busy() || blink; if !busy && !petals { self.moved = false; if plays { self.hand_over(); } return; }
        let ms = (now - self.frame).as_secs_f32() * 1000.0; let ms = if ms > 60.0 { 8.0 } else { ms }; self.frame = now; let t = self.began.elapsed().as_secs_f64() % 864000.0; let look = &self.settings.look; let still = self.menus.is_open() || self.shown.is_some(); self.moved = false;
        self.menus.frame(ms, look.time); self.panels_frame(ms, t, petals); self.previews_frame(ms); self.popups_frame(ms, t, petals); self.hide_frame(ms); self.keys_frame(ms); let look = &self.settings.look;
        for b in &mut self.bars {
            if !b.top.covered { let lit = b.top.step(ms); self.moved |= lit; if lit { b.top.paint(t); } else if petals { b.top.petals(t); } }
            if !b.dock.unseen() { if b.dock.busy { b.dock.frame(ms, look, &self.studio, still, t); } else if petals && b.top.moves() { b.dock.paint(t, look.time, false); } }
        }
        self.cost += (now.elapsed().as_secs_f32() * 1000.0 - self.cost) * 0.05; self.hand_over();
    }
    /// Waits until the screen has taken the picture, so that every step is as long as the one before.
    fn hand_over(&mut self) { let since = Instant::now(); let there = self.lazy.is_none_or(|l| l < since) && unsafe { DwmFlush() }.is_ok(); if since.elapsed().as_millis() > 60 { self.lazy = Some(Instant::now() + Duration::from_millis(500)); /* with the screen off, Windows takes a quarter of a second for a picture */ } if !there || self.given.elapsed().as_millis() < 3 { std::thread::sleep(Duration::from_millis(8)); } self.given = Instant::now(); } // while the screen is off, Windows does not wait
    fn menus_screen(&self) -> Option<Ground> { let n: usize = self.menus.from.chars().next()?.to_digit(10)? as usize; Self::ground(&self.grounds, &self.bars.get(n)?.screen).cloned() }
    fn each_second(&mut self) {
        self.count += 1; winkey::beat(); self.keep_taskbar(); let free = self.shown.is_none() && !self.menus.is_open() && !self.bars.iter().any(|b| b.top.covered); self.updates_tick(free); self.told = true; let idle = status::idle() > 240; self.quiet = idle || status::battery().1; self.slow = self.basic || status::unplugged() || self.cost > if self.slow { 3.5 } else { 6.0 }; if !idle || self.count % 5 == 0 { self.refresh(); } self.parts_tick(false); self.tell(); self.popups_tick(); if idle { return; } self.quick_tick(); self.calendar_tick(); self.options_tick(); self.keys_tick(); if self.count % 4 == 0 { self.tray_tick(self.count % 12 == 0); } // a window can change screens without a word
        if self.count % 10 == 1 { self.worker.ask(Ask::Bin); let s = stamp(); if s != self.wallpaper { self.wallpaper = s; self.on(Event::Settings); } let d = status::today(); if d != self.day { self.day = d; self.settings.again(); self.restyle(); } }
    }
}

fn short(t: &str, most: usize) -> String { if t.chars().count() <= most { t.into() } else { format!("{}…", t.chars().take(most - 2).collect::<String>().trim_end()) } }
/// When Windows last put up another wallpaper.
fn stamp() -> Option<SystemTime> { std::fs::metadata(PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Themes\TranscodedWallpaper")).ok()?.modified().ok() }

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect(); let has = |n: &str| args.iter().any(|a| a == n); let after = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    match args.first().map(|a| a.as_str()) {
        Some("--start-guard") => { guard::launch(&args[1..]); return Ok(()); } Some("--guard") => { guard::run(&args[1..]); return Ok(()); } Some("--restore") => { taskbar::show(); return Ok(()); } Some("--swap") => { if let Some(p) = args.get(1).and_then(|p| p.parse().ok()) { installer::watch(p); } return Ok(()); }
        Some("--index") => std::process::exit(args.get(1).map_or(1, |f| files::renew(std::path::Path::new(f)))), Some("--look" | "--themes" | "--load") => std::process::exit(updates::helper(&args)), _ => {}
    }
    if has("--uninstall") || installer::is_setup(&args) { // clearbar-setup.exe is clearbar itself
        unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let remove = has("--uninstall");
        let code = if !has("--quiet") { installer::ask(remove) } else { match if remove { installer::remove(has("--all")) } else { installer::install() } { Ok(()) => 0, Err(e) => { installer::note(&place::data(), &format!("setup: {e}")); 1 } } }; std::process::exit(code);
    }
    let folder = after("--data").map(PathBuf::from).unwrap_or_else(place::folder); let log = folder.join("clearbar.log");
    std::panic::set_hook(Box::new(move |p| { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log) { let _ = writeln!(f, "{p}"); } }));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let quit = CreateEventW(None, false, false, w!("Local\\clearbar-quit"))?; let alone = GetLastError() != ERROR_ALREADY_EXISTS; if has("--quit") { if !alone { SetEvent(quit)?; } return Ok(()); } if !alone { return Ok(()); }
        let first = has("--first") || place::from() == place::From::Store && !Settings::known(&folder); let mut app = App::new(folder)?; if first { app.first_start(); } if let Some(v) = after("--skip") { app.settings.set("SkipVersion", v.into()); }
        app.keep_taskbar(); app.keys_on(); if place::from() == place::From::Setup { if has("--updated") { installer::settle(); } app.after(30_000, |_| installer::tidy()); }
        while !app.quit {
            if MsgWaitForMultipleObjectsEx(Some(&[quit]), app.wait(), QS_ALLINPUT, MWMO_INPUTAVAILABLE) == WAIT_OBJECT_0 { break; }
            let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } while let Some(e) = win::next() { app.on(e); } app.turn(); if std::mem::take(&mut app.told) { app.access_look(); }
        }
        app.release_taskbar(); app.popups_off(); app.tray_off(); app.menus.close(); app.previews.drop_all(); app.shown = None; app.bars.clear(); let _ = DestroyWindow(app.hub);
    }
    Ok(())
}

#[cfg(test)] mod tests {
    use super::*;
    /// Not a check but a measurement: cargo test --release how_long -- --ignored --nocapture
    #[test] #[ignore] fn how_long_drawing_takes() {
        win::register().unwrap(); let studio = Studio::new().unwrap(); let folder = std::env::temp_dir().join("clearbar-measure"); std::fs::create_dir_all(&folder).unwrap(); std::fs::write(folder.join("settings.json"), r#"{"Pack":"blossom","Glass":"Deep"}"#).unwrap(); let look = Settings::load(folder).look;
        let (w, h, k) = (1920, 28, 1.0); let field = glass::field(None, RECT { left: 0, top: 0, right: w, bottom: h }, look.ink, look.bar, h); let o = ornament::Ornament::new(look.pack.as_ref().unwrap(), &studio, w as f32, 28.0, k, 0.0); let style = studio::Style::plain(13.0, 0xFFFF_FFFF);
        let mut words = pix::Pix::default(); let mut s = win::Sheet::new("measure").unwrap(); s.x = -20000; s.size(w, h); let time = |what: &str, n: u32, f: &mut dyn FnMut(u32)| { let t = Instant::now(); for i in 0..n { f(i); } println!("{what}: {:.0} us", t.elapsed().as_secs_f64() * 1e6 / n as f64); };
        time("words", 200, &mut |i| words = studio.draw(w, h, k, |p| { p.text(&format!("Sun Dec 27 10:14:{i}"), 100.0, 14.0, &style); p.text("Desktop", 10.0, 14.0, &style); }));
        time("glass", 500, &mut |_| s.view().px.copy_from_slice(&field.px)); time("petals", 500, &mut |i| o.draw(&mut s.view(), 0.0, 0.0, w as f32, 0.0, i as f64 / 60.0)); time("words on it", 500, &mut |_| s.view().put(&words, 0, 0));
        time("to Windows, all", 300, &mut |_| s.show(1.0, None)); time("to Windows, a tenth", 300, &mut |_| s.show(1.0, Some(RECT { left: 0, top: 0, right: 192, bottom: 28 })));
        let mut d = win::Sheet::new("measure").unwrap(); d.x = -20000; d.size(800, 156); let r = pix::Round { x: 100.0, y: 84.0, w: 600.0, h: 64.0, r: 20.0 }; let f = glass::field(None, RECT { left: 0, top: 0, right: 800, bottom: 64 }, look.ink, look.bar, 64); let icon = pix::Pix { w: 69, h: 69, px: vec![0xFF80_8080; 69 * 69] };
        time("dock, clear", 500, &mut |_| d.view().clear()); time("dock, shadow", 500, &mut |_| d.view().shadow(r, 1.0)); let ends = pix::Ends::new(r, 1.0); time("dock, ready shadow", 500, &mut |_| d.view().ends(&ends, r)); time("dock, glass", 500, &mut |_| d.view().glass(&f, 84, r, 1.0)); time("dock, 12 grown icons", 300, &mut |_| for i in 0..12 { d.view().put_scaled(&icon, 20.3 + i as f32 * 60.0, 20.0, 60.0, 60.0, 1.0); });
        time("programs", 100, &mut |_| { Apps::default().refresh(); }); let mut sound = Sound::default(); time("sound", 200, &mut |_| { sound.read(); }); time("clock", 200, &mut |_| { status::clock(&look.clock); }); time("network", 20, &mut |_| { status::network(); });
    }
}
