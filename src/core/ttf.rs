use super::{Face, Pt};
use harfrust::{Buffer, ShapeOptions, ShaperFont};
use std::sync::Arc;
use ttf_parser::{GlyphId, OutlineBuilder};

/// A font read just far enough to draw plain text: outlines, widths and the character map.
/// With it may come a `Spare` for the letters it does not have.
#[derive(Clone)]
pub struct Ttf(ttf_parser::Face<'static>, Option<Arc<Spare>>);

/// A font for Hindi, Gujarati and the other Indian scripts, whose letters join and change places.
pub struct Spare(ttf_parser::Face<'static>, harfrust::Font);

impl Spare {
    pub fn open(data: Vec<u8>, index: u32) -> Option<Arc<Spare>> {
        let shaper = harfrust::Font::new(data.clone(), index)?;
        ttf_parser::Face::parse(&data, index).ok()?;
        Some(Arc::new(Spare(ttf_parser::Face::parse(data.leak(), index).ok()?, shaper)))
    }

    /// The glyphs of a text in the order they are drawn: which, how far moved from its place, and its width, in font units.
    fn set(&self, s: &str) -> Vec<(GlyphId, Pt, f64)> {
        let mut b = Buffer::new();
        b.push_str(s);
        b.guess_segment_properties();
        if harfrust::shape(&ShaperFont::new(&self.1), &mut b, ShapeOptions::new()).is_err() {
            return vec![];
        }
        let one = |(i, p): (&harfrust::GlyphInfo, &harfrust::GlyphPosition)| (GlyphId(i.glyph_id as u16), (p.x_offset as f64, p.y_offset as f64), p.x_advance as f64);
        b.glyph_infos().iter().zip(b.glyph_positions()).map(one).collect()
    }
}

struct Outline {
    x: f64,
    y: f64,
    k: f64,
    at: Pt,
    out: Vec<Vec<Pt>>,
}

impl Outline {
    fn push(&mut self, x: f64, y: f64) {
        let p = (self.x + x * self.k, self.y - y * self.k);
        if let Some(l) = self.out.last_mut() {
            l.push(p);
        }
    }
    /// Six straight pieces are smooth at every size a page uses.
    fn curve(&mut self, to: Pt, f: impl Fn(f64) -> Pt) {
        for j in 1..=6 {
            let p = f(j as f64 / 6.0);
            self.push(p.0, p.1);
        }
        self.at = to;
    }
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.out.push(vec![]);
        self.line_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.at = (x.into(), y.into());
        self.push(self.at.0, self.at.1);
    }
    fn quad_to(&mut self, px: f32, py: f32, x: f32, y: f32) {
        let (a, p, e): (Pt, Pt, Pt) = (self.at, (px.into(), py.into()), (x.into(), y.into()));
        self.curve(e, |t| {
            let u = 1.0 - t;
            let on = |a: f64, p: f64, e: f64| u * u * a + 2.0 * u * t * p + t * t * e;
            (on(a.0, p.0, e.0), on(a.1, p.1, e.1))
        });
    }
    fn curve_to(&mut self, px: f32, py: f32, qx: f32, qy: f32, x: f32, y: f32) {
        let (a, p, q, e): (Pt, Pt, Pt, Pt) = (self.at, (px.into(), py.into()), (qx.into(), qy.into()), (x.into(), y.into()));
        self.curve(e, |t| {
            let u = 1.0 - t;
            let on = |a: f64, p: f64, q: f64, e: f64| u * u * u * a + 3.0 * u * u * t * p + 3.0 * u * t * t * q + t * t * t * e;
            (on(a.0, p.0, q.0, e.0), on(a.1, p.1, q.1, e.1))
        });
    }
    fn close(&mut self) {}
}

impl Ttf {
    /// Fonts are opened once and used until the program ends, so their bytes are never freed.
    pub fn open(data: Vec<u8>) -> Option<Ttf> {
        ttf_parser::Face::parse(&data, 0).ok()?;
        ttf_parser::Face::parse(data.leak(), 0).ok().map(|f| Ttf(f, None))
    }

    pub fn with(self, spare: &Option<Arc<Spare>>) -> Ttf {
        Ttf(self.0, spare.clone())
    }

    /// The text in pieces, each with the spare font if that is the one to draw it.
    pub fn runs<'a>(&self, s: &'a str) -> Vec<(Option<&Spare>, &'a str)> {
        let Some(spare) = self.1.as_deref() else { return vec![(None, s)] };
        let mut cuts: Vec<(bool, usize)> = vec![];
        for (at, c) in s.char_indices() {
            // The two joiners say how the letters around them join, so they never stand alone.
            let joiner = matches!(c, '\u{200C}' | '\u{200D}');
            let other = !joiner && self.0.glyph_index(c).is_none() && spare.0.glyph_index(c).is_some();
            if cuts.last().is_none_or(|l| l.0 != other && !joiner) {
                cuts.push((other, at));
            }
        }
        let ends = cuts.iter().skip(1).map(|c| c.1).chain([s.len()]);
        cuts.iter().zip(ends).map(|((other, at), end)| (other.then_some(spare), &s[*at..end])).collect()
    }

    fn glyph(&self, c: char) -> GlyphId {
        self.0.glyph_index(c).unwrap_or(GlyphId(0))
    }
    fn units(&self) -> f64 {
        self.0.units_per_em() as f64
    }
    fn advance(&self, g: GlyphId) -> f64 {
        self.0.glyph_hor_advance(g).unwrap_or(0) as f64 / self.units()
    }

    /// Width of a text at size 1.
    pub fn width(&self, s: &str) -> f64 {
        let one = |(spare, t): (Option<&Spare>, &str)| match spare {
            Some(f) => f.set(t).iter().map(|g| g.2).sum::<f64>() / f.0.units_per_em() as f64,
            None => t.chars().map(|c| self.advance(self.glyph(c))).sum(),
        };
        self.runs(s).into_iter().map(one).sum()
    }

    /// Flattened outlines of a line of text at `size`, starting at `x` with its baseline at `y` (y grows down).
    pub fn shapes(&self, s: &str, x: f64, y: f64, size: f64) -> Vec<Vec<Pt>> {
        let mut o = Outline { x, y, k: 0.0, at: (0.0, 0.0), out: vec![] };
        let mut at = x;
        for (spare, t) in self.runs(s) {
            if let Some(f) = spare {
                o.k = size / f.0.units_per_em() as f64;
                for (g, moved, wide) in f.set(t) {
                    (o.x, o.y) = (at + moved.0 * o.k, y - moved.1 * o.k);
                    f.0.outline_glyph(g, &mut o);
                    at += wide * o.k;
                }
                continue;
            }
            o.k = size / self.units();
            for c in t.chars() {
                let g = self.glyph(c);
                (o.x, o.y) = (at, y);
                self.0.outline_glyph(g, &mut o);
                at += self.advance(g) * size;
            }
        }
        o.out
    }
}

/// The lettering fonts, one for each `Face`, in its order.
#[derive(Clone)]
pub struct Fonts(pub Vec<Ttf>);

impl Fonts {
    pub fn of(&self, f: Face) -> &Ttf {
        &self.0[f as usize]
    }
    pub fn width(&self, s: &str, f: Face) -> f64 {
        self.of(f).width(s)
    }
}
