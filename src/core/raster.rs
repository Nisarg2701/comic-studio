use super::Pt;

/// An RGBA picture to draw on.
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
    cover: Vec<f64>,
}

/// To a whole number from 0 to `max`.
pub fn whole(x: f64, max: usize) -> usize {
    (x.max(0.0) as usize).min(max)
}

struct Edge {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    dir: f64,
}

impl Canvas {
    pub fn new(w: usize, h: usize, color: u32) -> Canvas {
        let mut c = Canvas { w, h, px: vec![255; w * h * 4], cover: vec![0.0; w + 2] };
        c.rect(0.0, 0.0, w as f64, h as f64, color);
        c
    }

    fn blend(&mut self, at: usize, color: u32, a: f64) {
        let i = ((a * 256.0) as u32).min(256);
        for (p, shift) in self.px[at..at + 3].iter_mut().zip([16, 8, 0]) {
            *p = ((*p as u32 * (256 - i) + (color >> shift & 255) * i) >> 8) as u8;
        }
    }

    /// Fills an upright box, to the nearest pixel.
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: u32) {
        let (x0, x1) = (whole(x + 0.5, self.w), whole(x + w + 0.5, self.w));
        for r in whole(y + 0.5, self.h)..whole(y + h + 0.5, self.h) {
            for q in x0..x1 {
                self.blend((r * self.w + q) * 4, color, 1.0);
            }
        }
    }

    /// Fills closed loops with the nonzero rule. Edges are smoothed: four lines per pixel, exact across.
    pub fn fill(&mut self, loops: &[Vec<Pt>], color: u32) {
        self.shade(loops, 1.0, |_| color);
    }

    /// The same with a colour for each row of pixels, and `seen` from 0 for clear to 1 for solid.
    pub fn shade(&mut self, loops: &[Vec<Pt>], seen: f64, color: impl Fn(usize) -> u32) {
        let mut edges = vec![];
        let (mut top, mut low) = (f64::MAX, f64::MIN);
        for l in loops {
            for (i, a) in l.iter().enumerate() {
                let b = &l[(i + 1) % l.len()];
                // Edges above or below the page are never met. A huge word has millions of them.
                if a.1 == b.1 || a.1.max(b.1) <= 0.0 || a.1.min(b.1) >= self.h as f64 {
                    continue;
                }
                let e = if a.1 < b.1 { Edge { x0: a.0, y0: a.1, x1: b.0, y1: b.1, dir: 1.0 } } else { Edge { x0: b.0, y0: b.1, x1: a.0, y1: a.1, dir: -1.0 } };
                top = top.min(e.y0);
                low = low.max(e.y1);
                edges.push(e);
            }
        }
        if edges.is_empty() {
            return;
        }
        edges.sort_by(|a, b| a.y0.total_cmp(&b.y0));
        let mut live: Vec<usize> = vec![];
        let mut next = 0;
        let mut hits: Vec<Pt> = vec![];
        let wide = self.w as f64;
        for y in whole(top, self.h)..whole(low + 1.0, self.h) {
            let fy = y as f64;
            while next < edges.len() && edges[next].y0 < fy + 1.0 {
                live.push(next);
                next += 1;
            }
            let (mut min_x, mut max_x) = (self.w, 0);
            for s in 0..4 {
                let sy = fy + (s as f64 + 0.5) / 4.0;
                hits.clear();
                hits.extend(live.iter().map(|i| &edges[*i]).filter(|e| e.y0 <= sy && e.y1 > sy).map(|e| (e.x0 + (sy - e.y0) * (e.x1 - e.x0) / (e.y1 - e.y0), e.dir)));
                hits.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut wind = 0.0;
                for h in hits.windows(2) {
                    wind += h[0].1;
                    let (a, b) = (h[0].0.clamp(0.0, wide), h[1].0.clamp(0.0, wide));
                    if wind == 0.0 || b <= a {
                        continue;
                    }
                    let (ia, ib) = (a as usize, b as usize);
                    min_x = min_x.min(ia);
                    max_x = max_x.max(ib);
                    if ia == ib {
                        self.cover[ia] += (b - a) * 0.25;
                        continue;
                    }
                    self.cover[ia] += (ia as f64 + 1.0 - a) * 0.25;
                    self.cover[ia + 1..ib].iter_mut().for_each(|c| *c += 0.25);
                    self.cover[ib] += (b - ib as f64) * 0.25;
                }
            }
            if min_x <= max_x {
                let color = color(y);
                for q in min_x..(max_x + 1).min(self.w) {
                    if self.cover[q] > 0.0 {
                        self.blend((y * self.w + q) * 4, color, self.cover[q].min(1.0) * seen);
                    }
                }
                self.cover[min_x..=max_x].fill(0.0);
            }
            live.retain(|i| edges[*i].y1 > fy + 1.0);
        }
    }

    /// A line with round ends.
    pub fn stroke(&mut self, a: Pt, b: Pt, width: f64, color: u32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy).max(0.001);
        let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
        self.fill(&[vec![(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)]], color);
        if width > 2.0 {
            for p in [a, b] {
                self.fill(&[ellipse(p.0, p.1, width / 2.0, width / 2.0)], color);
            }
        }
    }
}

pub fn ellipse(x: f64, y: f64, rx: f64, ry: f64) -> Vec<Pt> {
    (0..72).map(|i| (i as f64 * 5.0).to_radians()).map(|a| (x + rx * a.cos(), y + ry * a.sin())).collect()
}
