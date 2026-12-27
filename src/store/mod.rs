//! The data folder. Plain JSON files are the only source of truth; docs/FORMAT.md describes them.
//! A document is named by a key: `story`, `story/script` or `@character`.

pub mod export;
pub mod page;
#[cfg(test)]
pub(crate) mod tests;

pub use export::*;
pub use page::*;

use crate::core::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const MAX_DOC: u64 = 64 << 20;
pub const MAX_MEDIA: u64 = 64 << 20;
const KEEP_BACKUPS: usize = 200;

pub struct Saved {
    pub text: String,
    pub clashes: Vec<String>,
    pub changed: bool,
}

/// Order of the stories, kept in studio.json.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Studio {
    format: u64,
    stories: Vec<String>,
}

impl Default for Studio {
    fn default() -> Self {
        Studio { format: 1, stories: vec![] }
    }
}

/// An error from the disk, in plain words.
pub fn io_why(path: &str) -> impl Fn(std::io::Error) -> Refused {
    move |e| {
        Refused(match e.kind() {
            ErrorKind::NotFound => format!("there is no such file: {path}"),
            ErrorKind::PermissionDenied => format!("Windows does not allow it: {path}"),
            _ => format!("{e}: {path}"),
        })
    }
}

/// The key of the studio's designs. No story or character can have it.
pub const SHELF: &str = "+designs";

/// The file behind a key. Only ids made of lower case letters, digits and dashes can become part of a path.
pub fn key_path(root: &str, key: &str) -> Res<String> {
    if key == SHELF {
        return Ok(format!("{root}/designs.json"));
    }
    let parts: Vec<&str> = key.strip_prefix('@').unwrap_or(key).split('/').collect();
    match parts[..] {
        _ if !parts.iter().all(|p| valid_id(p)) => {}
        [id] if key.starts_with('@') => return Ok(format!("{root}/characters/{id}.json")),
        [s] => return Ok(format!("{root}/stories/{s}/story.json")),
        [s, c] if !key.starts_with('@') => return Ok(format!("{root}/stories/{s}/scripts/{c}/draft.json")),
        _ => {}
    }
    refuse(format!("not a document id: {key}"))
}

/// Reads a plain file of at most `max` bytes.
pub fn read_file(path: &str, max: u64) -> Res<Vec<u8>> {
    let f = fs::File::open(path).map_err(io_why(path))?;
    if !f.metadata().map_err(io_why(path))?.is_file() {
        return refuse(format!("not a file: {path}"));
    }
    let mut b = vec![];
    f.take(max + 1).read_to_end(&mut b).map_err(io_why(path))?;
    if b.len() as u64 > max { refuse(format!("the file is too big: {path}")) } else { Ok(b) }
}

pub fn read_text(path: &str) -> Res<String> {
    String::from_utf8(read_file(path, MAX_DOC)?).or_else(|_| refuse(format!("not UTF-8 text: {path}")))
}

/// The text of a document, as it is on disk now.
pub fn read_doc(root: &str, key: &str) -> Res<String> {
    read_text(&key_path(root, key)?)
}

pub fn exists(path: &str) -> bool {
    Path::new(path).exists()
}

/// When a document last changed on disk, or 0 when it is missing.
pub fn stamp(root: &str, key: &str) -> i64 {
    let time = |p: String| fs::metadata(p).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok();
    key_path(root, key).ok().and_then(time).map_or(0, |d| d.as_nanos() as i64)
}

/// Writes a file whole or not at all: a new file beside it takes its place only when it is safely on disk.
pub fn write_whole(path: &str, bytes: &[u8]) -> std::io::Result<()> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let temp = format!("{path}.{}-{}.tmp", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
    let write = || {
        let mut f = fs::File::create_new(&temp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&temp, path)
    };
    write().inspect_err(|_| drop(fs::remove_file(&temp)))
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or(".", |p| p.0)
}

/// Another program may have a file open for a moment on Windows, so a refused change is tried again.
fn insist(change: impl Fn() -> std::io::Result<()>) -> std::io::Result<()> {
    for _ in 0..20 {
        if change().is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    change()
}

fn write_doc(path: &str, text: &str) -> Res<()> {
    fs::create_dir_all(parent(path)).map_err(io_why(path))?;
    insist(|| write_whole(path, text.as_bytes())).map_err(io_why(path))
}

fn pretty<T: Serialize>(x: &T) -> String {
    serde_json::to_string_pretty(x).expect("plain data encodes")
}

/// Everyone who writes takes this lock first, so two programs never write at the same time. It ends with the value.
fn hold(root: &str) -> Res<fs::File> {
    fs::create_dir_all(root).map_err(io_why(root))?;
    let f = fs::File::options().create(true).truncate(false).write(true).open(format!("{root}/.lock")).map_err(io_why(root))?;
    f.lock().map_err(io_why(root))?;
    Ok(f)
}

/// Seconds since 1970.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// `2026-02-01 09.30.05`, in UTC: sorts by time and is a valid file name.
pub fn time_name(secs: i64) -> String {
    // Days counted in 400 year rounds, with years starting in March so a leap day comes last.
    let (days, s) = (secs.div_euclid(86400) + 719468, secs.rem_euclid(86400));
    let era = days.div_euclid(146097);
    let doe = days.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + (month <= 2) as i64;
    format!("{year:04}-{month:02}-{:02} {:02}.{:02}.{:02}", doy - (153 * mp + 2) / 5 + 1, s / 3600, s / 60 % 60, s % 60)
}

/// The seconds behind a saved time such as `2026-01-31 14.05.09` or `2026-01-31 14:05`.
pub fn time_secs(t: &str) -> Option<i64> {
    let n: Vec<i64> = t.split([' ', '.', ':', '-']).take(6).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [year, month, day, hour, minute, ..] = n[..] else { return None };
    let y = if month <= 2 { year - 1 } else { year };
    let m = (month + 9) % 12;
    let days = y * 365 + y / 4 - y / 100 + y / 400 + (m * 153 + 2) / 5 + day - 1 - 719468;
    Some(days * 86400 + hour * 3600 + minute * 60 + n.get(5).unwrap_or(&0))
}

// ---- backups ----

fn backup_dir(root: &str, key: &str) -> String {
    if key == SHELF {
        return format!("{root}/backups/designs");
    }
    match key.strip_prefix('@') {
        Some(id) => format!("{root}/backups/character.{id}"),
        None => format!("{root}/backups/story.{}", key.replace('/', ".")),
    }
}

/// The names in a folder, sorted; none when it is not there.
fn names(dir: &str) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
    out.sort();
    out
}

fn json_names(dir: &str) -> Vec<String> {
    let mut out: Vec<String> = names(dir).iter().filter_map(|n| n.strip_suffix(".json").map(Into::into)).collect();
    out.sort();
    out
}

/// The backups of a document, oldest first. Those of `deletions` are among them.
pub fn backups(root: &str, key: &str) -> Vec<String> {
    if key_path(root, key).is_err() {
        return vec![];
    }
    let mut out = json_names(&backup_dir(root, key));
    out.extend(deletions(root, key));
    out.sort();
    out
}

/// The text of a backup.
pub fn read_backup(root: &str, key: &str, name: &str) -> Res<String> {
    read_text(&backup_file(root, key, name))
}

/// What marks the backup of a deleted story or script: its whole folder, as it was.
const DELETED: &str = " deleted";

/// The whole stories or scripts that were deleted under this key, oldest first. They are never thrown away.
fn deletions(root: &str, key: &str) -> Vec<String> {
    names(&backup_dir(root, key)).into_iter().filter(|n| n.contains(DELETED) && !n.ends_with(".json")).collect()
}

/// The newest deletion of a story or script with this key, or nothing.
pub fn last_deletion(root: &str, key: &str) -> String {
    deletions(root, key).pop().unwrap_or_default()
}

/// The first deletion after the one called `seen`: where one that was open then has gone.
pub fn deletion_since(root: &str, key: &str, seen: &str) -> Option<String> {
    deletions(root, key).into_iter().find(|d| d.as_str() > seen)
}

/// The document inside a backup.
fn backup_file(root: &str, key: &str, name: &str) -> String {
    let at = format!("{}/{name}", backup_dir(root, key));
    match name.contains(DELETED) {
        true if key.contains('/') => format!("{at}/draft.json"),
        true => format!("{at}/story.json"),
        false => format!("{at}.json"),
    }
}

/// True for a story or a script, which have a folder of their own.
fn has_folder(key: &str) -> bool {
    !key.starts_with(['@', '+'])
}

/// The file that holds a story or script now that it was deleted after `seen`, or at any time without one.
/// A script may have gone with its whole story.
fn gone_to(root: &str, key: &str, seen: Option<&str>) -> Option<String> {
    if let Some((story, id)) = key.split_once('/')
        && !exists(&key_path(root, story).ok()?)
    {
        let file = format!("{}/{}/scripts/{id}/draft.json", backup_dir(root, story), last_deletion(root, story));
        if exists(&file) {
            return Some(file);
        }
    }
    let name = match seen {
        Some(s) => deletion_since(root, key, s),
        None => Some(last_deletion(root, key)).filter(|d| !d.is_empty()),
    };
    name.map(|n| backup_file(root, key, &n))
}

/// Keeps a copy of `text`. `every` is the least time in seconds between two copies; 0 always keeps one.
fn back_up(root: &str, key: &str, text: &str, every: i64) -> Res<()> {
    let dir = backup_dir(root, key);
    let have = json_names(&dir);
    if every > 0 && have.last().is_some_and(|b| *b > time_name(now() - every)) {
        return Ok(());
    }
    let name = time_name(now());
    let mut at = format!("{dir}/{name}.json");
    let mut n = 1;
    while exists(&at) {
        n += 1;
        at = format!("{dir}/{name} {n}.json");
    }
    write_doc(&at, text)?;
    // The first copy of every day is kept for good; the others go when there are too many.
    let mut spare = (have.len() + 1).saturating_sub(KEEP_BACKUPS);
    let mut day = "";
    for b in &have {
        let d = b.get(..10).unwrap_or(b);
        if spare == 0 {
            break;
        } else if d != day {
            day = d;
        } else {
            // A backup that cannot be removed only takes space.
            let _ = fs::remove_file(format!("{dir}/{b}.json"));
            spare -= 1;
        }
    }
    Ok(())
}

// ---- saving ----

/// Saves `mine`, which was edited from `base`, on top of whatever is on disk now. Edits made by someone else
/// in between are merged in. What could not be merged is kept in `conflicts/` and reported.
pub fn save_text(root: &str, key: &str, base: &str, mine: &str, every: i64) -> Res<Saved> {
    let gone = || Refused(format!("{key} was deleted in the meantime, so it was left that way. The change is kept in its backups"));
    save_open(root, key, base, mine, every, None)?.ok_or_else(gone)
}

/// Like `save_text`, for a document that has been open for a while. A story or script that is no longer there is
/// not made again: the answer is `None`, and what was changed is kept in its backup. `seen` is its last
/// deletion when it was opened, so a new one of the same name is not mistaken for the old one.
pub fn save_open(root: &str, key: &str, base: &str, mine: &str, every: i64, seen: Option<&str>) -> Res<Option<Saved>> {
    let path = key_path(root, key)?;
    let story = key.split('/').next().unwrap_or(key);
    if has_folder(key) && !exists(&key_path(root, story)?) && last_deletion(root, story).is_empty() {
        // Not deleted: the whole folder is out of reach, such as a drive that was taken out.
        return refuse(format!("the story {story} is not in the data folder"));
    }
    let _lock = hold(root)?;
    let Ok(mine_v) = serde_json::from_str::<Value>(mine) else { return refuse("not valid JSON") };
    let there = Path::new(&path).try_exists().map_err(io_why(&path))?;
    if has_folder(key) {
        let to = gone_to(root, key, seen);
        if !there || seen.is_some() && to.is_some() {
            if serde_json::from_str::<Value>(base).ok().as_ref() != Some(&mine_v) {
                let kept = to.is_some_and(|file| join(root, key, &file, base, mine, every).is_ok());
                if !kept {
                    back_up(root, key, &pretty(&mine_v), 0)?;
                }
            }
            return Ok(None);
        }
    }
    if !there {
        write_doc(&path, &pretty(&mine_v))?;
        return Ok(Some(Saved { text: mine.into(), clashes: vec![], changed: true }));
    }
    join(root, key, &path, base, mine, every).map(Some)
}

/// Joins `mine` onto the file at `path`. The caller holds the lock.
fn join(root: &str, key: &str, path: &str, base: &str, mine: &str, every: i64) -> Res<Saved> {
    let Ok(mine_v) = serde_json::from_str::<Value>(mine) else { return refuse("not valid JSON") };
    let disk = read_text(path)?;
    let Ok(disk_v) = serde_json::from_str::<Value>(&disk) else { return refuse(format!("{path} is not valid JSON, so it was left alone")) };
    if mine_v == disk_v {
        return Ok(Saved { text: mine.into(), clashes: vec![], changed: false });
    }
    let m = merge(&serde_json::from_str(base).unwrap_or(Value::Null), &mine_v, &disk_v);
    back_up(root, key, &disk, every)?;
    if !m.clashes.is_empty() {
        let name = key.replace('/', ".").replace('@', "character.");
        write_doc(&format!("{root}/conflicts/{} {name}.txt", time_name(now())), &m.clashes.join("\n"))?;
    }
    write_doc(path, &pretty(&m.value))?;
    Ok(Saved { text: m.value.to_string(), clashes: m.clashes, changed: true })
}

/// Writes a document that must not exist yet.
pub fn create<T: Serialize>(root: &str, key: &str, doc: &T) -> Res<()> {
    let path = key_path(root, key)?;
    let _lock = hold(root)?;
    if exists(&path) {
        return refuse(format!("{key} already exists"));
    }
    // A script made while its story is being deleted would leave a folder with no story in it.
    if let Some((story, _)) = key.split_once('/')
        && !exists(&key_path(root, story)?)
    {
        return no_such(format!("story called {story}"));
    }
    write_doc(&path, &pretty(doc))?;
    if key.starts_with('@') || key.contains('/') { Ok(()) } else { write_order(root, story_ids(root)) }
}

fn write_order(root: &str, stories: Vec<String>) -> Res<()> {
    write_doc(&format!("{root}/studio.json"), &pretty(&Studio { format: 1, stories }))
}

pub fn order_stories(root: &str, ids: Vec<String>) -> Res<()> {
    let _lock = hold(root)?;
    write_order(root, ids)
}

// ---- typed documents ----

fn load<T: DeserializeOwned>(path: &str, name: &str) -> Res<T> {
    decode(&read_text(path)?).map_err(|e| Refused(format!("{name} does not follow the format: {e}")))
}

pub fn load_story(root: &str, id: &str) -> Res<Story> {
    if id.starts_with('@') || id.contains('/') {
        return refuse(format!("not a story id: {id}"));
    }
    load(&key_path(root, id)?, id)
}

/// The studio's designs. There are none before the first is kept.
pub fn load_shelf(root: &str) -> Res<Shelf> {
    let path = key_path(root, SHELF)?;
    if exists(&path) { load(&path, SHELF) } else { Ok(Shelf::default()) }
}

pub fn load_script(root: &str, key: &str) -> Res<Script> {
    if !key.contains('/') {
        return refuse(format!("a script is named story/script, not {key}"));
    }
    load(&key_path(root, key)?, key)
}

/// `id` with or without its `@`.
pub fn load_character(root: &str, id: &str) -> Res<Character> {
    let key = format!("@{}", id.strip_prefix('@').unwrap_or(id));
    load(&key_path(root, &key)?, &key)
}

/// Story ids in the order the author gave them; ones not listed yet come last.
pub fn story_ids(root: &str) -> Vec<String> {
    let have: Vec<String> = names(&format!("{root}/stories")).into_iter().filter(|id| valid_id(id) && exists(&format!("{root}/stories/{id}/story.json"))).collect();
    let listed = read_text(&format!("{root}/studio.json")).ok().and_then(|t| decode::<Studio>(&t).ok()).unwrap_or_default().stories;
    let mut out: Vec<String> = vec![];
    for id in listed.into_iter().filter(|id| have.contains(id)).chain(have.clone()) {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

pub fn script_ids(root: &str, story: &str) -> Vec<String> {
    let dir = format!("{root}/stories/{story}/scripts");
    if !valid_id(story) {
        return vec![];
    }
    names(&dir).into_iter().filter(|id| valid_id(id) && exists(&format!("{dir}/{id}/draft.json"))).collect()
}

pub fn character_ids(root: &str) -> Vec<String> {
    json_names(&format!("{root}/characters")).into_iter().filter(|id| valid_id(id)).collect()
}

pub fn load_characters(root: &str) -> Vec<Character> {
    character_ids(root).iter().filter_map(|id| load_character(root, id).ok()).collect()
}

pub fn scripts_of(root: &str, story: &str) -> Vec<Script> {
    script_ids(root, story).iter().filter_map(|id| load_script(root, &format!("{story}/{id}")).ok()).collect()
}

/// Every document key.
pub fn all_docs(root: &str) -> Vec<String> {
    let mut out = vec![];
    for id in story_ids(root) {
        let scripts = script_ids(root, &id);
        out.push(id.clone());
        out.extend(scripts.iter().map(|s| format!("{id}/{s}")));
    }
    out.extend(character_ids(root).iter().map(|id| format!("@{id}")));
    out
}

/// An id made from `name` that is not in `taken`.
pub fn fresh_id(name: &str, taken: &[String]) -> String {
    let mut s = slug(name);
    if !valid_id(&s) {
        s = format!("x-{s}");
    }
    let free = |id: &String| !taken.contains(id);
    std::iter::once(s.clone()).chain((2..).map(|n| format!("{s}-{n}"))).find(free).expect("numbers do not run out")
}

// ---- versions ----

fn version_path(root: &str, key: &str, n: u64) -> Res<String> {
    Ok(format!("{}/v{n:04}.json", parent(&key_path(root, key)?)))
}

/// The numbers of a script's saved versions, oldest first.
pub fn version_numbers(root: &str, key: &str) -> Vec<u64> {
    let Some(p) = key_path(root, key).ok().filter(|_| key.contains('/')) else { return vec![] };
    let mut out: Vec<u64> = json_names(parent(&p)).iter().filter_map(|n| n.strip_prefix('v')?.parse().ok()).filter(|n| *n > 0).collect();
    out.sort();
    out
}

pub fn load_version(root: &str, key: &str, n: u64) -> Res<Version> {
    if !version_numbers(root, key).contains(&n) {
        return refuse(format!("{key} has no version {n}"));
    }
    load(&version_path(root, key, n)?, &format!("{key} version {n}"))
}

/// Freezes the draft as the next version. A version file is only ever created, never written again.
pub fn freeze(root: &str, key: &str, name: &str) -> Res<u64> {
    let _lock = hold(root)?;
    let script = load_script(root, key)?;
    let number = version_numbers(root, key).last().map_or(1, |n| n + 1);
    let path = version_path(root, key, number)?;
    if exists(&path) {
        return refuse(format!("version {number} already exists"));
    }
    let created = time_name(now())[..16].replace('.', ":");
    write_doc(&path, &pretty(&Version { number, name: name.into(), created, script }))?;
    Ok(number)
}

/// Makes the draft equal to version `n`. The draft as it was is frozen first, so nothing is lost.
/// Gives the number it was frozen as, or 0 when there was nothing to do.
pub fn restore_version(root: &str, key: &str, n: u64) -> Res<u64> {
    let v = load_version(root, key, n)?;
    let draft = load_script(root, key)?;
    if draft == v.script {
        return Ok(0);
    }
    let kept = freeze(root, key, &format!("Before going back to version {n}"))?;
    save_text(root, key, &encode(&draft), &encode(&v.script), 0)?;
    Ok(kept)
}

/// Puts a backup back. The document as it was is backed up first. A deleted story or script comes back
/// whole: the backup of its deletion becomes the folder again, and any older backup brings the rest along.
pub fn restore_backup(root: &str, key: &str, name: &str) -> Res<()> {
    if !backups(root, key).iter().any(|b| b == name) {
        return refuse(format!("{key} has no backup named {name}"));
    }
    if let Some((story, _)) = key.split_once('/')
        && !exists(&key_path(root, story)?)
    {
        return refuse(format!("the story {story} is not there, so bring it back before its scripts"));
    }
    if name.contains(DELETED) {
        return bring_back(root, key, name);
    }
    let old = read_text(&backup_file(root, key, name))?;
    let path = key_path(root, key)?;
    if has_folder(key) && !exists(&path) {
        let whole = last_deletion(root, key);
        if whole.is_empty() || exists(parent(&path)) {
            let why = |e| Refused(format!("{name} does not follow the format: {e}"));
            return if key.contains('/') { create(root, key, &decode::<Script>(&old).map_err(why)?) } else { create(root, key, &decode::<Story>(&old).map_err(why)?) };
        }
        bring_back(root, key, &whole)?;
    }
    save_text(root, key, &read_doc(root, key)?, &old, 0)?;
    Ok(())
}

// ---- deleting stories and scripts ----

/// Deletes a script with all its versions and gives the name of the backup that holds them.
pub fn delete_script(root: &str, key: &str) -> Res<String> {
    match key.split('/').count() {
        1 => return refuse(format!("a script is named story/script, not {key}")),
        2 => {}
        _ => return refuse(format!("only a whole script can be deleted, named story/script. Saved versions are never deleted: {key}")),
    }
    delete(root, key, "script")
}

/// Deletes a storyboard with its beats and the scripts it still has, and gives the name of the backup that holds them.
pub fn delete_story(root: &str, id: &str) -> Res<String> {
    if !valid_id(id) {
        return refuse(format!("a storyboard is named by its story id, not {id}"));
    }
    delete(root, id, "story")
}

/// The folder moves into the backups in one step, so it is always whole in one place, and stays put when that fails.
fn delete(root: &str, key: &str, what: &str) -> Res<String> {
    if !exists(&key_path(root, key)?) {
        return no_such(format!("{what} called {key}"));
    }
    let _lock = hold(root)?;
    set_aside(root, key).map_err(|e| Refused(format!("nothing was deleted, because {key} could not be moved to the backups: {}", e.0)))
}

/// Moves the folder of a story or script to the backups. The caller holds the lock.
fn set_aside(root: &str, key: &str) -> Res<String> {
    let (path, dir) = (key_path(root, key)?, backup_dir(root, key));
    let first = time_name(now()) + DELETED;
    let free = |n: &String| !exists(&format!("{dir}/{n}"));
    let name = std::iter::once(first.clone()).chain((2..).map(|n| format!("{first} {n}"))).find(free).expect("numbers do not run out");
    let (from, to) = (parent(&path), format!("{dir}/{name}"));
    if key.contains('/') {
        move_dir(from, &to)?;
        return Ok(name);
    }
    // The order as it was goes along, so the story can come back to its place.
    let note = format!("{from}/{ORDER}");
    let was = pretty(&Studio { format: 1, stories: story_ids(root) });
    insist(|| write_whole(&note, was.as_bytes())).map_err(io_why(&note))?;
    let done = move_dir(from, &to).and_then(|()| write_order(root, story_ids(root)).inspect_err(|_| drop(move_dir(&to, from))));
    done.inspect_err(|_| drop(fs::remove_file(&note)))?;
    Ok(name)
}

/// In the folder of a deleted story: the order of all stories just before.
const ORDER: &str = "order.json";

/// Makes a deletion the story or script again. One that has taken its name since goes to the backups whole.
fn bring_back(root: &str, key: &str, name: &str) -> Res<()> {
    let (path, dir) = (key_path(root, key)?, backup_dir(root, key));
    let _lock = hold(root)?;
    let (from, to) = (format!("{dir}/{name}"), parent(&path));
    let other = if exists(to) { Some(set_aside(root, key)?) } else { None };
    let place = || if key.contains('/') { Ok(()) } else { put_in_place(root, key).inspect_err(|_| drop(move_dir(to, &from))) };
    move_dir(&from, to).and_then(|()| place()).inspect_err(|_| {
        if let Some(o) = &other {
            let _ = move_dir(&format!("{dir}/{o}"), to);
        }
    })
}

/// Lists a story that came back after the nearest story that stood before it, or last when that is not known.
fn put_in_place(root: &str, id: &str) -> Res<()> {
    let note = format!("{}/{ORDER}", parent(&key_path(root, id)?));
    let was = load::<Studio>(&note, ORDER).unwrap_or_default().stories;
    let mut now = story_ids(root);
    now.retain(|s| s != id);
    let at = match was.iter().position(|s| s == id) {
        Some(i) => was[..i].iter().rev().find_map(|s| now.iter().position(|x| x == s)).map_or(0, |i| i + 1),
        None => now.len(),
    };
    now.insert(at, id.into());
    write_order(root, now)?;
    // Left behind, it would only take space.
    let _ = fs::remove_file(note);
    Ok(())
}

fn move_dir(from: &str, to: &str) -> Res<()> {
    fs::create_dir_all(parent(to)).map_err(io_why(parent(to)))?;
    insist(|| fs::rename(from, to)).map_err(io_why(from))
}

/// A story or script that can be brought back.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Deleted {
    pub doc: String,
    pub name: String,
    pub backup: String,
}

/// The deleted stories. Their scripts come back with them, so they are not listed.
pub fn deleted_stories(root: &str) -> Vec<Deleted> {
    deleted(root, |key| !key.contains('/'))
}

/// The deleted scripts of a story that is there.
pub fn deleted_scripts(root: &str, story: &str) -> Vec<Deleted> {
    deleted(root, |key| key.split_once('/').is_some_and(|k| k.0 == story))
}

/// What can be brought back. One that vanished without a deletion is there with its newest backup.
fn deleted(root: &str, wanted: impl Fn(&str) -> bool) -> Vec<Deleted> {
    let mut out = vec![];
    for dir in names(&format!("{root}/backups")) {
        let Some(key) = dir.strip_prefix("story.").map(|k| k.replace('.', "/")).filter(|k| wanted(k)) else { continue };
        let Ok(path) = key_path(root, &key) else { continue };
        let mut have = deletions(root, &key);
        if have.is_empty() && !exists(&path) {
            have.extend(backups(root, &key).pop());
        }
        for backup in have {
            let name = load::<Value>(&backup_file(root, &key, &backup), &key).ok().and_then(|v| Some(v["name"].as_str()?.to_string()));
            out.push(Deleted { doc: key.clone(), name: name.unwrap_or(key.clone()), backup });
        }
    }
    out
}
