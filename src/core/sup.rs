//! Superscript text: the layout the author's scripts use inside a .sup file.

use super::*;
use serde_json::Value;
use std::collections::HashMap;

/// What each line of a .sup is, by its text, as Superscript itself decides it.
#[derive(Clone, Copy, PartialEq)]
pub enum SupKind {
    Front,
    Blank,
    Page,
    Panel,
    Section,
    Speech,
    Speaker,
    Plain,
}

/// `PAGE 3`, `Panels 2.`: a line that is only the word and its number.
fn numbered(l: &str, word: &str) -> bool {
    let up = l.trim().to_uppercase();
    let Some(rest) = up.strip_prefix(word) else { return false };
    let rest = rest.strip_prefix('S').unwrap_or(rest).trim_start_matches(' ');
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    (1..=6).contains(&digits) && rest[digits..].trim_matches(|c| " .-0123456789".contains(c)).is_empty()
}

/// `NAME:` or `Name: (modifier)` with nothing after it: the name, and the modifier.
fn speaker(l: &str) -> Option<(&str, &str)> {
    let s = l.trim();
    if s.is_empty() || l.starts_with(' ') {
        return None;
    }
    if let Some(name) = s.strip_suffix(':') {
        return (!name.contains(':')).then_some((name.trim(), ""));
    }
    let (name, how) = s.split_once(':').filter(|(n, _)| !n.is_empty())?;
    Some((name.trim(), how.trim().strip_prefix('(')?.strip_suffix(')')?))
}

pub fn sup_kind(l: &str, front: bool) -> SupKind {
    if front {
        SupKind::Front
    } else if l.trim().is_empty() {
        SupKind::Blank
    } else if numbered(l, "PAGE") {
        SupKind::Page
    } else if numbered(l, "PANEL") {
        SupKind::Panel
    } else if l.starts_with("# ") && l.len() > 2 {
        SupKind::Section
    } else if l.starts_with("  ") || l.starts_with('\t') {
        SupKind::Speech
    } else if speaker(l).is_some() {
        SupKind::Speaker
    } else {
        SupKind::Plain
    }
}

/// The script as Superscript text lines. Beat ids are written as their printed numbers.
pub fn sup_lines(s: &Script, numbers: &Numbers) -> Vec<String> {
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
            out.extend(q.text.split('\n').filter(|l| !l.is_empty()).map(plain));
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

/// Keeps a description from reading as a heading or a speaker.
fn plain(l: &str) -> String {
    match sup_kind(l, false) {
        SupKind::Page | SupKind::Panel | SupKind::Section => format!("({l})"),
        SupKind::Speaker => format!("{l}."),
        SupKind::Speech => l.trim().into(),
        _ => l.into(),
    }
}

/// Reads Superscript text. `beats` turns printed beat numbers into beat ids.
pub fn sup_parse(lines: &[String], beats: &HashMap<String, String>, ids: &mut Ids, id: &str, story: &str, name: &str) -> Script {
    let mut s = Script::new(id, story, name);
    let first = lines.iter().position(|l| numbered(l, "PAGE")).unwrap_or(lines.len());
    if first > 0 {
        s.title = lines[0].clone();
        s.front = lines[1..first].to_vec();
    }
    let mut talking = false;
    let mut in_panel = false;
    for (i, l) in lines.iter().enumerate().skip(first) {
        let kind = sup_kind(l, false);
        match kind {
            SupKind::Section => {
                s.back = lines[i..].to_vec();
                break;
            }
            SupKind::Blank => continue,
            SupKind::Page => {
                s.pages.push(Page::new(&ids.next("p")));
                (talking, in_panel) = (false, false);
                continue;
            }
            SupKind::Panel => {
                let page = s.pages.last().expect("reading starts at a page").id.clone();
                s.panels.push(Panel::new(&ids.next("q"), &page));
                (talking, in_panel) = (false, true);
                continue;
            }
            _ => {}
        }
        let t = l.trim();
        if !in_panel {
            let p = s.pages.last_mut().expect("reading starts at a page");
            if let Some(v) = field(t, "Title") {
                p.title = v
            } else if let Some(v) = field(t, "Layout") {
                p.layout = v
            } else if let Some(v) = field(t, "Grid") {
                let (g, h) = v.split_once('|').unwrap_or((&v, ""));
                let h = h.trim();
                p.grid = g.trim().into();
                p.rh = h.strip_prefix("rh").unwrap_or(h).trim().into();
            } else if let Some(v) = field(t, "Book") {
                p.book = v
            } else if let Some(v) = field(t, "Extra") {
                p.extra = v
            } else {
                p.lead = joined(&p.lead, &field(t, "Lead").unwrap_or(t.into()), " ")
            }
            continue;
        }
        let q = s.panels.last_mut().expect("in a panel");
        if kind == SupKind::Speech
            && talking
            && let Some(last) = q.lines.last_mut()
        {
            last.text = joined(&last.text, t, " ");
            continue;
        }
        talking = false;
        if let Some(v) = field(t, "Shot") {
            q.shot = v
        } else if let Some(v) = field(t, "Ref") {
            q.reference = v
        } else if let Some(v) = field(t, "Extra") {
            q.extra = v
        } else if let Some(v) = field(t, "Note") {
            q.lines.push(Line::new("NOTE", "", &v))
        } else if let Some(v) = field(t, "Beats") {
            q.beats.extend(v.split(',').map(str::trim).filter(|n| !n.is_empty()).map(|n| beats.get(n).cloned().unwrap_or(n.into())))
        } else if let Some((who, how)) = speaker(l) {
            q.lines.push(Line::new(who, how, ""));
            talking = true;
        } else {
            q.text = joined(&q.text, t, "\n")
        }
    }
    s
}

fn field(t: &str, name: &str) -> Option<String> {
    let v = t.strip_prefix(name)?.strip_prefix(':')?.trim();
    (!v.is_empty()).then(|| v.into())
}

/// The .sup's script.json for these lines: a Quill delta with the marks Superscript gives each kind of line.
pub fn sup_delta(lines: &[String]) -> String {
    let mut ops: Vec<String> = vec![];
    let mut text = String::new();
    let mut front = true;
    for l in lines {
        front = front && !numbered(l, "PAGE");
        text += l;
        let mark = match sup_kind(l, front) {
            SupKind::Front => r#"{"frontmatter": "true"}"#,
            SupKind::Page => r#"{"header": 1}"#,
            SupKind::Panel => r#"{"header": 2}"#,
            SupKind::Section => r#"{"header": 1, "offpage": true}"#,
            SupKind::Speech => r#"{"blockquote": true}"#,
            SupKind::Speaker => r#"{"header": 3}"#,
            SupKind::Blank | SupKind::Plain => {
                text.push('\n');
                continue;
            }
        };
        if !text.is_empty() {
            ops.push(format!("{{\"insert\": {}}}", encode(&text)));
            text.clear();
        }
        ops.push(format!("{{\"attributes\": {mark}, \"insert\": \"\\n\"}}"));
    }
    if !text.is_empty() {
        ops.push(format!("{{\"insert\": {}}}", encode(&text)));
    }
    format!("{{\"comments\": [], \"delta\": {{\"ops\": [{}]}}}}", ops.join(", "))
}

/// The text lines held in a .sup's script.json.
pub fn sup_text(json: &str) -> Res<Vec<String>> {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return refuse("script.json is not valid JSON") };
    let Some(ops) = v.pointer("/delta/ops").and_then(Value::as_array) else { return refuse("script.json has no text") };
    let text: String = ops.iter().filter_map(|op| op.get("insert")?.as_str()).collect();
    let mut lines: Vec<String> = text.replace("\r\n", "\n").split('\n').map(Into::into).collect();
    // Quill always ends with one line break, which is not a line of its own.
    if lines.len() > 1 && lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    Ok(lines)
}
