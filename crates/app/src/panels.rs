// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Around the ribbon and the page: title row with command search, navigation
//! pane, status bar and context menu.

use eframe::egui::{self, Key, Modifiers, RichText, Ui, WidgetInfo, vec2};

use crate::commands::{self, Cmd};
use crate::i18n::Texts;
use crate::ribbon::{focus_ring, icon_button};
use crate::state::Formatting;
use crate::view::{ZOOM_MAX, ZOOM_MIN};

/// The search field for commands.
#[derive(Default)]
pub struct Palette {
    pub query: String,
    selected: usize,
    /// Take the keyboard in the next frame.
    pub focus: bool,
}

/// The navigation pane with find and replace.
#[derive(Default)]
pub struct Navigation {
    pub query: String,
    pub replacement: String,
    pub match_case: bool,
    /// Take the keyboard in the next frame.
    pub focus: bool,
    /// What the last search did not find.
    pub not_found: Option<String>,
}

/// What `.uno:ExecuteSearch` can do.
#[derive(Debug, Clone, Copy)]
pub enum Search {
    Next,
    Previous,
    Replace,
    ReplaceAll,
}

impl Navigation {
    pub fn command(&self, search: Search) -> Cmd {
        // SvxSearchCmd and TransliterationModules of LibreOffice.
        let (command, backward) = match search {
            Search::Next => (0, false),
            Search::Previous => (0, true),
            Search::Replace => (2, false),
            Search::ReplaceAll => (3, false),
        };
        let ignore_case = if self.match_case { 0 } else { 256 };
        Cmd::with(
            ".uno:ExecuteSearch",
            &[
                (
                    "SearchItem.SearchString",
                    "string",
                    self.query.as_str().into(),
                ),
                (
                    "SearchItem.ReplaceString",
                    "string",
                    self.replacement.as_str().into(),
                ),
                ("SearchItem.Command", "long", command.into()),
                ("SearchItem.Backward", "boolean", backward.into()),
                ("SearchItem.TransliterateFlags", "long", ignore_case.into()),
            ],
        )
    }

    /// `false` once closed.
    pub fn show(&mut self, ui: &mut Ui, texts: &Texts, out: &mut Vec<Cmd>) -> bool {
        let mut open = true;
        ui.horizontal(|ui| {
            ui.strong(texts.get("navigation"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button(texts.get("close-notice")).clicked() {
                    open = false;
                }
            });
        });
        let mut search = None;
        let field = egui::TextEdit::singleline(&mut self.query)
            .hint_text(texts.get("search-field"))
            .desired_width(f32::INFINITY);
        let field = ui.add(field);
        name(ui, &field, texts.get("search-field"));
        if std::mem::take(&mut self.focus) {
            field.request_focus();
        }
        if field.changed() {
            self.not_found = None;
        }
        if field.lost_focus() {
            let (enter, shift, escape) = ui.input(|i| {
                (
                    i.key_pressed(Key::Enter),
                    i.modifiers.shift,
                    i.key_pressed(Key::Escape),
                )
            });
            if enter {
                search = Some(if shift {
                    Search::Previous
                } else {
                    Search::Next
                });
                // Enter again continues.
                field.request_focus();
            }
            open &= !escape;
        }
        ui.checkbox(&mut self.match_case, texts.get("match-case"));
        ui.horizontal(|ui| {
            if ui.button(texts.get("find-next")).clicked() {
                search = Some(Search::Next);
            }
            if ui.button(texts.get("find-previous")).clicked() {
                search = Some(Search::Previous);
            }
        });
        ui.separator();
        let replacement = egui::TextEdit::singleline(&mut self.replacement)
            .hint_text(texts.get("replace-field"))
            .desired_width(f32::INFINITY);
        let replacement = ui.add(replacement);
        name(ui, &replacement, texts.get("replace-field"));
        ui.horizontal(|ui| {
            if ui.button(texts.get("replace-one")).clicked() {
                search = Some(Search::Replace);
            }
            if ui.button(texts.get("replace-all")).clicked() {
                search = Some(Search::ReplaceAll);
            }
        });
        if let Some(search) = search
            && !self.query.is_empty()
        {
            self.not_found = None;
            out.push(self.command(search));
        }
        if let Some(text) = &self.not_found {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                texts.with("not-found", "text", text),
            );
        }
        open
    }
}

fn name(ui: &Ui, response: &egui::Response, name: String) {
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(name));
}

/// Quick access, document name and command search.
pub fn title(
    ui: &mut Ui,
    texts: &Texts,
    format: &Formatting,
    document: Option<(&str, &str)>,
    palette: &mut Palette,
    out: &mut Vec<Cmd>,
) {
    ui.horizontal(|ui| {
        ui.add_enabled_ui(document.is_some(), |ui| {
            for id in ["save", "undo", "redo"] {
                let command = commands::command(id);
                let possible = command
                    .state_name()
                    .is_none_or(|state| format.is_possible(state));
                ui.add_enabled_ui(possible, |ui| {
                    let label = texts.get(id);
                    let button =
                        icon_button(ui, texts, command.icon, &label, false, vec2(24.0, 22.0))
                            .on_hover_text(commands::hint(texts, id));
                    focus_ring(ui, &button);
                    if button.clicked() {
                        out.push(Cmd::Run(command));
                    }
                });
            }
        });
        ui.separator();
        if let Some((name, status)) = document {
            ui.strong(name);
            ui.label(RichText::new(format!("– {status}")).weak());
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            palette.show(ui, texts, out);
        });
    });
}

impl Palette {
    fn show(&mut self, ui: &mut Ui, texts: &Texts, out: &mut Vec<Cmd>) {
        let results = commands::search(texts, &self.query);
        let results = &results[..results.len().min(8)];
        self.selected = self.selected.min(results.len().saturating_sub(1));
        // Before the field sees them.
        let id = egui::Id::unique("command-search");
        let focused = ui.memory(|m| m.has_focus(id));
        let mut run = None;
        if focused {
            ui.input_mut(|i| {
                if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                    self.selected = (self.selected + 1).min(results.len().saturating_sub(1));
                }
                if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                    self.selected = self.selected.saturating_sub(1);
                }
                if i.consume_key(Modifiers::NONE, Key::Enter) {
                    run = results.get(self.selected).copied();
                }
                if i.consume_key(Modifiers::NONE, Key::Escape) {
                    self.query.clear();
                }
            });
        }
        let field = egui::TextEdit::singleline(&mut self.query)
            .id(id)
            .hint_text(texts.get("command-field"))
            .desired_width(240.0);
        let field = ui.add(field);
        name(ui, &field, texts.get("command-field"));
        if std::mem::take(&mut self.focus) {
            field.request_focus();
        }
        if field.changed() {
            self.selected = 0;
        }
        if self.query.trim().is_empty() {
            return;
        }
        let area = egui::Area::new(egui::Id::unique("command-results"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(field.rect.right_bottom())
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(360.0);
                    if results.is_empty() {
                        ui.label(texts.get("no-command"));
                    }
                    for (i, command) in results.iter().enumerate() {
                        let (tab, group) = command.place;
                        let mut place = texts.get(tab);
                        if !group.is_empty() {
                            place = format!("{place} › {}", texts.get(group));
                        }
                        let button =
                            egui::Button::selectable(i == self.selected, texts.get(command.id))
                                .right_text(RichText::new(place).small())
                                .min_size(vec2(360.0, 0.0));
                        if ui.add(button).clicked() {
                            run = Some(command);
                        }
                    }
                });
            });
        if let Some(command) = run {
            out.push(Cmd::Run(command));
            self.query.clear();
            field.surrender_focus();
        } else if field.lost_focus() && !area.response.contains_pointer() {
            self.query.clear();
        }
    }
}

/// The first number in texts such as "3 words, 14 characters".
fn numbers(text: &str) -> Vec<&str> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .collect()
}

/// Page, words and language on the left, zoom on the right.
pub fn status(ui: &mut Ui, texts: &Texts, format: &Formatting, zoom: &mut f32, out: &mut Vec<Cmd>) {
    ui.horizontal(|ui| {
        let pages = numbers(format.value("StatePageNumber"));
        if let [page, total, ..] = pages[..] {
            let label = texts.with_all("status-page", &[("page", page), ("pages", total)]);
            if ui.button(label).clicked() {
                out.push(Cmd::id("navigation"));
            }
        }
        let words = numbers(format.value("StateWordCount"));
        if let [words, characters, ..] = words[..] {
            ui.label(texts.with("status-words", "count", words))
                .on_hover_text(texts.with("status-characters", "count", characters));
        }
        let language = format.value("LanguageStatus");
        if let Some((name, tag)) = language.split_once(';') {
            let code = tag.split('-').next().unwrap_or_default();
            let key = format!("language-{code}");
            let translated = texts.get(&key);
            ui.separator();
            let shown = if translated == key {
                name.to_owned()
            } else {
                translated
            };
            let button = ui
                .button(shown)
                .on_hover_text(commands::hint(texts, "language"));
            if button.clicked() {
                out.push(Cmd::id("language"));
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut button = |ui: &mut Ui, label: String, id: &str| {
                let button = ui
                    .small_button(label)
                    .on_hover_text(commands::hint(texts, id));
                if button.clicked() {
                    out.push(Cmd::id(id));
                }
            };
            button(ui, texts.get("fit-width"), "fit-width");
            let percent = format!("{:.0}", *zoom * 100.0);
            button(
                ui,
                texts.with("zoom-value", "percent", &percent),
                "zoom-100",
            );
            button(ui, "+".into(), "zoom-in");
            let slider = egui::Slider::new(zoom, ZOOM_MIN..=ZOOM_MAX)
                .logarithmic(true)
                .show_value(false);
            ui.add(slider).widget_info(|| {
                WidgetInfo::slider(true, f64::from(*zoom), texts.get("group-zoom"))
            });
            let minus = ui
                .small_button("−")
                .on_hover_text(commands::hint(texts, "zoom-out"));
            if minus.clicked() {
                out.push(Cmd::id("zoom-out"));
            }
        });
    });
}

/// The menu of a right click in the document.
pub fn context_menu(
    ui: &mut Ui,
    texts: &Texts,
    format: &Formatting,
    spelling: &[(String, Cmd)],
    at_change: bool,
    out: &mut Vec<Cmd>,
) {
    for (label, cmd) in spelling {
        if ui.button(label).clicked() {
            out.push(cmd.clone());
            ui.close();
        }
    }
    if !spelling.is_empty() {
        ui.separator();
    }
    let mut ids = vec!["cut", "copy", "paste", "paste-plain", ""];
    if format.at_image() {
        ids.extend(["wrap-top-bottom", "wrap-square", "wrap-behind"]);
    } else {
        ids.extend(["font-dialog", "paragraph-dialog", "link", "comment"]);
    }
    if at_change {
        ids.extend(["", "accept", "reject"]);
    }
    if format.in_table() {
        ids.extend([
            "",
            "rows-above",
            "rows-below",
            "columns-left",
            "columns-right",
            "delete-rows",
            "delete-columns",
            "delete-table",
        ]);
    }
    for id in ids {
        if id.is_empty() {
            ui.separator();
            continue;
        }
        let command = commands::command(id);
        let mut button = egui::Button::new(texts.get(id));
        if let Some(keys) = commands::key_text(texts, id) {
            button = button.shortcut_text(keys);
        }
        if ui.add(button).clicked() {
            out.push(Cmd::Run(command));
            ui.close();
        }
    }
}
