//! The look: a comic page in the making. Square panels with gutters between them, press black, real paper,
//! and process inks that each mean one thing: cyan is speech, magenta is sound, yellow is where you are.

use super::state::*;
use crate::core::{Block, Runs, Style, blocks};
use eframe::egui;
use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use egui::{
    Color32, CornerRadius, FontFamily, FontId, Frame, Id, Key, Label, Margin, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, WidgetInfo,
    accesskit::Role, pos2, vec2,
};
use std::sync::Arc;

pub const INK: Color32 = hex(0xE9E6DF);
pub const SOFT: Color32 = hex(0xB9BAC1);
pub const MUTED: Color32 = hex(0x8B8D96);
pub const DIM: Color32 = hex(0x858791);
pub const GROUND: Color32 = hex(0x111216);
pub const RAIL: Color32 = hex(0x0B0C0F);
pub const SIDE: Color32 = hex(0x16171C);
pub const CONTROL: Color32 = hex(0x24262E);
pub const CHOSEN: Color32 = hex(0x2B2E38);
pub const RAISED: Color32 = hex(0x1C1E25);
pub const EDGE: Color32 = hex(0x363944);
pub const PAPER: Color32 = hex(0xF3EEE2);
pub const CYAN: Color32 = hex(0x35B6DC);
pub const MAGENTA: Color32 = hex(0xE8478B);
pub const YELLOW: Color32 = hex(0xFFD21F);
pub const NONE: Color32 = Color32::TRANSPARENT;

pub const fn hex(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Font {
    Talk,
    Bold,
    Head,
    Mono,
}

impl Font {
    pub fn family(self) -> FontFamily {
        match self {
            Font::Talk => FontFamily::Proportional,
            Font::Mono => FontFamily::Monospace,
            Font::Bold => FontFamily::Name("bold".into()),
            Font::Head => FontFamily::Name("head".into()),
        }
    }
}

/// How a text looks. `lh` is its line height.
#[derive(Clone, Copy)]
pub struct Look {
    pub size: f32,
    pub lh: f32,
    pub font: Font,
    pub color: Color32,
}

pub const PLAIN: Look = Look { size: 14.0, lh: 21.0, font: Font::Talk, color: INK };
pub const SMALL: Look = Look { size: 13.0, lh: 19.0, font: Font::Talk, color: MUTED };
pub const LABEL: Look = Look { size: 12.0, lh: 17.0, font: Font::Talk, color: MUTED };
pub const HEADING: Look = Look { size: 20.0, lh: 26.0, font: Font::Head, color: INK };

impl Look {
    pub fn of(self, color: Color32) -> Look {
        Look { color, ..self }
    }
    pub fn size(self, size: f32, lh: f32) -> Look {
        Look { size, lh, ..self }
    }
    pub fn head(self) -> Look {
        Look { font: Font::Head, ..self }
    }
    pub fn format(self) -> TextFormat {
        TextFormat { font_id: FontId::new(self.size, self.font.family()), color: self.color, line_height: Some(self.lh), valign: egui::Align::Center, ..Default::default() }
    }
    pub fn job(self, text: &str, w: f32) -> LayoutJob {
        let mut job = LayoutJob::single_section(text.into(), self.format());
        job.wrap.max_width = w;
        job
    }
}

/// Text that cannot be edited, wrapped to the space there is.
pub fn para(ui: &mut Ui, text: &str, look: Look) {
    let w = ui.available_width();
    ui.add(Label::new(look.job(text, w)).wrap());
}

pub fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    para(ui, text, HEADING);
}

/// One line, cut with an ellipsis when it is wider than `w`.
pub fn fit(ui: &mut Ui, text: &str, w: f32, look: Look) {
    let mut job = look.job(text.lines().next().unwrap_or(""), w);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let g = ui.fonts_mut(|f| f.layout_job(job));
    ui.add(Label::new(g));
}

/// A piece of a row with a fixed width.
pub fn cell(ui: &mut Ui, w: f32, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_width(w);
        add(ui);
    });
}

#[derive(Clone, Copy, PartialEq)]
pub enum Btn {
    Plain,
    On,
    Quiet,
    Main,
}

pub fn on(yes: bool) -> Btn {
    if yes { Btn::On } else { Btn::Plain }
}

pub fn btn(ui: &mut Ui, label: &str, kind: Btn) -> bool {
    button(ui, label, kind).clicked()
}

pub fn button(ui: &mut Ui, label: &str, kind: Btn) -> Response {
    let look = Look {
        size: 15.0,
        lh: 18.0,
        font: Font::Head,
        color: if kind == Btn::Main {
            GROUND
        } else if kind == Btn::Quiet {
            MUTED
        } else {
            INK
        },
    };
    let mut job = look.job(label, (ui.max_rect().width() - 20.0).max(60.0));
    job.wrap.max_rows = 1;
    let g = ui.fonts_mut(|f| f.layout_job(job));
    let (r, out) = ui.allocate_exact_size(g.size() + vec2(20.0, 14.0), Sense::click());
    out.widget_info(|| WidgetInfo::selected(Role::Button, true, kind == Btn::On, label));
    let (rest, over, down) = match kind {
        Btn::Main => (YELLOW, hex(0xFFE05E), hex(0xE8BD10)),
        Btn::On => (hex(0x3A3D49), hex(0x323541), hex(0x434755)),
        Btn::Quiet => (NONE, hex(0x323541), hex(0x434755)),
        Btn::Plain => (CONTROL, hex(0x323541), hex(0x434755)),
    };
    let fill = if out.is_pointer_button_down_on() {
        down
    } else if out.hovered() {
        over
    } else {
        rest
    };
    let edge = if out.has_focus() {
        Stroke::new(2.0, CYAN)
    } else if kind == Btn::On {
        Stroke::new(1.0, YELLOW)
    } else {
        Stroke::NONE
    };
    // The main button is printed a little out of register, and pressing it brings the inks together.
    let slip = if kind == Btn::Main && !out.is_pointer_button_down_on() { 2.0 } else { 0.0 };
    if slip > 0.0 {
        ui.painter().rect_filled(r.translate(vec2(slip, slip)), 0.0, MAGENTA);
    }
    let r = r.translate(vec2(-slip / 2.0, -slip / 2.0));
    ui.painter().rect(r, 0.0, fill, edge, StrokeKind::Inside);
    ui.painter().galley(r.min + vec2(10.0, 8.0), g, look.color);
    out
}

/// A caption box: ink on yellow, as wide as its words.
pub fn caption(ui: &mut Ui, text: &str, look: Look) {
    let g = ui.fonts_mut(|f| f.layout_job(look.head().of(GROUND).job(text, ui.available_width() - 16.0)));
    let (r, out) = ui.allocate_exact_size(g.size() + vec2(16.0, 6.0), Sense::hover());
    out.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    ui.painter().rect_filled(r, 0.0, YELLOW);
    ui.painter().galley(r.min + vec2(8.0, 4.0), g, GROUND);
}

/// Words lettered as they would be on a page: speech in a balloon with its tail toward the speaker, a caption in a box.
pub fn balloon(ui: &mut Ui, text: &str, look: Look, tail: bool) {
    let g = ui.fonts_mut(|f| f.layout_job(look.of(GROUND).job(text, ui.available_width() - 36.0)));
    let (r, out) = ui.allocate_exact_size(g.size() + vec2(36.0, 8.0), Sense::hover());
    out.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    let body = Rect::from_min_max(r.min + vec2(10.0, 0.0), r.max);
    ui.painter().rect_filled(body, if tail { 14.0 } else { 0.0 }, PAPER);
    if tail {
        let y = r.min.y + 4.0 + look.lh / 2.0;
        ui.painter().add(egui::Shape::convex_polygon(vec![pos2(r.min.x, y + 3.0), pos2(body.min.x + 5.0, y - 5.0), pos2(body.min.x + 5.0, y + 5.0)], PAPER, Stroke::NONE));
    }
    ui.painter().galley(body.min + vec2(13.0, 4.0), g, GROUND);
}

/// A sound, lettered on a slant.
pub fn sound(ui: &mut Ui, text: &str, look: Look) {
    let g = ui.fonts_mut(|f| f.layout_job(look.head().of(MAGENTA).job(text, ui.available_width() - 10.0)));
    let (r, out) = ui.allocate_exact_size(g.size() + vec2(10.0, 8.0), Sense::hover());
    out.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    // A long sound would climb out of its row.
    let turn = -(4.0 / g.size().x.max(1.0)).min(0.05);
    ui.painter().add(egui::epaint::TextShape::new(r.min + vec2(10.0, 6.0), g, MAGENTA).with_angle(turn));
}

/// Printer's dots that grow toward the lower right corner of `r`.
pub fn halftone(ui: &Ui, r: Rect, color: Color32) {
    let step = 9.0;
    let (nx, ny) = ((r.width() / step) as usize, (r.height() / step) as usize);
    for y in 0..ny {
        for x in 0..nx {
            let part = (x as f32 / nx as f32 + y as f32 / ny as f32 - 0.9) / 1.1;
            if part > 0.05 {
                let shift = if y % 2 == 0 { 0.0 } else { step / 2.0 };
                ui.painter().circle_filled(r.min + vec2(x as f32 * step + shift + 2.0, y as f32 * step + 5.0), part * step * 0.55, color);
            }
        }
    }
}

/// A panel with nothing in it yet but a balloon that says what to do.
pub fn empty(ui: &mut Ui, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().min(560.0), 210.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, SIDE);
    halftone(ui, r.shrink(4.0), CHOSEN);
    outline(ui, r, 2.0, PAPER);
    let mut inside = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(26.0, 34.0))));
    balloon(&mut inside, text, PLAIN.size(15.0, 22.0), true);
}

/// The small drawing before a screen's name, 16 by 16.
pub fn glyph(ui: &mut Ui, name: &str, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(16.0, 21.0), Sense::hover());
    let o = pos2(r.min.x, r.center().y - 9.5);
    let p = ui.painter();
    let at = |x: f32, y: f32| o + vec2(x, y);
    let full = |x, y, w, h| p.rect_filled(Rect::from_min_size(at(x, y), vec2(w, h)), 0.0, color);
    let pen = Stroke::new(1.6, color);
    let line = |a: (f32, f32), b: (f32, f32)| p.line_segment([at(a.0, a.1), at(b.0, b.1)], pen);
    let frame = |x, y, w, h| p.rect_stroke(Rect::from_min_size(at(x, y), vec2(w, h)), 0.0, pen, StrokeKind::Inside);
    match name {
        "Beats" => [5.0, 12.0, 8.0, 14.0].iter().enumerate().for_each(|(i, h)| {
            full(i as f32 * 4.2, 15.0 - h, 3.0, *h);
        }),
        "Boards" => {
            full(1.0, 1.0, 14.0, 6.0);
            full(1.0, 9.0, 6.0, 6.0);
            full(9.0, 9.0, 6.0, 6.0);
        }
        "Table read" => {
            p.rect_stroke(Rect::from_min_size(at(1.0, 2.0), vec2(14.0, 9.0)), 4.0, pen, StrokeKind::Inside);
            line((4.0, 10.5), (3.0, 15.0));
            line((3.0, 15.0), (8.0, 10.5));
        }
        "Notes" => {
            frame(1.0, 1.0, 14.0, 14.0);
            full(7.0, 4.0, 2.0, 5.0);
            full(7.0, 10.5, 2.0, 2.0);
        }
        "Versions" => {
            frame(1.0, 4.0, 10.0, 11.0);
            line((4.0, 1.8), (14.2, 1.8));
            line((14.2, 1.0), (14.2, 12.0));
        }
        "Characters" => {
            p.circle_stroke(at(8.0, 5.0), 3.4, pen);
            p.add(egui::Shape::line(vec![at(1.5, 15.0), at(3.5, 11.0), at(12.5, 11.0), at(14.5, 15.0)], pen));
        }
        "Designs" => {
            let star = (0..16).map(|i| egui::Vec2::angled(i as f32 * std::f32::consts::TAU / 16.0) * if i % 2 == 0 { 7.6 } else { 4.4 });
            p.add(egui::Shape::closed_line(star.map(|v| at(8.0, 8.0) + v).collect(), pen));
        }
        "Find" => {
            p.circle_stroke(at(6.5, 6.5), 4.8, pen);
            line((10.0, 10.0), (15.0, 15.0));
        }
        "Settings" => [(3.5, 11.0), (8.0, 5.0), (12.5, 9.0)].iter().for_each(|(y, x)| {
            line((1.0, *y), (15.0, *y));
            p.circle_filled(at(*x, *y), 2.4, color);
        }),
        // A page of script.
        _ => {
            frame(2.0, 1.0, 12.0, 14.0);
            [4.5, 7.5, 10.5].iter().for_each(|y| {
                line((5.0, *y), (11.0, *y));
            });
        }
    }
}

/// Buttons in rows no wider than the space there is. Gives back what the pressed one stands for.
pub fn flow<L: AsRef<str>, T: Clone>(ui: &mut Ui, items: &[(L, Btn, T)]) -> Option<T> {
    let mut out = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (label, kind, what) in items {
            if btn(ui, label.as_ref(), *kind) {
                out = Some(what.clone());
            }
        }
    });
    out
}

/// A block that can be clicked, with other things in it. `label` is what a screen reader says.
pub fn block(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, label: &str, fill: Color32, over: Color32, pad: Margin, add: impl FnOnce(&mut Ui)) -> Response {
    let w = ui.available_width();
    let out = ui.scope_builder(UiBuilder::new().id_salt(id).sense(Sense::click()), |ui| {
        let r = ui.response();
        let edge = if r.has_focus() { Stroke::new(1.0, CYAN) } else { Stroke::NONE };
        Frame::new().fill(if r.contains_pointer() { over } else { fill }).stroke(edge).inner_margin(pad).show(ui, |ui| {
            ui.set_width(w - pad.leftf() - pad.rightf() - 2.0 * edge.width);
            add(ui);
        });
    });
    out.response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    out.response
}

pub fn field_id(p: &Spot) -> Id {
    Id::unique(("field", p))
}

/// An editable text as wide as the space there is. `boxed` draws the field even when nobody is typing in it.
pub fn edit_box(ui: &mut Ui, s: &mut State, p: Spot, look: Look, boxed: bool, hint: &str) {
    let id = field_id(&p);
    let mine = s.ed.spot == p;
    let typing = mine && !s.ed.arrive && ui.memory(|m| m.has_focus(id));
    let mut text = if mine { s.ed.text.clone() } else { s.value(&p) };
    let mut frame = Frame::new();
    if boxed || typing {
        frame = frame.fill(GROUND).stroke(Stroke::new(1.0, if typing { YELLOW } else { EDGE })).inner_margin(Margin::symmetric(9, 6));
    }
    let mut lay = |ui: &Ui, t: &dyn egui::TextBuffer, w: f32| -> Arc<egui::Galley> { ui.fonts_mut(|f| f.layout_job(look.job(t.as_str(), w))) };
    let ghost = RichText::new(hint).font(FontId::new(look.size, look.font.family())).color(DIM).line_height(Some(look.lh));
    let special_tab = ["beat.action", "beat.lines", "panel.text", "panel.lines"].contains(&p.name);
    let mut out =
        TextEdit::multiline(&mut text).id(id).frame(frame).desired_width(ui.available_width()).desired_rows(1).lock_focus(special_tab).hint_text(ghost).layouter(&mut lay).show(ui);
    let r = &out.response.response;
    r.widget_info(|| WidgetInfo { label: Some(hint.into()), ..WidgetInfo::text_edit(true, &text, &text, hint) });
    let caret = out.cursor_range.map(|c| c.primary.index.0).map(|n| text.char_indices().nth(n).map_or(text.len(), |(b, _)| b));
    // While another field waits for the keyboard, the one that still has it must not take the edit back.
    if ui.memory(|m| m.has_focus(id)) && (mine || !s.ed.focus || r.gained_focus() || r.changed()) {
        if !mine {
            s.clicked_into(p);
        }
        s.ed.caret = caret.unwrap_or(s.ed.caret);
        if r.changed() {
            s.typed(text, caret.unwrap_or(0));
        }
    } else if mine && s.ed.focus {
        s.ed.focus = false;
        r.request_focus();
        r.scroll_to_me(None);
        out.state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(text.chars().count()))));
        out.state.store(ui.ctx(), id);
    }
}

/// A formatted text, `w` wide.
fn rich_job(runs: &Runs, base: Look, w: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = w;
    for (text, style) in runs {
        let mut f = match style {
            Style::Bold => Look { font: Font::Bold, ..base.of(INK) }.format(),
            Style::Mark => Look { size: 11.5, ..base.of(DIM) }.format(),
            _ => base.format(),
        };
        f.italics = *style == Style::Italic;
        job.append(text, 0.0, f);
    }
    job
}

/// Markdown as a page to read.
pub fn rich(ui: &mut Ui, text: &str) {
    let say = |ui: &mut Ui, runs: &Runs, look: Look| {
        let w = ui.available_width();
        ui.add(Label::new(rich_job(runs, look, w)).wrap());
    };
    ui.spacing_mut().item_spacing.y = 4.0;
    for b in blocks(text) {
        match b {
            Block::Gap => ui.add_space(6.0),
            Block::Head(r) => {
                ui.add_space(6.0);
                say(ui, &r, PLAIN.size(16.0, 22.0).head());
            }
            Block::Text(r) => say(ui, &r, PLAIN),
            Block::Item(sign, deep, r) => {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(deep.min(4) as f32 * 18.0);
                    cell(ui, if sign.is_empty() { 16.0 } else { 24.0 }, |ui| {
                        if sign.is_empty() {
                            let (r, _) = ui.allocate_exact_size(vec2(5.0, PLAIN.lh), Sense::hover());
                            ui.painter().rect_filled(Rect::from_center_size(r.center(), vec2(5.0, 5.0)), 0.0, MUTED);
                        } else {
                            para(ui, &sign, PLAIN.of(MUTED));
                        }
                    });
                    let w = ui.available_width();
                    cell(ui, w, |ui| say(ui, &r, PLAIN));
                });
            }
            Block::Table(rows) => table(ui, &rows),
        }
    }
}

/// A table whose columns are as wide as their words need, and share what is left when that is too much.
fn table(ui: &mut Ui, rows: &[Vec<Runs>]) {
    const GAP: f32 = 22.0;
    let n = rows[0].len().max(1);
    let all = ui.available_width() - GAP * (n - 1) as f32;
    let look = |i: usize| if i == 0 { LABEL } else { PLAIN };
    let need = |ui: &Ui, c: usize| {
        let one = |(i, r): (usize, &Vec<Runs>)| ui.fonts_mut(|f| f.layout_job(rich_job(&r[c], look(i), f32::INFINITY))).size().x + 1.0;
        rows.iter().enumerate().map(one).fold(24.0, f32::max)
    };
    let need: Vec<f32> = (0..n).map(|c| need(ui, c)).collect();
    // Narrow columns keep what they need; the wide ones divide the rest.
    let mut share = all / n as f32;
    for _ in 0..n {
        let small: Vec<f32> = need.iter().copied().filter(|w| *w <= share).collect();
        if small.len() == n {
            break;
        }
        share = (all - small.iter().sum::<f32>()) / (n - small.len()) as f32;
    }
    let wide = |w: f32| if w <= share { w } else { share.max(24.0) };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, 0.0);
        for (i, r) in rows.iter().enumerate() {
            let row = ui.horizontal_top(|ui| {
                for (c, runs) in r.iter().enumerate() {
                    cell(ui, wide(need[c]), |ui| {
                        ui.add_space(5.0);
                        let first = if i > 0 && c == 0 { Look { font: Font::Bold, ..look(i) } } else { look(i) };
                        let w = ui.available_width();
                        ui.add(Label::new(rich_job(runs, first, w)).wrap());
                        ui.add_space(6.0);
                    });
                }
            });
            let r = row.response.rect;
            ui.painter().hline(
                r.min.x..=r.min.x + need.iter().map(|w| wide(*w)).sum::<f32>() + GAP * (n - 1) as f32,
                r.max.y,
                Stroke::new(1.0, if i == 0 { EDGE } else { CONTROL }),
            );
        }
    });
}

/// A long text to read, and to edit as it was typed once it is clicked.
pub fn reading(ui: &mut Ui, s: &mut State, p: Spot, name: &str, hint: &str) {
    let text = s.value(&p);
    if text.trim().is_empty() || writing(ui, s, &p) {
        return edit_box(ui, s, p, PLAIN, false, hint);
    }
    // The words line up with what stands above and below; only the ground under the mouse reaches further out.
    let wide = ui.available_rect_before_wrap().expand2(vec2(9.0, 0.0));
    let mut page = ui.new_child(UiBuilder::new().max_rect(wide));
    let read = block(&mut page, ("read", &p), &format!("Edit {name}"), NONE, RAISED, Margin::symmetric(9, 6), |ui| rich(ui, &text));
    // Only the inner part counts, or every text would push what follows it further out.
    ui.advance_cursor_after_rect(page.min_rect().expand2(vec2(-9.0, 0.0)));
    if read.clicked() {
        s.edit(p);
    }
}

/// Whether someone is writing in this field, or about to.
pub fn writing(ui: &Ui, s: &State, p: &Spot) -> bool {
    s.ed.spot == *p && (s.ed.focus || ui.memory(|m| m.has_focus(field_id(p))))
}

/// The keys that work everywhere, taken before any field sees them.
pub fn keys(s: &mut State, ctx: &egui::Context) {
    use egui::Modifiers as M;
    let press = |m: M, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
    let id = field_id(&s.ed.spot);
    let typing = !s.ed.spot.name.is_empty() && ctx.memory(|m| m.has_focus(id));
    if typing {
        let left = press(M::COMMAND, Key::Enter) && s.enter(true) || !s.ed.spot.long() && press(M::NONE, Key::Enter) && s.enter(false);
        if left && field_id(&s.ed.spot) != id {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        if ["beat.action", "beat.lines", "panel.text", "panel.lines"].contains(&s.ed.spot.name) && press(M::NONE, Key::Tab) {
            s.tab();
        }
    }
    // One step out at a time: an open menu closes itself, then the question, the typing, the line, the beat or panel.
    if !egui::Popup::is_any_open(ctx) && press(M::NONE, Key::Escape) {
        // egui has already taken the keyboard from the field.
        let typing = !s.ed.spot.name.is_empty() && ctx.memory(|m| m.had_focus_last_frame(id));
        if s.ask.is_some() || typing || s.agent {
            s.leave();
        } else if s.screen == Screen::Boards && s.line.is_some() {
            s.leave();
            s.line = None;
        } else {
            s.unpick();
        }
        s.ask = None;
        ctx.memory_mut(|m| m.surrender_focus(id));
    }
    if s.ask.is_some() || s.root.is_empty() {
        return;
    }
    let beats = s.screen == Screen::Beats;
    let one = |s: &mut State, what: &str| {
        if s.blank() {
            // There is no story to put a beat in.
        } else if beats {
            s.beat_do(what)
        } else if matches!(s.screen, Screen::Script | Screen::Boards) {
            s.panel_do(what)
        }
    };
    // The longer chord first: a plain Ctrl+Z would also answer to Ctrl+Shift+Z.
    if press(M::COMMAND | M::SHIFT, Key::Z) || press(M::COMMAND, Key::Y) {
        s.todo.push(Job::Redo);
    }
    if press(M::COMMAND, Key::Z) {
        s.todo.push(Job::Undo);
    }
    if press(M::COMMAND, Key::S) {
        s.todo.push(Job::Save);
    }
    if press(M::COMMAND, Key::F) {
        s.set_agent(false);
        s.go(Screen::Find);
    }
    if press(M::COMMAND, Key::E) {
        s.set_agent(!s.agent);
    }
    if press(M::COMMAND, Key::PageDown) {
        s.page_do("next");
    }
    if press(M::COMMAND, Key::PageUp) {
        s.page_do("back");
    }
    if s.agent {
        return;
    }
    if press(M::COMMAND, Key::N) {
        one(s, "add");
    }
    if press(M::ALT, Key::ArrowUp) {
        one(s, "up");
    }
    if press(M::ALT, Key::ArrowDown) {
        one(s, "down");
    }
    // In a field, on a slider or in a menu the arrows have their own work.
    if !egui::Popup::is_any_open(ctx) && ctx.memory(|m| m.focused().is_none()) {
        let whole = s.screen == Screen::Boards;
        if press(M::NONE, Key::ArrowRight) || whole && press(M::NONE, Key::ArrowDown) {
            s.turn(true);
        }
        if press(M::NONE, Key::ArrowLeft) || whole && press(M::NONE, Key::ArrowUp) {
            s.turn(false);
        }
    }
}

/// A number from `lo` to `hi` on a line. `label` is for a screen reader.
pub fn slider(ui: &mut Ui, label: &str, n: i64, lo: i64, hi: i64) -> Option<i64> {
    let w = ui.available_width();
    let (r, out) = ui.allocate_exact_size(vec2(w, 18.0), Sense::click_and_drag());
    out.widget_info(|| WidgetInfo::slider(true, n as f64, label));
    ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(0.0, 7.0), vec2(w, 4.0)), 2.0, EDGE);
    let part = (n - lo) as f32 / (hi - lo) as f32;
    ui.painter().circle_filled(pos2(r.min.x + 7.0 + part.clamp(0.0, 1.0) * (w - 14.0), r.center().y), 7.0, if out.has_focus() { CYAN } else { YELLOW });
    if out.has_focus() {
        let by = ui.input(|i| i.num_presses(Key::ArrowRight) as i64 - i.num_presses(Key::ArrowLeft) as i64);
        if by != 0 {
            return Some((n + by * ((hi - lo) / 20).max(1)).clamp(lo, hi));
        }
    }
    let p = out.interact_pointer_pos().filter(|_| out.is_pointer_button_down_on())?;
    Some(lo + (((p.x - r.min.x - 7.0) / (w - 14.0)).clamp(0.0, 1.0) * (hi - lo) as f32).round() as i64).filter(|m| *m != n)
}

pub fn outline(ui: &Ui, r: Rect, t: f32, color: Color32) {
    ui.painter().rect_stroke(r, CornerRadius::ZERO, Stroke::new(t, color), StrokeKind::Inside);
}

/// The fonts that ship with Windows, and the page font in case one is missing.
pub fn window_fonts() -> egui::FontDefinitions {
    let dir = std::env::var("SystemRoot").unwrap_or("C:/Windows".into()) + "/Fonts";
    let spare = crate::store::app_dir() + "/fonts/ComicNeue-Bold.ttf";
    let mut out = egui::FontDefinitions::empty();
    let mut add = |name: &str, path: &str, coords: &[(&[u8; 4], f32)]| {
        let Ok(bytes) = std::fs::read(path) else { return false };
        let mut data = egui::FontData::from_owned(bytes);
        data.tweak.coords = egui::epaint::text::VariationCoords::new(coords.iter().copied());
        out.font_data.insert(name.into(), Arc::new(data));
        true
    };
    add("talk", &format!("{dir}/segoeui.ttf"), &[]);
    add("bold", &format!("{dir}/seguisb.ttf"), &[]);
    add("head", &format!("{dir}/bahnschrift.ttf"), &[(b"wght", 600.0), (b"wdth", 87.5)]);
    if !add("mono", &format!("{dir}/CascadiaMono.ttf"), &[]) {
        add("mono", &format!("{dir}/consola.ttf"), &[]);
    }
    if !add("hindi", &format!("{dir}/Nirmala.ttc"), &[]) {
        add("hindi", &format!("{dir}/Nirmala.ttf"), &[]);
    }
    add("signs", &format!("{dir}/seguisym.ttf"), &[]);
    if out.font_data.is_empty() {
        let mut add_spare = |bytes| out.font_data.insert("talk".into(), Arc::new(egui::FontData::from_owned(bytes)));
        std::fs::read(spare).ok().and_then(&mut add_spare);
    }
    for (font, name) in [(Font::Talk, "talk"), (Font::Bold, "bold"), (Font::Head, "head"), (Font::Mono, "mono")] {
        let list = [name, "talk", "hindi", "signs"].iter().filter(|n| out.font_data.contains_key(**n)).map(|n| n.to_string()).collect();
        out.families.insert(font.family(), list);
    }
    out
}

pub fn set_style(ctx: &egui::Context) {
    ctx.set_fonts(window_fonts());
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|st| {
        st.interaction.selectable_labels = false;
        st.spacing.item_spacing = vec2(6.0, 6.0);
        let v = &mut st.visuals;
        v.panel_fill = GROUND;
        v.window_fill = SIDE;
        v.extreme_bg_color = GROUND;
        v.selection.bg_fill = hex(0x2D4F63);
        v.selection.stroke = Stroke::new(1.0, INK);
        v.text_cursor.stroke = Stroke::new(2.0, YELLOW);
        v.override_text_color = None;
        for x in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            x.corner_radius = CornerRadius::ZERO;
        }
    });
}
