use super::*;

/// Reads a character sheet written in Markdown: `# Title`, a few opening lines, then `## headings`.
pub fn character_from_md(md: &str, id: &str, name: &str) -> Character {
    let mut ids = Ids::of(md);
    let mut c = Character::new(id, name);
    for l in md.replace("\r\n", "\n").split('\n') {
        if let Some(t) = l.strip_prefix("# ")
            && c.title.is_empty()
            && c.sections.is_empty()
        {
            c.title = t.trim().into();
            continue;
        }
        if let Some(t) = l.strip_prefix("## ") {
            c.sections.push(Note { id: ids.next("n"), title: t.trim().into(), text: String::new() });
            continue;
        }
        let into = c.sections.last_mut().map_or(&mut c.intro, |n| &mut n.text);
        into.push_str(l);
        into.push('\n');
    }
    c.intro = trim_lines(&c.intro);
    for n in &mut c.sections {
        n.text = trim_lines(&n.text);
    }
    c
}

/// Drops blank lines at both ends and keeps everything between.
pub fn trim_lines(s: &str) -> String {
    s.trim_start_matches('\n').trim_end_matches(['\n', ' ']).into()
}

pub fn character_to_md(c: &Character) -> String {
    let mut out = format!("# {}\n", if c.title.is_empty() { &c.name } else { &c.title });
    if !c.intro.is_empty() {
        out += &format!("\n{}\n", c.intro);
    }
    for n in &c.sections {
        out += &format!("\n## {}\n\n{}\n", n.title, n.text);
    }
    out
}

/// Whether `name` stands in `text` as a word of its own, in any case.
pub fn has_word(text: &str, name: &str) -> bool {
    let wordy = |c: Option<&u8>| c.is_some_and(|c| c.is_ascii_alphanumeric() || *c >= 128);
    let b = text.as_bytes();
    let mut from = 0;
    while !name.is_empty()
        && let Some(at) = find_fold(text, name, from)
    {
        if !wordy(at.checked_sub(1).and_then(|i| b.get(i))) && !wordy(b.get(at + name.len())) {
            return true;
        }
        from = at + 1;
    }
    false
}

/// Whether a character is in a beat or panel: named by hand, speaking, or mentioned in the action.
pub fn appears(c: &Character, by_hand: &[String], lines: &[Line], action: &str) -> bool {
    by_hand.contains(&c.id)
        || std::iter::once(&c.name).chain(&c.aliases).filter(|n| !n.is_empty()).any(|n| {
            let up = n.to_uppercase();
            lines.iter().any(|l| l.who == up) || has_word(action, n)
        })
}

/// Positions of the beats a character is in.
pub fn beats_with(s: &Story, c: &Character) -> Vec<usize> {
    (0..s.beats.len()).filter(|i| appears(c, &s.beats[*i].characters, &s.beats[*i].lines, &s.beats[*i].action)).collect()
}

pub fn panels_with(s: &Script, c: &Character) -> Vec<usize> {
    (0..s.panels.len()).filter(|i| appears(c, &[], &s.panels[*i].lines, &s.panels[*i].text)).collect()
}
