//! Starting when you sign in: one line in your own part of the registry, written and taken out by a switch in the settings.

use crate::{place::{from, From}, worker::{bytes, words}};
use std::path::Path;
use windows::{core::*, Win32::System::Registry::*};

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run"; const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run"; const NAME: &str = "clearbar";

/// With settings that lie elsewhere, that place has to be named.
fn command(exe: &Path, folder: &Path) -> String { let own = exe.parent() == Some(folder); format!("\"{}\"{}", exe.display(), if own { String::new() } else { format!(" --data \"{}\"", folder.display()) }) }
/// Task Manager notes with an odd number that something was switched off there.
fn starts(line: Option<String>, note: Option<Vec<u8>>, wanted: &str) -> bool { line.is_some_and(|l| l.eq_ignore_ascii_case(wanted)) && !note.is_some_and(|n| n.first().is_some_and(|b| b & 1 == 1)) }

/// What Windows will really do: also false when it was switched off in Task Manager, or clearbar has moved.
pub fn on(folder: &Path) -> bool { if from() == From::Store { return store(None); } std::env::current_exe().is_ok_and(|exe| starts(words(HKEY_CURRENT_USER, RUN, NAME), bytes(HKEY_CURRENT_USER, APPROVED, NAME), &command(&exe, folder))) }
/// Takes the line out again if it starts something in this folder.
pub fn forget(home: &Path) { if words(HKEY_CURRENT_USER, RUN, NAME).is_some_and(|l| l.to_lowercase().contains(&home.to_string_lossy().to_lowercase())) { put(RUN, None); } }
/// For the Store, Windows itself keeps the switch, and shows it in Settings, Startup. Gives whether it is on. What the user switched off there, only the user can switch on again.
fn store(to: Option<bool>) -> bool { std::thread::spawn(move || -> Result<bool> { use windows::ApplicationModel::*; let t = StartupTask::GetAsync(&HSTRING::from(NAME))?.join()?; match to { Some(true) => { if matches!(t.RequestEnableAsync()?.join()?, StartupTaskState::DisabledByUser | StartupTaskState::DisabledByPolicy) { crate::worker::by_explorer("ms-settings:startupapps", "", "")?; } } Some(false) => t.Disable()?, None => {} } Ok(matches!(t.State()?, StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy)) }).join().ok().and_then(|r| r.ok()).unwrap_or(false) }
pub fn switch(on: bool, folder: &Path) { if from() == From::Store { store(Some(on)); return; } if let Ok(exe) = std::env::current_exe() { unsafe { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(APPROVED), &HSTRING::from(NAME)); } put(RUN, on.then(|| command(&exe, folder))); } }
fn put(key: &str, line: Option<String>) { unsafe { let _ = match line {
    Some(l) => { let l: Vec<u16> = l.encode_utf16().chain([0]).collect(); RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(NAME), REG_SZ.0, Some(l.as_ptr() as *const _), l.len() as u32 * 2) }
    None => RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(NAME)),
}; } }

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn the_line_names_the_folder_only_when_it_is_another() { let exe = Path::new("C:\\a b\\clearbar.exe"); assert_eq!(command(exe, Path::new("C:\\a b")), "\"C:\\a b\\clearbar.exe\""); assert_eq!(command(exe, Path::new("D:\\x")), "\"C:\\a b\\clearbar.exe\" --data \"D:\\x\""); }
    #[test] fn switched_off_in_task_manager_is_off() { let l = || Some("\"C:\\A.exe\"".to_string()); assert!(starts(l(), None, "\"c:\\a.exe\"")); assert!(starts(l(), Some(vec![2, 0]), "\"C:\\A.exe\"")); assert!(!starts(l(), Some(vec![3, 0]), "\"C:\\A.exe\"")); assert!(!starts(l(), None, "\"D:\\A.exe\"")); assert!(!starts(None, None, "")); }
    /// In a key of its own, so that nothing really starts.
    #[test] fn a_line_is_written_and_taken_out() { let key = "Software\\clearbar-test"; put(key, Some("\"x\" é".into())); assert_eq!(words(HKEY_CURRENT_USER, key, NAME).as_deref(), Some("\"x\" é")); put(key, None); assert_eq!(words(HKEY_CURRENT_USER, key, NAME), None); unsafe { let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(key)); } }
}
