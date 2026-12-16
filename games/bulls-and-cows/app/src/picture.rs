//! The notebook page as a picture, drawn without the window: the model's small PNG (from its
//! side, the person's code left blank) and the home tile.

use bulls_core::{Answer, Side};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};

use crate::session::State;

const PAPER: [u8; 3] = [0xfb, 0xfa, 0xf4];
const GRID: [u8; 3] = [0xcf, 0xe0, 0xef];
const MARGIN: [u8; 3] = [0xe0, 0x7a, 0x7a];
const INK: [u8; 3] = [0x22, 0x33, 0x6b];
const RED: [u8; 3] = [0x8a, 0x2f, 0x2f];
const GREEN: [u8; 3] = [0x2e, 0x8b, 0x57];

/// Digits 0 to 9 in five by seven dots, each row's bits from the left.
const DIGITS: [[u8; 7]; 10] = [
    [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
    [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
    [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111],
    [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
    [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
    [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
    [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
    [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
    [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
    [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
];

fn paint(rgb: [u8; 3]) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::from_rgba8(rgb[0], rgb[1], rgb[2], 255));
    p.anti_alias = true;
    p
}

fn rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, rgb: [u8; 3]) {
    if let Some(r) = Rect::from_xywh(x, y, w, h) {
        pixmap.fill_rect(r, &paint(rgb), Transform::identity(), None);
    }
}

/// One digit in dots, its top left at (x, y), each dot `s` wide.
fn digit(pixmap: &mut Pixmap, d: u8, x: f32, y: f32, s: f32, rgb: [u8; 3]) {
    for (row, bits) in DIGITS[usize::from(d % 10)].iter().enumerate() {
        for col in 0..5 {
            if bits & (0b10000 >> col) != 0 {
                rect(pixmap, x + col as f32 * s, y + row as f32 * s, s * 0.92, s * 0.92, rgb);
            }
        }
    }
}

fn circle(pixmap: &mut Pixmap, cx: f32, cy: f32, r: f32, rgb: [u8; 3], filled: bool) {
    let Some(path) = PathBuilder::from_circle(cx, cy, r) else { return };
    if filled {
        pixmap.fill_path(&path, &paint(rgb), FillRule::Winding, Transform::identity(), None);
    } else {
        let stroke = Stroke { width: (r * 0.35).max(1.0), ..Stroke::default() };
        pixmap.stroke_path(&path, &paint(rgb), &stroke, Transform::identity(), None);
    }
}

/// A row: the digits, and the answer at the column's right.
fn row(pixmap: &mut Pixmap, text: &str, answer: Option<Answer>, cracked: bool, x: f32, right: f32, y: f32, h: f32) {
    let s = h * 0.62 / 7.0;
    let ink = if cracked { GREEN } else { INK };
    for (i, c) in text.chars().enumerate() {
        match c.to_digit(10) {
            Some(d) => digit(pixmap, d as u8, x + i as f32 * s * 8.0, y + h * 0.19, s, ink),
            None => rect(pixmap, x + i as f32 * s * 8.0, y + h * 0.84, s * 5.0, s * 0.6, ink),
        }
    }
    if let Some(answer) = answer {
        let r = h * 0.15;
        let mut cx = right - r * 1.4;
        for _ in 0..answer.cows {
            circle(pixmap, cx, y + h * 0.5, r * 0.8, INK, false);
            cx -= r * 2.6;
        }
        for _ in 0..answer.bulls {
            circle(pixmap, cx, y + h * 0.5, r, GREEN, true);
            cx -= r * 2.6;
        }
    }
}

/// A page: the paper, the margin line, two columns of guesses and a code under each.
fn page(w: u32, h: u32, n: usize, columns: [&[(String, Answer)]; 2], codes: [Option<String>; 2]) -> Pixmap {
    let mut pixmap = Pixmap::new(w, h).expect("a page");
    let (wf, hf) = (w as f32, h as f32);
    rect(&mut pixmap, 0.0, 0.0, wf, hf, PAPER);
    let step = wf / 40.0;
    let mut x = step;
    while x < wf {
        rect(&mut pixmap, x, 0.0, 1.0, hf, GRID);
        x += step;
    }
    let mut y = step;
    while y < hf {
        rect(&mut pixmap, 0.0, y, wf, 1.0, GRID);
        y += step;
    }
    rect(&mut pixmap, 0.0, hf * 0.09, wf, (hf * 0.006).max(2.0), MARGIN);
    let row_h = hf * 0.075;
    let top = hf * 0.14;
    let bottom = hf * 0.84;
    let fits = ((bottom - top) / row_h).floor().max(1.0) as usize;
    for (k, guesses) in columns.iter().enumerate() {
        let x0 = if k == 0 { wf * 0.05 } else { wf * 0.53 };
        let right = if k == 0 { wf * 0.47 } else { wf * 0.95 };
        let shown = &guesses[guesses.len().saturating_sub(fits)..];
        for (i, (text, answer)) in shown.iter().enumerate() {
            row(&mut pixmap, text, Some(*answer), answer.cracks(n), x0, right, top + i as f32 * row_h, row_h);
        }
        let code = codes[k].clone().unwrap_or_else(|| "_".repeat(n));
        row(&mut pixmap, &code, None, false, x0, right, hf * 0.86, row_h * 1.1);
        if codes[k].is_some() {
            // In red: rewritten over the ink.
            let s = row_h * 1.1 * 0.62 / 7.0;
            for (i, c) in code.chars().enumerate() {
                if let Some(d) = c.to_digit(10) {
                    digit(&mut pixmap, d as u8, x0 + i as f32 * s * 8.0, hf * 0.86 + row_h * 1.1 * 0.19, s, RED);
                }
            }
        }
    }
    pixmap
}

/// The model's picture: its own guesses on the left, the person's on the right; its code at the
/// bottom left in red, the person's as blank lines.
pub fn png(state: &State, size: u32) -> Vec<u8> {
    png_from(state, Side::Model, size)
}

/// The page from `me`'s side: its guesses on the left, the other's on the right; its own code at
/// the bottom left in red, the other's as blank lines.
pub fn png_from(state: &State, me: Side, size: u32) -> Vec<u8> {
    let w = size.clamp(320, 1024);
    let h = (w as f32 * 0.62) as u32;
    let of = |side: Side| -> Vec<(String, Answer)> {
        state.game.guesses().iter().filter(|g| g.side == side).map(|g| (g.code.to_string(), g.answer)).collect()
    };
    let (mine, theirs) = (of(me), of(me.other()));
    let pixmap = page(w, h, state.game.n(), [&mine, &theirs], [state.game.code(me).map(ToString::to_string), None]);
    pixmap.encode_png().unwrap_or_default()
}

/// The home tile: a page in the middle of a game, from the person's side.
pub fn tile() -> Pixmap {
    let (w, h) = (1200u32, 500u32);
    let mut pixmap = Pixmap::new(w, h).expect("a tile");
    let (wf, hf) = (w as f32, h as f32);
    rect(&mut pixmap, 0.0, 0.0, wf, hf, PAPER);
    let step = 25.0;
    let mut x = step;
    while x < wf {
        rect(&mut pixmap, x, 0.0, 1.5, hf, GRID);
        x += step;
    }
    let mut y = step;
    while y < hf {
        rect(&mut pixmap, 0.0, y, wf, 1.5, GRID);
        y += step;
    }
    rect(&mut pixmap, 0.0, 44.0, wf, 4.0, MARGIN);
    let a = |bulls, cows| Answer { bulls, cows };
    // The person's column: the code cracked, circled; two earlier guesses under it.
    pen_row(&mut pixmap, "4721", a(4, 0), true, 80.0, 560.0, 86.0, 110.0);
    hand_oval(&mut pixmap, 318.0, 142.0, 262.0, 74.0, RED);
    pen_row(&mut pixmap, "4705", a(2, 0), false, 80.0, 560.0, 250.0, 54.0);
    pen_row(&mut pixmap, "1234", a(0, 3), false, 80.0, 560.0, 322.0, 54.0);
    // The model's column.
    pen_row(&mut pixmap, "9560", a(1, 1), false, 660.0, 1140.0, 86.0, 110.0);
    pen_row(&mut pixmap, "4567", a(0, 1), false, 660.0, 1140.0, 250.0, 54.0);
    pen_row(&mut pixmap, "0123", a(0, 1), false, 660.0, 1140.0, 322.0, 54.0);
    // The person's code, in red, underlined.
    for (i, d) in [9u8, 6, 3, 8].iter().enumerate() {
        pen_digit(&mut pixmap, *d, 80.0 + i as f32 * 46.0, 408.0, 44.0, RED);
    }
    rect(&mut pixmap, 72.0, 462.0, 190.0, 4.0, RED);
    pixmap
}

/// A row written in pen: the digits, and the answer's marks at the column's right.
#[allow(clippy::too_many_arguments)]
fn pen_row(pixmap: &mut Pixmap, text: &str, answer: Answer, cracked: bool, x: f32, right: f32, y: f32, h: f32) {
    let ink = if cracked { GREEN } else { INK };
    for (i, c) in text.chars().enumerate() {
        if let Some(d) = c.to_digit(10) {
            pen_digit(pixmap, d as u8, x + i as f32 * h * 0.78, y, h, ink);
        }
    }
    let r = h * if h > 100.0 { 0.1 } else { 0.15 };
    let mut cx = right - r;
    let cy = y + h * 0.52;
    for _ in 0..answer.cows {
        circle(pixmap, cx, cy, r * 0.82, INK, false);
        cx -= r * 2.7;
    }
    for _ in 0..answer.bulls {
        circle(pixmap, cx, cy, r, GREEN, true);
        cx -= r * 2.7;
    }
}

/// A digit as a pen writes it: strokes in a box 0.6 wide and 1 tall, slanted a little, its top
/// left at (x, y) and `h` tall.
fn pen_digit(pixmap: &mut Pixmap, d: u8, x: f32, y: f32, h: f32, rgb: [u8; 3]) {
    let p = |u: f32, v: f32| (x + (u + 0.13 * (1.0 - v)) * h, y + v * h);
    let mut b = PathBuilder::new();
    let oval = |b: &mut PathBuilder, cu: f32, cv: f32, ru: f32, rv: f32| {
        let k = 0.5523;
        let pts = [(cu + ru, cv), (cu, cv + rv), (cu - ru, cv), (cu, cv - rv), (cu + ru, cv)];
        let (sx, sy) = p(pts[0].0, pts[0].1);
        b.move_to(sx, sy);
        for i in 0..4 {
            let (a, z) = (pts[i], pts[i + 1]);
            // Control points along each end's tangent.
            let (ta, tz) = match i {
                0 => ((0.0, rv), (ru, 0.0)),
                1 => ((-ru, 0.0), (0.0, rv)),
                2 => ((0.0, -rv), (-ru, 0.0)),
                _ => ((ru, 0.0), (0.0, -rv)),
            };
            let c1 = p(a.0 + ta.0 * k, a.1 + ta.1 * k);
            let c2 = p(z.0 + tz.0 * k, z.1 + tz.1 * k);
            let e = p(z.0, z.1);
            b.cubic_to(c1.0, c1.1, c2.0, c2.1, e.0, e.1);
        }
    };
    let m = |b: &mut PathBuilder, u: f32, v: f32| {
        let (a, c) = p(u, v);
        b.move_to(a, c);
    };
    let l = |b: &mut PathBuilder, u: f32, v: f32| {
        let (a, c) = p(u, v);
        b.line_to(a, c);
    };
    let c = |b: &mut PathBuilder, u1: f32, v1: f32, u2: f32, v2: f32, u: f32, v: f32| {
        let (a1, b1) = p(u1, v1);
        let (a2, b2) = p(u2, v2);
        let (a3, b3) = p(u, v);
        b.cubic_to(a1, b1, a2, b2, a3, b3);
    };
    match d % 10 {
        0 => oval(&mut b, 0.3, 0.5, 0.26, 0.48),
        1 => {
            m(&mut b, 0.1, 0.2);
            l(&mut b, 0.34, 0.02);
            l(&mut b, 0.34, 1.0);
        }
        2 => {
            m(&mut b, 0.05, 0.24);
            c(&mut b, 0.08, -0.06, 0.6, -0.06, 0.53, 0.3);
            c(&mut b, 0.46, 0.55, 0.1, 0.8, 0.03, 0.99);
            l(&mut b, 0.6, 0.97);
        }
        3 => {
            m(&mut b, 0.06, 0.12);
            c(&mut b, 0.25, -0.05, 0.6, 0.02, 0.5, 0.25);
            c(&mut b, 0.45, 0.42, 0.3, 0.46, 0.2, 0.47);
            c(&mut b, 0.64, 0.48, 0.64, 0.97, 0.3, 0.99);
            c(&mut b, 0.18, 1.0, 0.08, 0.96, 0.03, 0.88);
        }
        4 => {
            m(&mut b, 0.42, 1.0);
            l(&mut b, 0.42, 0.02);
            l(&mut b, 0.02, 0.68);
            l(&mut b, 0.6, 0.68);
        }
        5 => {
            m(&mut b, 0.56, 0.02);
            l(&mut b, 0.13, 0.02);
            l(&mut b, 0.08, 0.45);
            c(&mut b, 0.3, 0.34, 0.62, 0.42, 0.59, 0.68);
            c(&mut b, 0.56, 0.96, 0.2, 1.05, 0.03, 0.88);
        }
        6 => {
            m(&mut b, 0.52, 0.05);
            c(&mut b, 0.2, 0.04, 0.04, 0.35, 0.05, 0.66);
            c(&mut b, 0.06, 1.01, 0.56, 1.05, 0.57, 0.7);
            c(&mut b, 0.58, 0.42, 0.15, 0.38, 0.06, 0.62);
        }
        7 => {
            m(&mut b, 0.03, 0.04);
            l(&mut b, 0.6, 0.04);
            c(&mut b, 0.42, 0.3, 0.27, 0.6, 0.21, 1.0);
        }
        8 => {
            oval(&mut b, 0.31, 0.25, 0.21, 0.23);
            oval(&mut b, 0.3, 0.73, 0.27, 0.26);
        }
        _ => {
            m(&mut b, 0.56, 0.3);
            c(&mut b, 0.56, -0.02, 0.05, -0.02, 0.05, 0.3);
            c(&mut b, 0.05, 0.58, 0.52, 0.6, 0.56, 0.3);
            c(&mut b, 0.58, 0.62, 0.5, 0.86, 0.33, 1.0);
        }
    }
    if let Some(path) = b.finish() {
        let stroke = Stroke {
            width: (h * 0.085).max(1.5),
            line_cap: tiny_skia::LineCap::Round,
            line_join: tiny_skia::LineJoin::Round,
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &paint(rgb), &stroke, Transform::identity(), None);
    }
}

/// An oval drawn by hand round a row: a little wobble and an end past its start.
fn hand_oval(pixmap: &mut Pixmap, cx: f32, cy: f32, rx: f32, ry: f32, rgb: [u8; 3]) {
    let mut b = PathBuilder::new();
    let steps = 72;
    for i in 0..=steps + 5 {
        let t = i as f32 / steps as f32;
        let a = -2.3 + t * std::f32::consts::TAU;
        let wobble = 1.0 + 0.02 * (a * 3.0).sin() + 0.015 * t;
        let (x, y) = (cx + rx * wobble * a.cos(), cy + ry * wobble * a.sin());
        if i == 0 {
            b.move_to(x, y);
        } else {
            b.line_to(x, y);
        }
    }
    if let Some(path) = b.finish() {
        let stroke = Stroke { width: 4.0, line_cap: tiny_skia::LineCap::Round, ..Stroke::default() };
        pixmap.stroke_path(&path, &paint(rgb), &stroke, Transform::identity(), None);
    }
}
