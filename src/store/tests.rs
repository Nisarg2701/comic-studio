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

/// Every file under a folder and what is in it, apart from the lock.
pub fn all_files(root: &str) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    let mut dirs = vec![root.to_string()];
    while let Some(d) = dirs.pop() {
        for n in names(&d) {
            let p = format!("{d}/{n}");
            if Path::new(&p).is_dir() {
                dirs.push(p);
            } else if n != ".lock" {
                out.insert(p[root.len()..].to_string(), fs::read(&p).unwrap());
            }
        }
    }
    out
}

/// The files outside the backups.
fn live_files(root: &str) -> std::collections::BTreeMap<String, Vec<u8>> {
    all_files(root).into_iter().filter(|(p, _)| !p.starts_with("/backups/")).collect()
}

/// `two_scripts` between two other stories, listed as a, tram, z, beside a character, a design file and a picture.
fn three_stories(root: &str) {
    create(root, "a", &Story::new("a", "A")).unwrap();
    two_scripts(root);
    create(root, "z", &Story::new("z", "Z")).unwrap();
    create(root, "@mira", &Character::new("mira", "Mira")).unwrap();
    create(root, SHELF, &Shelf::default()).unwrap();
    write_doc(&format!("{root}/media/x.png"), "picture").unwrap();
    order_stories(root, ["a", "tram", "z"].map(Into::into).to_vec()).unwrap();
}

fn listed(root: &str) -> Vec<String> {
    decode::<Studio>(&read_text(&format!("{root}/studio.json")).unwrap()).unwrap().stories
}

#[test]
fn a_deleted_story_comes_back_whole_and_in_its_place() {
    let t = Temp::new("story-delete");
    let root = &t.0;
    three_stories(root);
    // A script deleted before its story stays a deletion of its own.
    let other = delete_script(root, "tram/other").unwrap();
    let was = live_files(root);
    let backup = delete_story(root, "tram").unwrap();
    assert_eq!((listed(root), story_ids(root)), (vec!["a".into(), "z".into()], vec!["a".into(), "z".into()]));
    let kept: std::collections::BTreeMap<_, _> = was.clone().into_iter().filter(|(p, _)| !p.starts_with("/stories/tram/") && p != "/studio.json").collect();
    let left = live_files(root).into_iter().filter(|(p, _)| p != "/studio.json").collect();
    assert_eq!(kept, left, "everything else, byte for byte");
    assert!(!exists(&format!("{root}/stories/tram")));
    assert_eq!(deleted_stories(root), [Deleted { doc: "tram".into(), name: "Tram".into(), backup: backup.clone() }]);

    // Nothing makes a folder for a story that is not there.
    assert!(restore_backup(root, "tram/other", &other).is_err_and(|e| e.0.contains("bring it back before its scripts")));
    assert!(create(root, "tram/new", &Script::new("new", "tram", "New")).is_err());
    assert!(!exists(&format!("{root}/stories/tram")));

    restore_backup(root, "tram", &backup).unwrap();
    assert_eq!(live_files(root), was, "beats, scripts, versions and the order, byte for byte");
    assert!(deleted_stories(root).is_empty());
    restore_backup(root, "tram/other", &other).unwrap();
    assert_eq!(script_ids(root, "tram"), ["main", "other"]);
}

#[test]
fn a_story_finds_its_place_when_the_others_changed_meanwhile() {
    for (gone, order, want) in
        [("tram", vec!["z", "a"], vec!["z", "a", "tram"]), ("a", vec!["z", "tram"], vec!["a", "z", "tram"]), ("z", vec!["tram", "a"], vec!["tram", "z", "a"])]
    {
        let t = Temp::new("story-place");
        let root = &t.0;
        three_stories(root);
        let backup = delete_story(root, gone).unwrap();
        order_stories(root, order.into_iter().map(Into::into).collect()).unwrap();
        restore_backup(root, gone, &backup).unwrap();
        assert_eq!(listed(root), want, "{gone}");
    }
}

#[test]
fn a_late_save_goes_to_the_backup_of_a_deleted_story() {
    let t = Temp::new("story-late");
    let root = &t.0;
    three_stories(root);
    let (story, script) = (load_story(root, "tram").unwrap(), load_script(root, "tram/main").unwrap());
    let (mut story2, mut script2) = (story.clone(), script.clone());
    story2.beats[0].action = "Late beat.".into();
    script2.panels[0].text = "Late panel.".into();
    let backup = delete_story(root, "tram").unwrap();
    assert!(save_text(root, "tram", &encode(&story), &encode(&story2), 0).is_err_and(|e| e.0.contains("deleted")));
    assert!(save_text(root, "tram/main", &encode(&script), &encode(&script2), 0).is_err_and(|e| e.0.contains("deleted")));
    assert!(!exists(&format!("{root}/stories/tram")));
    restore_backup(root, "tram", &backup).unwrap();
    assert_eq!((load_story(root, "tram").unwrap(), load_script(root, "tram/main").unwrap()), (story2, script2));
}

#[test]
fn an_older_storyboard_or_one_with_a_taken_name_brings_everything() {
    let t = Temp::new("story-older");
    let root = &t.0;
    three_stories(root);
    let first = load_story(root, "tram").unwrap();
    let mut next = first.clone();
    next.beats[0].action = "Changed.".into();
    save_text(root, "tram", &encode(&first), &encode(&next), 0).unwrap();
    let old = backups(root, "tram")[0].clone();
    let whole = delete_story(root, "tram").unwrap();
    restore_backup(root, "tram", &old).unwrap();
    assert_eq!(load_story(root, "tram").unwrap(), first);
    assert_eq!((script_ids(root, "tram"), version_numbers(root, "tram/main")), (vec!["main".into(), "other".into()], vec![1, 2]));

    // Someone copied another story into the empty place by hand: both are kept whole.
    assert!(!backups(root, "tram").contains(&whole));
    let whole = delete_story(root, "tram").unwrap();
    create(root, "tram", &Story::new("tram", "New")).unwrap();
    restore_backup(root, "tram", &whole).unwrap();
    assert_eq!((load_story(root, "tram").unwrap(), deleted_stories(root)[0].name.as_str()), (first, "New"));
    assert_eq!(listed(root), ["a", "tram", "z"]);
}

#[test]
fn no_story_is_deleted_when_the_backup_fails_or_the_name_is_wrong() {
    let t = Temp::new("story-fails");
    let root = &t.0;
    three_stories(root);
    let was = live_files(root);
    for (id, says) in [
        ("none", "there is no story called none"),
        ("tram/main", "a storyboard is named by its story id"),
        ("@mira", "a storyboard is named by its story id"),
        (SHELF, "a storyboard is named by its story id"),
        ("", "a storyboard is named by its story id"),
        ("..", "a storyboard is named by its story id"),
    ] {
        let why = delete_story(root, id).unwrap_err().0;
        assert!(why.contains(says), "{id}: {why}");
    }
    let held = fs::File::open(format!("{root}/stories/tram/scripts/main/v0001.json")).unwrap();
    assert!(delete_story(root, "tram").is_err_and(|e| e.0.starts_with("nothing was deleted")));
    drop(held);
    assert_eq!(live_files(root), was);
    fs::remove_dir_all(format!("{root}/backups")).unwrap();
    fs::write(format!("{root}/backups"), "in the way").unwrap();
    assert!(delete_story(root, "tram").is_err_and(|e| e.0.starts_with("nothing was deleted")));
    fs::remove_file(format!("{root}/backups")).unwrap();
    assert_eq!(live_files(root), was);
}

#[test]
fn a_story_stays_when_the_order_cannot_be_written() {
    let t = Temp::new("story-order-fails");
    let root = &t.0;
    three_stories(root);
    let backup = delete_story(root, "tram").unwrap();
    // A folder in the place of studio.json refuses every write.
    let at = format!("{root}/studio.json");
    let order = fs::read(&at).unwrap();
    fs::remove_file(&at).unwrap();
    fs::create_dir(&at).unwrap();
    assert!(restore_backup(root, "tram", &backup).is_err());
    assert_eq!((exists(&format!("{root}/stories/tram")), deleted_stories(root).len()), (false, 1));
    assert!(delete_story(root, "z").is_err_and(|e| e.0.starts_with("nothing was deleted")));
    assert_eq!(names(&format!("{root}/stories/z")), ["story.json"]);
    fs::remove_dir(&at).unwrap();
    fs::write(&at, order).unwrap();
    restore_backup(root, "tram", &backup).unwrap();
    assert_eq!(listed(root), ["a", "tram", "z"]);
}

#[test]
fn every_effect_is_drawn_and_no_number_breaks_it() {
    let fonts = load_fonts(&format!("{}/fonts", env!("CARGO_MANIFEST_DIR")), "C:/Windows/Fonts").unwrap();
    let draw = |d: &Design| draw_design(d, "BOOM", &fonts, 160, 100, 0x808080).px;
    let mut seen = vec![draw(&Design::new("d", "sound", ""))];
    for x in &EFFECTS[1..] {
        let plain = Design { effect: x.to_string(), ..Design::new("d", "sound", "") };
        let px = draw(&plain);
        assert!(px == draw(&plain), "{x} is not the same twice");
        assert!(!seen.contains(&px), "{x} looks like another");
        seen.push(px);
        for n in [i64::MIN, i64::MAX] {
            let mut wild = plain.clone();
            NUMBERS.iter().for_each(|k| *wild.number(k.0).unwrap() = n);
            draw(&wild);
        }
    }
}

// ---- sound behind the figure ----

/// One panel whose picture has a red block, with a cut-out of that block painted green so the two can be told apart.
fn figure() -> (Script, Fonts, Pictures) {
    let block = |x: u32, y: u32| (180..220).contains(&x) && (50..250).contains(&y);
    let pic = image::RgbaImage::from_fn(400, 300, |x, y| image::Rgba(if block(x, y) { [200, 0, 0, 255] } else { [40, 60, 90, 255] }));
    let cut = image::RgbaImage::from_fn(400, 300, |x, y| image::Rgba(if block(x, y) { [0, 200, 0, 255] } else { [0, 0, 0, 0] }));
    let mut s = Script::new("main", "tram", "Main");
    let mut ids = Ids { state: 1 };
    s.add_page(&mut ids, None);
    s.add_panel(&mut ids, 0, None);
    (s.panels[0].image, s.panels[0].cutout) = ("0000000000000001.png".into(), "0000000000000002.png".into());
    let pictures = Pictures::from([(s.panels[0].image.clone(), pic), (s.panels[0].cutout.clone(), cut)]);
    let here = env!("CARGO_MANIFEST_DIR");
    let fonts = load_fonts(&format!("{here}/fonts"), &format!("{}/Fonts", std::env::var("SystemRoot").unwrap_or("C:/Windows".into()))).unwrap();
    (s, fonts, pictures)
}

fn drawn(s: &Script, fonts: &Fonts, pictures: &Pictures) -> image::RgbaImage {
    draw_page(s, 0, fonts, pictures, 800, true, false).into_image()
}

fn green(p: &image::Rgba<u8>) -> bool {
    p[1] > 100 && p[0] < 90 && p[2] < 90
}

#[test]
fn a_sound_passes_behind_the_figure_and_all_else_stays_in_front() {
    let (mut s, fonts, pictures) = figure();
    let sound = Line { place: Some(Place::at(500, 500)), ..Line::new("SFX", "", "KRAAASHHH") };
    let bare = drawn(&s, &fonts, &pictures);
    s.panels[0].lines = vec![sound];
    let front = drawn(&s, &fonts, &pictures);
    s.panels[0].lines[0].behind = true;
    let behind = drawn(&s, &fonts, &pictures);

    // On the figure the sound is hidden, everywhere else it looks as before.
    let (mut covered, mut shows) = (0, 0);
    for ((b, f), n) in behind.pixels().zip(front.pixels()).zip(bare.pixels()) {
        // Solid figure only: its edge lets a little through.
        if n.0 == [0, 200, 0, 255] {
            assert_eq!(b, n);
            covered += (f != n) as u32;
        } else if n[2] == 90 {
            assert_eq!(b, f);
            shows += (f != n) as u32;
        }
    }
    assert!(covered > 500 && shows > 500, "{covered} {shows}");

    // A caption and a balloon over the figure stay on top of it.
    s.panels[0].lines = vec![Line { place: Some(Place::at(500, 500)), ..Line::new("CAPTION", "", "Later that night") }];
    let boxed = drawn(&s, &fonts, &pictures);
    assert!(boxed.pixels().zip(bare.pixels()).any(|(a, n)| green(n) && a != n));

    // Without a cut-out, or with one of another size, the switch changes nothing.
    s.panels[0].lines = vec![Line { behind: true, place: Some(Place::at(500, 500)), ..Line::new("SFX", "", "BOOM") }];
    let mut plain = s.clone();
    plain.panels[0].lines[0].behind = false;
    let small = Pictures::from([(s.panels[0].image.clone(), pictures[&s.panels[0].image].clone()), (s.panels[0].cutout.clone(), image::RgbaImage::new(4, 3))]);
    assert_eq!(drawn(&s, &fonts, &small), drawn(&plain, &fonts, &small));
    s.panels[0].cutout.clear();
    plain.panels[0].cutout.clear();
    assert_eq!(drawn(&s, &fonts, &pictures), drawn(&plain, &fonts, &pictures));
}

#[test]
fn a_cut_out_follows_zoom_and_pan() {
    let (mut s, fonts, pictures) = figure();
    for (zoom, x, y) in [(100, 0, 0), (250, 300, -600), (150, -200, 1000), (173, 41, 7)] {
        (s.panels[0].zoom, s.panels[0].pan_x, s.panels[0].pan_y) = (zoom, x, y);
        let with = drawn(&s, &fonts, &pictures);
        let mut plain = s.clone();
        plain.panels[0].cutout.clear();
        let without = drawn(&plain, &fonts, &pictures);
        // Green lies where the solid red of the picture was, and nothing changes away from it. Edges are blends.
        for (a, b) in with.pixels().zip(without.pixels()) {
            if b[0] > 190 && b[2] < 10 {
                assert!(green(a), "zoom {zoom} pan {x},{y}: {a:?} over the figure");
            }
            if b[0] < 42 {
                assert!(a.0.iter().zip(b.0).all(|(a, b)| a.abs_diff(b) <= 3), "zoom {zoom} pan {x},{y}: {a:?} was {b:?}");
            }
        }
        assert!(with.pixels().filter(|a| green(a)).count() > 1000);
    }
}

#[test]
fn an_inset_panel_stays_over_the_figure_under_it() {
    let (mut s, fonts, pictures) = figure();
    s.add_panel(&mut Ids { state: 9 }, 0, Some(0));
    s.pages[0].book = "inset".into();
    s.panels[0].zoom = 400;
    (s.panels[0].pan_x, s.panels[0].pan_y) = (0, 0);
    let with = drawn(&s, &fonts, &pictures);
    let b = page_boxes(&s.pages[0], 2)[1];
    let k = 800.0 / PAGE_W;
    assert!(!green(with.get_pixel(((b.x + b.w / 2.0) * k) as u32, ((b.y + b.h / 2.0) * k) as u32)));
}

#[test]
fn a_cut_out_must_fit_its_picture() {
    let t = Temp::new("behind-size");
    let root = &t.0;
    let file = |n: &str, w: u32, h: u32, a: u8| {
        let p = format!("{root}/{n}");
        image::RgbaImage::from_fn(w, h, |x, _| image::Rgba([9, 9, 9, if x == 0 { a } else { 255 }])).save(&p).unwrap();
        p
    };
    let picture = add_media(root, &file("pic.png", 40, 30, 255)).unwrap();
    let why = |of: &str, from: &str| add_cutout(root, of, from).unwrap_err().0;
    assert!(why(&picture, &file("small.png", 20, 30, 0)).contains("20 x 30 pixels and the picture is 40 x 30"));
    assert!(why(&picture, &file("solid.png", 40, 30, 255)).contains("see-through"));
    assert!(why("", &file("cut.png", 40, 30, 0)).contains("no picture"));
    let jpg = format!("{root}/cut.jpg");
    fs::write(&jpg, jpeg(&image::RgbaImage::new(40, 30), 90)).unwrap();
    assert!(why(&picture, &jpg).contains("PNG"));
    assert_eq!(media_names(root), vec![picture.clone()], "a refused cut-out is not copied in");
    assert!(add_cutout(root, &picture, &format!("{root}/cut.png")).unwrap().ends_with(".png"));
}

#[test]
fn older_documents_open_and_are_written_as_before() {
    let old = r#"{"id":"q-1","page":"p-1","shot":"","beats":[],"text":"","reference":"","extra":"","image":"","zoom":100,"pan_x":0,"pan_y":0,"sketch":[],"lines":[{"who":"SFX","mod":"","text":"BOOM"}]}"#;
    let q: Panel = decode(old).unwrap();
    assert!(q.cutout.is_empty() && !q.lines[0].behind);
    assert_eq!(encode(&q), old);
    let lines = vec![Line { behind: true, ..q.lines[0].clone() }];
    assert!(reline(&lines, "SFX: BOOM")[0].behind, "retyping the dialogue keeps the switch");
}
