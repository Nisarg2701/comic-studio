use super::*;
use serde::Serialize;
use std::collections::HashSet;

/// Something the author may want to look at. `level` is `error` (a tool may trip over it) or `look`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Issue {
    pub level: &'static str,
    pub doc: String,
    pub at: String,
    pub text: String,
}

struct Report {
    doc: String,
    out: Vec<Issue>,
}

impl Report {
    fn add(&mut self, level: &'static str, at: impl Into<String>, text: impl Into<String>) {
        self.out.push(Issue { level, doc: self.doc.clone(), at: at.into(), text: text.into() });
    }
    fn twice<'a>(&mut self, ids: impl Iterator<Item = &'a String>) {
        let mut seen = HashSet::new();
        for id in ids {
            if !seen.insert(id) {
                self.add("error", id, "two things have this id");
            }
        }
    }
    fn lines(&mut self, lines: &[Line], at: &str) {
        for l in lines.iter().filter(|l| l.is_speech() && has_dash(&l.text)) {
            self.add("look", at, format!("a dash in dialogue: {}", l.show()));
        }
    }
}

/// The author's rule: no dashes in dialogue. A hyphen inside a word is fine.
pub fn has_dash(s: &str) -> bool {
    ["\u{2014}", "\u{2013}", "--", " - "].iter().any(|d| s.contains(d)) || s.ends_with('-')
}

pub fn check_story(s: &Story, cast: &[String]) -> Vec<Issue> {
    let mut r = Report { doc: s.id.clone(), out: vec![] };
    r.twice(s.sections.iter().map(|x| &x.id).chain(s.beats.iter().map(|b| &b.id)));
    let ns = s.numbers();
    let mut seen = HashSet::new();
    for (b, n) in s.beats.iter().zip(&ns) {
        if s.section_index(&b.section).is_none() {
            r.add("error", &b.id, format!("belongs to a section that does not exist: {}", b.section));
        }
        if !seen.insert(n) {
            r.add("error", &b.id, format!("beat number {n} is used twice"));
        }
        if b.action.is_empty() && b.lines.is_empty() && !b.silent {
            r.add("look", n, "an empty beat");
        }
        for c in b.characters.iter().filter(|c| !cast.contains(c)) {
            r.add("error", n, format!("names a character with no sheet: {c}"));
        }
        r.lines(&b.lines, n);
    }
    r.out
}

/// `media` lists the pictures that exist.
pub fn check_script(s: &Script, story: &Story, media: &[String]) -> Vec<Issue> {
    let mut r = Report { doc: s.key(), out: vec![] };
    let ids: Vec<&String> =
        s.pages.iter().map(|x| &x.id).chain(s.panels.iter().map(|x| &x.id)).chain(s.remarks.iter().map(|x| &x.id)).chain(s.designs.iter().map(|x| &x.id)).collect();
    r.twice(ids.iter().copied());
    for (i, p) in s.pages.iter().enumerate() {
        let at = (i + 1).to_string();
        let n = s.panels_of(&p.id).len();
        if n == 0 {
            r.add("look", &at, "a page with no panels");
        }
        if let Some(why) = grid_fault(&p.grid, &p.rh, p.in_grid(n)) {
            r.add("error", &at, why);
        }
        if hex_color(&p.gutter).is_none() {
            r.add("error", &at, "the gutter colour is not like #ffffff");
        }
    }
    for (i, q) in s.panels.iter().enumerate() {
        if s.page_index(&q.page).is_none() {
            r.add("error", &q.id, "belongs to a page that does not exist");
            continue;
        }
        let at = panel_label(s, i);
        for b in q.beats.iter().filter(|b| story.beat_index(b).is_none()) {
            r.add(if b.starts_with("b-") { "error" } else { "look" }, &at, format!("points at a beat that is not in the story: {b}"));
        }
        if !q.image.is_empty() && !media.contains(&q.image) {
            r.add("error", &at, format!("its picture is missing: {}", q.image));
        }
        if !q.cutout.is_empty() && !media.contains(&q.cutout) {
            r.add("error", &at, format!("its cut-out is missing: {}", q.cutout));
        }
        for l in q.lines.iter().filter(|l| !l.design.is_empty() && s.design(&l.design).is_none()) {
            r.add("look", &at, format!("uses a design that is gone, so it has the usual look: {}", l.design));
        }
        r.lines(&q.lines, &at);
    }
    for d in &s.designs {
        if [&d.letters, &d.edge, &d.fill, &d.shadow].into_iter().any(|c| !c.is_empty() && hex_color(c).is_none()) {
            r.add("error", &d.id, "a colour is not like #ffffff");
        }
    }
    for x in s.remarks.iter().filter(|x| !ids.contains(&&x.on)) {
        r.add("look", &x.id, "a remark on something that is gone");
    }
    for c in crowded(s) {
        r.add("look", panel_label(s, s.panel_index(&c.panel).unwrap_or(0)), format!("{} words in one {}", c.words, c.why));
    }
    r.out
}

/// `#rrggbb` as a number.
pub fn hex_color(s: &str) -> Option<u32> {
    let h = s.strip_prefix('#')?;
    (h.len() == 6 && h.bytes().all(|c| c.is_ascii_hexdigit())).then(|| u32::from_str_radix(h, 16).ok())?
}

#[derive(Clone, Debug, Serialize)]
pub struct Hit {
    pub doc: String,
    pub at: String,
    pub id: String,
    pub text: String,
}

/// Beats whose action, dialogue or notes hold `q`, in any case.
pub fn search_story(s: &Story, q: &str) -> Vec<Hit> {
    let ns = s.numbers();
    let mut out = vec![];
    for (b, n) in s.beats.iter().zip(ns) {
        let text = format!("{}\n{}\n{}", b.action, show_lines(&b.lines), b.notes);
        if find_fold(&text, q, 0).is_some() {
            out.push(Hit { doc: s.id.clone(), at: n, id: b.id.clone(), text: trim_lines(&text) });
        }
    }
    out
}

pub fn search_script(s: &Script, q: &str) -> Vec<Hit> {
    let mut out = vec![];
    for (i, p) in s.panels.iter().enumerate() {
        let text = format!("{}\n{}\n{}", p.shot, p.text, show_lines(&p.lines));
        if find_fold(&text, q, 0).is_some() {
            out.push(Hit { doc: s.key(), at: panel_label(s, i), id: p.id.clone(), text: trim_lines(&text) });
        }
    }
    out
}

pub fn search_character(c: &Character, q: &str) -> Vec<Hit> {
    let doc = format!("@{}", c.id);
    let mut out = vec![];
    if find_fold(&format!("{}\n{}\n{}", c.name, c.title, c.intro), q, 0).is_some() {
        out.push(Hit { doc: doc.clone(), at: "sheet".into(), id: c.id.clone(), text: c.title.clone() });
    }
    for n in &c.sections {
        if find_fold(&format!("{}\n{}", n.title, n.text), q, 0).is_some() {
            out.push(Hit { doc: doc.clone(), at: n.title.clone(), id: n.id.clone(), text: n.text.clone() });
        }
    }
    out
}
