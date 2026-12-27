//! The settings, kept in the same settings.json as before, and the themes. What this version doesn't know in the file stays in it.

use serde_json::Value;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Falling { pub shape: String, pub colours: Vec<u32>, pub count: f32, pub size: (f32, f32), pub seconds: f32, pub sway: f32, pub rise: bool, pub spin: bool }
#[derive(Clone, Debug)]
pub struct Pack { pub id: String, pub name: String, pub about: String, pub from: String, pub until: String, pub light: u32, pub deep: u32, pub ink: u32, pub start: Option<String>, pub lights: Vec<u32>, pub fall: Option<Falling> }

#[derive(Clone, Debug)]
pub struct Clock { pub hours: String, pub half: bool, pub seconds: bool, pub day: String, pub date: String, pub month_first: bool, pub time_first: bool, pub font: &'static str, pub weight: i32, pub size: f32, pub highlight: bool }

/// What the settings come to.
#[derive(Clone, Debug)]
pub struct Look { pub bar: f32, pub panel: f32, pub light: u32, pub deep: u32, pub ink: u32, pub start: String, pub scale: f32, pub time: f32, pub magnify: bool, pub every_screen: bool, /// Windows was told to show no animations.
    pub still: bool, pub pack: Option<Pack>, pub clock: Clock }

pub struct Settings { pub folder: PathBuf, all: Value, packs: Vec<Pack>, pub look: Look }

fn colour(v: &Value) -> Option<u32> { let s = v.as_str()?; if s.len() != 7 || !s.starts_with('#') { return None; } u32::from_str_radix(&s[1..], 16).ok().map(|c| c | 0xFF00_0000) }
fn text(v: &Value) -> String { v.as_str().unwrap_or("").to_string() }

/// The list can come from the internet, so all of it is checked, and limited to what a small computer can draw.
pub fn packs(json: &str) -> Vec<Pack> {
    let Ok(all) = serde_json::from_str::<Value>(json) else { return vec![] }; if json.len() > 200_000 || all["format"].as_i64().unwrap_or(9) > 1 { return vec![]; }
    all["packs"].as_array().into_iter().flatten().take(60).filter_map(|p| {
        let id = text(&p["id"]); if id.is_empty() || id.len() > 40 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { return None; }
        let (name, about) = (text(&p["name"]), text(&p["about"])); if name.is_empty() || name.chars().count() > 40 || about.chars().count() > 80 { return None; }
        let colours = |v: &Value| -> Option<Vec<u32>> { v.as_array().map_or(Some(vec![]), |a| if a.len() > 8 { None } else { a.iter().map(colour).collect() }) };
        let known = |s: String| if crate::shapes::find(&s).is_some() { Some(s) } else { None }; let number = |v: &Value, or: f64| v.as_f64().unwrap_or(or) as f32;
        let fall = match &p["fall"] { Value::Null => None, f => { let colours = colours(&f["colours"]).filter(|c| !c.is_empty())?; let small = number(&f["size"][0], 3.0).clamp(1.0, 14.0); let s = number(&f["seconds"], 10.0);
            Some(Falling { shape: known(text(&f["shape"]))?, colours, count: number(&f["count"], 8.0).clamp(1.0, 18.0), size: (small, number(&f["size"][1], 6.0).clamp(small, 14.0)), seconds: if s <= 0.0 { 0.0 } else { s.clamp(4.0, 40.0) }, sway: number(&f["sway"], 0.0).clamp(0.0, 30.0), rise: f["rise"] == true, spin: f["spin"] == true }) } };
        Some(Pack { id, name, about, from: text(&p["from"]), until: text(&p["until"]), light: colour(&p["light"])?, deep: colour(&p["deep"])?, ink: colour(&p["ink"])?, start: known(text(&p["start"])), lights: colours(&p["lights"])?, fall })
    }).collect()
}

/// Some seasons go past the end of the year.
pub fn in_season(from: &str, until: &str, today: &str) -> bool { !from.is_empty() && !until.is_empty() && if from <= until { from <= today && today <= until } else { today >= from || today <= until } }

impl Look {
    /// A light tone and a deeper one, like light on metal.
    pub fn highlight(name: &str) -> (u32, u32) { match name { "Ice" => (0xFFDDF0FF, 0xFF8DBDF0), "Sapphire" => (0xFF8FB4FF, 0xFF5684EC), "Sage" => (0xFFD3EADB, 0xFF8DBFA3), "Rose gold" => (0xFFF8D9CF, 0xFFD6A294), _ => (0xFFFFFFFF, 0xFFC3CCDA) } }
}

impl Settings {
    pub fn load(folder: PathBuf) -> Settings {
        let all = std::fs::read_to_string(folder.join("settings.json")).ok().and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok()).filter(Value::is_object).unwrap_or_else(|| Value::Object(Default::default()));
        let list = Self::all_packs(&folder);
        let look = Self::read(&all, &list); Settings { folder, all, packs: list, look }
    }
    /// Those that came along, and newer ones from the internet.
    fn all_packs(folder: &std::path::Path) -> Vec<Pack> { let mut list = packs(include_str!("../../packs/catalogue.json")); for newer in std::fs::read_to_string(folder.join("packs.json")).map(|s| packs(&s)).unwrap_or_default() { match list.iter_mut().find(|p| p.id == newer.id) { Some(p) => *p = newer, None => list.push(newer) } } list }
    /// Reads the themes again. True if any of them is new.
    pub fn packs_again(&mut self) -> bool { let new = Self::all_packs(&self.folder); let other = format!("{new:?}") != format!("{:?}", self.packs); if other { self.packs = new; self.again(); } other }
    /// Whether there are settings already.
    pub fn known(folder: &std::path::Path) -> bool { folder.join("settings.json").exists() }
    /// With "Seasonal", a new day can bring another theme.
    pub fn again(&mut self) { self.look = Self::read(&self.all, &self.packs); }
    pub fn packs(&self) -> &[Pack] { &self.packs }
    /// One value in a group of them.
    pub fn set_in(&mut self, group: &str, name: &str, value: Value) { let mut g = self.all[group].clone(); if !g.is_object() { g = Value::Object(Default::default()); } g[name] = value; self.set(group, g); }
    pub fn value(&self, name: &str) -> &Value { &self.all[name] }
    pub fn or(&self, name: &str, or: bool) -> bool { self.all[name].as_bool().unwrap_or(or) }
    pub fn is(&self, name: &str) -> bool { self.or(name, false) }
    pub fn number(&self, name: &str, or: i64) -> i64 { self.all[name].as_f64().map_or(or, |v| v.round() as i64) }
    /// Changed, but not written yet, for what changes many times a second.
    pub fn hold(&mut self, name: &str, value: Value) { self.all[name] = value; }
    pub fn list(&self, name: &str) -> Option<Vec<String>> { self.all[name].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).filter(|s| !s.is_empty()).map(String::from).collect()) }
    /// What was opened last, the latest first.
    pub fn recent(&self) -> Vec<String> { self.list("Recent").unwrap_or_default() }
    pub fn remember(&mut self, target: &str) { let mut r = self.recent(); r.retain(|t| !t.eq_ignore_ascii_case(target)); r.insert(0, target.into()); r.truncate(12); self.set("Recent", r.into()); }
    pub fn set(&mut self, name: &str, value: Value) { self.all[name] = value; self.again(); let _ = write(&self.folder.join("settings.json"), &serde_json::to_string_pretty(&self.all).unwrap_or_default()); }

    fn read(all: &Value, packs: &[Pack]) -> Look {
        let s = |v: &Value, n: &str, or: &str| v[n].as_str().unwrap_or(or).to_string(); let b = |v: &Value, n: &str, or: bool| v[n].as_bool().unwrap_or(or);
        let (bar, panel) = match s(all, "Glass", "").as_str() { "Clear" => (0.22, 0.42), "Deep" => (0.66, 0.76), _ => (0.38, 0.56) };
        let wanted = s(all, "Pack", ""); let today = crate::status::today();
        let pack = packs.iter().find(|p| if wanted == "season" { in_season(&p.from, &p.until, &today) } else { p.id == wanted }).cloned();
        let (light, deep) = match &pack { Some(p) => (p.light, p.deep), None => Look::highlight(&s(all, "Highlight", "")) }; let still = crate::status::still();
        let c = &all["Clock"];
        let clock = Clock {
            hours: s(c, "Hours", "Windows"), half: b(c, "Half", true), seconds: b(c, "Seconds", false), day: s(c, "Day", "Short"), date: s(c, "Date", "Short"), month_first: b(c, "MonthFirst", false), time_first: b(c, "TimeFirst", false),
            font: match s(c, "Font", "").as_str() { "Technical" => "Bahnschrift", "Classic" => "Georgia", "Code" => "Cascadia Mono", _ => crate::studio::TEXT }, weight: match s(c, "Weight", "").as_str() { "Light" => 400, "Bold" => 700, _ => 600 },
            size: match s(c, "Size", "").as_str() { "Small" => 12.0, "Large" => 15.0, _ => 13.0 }, highlight: s(c, "Colour", "") == "Highlight",
        };
        Look { bar, panel, light, deep, ink: pack.as_ref().map_or(0xFF0C121E, |p| p.ink), start: pack.as_ref().and_then(|p| p.start.clone()).unwrap_or("start".into()), scale: match s(all, "Size", "").as_str() { "Compact" => 0.84, "Large" => 1.16, _ => 1.0 },
            still, time: if still { 0.01 } else { 1.0 } * match s(all, "Motion", "").as_str() { "Quick" => 0.6, "Soft" => 1.6, _ => 1.0 }, magnify: b(all, "Magnify", true), every_screen: b(all, "EveryScreen", true), pack, clock }
    }
}

/// Beside the old file first, then in its place: whatever happens in between, one of them is whole.
pub fn write(file: &std::path::Path, text: &str) -> std::io::Result<()> { let mut new = file.as_os_str().to_owned(); new.push(".new"); std::fs::write(&new, text)?; std::fs::rename(&new, file) }

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn all_themes_that_came_along_are_sound() { let all = packs(include_str!("../../packs/catalogue.json")); let raw: Value = serde_json::from_str(include_str!("../../packs/catalogue.json")).unwrap(); assert_eq!(all.len(), raw["packs"].as_array().unwrap().len()); }
    #[test] fn a_season_can_pass_the_new_year() { assert!(in_season("12-31", "01-03", "01-02")); assert!(in_season("12-31", "01-03", "12-31")); assert!(!in_season("12-31", "01-03", "02-01")); assert!(in_season("12-01", "12-30", "12-27")); }
    #[test] fn a_bad_theme_is_left_out() { assert!(packs(r##"{"format":1,"packs":[{"id":"x","name":"X","light":"red","deep":"#000000","ink":"#000000"}]}"##).is_empty()); assert!(packs("nonsense").is_empty()); }
    #[test] fn one_value_in_a_group_leaves_the_others() { let folder = std::env::temp_dir().join("clearbar-group"); std::fs::create_dir_all(&folder).unwrap(); std::fs::write(folder.join("settings.json"), r#"{"Clock":{"Day":"Full","New":1},"TrayShown":7,"Other":[1]}"#).unwrap(); let mut s = Settings::load(folder.clone()); s.set_in("Clock", "Seconds", true.into()); s.set_in("TrayShown", "a.exe 1", false.into()); let s = Settings::load(folder.clone()); assert_eq!(s.value("Clock"), &serde_json::json!({ "Day": "Full", "New": 1, "Seconds": true })); assert_eq!(s.value("TrayShown"), &serde_json::json!({ "a.exe 1": false })); assert_eq!(s.value("Other"), &serde_json::json!([1])); assert!(s.look.clock.seconds); let _ = std::fs::remove_dir_all(folder); }
    #[test] fn odd_settings_do_no_harm() { let l = Settings::read(&serde_json::json!({"Glass": 3, "Clock": null, "Pack": "none such", "Size": []}), &[]); assert_eq!(l.scale, 1.0); assert!(l.pack.is_none()); }
}
