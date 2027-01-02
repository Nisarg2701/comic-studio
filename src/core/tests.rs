use super::*;
use std::collections::HashMap;

pub const SMALL: &str = "# T: script\n\nIntro line.\n\n## ACT 1: ONE\n### PART 1: A\n\n238. She runs.\nMIRA: Go!\nSFX: BOOM\n\n239. MIRA (off): Now.\n\n240. Quiet.\n(silent)\n\n### PART 2: B\n\n241. End.\n(silent)\n\n## INTERLUDE\n\nI1. Dark.\n(silent)\n";

fn small() -> Story {
    story_from_md(SMALL, "t", "T")
}
fn sample_script() -> (Story, Script) {
    let st = small();
    let sc = script_from_story(&st, &mut Ids { state: 7 }, "main", "First", 2);
    (st, sc)
}
fn placed(l: Line, x: i64, y: i64) -> Line {
    Line { place: Some(Place::at(x, y)), ..l }
}

// ---- stories ----

#[test]
fn markdown_goes_in_and_out_unchanged() {
    let s = small();
    assert_eq!(s.numbers(), ["238", "239", "240", "241", "I1"]);
    assert_eq!(s.beats[1].action, "");
    assert_eq!(s.beats[1].lines[0], Line::new("MIRA", "off", "Now."));
    assert_eq!(story_to_md(&s), SMALL);
    assert_eq!(small(), s);
    assert_eq!(decode::<Story>(&encode(&s)).unwrap(), s);
}

#[test]
fn only_an_object_is_a_document_and_missing_fields_get_their_defaults() {
    assert!(decode::<Story>("[1, \"x\"]").is_err());
    let s: Script = decode(r#"{"id": "a", "story": "b", "pages": [{"id": "p"}], "panels": [{"id": "q", "page": "p"}], "new": 1}"#).unwrap();
    assert_eq!((s.format, s.pages[0].gutter.as_str(), s.panels[0].zoom), (1, "#ffffff", 100));
}

#[test]
fn adding_and_moving_beats_renumbers_the_rest() {
    let mut s = small();
    let id = s.add(&mut Ids { state: 1 }, Some(0), "");
    assert_eq!(s.beats[1].id, id);
    assert_eq!(s.numbers(), ["238", "239", "240", "241", "242", "I1"]);
    assert_eq!(s.shift(1, false), 0);
    assert_eq!(s.beats[0].id, id);
    s.move_after(0, 3);
    assert_eq!(s.beats[3].id, id);
    assert_eq!(s.beats[3].section, s.beats[2].section);
}

#[test]
fn a_beat_at_the_edge_of_a_part_crosses_into_the_next_one() {
    let mut s = small();
    let id = s.beats[2].id.clone();
    let j = s.shift(2, true);
    assert_eq!(s.beats[j].id, id);
    assert_eq!(s.beats[j].section, s.beats[3].section);
    assert_eq!(s.shift(4, true), 4);
}

#[test]
fn split_then_merge_gives_the_beat_back() {
    let mut s = small();
    let before = s.beats[0].clone();
    let id = s.split(&mut Ids { state: 1 }, 0, 3, 1);
    assert_eq!((s.beats[0].action.as_str(), s.beats[1].action.as_str()), ("She", "runs."));
    assert_eq!(s.beats[1].id, id);
    assert_eq!(s.beats[0].lines.len(), 1);
    s.merge_up(1).unwrap();
    assert_eq!(s.beats[0], before);
    assert!(s.merge_up(0).is_err());
}

#[test]
fn sections_can_be_added_and_removed_without_losing_beats() {
    let mut s = small();
    let id = s.section_at(&mut Ids { state: 1 }, 1, 3, "NEW");
    assert_eq!(s.beats.iter().map(|b| b.section == id).collect::<Vec<_>>(), [false, true, true, false, false]);
    s.drop_section(s.section_index(&id).unwrap()).unwrap();
    assert_eq!(story_to_md(&s), SMALL);
}

#[test]
fn words_ids_and_names() {
    assert_eq!(count_words("It's a  very, very small word -- yes."), 7);
    assert_eq!(slug("The Night's Tram #9!"), "the-nights-tram-9");
    assert!(valid_id("night-tram"));
    for bad in ["../x", "con", "", "com1", "-a", "A"] {
        assert!(!valid_id(bad), "{bad}");
    }
    assert_eq!(parse_line("Wait: this is not a name").who, "");
    assert_eq!(parse_line("MIRA (whisper): Hi: there").show(), "MIRA (whisper): Hi: there");
    // Same numbers as the first version of the app, so an import still gives the same ids.
    assert_eq!(Ids::of("a").state, 0xaf63dc4c8601ec8c);
}

// ---- scripts ----

#[test]
fn a_story_becomes_pages_that_break_at_sections() {
    let (st, sc) = sample_script();
    assert_eq!((sc.panels.len(), sc.pages.len()), (st.beats.len(), 4));
    assert_eq!(sc.panels_of(&sc.pages[0].id).len(), 2);
    assert_eq!(sc.pages[0].title, "PART 1: A");
    assert_eq!(sc.panels[0].beats[0], st.beats[0].id);
    assert_eq!(sc.find_panel("1.2"), Ok(1));
    for bad in ["9.9", "1.0", "0.1", "1.", ""] {
        assert!(sc.find_panel(bad).is_err(), "{bad}");
    }
}

#[test]
fn beats_and_script_are_separate_after_the_first_draft() {
    let (mut st, mut sc) = sample_script();
    let (beats, panels) = (st.clone(), sc.clone());
    sc.panels[0].text = "Something else.".into();
    sc.panels[0].lines.clear();
    assert_eq!(st, beats);
    let mut sc = panels.clone();
    st.beats[0].action = "Rewritten.".into();
    st.beats.remove(1);
    assert_eq!(sc, panels);
    // A panel whose beat is gone still works; it is only worth a look.
    sc.normalize();
    assert_eq!(sc, panels);
}

#[test]
fn grids_are_checked_and_laid_out() {
    assert_eq!(grid_fault("a a b / c d d", "1, 1", 4), None);
    assert!(grid_fault("a b / b a", "", 2).is_some());
    assert!(grid_fault("a a", "", 2).is_some());
    assert!(grid_fault("/", "", 1).is_some());
    let p = |g: &str, h: &str| Page { grid: g.into(), rh: h.into(), ..Page::new("p") };
    let c = layout(&p("a b / c c", "1, 3"), 3, 0.0, 0.0);
    assert_eq!(c[0], Cell { x: 0.0, y: 0.0, w: 0.5, h: 0.25 });
    assert_eq!(c[2], Cell { x: 0.0, y: 0.25, w: 1.0, h: 0.75 });
    for n in 1..14 {
        for (g, h) in grid_choices(n) {
            assert_eq!(grid_fault(&g, &h, n), None);
        }
        assert_eq!(layout(&p("junk", ""), n, 0.02, 0.02).len(), n);
    }
}

#[test]
fn panels_split_merge_move_and_keep_their_page() {
    let (_, mut sc) = sample_script();
    let id = sc.split_panel(&mut Ids { state: 9 }, 0, 3, 1);
    assert_eq!((&sc.panels[1].id, sc.panels[1].text.as_str(), sc.panels[1].lines[0].text.as_str()), (&id, "runs.", "BOOM"));
    sc.merge_panel(1).unwrap();
    assert_eq!(sc.panels[0].text, "She runs.");
    let j = sc.shift_panel(1, true);
    assert_eq!(sc.panels[j].page, sc.pages[1].id);
    let before = sc.panels.len();
    sc.move_page(0, 2);
    assert_eq!(sc.panels.len(), before);
    assert_eq!(sc.panels[0].page, sc.pages[0].id);
}

#[test]
fn crowded_balloons_are_flagged_sounds_are_not() {
    let mut sc = Script::new("s", "t", "");
    sc.pages.push(Page::new("p"));
    let many = "word ".repeat(30);
    sc.panels.push(Panel { lines: vec![Line::new("MIRA", "", &many), Line::new("SFX", "", &many)], ..Panel::new("q", "p") });
    let c = crowded(&sc);
    assert_eq!((c.len(), c[0].words), (1, 30));
}

#[test]
fn editing_dialogue_keeps_balloons_where_they_were() {
    let old = [placed(Line::new("A", "", "one"), 10, 20), placed(Line::new("B", "", "two"), 30, 40)];
    let l = reline(&old, "A: one\nC: new\nB: two");
    assert!(l[0].place.is_some() && l[1].place.is_none());
    assert_eq!(l[2].place, old[1].place);
    assert!(reline(&old, "A: one more")[0].place.is_some());
}

#[test]
fn comparing_finds_the_changed_lines_only() {
    let v = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
    let s: String = diff_lines(&v("a b c d"), &v("a x c d e"))
        .iter()
        .map(|l| {
            format!(
                "{}{}",
                match l.change {
                    Change::Same => " ",
                    Change::Added => "+",
                    Change::Removed => "-",
                },
                l.text
            )
        })
        .collect();
    assert_eq!(s, " a-b+x c d+e");
    assert!(diff_lines(&v("a a"), &v("a a a")).iter().filter(|l| l.change == Change::Added).count() == 1);
}

#[test]
fn page_one_stands_alone_on_the_right() {
    let (_, sc) = sample_script();
    assert_eq!(facing(&sc), [(None, Some(0)), (Some(1), Some(2)), (Some(3), None)]);
}

// ---- views, checks, sheets ----

#[test]
fn characters_are_found_by_speech_mention_and_by_hand() {
    let c = Character { aliases: vec!["The Conductor".into()], ..Character::new("mira", "Mira") };
    assert!(appears(&c, &[], &[Line::new("MIRA", "", "Hi")], ""));
    assert!(appears(&c, &[], &[], "Rain on mira's coat."));
    assert!(appears(&c, &[], &[], "the conductor waves"));
    assert!(appears(&c, &["mira".into()], &[], ""));
    assert!(!appears(&c, &[], &[], "Miracles happen"));
}

#[test]
fn a_sheet_goes_through_markdown() {
    let md = "# Mira: driver\n\n**Status:** draft\n\n## 1. Role\n\nDrives.\n\nFast.\n\n## 2. Look\n\nCoat.\n";
    let c = character_from_md(md, "mira", "Mira");
    assert_eq!((c.sections.len(), c.sections[0].text.as_str()), (2, "Drives.\n\nFast."));
    assert_eq!(character_to_md(&c), md);
}

#[test]
fn views_name_every_thing_by_id() {
    let (st, sc) = sample_script();
    let v = view_story(&st, &[], "");
    assert!(st.beats.iter().all(|b| v.contains(&format!("[{}]", b.id))));
    assert!(view_story(&st, &[], "240").starts_with("240. ["));
    let w = view_script(&sc, &number_map(&st), "");
    assert!(sc.panels.iter().all(|q| w.contains(&format!("[{}]", q.id))));
    assert!(view_script(&sc, &number_map(&st), "1.2").starts_with("Panel 1.2"));
}

#[test]
fn checks_find_what_would_trip_a_tool() {
    let (mut st, mut sc) = sample_script();
    assert!(check_script(&sc, &st, &[]).iter().all(|i| i.level != "error"));
    sc.pages[0].grid = "a".into();
    sc.panels[0].beats.push("b-gone".into());
    sc.panels[0].image = "0123456789abcdef.jpg".into();
    sc.panels[0].lines = vec![Line::new("MIRA", "", "Wait -- no")];
    assert!(check_script(&sc, &st, &[]).len() >= 4);
    assert!(has_dash("Wait \u{2014} no") && !has_dash("a well-known tram"));
    st.beats[0].section = "s-gone".into();
    assert_eq!(check_story(&st, &[])[0].level, "error");
    assert_eq!((hex_color("#ff8000"), hex_color("red"), hex_color("#+12345")), (Some(0xFF8000), None, None));
}

// ---- merging ----

fn merge_story(b: &Story, m: &Story, t: &Story) -> (Story, usize) {
    let v = |s: &Story| serde_json::to_value(s).unwrap();
    let r = merge(&v(b), &v(m), &v(t));
    (serde_json::from_value(r.value).unwrap(), r.clashes.len())
}

#[test]
fn edits_to_different_beats_and_fields_all_survive() {
    let b = small();
    let (mut m, mut t) = (b.clone(), b.clone());
    m.beats[0].action = "Mine.".into();
    t.beats[0].notes = "Theirs.".into();
    t.beats[2].action = "Also theirs.".into();
    let (s, clashes) = merge_story(&b, &m, &t);
    assert_eq!(clashes, 0);
    assert_eq!((s.beats[0].action.as_str(), s.beats[0].notes.as_str(), s.beats[2].action.as_str()), ("Mine.", "Theirs.", "Also theirs."));
}

#[test]
fn adding_moving_and_deleting_merge() {
    let b = small();
    let (mut m, mut t) = (b.clone(), b.clone());
    let mine = m.add(&mut Ids { state: 1 }, Some(0), "");
    let theirs = t.add(&mut Ids { state: 2 }, Some(3), "");
    let gone = t.beats.remove(2).id;
    let (s, clashes) = merge_story(&b, &m, &t);
    assert_eq!((clashes, &s.beats[1].id, s.beats.len()), (0, &mine, b.beats.len() + 1));
    assert!(s.beat_index(&theirs).is_some() && s.beat_index(&gone).is_none());
}

#[test]
fn the_same_field_changed_twice_keeps_mine_and_reports_theirs() {
    let b = small();
    let (mut m, mut t) = (b.clone(), b.clone());
    m.beats[0].action = "Mine.".into();
    t.beats[0].action = "Theirs.".into();
    let (s, clashes) = merge_story(&b, &m, &t);
    assert_eq!((clashes, s.beats[0].action.as_str()), (1, "Mine."));
}

#[test]
fn a_beat_deleted_on_one_side_and_edited_on_the_other_is_kept() {
    let b = small();
    let (mut m, mut t) = (b.clone(), b.clone());
    t.beats[1].action = "Edited.".into();
    let gone = m.beats.remove(1).id;
    assert!(merge_story(&b, &m, &t).0.beat_index(&gone).is_some());
    assert!(merge_story(&b, &t, &m).0.beat_index(&gone).is_some());
}

#[test]
fn a_script_as_lines_shows_every_field() {
    let mut s = Script { title: "Night Tram".into(), front: vec!["issue: 9".into()], back: vec!["# Cast".into()], ..Script::new("main", "t", "Main") };
    s.pages.push(Page { title: "Start".into(), grid: "a".into(), rh: "1".into(), ..Page::new("p") });
    let lines = vec![Line::new("MIRA", "whisper", "Hello?"), Line::new("NOTE", "", "keep it dark")];
    s.panels.push(Panel { shot: "Wide".into(), text: "A depot.".into(), beats: vec!["b-one".into(), "12b".into()], lines, ..Panel::new("q", "p") });
    let numbers = HashMap::from([("b-one".to_string(), "238".to_string())]);
    let want = "Night Tram|issue: 9|PAGE 1|Title: Start|Grid: a / rh 1||Panel 1|Shot: Wide|Beats: 238, 12b|A depot.||MIRA: (whisper)|  Hello?|Note: keep it dark||# Cast";
    assert_eq!(script_lines(&s, &numbers).join("|").replace("a | rh", "a / rh"), want);
}

// ---- drawing ----

#[test]
fn shapes_are_filled_with_smooth_edges_and_holes_stay_open() {
    let mut c = Canvas::new(8, 8, 0);
    c.fill(&[vec![(1.0, 1.0), (7.0, 1.0), (7.0, 7.0), (1.0, 7.0)], vec![(3.0, 3.0), (3.0, 5.0), (5.0, 5.0), (5.0, 3.0)]], 0xFFFFFF);
    assert_eq!((c.px[0], c.px[(4 * 8 + 4) * 4]), (0, 0));
    assert!(c.px[(8 + 1) * 4] > 250);
    let mut d = Canvas::new(4, 4, 0);
    d.fill(&[vec![(0.0, 0.0), (1.5, 0.0), (1.5, 4.0), (0.0, 4.0)]], 0xFFFFFF);
    assert!((111..140).contains(&d.px[4]));
    d.fill(&[vec![(-50.0, -50.0), (90.0, -50.0), (90.0, 90.0)]], 0xFF0000);
    // A shape far larger than the page still covers it, and one beside the page leaves it alone.
    assert_eq!(d.px[12..15], [255, 0, 0]);
    let was = d.px.clone();
    for y in [-9.0, 4.0] {
        d.fill(&[vec![(0.0, y), (4.0, y), (4.0, y + 5.0), (0.0, y + 5.0)]], 0x00FF00);
    }
    assert_eq!(d.px, was);
}

#[test]
fn hindi_and_gujarati_letters_join_and_stay_whole() {
    let spares = ["Baloo2", "BalooBhai2"].map(|n| Spare::open(std::fs::read(format!("fonts/{n}-Bold.ttf")).unwrap(), 0).unwrap());
    let plain = Ttf::open(std::fs::read("fonts/ComicNeue-Bold.ttf").unwrap()).unwrap();
    let f = plain.clone().with(&spares.into());
    // Joined letters are narrower than the same ones side by side.
    for (joined, apart) in [("क्ष", ["क", "ष"]), ("ક્ષ", ["ક", "ષ"])] {
        assert!(f.width(joined) < 0.9 * (f.width(apart[0]) + f.width(apart[1])), "{joined}");
    }
    // The short i is typed after its letter and drawn before it, so it is not the letter with something added behind.
    assert_ne!(f.shapes("कि", 0.0, 0.0, 40.0)[0], f.shapes("क", 0.0, 0.0, 40.0)[0]);
    // English is as before, alone and beside Hindi.
    assert_eq!(f.shapes("Go!", 3.0, 9.0, 40.0), plain.shapes("Go!", 3.0, 9.0, 40.0));
    assert!((f.width("Go क्या OK") - f.width("Go ") - f.width("क्या") - f.width(" OK")).abs() < 1e-9);
    let (marks, ..) = strung("बिजली!", &Design::new("d", "sound", "t"), 100.0, &|t, _| f.width(t));
    assert_eq!(marks.iter().map(|m| m.ch.as_str()).collect::<Vec<_>>(), ["बि", "ज", "ली", "!"]);
    // A script PDF draws the words instead of question marks.
    let mut s = small();
    s.intro = "Go क्या".into();
    let pdf = |f| String::from_utf8_lossy(&pdf_story(&s, f)).into_owned();
    assert!(pdf(None).contains("(Go ????)"));
    assert!(pdf(Some(Fonts(vec![f]))).contains("(Go ) Tj"));
}

#[test]
fn a_damaged_font_never_crashes() {
    assert!(Ttf::open(vec![0, 1, 0, 0, 0, 255]).is_none());
    let good = std::fs::read("fonts/ComicNeue-Bold.ttf").unwrap();
    assert!(Ttf::open(good.clone()).unwrap().width("Hello") > 1.0);
    for seed in 0..40u64 {
        let mut b = good.clone();
        let mut ids = Ids { state: seed };
        for _ in 0..200 {
            ids.next("x");
            let at = (ids.state >> 20) as usize % b.len();
            b[at] = ids.state as u8;
        }
        if let Some(f) = Ttf::open(b) {
            f.shapes("Hello there, Mira", 0.0, 0.0, 40.0);
        }
    }
}

#[test]
fn balloons_hold_their_words_and_chains_tuck_under() {
    let half = |s: &str, _: Face| s.len() as f64 * 0.5;
    let r = Cell { x: 0.0, y: 0.0, w: 1000.0, h: 1000.0 };
    let mut lines = vec![
        Line::new("MIRA", "", "Hello there, last tram of the night, mind the step"),
        Line::new("MIRA", "", "Go on"),
        Line::new("SFX", "", "DING"),
        Line::new("NOTE", "", "dark"),
    ];
    let ls = letters(&lines, r, &[], &half);
    assert_eq!(ls.iter().map(|l| l.kind).collect::<Vec<_>>(), [LetterKind::Balloon, LetterKind::Balloon, LetterKind::Sound]);
    assert!(ls[0].rows.len() > 1);
    lines[1].place = Some(chained_place(&lines, 1, r, &[], &half));
    let l = letters(&lines, r, &[], &half);
    assert_eq!(l[1].joins, Some(0));
    assert!(l[1].y - l[0].y < l[1].ry + l[0].ry);
    assert!(l[1].y - l[1].ry > l[0].y + l[0].rows.len() as f64 * l[0].lead / 2.0 - 2.0);
    lines[0].place = Some(Place { size: 160, ..Place::at(0, 0) });
    let edge = &letters(&lines, r, &[], &half)[0];
    assert!(edge.x - edge.rx > 0.0 && edge.y - edge.ry > 0.0);
}

#[test]
fn a_balloon_has_no_one_or_several_tails() {
    let half = |s: &str, _: Face| s.len() as f64 * 0.5;
    let r = Cell { x: 0.0, y: 0.0, w: 1000.0, h: 1000.0 };
    let mut lines = vec![Line::new("TWINS", "", "At once")];
    let tips = |lines: &[Line]| letters(lines, r, &[], &half)[0].tips.clone();
    assert_eq!(tips(&lines).len(), 1, "an untouched balloon keeps its own tail");

    // A line with one tail is written as it always was.
    let old = r#"{"x":500,"y":200,"size":100,"tail":"point","tip_x":100,"tip_y":900,"chain":false}"#;
    let mut p: Place = decode(old).unwrap();
    assert_eq!((p.tails(), encode(&p).as_str()), (1, old));

    p.aim(1, [500, 900]);
    p.aim(2, [900, 900]);
    lines[0].place = Some(p.clone());
    assert_eq!(tips(&lines), [(100.0, 900.0), (500.0, 900.0), (900.0, 900.0)]);
    // Moving the balloon leaves every tip where it was put.
    (p.x, p.y, p.size) = (300, 400, 140);
    lines[0].place = Some(p.clone());
    assert_eq!(tips(&lines), [(100.0, 900.0), (500.0, 900.0), (900.0, 900.0)]);

    p.remove_tail(1);
    assert_eq!((p.tails(), p.tip_x, p.more.clone()), (2, 100, vec![[900, 900]]));
    p.remove_tail(9);
    p.remove_tail(0);
    assert_eq!((p.tails(), p.tip_x, p.more.len()), (1, 900, 0));
    p.remove_tail(0);
    lines[0].place = Some(p.clone());
    assert!(p.tails() == 0 && tips(&lines).is_empty());

    // Added beside an automatic tail, which goes on following the balloon.
    let mut p = Place::at(500, 200);
    p.aim(p.tails(), [900, 900]);
    lines[0].place = Some(p);
    assert_eq!((tips(&lines).len(), lines[0].place.as_ref().unwrap().tail.as_str()), (2, "auto"));
}

#[test]
fn a_voice_from_off_the_panel_turns_its_tail_inward() {
    let half = |s: &str, _: Face| s.len() as f64 * 0.5;
    let r = Cell { x: 100.0, y: 0.0, w: 1000.0, h: 1000.0 };
    let one = |how: &str, place: Option<Place>| letters(&[Line { place, ..Line::new("MIRA", how, "Wait") }], r, &[], &half).remove(0);
    for how in ["off", "OFF", "off-screen", "offscreen", "O.S."] {
        let l = one(how, None);
        assert!(l.inward && l.tips[0].0 > l.x - l.rx && l.tips[0].0 < l.x, "{how}: notched on the left");
        assert!((l.x - l.rx - r.x - 70.0).abs() < 1.0, "{how}: waits by the border");
        let o = l.bitten(ellipse(l.x, l.y, l.rx, l.ry));
        assert!(o.contains(&l.tips[0]) && o.len() < 72);
    }
    // A balloon on the right is notched on the right, where it was put.
    let l = one("off", Some(Place::at(800, 500)));
    assert!(l.x == 900.0 && l.tips[0].0 > l.x);
    // A tail aimed by hand is an ordinary one, and a word that only starts like "off" is not it.
    let mut p = Place::at(800, 500);
    p.aim(0, [500, 900]);
    let aimed = one("off", Some(p));
    assert!(!aimed.inward && aimed.tips == [(600.0, 900.0)]);
    assert!(!one("offended", None).inward);
}

#[test]
fn a_sound_and_a_balloon_are_designed_for_their_scene() {
    let night = Scene { back: 0x141A3A, accent: Some(0xC42B30) };
    let day = Scene { back: 0xF4F1E6, accent: None };
    let sfx = |t: &str| Line::new("SFX", "", t);
    for (words, shape) in [("BOOM", "shake"), ("DING DING", "arc"), ("SPLASH", "wave"), ("KSSSHH", "straight")] {
        for scene in [Some(night), Some(day), None] {
            let d = scene_design(&sfx(words), "", scene).unwrap();
            assert_eq!(d.shape, shape, "{words}");
            // Letters can be read against their outline whatever the art is.
            assert!(contrast(d.color("letters").unwrap(), d.color("edge").unwrap()) >= 3.0, "{words} {d:?}");
        }
    }
    let far = scene_design(&sfx("DING"), "", Some(night)).unwrap();
    assert_ne!(far.letters, scene_design(&sfx("DING"), "", Some(day)).unwrap().letters, "the art decides the colour");
    let fx = |w: &str, text: &str| scene_design(&sfx(w), text, Some(day)).unwrap().effect;
    for (w, text, want) in [
        ("BOOM", "", "fire"),
        ("ZAP", "", "lightning"),
        ("KRAKOOM", "Lightning strikes.", "lightning"),
        ("CRASH", "", "crack"),
        ("KRSSH", "The ice gives way.", "ice"),
        ("UNGH", "The train waits.", ""),
    ] {
        assert_eq!(fx(w, text), want, "{w} {text}");
    }
    // The action decides when the letters say nothing.
    assert_eq!(scene_design(&sfx("UNGH"), "He crashes into the wall.", None).unwrap().shape, "shake");
    let say = |how: &str, t: &str| scene_design(&Line::new("MIRA", how, t), "", None).map(|d| d.shape);
    assert_eq!(say("thinks", "Odd.").as_deref(), Some("cloud"));
    assert_eq!(say("whispers", "Odd.").as_deref(), Some("whisper"));
    assert_eq!(say("", "STOP IT!").as_deref(), Some("burst"));
    assert_eq!(say("", "It is a timetable."), None);
    assert_eq!(scene_design(&Line::new("CAPTION", "", "Later."), "", None), None);
}

#[test]
fn designs_are_kept_once_and_leave_no_trace_when_deleted() {
    let (_, mut s) = sample_script();
    let plain = encode(&s);
    assert!(!plain.contains("design"), "a script without designs is written as before");
    let mut ids = Ids { state: 9 };
    let a = s.keep_design(&mut ids, Design::new("", "sound", "BOOM"));
    assert_eq!(s.keep_design(&mut ids, Design::new("", "sound", "POW")), a);
    let b = s.keep_design(&mut ids, Design { size: 150, ..Design::new("", "sound", "BOOM") });
    assert_eq!(s.design(&b).unwrap().name, "BOOM 2");
    s.panels[0].lines = vec![Line { design: a.clone(), ..Line::new("SFX", "", "BOOM") }];
    let l = reline(&s.panels[0].lines, "SFX: BAM");
    assert_eq!(l[0].design, a, "new words keep the design");
    assert!(reline(&s.panels[0].lines, "MIRA: Bam")[0].design.is_empty());
    s.drop_design(&a);
    s.drop_design(&b);
    assert!(s.panels[0].lines[0].design.is_empty());
    let mut d = Design::new("d", "balloon", "x");
    assert!(d.set("shape", "arc").is_err() && d.set("size", "9999").is_err() && d.set("edge", "red").is_err());
    assert!(d.set("effect", "fire").is_err(), "effects are for sounds");
    let mut boom = Design::new("d", "sound", "x");
    assert!(boom.set("effect", "lava").is_err() && boom.set("effect", "fire").is_ok() && boom.power == 100);
    assert!(boom.set("effect", "none").is_ok() && boom.effect.is_empty() && boom.color("spark").is_none());
    assert!(d.set("shape", "cloud").is_ok() && d.set("edge", "#ff0000").is_ok() && d.set("edge", "").is_ok());
}

#[test]
fn a_design_with_wild_numbers_still_has_a_shape() {
    let r = Cell { x: 0.0, y: 0.0, w: 900.0, h: 700.0 };
    let half = |t: &str, _: Face| t.len() as f64 * 0.5;
    for kind in ["sound", "balloon"] {
        for n in [i64::MIN, -1, 0, i64::MAX] {
            for shape in SOUND_SHAPES.iter().chain(&BALLOON_SHAPES).chain(&["nonsense"]) {
                let mut d = Design { shape: shape.to_string(), letters: "red".into(), ..Design::new("d", kind, "") };
                NUMBERS.iter().for_each(|x| *d.number(x.0).unwrap() = n);
                if kind == "sound" {
                    for x in EFFECTS.iter().chain(&["nonsense"]) {
                        d.effect = x.to_string();
                        let line = Line { design: "d".into(), ..Line::new("SFX", "", "B!") };
                        let l = letters(&[line], r, std::slice::from_ref(&d), &half).remove(0);
                        let all = effect(&l, l.look.as_ref().unwrap(), &half);
                        // The rest is drawn point by point, in `Surface`.
                        let shapes = ["fire", "blast", "lightning", "dust", "wind", "ice", "drip", "crack", "stone", "metal", "glow", "magic", "rings"];
                        assert_eq!(!all.is_empty(), shapes.contains(x), "{x}");
                        assert!(all.iter().flat_map(|a| &a.loops).flatten().all(|p| p.0.is_finite() && p.1.is_finite() && p.0.abs() < 50000.0), "{x} {n}");
                    }
                    d.effect.clear();
                }
                let line = Line { design: "d".into(), ..Line::new(if kind == "sound" { "SFX" } else { "MIRA" }, "", "B") };
                let l = letters(&[line], r, &[d], &half).remove(0);
                assert!(l.rx > 0.0 && l.ry > 0.0 && l.rx < 5000.0 && l.ry < 5000.0, "{l:?}");
                assert!(l.rim(l.look.as_ref().unwrap()).iter().flatten().all(|p| p.0.is_finite() && p.1.is_finite()));
            }
        }
    }
}

#[test]
fn a_cover_fills_the_page_and_an_inset_sits_over_it() {
    let p = |book: &str, grid: &str| Page { book: book.into(), grid: grid.into(), ..Page::new("p") };
    assert_eq!(page_boxes(&p("cover | bleed | label C", "a"), 1), [Cell { x: 0.0, y: 0.0, w: PAGE_W, h: PAGE_H }]);
    let with = page_boxes(&p("inset", "a a / b c"), 4);
    assert_eq!(with[..3], page_boxes(&p("", "a a / b c"), 3)[..]);
    assert!(with[3].x > with[2].x && with[3].w < with[2].w && with[3].x + with[3].w < with[2].x + with[2].w);
}

#[test]
fn a_sparkle_is_found_and_painted_out() {
    let paper = image::Rgb([70, 90, 80]);
    let mut p = image::RgbImage::from_pixel(600, 400, paper);
    let clean = p.clone();
    assert!(!find_stars(&p, &[[0, 0, 1000, 1000]]).on.contains(&true));
    // A star with thin points, as image tools draw it.
    for (x, y, c) in p.enumerate_pixels_mut() {
        let (dx, dy) = ((x as f64 - 540.0).abs(), (y as f64 - 340.0).abs());
        if dx.powf(0.8) + dy.powf(0.8) <= 14f64.powf(0.8) {
            *c = image::Rgb([190, 195, 192]);
        }
    }
    let (m, at) = keep_patches(&find_stars(&p, &[[780, 700, 1000, 1000]]), &[]);
    assert_eq!(at.len(), 1);
    assert!(at[0][0] < 530 && at[0][2] > 550, "{at:?}");
    let same = |a: &image::RgbImage| a.iter().zip(clean.iter()).all(|(a, b)| a.abs_diff(*b) <= 1);
    assert!(same(&inpaint(&p, &m, 7)));
    assert!(!keep_patches(&m, &[2]).0.on.contains(&true));
    // By hand, over the edge of the picture as well.
    assert!(same(&inpaint(&p, &mark(600, 400, &[[540, 340, 18]], &[[595, 395, 700, 700]]), 9)));
    // A picture that is all mark, or a single dot, has nothing to copy from but must not fail.
    for (w, h) in [(1, 1), (5, 3)] {
        let p = image::RgbImage::from_pixel(w, h, paper);
        let m = mark(w as usize, h as usize, &[], &[[-9, -9, 99, 99]]);
        regrid(&p, &m, &mut inpaint(&p, &m, 9));
        find_stars(&p, &[[0, 0, 1000, 1000]]);
    }
}

#[test]
fn words_follow_a_gold_band() {
    let dark = image::Rgb([20, 20, 30]);
    let p = image::RgbImage::from_fn(300, 200, |x, y| if (20..280).contains(&x) && (80..120).contains(&y) { image::Rgb([250, 190, 60]) } else { dark });
    let out = letter_band(&p, &[1.0; 40 * 10], 40, [0, 0, 300, 200], 0.6).unwrap();
    assert!(out.get_pixel(150, 100)[0] < 90, "no ink on the band");
    assert_eq!(out.get_pixel(150, 20), &dark);
    assert!(letter_band(&p, &[1.0; 4], 2, [0, 0, 300, 60], 0.6).is_err(), "there is no band up there");
    assert!(letter_band(&p, &[0.0; 4], 2, [0, 0, 300, 200], 0.6).is_err(), "there are no words");
}

#[test]
fn a_character_sheet_reads_as_a_page() {
    let one = |t: &str, s: Style| vec![(t.to_string(), s)];
    let text = "### Now\n**[P #1]** Tall, *not* old.\n\n\n- one\n  - two\n3. three\n\n| Who | Now |\n|---|:-:|\n| **Mira** | a | more |\n| Tam |\nafter";
    let want = vec![
        Block::Head(one("Now", Style::Plain)),
        Block::Text(vec![("P #1".into(), Style::Mark), (" Tall, ".into(), Style::Plain), ("not".into(), Style::Italic), (" old.".into(), Style::Plain)]),
        Block::Gap,
        Block::Item(String::new(), 0, one("one", Style::Plain)),
        Block::Item(String::new(), 1, one("two", Style::Plain)),
        Block::Item("3.".into(), 0, one("three", Style::Plain)),
        Block::Gap,
        Block::Table(vec![
            vec![one("Who", Style::Plain), one("Now", Style::Plain), vec![]],
            vec![one("Mira", Style::Bold), one("a", Style::Plain), one("more", Style::Plain)],
            vec![one("Tam", Style::Plain), vec![], vec![]],
        ]),
        Block::Text(one("after", Style::Plain)),
    ];
    assert_eq!(blocks(text), want);
    // Signs that mark nothing stay as they were typed, and no text is lost.
    for plain in ["2 * 3 * 4", "a_b_c", "**", "****", "*", "`", "a ** b", "| no table", "5.5 km", "\u{0a97}*", "[P]"] {
        let all: String = runs(plain).into_iter().map(|r| r.0).collect();
        assert_eq!(all, plain);
    }
}
