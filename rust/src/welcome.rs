//! What people see once, right after clearbar has taken the taskbar's place.

use crate::{installer::big_button, options::Page, panel::{Area, Hit, Layer, Panel}, panels::Which, quick::{HOVER, INK}, startup, studio::{Fill, Studio, Style, BIG, QUIET, TILE}, theme::Look, App};

pub const WIDE: f32 = 460.0; pub const TALL: f32 = 304.0; const PAD: f32 = 26.0;
const TEXT: &str = "clearbar now replaces the Windows taskbar and opens when you sign in. You can restore the Windows taskbar at any time.";

pub fn layers(s: &Studio, look: &Look, search: &str, p: &mut Panel) {
    let k = p.k; let st = Style::plain(14.0, QUIET); let lines = s.lines(TEXT, WIDE - 2.0 * PAD, &st, 3);
    let words = Layer::new(s, k, Area::new(0.0, 0.0, WIDE, 236.0), true, |p, _| {
        p.text("Welcome to clearbar", PAD, 42.0, &Style { font: BIG, weight: 600, ..Style::plain(24.0, INK) }); for (i, l) in lines.iter().enumerate() { p.text(l, PAD, 78.0 + 21.0 * i as f32, &st); }
        for (i, (key, what)) in [(search, "Search"), ("Windows key", "Start menu"), ("Right-click", "Menu and settings")].iter().enumerate() { let y = 136.0 + 34.0 * i as f32; let small = Style::plain(12.5, INK); p.round(PAD, y - 13.0, 104.0, 26.0, 9.0, Fill::One(HOVER)); p.text(key, PAD + (104.0 - s.measure(key, &small).0) / 2.0, y, &small); p.text(what, PAD + 118.0, y, &Style::plain(14.0, INK)); }
    });
    let wide = (WIDE - 2.0 * PAD - 16.0) / 3.0; let buttons = Layer::new(s, k, Area::new(PAD, 240.0, WIDE - 2.0 * PAD, 42.0), true, |p, o| for (i, (hit, name, fill)) in [(Hit::Cancel, "Restore", TILE), (Hit::Edit, "Choose a theme", HOVER), (Hit::Connect, "Continue", look.deep & 0xFF_FFFF | 0x5A00_0000)].into_iter().enumerate() { big_button(s, p, o, hit, name, Area::new(PAD + (wide + 8.0) * i as f32, 240.0, wide, 42.0), fill, true); }); p.fill(vec![words, buttons]);
}

impl App {
    /// The first start after it was installed: in the place of the taskbar, with tray icons, and from now on with Windows.
    pub fn first_start(&mut self) { self.settings.set("ReplaceTaskbar", true.into()); self.settings.set("TrayIcons", true.into()); let f = self.settings.folder.clone(); startup::switch(true, &f); self.after(1500, |a| { let n = a.main_bar(); a.toggle(Which::Welcome, n, ""); }); }
    pub fn press_welcome(&mut self, h: Hit) { let n = self.shown.as_ref().map_or(0, |s| s.bar); match h { Hit::Cancel => { self.dismiss(true); self.replace_taskbar(false); } Hit::Edit => self.open_options(n, Page::Themes), Hit::Connect => self.dismiss(true), _ => {} } }
}

#[cfg(test)] mod tests {
    use super::*; use windows::Win32::Foundation::RECT;
    #[test] #[ignore] fn pictures_of_the_welcome() { crate::win::register().ok(); let s = Studio::new().unwrap(); let look = crate::theme::Settings::load(std::env::temp_dir().join("clearbar-none")).look; let screen = crate::screens::Screen { id: 1, name: "x".into(), rect: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, first: true, dpi: 120 }; let mut p = Panel::new("t", (WIDE, TALL), TALL, 26.0, crate::panel::Place::Above(960, 1000), &screen, &look, None, &s, false).unwrap(); layers(&s, &look, "Alt+Space", &mut p); p.picture(&look, &Default::default(), "welcome.bmp"); }
}
