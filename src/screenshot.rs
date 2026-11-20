use std::path::PathBuf;

use eframe::egui::{self, ViewportCommand};

/// Frames to wait before capturing so fonts, layout and cursor blink settle.
const SETTLE_FRAMES: u32 = 15;

/// Self-capture of the framebuffer, used because OS screen capture is blocked.
pub struct Screenshot {
    path: PathBuf,
    frames: u32,
    requested: bool,
}

impl Screenshot {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            frames: 0,
            requested: false,
        }
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        // Keep frames flowing; an idle egui app would never reach the settle count.
        ctx.request_repaint();
        self.frames += 1;
        if self.frames == SETTLE_FRAMES && !self.requested {
            self.requested = true;
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::default()));
        }

        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = image {
            let [w, h] = image.size;
            match image::save_buffer(
                &self.path,
                image.as_raw(),
                w as u32,
                h as u32,
                image::ColorType::Rgba8,
            ) {
                Ok(()) => println!("screenshot saved: {}", self.path.display()),
                Err(e) => eprintln!("screenshot failed: {e}"),
            }
            // Close is intercepted by the unsaved-changes handler, so exit directly.
            std::process::exit(0);
        }
    }
}
