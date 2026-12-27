//! Wi-Fi and Bluetooth: their switches, the networks and the devices. Passwords go straight to Windows, which keeps them. clearbar does not.
//! All of this takes a moment, so none of it runs where the drawing is done.

use std::{sync::{Condvar, Mutex}, time::Duration};
use windows::{core::*, Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState}, Win32::{Devices::Bluetooth::*, Foundation::*, NetworkManagement::WiFi::*, Networking::NetworkListManager::*, System::Com::*}};

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Kind { Wifi, Bluetooth }
fn radio(k: Kind) -> Option<Radio> { let want = if k == Kind::Wifi { RadioKind::WiFi } else { RadioKind::Bluetooth }; Radio::GetRadiosAsync().ok()?.join().ok()?.into_iter().find(|r| r.Kind() == Ok(want)) }
/// On or off. Nothing when there is no such radio, or it is switched off in hardware.
pub fn is_on(k: Kind) -> Option<bool> { match radio(k)?.State().ok()? { RadioState::On => Some(true), RadioState::Off => Some(false), _ => None } }
/// Whether Windows allowed it.
pub fn switch(k: Kind, on: bool) -> bool { radio(k).and_then(|r| r.SetStateAsync(if on { RadioState::On } else { RadioState::Off }).ok()?.join().ok()) == Some(RadioAccessStatus::Allowed) }

// ---- Wi-Fi ----

const OWE: i32 = 10;
#[derive(Clone, PartialEq, Debug, Default)] pub struct Network { pub name: String, pub profile: String, pub signal: u32, pub security: i32, pub near: bool }
impl Network {
    pub fn saved(&self) -> bool { !self.profile.is_empty() }
    pub fn locked(&self) -> bool { self.security > 1 && self.security != OWE }
    /// Needs a user name, a certificate or the like. Only Windows' own page asks for these.
    pub fn work(&self) -> bool { matches!(self.security, 3 | 6 | 8 | 11) }
}
/// Windows tells the names of networks nearby only while location is switched on.
#[derive(Clone, PartialEq, Debug, Default)] pub struct Wifi { pub card: bool, pub needs_location: bool, pub connected: Option<String>, pub networks: Vec<Network> }

struct Client(HANDLE, GUID, WLAN_INTERFACE_STATE);
impl Client { fn open() -> Option<Client> { unsafe {
    let (mut v, mut h) = (0, HANDLE::default()); if WlanOpenHandle(2, None, &mut v, &mut h) != 0 { return None; } let mut list = std::ptr::null_mut(); let mut c = Client(h, GUID::zeroed(), wlan_interface_state_disconnected); if WlanEnumInterfaces(h, None, &mut list) != 0 { return None; }
    let found = (*list).dwNumberOfItems > 0; if found { let i = &(*list).InterfaceInfo[0]; (c.1, c.2) = (i.InterfaceGuid, i.isState); } WlanFreeMemory(list as *const _); if found { Some(c) } else { None }
} } }
impl Drop for Client { fn drop(&mut self) { unsafe { WlanCloseHandle(self.0, None); } } }
fn wide(t: &[u16]) -> String { String::from_utf16_lossy(&t[..t.iter().position(|&c| c == 0).unwrap_or(t.len())]) }

pub fn scan() { if let Some(c) = Client::open() { unsafe { WlanScan(c.0, &c.1, None, None, None); } } }
pub fn wifi() -> Wifi { unsafe {
    let Some(c) = Client::open() else { return Wifi::default() }; let mut connected = if c.2 == wlan_interface_state_connected { Some(name_of_connection()) } else { None }; let mut all = Vec::new(); let mut list = std::ptr::null_mut(); let result = WlanGetAvailableNetworkList(c.0, &c.1, 0, None, &mut list);
    if result == 0 { for n in std::slice::from_raw_parts((*list).Network.as_ptr(), (*list).dwNumberOfItems as usize) {
        let s = &n.dot11Ssid; let name = String::from_utf8_lossy(&s.ucSSID[..s.uSSIDLength.min(32) as usize]).to_string(); if name.is_empty() { continue; } // hidden
        if n.dwFlags & 1 != 0 { connected = Some(name.clone()); } all.push(Network { name, profile: wide(&n.strProfileName), signal: n.wlanSignalQuality, security: n.dot11DefaultAuthAlgorithm.0, near: true });
    } WlanFreeMemory(list as *const _); } else { for p in profiles(&c) { all.push(Network { name: p.clone(), profile: p, ..Default::default() }); } } // better than nothing where the ones nearby are kept from us
    Wifi { card: true, needs_location: result == ERROR_ACCESS_DENIED.0, networks: tidy(all, connected.as_deref()), connected }
} }
/// A network with a saved profile is reported twice: with it and without.
fn tidy(mut all: Vec<Network>, connected: Option<&str>) -> Vec<Network> {
    all.sort_by_key(|n| (!n.saved(), std::cmp::Reverse(n.signal))); let mut out: Vec<Network> = Vec::new(); for n in all { if !out.iter().any(|o| o.name == n.name) { out.push(n); } } out.sort_by_key(|n| (Some(n.name.as_str()) != connected, !n.near, std::cmp::Reverse(n.signal))); out
}
fn profiles(c: &Client) -> Vec<String> { unsafe { let mut list = std::ptr::null_mut(); if WlanGetProfileList(c.0, &c.1, None, &mut list) != 0 { return vec![]; } let out = std::slice::from_raw_parts((*list).ProfileInfo.as_ptr(), (*list).dwNumberOfItems as usize).iter().map(|p| wide(&p.strProfileName)).filter(|n| !n.is_empty()).collect(); WlanFreeMemory(list as *const _); out } }
/// The name Windows shows for the network in use. It needs no location.
fn name_of_connection() -> String { unsafe { let ask = || -> Result<String> { let m: INetworkListManager = CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL)?; let mut one = [None]; m.GetNetworks(NLM_ENUM_NETWORK_CONNECTED)?.Next(&mut one, None)?; Ok(String::from_utf16_lossy(&one[0].as_ref().ok_or(E_FAIL)?.GetName()?)) }; ask().unwrap_or_else(|_| "Connected".into()) } }

pub fn disconnect() { if let Some(c) = Client::open() { unsafe { WlanDisconnect(c.0, &c.1, None); } } }
pub fn forget(profile: &str) { if let Some(c) = Client::open() { unsafe { WlanDeleteProfile(c.0, &c.1, &HSTRING::from(profile), None); } } }

type Heard = (Mutex<Option<u32>>, Condvar);
unsafe extern "system" fn heard(data: *mut L2_NOTIFICATION_DATA, to: *mut core::ffi::c_void) { unsafe {
    let d = &*data; if d.NotificationSource.0 != 8 || !matches!(d.NotificationCode, 10 | 11) || d.pData.is_null() || (d.dwDataSize as usize) < 564 { return; } // connections: done, or given up
    let to = &*(to as *const Heard); if let Ok(mut r) = to.0.lock() { *r = Some((*(d.pData as *const WLAN_CONNECTION_NOTIFICATION_DATA)).wlanReasonCode); } to.1.notify_all();
} }
/// Nothing when it worked, else a few words about why not. Takes up to 20 seconds.
pub fn connect(n: &Network, password: Option<&str>) -> Option<&'static str> { unsafe {
    let Some(c) = Client::open() else { return Some("No Wi-Fi adapter found") }; let made = password.is_some() || !n.saved(); let profile = HSTRING::from(if made { &n.name } else { &n.profile });
    if made { let xml = HSTRING::from(xml(n, password)); let mut why = 0; let mut r = WlanSetProfile(c.0, &c.1, 0, &xml, PCWSTR::null(), true, None, &mut why); if r == ERROR_ACCESS_DENIED.0 { r = WlanSetProfile(c.0, &c.1, WLAN_PROFILE_USER, &xml, PCWSTR::null(), true, None, &mut why); } if r != 0 { return Some("Incorrect password"); } } // too short, for one
    let done: Heard = Default::default(); let to = Some(&done as *const Heard as *const _); WlanRegisterNotification(c.0, WLAN_NOTIFICATION_SOURCES(8), true, Some(heard), to, None, None);
    let p = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(profile.as_ptr()), dot11BssType: dot11_BSS_type_infrastructure, ..Default::default() };
    let reason = if WlanConnect(c.0, &c.1, &p, None) != 0 { None } else { done.0.lock().ok().and_then(|g| done.1.wait_timeout_while(g, Duration::from_secs(20), |r| r.is_none()).ok()).and_then(|r| *r.0) };
    WlanRegisterNotification(c.0, WLAN_NOTIFICATION_SOURCES(0), true, None, None, None, None); if reason == Some(0) { return None; }
    if made && !n.saved() { WlanDeleteProfile(c.0, &c.1, &profile, None); } Some(if made && n.locked() { "Unable to connect. Check the password." } else { "Unable to connect" }) // leave nothing behind that does not work
} }
fn escape(t: &str) -> String { t.chars().map(|c| match c { '&' => "&amp;".into(), '<' => "&lt;".into(), '>' => "&gt;".into(), '"' => "&quot;".into(), '\'' => "&apos;".into(), c => c.to_string() }).collect() }
fn xml(n: &Network, password: Option<&str>) -> String {
    let (name, hex) = (escape(&n.name), n.name.bytes().map(|b| format!("{b:02X}")).collect::<String>()); let (how, cipher) = match n.security { 9 => ("WPA3SAE", "AES"), OWE => ("OWE", "AES"), 4 => ("WPAPSK", "TKIP"), _ if n.locked() => ("WPA2PSK", "AES"), _ => ("open", "none") };
    let key = password.map_or(String::new(), |p| format!("<sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>", escape(p)));
    format!("<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{name}</name><SSIDConfig><SSID><hex>{hex}</hex><name>{name}</name></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>auto</connectionMode><MSM><security><authEncryption><authentication>{how}</authentication><encryption>{cipher}</encryption><useOneX>false</useOneX></authEncryption>{key}</security></MSM></WLANProfile>")
}

// ---- Bluetooth, by the documented functions of Windows. Some newer, low-energy devices are not among them ----

#[derive(Clone, PartialEq, Debug)] pub struct Device { pub name: String, pub address: u64, pub kind: u32, pub connected: bool, pub paired: bool }
impl Device { /// Headphones, speakers, headsets.
    pub fn sound(&self) -> bool { self.kind >> 8 & 31 == 4 } }
/// The paired ones, or, with `nearby`, also what answers around here. That takes about 8 seconds.
pub fn devices(nearby: bool) -> Vec<Device> { unsafe {
    let s = BLUETOOTH_DEVICE_SEARCH_PARAMS { dwSize: size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32, fReturnAuthenticated: true.into(), fReturnRemembered: true.into(), fReturnConnected: true.into(), fReturnUnknown: nearby.into(), fIssueInquiry: nearby.into(), cTimeoutMultiplier: 6, ..Default::default() }; let mut out = Vec::new();
    let mut i = BLUETOOTH_DEVICE_INFO { dwSize: size_of::<BLUETOOTH_DEVICE_INFO>() as u32, ..Default::default() }; let Ok(find) = BluetoothFindFirstDevice(&s, &mut i) else { return out };
    loop { let name = wide(&i.szName); if !name.is_empty() { out.push(Device { name, address: i.Address.Anonymous.ullLong, kind: i.ulClassofDevice, connected: i.fConnected.as_bool(), paired: i.fAuthenticated.as_bool() }); } if BluetoothFindNextDevice(find, &mut i).is_err() { break; } } let _ = BluetoothFindDeviceClose(find);
    out.sort_by(|a, b| (!a.connected, !a.paired, &a.name).cmp(&(!b.connected, !b.paired, &b.name))); out
} }
/// Windows asks for the code itself, where one is needed.
pub fn pair(d: &Device, owner: isize) -> bool { unsafe { let mut i = BLUETOOTH_DEVICE_INFO { dwSize: size_of::<BLUETOOTH_DEVICE_INFO>() as u32, ..Default::default() }; i.Address.Anonymous.ullLong = d.address; for (to, c) in i.szName.iter_mut().zip(d.name.encode_utf16().take(247)) { *to = c; } BluetoothAuthenticateDeviceEx(Some(crate::apps::hwnd(owner)), None, &mut i, None, AUTHENTICATION_REQUIREMENTS(4)) == 0 } }
pub fn remove(d: &Device) { let mut a = BLUETOOTH_ADDRESS::default(); a.Anonymous.ullLong = d.address; unsafe { BluetoothRemoveDevice(&a); } }

#[cfg(test)] mod tests {
    use super::*;
    fn net(name: &str, profile: &str, signal: u32) -> Network { Network { name: name.into(), profile: profile.into(), signal, security: 7, near: true } }
    #[test] fn each_network_once_and_the_one_in_use_first() { let t = tidy(vec![net("a", "", 90), net("b", "", 50), net("b", "b", 50), net("c", "", 70), Network { near: false, ..net("d", "d", 0) }], Some("b")); assert_eq!(t.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["b", "a", "c", "d"]); assert!(t[0].saved()); }
    #[test] fn a_name_or_password_cannot_break_out_of_the_profile() { let x = xml(&net("A&B</name>", "", 1), Some("p<\"'&>")); assert!(x.contains("<name>A&amp;B&lt;/name&gt;</name>") && x.contains("<keyMaterial>p&lt;&quot;&apos;&amp;&gt;</keyMaterial>") && x.contains("<hex>4126423C2F6E616D653E</hex>")); }
    #[test] fn each_kind_of_protection() { let of = |s, p| xml(&Network { security: s, ..net("n", "", 1) }, p); assert!(of(1, None).contains("open") && !of(1, None).contains("sharedKey")); assert!(of(9, Some("x")).contains("WPA3SAE")); assert!(of(7, Some("x")).contains("WPA2PSK")); assert!(!net("n", "", 1).work() && Network { security: 6, ..net("n", "", 1) }.work()); assert!(!Network { security: OWE, ..net("n", "", 1) }.locked()); }
}
