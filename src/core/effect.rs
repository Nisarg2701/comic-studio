//! The drawn parts of an effect: bolts, shards, icicles, curls and stars, as plain shapes. What is shaded point by point is
//! in surface.rs. The same word always gets the same shapes, so a page never changes by itself. Lengths are from the
//! middle of the word, before its tilt.

use super::*;
use std::f64::consts::{PI, TAU};

pub const EFFECTS: [&str; 24] = [
    "none",
    "fire",
    "blast",
    "lightning",
    "smoke",
    "dust",
    "wind",
    "water",
    "ice",
    "drip",
    "slime",
    "blood",
    "crack",
    "stone",
    "metal",
    "neon",
    "glow",
    "magic",
    "dark",
    "speed",
    "rings",
    "echo",
    "halftone",
    "glitch",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Behind,
    /// Joined to the letters: the same colour, inside the same outline.
    Word,
    Front,
}

/// Closed shapes of one colour. `edge` is the width of the outline around them all, 0 for none. `seen` is 1 for solid.
#[derive(Clone, Debug)]
pub struct Layer {
    pub part: Part,
    pub loops: Vec<Vec<Pt>>,
    pub color: u32,
    pub edge: f64,
    pub seen: f64,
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

/// The bent line of a bolt or a crack: every piece is broken again, less and less.
fn jag(a: Pt, b: Pt, seed: usize, wild: f64) -> Vec<Pt> {
    let mut line = vec![a, b];
    for level in 0..3 {
        let last = line[line.len() - 1];
        let broken = |(i, w): (usize, &[Pt])| {
            let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
            let off = wild * (noise(seed * 31 + level * 17 + i) * 0.16 + if (i + level).is_multiple_of(2) { 0.13 } else { -0.13 });
            [w[0], (w[0].0 + dx * 0.5 - dy * off, w[0].1 + dy * 0.5 + dx * off)]
        };
        line = line.windows(2).enumerate().flat_map(broken).chain([last]).collect();
    }
    line
}

/// A main line with branches off it, each with how thick it starts.
fn branched(a: Pt, b: Pt, seed: usize, wild: f64) -> Vec<(Vec<Pt>, f64)> {
    let main = jag(a, b, seed, wild);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let off = |(n, at): (usize, usize)| {
        let side = if (seed + n).is_multiple_of(2) { 1.0 } else { -1.0 };
        let long = 0.5 - 0.14 * n as f64 + 0.08 * noise(seed + n * 5);
        let p = main[at];
        (jag(p, (p.0 + (dx * 0.8 - dy * 0.6 * side) * long, p.1 + (dy * 0.8 + dx * 0.6 * side) * long), seed * 3 + n + 50, wild), 0.55 - 0.12 * n as f64)
    };
    let more: Vec<_> = [(0, 3), (1, 5)].into_iter().map(off).collect();
    std::iter::once((main.clone(), 1.0)).chain(more).collect()
}

/// A broken piece of something hard, and its side in shadow.
fn shard((x, y): Pt, r: f64, seed: usize) -> (Vec<Pt>, Vec<Pt>) {
    let n = 5 + seed % 3;
    let at = |j: usize| (seed as f64 + j as f64 * TAU / n as f64 + 0.3 * noise(seed * 5 + j), r * (0.85 + 0.35 * noise(seed * 3 + j)));
    let rim: Vec<Pt> = (0..n).map(at).map(|(a, r)| (x + r * a.cos(), y + r * a.sin())).collect();
    // The ridge runs near the middle; what lies below it is dark.
    let mut low: Vec<Pt> = rim.iter().copied().filter(|p| p.0 - x + (p.1 - y) * 1.4 > 0.0).collect();
    low.push((x - r * 0.12, y - r * 0.15));
    (rim, low)
}

/// A falling drop at `p`.
fn drop_at(p: Pt, r: f64) -> Vec<Pt> {
    let a = -PI / 2.0;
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

/// The shapes of a sound's effect. Some effects have none: they are only shaded.
pub fn effect(l: &Letter, d: &Design, measure: Measure) -> Vec<Layer> {
    let Some(color) = d.color("spark") else { return vec![] };
    let p = d.power as f64 / 100.0;
    let (rx, ry) = (l.rx, l.ry);
    let ink = d.color("edge").unwrap_or(0);
    // Half the height of a capital.
    let h = l.size * 0.36 * d.tall as f64 / 100.0;
    let edge = (d.width as f64 * 0.6).clamp(2.0, 8.0);
    let light = |t: f64| mix(color, 0xFFFFFF, t);
    let dark = |t: f64| mix(color, ink, t);
    let back = |loops: Vec<Vec<Pt>>, color: u32, edge: f64| Layer { part: Part::Behind, loops, color, edge, seen: 1.0 };
    let front = |loops: Vec<Vec<Pt>>, color: u32, edge: f64| Layer { part: Part::Front, loops, color, edge, seen: 1.0 };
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
    // More of them around a longer word.
    let many = |each: f64| (((rx + ry) / h * each) as usize).clamp(7, 48);
    // Shapes in two tones.
    let hard = |all: Vec<(Vec<Pt>, Vec<Pt>)>, tone: u32, low: u32| -> Vec<Layer> {
        let (whole, shade): (Vec<_>, Vec<_>) = all.into_iter().unzip();
        vec![back(whole, tone, edge * 0.8), back(shade, low, 0.0)]
    };
    // Small stars on and near the letters.
    let stars = |r: f64, from: usize| -> Vec<Vec<Pt>> {
        letters
            .iter()
            .map(|(i, m, w)| twinkle((m.x + w * 0.42 * noise(i + from), m.y - h * (0.72 + 0.4 * noise(i + from + 1))), h * r * (1.0 + 0.4 * noise(i + from + 2)) * p.sqrt()))
            .collect()
    };
    match d.effect.as_str() {
        "fire" => {
            let ember = |i: usize| {
                let r = h * 0.075 * (1.4 + noise(i + 60)) * p.sqrt();
                let (x, y) = (rx * 0.98 * noise(i), -h * (1.5 + (1.6 + 1.1 * noise(i + 70)) * p));
                let lean = r * noise(i + 80);
                vec![(x + lean, y - r * 1.9), (x + r * 0.8, y), (x - lean * 0.5, y + r * 1.3), (x - r * 0.8, y)]
            };
            let all: Vec<_> = (0..many(2.2)).map(ember).collect();
            let hot = all.iter().step_by(2).cloned().collect();
            vec![back(all, color, edge * 0.6), back(hot, 0xFFD94A, 0.0)]
        }
        "blast" => {
            let flash = |wide: f64, deep: f64| star(0.0, 0.0, rx * wide, ry * wide * 1.12, h * deep * (0.6 + 0.4 * p));
            let rubble = rays(many(1.5), 2.7).into_iter().map(|(i, _, b)| shard(b, h * 0.19 * (1.2 + 0.6 * noise(i + 5)) * p.sqrt(), i)).collect();
            let streak = rays(many(2.0), 2.4).into_iter().map(|(_, a, b)| taper(&[a, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), b], |t| h * 0.2 * (1.0 - t))).collect();
            let mut all = vec![back(streak, mix(color, 0xFFE9A0, 0.5), edge * 0.7)];
            all.extend(hard(rubble, mix(0x7A6A5C, color, 0.15), 0x3A302A));
            all.extend([
                back(vec![flash(1.12, 1.5)], color, edge),
                back(vec![flash(1.05, 1.0)], mix(color, 0xFFC21A, 0.7), 0.0),
                back(vec![flash(0.98, 0.55)], mix(color, 0xFFF6B8, 0.92), 0.0),
            ]);
            all
        }
        "lightning" => {
            let bolts: Vec<_> = rays(many(1.35), 2.4).into_iter().flat_map(|(i, a, b)| branched(a, b, i, 1.25)).collect();
            let of = |wide: f64| bolts.iter().map(|(line, w)| taper(line, |t| h * 0.5 * p.sqrt() * w * wide * (1.0 - t).powf(0.8))).collect();
            let glow = |wide: f64, seen: f64| Layer { seen, ..back(bolts.iter().map(|(line, w)| taper(line, |t| h * wide * w * (1.15 - t))).collect(), color, 0.0) };
            vec![glow(1.5, 0.16), glow(0.9, 0.24), back(of(1.0), color, edge), back(of(0.42), light(0.9), 0.0)]
        }
        "crack" => {
            let gaps: Vec<_> = rays(many(1.1), 2.1).into_iter().flat_map(|(i, a, b)| branched(a, b, i + 7, 0.8)).collect();
            // A pale rim, or a dark crack is lost on a night sky.
            let of = |rim: f64, off: f64| -> Vec<Vec<Pt>> {
                gaps.iter().map(|(line, w)| taper(&line.iter().map(|p| (p.0 + off, p.1 + off)).collect::<Vec<_>>(), |t| h * (0.27 * w * (1.0 - t) + rim))).collect()
            };
            let chips = rays(many(1.3), 1.8).into_iter().map(|(i, _, b)| shard((b.0 * 1.04, b.1 * 1.04), h * 0.17 * (1.2 + 0.7 * noise(i + 5)) * p.sqrt(), i)).collect();
            let mut all = vec![back(of(0.08, 0.0), color, 0.0), back(of(0.0, h * 0.03), light(0.5), 0.0), back(of(0.0, 0.0), ink, 0.0)];
            all.extend(hard(chips, color, dark(0.5)));
            all
        }
        "stone" => {
            let rubble = |i: usize| {
                let r = h * 0.21 * (1.15 + 0.6 * noise(i + 5)) * p.sqrt();
                shard((rx * 1.12 * noise(i * 3 + 2), ry * 0.95 + h * (0.35 + 0.35 * noise(i + 41)) * p.sqrt()), r, i)
            };
            hard((0..many(1.8)).map(rubble).collect(), light(0.2), dark(0.45))
        }
        "drip" => {
            let run = |(i, m, w): &(usize, &Mark, f64)| {
                let one = |(j, side): (usize, f64)| {
                    let seed = i * 2 + j;
                    let (x, y) = (m.x + w * side, m.y + h * 0.55);
                    let (r, long) = (w * 0.075, h * (0.75 + (0.9 + 0.8 * noise(seed)) * p));
                    let path: Vec<Pt> = (0..=10).map(|n| (x, y + long * n as f64 / 10.0)).collect();
                    let mut all = vec![taper(&path, |t| r * (1.5 + 2.4 * (1.0 - t).powi(5))), ellipse(x, y + long, r * 1.2, r * 1.6)];
                    // Some have let go of a drop.
                    if noise(seed + 30) > 0.0 {
                        all.push(drop_at((x, y + long + r * 6.5), r * 0.95));
                    }
                    all
                };
                [(0, -0.26), (1, 0.24)].map(one).concat()
            };
            vec![Layer { part: Part::Word, ..back(letters.iter().flat_map(run).collect(), color, 0.0) }]
        }
        "ice" => {
            let spikes = rays(many(1.5), 1.5).into_iter().map(|(i, a, b)| {
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let k = h * 0.2 * (1.0 + 0.4 * noise(i + 3)) / dx.hypot(dy).max(1e-9);
                let mid = (a.0 + dx * 0.55, a.1 + dy * 0.55);
                (vec![a, (mid.0 - dy * k, mid.1 + dx * k), b, (mid.0 + dy * k, mid.1 - dx * k)], vec![a, (mid.0 - dy * k, mid.1 + dx * k), b])
            });
            let hang = letters.iter().flat_map(|(i, m, w)| {
                (0..4).map(move |j| {
                    let (x, y, r) = (m.x + (j as f64 - 1.5) * w * 0.24, m.y + h * 0.75, w * 0.125);
                    let long = h * (0.45 + (0.8 + 0.65 * noise(i * 4 + j)) * p);
                    let tip = (x + r * 0.2, y + long);
                    (
                        vec![(x - r, y), (x + r, y), (x + r * 0.55, y + long * 0.45), tip, (x - r * 0.6, y + long * 0.4)],
                        vec![(x + r * 0.15, y), (x + r, y), (x + r * 0.55, y + long * 0.45), tip],
                    )
                })
            });
            let (spikes, hang): (Vec<_>, Vec<_>) = (spikes.collect(), hang.collect());
            let mut all = hard(spikes, light(0.35), dark(0.12));
            all.extend(hard(hang, light(0.75), color));
            all.push(front(stars(0.34, 8), 0xFFFFFF, edge * 0.6));
            all
        }
        "metal" => vec![front(stars(0.42, 8), 0xFFFFFF, edge * 0.5)],
        "glow" => {
            let mote = |i: usize| {
                let a = i as f64 * 2.4;
                let far = 1.0 + (0.35 + 0.35 * noise(i)) * p;
                let r = h * 0.055 * (1.3 + noise(i + 9));
                ellipse((rx + h * 0.4) * far * a.cos(), (ry + h * 0.4) * far * a.sin(), r, r)
            };
            vec![back((0..many(2.0)).map(mote).collect(), light(0.75), 0.0), front(stars(0.26, 8), 0xFFFFFF, 0.0)]
        }
        "magic" => {
            // Two ribbons that wind around the word, thin at both ends.
            let ribbon = |turn: f64, wide: f64| {
                let at = |i: usize| {
                    let t = i as f64 / 70.0;
                    let (a, far) = (turn + t * PI * 1.75, 0.95 + 0.42 * t * p);
                    ((rx + h * 0.35) * far * a.cos(), (ry + h * 0.35) * far * a.sin() - h * 0.12 * (a * 3.0).sin())
                };
                taper(&(0..=70).map(at).collect::<Vec<_>>(), |t| h * wide * (t * PI).sin().powf(0.8) * (1.0 - 0.45 * t))
            };
            let both = |wide: f64| vec![ribbon(0.4, wide), ribbon(0.4 + PI, wide)];
            let dust = |i: usize| {
                let (a, far) = (i as f64 * 2.4 + 0.5, 1.05 + (0.3 + 0.35 * noise(i)) * p);
                let at = ((rx + h * 0.3) * far * a.cos(), (ry + h * 0.3) * far * a.sin());
                twinkle(at, h * 0.2 * (1.2 + 0.8 * noise(i + 20)) * p.sqrt())
            };
            vec![
                back(both(0.5), color, edge * 0.7),
                back(both(0.2), light(0.7), 0.0),
                back((0..many(2.0)).map(dust).collect(), light(0.85), edge * 0.45),
                front(stars(0.38, 8), 0xFFFFFF, edge * 0.5),
            ]
        }
        "wind" => {
            let line = |i: usize| {
                // Most run above and below the word, where they can be seen.
                let y = [-1.5, -0.98, -0.3, 0.45, 1.05, 1.5][i] * ry;
                let r = h * [0.55, 0.36, 0.3, 0.34, 0.42, 0.5][i] * (0.7 + 0.3 * p);
                let from = -rx * (1.0 + 0.12 * noise(i)) - h * 1.0 * p;
                let to = rx * [0.35, 0.85, 1.0, 1.02, 0.7, 0.1][i] + h * [0.0, 0.5, 1.5, 0.75, 0.6, 0.0][i] * p;
                gust((from, y), to - from, r)
            };
            let of = |wide: f64| (0..6).map(line).map(|l| taper(&l, |t| h * wide * (0.25 + (t * PI).sin()).min(1.0) * (1.0 - t * 0.35))).collect();
            vec![back(of(0.2), color, edge * 0.8), back(of(0.07), light(0.75), 0.0)]
        }
        "dust" => {
            let grain = |i: usize| {
                let r = h * 0.05 * (1.4 + noise(i + 9));
                ellipse((rx + h * 1.1 * p) * noise(i * 2), ry * 0.6 - h * (0.7 + 1.1 * noise(i + 33)) * p, r, r)
            };
            vec![back((0..many(3.0)).map(grain).collect(), color, edge * 0.4)]
        }
        "rings" => {
            let arc = |(i, side, thick): (usize, f64, f64)| {
                let out = h * (0.45 + i as f64 * 0.55 * p + if thick < 0.1 { 0.2 * p } else { 0.0 });
                let far = 42.0 - i as f64 * 3.0;
                let path: Vec<Pt> =
                    (-12..=12).map(|j| (j as f64 / 12.0 * far).to_radians()).map(|a| (side * (rx + out) * a.cos().powf(0.35), (ry * 1.1 + out) * a.sin())).collect();
                taper(&path, |t| h * thick * (t * PI).sin().max(0.08))
            };
            let of = |thick: f64| (0..4).flat_map(|i| [(i, -1.0, thick), (i, 1.0, thick)]).map(arc).collect();
            // Short strokes off the top and foot, as on a struck bell.
            let ticks = rays(many(1.6), 1.2).into_iter().filter(|(.., b)| b.0.abs() < rx * 0.85).map(|(_, a, b)| {
                let at = |t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                taper(&[at(0.72), at(0.86), at(1.0)], |t| h * 0.13 * (1.0 - 0.7 * t))
            });
            vec![back(ticks.collect(), color, edge * 0.5), back(of(0.19), color, edge * 0.7), back(of(0.07), light(0.4), edge * 0.35)]
        }
        _ => vec![],
    }
}
