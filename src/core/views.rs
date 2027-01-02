//! What an agent reads. The window's Agent view and the `show` command use these same functions.

use super::*;
use std::collections::HashMap;

/// Beat ids with their printed numbers.
pub type Numbers = HashMap<String, String>;

pub fn number_map(s: &Story) -> Numbers {
    s.beats.iter().map(|b| b.id.clone()).zip(s.numbers()).collect()
}

fn put_field(out: &mut String, name: &str, value: &str) {
    if !value.is_empty() {
        *out += &format!("{name}: {}\n", value.replace('\n', "\n  "));
    }
}

pub fn view_beat(s: &Story, i: usize, number: &str, cast: &[Character]) -> String {
    let b = &s.beats[i];
    let mut out = beat_md(b, number, true);
    put_field(&mut out, "notes", &b.notes);
    let here: Vec<&str> = cast.iter().filter(|c| appears(c, &b.characters, &b.lines, &b.action)).map(|c| c.id.as_str()).collect();
    put_field(&mut out, "present", &here.join(", "));
    out
}

/// A story with ids. `only` limits it to one section or beat (id or number); empty shows everything.
pub fn view_story(s: &Story, cast: &[Character], only: &str) -> String {
    let numbers = s.numbers();
    if !only.is_empty() && s.section_index(only).is_none() {
        return match s.find(only) {
            Ok(i) => view_beat(s, i, &numbers[i], cast),
            Err(_) => format!("Nothing here is called {only}.\n"),
        };
    }
    let mut out = format!("story: {}\nname: {}\n", s.id, s.name);
    put_field(&mut out, "title", &s.title);
    put_field(&mut out, "status", &s.status);
    out += &format!("beats: {}\n", s.beats.len());
    put_field(&mut out, "intro", &s.intro);
    let mut at = 0;
    for sec in &s.sections {
        let shown = only.is_empty() || only == sec.id;
        if shown {
            out += &format!("\n{} [{}] {}\n", if sec.level == 2 { "##" } else { "###" }, sec.id, sec.title.replace('\n', " / "));
        }
        while at < s.beats.len() && s.beats[at].section == sec.id {
            if shown {
                out.push('\n');
                out += &view_beat(s, at, &numbers[at], cast);
            }
            at += 1;
        }
    }
    out
}

fn view_place(p: &Place) -> String {
    let mut out = format!("{{at {},{} size {}", p.x, p.y, p.size);
    match p.tail.as_str() {
        "none" => out += " no tail",
        "point" => out += &format!(" tail to {},{}", p.tip_x, p.tip_y),
        _ if p.more.is_empty() => {}
        _ => out += " tail auto",
    }
    for t in p.more.iter().take(p.tails().saturating_sub(1)) {
        out += &format!(" and {},{}", t[0], t[1]);
    }
    if p.chain {
        out += " chained";
    }
    out + "}"
}

pub fn view_panel(s: &Script, i: usize, label: &str, numbers: &Numbers) -> String {
    let q = &s.panels[i];
    let mut out = format!("Panel {label} [{}]\n", q.id);
    put_field(&mut out, "shot", &q.shot);
    let bs: Vec<String> = q.beats.iter().map(|b| numbers.get(b).map_or(b.clone(), |n| format!("{n} [{b}]"))).collect();
    put_field(&mut out, "beats", &bs.join(", "));
    put_field(&mut out, "text", &q.text);
    put_field(&mut out, "ref", &q.reference);
    put_field(&mut out, "extra", &q.extra);
    if !q.image.is_empty() {
        out += &format!("image: {} zoom {} pan {},{}\n", q.image, q.zoom, q.pan_x, q.pan_y);
    }
    if !q.cutout.is_empty() {
        out += &format!("cutout: {}\n", q.cutout);
    }
    if !q.sketch.is_empty() {
        out += &format!("sketch: {} strokes\n", q.sketch.len());
    }
    for (k, l) in q.lines.iter().enumerate() {
        out += &format!("{}) {}", k + 1, l.show());
        if let Some(p) = &l.place {
            out += &format!(" {}", view_place(p));
        }
        if !l.design.is_empty() {
            out += &format!(" {{design {} [{}]}}", s.design(&l.design).map_or("gone", |d| &d.name), l.design);
        }
        if l.behind && l.is_sound() {
            out += " {behind figure}";
        }
        if l.crowded() {
            out += &format!(" (crowded: {} words)", count_words(&l.text));
        }
        out.push('\n');
    }
    out + &view_remarks(s, &q.id)
}

pub fn view_designs(list: &[Design]) -> String {
    let all: String = list.iter().map(|d| d.show() + "\n").collect();
    if all.is_empty() { "No designs yet: every sound and balloon has the usual look.\n".into() } else { all }
}

fn view_remarks(s: &Script, on: &str) -> String {
    let mut out = String::new();
    for r in s.remarks.iter().filter(|r| r.on == on) {
        out += &format!("remark [{}] {}: {}\n", r.id, if r.done { "done" } else { "open" }, r.text);
        if !r.reply.is_empty() {
            out += &format!("  reply: {}\n", r.reply);
        }
    }
    out
}

/// A script with ids, layouts and balloon places. `only` is a page or panel (id, `3` or `3.2`), or empty for all.
pub fn view_script(s: &Script, numbers: &Numbers, only: &str) -> String {
    let mut page = None;
    if only == "designs" {
        return view_designs(&s.designs);
    }
    if !only.is_empty() {
        if let Ok(p) = s.find_page(only) {
            page = Some(p);
        } else if let Ok(i) = s.find_panel(only) {
            return view_panel(s, i, &panel_label(s, i), numbers);
        } else {
            return format!("Nothing here is called {only}.\n");
        }
    }
    let mut out = format!("script: {}\nname: {}\n", s.key(), s.name);
    put_field(&mut out, "title", &s.title);
    out += &format!("pages: {}\npanels: {}\n", s.pages.len(), s.panels.len());
    if !s.designs.is_empty() {
        out += &format!("designs: {}\n", s.designs.len());
    }
    for (i, p) in s.pages.iter().enumerate().filter(|(i, _)| page.is_none_or(|p| p == *i)) {
        let on = s.panels_of(&p.id);
        out += &format!("\n# PAGE {} [{}]\n", i + 1, p.id);
        put_field(&mut out, "title", &p.title);
        put_field(&mut out, "layout", &p.layout);
        let (g, h) = default_grid(on.len());
        let grid = match (p.grid.is_empty(), p.rh.is_empty()) {
            (true, _) if g.is_empty() => String::new(),
            (true, _) => format!("{g} | rh {h} (automatic)"),
            (_, true) => p.grid.clone(),
            _ => format!("{} | rh {}", p.grid, p.rh),
        };
        put_field(&mut out, "grid", &grid);
        put_field(&mut out, "book", &p.book);
        put_field(&mut out, "lead", &p.lead);
        put_field(&mut out, "extra", &p.extra);
        if p.spread {
            out += "spread: starts a double page\n";
        }
        if p.gutter != "#ffffff" {
            put_field(&mut out, "gutter", &p.gutter);
        }
        out += &format!("words: {}\n", on.iter().map(|q| lines_words(&s.panels[*q].lines)).sum::<usize>());
        out += &view_remarks(s, &p.id);
        for (k, q) in on.iter().enumerate() {
            out.push('\n');
            out += &view_panel(s, *q, &format!("{}.{}", i + 1, k + 1), numbers);
        }
    }
    out
}

pub fn view_character(c: &Character) -> String {
    let mut out = format!("character: {}\nname: {}\n", c.id, c.name);
    put_field(&mut out, "title", &c.title);
    put_field(&mut out, "aliases", &c.aliases.join(", "));
    put_field(&mut out, "intro", &c.intro);
    for (i, p) in c.photos.iter().enumerate() {
        let caption = if p.caption.is_empty() { String::new() } else { format!(" ({})", p.caption) };
        out += &format!("photo {}: media/{}{caption}\n", i + 1, p.file);
    }
    for n in &c.sections {
        out += &format!("\n## [{}] {}\n{}\n", n.id, n.title, n.text);
    }
    out
}

/// Where a character appears in a story and its script.
pub fn view_appearances(s: &Story, scripts: &[Script], c: &Character) -> String {
    let mut out = String::new();
    let ns = s.numbers();
    let bs: Vec<&str> = beats_with(s, c).into_iter().map(|i| ns[i].as_str()).collect();
    if !bs.is_empty() {
        out += &format!("in {}, beats: {}\n", s.id, bs.join(", "));
    }
    for sc in scripts {
        let ps: Vec<String> = panels_with(sc, c).into_iter().map(|i| panel_label(sc, i)).collect();
        if !ps.is_empty() {
            out += &format!("in {}/{}, panels: {}\n", s.id, sc.id, ps.join(", "));
        }
    }
    out
}

/// `page.panel`, counted from 1.
pub fn panel_label(s: &Script, i: usize) -> String {
    let page = &s.panels[i].page;
    let k = s.panels[..i].iter().filter(|q| q.page == *page).count();
    format!("{}.{}", s.page_index(page).unwrap_or(0) + 1, k + 1)
}

pub fn view_diff(d: &[DiffLine]) -> String {
    let mut out = String::new();
    for run in d.chunk_by(|a, b| a.change == Change::Same && b.change == Change::Same) {
        match run[0].change {
            Change::Same => out += &format!("  ... {} lines the same\n", run.len()),
            Change::Added => out += &format!("+ {}\n", run[0].text),
            Change::Removed => out += &format!("- {}\n", run[0].text),
        }
    }
    out
}

/// The script as plain lines, for comparing two versions. They hold everything but ids and places; beats are
/// written as their printed numbers.
pub fn script_lines(s: &Script, numbers: &Numbers) -> Vec<String> {
    let mut out = vec![if s.title.is_empty() { "Untitled".into() } else { s.title.clone() }];
    out.extend(s.front.iter().cloned());
    if s.front.is_empty() {
        out.push(String::new());
    }
    fn field(out: &mut Vec<String>, name: &str, v: &str) {
        if !v.is_empty() {
            out.push(format!("{name}: {v}"));
        }
    }
    for (i, p) in s.pages.iter().enumerate() {
        out.push(format!("PAGE {}", i + 1));
        field(&mut out, "Title", &p.title);
        field(&mut out, "Layout", &p.layout);
        if !p.grid.is_empty() {
            out.push(if p.rh.is_empty() { format!("Grid: {}", p.grid) } else { format!("Grid: {} | rh {}", p.grid, p.rh) });
        }
        field(&mut out, "Book", &p.book);
        field(&mut out, "Lead", &p.lead);
        field(&mut out, "Extra", &p.extra);
        out.push(String::new());
        for (k, q) in s.panels_of(&p.id).into_iter().enumerate() {
            let q = &s.panels[q];
            out.push(format!("Panel {}", k + 1));
            field(&mut out, "Shot", &q.shot);
            field(&mut out, "Beats", &beat_names(&q.beats, numbers));
            out.extend(q.text.split('\n').filter(|l| !l.is_empty()).map(Into::into));
            field(&mut out, "Ref", &q.reference);
            field(&mut out, "Extra", &q.extra);
            for l in &q.lines {
                if l.is_note() {
                    out.push(format!("Note: {}", l.text));
                    continue;
                }
                if l.who.is_empty() {
                    out.push(format!("  {}", l.text));
                    continue;
                }
                out.push(String::new());
                out.push(if l.how.is_empty() { format!("{}:", l.who) } else { format!("{}: ({})", l.who, l.how) });
                if !l.text.is_empty() {
                    out.push(format!("  {}", l.text));
                }
            }
            out.push(String::new());
        }
    }
    out.extend(s.back.iter().cloned());
    out
}

/// Beats as their printed numbers, `12, 13`. One that matches no beat stays as typed.
pub fn beat_names(beats: &[String], numbers: &Numbers) -> String {
    beats.iter().map(|b| numbers.get(b).unwrap_or(b).as_str()).collect::<Vec<_>>().join(", ")
}
