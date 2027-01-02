//! Lettering: how balloons, captions and sounds are shaped and placed on a finished page. The numbers are the
//! author's own reader's, so a page looks the same in both. All lengths are in page units.

use super::*;
use unicode_segmentation::UnicodeSegmentation;

pub const PAGE_W: f64 = 1911.0;
pub const PAGE_H: f64 = 2560.0;
const LIVE: Cell = Cell { x: 41.0, y: 45.0, w: 1828.0, h: 2470.0 };
pub const GUTTER: f64 = 44.0;
pub const BORDER: f64 = 10.0;
const OFF_GAP: f64 = 70.0;

pub type Pt = (f64, f64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LetterKind {
    Balloon,
    Box,
    Sound,
    Hum,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Face {
    Talk,
    Caption,
    Sound,
    Wide,
    Hand,
    Thin,
    Jagged,
    Chunky,
    Round,
    Brush,
    Scratchy,
    Stencil,
    Digital,
    Ancient,
    Bangers,
}

/// Gives the width of a text at size 1.
pub type Measure<'a> = &'a dyn Fn(&str, Face) -> f64;

/// One lettered line ready to draw. `x`, `y` is its middle, `rx`, `ry` half its size.
#[derive(Clone, Debug)]
pub struct Letter {
    pub line: usize,
    pub kind: LetterKind,
    pub glow: bool,
    pub x: f64,
    pub y: f64,
    pub rx: f64,
    pub ry: f64,
    pub size: f64,
    pub lead: f64,
    pub rows: Vec<String>,
    /// Where each tail of a balloon points.
    pub tips: Vec<Pt>,
    /// The first tail turns inward: its tip is the bottom of a notch in the outline.
    pub inward: bool,
    pub joins: Option<usize>,
    pub look: Option<Design>,
    /// The letters of a designed sound.
    pub marks: Vec<Mark>,
}

impl Cell {
    pub fn holds(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h
    }
    /// A point given in thousandths of the box.
    pub fn at(&self, x: i64, y: i64) -> Pt {
        (self.x + x as f64 / 1000.0 * self.w, self.y + y as f64 / 1000.0 * self.h)
    }
}

/// The panel boxes of page `p`, in page units.
pub fn page_boxes(p: &Page, n: usize) -> Vec<Cell> {
    if p.is("bleed") && n == 1 {
        return vec![Cell { x: 0.0, y: 0.0, w: PAGE_W, h: PAGE_H }];
    }
    let cells = layout(p, p.in_grid(n), GUTTER / LIVE.w, GUTTER / LIVE.h);
    let mut out: Vec<Cell> = cells.into_iter().map(|c| Cell { x: LIVE.x + c.x * LIVE.w, y: LIVE.y + c.y * LIVE.h, w: c.w * LIVE.w, h: c.h * LIVE.h }).collect();
    if out.len() < n {
        let (w, h) = (LIVE.w * 0.34, LIVE.h * 0.17);
        out.push(Cell { x: LIVE.x + LIVE.w - GUTTER - w, y: LIVE.y + LIVE.h - GUTTER - h, w, h });
    }
    out
}

/// Where a w by h picture goes to fill box `r` with this panel's zoom and pan.
pub fn cover(r: Cell, w: f64, h: f64, q: &Panel) -> Cell {
    let k = (r.w / w).max(r.h / h) * (q.zoom as f64 / 100.0).max(1.0);
    let (dw, dh) = (w * k, h * k);
    let pan = |p: i64| (p as f64 / 1000.0).clamp(-1.0, 1.0);
    Cell { x: r.x + (r.w - dw) / 2.0 + pan(q.pan_x) * (dw - r.w) / 2.0, y: r.y + (r.h - dh) / 2.0 + pan(q.pan_y) * (dh - r.h) / 2.0, w: dw, h: dh }
}

fn wrap_to(text: &str, width: f64, size: f64, face: Face, measure: Measure) -> (Vec<String>, f64) {
    let mut rows = vec![];
    let mut row = String::new();
    for w in text.split([' ', '\n']).filter(|w| !w.is_empty()) {
        let longer = joined(&row, w, " ");
        if !row.is_empty() && measure(&longer, face) * size > width {
            rows.push(std::mem::replace(&mut row, w.into()));
        } else {
            row = longer;
        }
    }
    if !row.is_empty() || rows.is_empty() {
        rows.push(row);
    }
    let widest = rows.iter().fold(0.0, |m: f64, r| m.max(measure(r, face) * size));
    (rows, widest)
}

/// The balloon a chained line joins: the last one by the same speaker, or else the one right before it.
pub fn chain_target(lines: &[Line], k: usize) -> Option<usize> {
    if !lines[k].is_speech() {
        return None;
    }
    let same = lines[..k].iter().rposition(|l| l.is_speech() && l.who == lines[k].who);
    same.or_else(|| k.checked_sub(1).filter(|j| lines[*j].is_speech()))
}

fn keep_in(x: f64, half: f64, from: f64, len: f64) -> f64 {
    if half * 2.0 >= len { from + len / 2.0 } else { x.clamp(from + half, from + len - half) }
}

/// Shapes every line of a panel in box `r`. A line whose design is not among `designs` has the usual look.
pub fn letters(lines: &[Line], r: Cell, designs: &[Design], measure: Measure) -> Vec<Letter> {
    let mut out: Vec<Letter> = vec![];
    for (k, l) in lines.iter().enumerate() {
        if l.is_note() || l.text.is_empty() {
            continue;
        }
        let p = place_of(lines, k);
        let sc = (p.size as f64 / 100.0).clamp(0.6, 1.6);
        let (x, y) = r.at(p.x, p.y);
        let text = l.text.replace('*', "");
        let look = designs.iter().find(|d| d.id == l.design && d.suits(l)).map(Design::tidy);
        let base = Letter {
            line: k,
            kind: LetterKind::Balloon,
            glow: false,
            x,
            y,
            rx: 0.0,
            ry: 0.0,
            size: 0.0,
            lead: 0.0,
            rows: vec![],
            tips: vec![],
            inward: false,
            joins: None,
            look: None,
            marks: vec![],
        };
        if let Some(d) = look.as_ref().filter(|_| l.is_sound()) {
            let size = 104.0 * sc * d.size as f64 / 100.0;
            let (marks, rx, ry) = strung(&text, d, size, measure);
            out.push(Letter { kind: LetterKind::Sound, rx, ry, size, lead: size, rows: vec![text], look, marks, ..base });
            continue;
        }
        if l.is_sound() {
            let hum = text != text.to_uppercase();
            let size = if hum { 60.0 } else { 104.0 } * sc;
            let w = measure(&text, Face::Sound) * size + if hum { size * 0.14 * text.graphemes(true).count() as f64 } else { 0.0 };
            let kind = if hum { LetterKind::Hum } else { LetterKind::Sound };
            out.push(Letter { kind, rx: w / 2.0 + 10.0, ry: size * 0.6, size, lead: size, rows: vec![text], ..base });
            continue;
        }
        if !l.is_speech() {
            let glow = l.how.starts_with("layer");
            let size = if glow { 62.0 } else { 44.0 } * sc;
            let (rows, w) = wrap_to(&text, (r.w * 0.6).min(640.0), size, Face::Caption, measure);
            let lead = size * 1.18;
            out.push(Letter { kind: LetterKind::Box, glow, rx: w / 2.0 + 28.0, ry: rows.len() as f64 * lead / 2.0 + 17.0, size, lead, rows, ..base });
            continue;
        }
        let face = look.as_ref().map_or(Face::Talk, Design::face);
        let sc = sc * look.as_ref().map_or(1.0, |d| d.size as f64 / 100.0);
        // A box is measured like a caption, an ellipse needs more room around its words.
        let boxed = look.as_ref().is_some_and(|d| d.shape == "box");
        let size = 40.0 * sc;
        let (lead, wide, pad) = if boxed { (size * 1.18, (r.w * 0.6).min(640.0), (28.0, 17.0)) } else { (48.0 * sc, (r.w * 0.46).min(520.0) * sc, (50.0 * sc, 34.0 * sc)) };
        let (rows, w) = wrap_to(&text, wide, size, face, measure);
        let rx = w / 2.0 + pad.0;
        let tall = rows.len() as f64 * lead;
        let mut ry = tall / 2.0 + pad.1;
        // Grows until every row, with a little room, is inside the ellipse.
        for (j, row) in rows.iter().enumerate().filter(|_| !boxed) {
            let ey = (lead * (j as f64 + 0.5) - tall / 2.0).abs() + lead * 0.45;
            let ex = (measure(row, face) * size / 2.0 + 14.0 * sc).min(rx * 0.97);
            let q = ex / rx;
            ry = ry.max(ey / (1.0 - q * q).sqrt());
        }
        // Placed by hand it may cross the gutter, but its words stay on the page. Otherwise it stays in the panel.
        let room = if l.place.is_none() { r } else { Cell { x: 0.0, y: 0.0, w: PAGE_W, h: PAGE_H } };
        // Someone out of the panel: the tail turns inward on the side nearer the border. Until it is placed by
        // hand, the balloon waits near that side.
        let off = ["off", "offscreen", "offpanel", "O.S"].iter().any(|w| has_word(&l.how, w));
        let left = x < r.x + r.w / 2.0;
        // A cloud's bumps would hide a notch, so its bubbles trail to the border instead.
        let cloud = look.as_ref().is_some_and(|d| d.shape == "cloud");
        let inward = off && p.tail == "auto" && !cloud;
        // Wider, so the notch does not touch the words.
        let rx = if inward { rx + 18.0 * sc } else { rx };
        let x = match (off && l.place.is_none(), left) {
            (false, _) => x,
            (true, true) => r.x + rx + OFF_GAP,
            (true, false) => r.x + r.w - rx - OFF_GAP,
        };
        let x = keep_in(x, rx + 24.0, room.x, room.w);
        let y = keep_in(y, ry + 24.0, room.y, room.h);
        // Bumps and spikes reach out, so the tail of such a balloon has further to go.
        let reach = look.as_ref().map_or(0.0, |d| if ["cloud", "burst", "electric"].contains(&d.shape.as_str()) { ry * 0.55 } else { 0.0 });
        // As deep as the room beside the words.
        let depth = if boxed { 22.0 } else { 42.0 * sc };
        let first = match p.tail.as_str() {
            "point" => Some(r.at(p.tip_x, p.tip_y)),
            "none" => None,
            _ if inward => Some((if left { x - rx + depth } else { x + rx - depth }, y)),
            // On the border, or just past a balloon that already crosses it.
            _ if off && left => Some((r.x.min(x - rx - 40.0), y + ry * 0.8)),
            _ if off => Some(((r.x + r.w).max(x + rx + 40.0), y + ry * 0.8)),
            _ => Some((x - rx * 0.42, y + ry + 58.0 + reach)),
        };
        let more = p.more.iter().take(p.tails().saturating_sub(1)).map(|t| r.at(t[0], t[1]));
        let tips = first.into_iter().chain(more).collect();
        let joins = chain_target(lines, k).filter(|_| p.chain).and_then(|j| out.iter().position(|o| o.line == j));
        out.push(Letter { x, y, rx, ry, size, lead, rows, tips, inward, joins, look, ..base });
    }
    out
}

/// Where a balloon goes when it is chained: tucked under the one it joins, so both share one outline.
pub fn chained_place(lines: &[Line], k: usize, r: Cell, designs: &[Design], measure: Measure) -> Place {
    let mut p = place_of(lines, k);
    p.chain = true;
    let ls = letters(lines, r, designs, measure);
    let find = |n: usize| ls.iter().find(|l| l.line == n);
    if let (Some(a), Some(b)) = (chain_target(lines, k).and_then(find), find(k)) {
        p.x = ((a.x + a.rx * 0.15 - r.x) / r.w * 1000.0) as i64;
        // Overlaps the bottom of the outline, but never the last row of words.
        let words = a.rows.len() as f64 * a.lead / 2.0;
        p.y = ((a.y + words + b.ry - r.y) / r.h * 1000.0 + 0.5) as i64;
    }
    p
}

impl Letter {
    /// The three corners of a balloon's tail.
    pub fn tail(&self, tip: Pt) -> [Pt; 3] {
        let a = ((tip.1 - self.y) / self.ry).atan2((tip.0 - self.x) / self.rx);
        let on = |a: f64| (self.x + self.rx * 0.9 * a.cos(), self.y + self.ry * 0.9 * a.sin());
        [on(a - 0.2), tip, on(a + 0.2)]
    }
    /// An outline of this balloon with the notch of an inward tail cut into it.
    pub fn bitten(&self, outline: Vec<Pt>) -> Vec<Pt> {
        let Some(&tip) = self.tips.first().filter(|_| self.inward) else { return outline };
        let angle = |p: &Pt| ((p.1 - self.y) / self.ry).atan2((p.0 - self.x) / self.rx);
        let at = angle(&tip);
        let near = |p: &Pt| {
            let d = (angle(p) - at).rem_euclid(std::f64::consts::TAU);
            d.min(std::f64::consts::TAU - d) < 0.3
        };
        // Starts outside the notch, so the points it replaces are one run.
        let Some(start) = outline.iter().position(|p| !near(p)) else { return outline };
        let mut out = vec![];
        let mut cut = false;
        for p in outline[start..].iter().chain(&outline[..start]) {
            if !near(p) {
                out.push(*p);
            } else if !cut {
                out.push(tip);
                cut = true;
            }
        }
        out
    }
    pub fn holds(&self, x: f64, y: f64) -> bool {
        (x - self.x).abs() <= self.rx && (y - self.y).abs() <= self.ry
    }
}
