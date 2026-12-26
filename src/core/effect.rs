//! Effects around a designed sound: fire, lightning, water and others, as plain shapes. The same word always gets
//! the same shapes, so a page never changes by itself. Lengths are from the middle of the word, before its tilt.

use super::*;
use std::f64::consts::{PI, TAU};

pub const EFFECTS: [&str; 11] = ["none", "fire", "lightning", "crack", "smoke", "water", "drip", "ice", "speed", "rings", "glow"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Behind,
    /// Joined to the letters: the same colour, inside the same outline.
    Word,
    Front,
}

/// Closed shapes of one colour. `edge` is the width of the outline around them all, 0 for none.
#[derive(Clone, Debug)]
pub struct Layer {
    pub part: Part,
    pub loops: Vec<Vec<Pt>>,
    pub color: u32,
    pub edge: f64,
}

/// A shape along `path`, as wide at each point as `width` says for 0 at its start to 1 at its end.
fn taper(path: &[Pt], width: impl Fn(f64) -> f64) -> Vec<Pt> {
    let last = path.len() - 1;
    let side = |i: usize, way: f64| {
        let (a, b) = (path[i.saturating_sub(1)], path[(i + 1).min(last)]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let k = way * width(i as f64 / last as f64) / 2.0 / dx.hypot(dy).max(1e-9);
        (path[i].0 - dy * k, path[i].1 + dx * k)
    };
    (0..=last).map(|i| side(i, 1.0)).chain((0..=last).rev().map(|i| side(i, -1.0))).collect()
}

/// The bent line of a bolt or a crack.
fn jag(a: Pt, b: Pt, seed: usize) -> Vec<Pt> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let at = |i: usize| {
        let t = i as f64 / 6.0;
        let off = if i == 0 || i == 6 { 0.0 } else { (if i.is_multiple_of(2) { 0.1 } else { -0.1 }) * (1.0 + 0.6 * noise(seed * 7 + i)) };
        (a.0 + dx * t - dy * off, a.1 + dy * t + dx * off)
    };
    (0..=6).map(at).collect()
}

/// A tongue of fire, `h` high on a base `w` wide.
fn tongue(x: f64, y: f64, w: f64, h: f64, seed: usize) -> Vec<Pt> {
    let sway = w * 0.5 * noise(seed + 90);
    let path: Vec<Pt> = (0..=12).map(|i| i as f64 / 12.0).map(|t| (x + sway * t * t + w * 0.16 * (t * PI * 2.0 + seed as f64).sin() * t, y - h * t)).collect();
    taper(&path, |t| w * (1.0 - t).powf(0.75) * (1.0 + 0.35 * (t * PI).sin()))
}

/// A drop at `p` whose point looks back to the middle.
fn drop_at(p: Pt, r: f64) -> Vec<Pt> {
    let a = p.1.atan2(p.0) + PI;
    let on = |i: i32| {
        let t = (i as f64 * 12.0).to_radians();
        let far = r * (1.0 + 1.3 * t.cos().max(0.0).powi(5));
        (p.0 + far * (a + t).cos(), p.1 + far * (a + t).sin())
    };
    (0..30).map(on).collect()
}

fn twinkle((x, y): Pt, r: f64) -> Vec<Pt> {
    (0..8).map(|i| (i as f64 * PI / 4.0, if i % 2 == 0 { r } else { r * 0.22 })).map(|(a, r)| (x + r * a.cos(), y + r * a.sin())).collect()
}

/// `a` mixed with `t` of `b`.
pub fn mix(a: u32, b: u32, t: f64) -> u32 {
    [16, 8, 0].iter().fold(0, |c, s| c << 8 | ((a >> s & 255) as f64 * (1.0 - t) + (b >> s & 255) as f64 * t).round() as u32)
}

/// The shapes of a sound's effect. `glow` has none: it is drawn from the letters themselves.
pub fn effect(l: &Letter, d: &Design, measure: Measure) -> Vec<Layer> {
    let Some(color) = d.color("spark") else { return vec![] };
    let p = d.power as f64 / 100.0;
    let (rx, ry) = (l.rx, l.ry);
    // Half the height of a capital.
    let h = l.size * 0.36 * d.tall as f64 / 100.0;
    let edge = (d.width as f64 * 0.6).clamp(2.0, 8.0);
    let light = |t: f64| mix(color, 0xFFFFFF, t);
    let back = |loops: Vec<Vec<Pt>>, color: u32, edge: f64| Layer { part: Part::Behind, loops, color, edge };
    let letters: Vec<(usize, &Mark, f64)> =
        l.marks.iter().enumerate().filter(|(_, m)| m.ch.chars().any(char::is_alphanumeric)).map(|(i, m)| (i, m, measure(&m.ch, d.face()) * m.size)).collect();
    // `n` rays from inside the word to `far` outside it.
    let rays = |n: usize, far: f64| -> Vec<(usize, Pt, Pt)> {
        let from = along(&ellipse(0.0, 0.0, rx * 0.8, ry * 0.55), n);
        let one = |(i, a): (usize, Pt)| {
            let (nx, ny) = (a.0 / rx / rx, a.1 / ry / ry);
            let long = nx.hypot(ny).max(1e-9);
            let far = ry * 0.5 + h * far * p * (1.0 + 0.35 * noise(i + 11));
            (i, a, (a.0 + (nx / long + 0.25 * noise(i + 31)) * far, a.1 + ny / long * far))
        };
        from.into_iter().enumerate().map(one).collect()
    };
    match d.effect.as_str() {
        "fire" => {
            let flames = |wide: f64, tall: f64| -> Vec<Vec<Pt>> {
                let of = |(i, m, w): &(usize, &Mark, f64)| {
                    let (i, x, y, w) = (*i, m.x, m.y, *w);
                    let one = move |j: usize| {
                        let seed = i * 3 + j;
                        let up = h * (1.7 + (1.75 + 0.85 * noise(seed)) * p * tall);
                        tongue(x + (j as f64 - 1.0) * w * 0.34, y + h * 0.75, w * 0.95 * wide, up, seed)
                    };
                    (0..3).map(one).collect::<Vec<_>>()
                };
                letters.iter().flat_map(of).collect()
            };
            let ember = |i: usize| {
                let r = h * 0.09 * (1.4 + noise(i + 60)) * p.sqrt();
                let (x, y) = (rx * 0.95 * noise(i), -h * (1.7 + (1.9 + noise(i + 70)) * p));
                vec![(x, y - r * 1.6), (x + r, y), (x, y + r * 1.6), (x - r, y)]
            };
            vec![
                back((0..9).map(ember).chain(flames(1.0, 1.0)).collect(), color, edge),
                back(flames(0.72, 0.62), mix(color, 0xFFC21A, 0.6), 0.0),
                back(flames(0.45, 0.28), mix(color, 0xFFF07A, 0.85), 0.0),
            ]
        }
        "lightning" => {
            let bolts = |wide: f64| -> Vec<Vec<Pt>> {
                let of = |(i, a, b): (usize, Pt, Pt)| {
                    let line = jag(a, b, i);
                    let w = h * 0.62 * wide * p.sqrt();
                    let fork = (line[3].0 + (b.0 - a.0) * 0.3 - (b.1 - a.1) * 0.3, line[3].1 + (b.1 - a.1) * 0.3 + (b.0 - a.0) * 0.3);
                    let main = taper(&line, |t| w * (1.0 - t));
                    if i % 2 == 0 { vec![main, taper(&jag(line[3], fork, i + 50), |t| w * 0.5 * (1.0 - t))] } else { vec![main] }
                };
                rays(9, 2.2).into_iter().flat_map(of).collect()
            };
            vec![back(bolts(1.0), color, edge), back(bolts(0.4), light(0.85), 0.0)]
        }
        "crack" => {
            // A pale rim, or a dark crack is lost on a night sky.
            let lines = |rim: f64| rays(11, 2.0).into_iter().map(|(i, a, b)| taper(&jag(a, b, i), |t| h * (0.24 * (1.0 - t) + rim))).collect::<Vec<_>>();
            let shard = |(i, _, b): (usize, Pt, Pt)| {
                let r = h * 0.2 * (1.3 + noise(i + 5)) * p.sqrt();
                let at = |j: usize| (j as f64 * TAU / 3.0 + i as f64, r * (1.0 + 0.5 * noise(i * 3 + j)));
                (0..3).map(at).map(|(a, r)| (b.0 * 1.04 + r * a.cos(), b.1 * 1.04 + r * a.sin())).collect()
            };
            vec![back(lines(0.09), color, 0.0), back(lines(0.0), d.color("edge").unwrap_or(0), 0.0), back(rays(8, 1.7).into_iter().map(shard).collect(), color, edge)]
        }
        "smoke" => {
            let puffs = |small: f64, up: f64| -> Vec<Vec<Pt>> {
                let n = ((rx + ry) * 2.4 / h).clamp(8.0, 26.0) as usize;
                let on = along(&ellipse(0.0, 0.0, rx * 0.96, ry * 0.85), n);
                let r = |i: usize| h * (0.75 + 0.25 * noise(i)) * (0.55 + 0.45 * p);
                on.into_iter().enumerate().map(|(i, c)| ellipse(c.0 - r(i) * up, c.1 - r(i) * up, r(i) * small, r(i) * small)).collect()
            };
            vec![back(puffs(1.0, 0.0), color, edge), back(puffs(0.66, 0.2), light(0.45), 0.0)]
        }
        "water" => {
            let arms = |wide: f64| rays(15, 1.5).into_iter().map(move |(_, a, b)| taper(&[a, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), b], |t| h * wide * (0.3 + (1.0 - t).powi(2))));
            let tips = |r: f64| rays(15, 1.5).into_iter().map(move |(i, _, b)| ellipse(b.0, b.1, h * r * (1.0 + 0.25 * noise(i)), h * r * (1.0 + 0.25 * noise(i))));
            let drops =
                |from: usize, s: f64| rays(15, 2.3).into_iter().filter(move |(i, ..)| i % 2 == from).map(move |(i, _, b)| drop_at(b, h * 0.17 * s * (1.3 + noise(i)) * p.sqrt()));
            let pool = ellipse(0.0, 0.0, rx * 0.98, ry * 0.8);
            vec![
                back(arms(0.9).chain(tips(0.24)).chain(drops(0, 1.0)).chain(drops(1, 0.7)).chain([pool]).collect(), color, edge),
                back(arms(0.4).chain(tips(0.11)).chain(drops(0, 0.45)).chain([ellipse(0.0, 0.0, rx * 0.88, ry * 0.62)]).collect(), light(0.55), 0.0),
            ]
        }
        "drip" => {
            let run = |(i, m, w): &(usize, &Mark, f64)| {
                let one = |(j, side): (usize, f64)| {
                    let seed = i * 2 + j;
                    let (x, y) = (m.x + w * side, m.y + h * 0.55);
                    let (r, long) = (w * 0.085, h * (0.75 + (0.9 + 0.8 * noise(seed)) * p));
                    [taper(&[(x, y), (x, y + long * 0.5), (x, y + long)], |t| r * (2.2 - 0.9 * t)), ellipse(x, y + long, r * 1.15, r * 1.5)]
                };
                [(0, -0.26), (1, 0.24)].map(one).concat()
            };
            vec![Layer { part: Part::Word, loops: letters.iter().flat_map(run).collect(), color, edge: 0.0 }]
        }
        "ice" => {
            let hang = |wide: f64, long: f64| -> Vec<Vec<Pt>> {
                let of = |(i, m, w): &(usize, &Mark, f64)| {
                    let one = |j: usize| {
                        let (x, y, r) = (m.x + (j as f64 - 1.0) * w * 0.3, m.y + h * 0.8, w * 0.15 * wide);
                        vec![(x - r, y), (x + r, y), (x, y + h * (0.4 + (0.8 + 0.6 * noise(i * 3 + j)) * p) * long)]
                    };
                    (0..3).map(one).collect::<Vec<_>>()
                };
                letters.iter().flat_map(of).collect()
            };
            let stars = letters.iter().map(|(i, m, w)| twinkle((m.x + w * 0.3 * noise(i + 8), m.y - h * (0.75 + 0.3 * noise(i + 9))), h * 0.34 * p.sqrt())).collect();
            vec![back(hang(1.0, 1.0), color, edge), back(hang(0.4, 0.75), 0xFFFFFF, 0.0), Layer { part: Part::Front, loops: stars, color: 0xFFFFFF, edge: edge * 0.6 }]
        }
        "speed" => {
            let line = |i: usize| {
                let y = ry * (i as f64 / 4.0 - 1.0) * 0.8;
                let to = -rx * (1.12 + (0.45 + 0.3 * noise(i)) * p);
                taper(&[(rx * 0.3, y), ((rx * 0.3 + to) / 2.0, y), (to, y)], |t| h * 0.34 * (t * PI).sin())
            };
            vec![back((0..9).map(line).collect(), color, 0.0)]
        }
        "rings" => {
            let arc = |(i, side): (usize, f64)| {
                let out = h * (0.45 + i as f64 * 0.62 * p);
                let path: Vec<Pt> = (-6..=6).map(|j| (j as f64 * 7.0).to_radians()).map(|a| (side * (rx + out) * a.cos().powf(0.35), (ry * 1.1 + out) * a.sin())).collect();
                taper(&path, |t| h * 0.17 * (t * PI).sin().max(0.08))
            };
            vec![back((0..3).flat_map(|i| [(i, -1.0), (i, 1.0)]).map(arc).collect(), color, edge * 0.7)]
        }
        _ => vec![],
    }
}
