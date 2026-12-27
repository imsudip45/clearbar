//! The names of all files that Windows has indexed. They lie in one file on disk that is read as if it were memory, so that they cost
//! next to none. A second clearbar, which lives only as long as it takes, asks Windows for them and writes that file.

use std::{collections::HashMap, path::{Path, PathBuf}, time::{Duration, SystemTime, UNIX_EPOCH}};
use windows::{core::*, Win32::{Foundation::*, Storage::FileSystem::*, System::{Com::*, Memory::*, Ole::*, Variant::*}}};

const MARK: u32 = 0x3246_4243; const HEAD: usize = 32; const REC: usize = 12;
const SKIPPED: [&str; 7] = ["\\node_modules\\", "\\.git\\", "\\appdata\\", "\\$recycle.bin\\", "\\__pycache__\\", "\\site-packages\\", "\\start menu\\"];
const NOISY: [&str; 9] = ["\\obj\\", "\\bin\\", "\\build\\", "\\dist\\", "\\vendor\\", "\\.", "\\program files", "\\programdata\\", "\\windows\\"];

pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
pub fn place(folder: &Path) -> PathBuf { folder.join("files.list") }

// ---- reading ----

/// The file, as Windows shows it to us. What is not in use can leave memory at any time.
pub struct Files { at: *const u8, long: usize, folders: usize, count: usize, pub as_of: u64, recs: usize, folder_text: usize, names: usize }
#[derive(Clone, Debug, PartialEq)] pub struct Found { pub path: String, pub folder: bool }

impl Files {
    pub fn open(file: &Path) -> Option<Files> { unsafe {
        let long = std::fs::metadata(file).ok()?.len() as usize; if long < HEAD { return None; }
        let f = CreateFileW(&HSTRING::from(file.as_os_str()), GENERIC_READ.0, FILE_SHARE_READ | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None).ok()?; let m = CreateFileMappingW(f, None, PAGE_READONLY, 0, 0, PCWSTR::null()); let _ = CloseHandle(f); let m = m.ok()?;
        let v = MapViewOfFile(m, FILE_MAP_READ, 0, 0, 0); let _ = CloseHandle(m); if v.Value.is_null() { return None; } let mut s = Files { at: v.Value as *const u8, long, folders: 0, count: 0, as_of: 0, recs: 0, folder_text: 0, names: 0 };
        let n = |i: usize| s.u32(i * 4) as usize; if n(0) != MARK as usize { return None; } let (folders, count, text, names) = (n(1), n(2), n(3), n(4)); s.as_of = (n(5) as u64) << 32 | n(6) as u64;
        (s.folders, s.count) = (folders, count); s.recs = HEAD + (folders + 1) * 4; s.folder_text = s.recs + count * REC; s.names = s.folder_text + text; if s.names + names != long { return None; } Some(s) // cut short or damaged
    } }
    fn bytes(&self) -> &[u8] { unsafe { std::slice::from_raw_parts(self.at, self.long) } }
    fn u32(&self, at: usize) -> u32 { let b = self.bytes(); b.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) }
    pub fn count(&self) -> usize { self.count }
    /// Folder, name, day and the two marks: whether it is a folder, and whether it lies among things nobody looks for.
    fn rec(&self, i: usize) -> (u32, &[u8], u16, bool, bool) { let b = &self.bytes()[self.recs + i * REC..][..REC]; let n = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]); let from = self.names + u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as usize; let long = (n(10) & 0x3FFF) as usize; (u32::from_le_bytes([b[0], b[1], b[2], b[3]]), self.bytes().get(from..from + long).unwrap_or(&[]), n(8), n(10) & 0x4000 != 0, n(10) & 0x8000 != 0) }
    fn folder(&self, i: u32) -> &str { let at = |i: usize| self.folder_text + self.u32(HEAD + i * 4) as usize; if i as usize >= self.folders { return ""; } std::str::from_utf8(self.bytes().get(at(i as usize)..at(i as usize + 1)).unwrap_or(&[])).unwrap_or("") }
    fn path(&self, i: usize) -> String { let (f, n, ..) = self.rec(i); format!("{}\\{}", self.folder(f), String::from_utf8_lossy(n)) }

    /// The best matches: names that begin with the words first, then recent ones before old ones.
    pub fn find(&self, query: &str, count: usize) -> Vec<Found> {
        let words: Vec<Vec<u8>> = query.to_lowercase().split_whitespace().map(|w| w.as_bytes().to_vec()).collect(); if words.is_empty() || query.trim().chars().count() < 2 { return vec![]; }
        let plain = words.iter().all(|w| w.is_ascii()); let today = (now() / 86400) as f32; let keep = count * 4; let mut top: Vec<(f32, usize)> = Vec::with_capacity(keep + 1);
        'all: for i in 0..self.count {
            let (_, name, day, _, noise) = self.rec(i); let lower; let name = if plain { name } else { lower = String::from_utf8_lossy(name).to_lowercase(); lower.as_bytes() }; let mut score = 0.0;
            for w in &words { match within(name, w) { None => continue 'all, Some(0) => {} Some(at) => score += if name[at - 1].is_ascii_alphanumeric() || name[at - 1] > 127 { 60.0 } else { 20.0 } } }
            score += if noise { 80.0 } else { 0.0 } + name.len().min(60) as f32 * 0.3 + (today - day as f32).clamp(0.0, 730.0) * 0.03;
            if top.len() == keep && score >= top[keep - 1].0 { continue; } let at = top.partition_point(|t| t.0 <= score); top.insert(at, (score, i)); top.truncate(keep);
        }
        let mut names: HashMap<String, u32> = HashMap::new();
        top.into_iter().filter_map(|(_, i)| { let (_, name, _, folder, _) = self.rec(i); let n = names.entry(String::from_utf8_lossy(name).to_lowercase()).or_default(); *n += 1; if *n > 2 { return None; } Some(Found { path: self.path(i), folder }) })
            .filter(|f| std::fs::metadata(&f.path).is_ok_and(|m| m.is_dir() == f.folder)).take(count).collect()
    }
}
impl Drop for Files { fn drop(&mut self) { unsafe { let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.at as *mut _ }); } } }

/// Where a word in small letters lies in a name, whatever the size of the letters there.
fn within(name: &[u8], w: &[u8]) -> Option<usize> { let (n, first) = (w.len(), w[0]); if name.len() < n { return None; } (0..=name.len() - n).find(|&i| name[i].to_ascii_lowercase() == first && name[i + 1..i + n].iter().zip(&w[1..]).all(|(a, b)| a.to_ascii_lowercase() == *b)) }

// ---- writing ----

struct Entry { path: String, day: u16, folder: bool }

fn write(file: &Path, all: &[Entry], as_of: u64) -> std::io::Result<()> {
    let (mut folders, mut ids): (Vec<&str>, HashMap<&str, u32>) = Default::default(); let (mut recs, mut names) = (Vec::with_capacity(all.len() * REC), Vec::<u8>::new()); let mut count = 0u32;
    for e in all {
        let Some((folder, name)) = e.path.rsplit_once('\\') else { continue }; if name.is_empty() || name.len() > 0x3FFF { continue; } let low = format!("{}\\", e.path.to_lowercase()); let noise = NOISY.iter().any(|n| low.contains(n));
        let id = *ids.entry(folder).or_insert_with(|| { folders.push(folder); folders.len() as u32 - 1 }); recs.extend(id.to_le_bytes()); recs.extend((names.len() as u32).to_le_bytes()); recs.extend(e.day.to_le_bytes()); recs.extend((name.len() as u16 | (e.folder as u16) << 14 | (noise as u16) << 15).to_le_bytes()); names.extend(name.as_bytes()); count += 1;
    }
    let mut out = Vec::new(); let long: usize = folders.iter().map(|f| f.len()).sum(); for n in [MARK, folders.len() as u32, count, long as u32, names.len() as u32, (as_of >> 32) as u32, as_of as u32, 0] { out.extend(n.to_le_bytes()); }
    let mut at = 0u32; for f in &folders { out.extend(at.to_le_bytes()); at += f.len() as u32; } out.extend(at.to_le_bytes()); out.extend(recs); for f in &folders { out.extend(f.as_bytes()); } out.extend(names); std::fs::write(file, out)
}
fn wanted(path: &str) -> bool { let low = path.to_lowercase(); !SKIPPED.iter().any(|s| low.contains(s)) && path.len() > 3 }

/// The second clearbar: brings the list up to date and leaves it beside the old one. Exit code 0 if there is a new one, 3 if nothing changed.
pub fn renew(folder: &Path) -> i32 {
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let old = Files::open(&place(folder)); let began = now() - 60; let whole = old.as_ref().is_none_or(|o| o.count == 0 || began.saturating_sub(o.as_of) > 7 * 86400);
    let since = if whole { None } else { old.as_ref().map(|o| o.as_of) };
    let mut all = match ask(since) { Ok(a) => a, Err(_) if whole => walk(), Err(_) => return 3 }; if whole && all.is_empty() { all = walk(); } // where Windows keeps no index, the folders of the user are read
    if let (false, Some(o)) = (whole, &old) {
        if all.is_empty() { return 3; } let new: std::collections::HashSet<String> = all.iter().map(|e| e.path.to_lowercase()).collect();
        for i in 0..o.count { let (_, _, day, folder, _) = o.rec(i); let path = o.path(i); if !new.contains(&path.to_lowercase()) { all.push(Entry { path, day, folder }); } }
    }
    drop(old); if write(&folder.join("files.list.new"), &all, began).is_ok() { 0 } else { 1 }
}
/// The new list in place of the old one, which must not be open.
pub fn swap(folder: &Path) { let _ = std::fs::rename(folder.join("files.list.new"), place(folder)); }

fn walk() -> Vec<Entry> {
    let (mut out, mut next) = (Vec::new(), vec![(PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()), 0)]); let until = std::time::Instant::now() + Duration::from_secs(120);
    while let Some((f, deep)) = next.pop() { if std::time::Instant::now() > until || out.len() > 400_000 { break; } for e in std::fs::read_dir(f).into_iter().flatten().flatten() {
        use std::os::windows::fs::MetadataExt; let Ok(m) = e.metadata() else { continue }; if m.file_attributes() & 0x406 != 0 { continue; } let path = e.path().to_string_lossy().to_string(); if !wanted(&format!("{path}\\")) { continue; } // hidden, of the system, or a link elsewhere
        let day = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| (d.as_secs() / 86400) as u16); if m.is_dir() && deep < 24 { next.push((e.path(), deep + 1)); } out.push(Entry { path, day, folder: m.is_dir() });
    } }
    out
}

/// An object that is spoken to by the names of what it can do, such as the way to the Windows index.
pub struct Thing(pub IDispatch);
impl Thing {
    pub fn new(name: &str) -> Result<Thing> { unsafe { Ok(Thing(CoCreateInstance(&CLSIDFromProgID(&HSTRING::from(name))?, None, CLSCTX_INPROC_SERVER)?)) } }
    pub fn call(&self, name: &str, how: DISPATCH_FLAGS, with: &mut [VARIANT]) -> Result<VARIANT> { unsafe {
        let n = HSTRING::from(name); let mut id = 0; self.0.GetIDsOfNames(&GUID::zeroed(), &PCWSTR(n.as_ptr()), 1, 0, &mut id)?; with.reverse(); let mut put = DISPID_PROPERTYPUT; let mut p = DISPPARAMS { rgvarg: with.as_mut_ptr(), cArgs: with.len() as u32, ..Default::default() }; if how == DISPATCH_PROPERTYPUT { p.rgdispidNamedArgs = &mut put; p.cNamedArgs = 1; }
        let mut out = VARIANT::default(); self.0.Invoke(id, &GUID::zeroed(), 0, how, &p, Some(&mut out), None, None)?; Ok(out)
    } }
}
fn ask(since: Option<u64>) -> Result<Vec<Entry>> {
    let db = Thing::new("ADODB.Connection")?; db.call("Open", DISPATCH_METHOD, &mut [VARIANT::from("Provider=Search.CollatorDSO;Extended Properties='Application=Windows';")])?; db.call("CommandTimeout", DISPATCH_PROPERTYPUT, &mut [VARIANT::from(0i32)])?; // the first reading takes longer than the usual 30 seconds
    let mut sql = "SELECT System.ItemPathDisplay, System.DateModified, System.ItemType FROM SystemIndex WHERE SCOPE='file:'".to_string(); if let Some(s) = since { sql += &format!(" AND System.Search.GatherTime > '{}'", stamp(s)); }
    let rows = Thing(IDispatch::try_from(&db.call("Execute", DISPATCH_METHOD, &mut [VARIANT::from(sql.as_str())])?)?); let mut out = Vec::new();
    while !bool::try_from(&rows.call("EOF", DISPATCH_PROPERTYGET, &mut [])?)? { unsafe {
        let block = rows.call("GetRows", DISPATCH_METHOD, &mut [VARIANT::from(2000i32)])?; let a = block.Anonymous.Anonymous.Anonymous.parray; if a.is_null() || (*a).cDims != 2 { break; } let n = SafeArrayGetUBound(a, 2)? + 1; let mut data = std::ptr::null_mut(); SafeArrayAccessData(a, &mut data)?;
        let cells = std::slice::from_raw_parts(data as *const VARIANT, n as usize * 3); for r in cells.chunks_exact(3) { if let Ok(path) = BSTR::try_from(&r[0]) { let path = String::from_utf16_lossy(&path); let kind = BSTR::try_from(&r[2]).map(|b| String::from_utf16_lossy(&b)).unwrap_or_default(); if wanted(&format!("{path}\\")) { out.push(Entry { path, day: day(&r[1]), folder: kind == "Directory" }); } } }
        SafeArrayUnaccessData(a)?;
    } }
    let _ = db.call("Close", DISPATCH_METHOD, &mut []); Ok(out)
}
/// Such dates count the days since the end of 1899.
fn day(v: &VARIANT) -> u16 { unsafe { let i = &v.Anonymous.Anonymous; if i.vt == VT_DATE { (i.Anonymous.date - 25569.0).clamp(0.0, 65535.0) as u16 } else { 0 } } }
fn stamp(secs: u64) -> String { let (days, s) = ((secs / 86400) as i64, secs % 86400); let z = days + 719468; let era = z / 146097; let doe = z - era * 146097; let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153; let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 }); format!("{:04}/{m:02}/{d:02} {:02}:{:02}:{:02}", yoe + era * 400 + (m <= 2) as i64, s / 3600, s / 60 % 60, s % 60) }

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn dates_as_the_index_wants_them() { assert_eq!(stamp(0), "1970/01/01 00:00:00"); assert_eq!(stamp(1_709_210_096), "2024/02/29 12:34:56"); assert_eq!(stamp(1_798_329_600), "2026/12/27 00:00:00"); }
    #[test] fn written_and_found_again() {
        let folder = std::env::temp_dir().join(format!("clearbar-files-{}", std::process::id())); let sub = folder.join("bin"); std::fs::create_dir_all(&sub).unwrap(); let p = |n: &str| folder.join(n).to_string_lossy().to_string(); let day = (now() / 86400) as u16;
        for n in ["Notes.txt", "My notes.txt", "keynotes.txt", "Résumé.pdf", "bin\\notes.dll", "old notes.txt"] { std::fs::write(folder.join(n), "").unwrap(); } let e = |n: &str, day| Entry { path: p(n), day, folder: false };
        write(&place(&folder), &[e("keynotes.txt", day), e("My notes.txt", day), e("bin\\notes.dll", day), e("gone notes.txt", day), e("Notes.txt", day), e("old notes.txt", 0), e("Résumé.pdf", day), Entry { path: sub.to_string_lossy().to_string(), day, folder: true }], 5_000_000_123).unwrap();
        let f = Files::open(&place(&folder)).unwrap(); assert_eq!((f.count(), f.as_of), (8, 5_000_000_123)); let names = |q: &str| f.find(q, 6).iter().map(|f| f.path.rsplit('\\').next().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(names("notes"), ["Notes.txt", "My notes.txt", "old notes.txt", "keynotes.txt", "notes.dll"]); assert_eq!(names("TXT my"), ["My notes.txt"]); assert_eq!(names("résu"), ["Résumé.pdf"]); assert!(names("n").is_empty()); assert!(f.find("bin", 6)[0].folder); drop(f);
        std::fs::write(place(&folder), &std::fs::read(place(&folder)).unwrap()[..200]).unwrap(); assert!(Files::open(&place(&folder)).is_none()); let _ = std::fs::remove_dir_all(&folder);
    }
    #[test] fn what_nobody_looks_for_is_left_out() { assert!(!wanted("C:\\x\\node_modules\\a.js\\")); assert!(!wanted("C:\\Users\\a\\AppData\\b\\")); assert!(wanted("C:\\Users\\a\\Documents\\b.txt\\")); }
}
