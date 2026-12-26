use super::*;
use std::collections::HashMap;

impl Story {
    pub fn section_index(&self, id: &str) -> Option<usize> {
        self.sections.iter().position(|x| x.id == id)
    }
    pub fn beat_index(&self, id: &str) -> Option<usize> {
        self.beats.iter().position(|x| x.id == id)
    }

    /// The printed number of every beat, in order: `12`, `I3`.
    pub fn numbers(&self) -> Vec<String> {
        let mut out = Vec::with_capacity(self.beats.len());
        let mut last: HashMap<&str, u64> = HashMap::new();
        let (mut current, mut prefix) = ("", "");
        for (i, b) in self.beats.iter().enumerate() {
            let mut next = 0;
            if b.section != current || i == 0 {
                current = &b.section;
                prefix = "";
                if let Some(k) = self.section_index(current) {
                    prefix = &self.sections[k].prefix;
                    next = self.sections[k].start;
                }
            }
            if next == 0 {
                next = last.get(prefix).copied().unwrap_or(0).saturating_add(1);
            }
            last.insert(prefix, next);
            out.push(format!("{prefix}{next}"));
        }
        out
    }

    /// Finds a beat by id or by printed number.
    pub fn find(&self, key: &str) -> Res<usize> {
        let up = key.to_uppercase();
        match self.beat_index(key).or_else(|| self.numbers().iter().position(|n| *n == up)) {
            Some(i) => Ok(i),
            None => no_such(format!("beat {key}")),
        }
    }

    /// Keeps beats grouped in the order of their sections, without changing the order inside one.
    pub fn normalize(&mut self) {
        let order: HashMap<String, usize> = self.sections.iter().enumerate().rev().map(|(i, s)| (s.id.clone(), i)).collect();
        self.beats.sort_by_key(|b| order.get(&b.section).copied().unwrap_or(usize::MAX));
    }

    /// Adds an empty beat after beat `at`, or at the end of `section` when `at` is `None`.
    pub fn add(&mut self, ids: &mut Ids, at: Option<usize>, section: &str) -> String {
        let id = ids.next("b");
        if let Some(i) = at {
            let section = self.beats[i].section.clone();
            put(&mut self.beats, i + 1, Beat { id: id.clone(), section, ..Default::default() });
            return id;
        }
        if self.sections.is_empty() {
            self.sections.push(Section::new(ids.next("s"), 3, "PART 1"));
        }
        let section = if section.is_empty() { self.sections[self.sections.len() - 1].id.clone() } else { section.into() };
        self.beats.push(Beat { id: id.clone(), section, ..Default::default() });
        self.normalize();
        id
    }

    /// Splits beat `i`: action from byte `at` and dialogue from line `line` move to a new beat after it.
    pub fn split(&mut self, ids: &mut Ids, i: usize, at: usize, line: usize) -> String {
        let b = &mut self.beats[i];
        let cut = floor_cut(&b.action, at);
        let k = line.min(b.lines.len());
        let rest = b.lines.split_off(k);
        let id = ids.next("b");
        let next = Beat {
            id: id.clone(),
            section: b.section.clone(),
            action: b.action[cut..].trim().into(),
            silent: b.silent && rest.is_empty(),
            lines: rest,
            notes: String::new(),
            characters: b.characters.clone(),
        };
        b.action = b.action[..cut].trim().into();
        b.silent = b.silent && k == 0;
        put(&mut self.beats, i + 1, next);
        id
    }

    /// Merges beat `i` into the beat before it. The earlier beat keeps its id.
    pub fn merge_up(&mut self, i: usize) -> Res<String> {
        if i == 0 {
            return refuse("the first beat has nothing before it");
        }
        if i >= self.beats.len() {
            return refuse("no such beat");
        }
        let b = self.beats.remove(i);
        let a = &mut self.beats[i - 1];
        a.action = joined(&a.action, &b.action, " ");
        a.lines.extend(b.lines);
        a.silent = a.silent && b.silent;
        a.notes = joined(&a.notes, &b.notes, "\n");
        for c in b.characters {
            if !a.characters.contains(&c) {
                a.characters.push(c);
            }
        }
        Ok(a.id.clone())
    }

    /// Moves beat `i` one place up or down. At the edge of a section it crosses into the next one first.
    pub fn shift(&mut self, i: usize, down: bool) -> usize {
        let same = |j: Option<usize>| j.and_then(|j| self.beats.get(j)).is_some_and(|b| b.section == self.beats[i].section);
        let next = if down { Some(i + 1) } else { i.checked_sub(1) };
        if let Some(j) = next
            && same(next)
        {
            self.beats.swap(i, j);
            return j;
        }
        // The nearest section that can hold beats: one that has some, or is the last of its kind.
        let mut k = self.section_index(&self.beats[i].section).unwrap_or(0);
        loop {
            let to = if down { Some(k + 1).filter(|k| *k < self.sections.len()) } else { k.checked_sub(1) };
            let Some(to) = to else { return i };
            k = to;
            let id = &self.sections[k].id;
            let heading_only = self.sections.get(k + 1).is_some_and(|n| n.level > self.sections[k].level);
            if !heading_only || self.beats.iter().any(|b| b.section == *id) {
                break;
            }
        }
        self.beats[i].section = self.sections[k].id.clone();
        let id = self.beats[i].id.clone();
        self.normalize();
        self.beat_index(&id).unwrap_or(i)
    }

    /// Moves beat `i` to just after beat `after`, joining its section.
    pub fn move_after(&mut self, i: usize, after: usize) {
        if i == after {
            return;
        }
        let mut b = self.beats.remove(i);
        let j = if i < after { after - 1 } else { after };
        b.section = self.beats[j].section.clone();
        put(&mut self.beats, j + 1, b);
    }

    /// Starts a new section at beat `i`; the beats after it in the same section follow it.
    pub fn section_at(&mut self, ids: &mut Ids, i: usize, level: u64, title: &str) -> String {
        let id = ids.next("s");
        let old = self.beats[i].section.clone();
        let at = self.section_index(&old).unwrap_or(0);
        let mut s = Section::new(id.clone(), level, title);
        s.prefix = self.sections.get(at).map(|x| x.prefix.clone()).unwrap_or_default();
        put(&mut self.sections, at + 1, s);
        for b in &mut self.beats[i..] {
            if b.section == old {
                b.section = id.clone();
            }
        }
        id
    }

    /// Removes a section heading. Its beats join the section before it, or after it if it was the first.
    pub fn drop_section(&mut self, k: usize) -> Res<()> {
        if self.sections.len() < 2 {
            return refuse("a story keeps at least one section");
        }
        if k >= self.sections.len() {
            return refuse("no such section");
        }
        let gone = self.sections.remove(k).id;
        let to = self.sections[k.saturating_sub(1)].id.clone();
        for b in &mut self.beats {
            if b.section == gone {
                b.section = to.clone();
            }
        }
        Ok(())
    }
}

// ---- Markdown ----

/// `12. text` or `I3. text`: the prefix, the number and where the text starts.
fn beat_head(l: &str) -> Option<(&str, u64, usize)> {
    let b = l.as_bytes();
    let d = b.iter().take(2).take_while(|c| c.is_ascii_uppercase()).count();
    let i = d + b[d..].iter().take(6).take_while(|c| c.is_ascii_digit()).count();
    if i == d || b.get(i) != Some(&b'.') || b.get(i + 1).is_some_and(|c| *c != b' ') {
        return None;
    }
    Some((&l[..d], l[d..i].parse().ok()?, (i + 2).min(l.len())))
}

/// Reads a storyboard in the numbered-beats Markdown layout described in docs/FORMAT.md.
pub fn story_from_md(md: &str, id: &str, name: &str) -> Story {
    let mut ids = Ids::of(md);
    let mut s = Story::new(id, name);
    let (mut started, mut open) = (false, false);
    let mut counts: HashMap<String, u64> = HashMap::new();
    for raw in md.replace("\r\n", "\n").split('\n') {
        if let Some(t) = raw.strip_prefix("# ")
            && !started
            && s.title.is_empty()
        {
            s.title = t.into();
            continue;
        }
        let level = if raw.starts_with("## ") {
            2
        } else if raw.starts_with("### ") {
            3
        } else {
            0
        };
        if level > 0 {
            started = true;
            open = false;
            s.sections.push(Section::new(ids.next("s"), level as u64, &raw[level + 1..]));
            continue;
        }
        if let Some((prefix, number, at)) = beat_head(raw) {
            started = true;
            open = true;
            if s.sections.is_empty() {
                s.sections.push(Section::new(ids.next("s"), 3, ""));
            }
            let k = s.sections.len() - 1;
            if s.beats.last().is_none_or(|b| b.section != s.sections[k].id) {
                s.sections[k].prefix = prefix.into();
                if counts.get(prefix).copied().unwrap_or(0) + 1 != number {
                    s.sections[k].start = number;
                }
            }
            counts.insert(prefix.into(), number);
            let mut b = Beat { id: ids.next("b"), section: s.sections[k].id.clone(), ..Default::default() };
            let l = parse_line(&raw[at..]);
            if &raw[at..] == "(silent)" {
                b.silent = true
            } else if !l.who.is_empty() {
                b.lines.push(l)
            } else {
                b.action = raw[at..].into()
            }
            s.beats.push(b);
            continue;
        }
        if !started {
            s.intro.push_str(raw);
            s.intro.push('\n');
        } else if raw.is_empty() {
        } else if !open {
            let t = &mut s.sections.last_mut().expect("a heading or beat came first").title;
            t.push('\n');
            t.push_str(raw);
        } else {
            let b = s.beats.last_mut().expect("a beat is open");
            if raw == "(silent)" { b.silent = true } else { b.lines.push(parse_line(raw)) }
        }
    }
    s.intro = s.intro.trim_matches('\n').into();
    s
}

/// One beat as Markdown. `tag` adds its id, for agents.
pub fn beat_md(b: &Beat, number: &str, tag: bool) -> String {
    let mut out = if tag { format!("{number}. [{}]", b.id) } else { format!("{number}.") };
    let mut from = 0;
    if !b.action.is_empty() {
        out += &format!(" {}", b.action);
    } else if let Some(l) = b.lines.first() {
        out += &format!(" {}", l.show());
        from = 1;
    } else if b.silent {
        return out + " (silent)\n";
    }
    out.push('\n');
    for l in &b.lines[from..] {
        out += &format!("{}\n", l.show());
    }
    if b.silent {
        out += "(silent)\n";
    }
    out
}

/// The story in the author's own Markdown layout, byte for byte the same as an unchanged import.
pub fn story_to_md(s: &Story) -> String {
    let mut out = String::new();
    if !s.title.is_empty() {
        out += &format!("# {}\n\n", s.title);
    }
    if !s.intro.is_empty() {
        out += &format!("{}\n\n", s.intro);
    }
    let numbers = s.numbers();
    let mut at = 0;
    for (k, sec) in s.sections.iter().enumerate() {
        let mut has = false;
        if !sec.title.is_empty() || sec.level == 2 {
            out += &format!("{} {}\n", if sec.level == 2 { "##" } else { "###" }, sec.title);
        }
        while at < s.beats.len() && s.beats[at].section == sec.id {
            if has || !sec.title.is_empty() {
                out.push('\n');
            }
            out += &beat_md(&s.beats[at], &numbers[at], false);
            has = true;
            at += 1;
        }
        if has && k + 1 < s.sections.len() {
            out.push('\n');
        }
    }
    out
}
