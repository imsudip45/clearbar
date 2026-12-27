//! Finds programs, settings and files by their names, and works out sums. All of it is at hand, so nothing waits for the disk.

use crate::files::Files;
use std::cmp::Ordering;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)] pub enum Kind { App, Setting, File, Folder, Sum, Web }
#[derive(Clone, PartialEq, Debug)] pub struct Hit { pub name: String, pub detail: String, pub kind: Kind, pub target: String, pub section: Option<&'static str> }
impl Hit {
    pub fn new(name: &str, detail: &str, kind: Kind, target: &str) -> Hit { Hit { name: name.into(), detail: detail.into(), kind, target: target.into(), section: None } }
    /// What its icon is taken from.
    pub fn icon(&self) -> &str { if self.kind == Kind::Setting { "shell:AppsFolder\\windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel" } else { &self.target } }
}

const SETTINGS: [(&str, &str); 21] = [("Wi-Fi", "network-wifi"), ("Bluetooth", "bluetooth"), ("Display", "display"), ("Night light", "nightlight"), ("Sound", "sound"), ("Notifications", "notifications"), ("Focus", "quiethours"), ("Battery", "powersleep"), ("Storage", "storagesense"), ("Wallpaper", "personalization-background"),
    ("Colours", "colors"), ("Taskbar", "taskbar"), ("Installed apps", "appsfeatures"), ("Default apps", "defaultapps"), ("Date & time", "dateandtime"), ("Language", "regionlanguage"), ("Mouse", "mousetouchpad"), ("Printers", "printers"), ("VPN", "network-vpn"), ("Windows Update", "windowsupdate"), ("About", "about")];

/// How well a name fits, the smaller the better. 9: not at all.
fn rank(name: &str, q: &str) -> u8 {
    let mut n = name.to_lowercase(); if n.contains('-') && !q.contains('-') { n = n.replace('-', ""); } // wifi finds Wi-Fi
    if n == q { return 0; } if n.starts_with(q) { return 1; } if n.contains(&format!(" {q}")) { return 2; } let long = q.chars().count();
    if (2..6).contains(&long) && name.to_lowercase().split([' ', '-']).filter_map(|w| w.chars().next()).collect::<String>().starts_with(q) { return 3; }
    if long > 1 && n.contains(q) { 4 } else { 9 }
}

/// Everything that matches, best first. The last line leads to the web.
pub fn find(query: &str, apps: &[Hit], recent: &[String], files: Option<&Files>) -> Vec<Hit> {
    let query = query.trim(); let mut out = Vec::new(); if query.is_empty() { return out; } let q = query.to_lowercase(); let within = |section, mut h: Hit| { h.section = Some(section); h };
    if let Some(sum) = solve(query) { out.push(within("Calculator", Hit::new(&sum, &format!("{query} ="), Kind::Sum, &sum))); }
    let settings: Vec<Hit> = SETTINGS.iter().map(|(n, t)| Hit::new(n, "Settings", Kind::Setting, &format!("ms-settings:{t}"))).collect();
    let mut all: Vec<((u8, bool, Kind, usize), &Hit)> = apps.iter().chain(&settings).filter_map(|h| { let r = rank(&h.name, &q); if r == 9 { None } else { Some(((r, !recent.iter().any(|t| t.eq_ignore_ascii_case(&h.target)), h.kind, h.name.chars().count()), h)) } }).collect(); all.sort_by(|a, b| a.0.cmp(&b.0));
    let best = out.is_empty() && all.first().is_some_and(|a| a.0.0 <= 2); if best { out.push(within("Best match", all.remove(0).1.clone())); }
    let mut group = |section, hits: Vec<Hit>| for (i, h) in hits.into_iter().enumerate() { out.push(if i == 0 { within(section, h) } else { h }); }; let of = |k: Kind, n: usize| all.iter().filter(|a| a.1.kind == k).take(n).map(|a| a.1.clone()).collect::<Vec<_>>();
    group("Apps", of(Kind::App, if best { 4 } else { 5 })); group("Settings", of(Kind::Setting, 3));
    group("Files", files.map_or(vec![], |f| f.find(query, 6)).into_iter().map(|f| Hit::new(f.path.rsplit('\\').next().unwrap_or(""), &lies(&f.path, &std::env::var("USERPROFILE").unwrap_or_default()), if f.folder { Kind::Folder } else { Kind::File }, &f.path)).collect());
    out.push(within("Web", Hit::new(query, "Google", Kind::Web, &format!("https://www.google.com/search?q={}", escape(query))))); out
}

/// Where a file lies, in a few words.
fn lies(path: &str, home: &str) -> String {
    let folder = path.rsplit_once('\\').map_or("", |p| p.0); let cut = folder.get(..home.len()).filter(|p| !home.is_empty() && p.eq_ignore_ascii_case(home) && matches!(folder.as_bytes().get(home.len()), None | Some(b'\\')));
    let folder = if cut.is_some() { folder[home.len()..].trim_start_matches('\\') } else { folder }; if folder.is_empty() { return "Home".into(); }
    let parts: Vec<&str> = folder.split('\\').filter(|p| !p.is_empty()).collect(); if parts.len() <= 3 { parts.join(" › ") } else { format!("… › {}", parts[parts.len() - 3..].join(" › ")) }
}
fn escape(t: &str) -> String { t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

/// What was opened from here before, then what is in the dock, then what most people have.
pub fn suggested(apps: &[Hit], recent: &[String], dock: &[Hit], count: usize) -> Vec<Hit> {
    let known = |t: &String| apps.iter().find(|a| a.target.eq_ignore_ascii_case(t)); let named = |n: &&str| apps.iter().find(|a| a.name == **n); let mut out: Vec<Hit> = Vec::new();
    for h in recent.iter().filter_map(known).chain(dock).chain(["Settings", "Calculator", "Notepad", "Microsoft Store", "Photos", "Snipping Tool", "Terminal", "Paint"].iter().filter_map(named)) { if out.len() < count && !out.iter().any(|o| o.name.to_lowercase() == h.name.to_lowercase()) { out.push(h.clone()); } } out
}
pub fn by_name(a: &Hit, b: &Hit) -> Ordering { a.name.to_lowercase().cmp(&b.name.to_lowercase()) }

/// Sums such as 12*(3+4) or 15% * 80. Nothing if it isn't one.
pub fn solve(text: &str) -> Option<String> {
    let s: Vec<char> = text.trim_end_matches([' ', '=']).chars().filter(|c| !c.is_whitespace()).map(|c| match c { '×' | 'x' => '*', '÷' => '/', c => c }).collect();
    if s.len() < 3 || s.len() > 200 || s.iter().any(|c| !c.is_ascii_digit() && !"+-*/().,%^".contains(*c)) || !s.iter().any(char::is_ascii_digit) || !s[1..].iter().any(|c| "+-*/^%".contains(*c)) { return None; }
    let mut p = Sum { s: s.into_iter().filter(|c| *c != ',').collect(), i: 0, deep: 0 }; let v = p.add()?; if p.i != p.s.len() || !v.is_finite() { return None; } Some(shown(v))
}
struct Sum { s: Vec<char>, i: usize, deep: u32 }
impl Sum {
    fn peek(&self) -> char { self.s.get(self.i).copied().unwrap_or(' ') }
    fn add(&mut self) -> Option<f64> { let mut v = self.times()?; loop { match self.peek() { '+' => { self.i += 1; v += self.times()?; } '-' => { self.i += 1; v -= self.times()?; } _ => return Some(v) } } }
    fn times(&mut self) -> Option<f64> { let mut v = self.power()?; loop { match self.peek() { '*' => { self.i += 1; v *= self.power()?; } '/' => { self.i += 1; v /= self.power()?; } _ => return Some(v) } } }
    fn power(&mut self) -> Option<f64> { self.deep += 1; if self.deep > 60 { return None; } let mut v = self.one()?; if self.peek() == '^' { self.i += 1; v = v.powf(self.power()?); } self.deep -= 1; Some(v) }
    fn one(&mut self) -> Option<f64> {
        let mut v = match self.peek() { '-' => { self.i += 1; return Some(-self.power()?); } '(' => { self.i += 1; let v = self.add()?; if self.peek() != ')' { return None; } self.i += 1; v } _ => { let a = self.i; while self.peek().is_ascii_digit() || self.peek() == '.' { self.i += 1; } self.s[a..self.i].iter().collect::<String>().parse().ok()? } };
        while self.peek() == '%' { self.i += 1; v /= 100.0; } Some(v)
    }
}
/// With commas between the thousands, and no more digits than make sense.
fn shown(v: f64) -> String {
    let t = format!("{v:.10}"); let t = t.trim_end_matches('0').trim_end_matches('.'); let (sign, t) = t.strip_prefix('-').map_or(("", t), |t| ("-", t)); let (whole, part) = t.split_once('.').map_or((t, ""), |p| p); if t == "0" { return "0".into(); }
    let mut out = String::new(); for (i, c) in whole.chars().enumerate() { if i > 0 && (whole.len() - i) % 3 == 0 { out.push(','); } out.push(c); } format!("{sign}{out}{}{part}", if part.is_empty() { "" } else { "." })
}

#[cfg(test)] mod tests {
    use super::*;
    fn apps() -> Vec<Hit> { ["Notepad", "Visual Studio Code", "Microsoft Edge", "Calculator", "Sticky Notes", "OneNote"].iter().map(|n| Hit::new(n, "App", Kind::App, &format!("shell:AppsFolder\\{n}"))).collect() }
    fn names(q: &str) -> Vec<String> { find(q, &apps(), &[], None).into_iter().map(|h| h.name).collect() }
    #[test] fn sums() { for (q, a) in [("12*(3+4)", "84"), ("15% * 80", "12"), ("2^3^2", "512"), ("-2^2", "-4"), ("1,000 x 3", "3,000"), ("1/3", "0.3333333333"), ("0.1+0.2", "0.3"), ("10/4=", "2.5"), ("1234567.5*2", "2,469,135"), ("5-5", "0")] { assert_eq!(solve(q).as_deref(), Some(a), "{q}"); } for q in ["12", "1/0", "2+", "(1+2", "note", "2026-", "...", "%%%", "()+1", "12)"] { assert_eq!(solve(q), None, "{q}"); } assert_eq!(solve(&"(".repeat(150)), None); }
    #[test] fn the_beginning_of_a_name_comes_first() { assert_eq!(names("note")[..3], ["Notepad", "Sticky Notes", "OneNote"]); assert_eq!(names("edge")[0], "Microsoft Edge"); }
    #[test] fn first_letters_and_missing_dashes() { assert_eq!(names("vsc")[0], "Visual Studio Code"); assert_eq!(names("wifi")[0], "Wi-Fi"); assert_eq!(names("wi-fi")[0], "Wi-Fi"); }
    #[test] fn headings_only_above_the_first() { let r = find("note", &apps(), &[], None); assert_eq!(r.iter().map(|h| h.section).collect::<Vec<_>>(), [Some("Best match"), Some("Apps"), None, Some("Web")]); let r = find("2+2", &apps(), &[], None); assert_eq!((r[0].section, r[0].name.as_str(), r.len()), (Some("Calculator"), "4", 2)); }
    #[test] fn what_was_used_before_goes_ahead() { let recent = vec!["shell:AppsFolder\\OneNote".to_string()]; let r = find("o", &apps(), &recent, None); assert_eq!(r[0].name, "OneNote"); assert_eq!(suggested(&apps(), &recent, &[Hit::new("Microsoft Edge", "", Kind::App, "e")], 3).iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), ["OneNote", "Microsoft Edge", "Calculator"]); }
    #[test] fn places_in_few_words() { let h = "C:\\Users\\a"; assert_eq!(lies("C:\\Users\\a\\x.txt", h), "Home"); assert_eq!(lies("C:\\Users\\a\\Documents\\x.txt", h), "Documents"); assert_eq!(lies("C:\\Users\\ab\\x.txt", h), "C: › Users › ab"); assert_eq!(lies("C:\\Users\\a\\1\\2\\3\\4\\x", h), "… › 2 › 3 › 4"); assert_eq!(escape("a b&ü"), "a%20b%26%C3%BC"); }
}
