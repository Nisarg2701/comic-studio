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
