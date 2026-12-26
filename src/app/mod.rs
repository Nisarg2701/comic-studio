//! The window: `state` holds what it knows, `draw` shows it, `jobs` does the work on the disk.

mod draw;
mod jobs;
mod state;
#[cfg(test)]
mod tests;
mod widgets;

use crate::core::*;
use crate::store::*;
use draw::Shots;
use eframe::egui;
use state::*;
use std::sync::Arc;
use std::time::Duration;

/// Seconds between two looks at the disk.
const TICK: f64 = 0.7;

#[derive(Default)]
struct Studio {
    s: State,
    shots: Shots,
    next: f64,
    /// The window was asked to close while something could not be saved.
    leaving: bool,
}

impl Studio {
    fn new(root: &str, fonts: Res<Fonts>) -> Studio {
        let mut a = Studio::default();
        a.s.seed = now() as u64 ^ (std::process::id() as u64) << 32;
        match fonts {
            Ok(f) => a.s.fonts = Some(Arc::new(f)),
            Err(e) => a.s.warn(e.0),
        }
        if !root.is_empty() {
            a.s.open_root(root);
        }
        a
    }
}

impl eframe::App for Studio {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let t = ctx.input(|i| i.time);
        if t >= self.next {
            self.s.sync();
            self.next = t + TICK;
        }
        ctx.request_repaint_after(Duration::from_secs_f64((self.next - t).max(0.05)));
        if ctx.input(|i| i.viewport().close_requested()) && !self.s.save_all() && !self.leaving {
            self.leaving = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.s.warn(format!("{}. Close again to leave without it.", self.s.note));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let s = &mut self.s;
        widgets::keys(s, &ctx);
        if ctx.input(|i| !i.pointer.any_down()) {
            s.arrive();
        }
        draw::draw(ui, s, &mut self.shots);
        let (rev, todo) = (s.rev, std::mem::take(&mut s.todo));
        let busy = !todo.is_empty();
        for job in todo {
            s.do_job(job, &ctx);
        }
        if s.agent && s.agent_rev != s.rev {
            s.read_agent();
            ctx.request_repaint();
        }
        if busy || s.rev != rev || s.ed.focus {
            ctx.request_repaint();
        }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.s.save_all();
    }
}

/// Three panels on a yellow page.
fn icon(n: usize) -> egui::IconData {
    let c = draw::logo(n);
    egui::IconData { width: n as u32, height: n as u32, rgba: c.px }
}

/// Opens the window and stays until it is closed. `--data FOLDER` opens that folder for this run only.
pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = match &args[..] {
        [flag, folder, ..] if flag == "--data" => folder.clone(),
        _ => crate::cli::load_settings().data,
    };
    let viewport = egui::ViewportBuilder::default().with_title("Comic Studio").with_inner_size([1360.0, 820.0]).with_min_inner_size([980.0, 600.0]).with_icon(icon(64));
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    let done = eframe::run_native(
        "Comic Studio",
        options,
        Box::new(move |cc| {
            widgets::set_style(&cc.egui_ctx);
            Ok(Box::new(Studio::new(&root, app_fonts())))
        }),
    );
    if let Err(e) = done {
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Comic Studio").set_description(format!("The window could not be opened: {e}")).show();
    }
}
