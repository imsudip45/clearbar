//! A small, blurred copy of the wallpaper for each screen. Windows end below the line at the top and above the dock,
//! so the wallpaper is all that ever lies behind them, and a still picture of it looks no different from live glass.

use crate::{pix::{over, pre, Pix}, screens::{same, Screen}};
use windows::{core::*, Win32::{Foundation::*, Graphics::Imaging::*, System::Com::*, UI::Shell::*}};

const SMALL: i32 = 8;
#[derive(Clone)] pub struct Ground { pub screen: RECT, pub image: Pix }

/// The wallpapers as they are now. Runs beside everything else, as reading a large picture takes a moment.
pub fn load(screens: &[Screen]) -> Vec<Ground> {
    let desk: Option<IDesktopWallpaper> = unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }.ok();
    screens.iter().map(|s| {
        let (w, h) = ((s.rect.right - s.rect.left) / SMALL, (s.rect.bottom - s.rect.top) / SMALL);
        let (file, colour, how) = desk.as_ref().and_then(|d| current(d, &s.rect).ok()).unwrap_or_default();
        let back = 0xFF00_0000 | (colour & 0xFF) << 16 | colour & 0xFF00 | (colour >> 16) & 0xFF; let mut image = Pix::new(w, h); image.px.fill(back);
        let _ = picture(&file, &mut image, how); for _ in 0..3 { blur(&mut image, 3); } Ground { screen: s.rect, image }
    }).collect()
}

fn current(d: &IDesktopWallpaper, screen: &RECT) -> Result<(String, u32, i32)> { unsafe {
    let take = |p: PWSTR| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }; let mut monitor = None;
    for i in 0..d.GetMonitorDevicePathCount()? { if let Ok(id) = d.GetMonitorDevicePathAt(i).map(take) { if d.GetMonitorRECT(&HSTRING::from(&id)).is_ok_and(|r| same(&r, screen)) { monitor = Some(id); } } }
    let file = match &monitor { Some(m) => d.GetWallpaper(&HSTRING::from(m)), None => d.GetWallpaper(PCWSTR::null()) }.map(take).unwrap_or_default();
    Ok((file, d.GetBackgroundColor()?.0, d.GetPosition()?.0))
} }

fn picture(file: &str, to: &mut Pix, how: i32) -> Result<()> { unsafe {
    if file.is_empty() { return Ok(()); }
    let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let frame = f.CreateDecoderFromFilename(&HSTRING::from(file), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
    let (mut w, mut h) = (0, 0); frame.GetSize(&mut w, &mut h)?; if w == 0 || h == 0 { return Ok(()); }
    let (sx, sy) = (to.w as f32 / w as f32, to.h as f32 / h as f32); let (stretch, fit) = (how == DWPOS_STRETCH.0, how == DWPOS_FIT.0); let s = if fit { sx.min(sy) } else { sx.max(sy) };
    let (nw, nh) = if stretch { (to.w, to.h) } else { ((w as f32 * s).round() as i32, (h as f32 * s).round() as i32) }; let (nw, nh) = (nw.max(1), nh.max(1));
    let small = f.CreateBitmapScaler()?; small.Initialize(&frame, nw as u32, nh as u32, WICBitmapInterpolationModeFant)?;
    let plain = f.CreateFormatConverter()?; plain.Initialize(&small, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
    let mut bytes = vec![0u8; (nw * nh * 4) as usize]; plain.CopyPixels(std::ptr::null(), nw as u32 * 4, &mut bytes)?;
    let p = Pix { w: nw, h: nh, px: bytes.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect() };
    let (x, y) = ((to.w - nw) / 2, (to.h - nh) / 2); to.view().put(&p, x, y); Ok(())
} }

/// The middle of a picture, cut to a circle.
pub fn square(file: &str, size: i32) -> Option<Pix> { let mut p = Pix::new(size, size); picture(file, &mut p, DWPOS_FILL.0).ok()?; let mut out = Pix::new(size, size); let s = size as f32; out.view().round(crate::pix::Round { x: 0.0, y: 0.0, w: s, h: s, r: s / 2.0 }, 0xFFFF_FFFF, 1.0); for (o, c) in out.px.iter_mut().zip(&p.px) { *o = crate::pix::fade(*c, *o >> 24); } Some(out) }

fn blur(p: &mut Pix, radius: i32) {
    let (w, h) = (p.w, p.h);
    let mut pass = |length: i32, lines: i32, step: i32, next: i32| {
        let mut line = vec![0u32; length as usize];
        for l in 0..lines {
            for i in 0..length { line[i as usize] = p.px[(l * next + i * step) as usize]; }
            let at = |i: i32, n: u32| ((line[i.clamp(0, length - 1) as usize] >> n) & 255) as i32; let mut sum = [0i32; 3];
            for i in -radius..=radius { for (n, s) in sum.iter_mut().enumerate() { *s += at(i, n as u32 * 8); } }
            for i in 0..length {
                p.px[(l * next + i * step) as usize] = 0xFF00_0000 | (0..3).fold(0, |c, n| c | ((sum[n] / (2 * radius + 1)) as u32) << (n * 8));
                for (n, s) in sum.iter_mut().enumerate() { *s += at(i + radius + 1, n as u32 * 8) - at(i - radius, n as u32 * 8); }
            }
        }
    };
    pass(w, h, 1, w); pass(h, w, w, 1);
}

/// Glass for a part of a screen, not yet cut to a shape: the wallpaper behind it, a tint, light from above and a faint grain.
pub fn field(ground: Option<&Ground>, area: RECT, tint: u32, opacity: f32, tall: i32) -> Pix {
    let (w, h) = (area.right - area.left, area.bottom - area.top); let mut out = Pix::new(w, h); let tint = pre(tint, opacity); let mut dust = 7u32;
    let columns: Vec<(usize, usize, u32)> = match ground { Some(g) => (0..w).map(|x| spot(area.left + x - g.screen.left, g.image.w)).collect(), None => vec![] };
    for y in 0..h {
        let t = y as f32 / tall.max(1) as f32; let light = if t < 0.45 { 36.0 - 26.0 * t / 0.45 } else { 10.0 - 10.0 * (t - 0.45) / 0.55 }.max(0.0) / 255.0; let light = pre(0xFFFF_FFFF, light);
        let row = ground.map(|g| (spot(area.top + y - g.screen.top, g.image.h), &g.image));
        for x in 0..w as usize {
            let mut c = match &row { Some(((a, b, ty), i)) => { let (l, r, tx) = columns[x]; let i = |x: usize, y: usize| i.px[y * g_width(i) + x]; blend(blend(i(l, *a), i(r, *a), tx), blend(i(l, *b), i(r, *b), tx), *ty) } None => 0xFF1A_2130 };
            c = over(over(c, tint), light); dust = dust.wrapping_mul(1_103_515_245).wrapping_add(12345); let g = (dust >> 16) % 7; out.px[y as usize * w as usize + x] = over(c, g << 24 | g << 16 | g << 8 | g);
        }
    }
    out
}
fn g_width(p: &Pix) -> usize { p.w as usize }
fn spot(at: i32, most: i32) -> (usize, usize, u32) { let f = (at as f32 + 0.5) / SMALL as f32 - 0.5; let a = f.floor(); let c = |v: i32| v.clamp(0, most - 1) as usize; (c(a as i32), c(a as i32 + 1), ((f - a) * 256.0) as u32) }
fn blend(a: u32, b: u32, t: u32) -> u32 { const M: u32 = 0x00FF_00FF; let s = 256 - t; ((((a & M) * s + (b & M) * t) >> 8) & M) | ((((a >> 8) & M) * s + ((b >> 8) & M) * t) & !M) }
