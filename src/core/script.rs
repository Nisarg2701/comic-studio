use super::*;

impl Script {
    pub fn page_index(&self, id: &str) -> Option<usize> {
        self.pages.iter().position(|x| x.id == id)
    }
    pub fn panel_index(&self, id: &str) -> Option<usize> {
        self.panels.iter().position(|x| x.id == id)
    }
    /// `story/script`.
    pub fn key(&self) -> String {
        format!("{}/{}", self.story, self.id)
    }

    /// The panels of a page, as positions in `panels`.
    pub fn panels_of(&self, page: &str) -> Vec<usize> {
        (0..self.panels.len()).filter(|i| self.panels[*i].page == page).collect()
    }

    /// Finds a page by id or by number from 1.
    pub fn find_page(&self, key: &str) -> Res<usize> {
        let by_number = || key.parse::<usize>().ok()?.checked_sub(1).filter(|n| *n < self.pages.len());
        match self.page_index(key).or_else(by_number) {
            Some(i) => Ok(i),
            None => no_such(format!("page {key}")),
        }
    }

    /// Finds a panel by id or as `page.panel`, such as `3.2`.
    pub fn find_panel(&self, key: &str) -> Res<usize> {
        if let Some(i) = self.panel_index(key) {
            return Ok(i);
        }
        if let Some((p, n)) = key.split_once('.') {
            let on = self.panels_of(&self.pages[self.find_page(p)?].id);
            if let Some(i) = n.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|n| on.get(n)) {
                return Ok(*i);
            }
        }
        no_such(format!("panel {key}"))
    }

    pub fn normalize(&mut self) {
        let order: std::collections::HashMap<String, usize> = self.pages.iter().enumerate().rev().map(|(i, p)| (p.id.clone(), i)).collect();
        self.panels.retain(|q| order.contains_key(&q.page));
        self.panels.sort_by_key(|q| order[&q.page]);
    }

    pub fn add_page(&mut self, ids: &mut Ids, after: Option<usize>) -> String {
        let id = ids.next("p");
        let at = after.map_or(self.pages.len(), |i| i + 1);
        put(&mut self.pages, at, Page::new(&id));
        id
    }

    /// Removes a page and its panels.
    pub fn drop_page(&mut self, i: usize) {
        let id = self.pages.remove(i).id;
        self.panels.retain(|q| q.page != id);
    }

    /// Moves page `i` to position `to`; the pages between renumber themselves.
    pub fn move_page(&mut self, i: usize, to: usize) {
        let p = self.pages.remove(i);
        put(&mut self.pages, to, p);
        self.normalize();
    }

    /// Back to the usual layout, for when the number of panels changes.
    fn forget_grid(&mut self, page: usize) {
        if let Some(p) = self.pages.get_mut(page) {
            p.grid.clear();
            p.rh.clear();
        }
    }

    /// Adds an empty panel to page `page`, after panel `after` when given.
    pub fn add_panel(&mut self, ids: &mut Ids, page: usize, after: Option<usize>) -> String {
        let id = ids.next("q");
        let q = Panel::new(&id, &self.pages[page].id);
        let at = after.map_or(self.panels.len(), |i| i + 1);
        put(&mut self.panels, at, q);
        self.forget_grid(page);
        self.normalize();
        id
    }

    pub fn drop_panel(&mut self, i: usize) {
        let q = self.panels.remove(i);
        if let Some(p) = self.page_index(&q.page) {
            self.forget_grid(p);
        }
    }

    /// Moves a panel one place up or down, crossing to the next page at the edge.
    pub fn shift_panel(&mut self, i: usize, down: bool) -> usize {
        let next = if down { Some(i + 1).filter(|j| *j < self.panels.len()) } else { i.checked_sub(1) };
        if let Some(j) = next
            && self.panels[j].page == self.panels[i].page
        {
            self.panels.swap(i, j);
            return j;
        }
        let page = self.page_index(&self.panels[i].page).unwrap_or(0);
        let to = if down { Some(page + 1).filter(|p| *p < self.pages.len()) } else { page.checked_sub(1) };
        let Some(to) = to else { return i };
        self.panels[i].page = self.pages[to].id.clone();
        self.forget_grid(page);
        self.forget_grid(to);
        let id = self.panels[i].id.clone();
        self.normalize();
        self.panel_index(&id).unwrap_or(i)
    }

    /// Splits a panel: its text from byte `at` and its lines from `line` go to a new panel after it.
    pub fn split_panel(&mut self, ids: &mut Ids, i: usize, at: usize, line: usize) -> String {
        let page = self.page_index(&self.panels[i].page).unwrap_or(0);
        let id = self.add_panel(ids, page, Some(i));
        let q = &mut self.panels[i];
        let cut = floor_cut(&q.text, at);
        let k = line.min(q.lines.len());
        let lines = q.lines.split_off(k);
        let (text, beats) = (q.text[cut..].trim().to_string(), q.beats.clone());
        q.text = q.text[..cut].trim().into();
        let n = &mut self.panels[i + 1];
        n.text = text;
        n.lines = lines;
        n.beats = beats;
        id
    }

    /// Merges a panel into the one before it on the same page.
    pub fn merge_panel(&mut self, i: usize) -> Res<String> {
        if i == 0 || self.panels[i - 1].page != self.panels[i].page {
            return refuse("there is no panel before it on this page");
        }
        let q = self.panels[i].clone();
        let a = &mut self.panels[i - 1];
        a.text = joined(&a.text, &q.text, " ");
        a.lines.extend(q.lines);
        for b in q.beats {
            if !a.beats.contains(&b) {
                a.beats.push(b);
            }
        }
        if a.image.is_empty() {
            a.image = q.image;
            a.cutout = q.cutout;
            a.zoom = q.zoom;
            a.pan_x = q.pan_x;
            a.pan_y = q.pan_y;
        }
        let id = a.id.clone();
        self.drop_panel(i);
        Ok(id)
    }
}

/// A panel that starts as a copy of a beat. From then on the two are separate: changing one never changes the
/// other, and `beats` only remembers where the panel came from.
pub fn panel_from_beat(b: &Beat, id: &str, page: &str) -> Panel {
    let mut q = Panel::new(id, page);
    q.beats = vec![b.id.clone()];
    q.text = b.action.clone();
    q.lines = b.lines.clone();
    q
}

/// Lays a story out as a first draft: one panel per beat, at most `per_page` to a page, and a new page
/// whenever a section starts.
pub fn script_from_story(st: &Story, ids: &mut Ids, id: &str, name: &str, per_page: usize) -> Script {
    let mut s = Script::new(id, &st.id, name);
    s.title = st.name.clone();
    let max = per_page.clamp(1, 9);
    let (mut on, mut section) = (0, "");
    for b in &st.beats {
        if s.pages.is_empty() || on >= max || b.section != section {
            let mut p = Page::new(&ids.next("p"));
            if b.section != section
                && let Some(k) = st.section_index(&b.section)
            {
                p.title = st.sections[k].title.clone();
            }
            s.pages.push(p);
            on = 0;
            section = &b.section;
        }
        let q = panel_from_beat(b, &ids.next("q"), &s.pages[s.pages.len() - 1].id);
        s.panels.push(q);
        on += 1;
    }
    s
}

// ---- page layout ----

/// A box. For layouts its numbers are fractions of the page's live area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

fn letter(k: usize) -> char {
    (b'a' + (k % 26) as u8) as char
}

/// The layout a page gets when it has none of its own.
pub fn default_grid(n: usize) -> (String, String) {
    let (g, h) = match n {
        0 => ("", ""),
        1 => ("a", "1"),
        2 => ("a / b", "1, 1"),
        3 => ("a a / b c", "1.2, 1"),
        4 => ("a a / b c / d d", "1, 1, 1"),
        5 => ("a a / b c / d e", "1.2, 1, 1"),
        6 => ("a b / c d / e f", "1, 1, 1"),
        7 => ("a a a / b b c / d e e / f f g", "1, 1, 1, 1"),
        8 => ("a b / c d / e f / g h", "1, 1, 1, 1"),
        9 => ("a b c / d e f / g h i", "1, 1, 1"),
        _ => {
            let rows: Vec<String> = (0..n.div_ceil(3)).map(|r| (0..3).map(|c| letter((r * 3 + c).min(n - 1)).to_string()).collect::<Vec<_>>().join(" ")).collect();
            return (rows.join(" / "), vec!["1"; rows.len()].join(", "));
        }
    };
    (g.into(), h.into())
}

/// The layouts offered for `n` panels, the usual one first.
pub fn grid_choices(n: usize) -> Vec<(String, String)> {
    let more: &[(&str, &str)] = match n {
        2 => &[("a b", "1"), ("a / b", "2, 1"), ("a / b", "0.6, 2")],
        3 => &[("a / b / c", "1, 1, 1"), ("a b / c c", "1, 1.4"), ("a b / a c", "1, 1"), ("a / b / c", "0.7, 2, 0.7")],
        4 => &[("a b / c d", "1, 1"), ("a / b / c / d", "1, 1, 1, 1"), ("a a a / b c d", "1.6, 1"), ("a b c / d d d", "1, 1.6")],
        5 => &[("a b / c c / d e", "1, 1.3, 1"), ("a a b / c d d / e e e", "1.1, 1, 0.9"), ("a b c / d d e", "1, 1.4"), ("a / b / c / d / e", "1, 1, 1, 1, 1")],
        6 => &[("a a b / c c d / e f f", "1, 1, 1"), ("a b c / d e f", "1, 1"), ("a a / b c / d e / f f", "1, 1, 1, 1.2")],
        7 => &[("a b / c d / e f / g g", "1, 1, 1, 1.2"), ("a a / b c / d e / f g", "1.3, 1, 1, 1")],
        8 => &[("a a a / b c d / e f f / g g h", "1.2, 1, 1, 1")],
        9 => &[("a b c / d d e / f g g / h i i", "1, 1, 1, 1")],
        _ => &[],
    };
    let mut out = vec![default_grid(n)];
    out.extend(more.iter().map(|(g, h)| (g.to_string(), h.to_string())));
    out
}

fn grid_rows(g: &str) -> Vec<Vec<&str>> {
    g.split('/').map(|r| r.split_whitespace().collect::<Vec<_>>()).filter(|r| !r.is_empty()).collect()
}

/// What is wrong with a grid for `n` panels, or `None`.
pub fn grid_fault(grid: &str, rh: &str, n: usize) -> Option<String> {
    if grid.is_empty() {
        return None;
    }
    let rows = grid_rows(grid);
    let mut seen: Vec<&str> = vec![];
    for r in &rows {
        if r.len() != rows[0].len() {
            return Some("rows of the grid have different lengths".into());
        }
        for c in r {
            if c.len() != 1 || !c.as_bytes()[0].is_ascii_lowercase() {
                return Some("grid letters are single, a to z".into());
            }
            if !seen.contains(c) {
                seen.push(c);
            }
        }
    }
    if seen.len() != n {
        return Some(format!("the grid has {} boxes for {n} panels", seen.len()));
    }
    for k in 0..n {
        let c = letter(k).to_string();
        let Some((x0, x1, y0, y1)) = cell_span(&rows, &c) else { return Some("grid letters must run from a without gaps".into()) };
        if rows[y0..=y1].iter().any(|r| r[x0..=x1].iter().any(|q| *q != c)) {
            return Some(format!("box {c} is not a rectangle"));
        }
    }
    let hs = heights(rh, 0);
    if !rh.is_empty() && hs.len() != rows.len() {
        return Some(format!("rh has {} heights for {} rows", hs.len(), rows.len()));
    }
    None
}

/// First and last column, first and last row of a letter.
fn cell_span(rows: &[Vec<&str>], c: &str) -> Option<(usize, usize, usize, usize)> {
    let mut at: Option<(usize, usize, usize, usize)> = None;
    for (y, r) in rows.iter().enumerate() {
        for (x, q) in r.iter().enumerate() {
            if *q == c {
                let (a, b, d, e) = at.unwrap_or((x, x, y, y));
                at = Some((a.min(x), b.max(x), d.min(y), e.max(y)));
            }
        }
    }
    at
}

/// Row heights. With `rows` set there is always one for each.
fn heights(rh: &str, rows: usize) -> Vec<f64> {
    let out: Vec<f64> = rh.replace(',', " ").split_whitespace().map(|p| p.parse().ok().filter(|h| *h > 0.01 && *h < 100.0).unwrap_or(1.0)).collect();
    if rows > 0 && out.len() != rows { vec![1.0; rows] } else { out }
}

/// Boxes for `n` panels, in panel order. A broken grid falls back to the default for that many panels.
/// `gx` and `gy` are the gutters as fractions of the live area.
pub fn layout(p: &Page, n: usize, gx: f64, gy: f64) -> Vec<Cell> {
    if n == 0 {
        return vec![];
    }
    let own = !p.grid.is_empty() && grid_fault(&p.grid, &p.rh, n).is_none();
    let usual = default_grid(n);
    let (grid, rh) = if own { (&p.grid, &p.rh) } else { (&usual.0, &usual.1) };
    let rows = grid_rows(grid);
    let hs = heights(rh, rows.len());
    let total: f64 = hs.iter().sum();
    let cols = rows[0].len() as f64;
    let cw = (1.0 - gx * (cols - 1.0)) / cols;
    let free = 1.0 - gy * (rows.len() - 1) as f64;
    let mut ys = vec![];
    let mut y = 0.0;
    for h in &hs {
        ys.push(y);
        y += free * h / total + gy;
    }
    (0..n)
        .map(|k| {
            let Some((x0, x1, y0, y1)) = cell_span(&rows, &letter(k).to_string()) else { return Cell { x: 0.0, y: 0.0, w: 0.0, h: 0.0 } };
            let across = (x1 - x0) as f64;
            Cell { x: x0 as f64 * (cw + gx), y: ys[y0], w: (across + 1.0) * cw + across * gx, h: ys[y1] + free * hs[y1] / total - ys[y0] }
        })
        .collect()
}

/// Where a line goes until it is moved: the same places the author's reader uses.
pub fn default_place(lines: &[Line], k: usize) -> Place {
    if lines[k].is_sound() {
        return Place::at(500, 800);
    }
    if lines[k].how == "layer-gold" || lines[k].who == "CARD" {
        return Place { size: 140, ..Place::at(786, 948) };
    }
    let n = lines[..k].iter().filter(|l| !l.is_sound() && !l.is_note()).count() as i64;
    Place::at(if n % 2 == 0 { 300 } else { 680 }, (160 + 220 * n).min(900))
}

/// Where a line is now, by hand or by itself.
pub fn place_of(lines: &[Line], k: usize) -> Place {
    lines[k].place.clone().unwrap_or_else(|| default_place(lines, k))
}

/// Groups pages the way they face each other: page 1 alone on the right, then pairs. A `spread` page
/// always starts on the left, with a blank before it if needed.
pub fn facing(s: &Script) -> Vec<(Option<usize>, Option<usize>)> {
    let mut out = vec![];
    let Some(first) = s.pages.first() else { return out };
    let mut i = 0;
    if !first.spread {
        out.push((None, Some(0)));
        i = 1;
    }
    while i < s.pages.len() {
        let pairs = s.pages.get(i + 1).is_some_and(|n| !n.spread || s.pages[i].spread);
        out.push((Some(i), pairs.then_some(i + 1)));
        i += if pairs { 2 } else { 1 };
    }
    out
}

// ---- word counts ----

pub struct Crowded {
    pub panel: String,
    pub words: usize,
    pub why: &'static str,
}

/// Balloons, panels and pages with more words than a reader can take in comfortably.
pub fn crowded(s: &Script) -> Vec<Crowded> {
    let mut out = vec![];
    for q in &s.panels {
        for l in q.lines.iter().filter(|l| l.crowded()) {
            out.push(Crowded { panel: q.id.clone(), words: count_words(&l.text), why: "balloon" });
        }
        let words = lines_words(&q.lines);
        if words > PANEL_WORDS {
            out.push(Crowded { panel: q.id.clone(), words, why: "panel" });
        }
    }
    for p in &s.pages {
        let on = s.panels_of(&p.id);
        let words = on.iter().map(|i| lines_words(&s.panels[*i].lines)).sum();
        if words > PAGE_WORDS {
            out.push(Crowded { panel: s.panels[on[0]].id.clone(), words, why: "page" });
        }
    }
    out
}

impl Line {
    /// More words than one balloon should hold.
    pub fn crowded(&self) -> bool {
        !self.is_sound() && !self.is_note() && count_words(&self.text) > BALLOON_WORDS
    }
}

// ---- comparing versions ----

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Same,
    Added,
    Removed,
}
#[derive(Clone, Debug, PartialEq)]
pub struct DiffLine {
    pub change: Change,
    pub text: String,
}

/// Longest common subsequence over lines, after trimming the equal start and end.
pub fn diff_lines(a: &[String], b: &[String]) -> Vec<DiffLine> {
    let line = |change, text: &String| DiffLine { change, text: text.clone() };
    let lo = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let end = a[lo..].iter().rev().zip(b[lo..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (ma, mb) = (&a[lo..a.len() - end], &b[lo..b.len() - end]);
    let mut out: Vec<DiffLine> = a[..lo].iter().map(|t| line(Change::Same, t)).collect();
    let (n, m) = (ma.len(), mb.len());
    let (mut x, mut y) = (0, 0);
    // shortcut: the table is n times m, so two scripts that differ over more than 4 million line pairs are shown as removed then added; use a linear-space method if that ever happens
    if n * m <= 4_000_000 {
        let w = m + 1;
        let mut t = vec![0u32; (n + 1) * w];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                t[i * w + j] = if ma[i] == mb[j] { t[(i + 1) * w + j + 1] + 1 } else { t[(i + 1) * w + j].max(t[i * w + j + 1]) };
            }
        }
        while x < n && y < m {
            if ma[x] == mb[y] {
                out.push(line(Change::Same, &ma[x]));
                x += 1;
                y += 1;
            } else if t[(x + 1) * w + y] >= t[x * w + y + 1] {
                out.push(line(Change::Removed, &ma[x]));
                x += 1;
            } else {
                out.push(line(Change::Added, &mb[y]));
                y += 1;
            }
        }
    }
    out.extend(ma[x..].iter().map(|t| line(Change::Removed, t)));
    out.extend(mb[y..].iter().map(|t| line(Change::Added, t)));
    out.extend(a[a.len() - end..].iter().map(|t| line(Change::Same, t)));
    out
}
