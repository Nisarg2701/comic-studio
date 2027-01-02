//! Every operation a person or agent can run. The command line, its help and the MCP tools are all made from
//! this one table, so they cannot drift apart.

use crate::core::*;
use crate::store::*;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::hash::{BuildHasher, Hasher};

pub struct Arg {
    pub name: &'static str,
    pub help: &'static str,
    pub needed: bool,
}
pub struct Command {
    pub name: &'static str,
    pub help: &'static str,
    pub args: Vec<Arg>,
}

/// One command per line: `name | help | *needed=help; optional=help`.
const TABLE: &str = "\
info | Where the data is and what is in it: stories, scripts, characters. |
show | Read a document as text with ids. This is what the Agent view in the window shows. | *doc=story id, story/script, @character, or +designs for the studio's designs; at=only this section, beat, page or panel (id or printed number), or designs for a script's designs
search | Find text in every beat, panel and character sheet, in any case. | *text=what to look for; doc=only in this document
validate | List problems: broken links, wrong grids, crowded balloons, dashes in dialogue. | doc=only this document
export | Write a document as Markdown, PDF, JSON or finished pages. | *doc=story id, story/script, or @character; *format=md, pdf, json, pages for a PDF of finished pages, png, or print for JPG pages sharpened with Upscayl; *out=file to write; version=saved version number, for a script; page=only this page, for pages, png and print
story-new | Start a storyboard, empty or from a numbered Markdown file. | *name=its name; file=Markdown file to read
story-edit | Change a storyboard's own fields. | *story=story id; name=; title=; status=; intro=
story-delete | Delete a whole storyboard: its beats and every script it still has, with their versions. Characters, pictures, designs and other stories stay. All of it goes to the backups first, and restore brings it back whole, to its place in the order. Ask the author before using this. | *story=story id
story-order | Set the order stories are listed in. | *stories=story ids, separated by commas
beat-add | Add a beat after another one, or at the end of a section. | *story=story id; after=beat id or number; section=section id; action=what we see; lines=dialogue and sounds, one per line as NAME: text; notes=; characters=character ids, separated by commas
beat-edit | Change a beat. Only what you give changes. | *story=story id; *beat=beat id or number; action=; lines=dialogue and sounds, one per line as NAME: text; notes=; silent=true or false; characters=character ids, separated by commas
beat-split | Split a beat in two. | *story=story id; *beat=beat id or number; at=words of the action that start the second beat; line=number of the first line that goes to the second beat
beat-merge | Merge a beat into the one before it. | *story=story id; *beat=beat id or number
beat-move | Move a beat to just after another one. | *story=story id; *beat=beat id or number; *after=beat id or number
beat-delete | Delete a beat. | *story=story id; *beat=beat id or number
section-add | Start an act or part at a beat. | *story=story id; *beat=first beat of the section; *title=heading; level=2 for an act, 3 for a part
section-edit | Change an act or part. | *story=story id; *section=section id; title=; level=2 or 3; prefix=letters before the beat numbers, such as I; start=number of its first beat, 0 to count on
section-delete | Remove a heading; its beats stay. | *story=story id; *section=section id
script-new | Make a script from a story or the draft of another script. | *story=story id; *name=its name; panels=most panels on a page, 1 to 9; copy=story/script to copy
script-edit | Change a script's own fields. | *script=story/script; name=; title=
script-version | Save the draft as a new version. Versions never change. | *script=story/script; *name=what this version is
script-versions | List saved versions. | *script=story/script
script-compare | Show what changed between two versions. | *script=story/script; *from=version number; to=version number, or empty for the draft
script-restore | Make the draft equal to a version. The draft is saved as a version first. | *script=story/script; *version=version number
script-delete | Delete a whole script, the draft and every saved version. The story, its beats and other scripts stay. All of it goes to the backups first, and restore brings it back with its versions. Ask the author before using this. | *script=story/script
page-add | Add a page. | *script=story/script; after=page id or number
page-edit | Change a page. | *script=story/script; *page=page id or number; title=; layout=; grid=rows of panel letters, such as a a b / c d d; rh=row heights, such as 1, 1.4; lead=; book=words with | between them, such as cover, where bleed fills the page with its one panel and inset puts the last panel small in the lower right corner; extra=; spread=true or false; gutter=colour like #ffffff
page-move | Move a page; the others renumber. | *script=story/script; *page=page id or number; *to=its new page number
page-delete | Delete a page and its panels. | *script=story/script; *page=page id or number
panel-add | Add a panel. | *script=story/script; *page=page id or number; after=panel id or page.panel; shot=; text=; lines=dialogue and sounds, one per line as NAME: text; beats=beat ids or numbers, separated by commas
panel-edit | Change a panel. | *script=story/script; *panel=panel id or page.panel; shot=; text=; lines=dialogue and sounds, one per line as NAME: text; beats=beat ids or numbers, separated by commas; ref=; extra=
panel-split | Split a panel in two. | *script=story/script; *panel=panel id or page.panel; at=words of the text that start the second panel; line=number of the first line that goes to the second panel
panel-merge | Merge a panel into the one before it on the page. | *script=story/script; *panel=panel id or page.panel
panel-move | Move a panel one place earlier or later. | *script=story/script; *panel=panel id or page.panel; *way=earlier or later
panel-delete | Delete a panel. | *script=story/script; *panel=panel id or page.panel
panel-image | Put a picture in a panel, or take it out. Also its cut-out: the foreground figure, which sounds can pass behind. Another picture removes the cut-out. | *script=story/script; *panel=panel id or page.panel; file=JPG or PNG to copy in, or empty to take the picture out; cutout=PNG of the foreground figure on a see-through background, the same pixel size as the picture, or empty to take it away; zoom=100 to 400 percent; pan_x=-1000 to 1000; pan_y=-1000 to 1000
panel-clean | Take the sparkle marks an image tool left out of a panel's picture. Look at the page afterwards: pale art can be mistaken for a mark. | *script=story/script; *panel=panel id or page.panel; look=more places to search, as left,top,right,bottom in thousandths of the picture with / between places; stars=marks to take out where you say, as middle x,middle y,half width in pixels with / between them; boxes=boxes to take out, as left,top,right,bottom in pixels with / between them; only=numbers of the found patches to repair, separated by commas; grid=true to draw the lines of grid paper back through
line-add | Add a balloon, caption or sound to a panel. | *script=story/script; *panel=panel id or page.panel; *text=words; who=speaker, CAPTION, SFX or NOTE; mod=how it is said; at=place in reading order, from 1
line-edit | Change the words of a balloon, caption or sound. | *script=story/script; *panel=panel id or page.panel; *line=number of the line, from 1; text=; who=; mod=; behind=true to pass a sound behind the panel's cut-out figure, or false
line-delete | Remove a balloon, caption or sound. | *script=story/script; *panel=panel id or page.panel; *line=number of the line, from 1
line-place | Place a balloon on the page. Positions are thousandths of the panel. | *script=story/script; *panel=panel id or page.panel; *line=number of the line, from 1; x=; y=; size=60 to 160 percent; tail=auto or point for the first tail, or none to remove every tail; tip_x=tip of the first tail; tip_y=; tails=every tail at once, as x,y of each tip with / between them, or empty for none; add_tail=x,y of each tail to add, with / between them; remove_tail=number of one tail to remove, from 1; chain=true or false; reset=true to go back to the automatic place
line-design | Give a sound or balloon a design, or its usual look back. | *script=story/script; *panel=panel id or page.panel; *line=number of the line, from 1; *design=id of a design of the script or the studio, or empty for the usual look
design-add | Make a design for sounds or balloons. List a script's designs with show --at designs and the studio's with show --doc +designs. | script=story/script, or empty for a studio design that every script can use; *kind=sound or balloon; *name=what to call it; shape=sounds straight, arc, wave or shake, balloons round, cloud, burst, shaky, whisper, box or electric; font=heavy, wide, narrow, comic, hand, thin, jagged, chunky, round, brush, scratchy, stencil, digital, ancient or bangers; letters=colour like #ffcc00, or empty for the usual; edge=outline colour; fill=paper of a balloon, or a burst behind a sound; shadow=colour of a sound's block shadow; fade=colour at the foot of a sound's letters, with letters at the top; effect=for a sound: none, fire, blast, lightning, smoke, dust, wind, water, ice, drip, slime, blood, crack, stone, metal, neon, glow, magic, dark, speed, rings, echo, halftone or glitch; spark=colour of the effect, or empty for the usual; power=strength of the effect, 10 to 200; size=40 to 300 percent; width=outline, 0 to 30; force=strength of the shape, -100 to 100; angle=tilt of a sound in degrees, -60 to 60, minus rises to the right; gap=space between a sound's letters, -20 to 80; tall=height of a sound's letters, 50 to 250 percent; grow=-100 to 100, from first letter to last; depth=length of the shadow, 0 to 60
design-edit | Change a design. Every line of the script that uses it changes. Changing a studio design leaves the scripts that already use it as they are. | script=story/script, or empty for a studio design; *design=design id; name=; shape=sounds straight, arc, wave or shake, balloons round, cloud, burst, shaky, whisper, box or electric; font=heavy, wide, narrow, comic, hand, thin, jagged, chunky, round, brush, scratchy, stencil, digital, ancient or bangers; letters=colour like #ffcc00, or empty for the usual; edge=outline colour; fill=paper of a balloon, or a burst behind a sound; shadow=colour of a sound's block shadow; fade=colour at the foot of a sound's letters, with letters at the top; effect=for a sound: none, fire, blast, lightning, smoke, dust, wind, water, ice, drip, slime, blood, crack, stone, metal, neon, glow, magic, dark, speed, rings, echo, halftone or glitch; spark=colour of the effect, or empty for the usual; power=strength of the effect, 10 to 200; size=40 to 300 percent; width=outline, 0 to 30; force=strength of the shape, -100 to 100; angle=tilt of a sound in degrees, -60 to 60, minus rises to the right; gap=space between a sound's letters, -20 to 80; tall=height of a sound's letters, 50 to 250 percent; grow=-100 to 100, from first letter to last; depth=length of the shadow, 0 to 60
design-delete | Delete a design. Its lines get the usual look back. Deleting a studio design changes no script. | script=story/script, or empty for a studio design; *design=design id
design-keep | Keep a script's design in the studio, so every script can use it. | *script=story/script; *design=design id
design-scene | Make designs that suit a finished scene, from the words, the action and the colours of the art. Lines that have a design keep it. | *script=story/script; *on=page or panel; line=number of one line to design again, when on is a panel
remark-add | Leave a remark on a page or panel. | *script=story/script; *on=page or panel; *text=
remark-edit | Answer or close a remark. | *script=story/script; *remark=remark id; text=; reply=; done=true or false
remark-delete | Delete a remark. | *script=story/script; *remark=remark id
character-new | Add a character sheet, empty or from a Markdown file. | *name=; file=Markdown file to read
character-edit | Change a character's own fields. | *character=character id; name=; title=; aliases=other names, separated by commas; intro=
character-section | Add or change a section of a character sheet. | *character=character id; section=section id, or empty for a new one; title=; text=; delete=true to remove it
character-photo | Add a reference photo, change its caption or take it off the sheet. | *character=character id; file=JPG or PNG to copy in; photo=number of the photo, from 1; caption=; delete=true to take it off
picture-clean | Take the sparkle marks an image tool left out of a picture file. The answer says where they were. | *file=JPG or PNG to read; *out=PNG to write; look=more places to search, as left,top,right,bottom in thousandths of the picture with / between places; stars=marks to take out where you say, as middle x,middle y,half width in pixels with / between them; boxes=boxes to take out, as left,top,right,bottom in pixels with / between them; only=numbers of the found patches to repair, separated by commas; grid=true to draw the lines of grid paper back through
picture-band | Letter words along a glowing gold band in a picture file, following its curve. | *file=JPG or PNG to read; *words=PNG of the words on a transparent background; *out=PNG to write; *area=where the band is, as left,top,right,bottom in pixels; fill=how much of the band's height the words take, 10 to 100 percent
backups | List the automatic backups of a document. | *doc=story id, story/script, or @character
restore | Put a backup back. What is there now is backed up first. A deleted story or script comes back whole, with all versions. | *doc=story id, story/script, or @character; *backup=name from backups; one with the word deleted holds a whole deleted story or script
";

pub fn commands() -> Vec<Command> {
    let arg = |t: &'static str| {
        let (name, help) = t.trim().split_once('=')?;
        let bare = name.strip_prefix('*');
        Some(Arg { name: bare.unwrap_or(name), help, needed: bare.is_some() })
    };
    let command = |l: &'static str| {
        let mut p = l.splitn(3, " |");
        Some(Command { name: p.next()?.trim(), help: p.next()?.trim(), args: p.next()?.split(';').filter_map(arg).collect() })
    };
    TABLE.lines().filter_map(command).collect()
}

pub fn command(name: &str) -> Res<Command> {
    commands().into_iter().find(|c| c.name == name).ok_or_else(|| Refused(format!("there is no command called {name}")))
}

/// The arguments of one call. A missing argument and an empty one mean different things.
#[derive(Default)]
pub struct Args(pub BTreeMap<String, String>);

impl Args {
    pub fn of(pairs: &[(&str, &str)]) -> Args {
        Args(pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())
    }

    /// Reads a call's arguments from JSON. Lists join: dialogue one per line, anything else with commas.
    pub fn from_json(v: &Value) -> Res<Args> {
        let Some(o) = v.as_object() else { return refuse("arguments must be a JSON object") };
        let plain = |x: &Value| x.as_str().map_or_else(|| x.to_string(), Into::into);
        let one = |(k, x): (&String, &Value)| {
            let text = match x {
                Value::Null => return None,
                Value::Array(l) => l.iter().map(plain).collect::<Vec<_>>().join(if k == "lines" { "\n" } else { ", " }),
                x => plain(x),
            };
            Some((k.clone(), text))
        };
        Ok(Args(o.iter().filter_map(one).collect()))
    }

    fn has(&self, k: &str) -> bool {
        self.0.contains_key(k)
    }
    fn raw(&self, k: &str) -> &str {
        self.0.get(k).map_or("", |s| s)
    }
    /// Text for a field that is one line in every export.
    fn line(&self, k: &str) -> String {
        self.raw(k).replace('\r', "").replace('\n', " ").trim().into()
    }
    fn text(&self, k: &str) -> String {
        self.raw(k).replace("\r\n", "\n")
    }
    /// Changes `to` only when the argument was given.
    fn set_line(&self, k: &str, to: &mut String) {
        if self.has(k) {
            *to = self.line(k);
        }
    }
    fn set_text(&self, k: &str, to: &mut String) {
        if self.has(k) {
            *to = trim_lines(&self.text(k));
        }
    }

    fn int(&self, k: &str, lo: i64, hi: i64) -> Res<i64> {
        let t = self.line(k);
        let Ok(n) = t.parse::<i64>() else { return refuse(format!("{k} must be a whole number, not '{t}'")) };
        if n < lo || n > hi { refuse(format!("{k} must be from {lo} to {hi}")) } else { Ok(n) }
    }
    fn num(&self, k: &str, lo: u64, hi: u64) -> Res<u64> {
        Ok(self.int(k, lo as i64, hi as i64)? as u64)
    }
    /// A place counted from 1, as a position from 0, or `or` when it was not given.
    fn nth(&self, k: &str, or: usize) -> Res<usize> {
        if self.has(k) { Ok(self.num(k, 1, 1000)? as usize - 1) } else { Ok(or) }
    }

    fn yes(&self, k: &str) -> Res<bool> {
        match self.line(k).to_lowercase().as_str() {
            "true" | "yes" | "1" => Ok(true),
            "false" | "no" | "0" | "" => Ok(false),
            _ => refuse(format!("{k} must be true or false")),
        }
    }

    fn list(&self, k: &str) -> Vec<String> {
        self.raw(k).split(['\n', ',']).map(str::trim).filter(|p| !p.is_empty()).map(Into::into).collect()
    }

    /// Where the words in `at` start in `text`, or its end when they were not given.
    fn cut(&self, text: &str, what: &str) -> Res<usize> {
        let words = self.line("at");
        if words.is_empty() {
            return Ok(text.len());
        }
        text.find(&words).ok_or_else(|| Refused(format!("the {what} does not contain those words")))
    }
}

pub fn failure(why: &str) -> Value {
    json!({"ok": false, "error": why})
}

/// `{"ok": true, name: value, ...}`
fn answer(pairs: &[(&str, Value)]) -> Value {
    let mut out = Map::new();
    out.insert("ok".into(), true.into());
    out.extend(pairs.iter().map(|(k, v)| (k.to_string(), v.clone())));
    out.into()
}

/// New ids nobody else is handing out: the standard library's hash keys come from the system's random source.
fn seed() -> Ids {
    let mut h = std::hash::RandomState::new().build_hasher();
    h.write_i64(now());
    Ids { state: h.finish() }
}

/// Runs one command and returns its JSON answer.
pub fn run(root: &str, name: &str, a: &Args) -> Res<Value> {
    let cmd = command(name)?;
    if let Some(x) = cmd.args.iter().find(|x| x.needed && !a.has(x.name)) {
        return refuse(format!("{name} needs {}: {}", x.name, x.help));
    }
    if let Some(k) = a.0.keys().find(|k| !cmd.args.iter().any(|x| x.name == *k)) {
        return refuse(format!("{name} does not take {k}"));
    }
    if name.starts_with("design-") && a.line("script").is_empty() {
        run_shelf(root, name, a)
    } else if a.has("beat") || name == "beat-add" || name.starts_with("section-") || name == "story-edit" {
        run_story(root, name, a)
    } else if a.has("script") && !name.starts_with("script-") || name == "script-edit" {
        run_script(root, name, a)
    } else if a.has("character") {
        run_character(root, name, a)
    } else {
        run_other(root, name, a)
    }
}

/// Commands on the studio's own designs.
fn run_shelf(root: &str, name: &str, a: &Args) -> Res<Value> {
    let mut s = load_shelf(root)?;
    let base = encode(&s);
    let mut id = a.line("design");
    if name == "design-add" {
        id = seed().next("d");
        s.designs.push(new_design(&id, &a.line("kind"))?);
    }
    let i = find_design(&s.designs, &id)?;
    if name == "design-delete" {
        s.designs.remove(i);
    } else {
        set_design(s.designs.get_mut(i), a)?;
    }
    save_text(root, SHELF, &base, &encode(&s), 0)?;
    Ok(answer(&[("doc", SHELF.into()), ("id", id.into())]))
}

fn new_design(id: &str, kind: &str) -> Res<Design> {
    if ["sound", "balloon"].contains(&kind) { Ok(Design::new(id, kind, "")) } else { refuse("kind must be sound or balloon") }
}

fn run_story(root: &str, name: &str, a: &Args) -> Res<Value> {
    let id = a.line("story");
    let mut s = load_story(root, &id)?;
    let base = encode(&s);
    let mut ids = seed();
    let mut made = String::new();
    let mut i = 0;
    if a.has("beat") {
        i = s.find(&a.line("beat"))?;
    }
    if a.has("characters") {
        let have = character_ids(root);
        if let Some(c) = a.list("characters").iter().find(|c| !have.contains(c)) {
            return no_such(format!("character called {c}"));
        }
    }
    let section = |s: &Story| match s.section_index(&a.line("section")) {
        Some(k) => Ok(k),
        None => no_such(format!("section {}", a.line("section"))),
    };
    match name {
        "story-edit" => {
            a.set_line("name", &mut s.name);
            a.set_line("title", &mut s.title);
            a.set_line("status", &mut s.status);
            a.set_text("intro", &mut s.intro);
        }
        "beat-add" => {
            if !a.line("section").is_empty() {
                section(&s)?;
            }
            let after = if a.has("after") { Some(s.find(&a.line("after"))?) } else { None };
            made = s.add(&mut ids, after, &a.line("section"));
            i = s.find(&made)?;
            set_beat(&mut s.beats[i], a)?;
        }
        "beat-edit" => {
            set_beat(&mut s.beats[i], a)?;
            made = s.beats[i].id.clone();
        }
        "beat-split" => {
            let at = a.cut(&s.beats[i].action, "action")?;
            let line = a.nth("line", s.beats[i].lines.len())?;
            made = s.split(&mut ids, i, at, line);
        }
        "beat-merge" => made = s.merge_up(i)?,
        "beat-move" => {
            let to = s.find(&a.line("after"))?;
            made = s.beats[i].id.clone();
            s.move_after(i, to);
        }
        "beat-delete" => drop(s.beats.remove(i)),
        "section-add" => {
            let level = if a.has("level") { a.num("level", 2, 3)? } else { 3 };
            made = s.section_at(&mut ids, i, level, &a.line("title"));
        }
        "section-edit" => {
            let k = section(&s)?;
            let x = &mut s.sections[k];
            a.set_line("title", &mut x.title);
            if a.has("level") {
                x.level = a.num("level", 2, 3)?;
            }
            if a.has("prefix") {
                x.prefix = a.line("prefix").to_uppercase();
            }
            if a.has("start") {
                x.start = a.num("start", 0, 999_999)?;
            }
        }
        "section-delete" => {
            let k = section(&s)?;
            s.drop_section(k)?;
        }
        _ => return refuse(format!("{name} is not ready")),
    }
    let r = save_text(root, &id, &base, &encode(&s), 0)?;
    let now = load_story(root, &id)?;
    let number = now.beat_index(&made).map(|k| now.numbers()[k].clone()).unwrap_or_default();
    Ok(answer(&[("doc", id.into()), ("id", made.into()), ("number", number.into()), ("clashes", r.clashes.join("\n").into())]))
}

fn set_beat(b: &mut Beat, a: &Args) -> Res<()> {
    a.set_line("action", &mut b.action);
    if a.has("lines") {
        b.lines = reline(&b.lines, &a.text("lines"));
    }
    a.set_text("notes", &mut b.notes);
    if a.has("silent") {
        b.silent = a.yes("silent")?;
    }
    if a.has("characters") {
        b.characters = a.list("characters");
    }
    Ok(())
}

fn run_script(root: &str, name: &str, a: &Args) -> Res<Value> {
    let key = a.line("script");
    let mut s = load_script(root, &key)?;
    let base = encode(&s);
    let mut ids = seed();
    let mut made = String::new();
    let mut patches = None;
    let mut dropped = false;
    let (mut p, mut q, mut k) = (0, 0, 0);
    if a.has("page") {
        p = s.find_page(&a.line("page"))?;
    }
    if a.has("panel") {
        q = s.find_panel(&a.line("panel"))?;
        made = s.panels[q].id.clone();
    }
    if a.has("line") && name.starts_with("line-") {
        k = a.nth("line", 0)?;
        if k >= s.panels[q].lines.len() {
            return no_such(format!("line {} in that panel", k + 1));
        }
    }
    match name {
        "script-edit" => {
            a.set_line("name", &mut s.name);
            a.set_line("title", &mut s.title);
        }
        "page-add" => {
            let after = if a.has("after") { Some(s.find_page(&a.line("after"))?) } else { None };
            made = s.add_page(&mut ids, after);
        }
        "page-edit" => {
            let n = s.panels_of(&s.pages[p].id).len();
            let page = &mut s.pages[p];
            made = page.id.clone();
            a.set_line("title", &mut page.title);
            a.set_line("layout", &mut page.layout);
            a.set_line("lead", &mut page.lead);
            a.set_line("book", &mut page.book);
            a.set_line("extra", &mut page.extra);
            if a.has("spread") {
                page.spread = a.yes("spread")?;
            }
            if a.has("gutter") && hex_color(&a.line("gutter")).is_none() {
                return refuse("gutter must be a colour like #ffffff");
            }
            a.set_line("gutter", &mut page.gutter);
            if a.has("grid") || a.has("rh") {
                // New rows start with even heights unless heights came with them.
                a.set_line("grid", &mut page.grid);
                page.rh = a.line("rh");
                if let Some(why) = grid_fault(&page.grid, &page.rh, page.in_grid(n)) {
                    return refuse(why);
                }
            }
        }
        "page-move" => {
            made = s.pages[p].id.clone();
            s.move_page(p, a.num("to", 1, s.pages.len() as u64)? as usize - 1);
        }
        "page-delete" => s.drop_page(p),
        "panel-add" => {
            let after = if a.has("after") { Some(s.find_panel(&a.line("after"))?) } else { None };
            if after.is_some_and(|at| s.panels[at].page != s.pages[p].id) {
                return refuse("that panel is on another page");
            }
            made = s.add_panel(&mut ids, p, after);
            q = s.find_panel(&made)?;
            set_panel(root, &mut s, q, a)?;
        }
        "panel-edit" => set_panel(root, &mut s, q, a)?,
        "panel-split" => {
            let at = a.cut(&s.panels[q].text, "text")?;
            let line = a.nth("line", s.panels[q].lines.len())?;
            made = s.split_panel(&mut ids, q, at, line);
        }
        "panel-merge" => made = s.merge_panel(q)?,
        "panel-move" => match a.line("way").as_str() {
            way @ ("earlier" | "later") => drop(s.shift_panel(q, way == "later")),
            _ => return refuse("way must be earlier or later"),
        },
        "panel-delete" => s.drop_panel(q),
        "panel-image" => {
            let x = &mut s.panels[q];
            if a.has("file") {
                dropped = x.set_image(if a.line("file").is_empty() { String::new() } else { add_media(root, &a.line("file"))? });
                x.refit();
            }
            if a.has("cutout") {
                x.cutout = if a.line("cutout").is_empty() { String::new() } else { add_cutout(root, &x.image, &a.line("cutout"))? };
                // A new one came with the new picture, so nothing is missing.
                dropped &= x.cutout.is_empty();
            }
            if a.has("zoom") {
                x.zoom = a.num("zoom", 100, 400)?;
            }
            if a.has("pan_x") {
                x.pan_x = a.int("pan_x", -1000, 1000)?;
            }
            if a.has("pan_y") {
                x.pan_y = a.int("pan_y", -1000, 1000)?;
            }
        }
        "panel-clean" => {
            if s.panels[q].image.is_empty() {
                return refuse("that panel has no picture");
            }
            let (name, found) = clean_media(root, &s.panels[q].image, &repair(a)?)?;
            dropped = s.panels[q].set_image(name);
            patches = Some(found);
        }
        "line-add" => {
            let at = a.nth("at", s.panels[q].lines.len())?;
            put(&mut s.panels[q].lines, at, Line::new(&a.line("who").to_uppercase(), &a.line("mod"), &a.line("text")));
        }
        "line-edit" => {
            let l = &mut s.panels[q].lines[k];
            a.set_line("text", &mut l.text);
            if a.has("who") {
                l.who = a.line("who").to_uppercase();
            }
            a.set_line("mod", &mut l.how);
            if a.has("behind") {
                l.behind = a.yes("behind")?;
                if l.behind && !l.is_sound() {
                    return refuse("only a sound (SFX) can be behind the figure");
                }
            }
        }
        "line-delete" => drop(s.panels[q].lines.remove(k)),
        "line-place" => {
            let at = moved(place_of(&s.panels[q].lines, k), a)?;
            s.panels[q].lines[k].place = if a.yes("reset")? { None } else { Some(at) };
        }
        "line-design" => {
            let mut id = a.line("design");
            if !id.is_empty() {
                let shelf = if s.design(&id).is_some() { vec![] } else { load_shelf(root)?.designs };
                let from = if shelf.is_empty() { &s.designs } else { &shelf };
                let d = from[find_design(from, &id)?].clone();
                if !d.suits(&s.panels[q].lines[k]) {
                    return refuse("a sound takes a sound design, and dialogue a balloon design");
                }
                if !shelf.is_empty() {
                    id = s.keep_design(&mut ids, d);
                }
            }
            s.panels[q].lines[k].design = id;
        }
        "design-add" => {
            made = ids.next("d");
            s.designs.push(new_design(&made, &a.line("kind"))?);
            set_design(s.designs.last_mut(), a)?;
        }
        "design-edit" => {
            let i = find_design(&s.designs, &a.line("design"))?;
            made = s.designs[i].id.clone();
            set_design(s.designs.get_mut(i), a)?;
        }
        "design-delete" => {
            let i = find_design(&s.designs, &a.line("design"))?;
            s.drop_design(&s.designs[i].id.clone());
        }
        "design-keep" => {
            let d = s.designs[find_design(&s.designs, &a.line("design"))?].clone();
            let mut shelf = load_shelf(root)?;
            let base = encode(&shelf);
            let id = keep_design(&mut shelf.designs, &mut ids, d);
            save_text(root, SHELF, &base, &encode(&shelf), 0)?;
            return Ok(answer(&[("doc", SHELF.into()), ("id", id.into())]));
        }
        "design-scene" => {
            let on = a.line("on");
            let page = s.find_page(&on).ok();
            let panels = match page {
                Some(p) => s.panels_of(&s.pages[p].id),
                None => vec![s.find_panel(&on)?],
            };
            made = page.map_or_else(|| s.panels[panels[0]].id.clone(), |p| s.pages[p].id.clone());
            let only = if a.has("line") { Some(a.nth("line", 0)?) } else { None };
            if only.is_some() && page.is_some() {
                return refuse("give a panel, not a page, to design one line");
            }
            if only.is_some_and(|k| k >= s.panels[panels[0]].lines.len()) {
                return no_such("such line in that panel");
            }
            fit_scene(root, &mut s, &panels, only, &app_fonts()?, &mut ids);
        }
        "remark-add" => {
            let on = match s.find_page(&a.line("on")) {
                Ok(i) => s.pages[i].id.clone(),
                Err(_) => s.panels[s.find_panel(&a.line("on"))?].id.clone(),
            };
            made = ids.next("r");
            s.remarks.push(Remark { id: made.clone(), on, text: trim_lines(&a.text("text")), ..Default::default() });
        }
        "remark-edit" => {
            let i = find_remark(&s, a)?;
            let r = &mut s.remarks[i];
            made = r.id.clone();
            a.set_text("text", &mut r.text);
            a.set_text("reply", &mut r.reply);
            if a.has("done") {
                r.done = a.yes("done")?;
            }
        }
        "remark-delete" => {
            let i = find_remark(&s, a)?;
            s.remarks.remove(i);
        }
        _ => return refuse(format!("{name} is not ready")),
    }
    let r = save_text(root, &key, &base, &encode(&s), 0)?;
    let now = load_script(root, &key)?;
    let number = match (now.panel_index(&made), now.page_index(&made)) {
        (Some(i), _) => panel_label(&now, i),
        (_, Some(i)) => (i + 1).to_string(),
        _ => String::new(),
    };
    Ok(answer(
        &[("doc", key.into()), ("id", made.into()), ("number", number.into()), ("clashes", r.clashes.join("\n").into())]
            .into_iter()
            .chain(patches.map(|p| ("found", json!(p))))
            .chain(dropped.then(|| ("note", "the picture changed, so the cut-out of the old one was removed".into())))
            .collect::<Vec<_>>(),
    ))
}

/// Groups of `N` whole numbers, with / between groups.
fn groups<const N: usize>(a: &Args, name: &str) -> Res<Vec<[i64; N]>> {
    let t = a.line(name);
    let one = |g: &str| {
        let v: Vec<i64> = g.split(',').map(|n| n.trim().parse::<i64>().ok().filter(|n| n.abs() <= 100_000)).collect::<Option<_>>()?;
        <[i64; N]>::try_from(v).ok()
    };
    if t.is_empty() {
        return Ok(vec![]);
    }
    let all: Option<Vec<_>> = t.split('/').map(one).collect();
    all.filter(|v| v.len() <= 100).map_or_else(|| refuse(format!("{name} takes {N} whole numbers for each place, such as {}", ["10"; N].join(","))), Ok)
}

fn repair(a: &Args) -> Res<Repair> {
    let only = a.list("only").iter().map(|n| n.parse().ok().filter(|n| *n > 0)).collect::<Option<_>>();
    let Some(only) = only else { return refuse("only takes the numbers of patches, from 1") };
    Ok(Repair { look: groups(a, "look")?, stars: groups(a, "stars")?, boxes: groups(a, "boxes")?, only, grid: a.yes("grid")? })
}

fn find_remark(s: &Script, a: &Args) -> Res<usize> {
    let id = a.line("remark");
    s.remarks.iter().position(|r| r.id == id).map_or_else(|| no_such(format!("remark {id}")), Ok)
}

fn find_design(list: &[Design], id: &str) -> Res<usize> {
    list.iter().position(|d| d.id == id).map_or_else(|| no_such(format!("design {id}")), Ok)
}

fn set_design(d: Option<&mut Design>, a: &Args) -> Res<()> {
    let Some(d) = d else { return Ok(()) };
    a.0.keys().filter(|k| !["script", "design", "kind"].contains(&k.as_str())).try_for_each(|k| d.set(k, &a.line(k)))
}

const MAX_TAILS: usize = 100;

/// Tail tips as `x,y/x,y`, in the range `tip_x` and `tip_y` take.
fn tips(a: &Args, name: &str) -> Res<Vec<[i64; 2]>> {
    let all = groups::<2>(a, name)?;
    if all.iter().flatten().any(|n| !(-200..=1200).contains(n)) {
        return refuse(format!("{name} takes numbers from -200 to 1200"));
    }
    Ok(all)
}

fn moved(mut at: Place, a: &Args) -> Res<Place> {
    if a.has("x") {
        at.x = a.int("x", -200, 1200)?;
    }
    if a.has("y") {
        at.y = a.int("y", -200, 1200)?;
    }
    if a.has("size") {
        at.size = a.num("size", 60, 160)?;
    }
    if a.has("tail") {
        at.tail = a.line("tail");
        if !["auto", "none", "point"].contains(&at.tail.as_str()) {
            return refuse("tail must be auto, none or point");
        }
    }
    if a.has("tip_x") {
        at.tip_x = a.int("tip_x", -200, 1200)?;
        at.tail = "point".into();
    }
    if a.has("tip_y") {
        at.tip_y = a.int("tip_y", -200, 1200)?;
        at.tail = "point".into();
    }
    if at.tail == "none" {
        at.more.clear();
    }
    if a.has("tails") {
        if ["tail", "tip_x", "tip_y"].iter().any(|k| a.has(k)) {
            return refuse("tails sets every tail, so give it without tail, tip_x and tip_y");
        }
        at.no_tails();
        for (n, t) in tips(a, "tails")?.into_iter().enumerate() {
            at.aim(n, t);
        }
    }
    if a.has("remove_tail") {
        let n = a.num("remove_tail", 1, 1000)? as usize;
        if n > at.tails() {
            return refuse(format!("there is no tail {n}: the balloon has {}", at.tails()));
        }
        at.remove_tail(n - 1);
    }
    if a.has("add_tail") {
        for t in tips(a, "add_tail")? {
            at.aim(at.tails(), t);
        }
    }
    if at.tails() > MAX_TAILS {
        return refuse(format!("a balloon takes at most {MAX_TAILS} tails"));
    }
    if a.has("chain") {
        at.chain = a.yes("chain")?;
    }
    Ok(at)
}

fn set_panel(root: &str, s: &mut Script, i: usize, a: &Args) -> Res<()> {
    let q = &mut s.panels[i];
    a.set_line("shot", &mut q.shot);
    a.set_text("text", &mut q.text);
    if a.has("lines") {
        q.lines = reline(&q.lines, &a.text("lines"));
    }
    a.set_line("ref", &mut q.reference);
    a.set_line("extra", &mut q.extra);
    if a.has("beats") {
        let st = load_story(root, &s.story)?;
        q.beats = a.list("beats").iter().map(|b| Ok(st.beats[st.find(b)?].id.clone())).collect::<Res<_>>()?;
    }
    Ok(())
}

fn run_character(root: &str, name: &str, a: &Args) -> Res<Value> {
    let id = a.line("character").replace('@', "");
    let mut c = load_character(root, &id)?;
    let base = encode(&c);
    let mut made = id.clone();
    match name {
        "character-edit" => {
            a.set_line("name", &mut c.name);
            a.set_line("title", &mut c.title);
            if a.has("aliases") {
                c.aliases = a.list("aliases");
            }
            a.set_text("intro", &mut c.intro);
        }
        "character-section" => {
            let which = a.line("section");
            if which.is_empty() {
                c.sections.push(Note { id: seed().next("n"), ..Default::default() });
            }
            let k = if which.is_empty() { Some(c.sections.len() - 1) } else { c.sections.iter().position(|n| n.id == which) };
            let Some(k) = k else { return no_such(format!("section {which}")) };
            made = c.sections[k].id.clone();
            a.set_line("title", &mut c.sections[k].title);
            a.set_text("text", &mut c.sections[k].text);
            if a.yes("delete")? {
                c.sections.remove(k);
            }
        }
        "character-photo" => {
            let mut k = c.photos.len();
            if a.has("file") {
                let file = add_media(root, &a.line("file"))?;
                if c.photos.iter().any(|p| p.file == file) {
                    return refuse("that photo is already on the sheet");
                }
                c.photos.push(Photo { file, caption: String::new() });
            } else if k == 0 {
                return refuse("the sheet has no photos yet");
            } else {
                k = a.num("photo", 1, k as u64)? as usize - 1;
            }
            a.set_line("caption", &mut c.photos[k].caption);
            if a.yes("delete")? {
                c.photos.remove(k);
            }
        }
        _ => return refuse(format!("{name} is not ready")),
    }
    let key = format!("@{id}");
    let r = save_text(root, &key, &base, &encode(&c), 0)?;
    Ok(answer(&[("doc", key.into()), ("id", made.into()), ("clashes", r.clashes.join("\n").into())]))
}

/// The text the Agent view and `show` give for a document.
pub fn show_text(root: &str, doc: &str, at: &str) -> Res<String> {
    if doc == SHELF {
        return Ok(view_designs(&load_shelf(root)?.designs));
    }
    if doc.starts_with('@') {
        let c = load_character(root, doc)?;
        let mut out = view_character(&c) + "\n";
        for s in story_ids(root).iter().filter_map(|id| load_story(root, id).ok()) {
            out += &view_appearances(&s, &scripts_of(root, &s.id), &c);
        }
        return Ok(out);
    }
    if doc.contains('/') {
        let s = load_script(root, doc)?;
        return Ok(view_script(&s, &number_map(&load_story(root, &s.story)?), at));
    }
    Ok(view_story(&load_story(root, doc)?, &load_characters(root), at))
}

pub fn issues(root: &str, doc: &str) -> Vec<Issue> {
    let (cast, media) = (character_ids(root), media_names(root));
    let mut out = vec![];
    for d in all_docs(root).into_iter().filter(|d| doc.is_empty() || d == doc) {
        match check_doc(root, &d, &cast, &media) {
            Ok(l) => out.extend(l),
            Err(e) => out.push(Issue { level: "error", doc: d, at: "file".into(), text: e.0 }),
        }
    }
    if (doc.is_empty() || doc == SHELF)
        && let Err(e) = load_shelf(root)
    {
        out.push(Issue { level: "error", doc: SHELF.into(), at: "file".into(), text: e.0 });
    }
    out
}

fn check_doc(root: &str, d: &str, cast: &[String], media: &[String]) -> Res<Vec<Issue>> {
    if d.starts_with('@') {
        let missing = |p: Photo| Issue { level: "error", doc: d.into(), at: "photos".into(), text: format!("a photo is missing: {}", p.file) };
        return Ok(load_character(root, d)?.photos.into_iter().filter(|p| !media.contains(&p.file)).map(missing).collect());
    }
    if d.contains('/') {
        let s = load_script(root, d)?;
        return Ok(check_script(&s, &load_story(root, &s.story)?, media));
    }
    Ok(check_story(&load_story(root, d)?, cast))
}

/// Everything that holds `q`. A document that cannot be read is passed over; `validate` reports it.
pub fn search(root: &str, q: &str, only: &str) -> Vec<Hit> {
    let look = |d: String| {
        if d.starts_with('@') {
            load_character(root, &d).map(|x| search_character(&x, q))
        } else if d.contains('/') {
            load_script(root, &d).map(|x| search_script(&x, q))
        } else {
            load_story(root, &d).map(|x| search_story(&x, q))
        }
    };
    all_docs(root).into_iter().filter(|d| only.is_empty() || only == d).filter_map(|d| look(d).ok()).flatten().collect()
}

/// A script as comparable lines.
pub fn script_text(root: &str, s: &Script) -> Res<Vec<String>> {
    Ok(script_lines(s, &number_map(&load_story(root, &s.story)?)))
}

/// Starts a story and returns its id.
pub fn new_story(root: &str, name: &str, file: &str) -> Res<String> {
    if name.is_empty() {
        return refuse("a story needs a name");
    }
    // A deleted story keeps its id, so its backups are never taken for those of a new one.
    let taken: Vec<String> = story_ids(root).into_iter().chain(deleted_stories(root).into_iter().map(|d| d.doc)).collect();
    let id = fresh_id(name, &taken);
    let mut s = Story { title: name.into(), ..Story::new(&id, name) };
    if !file.is_empty() {
        s = story_from_md(&read_text(file)?, &id, name);
    }
    if s.sections.is_empty() {
        s.sections.push(Section::new("s-first".into(), 3, "Part 1"));
    }
    create(root, &id, &s)?;
    Ok(id)
}

/// Makes a character sheet and returns its key.
pub fn new_character(root: &str, name: &str, file: &str) -> Res<String> {
    if name.is_empty() {
        return refuse("a character needs a name");
    }
    let id = fresh_id(name, &character_ids(root));
    let c = if file.is_empty() { Character::new(&id, name) } else { character_from_md(&read_text(file)?, &id, name) };
    let key = format!("@{id}");
    create(root, &key, &c)?;
    Ok(key)
}

/// Makes a script and returns its key.
pub fn new_script(root: &str, story: &str, name: &str, panels: usize, copy: &str, ids: &mut Ids) -> Res<String> {
    if name.is_empty() {
        return refuse("a script needs a name");
    }
    let st = load_story(root, story)?;
    let id = fresh_id(name, &script_ids(root, story));
    let from = if copy.is_empty() { script_from_story(&st, ids, &id, name, panels) } else { load_script(root, copy)? };
    let s = Script { id, story: story.into(), name: name.into(), ..from };
    create(root, &s.key(), &s)?;
    Ok(s.key())
}

fn run_other(root: &str, name: &str, a: &Args) -> Res<Value> {
    let (doc, script) = (a.line("doc"), a.line("script"));
    let version = |k: &str| a.num(k, 1, 9999);
    Ok(match name {
        "info" => {
            let title = |d: &str| {
                if d.starts_with('@') {
                    load_character(root, d).map(|x| x.name)
                } else if d.contains('/') {
                    load_script(root, d).map(|x| x.name)
                } else {
                    load_story(root, d).map(|x| x.name)
                }
            };
            let mut docs = all_docs(root).into_iter().map(|d| Ok(json!({"name": title(&d)?, "doc": d}))).collect::<Res<Vec<_>>>()?;
            docs.push(json!({"name": "Designs for every script", "doc": SHELF}));
            let mut deleted = deleted_stories(root);
            deleted.extend(story_ids(root).iter().flat_map(|s| deleted_scripts(root, s)));
            answer(&[("data", root.into()), ("docs", docs.into()), ("deleted", json!(deleted))])
        }
        "show" => answer(&[("text", show_text(root, &doc, &a.line("at"))?.into()), ("doc", doc.into())]),
        // An empty answer about a document that is not there would read as "nothing wrong". Its backups may outlive it.
        "validate" | "search" | "backups" if !matches!(doc.as_str(), "" | SHELF) && !exists(&key_path(root, &doc)?) && (name != "backups" || backups(root, &doc).is_empty()) => {
            return no_such(format!("document called {doc}"));
        }
        "search" => {
            if a.raw("text").is_empty() {
                return refuse("nothing to look for");
            }
            answer(&[("hits", json!(search(root, a.raw("text"), &doc)))])
        }
        "validate" => answer(&[("issues", json!(issues(root, &doc)))]),
        "export" => {
            let v = if a.line("version").is_empty() { None } else { Some(version("version")?) };
            answer(&[("wrote", export_doc(root, &doc, &a.line("format"), &a.line("out"), v, &a.line("page"), &super::load_settings().graphics_gate)?.into())])
        }
        "picture-clean" => answer(&[("wrote", a.line("out").into()), ("found", json!(clean_file(root, &a.line("file"), &a.line("out"), &repair(a)?)?))]),
        "picture-band" => {
            let area = groups(a, "area")?;
            let [area] = area[..] else { return refuse("area takes one place") };
            let fill = if a.has("fill") { a.num("fill", 10, 100)? } else { 62 };
            band_file(root, &a.line("file"), &a.line("words"), &a.line("out"), area, fill as f64 / 100.0)?;
            answer(&[("wrote", a.line("out").into())])
        }
        "story-new" => answer(&[("doc", new_story(root, &a.line("name"), &a.line("file"))?.into())]),
        "story-delete" => {
            let (id, scripts) = (a.line("story"), script_ids(root, &a.line("story")));
            let backup = delete_story(root, &id)?;
            answer(&[("doc", id.into()), ("backup", backup.into()), ("scripts", scripts.into())])
        }
        "story-order" => {
            let ids = a.list("stories");
            let have = story_ids(root);
            if let Some(i) = ids.iter().find(|i| !have.contains(i)) {
                return no_such(format!("story called {i}"));
            }
            order_stories(root, ids)?;
            answer(&[("stories", story_ids(root).join(", ").into())])
        }
        "script-new" => {
            let per = if a.has("panels") { a.num("panels", 1, 9)? as usize } else { 5 };
            let key = new_script(root, &a.line("story"), &a.line("name"), per, &a.line("copy"), &mut seed())?;
            answer(&[("doc", key.into())])
        }
        "script-version" => {
            let n = freeze(root, &script, &a.line("name"))?;
            answer(&[("doc", script.into()), ("version", n.to_string().into())])
        }
        "script-versions" => {
            load_script(root, &script)?;
            let one = |n| {
                let v = load_version(root, &script, n)?;
                Ok(json!({"version": n, "name": v.name, "created": v.created, "pages": v.script.pages.len(), "panels": v.script.panels.len()}))
            };
            answer(&[("versions", version_numbers(root, &script).into_iter().map(one).collect::<Res<Vec<_>>>()?.into())])
        }
        "script-compare" => {
            let from = load_version(root, &script, version("from")?)?.script;
            let to = if a.line("to").is_empty() { load_script(root, &script)? } else { load_version(root, &script, version("to")?)?.script };
            let text = view_diff(&diff_lines(&script_text(root, &from)?, &script_text(root, &to)?));
            answer(&[("doc", script.into()), ("text", text.into())])
        }
        "script-restore" => {
            let kept = restore_version(root, &script, version("version")?)?;
            let kept = if kept == 0 { String::new() } else { kept.to_string() };
            answer(&[("doc", script.into()), ("saved_draft_as", kept.into())])
        }
        "script-delete" => {
            let versions = version_numbers(root, &script).len();
            let backup = delete_script(root, &script)?;
            answer(&[("doc", script.into()), ("backup", backup.into()), ("versions", versions.into())])
        }
        "character-new" => answer(&[("doc", new_character(root, &a.line("name"), &a.line("file"))?.into())]),
        "backups" => {
            key_path(root, &doc)?;
            answer(&[("backups", backups(root, &doc).into())])
        }
        "restore" => {
            restore_backup(root, &doc, &a.line("backup"))?;
            answer(&[("doc", doc.into())])
        }
        _ => return refuse(format!("{name} is not ready")),
    })
}
