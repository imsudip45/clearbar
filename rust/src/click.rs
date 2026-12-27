//! Where a click on a notification leads. Every notification can carry a place inside of its program, such as a message or a page. Windows hands
//! it over when its own pop-up is clicked, and so do we: by pressing that pop-up while it is still there, or else the way Windows does it.
//! What a notification carries is looked up only for the one that was clicked, and is not kept.

use crate::{apps::hwnd, notices::Notice};
use std::{ffi::{c_char, c_int, c_void, CString}, path::Path, ptr::{null, null_mut}};
use windows::{core::*, Data::Xml::Dom::XmlDocument, Foundation::Uri, System::Launcher, Win32::{Foundation::*, Storage::{EnhancedStorage::PKEY_AppUserModel_ToastActivatorCLSID, Packaging::Appx::*}, System::{Com::{*, StructuredStorage::PropVariantToStringAlloc}, Registry::*, Variant::VARIANT}, UI::{Accessibility::*, Notifications::INotificationActivationCallback, Shell::{ApplicationActivationManager, IApplicationActivationManager, AO_NONE, PropertiesSystem::*}}}};

/// Leads there. `popup` is the pop-up of Windows, if there is one. False if there is nothing but the program to open. Takes a moment.
pub fn go(n: &Notice, popup: isize) -> bool {
    if popup != 0 && press(popup, &n.title).is_ok() { return true; } let Some((xml, app)) = stored(n.id) else { return false }; let Some((place, link)) = words(&xml) else { return false }; if link { return follow(&place).is_ok(); }
    if let Some(c) = receiver(&app) { return hand(&c, &app, &place).is_ok(); } !place.is_empty() && app.contains('!') && start(&app, &place).is_ok()
}

/// Presses the pop-up of Windows if it is about this. It can be out of sight.
fn press(popup: isize, title: &str) -> Result<()> { unsafe {
    let title = title.lines().next().unwrap_or("").trim(); if title.is_empty() { return Err(E_FAIL.into()); } let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
    let all = a.ElementFromHandle(hwnd(popup))?.FindAll(TreeScope_Descendants, &a.CreatePropertyCondition(UIA_IsInvokePatternAvailablePropertyId, &VARIANT::from(true))?)?;
    for i in 0..all.Length()? { let e = all.GetElement(i)?; if String::from_utf16_lossy(&e.CurrentAutomationId()?).ends_with("ToastView") && String::from_utf16_lossy(&e.CurrentName()?).contains(title) { return e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke(); } } Err(E_FAIL.into())
} }

/// What a notification carries, and whether that is a link rather than words for its program.
fn words(xml: &str) -> Option<(String, bool)> { let d = XmlDocument::new().ok()?; d.LoadXml(&HSTRING::from(xml)).ok()?; let t = d.DocumentElement().ok()?; let of = |n: &str| t.GetAttribute(&HSTRING::from(n)).map(|s| s.to_string_lossy()).unwrap_or_default(); Some((of("launch"), of("activationType").eq_ignore_ascii_case("protocol"))) }

/// The notification itself, and the name Windows has for its program, from the list that Windows keeps. It is only read, with the database that is part of Windows.
fn stored(id: u32) -> Option<(String, String)> {
    windows::core::link!("winsqlite3.dll" "system" fn sqlite3_open_v2(file: *const c_char, db: *mut *mut c_void, flags: c_int, vfs: *const c_char) -> c_int);
    windows::core::link!("winsqlite3.dll" "system" fn sqlite3_busy_timeout(db: *mut c_void, ms: c_int) -> c_int);
    windows::core::link!("winsqlite3.dll" "system" fn sqlite3_prepare_v2(db: *mut c_void, sql: *const c_char, size: c_int, out: *mut *mut c_void, rest: *mut *const c_char) -> c_int);
    windows::core::link!("winsqlite3.dll" "system" fn sqlite3_bind_int64(s: *mut c_void, n: c_int, v: i64) -> c_int);
    windows::core::link!("winsqlite3.dll" "system" fn sqlite3_step(s: *mut c_void) -> c_int);
    windows::core::link!("winsqlite3.dll" "system" fn sqlite3_column_blob(s: *mut c_void, n: c_int) -> *const u8);
    windows::core::link!("winsqlite3.dll" "system" fn sqlite3_column_bytes(s: *mut c_void, n: c_int) -> c_int);
    windows::core::link!("winsqlite3.dll" "system" fn sqlite3_finalize(s: *mut c_void) -> c_int);
    windows::core::link!("winsqlite3.dll" "system" fn sqlite3_close(db: *mut c_void) -> c_int);
    let file = Path::new(&std::env::var_os("LOCALAPPDATA")?).join("Microsoft\\Windows\\Notifications\\wpndatabase.db"); if !file.exists() { return None; } let file = CString::new(file.to_str()?).ok()?;
    unsafe {
        let (mut db, mut s, mut out) = (null_mut(), null_mut(), None); if sqlite3_open_v2(file.as_ptr(), &mut db, 1, null()) == 0 { // only to read
            sqlite3_busy_timeout(db, 300); if sqlite3_prepare_v2(db, c"SELECT n.Payload, h.PrimaryId FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Id = ?1 AND n.Type = 'toast'".as_ptr(), -1, &mut s, null_mut()) == 0 { sqlite3_bind_int64(s, 1, id as i64);
                let text = |i: c_int| { let (p, n) = (sqlite3_column_blob(s, i), sqlite3_column_bytes(s, i)); if p.is_null() || n <= 0 { None } else { String::from_utf8(std::slice::from_raw_parts(p, n as usize).to_vec()).ok() } }; if sqlite3_step(s) == 100 { out = text(0).zip(text(1)); } }
        } sqlite3_finalize(s); sqlite3_close(db); out.map(|(t, a)| (t.trim_start_matches('\u{feff}').trim_end_matches('\0').to_string(), a))
    }
}

/// Windows refuses links that would start a program file.
fn follow(link: &str) -> Result<()> { if Launcher::LaunchUriAsync(&Uri::CreateUri(&HSTRING::from(link))?)?.join()? { Ok(()) } else { Err(E_FAIL.into()) } }
fn start(app: &str, words: &str) -> Result<()> { unsafe { let m: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)?; m.ActivateApplication(&HSTRING::from(app), &HSTRING::from(words), AO_NONE).map(|_| ()) } }
fn hand(to: &GUID, app: &str, words: &str) -> Result<()> { unsafe { let c: INotificationActivationCallback = CoCreateInstance(to, None, CLSCTX_LOCAL_SERVER)?; c.Activate(&HSTRING::from(app), &HSTRING::from(words), &[]) } }

/// Who a program has named to be told about clicks: in the registry, with its entry in Start, or in the description of its package.
fn receiver(app: &str) -> Option<GUID> { in_registry(app).or_else(|| in_start(app)).or_else(|| in_package(app)) }
fn guid(t: &str) -> Option<GUID> { let t = t.trim().trim_matches(['{', '}']); unsafe { CLSIDFromString(&HSTRING::from(format!("{{{t}}}"))) }.ok().filter(|g| *g != GUID::zeroed()) }
fn in_registry(app: &str) -> Option<GUID> { let mut b = [0u16; 80]; let mut n = 160u32; unsafe { RegGetValueW(HKEY_CLASSES_ROOT, &HSTRING::from(format!("AppUserModelId\\{app}")), w!("CustomActivator"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)) }.ok().ok()?; guid(&String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])) }
fn in_start(app: &str) -> Option<GUID> { unsafe { let s: IPropertyStore = SHGetPropertyStoreFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{app}")), None, GPS_DEFAULT).ok()?; let v = s.GetValue(&PKEY_AppUserModel_ToastActivatorCLSID).ok()?; guid(&PropVariantToStringAlloc(&v).ok().and_then(|p| { let t = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); t })?) } }
fn in_package(app: &str) -> Option<GUID> { unsafe {
    let family = HSTRING::from(app.split_once('!')?.0); let (mut n, mut len) = (0u32, 0u32); let _ = GetPackagesByPackageFamily(&family, &mut n, None, &mut len, None); if n == 0 { return None; } let (mut names, mut room) = (vec![PWSTR::null(); n as usize], vec![0u16; len as usize]); GetPackagesByPackageFamily(&family, &mut n, Some(names.as_mut_ptr()), &mut len, Some(PWSTR(room.as_mut_ptr()))).ok().ok()?;
    let mut size = 0u32; let _ = GetPackagePathByFullName(PCWSTR(names[0].0), &mut size, None); let mut path = vec![0u16; size as usize]; GetPackagePathByFullName(PCWSTR(names[0].0), &mut size, Some(PWSTR(path.as_mut_ptr()))).ok().ok()?; let path = String::from_utf16_lossy(&path[..(size as usize).saturating_sub(1)]); described(&std::fs::read_to_string(Path::new(&path).join("AppxManifest.xml")).ok()?)
} }
fn described(manifest: &str) -> Option<GUID> { let (_, t) = manifest.split_once("ToastActivatorCLSID")?; let t = t.trim_start().strip_prefix('=')?.trim_start(); let q = t.chars().next().filter(|c| matches!(c, '"' | '\''))?; guid(t[1..].split(q).next()?) }

#[cfg(test)] mod tests {
    use super::*;
    fn ready() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } }
    #[test] fn what_a_notification_carries() {
        ready(); assert_eq!(words("<toast launch=\"open=7&amp;x=&quot;a&quot;\"><visual/></toast>"), Some(("open=7&x=\"a\"".into(), false))); assert_eq!(words("<toast activationType='protocol' launch='https://example.org/?a=1&amp;b=2'/>"), Some(("https://example.org/?a=1&b=2".into(), true)));
        assert_eq!(words("<toast><visual/></toast>"), Some((String::new(), false))); assert_eq!(words("<toast"), None); assert_eq!(stored(0), None);
    }
    #[test] fn the_receiver_in_a_description() {
        let g = GUID::from_u128(0x816EB0E0_F985_4919_BDA3_315878A4ED80); assert_eq!(described("<a><desktop:ToastNotificationActivation ToastActivatorCLSID=\"816EB0E0-F985-4919-BDA3-315878A4ED80\" /></a>"), Some(g)); assert_eq!(described("<x ToastActivatorCLSID = '{816eb0e0-f985-4919-bda3-315878a4ed80}'/>"), Some(g));
        assert_eq!(described("<a/>"), None); assert_eq!(described("<x ToastActivatorCLSID=\"\"/>"), None); assert_eq!(receiver("clearbar.nobody"), None); assert_eq!(receiver("clearbar.nobody_abc!x"), None);
    }
    /// How many of the programs in a list have a receiver, by where it is written down. Tells no names.
    #[test] #[ignore] fn receivers_here() { ready(); let f = std::env::var("CB_IDS").unwrap(); let mut n = [0; 4]; let t = std::time::Instant::now(); for a in std::fs::read_to_string(f).unwrap().lines() { n[if in_registry(a).is_some() { 0 } else if in_start(a).is_some() { 1 } else if in_package(a).is_some() { 2 } else { 3 }] += 1; } println!("registry {} start {} package {} none {} in {:?}", n[0], n[1], n[2], n[3], t.elapsed()); }
    /// Hands words to a receiver that a test has started: CB_TO, CB_APP and CB_WORDS.
    #[test] #[ignore] fn hands_over() { ready(); let v = |n: &str| std::env::var(n).unwrap(); hand(&guid(&v("CB_TO")).unwrap(), &v("CB_APP"), &v("CB_WORDS")).unwrap(); }
}
