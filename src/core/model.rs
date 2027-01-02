use super::Design;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

fn one() -> u64 {
    1
}
fn three() -> u64 {
    3
}
fn hundred() -> u64 {
    100
}
fn auto() -> String {
    "auto".into()
}
fn white() -> String {
    "#ffffff".into()
}
fn draft() -> String {
    "draft".into()
}

/// Where a line sits on the finished page. x, y and the tail tips are thousandths of the panel, `size` is
/// percent, and `chain` joins the balloon to the one before it. `tail` is `auto`, `none` or `point` (at `tip_x`,
/// `tip_y`); `more` holds the tips of further tails, and is empty when there is no first one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub x: i64,
    pub y: i64,
    #[serde(default = "hundred")]
    pub size: u64,
    #[serde(default = "auto")]
    pub tail: String,
    #[serde(default)]
    pub tip_x: i64,
    #[serde(default)]
    pub tip_y: i64,
    #[serde(default)]
    pub chain: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<[i64; 2]>,
}

impl Place {
    pub fn at(x: i64, y: i64) -> Place {
        Place { x, y, size: 100, tail: auto(), tip_x: 0, tip_y: 0, chain: false, more: vec![] }
    }
    pub fn tails(&self) -> usize {
        if self.tail == "none" { 0 } else { 1 + self.more.len() }
    }
    pub fn no_tails(&mut self) {
        self.tail = "none".into();
        self.more.clear();
    }
    /// Points tail `n`, counted from 0, at a tip. One past the last adds a tail.
    pub fn aim(&mut self, n: usize, [x, y]: [i64; 2]) {
        if n == 0 || self.tails() == 0 {
            (self.tail, self.tip_x, self.tip_y) = ("point".into(), x, y);
        } else if let Some(t) = self.more.get_mut(n - 1) {
            *t = [x, y];
        } else {
            self.more.push([x, y]);
        }
    }
    /// Takes tail `n`, counted from 0, away. The others keep their tips and their order.
    pub fn remove_tail(&mut self, n: usize) {
        if n >= self.tails() {
        } else if n > 0 {
            self.more.remove(n - 1);
        } else if self.more.is_empty() {
            self.no_tails();
        } else {
            let [x, y] = self.more.remove(0);
            (self.tail, self.tip_x, self.tip_y) = ("point".into(), x, y);
        }
    }
}

/// One lettered line: a balloon, caption, sound or card. `who` is empty for a plain continuation line.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Line {
    #[serde(default)]
    pub who: String,
    #[serde(default, rename = "mod")]
    pub how: String,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    /// The id of a design in the script. Empty for the usual look.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub design: String,
    /// A sound that passes behind the panel's cut-out figure.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub behind: bool,
}

/// One story beat: a single instant. `section` names the act or part it belongs to.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Beat {
    pub id: String,
    pub section: String,
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub lines: Vec<Line>,
    #[serde(default)]
    pub silent: bool,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub characters: Vec<String>,
}

/// An act (level 2) or part (level 3). Beats count on from the section before with the same `prefix`,
/// unless `start` is set.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub id: String,
    #[serde(default = "three")]
    pub level: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub start: u64,
}

impl Section {
    pub fn new(id: String, level: u64, title: &str) -> Section {
        Section { id, level, title: title.into(), prefix: String::new(), start: 0 }
    }
}

/// A storyboard document: ordered sections and one flat, ordered list of beats.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Story {
    #[serde(default = "one")]
    pub format: u64,
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default = "draft")]
    pub status: String,
    #[serde(default)]
    pub intro: String,
    #[serde(default)]
    pub sections: Vec<Section>,
    #[serde(default)]
    pub beats: Vec<Beat>,
}

impl Story {
    pub fn new(id: &str, name: &str) -> Story {
        Story { format: 1, id: id.into(), name: name.into(), title: String::new(), status: draft(), intro: String::new(), sections: vec![], beats: vec![] }
    }
}

/// A comic page. `grid` is rows of panel letters, `a a b / c d d`; `rh` is the relative row heights.
/// `spread` joins it with the page after it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub layout: String,
    #[serde(default)]
    pub grid: String,
    #[serde(default)]
    pub rh: String,
    #[serde(default)]
    pub book: String,
    #[serde(default)]
    pub lead: String,
    #[serde(default)]
    pub extra: String,
    #[serde(default)]
    pub spread: bool,
    #[serde(default = "white")]
    pub gutter: String,
}

impl Page {
    pub fn new(id: &str) -> Page {
        let e = String::new;
        Page { id: id.into(), title: e(), layout: e(), grid: e(), rh: e(), book: e(), lead: e(), extra: e(), spread: false, gutter: white() }
    }
    /// True when `book` holds this word, as in `cover | bleed`. `bleed` is one picture over the whole page
    /// without a border; `inset` puts the last panel small in the lower right corner, over the others.
    pub fn is(&self, word: &str) -> bool {
        self.book.split('|').any(|w| w.trim() == word)
    }
    /// How many of `n` panels stand in the grid.
    pub fn in_grid(&self, n: usize) -> usize {
        if self.is("inset") && n > 1 { n - 1 } else { n }
    }
}

/// A rough pencil stroke inside a panel: x, y pairs in thousandths of the panel's width and height.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    #[serde(default)]
    pub points: Vec<u64>,
}

/// A panel. `beats` holds beat ids (a number that matches no beat is kept as typed), `image` a file in media.
/// The picture fills the panel; `zoom` is percent, `pan_x` and `pan_y` run from -1000 to 1000.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Panel {
    pub id: String,
    pub page: String,
    #[serde(default)]
    pub shot: String,
    #[serde(default)]
    pub beats: Vec<String>,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub reference: String,
    #[serde(default)]
    pub extra: String,
    #[serde(default)]
    pub image: String,
    /// The foreground figure of `image` on a see-through ground, a PNG of the same size.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cutout: String,
    #[serde(default = "hundred")]
    pub zoom: u64,
    #[serde(default)]
    pub pan_x: i64,
    #[serde(default)]
    pub pan_y: i64,
    #[serde(default)]
    pub sketch: Vec<Stroke>,
    #[serde(default)]
    pub lines: Vec<Line>,
}

impl Panel {
    pub fn new(id: &str, page: &str) -> Panel {
        let e = String::new;
        Panel {
            id: id.into(),
            page: page.into(),
            shot: e(),
            beats: vec![],
            text: e(),
            reference: e(),
            extra: e(),
            image: e(),
            cutout: e(),
            zoom: 100,
            pan_x: 0,
            pan_y: 0,
            sketch: vec![],
            lines: vec![],
        }
    }

    /// Puts another picture in the panel, or none. A cut-out belongs to one picture, so it goes with the old one:
    /// true when there was one to take out.
    pub fn set_image(&mut self, name: String) -> bool {
        if name == self.image {
            return false;
        }
        self.image = name;
        !std::mem::take(&mut self.cutout).is_empty()
    }

    /// Shows the picture whole again.
    pub fn refit(&mut self) {
        self.zoom = 100;
        self.pan_x = 0;
        self.pan_y = 0;
    }
}

/// A remark on a page or panel (`on` is its id), with room for an answer. Never lettered.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Remark {
    pub id: String,
    pub on: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub reply: String,
    #[serde(default)]
    pub done: bool,
}

/// A script made from a story: ordered pages and one flat, ordered list of panels.
/// `front` and `back` keep the lines before the first page and after the last one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Script {
    #[serde(default = "one")]
    pub format: u64,
    pub id: String,
    pub story: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub front: Vec<String>,
    #[serde(default)]
    pub back: Vec<String>,
    #[serde(default)]
    pub pages: Vec<Page>,
    #[serde(default)]
    pub panels: Vec<Panel>,
    #[serde(default)]
    pub remarks: Vec<Remark>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub designs: Vec<Design>,
}

impl Script {
    pub fn new(id: &str, story: &str, name: &str) -> Script {
        Script {
            format: 1,
            id: id.into(),
            story: story.into(),
            name: name.into(),
            title: String::new(),
            front: vec![],
            back: vec![],
            pages: vec![],
            panels: vec![],
            remarks: vec![],
            designs: vec![],
        }
    }
}

/// A saved, unchangeable version of a script.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Version {
    pub number: u64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub created: String,
    pub script: Script,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Photo {
    pub file: String,
    #[serde(default)]
    pub caption: String,
}

/// A character sheet: free sections of text and reference photos (files in media).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Character {
    #[serde(default = "one")]
    pub format: u64,
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub intro: String,
    #[serde(default)]
    pub sections: Vec<Note>,
    #[serde(default)]
    pub photos: Vec<Photo>,
}

impl Character {
    pub fn new(id: &str, name: &str) -> Character {
        Character { format: 1, id: id.into(), name: name.into(), title: String::new(), aliases: vec![], intro: String::new(), sections: vec![], photos: vec![] }
    }
}

pub const BALLOON_WORDS: usize = 25;
pub const PANEL_WORDS: usize = 50;
pub const PAGE_WORDS: usize = 210;

/// Why something was not done, in words for the person or agent who asked.
#[derive(Clone, Debug, PartialEq)]
pub struct Refused(pub String);
pub type Res<T> = Result<T, Refused>;

pub fn refuse<T>(why: impl Into<String>) -> Res<T> {
    Err(Refused(why.into()))
}

pub fn no_such<T>(what: impl std::fmt::Display) -> Res<T> {
    refuse(format!("there is no {what}"))
}

/// Our own types always encode.
pub fn encode<T: Serialize + ?Sized>(x: &T) -> String {
    serde_json::to_string(x).expect("plain data encodes")
}

/// Reads a document. Only a JSON object will do; serde alone would also take a list of fields.
pub fn decode<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if !v.is_object() {
        return Err("expected an object".into());
    }
    serde_json::from_value(v).map_err(|e| e.to_string())
}

/// Hands out ids that never repeat in practice, so people and agents can add things at the same time.
pub struct Ids {
    pub state: u64,
}

impl Ids {
    pub fn next(&mut self, kind: &str) -> String {
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^= z >> 31;
        let mut out = format!("{kind}-");
        for _ in 0..8 {
            out.push(b"23456789abcdefghjkmnpqrstuvwxyz"[(z % 31) as usize] as char);
            z /= 31;
        }
        out
    }

    /// A seed that depends only on the text, so importing the same file twice gives the same ids.
    pub fn of(text: &str) -> Ids {
        let state = text.bytes().fold(14695981039346656037u64, |h, b| (h ^ b as u64).wrapping_mul(1099511628211));
        Ids { state }
    }
}

/// Words a reader has to read: runs between spaces that hold a letter or digit.
pub fn count_words(s: &str) -> usize {
    s.split(|c: char| c.is_ascii_whitespace() || c == '\x0b').filter(|w| w.bytes().any(|c| c.is_ascii_alphanumeric() || c >= 128)).count()
}

impl Line {
    pub fn new(who: &str, how: &str, text: &str) -> Line {
        Line { who: who.into(), how: how.into(), text: text.into(), ..Line::default() }
    }
    pub fn is_sound(&self) -> bool {
        self.who == "SFX"
    }
    pub fn is_caption(&self) -> bool {
        self.who.starts_with("CAPTION") || self.who == "CARD"
    }
    /// A note in a script: for the artist, never lettered.
    pub fn is_note(&self) -> bool {
        self.who == "NOTE"
    }
    pub fn is_speech(&self) -> bool {
        !self.is_sound() && !self.is_caption() && !self.is_note() && !self.who.is_empty()
    }
    /// `MIRA` or `MIRA (off)`.
    pub fn speaker(&self) -> String {
        if self.how.is_empty() { self.who.clone() } else { format!("{} ({})", self.who, self.how) }
    }
    pub fn show(&self) -> String {
        if self.who.is_empty() {
            return self.text.clone();
        }
        if self.text.is_empty() { format!("{}:", self.speaker()) } else { format!("{}: {}", self.speaker(), self.text) }
    }
}

pub fn lines_words(lines: &[Line]) -> usize {
    lines.iter().filter(|l| !l.is_sound() && !l.is_note()).map(|l| count_words(&l.text)).sum()
}

/// `NAME`, `NAME (mod)`: capitals, digits, spaces and a little punctuation, starting with a capital.
/// Gives the ends of the name and of the modifier, and where the colon is.
fn name_end(s: &str) -> Option<(usize, usize, usize)> {
    let b = s.as_bytes();
    if !b.first()?.is_ascii_uppercase() {
        return None;
    }
    let i = b.iter().position(|c| !(c.is_ascii_uppercase() || c.is_ascii_digit() || b" '.&-#".contains(c))).unwrap_or(b.len());
    let name = s[..i].trim_end_matches(' ').len();
    match b.get(i)? {
        b':' => Some((name, name, i)),
        b'(' => {
            let j = i + s[i..].find(')')?;
            (b.get(j + 1) == Some(&b':')).then_some((name, j, j + 1))
        }
        _ => None,
    }
}

/// Reads `NAME (mod): text`. Anything else is a plain line with no speaker.
pub fn parse_line(s: &str) -> Line {
    let Some((name, mod_end, colon)) = name_end(s) else { return Line::new("", "", s) };
    let rest = &s[colon + 1..];
    Line::new(&s[..name], s[name..mod_end].trim_matches([' ', '(']), rest.strip_prefix(' ').unwrap_or(rest))
}

/// Dialogue as it is typed in an editor: one line each.
pub fn show_lines(lines: &[Line]) -> String {
    lines.iter().map(Line::show).collect::<Vec<_>>().join("\n")
}

pub fn parse_lines(s: &str) -> Vec<Line> {
    s.split('\n').filter(|l| !l.trim().is_empty()).map(parse_line).collect()
}

/// Reads edited dialogue and keeps the place on the page of every line that is still recognisable.
pub fn reline(old: &[Line], s: &str) -> Vec<Line> {
    let mut fresh = parse_lines(s);
    let same_count = old.len() == fresh.len();
    for (i, l) in fresh.iter_mut().enumerate() {
        let from = old.iter().position(|x| x.who == l.who && x.text == l.text).unwrap_or(i);
        if let Some(o) = old.get(from)
            && (o.who == l.who || same_count)
        {
            l.place = o.place.clone();
            // A balloon that became a sound, or the other way round, starts afresh.
            if o.is_sound() == l.is_sound() {
                l.design = o.design.clone();
                l.behind = o.behind;
            }
        }
    }
    fresh
}

/// Lower case letters, digits and dashes: safe as a file name on every system.
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in s.bytes() {
        if c.is_ascii_alphanumeric() {
            if dash && !out.is_empty() {
                out.push('-');
            }
            dash = false;
            out.push(c.to_ascii_lowercase() as char);
        } else if c != b'\'' {
            dash = true;
        }
        if out.len() >= 48 {
            break;
        }
    }
    if out.is_empty() { "untitled".into() } else { out }
}

/// The only ids that may become part of a path.
pub fn valid_id(s: &str) -> bool {
    let plain = s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
    // Windows treats these as devices whatever folder they are in.
    let device = ["con", "prn", "aux", "nul"].contains(&s) || s.len() == 4 && (s.starts_with("com") || s.starts_with("lpt"));
    !s.is_empty() && s.len() <= 64 && !s.starts_with('-') && plain && !device
}

/// Inserts at `i`, or at the end when `i` is past it.
pub fn put<T>(v: &mut Vec<T>, i: usize, x: T) {
    v.insert(i.min(v.len()), x);
}

/// The largest place at or before `at` where `s` can be cut.
pub fn floor_cut(s: &str, at: usize) -> usize {
    let mut at = at.min(s.len());
    while !s.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// The first `needle` in `s` at or after byte `from`, ignoring ASCII case.
pub fn find_fold(s: &str, needle: &str, from: usize) -> Option<usize> {
    let (s, n) = (s.as_bytes(), needle.as_bytes());
    if n.is_empty() {
        return (from <= s.len()).then_some(from);
    }
    s.get(from..)?.windows(n.len()).position(|w| w.eq_ignore_ascii_case(n)).map(|i| i + from)
}

pub fn joined(a: &str, b: &str, by: &str) -> String {
    if a.is_empty() {
        b.into()
    } else if b.is_empty() {
        a.into()
    } else {
        format!("{a}{by}{b}")
    }
}
