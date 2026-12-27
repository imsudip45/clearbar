//! Our windows. What happens to them is written down and dealt with afterwards, one thing at a time, so nothing ever gets in the way of anything else.

use crate::{pix::View, screens::CALL, studio::Memory};
use std::{cell::RefCell, collections::VecDeque};
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::*, System::{LibraryLoader::GetModuleHandleW, Power::*}, UI::{Controls::WM_MOUSELEAVE, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}};

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Button { Left, Right, Middle }
#[derive(Clone, Debug)] pub enum Event {
    Move(HWND, i32, i32), Leave(HWND), Down(HWND, Button, i32, i32), Up(HWND, Button, i32, i32), Wheel(HWND, i32),
    /// A key went down, a letter was typed, the keyboard went elsewhere, a shortcut was pressed.
    Key(HWND, u16), Letter(HWND, u16), Lost(HWND), Shortcut(i32),
    /// A program window came, went, or came to the front.
    Windows, Flash(isize), /// Something happened to a window whose buttons we may have covered.
    Frame(isize, u32), /// A screen reader wants something pressed, moved to, written, or set.
    Wish(isize, i32, crate::access::Wish),
    /// A window that may be one of those we put something else in place of, and how bright the screen is now.
    Seen(HWND), Light(i32),
    /// From Windows, about the strips it keeps free.
    Strips, Explorer, Screens, Settings, Net, Done, Quit, Report,
}
#[derive(Clone, Copy, PartialEq)] pub enum Cursor { Arrow, Hand, Text }
thread_local! { static CURSOR: std::cell::Cell<Cursor> = const { std::cell::Cell::new(Cursor::Arrow) }; static QUEUE: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) }; static WORDS: (u32, u32) = unsafe { (RegisterWindowMessageW(w!("SHELLHOOK")), RegisterWindowMessageW(w!("TaskbarCreated"))) }; }
pub fn cursor(c: Cursor) { CURSOR.with(|n| if n.replace(c) != c { set_cursor(c); }); }
fn set_cursor(c: Cursor) { unsafe { if let Ok(c) = LoadCursorW(None, match c { Cursor::Arrow => IDC_ARROW, Cursor::Hand => IDC_HAND, Cursor::Text => IDC_IBEAM }) { SetCursor(Some(c)); } } }
pub fn tell(e: Event) { QUEUE.with(|q| q.borrow_mut().push_back(e)); }
/// Something happened while Windows was being asked something else.
pub fn waiting() -> bool { QUEUE.with(|q| !q.borrow().is_empty()) }
pub fn next() -> Option<Event> { QUEUE.with(|q| q.borrow_mut().pop_front()) }
const LIGHT: GUID = GUID::from_u128(0xaded5e82_b909_4619_9949_f5d71dac0bcb);
/// Asks Windows to say when the brightness of the screen changes.
pub fn watch_light(h: HWND) { unsafe { let _ = RegisterPowerSettingNotification(HANDLE(h.0), &LIGHT, DEVICE_NOTIFY_WINDOW_HANDLE); } }
/// Goes on telling where the pointer is after it has left the window, until the button is let go.
pub fn hold_pointer(h: Option<HWND>) { unsafe { match h { Some(h) => { SetCapture(h); } None => { let _ = ReleaseCapture(); } } } }
pub const DONE: u32 = WM_APP + 1; pub const NET: u32 = WM_APP + 3; pub const REPORT: u32 = WM_APP + 9;

unsafe extern "system" fn hear(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let at = || ((l.0 & 0xFFFF) as i16 as i32, ((l.0 >> 16) & 0xFFFF) as i16 as i32);
    match m {
        WM_SETCURSOR if l.0 & 0xFFFF == HTCLIENT as isize => { set_cursor(CURSOR.with(|c| c.get())); return LRESULT(1); }
        WM_KEYDOWN => { tell(Event::Key(h, w.0 as u16)); return LRESULT(0); }
        WM_CHAR => { tell(Event::Letter(h, w.0 as u16)); return LRESULT(0); }
        WM_ACTIVATE if w.0 & 0xFFFF == 0 => tell(Event::Lost(h)),
        WM_HOTKEY => tell(Event::Shortcut(w.0 as i32)),
        WM_POWERBROADCAST if w.0 == 0x8013 && l.0 != 0 => { let s = unsafe { &*(l.0 as *const POWERBROADCAST_SETTING) }; if s.PowerSetting == LIGHT && s.DataLength >= 4 { tell(Event::Light(unsafe { std::ptr::read_unaligned(s.Data.as_ptr() as *const i32) })); } }
        WM_MOUSEACTIVATE if unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32 & WS_EX_NOACTIVATE.0 == 0 => return LRESULT(MA_ACTIVATE as isize),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize), // take the click, never the focus
        WM_MOUSEMOVE => { let (x, y) = at(); tell(Event::Move(h, x, y)); }
        WM_MOUSELEAVE => tell(Event::Leave(h)),
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => { tell(Event::Down(h, match m { WM_LBUTTONDOWN => Button::Left, WM_RBUTTONDOWN => Button::Right, _ => Button::Middle }, at().0, at().1)); }
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => { let (x, y) = at(); tell(Event::Up(h, match m { WM_LBUTTONUP => Button::Left, WM_RBUTTONUP => Button::Right, _ => Button::Middle }, x, y)); }
        WM_MOUSEWHEEL => tell(Event::Wheel(h, ((w.0 >> 16) & 0xFFFF) as i16 as i32)),
        WM_DISPLAYCHANGE | WM_DPICHANGED => tell(Event::Screens),
        WM_SETTINGCHANGE if w.0 == 0x14 => tell(Event::Settings),
        WM_ENDSESSION if w.0 != 0 => tell(Event::Quit),
        WM_GETOBJECT if l.0 as i32 == windows::Win32::UI::Accessibility::UiaRootObjectId => return crate::access::root(h, w, l),
        WM_CLOSE => return LRESULT(0),
        CALL => tell(Event::Strips), DONE => tell(Event::Done), NET => tell(Event::Net), REPORT => tell(Event::Report),
        _ => { let (shell, explorer) = WORDS.with(|w| *w); if m == shell && w.0 == 0x8006 { tell(Event::Flash(l.0)); } else if m == explorer { tell(Event::Explorer); } }
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

pub fn register() -> Result<()> { unsafe {
    let c = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(hear), hInstance: GetModuleHandleW(None)?.into(), hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: w!("clearbar"), ..Default::default() };
    if RegisterClassExW(&c) == 0 { return Err(Error::from_thread()); } Ok(())
} }
/// A window nobody sees, for what Windows tells everyone.
pub fn hub() -> Result<HWND> { unsafe { CreateWindowExW(WS_EX_TOOLWINDOW, w!("clearbar"), w!("clearbar hub"), WS_POPUP, 0, 0, 0, 0, None, None, Some(GetModuleHandleW(None)?.into()), None) } }

/// A window with a picture of any shape. Clicks on its clear parts go to what lies below.
pub struct Sheet { pub window: HWND, memory: Memory, pub x: i32, pub y: i32, shown: bool, /// So many of its lowest rows do not show: it has slid down, behind the edge it stands on.
    pub down: i32, pub fade: f32 }
impl Sheet {
    pub fn new(title: &str) -> Result<Sheet> { Self::make(title, WS_EX_NOACTIVATE | WS_EX_TOPMOST) }
    /// One that lies among the windows of programs.
    pub fn among(title: &str) -> Result<Sheet> { Self::make(title, WS_EX_NOACTIVATE) }
    /// One that takes the keyboard.
    pub fn focused(title: &str) -> Result<Sheet> { Self::make(title, WS_EX_TOPMOST) }
    fn make(title: &str, more: WINDOW_EX_STYLE) -> Result<Sheet> { unsafe {
        let window = CreateWindowExW(WS_EX_LAYERED | more | WS_EX_TOOLWINDOW, w!("clearbar"), &HSTRING::from(title), WS_POPUP, 0, 0, 1, 1, None, None, Some(GetModuleHandleW(None)?.into()), None)?;
        Ok(Sheet { window, memory: Memory::new(1, 1)?, x: 0, y: 0, shown: false, down: 0, fade: 1.0 })
    } }
    /// The pointer goes through it, to what lies below.
    pub fn through(&self) { unsafe { SetWindowLongPtrW(self.window, GWL_EXSTYLE, GetWindowLongPtrW(self.window, GWL_EXSTYLE) | WS_EX_TRANSPARENT.0 as isize); } }
    pub fn size(&mut self, w: i32, h: i32) { if (self.memory.w, self.memory.h) != (w, h) { if let Ok(m) = Memory::new(w, h) { self.memory = m; } } }
    pub fn wide(&self) -> i32 { self.memory.w } pub fn tall(&self) -> i32 { self.memory.h }
    pub fn view(&mut self) -> View<'_> { let (w, h) = (self.memory.w, self.memory.h); View { w, h, px: self.memory.px() } }
    /// Gives the picture to Windows, all of it or the part that is new.
    pub fn show(&mut self, opacity: f32, part: Option<RECT>) { unsafe {
        let _ = GdiFlush(); let (at, size, from) = (POINT { x: self.x, y: self.y + self.down }, SIZE { cx: self.memory.w, cy: (self.memory.h - self.down).max(1) }, POINT::default()); let part = part.filter(|_| self.down == 0);
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: ((opacity * self.fade).clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
        let mut i = UPDATELAYEREDWINDOWINFO { cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32, pptDst: &at, psize: &size, hdcSrc: self.memory.dc, pptSrc: &from, pblend: &blend, dwFlags: ULW_ALPHA, ..Default::default() }; if let Some(p) = &part { i.prcDirty = p; }
        let _ = UpdateLayeredWindowIndirect(self.window, &i); if !self.shown { self.shown = true; let _ = ShowWindow(self.window, SW_SHOWNOACTIVATE); }
    } }
    /// For looking at it.
    #[cfg(test)] pub fn save(&mut self, name: &str) { let v = self.view(); let (w, h) = (v.w as u32, v.h as u32); let mut f = Vec::new(); f.extend(b"BM"); for n in [w * h * 4 + 54, 0, 54, 40, w, h.wrapping_neg(), 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend(n.to_le_bytes()); } for c in v.px.iter() { f.extend(c.to_le_bytes()); } let folder = std::env::temp_dir().join("clearbar-pictures"); std::fs::create_dir_all(&folder).unwrap(); std::fs::write(folder.join(name), f).unwrap(); }
    pub fn hide(&mut self) { if self.shown { self.shown = false; unsafe { let _ = ShowWindow(self.window, SW_HIDE); } } }
    /// In front of everything, or behind a program that fills the screen.
    pub fn front(&self, yes: bool) { unsafe { let _ = SetWindowPos(self.window, Some(if yes { HWND_TOPMOST } else { HWND_BOTTOM }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
    /// The taskbar of Windows sometimes does not let go of the keyboard. Together with its thread, for this one moment, it works all the same. Not with a window that hangs, as we would hang with it.
    pub fn take_keyboard(&self) { unsafe {
        use windows::Win32::System::Threading::*; let _ = SetForegroundWindow(self.window); let front = GetForegroundWindow();
        if front != self.window && !front.is_invalid() && !IsHungAppWindow(front).as_bool() { let (own, theirs) = (GetCurrentThreadId(), GetWindowThreadProcessId(front, None)); if own != theirs && AttachThreadInput(own, theirs, true).as_bool() { let _ = SetForegroundWindow(self.window); let _ = AttachThreadInput(own, theirs, false); } }
        let _ = SetFocus(Some(self.window));
    } }
    /// Where the window of an input method, such as for Japanese, belongs.
    pub fn writes_at(&self, x: i32, y: i32) { use windows::Win32::UI::Input::Ime::*; unsafe { let c = ImmGetContext(self.window); if !c.is_invalid() { let _ = ImmSetCompositionWindow(c, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x, y }, ..Default::default() }); let _ = ImmReleaseContext(self.window, c); } } }
    /// Asks to be told when the pointer leaves.
    pub fn watch(&self) { unsafe { let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.window, dwHoverTime: 0 }); } }
}
impl Drop for Sheet { fn drop(&mut self) { crate::access::forget(self.window); unsafe { let _ = DestroyWindow(self.window); } } }
