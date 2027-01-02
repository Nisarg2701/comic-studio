//! What the window knows and how it changes. Nothing here draws or touches the disk: work that needs the
//! disk, a dialog or the clipboard is put in `todo` and done by jobs.rs after the frame.

use crate::core::*;
use crate::store::Deleted;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Screen {
    #[default]
    Beats,
    Script,
    Boards,
    Designs,
    Read,
    Remarks,
    Compare,
    Cast,
    Find,
    Settings,
}

/// Which open document something belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Story,
    Script,
    Sheet,
    Shelf,
}

/// Names one editable text: a field of the thing called `id`. `n` tells lines and photos apart.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Spot {
    pub name: &'static str,
    pub id: String,
    pub n: usize,
}

pub fn spot(name: &'static str, id: &str) -> Spot {
    Spot { name, id: id.into(), n: 0 }
}

/// The one text being edited, as typed. `caret` is a byte in it. `focus` asks the next frame for the keyboard.
#[derive(Default)]
pub struct Ed {
    pub spot: Spot,
    pub text: String,
    pub caret: usize,
    pub focus: bool,
    /// Just clicked into: the beat or panel around it is chosen once the mouse button is up, so nothing
    /// moves under the pointer.
    pub arrive: bool,
}

/// An open document. `base` is its text as last read or written, `stamp` the file's time then.
#[derive(Clone, Default)]
pub struct Open {
    pub key: String,
    pub base: String,
    pub stamp: i64,
    pub dirty: bool,
    /// The newest deletion of a story or script with this key when it was opened. A later one means this one is gone.
    pub seen: String,
}

#[derive(Clone)]
pub struct Step {
    kind: Kind,
    key: String,
    tag: String,
    tick: u64,
    before: String,
    after: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Drag {
    #[default]
    None,
    Line {
        k: usize,
        dx: f64,
        dy: f64,
    },
    Tip {
        k: usize,
        /// Which tail, from 0.
        n: usize,
    },
    Pan {
        x: f64,
        y: f64,
    },
    Pencil,
}

/// The mouse on the page in Boards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Down,
    Move,
    Up,
}

#[derive(Clone)]
pub struct Item {
    pub key: String,
    pub name: String,
}

/// A backup of the open storyboard: what is in it, how many beats differ from now, and how many copies were made
/// right after it.
#[derive(Clone)]
pub struct Kept {
    pub name: String,
    pub beats: usize,
    pub words: usize,
    pub differ: usize,
    pub more: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Load(String),
    /// Opens a document and shows the thing with this id.
    Jump(String, String),
    Save,
    Undo,
    Redo,
    CopyMcp,
    CopyCommand,
    Picture,
    /// Chooses the foreground figure of the panel's picture.
    Cutout,
    /// Takes an image tool's sparkle marks out of the panel's picture.
    Clean,
    /// Designs one line of the chosen panel, or all of the panel or page that have no design.
    Scene(Fit),
    Photo,
    Export(&'static str),
    NewVersion,
    Compare(u64),
    Restore(u64),
    RestoreBackup(String),
    /// Reads what Settings can bring back.
    Backups,
    DeleteStory,
    DeleteScript,
    BringBack(Deleted),
    Create,
    ChooseData,
    ChooseFile,
    Search,
    Check,
    Reveal,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    Line,
    Panel,
    Page,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum New {
    Story,
    Script,
    Sheet,
}

/// The small question on top of the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    New(New),
    Restore(String),
    /// Whether to delete the open story or script.
    Delete(Kind),
    BringBack(Deleted),
    /// The open story or script, by name, was deleted by someone else. True when words not saved yet went to its backup.
    Gone(Kind, String, bool),
    Export,
}

/// Switches a person turns on and off.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Switch {
    Spreads,
    Pencil,
    Bare,
    Done,
    Photos,
    /// Every backup in Settings, not one for each stretch of work.
    Copies,
}

/// How many pages Table read shows at once.
pub const READ_PAGES: usize = 10;

#[derive(Default)]
pub struct State {
    pub root: String,
    pub fonts: Option<Arc<Fonts>>,
    pub stories: Vec<Item>,
    pub scripts: Vec<Item>,
    pub cast: Vec<Character>,
    pub screen: Screen,
    pub agent: bool,
    pub agent_text: String,
    pub agent_command: String,
    pub story: Story,
    pub script: Script,
    pub sheet: Character,
    /// The studio's designs, for every script.
    pub shelf: Shelf,
    pub story_file: Open,
    pub script_file: Open,
    pub sheet_file: Open,
    pub shelf_file: Open,
    pub section: String,
    pub beat: String,
    pub page: String,
    pub panel: String,
    pub line: Option<usize>,
    pub design: String,
    pub ed: Ed,
    /// Text typed in the window that belongs to no document: a search, a new name.
    pub local: HashMap<&'static str, String>,
    pub on: HashSet<Switch>,
    pub undo: Vec<Step>,
    pub redo: Vec<Step>,
    /// Goes up with every change, so views know when to look again.
    pub rev: u64,
    pub tick: u64,
    pub changed_at: u64,
    pub todo: Vec<Job>,
    pub note: String,
    pub bad: bool,
    pub drag: Drag,
    pub drag_id: u64,
    pub ask: Option<Ask>,
    pub versions: Vec<(u64, String, String)>,
    /// A page being sharpened for print, which takes about half a minute.
    pub printing: Option<std::thread::JoinHandle<Res<String>>>,
    /// Earlier states of the open storyboard, newest first, and how many copies there are in all.
    pub copies: Vec<Kept>,
    pub copies_all: usize,
    /// The deleted stories, and the deleted scripts of the open one.
    pub deleted: Vec<Deleted>,
    pub compared: u64,
    pub diff: Vec<DiffLine>,
    pub hits: Vec<Hit>,
    pub issues: Vec<Issue>,
    /// The first page shown in Table read.
    pub from: usize,
    pub seed: u64,
    /// What the list of characters and the agent text were last made from.
    pub cast_stamp: i64,
    pub agent_rev: u64,
    /// Scrolls the main part back to the top.
    pub to_top: bool,
    /// Scrolls to this section of the character sheet.
    pub to_part: String,
}

impl Default for Story {
    fn default() -> Story {
        Story::new("", "")
    }
}
impl Default for Script {
    fn default() -> Script {
        Script::new("", "", "")
    }
}
impl Default for Character {
    fn default() -> Character {
        Character::new("", "")
    }
}

/// `mine`, edited from `base`, on top of `theirs`.
pub fn rebase(base: &str, mine: &str, theirs: &str) -> String {
    let read = |t: &str| serde_json::from_str::<Value>(t).unwrap_or_default();
    merge(&read(base), &read(mine), &read(theirs)).value.to_string()
}

impl Spot {
    pub fn kind(&self) -> Option<Kind> {
        match self.name.split('.').next()? {
            "story" | "section" | "beat" => Some(Kind::Story),
            "script" | "page" | "panel" | "line" | "remark" | "design" => Some(Kind::Script),
            "sheet" | "part" | "photo" => Some(Kind::Sheet),
            "shelf" => Some(Kind::Shelf),
            _ => None,
        }
    }

    /// The fields where Enter starts a new line.
    pub fn long(&self) -> bool {
        ["story.intro", "beat.action", "beat.lines", "beat.notes", "panel.text", "panel.lines", "page.lead", "line.text", "remark.text", "remark.reply", "sheet.intro", "part.text"]
            .contains(&self.name)
    }

    fn tag(&self) -> String {
        format!("{} {} {}", self.name, self.id, self.n)
    }
}

impl State {
    pub fn say(&mut self, text: impl Into<String>) {
        (self.note, self.bad) = (text.into(), false);
    }
    pub fn warn(&mut self, text: impl Into<String>) {
        (self.note, self.bad) = (text.into(), true);
    }

    // ---- documents as text, for saving, merging and undo ----

    pub fn text_of(&self, k: Kind) -> String {
        match k {
            Kind::Story => encode(&self.story),
            Kind::Script => encode(&self.script),
            Kind::Sheet => encode(&self.sheet),
            Kind::Shelf => encode(&self.shelf),
        }
    }

    pub fn file(&mut self, k: Kind) -> &mut Open {
        match k {
            Kind::Story => &mut self.story_file,
            Kind::Script => &mut self.script_file,
            Kind::Sheet => &mut self.sheet_file,
            Kind::Shelf => &mut self.shelf_file,
        }
    }

    /// Replaces a document by `text`. The text being typed stays as it is, unless its field changed underneath.
    pub fn put_doc(&mut self, k: Kind, text: &str) -> bool {
        let was = self.value(&self.ed.spot);
        let done = match k {
            Kind::Story => decode(text).map(|x| self.story = x),
            Kind::Script => decode(text).map(|x| self.script = x),
            Kind::Sheet => decode(text).map(|x| self.sheet = x),
            Kind::Shelf => decode(text).map(|x| self.shelf = x),
        };
        if done.is_err() {
            return false;
        }
        let now = self.value(&self.ed.spot);
        if now != was {
            self.ed.caret = floor_cut(&now, self.ed.caret);
            self.ed.text = now;
        }
        self.settle();
        self.rev += 1;
        true
    }

    /// Makes every selection point at something that exists.
    pub fn settle(&mut self) {
        let s = self;
        if s.story.section_index(&s.section).is_none() {
            s.section = s.story.beats.first().map(|b| b.section.clone()).or(s.story.sections.first().map(|x| x.id.clone())).unwrap_or_default();
        }
        if s.story.beat_index(&s.beat).is_none() {
            s.beat.clear();
        }
        match s.script.panel_index(&s.panel) {
            Some(i) => s.page = s.script.panels[i].page.clone(),
            None => {
                s.panel.clear();
                s.line = None;
            }
        }
        if s.script.page_index(&s.page).is_none() {
            s.page = s.script.pages.first().map(|p| p.id.clone()).unwrap_or_default();
        }
        let lines = s.script.panel_index(&s.panel).map_or(0, |i| s.script.panels[i].lines.len());
        s.line = s.line.filter(|k| *k < lines);
        if s.any_design(&s.design).is_none() {
            s.design = s.shelf.designs.iter().chain(&s.script.designs).next().map(|d| d.id.clone()).unwrap_or_default();
        }
    }

    /// Records a change to `k` for undo and saving. Typing in one place becomes one step.
    pub fn mark(&mut self, k: Kind, before: String, tag: &str) {
        let after = self.text_of(k);
        if after == before {
            return;
        }
        self.rev += 1;
        self.changed_at = self.tick;
        self.file(k).dirty = true;
        let (key, tick) = (self.file(k).key.clone(), self.tick);
        self.redo.clear();
        if let Some(last) = self.undo.last_mut()
            && !tag.is_empty()
            && last.tag == tag
            && last.key == key
            && tick - last.tick < 4
        {
            (last.after, last.tick) = (after, tick);
            return;
        }
        self.undo.push(Step { kind: k, key, tag: tag.into(), tick, before, after });
        if self.undo.len() > 120 {
            self.undo.remove(0);
        }
    }

    /// Takes one step back or forward by merging the opposite change into what is there now.
    pub fn step(&mut self, back: bool) {
        let Some(mut t) = (if back { self.undo.pop() } else { self.redo.pop() }) else {
            return self.say(if back { "Nothing to undo" } else { "Nothing to redo" });
        };
        if self.file(t.kind).key != t.key {
            // The change was in a document that is not open: open it first, then ask again.
            self.todo.push(Job::Load(t.key.clone()));
            if back {
                self.undo.push(t)
            } else {
                self.redo.push(t)
            }
            return self.say(format!("Opened the place of that change. Press again to {} it.", if back { "undo" } else { "redo" }));
        }
        let now = self.text_of(t.kind);
        let to = if back { rebase(&t.after, &t.before, &now) } else { rebase(&t.before, &t.after, &now) };
        if !self.put_doc(t.kind, &to) {
            return self.warn("That change could not be undone");
        }
        self.file(t.kind).dirty = true;
        self.changed_at = self.tick;
        t.tag.clear();
        if back {
            self.redo.push(t)
        } else {
            self.undo.push(t)
        }
        self.say(if back { "Undone" } else { "Redone" });
    }

    pub fn ids(&mut self) -> Ids {
        self.seed = self.seed.wrapping_mul(31).wrapping_add(self.tick * 7919 + self.rev + 1);
        Ids { state: self.seed }
    }

    // ---- editable texts ----

    /// The text a spot stands for, read from the documents.
    pub fn value(&self, p: &Spot) -> String {
        self.find_value(p).unwrap_or_default()
    }

    fn find_value(&self, p: &Spot) -> Option<String> {
        if p.kind().is_none() {
            return self.local.get(p.name).cloned();
        }
        let beat = || self.story.beat_index(&p.id).map(|i| &self.story.beats[i]);
        let page = || self.script.page_index(&p.id).map(|i| &self.script.pages[i]);
        let panel = || self.script.panel_index(&p.id).map(|i| &self.script.panels[i]);
        let remark = || self.script.remarks.iter().find(|r| r.id == p.id);
        let part = || self.sheet.sections.iter().find(|x| x.id == p.id);
        Some(match p.name {
            "section.title" => self.story.sections[self.story.section_index(&p.id)?].title.clone(),
            "beat.action" => beat()?.action.clone(),
            "beat.lines" => show_lines(&beat()?.lines),
            "beat.notes" => beat()?.notes.clone(),
            "page.title" => page()?.title.clone(),
            "page.grid" => page()?.grid.clone(),
            "page.rh" => page()?.rh.clone(),
            "remark.text" => remark()?.text.clone(),
            "remark.reply" => remark()?.reply.clone(),
            "panel.text" => panel()?.text.clone(),
            "panel.shot" => panel()?.shot.clone(),
            "panel.lines" => show_lines(&panel()?.lines),
            "line.text" => panel()?.lines.get(p.n)?.text.clone(),
            "line.who" => panel()?.lines.get(p.n)?.speaker(),
            "design.name" => self.script.design(&p.id)?.name.clone(),
            "shelf.name" => self.shelf_design(&p.id)?.name.clone(),
            "sheet.name" => self.sheet.name.clone(),
            "sheet.title" => self.sheet.title.clone(),
            "sheet.intro" => self.sheet.intro.clone(),
            "sheet.aliases" => self.sheet.aliases.join(", "),
            "photo.caption" => self.sheet.photos.get(p.n)?.caption.clone(),
            "part.title" => part()?.title.clone(),
            "part.text" => part()?.text.clone(),
            _ => return None,
        })
    }

    /// Puts typed text where the spot points.
    pub fn set_value(&mut self, p: &Spot, t: String) {
        let Some(kind) = p.kind() else {
            self.local.insert(p.name, t);
            self.rev += 1;
            return;
        };
        let before = self.text_of(kind);
        self.store_value(p, t);
        self.mark(kind, before, &p.tag());
    }

    fn store_value(&mut self, p: &Spot, t: String) -> Option<()> {
        let field = p.name.split_once('.')?.1;
        match p.name.split('.').next()? {
            "section" => {
                let i = self.story.section_index(&p.id)?;
                self.story.sections[i].title = t;
            }
            "beat" => {
                let i = self.story.beat_index(&p.id)?;
                let b = &mut self.story.beats[i];
                match field {
                    "action" => b.action = t,
                    "lines" => b.lines = reline(&b.lines, &t),
                    _ => b.notes = t,
                }
            }
            "page" => {
                let i = self.script.page_index(&p.id)?;
                let g = &mut self.script.pages[i];
                match field {
                    "title" => g.title = t,
                    "grid" => g.grid = t,
                    _ => g.rh = t,
                }
            }
            "remark" => {
                let r = self.script.remarks.iter_mut().find(|r| r.id == p.id)?;
                if field == "text" { r.text = t } else { r.reply = t }
            }
            "design" => self.script.designs.iter_mut().find(|d| d.id == p.id)?.name = t,
            "shelf" => self.shelf.designs.iter_mut().find(|d| d.id == p.id)?.name = t,
            "panel" => {
                let i = self.script.panel_index(&p.id)?;
                let q = &mut self.script.panels[i];
                match field {
                    "text" => q.text = t,
                    "shot" => q.shot = t,
                    _ => q.lines = reline(&q.lines, &t),
                }
            }
            "line" => {
                let i = self.script.panel_index(&p.id)?;
                let l = self.script.panels[i].lines.get_mut(p.n)?;
                if field == "text" {
                    l.text = t;
                } else {
                    // The same rule as typing `WHO (mod): words` in the dialogue box.
                    let x = parse_line(&format!("{t}: x"));
                    (l.who, l.how) = if x.text == "x" { (x.who, x.how) } else { (t, String::new()) };
                }
            }
            "sheet" => match field {
                "name" => self.sheet.name = t,
                "title" => self.sheet.title = t,
                "intro" => self.sheet.intro = t,
                _ => self.sheet.aliases = t.split(',').map(str::trim).filter(|a| !a.is_empty()).map(Into::into).collect(),
            },
            "photo" => self.sheet.photos.get_mut(p.n)?.caption = t,
            "part" => {
                let x = self.sheet.sections.iter_mut().find(|x| x.id == p.id)?;
                if field == "title" { x.title = t } else { x.text = t }
            }
            _ => return None,
        }
        Some(())
    }

    // ---- typing ----

    /// Starts editing a spot, with the caret at the end.
    pub fn edit(&mut self, p: Spot) {
        let text = self.value(&p);
        self.ed = Ed { caret: text.len(), spot: p, text, focus: true, arrive: false };
    }

    /// The keyboard came to a field by a click.
    pub fn clicked_into(&mut self, p: Spot) {
        self.edit(p);
        (self.ed.focus, self.ed.arrive) = (false, true);
    }

    /// Chooses the beat or panel that was clicked into.
    pub fn arrive(&mut self) {
        if !std::mem::take(&mut self.ed.arrive) {
            return;
        }
        let p = self.ed.spot.clone();
        if p.name.starts_with("beat.") {
            self.beat = p.id;
        } else if p.name.starts_with("panel.") && self.panel != p.id {
            (self.panel, self.line) = (p.id, None);
            self.settle();
        } else if p.name.starts_with("line.") {
            (self.panel, self.line) = (p.id, Some(p.n));
        }
    }

    /// Ends the edit. The document already holds the text.
    pub fn leave(&mut self) {
        self.ed = Ed::default();
    }

    /// The text being edited is now `text`.
    pub fn typed(&mut self, text: String, caret: usize) {
        let text = if self.ed.spot.long() { text.replace("\r\n", "\n") } else { text.replace("\r\n", " ").replace('\n', " ") };
        self.ed.caret = floor_cut(&text, caret);
        self.ed.text = text.clone();
        let p = self.ed.spot.clone();
        self.set_value(&p, text);
    }

    /// Enter in a field of one line, or Ctrl+Enter in any field. False when Enter should add a line.
    pub fn enter(&mut self, ctrl: bool) -> bool {
        let p = self.ed.spot.clone();
        if ctrl && p.name.starts_with("beat.") {
            self.beat = p.id;
            self.beat_do("add");
        } else if ctrl && p.name.starts_with("panel.") {
            self.panel = p.id;
            self.panel_do("add");
        } else if p.long() {
            return false;
        } else {
            match p.name {
                "find" => self.todo.push(Job::Search),
                "new" => self.todo.push(Job::Create),
                "version" => self.todo.push(Job::NewVersion),
                _ => self.leave(),
            }
        }
        true
    }

    /// Tab goes from what happens to what is said, then to the next beat or panel. False where Tab means nothing special.
    pub fn tab(&mut self) -> bool {
        let p = self.ed.spot.clone();
        match p.name {
            "beat.action" => self.edit(spot("beat.lines", &p.id)),
            "panel.text" => self.edit(spot("panel.lines", &p.id)),
            "beat.lines" => {
                let next = self.story.beat_index(&p.id).and_then(|i| self.story.beats.get(i + 1));
                if let Some(b) = next {
                    (self.beat, self.section) = (b.id.clone(), b.section.clone());
                    self.edit(spot("beat.action", &self.beat.clone()));
                }
            }
            "panel.lines" => {
                let on = self.script.panels_of(&self.page);
                let k = on.iter().position(|i| self.script.panels[*i].id == p.id).unwrap_or(0);
                if let Some(i) = on.get(k + 1) {
                    self.panel = self.script.panels[*i].id.clone();
                    self.edit(spot("panel.text", &self.panel.clone()));
                }
            }
            _ => return false,
        }
        true
    }

    // ---- going places ----

    pub fn go(&mut self, x: Screen) {
        self.leave();
        self.screen = x;
        self.from = 0;
        self.rev += 1;
        self.drag = Drag::None;
        self.to_top = true;
        if x == Screen::Find {
            self.edit(spot("find", ""));
        }
        if x == Screen::Settings {
            self.on.remove(&Switch::Copies);
            self.todo.extend([Job::Backups, Job::Check]);
        }
    }

    pub fn set_agent(&mut self, on: bool) {
        self.agent = on;
        self.leave();
        self.rev += 1;
    }

    pub fn open(&mut self, key: &str) {
        self.leave();
        self.to_top = true;
        self.todo.push(Job::Load(key.into()));
    }

    pub fn jump(&mut self, doc: &str, id: &str) {
        self.leave();
        self.todo.push(Job::Jump(doc.into(), id.into()));
    }

    pub fn pick_section(&mut self, id: &str) {
        self.leave();
        self.section = id.into();
        self.beat.clear();
        self.rev += 1;
        self.to_top = true;
    }

    pub fn pick_beat(&mut self, id: &str) {
        self.leave();
        self.beat = id.into();
        if let Some(i) = self.story.beat_index(id) {
            self.section = self.story.beats[i].section.clone();
        }
    }

    pub fn pick_page(&mut self, id: &str) {
        self.leave();
        self.page = id.into();
        self.panel.clear();
        self.line = None;
        self.rev += 1;
        self.to_top = true;
    }

    pub fn pick_panel(&mut self, id: &str) {
        self.leave();
        self.panel = id.into();
        self.line = None;
        self.settle();
        self.rev += 1;
    }

    /// Turns the page on the screens that show the script's pages.
    pub fn turn(&mut self, on: bool) {
        match self.screen {
            Screen::Read => {
                let to = if on { self.from + READ_PAGES } else { self.from.saturating_sub(READ_PAGES) };
                if to != self.from && to < self.script.pages.len() {
                    (self.from, self.to_top) = (to, true);
                }
            }
            Screen::Script | Screen::Boards => {
                self.page_do(if on { "next" } else { "back" });
                if self.screen == Screen::Boards && self.on.contains(&Switch::Spreads) {
                    // All pages stays where it is, and moves only to show the page.
                    self.to_top = false;
                    self.to_part = self.page.clone();
                }
            }
            _ => {}
        }
    }

    /// Leaves no beat, panel or line chosen on the screen that is open.
    pub fn unpick(&mut self) {
        self.leave();
        self.drag = Drag::None;
        match self.screen {
            Screen::Beats => self.beat.clear(),
            Screen::Script | Screen::Boards => {
                self.panel.clear();
                self.line = None;
            }
            _ => return,
        }
        self.rev += 1;
    }

    pub fn toggle(&mut self, x: Switch) {
        if !self.on.remove(&x) {
            self.on.insert(x);
        }
        self.rev += 1;
    }

    pub fn ask(&mut self, what: Option<Ask>) {
        self.leave();
        self.local.remove("file");
        if let Some(Ask::New(_)) = what {
            self.local.remove("new");
            self.edit(spot("new", ""));
        }
        self.ask = what;
    }

    /// Drops the undo steps of a document that is gone, which would block the ones before them.
    pub fn forget(&mut self, key: &str) {
        self.undo.retain(|t| t.key != key);
        self.redo.retain(|t| t.key != key);
    }

    /// Closes the open script, which is no longer in the data folder.
    pub fn close_script(&mut self) {
        let key = std::mem::take(&mut self.script_file).key;
        self.script = Script::default();
        self.scripts.retain(|c| c.key != key);
        self.forget(&key);
        self.versions.clear();
        self.diff.clear();
        self.compared = 0;
        if self.ed.spot.kind() == Some(Kind::Script) {
            self.leave();
        }
        if matches!(self.ask, Some(Ask::Delete(Kind::Script) | Ask::Export)) {
            self.ask = None;
        }
        if matches!(self.screen, Screen::Script | Screen::Boards | Screen::Read | Screen::Remarks | Screen::Compare) {
            self.go(Screen::Beats);
        }
        self.settle();
        self.rev += 1;
    }

    /// Closes the open story and its script, which are no longer in the data folder. No other story is opened,
    /// so nothing that was meant for this one can reach another.
    pub fn close_story(&mut self) {
        self.close_script();
        let key = std::mem::take(&mut self.story_file).key;
        self.story = Story::default();
        self.stories.retain(|x| x.key != key);
        self.scripts.clear();
        self.copies.clear();
        self.copies_all = 0;
        self.deleted.retain(|d| !d.doc.contains('/'));
        let of_it = |t: &Step| t.key.split('/').next() == Some(&key);
        self.undo.retain(|t| !of_it(t));
        self.redo.retain(|t| !of_it(t));
        if self.ed.spot.kind() == Some(Kind::Story) {
            self.leave();
        }
        if !matches!(self.ask, Some(Ask::New(New::Story | New::Sheet))) {
            self.ask = None;
        }
        self.settle();
        self.rev += 1;
    }

    /// Shows the thing called `id` in the documents that are open.
    pub fn show(&mut self, id: &str) {
        let script = if self.screen == Screen::Boards { Screen::Boards } else { Screen::Script };
        if self.story.beat_index(id).is_some() {
            self.screen = Screen::Beats;
            self.pick_beat(id);
        } else if self.story.section_index(id).is_some() {
            self.screen = Screen::Beats;
            self.section = id.into();
        } else if self.script.panel_index(id).is_some() {
            self.screen = script;
            self.pick_panel(id);
        } else if self.script.page_index(id).is_some() {
            self.screen = script;
            self.pick_page(id);
        }
        self.rev += 1;
    }

    // ---- beats ----

    pub fn beat_do(&mut self, what: &str) {
        let before = self.text_of(Kind::Story);
        let mut ids = self.ids();
        let at = self.story.beat_index(&self.beat);
        let mut next = None;
        match (what, at) {
            ("add", _) => {
                let after = at.or(self.story.beats.iter().rposition(|b| b.section == self.section));
                self.beat = self.story.add(&mut ids, after, &self.section);
                next = Some(spot("beat.action", &self.beat));
            }
            ("drop-section", _) => {
                let k = self.story.section_index(&self.section).unwrap_or(0);
                if let Err(e) = self.story.drop_section(k) {
                    return self.warn(e.0);
                }
                self.settle();
                self.say("The heading is gone; its beats joined their neighbours");
            }
            (_, None) => return,
            ("split", Some(i)) => {
                let b = &self.story.beats[i];
                let (cut, line) = self.cut_at("beat", &b.id, b.action.len(), b.lines.len());
                self.beat = self.story.split(&mut ids, i, cut, line);
                next = Some(spot("beat.action", &self.beat));
            }
            ("merge", Some(i)) => match self.story.merge_up(i) {
                Ok(id) => {
                    self.beat = id;
                    self.leave();
                }
                Err(e) => return self.warn(e.0),
            },
            ("up" | "down", Some(i)) => {
                let j = self.story.shift(i, what == "down");
                self.section = self.story.beats[j].section.clone();
            }
            ("delete", Some(i)) => {
                self.leave();
                self.story.beats.remove(i);
                self.beat = self.story.beats.get(i).filter(|b| b.section == self.section).map(|b| b.id.clone()).unwrap_or_default();
                self.say("Beat deleted. Ctrl+Z brings it back.");
            }
            ("silent", Some(i)) => self.story.beats[i].silent = !self.story.beats[i].silent,
            ("part" | "act", Some(i)) => {
                let (level, title) = if what == "act" { (2, "New act") } else { (3, "New part") };
                self.section = self.story.section_at(&mut ids, i, level, title);
                next = Some(spot("section.title", &self.section));
            }
            _ => return,
        }
        self.mark(Kind::Story, before, "");
        if let Some(p) = next {
            self.edit(p);
        }
    }

    /// Where Split here cuts: at the caret in the action (all lines go on), or after the line of the caret.
    fn cut_at(&self, of: &str, id: &str, all: usize, lines: usize) -> (usize, usize) {
        let p = &self.ed.spot;
        if p.id == id && p.name == if of == "beat" { "beat.action" } else { "panel.text" } {
            return (self.ed.caret, 0);
        }
        if p.id == id && p.name == format!("{of}.lines") {
            return (all, parse_lines(&self.ed.text[..self.ed.caret]).len());
        }
        (all, lines)
    }

    pub fn cast_toggle(&mut self, id: &str) {
        let Some(i) = self.story.beat_index(&self.beat) else { return };
        let before = self.text_of(Kind::Story);
        let who = &mut self.story.beats[i].characters;
        match who.iter().position(|c| c == id) {
            Some(k) => drop(who.remove(k)),
            None => who.push(id.into()),
        }
        self.mark(Kind::Story, before, "");
    }

    // ---- pages and panels ----

    /// Changes the script as one undo step.
    pub fn change_script(&mut self, tag: &str, f: impl FnOnce(&mut Script)) {
        let before = self.text_of(Kind::Script);
        f(&mut self.script);
        self.mark(Kind::Script, before, tag);
    }

    pub fn page_do(&mut self, what: &str) {
        let n = self.script.pages.len();
        let i = self.script.page_index(&self.page).unwrap_or(0);
        let to = match what {
            "next" => i + 1,
            "back" => i.wrapping_sub(1),
            _ => n,
        };
        if what == "next" || what == "back" {
            if to < n {
                self.pick_page(&self.script.pages[to].id.clone());
            }
            return;
        }
        let before = self.text_of(Kind::Script);
        let mut ids = self.ids();
        match what {
            "add" => {
                self.page = self.script.add_page(&mut ids, (n > 0).then_some(i));
                self.panel.clear();
                let k = self.script.page_index(&self.page).unwrap_or(0);
                self.script.add_panel(&mut ids, k, None);
            }
            _ if n == 0 => return,
            "delete" => {
                self.leave();
                self.script.drop_page(i);
                self.panel.clear();
                self.page = self.script.pages.get(i).or(self.script.pages.last()).map(|p| p.id.clone()).unwrap_or_default();
                self.say("Page deleted. Ctrl+Z brings it back.");
            }
            "earlier" if i > 0 => self.script.move_page(i, i - 1),
            "later" => self.script.move_page(i, i + 1),
            "spread" => self.script.pages[i].spread = !self.script.pages[i].spread,
            "places" => self.script.panels.iter_mut().filter(|q| q.page == self.page).flat_map(|q| &mut q.lines).for_each(|l| l.place = None),
            _ => return,
        }
        self.settle();
        self.mark(Kind::Script, before, "");
    }

    pub fn panel_do(&mut self, what: &str) {
        let before = self.text_of(Kind::Script);
        let mut ids = self.ids();
        let at = self.script.panel_index(&self.panel);
        let mut next = None;
        match (what, at) {
            ("add", _) => {
                let Some(p) = self.script.page_index(&self.page) else { return };
                self.panel = self.script.add_panel(&mut ids, p, at);
                self.line = None;
                if self.screen == Screen::Script {
                    next = Some(spot("panel.text", &self.panel));
                }
            }
            ("remark" | "remark-page", _) => {
                let on = if what == "remark" && at.is_some() { self.panel.clone() } else { self.page.clone() };
                if on.is_empty() {
                    return;
                }
                let id = ids.next("r");
                self.script.remarks.push(Remark { id: id.clone(), on, ..Remark::default() });
                self.screen = Screen::Remarks;
                next = Some(spot("remark.text", &id));
            }
            (_, None) => return,
            ("split", Some(i)) => {
                let q = &self.script.panels[i];
                let (cut, line) = self.cut_at("panel", &q.id, q.text.len(), q.lines.len());
                self.panel = self.script.split_panel(&mut ids, i, cut, line);
                self.leave();
            }
            ("merge", Some(i)) => match self.script.merge_panel(i) {
                Ok(id) => {
                    self.panel = id;
                    self.leave();
                }
                Err(e) => return self.warn(e.0),
            },
            ("up" | "down", Some(i)) => {
                let j = self.script.shift_panel(i, what == "down");
                self.page = self.script.panels[j].page.clone();
            }
            ("delete", Some(i)) => {
                self.leave();
                self.script.drop_panel(i);
                self.panel.clear();
                self.say("Panel deleted. Ctrl+Z brings it back.");
            }
            ("clear", Some(i)) => {
                if self.script.panels[i].set_image(String::new()) {
                    self.say("Picture and its cut-out removed. Ctrl+Z brings both back.");
                }
                self.script.panels[i].refit();
            }
            ("uncut", Some(i)) => self.script.panels[i].cutout.clear(),
            ("fit", Some(i)) => self.script.panels[i].refit(),
            ("rub", Some(i)) => self.script.panels[i].sketch.clear(),
            _ => return,
        }
        self.settle();
        self.mark(Kind::Script, before, "");
        if let Some(p) = next {
            self.edit(p);
        }
    }

    pub fn line_do(&mut self, what: &str) {
        let Some(i) = self.script.panel_index(&self.panel) else { return };
        let before = self.text_of(Kind::Script);
        let lines = &mut self.script.panels[i].lines;
        let n = lines.len();
        if let Some(kind) = what.strip_prefix("add") {
            let (who, text) = match kind {
                "-sound" => ("SFX".into(), "BOOM"),
                "-caption" => ("CAPTION".into(), ""),
                // Most often one person goes on talking.
                _ => (lines.iter().rev().find(|l| l.is_speech()).map(|l| l.who.clone()).or(self.cast.first().map(|c| c.name.to_uppercase())).unwrap_or("NAME".into()), ""),
            };
            lines.push(Line::new(&who, "", text));
            self.line = Some(n);
            self.mark(Kind::Script, before, "");
            return self.edit(Spot { name: "line.text", id: self.panel.clone(), n });
        }
        let Some(k) = self.line.filter(|k| *k < n) else { return };
        let boxed = self.box_of(i);
        let lines = &mut self.script.panels[i].lines;
        match what {
            "delete" => {
                lines.remove(k);
                self.line = None;
                self.leave();
            }
            "earlier" if k > 0 => {
                lines.swap(k, k - 1);
                self.line = Some(k - 1);
                self.leave();
            }
            "later" if k + 1 < n => {
                lines.swap(k, k + 1);
                self.line = Some(k + 1);
                self.leave();
            }
            "reset" => lines[k].place = None,
            "behind" => lines[k].behind = !lines[k].behind,
            "tail" => {
                let mut p = place_of(lines, k);
                if p.tail == "none" {
                    p.tail = "auto".into();
                } else {
                    p.no_tails();
                }
                lines[k].place = Some(p);
            }
            "chain" => {
                let mut p = place_of(lines, k);
                if p.chain {
                    p.chain = false;
                } else if let (Some(f), Some(r)) = (&self.fonts, boxed) {
                    p = chained_place(lines, k, r, &self.script.designs, &|t, a| f.width(t, a));
                }
                lines[k].place = Some(p);
            }
            _ => return,
        }
        self.settle();
        self.mark(Kind::Script, before, "");
    }

    /// Changes where the chosen line sits on the page.
    fn place(&mut self, tag: &str, f: impl FnOnce(&mut Place)) {
        let (Some(i), Some(k)) = (self.script.panel_index(&self.panel), self.line) else { return };
        self.change_script(tag, |s| {
            let lines = &mut s.panels[i].lines;
            if k < lines.len() {
                let mut p = place_of(lines, k);
                f(&mut p);
                lines[k].place = Some(p);
            }
        });
    }

    /// One more tail on the chosen balloon, on the side farthest from the tails it has, ready to be dragged.
    pub fn add_tail(&mut self) {
        let (Some(i), Some(k)) = (self.script.panel_index(&self.panel), self.line) else { return };
        let (Some(r), Some(l)) = (self.box_of(i), self.letters_of(i).into_iter().find(|l| l.line == k)) else { return };
        let (mut best, mut room) = ((l.x, l.y), -1.0);
        // Below first, then to each side in turn.
        for step in [0, 1, -1, 2, -2, 3, -3, 4, -4, 5, -5, 6] {
            let (sin, cos) = (90.0 + 30.0 * step as f64).to_radians().sin_cos();
            let t = ((l.x + (l.rx + 90.0) * cos).clamp(r.x + 20.0, r.x + r.w - 20.0), (l.y + (l.ry + 90.0) * sin).clamp(r.y + 20.0, r.y + r.h - 20.0));
            // A tip inside the balloon would not show.
            let inside = ((t.0 - l.x) / l.rx).hypot((t.1 - l.y) / l.ry) < 1.2;
            let free = if inside { 0.0 } else { l.tips.iter().map(|o| (o.0 - t.0).hypot(o.1 - t.1)).fold(f64::MAX, f64::min) };
            if free > room {
                (best, room) = (t, free);
            }
        }
        let tip = point_at(r, best.0, best.1);
        self.place("", |p| p.aim(p.tails(), tip));
    }

    /// Takes one tail, counted from 0, off the chosen balloon.
    pub fn remove_tail(&mut self, n: usize) {
        self.place("", |p| p.remove_tail(n));
    }

    pub fn size(&mut self, n: u64) {
        let tag = format!("size {} {:?}", self.panel, self.line);
        self.place(&tag, |p| p.size = n.clamp(60, 160));
    }

    pub fn zoom(&mut self, by: i64) {
        let Some(i) = self.script.panel_index(&self.panel) else { return };
        if self.script.panels[i].image.is_empty() {
            return;
        }
        let tag = format!("zoom {}", self.panel);
        self.change_script(&tag, |s| s.panels[i].zoom = (s.panels[i].zoom as i64 + by).clamp(100, 400) as u64);
    }

    /// The box of panel `i` on its page, in page units.
    pub fn box_of(&self, i: usize) -> Option<Cell> {
        let page = &self.script.pages[self.script.page_index(&self.script.panels[i].page)?];
        let on = self.script.panels_of(&page.id);
        let k = on.iter().position(|x| *x == i)?;
        page_boxes(page, on.len()).get(k).copied()
    }

    /// The lettering of panel `i`, as drawn.
    pub fn letters_of(&self, i: usize) -> Vec<Letter> {
        let (Some(r), Some(f)) = (self.box_of(i), &self.fonts) else { return vec![] };
        letters(&self.script.panels[i].lines, r, &self.script.designs, &|t, a| f.width(t, a))
    }

    /// The mouse on the page in Boards, in page units.
    pub fn pointer(&mut self, x: f64, y: f64, twice: bool, phase: Phase) {
        match phase {
            Phase::Up => self.drag = Drag::None,
            Phase::Down => self.press(x, y, twice),
            Phase::Move => self.pull(x, y),
        }
    }

    /// A tail dot of the chosen balloon first, then any lettering, then the panel under the mouse.
    fn press(&mut self, x: f64, y: f64, twice: bool) {
        self.leave();
        self.drag = Drag::None;
        self.drag_id += 1;
        if let (Some(k), Some(i)) = (self.line, self.script.panel_index(&self.panel)) {
            let tips = self.letters_of(i).into_iter().find(|l| l.line == k).map(|l| l.tips).unwrap_or_default();
            let near = tips.iter().map(|t| (t.0 - x).hypot(t.1 - y)).enumerate().min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((n, _)) = near.filter(|(_, far)| *far < 34.0) {
                self.drag = Drag::Tip { k, n };
                return;
            }
        }
        let on = self.script.panels_of(&self.page);
        let pencil = self.on.contains(&Switch::Pencil);
        let hit =
            if pencil || self.on.contains(&Switch::Bare) { None } else { on.iter().find_map(|i| self.letters_of(*i).into_iter().rev().find(|l| l.holds(x, y)).map(|l| (*i, l))) };
        if let Some((i, l)) = hit {
            (self.panel, self.line) = (self.script.panels[i].id.clone(), Some(l.line));
            if twice {
                self.edit(Spot { name: "line.text", id: self.panel.clone(), n: l.line });
            } else {
                self.drag = Drag::Line { k: l.line, dx: l.x - x, dy: l.y - y };
            }
            return;
        }
        self.line = None;
        let Some((i, r)) = on.into_iter().rev().find_map(|i| self.box_of(i).filter(|r| r.holds(x, y)).map(|r| (i, r))) else {
            self.panel.clear();
            return;
        };
        self.panel = self.script.panels[i].id.clone();
        if pencil {
            self.drag = Drag::Pencil;
            let tag = format!("drag {}", self.drag_id);
            self.change_script(&tag, |s| s.panels[i].sketch.push(Stroke { points: point_in(r, x, y).into() }));
        } else if !self.script.panels[i].image.is_empty() {
            self.drag = Drag::Pan { x, y };
        }
    }

    fn pull(&mut self, x: f64, y: f64) {
        let Some(i) = self.script.panel_index(&self.panel) else { return };
        let Some(r) = self.box_of(i) else { return };
        let tag = format!("drag {}", self.drag_id);
        let part = |v: f64, from: f64, len: f64, edge: f64| ((v - from) / len * 1000.0).clamp(-edge, 1000.0 + edge) as i64;
        match self.drag {
            Drag::None => {}
            Drag::Line { dx, dy, .. } => self.place(&tag, |p| (p.x, p.y) = (part(x + dx, r.x, r.w, 200.0), part(y + dy, r.y, r.h, 200.0))),
            Drag::Tip { n, .. } => self.place(&tag, |p| p.aim(n, point_at(r, x, y))),
            Drag::Pan { x: fx, y: fy } => {
                // One panel width of travel pans from one edge of the picture to the other.
                let (dx, dy) = (((x - fx) / r.w * 2000.0) as i64, ((y - fy) / r.h * 2000.0) as i64);
                self.change_script(&tag, |s| {
                    let q = &mut s.panels[i];
                    (q.pan_x, q.pan_y) = ((q.pan_x + dx).clamp(-1000, 1000), (q.pan_y + dy).clamp(-1000, 1000));
                });
                // Travel too small to count yet stays for the next move.
                self.drag = Drag::Pan { x: if dx == 0 { fx } else { x }, y: if dy == 0 { fy } else { y } };
            }
            Drag::Pencil => {
                let pt = point_in(r, x, y);
                let Some(last) = self.script.panels[i].sketch.last() else { return };
                // Tiny moves add nothing but size.
                if let [.., ax, ay] = last.points[..]
                    && ax.abs_diff(pt[0]).pow(2) + ay.abs_diff(pt[1]).pow(2) < 36
                {
                    return;
                }
                self.change_script(&tag, |s| {
                    if let Some(t) = s.panels[i].sketch.last_mut() {
                        t.points.extend(pt);
                    }
                });
            }
        }
    }

    // ---- designs ----

    /// The chosen line, when it is one that can have a design.
    pub fn chosen_line(&self) -> Option<(usize, usize)> {
        let i = self.script.panel_index(&self.panel)?;
        let l = self.script.panels[i].lines.get(self.line?)?;
        (l.is_sound() || l.is_speech()).then_some((i, self.line?))
    }

    pub fn shelf_design(&self, id: &str) -> Option<&Design> {
        self.shelf.designs.iter().find(|d| d.id == id)
    }

    /// A design of the open script or of the studio.
    pub fn any_design(&self, id: &str) -> Option<&Design> {
        self.script.design(id).or_else(|| self.shelf_design(id))
    }

    /// Changes the list that holds the chosen design: the script's or the studio's.
    fn change_designs(&mut self, studio: bool, tag: &str, f: impl FnOnce(&mut Vec<Design>)) {
        if !studio {
            return self.change_script(tag, |s| f(&mut s.designs));
        }
        let before = self.text_of(Kind::Shelf);
        f(&mut self.shelf.designs);
        self.mark(Kind::Shelf, before, tag);
    }

    pub fn use_design(&mut self, id: &str) {
        let Some((i, k)) = self.chosen_line() else { return };
        let studio = if self.script.design(id).is_none() { self.shelf_design(id).cloned() } else { None };
        let mut ids = self.ids();
        self.change_script("", |s| {
            s.panels[i].lines[k].design = studio.map_or(id.into(), |d| s.keep_design(&mut ids, d));
        });
    }

    /// Changes one field of the chosen design. Dragging a slider is one undo step.
    pub fn set_design(&mut self, name: &str, v: &str) {
        let id = self.design.clone();
        let mut done = Ok(());
        let studio = self.script.design(&id).is_none();
        self.change_designs(studio, &format!("design {id} {name}"), |all| {
            if let Some(d) = all.iter_mut().find(|d| d.id == id) {
                done = d.set(name, v);
            }
        });
        if let Err(e) = done {
            self.warn(e.0);
        }
    }

    pub fn design_do(&mut self, what: &str) {
        self.leave();
        let id = self.ids().next("d");
        let old = self.any_design(&self.design).cloned();
        // A new design belongs to the studio, unless it is made for a line of the script.
        let studio = if matches!(what, "sound" | "balloon") { self.screen == Screen::Designs } else { self.script.design(&self.design).is_none() };
        let new = match what {
            "keep" => {
                let mut ids = self.ids();
                self.change_designs(true, "", |all| old.into_iter().for_each(|d| drop(keep_design(all, &mut ids, d))));
                return self.say("Saved to the studio. Every script can use it.");
            }
            "delete" => {
                let gone = old.map(|d| d.id).unwrap_or_default();
                if studio {
                    self.change_designs(true, "", |all| all.retain(|d| d.id != gone));
                } else {
                    self.change_script("", |s| s.drop_design(&gone));
                }
                self.settle();
                return self.say("Design deleted. Ctrl+Z brings it back.");
            }
            "copy" => old.map(|d| Design { name: format!("{} copy", d.name), id: id.clone(), ..d }),
            kind => Some(Design::new(&id, kind, if kind == "sound" { "New sound" } else { "New balloon" })),
        };
        let Some(new) = new else { return };
        self.change_designs(studio, "", |all| all.push(new));
        self.design = id.clone();
        self.edit(spot(if studio { "shelf.name" } else { "design.name" }, &id));
    }

    // ---- notes and characters ----

    pub fn remark_do(&mut self, id: &str, what: &str) {
        let Some(i) = self.script.remarks.iter().position(|r| r.id == id) else { return };
        if what == "delete" {
            self.leave();
        }
        self.change_script("", |s| {
            if what == "delete" {
                s.remarks.remove(i);
            } else {
                s.remarks[i].done = !s.remarks[i].done;
            }
        });
    }

    pub fn part_do(&mut self, id: &str, what: &str) {
        let before = self.text_of(Kind::Sheet);
        if what == "add" {
            let n = self.ids().next("n");
            self.sheet.sections.push(Note { id: n.clone(), title: "New section".into(), text: String::new() });
            self.mark(Kind::Sheet, before, "");
            return self.edit(spot("part.title", &n));
        }
        let Some(i) = self.sheet.sections.iter().position(|x| x.id == id) else { return };
        match what {
            "delete" => {
                self.leave();
                self.sheet.sections.remove(i);
            }
            "up" if i > 0 => self.sheet.sections.swap(i, i - 1),
            _ => {}
        }
        self.mark(Kind::Sheet, before, "");
    }

    pub fn photo_do(&mut self, k: usize, what: &str) {
        if k >= self.sheet.photos.len() {
            return;
        }
        let before = self.text_of(Kind::Sheet);
        self.leave();
        let p = self.sheet.photos.remove(k);
        if what == "first" {
            self.sheet.photos.insert(0, p);
        }
        self.mark(Kind::Sheet, before, "");
    }

    /// True where the beats would be, while there is no story yet.
    pub fn blank(&self) -> bool {
        self.root.is_empty() || self.story_file.key.is_empty() && self.screen == Screen::Beats
    }
}

fn point_in(r: Cell, x: f64, y: f64) -> [u64; 2] {
    [((x - r.x) / r.w * 1000.0).clamp(0.0, 1000.0) as u64, ((y - r.y) / r.h * 1000.0).clamp(0.0, 1000.0) as u64]
}

/// A tail tip for a point on the page. It may lie a little outside its panel.
fn point_at(r: Cell, x: f64, y: f64) -> [i64; 2] {
    [((x - r.x) / r.w * 1000.0).clamp(-300.0, 1300.0) as i64, ((y - r.y) / r.h * 1000.0).clamp(-300.0, 1300.0) as i64]
}

/// How long ago a saved time was. Times are kept in UTC, so this avoids showing the wrong hour.
pub fn ago(t: &str, now: i64) -> String {
    let Some(then) = crate::store::time_secs(t) else { return t.into() };
    match (now - then).max(0) {
        ..120 => "just now".into(),
        s @ ..5400 => format!("{} minutes ago", s / 60),
        s @ ..129600 => format!("{} hours ago", (s + 1800) / 3600),
        s => format!("{} days ago", (s + 43200) / 86400),
    }
}
