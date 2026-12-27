//! Effects shaded point by point: fire, smoke, ice, stone and others, on a sound's letters and around them.
//! Lengths are in halves of a capital's height, from the middle of the word, so a preview and a print look the same.

use super::*;
use std::f64::consts::PI;

/// The light comes from the upper left.
const SUN: Pt = (-0.55, -0.83);

// ---- patterns that are always the same in the same place ----

fn hash(x: i64, y: i64) -> f64 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h = (h ^ (h >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    (h >> 40) as f64 / (1u64 << 24) as f64
}

/// Smooth and random, from 0 to 1.
fn mist(x: f64, y: f64) -> f64 {
    let (fx, fy) = (x.floor(), y.floor());
    let ease = |t: f64| t * t * (3.0 - 2.0 * t);
    let (i, j, u, v) = (fx as i64, fy as i64, ease(x - fx), ease(y - fy));
    let row = |j: i64| hash(i, j) * (1.0 - u) + hash(i + 1, j) * u;
    row(j) * (1.0 - v) + row(j + 1) * v
}

/// The same with finer and finer detail in it.
fn rough(x: f64, y: f64) -> f64 {
    mist(x, y) * 0.55 + mist(x * 2.03 + 7.1, y * 2.03 + 3.7) * 0.29 + mist(x * 4.1 + 1.3, y * 4.1 + 9.2) * 0.16
}

/// Broken ground: a number for the piece at a point, and how far the nearest edge of that piece is.
fn pieces(x: f64, y: f64) -> (f64, f64) {
    let (i, j) = (x.floor() as i64, y.floor() as i64);
    let at = |i: i64, j: i64| (i as f64 + 0.15 + 0.7 * hash(i, j), j as f64 + 0.15 + 0.7 * hash(j + 91, i));
    let near = |dx: i64, dy: i64| {
        let p = at(i + dx, j + dy);
        ((p.0 - x).hypot(p.1 - y), p, hash(i + dx + 17, j + dy))
    };
    let all: [_; 9] = std::array::from_fn(|n| near(n as i64 % 3 - 1, n as i64 / 3 - 1));
    let one = all.iter().fold(all[0], |a, b| if b.0 < a.0 { *b } else { a });
    let edge = |b: &(f64, Pt, f64)| {
        let (dx, dy) = (b.1.0 - one.1.0, b.1.1 - one.1.1);
        let long = dx.hypot(dy);
        if long < 1e-6 { f64::MAX } else { (((one.1.0 + b.1.0) / 2.0 - x) * dx + ((one.1.1 + b.1.1) / 2.0 - y) * dy) / long }
    };
    (one.2, all.iter().map(edge).fold(f64::MAX, f64::min))
}

// ---- what is known about each point around a word ----

/// A blob drawn from one end to the other, with a radius for each.
type Blob = (Pt, Pt, f64, f64);
/// A round puff of smoke: its middle and radius.
type Puff = (Pt, f64);

/// A grid of numbers around a word.
struct Field {
    /// Cells for each length of 1.
    n: f64,
    rx: f64,
    ry: f64,
    w: usize,
    h: usize,
    /// How deep inside the letters a point is; below 0 outside them.
    deep: Vec<f32>,
}

/// Squared distances along one line, by the lower envelope of parabolas (Felzenszwalb and Huttenlocher).
fn envelope(f: &mut [f32], old: &mut Vec<f32>, low: &mut Vec<usize>, from: &mut Vec<f32>) {
    old.clear();
    old.extend_from_slice(f);
    low.clear();
    from.clear();
    for q in 0..old.len() {
        let meet = |p: usize| ((old[q] + (q * q) as f32) - (old[p] + (p * p) as f32)) / (2 * (q - p)) as f32;
        while let (Some(p), Some(s)) = (low.last(), from.last())
            && meet(*p) <= *s
        {
            low.pop();
            from.pop();
        }
        from.push(low.last().map_or(f32::MIN, |p| meet(*p)));
        low.push(q);
    }
    let mut k = 0;
    for (q, v) in f.iter_mut().enumerate() {
        while k + 1 < low.len() && from[k + 1] < q as f32 {
            k += 1;
        }
        let d = q.abs_diff(low[k]);
        *v = (d * d) as f32 + old[low[k]];
    }
}

/// Distance to the nearest cell that holds 0, for every cell.
fn distances(mut g: Vec<f32>, w: usize, h: usize) -> Vec<f32> {
    let (mut old, mut low, mut from) = (vec![], vec![], vec![]);
    let mut line = vec![0.0; h];
    for x in 0..w {
        (0..h).for_each(|y| line[y] = g[y * w + x]);
        envelope(&mut line, &mut old, &mut low, &mut from);
        (0..h).for_each(|y| g[y * w + x] = line[y]);
    }
    g.chunks_mut(w).for_each(|row| envelope(row, &mut old, &mut low, &mut from));
    g.iter_mut().for_each(|v| *v = v.sqrt());
    g
}

impl Field {
    /// `word` is in pixels around `mid`, and `unit` pixels are a length of 1.
    fn new(word: &[Vec<Pt>], mid: Pt, unit: f64, rx: f64, ry: f64) -> Field {
        // Never more than a million cells, however long the word is. A tiny picture needs fewer.
        let n = (1e6 / (4.0 * rx * ry)).sqrt().min(if unit < 16.0 { 24.0 } else { 40.0 });
        let (w, h) = ((rx * 2.0 * n) as usize + 2, (ry * 2.0 * n) as usize + 2);
        let mut c = Canvas::new(w, h, 0);
        let to = |p: &Pt| (((p.0 - mid.0) / unit + rx) * n, ((p.1 - mid.1) / unit + ry) * n);
        c.fill(&word.iter().map(|l| l.iter().map(to).collect()).collect::<Vec<_>>(), 0xFFFFFF);
        let ink: Vec<f32> = c.px.as_chunks::<4>().0.iter().map(|p| p[0] as f32 / 255.0).collect();
        // A cell the edge runs through says by how much, so the edge is smooth.
        let far = |full: f32, a: f32| {
            if a == full {
                0.0
            } else if a == 1.0 - full {
                1e12
            } else {
                (full - a).abs().max(0.5) - 0.5
            }
        };
        let out = distances(ink.iter().map(|a| far(1.0, *a).powi(if (0.001..0.999).contains(a) { 2 } else { 1 })).collect(), w, h);
        let within = distances(ink.iter().map(|a| far(0.0, *a).powi(if (0.001..0.999).contains(a) { 2 } else { 1 })).collect(), w, h);
        let deep = within.iter().zip(&out).map(|(a, b)| (a - b) / n as f32).collect();
        Field { n, rx, ry, w, h, deep }
    }

    /// The number of a grid at a point, smoothly between its cells.
    fn at(&self, g: &[f32], x: f64, y: f64) -> f64 {
        let x = ((x + self.rx) * self.n - 0.5).clamp(0.0, (self.w - 1) as f64 - 0.001);
        let y = ((y + self.ry) * self.n - 0.5).clamp(0.0, (self.h - 1) as f64 - 0.001);
        let (i, j) = (x as usize, y as usize);
        let (u, v) = (x - i as f64, y - j as f64);
        let g = |i: usize, j: usize| g[j * self.w + i] as f64;
        (g(i, j) * (1.0 - u) + g(i + 1, j) * u) * (1.0 - v) + (g(i, j + 1) * (1.0 - u) + g(i + 1, j + 1) * u) * v
    }

    /// How much the slope of a grid faces the light, from -1 to 1.
    fn lit(&self, g: &[f32], x: f64, y: f64) -> f64 {
        let e = 0.06;
        let (dx, dy) = (self.at(g, x + e, y) - self.at(g, x - e, y), self.at(g, x, y + e) - self.at(g, x, y - e));
        -(dx * SUN.0 + dy * SUN.1) / dx.hypot(dy).max(0.02)
    }

    fn middle(&self, i: usize, j: usize) -> Pt {
        ((i as f64 + 0.5) / self.n - self.rx, (j as f64 + 0.5) / self.n - self.ry)
    }

    /// What streams off the letters, up or to the left: 1 on them, then less and less. `cool` is lost over a length of 1.
    fn stream(&self, up: bool, cool: impl Fn(Pt) -> f64, sway: impl Fn(Pt) -> f64) -> Vec<f32> {
        let mut g: Vec<f32> = self.deep.iter().map(|d| (*d > 0.0) as u8 as f32).collect();
        let (long, wide) = if up { (self.h, self.w) } else { (self.w, self.h) };
        let cell = |a: usize, b: usize| if up { a * self.w + b } else { b * self.w + a };
        for a in (0..long - 1).rev() {
            // Nothing streams into a line the one before it left empty.
            if (0..wide).all(|b| g[cell(a + 1, b)] == 0.0) {
                continue;
            }
            for b in 0..wide {
                if g[cell(a, b)] == 1.0 {
                    continue;
                }
                let p = if up { self.middle(b, a) } else { self.middle(a, b) };
                let from = (b as f64 + sway(p)).clamp(0.0, wide as f64 - 1.001);
                let (i, u) = (from as usize, from.fract() as f32);
                let v = g[cell(a + 1, i)] * (1.0 - u) + g[cell(a + 1, i + 1)] * u;
                if v > 0.0 {
                    g[cell(a, b)] = (v - (cool(p) / self.n) as f32).max(0.0);
                }
            }
        }
        g
    }

    /// Liquid: how deep a point is in the blobs, which run together where they are near.
    fn liquid(&self, blobs: &[Blob]) -> Vec<f32> {
        let mut g = vec![-9.0f32; self.w * self.h];
        const MELT: f64 = 0.22;
        for (a, b, ra, rb) in blobs {
            let r = ra.max(*rb) + 0.4;
            let cut = |v: f64, half: f64, max: usize| whole((v + half) * self.n, max);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            for j in cut(a.1.min(b.1) - r, self.ry, self.h)..cut(a.1.max(b.1) + r, self.ry, self.h) {
                for i in cut(a.0.min(b.0) - r, self.rx, self.w)..cut(a.0.max(b.0) + r, self.rx, self.w) {
                    let p = self.middle(i, j);
                    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
                    let v = ra + (rb - ra) * t - (p.0 - a.0 - dx * t).hypot(p.1 - a.1 - dy * t);
                    let old = &mut g[j * self.w + i];
                    let near = (1.0 - (*old as f64 - v).abs() / MELT).max(0.0);
                    *old = (v.max(*old as f64) + near * near * MELT / 4.0) as f32;
                }
            }
        }
        g
    }
}

/// Puffs by where they are, so a point asks only the few around it. Later ones lie in front.
struct Cloud {
    puffs: Vec<Puff>,
    near: std::collections::HashMap<(i64, i64), Vec<usize>>,
}

impl Cloud {
    fn new(mut puffs: Vec<Puff>, line: f64) -> Cloud {
        puffs.sort_by(|a, b| (a.0.1 + a.1).total_cmp(&(b.0.1 + b.1)));
        let mut near: std::collections::HashMap<_, Vec<usize>> = Default::default();
        for (n, ((x, y), r)) in puffs.iter().enumerate() {
            let r = r + line;
            for i in (x - r).floor() as i64..=(x + r).floor() as i64 {
                for j in (y - r).floor() as i64..=(y + r).floor() as i64 {
                    near.entry((i, j)).or_default().push(n);
                }
            }
        }
        Cloud { puffs, near }
    }

    /// The colour at a point, with a line of ink `line` wide around all of it.
    fn shade(&self, x: f64, y: f64, c: u32, ink: u32, line: f64) -> Option<(u32, f64)> {
        // Rounds that are a little uneven look puffed, not drawn with a compass.
        let (x, y) = (x + (mist(x * 1.9, y * 1.9) - 0.5) * 0.1, y + (mist(x * 1.9 + 40.0, y * 1.9) - 0.5) * 0.1);
        let here = self.near.get(&(x.floor() as i64, y.floor() as i64))?;
        let mut rim = false;
        for n in here.iter().rev() {
            let ((px, py), r) = self.puffs[*n];
            let (dx, dy) = (x - px, y - py);
            let far = dx.hypot(dy);
            if far > r {
                rim |= far < r + line;
                continue;
            }
            let (nx, ny) = (dx / r, dy / r);
            let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
            let up = nx * -0.5 + ny * -0.66 + nz * 0.56 + (mist(x * 2.6, y * 2.6) - 0.5) * 0.16;
            let tone = match up {
                0.2.. => mix(c, 0xFFFFFF, 0.62),
                -0.12.. => mix(c, 0xFFFFFF, 0.34),
                _ => c,
            };
            // A thin fold where one puff lies on another, only where it faces up.
            return Some((if r - far < line * 0.45 && ny < -0.15 { mix(c, ink, 0.12) } else { tone }, 1.0));
        }
        rim.then_some((ink, 1.0))
    }
}

// ---- drawing ----

/// A word with its effect, ready to be shaded behind the letters, on them and in front.
pub struct Surface<'a> {
    d: &'a Design,
    f: Field,
    mid: Pt,
    unit: f64,
    /// The colour of the effect and of the outline, the strength, and the width of a line.
    c: u32,
    ink: u32,
    p: f64,
    line: f64,
    /// Half the width and height of the word, and the middle and half the width of each letter.
    x: f64,
    y: f64,
    letters: Vec<(Pt, f64)>,
}

impl<'a> Surface<'a> {
    /// `word` is the finished outline of the letters in pixels, `k` pixels to a point of the page.
    pub fn new(l: &Letter, d: &'a Design, word: &[Vec<Pt>], k: f64, measure: Measure) -> Option<Surface<'a>> {
        let c = d.color("spark")?;
        let half = l.size * 0.36 * d.tall as f64 / 100.0;
        let p = d.power as f64 / 100.0;
        let (x, y) = (l.rx / half, l.ry / half);
        let mid = (l.x * k, l.y * k);
        let lean = (d.angle as f64).to_radians().sin_cos();
        let marks = l.marks.iter().filter(|m| m.ch.chars().any(char::is_alphanumeric));
        let place = |m: &Mark| ((m.x * lean.1 - m.y * lean.0) / half, (m.x * lean.0 + m.y * lean.1) / half);
        let letters = marks.map(|m| (place(m), measure(&m.ch, d.face()) * m.size / half / 2.0)).collect();
        let f = Field::new(word, mid, half * k, x + 1.4 + 2.2 * p, y + 1.4 + 2.8 * p);
        let line = (d.width as f64 * 0.6).clamp(2.0, 8.0) / half;
        Some(Surface { d, f, mid, unit: half * k, c, ink: d.color("edge").unwrap_or(0), p, line, x, y, letters })
    }

    /// Puffs all around the word, or only low along its foot.
    fn puffs(&self, low: bool, far: f64) -> Vec<Puff> {
        let (x, y, p) = (self.x, self.y, self.p);
        let n = ((x + y) * 2.6).clamp(9.0, 60.0) as usize;
        let size = |i: usize| (0.72 + 0.26 * noise(i)) * (0.6 + 0.4 * p);
        if low {
            let one = |i: usize| {
                let t = i as f64 / (n - 1) as f64 * 2.0 - 1.0;
                ((t * (x + 0.9 * p), y * 0.75 + 0.3 * noise(i + 9) - (1.0 - t * t) * 0.35 * p), size(i) * (0.95 - 0.35 * t * t))
            };
            return (0..n).map(one).collect();
        }
        let round = along(&ellipse(0.0, 0.0, x * far, y * far), n).into_iter().enumerate().map(|(i, c)| (c, size(i)));
        // And some that have risen and grow thin.
        let risen = (0..n / 2).map(|i| {
            let t = (noise(i + 200) + 1.0) / 2.0;
            ((x * 0.95 * noise(i + 100) + t * 0.8 * p, -y * far - (0.25 + 1.6 * t) * p), size(i + 50) * (0.85 - 0.6 * t))
        });
        round.chain(risen).collect()
    }

    /// Liquid thrown out from the word: `n` arms that end in drops, falling as they go.
    fn splash(&self, n: usize, thin: f64) -> Vec<Blob> {
        let (x, y, p) = (self.x, self.y, self.p);
        let arm = |(i, a): (usize, Pt)| {
            let out = (a.0 / x / x, a.1 / y / y);
            let long = out.0.hypot(out.1).max(1e-9);
            let far = (1.1 + 0.55 * noise(i + 3)) * p + y * 0.3;
            let way = (out.0 / long + 0.3 * noise(i + 31), out.1 / long);
            let at = |t: f64| (a.0 + way.0 * far * t, a.1 + way.1 * far * t + 0.4 * p * t * t);
            let r = thin * (0.85 + 0.3 * noise(i + 60));
            let tip = r * 0.62;
            let drop = 1.35 + 0.25 * noise(i + 70);
            vec![(at(0.0), at(0.5), r * 1.5, r * 0.7), (at(0.5), at(1.0), r * 0.7, r * 0.28), (at(1.0), at(1.04), tip, tip), (at(drop), at(drop + 0.12), tip * 0.75, tip * 0.4)]
        };
        along(&ellipse(0.0, 0.0, x * 0.85, y * 0.7), n).into_iter().enumerate().flat_map(arm).collect()
    }

    /// Something thick poured over the letters: a coat that runs down their faces and stays on them, so the word can
    /// be read, and drips that hang from their feet.
    fn pour(&self, thick: f64, runs: usize) -> Vec<f32> {
        let one = |(i, (m, w)): (usize, &(Pt, f64))| {
            let (m, w, top) = (*m, *w, m.1 - 0.98);
            let run = move |j: usize| {
                let (seed, t) = (i * runs + j, (j as f64 + 0.5) / runs as f64 * 2.0 - 1.0);
                let x = m.0 + w * (t * 0.85 + 0.1 * noise(seed));
                let long = 0.24 + 0.24 * noise(seed + 7) + if seed % 3 == 1 { 0.6 * self.p } else { 0.0 };
                let r = thick * (0.8 + 0.25 * noise(seed + 13));
                [((x, top), (x, top + long), r * 1.15, r * 0.62), ((x, top + long), (x, top + long + r * 0.5), r * 0.95, r * 0.95)]
            };
            let cap = ((m.0 - w * 0.8, top + 0.02), (m.0 + w * 0.8, top + 0.02 + 0.08 * noise(i)), thick * 0.95, thick * 0.95);
            (0..runs).flat_map(run).chain([cap]).collect::<Vec<_>>()
        };
        let hang = |(i, (m, w)): (usize, &(Pt, f64))| {
            [(0, -0.55), (1, 0.5)].map(|(j, t)| {
                let seed = i * 2 + j + 90;
                let (at, r) = ((m.0 + w * t, m.1 + 0.88), thick * (0.62 + 0.2 * noise(seed)));
                let long = 0.45 + (0.6 + 0.55 * noise(seed + 5)) * self.p;
                let end = (at.0, at.1 + long);
                [(at, end, r * 1.2, r * 0.6), (end, (end.0, end.1 + r * 0.6), r, r)]
            })
        };
        let coat = self.f.liquid(&self.letters.iter().enumerate().flat_map(one).collect::<Vec<_>>());
        let hang = self.f.liquid(&self.letters.iter().enumerate().flat_map(hang).flatten().collect::<Vec<_>>());
        coat.iter().zip(&hang).zip(&self.f.deep).map(|((a, b), d)| a.min(d + 0.09).max(*b)).collect()
    }

    /// The colour of a point of liquid: a line of ink, a dark foot, a bright spot where it faces the light.
    fn wet(&self, g: &[f32], x: f64, y: f64) -> Option<(u32, f64)> {
        let v = self.f.at(g, x, y);
        if v < 0.0 {
            return (v > -self.line).then_some((self.ink, 1.0));
        }
        let lit = if v < 0.3 { self.f.lit(g, x, y) } else { 0.0 };
        Some(match () {
            _ if lit > 0.62 && (0.035..0.1).contains(&v) => (0xFFFFFF, 1.0),
            _ if lit > 0.1 && v < 0.17 => (mix(self.c, 0xFFFFFF, 0.38), 1.0),
            _ if lit < -0.25 && v < 0.12 => (mix(self.c, self.ink, 0.45), 1.0),
            _ => (self.c, 1.0),
        })
    }

    /// Shades one part of the effect. `Word` is on the letters themselves.
    pub fn draw(&self, on: &mut Canvas, part: Part) {
        let Surface { f, c, ink, p, line, .. } = self;
        let (c, ink, p, line) = (*c, *ink, *p, *line);
        let deep = |x: f64, y: f64| f.at(&f.deep, x, y);
        let light = |t: f64| mix(c, 0xFFFFFF, t);
        let dark = |t: f64| mix(c, ink, t);
        // A soft light that falls off outside the letters.
        let halo = |d: f64, far: f64, seen: f64| ((1.0 + d / far).clamp(0.0, 1.0).powi(2) * seen).min(1.0);
        let mut put = |shade: &(dyn Fn(f64, f64) -> Option<(u32, f64)> + Sync)| on.paint(self.mid, self.unit, (f.rx, f.ry), shade);
        match (self.d.effect.as_str(), part) {
            ("fire", Part::Behind) => {
                let long = 1.1 + 2.0 * p;
                let cool = |(x, y): Pt| (0.3 + 3.4 * mist(x * 2.5 + 5.0, y * 0.3).powi(2) + 0.7 * mist(x * 5.0, y * 1.2)) / long;
                let heat = f.stream(true, cool, |(x, y)| (y * 2.6 + mist(x * 0.7, 9.0) * 8.0).sin() * 0.4 + (rough(x * 1.4, y * 1.3 + 20.0) - 0.5) * 1.5);
                put(&|x, y| {
                    let v = f.at(&heat, x, y);
                    // Licks inside the flame, longer than they are wide.
                    let lick = v + (rough(x * 3.4, y * 1.1) - 0.5) * 0.42 * (1.0 - v);
                    Some(match () {
                        _ if v < 0.012 => return Some((c, halo(deep(x, y), 1.5 * p, 0.4))),
                        _ if v < 0.07 => (ink, 1.0),
                        _ if lick < 0.3 => (dark(0.15), 1.0),
                        _ if lick < 0.5 => (c, 1.0),
                        _ if lick < 0.68 => (mix(c, 0xFFC21A, 0.55), 1.0),
                        _ if lick < 0.84 => (mix(c, 0xFFD94A, 0.85), 1.0),
                        _ => (mix(c, 0xFFF9C8, 0.93), 1.0),
                    })
                });
            }
            ("fire", Part::Word) => put(&|x, y| {
                let d = deep(x, y);
                let up = rough(x * 2.6, y * 1.1 + 4.0) + (y + 1.0) * 0.42;
                Some(match () {
                    _ if d < 0.0 => return None,
                    _ if d < 0.09 && f.lit(&f.deep, x, y) > 0.35 => (0xFFFFFF, 0.6),
                    _ if up > 1.12 => (dark(0.35), 0.9),
                    _ if up > 0.97 => (c, 0.85),
                    _ if up > 0.88 => (mix(c, 0xFFC21A, 0.6), 0.7),
                    _ => return None,
                })
            }),
            ("lightning", Part::Behind) => put(&|x, y| Some((c, halo(deep(x, y), 1.3 * p, 0.6)))),
            ("lightning", Part::Word) => put(&|x, y| {
                // Thin veins where two mists are equal.
                let vein = (rough(x * 1.5 + 3.0, y * 1.5) - 0.5).abs();
                let d = deep(x, y);
                Some(match () {
                    _ if d < 0.0 => return None,
                    _ if vein < 0.012 => (0xFFFFFF, 1.0),
                    _ if vein < 0.035 => (c, 0.8),
                    _ if d < 0.08 => (c, 0.45),
                    _ => return None,
                })
            }),
            ("crack", Part::Word) => put(&|x, y| {
                let d = deep(x, y);
                let (wx, wy) = (x + (rough(x * 3.0, y * 3.0) - 0.5) * 0.35, y + (rough(x * 3.0 + 9.0, y * 3.0) - 0.5) * 0.35);
                let open = 0.045 * p.sqrt() * (mist(x * 0.9 + 2.0, y * 0.9) * 2.0 - 0.45).max(0.0);
                let gap = pieces(wx * 0.95, wy * 0.95).1;
                Some(match () {
                    _ if d < 0.0 => return None,
                    _ if gap < open => (ink, 1.0),
                    _ if gap < open * 1.9 && open > 0.012 => (0xFFFFFF, 0.55),
                    _ if d < 0.1 => bevel(f.lit(&f.deep, x, y), ink, 0.4),
                    _ => return None,
                })
            }),
            ("smoke", Part::Behind) => {
                let all = Cloud::new(self.puffs(false, 0.95), line);
                put(&|x, y| all.shade(x, y, c, ink, line));
            }
            ("smoke" | "dust", Part::Front) => {
                // A few small puffs in front of the letters' feet.
                let foot = |(i, (m, w)): (usize, &(Pt, f64))| {
                    [(0, -0.8), (1, -0.1), (2, 0.6)].map(|(j, t)| {
                        let seed = i * 3 + j;
                        ((m.0 + w * t + 0.25 * noise(seed + 5), m.1 + 1.22 + 0.2 * noise(seed + 15)), (0.36 + 0.17 * noise(seed + 25)) * (0.7 + 0.3 * p))
                    })
                };
                let all = Cloud::new(self.letters.iter().enumerate().flat_map(foot).collect(), line);
                put(&|x, y| all.shade(x, y, c, ink, line));
            }
            ("smoke" | "dust", Part::Word) => put(&|x, y| (deep(x, y) > 0.0).then(|| (dark(0.2), ((y - 0.1) * 0.5 + rough(x * 1.6, y * 1.6) * 0.5 - 0.3).clamp(0.0, 0.6)))),
            ("dust", Part::Behind) => {
                let all = Cloud::new(self.puffs(true, 1.0), line);
                put(&|x, y| all.shade(x, y, c, ink, line));
            }
            ("blast", Part::Behind) => {
                let all = Cloud::new(self.puffs(false, 1.3 + 0.12 * p), line);
                let smoke = mix(c, 0x6B625C, 0.75);
                put(&|x, y| all.shade(x, y, smoke, ink, line));
            }
            ("blast", Part::Word) => put(&|x, y| {
                let d = deep(x, y);
                (d > 0.0).then(|| if d < 0.1 { bevel(f.lit(&f.deep, x, y), ink, 0.6) } else { (c, ((y + 0.4) * 0.6).clamp(0.0, 0.7)) })
            }),
            ("water", Part::Behind) => {
                let (x, y) = (self.x, self.y);
                // Uneven swells around the word, over one body that fills the middle.
                let swell = |(i, a): (usize, Pt)| (a, a, 0.5 + 0.2 * noise(i + 6), 0.5 + 0.2 * noise(i + 6));
                let swells = along(&ellipse(0.0, 0.0, x * 0.98, y * 0.75), ((x + y) * 2.4).clamp(10.0, 60.0) as usize).into_iter().enumerate().map(swell);
                let pool = ((-x * 0.75, 0.0), (x * 0.75, 0.0), y * 0.7, y * 0.7);
                let g = f.liquid(&self.splash(((x + y) * 2.3).clamp(9.0, 40.0) as usize, 0.3).into_iter().chain(swells).chain([pool]).collect::<Vec<_>>());
                put(&|x, y| {
                    let out = self.wet(&g, x, y)?;
                    let web = pieces(x * 1.1 + (rough(x, y) - 0.5) * 0.9, y * 1.5 + (rough(x + 8.0, y) - 0.5) * 0.9).1;
                    Some(if out.0 == c && web < 0.06 { (light(0.45), 1.0) } else { out })
                });
            }
            ("water", Part::Word) => put(&|x, y| {
                let d = deep(x, y);
                let top = 0.1 + 0.13 * (x * 2.4).sin() + 0.05 * (x * 5.3 + 1.0).sin();
                let web = pieces(x * 1.6 + (rough(x * 1.3, y) - 0.5) * 0.9, y * 2.2 + (rough(x + 8.0, y) - 0.5) * 0.9).1;
                Some(match () {
                    _ if d < 0.0 => return None,
                    _ if d < 0.1 && f.lit(&f.deep, x, y) > 0.4 => (0xFFFFFF, 0.8),
                    _ if (y - top).abs() < 0.045 => (0xFFFFFF, 0.95),
                    _ if y < top => return None,
                    _ if web < 0.055 => (light(0.75), 0.8),
                    _ => (c, 0.55 + 0.3 * (y - top).clamp(0.0, 1.0)),
                })
            }),
            ("drip", Part::Word) => put(&|x, y| {
                let d = deep(x, y);
                let lit = f.lit(&f.deep, x, y);
                Some(match () {
                    _ if d < 0.0 => return None,
                    _ if lit > 0.55 && (0.045..0.115).contains(&d) => (0xFFFFFF, 0.95),
                    _ if lit < -0.2 && d < 0.1 => (ink, 0.38),
                    _ => return None,
                })
            }),
            ("slime", Part::Front) => {
                let g = self.pour(0.2, 3);
                put(&|x, y| {
                    let out = self.wet(&g, x, y)?;
                    // Bubbles held in it.
                    let (cx, cy) = ((x * 3.0).floor(), (y * 3.0).floor());
                    let (h, r) = (hash(cx as i64, cy as i64), 0.05);
                    let far = (x * 3.0 - cx - 0.5).hypot(y * 3.0 - cy - 0.5) / 3.0;
                    Some(if h > 0.72 && far < r && f.at(&g, x, y) > 0.08 { (if far < r * 0.55 { light(0.55) } else { dark(0.3) }, 1.0) } else { out })
                });
            }
            ("blood", Part::Behind) => {
                let g = f.liquid(&self.splash(((self.x + self.y) * 2.6).clamp(8.0, 48.0) as usize, 0.12));
                put(&|x, y| self.wet(&g, x, y));
            }
            ("blood", Part::Front) => {
                let g = self.pour(0.125, 4);
                put(&|x, y| self.wet(&g, x, y));
            }
            ("ice", Part::Word) => put(&|x, y| {
                let d = deep(x, y);
                let (id, gap) = pieces(x * 1.25 + y * 0.5, y * 0.95 - x * 0.2);
                let shine = ((x + y * 0.55) * 0.55).rem_euclid(1.0);
                Some(match () {
                    _ if d < 0.0 => return None,
                    _ if d < 0.1 => bevel(f.lit(&f.deep, x, y), dark(0.4), 0.9),
                    _ if gap < 0.03 => (0xFFFFFF, 0.9),
                    _ if shine < 0.1 || (0.14..0.17).contains(&shine) => (0xFFFFFF, 0.75),
                    _ if id < 0.45 => (c, 0.55 + id),
                    _ if id < 0.62 => (dark(0.22), 0.75),
                    _ => (light(0.6), 0.8),
                })
            }),
            ("stone", Part::Behind) => {
                let all = Cloud::new(self.puffs(true, 1.0).into_iter().map(|(at, r)| (at, r * 0.62)).collect(), line);
                put(&|x, y| all.shade(x, y, light(0.25), ink, line));
            }
            ("stone", Part::Word) => put(&|x, y| {
                let d = deep(x, y);
                let (wx, wy) = (x + (rough(x * 2.5, y * 2.5) - 0.5) * 0.3, y + (rough(x * 2.5 + 9.0, y * 2.5) - 0.5) * 0.3);
                let (id, gap) = pieces(wx * 1.15, wy * 1.15);
                let lit = f.lit(&f.deep, x, y);
                Some(match () {
                    _ if d < 0.0 => return None,
                    // Chipped along the edge.
                    _ if d < 0.17 * (0.6 + 0.8 * mist(x * 5.0, y * 5.0)) => (if lit > 0.0 { light(0.6) } else { dark(0.6) }, 0.9),
                    _ if gap < 0.035 => (ink, 0.95),
                    _ if gap < 0.07 => (light(0.55), 0.8),
                    _ if mist(x * 13.0, y * 13.0) > 0.8 => (dark(0.55), 0.75),
                    _ => (mix(light(0.3), dark(0.3), id), 0.85),
                })
            }),
            ("metal", Part::Word) => put(&|x, y| {
                let d = deep(x, y);
                // The ground and the sky, seen in it.
                let v = y + 0.14 * (x * 1.7).sin() + 0.1 * rough(x * 2.0, y);
                let shine = ((x + y * 0.5) * 0.31).rem_euclid(1.0);
                Some(match () {
                    _ if d < 0.0 => return None,
                    _ if d < 0.12 => bevel(f.lit(&f.deep, x, y), ink, 1.0),
                    _ if d < 0.15 => (ink, 0.55),
                    _ if shine < 0.05 => (0xFFFFFF, 0.9),
                    _ if v < -0.1 => (mix(dark(0.2), 0xFFFFFF, ((v + 1.0) / 0.9).clamp(0.0, 1.0)), 0.85),
                    _ if v < 0.1 => (dark(0.82), 0.95),
                    _ => (mix(dark(0.55), light(0.85), ((v - 0.1) / 0.85).clamp(0.0, 1.0)), 0.9),
                })
            }),
            ("neon", Part::Behind) => put(&|x, y| {
                let d = deep(x, y);
                let tube = (d + 0.62).abs();
                Some(match () {
                    _ if tube < 0.035 => (0xFFFFFF, 1.0),
                    _ if tube < 0.075 => (light(0.25), 1.0),
                    _ => (c, halo(d, 2.4 * p, 0.6) + 0.3 * (1.0 - tube / 0.35).max(0.0)),
                })
            }),
            ("neon", Part::Word) => put(&|x, y| {
                let d = deep(x, y);
                (d > 0.0).then(|| (mix(c, 0xFFFFFF, ((d - 0.04) / 0.13).clamp(0.0, 1.0)), 1.0))
            }),
            ("glow", Part::Behind) => put(&|x, y| {
                // Rays that are a little longer in places, around a soft light.
                let d = deep(x, y);
                let ray = mist((y / self.y).atan2(x / self.x) * 9.0 + 40.0, 0.5);
                Some((light(halo(d, 0.7, 0.7)), halo(d, (1.3 + 1.1 * ray) * p, 1.0)))
            }),
            ("glow" | "magic", Part::Word) => put(&|x, y| {
                let d = deep(x, y);
                let fall = if self.d.effect == "magic" { ((y + 0.6) * 0.55).clamp(0.0, 0.75) } else { 0.0 };
                let (cx, cy) = ((x * 3.3).floor(), (y * 3.3).floor());
                let far = (x * 3.3 - cx - 0.5).abs().sqrt() + (y * 3.3 - cy - 0.5).abs().sqrt();
                Some(match () {
                    _ if d < 0.0 => return None,
                    _ if fall > 0.0 && far < 0.62 && hash(cx as i64, cy as i64) > 0.66 => (0xFFFFFF, 1.0),
                    _ if d < 0.09 => (0xFFFFFF, 0.6),
                    _ => (c, fall),
                })
            }),
            ("magic", Part::Behind) => put(&|x, y| Some((c, halo(deep(x, y), 1.8 * p, 0.65 + 0.35 * rough(x * 1.5, y * 1.5))))),
            ("dark", Part::Behind) => {
                let long = 1.1 + 2.1 * p;
                let cool = |(x, y): Pt| (0.25 + 3.4 * mist(x * 2.1 + 60.0, y * 0.25).powi(2)) / long;
                let g = f.stream(true, cool, |(x, y)| (y * 2.4 + mist(x * 0.9, 3.0) * 12.0).sin() * 0.75 + (rough(x, y) - 0.5) * 0.8);
                put(&|x, y| {
                    let v = f.at(&g, x, y);
                    Some(match () {
                        _ if v < 0.02 => (mix(c, 0, 0.55), halo(deep(x, y), 1.9 * p, 0.7)),
                        _ if v < 0.1 => (light(0.25), 1.0),
                        _ if v < 0.17 => (c, 1.0),
                        _ if rough(x * 2.2, y * 0.9) + v * 0.25 < 0.42 => (mix(c, 0, 0.6), 1.0),
                        _ => (mix(c, 0, 0.88), 1.0),
                    })
                });
            }
            ("dark", Part::Word) => put(&|x, y| {
                let up = rough(x * 1.9, y * 1.2) + (y + 1.0) * 0.3;
                Some(match () {
                    _ if deep(x, y) < 0.0 || up < 0.92 => return None,
                    _ if up < 0.96 => (light(0.2), 1.0),
                    _ if up < 1.02 => (c, 1.0),
                    _ => (mix(c, 0, 0.62), 1.0),
                })
            }),
            ("speed", Part::Behind) => {
                let long = 1.0 + 2.2 * p;
                let g = f.stream(false, |(_, y)| (0.3 + 3.0 * hash((y * 7.0).floor() as i64, 2).powi(2)) / long, |_| 0.0);
                put(&|x, y| {
                    let v = f.at(&g, x, y);
                    // Each streak grows thin at its end.
                    let row = (y * 7.0).rem_euclid(1.0) - 0.5;
                    let wide = 0.46 * v.sqrt();
                    (v > 0.03 && row.abs() < wide).then(|| (if v < 0.45 { c } else { dark(0.25) }, 1.0))
                });
            }
            ("speed", Part::Word) => put(&|x, y| {
                let row = (y * 7.0).floor() as i64;
                let near = self.letters.iter().find(|(m, w)| (x - m.0).abs() <= *w)?;
                let t = (x - near.0.0 + near.1) / near.1 / 2.0;
                let cut = 0.16 + 0.5 * hash(row, 5).powi(2);
                (deep(x, y) > 0.0 && t < cut && row.rem_euclid(2) == 0 && ((y * 7.0).rem_euclid(1.0) - 0.5).abs() < 0.3 * (1.0 - t / cut).sqrt()).then_some((ink, 0.85))
            }),
            ("glitch", part @ (Part::Behind | Part::Word)) => put(&|x, y| {
                let row = (y / 0.2).floor() as i64;
                let jump = if hash(row, 3) > 0.62 { (hash(row, 8) - 0.5) * 1.5 * p } else { 0.0 };
                let d = deep(x, y);
                if part == Part::Word {
                    return Some(match () {
                        _ if d < 0.0 => return None,
                        _ if jump != 0.0 && mist(x * 1.6 + 20.0 * hash(row, 1), row as f64) > 0.62 => (if jump > 0.0 { c } else { across(c) }, 0.95),
                        _ if (y * 9.0).rem_euclid(1.0) < 0.3 => (ink, 0.32),
                        _ => return None,
                    });
                }
                let wide = 0.24 * p.sqrt();
                let (a, b) = (deep(x + wide + jump, y) > -line, deep(x - wide + jump, y) > -line);
                let block = hash(row, (x * 2.2).floor() as i64) > 0.93 && d > -1.3 * p && (y / 0.2).rem_euclid(1.0) < 0.6;
                match (a, b) {
                    (true, true) => Some((0xFFFFFF, 1.0)),
                    (true, _) => Some((c, 1.0)),
                    (_, true) => Some((across(c), 1.0)),
                    _ => block.then_some((c, 0.9)),
                }
            }),
            ("halftone", part @ (Part::Behind | Part::Word)) => {
                let step = if part == Part::Behind { 0.27 } else { 0.17 };
                put(&|x, y| {
                    let (u, v) = ((x + y) / step, (x - y) / step);
                    let (i, j) = (u.floor() + 0.5, v.floor() + 0.5);
                    // Every dot is as big as the tone at its middle, so it stays round.
                    let at = ((i + j) * step / 2.0, (i - j) * step / 2.0);
                    let tone = if part == Part::Behind { 1.0 + deep(at.0, at.1) / (0.6 + 1.7 * p) } else { (at.1 + 0.35) * 0.75 };
                    let far = (x - at.0).hypot(y - at.1);
                    (far < step * 0.52 * tone.clamp(0.0, 0.9).powf(0.7) && (part == Part::Behind || deep(x, y) > 0.0))
                        .then_some((if part == Part::Behind { c } else { dark(0.15) }, 1.0))
                });
            }
            ("echo", Part::Behind) => put(&|x, y| {
                let step = 0.42 * (0.5 + 0.5 * p);
                let n = (-deep(x, y) / step).floor();
                let t = -deep(x, y) / step - n;
                ((0.0..6.0).contains(&n) && t > 0.45 + 0.07 * n).then_some((c, 1.0 - n * 0.14))
            }),
            _ => {}
        }
    }
}

/// The edge of a thick letter: bright where it faces the light, dark where it does not.
fn bevel(lit: f64, ink: u32, seen: f64) -> (u32, f64) {
    if lit > 0.0 { (0xFFFFFF, lit * seen) } else { (ink, -lit * seen * 0.7) }
}

/// The colour across the wheel, as strong as `c`.
fn across(c: u32) -> u32 {
    let (h, s, l) = hsl(c);
    from_hsl(h + 150.0, s, l)
}

/// The path of a gust: a long line that ends in a curl.
pub fn gust((x, y): Pt, long: f64, r: f64) -> Vec<Pt> {
    let line = (0..14).map(|i| i as f64 / 14.0).map(|t| (x + long * t, y + r * 0.35 * (t * PI * 2.0).sin()));
    let curl = (0..=26).map(|i| i as f64 / 26.0).map(|t| {
        let (a, now) = (PI / 2.0 - t * PI * 2.7, r * (1.0 - 0.72 * t));
        (x + long + now * a.cos(), y - r + now * a.sin())
    });
    line.chain(curl).collect()
}
