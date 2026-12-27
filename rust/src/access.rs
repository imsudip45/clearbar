//! For screen readers and other aids: what is in our windows, with names and states, and a way to use it. Windows asks for it through UI
//! Automation. Nothing is put together until something asks.

#![allow(non_upper_case_globals)] // the names Windows gives them
use crate::{dock::Kind, options, panel::Hit, panels::Which, top::Item as Part, win::{self, Event}, App};
use std::{cell::{Cell, RefCell}, collections::HashMap, hash::{DefaultHasher, Hash, Hasher}};
use windows::{core::*, Win32::{Foundation::*, System::{Com::SAFEARRAY, Ole::*, Variant::*}, UI::Accessibility::*}};

#[derive(Clone, Debug)] pub enum Wish { Look, Press, Focus, Write(String), Set(i32) }
#[derive(Clone, PartialEq, Debug)] pub enum Role { Button, Line, Switch(bool), Choice(bool), Edit(Option<String>), Slider(i32) }
#[derive(Clone, PartialEq, Debug)] pub struct Node { pub id: i32, pub name: String, pub role: Role, pub at: RECT }
#[derive(Default)] pub struct Tree { pub name: String, pub panel: bool, pub nodes: Vec<Node>, pub focus: Option<i32> }

thread_local! { static TREES: RefCell<HashMap<isize, Tree>> = RefCell::default(); static ASKED: Cell<bool> = const { Cell::new(false) }; }
pub fn wanted() -> bool { ASKED.get() }
pub fn number(what: &str) -> i32 { let mut h = DefaultHasher::new(); what.hash(&mut h); (h.finish() as i32) & 0x3FFF_FFFF }

/// Windows asks a window of ours what is in it.
pub fn root(h: HWND, w: WPARAM, l: LPARAM) -> LRESULT { if !ASKED.replace(true) { win::tell(Event::Wish(0, 0, Wish::Look)); } let p: IRawElementProviderSimple = Root { window: h.0 as isize }.into(); unsafe { UiaReturnRawElementProvider(h, w, l, &p) } }
/// A window is going away.
pub fn forget(h: HWND) { if ASKED.get() && TREES.with(|t| t.borrow_mut().remove(&(h.0 as isize))).is_some() { unsafe { UiaReturnRawElementProvider(h, WPARAM(0), LPARAM(0), None); } } }
/// Takes the news, and tells those who listen what has changed.
fn put(h: HWND, new: Tree) {
    let window = h.0 as isize; let old = TREES.with(|t| t.borrow_mut().insert(window, Tree { name: new.name.clone(), panel: new.panel, nodes: new.nodes.clone(), focus: new.focus })).unwrap_or_default(); let item = |id| -> IRawElementProviderSimple { Item { window, id }.into() };
    unsafe {
        if old.nodes.len() != new.nodes.len() || old.nodes.iter().zip(&new.nodes).any(|(a, b)| a.id != b.id) { let r: IRawElementProviderSimple = Root { window }.into(); let _ = UiaRaiseStructureChangedEvent(&r, StructureChangeType_ChildrenInvalidated, std::ptr::null_mut(), 0); }
        for n in &new.nodes { let Some(o) = old.nodes.iter().find(|o| o.id == n.id) else { continue }; match (&o.role, &n.role) { (Role::Switch(a), Role::Switch(b)) if a != b => { let _ = UiaRaiseAutomationPropertyChangedEvent(&item(n.id), UIA_ToggleToggleStatePropertyId, &VARIANT::from(i32::from(*a)), &VARIANT::from(i32::from(*b))); } (Role::Choice(false), Role::Choice(true)) => { let _ = UiaRaiseAutomationEvent(&item(n.id), UIA_SelectionItem_ElementSelectedEventId); } _ => {} } }
        if let Some(f) = new.focus.filter(|f| old.focus != Some(*f)) { let _ = UiaRaiseAutomationEvent(&item(f), UIA_AutomationFocusChangedEventId); }
    }
}
/// Has something read out, such as a notification.
pub fn announce(h: HWND, text: &str) { if !ASKED.get() { return; } let r: IRawElementProviderSimple = Root { window: h.0 as isize }.into(); unsafe { let _ = UiaRaiseNotificationEvent(&r, NotificationKind_ItemAdded, NotificationProcessing_All, &BSTR::from(text), &BSTR::from("clearbar")); } }

fn gone() -> Error { Error::from_hresult(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32)) }
fn nothing<T>() -> Result<T> { Err(Error::empty()) }
fn with<T>(window: isize, f: impl FnOnce(&Tree) -> T) -> Result<T> { TREES.with(|t| t.try_borrow().ok().and_then(|t| t.get(&window).map(f))).ok_or_else(gone) }
fn node(window: isize, id: i32) -> Result<Node> { with(window, |t| t.nodes.iter().find(|n| n.id == id).cloned())?.ok_or_else(gone) }
fn has(r: &RECT, x: f64, y: f64) -> bool { x >= r.left as f64 && x < r.right as f64 && y >= r.top as f64 && y < r.bottom as f64 }

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot)] struct Root { window: isize }
#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IInvokeProvider, IToggleProvider, ISelectionItemProvider, IValueProvider, IRangeValueProvider)] struct Item { window: isize, id: i32 }

impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> { Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading) }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> { nothing() }
    fn GetPropertyValue(&self, p: UIA_PROPERTY_ID) -> Result<VARIANT> { let (name, panel) = with(self.window, |t| (t.name.clone(), t.panel)).unwrap_or_default(); Ok(match p { UIA_NamePropertyId if !name.is_empty() => VARIANT::from(BSTR::from(name)), UIA_ControlTypePropertyId => VARIANT::from(if panel { UIA_WindowControlTypeId.0 } else { UIA_ToolBarControlTypeId.0 }), _ => VARIANT::default() }) }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> { unsafe { UiaHostProviderFromHwnd(HWND(self.window as *mut _)) } }
}
impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, d: NavigateDirection) -> Result<IRawElementProviderFragment> { let id = with(self.window, |t| if d == NavigateDirection_FirstChild { t.nodes.first().map(|n| n.id) } else if d == NavigateDirection_LastChild { t.nodes.last().map(|n| n.id) } else { None }).unwrap_or(None); match id { Some(id) => Ok(Item { window: self.window, id }.into()), None => nothing() } }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> { Ok(std::ptr::null_mut()) }
    fn BoundingRectangle(&self) -> Result<UiaRect> { Ok(UiaRect::default()) } // Windows knows it from the window
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> { Ok(std::ptr::null_mut()) }
    fn SetFocus(&self) -> Result<()> { Ok(()) }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> { Ok(self.to_interface()) }
}
impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> { match with(self.window, |t| t.nodes.iter().rev().find(|n| has(&n.at, x, y)).map(|n| n.id)).unwrap_or(None) { Some(id) => Ok(Item { window: self.window, id }.into()), None => Ok(self.to_interface()) } }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> { match with(self.window, |t| t.focus).unwrap_or(None) { Some(id) => Ok(Item { window: self.window, id }.into()), None => nothing() } }
}
impl Item { fn wish(&self, w: Wish) -> Result<()> { node(self.window, self.id)?; win::tell(Event::Wish(self.window, self.id, w)); Ok(()) } }
impl IRawElementProviderSimple_Impl for Item_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> { Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading) }
    fn GetPatternProvider(&self, p: UIA_PATTERN_ID) -> Result<IUnknown> { let r = node(self.window, self.id)?.role; let there = match p { UIA_InvokePatternId => matches!(r, Role::Button | Role::Line), UIA_TogglePatternId => matches!(r, Role::Switch(_)), UIA_SelectionItemPatternId => matches!(r, Role::Choice(_)), UIA_ValuePatternId => matches!(r, Role::Edit(_)), UIA_RangeValuePatternId => matches!(r, Role::Slider(_)), _ => false }; if there { Ok(self.to_interface()) } else { nothing() } }
    fn GetPropertyValue(&self, p: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let n = node(self.window, self.id)?; let (panel, focus) = with(self.window, |t| (t.panel, t.focus == Some(self.id)))?; Ok(match p {
            UIA_NamePropertyId => VARIANT::from(BSTR::from(n.name)), UIA_ControlTypePropertyId => VARIANT::from(match n.role { Role::Button | Role::Switch(_) => UIA_ButtonControlTypeId, Role::Line => UIA_MenuItemControlTypeId, Role::Choice(_) => UIA_RadioButtonControlTypeId, Role::Edit(_) => UIA_EditControlTypeId, Role::Slider(_) => UIA_SliderControlTypeId }.0),
            UIA_IsKeyboardFocusablePropertyId => VARIANT::from(panel), UIA_HasKeyboardFocusPropertyId => VARIANT::from(focus), UIA_IsPasswordPropertyId => VARIANT::from(n.role == Role::Edit(None)), UIA_IsEnabledPropertyId | UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => VARIANT::from(true), UIA_AutomationIdPropertyId => VARIANT::from(BSTR::from(self.id.to_string())), _ => VARIANT::default() })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> { nothing() }
}
impl IRawElementProviderFragment_Impl for Item_Impl {
    fn Navigate(&self, d: NavigateDirection) -> Result<IRawElementProviderFragment> {
        if d == NavigateDirection_Parent { return Ok(Root { window: self.window }.into()); } let by = if d == NavigateDirection_NextSibling { 1 } else if d == NavigateDirection_PreviousSibling { -1 } else { return nothing() };
        match with(self.window, |t| { let i = t.nodes.iter().position(|n| n.id == self.id)? as i32 + by; t.nodes.get(usize::try_from(i).ok()?).map(|n| n.id) })? { Some(id) => Ok(Item { window: self.window, id }.into()), None => nothing() }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> { unsafe { let a = SafeArrayCreateVector(VT_I4, 0, 2); for (i, v) in [UiaAppendRuntimeId as i32, self.id].iter().enumerate() { SafeArrayPutElement(a, &(i as i32), v as *const _ as *const _)?; } Ok(a) } }
    fn BoundingRectangle(&self) -> Result<UiaRect> { let r = node(self.window, self.id)?.at; Ok(UiaRect { left: r.left as f64, top: r.top as f64, width: (r.right - r.left) as f64, height: (r.bottom - r.top) as f64 }) }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> { Ok(std::ptr::null_mut()) }
    fn SetFocus(&self) -> Result<()> { self.wish(Wish::Focus) }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> { Ok(Root { window: self.window }.into()) }
}
impl IInvokeProvider_Impl for Item_Impl { fn Invoke(&self) -> Result<()> { self.wish(Wish::Press) } }
impl IToggleProvider_Impl for Item_Impl { fn Toggle(&self) -> Result<()> { self.wish(Wish::Press) } fn ToggleState(&self) -> Result<ToggleState> { Ok(if node(self.window, self.id)?.role == Role::Switch(true) { ToggleState_On } else { ToggleState_Off }) } }
impl ISelectionItemProvider_Impl for Item_Impl { fn Select(&self) -> Result<()> { self.wish(Wish::Press) } fn AddToSelection(&self) -> Result<()> { self.wish(Wish::Press) } fn RemoveFromSelection(&self) -> Result<()> { Ok(()) } fn IsSelected(&self) -> Result<BOOL> { Ok((node(self.window, self.id)?.role == Role::Choice(true)).into()) } fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> { nothing() } }
impl IValueProvider_Impl for Item_Impl { fn SetValue(&self, v: &PCWSTR) -> Result<()> { self.wish(Wish::Write(unsafe { v.to_string() }.unwrap_or_default())) } fn Value(&self) -> Result<BSTR> { Ok(if let Role::Edit(Some(t)) = node(self.window, self.id)?.role { BSTR::from(t) } else { BSTR::new() }) } fn IsReadOnly(&self) -> Result<BOOL> { Ok(false.into()) } }
impl IRangeValueProvider_Impl for Item_Impl {
    fn SetValue(&self, v: f64) -> Result<()> { self.wish(Wish::Set(v.round().clamp(0.0, 100.0) as i32)) } fn Value(&self) -> Result<f64> { Ok(if let Role::Slider(v) = node(self.window, self.id)?.role { v as f64 } else { 0.0 }) } fn IsReadOnly(&self) -> Result<BOOL> { Ok(false.into()) }
    fn Maximum(&self) -> Result<f64> { Ok(100.0) } fn Minimum(&self) -> Result<f64> { Ok(0.0) } fn LargeChange(&self) -> Result<f64> { Ok(10.0) } fn SmallChange(&self) -> Result<f64> { Ok(2.0) }
}

// ---- what there is ----

fn item_number(i: Part) -> i32 { match i { Part::Tray(n) => 100 + n as i32, Part::Logo => 1, Part::More => 2, Part::Status => 3, Part::Search => 4, Part::Bell => 5, Part::Clock => 6, Part::Meter => 7, Part::Timer => 8 } }
fn hit_number(h: Hit) -> i32 { number(&format!("{h:?}")) }

impl App {
    fn item_name(&self, bar: usize, i: Part) -> String { let f = self.bars[bar].top.facts(); match i {
        Part::Logo => "clearbar menu".into(), Part::More => "Hidden icons".into(), Part::Meter => f.and_then(|f| f.meter).map_or(String::new(), |(c, m)| format!("Processor {c}%, memory {m}%")), Part::Timer => f.and_then(|f| f.timer.as_ref()).map_or(String::new(), |t| format!("Focus timer, {}", t.0)), Part::Search => "Search".into(), Part::Bell => if f.is_some_and(|f| f.unread) { "Notifications, new" } else { "Notifications" }.into(), Part::Clock => f.map_or(String::new(), |f| f.clock.iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join(" ")), Part::Tray(n) => self.tray.on_bar.get(n).and_then(|k| self.tray.find(k)).map_or(String::new(), |i| i.label()),
        Part::Status => { let mut t = String::from("Quick settings"); if let Some(f) = f { if let Some((p, on)) = f.battery { t += &format!(", battery {p}%{}", if on { ", charging" } else { "" }); } t += match f.net { crate::status::Net::Wifi => ", Wi-Fi connected", crate::status::Net::Cable => ", Ethernet connected", crate::status::Net::Off => ", not connected" }; if let Some((v, m)) = f.sound { t += &if m { ", muted".to_string() } else { format!(", volume {v}%") }; } } t }
    } }
    fn role(&self, which: Which, h: Hit) -> Role { match h {
        Hit::Query => Role::Edit(Some(self.search.edit.text())), Hit::Password => Role::Edit(None), Hit::Slide(n) => Role::Slider(self.slider(n)), Hit::Tab(_) | Hit::Choice(..) | Hit::Switch(_) if which == Which::Options => match self.options.state(h) { options::State::Plain => Role::Button, options::State::Switch(on) => Role::Switch(on), options::State::Choice(on) => Role::Choice(on) },
        Hit::Tile(i) | Hit::TileSwitch(i) if which == Which::Quick => self.quick.on(i, matches!(h, Hit::TileSwitch(_))).map_or(Role::Button, Role::Switch), Hit::Radio => Role::Switch(self.quick.radio()), Hit::Sort(n) => Role::Choice(self.monitor.by_memory == (n == 1)), _ => Role::Button
    } }
    /// Puts everything together anew, and lets go of windows that are gone.
    pub fn access_look(&mut self) {
        if !wanted() { return; } let mut all: Vec<(HWND, Tree)> = vec![];
        for (n, b) in self.bars.iter().enumerate() {
            all.push((b.top.sheet.window, Tree { name: "clearbar menu bar".into(), nodes: b.top.all().into_iter().map(|i| Node { id: item_number(i), name: self.item_name(n, i), role: Role::Button, at: b.top.at(i) }).collect(), ..Default::default() }));
            let state = |k: &Kind| if let Kind::App(k) = k { self.apps.find(k).map_or("", |a| if a.calls { ", needs attention" } else if a.running() { ", open" } else { "" }) } else { "" }; all.push((b.dock.sheet.window, Tree { name: "clearbar dock".into(), nodes: b.dock.kinds().into_iter().map(|(k, name)| Node { id: number(k.key()), name: format!("{name}{}", state(&k)), role: Role::Button, at: b.dock.bounds(&k) }).collect(), ..Default::default() }));
        }
        if let Some(s) = &self.shown {
            let chosen = if s.which == Which::Search && !self.search.edit.text().trim().is_empty() { Some(Hit::Row(self.search.chosen)) } else { None }; let own = match s.which { Which::Search => Some(Hit::Query), Which::Quick if self.quick.asks.is_some() => Some(Hit::Password), _ => None }; let hits = s.panel.all(); let focus = s.panel.focus.or(chosen).filter(|f| hits.iter().any(|h| h.0 == *f)).or(own);
            all.push((s.panel.sheet.window, Tree { name: s.which.name().into(), panel: true, focus: focus.map(hit_number), nodes: hits.into_iter().map(|(h, name)| Node { id: hit_number(h), name, role: self.role(s.which, h), at: s.panel.bounds(h) }).collect() }));
        }
        for (w, lines) in self.menus.named() { all.push((w, Tree { name: "Menu".into(), nodes: lines.into_iter().map(|(i, name, at)| Node { id: i as i32 + 1, name, role: Role::Line, at }).collect(), ..Default::default() })); }
        for (w, b) in self.keys.named() { all.push((w, Tree { name: "Window buttons".into(), nodes: b.into_iter().enumerate().map(|(i, (name, at))| Node { id: i as i32 + 1, name, role: Role::Button, at }).collect(), ..Default::default() })); }
        for t in self.pops.toasts() { all.push((t.sheet.window, Tree { name: "Notification".into(), nodes: t.all().into_iter().map(|(h, name)| Node { id: hit_number(h), name, role: Role::Button, at: t.bounds(h) }).collect(), ..Default::default() })); }
        TREES.with(|t| t.borrow_mut().retain(|w, _| all.iter().any(|a| a.0.0 as isize == *w))); for (w, t) in all { let same = TREES.with(|o| o.borrow().get(&(w.0 as isize)).is_some_and(|o| o.focus == t.focus && o.nodes == t.nodes)); if !same { put(w, t); } }
    }
    /// Does what a screen reader asked for.
    pub fn wish(&mut self, window: isize, id: i32, what: Wish) {
        let w = HWND(window as *mut _); if matches!(what, Wish::Look) { return; }
        if let Some(s) = &mut self.shown { if s.panel.sheet.window == w {
            let Some(h) = s.panel.all().into_iter().map(|a| a.0).find(|h| hit_number(*h) == id) else { return }; match (what, h) { (Wish::Focus, _) => { s.panel.focus = if matches!(h, Hit::Query | Hit::Password) { None } else { Some(h) }; s.panel.stale = true; s.panel.sheet.take_keyboard(); } (Wish::Press, Hit::Tray(i)) => { let (n, at) = (s.bar, s.panel.bounds(h)); self.press_tray(n, Err(i), win::Button::Left, at); } (Wish::Press, _) => self.press_on(h, false), (Wish::Write(t), _) => self.write(&t), (Wish::Set(v), Hit::Slide(n)) => { self.slide(n, v); self.settle(); } _ => {} } return;
        } }
        if !matches!(what, Wish::Press) { return; }
        if let Some((n, dock)) = self.whose(w) { if dock { if let Some((k, _)) = self.bars[n].dock.kinds().into_iter().find(|k| number(k.0.key()) == id) { self.click(n, &k); } } else if let Some(i) = self.bars[n].top.all().into_iter().find(|i| item_number(*i) == id) { if let Part::Tray(t) = i { let at = self.bars[n].top.at(i); self.press_tray(n, Ok(t), win::Button::Left, at); } else { self.press(n, i); } } return; }
        if let Some((_, y)) = self.menus.owns(w).then(|| self.menus.named()).into_iter().flatten().find(|m| m.0 == w).and_then(|m| m.1.into_iter().find(|l| l.0 as i32 + 1 == id)).map(|l| (l.0, (l.2.top + l.2.bottom) / 2)) { let top = { let mut r = RECT::default(); unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(w, &mut r); } r.top }; self.on(Event::Up(w, win::Button::Left, 40, y - top)); return; }
        if let Some(h) = self.keys.owns(w) { self.keys_press(h, id as usize - 1); return; } let Some(i) = self.on_toast(w) else { return }; let hits = self.pops.toasts().nth(i).map(|t| t.all()).unwrap_or_default(); if let Some(h) = hits.into_iter().find(|h| hit_number(h.0) == id) { self.toast_press(i, h.0); }
    }
}

#[cfg(test)] mod tests {
    use super::*;
    /// Asked through Windows' own side of it, the way a screen reader does.
    #[test] fn a_screen_reader_finds_names_and_states() { unsafe {
        use windows::Win32::System::Com::*; let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); TREES.with(|t| t.borrow_mut().insert(77, Tree { name: "Test".into(), panel: true, focus: Some(2), nodes: vec![Node { id: 1, name: "One".into(), role: Role::Switch(true), at: RECT { left: 10, top: 10, right: 20, bottom: 20 } }, Node { id: 2, name: "Two".into(), role: Role::Slider(40), at: RECT { left: 30, top: 10, right: 40, bottom: 20 } }] }));
        let r: IRawElementProviderFragment = Root { window: 77 }.into(); let first = r.Navigate(NavigateDirection_FirstChild).unwrap(); let s: IRawElementProviderSimple = first.cast().unwrap(); assert_eq!(BSTR::try_from(&s.GetPropertyValue(UIA_NamePropertyId).unwrap()).unwrap(), "One"); let t: IToggleProvider = s.GetPatternProvider(UIA_TogglePatternId).unwrap().cast().unwrap(); assert_eq!(t.ToggleState().unwrap(), ToggleState_On); assert!(s.GetPatternProvider(UIA_InvokePatternId).is_err());
        let second = first.Navigate(NavigateDirection_NextSibling).unwrap(); let v: IRangeValueProvider = second.cast::<IRawElementProviderSimple>().unwrap().GetPatternProvider(UIA_RangeValuePatternId).unwrap().cast().unwrap(); assert_eq!(v.Value().unwrap(), 40.0); assert!(second.Navigate(NavigateDirection_NextSibling).is_err()); assert!(second.Navigate(NavigateDirection_Parent).is_ok());
        let f = r.FragmentRoot().unwrap(); assert_eq!(f.GetFocus().unwrap().BoundingRectangle().unwrap().left, 30.0); assert_eq!(f.ElementProviderFromPoint(12.0, 12.0).unwrap().BoundingRectangle().unwrap().left, 10.0); let id = first.GetRuntimeId().unwrap(); assert_eq!(SafeArrayGetUBound(id, 1).unwrap(), 1); let _ = SafeArrayDestroy(id);
        t.Toggle().unwrap(); assert!(matches!(win::next(), Some(Event::Wish(77, 1, Wish::Press)))); TREES.with(|t| t.borrow_mut().clear()); assert!(t.ToggleState().is_err());
    } }
}
