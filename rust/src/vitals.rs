//! How busy the computer is, measured the way Task Manager does it, with the counters of Windows. Only while somebody looks at it.

use crate::{apps, status, worker};
use std::{collections::{HashMap, HashSet}, time::Instant};
use windows::{core::*, Win32::{NetworkManagement::IpHelper::*, System::{Performance::*, Registry::HKEY_LOCAL_MACHINE, SystemInformation::*}}};

/// Speeds are in bytes a second. No graphics card means that there is nothing to measure.
#[derive(Clone, Default, Debug)] pub struct Reading { pub cpu: f64, pub ghz: f64, pub used: f64, pub all: f64, pub disk: f64, pub disk_speed: f64, pub down: f64, pub up: f64, pub gpu: Option<f64>, pub processes: usize, pub programs: Vec<Busy> }
/// A program with all its processes.
#[derive(Clone, Default, Debug)] pub struct Busy { pub path: String, pub name: String, pub ids: Vec<u32>, pub cpu: f64, pub memory: u64 }

struct Query { query: PDH_HQUERY, cpu: PDH_HCOUNTER, speed: PDH_HCOUNTER, idle: PDH_HCOUNTER, bytes: PDH_HCOUNTER, gpu: Option<PDH_HCOUNTER> }
const NUMBER: PDH_FMT = PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000); // not cut off at 100
impl Query {
    fn new() -> Query { unsafe {
        let mut query = PDH_HQUERY::default(); PdhOpenQueryW(PCWSTR::null(), 0, &mut query); let add = |path: PCWSTR| { let mut c = PDH_HCOUNTER::default(); (PdhAddEnglishCounterW(query, path, 0, &mut c) == 0).then_some(c) };
        Query { cpu: add(w!("\\Processor Information(_Total)\\% Processor Utility")).unwrap_or_default(), speed: add(w!("\\Processor Information(_Total)\\% Processor Performance")).unwrap_or_default(), idle: add(w!("\\PhysicalDisk(_Total)\\% Idle Time")).unwrap_or_default(), bytes: add(w!("\\PhysicalDisk(_Total)\\Disk Bytes/sec")).unwrap_or_default(), gpu: add(w!("\\GPU Engine(*)\\Utilization Percentage")), query }
    } }
    fn get(&self, c: PDH_HCOUNTER, or: f64) -> f64 { if c.0.is_null() { return or; } let mut v = PDH_FMT_COUNTERVALUE::default(); unsafe { if PdhGetFormattedCounterValue(c, NUMBER, None, &mut v) == 0 && v.CStatus < 2 && v.Anonymous.doubleValue.is_finite() { v.Anonymous.doubleValue } else { or } } }
    /// The busiest part of the graphics card counts, as in Task Manager. Each part is shared by many programs.
    fn gpu(&self) -> Option<f64> { unsafe {
        let c = self.gpu?; let (mut size, mut n) = (0, 0); PdhGetFormattedCounterArrayW(c, NUMBER, &mut size, &mut n, None); if size == 0 { return None; }
        let mut room = vec![0u64; size as usize / 8 + 1]; let items = room.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W; if PdhGetFormattedCounterArrayW(c, NUMBER, &mut size, &mut n, Some(items)) != 0 { return Some(0.0); }
        let mut parts: HashMap<String, f64> = HashMap::new(); for i in std::slice::from_raw_parts(items, n as usize) { let v = i.FmtValue.Anonymous.doubleValue; if i.FmtValue.CStatus < 2 && v > 0.0 { let name = i.szName.to_string().unwrap_or_default(); if let Some(at) = name.find("luid") { *parts.entry(name[at..].to_string()).or_default() += v; } } }
        Some(parts.into_values().fold(0.0, f64::max).min(100.0))
    } }
}
impl Drop for Query { fn drop(&mut self) { unsafe { PdhCloseQuery(self.query); } } }

pub struct Vitals { query: Query, base: f64, net: Option<(u64, u64, Instant)>, before: HashMap<u32, i64>, looked: Instant, known: HashMap<(u32, i64), (String, String)>, names: HashMap<String, String>, cores: f64 }
impl Vitals {
    pub fn new() -> Vitals {
        let base = worker::number(HKEY_LOCAL_MACHINE, "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "~MHz").unwrap_or(0) as f64 / 1000.0; let mut i = SYSTEM_INFO::default(); unsafe { GetSystemInfo(&mut i); }
        Vitals { query: Query::new(), base, net: None, before: HashMap::new(), looked: Instant::now(), known: HashMap::new(), names: HashMap::new(), cores: i.dwNumberOfProcessors.max(1) as f64 }
    }
    /// The first answer has no speeds yet, as these need two looks.
    pub fn look(&mut self) -> Reading {
        unsafe { PdhCollectQueryData(self.query.query); } let q = &self.query; let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() }; let _ = unsafe { GlobalMemoryStatusEx(&mut m) };
        let (cpu, ghz, disk, disk_speed, gpu) = (q.get(q.cpu, 0.0).clamp(0.0, 100.0), self.base * q.get(q.speed, 100.0) / 100.0, (100.0 - q.get(q.idle, 100.0)).clamp(0.0, 100.0), q.get(q.bytes, 0.0), q.gpu()); let (down, up) = self.net(); let (programs, processes) = self.programs();
        Reading { cpu, ghz, used: (m.ullTotalPhys - m.ullAvailPhys) as f64, all: (m.ullTotalPhys as f64).max(1.0), disk, disk_speed, down, up, gpu, processes, programs }
    }
    fn net(&mut self) -> (f64, f64) {
        let (mut down, mut up) = (0, 0); for i in status::online() { let mut row = MIB_IF_ROW2 { InterfaceIndex: i, ..Default::default() }; if unsafe { GetIfEntry2(&mut row) }.is_ok() { down += row.InOctets; up += row.OutOctets; } }
        let now = Instant::now(); let old = self.net.replace((down, up, now)); match old { Some((d, u, at)) if down >= d && up >= u => { let s = (now - at).as_secs_f64().max(0.05); ((down - d) as f64 / s, (up - u) as f64 / s) } _ => (0.0, 0.0) }
    }
    fn programs(&mut self) -> (Vec<Busy>, usize) {
        let all = processes(); let now = Instant::now(); let span = if self.before.is_empty() { 0.0 } else { (now - self.looked).as_secs_f64() * 1e7 * self.cores }; let mut alive = HashSet::new(); let mut groups: HashMap<String, Busy> = HashMap::new();
        for p in &all {
            let names = &mut self.names; let (path, name) = self.known.entry((p.id, p.born)).or_insert_with(|| { let path = apps::path(p.id).unwrap_or_default(); let key = if path.is_empty() { p.image.clone() } else { path.clone() }; let name = names.entry(key).or_insert_with(|| name_of(&path, &p.image)).clone(); (path, name) }); alive.insert((p.id, p.born));
            let cpu = match self.before.get(&p.id) { Some(&old) if span > 0.0 && p.time >= old => 100.0 * (p.time - old) as f64 / span, _ => 0.0 };
            let b = groups.entry(if path.is_empty() { p.image.to_lowercase() } else { path.to_lowercase() }).or_insert_with(|| Busy { path: path.clone(), name: name.clone(), ..Default::default() }); b.ids.push(p.id); b.cpu = (b.cpu + cpu).min(100.0); b.memory += p.memory;
        }
        self.known.retain(|k, _| alive.contains(k)); self.before = all.iter().map(|p| (p.id, p.time)).collect(); self.looked = now; (groups.into_values().collect(), all.len())
    }
}
fn name_of(path: &str, image: &str) -> String { let plain = || image.strip_suffix(".exe").or(image.strip_suffix(".EXE")).unwrap_or(image).to_string(); if path.is_empty() { plain() } else { worker::name(path) } }

struct Process { id: u32, born: i64, time: i64, memory: u64, image: String }
pub fn count() -> usize { processes().len() }
/// All processes from one question to Windows. Asking for each on its own would take many times as long.
fn processes() -> Vec<Process> {
    windows::core::link!("ntdll.dll" "system" fn NtQuerySystemInformation(what: i32, room: *mut core::ffi::c_void, size: u32, needed: *mut u32) -> i32);
    let mut size = 600_000u32; let room = loop { let mut room = vec![0u64; size as usize / 8]; let mut needed = 0; let r = unsafe { NtQuerySystemInformation(5, room.as_mut_ptr() as *mut _, size, &mut needed) }; if r == 0 { break room; } if r != 0xC000_0004u32 as i32 || size > 50_000_000 { return vec![]; } size = (size * 2).max(needed + 65536) / 8 * 8; };
    let mut out = Vec::new(); let mut p = room.as_ptr() as *const u8;
    unsafe { loop {
        let at = |n: usize| (p.add(n) as *const i64).read_unaligned(); let id = at(0x50) as u32; let next = (p as *const u32).read_unaligned();
        if id != 0 { let long = (p.add(0x38) as *const u16).read_unaligned() as usize / 2; let text = at(0x40) as *const u16; let image = if long > 0 && !text.is_null() { String::from_utf16_lossy(std::slice::from_raw_parts(text, long)) } else { "System".into() }; out.push(Process { id, born: at(0x20), time: at(0x28) + at(0x30), memory: at(8) as u64, image }); }
        if next == 0 { break; } p = p.add(next as usize);
    } } out
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn finds_itself_and_what_it_does() {
        let mut v = Vitals::new(); v.look(); let t = Instant::now(); let mut n = 0u64; while t.elapsed().as_millis() < 400 { n = std::hint::black_box(n + 1); } let r = v.look();
        let own = r.programs.iter().find(|p| p.ids.contains(&std::process::id())).expect("not in the list"); assert!(own.cpu > 100.0 / v.cores * 0.5 && own.cpu <= 100.0, "{}", own.cpu); assert!(own.memory > 100_000);
        assert!(r.processes > 10 && r.used > 0.0 && r.used < r.all && r.ghz > 0.1 && (0.0..=100.0).contains(&r.cpu) && (0.0..=100.0).contains(&r.disk)); assert!(r.programs.iter().all(|p| !p.name.is_empty()));
    }
    #[test] #[ignore] fn how_long_a_look_takes() { let t = Instant::now(); let mut v = Vitals::new(); println!("counters {} ms", t.elapsed().as_millis()); for _ in 0..4 { let t = Instant::now(); let r = v.look(); println!("look {} ms, {:.0}%, gpu {:?}", t.elapsed().as_millis(), r.cpu, r.gpu); std::thread::sleep(std::time::Duration::from_millis(500)); } }
}
