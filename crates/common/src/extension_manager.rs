// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The Extension Manager dialog, as LibreOffice has it: the extensions the
//! user added, with buttons to add, remove, enable and disable them, below
//! them read-only the ones shipped with LibreOffice, and a look for updates.
//! The store is `engine_host::extensions`; the helper reads the descriptions
//! and talks to the update servers. A change takes effect when the engine
//! restarts, which the dialog offers.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui::{self, Align, Layout};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::i18n::Texts;

/// Seconds between one question and the next look.
const REFRESH: f64 = 1.0;
/// Seconds after which an unanswered question is asked again.
const GAVE_UP: f64 = 10.0;

/// What the helper read from the description of one stored file.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Description {
    /// The full path, as the request sent it.
    file: String,
    version: String,
    name: String,
    publisher: String,
    /// Whether the description names an address for updates.
    update: bool,
}

/// One extension shipped with LibreOffice; the dialog cannot change it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Shipped {
    name: String,
    version: String,
    publisher: String,
}

/// The answer to a "list" question.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct ListAnswer {
    extensions: Vec<Description>,
    shipped: Vec<Shipped>,
}

/// One row of the list: a store entry and its description.
#[derive(Debug, Clone, Default)]
struct Row {
    /// The plain name in the store, without the disabling suffix.
    file: String,
    /// The full path, as the requests send it.
    path: String,
    enabled: bool,
    description: Description,
}

/// A message for the user; `show` formats it, where the texts are.
#[derive(Debug, Clone)]
struct Notice {
    key: &'static str,
    detail: String,
}

/// User actions that had to wait until no question was unanswered.
#[derive(Default)]
struct Pending {
    license: Option<PathBuf>,
    check: bool,
    update: Option<String>,
}

/// What `show` did besides drawing.
#[derive(Default)]
pub struct Outcome {
    /// JSON requests to send to the helper.
    pub requests: Vec<String>,
    /// "Restart now" was clicked.
    pub restart: bool,
}

#[derive(Default)]
pub struct ExtensionManager {
    /// Whether the dialog is shown; the command that opens it sets this.
    pub open: bool,
    /// The language the display names prefer, from `Texts::locale()`.
    language: String,
    /// The store entries with their descriptions, in file order.
    rows: Vec<Row>,
    /// The extensions shipped with LibreOffice.
    shipped: Vec<Shipped>,
    /// The full paths the last list question asked about; None until then.
    listed: Option<Vec<String>>,
    /// The store changed since the last list question was sent.
    dirty: bool,
    /// A question is unanswered; no new one is sent.
    waiting: bool,
    /// When the unanswered question was sent.
    asked_at: f64,
    /// When to look again.
    due: f64,
    /// A background check runs; its status is asked about once a second.
    checking: bool,
    /// Newer versions found, by full path.
    updates: HashMap<String, String>,
    /// Updates being downloaded, by full path.
    updating: Vec<String>,
    /// The selected row, by its plain file name.
    selected: Option<String>,
    /// A file chosen to be added, until its license was answered.
    adding: Option<PathBuf>,
    /// The license shown before adding: name and text.
    license: Option<(String, String)>,
    notice: Option<Notice>,
    pending: Pending,
}

/// The directory the store keeps the packages in.
fn store() -> PathBuf {
    engine_host::extensions::store()
}

/// The full path of a store entry; a disabled one carries the `.off` suffix.
fn path_of(store: &Path, entry: &engine_host::extensions::Stored) -> PathBuf {
    if entry.enabled {
        store.join(&entry.file)
    } else {
        store.join(format!("{}.off", entry.file))
    }
}

/// The full paths of the stored files, as the requests send them.
fn store_paths() -> Vec<String> {
    let store = store();
    engine_host::extensions::list(&store)
        .unwrap_or_default()
        .iter()
        .map(|entry| path_of(&store, entry).to_string_lossy().into_owned())
        .collect()
}

/// The rows of the list: the store's entries in their order, each with the
/// description the helper read for its full path.
fn merge(
    store: &Path,
    entries: &[engine_host::extensions::Stored],
    descriptions: &[Description],
) -> Vec<Row> {
    entries
        .iter()
        .map(|entry| {
            let path = path_of(store, entry).to_string_lossy().into_owned();
            let description = descriptions
                .iter()
                .find(|description| description.file == path)
                .cloned()
                .unwrap_or_default();
            Row {
                file: entry.file.clone(),
                path,
                enabled: entry.enabled,
                description,
            }
        })
        .collect()
}

/// Extensions write with any character, our fonts have not all of them.
fn drawable(ctx: &egui::Context, text: &str) -> String {
    let font = egui::FontId::default();
    ctx.fonts_mut(|fonts| {
        text.chars()
            .map(|c| {
                if c.is_whitespace() || fonts.has_glyph(&font, c) {
                    c
                } else {
                    '?'
                }
            })
            .collect()
    })
}

impl ExtensionManager {
    /// The requests that are due while the dialog is shown: a waiting user
    /// action first, then about once a second a look at the store or at the
    /// background work. No new question while one is unanswered.
    pub fn refresh(&mut self, ctx: &egui::Context) -> Vec<String> {
        let mut requests = Vec::new();
        if !self.open {
            return requests;
        }
        let now = ctx.input(|input| input.time);
        if self.waiting || self.checking || !self.updating.is_empty() {
            // The answers and the background work need frames of their own.
            ctx.request_repaint_after(Duration::from_secs_f64(REFRESH));
        }
        if self.waiting {
            // An answer that never comes must not block the dialog forever.
            if now - self.asked_at < GAVE_UP {
                return requests;
            }
            self.waiting = false;
        }
        if let Some(path) = self.pending.license.take() {
            self.ask_license(&path, &mut requests, now);
            return requests;
        }
        if self.pending.check {
            self.pending.check = false;
            self.ask_check(&mut requests, now);
            return requests;
        }
        if let Some(path) = self.pending.update.take() {
            self.ask_update(&path, &mut requests, now);
            return requests;
        }
        if now < self.due {
            return requests;
        }
        self.due = now + REFRESH;
        let paths = store_paths();
        if self.dirty || self.listed.as_deref() != Some(paths.as_slice()) {
            self.ask_list(&paths, &mut requests, now);
        } else if self.checking || !self.updating.is_empty() {
            self.ask(
                &mut requests,
                json!({ "Op": "extensions", "What": "status" }),
                now,
            );
        }
        requests
    }

    /// The helper's answer to one of the requests.
    pub fn receive(&mut self, ctx: &egui::Context, answer: &Value) {
        if answer.get("Op").and_then(Value::as_str) != Some("extensions") {
            return;
        }
        self.waiting = false;
        ctx.request_repaint();
        let what = answer
            .get("What")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if let Some(error) = answer.get("Error").and_then(Value::as_str) {
            self.notice = Some(Notice {
                key: if what == "update" {
                    "extensions-update-failed"
                } else {
                    "extensions-error"
                },
                detail: error.to_owned(),
            });
            // A failed question leaves nothing running.
            if what == "check" {
                self.checking = false;
            }
            if what == "update" {
                let file = answer
                    .get("File")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                self.updating.retain(|path| path != file);
            }
            return;
        }
        match what {
            "list" => self.receive_list(ctx, answer),
            "license" => self.receive_license(ctx, answer),
            "check" => {
                self.checking = answer
                    .get("Running")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if self.checking {
                    // A new check replaces what an earlier one found.
                    self.updates.clear();
                }
            }
            "status" => self.receive_status(answer),
            _ => {}
        }
    }

    /// Draws the dialog as a window of its own; returns the requests of what
    /// was clicked and whether "Restart now" was clicked.
    pub fn show(&mut self, ctx: &egui::Context, texts: &Texts) -> Outcome {
        let mut outcome = Outcome::default();
        if !self.open && self.license.is_none() {
            return outcome;
        }
        // The display names prefer the language of the interface.
        self.language = texts.locale().to_owned();
        let mut pick = false;
        if self.open {
            let mut open = self.open;
            let mut restart = false;
            egui::Window::new(texts.get("extensions-title"))
                .id(egui::Id::unique("extensions"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .pivot(egui::Align2::CENTER_CENTER)
                .default_pos(ctx.content_rect().center())
                .show(ctx, |ui| {
                    ui.set_max_width(460.0);
                    self.contents(ui, texts, &mut outcome.requests, &mut restart, &mut pick);
                });
            self.open = open;
            outcome.restart = restart;
        }
        // The file dialog runs outside the drawing, as in the editor.
        if pick {
            let chosen = rfd::FileDialog::new()
                .add_filter(texts.get("extensions-filter"), &["oxt"])
                .pick_file();
            if let Some(path) = chosen {
                let now = ctx.input(|input| input.time);
                if !self.ask_license(&path, &mut outcome.requests, now) {
                    self.pending.license = Some(path);
                }
            }
        }
        if self.license.is_some() {
            self.show_license(ctx, texts);
        }
        outcome
    }

    /// Sends one question unless one is unanswered; returns whether it went.
    fn ask(&mut self, requests: &mut Vec<String>, request: Value, now: f64) -> bool {
        if self.waiting {
            return false;
        }
        self.waiting = true;
        self.asked_at = now;
        requests.push(request.to_string());
        true
    }

    /// Asks for the descriptions of the stored files and of the shipped ones.
    fn ask_list(&mut self, paths: &[String], requests: &mut Vec<String>, now: f64) {
        let request = json!({
            "Op": "extensions", "What": "list",
            "Files": paths, "Language": self.language.as_str(),
        });
        if self.ask(requests, request, now) {
            self.listed = Some(paths.to_vec());
            self.dirty = false;
        }
    }

    /// Asks for the license of a file before it is added.
    fn ask_license(&mut self, path: &Path, requests: &mut Vec<String>, now: f64) -> bool {
        let request = json!({
            "Op": "extensions", "What": "license",
            "File": path.to_string_lossy(), "Language": self.language.as_str(),
        });
        if self.ask(requests, request, now) {
            self.adding = Some(path.to_path_buf());
            true
        } else {
            false
        }
    }

    /// Starts the background check for the extensions with an update address.
    fn ask_check(&mut self, requests: &mut Vec<String>, now: f64) -> bool {
        let files: Vec<String> = self
            .rows
            .iter()
            .filter(|row| row.description.update)
            .map(|row| row.path.clone())
            .collect();
        if files.is_empty() {
            self.notice = Some(Notice {
                key: "extensions-check-none",
                detail: String::new(),
            });
            return true;
        }
        let request = json!({
            "Op": "extensions", "What": "check",
            "Files": files, "Language": self.language.as_str(),
        });
        self.ask(requests, request, now)
    }

    /// Starts the background download of the update of one stored file.
    fn ask_update(&mut self, path: &str, requests: &mut Vec<String>, now: f64) -> bool {
        let request = json!({
            "Op": "extensions", "What": "update", "File": path,
        });
        if self.ask(requests, request, now) {
            self.updating.push(path.to_owned());
            true
        } else {
            false
        }
    }

    /// Takes the descriptions and merges them with the store's own list.
    fn receive_list(&mut self, ctx: &egui::Context, answer: &Value) {
        let Ok(list) = serde_json::from_value::<ListAnswer>(answer.clone()) else {
            return;
        };
        let descriptions: Vec<Description> = list
            .extensions
            .iter()
            .map(|description| Description {
                name: drawable(ctx, &description.name),
                publisher: drawable(ctx, &description.publisher),
                ..description.clone()
            })
            .collect();
        let store = store();
        let entries = engine_host::extensions::list(&store).unwrap_or_default();
        self.rows = merge(&store, &entries, &descriptions);
        self.shipped = list
            .shipped
            .iter()
            .map(|shipped| Shipped {
                name: drawable(ctx, &shipped.name),
                publisher: drawable(ctx, &shipped.publisher),
                ..shipped.clone()
            })
            .collect();
        // A file that is gone loses its selection and its update.
        let gone = self
            .selected
            .as_deref()
            .is_some_and(|file| !self.rows.iter().any(|row| row.file == file));
        if gone {
            self.selected = None;
        }
        let paths: Vec<&str> = self.rows.iter().map(|row| row.path.as_str()).collect();
        self.updates
            .retain(|path, _| paths.contains(&path.as_str()));
    }

    /// Takes the license of the file that is to be added.
    fn receive_license(&mut self, ctx: &egui::Context, answer: &Value) {
        if self.adding.is_none() {
            return;
        }
        let name = answer
            .get("Name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let text = answer
            .get("License")
            .and_then(Value::as_str)
            .unwrap_or_default();
        self.license = Some((drawable(ctx, name), drawable(ctx, text)));
    }

    /// Takes what the background check has found and what an update did.
    fn receive_status(&mut self, answer: &Value) {
        self.checking = answer
            .get("Running")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if let Some(found) = answer.get("Updates").and_then(Value::as_object) {
            self.updates = found
                .iter()
                .filter_map(|(path, info)| {
                    let version = info.get("Version")?.as_str()?.to_owned();
                    Some((path.clone(), version))
                })
                .collect();
        }
        if let Some(done) = answer.get("Updated").and_then(Value::as_object) {
            for (path, result) in done {
                if !self.updating.iter().any(|waiting| waiting == path) {
                    continue;
                }
                self.updating.retain(|waiting| waiting != path);
                match result.as_str() {
                    Some(error) => {
                        self.notice = Some(Notice {
                            key: "extensions-update-failed",
                            detail: error.to_owned(),
                        });
                    }
                    None => {
                        // The file was replaced; read the descriptions again.
                        self.updates.remove(path);
                        self.dirty = true;
                        self.notice = Some(Notice {
                            key: "extensions-updated",
                            detail: String::new(),
                        });
                    }
                }
            }
        }
    }

    /// The selected row, if its file is still stored.
    fn selected_row(&self) -> Option<&Row> {
        let file = self.selected.as_deref()?;
        self.rows.iter().find(|row| row.file == file)
    }

    /// Enables or disables one stored extension in the store itself.
    fn set_enabled(&mut self, file: &str, enabled: bool) {
        match engine_host::extensions::set_enabled(&store(), file, enabled) {
            Ok(()) => self.dirty = true,
            Err(error) => {
                self.notice = Some(Notice {
                    key: "extensions-change-failed",
                    detail: error.to_string(),
                });
            }
        }
    }

    /// The contents of the window: the two lists and the buttons.
    fn contents(
        &mut self,
        ui: &mut egui::Ui,
        texts: &Texts,
        requests: &mut Vec<String>,
        restart: &mut bool,
        pick: &mut bool,
    ) {
        let now = ui.input(|input| input.time);
        ui.set_width(460.0);
        // The extensions the user added.
        let mut clicked = None;
        egui::ScrollArea::vertical()
            .id_salt("extensions-rows")
            .max_height(200.0)
            .show(ui, |ui| {
                if self.rows.is_empty() {
                    ui.weak(texts.get("extensions-empty"));
                }
                for row in &self.rows {
                    let chosen = self.selected.as_deref() == Some(row.file.as_str());
                    let name = if row.description.name.is_empty() {
                        row.file.clone()
                    } else {
                        row.description.name.clone()
                    };
                    let mut details = Vec::new();
                    if !row.description.version.is_empty() {
                        details.push(texts.with(
                            "extensions-version",
                            "version",
                            &row.description.version,
                        ));
                    }
                    if !row.description.publisher.is_empty() {
                        details.push(texts.with(
                            "extensions-publisher",
                            "publisher",
                            &row.description.publisher,
                        ));
                    }
                    details.push(texts.get(if row.enabled {
                        "extensions-enabled"
                    } else {
                        "extensions-disabled"
                    }));
                    if let Some(version) = self.updates.get(&row.path) {
                        details.push(texts.with("extensions-update-available", "version", version));
                    }
                    ui.horizontal(|ui| {
                        let response =
                            ui.selectable_label(chosen, egui::RichText::new(name).strong());
                        if response.clicked() {
                            clicked = Some(row.file.clone());
                        }
                        ui.weak(details.join(", "));
                    });
                }
            });
        if let Some(file) = clicked {
            self.selected = Some(file);
        }
        let selected = self
            .selected_row()
            .map(|row| (row.file.clone(), row.enabled, row.path.clone()));
        let can_update = selected
            .as_ref()
            .is_some_and(|(_, _, path)| self.updates.contains_key(path));
        ui.horizontal(|ui| {
            if ui.button(texts.get("extensions-add")).clicked() {
                *pick = true;
            }
            if ui
                .add_enabled(
                    selected.is_some(),
                    egui::Button::new(texts.get("extensions-remove")),
                )
                .clicked()
                && let Some((file, _, _)) = &selected
            {
                match engine_host::extensions::remove(&store(), file) {
                    Ok(()) => {
                        self.dirty = true;
                        self.selected = None;
                    }
                    Err(error) => {
                        self.notice = Some(Notice {
                            key: "extensions-change-failed",
                            detail: error.to_string(),
                        });
                    }
                }
            }
            let enabled = selected.as_ref().is_some_and(|(_, on, _)| *on);
            if ui
                .add_enabled(
                    selected.is_some() && !enabled,
                    egui::Button::new(texts.get("extensions-enable")),
                )
                .clicked()
                && let Some((file, _, _)) = &selected
            {
                self.set_enabled(file, true);
            }
            if ui
                .add_enabled(
                    selected.is_some() && enabled,
                    egui::Button::new(texts.get("extensions-disable")),
                )
                .clicked()
                && let Some((file, _, _)) = &selected
            {
                self.set_enabled(file, false);
            }
            if ui
                .add_enabled(
                    can_update,
                    egui::Button::new(texts.get("extensions-update")),
                )
                .clicked()
                && let Some((_, _, path)) = &selected
                && !self.ask_update(path, requests, now)
            {
                self.pending.update = Some(path.clone());
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button(texts.get("extensions-check")).clicked() && !self.ask_check(requests, now)
            {
                self.pending.check = true;
            }
            if self.checking {
                ui.spinner();
                ui.label(texts.get("extensions-checking"));
            }
        });
        if let Some(notice) = self.notice.clone() {
            let text = if notice.detail.is_empty() {
                texts.get(notice.key)
            } else {
                texts.with(notice.key, "detail", &notice.detail)
            };
            ui.colored_label(ui.visuals().warn_fg_color, text);
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(texts.get("extensions-restart-hint"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(texts.get("extensions-restart")).clicked() {
                    *restart = true;
                }
            });
        });
        // The extensions shipped with LibreOffice, read-only.
        ui.separator();
        ui.strong(texts.get("extensions-shipped"));
        ui.weak(texts.get("extensions-shipped-hint"));
        egui::ScrollArea::vertical()
            .id_salt("extensions-shipped-rows")
            .max_height(140.0)
            .show(ui, |ui| {
                for shipped in &self.shipped {
                    let mut details = Vec::new();
                    if !shipped.version.is_empty() {
                        details.push(texts.with("extensions-version", "version", &shipped.version));
                    }
                    if !shipped.publisher.is_empty() {
                        details.push(texts.with(
                            "extensions-publisher",
                            "publisher",
                            &shipped.publisher,
                        ));
                    }
                    // Some names are a sentence long.
                    ui.horizontal_wrapped(|ui| {
                        ui.label(shipped.name.as_str());
                        ui.weak(details.join(", "));
                    });
                }
            });
    }

    /// The license of a file to be added; it is added only when accepted.
    fn show_license(&mut self, ctx: &egui::Context, texts: &Texts) {
        let Some((name, text)) = self.license.clone() else {
            return;
        };
        let mut open = true;
        let mut accepted = false;
        let mut declined = false;
        egui::Window::new(texts.with("extensions-license-title", "name", &name))
            .id(egui::Id::unique("extensions-license"))
            .open(&mut open)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.set_width(440.0);
                // Extensions run code with the user's rights; say so first.
                ui.label(texts.get("extensions-license-warning"));
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("extensions-license-text")
                    .max_height(260.0)
                    .show(ui, |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(text.as_str()).small()).wrap());
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(texts.get("extensions-accept")).clicked() {
                        accepted = true;
                    }
                    if ui.button(texts.get("extensions-decline")).clicked() {
                        declined = true;
                    }
                });
            });
        if accepted {
            if let Some(path) = self.adding.take() {
                match engine_host::extensions::add(&store(), &path) {
                    Ok(file) => {
                        self.dirty = true;
                        self.selected = Some(file);
                    }
                    Err(error) => {
                        self.notice = Some(Notice {
                            key: "extensions-add-failed",
                            detail: error.to_string(),
                        });
                    }
                }
            }
            self.license = None;
        } else if declined || !open {
            self.license = None;
            self.adding = None;
        }
    }
}

#[cfg(test)]
// Each test sets just the state it is about.
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    fn stored(file: &str, enabled: bool) -> engine_host::extensions::Stored {
        engine_host::extensions::Stored {
            file: file.to_owned(),
            enabled,
        }
    }

    #[test]
    fn a_disabled_entry_carries_the_off_suffix() {
        let store = Path::new("store");
        assert!(path_of(store, &stored("a.oxt", true)).ends_with("a.oxt"));
        assert!(path_of(store, &stored("a.oxt", false)).ends_with("a.oxt.off"));
    }

    #[test]
    fn rows_follow_the_store_and_keep_their_descriptions() {
        let store = Path::new("store");
        let entries = [stored("b.oxt", true), stored("a.oxt", false)];
        let path = path_of(store, &entries[1]).to_string_lossy().into_owned();
        let descriptions = [
            Description {
                file: path,
                name: "A".to_owned(),
                ..Description::default()
            },
            Description {
                file: "gone.oxt".to_owned(),
                name: "Gone".to_owned(),
                ..Description::default()
            },
        ];
        let rows = merge(store, &entries, &descriptions);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].file, "b.oxt");
        assert!(rows[0].enabled);
        assert!(rows[0].description.name.is_empty());
        assert_eq!(rows[1].file, "a.oxt");
        assert!(!rows[1].enabled);
        assert_eq!(rows[1].description.name, "A");
    }

    #[test]
    fn a_status_answer_brings_updates_and_finishes_an_update() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut manager = ExtensionManager::default();
        manager.updating = vec!["store/a.oxt".to_owned()];
        let answer = serde_json::json!({
            "Op": "extensions",
            "What": "status",
            "Running": false,
            "Updates": {
                "store/a.oxt": { "Version": "2.0", "Url": "https://example.com/a.oxt" },
                "store/b.oxt": { "Version": "3.0", "Url": "https://example.com/b.oxt" }
            },
            "Updated": { "store/a.oxt": null }
        });
        manager.receive(&ctx, &answer);
        assert!(!manager.checking);
        assert!(!manager.updates.contains_key("store/a.oxt"));
        assert_eq!(
            manager.updates.get("store/b.oxt").map(String::as_str),
            Some("3.0")
        );
        assert!(manager.updating.is_empty());
        assert!(manager.dirty);
        ctx.end_pass().textures_delta.clear();
    }

    #[test]
    fn an_error_answer_frees_the_dialog() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut manager = ExtensionManager::default();
        manager.waiting = true;
        manager.checking = true;
        let answer = serde_json::json!({
            "Op": "extensions", "What": "check", "Error": "boom"
        });
        manager.receive(&ctx, &answer);
        assert!(!manager.waiting);
        assert!(!manager.checking);
        assert_eq!(
            manager.notice.as_ref().map(|notice| notice.key),
            Some("extensions-error")
        );
        ctx.end_pass().textures_delta.clear();
    }

    #[test]
    fn an_answer_of_another_operation_is_ignored() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut manager = ExtensionManager::default();
        manager.waiting = true;
        manager.receive(&ctx, &serde_json::json!({ "Op": "decks" }));
        assert!(manager.waiting);
        ctx.end_pass().textures_delta.clear();
    }
}
