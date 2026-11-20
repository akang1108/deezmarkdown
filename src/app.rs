use std::path::PathBuf;

use eframe::egui::{self, Frame, Key, KeyboardShortcut, Margin, Modifiers, ViewportCommand};

use crate::document::Document;
use crate::screenshot::Screenshot;
use crate::table;
use crate::theme;
use crate::ui::{editor, status_bar};
use crate::vim::Vim;

const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const SAVE_AS: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::S);
const OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);

pub struct DeezMarkdown {
    doc: Document,
    error: Option<String>,
    window_title: String,
    pending: Option<PendingAction>,
    generation: u64,
    vim: Option<Vim>,
    screenshot: Option<Screenshot>,
}

/// Action waiting on the user's answer to the unsaved-changes prompt.
#[derive(Clone, Copy)]
enum PendingAction {
    Close,
    Open,
}

impl DeezMarkdown {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        doc: Document,
        error: Option<String>,
        vim: bool,
        screenshot: Option<std::path::PathBuf>,
    ) -> Self {
        theme::apply(&cc.egui_ctx);
        let mut doc = doc;
        tidy_tables(&mut doc);
        Self {
            doc,
            error,
            window_title: String::new(),
            pending: None,
            generation: 0,
            vim: vim.then(Vim::default),
            screenshot: screenshot.map(Screenshot::new),
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.pending.is_some() {
            return;
        }
        // Longest-modifier shortcut first, otherwise Cmd+S would swallow Cmd+Shift+S.
        if ctx.input_mut(|i| i.consume_shortcut(&SAVE_AS)) {
            self.save_as();
        } else if ctx.input_mut(|i| i.consume_shortcut(&SAVE)) {
            self.save();
        } else if ctx.input_mut(|i| i.consume_shortcut(&OPEN)) {
            self.request_open();
        }
    }

    /// Returns true when the document is safely on disk afterwards.
    fn save(&mut self) -> bool {
        match self.doc.save() {
            Ok(true) => {
                self.error = None;
                true
            }
            Ok(false) => self.save_as(),
            Err(e) => self.fail("save", e),
        }
    }

    fn save_as(&mut self) -> bool {
        let Some(mut path) = rfd::FileDialog::new()
            .set_file_name(self.doc.file_name())
            .add_filter("Markdown", &["md", "markdown", "txt"])
            .save_file()
        else {
            return false;
        };
        if path.extension().is_none() {
            path.set_extension("md");
        }
        match self.doc.save_as(path) {
            Ok(()) => {
                self.error = None;
                true
            }
            Err(e) => self.fail("save", e),
        }
    }

    fn request_open(&mut self) {
        if self.doc.is_dirty() {
            self.pending = Some(PendingAction::Open);
        } else {
            self.pick_and_load();
        }
    }

    fn pick_and_load(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Markdown", &["md", "markdown", "txt"])
            .pick_file()
        else {
            return;
        };
        self.load(path);
    }

    fn load(&mut self, path: PathBuf) {
        match Document::open(&path) {
            Ok(mut doc) => {
                tidy_tables(&mut doc);
                self.doc = doc;
                self.generation += 1;
                if let Some(vim) = &mut self.vim {
                    vim.reset();
                }
                self.error = None;
            }
            Err(e) => {
                self.fail("open", e);
            }
        }
    }

    fn fail(&mut self, action: &str, e: std::io::Error) -> bool {
        self.error = Some(format!("Couldn't {action}: {e}"));
        false
    }

    fn sync_window_title(&mut self, ctx: &egui::Context) {
        let dirty = if self.doc.is_dirty() { " •" } else { "" };
        let title = format!("{}{dirty} — deezmarkdown", self.doc.file_name());
        if title != self.window_title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
    }

    fn handle_close_request(&mut self, ctx: &egui::Context) {
        let requested = ctx.input(|i| i.viewport().close_requested());
        if requested && self.doc.is_dirty() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.pending = Some(PendingAction::Close);
        }
    }

    fn unsaved_dialog(&mut self, ctx: &egui::Context) {
        let Some(action) = self.pending else {
            return;
        };
        let mut proceed = false;
        egui::Window::new("Unsaved changes")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(format!("Save changes to {}?", self.doc.file_name()));
                if let Some(error) = &self.error {
                    ui.colored_label(egui::Color32::LIGHT_RED, error);
                }
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() && self.save() {
                        proceed = true;
                    }
                    if ui.button("Discard").clicked() {
                        proceed = true;
                    }
                    if ui.button("Cancel").clicked() {
                        self.pending = None;
                    }
                });
            });
        if proceed {
            self.pending = None;
            match action {
                PendingAction::Close => self.quit(ctx),
                PendingAction::Open => self.pick_and_load(),
            }
        }
    }

    fn quit(&mut self, ctx: &egui::Context) {
        // Clearing the flag lets the re-sent Close through the dirty check above.
        self.doc.discard_dirty();
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

/// Aligns tables on load without marking the document dirty, so opening a file never prompts to save.
fn tidy_tables(doc: &mut Document) {
    if let Some(tidy) = table::tidy(&doc.text) {
        doc.text = tidy;
    }
}

fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

impl eframe::App for DeezMarkdown {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_shortcuts(&ctx);
        self.handle_close_request(&ctx);
        self.sync_window_title(&ctx);
        if let Some(shot) = &mut self.screenshot {
            shot.tick(&ctx);
        }

        egui::Panel::bottom("status_bar")
            .exact_size(26.0)
            .frame(
                Frame::NONE
                    .fill(theme::surface())
                    .inner_margin(Margin::symmetric(theme::PANEL_MARGIN, 0)),
            )
            .show(ui, |ui| {
                status_bar::show(
                    ui,
                    &status_bar::Status {
                        file_name: &self.doc.file_name(),
                        dirty: self.doc.is_dirty(),
                        words: word_count(&self.doc.text),
                        error: self.error.as_deref(),
                        vim: self.vim.as_ref().map(|vim| status_bar::VimStatus {
                            mode: vim.mode().label(),
                            line: vim
                                .prompt_line()
                                .or_else(|| vim.message().map(str::to_owned)),
                            pending: vim.pending(),
                        }),
                    },
                );
            });

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(theme::background()))
            .show(ui, |ui| {
                ui.add_enabled_ui(self.pending.is_none(), |ui| {
                    Frame::NONE
                        .inner_margin(Margin::same(theme::PANEL_MARGIN))
                        .show(ui, |ui| {
                            if editor::show(
                                ui,
                                &mut self.doc.text,
                                self.generation,
                                self.vim.as_mut(),
                            ) {
                                self.doc.mark_dirty();
                                self.error = None;
                            }
                        });
                });
            });

        self.unsaved_dialog(&ctx);
    }
}
