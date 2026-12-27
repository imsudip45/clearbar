//! The shapes a theme can use, drawn in a square of 24.

use windows::{core::*, Win32::Graphics::Direct2D::{Common::*, *}};
use windows_numerics::Vector2;

const ALL: &[(&str, &str)] = &[
    ("start", "F1 M4,2 H9 A2,2 0 0 1 11,4 V9 A2,2 0 0 1 9,11 H4 A2,2 0 0 1 2,9 V4 A2,2 0 0 1 4,2 Z M15,2 H20 A2,2 0 0 1 22,4 V9 A2,2 0 0 1 20,11 H15 A2,2 0 0 1 13,9 V4 A2,2 0 0 1 15,2 Z M4,13 H9 A2,2 0 0 1 11,15 V20 A2,2 0 0 1 9,22 H4 A2,2 0 0 1 2,20 V15 A2,2 0 0 1 4,13 Z M15,13 H20 A2,2 0 0 1 22,15 V20 A2,2 0 0 1 20,22 H15 A2,2 0 0 1 13,20 V15 A2,2 0 0 1 15,13 Z"),
    ("dot", "M0,12 A12,12 0 1 1 24,12 A12,12 0 1 1 0,12 Z"),
    ("ring", "F0 M0,12 A12,12 0 1 1 24,12 A12,12 0 1 1 0,12 Z M3,12 A9,9 0 1 0 21,12 A9,9 0 1 0 3,12 Z"),
    ("paper", "M4,0 H20 V24 H4 Z"),
    ("heart", "M12,22 C4,16 1,12 1,7.5 A5.8,5.8 0 0 1 12,5 A5.8,5.8 0 0 1 23,7.5 C23,12 20,16 12,22 Z"),
    ("petal", "M12,0 C20,5 21,17 12,24 C3,17 4,5 12,0 Z"),
    ("leaf", "M12,0 C22,6 21,16 13,20 L13,24 H11 L11,20 C3,16 2,6 12,0 Z"),
    ("spark", "M12,0 C12.8,8 16,11.2 24,12 C16,12.8 12.8,16 12,24 C11.2,16 8,12.8 0,12 C8,11.2 11.2,8 12,0 Z"),
    ("drop", "M12,1 C17,8 20,11.5 20,15.5 A8,8 0 0 1 4,15.5 C4,11.5 7,8 12,1 Z"),
    ("flame", "M12.5,1 C13,6 19,9 19,15.5 A7,7 0 0 1 5,15.5 C5,12 7,10.5 8,8 C9.5,9 10,10 10,11.5 C12,9 13,5 12.5,1 Z"),
    ("moon", "M15,2 A10.5,10.5 0 1 0 22.5,15.5 A8.6,8.6 0 0 1 15,2 Z"),
    ("tree", "M12,1 L18,8.5 H15.5 L20,14.5 H16.8 L22,20 H13.5 V23.5 H10.5 V20 H2 L7.2,14.5 H4 L8.5,8.5 H6 Z"),
    ("flower", "F1 M12,12 m-3.2,0 a3.2,3.2 0 1 0 6.4,0 a3.2,3.2 0 1 0 -6.4,0 Z M8,5 a4,4 0 1 1 8,0 a4,4 0 1 1 -8,0 Z M15,10 a4,4 0 1 1 8,0 a4,4 0 1 1 -8,0 Z M12.5,18 a4,4 0 1 1 8,0 a4,4 0 1 1 -8,0 Z M3.5,18 a4,4 0 1 1 8,0 a4,4 0 1 1 -8,0 Z M1,10 a4,4 0 1 1 8,0 a4,4 0 1 1 -8,0 Z"),
    ("flake", "M11,0 H13 V8.5 L20.8,4 L21.8,5.8 L14,10.3 V10.6 L14.4,12 L14,13.4 V13.7 L21.8,18.2 L20.8,20 L13,15.5 V24 H11 V15.5 L3.2,20 L2.2,18.2 L10,13.7 V13.4 L9.6,12 L10,10.6 V10.3 L2.2,5.8 L3.2,4 L11,8.5 Z"),
];

pub fn find(name: &str) -> Option<&'static str> { ALL.iter().find(|s| s.0 == name).map(|s| s.1) }

#[derive(Debug, Clone, Copy, PartialEq)] pub enum Part { Winding, From(f32, f32), Line(f32, f32), Curve([f32; 6]), Arc { r: (f32, f32), large: bool, right: bool, to: (f32, f32) }, Close }

/// The few commands these need: M L H V C A Z, and the small letters for steps from where the pen is.
pub fn parse(text: &str) -> Vec<Part> {
    let mut words: Vec<String> = Vec::new();
    for c in text.chars() { if c.is_ascii_alphabetic() { words.push(c.to_string()); words.push(String::new()); } else if c == ' ' || c == ',' { words.push(String::new()); } else if c == '-' { words.push("-".into()); } else if let Some(w) = words.last_mut() { w.push(c); } }
    words.retain(|w| !w.is_empty()); let (mut out, mut i, mut command, mut at, mut start) = (Vec::new(), 0, 'M', (0f32, 0f32), (0f32, 0f32));
    while i < words.len() {
        if let Some(c) = words[i].chars().next().filter(|c| c.is_ascii_alphabetic()) { command = c; i += 1; if c.eq_ignore_ascii_case(&'z') { out.push(Part::Close); at = start; continue; } }
        let mut next = || { let v = words.get(i).and_then(|w| w.parse::<f32>().ok()).unwrap_or(0.0); i += 1; v };
        let from = if command.is_ascii_lowercase() { at } else { (0.0, 0.0) };
        match command.to_ascii_uppercase() {
            'F' => if next() == 1.0 { out.push(Part::Winding); },
            'M' => { at = (from.0 + next(), from.1 + next()); start = at; if let Some(Part::From(..)) = out.last() { out.pop(); } out.push(Part::From(at.0, at.1)); }
            'L' => { at = (from.0 + next(), from.1 + next()); out.push(Part::Line(at.0, at.1)); }
            'H' => { at.0 = from.0 + next(); out.push(Part::Line(at.0, at.1)); }
            'V' => { at.1 = from.1 + next(); out.push(Part::Line(at.0, at.1)); }
            'C' => { let p = [from.0 + next(), from.1 + next(), from.0 + next(), from.1 + next(), from.0 + next(), from.1 + next()]; at = (p[4], p[5]); out.push(Part::Curve(p)); }
            'A' => { let r = (next(), next()); next(); let (large, right) = (next() != 0.0, next() != 0.0); at = (from.0 + next(), from.1 + next()); out.push(Part::Arc { r, large, right, to: at }); }
            _ => { next(); }
        }
    }
    out
}

pub fn build(factory: &ID2D1Factory, text: &str) -> Result<ID2D1PathGeometry> { unsafe {
    let g = factory.CreatePathGeometry()?; let s = g.Open()?; let p = |x, y| Vector2 { x, y }; let mut open = false;
    for part in parse(text) { match part {
        Part::Winding => s.SetFillMode(D2D1_FILL_MODE_WINDING),
        Part::From(x, y) => { if open { s.EndFigure(D2D1_FIGURE_END_OPEN); } s.BeginFigure(p(x, y), D2D1_FIGURE_BEGIN_FILLED); open = true; }
        Part::Line(x, y) => s.AddLine(p(x, y)),
        Part::Curve(c) => s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: p(c[0], c[1]), point2: p(c[2], c[3]), point3: p(c[4], c[5]) }),
        Part::Arc { r, large, right, to } => s.AddArc(&D2D1_ARC_SEGMENT { point: p(to.0, to.1), size: D2D_SIZE_F { width: r.0, height: r.1 }, rotationAngle: 0.0, sweepDirection: if right { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE }, arcSize: if large { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL } }),
        Part::Close => if open { s.EndFigure(D2D1_FIGURE_END_CLOSED); open = false; },
    } }
    if open { s.EndFigure(D2D1_FIGURE_END_OPEN); } s.Close()?; Ok(g)
} }

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn every_shape_is_read_and_stays_in_its_square() {
        for (name, text) in ALL { let parts = parse(text); assert!(parts.iter().filter(|p| **p == Part::Close).count() >= 1, "{name}");
            for p in parts { let ends: Vec<(f32, f32)> = match p { Part::From(x, y) | Part::Line(x, y) => vec![(x, y)], Part::Curve(c) => vec![(c[4], c[5])], Part::Arc { to, .. } => vec![to], _ => vec![] }; for (x, y) in ends { assert!((-0.01..=24.01).contains(&x) && (-0.01..=24.01).contains(&y), "{name} {x},{y}"); } } }
    }
    #[test] fn small_letters_step_from_the_pen() { let p = parse("M12,12 m-3,0 a4,4 0 1 0 6.5,0 Z"); assert_eq!(p, vec![Part::From(9.0, 12.0), Part::Arc { r: (4.0, 4.0), large: true, right: false, to: (15.5, 12.0) }, Part::Close]); }
}
