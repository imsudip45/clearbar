//! Pictures in memory and the few ways of putting one on another. All of it is done by the processor, so no graphics card is needed.
//! Colours are 0xAARRGGBB, and in pictures already multiplied by their opacity.

#[derive(Clone, Default)]
pub struct Pix { pub w: i32, pub h: i32, pub px: Vec<u32> }

/// Something to draw on: a picture, or the memory of a window.
pub struct View<'a> { pub w: i32, pub h: i32, pub px: &'a mut [u32] }

const M: u32 = 0x00FF_00FF;

/// All four parts of a colour times a / 255.
#[inline] pub fn fade(c: u32, a: u32) -> u32 {
    let rb = (c & M) * a + 0x0080_0080; let ag = ((c >> 8) & M) * a + 0x0080_0080;
    (((rb + ((rb >> 8) & M)) >> 8) & M) | ((ag + ((ag >> 8) & M)) & !M)
}
#[inline] pub fn over(under: u32, c: u32) -> u32 {
    match c >> 24 { 255 => c, 0 => under, a => c.wrapping_add(fade(under, 255 - a)) }
}
#[inline] fn mix(a: u32, b: u32, t: u32) -> u32 {
    let s = 256 - t;
    ((((a & M) * s + (b & M) * t) >> 8) & M) | ((((a >> 8) & M) * s + ((b >> 8) & M) * t) & !M)
}
/// From an ordinary colour to one multiplied by its opacity, and by another.
#[inline] pub fn pre(c: u32, more: f32) -> u32 { fade(c | 0xFF00_0000, ((c >> 24) as f32 * more.clamp(0.0, 1.0) + 0.5) as u32) }

/// How much of a pixel lies inside a rounded rectangle is 0.5 minus this distance, from 0 to 1.
#[inline] fn distance(x: f32, y: f32, r: Round) -> f32 {
    let (hw, hh) = (r.w / 2.0, r.h / 2.0);
    let qx = (x - r.x - hw).abs() - hw + r.r; let qy = (y - r.y - hh).abs() - hh + r.r;
    let (ox, oy) = (qx.max(0.0), qy.max(0.0));
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r.r
}

#[derive(Clone, Copy, Debug)]
pub struct Round { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub r: f32 }

impl Pix {
    pub fn new(w: i32, h: i32) -> Pix { let (w, h) = (w.max(1), h.max(1)); Pix { w, h, px: vec![0; (w * h) as usize] } }
    pub fn view(&mut self) -> View<'_> { View { w: self.w, h: self.h, px: &mut self.px } }
    #[inline] fn at(&self, x: i32, y: i32) -> u32 { if (x as u32) < self.w as u32 && (y as u32) < self.h as u32 { self.px[(y * self.w + x) as usize] } else { 0 } }
    /// Between four pixels. The position is in 1/65536; outside it is clear.
    #[inline] fn between(&self, fx: i32, fy: i32) -> u32 {
        let (x, y) = (fx >> 16, fy >> 16); let (tx, ty) = (((fx >> 8) & 255) as u32, ((fy >> 8) & 255) as u32);
        if x >= 0 && y >= 0 && x + 1 < self.w && y + 1 < self.h {
            let i = (y * self.w + x) as usize; let j = i + self.w as usize;
            return mix(mix(self.px[i], self.px[i + 1], tx), mix(self.px[j], self.px[j + 1], tx), ty);
        }
        mix(mix(self.at(x, y), self.at(x + 1, y), tx), mix(self.at(x, y + 1), self.at(x + 1, y + 1), tx), ty)
    }

    /// Another size, each new pixel being the average of what it covers.
    pub fn resized(&self, w: i32, h: i32) -> Pix {
        let (w, h) = (w.max(1), h.max(1)); if (w, h) == (self.w, self.h) { return self.clone(); }
        let spans = |from: i32, to: i32| -> Vec<Vec<(usize, f32)>> {
            let s = from as f32 / to as f32;
            (0..to).map(|i| {
                let (a, b) = if s >= 1.0 { (i as f32 * s, (i + 1) as f32 * s) } else { let c = (i as f32 + 0.5) * s; ((c - 0.5).max(0.0), (c + 0.5).min(from as f32)) };
                (a as i32..(b.ceil() as i32).min(from)).map(|j| (j as usize, (b.min(j as f32 + 1.0) - a.max(j as f32)) / (b - a))).filter(|p| p.1 > 0.0).collect()
            }).collect()
        };
        let (cols, rows) = (spans(self.w, w), spans(self.h, h)); let mut half = vec![[0f32; 4]; (w * self.h) as usize];
        for y in 0..self.h as usize { for (x, col) in cols.iter().enumerate() {
            let mut s = [0f32; 4];
            for &(j, t) in col { let c = self.px[y * self.w as usize + j]; for (n, v) in s.iter_mut().enumerate() { *v += ((c >> (n * 8)) & 255) as f32 * t; } }
            half[y * w as usize + x] = s;
        } }
        let mut out = Pix::new(w, h);
        for (y, row) in rows.iter().enumerate() { for x in 0..w as usize {
            let mut s = [0f32; 4];
            for &(j, t) in row { let c = half[j * w as usize + x]; for n in 0..4 { s[n] += c[n] * t; } }
            out.px[y * w as usize + x] = (0..4).fold(0, |c, n| c | ((s[n] + 0.5) as u32).min(255) << (n * 8));
        } }
        out
    }
}

/// The shadow of a piece of glass whose width changes all the time: its two ends, ready made, and one column for all that lies between.
#[derive(Default)] pub struct Ends { image: Pix, side: i32, above: i32, key: (f32, f32) }
impl Ends {
    pub fn new(r: Round, k: f32) -> Ends {
        let (out, above) = ((36.0 * k).ceil() as i32, (32.0 * k).ceil() as i32); let side = out + r.r.ceil() as i32 + out; let mut image = Pix::new(2 * side + 1, above + (r.h + 42.0 * k).ceil() as i32);
        image.view().shadow_all(Round { x: out as f32, y: above as f32, w: (2 * (side - out) + 1) as f32, ..r }, k); Ends { image, side: side - out, above, key: (r.h, k) }
    }
    pub fn fits(&self, r: Round, k: f32) -> bool { self.key == (r.h, k) }
}

impl View<'_> {
    /// Only what lies within another picture of the same size stays, as far as that one is there.
    pub fn keep_within(&mut self, mask: &Pix) { for (d, m) in self.px.iter_mut().zip(&mask.px) { match m >> 24 { 255 => {} 0 => *d = 0, a => *d = fade(*d, a) } } }
    /// Onto a clear picture.
    pub fn ends(&mut self, e: &Ends, r: Round) {
        let i = &e.image; let half = i.w / 2; let out = half - e.side; let (x, y) = (r.x.round() as i32, r.y as i32 - e.above); let right = (r.x + r.w).round() as i32;
        for row in y.max(0)..(y + i.h).min(self.h) {
            let from = &i.px[((row - y) * i.w) as usize..][..i.w as usize]; let to = &mut self.px[(row * self.w) as usize..][..self.w as usize]; let mut run = |at: i32, part: &[u32]| { let a = at.clamp(0, to.len() as i32); let b = (at + part.len() as i32).clamp(a, to.len() as i32); to[a as usize..b as usize].copy_from_slice(&part[(a - at) as usize..(b - at) as usize]); };
            let l = half.min((right - x) / 2 + out); run(x - out, &from[..l as usize]); run(right + out - l, &from[(i.w - l) as usize..]);
            let (a, b) = ((x - out + l).clamp(0, self.w), (right + out - l).clamp(0, self.w)); if a < b { to[a as usize..b as usize].fill(from[half as usize]); }
        }
    }
    pub fn clear(&mut self) { self.px.fill(0); }

    /// The part of a line that lies on the picture.
    #[inline] fn cut(at: i32, long: i32, most: i32) -> (i32, i32) { (at.max(0), (at + long).min(most)) }

    pub fn put(&mut self, p: &Pix, x: i32, y: i32) { self.put_faded(p, x, y, 1.0); }
    pub fn put_faded(&mut self, p: &Pix, x: i32, y: i32, opacity: f32) { self.put_cut(p, x, y, opacity, [0, 0, i32::MAX, i32::MAX]); }
    /// Only what lies within left, top, right and bottom.
    pub fn put_cut(&mut self, p: &Pix, x: i32, y: i32, opacity: f32, [left, top, right, bottom]: [i32; 4]) {
        let a = (opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u32; if a == 0 { return; }
        let (x0, x1) = Self::cut(x, p.w, self.w); let (y0, y1) = Self::cut(y, p.h, self.h); let (y0, y1) = (y0.max(top), y1.min(bottom)); let (x0, x1) = (x0.max(left), x1.min(right)); if x0 >= x1 { return; }
        for row in y0..y1 {
            let from = &p.px[((row - y) * p.w + x0 - x) as usize..][..(x1 - x0) as usize]; let to = &mut self.px[(row * self.w + x0) as usize..][..(x1 - x0) as usize];
            if a == 255 { for (d, &s) in to.iter_mut().zip(from) { if s != 0 { *d = over(*d, s); } } } else { for (d, &s) in to.iter_mut().zip(from) { if s != 0 { *d = over(*d, fade(s, a)); } } }
        }
    }

    /// Drawn to another size, at a place between pixels if need be.
    pub fn put_scaled(&mut self, p: &Pix, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
        if w < 0.5 || h < 0.5 { return; }
        let a = (opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u32; let (sx, sy) = (p.w as f32 / w, p.h as f32 / h);
        let (x0, x1) = (((x - 1.0).floor() as i32).max(0), ((x + w + 1.0).ceil() as i32).min(self.w)); let (y0, y1) = (((y - 1.0).floor() as i32).max(0), ((y + h + 1.0).ceil() as i32).min(self.h));
        let step = (sx * 65536.0) as i32; let first = (((x0 as f32 + 0.5 - x) * sx - 0.5) * 65536.0) as i32;
        for row in y0..y1 {
            let fy = (((row as f32 + 0.5 - y) * sy - 0.5) * 65536.0) as i32; let mut fx = first;
            for col in x0..x1 {
                let c = p.between(fx, fy); fx += step; if c == 0 { continue; }
                let d = &mut self.px[(row * self.w + col) as usize]; *d = over(*d, if a == 255 { c } else { fade(c, a) });
            }
        }
    }

    /// A small picture, turned about its middle, and only where something lies below it already.
    pub fn stamp(&mut self, p: &Pix, cx: f32, cy: f32, angle: f32, opacity: f32) {
        let a = (opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u32; if a == 0 { return; }
        let reach = ((p.w * p.w + p.h * p.h) as f32).sqrt() / 2.0 + 1.0; let (sin, cos) = angle.sin_cos(); let (mx, my) = (p.w as f32 / 2.0, p.h as f32 / 2.0);
        let (x0, x1) = (((cx - reach) as i32).max(0), ((cx + reach) as i32 + 1).min(self.w)); let (y0, y1) = (((cy - reach) as i32).max(0), ((cy + reach) as i32 + 1).min(self.h));
        // the part of a row where a + b * x lies on the picture
        let on = |a: f32, b: f32, most: i32, (from, to): (f32, f32)| { let (lo, hi) = (-1.0, most as f32); if b.abs() < 1e-4 { return if a > lo && a < hi { (from, to) } else { (1.0, 0.0) }; } let (u, w) = ((lo - a) / b, (hi - a) / b); (from.max(u.min(w)), to.min(u.max(w))) };
        for row in y0..y1 { let dy = row as f32 + 0.5 - cy; let dx = x0 as f32 + 0.5 - cx; let (sx, sy) = (dx * cos + dy * sin + mx - 0.5, dy * cos - dx * sin + my - 0.5); let (l, r) = on(sy, -sin, p.h, on(sx, cos, p.w, (0.0, (x1 - x0) as f32))); if l > r { continue; } let (l, r) = (l as i32, (r as i32 + 1).min(x1 - x0));
            let (mut fx, mut fy) = (((sx + l as f32 * cos) * 65536.0) as i32, ((sy - l as f32 * sin) * 65536.0) as i32); let (gx, gy) = ((cos * 65536.0) as i32, (-sin * 65536.0) as i32);
            for col in x0 + l..x0 + r {
            let c = p.between(fx, fy); fx += gx; fy += gy; if c == 0 { continue; }
            let d = &mut self.px[(row * self.w + col) as usize]; let below = *d >> 24; if below < 128 { continue; }
            let c = fade(c, a * below / 255); *d = c.wrapping_add(fade(*d, 255 - (c >> 24))) & 0x00FF_FFFF | below << 24;
        } }
    }

    /// Filled with one ordinary colour.
    pub fn round(&mut self, r: Round, colour: u32, opacity: f32) {
        let full = pre(colour, opacity); if full == 0 { return; }
        for row in (r.y.floor() as i32).max(0)..((r.y + r.h).ceil() as i32).min(self.h) { for col in (r.x.floor() as i32).max(0)..((r.x + r.w).ceil() as i32).min(self.w) {
            let part = (0.5 - distance(col as f32 + 0.5, row as f32 + 0.5, r)).clamp(0.0, 1.0); if part <= 0.0 { continue; }
            let d = &mut self.px[(row * self.w + col) as usize]; *d = over(*d, if part >= 1.0 { full } else { fade(full, (part * 255.0) as u32) });
        } }
    }

    /// A line of some width along the inner side of a round shape.
    pub fn ring(&mut self, r: Round, wide: f32, colour: u32) {
        for row in (r.y.floor() as i32).max(0)..((r.y + r.h).ceil() as i32).min(self.h) { for col in (r.x.floor() as i32).max(0)..((r.x + r.w).ceil() as i32).min(self.w) {
            let d = distance(col as f32 + 0.5, row as f32 + 0.5, r); let part = (0.5 - d).clamp(0.0, 1.0) - (0.5 - d - wide).clamp(0.0, 1.0); if part > 0.0 { let p = &mut self.px[(row * self.w + col) as usize]; *p = over(*p, pre(colour, part)); }
        } }
    }

    /// A soft shadow below a piece of glass.
    pub fn shadow(&mut self, r: Round, k: f32) { self.cast(r, k, true); }
    /// Also below the glass.
    fn shadow_all(&mut self, r: Round, k: f32) { self.cast(r, k, false); }
    fn cast(&mut self, r: Round, k: f32, open: bool) {
        const SOFT: f32 = 24.0; let soft = SOFT * k; let s = Round { y: r.y + 5.0 * k, ..r };
        let (y0, y1) = (((s.y - soft) as i32).max(0), ((s.y + s.h + soft) as i32).min(self.h)); let (x0, x1) = (((s.x - soft) as i32).max(0), ((s.x + s.w + soft) as i32).min(self.w));
        let shade = |x: i32, y: i32| { let t = (0.5 - distance(x as f32 + 0.5, y as f32 + 0.5, s) / (1.5 * soft)).clamp(0.0, 1.0); pre(0xFF00_0A14, 0.42 * t * t * (3.0 - 2.0 * t)) };
        let (left, right) = (((s.x + s.r + soft) as i32).clamp(x0, x1), ((s.x + s.w - s.r - soft) as i32).clamp(x0, x1)); // between these every pixel of a row is the same
        let line = |v: &mut Self, y: i32, a: i32, b: i32| for x in a..b { let c = shade(x, y); if c != 0 { let d = &mut v.px[(y * v.w + x) as usize]; *d = over(*d, c); } };
        for y in y0..y1 {
            if open && y as f32 > r.y + r.r && (y as f32) < r.y + r.h - r.r { line(self, y, x0, (r.x as i32 + 2).min(x1)); line(self, y, ((r.x + r.w) as i32 - 2).max(x0), x1); continue; } // the glass covers the rest
            if left >= right { line(self, y, x0, x1); continue; }
            line(self, y, x0, left); line(self, y, right, x1);
            let c = shade((left + right) / 2, y); if c != 0 { for d in &mut self.px[(y * self.w + left) as usize..(y * self.w + right) as usize] { *d = over(*d, c); } }
        }
    }

    /// Glass, ready made and not yet cut, that begins at 0, top; cut to a round shape, with a lit edge as wide as given.
    pub fn glass(&mut self, field: &Pix, top: i32, r: Round, edge: f32) {
        let lit = |x: f32, y: f32| { let t = ((x - r.x) / r.w + (y - r.y) / r.h) / 2.0; let (a, b, u) = if t < 0.35 { (156.0, 46.0, t / 0.35) } else if t < 0.7 { (46.0, 31.0, (t - 0.35) / 0.35) } else { (31.0, 92.0, (t - 0.7) / 0.3) }; (a + (b - a) * u.clamp(0.0, 1.0)) / 255.0 };
        let (x0, x1) = ((r.x.floor() as i32).max(0), ((r.x + r.w).ceil() as i32).min(self.w).min(field.w)); let (y0, y1) = ((r.y.floor() as i32).max(top).max(0), ((r.y + r.h).ceil() as i32).min(self.h).min(top + field.h));
        let near = edge.ceil() + 1.0;
        for y in y0..y1 {
            let from = &field.px[((y - top) * field.w) as usize..][..field.w as usize]; let to = &mut self.px[(y * self.w) as usize..][..self.w as usize];
            let (up, down) = (y as f32 - r.y, r.y + r.h - y as f32 - 1.0); let side = if up < r.r || down < r.r { r.r + 1.0 } else { near };
            let whole = up < near || down < near; // the upper and the lower edge
            let (a, b) = if whole { (x1, x1) } else { (((r.x + side).ceil() as i32).clamp(x0, x1), ((r.x + r.w - side) as i32).clamp(x0, x1)) };
            let mut border = |a: i32, b: i32| for x in a..b {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5); let d = distance(px, py, r); let part = (0.5 - d).clamp(0.0, 1.0); if part <= 0.0 { continue; }
                let mut c = from[x as usize]; let ring = part - (0.5 - d - edge).clamp(0.0, 1.0); if edge > 0.0 && ring > 0.0 { c = over(c, pre(0xFFFF_FFFF, ring * lit(px, py))); }
                let t = &mut to[x as usize]; *t = over(*t, if part >= 1.0 { c } else { fade(c, (part * 255.0) as u32) });
            };
            if a < b { border(x0, a); border(b, x1); to[a as usize..b as usize].copy_from_slice(&from[a as usize..b as usize]); } else { border(x0, x1); }
        }
    }
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn the_quick_shadow_is_the_exact_one() {
        for (x, w, k) in [(100.0, 600.0, 1.0f32), (60.0, 700.0, 1.25), (300.0, 210.0, 1.0), (4.0, 792.0, 1.0)] {
            let r = Round { x, y: 84.0, w, h: 64.0 * k, r: 20.0 * k }; let (mut a, mut b) = (Pix::new(800, 200), Pix::new(800, 200)); a.view().cast(r, k, false); b.view().ends(&Ends::new(r, k), r);
            let most = a.px.iter().zip(&b.px).map(|(a, b)| ((a >> 24) as i32 - (b >> 24) as i32).abs()).max().unwrap(); assert!(most <= 3, "{x} {w} {k}: {most}");
        }
    }
    #[test] fn putting_one_colour_on_another_never_overflows() { for a in [0u32, 1, 127, 128, 254, 255] { for b in [0u32, 1, 127, 255] { let c = over(pre(b << 24 | 0xFF_FFFF, 1.0), pre(a << 24 | 0xFF_FFFF, 1.0)); let al = c >> 24; assert!((0..3).all(|n| (c >> (n * 8)) & 255 <= al), "{a} {b} {c:08x}"); } } }
    #[test] fn another_size_keeps_the_colour() { let p = Pix { w: 144, h: 144, px: vec![0xFF20_4060; 144 * 144] }; for s in [46, 58, 69, 200] { let q = p.resized(s, s); assert_eq!((q.w, q.h), (s, s)); assert!(q.px.iter().all(|&c| c == 0xFF20_4060)); } }
}
