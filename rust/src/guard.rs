//! A second, small process that waits for clearbar to end, however that happens, and then shows the Windows taskbar. It also does so while
//! clearbar does not answer. If the receiver of tray icons stops answering, it ends clearbar: programs wait without limit for an answer
//! about their icon, and are free again the moment the receiver is gone.

use crate::{apps::hwnd, taskbar, tray};
use std::{os::windows::process::CommandExt, process::Command, sync::atomic::{AtomicU64, Ordering::SeqCst}, time::Duration};
use windows::{core::*, Win32::{Foundation::*, System::{SystemInformation::GetTickCount64, Threading::*}, UI::WindowsAndMessaging::*}};

const QUIETLY: u32 = 0x0800_0000; static ASKED: AtomicU64 = AtomicU64::new(0);
fn name(pid: u32) -> HSTRING { HSTRING::from(format!("Local\\clearbar-guard-{pid}")) }
fn alive() -> bool { unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, &name(GetCurrentProcessId())).is_ok_and(|h| { let _ = CloseHandle(h); true }) } }
/// What this clearbar was started with that the next one needs too.
fn same_place() -> Vec<String> { let a: Vec<String> = std::env::args().collect(); a.iter().position(|a| a == "--data").and_then(|i| a.get(i..i + 2)).map(|a| a.to_vec()).unwrap_or_default() }

/// True once a guard is on duty. Starts one if there is none, by way of a process that ends at once: the guard is then not our child, and ending our process tree spares it.
pub fn ready(hub: HWND) -> bool {
    if alive() { return true; } let now = unsafe { GetTickCount64() }; let asked = ASKED.load(SeqCst); if asked != 0 && now - asked < 5000 { return false; } ASKED.store(now, SeqCst); let Ok(exe) = std::env::current_exe() else { return false };
    if Command::new(exe).args(["--start-guard", &std::process::id().to_string(), &(hub.0 as isize).to_string()]).args(same_place()).creation_flags(QUIETLY).spawn().is_err() { return false; } for _ in 0..60 { if alive() { ASKED.store(0, SeqCst); return true; } std::thread::sleep(Duration::from_millis(50)); } false
}
pub fn dismiss() { unsafe { if let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, &name(GetCurrentProcessId())) { let _ = SetEvent(h); let _ = CloseHandle(h); } } }
pub fn launch(args: &[String]) { if let Ok(exe) = std::env::current_exe() { let _ = Command::new(exe).arg("--guard").args(args).creation_flags(QUIETLY).spawn(); } }

/// Asks a window for a sign of life. Windows itself only notices a hang once something wants to use the window.
fn answers(w: HWND) -> bool { let mut r = 0; unsafe { SendMessageTimeoutW(w, WM_NULL, WPARAM(0), LPARAM(0), SMTO_NORMAL, 700, Some(&mut r)).0 != 0 } }
/// Whether it ended by a fault or was ended because it hung, and not at once after its start.
fn comes_back(code: u32, hung: bool, ran: Duration) -> bool { (hung || code >= 0xC000_0000) && ran.as_secs() >= 30 }

pub fn run(args: &[String]) { unsafe {
    let Some(pid) = args.first().and_then(|a| a.parse::<u32>().ok()) else { return }; let hub = hwnd(args.get(1).and_then(|a| a.parse().ok()).unwrap_or(0)); let since = std::time::Instant::now();
    let Ok(done) = CreateEventW(None, true, false, &name(pid)) else { return }; if GetLastError() == ERROR_ALREADY_EXISTS { return; } let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { taskbar::show(); return }; let (mut silent, mut deaf, mut hung) = (0, 0, false);
    loop {
        let w = WaitForMultipleObjects(&[p, done], false, 1000); if w == WAIT_OBJECT_0 { break; } if w != WAIT_TIMEOUT { taskbar::show(); return; }
        silent = if hub.is_invalid() || answers(hub) { 0 } else { silent + 1 }; if silent >= 3 { taskbar::show(); } let t = tray::find(true, Some(pid)); deaf = if t.is_invalid() || answers(t) { 0 } else { deaf + 1 }; if deaf >= 3 { hung = true; let _ = TerminateProcess(p, 1); }
    }
    taskbar::show(); let mut code = 0; if GetExitCodeProcess(p, &mut code).is_ok() && comes_back(code, hung, since.elapsed()) { if let Ok(exe) = std::env::current_exe() { let _ = Command::new(exe).args(args.get(2..).unwrap_or_default()).spawn(); } }
} }

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn it_comes_back_only_after_a_fault_and_not_again_and_again() { let s = Duration::from_secs; assert!(comes_back(0xC000_0005, false, s(60)) && comes_back(0xC000_0409, false, s(30)) && comes_back(1, true, s(60))); assert!(!comes_back(0xC000_0005, false, s(5)) && !comes_back(1, true, s(9)) && !comes_back(0, false, s(60)) && !comes_back(1, false, s(60))); }
}
