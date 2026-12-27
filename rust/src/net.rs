//! Fetches something from the internet. Only the address is sent, and the word clearbar.

use windows::{core::*, Win32::{Networking::WinHttp::*, Security::Cryptography::*}};

struct Handle(*mut core::ffi::c_void);
impl Drop for Handle { fn drop(&mut self) { if !self.0.is_null() { let _ = unsafe { WinHttpCloseHandle(self.0) }; } } }
fn made(h: *mut core::ffi::c_void) -> Result<Handle> { if h.is_null() { Err(Error::from_thread()) } else { Ok(Handle(h)) } }
/// Whether it is encrypted, the name of the server, its port, and the path.
fn parts(url: &str) -> Option<(bool, String, u16, String)> { let (safe, rest) = match url.strip_prefix("https://") { Some(r) => (true, r), None => (false, url.strip_prefix("http://")?) }; let (host, path) = rest.split_once('/')?; let (host, port) = match host.split_once(':') { Some((h, p)) => (h, p.parse().ok()?), None => (host, if safe { 443 } else { 80 }) }; if host.is_empty() { return None; } Some((safe, host.into(), port, format!("/{path}"))) }

/// Gives the answer of the server as a number, such as 200 or 404, and what came with it. Larger things than `most` are refused.
pub fn get(url: &str, most: usize, mut so_far: impl FnMut(u32)) -> Result<(u32, Vec<u8>)> { unsafe {
    let bad = || Error::from_hresult(HRESULT(0x8007_000Du32 as i32)); let (safe, host, port, path) = parts(url).ok_or_else(bad)?;
    let s = made(WinHttpOpen(w!("clearbar"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?; WinHttpSetTimeouts(s.0, 10_000, 10_000, 30_000, 30_000)?; let c = made(WinHttpConnect(s.0, &HSTRING::from(host), port, 0))?;
    let r = made(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), if safe { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }))?; WinHttpSendRequest(r.0, None, None, 0, 0, 0)?; WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
    let number = |what: u32| { let (mut v, mut n) = (0u32, 4u32); WinHttpQueryHeaders(r.0, what | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut v as *mut _ as *mut _), &mut n, std::ptr::null_mut()).ok().map(|_| v) }; let status = number(WINHTTP_QUERY_STATUS_CODE).unwrap_or(0); let long = number(WINHTTP_QUERY_CONTENT_LENGTH).unwrap_or(0) as usize; if long > most { return Err(bad()); }
    let mut out = Vec::with_capacity(long); let mut part = vec![0u8; 65536]; loop { let mut n = 0; WinHttpReadData(r.0, part.as_mut_ptr() as *mut _, part.len() as u32, &mut n)?; if n == 0 { break; } out.extend_from_slice(&part[..n as usize]); if out.len() > most { return Err(bad()); } if long > 0 { so_far((out.len() * 100 / long) as u32); } }
    if long > 0 && out.len() < long { return Err(bad()); } Ok((status, out))
} }

/// SHA-256, in small letters.
pub fn hash(data: &[u8]) -> String { let mut out = [0u8; 32]; if unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out) }.is_err() { return String::new(); } out.iter().map(|b| format!("{b:02x}")).collect() }

#[cfg(test)] pub mod tests {
    use super::*;
    use std::{io::{Read, Write}, net::TcpListener};
    /// A small server on this computer. It gives each path its answer.
    pub fn serve(answers: Vec<(&'static str, u32, Vec<u8>)>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap(); let at = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        std::thread::spawn(move || for s in l.incoming() { let Ok(mut s) = s else { continue }; let mut b = [0u8; 4096]; let n = s.read(&mut b).unwrap_or(0); let ask = String::from_utf8_lossy(&b[..n]).to_string(); assert!(ask.contains("User-Agent: clearbar")); let path = ask.split(' ').nth(1).unwrap_or("").to_string(); let (code, body) = answers.iter().find(|a| a.0 == path).map_or((404, vec![]), |a| (a.1, a.2.clone())); let _ = s.write_all(format!("HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes()); let _ = s.write_all(&body); }); at
    }
    #[test] fn addresses_are_taken_apart() { assert_eq!(parts("https://a.b/c/d?e=1"), Some((true, "a.b".into(), 443, "/c/d?e=1".into()))); assert_eq!(parts("http://127.0.0.1:87/x"), Some((false, "127.0.0.1".into(), 87, "/x".into()))); assert_eq!(parts("ftp://a/b"), None); assert_eq!(parts("https:///b"), None); }
    #[test] fn a_known_hash() { assert_eq!(hash(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"); }
    #[test] fn things_are_fetched_whole_or_not_at_all() { let at = serve(vec![("/big", 200, vec![7; 300_000])]); let mut last = 0; let (code, body) = get(&format!("{at}/big"), 400_000, |p| last = p).unwrap(); assert_eq!((code, body.len(), last), (200, 300_000, 100)); assert!(get(&format!("{at}/big"), 200_000, |_| {}).is_err()); assert_eq!(get(&format!("{at}/none"), 10, |_| {}).unwrap().0, 404); assert!(get("http://127.0.0.1:1/x", 10, |_| {}).is_err()); }
}
