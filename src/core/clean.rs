//! Repairs for pictures: takes out the small four point stars and badges an image tool leaves on them, and
//! letters a glowing band. Follows the author's earlier Python tools, which used OpenCV.

use super::*;
use image::RgbImage;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// One byte for each pixel of a picture: 0, or set.
#[derive(Clone)]
pub struct Mask {
    pub w: usize,
    pub h: usize,
    pub on: Vec<bool>,
}

/// A marked patch: left, top, right, bottom in pixels, the last two not included.
pub type Patch = [usize; 4];

impl Mask {
    pub fn new(w: usize, h: usize) -> Mask {
        Mask { w, h, on: vec![false; w * h] }
    }

    /// Grown by `r` pixels each way, or shrunk when `out` is false. Outside the picture never counts.
    fn spread(&self, r: usize, out: bool) -> Mask {
        let line = |from: &[bool], n: usize, step: usize, at: usize, to: &mut [bool]| {
            for i in 0..n {
                let mut near = (i.saturating_sub(r)..(i + r + 1).min(n)).map(|k| from[at + k * step]);
                to[at + i * step] = if out { near.any(|x| x) } else { near.all(|x| x) };
            }
        };
        let (mut a, mut b) = (self.on.clone(), self.on.clone());
        (0..self.h).for_each(|y| line(&self.on, self.w, 1, y * self.w, &mut a));
        (0..self.w).for_each(|x| line(&a, self.h, self.w, x, &mut b));
        Mask { on: b, ..*self }
    }

    /// The separate patches, each as its pixels, in reading order.
    fn parts(&self) -> Vec<Vec<(usize, usize)>> {
        let mut seen = vec![false; self.on.len()];
        let mut out = vec![];
        for i in 0..self.on.len() {
            if !self.on[i] || seen[i] {
                continue;
            }
            seen[i] = true;
            let mut part = vec![(i % self.w, i / self.w)];
            let mut k = 0;
            while k < part.len() {
                let (x, y) = part[k];
                k += 1;
                for v in y.saturating_sub(1)..(y + 2).min(self.h) {
                    for u in x.saturating_sub(1)..(x + 2).min(self.w) {
                        let j = v * self.w + u;
                        if self.on[j] && !seen[j] {
                            seen[j] = true;
                            part.push((u, v));
                        }
                    }
                }
            }
            out.push(part);
        }
        out
    }

    /// Marks a shape, its outline included.
    fn fill(&mut self, pts: &[Pt]) {
        let side = |f: fn(f64, f64) -> f64, from: f64, of: fn(&Pt) -> f64| pts.iter().map(of).fold(from, f);
        let (x0, x1) = (side(f64::min, f64::MAX, |p| p.0), side(f64::max, 0.0, |p| p.0));
        let (y0, y1) = (side(f64::min, f64::MAX, |p| p.1), side(f64::max, 0.0, |p| p.1));
        for y in whole(y0, self.h)..whole(y1 + 1.0, self.h) {
            for x in whole(x0, self.w)..whole(x1 + 1.0, self.w) {
                let (px, py) = (x as f64, y as f64);
                let (mut inside, mut near) = (false, false);
                for (i, a) in pts.iter().enumerate() {
                    let b = pts[(i + 1) % pts.len()];
                    if (a.1 > py) != (b.1 > py) && px < (b.0 - a.0) * (py - a.1) / (b.1 - a.1) + a.0 {
                        inside = !inside;
                    }
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let t = (((px - a.0) * dx + (py - a.1) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
                    near |= (a.0 + t * dx - px).hypot(a.1 + t * dy - py) <= 0.5;
                }
                self.on[y * self.w + x] |= inside || near;
            }
        }
    }
}

fn bounds(part: &[(usize, usize)]) -> Patch {
    part.iter().fold([usize::MAX, usize::MAX, 0, 0], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0 + 1), b[3].max(p.1 + 1)])
}

/// Hue 0 to 180, strength and brightness 0 to 255.
fn hsv(p: &[u8]) -> (i32, i32, i32) {
    let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let d = hi - lo;
    if d == 0 {
        return (0, 0, hi);
    }
    let turn = if hi == r {
        g - b
    } else if hi == g {
        b - r + 2 * d
    } else {
        r - g + 4 * d
    };
    let h = (turn as f64 * 30.0 / d as f64).round() as i32;
    (if h < 0 { h + 180 } else { h }, (d as f64 * 255.0 / hi as f64).round() as i32, hi)
}

/// The brightness around each pixel, without anything as small as a star: a wide median of a quarter size copy.
fn around(bright: &[i32], w: usize, h: usize) -> Vec<f64> {
    let (sw, sh) = (w.div_ceil(4), h.div_ceil(4));
    let mut small = vec![0usize; sw * sh];
    for y in 0..sh {
        for x in 0..sw {
            let (ys, xs) = (y * 4..(y * 4 + 4).min(h), x * 4..(x * 4 + 4).min(w));
            let n = ys.len() * xs.len();
            let sum: i32 = ys.map(|v| bright[v * w..][xs.clone()].iter().sum::<i32>()).sum();
            small[y * sw + x] = (sum as f64 / n as f64).round_ties_even() as usize;
        }
    }
    let wide = (w.min(h) as f64 * 0.09) as usize | 1;
    let r = ((wide / 4) | 1) / 2;
    let mut mid = vec![0.0; sw * sh];
    let hold = |i: usize, by: isize, n: usize| (i as isize + by).clamp(0, n as isize - 1) as usize;
    let span = r as isize;
    for y in 0..sh {
        let mut count = [0i32; 256];
        let column = |count: &mut [i32; 256], x: usize, by: i32| (-span..=span).for_each(|k| count[small[hold(y, k, sh) * sw + x]] += by);
        (-span..=span).for_each(|k| column(&mut count, hold(0, k, sw), 1));
        for x in 0..sw {
            if x > 0 {
                column(&mut count, hold(x - 1, -span, sw), -1);
                column(&mut count, hold(x, span, sw), 1);
            }
            let mut left = ((2 * span + 1) * (2 * span + 1) / 2) as i32;
            mid[y * sw + x] = count
                .iter()
                .position(|c| {
                    left -= c;
                    left < 0
                })
                .unwrap_or(0) as f64;
        }
    }
    let mut out = vec![0.0; w * h];
    let at = |i: usize, n: usize, sn: usize| {
        let f = ((i as f64 + 0.5) * sn as f64 / n as f64 - 0.5).clamp(0.0, sn as f64 - 1.0);
        (f as usize, (f as usize + 1).min(sn - 1), f.fract())
    };
    for y in 0..h {
        let (y0, y1, fy) = at(y, h, sh);
        for x in 0..w {
            let (x0, x1, fx) = at(x, w, sw);
            let row = |y: usize| mid[y * sw + x0] * (1.0 - fx) + mid[y * sw + x1] * fx;
            out[y * w + x] = (row(y0) * (1.0 - fy) + row(y1) * fy).round();
        }
    }
    out
}

fn hull(pts: &[(usize, usize)]) -> Vec<Pt> {
    let mut all: Vec<Pt> = pts.iter().map(|p| (p.0 as f64, p.1 as f64)).collect();
    all.sort_by(|a, b| a.partial_cmp(b).expect("whole numbers"));
    let half = |all: &mut dyn Iterator<Item = &Pt>| {
        let mut out: Vec<Pt> = vec![];
        for p in all {
            while let [.., a, b] = out[..]
                && (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0) <= 0.0
            {
                out.pop();
            }
            out.push(*p);
        }
        out.pop();
        out
    };
    let mut out = half(&mut all.iter());
    out.extend(half(&mut all.iter().rev()));
    out
}

/// Finds light, greyish four point stars in the `look` boxes, given in thousandths of the picture.
pub fn find_stars(p: &RgbImage, look: &[[i64; 4]]) -> Mask {
    let (w, h) = (p.width() as usize, p.height() as usize);
    let colors: Vec<_> = p.as_raw().as_chunks::<3>().0.iter().map(|c| hsv(c)).collect();
    let back = around(&colors.iter().map(|c| c.2).collect::<Vec<_>>(), w, h);
    let mut out = Mask::new(w, h);
    let least = w.min(h) as f64;
    for b in look {
        let cut = |k: usize, n: usize| (b[k].clamp(0, 1000) as usize * n) / 1000;
        let (x0, y0, x1, y1) = (cut(0, w), cut(1, h), cut(2, w), cut(3, h));
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        let mut near = Mask::new(x1 - x0, y1 - y0);
        for (i, on) in near.on.iter_mut().enumerate() {
            let at = (y0 + i / (x1 - x0)) * w + x0 + i % (x1 - x0);
            *on = colors[at].2 as f64 - back[at] > 18.0 && colors[at].1 < 70;
        }
        for part in near.spread(2, true).spread(2, false).parts() {
            let [l, t, r, b] = bounds(&part);
            let (bw, bh) = ((r - l) as f64, (b - t) as f64);
            let full = part.len() as f64 / (bw * bh);
            // A four point star is about square and fills half of its box.
            if bw > 0.025 * least && bw < 0.11 * least && bw / bh > 0.7 && bw / bh < 1.4 && full > 0.3 && full < 0.75 {
                out.fill(&hull(&part).iter().map(|p| (p.0 + x0 as f64, p.1 + y0 as f64)).collect::<Vec<_>>());
            }
        }
    }
    out.spread(4, true)
}

/// Marks stars given as middle and half width, and boxes given as two corners, all in pixels.
pub fn mark(w: usize, h: usize, stars: &[[i64; 3]], boxes: &[[i64; 4]]) -> Mask {
    let mut m = Mask::new(w, h);
    for [x, y, r] in stars.iter().map(|s| s.map(|n| n as f64)) {
        let i = (r * 0.29).floor();
        m.fill(&[(x, y - r), (x + i, y - i), (x + r, y), (x + i, y + i), (x, y + r), (x - i, y + i), (x - r, y), (x - i, y - i)]);
    }
    for [x0, y0, x1, y1] in boxes.iter().map(|b| b.map(|n| n as f64)) {
        m.fill(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]);
    }
    m.spread(4, true)
}

/// Keeps only the patches with these numbers, from 1 in reading order. None given keeps them all.
pub fn keep_patches(m: &Mask, only: &[usize]) -> (Mask, Vec<Patch>) {
    let mut out = Mask::new(m.w, m.h);
    let mut at = vec![];
    for (i, part) in m.parts().iter().enumerate() {
        at.push(bounds(part));
        if only.is_empty() || only.contains(&(i + 1)) {
            part.iter().for_each(|(x, y)| out.on[y * m.w + x] = true);
        }
    }
    (out, at)
}

const KNOWN: u8 = 0;
const EDGE: u8 = 1;
const UNKNOWN: u8 = 2;

/// Walks inwards from the edge of a hole, nearest pixels first. `found` is called on each new pixel with its
/// distance already in `t`.
fn march(w: usize, f: &mut [u8], t: &mut [f32], edge: &[usize], mut found: impl FnMut(usize, &[u8], &[f32])) {
    // Distances are never negative, so their bits sort as they do. Equal ones go in the order they came.
    let mut heap: BinaryHeap<Reverse<(u32, usize, usize)>> = edge.iter().enumerate().map(|(n, i)| Reverse((0, n, *i))).collect();
    let mut n = edge.len();
    let (rows, cols) = (f.len() / w, w);
    while let Some(Reverse((_, _, i))) = heap.pop() {
        f[i] = KNOWN;
        for j in [i.wrapping_sub(w), i.wrapping_sub(1), i + w, i + 1] {
            let (y, x) = (j / w, j % w);
            if j >= f.len() || y == 0 || x == 0 || y >= rows - 1 || x >= cols - 1 || f[j] != UNKNOWN {
                continue;
            }
            let step = |a: usize, b: usize| {
                let (ta, tb) = (t[a] as f64, t[b] as f64);
                match (f[a] != UNKNOWN, f[b] != UNKNOWN) {
                    (true, true) if (ta - tb).abs() < 1.0 => (ta + tb + (2.0 - (ta - tb) * (ta - tb)).sqrt()) * 0.5,
                    (true, false) => 1.0 + ta,
                    (false, true) => 1.0 + tb,
                    _ => 1.0 + ta.min(tb),
                }
            };
            t[j] = step(j - w, j - 1).min(step(j + w, j - 1)).min(step(j - w, j + 1)).min(step(j + w, j + 1)) as f32;
            found(j, f, t);
            f[j] = EDGE;
            heap.push(Reverse((t[j].to_bits(), n, j)));
            n += 1;
        }
    }
}

/// Fills the marked pixels from what is around them, within `range` pixels (Telea's method).
pub fn inpaint(p: &RgbImage, m: &Mask, range: usize) -> RgbImage {
    let mut out = p.clone();
    if !m.on.contains(&true) {
        return out;
    }
    // One pixel of margin on every side.
    let (w, h) = (m.w + 2, m.h + 2);
    let mut hole = Mask::new(w, h);
    (0..m.on.len()).filter(|i| m.on[*i]).for_each(|i| hole.on[(i / m.w + 1) * w + i % m.w + 1] = true);
    let border = |i: usize| i / w == 0 || i.is_multiple_of(w) || i / w == h - 1 || i % w == w - 1;
    let next = |i: usize| hole.on[i] || [i.wrapping_sub(w), i.wrapping_sub(1), i + 1, i + w].iter().any(|j| hole.on.get(*j) == Some(&true));
    let edge: Vec<usize> = (0..w * h).filter(|i| !border(*i) && !hole.on[*i] && next(*i)).collect();
    let mut t = vec![1.0e6f32; w * h];
    edge.iter().for_each(|i| t[*i] = 0.0);
    // Distances outside the hole first. They count as negative.
    let near = hole.spread(range, true);
    let mut f: Vec<u8> = (0..w * h).map(|i| if near.on[i] && !hole.on[i] && !border(i) { UNKNOWN } else { KNOWN }).collect();
    edge.iter().for_each(|i| f[*i] = EDGE);
    let mut outside = vec![];
    march(w, &mut f, &mut t, &edge, |j, _, _| outside.push(j));
    outside.iter().for_each(|j| t[*j] = -t[*j]);

    let mut f: Vec<u8> = hole.on.iter().map(|x| if *x { UNKNOWN } else { KNOWN }).collect();
    edge.iter().for_each(|i| f[*i] = EDGE);
    let r = range as isize;
    march(w, &mut f, &mut t, &edge, |at, f, t| {
        let (i, j) = ((at / w) as isize, (at % w) as isize);
        let known = |k: isize, l: isize| f[k as usize * w + l as usize] != UNKNOWN;
        let far = |k: isize, l: isize| t[k as usize * w + l as usize];
        // How a value changes along one line, from whichever sides are known.
        let slope = |before: Option<f32>, here: f32, then: Option<f32>, twice: f32| match (before, then) {
            (Some(a), Some(b)) => (b - a) * twice,
            (None, Some(b)) => b - here,
            (Some(a), None) => here - a,
            _ => 0.0,
        };
        let seen = |k, l| known(k, l).then(|| far(k, l));
        let gx = slope(seen(i, j - 1), far(i, j), seen(i, j + 1), 0.5);
        let gy = slope(seen(i - 1, j), far(i, j), seen(i + 1, j), 0.5);
        let mut sum = [[0.0f32; 3]; 3];
        let mut s = 1.0e-20f32;
        for k in (i - r).max(1)..=(i + r).min(h as isize - 2) {
            for l in (j - r).max(1)..=(j + r).min(w as isize - 2) {
                let (ry, rx) = ((i - k) as f32, (j - l) as f32);
                let d2 = rx * rx + ry * ry;
                if !known(k, l) || d2 > (r * r) as f32 {
                    continue;
                }
                let level = 1.0 / (1.0 + (far(k, l) - far(i, j)).abs());
                let dir = rx * gx + ry * gy;
                let dir = if dir.abs() <= 0.01 { 0.000001 } else { dir };
                let weight = (level * dir / (d2 * d2.sqrt())).abs();
                s += weight;
                for c in 0..3 {
                    // Beside the picture's edge the pixel itself stands in for the missing one.
                    let v = |k: isize, l: isize| {
                        let (x, y) = ((l - 1).clamp(0, m.w as isize - 1), (k - 1).clamp(0, m.h as isize - 1));
                        out.as_raw()[(y as usize * m.w + x as usize) * 3 + c] as f32
                    };
                    let seen = |a, b| known(a, b).then(|| v(a, b));
                    sum[0][c] += weight * v(k, l);
                    sum[1][c] -= weight * slope(seen(k, l - 1), v(k, l), seen(k, l + 1), 2.0) * rx;
                    sum[2][c] -= weight * slope(seen(k - 1, l), v(k, l), seen(k + 1, l), 2.0) * ry;
                }
            }
        }
        for c in 0..3 {
            let (a, x, y) = (sum[0][c], sum[1][c], sum[2][c]);
            let v = a / s + (x + y) / ((x * x + y * y).sqrt() + 1.0e-20);
            out.as_mut()[((i as usize - 1) * m.w + j as usize - 1) * 3 + c] = (v + 0.5).clamp(0.0, 255.0) as u8;
        }
    });
    out
}

fn grey(p: &[u8]) -> f64 {
    (0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64).round()
}

fn middle(v: &[f64]) -> f64 {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    if v.is_empty() { 0.0 } else { (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.0 }
}

/// Draws the lines of grid paper back through the repaired pixels of `out`, as they are just outside in `p`.
pub fn regrid(p: &RgbImage, m: &Mask, out: &mut RgbImage) {
    let marked: Vec<(usize, usize)> = (0..m.on.len()).filter(|i| m.on[*i]).map(|i| (i % m.w, i / m.w)).collect();
    if marked.is_empty() {
        return;
    }
    let [x0, y0, x1, y1] = bounds(&marked);
    let px = |x: usize, y: usize| &p.as_raw()[(y * m.w + x) * 3..][..3];
    // Dark dips in a row of averages are lines.
    let dips = |v: Vec<f64>, from: usize| {
        let base = middle(&v);
        let mut groups: Vec<Vec<usize>> = vec![];
        for i in (0..v.len()).filter(|i| v[*i] < base - 8.0) {
            match groups.last_mut() {
                Some(g) if i - g[g.len() - 1] <= 3 => g.push(i),
                _ => groups.push(vec![i]),
            }
        }
        groups.into_iter().filter_map(|g| g.into_iter().min_by(|a, b| v[*a].total_cmp(&v[*b]))).map(|i| from + i).collect::<Vec<_>>()
    };
    let mean = |xs: std::ops::Range<usize>, ys: std::ops::Range<usize>| {
        let n = (xs.len() * ys.len()).max(1) as f64;
        ys.flat_map(|y| xs.clone().map(move |x| (x, y))).map(|(x, y)| grey(px(x, y))).sum::<f64>() / n
    };
    let above = y0.saturating_sub(60)..y0.saturating_sub(5);
    let beside = (x1 + 4).min(m.w)..(x1 + 59).min(m.w);
    let down = if above.is_empty() { vec![] } else { dips((x0..x1).map(|x| mean(x..x + 1, above.clone())).collect(), x0) };
    let across = if beside.is_empty() { vec![] } else { dips((y0..y1).map(|y| mean(beside.clone(), y..y + 1)).collect(), y0) };
    let mut line = |at: usize, upright: bool| {
        let (long, wide) = if upright { (m.h, m.w) } else { (m.w, m.h) };
        let spot = |along: usize, off: usize| if upright { (off, along) } else { (along, off) };
        let hits: Vec<usize> = (0..long)
            .filter(|k| {
                let (x, y) = spot(*k, at);
                m.on[y * m.w + x]
            })
            .collect();
        let (Some(a), Some(b)) = (hits.first().copied(), hits.last().copied()) else { return };
        for off in at.saturating_sub(3)..(at + 4).min(wide) {
            let ends = [a.saturating_sub(40)..a.saturating_sub(4), (b + 4).min(long)..(b + 40).min(long)].map(|r| {
                let n = r.len() as f64;
                let sum = r.fold([0.0; 3], |s, k| {
                    let (x, y) = spot(k, off);
                    let c = px(x, y);
                    [0, 1, 2].map(|i| s[i] + c[i] as f64)
                });
                (n > 0.0).then(|| sum.map(|s| s / n))
            });
            let (Some(from), Some(to)) = (ends[0].or(ends[1]), ends[1].or(ends[0])) else { return };
            for k in &hits {
                let t = (k - a) as f64 / (b - a).max(1) as f64;
                let (x, y) = spot(*k, off);
                out.put_pixel(x as u32, y as u32, image::Rgb([0, 1, 2].map(|c| (from[c] * (1.0 - t) + to[c] * t) as u8)));
            }
        }
    };
    down.into_iter().for_each(|x| line(x, true));
    across.into_iter().for_each(|y| line(y, false));
}

/// Shrinks or stretches a grid of numbers, each new cell the average of what it covers.
fn resize(v: &[f64], w: usize, h: usize, nw: usize, nh: usize) -> Vec<f64> {
    fn lines(v: &[f64], n: usize, to: usize, lanes: usize, at: impl Fn(usize, usize) -> usize) -> Vec<f64> {
        let mut out = vec![0.0; to * lanes];
        let k = n as f64 / to as f64;
        for i in 0..to {
            let (a, b) = if k >= 1.0 {
                (i as f64 * k, (i + 1) as f64 * k)
            } else {
                let m = ((i as f64 + 0.5) * k - 0.5).clamp(0.0, n as f64 - 1.0);
                (m, m + 1.0)
            };
            for j in a as usize..(b.ceil() as usize).min(n) {
                let part = (b.min(j as f64 + 1.0) - a.max(j as f64)) / (b.min(n as f64) - a);
                (0..lanes).for_each(|l| out[l * to + i] += v[at(l, j)] * part);
            }
        }
        out
    }
    let wide = lines(v, w, nw, h, |l, j| l * w + j);
    let tall = lines(&wide, h, nh, nw, |l, j| j * nw + l);
    (0..nw * nh).map(|i| tall[(i % nw) * nh + i / nw]).collect()
}

fn blur(v: &[f64], w: usize, h: usize, sigma: f64) -> Vec<f64> {
    let r = (sigma * 4.0).round() as isize;
    let k: Vec<f64> = (-r..=r).map(|x| (-(x * x) as f64 / (2.0 * sigma * sigma)).exp()).collect();
    let total: f64 = k.iter().sum();
    let back = |i: isize, n: usize| {
        let n = n as isize;
        (if i < 0 {
            -i
        } else if i >= n {
            2 * n - 2 - i
        } else {
            i
        })
        .clamp(0, n - 1) as usize
    };
    let pass = |v: &[f64], across: bool| -> Vec<f64> {
        (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as isize, (i / w) as isize);
                (-r..=r).zip(&k).map(|(d, k)| k / total * if across { v[y as usize * w + back(x + d, w)] } else { v[back(y + d, h) * w + x as usize] }).sum()
            })
            .collect()
    };
    pass(&pass(v, true), false)
}

/// Letters words (`ink`, 0 to 1 for each pixel of a `tw` wide picture) along the glowing gold band inside `area`,
/// following its curve. `fill` is how much of the band's height they take.
pub fn letter_band(p: &RgbImage, ink: &[f64], tw: usize, area: Patch, fill: f64) -> Res<RgbImage> {
    let (w, h) = (p.width() as usize, p.height() as usize);
    let [x0, y0, x1, y1] = [area[0].min(w), area[1].min(h), area[2].min(w), area[3].min(h)];
    if x0 >= x1 || y0 >= y1 {
        return refuse("the area is not inside the picture");
    }
    let mut gold = Mask::new(x1 - x0, y1 - y0);
    for (i, on) in gold.on.iter_mut().enumerate() {
        let (a, s, v) = hsv(&p.as_raw()[((y0 + i / (x1 - x0)) * w + x0 + i % (x1 - x0)) * 3..][..3]);
        *on = (12..=38).contains(&a) && s > 80 && v > 150;
    }
    let parts = gold.spread(3, true).spread(3, false).spread(3, false).spread(3, true).parts();
    let Some(band) = parts.iter().max_by_key(|b| b.len()) else { return refuse("there is no glowing gold band in that area") };
    let words: Vec<(usize, usize)> = (0..ink.len()).filter(|i| ink[*i] > 0.05).map(|i| (i % tw, i / tw)).collect();
    if words.is_empty() {
        return refuse("the words picture is empty: it needs words on a transparent background");
    }
    let mut ends = std::collections::BTreeMap::new();
    for (x, y) in band {
        let e = ends.entry(x + x0).or_insert((*y, *y));
        *e = (e.0.min(*y), e.1.max(*y));
    }
    let cols: Vec<usize> = ends.keys().copied().collect();
    // Smooths over cracks and nibbled edges.
    let smooth = |v: Vec<f64>| -> Vec<f64> { (0..v.len() as isize).map(|i| (-30..=30).map(|d| v[(i + d).clamp(0, v.len() as isize - 1) as usize]).sum::<f64>() / 61.0).collect() };
    let top = smooth(ends.values().map(|e| (e.0 + y0) as f64).collect());
    let low = smooth(ends.values().map(|e| (e.1 + y0) as f64).collect());
    let tall = middle(&top.iter().zip(&low).map(|(a, b)| b - a).collect::<Vec<_>>());
    if tall < 1.0 {
        return refuse("the gold band is too thin to letter");
    }
    let [l, t, r, b] = bounds(&words);
    let cut: Vec<f64> = (t..b).flat_map(|y| (l..r).map(move |x| ink[y * tw + x])).collect();
    let (iw, ih) = ((r - l) as f64, (b - t) as f64);
    let k = (tall * fill / ih).min(cols.len() as f64 * 0.88 / iw);
    let size = |x: f64| (x * k).round_ties_even().max(1.0) as usize;
    let (nw, nh) = (size(iw), size(ih));
    let small = resize(&cut, r - l, b - t, nw, nh);
    let mut on = vec![0.0f64; w * h];
    let start = cols.len().saturating_sub(nw) / 2;
    for j in 0..nw.min(cols.len()) {
        let c = start + j;
        // A thinner stretch of the band gets thinner words.
        let hh = (nh as f64 * (low[c] - top[c]) / tall).round_ties_even().max(2.0) as usize;
        let col: Vec<f64> = (0..nh).map(|y| small[y * nw + j]).collect();
        let y = ((top[c] + low[c]) / 2.0 - hh as f64 / 2.0).round_ties_even() as isize;
        for (i, a) in resize(&col, 1, nh, 1, hh).into_iter().enumerate() {
            let at = y + i as isize;
            if (0..h as isize).contains(&at) {
                let o = &mut on[at as usize * w + cols[c]];
                *o = o.max(a);
            }
        }
    }
    let halo = blur(&on, w, h, 3.0);
    let mut out = p.clone();
    for (i, c) in out.as_chunks_mut::<3>().0.iter_mut().enumerate() {
        let g = halo[i] * 0.55;
        for (v, (light, dark)) in c.iter_mut().zip([(255.0, 60.0), (225.0, 30.0), (120.0, 10.0)]) {
            let lit = *v as f64 * (1.0 - g) + light * g;
            *v = (lit * (1.0 - on[i]) + dark * on[i]).clamp(0.0, 255.0) as u8;
        }
    }
    Ok(out)
}
