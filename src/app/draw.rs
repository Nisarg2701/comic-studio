//! The screens.

use super::jobs::*;
use super::state::*;
use super::widgets::*;
use crate::core::*;
use crate::store::*;
use eframe::egui;
use egui::text::LayoutJob;
use egui::{
    Align, CentralPanel, Color32, Frame, Label, Layout, Margin, Panel, Rect, ScrollArea, Sense, TextureHandle, TextureOptions, Ui, Vec2, WidgetInfo, accesskit::Role, pos2, vec2,
};
use std::collections::HashMap;

const RAIL_W: f32 = 212.0;
const SIDE_W: f32 = 292.0;
/// The space between the panels of the window.
const GUTTER: i8 = 10;
/// Behind a design: a grey that stands for art, and the dark of a button.
const CARD: u32 = 0x9A9CA5;
const TILE: u32 = 0x24262E;
const PHOTO_H: f32 = 170.0;
const THUMB_W: f32 = 132.0;
/// Pages drawn or photos opened in one frame, so the window keeps moving.
const PER_FRAME: usize = 4;

/// A drawn page or a loaded photo in the window. `sig` is what it was drawn from.
struct Shot {
    sig: String,
    rev: u64,
    w: usize,
    tex: TextureHandle,
}

/// The pictures in the window.
#[derive(Default)]
pub struct Shots {
    root: String,
    made: HashMap<String, Shot>,
    /// Decoded art, a little smaller than it is, so dragging stays quick.
    art: Pictures,
    left: usize,
}

impl Shots {
    /// Page `i` drawn at `width` points, new if it changed since it was last drawn.
    fn page(&mut self, ctx: &egui::Context, s: &State, kind: &str, i: usize, width: f32) -> Option<TextureHandle> {
        let fonts = s.fonts.as_ref()?;
        let page = &s.script.pages[i];
        let key = format!("{kind} {} {}", s.script_file.key, page.id);
        let w = (width * ctx.pixels_per_point()).round() as usize;
        if let Some(h) = self.made.get(&key).filter(|h| h.rev == s.rev && h.w == w) {
            return Some(h.tex.clone());
        }
        let bare = s.screen == Screen::Boards && s.on.contains(&Switch::Bare);
        let sig = page_sig(&s.script, i, bare);
        if let Some(h) = self.made.get_mut(&key)
            && (h.sig == sig && h.w == w || self.left == 0)
        {
            if h.sig == sig && h.w == w {
                h.rev = s.rev
            } else {
                ctx.request_repaint()
            }
            return Some(h.tex.clone());
        }
        if self.left == 0 {
            ctx.request_repaint();
            return None;
        }
        self.left -= 1;
        if self.art.len() > 40 {
            self.art.clear();
        }
        for q in s.script.panels.iter().filter(|q| q.page == page.id && !q.image.is_empty()) {
            for name in [&q.image, &q.cutout] {
                if !name.is_empty()
                    && !self.art.contains_key(name)
                    && let Ok(p) = load_picture(&s.root, name, 1400)
                {
                    self.art.insert(name.clone(), p);
                }
            }
        }
        let c = draw_page(&s.script, i, fonts, &self.art, w, !bare, true);
        let im = egui::ColorImage::from_rgba_unmultiplied([c.w, c.h], &c.px);
        let tex = ctx.load_texture(&key, im, TextureOptions::LINEAR);
        self.made.insert(key, Shot { sig, rev: s.rev, w, tex: tex.clone() });
        Some(tex)
    }

    /// A design on a card of its own.
    fn design(&mut self, ctx: &egui::Context, fonts: &Fonts, d: &Design, text: &str, size: Vec2, ground: u32) -> Option<TextureHandle> {
        let k = ctx.pixels_per_point();
        let (w, h) = ((size.x * k).round() as usize, (size.y * k).round() as usize);
        let key = format!("design {} {h}", d.id);
        let sig = encode(&(d, text, w));
        if let Some(x) = self.made.get(&key)
            && (x.sig == sig || self.left == 0)
        {
            if x.sig != sig {
                ctx.request_repaint();
            }
            return Some(x.tex.clone());
        }
        if self.left == 0 {
            ctx.request_repaint();
            return None;
        }
        self.left -= 1;
        let c = draw_design(d, text, fonts, w, h, ground);
        let tex = ctx.load_texture(&key, egui::ColorImage::from_rgba_unmultiplied([c.w, c.h], &c.px), TextureOptions::LINEAR);
        self.made.insert(key, Shot { sig, rev: 0, w, tex: tex.clone() });
        Some(tex)
    }

    fn photo(&mut self, ctx: &egui::Context, root: &str, name: &str) -> Option<TextureHandle> {
        let key = format!("photo {name}");
        if let Some(h) = self.made.get(&key) {
            return Some(h.tex.clone());
        }
        if self.left == 0 {
            ctx.request_repaint();
            return None;
        }
        self.left -= 1;
        // A photo that cannot be read becomes a grey card.
        let p = photo_small(root, name).unwrap_or_else(|| image::RgbaImage::from_pixel(1, 1, image::Rgba([40, 42, 50, 255])));
        let im = egui::ColorImage::from_rgba_unmultiplied([p.width() as usize, p.height() as usize], p.as_raw());
        let tex = ctx.load_texture(&key, im, TextureOptions::LINEAR);
        self.made.insert(key, Shot { sig: String::new(), rev: 0, w: 0, tex: tex.clone() });
        Some(tex)
    }
}

/// The panels of the logo on a page of 36 by 36. build.rs draws the same for the program file.
const LOGO: [(f64, f64, f64, f64); 3] = [(4.0, 4.0, 10.0, 28.0), (17.0, 4.0, 15.0, 15.0), (17.0, 22.0, 15.0, 10.0)];

/// Three panels on a yellow page, `n` pixels wide.
pub fn logo(n: usize) -> Canvas {
    let k = n as f64 / 36.0;
    let mut c = Canvas::new(n, n, 0xFFD21F);
    for (x, y, w, h) in LOGO {
        c.rect(x * k, y * k, w * k, h * k, 0x111216);
    }
    c
}

fn pad(left: i8, right: i8, top: i8, bottom: i8) -> Margin {
    Margin { left, right, top, bottom }
}

/// A panel of the window.
fn framed(fill: Color32) -> Frame {
    Frame::new().fill(fill).stroke(egui::Stroke::new(1.0, EDGE))
}

pub fn draw(ui: &mut Ui, s: &mut State, shots: &mut Shots) {
    if shots.root != s.root {
        *shots = Shots { root: s.root.clone(), ..Shots::default() };
    }
    shots.left = PER_FRAME;
    ui.painter().rect_filled(ui.max_rect(), 0.0, RAIL);
    Panel::left("rail").exact_size(RAIL_W).resizable(false).show_separator_line(false).frame(Frame::new().fill(RAIL).inner_margin(pad(12, 12, 16, 8))).show(ui, |ui| rail(ui, s));
    Panel::top("top").exact_size(54.0).resizable(false).show_separator_line(false).frame(Frame::new().fill(RAIL).inner_margin(pad(4, GUTTER, 0, 0))).show(ui, |ui| top(ui, s));
    if matches!(s.screen, Screen::Beats | Screen::Script | Screen::Boards) && !s.blank() {
        Panel::top("strip")
            .exact_size(34.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(RAIL).inner_margin(pad(4, GUTTER, 0, 0)))
            .show(ui, |ui| strip(ui, s));
    }
    let side = !s.agent && !s.blank() && !matches!(s.screen, Screen::Find | Screen::Settings | Screen::Read) && !(s.screen == Screen::Designs && s.any_design(&s.design).is_none());
    if side {
        let frame = framed(SIDE).outer_margin(pad(0, GUTTER, GUTTER, GUTTER));
        Panel::right("side").exact_size(SIDE_W + GUTTER as f32).resizable(false).show_separator_line(false).frame(frame).show(ui, |ui| {
            ScrollArea::vertical().id_salt(("side", s.screen as u8)).auto_shrink(false).show(ui, |ui| {
                Frame::new().inner_margin(pad(18, 18, 16, 40)).show(ui, |ui| {
                    ui.set_width(SIDE_W - 38.0);
                    ui.spacing_mut().item_spacing.y = 9.0;
                    match s.screen {
                        Screen::Beats => beats_side(ui, s),
                        Screen::Script => script_side(ui, s, shots),
                        Screen::Boards => board_side(ui, s),
                        Screen::Designs => design_side(ui, s, shots),
                        Screen::Remarks => remarks_side(ui, s),
                        Screen::Compare => compare_side(ui, s),
                        _ => cast_side(ui, s),
                    }
                });
            });
        });
    }
    let board = !s.agent && !s.blank() && s.screen == Screen::Boards && !s.on.contains(&Switch::Spreads);
    CentralPanel::default().frame(framed(GROUND).outer_margin(pad(0, GUTTER, GUTTER, GUTTER))).show(ui, |ui| {
        // Everything drawn after this lies on top, so only a click on empty ground gets here.
        if ui.interact(ui.max_rect(), ui.scope_id().with("ground"), Sense::CLICK).clicked() && !s.agent {
            s.unpick();
        }
        if board {
            Frame::new().inner_margin(pad(20, 20, 14, 14)).show(ui, |ui| boards(ui, s, shots));
            return;
        }
        let mut area = ScrollArea::vertical().id_salt(("main", s.screen as u8, s.agent)).auto_shrink(false);
        if std::mem::take(&mut s.to_top) {
            area = area.vertical_scroll_offset(0.0);
        }
        area.show(ui, |ui| {
            Frame::new().inner_margin(pad(20, 20, 14, 60)).show(ui, |ui| {
                // Long lines are hard to read.
                let widest = if !s.agent && matches!(s.screen, Screen::Read | Screen::Remarks | Screen::Find | Screen::Settings | Screen::Cast) { 800.0 } else { f32::INFINITY };
                ui.set_width(ui.available_width().min(widest));
                body(ui, s, shots);
            });
        });
    });
    if s.ask.is_some() {
        ask(ui.ctx(), s);
    }
}

// ---- frame ----

fn nav(ui: &mut Ui, text: &str, on: bool) -> bool {
    // Where you are is a caption box.
    let (color, fill, over) = if on { (GROUND, YELLOW, YELLOW) } else { (SOFT, NONE, CONTROL) };
    block(ui, ("nav", text), text, fill, over, Margin::symmetric(10, 6), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            glyph(ui, text.split([':', '(']).next().unwrap_or(text).trim(), color);
            fit(ui, text, ui.available_width(), PLAIN.size(16.0, 21.0).head().of(color));
        });
    })
    .clicked()
}

/// Another screen, and the last message is over.
fn visit(s: &mut State, x: Screen) {
    if !s.bad {
        s.note.clear();
    }
    s.go(x);
}

fn rail(ui: &mut Ui, s: &mut State) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        let (r, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
        ui.painter().rect_filled(r, 0.0, YELLOW);
        for (x, y, w, h) in LOGO {
            ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(x as f32, y as f32), vec2(w as f32, h as f32)), 0.0, GROUND);
        }
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            para(ui, "COMIC", HEADING.size(19.0, 18.0));
            para(ui, "STUDIO", HEADING.size(19.0, 18.0));
        });
    });
    ui.add_space(20.0);
    if s.root.is_empty() {
        return;
    }
    ScrollArea::vertical().id_salt("rail").auto_shrink(false).show(ui, |ui| {
        choose_story(ui, s);
        if !s.story_file.key.is_empty() {
            ui.add_space(6.0);
            if nav(ui, "Beats", s.screen == Screen::Beats) {
                visit(s, Screen::Beats);
            }
            for c in s.scripts.clone() {
                let here = c.key == s.script_file.key;
                let name = if s.scripts.len() == 1 { "Script".into() } else { format!("Script: {}", c.name) };
                if nav(ui, &name, here && s.screen == Screen::Script) {
                    if here { visit(s, Screen::Script) } else { s.open(&c.key) }
                }
            }
            if !s.script_file.key.is_empty() {
                let n = s.script.remarks.iter().filter(|r| !r.done).count();
                let notes = if n > 0 { format!("Notes ({n} open)") } else { "Notes".into() };
                for (name, x) in [("Boards", Screen::Boards), ("Table read", Screen::Read), (&notes, Screen::Remarks), ("Versions", Screen::Compare)] {
                    if nav(ui, name, s.screen == x) {
                        visit(s, x);
                    }
                }
            }
            if btn(ui, "+ New script", Btn::Quiet) {
                s.ask(Some(Ask::New(New::Script)));
            }
        }
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            para(ui, "Studio", LABEL);
        });
        for (name, x) in [("Characters", Screen::Cast), ("Designs", Screen::Designs), ("Find", Screen::Find), ("Settings", Screen::Settings)] {
            if nav(ui, name, s.screen == x) {
                visit(s, x);
            }
        }
    });
}

/// The open story, and the others under it when it is pressed. What stands below it belongs to that story.
fn choose_story(ui: &mut Ui, s: &mut State) {
    let open = !s.story_file.key.is_empty();
    let name = if open { s.story.name.clone() } else { "Choose a story".into() };
    let w = ui.available_width();
    let head = block(ui, "stories", &format!("Story: {name}"), CONTROL, CHOSEN, Margin::symmetric(10, 9), |ui| {
        ui.horizontal(|ui| {
            fit(ui, &name, ui.available_width() - 24.0, HEADING.size(18.0, 23.0).of(if open { INK } else { SOFT }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                let at = |x: f32, y: f32| r.center() + vec2(x, y);
                ui.painter().add(egui::Shape::convex_polygon(vec![at(-5.0, -2.5), at(5.0, -2.5), at(0.0, 3.5)], SOFT, egui::Stroke::NONE));
            });
        });
    });
    let list = Frame::new().fill(SIDE).stroke(egui::Stroke::new(1.0, EDGE)).inner_margin(4.0);
    egui::Popup::menu(&head).width(w - 10.0).gap(4.0).frame(list).layout(Layout::top_down(Align::Min)).show(|ui| {
        ui.set_width(w - 10.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for it in s.stories.clone() {
                let here = it.key == s.story_file.key;
                let (color, fill, over) = if here { (GROUND, YELLOW, YELLOW) } else { (INK, NONE, CONTROL) };
                let look = PLAIN.size(16.0, 21.0).head().of(color);
                // A name longer than the list goes on in a second line, so two long ones can be told apart.
                if block(ui, ("story", &it.key), &it.name, fill, over, Margin::symmetric(8, 7), |ui| para(ui, &it.name, look)).clicked() {
                    s.open(&it.key);
                }
            }
        });
        if btn(ui, "+ New story", Btn::Quiet) {
            s.ask(Some(Ask::New(New::Story)));
        }
    });
}

fn top(ui: &mut Ui, s: &mut State) {
    let w = ui.available_width();
    let page = format!("Page {} of {}", s.script.page_index(&s.page).unwrap_or(0) + 1, s.script.pages.len());
    let script = s.script.name.clone();
    let (title, about) = match s.screen {
        _ if s.root.is_empty() => ("Welcome".into(), String::new()),
        Screen::Beats if s.blank() => (String::new(), String::new()),
        Screen::Beats => (s.story.name.clone(), format!("{} beats, {}", s.story.beats.len(), s.story.status)),
        Screen::Boards if s.on.contains(&Switch::Spreads) => ("All pages".into(), script),
        Screen::Script | Screen::Boards => (page, script),
        Screen::Designs => ("Designs".into(), "sounds and balloons for every script".into()),
        Screen::Read => ("Table read".into(), "every spoken line, in order".into()),
        Screen::Remarks => ("Notes".into(), script),
        Screen::Compare => ("Versions".into(), format!("{} saved", s.versions.len())),
        Screen::Cast => (if s.sheet.name.is_empty() { "Characters".into() } else { s.sheet.name.clone() }, format!("{} characters", s.cast.len())),
        Screen::Find => ("Find".into(), String::new()),
        Screen::Settings => ("Settings".into(), String::new()),
    };
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        fit(ui, &title, w * 0.36, HEADING.size(27.0, 34.0));
        fit(ui, &about, w * 0.2, SMALL);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !s.root.is_empty() {
                let (r, _) = ui.allocate_exact_size(vec2(124.0, 38.0), Sense::hover());
                outline(ui, r, 1.0, EDGE);
                ui.scope_builder(egui::UiBuilder::new().max_rect(r.shrink(3.0)).layout(Layout::left_to_right(Align::Center)), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let kind = |yes: bool| if yes { Btn::On } else { Btn::Quiet };
                    if btn(ui, "Human", kind(!s.agent)) {
                        s.set_agent(false);
                    }
                    if btn(ui, "Agent", kind(s.agent)) {
                        s.set_agent(true);
                    }
                });
                if !s.blank() && matches!(s.screen, Screen::Beats | Screen::Script | Screen::Boards | Screen::Cast) && btn(ui, "Export", Btn::Plain) {
                    s.ask(Some(Ask::Export));
                }
            }
            fit(ui, &s.note, ui.available_width().max(40.0), SMALL.of(if s.bad { MAGENTA } else { MUTED }));
        });
    });
}

/// The pacing strip: one bar for each beat, or each page, inked by what it holds.
fn strip(ui: &mut Ui, s: &mut State) {
    let beats = s.screen == Screen::Beats;
    let ink = |loud: bool, words: bool| {
        if loud {
            MAGENTA
        } else if words {
            CYAN
        } else {
            hex(0x4A4D59)
        }
    };
    let bars: Vec<(f32, Color32, bool)> = if beats {
        let bar = |b: &Beat| {
            let n = (count_words(&b.action) / 3 + lines_words(&b.lines)) as f32;
            let here = b.id == s.beat || s.beat.is_empty() && b.section == s.section;
            ((0.25 + n / 40.0).min(1.0), ink(b.lines.iter().any(Line::is_sound), !b.lines.is_empty()), here)
        };
        s.story.beats.iter().map(bar).collect()
    } else {
        let mut words: HashMap<&str, usize> = HashMap::new();
        for q in &s.script.panels {
            *words.entry(&q.page).or_default() += lines_words(&q.lines);
        }
        let bar = |p: &Page| {
            let n = words.get(p.id.as_str()).copied().unwrap_or(0);
            ((0.15 + n as f32 / 200.0).min(1.0), ink(n > PAGE_WORDS, n > 0), p.id == s.page)
        };
        s.script.pages.iter().map(bar).collect()
    };
    if bars.is_empty() {
        return;
    }
    let step = (ui.available_width() / bars.len() as f32).min(26.0);
    let (r, out) = ui.allocate_exact_size(vec2(step * bars.len() as f32, 30.0), Sense::click());
    out.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Pacing: one bar for each beat or page"));
    let gap = if step > 5.0 { 2.0 } else { 0.6 };
    for (i, (h, color, here)) in bars.iter().enumerate() {
        let h = h * 26.0;
        let at = Rect::from_min_size(r.min + vec2(i as f32 * step, 28.0 - h), vec2(step - gap, h));
        ui.painter().rect_filled(at, 0.0, if *here { YELLOW } else { *color });
    }
    if let Some(p) = out.interact_pointer_pos().filter(|_| out.clicked()) {
        let i = (((p.x - r.min.x).max(0.0) / step) as usize).min(bars.len() - 1);
        if beats { s.pick_beat(&s.story.beats[i].id.clone()) } else { s.pick_page(&s.script.pages[i].id.clone()) }
    }
}

fn body(ui: &mut Ui, s: &mut State, shots: &mut Shots) {
    let start = |ui: &mut Ui, title: &str, text: &str, button: &str| {
        let r = ui.clip_rect().shrink(10.0);
        halftone(ui, Rect::from_min_max(r.center(), r.max), CHOSEN);
        ui.add_space(40.0);
        ui.set_max_width(520.0);
        ui.spacing_mut().item_spacing.y = 14.0;
        para(ui, title, HEADING.size(34.0, 42.0));
        para(ui, text, PLAIN.size(15.0, 23.0).of(SOFT));
        btn(ui, button, Btn::Main)
    };
    if s.root.is_empty() {
        if start(
            ui,
            "Where should your stories live?",
            "Choose an empty folder, or one that Comic Studio already uses. Everything is kept there as plain files, on this computer only.",
            "Choose a folder",
        ) {
            s.todo.push(Job::ChooseData);
        }
    } else if s.agent {
        agent(ui, s);
    } else if s.blank() {
        let (title, text) = match s.stories.is_empty() {
            true => ("Your first story", "Begin with one beat, a single instant of the story, or load a beat script you have in Markdown."),
            false => ("No story is open", "Choose one at the top left, or start a new one. Settings can bring back a deleted storyboard."),
        };
        if start(ui, title, text, "Start a story") {
            s.ask(Some(Ask::New(New::Story)));
        }
    } else {
        match s.screen {
            Screen::Beats => beats(ui, s),
            Screen::Script => script(ui, s),
            Screen::Boards => spreads(ui, s, shots),
            Screen::Designs => designs(ui, s, shots),
            Screen::Read => read(ui, s),
            Screen::Remarks => remarks(ui, s),
            Screen::Compare => compare(ui, s),
            Screen::Cast => cast(ui, s, shots),
            Screen::Find => find(ui, s),
            Screen::Settings => settings(ui, s),
        }
    }
}

/// What an agent reads for this screen: the output of the command shown above it.
fn agent(ui: &mut Ui, s: &mut State) {
    let look = Look { font: Font::Mono, ..SMALL };
    ui.horizontal(|ui| {
        fit(ui, &s.agent_command, ui.available_width() - 110.0, look.of(YELLOW));
        if btn(ui, "Copy text", Btn::Plain) {
            ui.ctx().copy_text(s.agent_text.clone());
            s.say("Copied");
        }
    });
    ui.add_space(8.0);
    let mut job = LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    for l in s.agent_text.lines().take(1500) {
        let color = if l.starts_with('#') || l.starts_with("Panel ") {
            YELLOW
        } else if l.starts_with("SFX") || l.contains("crowded:") {
            MAGENTA
        } else {
            hex(0xC9CBD2)
        };
        job.append(&format!("{l}\n"), 0.0, look.of(color).format());
    }
    if s.agent_text.lines().nth(1500).is_some() {
        job.append("The rest is left out here. Copy text has all of it.", 0.0, look.format());
    }
    ui.add(Label::new(job).wrap().selectable(true));
}

// ---- beats ----

fn voice(l: &Line) -> Color32 {
    if l.is_sound() {
        MAGENTA
    } else if l.is_speech() {
        CYAN
    } else {
        MUTED
    }
}

/// The words of a line as they will be lettered. A note, and a line with no name yet, stays plain.
fn words_of(ui: &mut Ui, l: &Line, look: Look) {
    if l.text.is_empty() {
    } else if l.is_sound() {
        sound(ui, &l.text, look.size(look.size + 4.0, look.lh + 1.0));
    } else if l.is_speech() || l.is_caption() {
        balloon(ui, &l.text, look, l.is_speech());
    } else {
        para(ui, &l.text, look.of(MUTED));
    }
}

fn lines_view(ui: &mut Ui, lines: &[Line]) {
    for l in lines {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            cell(ui, 118.0, |ui| {
                // The two fonts stand at different heights in a row.
                ui.add_space(4.0);
                fit(ui, &l.speaker(), 112.0, PLAIN.size(15.0, 21.0).head().of(voice(l)));
            });
            words_of(ui, l, PLAIN);
        });
    }
}

/// One beat or panel: its number, then what it holds.
fn entry(ui: &mut Ui, id: &str, label: &str, number: &str, on: bool, add: impl FnOnce(&mut Ui)) -> bool {
    let (fill, over) = if on { (RAISED, RAISED) } else { (NONE, hex(0x15161B)) };
    let out = block(ui, id, label, fill, over, pad(12, 12, 11, 12), |ui| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            cell(ui, 58.0, |ui| if on { caption(ui, number, HEADING.size(19.0, 22.0)) } else { para(ui, number, HEADING.size(23.0, 27.0).of(DIM)) });
            ui.vertical(add);
        });
    });
    // The one being worked on is a panel.
    if on {
        outline(ui, out.rect, 2.0, PAPER);
    }
    // The second half of a double click does not undo the first.
    out.clicked() && !(on && (out.double_clicked() || out.triple_clicked()))
}

/// The dialogue of the chosen beat or panel. Without any, its field is there only while someone writes in it.
fn said(ui: &mut Ui, s: &mut State, p: Spot, none: bool) {
    if !none || writing(ui, s, &p) {
        edit_box(ui, s, p, PLAIN, true, "NAME: what they say.  SFX: a sound");
    }
}

fn beats(ui: &mut Ui, s: &mut State) {
    let Some(k) = s.story.section_index(&s.section) else { return };
    let sections = s.story.sections.clone();
    let sec = &sections[k];
    edit_box(ui, s, spot("section.title", &sec.id), HEADING.size(22.0, 28.0), false, "Name this part");
    let numbers = s.story.numbers();
    let mut none = true;
    for (i, b) in s.story.beats.clone().into_iter().enumerate().filter(|(_, b)| b.section == sec.id) {
        none = false;
        let on = b.id == s.beat;
        let picked = entry(ui, &b.id, &format!("Beat {}", numbers[i]), &numbers[i], on, |ui| {
            if on || !b.action.is_empty() {
                edit_box(ui, s, spot("beat.action", &b.id), PLAIN, on, "What happens in this instant?");
            }
            if on {
                said(ui, s, spot("beat.lines", &b.id), b.lines.is_empty());
                return;
            }
            lines_view(ui, &b.lines);
            if b.silent {
                para(ui, "silent", SMALL.of(DIM));
            }
            if !b.notes.is_empty() {
                fit(ui, &format!("Note: {}", b.notes), ui.available_width(), LABEL.of(DIM));
            }
        });
        if picked {
            if on { s.unpick() } else { s.pick_beat(&b.id) }
        }
    }
    if none {
        // An act that is only a heading shows the parts under it.
        let parts: Vec<(String, Btn, String)> =
            sections[k + 1..].iter().take_while(|x| x.level > sec.level).map(|x| (x.title.replace('\n', " "), Btn::Plain, x.id.clone())).collect();
        para(ui, if parts.is_empty() { "No beats here yet. Press Ctrl+N to write the first one." } else { "This act is made of these parts." }, PLAIN.of(MUTED));
        ui.add_space(6.0);
        if let Some(id) = flow(ui, &parts) {
            s.pick_section(&id);
        }
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.add_space(64.0);
        if btn(ui, "Add beat", Btn::Plain) {
            s.beat_do("add");
        }
        if let Some(next) = sections.get(k + 1)
            && btn(ui, &format!("Next: {}", next.title.replace('\n', " ")), Btn::Quiet)
        {
            s.pick_section(&next.id);
        }
    });
}

fn beats_side(ui: &mut Ui, s: &mut State) {
    if let Some(i) = s.story.beat_index(&s.beat) {
        let b = s.story.beats[i].clone();
        heading(ui, &format!("Beat {}", s.story.numbers()[i]));
        let ops = [
            ("Add after", Btn::Plain, "add"),
            ("Split here", Btn::Plain, "split"),
            ("Merge up", Btn::Plain, "merge"),
            ("Up", Btn::Plain, "up"),
            ("Down", Btn::Plain, "down"),
            ("Silent", on(b.silent), "silent"),
            ("Delete", Btn::Quiet, "delete"),
        ];
        if let Some(what) = flow(ui, &ops) {
            s.beat_do(what);
        }
        if s.story.beat_index(&s.beat).is_some_and(|i| s.story.beats[i].lines.is_empty()) && btn(ui, "Add dialogue", Btn::Plain) {
            s.edit(spot("beat.lines", &s.beat.clone()));
        }
        para(ui, "Who is here", LABEL);
        let mut who = vec![];
        for c in &s.cast {
            let by_hand = b.characters.contains(&c.id);
            let named = !by_hand && appears(c, &b.characters, &b.lines, &b.action);
            who.push((if named { format!("{} (named)", c.name) } else { c.name.clone() }, on(by_hand || named), c.id.clone()));
        }
        who.push(("+ New".into(), Btn::Quiet, String::new()));
        match flow(ui, &who) {
            Some(id) if id.is_empty() => s.ask(Some(Ask::New(New::Sheet))),
            Some(id) => s.cast_toggle(&id),
            None => {}
        }
        para(ui, "Notes", LABEL);
        edit_box(ui, s, spot("beat.notes", &b.id), PLAIN, true, "Only for you. Never lettered.");
        para(ui, "Start something new at this beat", LABEL);
        if let Some(what) = flow(ui, &[("New part here", Btn::Plain, "part"), ("New act here", Btn::Plain, "act")]) {
            s.beat_do(what);
        }
    }
    heading(ui, "Acts and parts");
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        for x in s.story.sections.clone() {
            let n = s.story.beats.iter().filter(|b| b.section == x.id).count();
            let here = x.id == s.section;
            let act = x.level == 2;
            let look = Look { font: if act { Font::Bold } else { Font::Talk }, ..SMALL.of(if here { INK } else { SOFT }) };
            let out = block(ui, &x.id, &x.title, if here { CONTROL } else { NONE }, RAISED, pad(if act { 6 } else { 16 }, 6, 5, 5), |ui| {
                ui.horizontal(|ui| {
                    fit(ui, &x.title, ui.available_width() - 34.0, look);
                    if n > 0 {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| para(ui, &n.to_string(), LABEL.of(DIM)));
                    }
                });
            });
            if out.clicked() {
                s.pick_section(&x.id);
            }
        }
    });
    if btn(ui, "Remove this heading", Btn::Quiet) {
        s.beat_do("drop-section");
    }
    heading(ui, "Whole storyboard");
    if btn(ui, "Delete storyboard", Btn::Quiet) {
        s.ask(Some(Ask::Delete(Kind::Story)));
    }
}

// ---- script ----

fn script(ui: &mut Ui, s: &mut State) {
    let Some(i) = s.script.page_index(&s.page) else {
        para(ui, "This script has no pages yet.", PLAIN.of(MUTED));
        if btn(ui, "Add a page", Btn::Main) {
            s.page_do("add");
        }
        return;
    };
    edit_box(ui, s, spot("page.title", &s.page.clone()), HEADING.size(22.0, 28.0), false, "Name this page");
    let numbers = number_map(&s.story);
    for (k, i) in s.script.panels_of(&s.page).into_iter().enumerate() {
        let q = s.script.panels[i].clone();
        let me = q.id == s.panel;
        let picked = entry(ui, &q.id, &format!("Panel {}", k + 1), &(k + 1).to_string(), me, |ui| {
            if me || !q.text.is_empty() {
                edit_box(ui, s, spot("panel.text", &q.id), PLAIN, me, "What the panel shows");
            }
            if me {
                said(ui, s, spot("panel.lines", &q.id), q.lines.is_empty());
            } else {
                lines_view(ui, &q.lines);
            }
            let mut info = vec![];
            if !me && !q.shot.is_empty() {
                info.push(q.shot.clone());
            }
            info.extend(q.beats.iter().map(|b| format!("beat {}", numbers.get(b).unwrap_or(b))));
            let calm = info.len();
            info.extend(q.lines.iter().filter(|l| l.crowded()).map(|l| format!("crowded balloon: {} words", count_words(&l.text))));
            let n = lines_words(&q.lines);
            if n > PANEL_WORDS {
                info.push(format!("crowded panel: {n} words"));
            }
            if !info.is_empty() {
                fit(ui, &info.join(",  "), ui.available_width(), LABEL.of(if info.len() > calm { MAGENTA } else { DIM }));
            }
        });
        if picked {
            if me { s.unpick() } else { s.pick_panel(&q.id) }
        }
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.add_space(64.0);
        if btn(ui, "Add panel", Btn::Plain) {
            s.panel_do("add");
        }
        if i + 1 < s.script.pages.len() && btn(ui, "Next page", Btn::Quiet) {
            s.page_do("next");
        }
    });
}

fn page_ops(ui: &mut Ui, s: &mut State) {
    let Some(i) = s.script.page_index(&s.page) else { return };
    let lines: Vec<&Line> = s.script.panels.iter().filter(|q| q.page == s.page).flat_map(|q| &q.lines).collect();
    let words: usize = lines.iter().map(|l| lines_words(std::slice::from_ref(l))).sum();
    let balloons = lines.iter().filter(|l| l.is_speech()).count();
    heading(ui, &format!("Page {}", i + 1));
    para(ui, &format!("{words} words, {balloons} balloons"), SMALL.of(if words > PAGE_WORDS { MAGENTA } else { MUTED }));
    let ops = [
        ("Back", Btn::Plain, "back"),
        ("Next", Btn::Plain, "next"),
        ("Add page", Btn::Plain, "add"),
        ("Move earlier", Btn::Plain, "earlier"),
        ("Move later", Btn::Plain, "later"),
        ("Double page", on(s.script.pages[i].spread), "spread"),
        ("Add note", Btn::Plain, "remark-page"),
        ("Delete page", Btn::Quiet, "delete"),
    ];
    match flow(ui, &ops) {
        Some("remark-page") => s.panel_do("remark-page"),
        Some(what) => s.page_do(what),
        None => {}
    }
}

fn script_side(ui: &mut Ui, s: &mut State, shots: &mut Shots) {
    if let Some(i) = s.script.panel_index(&s.panel) {
        heading(ui, &format!("Panel {}", panel_label(&s.script, i)));
        let ops = [
            ("Add after", Btn::Plain, "add"),
            ("Split here", Btn::Plain, "split"),
            ("Merge up", Btn::Plain, "merge"),
            ("Up", Btn::Plain, "up"),
            ("Down", Btn::Plain, "down"),
            ("Add note", Btn::Plain, "remark"),
            ("Delete", Btn::Quiet, "delete"),
        ];
        let numbers = number_map(&s.story);
        let from: Vec<_> = s.script.panels[i].beats.iter().filter_map(|b| Some((format!("Beat {}", numbers.get(b)?), Btn::Plain, b.clone()))).collect();
        if let Some(what) = flow(ui, &ops) {
            s.panel_do(what);
        }
        if s.script.panel_index(&s.panel).is_some_and(|i| s.script.panels[i].lines.is_empty()) && btn(ui, "Add dialogue", Btn::Plain) {
            s.edit(spot("panel.lines", &s.panel.clone()));
        }
        para(ui, "Shot", LABEL);
        edit_box(ui, s, spot("panel.shot", &s.panel.clone()), PLAIN, true, "Wide, close, over the shoulder");
        if !from.is_empty() {
            para(ui, "Made from", LABEL);
            if let Some(b) = flow(ui, &from) {
                s.jump(&s.story_file.key.clone(), &b);
            }
        }
    }
    page_ops(ui, s);
    if let Some(i) = s.script.page_index(&s.page)
        && let Some(tex) = shots.page(ui.ctx(), s, "card", i, 170.0)
    {
        ui.vertical_centered(|ui| {
            let (r, out) = ui.allocate_exact_size(vec2(170.0, 170.0 * PAGE_H as f32 / PAGE_W as f32), Sense::click());
            out.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Open this page in Boards"));
            picture(ui, &tex, r);
            if out.clicked() {
                s.go(Screen::Boards);
            }
        });
    }
    heading(ui, "Whole script");
    if btn(ui, "Delete script", Btn::Quiet) {
        s.ask(Some(Ask::Delete(Kind::Script)));
    }
}

fn picture(ui: &Ui, tex: &TextureHandle, r: Rect) {
    ui.painter().image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

// ---- boards ----

fn boards(ui: &mut Ui, s: &mut State, shots: &mut Shots) {
    let Some(i) = s.script.page_index(&s.page) else {
        para(ui, "This script has no pages yet.", PLAIN.of(MUTED));
        if btn(ui, "Add a page", Btn::Main) {
            s.page_do("add");
        }
        return;
    };
    let room = ui.available_rect_before_wrap();
    let ratio = (PAGE_W / PAGE_H) as f32;
    let w = room.width().min((room.height() - 20.0) * ratio).max(150.0).round();
    let r = Rect::from_min_size(pos2((room.center().x - w / 2.0).round(), room.min.y), vec2(w, w / ratio));
    let Some(tex) = shots.page(ui.ctx(), s, "page", i, w) else { return };
    let out = ui.allocate_rect(r, Sense::click_and_drag());
    out.widget_info(|| WidgetInfo::labeled(Role::Image, true, format!("Page {}", i + 1)));
    picture(ui, &tex, r);
    let k = w / PAGE_W as f32;
    let at = |x: f64, y: f64| r.min + vec2(x as f32 * k, y as f32 * k);
    if let Some(q) = s.script.panel_index(&s.panel)
        && let Some(b) = s.box_of(q)
    {
        outline(ui, Rect::from_min_max(at(b.x, b.y), at(b.x + b.w, b.y + b.h)), 3.0, YELLOW);
        for l in s.letters_of(q).iter().filter(|l| Some(l.line) == s.line && !s.on.contains(&Switch::Bare)) {
            outline(ui, Rect::from_min_max(at(l.x - l.rx, l.y - l.ry), at(l.x + l.rx, l.y + l.ry)).expand(3.0), 2.0, CYAN);
            // Several dots are numbered, to match the buttons that remove them.
            let many = l.tips.len() > 1;
            for (n, t) in l.tips.iter().enumerate() {
                ui.painter().circle(at(t.0, t.1), if many { 9.0 } else { 7.0 }, MAGENTA, egui::Stroke::new(2.0, Color32::WHITE));
                if many {
                    ui.painter().text(at(t.0, t.1), egui::Align2::CENTER_CENTER, (n + 1).to_string(), egui::FontId::new(11.0, Font::Talk.family()), Color32::WHITE);
                }
            }
        }
    }
    if s.on.contains(&Switch::Pencil) {
        ui.painter().text(
            pos2(room.center().x, r.max.y + 4.0),
            egui::Align2::CENTER_TOP,
            "Pencil: drag inside a panel to sketch",
            egui::FontId::new(12.0, Font::Talk.family()),
            YELLOW,
        );
    }
    // Every move of the mouse counts, or a quick pencil line would have corners.
    let unit = |p: egui::Pos2| (((p.x - r.min.x) / k) as f64, ((p.y - r.min.y) / k) as f64);
    for e in ui.input(|i| i.events.clone()) {
        match e {
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } if out.contains_pointer() && r.contains(pos) => {
                let (x, y) = unit(pos);
                s.pointer(x, y, false, Phase::Down);
            }
            egui::Event::PointerButton { button: egui::PointerButton::Primary, pressed: false, .. } | egui::Event::PointerGone => s.pointer(0.0, 0.0, false, Phase::Up),
            egui::Event::PointerMoved(p) if s.drag != Drag::None => {
                let (x, y) = unit(p);
                s.pointer(x, y, false, Phase::Move);
            }
            _ => {}
        }
    }
    if out.double_clicked()
        && let Some(p) = out.interact_pointer_pos()
        && !s.on.contains(&Switch::Pencil)
    {
        let (x, y) = unit(p);
        s.pointer(x, y, true, Phase::Down);
        s.drag = Drag::None;
    }
    if out.hovered() {
        let wheel = ui.input(|i| i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y } else { 0.0 }).sum::<f32>());
        if wheel != 0.0 {
            s.zoom(if wheel > 0.0 { 10 } else { -10 });
        }
    }
}

fn grid_button(ui: &mut Ui, g: &(String, String), n: usize, on: bool) -> bool {
    let (r, out) = ui.allocate_exact_size(vec2(44.0, 56.0), Sense::click());
    out.widget_info(|| WidgetInfo::selected(Role::Button, true, on, format!("Layout {}", g.0)));
    ui.painter().rect_filled(
        r,
        3.0,
        if on {
            YELLOW
        } else if out.hovered() || out.has_focus() {
            hex(0x434755)
        } else {
            CONTROL
        },
    );
    let page = Page { grid: g.0.clone(), rh: g.1.clone(), ..Page::new("") };
    for c in layout(&page, n, 0.05, 0.04) {
        let at = vec2(5.0 + c.x as f32 * 34.0, 5.0 + c.y as f32 * 46.0);
        ui.painter().rect_filled(Rect::from_min_size(r.min + at, vec2(c.w as f32 * 34.0, c.h as f32 * 46.0)), 0.0, PAPER);
    }
    out.clicked()
}

fn board_side(ui: &mut Ui, s: &mut State) {
    let has = |x: Switch| s.on.contains(&x);
    let mode = [("All pages", on(has(Switch::Spreads)), Switch::Spreads), ("Pencil", on(has(Switch::Pencil)), Switch::Pencil), ("Lettering", on(!has(Switch::Bare)), Switch::Bare)];
    if let Some(x) = flow(ui, &mode) {
        s.toggle(x);
    }
    if let Some(i) = s.script.panel_index(&s.panel) {
        let q = s.script.panels[i].clone();
        heading(ui, &format!("Panel {}", panel_label(&s.script, i)));
        if !q.text.is_empty() {
            para(ui, &q.text, SMALL.of(SOFT));
        }
        para(ui, "Dialogue and sounds: click one, then drag it on the page", LABEL);
        for (k, l) in q.lines.iter().enumerate() {
            board_line(ui, s, &q, k, l);
        }
        if let Some(what) = flow(ui, &[("Add balloon", Btn::Main, "add"), ("Add sound", Btn::Plain, "add-sound"), ("Add caption", Btn::Plain, "add-caption")]) {
            s.line_do(what);
        }
        if q.lines.iter().any(|l| l.is_sound() || l.is_speech()) && btn(ui, "Design for this scene", Btn::Plain) {
            s.todo.push(Job::Scene(Fit::Panel));
        }
        para(ui, "Picture", LABEL);
        let mut pics = vec![(if q.image.is_empty() { "Choose picture" } else { "Change picture" }, Btn::Plain, "choose")];
        if !q.image.is_empty() {
            pics.extend([
                ("Zoom in", Btn::Plain, "in"),
                ("Zoom out", Btn::Plain, "out"),
                ("Fill panel", Btn::Plain, "fit"),
                ("Remove sparkles", Btn::Plain, "clean"),
                ("Remove", Btn::Quiet, "clear"),
                (if q.cutout.is_empty() { "Add cut-out" } else { "Change cut-out" }, Btn::Plain, "cutout"),
            ]);
            if !q.cutout.is_empty() {
                pics.push(("Remove cut-out", Btn::Quiet, "uncut"));
            }
        }
        if !q.sketch.is_empty() {
            pics.push(("Rub out sketch", Btn::Quiet, "rub"));
        }
        match flow(ui, &pics) {
            Some("choose") => s.todo.push(Job::Picture),
            Some("clean") => s.todo.push(Job::Clean),
            Some("cutout") => s.todo.push(Job::Cutout),
            Some("in") => s.zoom(15),
            Some("out") => s.zoom(-15),
            Some(what) => s.panel_do(what),
            None => {}
        }
        if let Some(what) = flow(
            ui,
            &[
                ("Add panel", Btn::Plain, "add"),
                ("Move earlier", Btn::Plain, "up"),
                ("Move later", Btn::Plain, "down"),
                ("Add note", Btn::Plain, "remark"),
                ("Delete panel", Btn::Quiet, "delete"),
            ],
        ) {
            s.panel_do(what);
        }
    }
    page_ops(ui, s);
    let Some(i) = s.script.page_index(&s.page) else { return };
    let page = s.script.pages[i].clone();
    let n = s.script.panels_of(&page.id).len();
    para(ui, "Panel layout", LABEL);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
        for (j, g) in grid_choices(n).into_iter().enumerate() {
            let me = if page.grid.is_empty() { j == 0 } else { page.grid == g.0 && page.rh == g.1 };
            if grid_button(ui, &g, n, me) {
                s.change_script("", |x| (x.pages[i].grid, x.pages[i].rh) = g);
            }
        }
    });
    let mono = Look { font: Font::Mono, ..SMALL.of(INK) };
    let w = ui.available_width();
    ui.horizontal_top(|ui| {
        cell(ui, w * 0.62 - 3.0, |ui| edit_box(ui, s, spot("page.grid", &page.id), mono, true, "a a b / c c c"));
        cell(ui, w * 0.38 - 3.0, |ui| edit_box(ui, s, spot("page.rh", &page.id), mono, true, "1, 1.5"));
    });
    if let Some(why) = grid_fault(&page.grid, &page.rh, page.in_grid(n)) {
        para(ui, &format!("{why}, so the usual layout is shown"), LABEL.of(MAGENTA));
    }
    para(ui, "Gutter", LABEL);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for color in ["#ffffff", "#000000", "#f3ead7", "#0f1a2e"] {
            let me = page.gutter == color;
            let (r, out) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
            out.widget_info(|| WidgetInfo::selected(Role::Button, true, me, format!("Gutter {color}")));
            let edge = egui::Stroke::new(
                2.0,
                if me {
                    YELLOW
                } else if out.has_focus() {
                    CYAN
                } else {
                    EDGE
                },
            );
            ui.painter().rect(r, 0.0, hex(hex_color(color).unwrap_or(0)), edge, egui::StrokeKind::Inside);
            if out.clicked() {
                s.change_script("", |x| x.pages[i].gutter = color.into());
            }
        }
        if btn(ui, "On every page", Btn::Quiet) {
            s.change_script("", |x| x.pages.iter_mut().for_each(|p| p.gutter = page.gutter.clone()));
        }
    });
    if btn(ui, "Design this page for its scenes", Btn::Plain) {
        s.todo.push(Job::Scene(Fit::Page));
    }
    if btn(ui, "Reset all lettering on this page", Btn::Quiet) {
        s.page_do("places");
    }
}

/// One line of the chosen panel. The chosen line can be changed here.
fn board_line(ui: &mut Ui, s: &mut State, q: &crate::core::Panel, k: usize, l: &Line) {
    let who = PLAIN.size(14.0, 19.0).head().of(if l.is_sound() { MAGENTA } else { CYAN });
    let words = SMALL.of(INK);
    if s.line != Some(k) {
        let out = block(ui, ("line", k), &l.show(), RAISED, CONTROL, Margin::same(8), |ui| {
            fit(ui, &l.speaker(), ui.available_width(), who);
            para(ui, &l.text, words);
        });
        if out.clicked() {
            s.leave();
            s.line = Some(k);
        }
        return;
    }
    Frame::new().fill(CHOSEN).inner_margin(8.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        edit_box(ui, s, Spot { name: "line.who", id: q.id.clone(), n: k }, who, true, "WHO");
        edit_box(ui, s, Spot { name: "line.text", id: q.id.clone(), n: k }, words, true, "What they say");
        let p = place_of(&q.lines, k);
        para(ui, &format!("Size {}%", p.size), LABEL);
        if let Some(n) = slider(ui, "Size of the lettering", p.size as i64, 60, 160) {
            s.size(n as u64);
        }
        if l.is_sound() || l.is_speech() {
            line_design(ui, s, l);
        }
        let mut ops = vec![];
        if l.is_speech() {
            ops.push(("No tail", on(p.tail == "none"), "tail"));
            if k > 0 {
                ops.push(("Join to last", on(p.chain), "chain"));
            }
        }
        if l.is_sound() {
            ops.push(("Behind figure", on(l.behind), "behind"));
        }
        ops.push(("Reset place", Btn::Plain, "reset"));
        if k > 0 {
            ops.push(("Earlier", Btn::Plain, "earlier"));
        }
        if k + 1 < q.lines.len() {
            ops.push(("Later", Btn::Plain, "later"));
        }
        ops.push(("Delete", Btn::Quiet, "delete"));
        if let Some(what) = flow(ui, &ops) {
            s.line_do(what);
        }
        if l.is_sound() && l.behind && q.cutout.is_empty() {
            para(ui, "Shows once the panel has a cut-out. Add one under Picture.", LABEL);
        }
        if l.is_speech() {
            let several = if p.tails() > 1 { p.tails() } else { 0 };
            let mut tails = vec![("Add tail".to_string(), Btn::Plain, None)];
            tails.extend((0..several).map(|n| (format!("Remove tail {}", n + 1), Btn::Quiet, Some(n))));
            match flow(ui, &tails) {
                Some(Some(n)) => s.remove_tail(n),
                Some(None) => s.add_tail(),
                None => {}
            }
        }
    });
}

/// The look of the chosen line: the usual one, a design, or one made for the scene.
fn line_design(ui: &mut Ui, s: &mut State, l: &Line) {
    para(ui, "Look", LABEL);
    let mut looks = vec![("Usual".to_string(), on(s.script.design(&l.design).is_none()), String::new())];
    looks.extend(s.script.designs.iter().filter(|d| d.suits(l)).map(|d| (d.name.clone(), on(d.id == l.design), d.id.clone())));
    // The studio's designs, but not the ones the script has already taken in.
    let studio = s.shelf.designs.iter().filter(|d| d.suits(l) && same_look(&s.script.designs, d).is_none());
    looks.extend(studio.map(|d| (format!("{} (studio)", d.name), Btn::Plain, d.id.clone())));
    if let Some(id) = flow(ui, &looks) {
        s.use_design(&id);
    }
    let edit = if s.script.design(&l.design).is_some() { "Edit design" } else { "New design" };
    match flow(ui, &[("Fit to scene", Btn::Plain, "fit"), (edit, Btn::Plain, edit)]) {
        Some("fit") => s.todo.push(Job::Scene(Fit::Line)),
        Some("Edit design") => {
            s.go(Screen::Designs);
            s.design = l.design.clone();
        }
        Some(_) => {
            s.design_do(if l.is_sound() { "sound" } else { "balloon" });
            s.use_design(&s.design.clone());
            s.screen = Screen::Designs;
        }
        None => {}
    }
}

// ---- designs ----

/// The words a design is shown with: the first line that has it, or else a sound's own name.
fn sample(s: &State, d: &Design) -> String {
    let said = s.script.design_at(&d.id).map(|(i, k)| s.script.panels[i].lines[k].text.clone()).filter(|t| !t.is_empty());
    said.unwrap_or(
        if d.is_sound() && !d.name.is_empty() {
            &d.name
        } else if d.is_sound() {
            "BOOM"
        } else {
            "What was that?"
        }
        .into(),
    )
}

/// The chosen design, in its scene when a script uses it, then the studio's designs and those of the open script.
fn designs(ui: &mut Ui, s: &mut State, shots: &mut Shots) {
    let Some(fonts) = s.fonts.clone() else { return };
    if let Some(what) = flow(ui, &[("New sound", Btn::Main, "sound"), ("New balloon", Btn::Plain, "balloon")]) {
        s.design_do(what);
    }
    ui.add_space(10.0);
    let Some(d) = s.any_design(&s.design).cloned() else {
        empty(ui, "Every sound and balloon has the usual look. Make a design here, or finish a panel in Boards and press Design for this scene.");
        return;
    };
    let wide = ui.available_width();
    let used = s.script.design_at(&d.id).and_then(|(i, _)| Some((i, s.box_of(i)?, s.script.page_index(&s.script.panels[i].page)?)));
    if let Some((i, b, page)) = used {
        let w = wide.min(400.0 * (b.w / b.h) as f32);
        let k = w / b.w as f32;
        let (r, out) = ui.allocate_exact_size(vec2(w, b.h as f32 * k), Sense::click());
        let label = format!("Panel {}", panel_label(&s.script, i));
        out.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{label}, open in Boards")));
        if let Some(tex) = shots.page(ui.ctx(), s, "scene", page, (PAGE_W as f32 * k).min(2400.0)) {
            let uv = |x: f64, y: f64| pos2((x / PAGE_W) as f32, (y / PAGE_H) as f32);
            ui.painter().image(tex.id(), r, Rect::from_min_max(uv(b.x, b.y), uv(b.x + b.w, b.y + b.h)), Color32::WHITE);
        }
        if out.has_focus() {
            outline(ui, r, 2.0, CYAN);
        }
        let n = s.script.panels.iter().flat_map(|q| &q.lines).filter(|l| l.design == d.id).count();
        para(ui, &format!("{label}{}. Click it to open Boards.", if n > 1 { format!(" and {} more", n - 1) } else { String::new() }), LABEL);
        if out.clicked() {
            s.go(Screen::Boards);
            s.pick_panel(&s.script.panels[i].id.clone());
        }
    } else {
        let size = vec2(wide.min(640.0), 300.0);
        let (r, _) = ui.allocate_exact_size(size, Sense::hover());
        if let Some(tex) = shots.design(ui.ctx(), &fonts, &d, &sample(s, &d), size, CARD) {
            picture(ui, &tex, r);
        }
        para(
            ui,
            if s.script.design(&d.id).is_some() {
                "Not used yet. In Boards, choose a sound or balloon and pick this design under Look."
            } else {
                "To use it in any script, choose a sound or balloon in Boards and pick it under Look. The script gets its own copy, so changes here leave finished pages alone."
            },
            LABEL,
        );
    }
    let here = format!("Only in {}, {}", s.story.name, s.script.name);
    let part = |all: &[Design], sound: bool| all.iter().filter(|x| x.is_sound() == sound).cloned().collect::<Vec<_>>();
    let own: Vec<Design> = s.script.designs.iter().filter(|d| same_look(&s.shelf.designs, d).is_none() || d.id == s.design).cloned().collect();
    for (title, list) in [("Studio sounds", part(&s.shelf.designs, true)), ("Studio balloons", part(&s.shelf.designs, false)), (here.as_str(), own)] {
        if list.is_empty() {
            continue;
        }
        ui.add_space(10.0);
        heading(ui, title);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(12.0);
            for x in list {
                let size = vec2(168.0, 104.0);
                let (r, out) = ui.allocate_exact_size(size + vec2(0.0, 24.0), Sense::click());
                let me = x.id == s.design;
                out.widget_info(|| WidgetInfo::selected(Role::Button, true, me, &x.name));
                let card = Rect::from_min_size(r.min, size);
                if ui.is_rect_visible(r)
                    && let Some(tex) = shots.design(ui.ctx(), &fonts, &x, &sample(s, &x), size, CARD)
                {
                    picture(ui, &tex, card);
                }
                if me || out.has_focus() {
                    outline(ui, card, 3.0, if me { YELLOW } else { CYAN });
                }
                // A child of its own, so the row goes on from the card and not from its name.
                let mut below = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(card.left_bottom() + vec2(0.0, 4.0), r.max)));
                fit(&mut below, &x.name, size.x, LABEL.of(if me { INK } else { MUTED }));
                if out.clicked() {
                    s.leave();
                    s.design = x.id.clone();
                }
            }
        });
    }
}

/// Choices that each show themselves: a name drawn in its own font, shape or effect.
fn tiles(ui: &mut Ui, shots: &mut Shots, fonts: &Fonts, kind: &str, what: &'static str, list: &[&'static str], now: &str) -> Option<(&'static str, String)> {
    const GAP: f32 = 6.0;
    let mut out = None;
    let sound = kind == "sound";
    let per = if what == "shape" && sound { 4 } else { 3 };
    // A balloon would leave its letters too small to judge, so a font is always shown as a sound.
    let (kind, sound) = if what == "font" { ("sound", true) } else { (kind, sound) };
    let size = vec2((ui.available_width() - GAP * (per - 1) as f32) / per as f32, 44.0);
    for row in list.chunks(per) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for name in row {
                let (r, hit) = ui.allocate_exact_size(size, Sense::click());
                let (me, label) = (*name == now, name[..1].to_uppercase() + &name[1..]);
                hit.widget_info(|| WidgetInfo::selected(Role::Button, true, me, &label));
                // An effect reaches far past its letters and a balloon has room around it, so only the middle is shown.
                let zoom = if what == "effect" && *name != "none" || !sound { 1.4 } else { 1.0 };
                let mut d = Design::new(&format!("tile {kind} {what} {name}"), kind, "");
                (d.letters, d.edge, d.width) = if sound { ("#e9e6df".into(), "#111216".into(), 4) } else { (String::new(), String::new(), d.width) };
                match what {
                    "font" => d.font = name.to_string(),
                    "shape" => d.shape = name.to_string(),
                    _ if *name != "none" => (d.effect, d.power) = (name.to_string(), 120),
                    _ => {}
                }
                let text = if sound { name.to_uppercase() } else { label };
                match shots.design(ui.ctx(), fonts, &d, &text, size * zoom, TILE) {
                    Some(tex) => drop(ui.painter().image(tex.id(), r, Rect::from_center_size(pos2(0.5, 0.5), Vec2::splat(1.0 / zoom)), Color32::WHITE)),
                    None => drop(ui.painter().rect_filled(r, 0.0, CONTROL)),
                }
                if me || hit.has_focus() || hit.hovered() {
                    outline(
                        ui,
                        r,
                        2.0,
                        if hit.has_focus() {
                            CYAN
                        } else if me {
                            YELLOW
                        } else {
                            MUTED
                        },
                    );
                }
                if hit.clicked() {
                    out = Some((what, name.to_string()));
                }
            }
        });
    }
    out
}

fn design_side(ui: &mut Ui, s: &mut State, shots: &mut Shots) {
    let Some(fonts) = s.fonts.clone() else { return };
    let Some(d) = s.any_design(&s.design).cloned() else { return };
    let studio = s.script.design(&d.id).is_none();
    para(ui, if studio { "Studio design" } else { "This script's own design" }, LABEL);
    edit_box(ui, s, spot(if studio { "shelf.name" } else { "design.name" }, &d.id), HEADING, true, "Name");
    // First, so they are never below the long list of settings.
    let mut ops = vec![("Copy", Btn::Plain, "copy"), ("Delete design", Btn::Quiet, "delete")];
    if !studio && same_look(&s.shelf.designs, &d).is_none() {
        ops.insert(0, ("Save to studio", Btn::Main, "keep"));
    }
    if let Some(what) = flow(ui, &ops) {
        s.design_do(what);
    }
    let Some(d) = s.any_design(&s.design).cloned() else { return };
    let mut picked: Option<(&str, String)> = None;
    para(ui, "Shape", LABEL);
    picked = tiles(ui, shots, &fonts, &d.kind, "shape", d.shapes(), &d.shape).or(picked);
    para(ui, "Letters", LABEL);
    picked = tiles(ui, shots, &fonts, &d.kind, "font", &FONTS, &d.font).or(picked);
    if d.is_sound() {
        para(ui, "Effect", LABEL);
        picked = tiles(ui, shots, &fonts, &d.kind, "effect", &EFFECTS, if d.effect.is_empty() { "none" } else { &d.effect }).or(picked);
    }
    para(ui, "Colours", LABEL);
    let parts: &[(&str, &str)] = if d.is_sound() {
        &[("letters", "Letters"), ("fade", "Letters, foot"), ("spark", "Effect"), ("edge", "Outline"), ("fill", "Burst behind"), ("shadow", "Shadow")]
    } else {
        &[("letters", "Words"), ("edge", "Outline"), ("fill", "Paper")]
    };
    for (part, label) in parts.iter().filter(|p| p.0 != "spark" || !d.effect.is_empty() && d.effect != "drip") {
        let said = match *part {
            "letters" => &d.letters,
            "edge" => &d.edge,
            "fill" => &d.fill,
            "fade" => &d.fade,
            "spark" => &d.spark,
            _ => &d.shadow,
        };
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(vec2(104.0, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_width(104.0);
                para(ui, label, SMALL.of(INK));
            });
            let Some(c) = d.color(part) else {
                if btn(ui, "Add", Btn::Plain) {
                    picked = Some((part, if *part == "fill" { "#ffd21f" } else { "#000000" }.into()));
                }
                return;
            };
            let mut rgb = [(c >> 16) as u8, (c >> 8) as u8, c as u8];
            let out = ui.color_edit_button_srgb(&mut rgb);
            out.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Colour of {label}")));
            if out.changed() {
                picked = Some((part, format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])));
            }
            if !said.is_empty() && btn(ui, if d.is_sound() && ["fill", "shadow", "fade"].contains(part) { "Take away" } else { "Usual" }, Btn::Quiet) {
                picked = Some((part, String::new()));
            }
        });
    }
    let mut now = d.clone();
    for (name, label, lo, hi, both) in NUMBERS {
        // Only what can be seen to change.
        let idle = name == "force" && ["straight", "round", "whisper", "box"].contains(&d.shape.as_str())
            || name == "depth" && d.color("shadow").is_none()
            || name == "power" && d.effect.is_empty();
        // Only an arc can bend the other way.
        let lo = if name == "force" && d.shape != "arc" { 0 } else { lo };
        let Some(n) = now.number(name).filter(|_| (both || d.is_sound()) && !idle) else { continue };
        para(ui, &format!("{label}  {n}"), LABEL);
        if let Some(n) = slider(ui, label, *n, lo, hi) {
            picked = Some((name, n.to_string()));
        }
    }
    if let Some((name, v)) = picked {
        s.leave();
        s.set_design(name, &v);
        if name == "shadow" && !v.is_empty() && d.depth == 0 {
            s.set_design("depth", "20");
        }
    }
}

fn spreads(ui: &mut Ui, s: &mut State, shots: &mut Shots) {
    let size = vec2(THUMB_W, THUMB_W * (PAGE_H / PAGE_W) as f32);
    let pairs = facing(&s.script);
    let per = (((ui.available_width() + 26.0) / (THUMB_W * 2.0 + 28.0)) as usize).max(1);
    let mut open = None;
    for (n, row) in pairs.chunks(per).enumerate() {
        ui.push_id(n, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for pair in row {
                    for one in [pair.0, pair.1] {
                        cell(ui, THUMB_W, |ui| {
                            let (r, out) = ui.allocate_exact_size(size, if one.is_some() { Sense::click() } else { Sense::hover() });
                            let Some(i) = one else { return };
                            let me = s.script.pages[i].id == s.page;
                            out.widget_info(|| WidgetInfo::selected(Role::Button, true, me, format!("Page {}", i + 1)));
                            if ui.is_rect_visible(r) {
                                match shots.page(ui.ctx(), s, "thumb", i, THUMB_W) {
                                    Some(tex) => picture(ui, &tex, r),
                                    None => drop(ui.painter().rect_filled(r, 0.0, CONTROL)),
                                }
                            }
                            if me && s.to_part == s.page {
                                s.to_part.clear();
                                ui.scroll_to_rect(r.expand(24.0), None);
                            }
                            if me || out.has_focus() {
                                outline(ui, r, 3.0, if me { YELLOW } else { CYAN });
                            }
                            fit(ui, &format!("{}  {}", i + 1, s.script.pages[i].title), THUMB_W, LABEL.of(if me { YELLOW } else { MUTED }));
                            if out.double_clicked() {
                                open = Some((i, true));
                            } else if out.clicked() {
                                open = Some((i, false));
                            }
                        });
                    }
                    ui.add_space(22.0);
                }
            });
        });
        ui.add_space(16.0);
    }
    if let Some((i, whole)) = open {
        s.pick_page(&s.script.pages[i].id.clone());
        s.to_top = whole;
        if whole {
            s.toggle(Switch::Spreads);
        }
    }
}

// ---- table read and notes ----

fn read(ui: &mut Ui, s: &mut State) {
    let n = s.script.pages.len();
    let to = (s.from + READ_PAGES).min(n);
    for i in s.from.min(to)..to {
        para(ui, &format!("Page {}", i + 1), HEADING.size(19.0, 25.0).of(MUTED));
        for (k, q) in s.script.panels_of(&s.script.pages[i].id).into_iter().enumerate() {
            let q = s.script.panels[q].clone();
            for (j, l) in q.lines.iter().enumerate().filter(|(_, l)| !l.is_note()) {
                let out = block(ui, (&q.id, j), &l.show(), NONE, RAISED, Margin::symmetric(8, 3), |ui| {
                    ui.horizontal_top(|ui| {
                        cell(ui, 40.0, |ui| para(ui, &(k + 1).to_string(), SMALL.size(13.0, 24.0).of(DIM)));
                        cell(ui, 144.0, |ui| {
                            ui.add_space(2.0);
                            fit(ui, &l.speaker(), 144.0, PLAIN.size(16.0, 24.0).head().of(voice(l)));
                        });
                        words_of(ui, l, PLAIN.size(16.0, 24.0));
                    });
                });
                if out.clicked() {
                    s.jump(&s.script_file.key.clone(), &q.id);
                }
            }
        }
        ui.add_space(16.0);
    }
    ui.horizontal(|ui| {
        if s.from > 0 && btn(ui, "Earlier pages", Btn::Plain) {
            s.turn(false);
        }
        if to < n && btn(ui, &format!("Read on from page {}", to + 1), Btn::Main) {
            s.turn(true);
        }
    });
}

fn remarks(ui: &mut Ui, s: &mut State) {
    let shown: Vec<Remark> = s.script.remarks.iter().filter(|r| !r.done || s.on.contains(&Switch::Done)).cloned().collect();
    if shown.is_empty() {
        empty(ui, "No open notes. Select a panel in Script or Boards and press Add note.");
    }
    for r in shown {
        let at = if let Some(q) = s.script.panel_index(&r.on) {
            format!("Panel {}", panel_label(&s.script, q))
        } else if let Some(p) = s.script.page_index(&r.on) {
            format!("Page {}", p + 1)
        } else {
            "Something that is gone".into()
        };
        ui.push_id(&r.id, |ui| {
            Frame::new().fill(RAISED).inner_margin(12.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if btn(ui, &at, Btn::Plain) {
                        s.jump(&s.script_file.key.clone(), &r.on);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if btn(ui, "Delete", Btn::Quiet) {
                            s.remark_do(&r.id, "delete");
                        }
                        if btn(ui, if r.done { "Open again" } else { "Done" }, Btn::Plain) {
                            s.remark_do(&r.id, "done");
                        }
                    });
                });
                edit_box(ui, s, spot("remark.text", &r.id), PLAIN, true, "What should change?");
                edit_box(ui, s, spot("remark.reply", &r.id), SMALL.of(CYAN), !r.reply.is_empty(), "Answer");
            });
        });
        ui.add_space(4.0);
    }
}

fn remarks_side(ui: &mut Ui, s: &mut State) {
    heading(ui, "Show");
    if btn(ui, "Finished notes too", on(s.on.contains(&Switch::Done))) {
        s.toggle(Switch::Done);
    }
    para(ui, "Notes are never lettered. An agent can read them, answer them and mark them done.", SMALL);
}

// ---- versions ----

fn compare(ui: &mut Ui, s: &mut State) {
    if s.compared == 0 {
        empty(
            ui,
            if s.versions.is_empty() { "No versions yet. Saving one keeps the script exactly as it is now, for good." } else { "Choose a version to see what changed since then." },
        );
        return;
    }
    heading(ui, &format!("From version {} to the draft", s.compared));
    if s.diff.iter().all(|d| d.change == Change::Same) {
        para(ui, "Nothing has changed.", PLAIN.of(MUTED));
        return;
    }
    ui.add_space(6.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    let text = view_diff(&s.diff);
    for l in text.lines().take(1200) {
        let (fill, color) = if l.starts_with('+') {
            (hex(0x12303A), INK)
        } else if l.starts_with('-') {
            (hex(0x3A1626), INK)
        } else {
            (NONE, DIM)
        };
        Frame::new().fill(fill).inner_margin(Margin::symmetric(8, 1)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            para(ui, l, PLAIN.size(13.5, 20.0).of(color));
        });
    }
    if text.lines().nth(1200).is_some() {
        para(ui, "The first 1200 lines are shown. comic script-compare gives all of them.", LABEL);
    }
}

fn compare_side(ui: &mut Ui, s: &mut State) {
    heading(ui, "Save this version");
    edit_box(ui, s, spot("version", ""), PLAIN, true, "A name, like First draft");
    if btn(ui, "Save version", Btn::Main) {
        s.todo.push(Job::NewVersion);
    }
    if !s.versions.is_empty() {
        heading(ui, "Saved versions");
    }
    for (n, name, created) in s.versions.clone().into_iter().rev() {
        let me = n == s.compared;
        let title = format!("{n}  {}", if name.is_empty() { "No name" } else { &name });
        let out = block(ui, ("version", n), &title, if me { CHOSEN } else { RAISED }, CONTROL, Margin::same(9), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            fit(ui, &title, ui.available_width(), PLAIN.size(16.0, 21.0).head().of(if me { YELLOW } else { INK }));
            para(ui, &ago(&created, now()), LABEL);
            if me && btn(ui, "Go back to this", Btn::Plain) {
                s.todo.push(Job::Restore(n));
            }
        });
        if out.clicked() {
            s.todo.push(Job::Compare(n));
        }
    }
    if s.compared > 0 {
        para(ui, "Going back first saves the draft as a new version, so nothing is lost.", LABEL);
    }
}

// ---- characters ----

fn cast(ui: &mut Ui, s: &mut State, shots: &mut Shots) {
    if s.sheet_file.key.is_empty() {
        empty(ui, if s.cast.is_empty() { "No characters yet. Press New on the right to make the first." } else { "Choose a character on the right." });
        return;
    }
    edit_box(ui, s, spot("sheet.name", ""), HEADING.size(28.0, 34.0), false, "Name");
    edit_box(ui, s, spot("sheet.title", ""), PLAIN.of(SOFT), false, "Who they are, in a line");
    ui.add_space(8.0);
    photos(ui, s, shots);
    if btn(ui, "Add photo", Btn::Plain) {
        s.todo.push(Job::Photo);
    }
    ui.add_space(8.0);
    para(ui, "Also called", LABEL);
    edit_box(ui, s, spot("sheet.aliases", ""), PLAIN, true, "Other names, with commas between them");
    ui.add_space(6.0);
    reading(ui, s, spot("sheet.intro", ""), "the opening words", "A few words to start with");
    for (i, n) in s.sheet.sections.clone().into_iter().enumerate() {
        ui.add_space(22.0);
        ui.push_id(&n.id, |ui| {
            let w = ui.available_width();
            let top = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                cell(ui, w - 150.0, |ui| edit_box(ui, s, spot("part.title", &n.id), HEADING.size(22.0, 28.0), false, "Heading"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if btn(ui, "Delete", Btn::Quiet) {
                        s.part_do(&n.id, "delete");
                    }
                    if i > 0 && btn(ui, "Up", Btn::Quiet) {
                        s.part_do(&n.id, "up");
                    }
                });
            });
            if s.to_part == n.id {
                s.to_part.clear();
                top.response.scroll_to_me(Some(Align::TOP));
            }
            reading(ui, s, spot("part.text", &n.id), &n.title, "Write here");
        });
    }
    ui.add_space(12.0);
    if btn(ui, "Add section", Btn::Plain) {
        s.part_do("", "add");
    }
}

fn photos(ui: &mut Ui, s: &mut State, shots: &mut Shots) {
    let w = ui.available_width();
    let mut rows: Vec<Vec<(usize, Vec2, Option<TextureHandle>)>> = vec![vec![]];
    let mut x = 0.0;
    for (i, p) in s.sheet.photos.iter().enumerate() {
        let tex = shots.photo(ui.ctx(), &s.root, &p.file);
        let size = tex.as_ref().map_or(Vec2::splat(PHOTO_H), |t| {
            let [tw, th] = t.resolution().map(|n| n as f32);
            let pw = (PHOTO_H * tw / th).clamp(60.0, w);
            vec2(pw, (pw * th / tw).min(PHOTO_H * 2.0))
        });
        if x > 0.0 && x + size.x > w {
            rows.push(vec![]);
            x = 0.0;
        }
        x += size.x + 10.0;
        rows.last_mut().expect("there is always a row").push((i, size, tex));
    }
    for row in rows {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (i, size, tex) in row {
                cell(ui, size.x, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 3.0);
                    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
                    match tex {
                        Some(t) => picture(ui, &t, r),
                        None => {
                            ui.painter().rect_filled(r, 0.0, RAISED);
                            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "Opening", egui::FontId::new(12.0, Font::Talk.family()), MUTED);
                        }
                    }
                    edit_box(ui, s, Spot { name: "photo.caption", id: String::new(), n: i }, LABEL, false, "Caption");
                    if s.on.contains(&Switch::Photos)
                        && let Some(what) = flow(ui, &[("First", Btn::Quiet, "first"), ("Remove", Btn::Quiet, "drop")])
                    {
                        s.photo_do(i, what);
                    }
                });
            }
        });
        ui.add_space(8.0);
    }
}

fn cast_side(ui: &mut Ui, s: &mut State) {
    heading(ui, "Characters");
    let mut all: Vec<_> = s.cast.iter().map(|c| (c.name.clone(), format!("@{}", c.id))).map(|(name, key)| (name, on(key == s.sheet_file.key), key)).collect();
    all.push(("+ New".into(), Btn::Quiet, String::new()));
    match flow(ui, &all) {
        Some(key) if key.is_empty() => s.ask(Some(Ask::New(New::Sheet))),
        Some(key) => s.open(&key),
        None => {}
    }
    if s.sheet_file.key.is_empty() {
        return;
    }
    if btn(ui, "Arrange photos", on(s.on.contains(&Switch::Photos))) {
        s.toggle(Switch::Photos);
    }
    let parts: Vec<_> = s.sheet.sections.iter().map(|n| (n.title.clone(), n.id.clone())).collect();
    if parts.len() > 2 {
        heading(ui, "On this sheet");
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (title, id) in parts {
                if block(ui, ("part", &id), &format!("Go to {title}"), NONE, RAISED, Margin::symmetric(6, 5), |ui| fit(ui, &title, ui.available_width(), SMALL.of(SOFT))).clicked()
                {
                    s.to_part = id;
                }
            }
        });
    }
    if s.story_file.key.is_empty() {
        return;
    }
    heading(ui, "Appears in");
    para(ui, &s.story.name.clone(), LABEL);
    let first = |n: usize| if n > 60 { ", the first 60 shown" } else { "" };
    let (numbers, on) = (s.story.numbers(), beats_with(&s.story, &s.sheet));
    para(ui, &format!("{} beats{}", on.len(), first(on.len())), SMALL.of(INK));
    let list: Vec<_> = on.iter().take(60).map(|i| (numbers[*i].clone(), Btn::Plain, s.story.beats[*i].id.clone())).collect();
    if let Some(id) = flow(ui, &list) {
        s.jump(&s.story_file.key.clone(), &id);
    }
    if s.script_file.key.is_empty() {
        return;
    }
    let on = panels_with(&s.script, &s.sheet);
    para(ui, &format!("{} panels in {}{}", on.len(), s.script.name, first(on.len())), SMALL.of(INK));
    let list: Vec<_> = on.iter().take(60).map(|i| (panel_label(&s.script, *i), Btn::Plain, s.script.panels[*i].id.clone())).collect();
    if let Some(id) = flow(ui, &list) {
        s.jump(&s.script_file.key.clone(), &id);
    }
}

// ---- find and settings ----

fn find(ui: &mut Ui, s: &mut State) {
    edit_box(ui, s, spot("find", ""), PLAIN.size(17.0, 26.0), true, "Look for words in every story, script and character, then press Enter");
    ui.add_space(8.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    let hits = std::mem::take(&mut s.hits);
    for (i, x) in hits.iter().take(200).enumerate() {
        let out = block(ui, ("hit", i), &x.text, NONE, RAISED, Margin::symmetric(8, 7), |ui| {
            ui.horizontal_top(|ui| {
                cell(ui, 64.0, |ui| fit(ui, &x.at, 64.0, PLAIN.size(16.0, 21.0).head().of(YELLOW)));
                ui.vertical(|ui| {
                    fit(ui, &x.text.replace('\n', "  "), ui.available_width(), PLAIN);
                    para(ui, &x.doc, LABEL);
                });
            });
        });
        if out.clicked() {
            s.jump(&x.doc, &x.id);
        }
    }
    if hits.len() > 200 {
        para(ui, &format!("The first 200 of {}", hits.len()), LABEL);
    }
    s.hits = hits;
}

fn settings(ui: &mut Ui, s: &mut State) {
    ui.spacing_mut().item_spacing.y = 9.0;
    heading(ui, "Where everything is kept");
    fit(ui, &s.root, ui.available_width(), Look { font: Font::Mono, ..PLAIN });
    if let Some(job) = flow(ui, &[("Open folder", Btn::Plain, Job::Reveal), ("Use another folder", Btn::Plain, Job::ChooseData)]) {
        s.todo.push(job);
    }
    ui.add_space(12.0);
    heading(ui, "Check my work");
    let bad = s.issues.iter().filter(|i| i.level == "error").count();
    para(ui, &if s.issues.is_empty() { "Nothing to report.".into() } else { format!("Problems: {bad}. Worth a look: {}.", s.issues.len() - bad) }, SMALL);
    let mut open = None;
    for (i, x) in s.issues.iter().take(40).enumerate() {
        let out = block(ui, ("issue", i), &x.text, NONE, RAISED, Margin::symmetric(4, 2), |ui| {
            ui.horizontal_top(|ui| {
                cell(ui, 254.0, |ui| fit(ui, &format!("{}, {}", x.doc, x.at), 254.0, SMALL.of(if x.level == "error" { MAGENTA } else { INK })));
                fit(ui, &x.text, ui.available_width(), SMALL);
            });
        });
        if out.clicked() {
            open = Some(x.doc.clone());
        }
    }
    if let Some(doc) = open {
        s.open(&doc);
    }
    if s.issues.len() > 40 {
        para(ui, &format!("The first 40 of {}. The Agent view has all of them.", s.issues.len()), LABEL);
    }
    if btn(ui, "Check again", Btn::Plain) {
        s.todo.push(Job::Check);
    }
    if !s.story_file.key.is_empty() {
        ui.add_space(12.0);
        copies(ui, s);
        let title = format!("Deleted scripts of {}", s.story.name);
        deleted(ui, s, true, &title, "Each is kept whole, with all its versions. Choose one to bring it back.");
    }
    deleted(ui, s, false, "Deleted storyboards", "Each is kept whole, with its beats and scripts. Choose one to bring it back.");
    ui.add_space(12.0);
    heading(ui, "Work with an agent");
    para(
        ui,
        "comic.exe, next to this program, does everything the window does. An agent can run it, or use it as an MCP server on this computer. It never opens a network connection. Changes show up here within a second, and what you are typing is kept.",
        SMALL,
    );
    if let Some(job) = flow(ui, &[("Copy MCP settings", Btn::Plain, Job::CopyMcp), ("Copy command", Btn::Plain, Job::CopyCommand)]) {
        s.todo.push(job);
    }
    ui.add_space(12.0);
    heading(ui, "Keys");
    ui.spacing_mut().item_spacing.y = 1.0;
    for (key, what) in [
        ("Ctrl+N", "new beat or panel"),
        ("Ctrl+Enter", "new beat or panel while typing"),
        ("Tab", "from action to dialogue to the next beat"),
        ("Alt+Up, Alt+Down", "move a beat or panel"),
        ("Left, Right", "turn the page, when you are not typing"),
        ("Ctrl+Page Up, Ctrl+Page Down", "turn the page, also while typing"),
        ("Esc", "stop typing, then let go of what is chosen"),
        ("Ctrl+Z, Ctrl+Y", "undo, redo"),
        ("Ctrl+F", "find"),
        ("Ctrl+E", "Human or Agent view"),
    ] {
        ui.horizontal_top(|ui| {
            cell(ui, 200.0, |ui| para(ui, key, SMALL.of(INK)));
            para(ui, what, SMALL);
        });
    }
}

/// The deleted scripts, or the deleted stories, to choose from.
fn deleted(ui: &mut Ui, s: &mut State, scripts: bool, title: &str, about: &str) {
    let of = s.deleted.iter().rev().filter(|d| d.doc.contains('/') == scripts);
    let list: Vec<_> = of.cloned().collect();
    if list.is_empty() {
        return;
    }
    ui.add_space(12.0);
    heading(ui, title);
    para(ui, about, SMALL);
    ui.spacing_mut().item_spacing.y = 2.0;
    for d in list {
        let when = ago(&d.backup, now());
        if kept_row(ui, &d.backup, &format!("{}, {when}", d.name), &d.name, &format!("deleted {when}"), "Bring back...") {
            s.ask(Some(Ask::BringBack(d)));
        }
    }
    ui.spacing_mut().item_spacing.y = 9.0;
}

/// One thing Settings can bring back: a row that is pressed as a whole.
fn kept_row(ui: &mut Ui, id: &str, label: &str, name: &str, about: &str, does: &str) -> bool {
    block(ui, ("kept", id, label), label, RAISED, CONTROL, Margin::symmetric(12, 9), |ui| {
        ui.horizontal(|ui| {
            let left = ui.cursor().min.x;
            fit(ui, name, 180.0, Look { font: Font::Bold, ..PLAIN });
            ui.add_space((left + 190.0 - ui.cursor().min.x).max(0.0));
            fit(ui, about, ui.available_width() - 110.0, SMALL.of(SOFT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| para(ui, does, SMALL.of(INK)));
        });
    })
    .clicked()
}

/// Earlier states of the open storyboard.
fn copies(ui: &mut Ui, s: &mut State) {
    heading(ui, &format!("Go back to earlier beats of {}", s.story.name));
    para(
        ui,
        "Before the beats change, a copy of them is kept. If something went wrong, choose how it was before. The beats of now are kept first, so you can always return. Scripts are not touched.",
        SMALL,
    );
    if s.copies.is_empty() {
        para(ui, "No copies yet. The first one is made with your next change.", LABEL);
        return;
    }
    let count = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    ui.spacing_mut().item_spacing.y = 2.0;
    for k in s.copies.clone() {
        let when = ago(&k.name, now());
        let differ = match k.differ {
            0 => "same beats as now".into(),
            n => format!("{} different from now", count(n, "beat")),
        };
        let more = if k.more > 0 { format!(", before {} in a row", count(k.more + 1, "change")) } else { String::new() };
        let about = format!("{}, {}, {differ}{more}", count(k.beats, "beat"), count(k.words, "word"));
        if kept_row(ui, &k.name, &format!("{when}: {about}"), &when, &about, "Go back...") {
            s.ask(Some(Ask::Restore(k.name)));
        }
    }
    ui.spacing_mut().item_spacing.y = 9.0;
    let all = s.on.contains(&Switch::Copies);
    if (all || s.copies.len() < s.copies_all) && btn(ui, &if all { "Show fewer".into() } else { format!("Show every copy ({})", s.copies_all) }, Btn::Quiet) {
        s.toggle(Switch::Copies);
        s.todo.push(Job::Backups);
    }
}

// ---- small questions ----

fn ask(ctx: &egui::Context, s: &mut State) {
    let card = Frame::new().fill(SIDE).stroke(egui::Stroke::new(2.0, PAPER)).inner_margin(24.0);
    egui::Modal::new(egui::Id::unique("ask")).frame(card).backdrop_color(Color32::from_black_alpha(153)).show(ctx, |ui| {
        ui.set_width(420.0);
        ui.spacing_mut().item_spacing.y = 12.0;
        let title = HEADING.size(22.0, 26.0);
        let mut close = false;
        match s.ask.clone() {
            None => {}
            Some(Ask::New(what)) => {
                let (name, empty) = match what {
                    New::Story => ("New story", "Start empty, or load a beat script in Markdown."),
                    New::Script => ("New script", "Made from the beats: one panel each, five to a page. After that the two are separate."),
                    New::Sheet => ("New character", "Start empty, or load a character sheet in Markdown."),
                };
                caption(ui, name, title);
                edit_box(ui, s, spot("new", ""), PLAIN.size(16.0, 24.0), true, "Name");
                let file = s.value(&spot("file", ""));
                para(ui, &if file.is_empty() { empty.into() } else { format!("From {file}") }, SMALL);
                if s.bad {
                    para(ui, &s.note.clone(), SMALL.of(MAGENTA));
                }
                let mut choices = vec![("Create", Btn::Main, Some(Job::Create)), ("Load a file", Btn::Plain, Some(Job::ChooseFile)), ("Cancel", Btn::Quiet, None)];
                if what == New::Script {
                    choices.remove(1);
                }
                match flow(ui, &choices) {
                    Some(Some(job)) => s.todo.push(job),
                    Some(None) => close = true,
                    None => {}
                }
            }
            Some(Ask::Restore(b)) => {
                caption(ui, "Go back to these beats?", title);
                para(ui, &format!("{} returns to how it was {}. A copy of how it is now is kept first.", s.story.name, ago(&b, now())), PLAIN.of(SOFT));
                match flow(ui, &[("Go back", Btn::Main, true), ("Cancel", Btn::Quiet, false)]) {
                    Some(true) => s.todo.push(Job::RestoreBackup(b)),
                    Some(false) => close = true,
                    None => {}
                }
            }
            Some(Ask::Delete(k)) => {
                let whole = k == Kind::Story;
                caption(ui, if whole { "Delete this storyboard?" } else { "Delete this script?" }, title);
                let count = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
                let versions = if s.versions.is_empty() { String::new() } else { format!(" and {}", count(s.versions.len(), "saved version")) };
                let (has, stays) = if whole {
                    let has = format!("{} has {} and {}.", s.story.name, count(s.story.beats.len(), "beat"), count(s.scripts.len(), "script"));
                    (has, "Its beats and scripts go with it. Characters, pictures, designs and other stories stay as they are. All of it goes to the backups first, and Settings can bring it back.")
                } else {
                    let has = format!("{} has {}{versions}.", s.script.name, count(s.script.pages.len(), "page"));
                    (has, "The beats and the other scripts stay as they are. The whole script goes to the backups first, and Settings can bring it back.")
                };
                para(ui, &has, PLAIN.of(INK));
                para(ui, stays, SMALL);
                ui.horizontal(|ui| {
                    let cancel = button(ui, "Cancel", Btn::Main);
                    let delete = button(ui, if whole { "Delete storyboard" } else { "Delete script" }, Btn::Plain);
                    // Enter means Cancel, until Tab goes to the other one.
                    if !cancel.has_focus() && !delete.has_focus() {
                        cancel.request_focus();
                    }
                    close = cancel.clicked();
                    if delete.clicked() {
                        s.todo.push(if whole { Job::DeleteStory } else { Job::DeleteScript });
                    }
                });
            }
            Some(Ask::BringBack(d)) => {
                let script = d.doc.contains('/');
                caption(ui, if script { "Bring this script back?" } else { "Bring this storyboard back?" }, title);
                let with = if script { "the versions" } else { "the scripts" };
                para(ui, &format!("{} returns as it was {}, with {with} its backup holds.", d.name, ago(&d.backup, now())), PLAIN.of(SOFT));
                if let Some(c) = s.stories.iter().chain(&s.scripts).find(|c| c.key == d.doc) {
                    let to = if script { "scripts" } else { "storyboards" };
                    para(ui, &format!("It takes the place of {}, which goes to the deleted {to} whole.", c.name), PLAIN.of(INK));
                }
                match flow(ui, &[("Bring back", Btn::Main, true), ("Cancel", Btn::Quiet, false)]) {
                    Some(true) => s.todo.push(Job::BringBack(d)),
                    Some(false) => close = true,
                    None => {}
                }
            }
            Some(Ask::Gone(k, name, words)) => {
                caption(ui, if k == Kind::Story { "This storyboard was deleted" } else { "This script was deleted" }, title);
                para(ui, &format!("{name} was deleted outside this window, so it was closed."), PLAIN.of(INK));
                let kept = if words { "What you had just typed is kept with it in the backups. " } else { "" };
                para(ui, &format!("{kept}Settings can bring it back."), SMALL);
                close = btn(ui, "OK", Btn::Main);
            }
            Some(Ask::Export) => {
                caption(ui, "Export", title);
                let all: &[(&str, Btn, &'static str)] = match s.screen {
                    Screen::Beats => &[("Markdown", Btn::Plain, "md"), ("PDF", Btn::Plain, "pdf")],
                    Screen::Cast => &[("Markdown", Btn::Plain, "md")],
                    _ => &[
                        ("Finished pages, PDF", Btn::Main, "pages"),
                        ("This page, PNG", Btn::Plain, "png"),
                        ("Every page, PNG", Btn::Plain, "all png"),
                        ("This page for print, JPG", Btn::Plain, "print"),
                        ("Script, PDF", Btn::Plain, "pdf"),
                        ("Script, Markdown", Btn::Plain, "md"),
                    ],
                };
                if let Some(format) = flow(ui, all) {
                    s.todo.push(Job::Export(format));
                }
                close = btn(ui, "Cancel", Btn::Quiet);
            }
        }
        if close {
            s.ask(None);
        }
    });
}
