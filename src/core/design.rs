//! Designs: how a sound or a balloon looks beyond the usual look, and how to make one that suits its scene.

use super::*;
use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;

/// The look of a sound or a balloon, kept in a script and used by any of its lines, or in the studio for every script. An empty colour is the
/// usual one. `fill` is the paper of a balloon, and behind a sound a burst that is there only when it has a colour.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Design {
    pub id: String,
    pub name: String,
    /// `sound` or `balloon`.
    pub kind: String,
    pub shape: String,
    pub font: String,
    pub letters: String,
    pub edge: String,
    pub fill: String,
    pub shadow: String,
    /// The colour at the foot of a sound's letters; `letters` is then at their top.
    pub fade: String,
    /// One of `EFFECTS`, or empty for none, and its colour and strength.
    pub effect: String,
    pub spark: String,
    pub power: i64,
    pub size: i64,
    pub width: i64,
    pub force: i64,
    pub angle: i64,
    pub gap: i64,
    pub tall: i64,
    pub grow: i64,
    pub depth: i64,
}

pub const SOUND_SHAPES: [&str; 4] = ["straight", "arc", "wave", "shake"];
pub const BALLOON_SHAPES: [&str; 7] = ["round", "cloud", "burst", "shaky", "whisper", "box", "electric"];
pub const FONTS: [&str; 15] = ["heavy", "wide", "narrow", "comic", "hand", "thin", "jagged", "chunky", "round", "brush", "scratchy", "stencil", "digital", "ancient", "bangers"];
/// Name, what the window calls it, least, most, and whether balloons have it too.
pub const NUMBERS: [(&str, &str, i64, i64, bool); 9] = [
    ("size", "Size", 40, 300, true),
    ("width", "Outline", 0, 30, true),
    ("force", "Strength of the shape", -100, 100, true),
    ("angle", "Tilt", -60, 60, false),
    ("gap", "Space between letters", -20, 80, false),
    ("tall", "Height of letters", 50, 250, false),
    ("grow", "Grow from first to last", -100, 100, false),
    ("depth", "Depth of the shadow", 0, 60, false),
    ("power", "Strength of the effect", 10, 200, false),
];

impl Design {
    pub fn new(id: &str, kind: &str, name: &str) -> Design {
        let sound = kind == "sound";
        let (shape, font, width, angle) = if sound { ("straight", "heavy", 7, -4) } else { ("round", "comic", 5, 0) };
        Design { id: id.into(), name: name.into(), kind: kind.into(), shape: shape.into(), font: font.into(), size: 100, width, force: 50, angle, tall: 100, ..Design::default() }
    }

    pub fn is_sound(&self) -> bool {
        self.kind == "sound"
    }
    pub fn shapes(&self) -> &'static [&'static str] {
        if self.is_sound() { &SOUND_SHAPES } else { &BALLOON_SHAPES }
    }
    /// True when this design can be put on `l`.
    pub fn suits(&self, l: &Line) -> bool {
        if self.is_sound() { l.is_sound() } else { l.is_speech() }
    }

    pub fn number(&mut self, name: &str) -> Option<&mut i64> {
        Some(match name {
            "size" => &mut self.size,
            "width" => &mut self.width,
            "force" => &mut self.force,
            "angle" => &mut self.angle,
            "gap" => &mut self.gap,
            "tall" => &mut self.tall,
            "grow" => &mut self.grow,
            "depth" => &mut self.depth,
            "power" => &mut self.power,
            _ => return None,
        })
    }

    /// Changes one field by name. The window and the command line both come through here.
    pub fn set(&mut self, name: &str, v: &str) -> Res<()> {
        if let Some((_, _, lo, hi, _)) = NUMBERS.iter().find(|n| n.0 == name) {
            let Some(n) = v.parse().ok().filter(|n| lo <= n && n <= hi) else { return refuse(format!("{name} must be a whole number from {lo} to {hi}")) };
            if let Some(x) = self.number(name) {
                *x = n;
            }
            return Ok(());
        }
        let known: &[&str] = match name {
            "shape" => self.shapes(),
            "font" => &FONTS,
            "effect" if self.is_sound() => &EFFECTS,
            _ => &[],
        };
        if !known.is_empty() && !known.contains(&v) {
            return refuse(format!("{name} must be one of {}", known.join(", ")));
        }
        if known.is_empty() && name != "name" && !v.is_empty() && hex_color(v).is_none() {
            return refuse(format!("{name} must be a colour like #ffcc00, or empty"));
        }
        if name == "effect" {
            if self.power == 0 {
                self.power = 100;
            }
            self.effect = if v == "none" { String::new() } else { v.into() };
            return Ok(());
        }
        let to = match name {
            "name" => &mut self.name,
            "shape" => &mut self.shape,
            "font" => &mut self.font,
            "letters" => &mut self.letters,
            "edge" => &mut self.edge,
            "fill" => &mut self.fill,
            "shadow" => &mut self.shadow,
            "fade" => &mut self.fade,
            "spark" => &mut self.spark,
            _ => return no_such(format!("part of a design called {name}")),
        };
        *to = v.into();
        Ok(())
    }

    /// The same with every number in its range, whatever a file said.
    pub fn tidy(&self) -> Design {
        let mut d = self.clone();
        for (name, _, lo, hi, _) in NUMBERS {
            if let Some(n) = d.number(name) {
                *n = (*n).clamp(lo, hi);
            }
        }
        d
    }

    /// The colour of `letters`, `edge`, `fill` or `shadow`, or `None` when that part is not drawn.
    pub fn color(&self, part: &str) -> Option<u32> {
        let (said, usual) = match (part, self.is_sound()) {
            ("letters", true) => (&self.letters, Some(0xF4C65A)),
            ("letters", false) => (&self.letters, Some(0x111111)),
            ("edge", true) => (&self.edge, Some(0x1D1205)),
            ("edge", false) => (&self.edge, Some(0)),
            ("fill", false) => (&self.fill, Some(0xFFFFFF)),
            ("fill", true) => (&self.fill, None),
            ("fade", _) => (&self.fade, None),
            ("spark", _) => (
                &self.spark,
                Some(match self.effect.as_str() {
                    "fire" => 0xF23A0C,
                    "lightning" => 0xFFE23A,
                    "crack" => 0xCFC6B4,
                    "smoke" => 0xB4AFA7,
                    "water" => 0x2F8FE0,
                    "ice" => 0x8FD3F5,
                    "glow" => 0xFFD86B,
                    "blast" => 0xFF6A1A,
                    "dust" => 0xC9A878,
                    "wind" => 0xBFE6EE,
                    "slime" => 0x7ED321,
                    "blood" => 0xB5121B,
                    "stone" => 0x8C877E,
                    "metal" => 0x9FB4C8,
                    "neon" => 0xFF3FA4,
                    "glitch" => 0x19E3FF,
                    "magic" => 0xA45CFF,
                    "dark" => 0x7A2BE2,
                    "halftone" => 0xE8478B,
                    "" => return None,
                    _ => return self.color("letters"),
                }),
            ),
            _ => (&self.shadow, None),
        };
        hex_color(said).or(usual)
    }

    pub fn face(&self) -> Face {
        match self.font.as_str() {
            "wide" => Face::Wide,
            "narrow" => Face::Caption,
            "comic" => Face::Talk,
            "hand" => Face::Hand,
            "thin" => Face::Thin,
            "jagged" => Face::Jagged,
            "chunky" => Face::Chunky,
            "round" => Face::Round,
            "brush" => Face::Brush,
            "scratchy" => Face::Scratchy,
            "stencil" => Face::Stencil,
            "digital" => Face::Digital,
            "ancient" => Face::Ancient,
            "bangers" => Face::Bangers,
            _ if self.is_sound() => Face::Sound,
            "heavy" => Face::Sound,
            _ => Face::Talk,
        }
    }

    pub fn show(&self) -> String {
        let or = |c: &str| if c.is_empty() { "usual".to_string() } else { c.into() };
        let extra = |c: &str| if c.is_empty() && self.is_sound() { "none".to_string() } else { or(c) };
        let mut out = format!(
            "design [{}] {}: {}, shape {}, font {}, letters {}, edge {}, fill {}",
            self.id,
            self.name,
            self.kind,
            self.shape,
            self.font,
            or(&self.letters),
            or(&self.edge),
            extra(&self.fill)
        );
        if self.is_sound() {
            out += &format!(", shadow {}, fade {}", extra(&self.shadow), extra(&self.fade));
            out += &if self.effect.is_empty() { ", effect none".into() } else { format!(", effect {}, spark {}", self.effect, or(&self.spark)) };
        }
        let mut d = self.clone();
        for (name, _, _, _, both) in NUMBERS {
            if let Some(n) = d.number(name).filter(|_| (both || self.is_sound()) && (name != "power" || !self.effect.is_empty())) {
                out += &format!(", {name} {n}");
            }
        }
        out
    }
}

/// One letter of a designed sound, with the signs that belong to it: its middle from the middle of the word, its size, and how far it is turned.
#[derive(Clone, Debug)]
pub struct Mark {
    pub ch: String,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub turn: f64,
}

/// A number from -1 to 1 that is always the same for the same `i`.
pub fn noise(i: usize) -> f64 {
    let x = ((i as f64 + 1.0) * 12.9898).sin() * 43758.5453;
    (x - x.floor()) * 2.0 - 1.0
}

/// Strings the letters of a sound along the design's shape. Also gives half the width and height of the whole.
pub fn strung(text: &str, d: &Design, size: f64, measure: Measure) -> (Vec<Mark>, f64, f64) {
    let force = d.force as f64 / 100.0;
    let last = (text.graphemes(true).count().max(2) - 1) as f64;
    let gap = d.gap as f64 / 100.0 * size;
    let mut at = 0.0;
    let mut out: Vec<Mark> = vec![];
    let mut half = vec![];
    for (i, ch) in text.graphemes(true).enumerate() {
        let mut s = size * (1.0 + d.grow as f64 / 100.0 * 0.6 * (2.0 * i as f64 / last - 1.0));
        if d.shape == "shake" {
            s *= 1.0 + force * 0.2 * noise(i + 40);
        }
        let w = measure(ch, d.face()) * s;
        out.push(Mark { ch: ch.into(), x: at + w / 2.0, y: 0.0, size: s, turn: 0.0 });
        half.push(w / 2.0);
        at += w + gap;
    }
    let whole = (at - gap).max(1.0);
    let lean = (d.angle as f64).to_radians();
    let (mut rx, mut ry) = (0.0f64, 0.0f64);
    for (i, (m, w)) in out.iter_mut().zip(half).enumerate() {
        m.x -= whole / 2.0;
        let u = m.x / whole * 2.0;
        match d.shape.as_str() {
            "arc" => {
                let rise = force * whole * 0.3;
                m.y = rise * (u * u - 0.5);
                m.turn = (4.0 * rise * u / whole).atan();
            }
            "wave" => {
                let (rise, turns) = (force * size * 0.4, 4.0);
                m.y = rise * (u * turns).sin();
                m.turn = (rise * turns * 2.0 / whole * (u * turns).cos()).atan();
            }
            "shake" => {
                m.y = force * size * 0.22 * noise(i);
                m.turn = force * 0.35 * noise(i + 20);
            }
            _ => {}
        }
        let h = m.size * 0.4 * d.tall as f64 / 100.0;
        for (a, b) in [(-w, -h), (w, -h), (w, h), (-w, h)] {
            let (s, c) = m.turn.sin_cos();
            let (x, y) = (m.x + a * c - b * s, m.y + a * s + b * c);
            let (s, c) = lean.sin_cos();
            rx = rx.max((x * c - y * s).abs());
            ry = ry.max((x * s + y * c).abs());
        }
    }
    (out, rx + d.width as f64, ry + d.width as f64)
}

/// Points at even steps along a closed line.
pub fn along(l: &[Pt], n: usize) -> Vec<Pt> {
    let ends = || l.iter().zip(l.iter().cycle().skip(1));
    let long = |(a, b): (&Pt, &Pt)| (b.0 - a.0).hypot(b.1 - a.1);
    let step = ends().map(long).sum::<f64>() / n as f64;
    let (mut out, mut gone) = (vec![], 0.0);
    for (a, b) in ends() {
        let len = long((a, b));
        while out.len() < n && out.len() as f64 * step <= gone + len {
            let t = if len > 0.0 { (out.len() as f64 * step - gone) / len } else { 0.0 };
            out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
        gone += len;
    }
    out
}

/// A star with points of uneven length, `deep` at most, around an ellipse.
pub fn star(x: f64, y: f64, rx: f64, ry: f64, deep: f64) -> Vec<Pt> {
    let n = ((rx + ry) * 3.2 / (deep * 0.9 + ry * 0.25).max(12.0)).clamp(9.0, 40.0) as usize;
    let mut out = along(&ellipse(x, y, rx, ry), n * 2);
    for (i, p) in out.iter_mut().enumerate().skip(1).step_by(2) {
        let (nx, ny) = ((p.0 - x) / rx / rx, (p.1 - y) / ry / ry);
        let k = deep * (0.75 + 0.25 * noise(i)) / nx.hypot(ny).max(1e-9);
        *p = (p.0 + nx * k, p.1 + ny * k);
    }
    out
}

impl Letter {
    /// The outline of a designed balloon: closed lines that together cover it.
    pub fn rim(&self, d: &Design) -> Vec<Vec<Pt>> {
        let (x, y, rx, ry) = (self.x, self.y, self.rx, self.ry);
        let force = d.force.abs() as f64 / 100.0;
        let round = ellipse(x, y, rx, ry);
        match d.shape.as_str() {
            "cloud" => {
                let r = (ry * (0.18 + 0.2 * force)).max(12.0);
                let n = ((rx + ry) * 3.2 / (r * 1.5)).clamp(7.0, 40.0) as usize;
                let bumps = along(&round, n).into_iter().enumerate().map(|(i, p)| {
                    let r = r * (1.0 + 0.2 * noise(i));
                    ellipse(p.0, p.1, r, r)
                });
                std::iter::once(round.clone()).chain(bumps).collect()
            }
            "burst" => vec![star(x, y, rx * 1.04, ry * 1.04, ry * (0.2 + 0.7 * force))],
            // Even teeth, each steep on one side, like a crackling radio.
            "electric" => {
                let n = ((rx + ry) * 3.2 / (ry * 0.4).max(16.0)).clamp(12.0, 40.0) as usize;
                let out = 1.0 + 0.1 + 0.25 * force;
                let on = along(&round, n * 4);
                let tooth = |i: usize| [(on[i * 4], 1.0), (on[i * 4 + 3], out)];
                vec![(0..n).flat_map(tooth).map(|(p, k)| (x + (p.0 - x) * (1.0 + (k - 1.0) * ry / rx), y + (p.1 - y) * k)).collect()]
            }
            "shaky" => {
                let at = |i: i32| {
                    let a = (i as f64 * 2.0).to_radians();
                    let r = ry * 0.09 * force * ((13.0 * a).sin() + 0.7 * (22.0 * a + 1.0).sin());
                    (x + (rx + r) * a.cos(), y + (ry + r) * a.sin())
                };
                vec![(0..180).map(at).collect()]
            }
            "box" => {
                let bend = |v: f64| v.signum() * v.abs().powf(0.3);
                vec![round.iter().map(|p| (x + rx * bend((p.0 - x) / rx), y + ry * bend((p.1 - y) / ry))).collect()]
            }
            _ => vec![round],
        }
    }
}

// ---- a design made for its scene ----

/// The colours of a finished panel: `back` right behind the lettering, `accent` the strongest one near it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene {
    pub back: u32,
    pub accent: Option<u32>,
}

fn rgb(c: u32) -> [f64; 3] {
    [16, 8, 0].map(|s| (c >> s & 255) as f64 / 255.0)
}

/// Hue in degrees, saturation and lightness.
pub fn hsl(c: u32) -> (f64, f64, f64) {
    let [r, g, b] = rgb(c);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let (d, l) = (hi - lo, (hi + lo) / 2.0);
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let h = if hi == r {
        (g - b) / d
    } else if hi == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    ((h * 60.0).rem_euclid(360.0), d / (1.0 - (2.0 * l - 1.0).abs()), l)
}

pub fn from_hsl(h: f64, s: f64, l: f64) -> u32 {
    let part = |n: f64| {
        let k = (n + h.rem_euclid(360.0) / 30.0) % 12.0;
        ((l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u32
    };
    part(0.0) << 16 | part(8.0) << 8 | part(4.0)
}

/// How far apart two colours are in light, from 1 to 21.
pub fn contrast(a: u32, b: u32) -> f64 {
    let light = |c: u32| {
        let [r, g, b] = rgb(c).map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let (a, b) = (light(a), light(b));
    a.max(b) / a.min(b)
}

/// A strong colour of hue `h`, light enough to stand out from `dark`.
fn vivid(h: f64, dark: u32) -> u32 {
    let at = |i: i32| from_hsl(h, 0.92, 0.52 + i as f64 * 0.04);
    (0..10).map(at).find(|c| contrast(*c, dark) >= 5.0).unwrap_or(at(10))
}

/// What a sound is like, from its own letters first and then from what the panel shows.
fn nature(sound: &str, text: &str) -> &'static str {
    const HEARD: [(&str, &str); 16] = [
        ("zap", "ZAP BZZ ZZZ ZZT CRACKLE KZZ KZT THUNDER"),
        ("fire", "BOOM BLAM BANG DOOM DHOOM DHAM KABLA FWOOM FOOM"),
        ("crack", "KRAK CRACK CRASH THUD THUMP KRUNCH CRUNCH SHATTER"),
        ("hit", "WHAM THWA POW SMASH SLAM DHAD DHAAD BAM BIFF PUNCH WHACK"),
        ("slime", "SQUELCH GLORP SPLORCH SQUISH"),
        ("glitch", "GLITCH STATIC KRZZ"),
        ("magic", "SHING SPARKLE TWINKLE SHIMMER"),
        ("drip", "DRIP PLIP PLOP SPLAT"),
        ("water", "SPLASH SPLOSH GLUG SLOSH GURGLE CHHAP"),
        ("rumble", "RUMBLE"),
        ("growl", "GRR RRR CREAK RATTLE GROAN ROAR"),
        ("hiss", "HISS KSS PSS FSS POOF PUFF"),
        ("rush", "WHOOSH SWOOSH SWISH FWOO ZOOM VOOM SSS SSH SHH WHOO WHIZ"),
        ("hum", "HUM OMM"),
        ("ring", "DING RING CLANG CHIME GONG TING JINGLE CLINK TONG"),
        ("small", "TAP TIK TICK CLICK CLACK SNAP TAK KNOCK SNIFF SIGH RUSTLE CREEP PAT"),
    ];
    const SEEN: [(&str, &str); 9] = [
        ("zap", "lightning thunder electric spark"),
        ("ice", "ice icy frost froze freez"),
        ("fire", "explo fire flame burn blast"),
        ("crack", "crash smash slam shatter collaps"),
        ("hit", "punch kick"),
        ("water", "water rain river splash wave drip sea ocean"),
        ("rush", "wind flies runs races swing throws leap"),
        ("ring", "bell ring temple"),
        ("small", "quiet soft gentle creep tiptoe"),
    ];
    let (sound, text) = (sound.to_uppercase(), text.to_lowercase());
    let heard = HEARD.iter().find(|(_, w)| w.split(' ').any(|w| sound.contains(w))).map(|x| x.0);
    // Whole words by their start, so a train is not rain.
    let words: Vec<&str> = text.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).collect();
    let seen = SEEN.iter().find(|(_, w)| w.split(' ').any(|w| words.iter().any(|x| x.starts_with(w)))).map(|x| x.0);
    match (heard, seen) {
        // A crack or a boom where lightning strikes is thunder, and ice breaks as ice.
        (Some("fire" | "crack" | "hit" | "rumble"), Some("zap")) => "zap",
        (Some("crack" | "small" | "rush" | "hiss"), Some("ice")) => "ice",
        _ => heard.or(seen).unwrap_or("plain"),
    }
}

fn code(c: u32) -> String {
    format!("#{c:06x}")
}

/// A design for `l`, made from its words, what the panel shows and the colours of the finished art.
/// `None` for calm speech and captions, which look best as they are.
pub fn scene_design(l: &Line, text: &str, scene: Option<Scene>) -> Option<Design> {
    let hue = |usual: f64| {
        let Some(s) = scene else { return usual };
        let (back, sat, _) = hsl(s.back);
        // A hue close to the background's would sink into it.
        let far = |h: f64| sat < 0.2 || ((h - back + 540.0).rem_euclid(360.0) - 180.0).abs() >= 45.0;
        [s.accent.map(|a| hsl(a).0), Some(usual)].into_iter().flatten().find(|h| far(*h)).unwrap_or(back + 180.0)
    };
    if l.is_sound() {
        let mut d = Design::new("", "sound", &l.text);
        let what = nature(&l.text, text);
        let mut set = |shape: &str, font: &str, n: [i64; 7]| {
            (d.shape, d.font) = (shape.into(), font.into());
            [d.size, d.width, d.force, d.angle, d.gap, d.tall, d.grow] = n;
        };
        let usual = match what {
            "fire" => (set("shake", "chunky", [140, 9, 45, -6, -2, 125, 0]), 30.0).1,
            "crack" => (set("shake", "wide", [130, 9, 55, -6, -4, 125, 0]), 25.0).1,
            "hit" => (set("shake", "wide", [140, 9, 45, -6, -4, 120, 0]), 12.0).1,
            "water" => (set("wave", "brush", [125, 7, 60, 0, 2, 115, 0]), 200.0).1,
            "drip" => (set("straight", "chunky", [110, 7, 0, 0, 2, 110, 0]), 195.0).1,
            "slime" => (set("wave", "chunky", [125, 8, 35, 0, 0, 115, 0]), 95.0).1,
            "glitch" => (set("straight", "digital", [120, 6, 0, 0, 2, 120, 0]), 185.0).1,
            "magic" => (set("arc", "round", [100, 6, 40, 0, 8, 105, 0]), 275.0).1,
            "rumble" => (set("shake", "heavy", [120, 8, 80, 0, 6, 115, 0]), 25.0).1,
            "growl" => (set("shake", "scratchy", [150, 8, 70, 0, 4, 120, 25]), 8.0).1,
            "zap" => (set("shake", "jagged", [130, 7, 70, -8, 0, 140, 0]), 190.0).1,
            "ice" => (set("shake", "stencil", [120, 7, 25, 0, 4, 120, 0]), 200.0).1,
            "hiss" => (set("straight", "hand", [105, 6, 0, -6, 4, 100, 40]), 90.0).1,
            "rush" => (set("straight", "heavy", [115, 6, 0, -12, 4, 90, 70]), 200.0).1,
            "ring" => (set("arc", "heavy", [95, 6, 55, 0, 16, 100, 0]), 48.0).1,
            "hum" => (set("arc", "round", [85, 5, 40, 0, 20, 100, 0]), 48.0).1,
            "small" => (set("straight", "hand", [70, 5, 0, -5, 6, 100, 0]), 48.0).1,
            _ => 42.0,
        };
        if l.text.contains('!') {
            d.size = d.size * 5 / 4;
        }
        let h = hue(usual);
        // The dark outline carries the letters over light art, the letters themselves over dark art.
        let edge = from_hsl(h, 0.6, 0.06);
        let dark = scene.map(|s| s.back).filter(|b| contrast(*b, 0) < 5.0 && contrast(*b, 0) > contrast(edge, 0)).unwrap_or(edge);
        let front = vivid(h, dark);
        (d.letters, d.edge) = (code(front), code(edge));
        if what == "hit" {
            d.fill = code(vivid(h + 38.0, dark));
        }
        if ["hit", "crack", "rumble"].contains(&what) {
            (d.shadow, d.depth) = (code(edge), 22);
        }
        // Fire, lightning and ice are known by their colours, so those do not follow the art.
        let own = match what {
            "fire" => ["#fff07a", "#ff4a12", "#2a0700"],
            "zap" => ["#ffffff", "#5fd4ff", "#0b1440"],
            "ice" => ["#ffffff", "#7cc8f2", "#0a2440"],
            _ => ["", "", ""],
        };
        if !own[0].is_empty() {
            [d.letters, d.fade, d.edge] = own.map(String::from);
        }
        let effect = match what {
            "zap" => "lightning",
            "rumble" | "hiss" => "smoke",
            "rush" => "speed",
            "ring" => "rings",
            "hum" => "glow",
            "fire" | "crack" | "water" | "drip" | "ice" | "slime" | "glitch" | "magic" => what,
            _ => "",
        };
        if !effect.is_empty() {
            (d.effect, d.power) = (effect.into(), 100);
        }
        return Some(d);
    }
    if !l.is_speech() {
        return None;
    }
    let how = l.how.to_lowercase();
    let said = |starts: &str| how.split(|c: char| !c.is_alphanumeric()).any(|w| !w.is_empty() && starts.split(' ').any(|s| w.starts_with(s)));
    let letters = l.text.chars().filter(|c| c.is_alphabetic()).count();
    let loud = l.text.ends_with("!!") || l.text.ends_with('!') && letters > 3 && l.text == l.text.to_uppercase() && l.text != l.text.to_lowercase();
    let (name, shape, force, width, size) = if said("think thought mind") {
        ("Thought", "cloud", 50, 5, 100)
    } else if said("whisper quiet soft mutter murmur") {
        ("Whisper", "whisper", 50, 4, 85)
    } else if said("radio phone speaker tv intercom recording") {
        ("Radio", "box", 50, 5, 95)
    } else if said("robot machine computer static electr") {
        ("Machine", "electric", 50, 5, 100)
    } else if said("monster demon ghost god divine serpent spirit echo growl") {
        ("Other voice", "shaky", 90, 7, 110)
    } else if said("weak scared cold shiver trembl hurt dying afraid") {
        ("Shaky", "shaky", 60, 4, 95)
    } else if said("shout yell scream roar loud") || loud {
        ("Shout", "burst", 45, 7, 120)
    } else {
        return None;
    };
    let mut d = Design { shape: shape.into(), force, width, size, ..Design::new("", "balloon", name) };
    if name == "Other voice" {
        let h = hue(265.0);
        (d.fill, d.edge, d.letters) = (code(from_hsl(h, 0.5, 0.09)), code(from_hsl(h, 0.8, 0.65)), code(from_hsl(h, 0.6, 0.93)));
    }
    Some(d)
}

/// The studio's designs, for every script. A script that uses one gets its own copy, so changing a design here never
/// changes a page that is finished.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shelf {
    pub format: u64,
    pub designs: Vec<Design>,
}

impl Default for Shelf {
    fn default() -> Self {
        Shelf { format: 1, designs: vec![] }
    }
}

/// The design of `list` that looks like `d`, whatever its name.
pub fn same_look<'a>(list: &'a [Design], d: &Design) -> Option<&'a Design> {
    list.iter().find(|x| Design { id: d.id.clone(), name: d.name.clone(), ..(*x).clone() } == *d)
}

/// Adds `d` under a name of its own, or finds one that already looks the same. Gives back its id.
pub fn keep_design(list: &mut Vec<Design>, ids: &mut Ids, mut d: Design) -> String {
    if let Some(x) = same_look(list, &d) {
        return x.id.clone();
    }
    d.id = ids.next("d");
    let name = d.name.clone();
    let mut n = 1;
    while list.iter().any(|x| x.name == d.name) {
        n += 1;
        d.name = format!("{name} {n}");
    }
    list.push(d.clone());
    d.id
}

impl Script {
    pub fn design(&self, id: &str) -> Option<&Design> {
        self.designs.iter().find(|d| d.id == id)
    }

    /// Adds `d` under a name of its own, or finds one that already looks the same. Gives back its id.
    pub fn keep_design(&mut self, ids: &mut Ids, d: Design) -> String {
        keep_design(&mut self.designs, ids, d)
    }

    /// Takes a design away. The lines that had it go back to the usual look.
    pub fn drop_design(&mut self, id: &str) {
        self.designs.retain(|d| d.id != id);
        self.panels.iter_mut().flat_map(|q| &mut q.lines).filter(|l| l.design == id).for_each(|l| l.design.clear());
    }

    /// The panel and line that first use a design.
    pub fn design_at(&self, id: &str) -> Option<(usize, usize)> {
        self.panels.iter().enumerate().find_map(|(i, q)| Some((i, q.lines.iter().position(|l| l.design == id)?)))
    }
}
