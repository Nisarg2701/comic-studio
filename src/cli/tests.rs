use super::*;
use crate::store::tests::Temp;
use std::fs;

const SMALL: &str = "# Tram: a test\n\n## ACT 1: NIGHT\n\n1. The tram runs.\nMIRA: Hold on.\n\n2. Rain.\n(silent)\n\n### Later\n\n3. It stops.\nSFX: HISS\n\n4. Nobody gets off.\n";

fn got(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_else(|| panic!("no {k} in {v}")).into()
}

#[test]
fn every_command_in_the_table_does_its_work() {
    let (t, io) = (Temp::new("commands"), Temp::new("commands-io"));
    let (root, io) = (&t.0, &io.0);
    let file = |n: &str| format!("{io}/{n}");
    fs::write(file("a.md"), SMALL).unwrap();
    fs::write(file("c.md"), "# Mira: driver\n\nQuiet.\n\n## Role\n\nDrives.\n").unwrap();
    image::RgbaImage::from_pixel(1, 1, image::Rgba([200, 40, 40, 255])).save(file("p.png")).unwrap();
    let used = std::cell::RefCell::new(std::collections::HashSet::new());
    let try_call = |name: &str, pairs: &[(&str, &str)]| {
        used.borrow_mut().insert(name.to_string());
        run(root, name, &Args::of(pairs))
    };
    let call = |name: &str, pairs: &[(&str, &str)]| try_call(name, pairs).unwrap_or_else(|e| panic!("{name}: {}", e.0));
    let story = || load_story(root, "tram").unwrap();
    let s = ("story", "tram");
    let k = ("script", "tram/main");

    assert_eq!(got(&call("story-new", &[("name", "Tram"), ("file", &file("a.md"))]), "doc"), "tram");
    assert_eq!(got(&call("character-new", &[("name", "Mira"), ("file", &file("c.md"))]), "doc"), "@mira");
    let added = call("beat-add", &[s, ("after", "1"), ("action", "A bell."), ("lines", "SFX: DING\nMIRA: Who?"), ("characters", "mira")]);
    assert_eq!(got(&added, "number"), "2");
    call("beat-edit", &[s, ("beat", "2"), ("notes", "low light")]);
    call("beat-split", &[s, ("beat", "2"), ("at", "bell"), ("line", "2")]);
    assert_eq!(story().beats[2].action, "bell.");
    call("beat-merge", &[s, ("beat", "3")]);
    call("beat-move", &[s, ("beat", "2"), ("after", "4")]);
    assert_eq!(story().beats[3].action, "A bell.");
    call("beat-delete", &[s, ("beat", "4")]);
    let sec = got(&call("section-add", &[s, ("beat", "2"), ("title", "New part")]), "id");
    call("section-edit", &[s, ("section", &sec), ("title", "Newer part"), ("level", "2")]);
    assert!(got(&call("show", &[("doc", "tram")]), "text").contains("Newer part"));
    call("section-delete", &[s, ("section", &sec)]);
    call("story-edit", &[s, ("status", "ready")]);
    call("story-order", &[("stories", "tram")]);

    assert_eq!(got(&call("script-new", &[s, ("name", "Main"), ("panels", "2")]), "doc"), "tram/main");
    call("script-edit", &[k, ("title", "Night Tram")]);
    assert_eq!(got(&call("script-version", &[k, ("name", "one")]), "version"), "1");
    call("page-add", &[k, ("after", "1")]);
    let q = got(&call("panel-add", &[k, ("page", "2"), ("text", "Rain on glass."), ("lines", "MIRA: Hold on"), ("beats", "1")]), "id");
    call("panel-edit", &[k, ("panel", "2.1"), ("shot", "Close")]);
    call("panel-split", &[k, ("panel", &q), ("at", "on glass")]);
    call("panel-move", &[k, ("panel", &q), ("way", "later")]);
    call("panel-merge", &[k, ("panel", "2.2")]);
    call("page-edit", &[k, ("page", "2"), ("title", "Bell"), ("grid", "a"), ("gutter", "#000000")]);
    assert!(try_call("page-edit", &[k, ("page", "2"), ("grid", "a b")]).is_err());
    call("panel-image", &[k, ("panel", "2.1"), ("file", &file("p.png")), ("zoom", "150")]);
    let art = || load_script(root, "tram/main").unwrap().panels.iter().find(|q| !q.image.is_empty()).unwrap().image.clone();
    let old = art();
    call("panel-clean", &[k, ("panel", "2.1")]);
    assert_eq!(art(), old, "nothing was found, so the picture stays");
    assert_eq!(call("panel-clean", &[k, ("panel", "2.1"), ("boxes", "0,0,1,1")])["found"][0][2], 1);
    assert!(media_names(root).contains(&old), "the old picture is kept");
    call("picture-clean", &[("file", &file("p.png")), ("out", &file("c.png")), ("stars", "0,0,3 / 1,1,2"), ("grid", "true")]);
    let bad = |more: (&str, &str)| try_call("picture-clean", &[("file", &file("p.png")), ("out", &file("c.png")), more]).is_err();
    assert!(bad(("stars", "1,2")) && bad(("look", "a,b,c,d")) && bad(("only", "0")) && bad(("out", &format!("{root}/c.png"))));
    image::RgbImage::from_pixel(60, 40, image::Rgb([250, 190, 60])).save(file("band.png")).unwrap();
    call("picture-band", &[("file", &file("band.png")), ("words", &file("p.png")), ("out", &file("b.png")), ("area", "0,0,60,40")]);
    call("line-add", &[k, ("panel", "2.1"), ("who", "sfx"), ("text", "DING")]);
    call("line-edit", &[k, ("panel", "2.1"), ("line", "1"), ("text", "Hold tight")]);
    call("line-place", &[k, ("panel", "2.1"), ("line", "1"), ("x", "250"), ("tip_x", "300"), ("tip_y", "900")]);
    assert!(got(&call("show", &[("doc", "tram/main"), ("at", "2.1")]), "text").contains("{at 250,160 size 100 tail to 300,900}"));

    // Several tails: set, added, removed one at a time, and all taken away.
    let place = |extra: &[(&str, &str)]| try_call("line-place", &[&[k, ("panel", "2.1"), ("line", "1")], extra].concat());
    let shown = || got(&call("show", &[("doc", "tram/main"), ("at", "2.1")]), "text");
    place(&[("tails", "100,900/500,950/900,900")]).unwrap();
    assert!(shown().contains("tail to 100,900 and 500,950 and 900,900}"), "{}", shown());
    call("export", &[("doc", "tram/main"), ("format", "md"), ("out", &file("tails.md"))]);
    assert!(std::fs::read_to_string(file("tails.md")).unwrap().contains("*(3 tails)*"));
    call("export", &[("doc", "tram/main"), ("format", "json"), ("out", &file("tails.json"))]);
    assert!(std::fs::read_to_string(file("tails.json")).unwrap().contains("\"more\""));
    place(&[("remove_tail", "2")]).unwrap();
    place(&[("add_tail", "400,100"), ("x", "600")]).unwrap();
    assert!(shown().contains("at 600,160 size 100 tail to 100,900 and 900,900 and 400,100}"), "{}", shown());
    for bad in [("remove_tail", "4"), ("add_tail", "1,2,3"), ("add_tail", "0,5000"), ("tails", "x")] {
        assert!(place(&[bad]).is_err(), "{bad:?}");
    }
    assert!(place(&[("tails", "1,1"), ("tip_x", "5")]).is_err());
    place(&[("tail", "none")]).unwrap();
    assert!(shown().contains("no tail}") && !shown().contains("900,900"), "{}", shown());
    place(&[("add_tail", "300,900")]).unwrap();
    assert!(shown().contains("tail to 300,900}"), "{}", shown());
    place(&[("x", "250")]).unwrap();
    let d = got(&call("design-add", &[k, ("kind", "sound"), ("name", "Bell"), ("shape", "arc"), ("letters", "#ffcc00")]), "id");
    assert!(try_call("design-add", &[k, ("kind", "sound"), ("name", "Bad"), ("shape", "cloud")]).is_err());
    call("design-edit", &[k, ("design", &d), ("size", "140")]);
    call("line-design", &[k, ("panel", "2.1"), ("line", "2"), ("design", &d)]);
    assert!(try_call("line-design", &[k, ("panel", "2.1"), ("line", "1"), ("design", &d)]).is_err(), "a sound design is not for dialogue");
    assert!(got(&call("show", &[("doc", "tram/main"), ("at", "2.1")]), "text").contains("{design Bell ["));
    assert!(got(&call("show", &[("doc", "tram/main"), ("at", "designs")]), "text").contains("size 140"));
    // The test program has no fonts beside it, so only the refusals can be tried here.
    assert!(try_call("design-scene", &[k, ("on", "2"), ("line", "1")]).is_err());
    let studio = got(&call("design-keep", &[k, ("design", &d)]), "id");
    assert_eq!(got(&call("design-keep", &[k, ("design", &d)]), "id"), studio, "kept once");
    call("design-delete", &[k, ("design", &d)]);
    call("line-design", &[k, ("panel", "2.1"), ("line", "2"), ("design", &studio)]);
    call("design-edit", &[("design", &studio), ("size", "90")]);
    let seen = |doc: &str| got(&call("show", &[("doc", doc), ("at", "designs")]), "text");
    assert!(seen("+designs").contains("size 90") && seen("tram/main").contains("size 140"), "a script keeps its own copy");
    let ghost = got(&call("design-add", &[("kind", "balloon"), ("name", "Ghost")]), "id");
    assert!(try_call("line-design", &[k, ("panel", "2.1"), ("line", "2"), ("design", &ghost)]).is_err());
    call("design-delete", &[("design", &ghost)]);
    assert!(try_call("design-delete", &[("design", &ghost)]).is_err());
    assert!(!seen("+designs").contains("Ghost"));
    call("line-delete", &[k, ("panel", "2.1"), ("line", "2")]);
    let r = got(&call("remark-add", &[k, ("on", "2.1"), ("text", "Too dark?")]), "id");
    call("remark-edit", &[k, ("remark", &r), ("reply", "Fixed"), ("done", "true")]);
    call("remark-delete", &[k, ("remark", &r)]);
    assert!(got(&call("script-compare", &[k, ("from", "1")]), "text").contains("+   Hold tight"));
    call("page-move", &[k, ("page", "2"), ("to", "1")]);
    call("panel-delete", &[k, ("panel", "1.1")]);
    call("page-delete", &[k, ("page", "1")]);
    call("script-edit", &[k, ("title", "Other")]);
    assert_eq!(got(&call("script-restore", &[k, ("version", "1")]), "saved_draft_as"), "2");
    assert_eq!(call("script-versions", &[k])["versions"][1]["version"], 2);

    call("character-edit", &[("character", "mira"), ("aliases", "The Driver, M")]);
    call("character-section", &[("character", "mira"), ("title", "Look"), ("text", "Coat.")]);
    call("character-photo", &[("character", "@mira"), ("file", &file("p.png")), ("caption", "front")]);
    assert!(got(&call("show", &[("doc", "@mira")]), "text").contains("in tram, beats:"));
    assert!(call("search", &[("text", "RUNS")]).to_string().contains("tram/main"));
    assert!(!call("validate", &[]).to_string().contains("\"error\""));

    let b = call("backups", &[("doc", "tram")]);
    assert!(b["backups"].as_array().unwrap().len() > 3);
    call("restore", &[("doc", "tram"), ("backup", b["backups"][0].as_str().unwrap())]);
    assert_eq!(story_to_md(&story()), SMALL);
    call("export", &[("doc", "tram"), ("format", "md"), ("out", &file("out.md"))]);
    assert_eq!(fs::read_to_string(file("out.md")).unwrap(), SMALL);
    call("script-new", &[s, ("name", "Back"), ("copy", "tram/main")]);
    let lines = |key: &str| script_text(root, &load_script(root, key).unwrap()).unwrap();
    assert_eq!(lines("tram/back"), lines("tram/main"));
    call("export", &[("doc", "tram/main"), ("format", "pdf"), ("out", &file("out.pdf"))]);
    assert!(try_call("export", &[("doc", "tram"), ("format", "md"), ("out", &format!("{root}/x.md"))]).is_err());
    assert!(call("info", &[]).to_string().contains("tram/main"));

    let whole = (lines("tram/main"), version_numbers(root, "tram/main"));
    let gone = call("script-delete", &[k]);
    assert_eq!(gone["versions"], 2);
    assert!(try_call("show", &[("doc", "tram/main")]).is_err());
    assert!(try_call("validate", &[("doc", "tram/main")]).is_err(), "nothing wrong is no answer about a deleted script");
    assert_eq!(call("info", &[])["deleted"][0]["backup"], gone["backup"]);
    assert!(call("backups", &[("doc", "tram/main")])["backups"].as_array().unwrap().contains(&gone["backup"]));
    call("restore", &[("doc", "tram/main"), ("backup", &got(&gone, "backup"))]);
    assert_eq!((lines("tram/main"), version_numbers(root, "tram/main")), whole);
    assert_eq!(call("info", &[])["deleted"], json!([]));

    assert_eq!(got(&call("story-new", &[("name", "Zoo")]), "doc"), "zoo");
    let scripts = script_ids(root, "tram");
    let gone = call("story-delete", &[s]);
    assert_eq!((gone["doc"].as_str(), gone["scripts"].as_array().unwrap().len()), (Some("tram"), scripts.len()));
    assert_eq!(call("info", &[])["deleted"], json!([{"doc": "tram", "name": "Tram", "backup": gone["backup"]}]));
    assert!(!call("info", &[])["docs"].to_string().contains("tram"));
    for (name, key) in [("show", "tram"), ("validate", "tram"), ("show", "tram/main")] {
        assert!(try_call(name, &[("doc", key)]).is_err());
    }
    assert!(try_call("beat-add", &[s, ("action", "Late.")]).is_err() && try_call("script-new", &[s, ("name", "Late")]).is_err());
    assert_eq!(got(&call("story-new", &[("name", "Tram")]), "doc"), "tram-2", "a deleted story keeps its id");
    call("restore", &[("doc", "tram"), ("backup", &got(&gone, "backup"))]);
    assert_eq!((story_ids(root), script_ids(root, "tram")), (vec!["tram".into(), "zoo".into(), "tram-2".into()], scripts));
    assert_eq!((lines("tram/main"), version_numbers(root, "tram/main")), whole);
    assert_eq!(call("info", &[])["deleted"], json!([]));

    // Refusals say why instead of guessing.
    let why = |name: &str, pairs: &[(&str, &str)]| run(root, name, &Args::of(pairs)).unwrap_err().0;
    assert_eq!(why("beat-edit", &[s]), "beat-edit needs beat: beat id or number");
    assert_eq!(why("beat-edit", &[s, ("beat", "999")]), "there is no beat 999");
    assert_eq!(why("beat-edit", &[s, ("beat", "1"), ("colour", "red")]), "beat-edit does not take colour");
    assert_eq!(why("no-such", &[]), "there is no command called no-such");
    why("show", &[("doc", "../../secrets")]);
    assert_eq!(why("script-delete", &[("script", "tram")]), "a script is named story/script, not tram");
    assert_eq!(why("script-delete", &[k, ("version", "1")]), "script-delete does not take version");
    assert_eq!(why("story-delete", &[("story", "tram/main")]), "a storyboard is named by its story id, not tram/main");
    assert_eq!(why("story-delete", &[("story", "nope")]), "there is no story called nope");
    for (name, more) in [("validate", None), ("backups", None), ("search", Some(("text", "a")))] {
        let args: Vec<_> = [("doc", "nope")].into_iter().chain(more).collect();
        assert_eq!(why(name, &args), "there is no document called nope");
    }

    let used = used.into_inner();
    assert!(commands().iter().all(|c| used.contains(c.name)), "a command has no test");
    assert_eq!(used.len(), 58);
}

/// Beats and scripts are separate documents: after the first draft, no command on one touches the other.
#[test]
fn beats_and_script_stay_separate() {
    let t = Temp::new("separate");
    let root = &t.0;
    let call = |name: &str, pairs: &[(&str, &str)]| run(root, name, &Args::of(pairs)).unwrap();
    let s = ("story", "a");
    let k = ("script", "a/main");
    call("story-new", &[("name", "A")]);
    call("beat-add", &[s, ("action", "One."), ("lines", "MIRA: Go")]);
    call("beat-add", &[s, ("action", "Two.")]);
    call("script-new", &[s, ("name", "Main")]);
    let read = |key| read_doc(root, key).unwrap();
    let script = read("a/main");
    call("beat-edit", &[s, ("beat", "1"), ("action", "Changed."), ("lines", "MIRA: Stop")]);
    call("beat-merge", &[s, ("beat", "2")]);
    assert_eq!(read("a/main"), script);
    let story = read("a");
    call("panel-edit", &[k, ("panel", "1.1"), ("text", "Other."), ("lines", "MIRA: Wait")]);
    call("panel-delete", &[k, ("panel", "1.2")]);
    assert_eq!(read("a"), story);
}

#[test]
fn json_arguments_keep_their_meaning() {
    let v = json!({"lines": ["A: one", "B: two"], "characters": ["x", "y"], "at": null, "line": 2, "silent": true, "notes": ""});
    let a = Args::from_json(&v).unwrap();
    let want = Args::of(&[("lines", "A: one\nB: two"), ("characters", "x, y"), ("line", "2"), ("silent", "true"), ("notes", "")]);
    assert_eq!(a.0, want.0);
    assert!(Args::from_json(&json!([1])).is_err());
}

#[test]
fn words_and_names_fill_arguments() {
    let words = |l: &[&str]| read_args(&command("beat-edit").unwrap(), &l.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let a = words(&["tram", "12", "--action", "--x", "--json", "{\"notes\": \"n\"}"]).unwrap();
    assert_eq!(a.0, Args::of(&[("story", "tram"), ("beat", "12"), ("action", "--x"), ("notes", "n")]).0);
    for bad in [&["--action"][..], &["--json", "{"], &["1", "2", "3", "4", "5", "6", "7", "8"]] {
        assert!(words(bad).is_err());
    }
}

#[test]
fn the_mcp_server_answers_and_stays_up() {
    let t = Temp::new("mcp");
    let mut input: Vec<u8> = vec![];
    input.extend(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2024-11-05\"}}\n");
    input.extend(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n\n");
    input.extend(b"\xff\xfe\n[1]\n{\"id\":2,\"method\":\"nope\"}\n{\"id\":\"p\",\"method\":\"ping\"}\n{\"id\":3,\"method\":\"tools/list\"}\n");
    input.extend(b"{\"id\":4,\"method\":\"tools/call\",\"params\":{\"name\":\"story-new\",\"arguments\":{\"name\":\"T\"}}}\n");
    input.extend(b"{\"id\":5,\"method\":\"tools/call\",\"params\":{\"name\":\"show\",\"arguments\":{\"doc\":\"none\"}}}\n");
    input.extend(b"{\"id\":6,\"method\":\"tools/call\",\"params\":{\"name\":\"info\"}}");
    let mut out = vec![];
    serve_mcp(&t.0, &input[..], &mut |a| {
        out.push(a);
        true
    })
    .unwrap();
    assert_eq!(out.len(), 9);
    assert_eq!(out[0]["result"]["protocolVersion"], "2024-11-05");
    assert!(out[1..3].iter().all(|a| a["error"]["code"] == -32700));
    assert_eq!(out[3]["error"]["code"], -32601);
    assert_eq!(out[4], json!({"jsonrpc": "2.0", "id": "p", "result": {}}));
    assert_eq!(out[5]["result"]["tools"].as_array().unwrap().len(), 58);
    assert_eq!(out[6]["result"]["isError"], false);
    assert_eq!(out[7]["result"]["isError"], true);
    assert!(out[8]["result"]["content"][0]["text"].as_str().unwrap().contains("\"doc\":\"t\""));
}

#[test]
fn a_cut_out_is_set_kept_with_versions_and_goes_with_its_picture() {
    let (t, io) = (Temp::new("cutout"), Temp::new("cutout-io"));
    let (root, io) = (&t.0, &io.0);
    let file = |n: &str, color: u8, alpha: u8| {
        let p = format!("{io}/{n}");
        image::RgbaImage::from_fn(8, 6, |x, _| image::Rgba([color, 0, 0, if x < 4 { alpha } else { 255 }])).save(&p).unwrap();
        p
    };
    let call = |name: &str, pairs: &[(&str, &str)]| run(root, name, &Args::of(pairs)).unwrap_or_else(|e| panic!("{name}: {}", e.0));
    call("story-new", &[("name", "Tram")]);
    call("beat-add", &[("story", "tram"), ("action", "A crash."), ("lines", "SFX: BOOM\nMIRA: Run.")]);
    call("script-new", &[("story", "tram"), ("name", "Main")]);
    let k = ("script", "tram/main");
    let on = ("panel", "1.1");
    let panel = || load_script(root, "tram/main").unwrap().panels[0].clone();

    call("panel-image", &[k, on, ("file", &file("a.png", 10, 255)), ("cutout", &file("cut.png", 20, 0))]);
    call("line-edit", &[k, on, ("line", "1"), ("behind", "true")]);
    assert!(run(root, "line-edit", &Args::of(&[k, on, ("line", "2"), ("behind", "true")])).is_err());
    let shown = call("show", &[("doc", "tram/main"), ("at", "1.1")])["text"].as_str().unwrap().to_string();
    assert!(shown.contains(&format!("cutout: {}", panel().cutout)) && shown.contains("BOOM {behind figure}"), "{shown}");
    call("script-version", &[k, ("name", "one")]);

    // The same picture again keeps the cut-out; another one takes it out and says so.
    assert!(call("panel-image", &[k, on, ("file", &format!("{io}/a.png"))])["note"].is_null() && !panel().cutout.is_empty());
    let gone = call("panel-image", &[k, on, ("file", &file("b.png", 30, 255))]);
    assert!(gone["note"].as_str().unwrap().contains("cut-out") && panel().cutout.is_empty());
    call("script-restore", &[k, ("version", "1")]);
    assert!(!panel().cutout.is_empty() && panel().lines[0].behind);
    call("panel-image", &[k, on, ("cutout", "")]);
    assert!(panel().cutout.is_empty() && !panel().image.is_empty());
    call("panel-image", &[k, on, ("cutout", &format!("{io}/cut.png"))]);
    assert!(!call("panel-image", &[k, on, ("file", "")])["note"].is_null() && panel().cutout.is_empty());
}
