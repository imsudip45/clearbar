//! Gives the program its icon, its version and its manifest. The file for the linker is put together here, so that no other tool is needed.
use std::{env, fs, path::PathBuf};

fn wide(t: &str) -> Vec<u8> { t.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()).collect() }
fn even(b: &mut Vec<u8>) { while b.len() % 4 != 0 { b.push(0); } }
/// One entry: its kind, its number, and what is in it.
fn put(out: &mut Vec<u8>, kind: u16, name: u16, data: &[u8]) { out.extend((data.len() as u32).to_le_bytes()); out.extend(32u32.to_le_bytes()); for n in [0xFFFF, kind, 0xFFFF, name] { out.extend(n.to_le_bytes()); } out.extend(0u32.to_le_bytes()); out.extend(0x1030u16.to_le_bytes()); out.extend(1033u16.to_le_bytes()); out.extend([0; 8]); out.extend(data); even(out); }
/// A block of the version: its size, how long its value is, whether that is text, its name, its value, and the blocks inside.
fn block(name: &str, value: &[u8], text: bool, inside: &[Vec<u8>]) -> Vec<u8> { let long = if text { value.len() / 2 } else { value.len() }; let mut b = vec![0, 0]; b.extend((long as u16).to_le_bytes()); b.extend(u16::from(text).to_le_bytes()); b.extend(wide(name)); even(&mut b); b.extend(value); for i in inside { even(&mut b); b.extend(i); } let n = (b.len() as u16).to_le_bytes(); b[..2].copy_from_slice(&n); b }

fn main() {
    let icon = "../store/clearbar.ico"; println!("cargo:rerun-if-changed={icon}"); println!("cargo:rerun-if-changed=build.rs"); let of = |n: &str| env::var(n).unwrap(); let version = of("CARGO_PKG_VERSION");
    let mut out = Vec::new(); out.extend([0, 0, 0, 0, 0x20, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0]); out.extend([0; 16]);
    let ico = fs::read(icon).expect("the icon is missing"); let n = u16::from_le_bytes([ico[4], ico[5]]) as usize; let mut group = ico[..6].to_vec();
    for i in 0..n { let e = &ico[6 + 16 * i..][..16]; let at = |a: usize| u32::from_le_bytes([e[a], e[a + 1], e[a + 2], e[a + 3]]) as usize; put(&mut out, 3, i as u16 + 1, &ico[at(12)..at(12) + at(8)]); group.extend(&e[..12]); group.extend((i as u16 + 1).to_le_bytes()); } put(&mut out, 14, 1, &group);
    let part = |n: &str| of(n).parse::<u32>().unwrap_or(0); let (high, low) = (part("CARGO_PKG_VERSION_MAJOR") << 16 | part("CARGO_PKG_VERSION_MINOR"), part("CARGO_PKG_VERSION_PATCH") << 16); let fixed: Vec<u8> = [0xFEEF_04BDu32, 0x10000, high, low, high, low, 0x3F, 0, 0x40004, 1, 0, 0, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
    let texts: Vec<Vec<u8>> = [("CompanyName", "The clearbar authors"), ("FileDescription", "clearbar"), ("FileVersion", &version), ("LegalCopyright", "MIT licence"), ("OriginalFilename", "clearbar.exe"), ("ProductName", "clearbar"), ("ProductVersion", &version)].iter().map(|(k, v)| block(k, &wide(v), true, &[])).collect();
    put(&mut out, 16, 1, &block("VS_VERSION_INFO", &fixed, false, &[block("StringFileInfo", &[], true, &[block("040904b0", &[], true, &texts)]), block("VarFileInfo", &[], true, &[block("Translation", &[0x09, 0x04, 0xB0, 0x04], false, &[])])]));
    put(&mut out, 24, 1, br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0"><trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo><compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility><application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings><dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness><longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware></windowsSettings></application></assembly>"#);
    let file = PathBuf::from(of("OUT_DIR")).join("clearbar.res"); fs::write(&file, out).unwrap(); println!("cargo:rustc-link-arg-bins={}", file.display()); println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
    for d in ["uiautomationcore", "winhttp", "pdh", "bcrypt", "magnification", "winsqlite3"] { println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{d}.dll"); } println!("cargo:rustc-link-lib=delayimp"); // only some of the time, or only in the second process, so Windows loads them when they are needed
}
