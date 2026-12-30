//! The window's logic, then the whole window drawn without a screen.

use super::draw::Shots;
use super::state::*;
use super::widgets;
use crate::core::*;
use crate::store::tests::{Temp, all_files};
use crate::store::*;
use eframe::egui;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2};

/// Ctrl as Windows sends it.
const CTRL: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: true };
const TWO: &str = "# T: script\n\n## ACT 1: ONE\n\n1. She runs.\nMIRA: Go!\n\n2. He waits.\n(silent)\n";

fn opened<T: serde::Serialize>(key: &str, x: &T) -> Open {
    Open { key: key.into(), base: encode(x), stamp: 1, ..Open::default() }
}

fn studio() -> State {
    let mut s = State { seed: 7, root: "x".into(), ..State::default() };
    s.story = story_from_md(TWO, "t", "T");
    s.story_file = opened("t", &s.story);
    let q1 = Panel { text: "She runs.".into(), lines: vec![Line::new("MIRA", "", "Go!")], ..Panel::new("q1", "p1") };
    let q2 = Panel { text: "He waits.".into(), ..Panel::new("q2", "p1") };
    s.script = Script { pages: vec![Page::new("p1")], panels: vec![q1, q2], ..Script::new("main", "t", "Main") };
    s.script_file = opened("t/main", &s.script);
    s.settle();
    s
}

fn type_in(s: &mut State, more: &str) {
    let text = format!("{}{more}", s.ed.text);
    let n = text.len();
    s.typed(text, n);
}

#[test]
fn typing_is_one_undo_step_and_marks_the_file_for_saving() {
    let mut s = studio();
    s.edit(spot("beat.action", &s.story.beats[0].id.clone()));
    for t in ["N", "o", "w"] {
        type_in(&mut s, t);
    }
    assert!(s.story.beats[0].action.ends_with("Now"));
    assert!(s.story_file.dirty);
    assert_eq!(s.undo.len(), 1);
    s.step(true);
    assert_eq!(s.story.beats[0].action, "She runs.");
    assert_eq!(s.ed.text, "She runs.");
    s.step(false);
    assert!(s.story.beats[0].action.ends_with("Now"));
}

#[test]
fn someone_elses_change_arrives_while_a_sentence_is_being_typed() {
    let mut s = studio();
    let mut theirs = s.story.clone();
    theirs.beats[1].action = "He leaves.".into();
    s.edit(spot("beat.action", &s.story.beats[0].id.clone()));
    type_in(&mut s, " Fast");
    let now = rebase(&s.story_file.base.clone(), &s.text_of(Kind::Story), &encode(&theirs));
    assert!(s.put_doc(Kind::Story, &now));
    assert_eq!(s.story.beats[1].action, "He leaves.");
    assert_eq!((s.ed.text.as_str(), s.ed.caret), ("She runs. Fast", 14));
}

#[test]
fn beats_are_added_split_and_merged() {
    let mut s = studio();
    s.beat = s.story.beats[0].id.clone();
    s.beat_do("add");
    assert_eq!(s.story.beats.len(), 3);
    assert_eq!(s.beat, s.story.beats[1].id);
    s.step(true);
    assert_eq!(s.story.beats.len(), 2);
    s.beat = s.story.beats[0].id.clone();
    s.edit(spot("beat.action", &s.beat.clone()));
    s.ed.caret = 3;
    s.beat_do("split");
    assert_eq!((s.story.beats[0].action.as_str(), s.story.beats[1].action.as_str()), ("She", "runs."));
    s.beat_do("merge");
    assert_eq!(s.story.beats.len(), 2);
}

#[test]
fn changing_the_beats_leaves_the_script_alone_and_the_other_way_round() {
    let mut s = studio();
    let (story, script) = (s.text_of(Kind::Story), s.text_of(Kind::Script));
    s.edit(spot("beat.action", &s.story.beats[0].id.clone()));
    type_in(&mut s, " Faster.");
    s.beat_do("add");
    assert_eq!(s.text_of(Kind::Script), script);
    assert!(!s.script_file.dirty);
    let changed = s.text_of(Kind::Story);
    assert_ne!(changed, story);
    s.edit(spot("panel.text", "q1"));
    type_in(&mut s, " Slower.");
    s.panel = "q2".into();
    s.panel_do("delete");
    assert_eq!(s.text_of(Kind::Story), changed);
}

#[test]
fn a_balloon_is_added_sized_and_deleted() {
    let mut s = studio();
    s.screen = Screen::Boards;
    s.panel = "q2".into();
    s.line_do("add");
    assert_eq!((s.script.panels[1].lines.len(), s.line), (1, Some(0)));
    s.size(150);
    assert_eq!(place_of(&s.script.panels[1].lines, 0).size, 150);
    s.line_do("delete");
    assert!(s.script.panels[1].lines.is_empty());
}

#[test]
fn a_time_is_told_as_how_long_ago() {
    let t = 1769904000; // 2026-02-01 00:00:00 UTC
    for (saved, later, says) in [
        ("2026-02-01 00.00.00", 10, "just now"),
        ("2026-02-01 00.00.00", 600, "10 minutes ago"),
        ("2026-02-01 00:00:00", 7200, "2 hours ago"),
        ("2026-02-01 00.00.00", 86400 * 5, "5 days ago"),
        ("2026-02-01 00:00", 7200, "2 hours ago"),
        ("", 0, ""),
    ] {
        assert_eq!(ago(saved, t + later), says);
    }
}

// ---- the window, without a screen ----

struct Screenless {
    ctx: egui::Context,
    s: State,
    shots: Shots,
    time: f64,
    /// Every named thing on the screen and where it is, from the accessibility tree.
    seen: Vec<(String, Rect)>,
}

impl Screenless {
    fn open(root: &str) -> Screenless {
        let ctx = egui::Context::default();
        widgets::set_style(&ctx);
        ctx.enable_accesskit();
        let mut s = State { seed: 9, ..State::default() };
        s.fonts = load_fonts(&format!("{}/fonts", env!("CARGO_MANIFEST_DIR")), "C:/Windows/Fonts").ok().map(Into::into);
        if !root.is_empty() {
            s.open_root(root);
        }
        let mut w = Screenless { ctx, s, shots: Shots::default(), time: 0.0, seen: vec![] };
        w.frame(vec![]);
        w.frame(vec![]);
        w
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.05;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1360.0, 820.0))),
            time: Some(self.time),
            events,
            focused: true,
            ..Default::default()
        };
        let (s, shots) = (&mut self.s, &mut self.shots);
        let mut out = self.ctx.clone().run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            widgets::keys(s, &ctx);
            if ctx.input(|i| !i.pointer.any_down()) {
                s.arrive();
            }
            super::draw::draw(ui, s, shots);
            for job in std::mem::take(&mut s.todo) {
                s.do_job(job, &ctx);
            }
            if s.agent && s.agent_rev != s.rev {
                s.read_agent();
            }
        });
        out.textures_delta.clear();
        self.seen.clear();
        for (_, n) in out.platform_output.accesskit_update.into_iter().flat_map(|u| u.nodes) {
            if let (Some(name), Some(b)) = (n.label().or(n.value()), n.bounds()) {
                self.seen.push((name.into(), Rect::from_min_max(pos2(b.x0 as f32, b.y0 as f32), pos2(b.x1 as f32, b.y1 as f32))));
            }
        }
    }

    fn find(&self, name: &str) -> Pos2 {
        let hit = self.seen.iter().find(|(n, _)| n == name);
        hit.unwrap_or_else(|| panic!("{name} is not on the screen: {:?}", self.seen.iter().map(|x| &x.0).collect::<Vec<_>>())).1.center()
    }

    fn press(&mut self, pos: Pos2, pressed: bool) {
        self.frame(vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
    }

    fn click(&mut self, name: &str) {
        let p = self.find(name);
        self.time += 1.0;
        self.press(p, true);
        self.press(p, false);
        self.frame(vec![]);
        self.frame(vec![]);
    }

    fn write(&mut self, t: &str) {
        self.frame(vec![Event::Text(t.into())]);
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
        }
        self.frame(vec![]);
    }
}

const SAMPLE: &str = include_str!("../../sample/night-tram.md");

fn sample(name: &str) -> Temp {
    let t = Temp::new(name);
    let story = story_from_md(SAMPLE, "night-tram", "Night Tram");
    create(&t.0, "night-tram", &story).unwrap();
    let mut ids = Ids { state: 5 };
    create(&t.0, "night-tram/main", &script_from_story(&story, &mut ids, "main", "Main", 5)).unwrap();
    create(&t.0, "@mira", &Character::new("mira", "Mira")).unwrap();
    t
}

#[test]
fn every_screen_draws_for_people_and_agents() {
    let t = sample("screens");
    let mut w = Screenless::open(&t.0);
    for name in ["Beats", "Script", "Boards", "Designs", "Table read", "Notes", "Versions", "Characters", "Find", "Settings"] {
        w.click(name);
        assert!(!w.s.bad, "{name}: {}", w.s.note);
        w.click("Agent");
        assert!(w.s.agent_command.starts_with("comic "), "{name}");
        assert!(!w.s.agent_text.contains("\"ok\": false"), "{name}: {}", w.s.agent_text);
        w.click("Human");
    }
}

#[test]
fn a_person_types_a_beat_and_it_is_saved() {
    let t = sample("typing");
    let mut w = Screenless::open(&t.0);
    w.key(Key::N, CTRL);
    w.write("Rain stops.");
    w.key(Key::Tab, Modifiers::NONE);
    w.write("MIRA: Oh.");
    let i = w.s.story.beat_index(&w.s.beat).unwrap();
    let b = w.s.story.beats[i].clone();
    assert_eq!((b.action.as_str(), show_lines(&b.lines).as_str()), ("Rain stops.", "MIRA: Oh."));
    w.s.sync();
    w.s.sync();
    assert_eq!(load_story(&t.0, "night-tram").unwrap().beats[i], b);
    // The script was made from the beats once, and stays as it is.
    assert!(!read_doc(&t.0, "night-tram/main").unwrap().contains("Rain stops."));
    for _ in 0..3 {
        w.key(Key::Z, CTRL);
    }
    assert_eq!(w.s.story.beats.len(), story_from_md(SAMPLE, "x", "x").beats.len());
    w.key(Key::Y, CTRL);
    assert_eq!(w.s.story.beats.len(), story_from_md(SAMPLE, "x", "x").beats.len() + 1);
}

#[test]
fn a_beat_is_split_where_the_caret_was_when_the_button_is_pressed() {
    let t = sample("splitting");
    let mut w = Screenless::open(&t.0);
    w.click("Beat 1");
    let id = w.s.beat.clone();
    let i = w.s.story.beat_index(&id).unwrap();
    w.s.edit(spot("beat.action", &id));
    w.frame(vec![]);
    w.frame(vec![]);
    w.key(Key::Home, CTRL);
    for _ in 0..6 {
        w.key(Key::ArrowRight, Modifiers::NONE);
    }
    let whole = w.s.story.beats[i].action.clone();
    w.click("Split here");
    assert_eq!(w.s.story.beats[i].action, whole[..6].trim());
    assert_eq!(w.s.story.beats[i + 1].action, whole[6..].trim());
}

#[test]
fn a_balloon_and_a_pencil_follow_the_mouse() {
    let t = sample("boards");
    let mut w = Screenless::open(&t.0);
    w.click("Boards");
    let q = w.s.script.panels.iter().position(|q| q.lines.iter().any(Line::is_speech)).unwrap();
    let l = w.s.letters_of(q)[0].clone();
    let page = w.seen.iter().find(|(n, _)| n == "Page 1").unwrap().1;
    let k = page.width() as f64 / PAGE_W;
    let at = |x: f64, y: f64| page.min + egui::vec2((x * k) as f32, (y * k) as f32);
    w.press(at(l.x, l.y), true);
    assert_eq!((w.s.panel.clone(), w.s.line), (w.s.script.panels[q].id.clone(), Some(l.line)));
    w.frame(vec![Event::PointerMoved(at(l.x + 60.0, l.y + 40.0))]);
    w.press(at(l.x + 60.0, l.y + 40.0), false);
    let now = w.s.letters_of(q)[0].clone();
    assert!((now.x - l.x - 60.0).abs() < 3.0 && (now.y - l.y - 40.0).abs() < 3.0, "{} {} then {} {}", l.x, l.y, now.x, now.y);
    w.key(Key::Z, CTRL);
    assert!((w.s.letters_of(q)[0].x - l.x).abs() < 0.1);

    w.click("Pencil");
    let b = w.s.box_of(q).unwrap();
    w.press(at(b.x + 50.0, b.y + 50.0), true);
    w.frame((1..20).map(|n| Event::PointerMoved(at(b.x + 50.0 + n as f64 * 10.0, b.y + 60.0))).collect());
    w.press(at(b.x + 260.0, b.y + 60.0), false);
    assert_eq!(w.s.script.panels[q].sketch.len(), 1);
    assert!(w.s.script.panels[q].sketch[0].points.len() > 20);
}

#[test]
fn tails_are_added_dragged_and_removed_one_at_a_time() {
    let t = sample("tails");
    let mut w = Screenless::open(&t.0);
    w.click("Boards");
    let q = w.s.script.panels.iter().position(|q| q.lines.iter().any(Line::is_speech)).unwrap();
    let k_line = w.s.letters_of(q).iter().find(|l| l.kind == LetterKind::Balloon).unwrap().line;
    (w.s.panel, w.s.line) = (w.s.script.panels[q].id.clone(), Some(k_line));
    w.frame(vec![]);
    w.frame(vec![]);
    let tips = |w: &Screenless| w.s.letters_of(q).into_iter().find(|l| l.line == k_line).unwrap().tips;
    let first = tips(&w);
    w.click("Add tail");
    w.click("Add tail");
    let three = tips(&w);
    assert_eq!((three.len(), three[0]), (3, first[0]));
    assert!((three[1].0 - three[2].0).hypot(three[1].1 - three[2].1) > 30.0, "{three:?}");

    // The second dot is dragged and the others stay.
    let page = w.seen.iter().find(|(n, _)| n == "Page 1").unwrap().1;
    let k = page.width() as f64 / PAGE_W;
    let at = |(x, y): (f64, f64)| page.min + egui::vec2((x * k) as f32, (y * k) as f32);
    let to = (three[1].0 + 60.0, three[1].1 + 30.0);
    w.press(at(three[1]), true);
    w.frame(vec![Event::PointerMoved(at(to))]);
    w.press(at(to), false);
    let moved = tips(&w);
    assert!((moved[1].0 - to.0).hypot(moved[1].1 - to.1) < 5.0, "{moved:?}");
    assert_eq!((moved[0], moved[2]), (three[0], three[2]));

    w.click("Remove tail 2");
    assert_eq!(tips(&w), [moved[0], moved[2]]);
    w.key(Key::Z, CTRL);
    assert_eq!(tips(&w), moved);
    w.click("No tail");
    assert!(tips(&w).is_empty());
}

#[test]
fn what_is_chosen_can_be_let_go() {
    let t = sample("unpick");
    let mut w = Screenless::open(&t.0);
    let last = |w: &Screenless, kind: &str| w.seen.iter().filter(|(n, r)| n.starts_with(kind) && r.width() > 300.0).map(|x| x.1).next_back().unwrap();
    let hit = |w: &mut Screenless, p: Pos2, wait: f64| {
        w.time += wait;
        w.press(p, true);
        w.press(p, false);
        w.frame(vec![]);
        w.frame(vec![]);
    };
    for (screen, kind) in [(Screen::Beats, "Beat "), (Screen::Script, "Panel ")] {
        w.s.go(screen);
        w.frame(vec![]);
        w.frame(vec![]);
        let chosen = |w: &Screenless| if screen == Screen::Beats { w.s.beat.clone() } else { w.s.panel.clone() };
        let first = |w: &Screenless| w.seen.iter().find(|(n, r)| *n == format!("{kind}1") && r.width() > 400.0).unwrap().1.min + egui::vec2(20.0, 20.0);
        let before = (w.s.text_of(Kind::Story), w.s.text_of(Kind::Script));

        // Its number again. A double click only chooses.
        let p = first(&w);
        hit(&mut w, p, 1.0);
        assert!(!chosen(&w).is_empty());
        let p = first(&w);
        hit(&mut w, p, 1.0);
        assert_eq!(chosen(&w), "");
        let p = first(&w);
        hit(&mut w, p, 1.0);
        hit(&mut w, p, 0.0);
        assert!(!chosen(&w).is_empty());

        // Empty ground, left of everything.
        let ground = pos2(last(&w, kind).min.x - 8.0, 400.0);
        hit(&mut w, ground, 1.0);
        assert_eq!(chosen(&w), "");

        // Escape stops the typing first, and the words stay.
        let p = first(&w);
        hit(&mut w, p, 1.0);
        let id = chosen(&w);
        w.s.edit(spot(if screen == Screen::Beats { "beat.action" } else { "panel.text" }, &id));
        w.frame(vec![]);
        w.frame(vec![]);
        w.key(Key::Escape, Modifiers::NONE);
        assert_eq!((chosen(&w), w.s.ed.spot.name), (id, ""));
        w.key(Key::Escape, Modifiers::NONE);
        assert_eq!(chosen(&w), "");
        assert_eq!((w.s.text_of(Kind::Story), w.s.text_of(Kind::Script)), before);
    }

    // On a page: the line, then the panel. Beside the page lets go of both.
    w.s.go(Screen::Boards);
    let q = w.s.script.panels.iter().find(|q| !q.lines.is_empty()).unwrap().clone();
    w.s.pick_page(&q.page);
    (w.s.panel, w.s.line) = (q.id.clone(), Some(0));
    w.frame(vec![]);
    w.frame(vec![]);
    w.key(Key::Escape, Modifiers::NONE);
    assert_eq!((w.s.panel.as_str(), w.s.line), (q.id.as_str(), None));
    w.key(Key::Escape, Modifiers::NONE);
    assert_eq!(w.s.panel, "");
    (w.s.panel, w.s.line) = (q.id, Some(0));
    w.frame(vec![]);
    let page = last(&w, "Page ");
    hit(&mut w, pos2(page.min.x - 12.0, page.center().y), 1.0);
    assert_eq!((w.s.panel.as_str(), w.s.line), ("", None));

    // An open menu takes Escape for itself.
    w.s.go(Screen::Beats);
    w.s.beat = w.s.story.beats[0].id.clone();
    w.frame(vec![]);
    w.frame(vec![]);
    w.click("Story: Night Tram");
    assert!(egui::Popup::is_any_open(&w.ctx));
    w.key(Key::Escape, Modifiers::NONE);
    assert!(!egui::Popup::is_any_open(&w.ctx));
    assert_ne!(w.s.beat, "");
}

#[test]
fn the_arrow_keys_turn_pages_unless_someone_types() {
    let t = sample("arrows");
    let mut w = Screenless::open(&t.0);
    let go = |w: &mut Screenless, x: Screen| {
        w.s.go(x);
        w.s.pick_page(&w.s.script.pages[0].id.clone());
        w.frame(vec![]);
        w.frame(vec![]);
    };
    let at = |w: &Screenless| w.s.script.page_index(&w.s.page).unwrap();
    let last = w.s.script.pages.len() - 1;
    assert!(last >= 2);
    for x in [Screen::Script, Screen::Boards] {
        go(&mut w, x);
        w.key(Key::ArrowLeft, Modifiers::NONE);
        assert_eq!(at(&w), 0);
        w.key(Key::ArrowRight, Modifiers::NONE);
        w.key(Key::ArrowRight, Modifiers::NONE);
        w.key(Key::ArrowLeft, Modifiers::NONE);
        assert_eq!(at(&w), 1);
        // Also right after a button was clicked.
        w.click("Next");
        w.key(Key::ArrowLeft, Modifiers::NONE);
        assert_eq!(at(&w), 1);
        w.key(Key::ArrowDown, Modifiers::NONE);
        assert_eq!(at(&w), if x == Screen::Boards { 2 } else { 1 });
        for _ in 0..=last {
            w.key(Key::ArrowRight, Modifiers::NONE);
        }
        assert_eq!(at(&w), last);
    }

    // In a field they move the caret.
    go(&mut w, Screen::Script);
    let id = w.s.script.panels[0].id.clone();
    w.s.pick_panel(&id);
    w.s.edit(spot("panel.text", &id));
    w.frame(vec![]);
    w.frame(vec![]);
    let caret = w.s.ed.caret;
    w.key(Key::ArrowLeft, Modifiers::NONE);
    assert_eq!((at(&w), w.s.ed.caret), (0, caret - 1));
    w.key(Key::Escape, Modifiers::NONE);
    w.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(at(&w), 1);

    // Moving a panel is still that, and Beats has no pages.
    go(&mut w, Screen::Boards);
    w.s.pick_panel(&id);
    w.key(Key::ArrowDown, Modifiers::ALT);
    assert_eq!((at(&w), w.s.panel == id), (0, true));
    go(&mut w, Screen::Beats);
    w.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(at(&w), 0);

    // Table read turns as many pages as it shows, and stops at the end.
    while w.s.script.pages.len() <= READ_PAGES {
        w.s.page_do("add");
    }
    go(&mut w, Screen::Read);
    for want in [READ_PAGES, READ_PAGES, 0] {
        w.key(if want > 0 { Key::ArrowRight } else { Key::ArrowLeft }, Modifiers::NONE);
        assert_eq!(w.s.from, want);
    }

    // All pages brings the page into view.
    go(&mut w, Screen::Boards);
    w.s.toggle(Switch::Spreads);
    for _ in 1..w.s.script.pages.len() {
        w.key(Key::ArrowRight, Modifiers::NONE);
    }
    for _ in 0..20 {
        w.frame(vec![]);
    }
    let name = format!("Page {}", w.s.script.pages.len());
    let r = w.seen.iter().find(|(n, r)| *n == name && r.height() > 100.0).unwrap().1;
    assert!(r.min.y > 80.0 && r.max.y < 820.0, "{r:?}");
}

#[test]
fn an_agent_change_shows_up_while_the_window_is_open() {
    let t = sample("outside");
    let mut w = Screenless::open(&t.0);
    let id = w.s.story.beats[1].id.clone();
    let args = crate::cli::Args::of(&[("story", "night-tram"), ("beat", &id), ("action", "Changed by an agent.")]);
    crate::cli::run(&t.0, "beat-edit", &args).unwrap();
    w.s.story_file.stamp = 0; // the same second would hide the change on a coarse clock
    w.s.sync();
    assert_eq!(w.s.story.beats[1].action, "Changed by an agent.");
    assert_eq!(w.s.note, "Updated from outside");
}

#[test]
fn a_new_story_and_script_are_made_from_the_window() {
    let t = Temp::new("making");
    let mut w = Screenless::open(&t.0);
    w.click("Start a story");
    w.write("First one");
    w.key(Key::Enter, Modifiers::NONE);
    assert_eq!((w.s.story.name.as_str(), w.s.ask.is_none()), ("First one", true));
    w.key(Key::N, CTRL);
    w.write("It begins.");
    w.click("+ New script");
    w.write("Main");
    w.click("Create");
    assert_eq!((w.s.screen, w.s.script.panels.len()), (Screen::Script, 1));
    assert_eq!(w.s.script.panels[0].text, "It begins.");
}

#[test]
fn words_are_kept_when_the_disk_refuses() {
    let t = sample("refused");
    let mut w = Screenless::open(&t.0);
    w.s.edit(spot("beat.action", &w.s.story.beats[0].id.clone()));
    type_in(&mut w.s, " More.");
    std::fs::write(key_path(&t.0, "night-tram").unwrap(), "{ broken").unwrap();
    assert!(!w.s.save_all());
    assert!(w.s.bad && w.s.note.starts_with("Not saved yet"));
    assert!(w.s.story_file.dirty && w.s.story.beats[0].action.ends_with("More."));
}

#[test]
fn a_sound_is_designed_for_its_scene_and_changed_by_hand() {
    let t = sample("designs");
    let mut w = Screenless::open(&t.0);
    w.click("Boards");
    let q = w.s.script.panels.iter().position(|q| q.lines.iter().any(Line::is_sound)).unwrap();
    let k = w.s.script.panels[q].lines.iter().position(Line::is_sound).unwrap();
    let (page, panel) = (w.s.script.panels[q].page.clone(), w.s.script.panels[q].id.clone());
    w.s.pick_page(&page);
    w.s.pick_panel(&panel);
    w.frame(vec![]);
    w.click("Design for this scene");
    let id = w.s.script.panels[q].lines[k].design.clone();
    let made = w.s.script.design(&id).expect("the sound has a design").clone();
    w.s.line = Some(k);
    w.frame(vec![]);
    w.click("Edit design");
    assert_eq!((w.s.screen, w.s.design.as_str()), (Screen::Designs, id.as_str()));
    w.click("Wave");
    w.click("Hand");
    let now = w.s.script.design(&id).unwrap().clone();
    assert_eq!((now.shape.as_str(), now.font.as_str()), ("wave", "hand"));
    w.s.sync();
    w.s.sync();
    assert_eq!(load_script(&t.0, "night-tram/main").unwrap().design(&id), Some(&now));
    w.key(Key::Z, CTRL);
    w.key(Key::Z, CTRL);
    assert_eq!(w.s.script.design(&id), Some(&made));
    w.click("Save to studio");
    let kept = w.s.shelf.designs[0].clone();
    assert_eq!(same_look(&w.s.shelf.designs, &made).map(|d| &d.name), Some(&made.name));
    w.click("New balloon");
    w.write("Ghost");
    assert_eq!(w.s.shelf.designs.last().unwrap().name.trim_start_matches("New balloon"), "Ghost");
    assert!(w.s.script.designs.iter().all(|d| d.is_sound()), "a new design belongs to the studio");
    w.click("Delete design");
    assert_eq!(w.s.shelf.designs.len(), 1);
    w.s.sync();
    w.s.sync();
    assert_eq!(load_shelf(&t.0).unwrap().designs, w.s.shelf.designs);
    // Used by a line, a studio design becomes the script's own, so a later change to it leaves the page alone.
    w.s.change_script("", |s| s.drop_design(&id));
    w.s.pick_panel(&panel);
    w.s.line = Some(k);
    w.s.use_design(&kept.id);
    let own = w.s.script.panels[q].lines[k].design.clone();
    assert_ne!(own, kept.id);
    w.s.design = kept.id;
    w.s.set_design("size", "200");
    assert_eq!((w.s.shelf.designs[0].size, w.s.script.design(&own).unwrap().size), (200, made.size));
}

/// Every file of a data folder and what is in it, without those whose path holds `skip`.
fn files(root: &str, skip: &str) -> std::collections::BTreeMap<String, Vec<u8>> {
    all_files(root).into_iter().filter(|(p, _)| !p.contains(skip)).collect()
}

#[test]
fn a_script_is_deleted_and_brought_back_from_the_window() {
    let t = sample("delete-window");
    let root = &t.0;
    let key = "night-tram/main";
    freeze(root, key, "First").unwrap();
    let before = files(root, "backups");
    let mut w = Screenless::open(root);
    w.click("Script");
    w.click("Delete script");
    let pages = w.s.script.pages.len();
    let says = format!("Main has {pages} pages and 1 saved version.");
    assert!(w.seen.iter().any(|(n, _)| *n == says), "{says}");
    // Enter is Cancel.
    w.key(Key::Enter, Modifiers::NONE);
    assert!(w.s.ask.is_none());
    assert_eq!(files(root, "backups"), before);

    // Words typed a moment ago are saved first, so they are in the backup.
    w.s.edit(spot("panel.text", &w.s.script.panels[0].id.clone()));
    type_in(&mut w.s, " Typed last.");
    w.s.ask(Some(Ask::Delete(Kind::Script)));
    w.frame(vec![]);
    w.frame(vec![]);
    let there = w.seen.iter().rev().find(|(n, _)| n == "Delete script").unwrap().1.center();
    w.press(there, true);
    w.press(there, false);
    w.frame(vec![]);
    assert!(script_ids(root, "night-tram").is_empty(), "{}", w.s.note);
    assert_eq!((w.s.screen, w.s.script_file.key.as_str(), w.s.undo.len()), (Screen::Beats, "", 0));
    let left: std::collections::BTreeMap<_, _> = before.into_iter().filter(|(p, _)| !p.contains("/scripts/")).collect();
    assert_eq!(files(root, "backups"), left, "the last script goes, everything else stays byte for byte");
    // The story and its beats still work, and nothing makes the script again.
    w.key(Key::N, CTRL);
    w.write("Still here.");
    w.s.sync();
    w.s.sync();
    assert!(read_doc(root, "night-tram").unwrap().contains("Still here."));
    assert!(script_ids(root, "night-tram").is_empty());

    w.click("Settings");
    w.click("Main, just now");
    w.click("Bring back");
    assert_eq!((w.s.script_file.key.as_str(), w.s.versions.len(), w.s.screen), (key, 1, Screen::Script));
    assert!(w.s.script.panels[0].text.ends_with("Typed last."));
}

#[test]
fn a_script_deleted_elsewhere_closes_and_keeps_what_was_being_typed() {
    let t = sample("deleted-elsewhere");
    let root = &t.0;
    let key = "night-tram/main";
    let cli = |name: &str, pairs: &[(&str, &str)]| crate::cli::run(root, name, &crate::cli::Args::of(pairs)).unwrap();
    freeze(root, key, "First").unwrap();
    let mut w = Screenless::open(root);
    w.click("Script");
    // An undo step of the story lies under the ones of the script.
    w.s.beat = w.s.story.beats[0].id.clone();
    w.s.beat_do("silent");
    w.s.sync();
    w.s.sync();
    let panel = w.s.script.panels[0].id.clone();
    w.s.edit(spot("panel.text", &panel));
    type_in(&mut w.s, " Half a sentence");
    assert!(w.s.script_file.dirty);
    cli("script-delete", &[("script", key)]);
    // A new script of the same name must not swallow the old one's words.
    cli("script-new", &[("story", "night-tram"), ("name", "Main")]);
    let new = read_doc(root, key).unwrap();
    for _ in 0..4 {
        w.s.sync();
    }
    w.frame(vec![]);
    w.frame(vec![]);
    assert_eq!(read_doc(root, key).unwrap(), new);
    assert_eq!((w.s.ask.clone(), w.s.screen), (Some(Ask::Gone(Kind::Script, "Main".into(), true)), Screen::Beats));
    w.click("OK");
    w.s.step(true);
    assert_eq!(w.s.note, "Undone", "the story's own step can still be undone");

    let back = deleted_scripts(root, "night-tram");
    assert_eq!(back.len(), 1);
    cli("restore", &[("doc", key), ("backup", &back[0].backup)]);
    let s = load_script(root, key).unwrap();
    assert!(s.panels[s.panel_index(&panel).unwrap()].text.ends_with(" Half a sentence"));
    assert_eq!(version_numbers(root, key), [1]);
    assert_eq!(deleted_scripts(root, "night-tram").len(), 1, "the new script went to the backups in its place");
}

#[test]
fn a_script_deleted_elsewhere_is_not_made_again_by_an_idle_or_closing_window() {
    for (name, typing) in [("idle", false), ("closing", true)] {
        let t = sample(name);
        let mut w = Screenless::open(&t.0);
        w.click("Script");
        if typing {
            w.s.edit(spot("panel.text", &w.s.script.panels[0].id.clone()));
            type_in(&mut w.s, " Kept.");
        }
        delete_script(&t.0, "night-tram/main").unwrap();
        // Closing asks once more, so the author gets to read it.
        if typing {
            assert!(!w.s.save_all())
        } else {
            w.s.sync()
        }
        assert!(w.s.save_all());
        assert_eq!(w.s.ask, Some(Ask::Gone(Kind::Script, "Main".into(), typing)));
        assert!(script_ids(&t.0, "night-tram").is_empty());
        let d = deleted_scripts(&t.0, "night-tram").remove(0);
        restore_backup(&t.0, &d.doc, &d.backup).unwrap();
        assert_eq!(load_script(&t.0, &d.doc).unwrap().panels[0].text.ends_with(" Kept."), typing);
    }
}

#[test]
fn words_stay_in_the_window_when_the_whole_folder_is_out_of_reach() {
    let t = sample("unplugged");
    let mut w = Screenless::open(&t.0);
    w.click("Script");
    w.s.edit(spot("panel.text", &w.s.script.panels[0].id.clone()));
    type_in(&mut w.s, " More.");
    let away = format!("{}-away", t.0);
    std::fs::rename(&t.0, &away).unwrap();
    w.s.sync();
    w.s.sync();
    assert!(w.s.script_file.dirty && w.s.bad && !exists(&t.0));
    std::fs::rename(&away, &t.0).unwrap();
    assert!(w.s.save_all());
    assert!(read_doc(&t.0, "night-tram/main").unwrap().contains(" More."));
}

/// The sample with a story before and after it.
fn three(name: &str) -> Temp {
    let t = sample(name);
    for id in ["alone", "zoo"] {
        create(&t.0, id, &Story::new(id, id)).unwrap();
    }
    order_stories(&t.0, ["alone", "night-tram", "zoo"].map(Into::into).to_vec()).unwrap();
    t
}

#[test]
fn a_storyboard_is_deleted_and_brought_back_from_the_window() {
    let t = three("story-window");
    let root = &t.0;
    freeze(root, "night-tram/main", "First").unwrap();
    let before = files(root, "backups");
    let mut w = Screenless::open(root);
    w.click("Story: alone");
    w.click("Night Tram");
    w.click("Delete storyboard");
    let says = format!("Night Tram has {} beats and 1 script.", w.s.story.beats.len());
    assert!(w.seen.iter().any(|(n, _)| *n == says), "{says}");
    // Enter is Cancel.
    w.key(Key::Enter, Modifiers::NONE);
    assert!(w.s.ask.is_none());
    assert_eq!(files(root, "backups"), before);

    // Tab goes to the other button, and Escape leaves the question.
    w.click("Delete storyboard");
    w.key(Key::Tab, Modifiers::NONE);
    let on = w.ctx.memory(|m| m.focused()).unwrap();
    let on = w.ctx.read_response(on).unwrap().rect.center();
    let button = w.seen.iter().rev().find(|(n, _)| n == "Delete storyboard").unwrap().1;
    assert!(button.contains(on));
    w.key(Key::Escape, Modifiers::NONE);
    assert!(w.s.ask.is_none());

    // Words typed a moment ago in the beats and the script are in the backup.
    w.s.edit(spot("panel.text", &w.s.script.panels[0].id.clone()));
    type_in(&mut w.s, " Typed panel.");
    w.s.edit(spot("beat.action", &w.s.story.beats[0].id.clone()));
    type_in(&mut w.s, " Typed beat.");
    w.s.ask(Some(Ask::Delete(Kind::Story)));
    w.frame(vec![]);
    w.frame(vec![]);
    let there = w.seen.iter().rev().find(|(n, _)| n == "Delete storyboard").unwrap().1.center();
    w.press(there, true);
    w.press(there, false);
    w.frame(vec![]);
    assert_eq!(story_ids(root), ["alone", "zoo"], "{}", w.s.note);
    let rest = |x: std::collections::BTreeMap<String, Vec<u8>>| x.into_iter().filter(|(p, _)| !p.starts_with("/stories/night-tram/") && p != "/studio.json").collect::<Vec<_>>();
    assert_eq!(files(root, "backups").len(), rest(before.clone()).len() + 1);
    assert_eq!(rest(files(root, "backups")), rest(before));
    assert_eq!((w.s.story_file.key.as_str(), w.s.script_file.key.as_str(), w.s.undo.len()), ("", "", 0));

    // With no story open, keys and screens do no harm and nothing makes the story again.
    w.find("No story is open");
    w.key(Key::N, CTRL);
    w.key(Key::Z, CTRL);
    w.click("Agent");
    assert!(!w.s.agent_text.contains("\"ok\": false"), "{}", w.s.agent_text);
    w.click("Human");
    w.s.sync();
    w.s.sync();
    assert!(w.s.save_all());
    for name in ["Characters", "Designs", "Find", "Settings"] {
        w.click(name);
        assert!(!w.s.bad, "{name}: {}", w.s.note);
    }
    assert_eq!(story_ids(root), ["alone", "zoo"]);

    w.click("Night Tram, just now");
    w.click("Bring back");
    assert_eq!((w.s.story_file.key.as_str(), w.s.script_file.key.as_str(), w.s.versions.len()), ("night-tram", "night-tram/main", 1));
    assert!(w.s.story.beats[0].action.ends_with("Typed beat.") && w.s.script.panels[0].text.ends_with("Typed panel."));
    assert_eq!(story_ids(root), ["alone", "night-tram", "zoo"]);
    assert!(w.s.deleted.is_empty());
}

#[test]
fn a_storyboard_deleted_elsewhere_closes_and_is_not_made_again() {
    for (name, typing, closing) in [("story-idle", false, false), ("story-typing", true, false), ("story-closing", true, true)] {
        let t = three(name);
        let root = &t.0;
        let mut w = Screenless::open(root);
        w.click("Story: alone");
        w.click("Night Tram");
        w.click("Script");
        if typing {
            w.s.edit(spot("beat.action", &w.s.story.beats[0].id.clone()));
            type_in(&mut w.s, " Kept beat.");
            w.s.edit(spot("panel.text", &w.s.script.panels[0].id.clone()));
            type_in(&mut w.s, " Kept panel.");
        }
        // A question about this story must not be answered about another.
        w.s.ask = Some(Ask::New(New::Script));
        let args = crate::cli::Args::of(&[("story", "night-tram")]);
        crate::cli::run(root, "story-delete", &args).unwrap();
        if closing {
            assert!(!w.s.save_all(), "closing asks once more, so the author gets to read it");
        }
        for _ in 0..4 {
            w.s.sync();
        }
        assert!(w.s.save_all());
        assert_eq!(w.s.ask, Some(Ask::Gone(Kind::Story, "Night Tram".into(), typing)));
        assert_eq!((w.s.story_file.key.as_str(), w.s.script_file.key.as_str(), w.s.screen), ("", "", Screen::Beats));
        assert!(!exists(&format!("{root}/stories/night-tram")));
        w.frame(vec![]);
        w.frame(vec![]);
        w.click("OK");
        let d = deleted_stories(root).remove(0);
        restore_backup(root, &d.doc, &d.backup).unwrap();
        assert_eq!(load_story(root, "night-tram").unwrap().beats[0].action.ends_with(" Kept beat."), typing);
        assert_eq!(load_script(root, "night-tram/main").unwrap().panels[0].text.ends_with(" Kept panel."), typing);
    }
}

#[test]
fn a_story_being_typed_is_not_written_into_a_folder_out_of_reach() {
    let t = sample("story-unplugged");
    let mut w = Screenless::open(&t.0);
    w.s.edit(spot("beat.action", &w.s.story.beats[0].id.clone()));
    type_in(&mut w.s, " More.");
    let away = format!("{}-away", t.0);
    std::fs::rename(&t.0, &away).unwrap();
    w.s.sync();
    w.s.sync();
    assert!(w.s.story_file.dirty && w.s.bad && !exists(&t.0));
    std::fs::rename(&away, &t.0).unwrap();
    assert!(w.s.save_all());
    assert!(read_doc(&t.0, "night-tram").unwrap().contains(" More."));
}

#[test]
fn tab_and_enter_delete_what_the_question_asks() {
    for (screen, label) in [("Beats", "Delete storyboard"), ("Script", "Delete script")] {
        let t = sample("tab-enter");
        let mut w = Screenless::open(&t.0);
        w.click(screen);
        w.click(label);
        w.key(Key::Tab, Modifiers::NONE);
        w.key(Key::Enter, Modifiers::NONE);
        assert!(w.s.note.ends_with("is deleted. Settings can bring it back."), "{label}: {:?} {}", w.s.ask, w.s.note);
    }
}

impl Screenless {
    fn shows(&self, name: &str) -> bool {
        self.seen.iter().any(|(n, _)| n == name)
    }
}

#[test]
fn the_side_panel_belongs_to_the_story_chosen_at_its_top() {
    let t = three("choose-story");
    let mut w = Screenless::open(&t.0);
    assert!(!w.shows("Night Tram") && !w.shows("zoo") && !w.shows("Script"));
    w.click("Story: alone");
    w.click("Night Tram");
    assert_eq!(w.s.story_file.key, "night-tram");
    // The list has closed, and the panel holds what this story has.
    assert!(!w.shows("zoo") && w.shows("Script") && w.shows("Boards"));
    w.click("Story: Night Tram");
    w.click("+ New story");
    assert_eq!(w.s.ask, Some(Ask::New(New::Story)));
}

#[test]
fn the_box_for_dialogue_waits_until_it_is_wanted() {
    let t = sample("dialogue");
    let mut w = Screenless::open(&t.0);
    for (screen, name) in [("Beats", "beat.lines"), ("Script", "panel.lines")] {
        w.click(screen);
        w.click(if screen == "Beats" { "Add beat" } else { "Add panel" });
        let id = if screen == "Beats" { w.s.beat.clone() } else { w.s.panel.clone() };
        assert!(w.s.value(&spot(name, &id)).is_empty());
        let boxes = |w: &Screenless| w.ctx.read_response(super::widgets::field_id(&spot(name, &id))).is_some();
        w.s.leave();
        w.ctx.memory_mut(|m| m.stop_text_input());
        w.frame(vec![]);
        w.frame(vec![]);
        assert!(!boxes(&w), "{screen}");
        w.click("Add dialogue");
        assert!(boxes(&w), "{screen}");
        w.write("MIRA: Hello?");
        w.s.leave();
        w.ctx.memory_mut(|m| m.stop_text_input());
        w.frame(vec![]);
        w.frame(vec![]);
        assert!(boxes(&w) && w.s.value(&spot(name, &id)) == "MIRA: Hello?", "{screen}");
    }
}

#[test]
fn a_character_sheet_is_read_formatted_and_edited_as_typed() {
    let t = sample("reading");
    let text = "**[P]** Tall.\n\n| Who | Now |\n|---|---|\n| Tam | *gone* |\n\n- a cap";
    let mut c = Character::new("mira", "Mira");
    c.sections = vec![Note { id: "s-1".into(), title: "Looks".into(), text: text.into() }, Note { id: "s-2".into(), title: "Voice".into(), text: "Low.".into() }];
    save_character(&t.0, &c);
    let mut w = Screenless::open(&t.0);
    w.click("Characters");
    w.click("Mira");
    let before = files(&t.0, "backups");
    assert!(w.shows("Tam") && w.shows("a cap") && !w.shows(text));
    // Every text starts at the same edge.
    let left = |w: &Screenless, n: &str| w.seen.iter().find(|x| x.0 == n).unwrap().1.min.x;
    assert_eq!(left(&w, "Edit Looks"), left(&w, "Edit Voice"));
    w.click("Edit Looks");
    assert_eq!((w.s.ed.spot.clone(), w.s.ed.text.as_str()), (spot("part.text", "s-1"), text));
    w.write("!");
    w.s.leave();
    w.ctx.memory_mut(|m| m.stop_text_input());
    w.frame(vec![]);
    w.frame(vec![]);
    assert!(w.shows("a cap!"));
    assert!(w.s.save_all());
    assert_eq!(files(&t.0, "backups").len(), before.len());
    assert_eq!(load_character(&t.0, "@mira").unwrap().sections[0].text, format!("{text}!"));
}

fn save_character(root: &str, c: &Character) {
    std::fs::write(format!("{root}/characters/mira.json"), encode(c)).unwrap();
}

#[test]
fn settings_shows_copies_as_stretches_of_work() {
    let t = sample("copies");
    let root = &t.0;
    let mut old = load_story(root, "night-tram").unwrap();
    let dir = format!("{root}/backups/story.night-tram");
    std::fs::create_dir_all(&dir).unwrap();
    let start = now() - 3 * 86400;
    // Five changes in a row by an agent, then one a day later.
    for n in 0..5 {
        std::fs::write(format!("{dir}/{}.json", time_name(start + n * 60)), encode(&old)).unwrap();
    }
    old.beats[0].action = "Something else.".into();
    old.beats.pop();
    std::fs::write(format!("{dir}/{}.json", time_name(start + 86400)), encode(&old)).unwrap();
    let mut w = Screenless::open(root);
    w.click("Settings");
    let got: Vec<_> = w.s.copies.iter().map(|k| (k.name.clone(), k.differ, k.more)).collect();
    assert_eq!(got, [(time_name(start + 86400), 2, 0), (time_name(start), 0, 4)]);
    w.click("Show every copy (6)");
    assert_eq!(w.s.copies.len(), 6);
    w.click("Show fewer");
    let row = w.seen.iter().find(|(n, _)| n.contains("2 beats different from now")).unwrap().0.clone();
    w.click(&row);
    w.click("Go back");
    assert_eq!(w.s.story.beats[0].action, "Something else.");
    assert!(w.s.copies_all > 6 || !w.s.copies.is_empty(), "the beats of a moment ago are kept");
}
