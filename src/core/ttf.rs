use super::{Face, Pt};
use ttf_parser::{GlyphId, OutlineBuilder};

/// A font read just far enough to draw plain text: outlines, widths and the character map.
#[derive(Clone)]
pub struct Ttf(ttf_parser::Face<'static>);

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
        ttf_parser::Face::parse(data.leak(), 0).ok().map(Ttf)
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
        s.chars().map(|c| self.advance(self.glyph(c))).sum()
    }

    /// Flattened outlines of a line of text at `size`, starting at `x` with its baseline at `y` (y grows down).
    pub fn shapes(&self, s: &str, x: f64, y: f64, size: f64) -> Vec<Vec<Pt>> {
        let mut o = Outline { x, y, k: size / self.units(), at: (0.0, 0.0), out: vec![] };
        for c in s.chars() {
            let g = self.glyph(c);
            self.0.outline_glyph(g, &mut o);
            o.x += self.advance(g) * size;
        }
        o.out
    }
}

/// The lettering fonts. `wide`, `hand` and `thin` are for designs.
#[derive(Clone)]
pub struct Fonts {
    pub talk: Ttf,
    pub caption: Ttf,
    pub sound: Ttf,
    pub wide: Ttf,
    pub hand: Ttf,
    pub thin: Ttf,
}

impl Fonts {
    pub fn of(&self, f: Face) -> &Ttf {
        match f {
            Face::Talk => &self.talk,
            Face::Caption => &self.caption,
            Face::Sound => &self.sound,
            Face::Wide => &self.wide,
            Face::Hand => &self.hand,
            Face::Thin => &self.thin,
        }
    }
    pub fn width(&self, s: &str, f: Face) -> f64 {
        self.of(f).width(s)
    }
}
