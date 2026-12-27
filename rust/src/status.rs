//! What the line at the top tells: battery, network, sound, day and time.

use crate::theme::Clock;
use windows::{core::*, Win32::{Foundation::*, Globalization::*, Media::Audio::{Endpoints::*, *}, NetworkManagement::IpHelper::*, Networking::WinSock::*, System::{Com::*, Power::*, SystemInformation::*}, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::PostMessageW}}};

/// Percent and whether it charges. None on a computer without a battery. The second says that Windows is saving power.
pub fn battery() -> (Option<(i32, bool)>, bool) { let mut p = SYSTEM_POWER_STATUS::default(); if unsafe { GetSystemPowerStatus(&mut p) }.is_err() { return (None, false); } (if p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100 { Some((p.BatteryLifePercent as i32, p.ACLineStatus == 1)) } else { None }, p.SystemStatusFlag == 1) }
/// Whether the computer runs on its battery.
pub fn unplugged() -> bool { let mut p = SYSTEM_POWER_STATUS::default(); unsafe { GetSystemPowerStatus(&mut p) }.is_ok() && p.ACLineStatus == 0 }
pub fn battery_icon(percent: i32, charging: bool) -> u16 { let t = ((percent as f32 / 10.0).round() as u16).min(10); match (charging, t) { (true, 10) => 0xEA93, (true, 9) => 0xE83E, (true, t) => 0xE85A + t, (false, 10) => 0xE83F, (false, t) => 0xE850 + t } }

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Net { Wifi, Cable, Off }
impl Net { pub fn icon(self) -> u16 { match self { Net::Wifi => 0xE701, Net::Cable => 0xE839, Net::Off => 0xF384 } } }
pub fn network() -> Net { let all = adapters(); if all.iter().any(|a| a.1 == 71) { Net::Wifi } else if all.iter().any(|a| a.1 == 6) { Net::Cable } else { Net::Off } }
/// The numbers of the adapters that lead somewhere, by cable or Wi-Fi.
pub fn online() -> Vec<u32> { adapters().into_iter().filter(|a| matches!(a.1, 6 | 71)).map(|a| a.0).collect() }
fn adapters() -> Vec<(u32, u32)> { unsafe {
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER; let mut size = 16384u32; let mut room: Vec<u64>;
    loop { room = vec![0; size as usize / 8 + 1]; match GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, Some(room.as_mut_ptr() as *mut _), &mut size) { 0 => break, e if e == ERROR_BUFFER_OVERFLOW.0 && size < 1 << 20 => continue, _ => return vec![] } }
    let mut at = room.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH; let mut out = Vec::new();
    while let Some(a) = at.as_ref() { if a.OperStatus.0 == 1 && !a.FirstGatewayAddress.is_null() { out.push((if a.Anonymous1.Anonymous.IfIndex != 0 { a.Anonymous1.Anonymous.IfIndex } else { a.Ipv6IfIndex }, a.IfType)); } at = a.Next; }
    out
} }
/// Windows tells the window when a network comes or goes.
pub fn watch_network(hub: HWND) { unsafe extern "system" fn heard(to: *const core::ffi::c_void, _: *const MIB_IPINTERFACE_ROW, _: MIB_NOTIFICATION_TYPE) { unsafe { let _ = PostMessageW(Some(HWND(to as *mut _)), crate::win::NET, WPARAM(0), LPARAM(0)); } } let mut h = HANDLE::default(); unsafe { let _ = NotifyIpInterfaceChange(AF_UNSPEC, Some(heard), Some(hub.0 as *const _), 0, &mut h); } }

/// The speakers in use. Asked for again now and then, as others can take their place.
#[derive(Default)] pub struct Sound { all: Option<IMMDeviceEnumerator>, volume: Option<IAudioEndpointVolume>, asked: u64, /// The level that was asked for last, until the speakers have it.
    wish: Option<i32>, pub turn: u32 }
impl Sound {
    fn volume(&mut self) -> Option<&IAudioEndpointVolume> { unsafe {
        let now = GetTickCount64(); if self.volume.is_none() && now - self.asked > 2000 || now - self.asked > 10_000 {
            self.asked = now; if self.all.is_none() { self.all = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok(); }
            self.volume = self.all.as_ref().and_then(|a| a.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()).and_then(|d| d.Activate(CLSCTX_ALL, None).ok());
        }
        self.volume.as_ref()
    } }
    /// Percent, and whether it is silent.
    pub fn read(&mut self) -> Option<(i32, bool)> { let r = self.real(); match (r, self.wish) { (Some((_, m)), Some(w)) => Some((w, m)), _ => r } }
    fn real(&mut self) -> Option<(i32, bool)> { let v = self.volume()?; let r = unsafe { v.GetMasterVolumeLevelScalar().and_then(|l| Ok(((l * 100.0).round() as i32, v.GetMute()?.as_bool()))) }; if r.is_err() { self.volume = None; } r.ok() }
    pub fn set(&mut self, percent: i32) { self.wish = Some(percent.clamp(0, 100)); self.turn += 1; self.put(percent); }
    /// Some speakers lose a level that follows closely on another. True if it was lost, and has been asked for again.
    pub fn check(&mut self, last: bool) -> bool { let Some(w) = self.wish else { return false }; let lost = self.real().is_some_and(|r| r.0 != w); if lost { self.put(w); } if !lost || last { self.wish = None; } lost && !last }
    fn put(&mut self, percent: i32) { if self.volume().is_some() { if let Some(v) = &self.volume { unsafe { let _ = v.SetMasterVolumeLevelScalar(percent.clamp(0, 100) as f32 / 100.0, std::ptr::null()); } } } }
    pub fn mute(&mut self, on: bool) { if self.volume().is_some() { if let Some(v) = &self.volume { unsafe { let _ = v.SetMute(on, std::ptr::null()); } } } }
    /// Another device may be in use now.
    pub fn again(&mut self) { self.volume = None; self.asked = 0; }
}
pub fn sound_icon(s: Option<(i32, bool)>) -> u16 { match s { None | Some((_, true)) => 0xE74F, Some((0, _)) => 0xE992, Some((..34, _)) => 0xE993, Some((..67, _)) => 0xE994, _ => 0xE995 } }

/// How long nobody has touched the computer, in seconds.
pub fn idle() -> u32 { let mut i = LASTINPUTINFO { cbSize: 8, dwTime: 0 }; unsafe { if GetLastInputInfo(&mut i).as_bool() { GetTickCount().wrapping_sub(i.dwTime) / 1000 } else { 0 } } }

pub fn today() -> String { let t = unsafe { GetLocalTime() }; format!("{:02}-{:02}", t.wMonth, t.wDay) }
/// Milliseconds until the next second.
pub fn rest_of_second() -> u64 { 1000 - unsafe { GetLocalTime() }.wMilliseconds.min(999) as u64 + 15 }

pub fn date(t: &SYSTEMTIME, form: Option<&str>) -> String { let mut b = [0u16; 80]; let f = form.map(HSTRING::from); let n = unsafe { match &f { Some(f) => GetDateFormatEx(PCWSTR::null(), ENUM_DATE_FORMATS_FLAGS(0), Some(t), f, Some(&mut b), PCWSTR::null()), None => GetDateFormatEx(PCWSTR::null(), DATE_SHORTDATE, Some(t), PCWSTR::null(), Some(&mut b), PCWSTR::null()) } }; String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]) }
fn time(t: &SYSTEMTIME, form: &str) -> String { let mut b = [0u16; 80]; let n = unsafe { GetTimeFormatEx(PCWSTR::null(), TIME_FORMAT_FLAGS(0), Some(t), &HSTRING::from(form), Some(&mut b)) }; String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]) }
/// When a file was used, in few words.
pub fn when(filetime: u64) -> String { unsafe {
    use windows::Win32::System::Time::*; let ft = FILETIME { dwLowDateTime: filetime as u32, dwHighDateTime: (filetime >> 32) as u32 }; let (mut utc, mut t) = (SYSTEMTIME::default(), SYSTEMTIME::default()); if FileTimeToSystemTime(&ft, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut t).is_err() { return String::new(); }
    let now = GetLocalTime(); let (a, b) = (day_number(&t), day_number(&now)); if a == b { time(&t, if whole_day() { "HH:mm" } else { "h:mm tt" }) } else if a + 1 == b { "Yesterday".into() } else { date(&t, Some("d MMMM")) }
} }
/// Whether Windows was told to show no animations.
pub fn still() -> bool { let mut on = windows::core::BOOL(1); unsafe { use windows::Win32::UI::WindowsAndMessaging::*; let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); } !on.as_bool() }
/// The clock time in the short form Windows is set to.
pub fn short_time(t: &SYSTEMTIME) -> String { time(t, if whole_day() { "HH:mm" } else { "h:mm tt" }) }
pub fn local(filetime: u64) -> Option<SYSTEMTIME> { unsafe { use windows::Win32::System::Time::*; let ft = FILETIME { dwLowDateTime: filetime as u32, dwHighDateTime: (filetime >> 32) as u32 }; let (mut utc, mut t) = (SYSTEMTIME::default(), SYSTEMTIME::default()); FileTimeToSystemTime(&ft, &mut utc).ok()?; SystemTimeToTzSpecificLocalTime(None, &utc, &mut t).ok()?; Some(t) } }
pub fn now_filetime() -> u64 { let f = unsafe { GetSystemTimeAsFileTime() }; (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64 }
/// How long ago something was, in few words.
pub fn ago(filetime: u64) -> String { ago_from(filetime, now_filetime(), &unsafe { GetLocalTime() }) }
fn ago_from(then: u64, now: u64, today: &SYSTEMTIME) -> String { let minutes = now.saturating_sub(then) / 600_000_000; if minutes < 1 { return "now".into(); } if minutes < 60 { return format!("{minutes} min"); } let Some(t) = local(then) else { return String::new() }; if day_number(&t) == day_number(today) { short_time(&t) } else { date(&t, Some(if minutes < 6 * 1440 { "dddd" } else { "d MMM" })) } }
/// 0 is a Monday.
pub fn first_weekday() -> i64 { let mut b = [0u16; 4]; unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_IFIRSTDAYOFWEEK, Some(&mut b)) }; (b[0] as i64 - 48).clamp(0, 6) }
pub fn weekday(t: &SYSTEMTIME) -> i64 { (day_number(t) + 1).rem_euclid(7) }
pub fn day_number(t: &SYSTEMTIME) -> i64 { let (y, m, d) = (t.wYear as i64, t.wMonth as i64, t.wDay as i64); let (y, m) = if m < 3 { (y - 1, m + 12) } else { (y, m) }; 365 * y + y / 4 - y / 100 + y / 400 + (153 * (m - 3) + 2) / 5 + d }
fn whole_day() -> bool { let mut b = [0u16; 80]; let n = unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_SSHORTTIME, Some(&mut b)) }; b[..n.max(0) as usize].contains(&(b'H' as u16)) }

/// Day, date and time the way they were chosen. Those left out are empty.
pub fn clock(c: &Clock) -> [String; 3] {
    let t = unsafe { GetLocalTime() }; let whole = c.hours == "24" || c.hours != "12" && whole_day();
    let day = match c.day.as_str() { "Off" => String::new(), "Full" => date(&t, Some("dddd")), _ => date(&t, Some("ddd")) };
    let m = c.month_first; let day_of = match c.date.as_str() { "Off" => String::new(), "Short" => date(&t, Some(if m { "MMM d" } else { "d MMM" })), "Year" => date(&t, Some(if m { "MMM d, yyyy" } else { "d MMM yyyy" })), "Numbers" => date(&t, None), _ => date(&t, Some(if m { "MMMM d" } else { "d MMMM" })) };
    let mut now = time(&t, if whole { "HH:mm" } else { "h:mm" }); if c.seconds { now += &format!(":{:02}", t.wSecond); }
    if !whole && c.half { let half = time(&t, "tt"); now += " "; now += if !half.is_empty() { &half } else if t.wHour < 12 { "AM" } else { "PM" }; }
    [day, day_of, now]
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn days_follow_each_other() { let n = |y, m, d| day_number(&SYSTEMTIME { wYear: y, wMonth: m, wDay: d, ..Default::default() }); assert_eq!(n(2026, 1, 1) - n(2025, 12, 31), 1); assert_eq!(n(2024, 3, 1) - n(2024, 2, 28), 2); assert_eq!(n(2026, 3, 1) - n(2026, 2, 28), 1); }
    #[test] fn days_of_the_week() { let n = |y, m, d| weekday(&SYSTEMTIME { wYear: y, wMonth: m, wDay: d, ..Default::default() }); assert_eq!((n(2026, 12, 27), n(2026, 12, 28), n(2024, 2, 29)), (6, 0, 3)); }
    #[test] fn how_long_ago() { let t = SYSTEMTIME::default(); let m = 600_000_000u64; let now = 133_000_000_000_000_000; assert_eq!(ago_from(now - m / 2, now, &t), "now"); assert_eq!(ago_from(now + m, now, &t), "now"); assert_eq!(ago_from(now - 59 * m, now, &t), "59 min"); }
    #[test] fn icons_follow_the_level() { assert_eq!(battery_icon(100, false), 0xE83F); assert_eq!(battery_icon(4, false), 0xE850); assert_eq!(battery_icon(55, true), 0xE860); assert_eq!(sound_icon(Some((0, false))), 0xE992); assert_eq!(sound_icon(Some((50, true))), 0xE74F); assert_eq!(sound_icon(Some((100, false))), 0xE995); }
}
