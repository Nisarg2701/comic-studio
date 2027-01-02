//! All the work that needs the disk or a dialog. It runs between frames, so drawing never waits on a half
//! finished change.

use super::state::*;
use crate::cli::*;
use crate::core::*;
use crate::store::*;
use eframe::egui;

/// Seconds between two backups of one document while someone is typing in the window.
const BACKUP_EVERY: i64 = 600;
const KINDS: [Kind; 4] = [Kind::Story, Kind::Script, Kind::Sheet, Kind::Shelf];

fn pick(title: &str, kinds: &[&str]) -> Option<String> {
    let got = rfd::FileDialog::new().set_title(title).add_filter("Files", kinds).pick_file()?;
    Some(got.to_string_lossy().replace('\\', "/"))
}

fn opened(key: &str, text: String, stamp: i64) -> Open {
    Open { key: key.into(), base: text, stamp, ..Open::default() }
}

/// What is in the backups of a story, newest first. An agent makes many copies in a row, so unless `every` is asked
/// for, copies less than ten minutes apart are shown as the first of them: how it was before that stretch of work.
fn kept(root: &str, key: &str, now: &Story, names: Vec<String>, every: bool) -> Vec<Kept> {
    let mut runs: Vec<(String, usize)> = vec![];
    let mut last = i64::MIN;
    for name in names {
        let at = time_secs(&name).unwrap_or(last);
        match runs.last_mut().filter(|_| !every && at.saturating_sub(last) < BACKUP_EVERY) {
            Some(run) => run.1 += 1,
            None => runs.push((name, 0)),
        }
        last = at;
    }
    let same = |a: &Beat, b: &Beat| a.action == b.action && show_lines(&a.lines) == show_lines(&b.lines);
    let look = |(name, more): (String, usize)| {
        let old: Story = decode(&read_backup(root, key, &name).ok()?).ok()?;
        let is_in = |s: &Story, b: &Beat| s.beats.iter().any(|x| x.id == b.id && same(x, b));
        let gone = now.beats.iter().filter(|b| !old.beats.iter().any(|x| x.id == b.id)).count();
        let differ = old.beats.iter().filter(|b| !is_in(now, b)).count() + gone;
        let words = old.beats.iter().map(|b| count_words(&b.action) + lines_words(&b.lines)).sum();
        Some(Kept { name, beats: old.beats.len(), words, differ, more })
    };
    runs.into_iter().rev().take(if every { usize::MAX } else { 12 }).filter_map(look).collect()
}

impl State {
    /// Opens a data folder: the first story, its first script, and everyone in it.
    pub fn open_root(&mut self, dir: &str) {
        let root = clean_dir(dir);
        if !exists(&root) {
            return self.warn(format!("{root} is not there. Choose a folder in Settings."));
        }
        self.root = root;
        self.shelf = load_shelf(&self.root).unwrap_or_else(|e| {
            self.warn(e.0);
            Shelf::default()
        });
        self.shelf_file = opened(SHELF, encode(&self.shelf), stamp(&self.root, SHELF));
        self.lists();
        if let Some(first) = self.stories.first() {
            self.load(&first.key.clone());
        }
        self.screen = Screen::Beats;
    }

    /// Reads the names of stories, scripts and characters again.
    fn lists(&mut self) {
        let s = self;
        let name = |key: &str, open: &str, now: &str, saved: Res<String>| Item { key: key.into(), name: if key == open { now.into() } else { saved.unwrap_or(key.into()) } };
        s.stories = story_ids(&s.root).iter().map(|id| name(id, &s.story_file.key, &s.story.name, load_story(&s.root, id).map(|x| x.name))).collect();
        s.scripts = vec![];
        if !s.story_file.key.is_empty() {
            let keys = script_ids(&s.root, &s.story_file.key).into_iter().map(|id| format!("{}/{id}", s.story_file.key));
            s.scripts = keys.map(|k| name(&k, &s.script_file.key, &s.script.name, load_script(&s.root, &k).map(|x| x.name))).collect();
        }
        let sum = character_ids(&s.root).iter().fold(1, |n: i64, id| n.wrapping_mul(31).wrapping_add(stamp(&s.root, &format!("@{id}")) + id.len() as i64));
        if sum != s.cast_stamp {
            s.cast_stamp = sum;
            s.cast = load_characters(&s.root);
            s.rev += 1;
        }
    }

    pub fn load(&mut self, key: &str) {
        self.save_all();
        if let Err(e) = self.load_any(key) {
            if stamp(&self.root, key) == 0 {
                self.forget(key);
            }
            self.warn(e.0);
        }
        self.settle();
        self.rev += 1;
    }

    fn load_any(&mut self, key: &str) -> Res<()> {
        let s = self;
        if key == SHELF {
            s.screen = Screen::Designs;
            return Ok(());
        }
        if key.starts_with('@') {
            let c = load_character(&s.root, key)?;
            s.sheet_file = opened(key, encode(&c), stamp(&s.root, key));
            s.sheet = c;
            s.screen = Screen::Cast;
            return Ok(());
        }
        let story = key.split('/').next().unwrap_or(key);
        if story != s.story_file.key {
            let seen = last_deletion(&s.root, story);
            let x = load_story(&s.root, story)?;
            s.story_file = Open { seen, ..opened(story, encode(&x), stamp(&s.root, story)) };
            s.story = x;
            s.section.clear();
            s.beat.clear();
            s.script = Script::default();
            s.script_file = Open::default();
            s.compared = 0;
            s.diff.clear();
            s.read_backups();
        }
        let script = if key.contains('/') {
            key.to_string()
        } else if let (true, Some(first)) = (s.script_file.key.is_empty(), script_ids(&s.root, story).first()) {
            format!("{story}/{first}")
        } else {
            s.script_file.key.clone()
        };
        if script != s.script_file.key {
            let seen = last_deletion(&s.root, &script);
            let x = load_script(&s.root, &script)?;
            s.script_file = Open { seen, ..opened(&script, encode(&x), stamp(&s.root, &script)) };
            s.script = x;
            s.page.clear();
            s.panel.clear();
            s.line = None;
            s.compared = 0;
            s.diff.clear();
            s.from = 0;
        }
        s.read_versions();
        s.lists();
        if !key.contains('/') {
            s.screen = Screen::Beats;
        } else if s.screen != Screen::Boards {
            s.screen = Screen::Script;
        }
        Ok(())
    }

    fn read_versions(&mut self) {
        let key = &self.script_file.key;
        self.versions = version_numbers(&self.root, key).into_iter().filter_map(|n| load_version(&self.root, key, n).ok().map(|x| (n, x.name, x.created))).collect();
    }

    /// Reads what Settings can bring back.
    fn read_backups(&mut self) {
        let (root, story) = (&self.root, &self.story_file.key);
        self.deleted = deleted_stories(root);
        let mut names = backups(root, story);
        // A whole deleted story is not an earlier state of this one.
        names.retain(|b| !self.deleted.iter().any(|d| d.doc == *story && d.backup == *b));
        self.copies_all = names.len();
        self.copies.clear();
        // Reading them all takes a moment, so only where they are shown.
        if self.screen == Screen::Settings {
            self.copies = kept(root, story, &self.story, names, self.on.contains(&Switch::Copies));
        }
        self.deleted.extend(deleted_scripts(root, story));
    }

    /// True when the open story or script was deleted by someone else.
    fn vanished(&self, k: Kind) -> bool {
        let gone = |f: &Open| !f.key.is_empty() && deletion_since(&self.root, &f.key, &f.seen).is_some();
        let f = &self.script_file;
        match k {
            Kind::Story => gone(&self.story_file),
            // Without its story, either the story was deleted or the whole folder is out of reach.
            Kind::Script if f.key.is_empty() || stamp(&self.root, &self.story_file.key) == 0 => false,
            Kind::Script => stamp(&self.root, &f.key) == 0 || gone(f),
            _ => false,
        }
    }

    /// Closes the open story or script, which someone else deleted, and says so.
    fn close_gone(&mut self, k: Kind, mut words: bool) {
        let name = if k == Kind::Story { self.story.name.clone() } else { self.script.name.clone() };
        if k == Kind::Story {
            // The script went with its story. Its words go to the backup too, before anything is closed.
            let f = self.script_file.clone();
            if f.dirty {
                if let Err(e) = save_open(&self.root, &f.key, &f.base, &self.text_of(Kind::Script), BACKUP_EVERY, Some(&f.seen)) {
                    return self.warn(format!("Not saved yet: {}", e.0));
                }
                words = true;
            }
            self.close_story();
            self.read_backups();
        } else {
            self.close_script();
        }
        let kept = if words { ". What you typed is in its backup" } else { "" };
        self.warn(format!("{name} was deleted outside this window{kept}"));
        if self.ask.is_none() {
            self.ask = Some(Ask::Gone(k, name, words));
        }
    }

    /// Writes one document if it has changes, joined with whatever is on disk now. A deleted story or script is closed.
    fn save_one(&mut self, k: Kind) {
        let f = self.file(k).clone();
        if f.key.is_empty() || !f.dirty && !self.vanished(k) {
            return;
        }
        let mine = self.text_of(k);
        let seen = matches!(k, Kind::Story | Kind::Script).then_some(f.seen.as_str());
        match save_open(&self.root, &f.key, &f.base, &mine, BACKUP_EVERY, seen) {
            Ok(None) => self.close_gone(k, f.dirty),
            Ok(Some(x)) => {
                if x.text != mine {
                    self.put_doc(k, &x.text);
                }
                *self.file(k) = Open { seen: f.seen, ..opened(&f.key, x.text, stamp(&self.root, &f.key)) };
                if !x.clashes.is_empty() {
                    self.warn("Someone else changed the same place. Your words are kept; theirs are in the conflicts folder.");
                } else if !self.bad || self.note.starts_with("Not saved") {
                    self.say("Saved");
                }
            }
            Err(e) => self.warn(format!("Not saved yet: {}", e.0)),
        }
    }

    /// Saves everything open. False when something could not be written, or the story or script turned out to be deleted.
    pub fn save_all(&mut self) -> bool {
        let open = (self.story_file.key.clone(), self.script_file.key.clone());
        KINDS.into_iter().for_each(|k| self.save_one(k));
        (&self.story_file.key, &self.script_file.key) == (&open.0, &open.1) && !KINDS.iter().any(|k| self.file(*k).dirty)
    }

    /// Saves what has rested for a moment, and takes in what someone else has written.
    pub fn sync(&mut self) {
        self.tick += 1;
        if let Some(work) = self.printing.take_if(|w| w.is_finished()) {
            match work.join() {
                Ok(Ok(wrote)) => self.say(format!("Exported to {wrote}")),
                Ok(Err(e)) => self.warn(e.0),
                Err(_) => self.warn("The page for print failed"),
            }
        }
        if self.root.is_empty() {
            return;
        }
        for k in KINDS {
            let f = self.file(k).clone();
            if f.key.is_empty() {
                continue;
            }
            if self.vanished(k) {
                self.save_one(k);
                continue;
            }
            if f.dirty {
                if self.tick - self.changed_at >= 1 {
                    self.save_one(k);
                }
                continue;
            }
            let now = stamp(&self.root, &f.key);
            if now == f.stamp || now == 0 {
                continue;
            }
            // A half finished or broken file is left for the next look.
            if read_doc(&self.root, &f.key).is_ok_and(|t| self.put_doc(k, &t)) {
                *self.file(k) = Open { seen: f.seen, ..opened(&f.key, self.text_of(k), now) };
                self.say("Updated from outside");
            }
        }
        if self.tick.is_multiple_of(3) {
            self.lists();
            if version_numbers(&self.root, &self.script_file.key).len() != self.versions.len() {
                self.read_versions();
                self.rev += 1;
            }
        }
    }

    /// Runs the same command an agent would, and keeps what it prints.
    pub fn read_agent(&mut self) {
        self.save_all();
        self.agent_rev = self.rev;
        let page = (self.script.page_index(&self.page).unwrap_or(0) + 1).to_string();
        let (story, script) = (self.story_file.key.as_str(), self.script_file.key.as_str());
        let words = self.value(&spot("find", "")).trim().to_string();
        let from = self.compared.to_string();
        let (name, args): (&str, Vec<(&str, &str)>) = match self.screen {
            Screen::Beats if story.is_empty() => ("info", vec![]),
            Screen::Beats => ("show", vec![("doc", story), ("at", &self.section)]),
            Screen::Script | Screen::Boards => ("show", vec![("doc", script), ("at", &page)]),
            Screen::Designs if self.script.design(&self.design).is_some() => ("show", vec![("doc", script), ("at", "designs")]),
            Screen::Designs => ("show", vec![("doc", SHELF)]),
            Screen::Read | Screen::Remarks => ("show", vec![("doc", script)]),
            Screen::Compare if self.compared > 0 => ("script-compare", vec![("script", script), ("from", &from)]),
            Screen::Compare => ("script-versions", vec![("script", script)]),
            Screen::Cast if !self.sheet_file.key.is_empty() => ("show", vec![("doc", &self.sheet_file.key)]),
            Screen::Find if !words.is_empty() => ("search", vec![("text", &words)]),
            Screen::Cast | Screen::Find => ("info", vec![]),
            Screen::Settings => ("validate", vec![]),
        };
        let said = |v: &str| if v.contains([' ', '"']) { format!("\"{}\"", v.replace('"', "\\\"")) } else { v.into() };
        let line = args.iter().fold(format!("comic {name}"), |l, (k, v)| format!("{l} --{k} {}", said(v)));
        let out = run(&self.root, name, &Args::of(&args)).unwrap_or_else(|e| failure(&e.0));
        let text = match out["text"].as_str() {
            Some(t) if !t.is_empty() => t.to_string(),
            _ => serde_json::to_string_pretty(&out).unwrap_or_default(),
        };
        (self.agent_command, self.agent_text) = (line, text);
    }

    pub fn do_job(&mut self, job: Job, ctx: &egui::Context) {
        if let Err(e) = self.try_job(job, ctx) {
            self.warn(e.0);
        }
    }

    fn try_job(&mut self, job: Job, ctx: &egui::Context) -> Res<()> {
        let s = self;
        match job {
            Job::Save => {
                if s.save_all() {
                    s.say("Saved");
                }
            }
            Job::Undo => s.step(true),
            Job::Redo => s.step(false),
            Job::CopyCommand => {
                ctx.copy_text(format!("\"{}/comic.exe\" --data \"{}\" info", app_dir(), s.root));
                s.say("Copied");
            }
            Job::CopyMcp => {
                let mcp = serde_json::json!({"mcpServers": {"comic-studio": {"command": format!("{}/comic.exe", app_dir()), "args": ["--data", s.root, "mcp"]}}});
                ctx.copy_text(serde_json::to_string_pretty(&mcp).unwrap_or_default() + "\n");
                s.say("Copied");
            }
            Job::Load(key) => s.load(&key),
            Job::Jump(doc, id) => {
                s.load(&doc);
                s.show(&id);
            }
            Job::Picture => {
                let Some(i) = s.script.panel_index(&s.panel) else { return Ok(()) };
                let Some(path) = pick("Choose a picture for this panel", &["png", "jpg", "jpeg"]) else { return Ok(()) };
                let name = add_media(&s.root, &path)?;
                let mut dropped = false;
                s.change_script("", |x| {
                    dropped = x.panels[i].set_image(name);
                    x.panels[i].refit();
                });
                if dropped {
                    s.say("Picture changed, so its cut-out was removed. Ctrl+Z brings both back.");
                }
            }
            Job::Cutout => {
                let Some(i) = s.script.panel_index(&s.panel) else { return Ok(()) };
                let Some(path) = pick("Choose the cut-out figure for this picture", &["png"]) else { return Ok(()) };
                let name = add_cutout(&s.root, &s.script.panels[i].image, &path)?;
                s.change_script("", |x| x.panels[i].cutout = name);
                s.say("Cut-out added. Choose a sound and press Behind figure.");
            }
            Job::Clean => {
                let Some(i) = s.script.panel_index(&s.panel) else { return Ok(()) };
                let (name, found) = clean_media(&s.root, &s.script.panels[i].image, &Repair::default())?;
                if found.is_empty() {
                    s.say("No sparkles found in the lower right corner");
                    return Ok(());
                }
                let mut dropped = false;
                s.change_script("", |x| dropped = x.panels[i].set_image(name));
                s.say(if dropped {
                    "Sparkles removed, and the cut-out with the old picture. Ctrl+Z brings both back."
                } else {
                    "Sparkles removed. Ctrl+Z brings the picture back."
                });
            }
            Job::Scene(what) => {
                let Some(fonts) = s.fonts.clone() else { return Ok(()) };
                let panels = match (what, s.script.panel_index(&s.panel)) {
                    (Fit::Page, _) => s.script.panels_of(&s.page),
                    (_, Some(i)) => vec![i],
                    _ => return Ok(()),
                };
                let only = if what == Fit::Line { s.line } else { None };
                let (root, mut ids, mut n) = (s.root.clone(), s.ids(), 0);
                s.change_script("", |x| n = fit_scene(&root, x, &panels, only, &fonts, &mut ids));
                s.settle();
                s.say(match (n, what) {
                    (0, Fit::Line) => "Calm speech looks best as it is. Make a design by hand to change it.".into(),
                    (0, _) => "Nothing left to design here".into(),
                    _ => format!("Designed {n} for this scene. Ctrl+Z takes it back."),
                });
            }
            Job::Photo => {
                if s.sheet_file.key.is_empty() {
                    return Ok(());
                }
                let Some(path) = pick("Choose a reference photo", &["png", "jpg", "jpeg"]) else { return Ok(()) };
                let file = add_media(&s.root, &path)?;
                let before = s.text_of(Kind::Sheet);
                s.sheet.photos.push(Photo { file, caption: String::new() });
                s.mark(Kind::Sheet, before, "");
            }
            Job::ChooseFile => {
                let Some(path) = pick("Load a file", &["md", "txt"]) else { return Ok(()) };
                if s.value(&spot("new", "")).is_empty() {
                    let name = path.rsplit('/').next().unwrap_or("");
                    s.local.insert("new", name.split('.').next().unwrap_or("").replace('_', " "));
                }
                s.local.insert("file", path);
                s.edit(spot("new", ""));
            }
            Job::ChooseData => {
                let Some(dir) = rfd::FileDialog::new().set_title("Choose the folder for your stories").pick_folder() else { return Ok(()) };
                if !s.save_all() {
                    return Ok(());
                }
                *s = State { fonts: s.fonts.clone(), printing: s.printing.take(), seed: s.seed, rev: s.rev + 1, tick: s.tick, ..State::default() };
                s.open_root(&dir.to_string_lossy());
                save_settings(&Settings { data: s.root.clone(), ..load_settings() })?;
            }
            Job::Create => s.create_new()?,
            Job::NewVersion => {
                s.save_all();
                if s.script_file.key.is_empty() {
                    return Ok(());
                }
                let n = freeze(&s.root, &s.script_file.key, s.value(&spot("version", "")).trim())?;
                s.local.remove("version");
                s.leave();
                s.say(format!("Saved as version {n}"));
                s.read_versions();
                s.rev += 1;
            }
            Job::Compare(n) => {
                s.save_all();
                if s.script_file.key.is_empty() {
                    return Ok(());
                }
                let old = load_version(&s.root, &s.script_file.key, n)?;
                s.diff = diff_lines(&script_text(&s.root, &old.script)?, &script_text(&s.root, &s.script)?);
                s.compared = n;
                s.rev += 1;
            }
            Job::Restore(n) => {
                s.save_all();
                if s.script_file.key.is_empty() {
                    return Ok(());
                }
                let kept = restore_version(&s.root, &s.script_file.key, n)?;
                s.reload(Kind::Script);
                s.compared = 0;
                s.diff.clear();
                s.read_versions();
                s.say(if kept == 0 { "The draft is already the same".into() } else { format!("Back to version {n}. The draft before is version {kept}.") });
            }
            Job::Backups => s.read_backups(),
            Job::RestoreBackup(b) => {
                s.ask = None;
                s.save_all();
                if s.story_file.key.is_empty() {
                    return Ok(());
                }
                restore_backup(&s.root, &s.story_file.key, &b)?;
                s.reload(Kind::Story);
                s.read_backups();
                s.say(format!("The storyboard is back to how it was {}", ago(&b, now())));
            }
            Job::DeleteStory => {
                s.ask = None;
                // Words that could not be saved would not be in the backup either.
                if !s.save_all() || s.story_file.key.is_empty() {
                    return Ok(());
                }
                delete_story(&s.root, &s.story_file.key)?;
                let name = s.story.name.clone();
                s.close_story();
                s.read_backups();
                s.say(format!("{name} is deleted. Settings can bring it back."));
            }
            Job::DeleteScript => {
                s.ask = None;
                // Words that could not be saved would not be in the backup either.
                if !s.save_all() || s.script_file.key.is_empty() {
                    return Ok(());
                }
                delete_script(&s.root, &s.script_file.key)?;
                let name = s.script.name.clone();
                s.close_script();
                s.read_backups();
                s.say(format!("{name} is deleted. Settings can bring it back."));
            }
            Job::BringBack(d) => {
                s.ask = None;
                if !s.save_all() {
                    return Ok(());
                }
                restore_backup(&s.root, &d.doc, &d.backup)?;
                if s.script_file.key == d.doc {
                    s.close_script();
                }
                if s.story_file.key == d.doc {
                    s.close_story();
                }
                s.read_backups();
                s.say(format!("{} is back", d.name));
                s.load(&d.doc);
            }
            Job::Search => {
                s.save_all();
                let q = s.value(&spot("find", "")).trim().to_string();
                s.hits = if q.is_empty() { vec![] } else { search(&s.root, &q, "") };
                s.say(format!("{} found", s.hits.len()));
                s.rev += 1;
            }
            Job::Check => {
                s.save_all();
                s.issues = issues(&s.root, "");
                s.read_backups();
            }
            Job::Reveal => {
                let folder = s.root.replace('/', "\\");
                std::process::Command::new("explorer.exe").arg(&folder).spawn().map_err(io_why(&folder))?;
            }
            Job::Export(format) => s.export_as(format)?,
        }
        Ok(())
    }

    /// Reads a document again now, whatever its time says.
    fn reload(&mut self, k: Kind) {
        self.file(k).stamp = 0;
        self.sync();
    }

    fn create_new(&mut self) -> Res<()> {
        let s = self;
        let name = s.value(&spot("new", "")).trim().to_string();
        let Some(Ask::New(what)) = s.ask else { return Ok(()) };
        if name.is_empty() {
            return refuse("Give it a name first");
        }
        let file = s.value(&spot("file", ""));
        s.save_all();
        if what == New::Script && s.story_file.key.is_empty() {
            return Ok(());
        }
        let mut ids = s.ids();
        let key = match what {
            New::Story => new_story(&s.root, &name, &file)?,
            New::Sheet => new_character(&s.root, &name, &file)?,
            New::Script => new_script(&s.root, &s.story_file.key, &name, 5, "", &mut ids)?,
        };
        s.ask = None;
        s.leave();
        s.screen = Screen::Beats;
        s.lists();
        s.load(&key);
        Ok(())
    }

    fn export_as(&mut self, format: &str) -> Res<()> {
        self.save_all();
        self.ask = None;
        let doc = match self.screen {
            Screen::Beats => &self.story_file.key,
            Screen::Cast => &self.sheet_file.key,
            _ => &self.script_file.key,
        }
        .clone();
        if doc.is_empty() {
            return Ok(());
        }
        let kind = if format == "all png" { "png" } else { format };
        let end = match kind {
            "pages" => "pdf",
            "print" => "jpg",
            _ => kind,
        };
        let page = if matches!(format, "png" | "print") { (self.script.page_index(&self.page).unwrap_or(0) + 1).to_string() } else { String::new() };
        let of = if page.is_empty() { String::new() } else { format!(" page {page}") };
        let name = format!("{}{of}.{end}", doc.replace('@', "").replace('/', " "));
        let Some(to) = rfd::FileDialog::new().set_title("Export").set_file_name(name).add_filter(end, &[end]).save_file() else { return Ok(()) };
        if kind == "print" {
            if self.printing.is_some() {
                return refuse("Another page is still being made for print");
            }
            let (root, to) = (self.root.clone(), to.to_string_lossy().into_owned());
            self.printing = Some(std::thread::spawn(move || export_doc(&root, &doc, "print", &to, None, &page, &load_settings().graphics_gate)));
            self.say("Sharpening the page for print. You can go on working.");
            return Ok(());
        }
        let wrote = export_doc(&self.root, &doc, kind, &to.to_string_lossy(), None, &page, &[])?;
        self.say(format!("Exported to {wrote}"));
        Ok(())
    }
}

/// A reference photo at the size the sheet shows it. The small copy is kept in the data folder's cache.
pub fn photo_small(root: &str, name: &str) -> Option<image::RgbaImage> {
    let small = format!("{root}/cache/{name}.jpg");
    if valid_media(name)
        && let Some(p) = read_file(&small, MAX_MEDIA).ok().and_then(|b| open_picture(&b, 700).ok())
    {
        return Some(p);
    }
    let p = load_picture(root, name, 700).ok()?;
    let _ = std::fs::create_dir_all(format!("{root}/cache"));
    let _ = write_whole(&small, &jpeg(&p, 88));
    Some(p)
}

/// What a drawn page depends on.
pub fn page_sig(s: &Script, i: usize, bare: bool) -> String {
    let panels: Vec<&Panel> = s.panels.iter().filter(|q| q.page == s.pages[i].id).collect();
    let used: Vec<&Design> = s.designs.iter().filter(|d| panels.iter().any(|q| q.lines.iter().any(|l| l.design == d.id))).collect();
    blake3::hash(encode(&(bare, &s.pages[i], panels, used)).as_bytes()).to_string()
}
