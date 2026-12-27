//! Words, icons and shapes. Windows' own Direct2D and DirectWrite draw them, set to use the processor only.

use crate::pix::Pix; use crate::shapes;
use std::{cell::RefCell, collections::HashMap, hash::{DefaultHasher, Hash, Hasher}, rc::Rc};
use windows::{core::*, Win32::{Graphics::{Direct2D::{Common::*, *}, DirectWrite::*, Dxgi::Common::*, Gdi::*, Imaging::*}, System::Com::*}};
use windows_numerics::{Matrix3x2, Vector2};

/// A picture that GDI and Direct2D can draw on, and that a window can take.
pub struct Memory { pub dc: HDC, bitmap: HBITMAP, old: HGDIOBJ, bits: *mut u32, pub w: i32, pub h: i32 }
impl Memory {
    pub fn new(w: i32, h: i32) -> Result<Memory> { unsafe {
        let (w, h) = (w.max(1), h.max(1)); let dc = CreateCompatibleDC(None); let mut bits = std::ptr::null_mut();
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let bitmap = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) { Ok(b) => b, Err(e) => { let _ = DeleteDC(dc); return Err(e); } };
        let old = SelectObject(dc, bitmap.into()); Ok(Memory { dc, bitmap, old, bits: bits as *mut u32, w, h })
    } }
    pub fn px(&mut self) -> &mut [u32] { unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize) } }
}
impl Drop for Memory { fn drop(&mut self) { unsafe { SelectObject(self.dc, self.old); let _ = DeleteObject(self.bitmap.into()); let _ = DeleteDC(self.dc); } } }

/// What everything is drawn on first. It stays for the next drawing, as making one takes longer than most drawings.
struct Board { target: ID2D1RenderTarget, bitmap: IWICBitmap, w: i32, h: i32 }
/// Something to draw, in units of 1/96 inch from the corner of the picture.
#[derive(Clone)] enum Op { Text { text: String, x: f32, y: f32, font: String, size: f32, weight: i32, most: f32, colour: u32 }, Round { at: [f32; 5], fill: Fill }, Frame { at: [f32; 5], colour: u32 }, Shape { name: String, at: [f32; 3], fill: Fill }, /// Its place and size, how thick its line is (0: all of it is filled), and from where to where its colours go.
    Path { path: String, at: [f32; 4], over: [f32; 4], fill: Fill } }
impl Op { fn mark(&self, h: &mut impl Hasher) {
    let mut n = |all: &[f32]| for v in all { ((v * 64.0).round() as i32).hash(h); };
    match self { Op::Text { x, y, size, most, .. } => n(&[0.0, *x, *y, *size, *most]), Op::Round { at, .. } => { n(&[1.0]); n(at); } Op::Frame { at, .. } => { n(&[2.0]); n(at); } Op::Shape { at, .. } => { n(&[3.0]); n(at); } Op::Path { at, over, .. } => { n(&[4.0]); n(at); n(over); } }
    match self { Op::Text { text, font, weight, colour, .. } => (text, font, weight, colour).hash(h), Op::Round { fill, .. } => match fill { Fill::One(c) => c.hash(h), Fill::Metal(a, b) => (a, b).hash(h) }, Op::Frame { colour, .. } => colour.hash(h), Op::Shape { name, fill, .. } | Op::Path { path: name, fill, .. } => { name.hash(h); match fill { Fill::One(c) => c.hash(h), Fill::Metal(a, b) => (a, b).hash(h) } } }
} }
/// Finished parts of panels. Most of a panel stays the same from one picture to the next.
#[derive(Default)] struct Done { all: HashMap<u64, (Rc<Pix>, u32)>, clock: u32, size: i32 }
const ROOM: i32 = 900_000; // points, of 4 bytes each

pub struct Studio { factory: ID2D1Factory, pictures: IWICImagingFactory, write: IDWriteFactory, board: RefCell<Option<Board>>, done: RefCell<Done>, formats: RefCell<HashMap<(String, i32, i32), IDWriteTextFormat>>, shapes: RefCell<HashMap<String, ID2D1PathGeometry>> }

pub const TEXT: &str = "Segoe UI Variable Text"; pub const SMALL: &str = "Segoe UI Variable Small"; pub const BIG: &str = "Segoe UI Variable Display";
pub const QUIET: u32 = 0xD3FF_FFFF; pub const RULE: u32 = 0x24FF_FFFF; pub const TILE: u32 = 0x1AFF_FFFF; const ICONS: &str = "Segoe Fluent Icons";
#[derive(Clone, Copy)] pub struct Style<'a> { pub font: &'a str, pub size: f32, pub weight: i32, pub colour: u32, pub most: f32 }
impl Style<'_> { pub const fn plain(size: f32, colour: u32) -> Style<'static> { Style { font: TEXT, size, weight: 400, colour, most: 4000.0 } } }

#[derive(Clone, Copy)] pub enum Fill { One(u32), Metal(u32, u32) }

impl Studio {
    pub fn new() -> Result<Studio> { unsafe {
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let pictures = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        Ok(Studio { pictures, factory, write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, board: RefCell::new(None), done: Default::default(), formats: Default::default(), shapes: Default::default() })
    } }
    fn board(&self, w: i32, h: i32) -> Result<Board> { unsafe {
        let kind = D2D1_RENDER_TARGET_PROPERTIES { r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE, pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
        let bitmap = self.pictures.CreateBitmap(w as u32, h as u32, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?; let target = self.factory.CreateWicBitmapRenderTarget(&bitmap, &kind)?; target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE); Ok(Board { target, bitmap, w, h })
    } }

    /// A new, clear picture with something drawn on it. The pen works in units of 1/96 inch, k pixels each.
    pub fn draw(&self, w: i32, h: i32, k: f32, with: impl FnOnce(&Pen)) -> Pix { self.draw_from(0.0, 0.0, w, h, k, with) }
    /// A part of something larger, that begins at x, y in it, in whole pixels.
    pub fn draw_from(&self, x: f32, y: f32, w: i32, h: i32, k: f32, with: impl FnOnce(&Pen)) -> Pix { let p = Pen { s: self, k, x: x / k, y: y / k, ops: Default::default() }; with(&p); self.make(w, h, k, &p.ops.into_inner()) }
    /// The same, but one that was made before is used again.
    pub fn part(&self, x: f32, y: f32, w: i32, h: i32, k: f32, with: impl FnOnce(&Pen)) -> Rc<Pix> {
        let p = Pen { s: self, k, x: x / k, y: y / k, ops: Default::default() }; with(&p); let ops = p.ops.into_inner(); let mut m = DefaultHasher::new(); (w, h, k.to_bits()).hash(&mut m); for o in &ops { o.mark(&mut m); } let key = m.finish();
        { let d = &mut *self.done.borrow_mut(); d.clock += 1; let now = d.clock; if let Some((p, seen)) = d.all.get_mut(&key) { *seen = now; return p.clone(); } }
        let p = Rc::new(self.make(w, h, k, &ops)); let d = &mut *self.done.borrow_mut(); d.size += p.w * p.h; d.all.insert(key, (p.clone(), d.clock)); while d.size > ROOM && d.all.len() > 1 { let Some(old) = d.all.iter().min_by_key(|a| a.1.1).map(|a| *a.0) else { break }; if let Some((p, _)) = d.all.remove(&old) { d.size -= p.w * p.h; } } p
    }
    /// Goes through the motions without drawing, for what is out of sight.
    pub fn skip(&self, k: f32, with: impl FnOnce(&Pen)) { with(&Pen { s: self, k, x: 0.0, y: 0.0, ops: Default::default() }); }
    /// Lets go of all finished parts and of what they were drawn on.
    pub fn rest(&self) { *self.done.borrow_mut() = Done::default(); *self.board.borrow_mut() = None; }

    fn make(&self, w: i32, h: i32, k: f32, ops: &[Op]) -> Pix {
        let mut p = Pix::new(w, h); if ops.is_empty() { return p; } let mut board = self.board.borrow_mut(); if board.as_ref().is_none_or(|b| b.w < p.w || b.h < p.h) { let (w, h) = board.as_ref().map_or((0, 0), |b| (b.w, b.h)); *board = None; *board = self.board(w.max(p.w), h.max(p.h)).ok(); }
        let Some(b) = board.as_ref() else { return p }; let t = &b.target; let scale = |k: f32, x: f32, y: f32| unsafe { t.SetTransform(&Matrix3x2 { m11: k, m12: 0.0, m21: 0.0, m22: k, m31: x, m32: y }) };
        unsafe {
            t.BeginDraw(); scale(1.0, 0.0, 0.0); t.PushAxisAlignedClip(&D2D_RECT_F { left: 0.0, top: 0.0, right: p.w as f32, bottom: p.h as f32 }, D2D1_ANTIALIAS_MODE_ALIASED); t.Clear(None); scale(k, 0.0, 0.0);
            for o in ops { match o {
                Op::Text { text, x, y, font, size, weight, most, colour } => if let (Ok(l), Ok(b)) = (self.layout(text, &Style { font, size: *size, weight: *weight, colour: 0, most: *most }), brush(t, Fill::One(*colour), [0.0; 4])) { t.DrawTextLayout(Vector2 { x: *x, y: *y }, &l, &b, D2D1_DRAW_TEXT_OPTIONS_NONE); },
                Op::Round { at: [x, y, w, h, r], fill } => if let Ok(b) = brush(t, *fill, [*x, *y, *w, *h]) { t.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: *x, top: *y, right: x + w, bottom: y + h }, radiusX: *r, radiusY: *r }, &b); },
                Op::Frame { at: [x, y, w, h, r], colour } => if let Ok(b) = brush(t, Fill::One(*colour), [0.0; 4]) { t.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: x + 0.5, top: y + 0.5, right: x + w - 0.5, bottom: y + h - 0.5 }, radiusX: *r, radiusY: *r }, &b, 1.0, None); },
                Op::Shape { name, at: [x, y, size], fill } => if let (Some(g), Ok(b)) = (self.shape(name), brush(t, *fill, [0.0, 0.0, 24.0, 24.0])) { scale(k * size / 24.0, (x - size / 2.0) * k, (y - size / 2.0) * k); t.FillGeometry(&g, &b, None); scale(k, 0.0, 0.0); },
                Op::Path { path, at: [x, y, size, line], over, fill } => if let (Ok(g), Ok(b)) = (shapes::build(&self.factory, path), brush(t, *fill, *over)) { scale(k * size, x * k, y * k); if *line > 0.0 { t.DrawGeometry(&g, &b, *line, None); } else { t.FillGeometry(&g, &b, None); } scale(k, 0.0, 0.0); },
            } }
            t.PopAxisAlignedClip();
            if t.EndDraw(None, None).is_ok() { let bytes = std::slice::from_raw_parts_mut(p.px.as_mut_ptr() as *mut u8, p.px.len() * 4); let _ = b.bitmap.CopyPixels(&WICRect { X: 0, Y: 0, Width: p.w, Height: p.h }, p.w as u32 * 4, bytes); } else { *board = None; return p; }
        }
        if b.w * b.h > 200_000 { *board = None; } // large ones are rare
        p
    }

    fn layout(&self, text: &str, s: &Style) -> Result<IDWriteTextLayout> { unsafe {
        let key = (s.font.to_string(), (s.size * 8.0) as i32, s.weight); let mut all = self.formats.borrow_mut();
        let format = match all.get(&key) { Some(f) => f.clone(), None => {
            let mut fonts = None; self.write.GetSystemFontCollection(&mut fonts, false)?; let (mut at, mut there) = (0, BOOL(0));
            let name = if let Some(f) = &fonts { let _ = f.FindFamilyName(&HSTRING::from(s.font), &mut at, &mut there); if there.as_bool() { s.font } else if s.font == ICONS { "Segoe MDL2 Assets" } else { "Segoe UI" } } else { s.font };
            let f = self.write.CreateTextFormat(&HSTRING::from(name), None, DWRITE_FONT_WEIGHT(s.weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, s.size, w!(""))?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?; if all.len() > 40 { all.clear(); } all.insert(key, f.clone()); f
        } };
        let text: Vec<u16> = text.encode_utf16().collect(); let l = self.write.CreateTextLayout(&text, &format, s.most, 200.0)?;
        if s.most < 4000.0 { let dots = self.write.CreateEllipsisTrimmingSign(&format)?; l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots)?; }
        Ok(l)
    } }
    /// Width and height of words.
    pub fn measure(&self, text: &str, s: &Style) -> (f32, f32) { let mut m = DWRITE_TEXT_METRICS::default(); if let Ok(l) = self.layout(text, s) { let _ = unsafe { l.GetMetrics(&mut m) }; } (m.widthIncludingTrailingWhitespace.min(s.most), m.height) }

    /// Words that go on over several lines. What does not fit into the last one is cut off there.
    pub fn lines(&self, text: &str, wide: f32, s: &Style, most: usize) -> Vec<String> {
        let mut out: Vec<String> = Vec::new(); let all: Vec<u16> = text.trim().encode_utf16().collect(); let mut at = 0;
        while at < all.len() {
            if out.len() + 1 == most { out.push(String::from_utf16_lossy(&all[at..]).split_whitespace().collect::<Vec<_>>().join(" ")); break; }
            let end = all[at..].iter().position(|&c| c == 10).map_or(all.len(), |n| at + n); let mut n = end - at; if n > 0 { if let Ok(l) = self.layout(&String::from_utf16_lossy(&all[at..end]), &Style { most: 4000.0, ..*s }) { unsafe { let _ = l.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP); let _ = l.SetMaxWidth(wide); let mut m = [DWRITE_LINE_METRICS::default(); 64]; let mut many = 0; let _ = l.GetLineMetrics(Some(&mut m), &mut many); if many > 0 && m[0].length > 0 { n = n.min(m[0].length as usize); } } } }
            out.push(String::from_utf16_lossy(&all[at..at + n]).trim().to_string()); at += n; if at < all.len() && all[at] == 10 { at += 1; }
        } out
    }

    fn shape(&self, name: &str) -> Option<ID2D1PathGeometry> {
        if let Some(g) = self.shapes.borrow().get(name) { return Some(g.clone()); }
        let g = shapes::build(&self.factory, shapes::find(name)?).ok()?; self.shapes.borrow_mut().insert(name.to_string(), g.clone()); Some(g)
    }
}

/// Writes down what is to be drawn.
pub struct Pen<'a> { s: &'a Studio, pub k: f32, x: f32, y: f32, ops: RefCell<Vec<Op>> }

fn colour(c: u32) -> D2D1_COLOR_F { let f = |n: u32| ((c >> n) & 255) as f32 / 255.0; D2D1_COLOR_F { r: f(16), g: f(8), b: f(0), a: f(24) } }
fn brush(t: &ID2D1RenderTarget, f: Fill, [x, y, w, h]: [f32; 4]) -> Result<ID2D1Brush> { unsafe { match f {
    Fill::One(c) => t.CreateSolidColorBrush(&colour(c), None)?.cast(),
    Fill::Metal(a, b) => {
        let stops = t.CreateGradientStopCollection(&[D2D1_GRADIENT_STOP { position: 0.0, color: colour(a) }, D2D1_GRADIENT_STOP { position: 1.0, color: colour(b) }], D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
        t.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { x, y }, endPoint: Vector2 { x: x + w, y: y + h } }, None, &stops)?.cast()
    }
} } }

impl Pen<'_> {
    fn op(&self, o: Op) { self.ops.borrow_mut().push(o); }
    /// Words, centred on a line. Gives their width.
    pub fn text(&self, text: &str, x: f32, middle: f32, s: &Style) -> f32 {
        if text.is_empty() { return 0.0; } let (w, h) = self.s.measure(text, s); let y = ((middle - h / 2.0) * self.k).round() / self.k - self.y; self.op(Op::Text { text: text.into(), x: x - self.x, y, font: s.font.into(), size: s.size, weight: s.weight, most: s.most, colour: s.colour }); w
    }
    /// One of Windows' own icons, by its middle.
    pub fn icon(&self, code: u16, x: f32, y: f32, size: f32, c: u32) {
        let s = Style { font: ICONS, size, weight: 400, colour: c, most: 4000.0 }; let text = String::from_utf16_lossy(&[code]); let (w, _) = self.s.measure(&text, &s); self.text(&text, x - w / 2.0, y, &s);
    }
    /// A shape of a theme, drawn in a square of 24, by its middle.
    pub fn shape(&self, name: &str, x: f32, y: f32, size: f32, c: u32) { self.shape_in(name, x, y, size, Fill::One(c)); }
    pub fn shape_in(&self, name: &str, x: f32, y: f32, size: f32, fill: Fill) { self.op(Op::Shape { name: name.into(), at: [x - self.x, y - self.y, size], fill }); }
    /// Any outline, filled or as a line. `size` 1 takes its numbers as units.
    pub fn path(&self, path: &str, x: f32, y: f32, size: f32, line: f32, over: [f32; 4], fill: Fill) { self.op(Op::Path { path: path.into(), at: [x - self.x, y - self.y, size, line], over, fill }); }
    pub fn round(&self, x: f32, y: f32, w: f32, h: f32, r: f32, f: Fill) { self.op(Op::Round { at: [x - self.x, y - self.y, w, h, r], fill: f }); }
    pub fn frame(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: u32) { self.op(Op::Frame { at: [x - self.x, y - self.y, w, h, r], colour: c }); }
    pub fn dot(&self, x: f32, y: f32, rx: f32, ry: f32, c: u32) { self.round(x - rx, y - ry, 2.0 * rx, 2.0 * ry, rx.min(ry), Fill::One(c)); }
}
