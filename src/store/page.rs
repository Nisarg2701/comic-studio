//! Pictures, and the drawing of a finished page: art, borders, balloons, captions and sounds. The window's
//! preview and the PNG and PDF exports all use this one renderer.

use super::*;
use image::imageops::{self, FilterType};
use image::{ImageFormat, ImageReader, RgbaImage};
use std::collections::HashMap;
use unicode_segmentation::UnicodeSegmentation;

// ---- pictures ----

const MAX_PIXELS: u64 = 64_000_000;

/// `jpg` or `png`, from the first bytes of a file rather than its name.
pub fn picture_kind(b: &[u8]) -> Option<ImageFormat> {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(ImageFormat::Jpeg)
    } else if b.starts_with(b"\x89PNG") {
        Some(ImageFormat::Png)
    } else {
        None
    }
}

/// Decodes a JPG or PNG with a limit on its size, then shrinks it so its long side is at most `max` (0 for any).
pub fn open_picture(bytes: &[u8], max: u32) -> Res<RgbaImage> {
    let bad = |_| Refused("the picture could not be read".into());
    let Some(kind) = picture_kind(bytes) else { return refuse("only JPG and PNG pictures can be added") };
    let reader = || ImageReader::with_format(std::io::Cursor::new(bytes), kind);
    let (w, h) = reader().into_dimensions().map_err(bad)?;
    if w == 0 || h == 0 || w as u64 * h as u64 > MAX_PIXELS {
        return refuse("the picture is too big");
    }
    let p = reader().decode().map_err(bad)?.into_rgba8();
    let long = w.max(h);
    if max == 0 || long <= max {
        return Ok(p);
    }
    let to = |n: u32| (n as u64 * max as u64 / long as u64).max(1) as u32;
    Ok(imageops::thumbnail(&p, to(w), to(h)))
}

pub fn valid_media(name: &str) -> bool {
    name.strip_suffix(".jpg").or(name.strip_suffix(".png")).is_some_and(|stem| stem.len() == 16 && valid_id(stem))
}

pub fn media_path(root: &str, name: &str) -> Res<String> {
    if valid_media(name) { Ok(format!("{root}/media/{name}")) } else { refuse(format!("not a picture name: {name}")) }
}

/// The media files that exist.
pub fn media_names(root: &str) -> Vec<String> {
    names(&format!("{root}/media")).into_iter().filter(|n| valid_media(n)).collect()
}

/// Copies a JPG or PNG into the data folder and returns its new name, which depends only on its content.
pub fn add_media(root: &str, from: &str) -> Res<String> {
    put_media(root, &read_file(from, MAX_MEDIA)?)
}

pub fn put_media(root: &str, b: &[u8]) -> Res<String> {
    // Opened once in full, so a damaged or oversized picture is turned away here and not on some later page.
    open_picture(b, 0)?;
    let end = if picture_kind(b) == Some(ImageFormat::Png) { "png" } else { "jpg" };
    let name = format!("{}.{end}", &blake3::hash(b).to_hex()[..16]);
    let to = media_path(root, &name)?;
    if !exists(&to) {
        fs::create_dir_all(format!("{root}/media")).map_err(io_why(&to))?;
        write_whole(&to, b).map_err(io_why(&to))?;
    }
    Ok(name)
}

/// Copies the cut-out of picture `of` into the data folder. It must be a PNG with see-through parts and the
/// same size as the picture, or it could not lie exactly over it.
pub fn add_cutout(root: &str, of: &str, from: &str) -> Res<String> {
    if of.is_empty() {
        return refuse("that panel has no picture, so it cannot have a cut-out");
    }
    let bytes = read_file(from, MAX_MEDIA)?;
    if picture_kind(&bytes) != Some(ImageFormat::Png) {
        return refuse("a cut-out must be a PNG with a see-through background");
    }
    let (cut, picture) = (open_picture(&bytes, 0)?, load_picture(root, of, 0)?);
    let ((w, h), (pw, ph)) = (cut.dimensions(), picture.dimensions());
    if (w, h) != (pw, ph) {
        return refuse(format!("the cut-out is {w} x {h} pixels and the picture is {pw} x {ph}: they must be the same size"));
    }
    if cut.pixels().all(|c| c[3] == 255) {
        return refuse("the cut-out has no see-through background, so it would hide every sound behind it");
    }
    put_media(root, &bytes)
}

pub fn load_picture(root: &str, name: &str, max: u32) -> Res<RgbaImage> {
    open_picture(&read_file(&media_path(root, name)?, MAX_MEDIA)?, max)
}

pub fn jpeg(p: &RgbaImage, quality: u8) -> Vec<u8> {
    let mut out = vec![];
    let rgb = image::DynamicImage::from(p.clone()).into_rgb8();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality).encode_image(&rgb).expect("a page fits in a JPG");
    out
}

// ---- fonts ----

/// The lettering font, Bangers and the two Baloo fonts for Hindi and Gujarati ship beside the app. The others are Windows and Office fonts; each names what stands
/// in for it where it is missing, and the lettering font stands in for both. The other Indian scripts come from Windows too.
pub fn load_fonts(dir: &str, windows: &str) -> Res<Fonts> {
    // In the order of `Face`, after `Talk`.
    const FILES: [[&str; 2]; 13] = [
        ["ARIALNB.TTF", ""],
        ["impact.ttf", ""],
        ["ariblk.ttf", ""],
        ["segoeprb.ttf", ""],
        ["Inkfree.ttf", ""],
        ["SNAP____.TTF", "impact.ttf"],
        ["SHOWG.TTF", "ariblk.ttf"],
        ["COOPBL.TTF", "ariblk.ttf"],
        ["FORTE.TTF", "segoeprb.ttf"],
        ["CHILLER.TTF", "Inkfree.ttf"],
        ["STENCIL.TTF", "impact.ttf"],
        ["OCRAEXT.TTF", "consolab.ttf"],
        ["VINERITC.TTF", "segoeprb.ttf"],
    ];
    let open = |path: String| read_file(&path, MAX_MEDIA).ok().and_then(Ttf::open);
    let Some(talk) = open(format!("{dir}/ComicNeue-Bold.ttf")) else { return refuse(format!("the lettering font is missing: {dir}/ComicNeue-Bold.ttf")) };
    let more = FILES.iter().map(|two| two.iter().filter(|n| !n.is_empty()).find_map(|n| open(format!("{windows}/{n}"))).unwrap_or(talk.clone()));
    let bangers = open(format!("{dir}/Bangers-Regular.ttf")).unwrap_or(talk.clone());
    // The bold Nirmala is second in its collection, or a file of its own on an older Windows.
    let spares = [(dir, "Baloo2-Bold.ttf", 0), (dir, "BalooBhai2-Bold.ttf", 0), (windows, "Nirmala.ttc", 1), (windows, "NirmalaB.ttf", 0)];
    let spares = spares.iter().filter_map(|(at, n, i)| Spare::open(read_file(&format!("{at}/{n}"), MAX_MEDIA).ok()?, *i)).collect();
    Ok(Fonts(std::iter::once(talk.clone()).chain(more).chain([bangers]).map(|f| f.with(&spares)).collect()))
}

// ---- drawing ----

impl Canvas {
    /// Puts the part of `p` that shows in box `r` on the page.
    /// With `over`, `p` is a cut-out: it goes over what is already there, and only inside `clip` but not `hide`.
    fn picture(&mut self, p: &RgbaImage, r: Cell, q: &Panel, over: Option<(Cell, Option<Cell>)>) {
        let (pw, ph) = p.dimensions();
        if pw == 0 || ph == 0 || r.w < 1.0 || r.h < 1.0 {
            return;
        }
        let at = cover(r, pw as f64, ph as f64, q);
        let k = at.w / pw as f64;
        let cut = |from: f64, len: f64, max: u32| {
            let s = whole(from / k, max as usize - 1) as u32;
            (s, (whole(len / k + 0.5, max as usize) as u32).clamp(1, max - s))
        };
        let ((sx, sw), (sy, sh)) = (cut(r.x - at.x, r.w, pw), cut(r.y - at.y, r.h, ph));
        let (x0, y0) = (whole(r.x + 0.5, self.w), whole(r.y + 0.5, self.h));
        let w = whole(r.x + r.w + 0.5, self.w).saturating_sub(x0);
        let h = whole(r.y + r.h + 0.5, self.h).saturating_sub(y0);
        if w == 0 || h == 0 {
            return;
        }
        let mut part = imageops::crop_imm(p, sx, sy, sw, sh).to_image();
        if over.is_some() {
            // Weighed by how solid they are before scaling, or see-through pixels would darken the edge.
            part.pixels_mut().for_each(|c| (0..3).for_each(|j| c[j] = (c[j] as u32 * c[3] as u32 / 255) as u8));
        }
        let q = if k < 1.0 { imageops::thumbnail(&part, w as u32, h as u32) } else { imageops::resize(&part, w as u32, h as u32, FilterType::Triangle) };
        for (x, y, c) in q.enumerate_pixels() {
            let (x, y) = (x0 + x as usize, y0 + y as usize);
            let (mx, my) = (x as f64 + 0.5, y as f64 + 0.5);
            if over.is_some_and(|(clip, hide)| !clip.holds(mx, my) || hide.is_some_and(|h| h.holds(mx, my))) {
                continue;
            }
            let i = (y * self.w + x) * 4;
            let a = c[3] as u32;
            for j in 0..3 {
                // Pictures with see-through parts are shown on white paper.
                let (ink, under) = if over.is_some() { (c[j] as u32 * 255, self.px[i + j] as u32) } else { (c[j] as u32 * a, 255) };
                self.px[i + j] = ((ink + under * (255 - a)) / 255).min(255) as u8;
            }
        }
    }

    fn sketch(&mut self, q: &Panel, r: Cell, k: f64) {
        for t in &q.sketch {
            let marks: Vec<Pt> = t.points.as_chunks::<2>().0.iter().map(|p| r.at(p[0].min(1000) as i64, p[1].min(1000) as i64)).collect();
            for m in marks.windows(2) {
                self.stroke(m[0], m[1], 6.0 * k, 0x4A4F5C);
            }
        }
    }

    /// A line of text, centred on x, and on y by the height of its capitals.
    fn text(&mut self, f: &Ttf, s: &str, x: f64, y: f64, size: f64, color: u32) {
        self.fill(&f.shapes(s, x - f.width(s) * size / 2.0, y + size * 0.35, size), color);
    }

    fn frame(&mut self, r: Cell, b: f64, color: u32) {
        self.rect(r.x, r.y, r.w, b, color);
        self.rect(r.x, r.y + r.h - b, r.w, b, color);
        self.rect(r.x, r.y, b, r.h, color);
        self.rect(r.x + r.w - b, r.y, b, r.h, color);
    }

    /// Text with a thick dark edge: the outline drawn around a small circle, then the letters on top.
    fn edged(&mut self, l: &[Vec<Pt>], (x, y): Pt, angle: f64, edge: f64) {
        for i in 0..16 {
            let a = (i as f64 * 22.5).to_radians();
            self.fill(&turned(l, (x, y), angle, (edge * a.cos(), edge * a.sin())), 0x1D1205);
        }
        self.fill(&turned(l, (x, y), angle, (0.0, 0.0)), 0xF4C65A);
    }

    fn caption(&mut self, l: &Letter, fonts: &Fonts, k: f64) {
        let r = Cell { x: (l.x - l.rx) * k, y: (l.y - l.ry) * k, w: l.rx * 2.0 * k, h: l.ry * 2.0 * k };
        if l.glow {
            for i in 0..8u32 {
                let g = (8 - i) as f64 * 2.4 * k;
                let shade = |c: u32| (0x20 + i * 0x14) * c / 255;
                self.rect(r.x - g, r.y - g, r.w + g * 2.0, r.h + g * 2.0, shade(242) << 16 | shade(193) << 8 | shade(78));
            }
        }
        self.rect(r.x, r.y, r.w, r.h, if l.glow { 0 } else { 0x0B0D12 });
        self.frame(r, 4.0 * k, if l.glow { 0xF2C14E } else { 0xCFE3FF });
        for (j, row) in l.rows.iter().enumerate() {
            self.text(fonts.of(Face::Caption), row, l.x * k, (l.y - l.ry + 17.0 + l.lead * (j as f64 + 0.5)) * k, l.size * k, 0xFFFFFF);
        }
    }

    /// Small spaced letters along an arc, like a hum round the rim of a bowl.
    fn hum(&mut self, l: &Letter, f: &Ttf, k: f64) {
        let (s, r) = (l.size * k, 420.0 * k);
        let mut at = -(l.rx - 10.0) * k;
        for one in l.rows[0].graphemes(true) {
            let w = f.width(one) * s;
            let a = (at + w / 2.0) / r;
            let (x, y) = (l.x * k + r * a.sin(), l.y * k - r + r * a.cos());
            self.edged(&f.shapes(one, x - w / 2.0, y + s * 0.36, s), (x, y), -a, 3.0 * k);
            at += w + s * 0.14;
        }
    }

    /// A line around closed shapes, whole or in dashes.
    fn rim(&mut self, loops: &[Vec<Pt>], dashed: bool, width: f64, color: u32) {
        for l in loops {
            let long: f64 = l.iter().zip(l.iter().cycle().skip(1)).map(|(a, b)| (b.0 - a.0).hypot(b.1 - a.1)).sum();
            // An even number of pieces, so the last dash is followed by a gap too.
            let pieces = if dashed { along(l, ((long / (width * 2.6).max(1.0)) as usize / 2 * 2).clamp(8, 400)) } else { l.clone() };
            for i in (0..pieces.len()).step_by(if dashed { 2 } else { 1 }) {
                self.stroke(pieces[i], pieces[(i + 1) % pieces.len()], width, color);
            }
        }
    }

    /// A designed balloon without its words: its outline, or then its paper.
    fn balloon(&mut self, l: &Letter, d: &Design, joins: Option<&Letter>, ink: bool, k: f64) {
        let big = |l: Vec<Pt>| -> Vec<Pt> { l.into_iter().map(|p| (p.0 * k, p.1 * k)).collect() };
        let width = d.width as f64 * 2.0 * k;
        let color = d.color(if ink { "edge" } else { "fill" }).unwrap_or(0);
        let dashed = d.shape == "whisper";
        if ink && d.width == 0 {
            return;
        }
        if let Some(o) = joins {
            let neck = (0.3 * l.ry.min(o.ry)).min(20.0) * k + if ink { width } else { 0.0 };
            self.stroke((l.x * k, l.y * k), (o.x * k, o.y * k), neck, color);
        }
        let mut parts: Vec<Vec<Pt>> = l.rim(d).into_iter().map(|o| big(l.bitten(o))).collect();
        for &tip in l.tips.iter().skip(l.inward as usize) {
            // A thought trails off in bubbles.
            if d.shape == "cloud" {
                let on = l.tail(tip);
                let from = ((on[0].0 + on[2].0) / 2.0, (on[0].1 + on[2].1) / 2.0);
                for (t, r) in [(0.5, 0.17), (0.78, 0.11), (1.0, 0.07)] {
                    let r = (l.ry * r).max(6.0);
                    parts.push(big(ellipse(from.0 + (tip.0 - from.0) * t, from.1 + (tip.1 - from.1) * t, r, r)));
                }
            } else {
                parts.push(big(l.tail(tip).to_vec()));
            }
        }
        if ink {
            self.rim(&parts, dashed, width, color);
        } else {
            parts.iter().for_each(|p| self.fill(std::slice::from_ref(p), color));
        }
    }

    /// A designed sound: a burst if it has one, its effect, the shadow, the outline, then the letters.
    fn sound(&mut self, l: &Letter, fonts: &Fonts, k: f64) {
        let Some(d) = &l.look else { return };
        let f = fonts.of(d.face());
        let mid = (l.x * k, l.y * k);
        let lean = (d.angle as f64).to_radians();
        let edge = d.color("edge").unwrap_or(0);
        let mut word: Vec<Vec<Pt>> = vec![];
        for m in &l.marks {
            let (x, y, s) = ((l.x + m.x) * k, (l.y + m.y) * k, m.size * k);
            let mut shape = f.shapes(&m.ch, x - f.width(&m.ch) * s / 2.0, y + s * 0.36, s);
            shape.iter_mut().flatten().for_each(|p| p.1 = y + (p.1 - y) * d.tall as f64 / 100.0);
            word.extend(turned(&shape, (x, y), m.turn, (0.0, 0.0)));
        }
        let mut layers = effect(l, d, &|t, f| fonts.width(t, f));
        for x in &mut layers {
            x.loops.iter_mut().flatten().for_each(|p| *p = (mid.0 + p.0 * k, mid.1 + p.1 * k));
            if x.part == Part::Word {
                // Turned the way the letters are, or the two would cut holes in each other.
                let area = |l: &Vec<Pt>| l.iter().zip(l.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f64>();
                let way = word.iter().map(area).fold(0.0, |m: f64, a| if a.abs() > m.abs() { a } else { m });
                x.loops.iter_mut().filter(|l| area(l) * way < 0.0).for_each(|l| l.reverse());
                word.append(&mut x.loops);
            }
            x.loops = turned(&x.loops, mid, lean, (0.0, 0.0));
        }
        let word = turned(&word, mid, lean, (0.0, 0.0));
        if let Some(c) = d.color("fill") {
            let s = star(mid.0, mid.1, l.rx * 1.2 * k, l.ry * 1.35 * k, l.ry * 0.9 * k);
            self.rim(std::slice::from_ref(&s), false, d.width as f64 * 2.0 * k, edge);
            self.fill(&[s], c);
        }
        // All copies in one filling, so where they overlap the edge stays clean.
        let copies = |n: usize, width: f64, from: f64| -> Vec<Vec<Pt>> {
            let at = (0..n).map(|i| (i as f64 * std::f64::consts::TAU / n as f64).sin_cos());
            at.flat_map(|(s, c)| turned(&word, mid, 0.0, (width * c + from, width * s + from))).collect()
        };
        let skin = Surface::new(l, d, &word, k, &|t, f| fonts.width(t, f));
        let shade = |on: &mut Canvas, part| skin.iter().for_each(|s| s.draw(on, part));
        shade(self, Part::Behind);
        self.layers(&layers, Part::Behind, edge, k);
        let width = d.width as f64 * k;
        if let Some(c) = d.color("shadow") {
            let all: Vec<_> = (0..=d.depth / 2).flat_map(|i| copies(8, width, (d.depth - i * 2) as f64 * k)).collect();
            self.fill(&all, c);
        }
        if d.width > 0 {
            self.fill(&copies(16, width, 0.0), edge);
        }
        let front = d.color("letters").unwrap_or(0);
        let (top, low) = word.iter().flatten().fold((f64::MAX, f64::MIN), |m, p| (m.0.min(p.1), m.1.max(p.1)));
        let fade = d.color("fade").unwrap_or(front);
        self.shade(&word, 1.0, |y| mix(front, fade, ((y as f64 - top) / (low - top).max(1.0)).clamp(0.0, 1.0)));
        shade(self, Part::Word);
        shade(self, Part::Front);
        self.layers(&layers, Part::Front, edge, k);
    }

    fn layers(&mut self, all: &[Layer], part: Part, edge: u32, k: f64) {
        for x in all.iter().filter(|x| x.part == part) {
            if x.edge > 0.0 {
                self.rim(&x.loops, false, x.edge * 2.0 * k, edge);
            }
            if x.seen < 1.0 {
                self.shade(&x.loops, x.seen, |_| x.color);
                continue;
            }
            // One by one, so shapes that overlap never cut holes in each other.
            x.loops.iter().for_each(|l| self.fill(std::slice::from_ref(l), x.color));
        }
    }

    /// A sound or a box. Balloons are drawn together, by `lettering`.
    fn one(&mut self, l: &Letter, fonts: &Fonts, k: f64) {
        match l.kind {
            LetterKind::Balloon => {}
            LetterKind::Box => self.caption(l, fonts, k),
            LetterKind::Hum => self.hum(l, fonts.of(Face::Sound), k),
            LetterKind::Sound if l.look.is_some() => self.sound(l, fonts, k),
            LetterKind::Sound => {
                let (f, s, x, y) = (fonts.of(Face::Sound), l.size * k, l.x * k, l.y * k);
                self.edged(&f.shapes(&l.rows[0], x - f.width(&l.rows[0]) * s / 2.0, y + s * 0.36, s), (x, y), -0.07, 7.0 * k);
            }
        }
    }

    /// Draws the lines of one panel at scale `k`.
    fn lettering(&mut self, ls: &[Letter], fonts: &Fonts, k: f64, done: impl Fn(&Letter) -> bool) {
        ls.iter().filter(|l| !done(l)).for_each(|l| self.one(l, fonts, k));
        let balloons: Vec<&Letter> = ls.iter().filter(|l| l.kind == LetterKind::Balloon).collect();
        // All the ink first, then all the paper, so balloons that touch share one outline.
        for (color, edge) in [(0x000000, 4.5), (0xFFFFFF, 0.0)] {
            for l in &balloons {
                if let Some(d) = &l.look {
                    self.balloon(l, d, l.joins.map(|j| &ls[j]), edge > 0.0, k);
                    continue;
                }
                if let Some(o) = l.joins.map(|j| &ls[j]) {
                    let neck = (0.3 * l.ry.min(o.ry)).min(20.0) + edge * 2.0;
                    self.stroke((l.x * k, l.y * k), (o.x * k, o.y * k), neck * k, color);
                }
                if l.inward {
                    // A notch has no bigger twin to show as its edge, so the ink is a line along the outline.
                    let o: Vec<Pt> = l.bitten(ellipse(l.x, l.y, l.rx, l.ry)).into_iter().map(|q| (q.0 * k, q.1 * k)).collect();
                    if edge > 0.0 {
                        self.rim(std::slice::from_ref(&o), false, 9.0 * k, color);
                    } else {
                        self.fill(&[o], color);
                    }
                } else {
                    self.fill(&[ellipse(l.x * k, l.y * k, (l.rx + edge) * k, (l.ry + edge) * k)], color);
                }
                for &tip in l.tips.iter().skip(l.inward as usize) {
                    let t = l.tail(tip).map(|q| (q.0 * k, q.1 * k));
                    if edge > 0.0 {
                        for i in 0..3 {
                            self.stroke(t[i], t[(i + 1) % 3], 9.0 * k, color);
                        }
                    } else {
                        self.fill(&[t.to_vec()], color);
                    }
                }
            }
        }
        for l in balloons {
            let (face, color) = l.look.as_ref().map_or((Face::Talk, 0x111111), |d| (d.face(), d.color("letters").unwrap_or(0)));
            for (j, row) in l.rows.iter().enumerate() {
                let y = l.y + l.lead * (j as f64 + 0.5 - l.rows.len() as f64 / 2.0);
                self.text(fonts.of(face), row, l.x * k, y * k, l.size * k, color);
            }
        }
    }

    pub fn into_image(self) -> RgbaImage {
        RgbaImage::from_raw(self.w as u32, self.h as u32, self.px).expect("the canvas holds every pixel")
    }
}

/// Shapes turned by `a` around a point, then moved.
fn turned(l: &[Vec<Pt>], (x, y): Pt, a: f64, d: Pt) -> Vec<Vec<Pt>> {
    let (s, k) = a.sin_cos();
    let turn = |p: &Pt| (x + (p.0 - x) * k - (p.1 - y) * s + d.0, y + (p.0 - x) * s + (p.1 - y) * k + d.1);
    l.iter().map(|o| o.iter().map(turn).collect()).collect()
}

/// Decoded art by media name.
pub type Pictures = HashMap<String, RgbaImage>;

/// Draws page `i`, `width` pixels wide. With `guide`, empty panels show their number, as in the window.
pub fn draw_page(s: &Script, i: usize, fonts: &Fonts, pictures: &Pictures, width: usize, words: bool, guide: bool) -> Canvas {
    let k = width as f64 / PAGE_W;
    let page = &s.pages[i];
    let mut c = Canvas::new(width, (PAGE_H * k + 0.5) as usize, hex_color(&page.gutter).unwrap_or(0xFFFFFF));
    let on = s.panels_of(&page.id);
    let boxes = page_boxes(page, on.len());
    for (n, (q, b)) in on.iter().map(|q| &s.panels[*q]).zip(&boxes).enumerate() {
        let r = Cell { x: b.x * k, y: b.y * k, w: b.w * k, h: b.h * k };
        if n >= page.in_grid(on.len()) {
            let g = GUTTER * k;
            c.rect(r.x - g / 2.0, r.y - g / 2.0, r.w + g, r.h + g, hex_color(&page.gutter).unwrap_or(0xFFFFFF));
        }
        c.rect(r.x, r.y, r.w, r.h, if guide { 0xEBE8DF } else { 0xFFFFFF });
        if let Some(p) = pictures.get(&q.image) {
            c.picture(p, r, q, None);
        } else if guide && q.sketch.is_empty() {
            c.text(fonts.of(Face::Sound), &(n + 1).to_string(), r.x + r.w / 2.0, r.y + r.h / 2.0, (150.0 * k).min(r.h * 0.3), 0xCFC8B8);
        }
        c.sketch(q, r, k);
        if b.w < PAGE_W {
            c.frame(r, (BORDER * k).max(1.0), 0);
        }
    }
    let lettered = |q: &Panel, b: Cell| if words { letters(&q.lines, b, &s.designs, &|t, f| fonts.width(t, f)) } else { vec![] };
    // The figure of a cut-out panel, when it fits the picture that is there.
    let figure = |q: &Panel| pictures.get(&q.cutout).filter(|f| pictures.get(&q.image).is_some_and(|p| p.dimensions() == f.dimensions()));
    let behind = |q: &Panel, l: &Letter| figure(q).is_some() && q.lines[l.line].behind && q.lines[l.line].is_sound();
    // Sounds behind a figure first, each under its own panel's figure, so that all other lettering stays on top.
    for (n, (q, b)) in on.iter().map(|q| &s.panels[*q]).zip(&boxes).enumerate() {
        let Some(f) = figure(q) else { continue };
        lettered(q, *b).iter().filter(|l| behind(q, l)).for_each(|l| c.one(l, fonts, k));
        let r = Cell { x: b.x * k, y: b.y * k, w: b.w * k, h: b.h * k };
        let edge = if b.w < PAGE_W { (BORDER * k).max(1.0) } else { 0.0 };
        let inner = Cell { x: r.x + edge, y: r.y + edge, w: r.w - edge * 2.0, h: r.h - edge * 2.0 };
        // An inset panel lies over the others, and so over their figures.
        let inset = boxes.get(page.in_grid(on.len())).filter(|_| n < page.in_grid(on.len()));
        let hide = inset.map(|i| Cell { x: (i.x - GUTTER / 2.0) * k, y: (i.y - GUTTER / 2.0) * k, w: (i.w + GUTTER) * k, h: (i.h + GUTTER) * k });
        c.picture(f, r, q, Some((inner, hide)));
        // The pencil stays on top of the art.
        c.sketch(q, r, k);
    }
    for (q, b) in on.iter().map(|q| &s.panels[*q]).zip(&boxes) {
        c.lettering(&lettered(q, *b), fonts, k, |l| behind(q, l));
    }
    c
}

/// A finished page at full size. A picture that cannot be read is left out.
pub fn page_image(root: &str, s: &Script, i: usize, fonts: &Fonts) -> RgbaImage {
    let mut pictures = Pictures::new();
    for q in s.panels_of(&s.pages[i].id) {
        for name in [&s.panels[q].image, &s.panels[q].cutout] {
            if !name.is_empty()
                && !pictures.contains_key(name)
                && let Ok(p) = load_picture(root, name, 0)
            {
                pictures.insert(name.clone(), p);
            }
        }
    }
    draw_page(s, i, fonts, &pictures, PAGE_W as usize, true, false).into_image()
}

/// A design on a plain card, `w` by `h` pixels.
pub fn draw_design(d: &Design, text: &str, fonts: &Fonts, w: usize, h: usize, ground: u32) -> Canvas {
    let mut c = Canvas::new(w, h, ground);
    let line = Line { place: Some(Place::at(500, 500)), design: d.id.clone(), ..Line::new(if d.is_sound() { "SFX" } else { "A" }, "", text) };
    let page = Cell { x: 0.0, y: 0.0, w: PAGE_W, h: PAGE_H };
    let mut ls = letters(&[line], page, std::slice::from_ref(d), &|t, f| fonts.width(t, f));
    let Some(l) = ls.first_mut() else { return c };
    let room = if d.is_sound() && d.color("fill").is_none() && d.effect.is_empty() {
        1.12
    } else if d.effect.is_empty() {
        1.7
    } else {
        2.0
    };
    let k = (w as f64 / l.rx / 2.0 / room).min(h as f64 / l.ry / 2.0 / (room + 0.2)).min(0.6);
    let at = (w as f64 / 2.0 / k, h as f64 / 2.0 / k);
    l.tips = l.tips.iter().map(|t| (t.0 - l.x + at.0, t.1 - l.y + at.1)).collect();
    (l.x, l.y) = at;
    c.lettering(&ls, fonts, k, |_| false);
    c
}

/// The colours of the art behind and around one lettered line.
fn scene_of(c: &Canvas, r: Cell, l: &Letter) -> Scene {
    let k = c.w as f64 / PAGE_W;
    let mut behind = [0u64; 4];
    // The strongest colour is the middle of the hue that holds the most of it.
    let mut hues = [[0.0f64; 4]; 12];
    for y in whole(r.y * k, c.h)..whole((r.y + r.h) * k, c.h) {
        for x in whole(r.x * k, c.w)..whole((r.x + r.w) * k, c.w) {
            let p = &c.px[(y * c.w + x) * 4..][..3];
            if l.holds(x as f64 / k, y as f64 / k) {
                (0..3).for_each(|i| behind[i] += p[i] as u64);
                behind[3] += 1;
            }
            let (h, s, light) = hsl((p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32);
            let strong = s * (1.0 - (2.0 * light - 1.0).abs());
            if strong > 0.3 {
                let b = &mut hues[(h / 30.0) as usize % 12];
                (0..3).for_each(|i| b[i] += p[i] as f64 * strong);
                b[3] += strong;
            }
        }
    }
    let n = behind[3].max(1);
    let back = behind[..3].iter().fold(0, |c, v| c << 8 | (v / n) as u32);
    let best = hues.iter().max_by(|a, b| a[3].total_cmp(&b[3])).filter(|b| b[3] > 20.0);
    Scene { back, accent: best.map(|b| b[..3].iter().fold(0, |c, v| c << 8 | (v / b[3]) as u32)) }
}

/// Designs the sounds and balloons of these panels for their scenes. Lines that have a design keep it, unless
/// `only` names the one line to do again. Gives back how many were designed.
pub fn fit_scene(root: &str, s: &mut Script, panels: &[usize], only: Option<usize>, fonts: &Fonts, ids: &mut Ids) -> usize {
    let mut done = 0;
    for &i in panels {
        let q = s.panels[i].clone();
        let on = s.panels_of(&q.page);
        let (Some(p), Some(at)) = (s.page_index(&q.page), on.iter().position(|x| *x == i)) else { continue };
        let r = page_boxes(&s.pages[p], on.len())[at];
        let art = load_picture(root, &q.image, 1000).ok().filter(|_| !q.image.is_empty());
        let art = art.map(|a| draw_page(s, p, fonts, &Pictures::from([(q.image.clone(), a)]), 500, false, false));
        for l in letters(&q.lines, r, &s.designs, &|t, f| fonts.width(t, f)) {
            let line = &q.lines[l.line];
            if only.map_or(!line.design.is_empty(), |k| k != l.line) {
                continue;
            }
            if let Some(mut d) = scene_design(line, &q.text, art.as_ref().map(|c| scene_of(c, r, &l))) {
                if d.is_sound() {
                    // The whole word stays in its panel; only a burst may cross the edge.
                    let size = 104.0 * place_of(&q.lines, l.line).size as f64 / 100.0 * d.size as f64 / 100.0;
                    let (_, rx, ry) = strung(&line.text, &d, size, &|t, f| fonts.width(t, f));
                    let room = if d.fill.is_empty() && d.effect.is_empty() { 0.88 } else { 0.72 };
                    let high = if d.effect.is_empty() { 0.6 } else { 0.44 };
                    d.size = (d.size as f64 * (r.w * room / rx / 2.0).min(r.h * high / ry / 2.0).min(1.0)).max(40.0) as i64;
                }
                s.panels[i].lines[l.line].design = s.keep_design(ids, d);
                done += 1;
            }
        }
    }
    done
}
