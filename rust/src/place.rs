//! Where this clearbar comes from: the Microsoft Store, its own installer, or a folder it was built in. From a folder, its files stay
//! beside the program. The others keep them in the user's own part of Windows, and for the Store, Windows removes them along with the app.

use std::{path::{Path, PathBuf}, sync::OnceLock};
use windows::{core::*, Win32::{Foundation::*, Storage::Packaging::Appx::GetCurrentPackagePath, System::Com::CoTaskMemFree, UI::Shell::*}};

#[derive(Clone, Copy, PartialEq, Debug)] pub enum From { Store, Setup, Folder }

pub fn known(id: &GUID) -> PathBuf { unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }.ok().and_then(|p| { let s = unsafe { p.to_string() }.ok(); unsafe { CoTaskMemFree(Some(p.0 as _)); } s }).map(PathBuf::from).unwrap_or_default() }
/// Where the installer puts the program, and where its settings are then.
pub fn home() -> PathBuf { known(&FOLDERID_LocalAppData).join("Programs").join("clearbar") }
pub fn data() -> PathBuf { known(&FOLDERID_LocalAppData).join("clearbar") }
pub fn own() -> PathBuf { std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_default() }
pub fn same(a: &Path, b: &Path) -> bool { a.as_os_str().eq_ignore_ascii_case(b.as_os_str()) }

/// Compares the folder too: a program started by another Store app can be taken for a part of that one.
fn packaged() -> bool { let mut n = 0; unsafe { if GetCurrentPackagePath(&mut n, None) != ERROR_INSUFFICIENT_BUFFER || n == 0 { return false; } let mut b = vec![0u16; n as usize]; GetCurrentPackagePath(&mut n, Some(PWSTR(b.as_mut_ptr()))) == ERROR_SUCCESS && { let p = String::from_utf16_lossy(&b[..n.saturating_sub(1) as usize]).to_lowercase(); own().to_string_lossy().to_lowercase().starts_with(p.trim_end_matches('\\')) } } }
pub fn from() -> From { static F: OnceLock<From> = OnceLock::new(); *F.get_or_init(|| if packaged() { From::Store } else if same(&own(), &home()) { From::Setup } else { From::Folder }) }
/// Where clearbar keeps its files, unless it was told another place.
pub fn folder() -> PathBuf { if from() == From::Folder { return own(); } let f = data(); let _ = std::fs::create_dir_all(&f); f }
