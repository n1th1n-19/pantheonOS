//! Eos draws the PantheonOS boot splash into a 32-bit ARGB pixel buffer.
//!
//! The logo is five columns under a roof, on a base line. Its geometry is in a 120 x 120 unit box,
//! the same as the approved design demo. The bootloader shows [`still`] as
//! `logo.jpg` until Eos starts; Eos starts from that same frame, so the handover cannot be seen.
//!
//! Timeline after Eos starts (seconds):
//! - 0.2 to 1.2: the columns dip and stand again, centre first.
//! - 0.9 to 1.5: the word fades in.
//! - from 3.5, every 4 s: a smaller ripple, until Ra takes over.

pub const BG: u32 = 0xff00_0000;
pub const INK: u32 = 0xffec_ebe7;

const COLS: [f32; 5] = [25.0, 42.5, 60.0, 77.5, 95.0];
const COL_HALF: f32 = 4.5;
const COL_TOP: f32 = 50.0;
const COL_BOT: f32 = 96.0;
const BASE: (f32, f32, f32, f32) = (14.0, 100.0, 106.0, 106.0); // x0, y0, x1, y1
/// Roof as a mitered chevron outline (stroke 6 around 14,41 / 60,18 / 106,41).
const ROOF: [(f32, f32); 6] = [
    (12.658, 38.317),
    (60.0, 14.646),
    (107.342, 38.317),
    (104.658, 43.683),
    (60.0, 21.354),
    (15.342, 43.683),
];
/// Order the columns move in: centre first, then outwards.
const ORDER: [usize; 5] = [2, 1, 3, 0, 4];

const WORD: &[u8] = include_bytes!("../assets/word.pgm");

pub struct Layout {
    w: usize,
    h: usize,
    /// Pixels per logo unit.
    s: f32,
    ox: f32,
    oy: f32,
    word: (usize, usize, &'static [u8]),
    /// Roof and base coverage over `mark_box`, computed once: they never move.
    fixed: Vec<u8>,
}

impl Layout {
    pub fn new(w: usize, h: usize) -> Self {
        let s = w as f32 / 360.0; // the logo is a third of the screen width
        let (cx, cy) = (w as f32 / 2.0, h as f32 * 0.44);
        let mut l = Layout {
            w,
            h,
            s,
            ox: cx - 60.0 * s,
            oy: cy - 60.0 * s,
            word: pgm(WORD),
            fixed: Vec::new(),
        };
        let (bx, by, bw, bh) = l.mark_box();
        l.fixed = (0..bw * bh)
            .map(|i| {
                let (px, py) = ((bx + i % bw) as f32, (by + i / bw) as f32);
                let roof = supersample(|x, y| inside(&ROOF, l.unit(px + x, py + y)));
                let base = l.rect_cover(px, py, BASE);
                (roof.max(base) * 255.0).round() as u8
            })
            .collect();
        l
    }

    fn unit(&self, px: f32, py: f32) -> (f32, f32) {
        ((px - self.ox) / self.s, (py - self.oy) / self.s)
    }

    fn px(&self, ux: f32, uy: f32) -> (f32, f32) {
        (self.ox + ux * self.s, self.oy + uy * self.s)
    }

    /// Coverage of the pixel at (px, py) by a rectangle given in logo units.
    fn rect_cover(&self, px: f32, py: f32, (x0, y0, x1, y1): (f32, f32, f32, f32)) -> f32 {
        let (a, b) = self.px(x0, y0);
        let (c, d) = self.px(x1, y1);
        overlap(px, px + 1.0, a, c) * overlap(py, py + 1.0, b, d)
    }

    /// The logo's bounding box in pixels: (x, y, width, height).
    pub fn mark_box(&self) -> (usize, usize, usize, usize) {
        let (x0, y0) = self.px(10.0, 12.0);
        let (x1, y1) = self.px(110.0, 108.0);
        (
            x0 as usize,
            y0 as usize,
            (x1 - x0).ceil() as usize,
            (y1 - y0).ceil() as usize,
        )
    }

    /// The word's box in pixels, centred under the logo.
    pub fn word_box(&self) -> (usize, usize, usize, usize) {
        let (ww, wh, _) = self.word;
        let (_, top) = self.px(0.0, 60.0 + 76.0 * 120.0 / 112.0 - 4.0);
        ((self.w - ww) / 2, top as usize, ww, wh)
    }

    /// Everything Eos ever draws lies inside this box.
    pub fn region(&self) -> (usize, usize, usize, usize) {
        let (mx, my, mw, _) = self.mark_box();
        let (wx, wy, ww, wh) = self.word_box();
        let x0 = mx.min(wx);
        (
            x0,
            my,
            (mx + mw).max(wx + ww) - x0,
            (wy + wh - my).min(self.h - my),
        )
    }

    /// Top centre of column `i` at full height, in pixels.
    pub fn column_top(&self, i: usize) -> (usize, usize) {
        let (x, y) = self.px(COLS[i], COL_TOP);
        (x as usize, y.ceil() as usize)
    }
}

/// Height of each column at time `t`, 1.0 being full height.
pub fn columns(t: f32) -> [f32; 5] {
    let mut h = [1.0; 5];
    for (k, &i) in ORDER.iter().enumerate() {
        let delay = 0.1 * k as f32;
        let mut dip = 0.4 * bump((t - 0.2 - delay) / 0.6);
        if t >= 3.5 {
            dip += 0.15 * bump(((t - 3.5) % 4.0 - delay) / 0.6);
        }
        h[i] = 1.0 - dip;
    }
    h
}

/// Opacity of the word at time `t`.
pub fn word_alpha(t: f32) -> f32 {
    let x = ((t - 0.9) / 0.6).clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(3)
}

/// Draws frame `t` into `buf` (rows of `stride` pixels). Writes every pixel of [`Layout::region`]
/// and nothing outside it.
pub fn draw(l: &Layout, t: f32, buf: &mut [u32], stride: usize) {
    let (rx, ry, rw, rh) = l.region();
    let (mx, my, mw, mh) = l.mark_box();
    let (wx, wy, ww, wh) = l.word_box();
    let (gw, _, glyphs) = l.word;
    let hs = columns(t);
    let wa = word_alpha(t);
    for y in ry..ry + rh {
        for x in rx..rx + rw {
            let (fx, fy) = (x as f32, y as f32);
            let mut a = 0.0f32;
            if (mx..mx + mw).contains(&x) && (my..my + mh).contains(&y) {
                a = l.fixed[(y - my) * mw + (x - mx)] as f32 / 255.0;
                for (c, h) in COLS.iter().zip(hs) {
                    let top = COL_BOT - (COL_BOT - COL_TOP) * h;
                    a = a.max(l.rect_cover(fx, fy, (c - COL_HALF, top, c + COL_HALF, COL_BOT)));
                }
            }
            if wa > 0.0 && (wx..wx + ww).contains(&x) && (wy..wy + wh).contains(&y) {
                a = a.max(glyphs[(y - wy) * gw + (x - wx)] as f32 / 255.0 * wa);
            }
            buf[y * stride + x] = mix(a);
        }
    }
}

/// The full-screen first frame: the logo without the word. Becomes the bootloader's `logo.jpg`.
pub fn still(l: &Layout) -> Vec<u32> {
    let mut buf = vec![BG; l.w * l.h];
    draw(l, 0.0, &mut buf, l.w);
    buf
}

fn bump(x: f32) -> f32 {
    if (0.0..1.0).contains(&x) {
        (x * std::f32::consts::PI).sin()
    } else {
        0.0
    }
}

fn overlap(a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
    (a1.min(b1) - a0.max(b0)).max(0.0)
}

fn mix(a: f32) -> u32 {
    if a <= 0.0 {
        return BG;
    }
    if a >= 1.0 {
        return INK;
    }
    let ch = |s: u32| {
        let (b, i) = ((BG >> s) & 0xff, (INK >> s) & 0xff);
        ((b as f32 + (i as f32 - b as f32) * a).round() as u32) << s
    };
    0xff00_0000 | ch(16) | ch(8) | ch(0)
}

/// 4 x 4 samples inside a pixel.
fn supersample(f: impl Fn(f32, f32) -> bool) -> f32 {
    let mut n = 0;
    for j in 0..4 {
        for i in 0..4 {
            n += f((i as f32 + 0.5) / 4.0, (j as f32 + 0.5) / 4.0) as u32;
        }
    }
    n as f32 / 16.0
}

/// Even-odd point-in-polygon test.
fn inside(poly: &[(f32, f32)], (x, y): (f32, f32)) -> bool {
    let mut c = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let ((xi, yi), (xj, yj)) = (poly[i], poly[j]);
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            c = !c;
        }
        j = i;
    }
    c
}

/// Parses a binary PGM (`P5`, 8-bit) into (width, height, pixels).
fn pgm(b: &'static [u8]) -> (usize, usize, &'static [u8]) {
    let mut fields = Vec::new();
    let mut i = 0;
    while fields.len() < 4 {
        while b[i].is_ascii_whitespace() {
            i += 1;
        }
        let start = i;
        while !b[i].is_ascii_whitespace() {
            i += 1;
        }
        fields.push(std::str::from_utf8(&b[start..i]).unwrap());
    }
    assert_eq!(fields[0], "P5", "word.pgm must be a binary PGM");
    let (w, h): (usize, usize) = (fields[1].parse().unwrap(), fields[2].parse().unwrap());
    (w, h, &b[i + 1..i + 1 + w * h])
}
