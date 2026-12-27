//! The Markdown of a character sheet as something to read: headings, lists, tables, bold and italic. Only for looking
//! at; the text itself is never changed.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    Plain,
    Bold,
    Italic,
    /// A bold note in square brackets, like `**[P #1]**`: where something comes from, so it steps back.
    Mark,
}

pub type Runs = Vec<(String, Style)>;

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Gap,
    Head(Runs),
    Text(Runs),
    /// What stands before the item, how deep it is, and the item.
    Item(String, usize, Runs),
    /// The first row is the heading.
    Table(Vec<Vec<Runs>>),
}

/// One line in pieces of one style each. Signs without a partner stay as they were typed.
pub fn runs(line: &str) -> Runs {
    let mut out: Runs = vec![];
    let mut plain = String::new();
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        let sign = ["**", "__", "`", "*", "_"].into_iter().find(|s| rest.starts_with(s));
        let open = !plain.ends_with(|c: char| c.is_alphanumeric());
        let inside = sign.and_then(|s| {
            let more = &rest[s.len()..];
            let end = more.find(s).filter(|n| *n > 0)?;
            let text = &more[..end];
            // In `2 * 3 * 4` and in `a_b_c` the signs are only signs.
            let loose = s != "`" && (text.starts_with(' ') || text.ends_with(' '));
            (!loose && (open || s == "**" || s == "`")).then_some((s, text))
        });
        let Some((s, text)) = inside else {
            plain.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        };
        if !plain.is_empty() {
            out.push((std::mem::take(&mut plain), Style::Plain));
        }
        let style = match s {
            "`" => Style::Plain,
            "*" | "_" => Style::Italic,
            _ if text.starts_with('[') && text.ends_with(']') => Style::Mark,
            _ => Style::Bold,
        };
        out.push((if style == Style::Mark { text[1..text.len() - 1].into() } else { text.into() }, style));
        rest = &rest[s.len() * 2 + text.len()..];
    }
    if !plain.is_empty() {
        out.push((plain, Style::Plain));
    }
    out
}

fn cells(row: &str) -> Vec<Runs> {
    let row = row.trim().trim_start_matches('|');
    row.strip_suffix('|').unwrap_or(row).split('|').map(|c| runs(c.trim())).collect()
}

/// The number or dash that starts an item of a list, and what follows it.
fn item(line: &str) -> Option<(String, &str)> {
    if let Some(t) = ["- ", "* ", "+ "].iter().find_map(|s| line.strip_prefix(s)) {
        return Some((String::new(), t));
    }
    let (n, t) = line.split_once(". ")?;
    (!n.is_empty() && n.len() < 4 && n.bytes().all(|b| b.is_ascii_digit())).then(|| (format!("{n}."), t))
}

pub fn blocks(text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.lines().collect();
    let ruled = |l: &str| l.contains('-') && l.contains('|') && l.chars().all(|c| "|-: ".contains(c));
    let mut out = vec![];
    let mut i = 0;
    while i < lines.len() {
        let (line, short) = (lines[i], lines[i].trim_start());
        i += 1;
        if short.starts_with('|') && lines.get(i).is_some_and(|l| ruled(l)) {
            let mut table = vec![cells(short)];
            i += 1;
            while let Some(row) = lines.get(i).filter(|l| l.trim_start().starts_with('|')) {
                table.push(cells(row));
                i += 1;
            }
            // Rows of one length, so every cell has its column.
            let wide = table.iter().map(Vec::len).max().unwrap_or(0);
            table.iter_mut().for_each(|r| r.resize(wide, vec![]));
            out.push(Block::Table(table));
        } else if short.is_empty() {
            if !matches!(out.last(), None | Some(Block::Gap)) {
                out.push(Block::Gap);
            }
        } else if let Some(t) = ["### ", "#### ", "##### "].iter().find_map(|s| short.strip_prefix(s)) {
            out.push(Block::Head(runs(t)));
        } else if let Some((sign, t)) = item(short) {
            out.push(Block::Item(sign, (line.len() - short.len()) / 2, runs(t)));
        } else {
            out.push(Block::Text(runs(short)));
        }
    }
    out
}
