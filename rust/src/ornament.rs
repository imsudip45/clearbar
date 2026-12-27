//! What a theme brings: a string of lights, and things that fall or rise. Each is drawn once, and then only put in another place,
//! with every picture the screen shows, which costs next to nothing.

use crate::{pix::{Pix, View}, studio::Studio, theme::Pack};
use std::f32::consts::PI;

struct Piece { image: Pix, x: f32, y: f32, size: f32, light: f32, angle: f32, time: f32, ahead: f32, way: f32 }
struct Lamps { glow: Vec<Pix>, lamp: Vec<Pix>, n: usize, step_y: f32, sag: f32 }
pub struct Ornament { pieces: Vec<Piece>, lamps: Option<Lamps>, wide: f32, tall: f32, k: f32, sway: f32, rise: bool, spin: bool, twinkles: bool }

const SLIM: f32 = 40.0; // the line at the top
fn wave(t: f64, seconds: f32) -> f32 { (0.5 - 0.5 * (std::f64::consts::PI * t / seconds as f64).cos()) as f32 }

impl Ornament {
    /// For a piece of glass this wide and tall, in units of 1/96 inch.
    pub fn new(p: &Pack, s: &Studio, wide: f32, tall: f32, k: f32, radius: f32) -> Ornament {
        let slim = tall < SLIM; let mut seed = p.id.len() as u32 * 7 + wide as u32; let mut any = || { seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (seed >> 8) as f32 / 16_777_216.0 };
        let mut o = Ornament { pieces: vec![], lamps: None, wide, tall, k, sway: 0.0, rise: false, spin: false, twinkles: false };
        if let Some(f) = &p.fall {
            (o.sway, o.rise, o.spin, o.twinkles) = (f.sway, f.rise, f.spin, f.seconds == 0.0); let n = ((f.count * wide / 300.0).round() as i32).clamp(3, if slim { 32 } else { 24 });
            for i in 0..n {
                let size = (f.size.0 + any() * (f.size.1 - f.size.0)) * if slim { 0.8 } else { 1.0 }; let c = f.colours[i as usize % f.colours.len()]; let px = (size * k).ceil() as i32 + 2; let mid = px as f32 / k / 2.0;
                o.pieces.push(Piece { image: s.draw(px, px, k, |g| g.shape(&f.shape, mid, mid, size, c)), size, x: (i as f32 + any()) * wide / n as f32, y: any() * tall, light: 0.45 + any() * 0.4, angle: if f.spin { any() * 2.0 * PI } else { 0.0 },
                    time: if o.twinkles { 1.6 + any() * 2.6 } else { f.seconds * (0.75 + any() * 0.6) }, ahead: any() * 40.0, way: if i % 2 == 0 { 1.0 } else { -1.0 } });
            }
        }
        if !p.lights.is_empty() {
            let (step, sag, up, glow) = if slim { (34.0, 2.5, tall - 8.0, 5.0) } else { (26.0, 4.0, 1.0, 7.0) }; let n = (((wide - 1.5 * radius) / step) as usize).max(2);
            let bead = |r: f32, with: &dyn Fn(&crate::studio::Pen, f32)| { let px = (2.0 * r * k).ceil() as i32 + 2; s.draw(px, px, k, |g| with(g, px as f32 / k / 2.0)) };
            o.lamps = Some(Lamps { n, step_y: up, sag, glow: p.lights.iter().map(|&c| bead(glow, &|g, m| for i in 1..=6 { let r = glow * i as f32 / 6.0; g.dot(m, m, r, r, (c & 0xFF_FFFF) | 0x1C00_0000); })).collect(), lamp: p.lights.iter().map(|&c| bead(2.6, &|g, m| g.dot(m, m, 2.1, 2.6, c))).collect() });
        }
        o
    }

    /// The middle of a piece, how far it is turned and how clearly it shows.
    fn stands(&self, p: &Piece, x: f32, y: f32, more: f32, t: f64) -> (f32, f32, f32, f32) {
        let k = self.k; if self.twinkles { return (x + p.x * more * k, y + p.y * k, p.angle, 0.12 + 0.78 * wave(t + p.ahead as f64, p.time)); }
        let along = ((t + p.ahead as f64) / p.time as f64).fract() as f32; let (from, to) = if self.rise { (self.tall + p.size, -p.size) } else { (-p.size, self.tall + p.size) };
        let side = self.sway * (wave(t + p.ahead as f64, p.time / 3.0) - 0.5); let angle = if self.spin { p.angle + p.way * 2.0 * PI * (t / (p.time as f64 * 1.3)).fract() as f32 } else { 0.0 };
        (x + (p.x * more + side) * k, y + (from + (to - from) * along) * k, angle, p.light)
    }
    /// The next step, where nothing but this moves: only the squares around the pieces are drawn again, and those they have just left. `back` lies behind them
    /// and `front` before them. Both begin at the row `first`. The place is where, how wide and how round the glass is.
    pub fn step(&self, v: &mut View, back: &[u32], front: &Pix, first: i32, seen: &mut Vec<bool>, (x, y, wide, radius): (f32, f32, f32, f32), t: f64) {
        const T: i32 = 16; let (cols, rows) = ((v.w + T - 1) / T, (front.h + T - 1) / T); let mut now = vec![false; (cols * rows) as usize]; let more = wide / self.wide;
        let mut mark = |l: f32, a: f32, r: f32, b: f32| for row in ((a as i32 - first).max(0) / T)..=((b as i32 - first) / T).min(rows - 1) { if b as i32 >= first { for col in (l.max(0.0) as i32 / T)..=(r as i32 / T).min(cols - 1) { if r >= 0.0 { now[(row * cols + col) as usize] = true; } } } };
        for p in &self.pieces { let (cx, cy, ..) = self.stands(p, x, y, more, t); let reach = ((p.image.w * p.image.w + p.image.h * p.image.h) as f32).sqrt() / 2.0 + 2.0; mark(cx - reach, cy - reach, cx + reach, cy + reach); }
        if let Some(l) = &self.lamps { let glow = l.glow.first().map_or(0, |g| g.h) as f32; let m = y + (l.step_y + l.sag) * self.k; mark(x, m - glow, x + wide * self.k, m + glow + 4.0 * self.k); }
        let all = seen.len() != now.len(); let changed: Vec<(i32, i32, i32)> = (0..rows).flat_map(|row| { let line = &now[(row * cols) as usize..][..cols as usize]; let was = if all { &[][..] } else { &seen[(row * cols) as usize..][..cols as usize] }; let mut runs = Vec::new(); let mut from = None; for col in 0..=cols { let on = col < cols && (all || line[col as usize] || was[col as usize]); match (on, from) { (true, None) => from = Some(col), (false, Some(a)) => { runs.push((row, a * T, (col * T).min(v.w))); from = None; } _ => {} } } runs }).collect();
        let lines = |run: &(i32, i32, i32)| { let (row, a, b) = *run; ((row * T)..((row + 1) * T).min(front.h)).map(move |r| ((r * front.w + a) as usize..(r * front.w + b) as usize, ((r + first) * front.w + a) as usize..((r + first) * front.w + b) as usize)) };
        for (from, to) in changed.iter().flat_map(lines) { v.px[to].copy_from_slice(&back[from]); } self.draw(v, x, y, wide, radius, t);
        for (from, to) in changed.iter().flat_map(lines) { for (d, &c) in v.px[to].iter_mut().zip(&front.px[from]) { if c != 0 { *d = crate::pix::over(*d, c); } } } *seen = now;
    }

    /// Where everything is at a time in seconds. The glass can have become a little wider since.
    pub fn draw(&self, v: &mut View, x: f32, y: f32, wide: f32, radius: f32, t: f64) {
        let k = self.k; let more = wide / self.wide;
        for p in &self.pieces { let (cx, cy, angle, light) = self.stands(p, x, y, more, t); v.stamp(&p.image, cx, cy, angle, light); }
        if let Some(l) = &self.lamps {
            let (left, gap) = (radius * 0.75, (wide - 1.5 * radius) / l.n as f32); let bend = |u: f32| l.step_y + 4.0 * l.sag * u * (1.0 - u);
            let dots = (gap * l.n as f32 * k) as i32; for i in 0..dots { let at = i as f32 / k / gap; let (px, py) = ((x + left * k) as i32 + i, y + bend(at.fract()) * k); let row = py as i32; for (r, a) in [(row, 1.0 - py.fract()), (row + 1, py.fract())] { if px >= 0 && px < v.w && r >= 0 && r < v.h { let d = &mut v.px[(r * v.w + px) as usize]; if *d >> 24 > 127 { *d = crate::pix::over(*d, crate::pix::pre(0x55FF_FFFF, a)); } } } }
            let m = l.lamp.len(); for i in 0..l.n { let c = i % m; let on = wave(t + 2.6 * c as f64 / m as f64, 1.3); let (cx, cy) = (x + (left + (i as f32 + 0.5) * gap) * k, y + (l.step_y + l.sag + 2.0) * k); v.stamp(&l.glow[c], cx, cy, 0.0, 0.15 + 0.85 * on); v.stamp(&l.lamp[c], cx, cy, 0.0, 0.45 + 0.55 * on); }
        }
    }
}

#[cfg(test)] mod tests {
    use super::*;
    /// Steps that only draw a part give the same picture as drawing all of it.
    #[test] fn a_step_leaves_nothing_behind() {
        let studio = Studio::new().unwrap(); let all = crate::theme::packs(include_str!("../../packs/catalogue.json")); assert!(all.len() > 5);
        for p in &all { for (w, h, k, radius, air) in [(700, 28, 1.0f32, 0.0f32, 0), (400, 300, 1.25, 20.0, 30)] {
            let o = Ornament::new(p, &studio, (w - 2 * air) as f32 / k, (h - 2 * air) as f32 / k, k, radius); let mut back = Pix::new(w, h); back.view().round(crate::pix::Round { x: air as f32, y: air as f32, w: (w - 2 * air) as f32, h: (h - 2 * air) as f32, r: radius * k }, 0xFF20_3040, 1.0);
            let mut front = Pix::new(w, h); front.view().round(crate::pix::Round { x: 60.0, y: 4.0, w: 90.0, h: 20.0, r: 4.0 }, 0x80FF_FFFF, 1.0); let place = (air as f32, air as f32, (w - 2 * air) as f32 / k, radius); let (mut own, mut seen) = (Pix::new(w, h), vec![]);
            for i in 0..90 { let t = i as f64 * 0.21; o.step(&mut own.view(), &back.px, &front, 0, &mut seen, place, t); let mut whole = back.clone(); o.draw(&mut whole.view(), place.0, place.1, place.2, radius, t); whole.view().put(&front, 0, 0); assert!(own.px == whole.px, "{} {w} {i}", p.id); }
        } }
    }
}
