use super::*;

/// An empty folder that goes away with the test.
pub struct Temp(pub String);
impl Temp {
    pub fn new(name: &str) -> Temp {
        let p = std::env::temp_dir().join(format!("comic-test-{}-{name}", std::process::id())).to_string_lossy().replace('\\', "/");
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Temp(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn made(root: &str) -> Story {
    let s = story_from_md("## A\n\n1. One.\n\n2. Two.\n\n3. Three.\n", "tram", "Tram");
    create(root, "tram", &s).unwrap();
    assert_eq!(load_story(root, "tram").unwrap(), s);
    s
}

#[test]
fn a_story_is_saved_merged_and_backed_up() {
    let t = Temp::new("save");
    let root = &t.0;
    let s = made(root);
    let (mut mine, mut theirs) = (s.clone(), s.clone());
    mine.beats[0].action = "Mine.".into();
    theirs.beats[1].notes = "Theirs.".into();
    save_text(root, "tram", &encode(&s), &encode(&theirs), 0).unwrap();
    let r = save_text(root, "tram", &encode(&s), &encode(&mine), 0).unwrap();
    assert!(r.clashes.is_empty());
    let now = load_story(root, "tram").unwrap();
    assert_eq!((now.beats[0].action.as_str(), now.beats[1].notes.as_str()), ("Mine.", "Theirs."));
    let b = backups(root, "tram");
    assert_eq!(b.len(), 2);
    restore_backup(root, "tram", &b[0]).unwrap();
    assert_eq!(load_story(root, "tram").unwrap(), s);
    assert!(create(root, "tram", &s).is_err());
    assert!(names(&format!("{root}/stories/tram")).iter().all(|n| !n.ends_with(".tmp")));
}

#[test]
fn many_writers_at_once_lose_nothing() {
    let t = Temp::new("race");
    let root = &t.0;
    let s = made(root);
    std::thread::scope(|x| {
        for i in 0..8 {
            let mut mine = s.clone();
            mine.add(&mut Ids { state: i }, Some(0), "");
            let base = &s;
            x.spawn(move || save_text(root, "tram", &encode(base), &encode(&mine), 0).unwrap());
        }
    });
    assert_eq!(load_story(root, "tram").unwrap().beats.len(), 11);
}

#[test]
fn versions_are_never_overwritten() {
    let t = Temp::new("versions");
    let root = &t.0;
    let sc = script_from_story(&made(root), &mut Ids { state: 5 }, "main", "Main", 4);
    let key = "tram/main";
    create(root, key, &sc).unwrap();
    assert_eq!(freeze(root, key, "First").unwrap(), 1);
    let mut next = sc.clone();
    next.panels[0].text = "Changed.".into();
    save_text(root, key, &encode(&sc), &encode(&next), 0).unwrap();
    assert_eq!(restore_version(root, key, 1).unwrap(), 2);
    assert_eq!(load_script(root, key).unwrap(), sc);
    assert_eq!(load_version(root, key, 2).unwrap().script, next);
    assert_eq!(version_numbers(root, key), [1, 2]);
}

#[test]
fn names_that_could_leave_the_data_folder_are_refused() {
    for k in ["..", "../x", "a/../b", "a/b/c", "C:", "@../x", "a\\b", "", "@", "con", "a/..", "@a/b"] {
        assert!(key_path("root", k).is_err(), "{k}");
    }
    assert!(!valid_media("../../../secret.png.jpg") && !valid_media("..............aa.jpg"));
    assert!(valid_media("0123456789abcdef.jpg"));
}

#[test]
fn only_pictures_are_taken_in() {
    let t = Temp::new("media");
    let root = &t.0;
    let add = |name: &str, b: &[u8]| {
        let p = format!("{root}/{name}");
        fs::write(&p, b).unwrap();
        add_media(root, &p)
    };
    assert!(add("a.png", b"not a picture").is_err());
    assert!(add("c.jpg", &[0xFF, 0xD8, 0xFF, 0xE0, 1]).is_err());
    let dot = jpeg(&image::RgbaImage::from_pixel(1, 1, image::Rgba([200, 40, 40, 255])), 90);
    let n = add("b.txt", &dot).unwrap();
    assert!(n.ends_with(".jpg"));
    assert_eq!(add("b2.txt", &dot).unwrap(), n);
}

#[test]
fn times_go_both_ways() {
    assert_eq!(time_name(1_709_210_096), "2024-02-29 12.34.56");
    for t in [0, 951_782_399, 951_782_400, 1_709_210_096, 1_798_761_599, 4_102_444_800] {
        assert_eq!(time_secs(&time_name(t)), Some(t));
    }
    assert_eq!(time_secs("junk"), None);
}

/// The files in a script's folder, as they are.
fn script_files(root: &str, key: &str) -> Vec<(String, Vec<u8>)> {
    let path = key_path(root, key).unwrap();
    let dir = parent(&path);
    names(dir).into_iter().map(|n| (n.clone(), fs::read(format!("{dir}/{n}")).unwrap())).collect()
}

/// A story with two scripts; the first has two versions and a draft that differs from both.
fn two_scripts(root: &str) -> Vec<(String, Vec<u8>)> {
    let sc = script_from_story(&made(root), &mut Ids { state: 5 }, "main", "Main", 4);
    create(root, "tram/main", &sc).unwrap();
    create(root, "tram/other", &Script { id: "other".into(), ..sc.clone() }).unwrap();
    freeze(root, "tram/main", "One").unwrap();
    let mut next = sc.clone();
    next.panels[0].text = "Two.".into();
    save_text(root, "tram/main", &encode(&sc), &encode(&next), 0).unwrap();
    freeze(root, "tram/main", "Two").unwrap();
    let mut last = next.clone();
    last.panels[0].text = "Draft.".into();
    save_text(root, "tram/main", &encode(&next), &encode(&last), 0).unwrap();
    script_files(root, "tram/main")
}

#[test]
fn a_deleted_script_comes_back_whole() {
    let t = Temp::new("delete");
    let root = &t.0;
    let was = two_scripts(root);
    let (story, other) = (read_doc(root, "tram").unwrap(), script_files(root, "tram/other"));
    let key = "tram/main";
    let backup = delete_script(root, key).unwrap();
    assert_eq!(script_ids(root, "tram"), ["other"]);
    assert_eq!((read_doc(root, "tram").unwrap(), script_files(root, "tram/other")), (story, other));
    assert_eq!(backups(root, key).last(), Some(&backup));

    // A late save does not make it again; the words go to the backup.
    let draft = load::<Script>(&backup_file(root, key, &backup), key).unwrap();
    let mut mine = draft.clone();
    mine.panels[1].text = "Late.".into();
    assert!(save_text(root, key, &encode(&draft), &encode(&mine), 0).is_err_and(|e| e.0.contains("deleted")));
    assert_eq!(script_ids(root, "tram"), ["other"]);

    // Another script takes the name, then the first comes back: both are kept whole.
    create(root, key, &Script { name: "New".into(), ..draft.clone() }).unwrap();
    freeze(root, key, "New one").unwrap();
    let new = script_files(root, key);
    restore_backup(root, key, &backup).unwrap();
    let now = script_files(root, key);
    assert_eq!(load_script(root, key).unwrap(), mine);
    assert_eq!(now[1..], was[1..], "every version, byte for byte");
    restore_backup(root, key, &last_deletion(root, key)).unwrap();
    assert_eq!(script_files(root, key), new);
}

#[test]
fn an_older_draft_of_a_deleted_script_brings_its_versions() {
    let t = Temp::new("delete-draft");
    let root = &t.0;
    two_scripts(root);
    let key = "tram/main";
    delete_script(root, key).unwrap();
    let old = backups(root, key)[1].clone();
    restore_backup(root, key, &old).unwrap();
    assert_eq!(load_script(root, key).unwrap().panels[0].text, "Two.");
    assert_eq!(version_numbers(root, key), [1, 2]);

    // Removed by hand, with no deletion to fall back on: the draft still comes back.
    fs::remove_dir_all(format!("{root}/stories/tram/scripts/main")).unwrap();
    let found = deleted_scripts(root, "tram");
    assert_eq!(found.len(), 1);
    restore_backup(root, key, &found[0].backup).unwrap();
    assert!(load_script(root, key).is_ok());
}

#[test]
fn nothing_is_deleted_when_the_backup_fails() {
    let t = Temp::new("delete-fails");
    let root = &t.0;
    let was = two_scripts(root);
    // A file held open keeps Windows from moving the folder.
    let held = fs::File::open(format!("{root}/stories/tram/scripts/main/v0001.json")).unwrap();
    assert!(delete_script(root, "tram/main").is_err_and(|e| e.0.starts_with("nothing was deleted")));
    drop(held);
    assert_eq!(script_files(root, "tram/main"), was);
    // No room for backups at all.
    fs::remove_dir_all(format!("{root}/backups")).unwrap();
    fs::write(format!("{root}/backups"), "in the way").unwrap();
    assert!(delete_script(root, "tram/main").is_err_and(|e| e.0.starts_with("nothing was deleted")));
    assert_eq!(script_files(root, "tram/main"), was);
}

#[test]
fn only_a_whole_script_that_exists_is_deleted() {
    let t = Temp::new("delete-names");
    let root = &t.0;
    let was = two_scripts(root);
    for (key, says) in [
        ("tram/none", "there is no script called tram/none"),
        ("none/main", "there is no script called none/main"),
        ("tram/v0001", "there is no script called"),
        ("tram", "a script is named story/script, not tram"),
        ("@mira", "a script is named story/script"),
        ("", "a script is named story/script"),
        ("tram/main/1", "Saved versions are never deleted"),
        ("tram/main/v0001.json", "Saved versions are never deleted"),
        ("tram/..", "not a document id"),
        ("@tram/main", "not a document id"),
    ] {
        let why = delete_script(root, key).unwrap_err().0;
        assert!(why.contains(says), "{key}: {why}");
    }
    assert_eq!(script_files(root, "tram/main"), was);
}
