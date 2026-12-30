// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Around the ribbon and the page: title row with command search, navigation
//! pane, status bar and context menu.

use common::keys;
use common::widgets::{focus_ring, icon_button};
use eframe::egui::{self, Key, Modifiers, RichText, Ui, WidgetInfo, vec2};
use protocol::DocKind;

use crate::commands::{self, Cmd};
use crate::find::{Query, Search};
use crate::module::Profile;
use crate::ribbon::{LAYOUTS, needs_slide_helper, slide_background_menu};
use crate::state::Formatting;
use crate::view::{ZOOM_MAX, ZOOM_MIN};
use common::i18n::Texts;
use common::icons;
use common::settings::QUICK;

/// The search field for commands.
#[derive(Default)]
pub struct Palette {
    pub query: String,
    selected: usize,
    /// Take the keyboard in the next frame.
    pub focus: bool,
}

/// The stable search-field ID used by pane traversal.
pub(crate) fn navigation_focus_id() -> egui::Id {
    egui::Id::unique("navigation-search")
}

/// The navigation pane with the search field.
#[derive(Default)]
pub struct Navigation {
    pub query: Query,
    /// Take the keyboard in the next frame.
    pub focus: bool,
    /// What the last search did not find.
    pub not_found: Option<String>,
}

impl Navigation {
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
        let field = egui::TextEdit::singleline(&mut self.query.text)
            .id(navigation_focus_id())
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
        ui.checkbox(&mut self.query.match_case, texts.get("match-case"));
        ui.horizontal(|ui| {
            if ui.button(texts.get("find-next")).clicked() {
                search = Some(Search::Next);
            }
            if ui.button(texts.get("find-previous")).clicked() {
                search = Some(Search::Previous);
            }
        });
        if ui.button(texts.get("replace")).clicked() {
            out.push(Cmd::id("replace"));
        }
        if let Some(search) = search
            && !self.query.text.is_empty()
        {
            self.not_found = None;
            out.push(self.query.command(search));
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
#[allow(clippy::too_many_arguments)]
pub fn title(
    ui: &mut Ui,
    texts: &Texts,
    format: &Formatting,
    profile: Profile,
    document: Option<(&str, &str)>,
    quick: &[String],
    palette: &mut Palette,
    out: &mut Vec<Cmd>,
) {
    ui.horizontal(|ui| {
        {
            for id in quick {
                let id = id.as_str();
                // Settings are a file someone may have edited.
                if !QUICK.contains(&id) {
                    continue;
                }
                let command = commands::command(id);
                // New and open need no document.
                let possible = command.fits(profile)
                    && (matches!(id, "new" | "new-presentation" | "open")
                        || document.is_some()
                            && command
                                .state_name()
                                .is_none_or(|state| format.is_possible(state)));
                ui.add_enabled_ui(possible, |ui| {
                    let label = texts.get(id);
                    let button =
                        icon_button(ui, texts, command.id, &label, false, vec2(24.0, 22.0))
                            .on_hover_text(keys::hint(texts, id));
                    focus_ring(ui, &button);
                    if button.clicked() {
                        out.push(Cmd::Run(command));
                    }
                });
            }
        }
        ui.separator();
        if let Some((name, status)) = document {
            ui.strong(name);
            ui.label(RichText::new(format!("– {status}")).weak());
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            palette.show(ui, texts, profile, out);
        });
    });
}

impl Palette {
    fn show(&mut self, ui: &mut Ui, texts: &Texts, profile: Profile, out: &mut Vec<Cmd>) {
        let results = commands::search(texts, &self.query, profile);
        let results = &results[..results.len().min(8)];
        let missing = commands::missing(texts, &self.query, profile);
        let missing = &missing[..missing.len().min(3)];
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
                    if results.is_empty() && missing.is_empty() {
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
                    for id in missing {
                        let key = format!("missing-{id}");
                        ui.strong(texts.with("not-yet", "name", &texts.get(&key)));
                        ui.label(texts.attribute(&key, "instead").unwrap_or_default());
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

/// Page or slide, words and language on the left, zoom on the right.
pub fn status(
    ui: &mut Ui,
    texts: &Texts,
    format: &Formatting,
    slides: Option<(u32, usize)>,
    helper_missing: bool,
    zoom: &mut f32,
    out: &mut Vec<Cmd>,
) {
    ui.horizontal(|ui| {
        if let Some((current, count)) = slides {
            let number = (current + 1).to_string();
            let count = count.to_string();
            ui.label(texts.with_all("slide-of", &[("number", &number), ("count", &count)]));
        } else {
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
                .on_hover_text(keys::hint(texts, "language"));
            if button.clicked() {
                out.push(Cmd::id("language"));
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let kind = if slides.is_some() {
                DocKind::Slides
            } else {
                DocKind::Text
            };
            let mut button = |ui: &mut Ui, label: String, id: &str| {
                let button = ui
                    .small_button(label)
                    .on_hover_text(keys::hint_for(texts, id, kind));
                if button.clicked() {
                    out.push(Cmd::id(id));
                }
            };
            let (label, id) = if slides.is_some() {
                (texts.get("fit-slide"), "fit-slide")
            } else {
                (texts.get("fit-width"), "fit-width")
            };
            button(ui, label, id);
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
                .on_hover_text(keys::hint(texts, "zoom-out"));
            if minus.clicked() {
                out.push(Cmd::id("zoom-out"));
            }
            if slides.is_some() {
                let mut view = |ui: &mut Ui, id: &str| {
                    let label = texts.get(id);
                    let enabled = !helper_missing || !needs_slide_helper(commands::command(id));
                    let button = ui
                        .add_enabled_ui(enabled, |ui| {
                            icon_button(ui, texts, id, &label, false, vec2(24.0, 22.0))
                                .on_hover_text(keys::hint_for(texts, id, DocKind::Slides))
                        })
                        .inner;
                    focus_ring(ui, &button);
                    if button.clicked() {
                        out.push(Cmd::id(id));
                    }
                };
                // Right-to-left layout: these appear as Notes, Normal, Sorter,
                // Slide Show from left to right, immediately before the zoom.
                view(ui, "show-start");
                view(ui, "view-sorter");
                view(ui, "view-normal");
                view(ui, "view-notes");
            }
        });
    });
}

/// Opens the existing response menu from a keyboard anchor as well as from a
/// secondary click. The anchor is remembered while egui owns the open popup.
pub fn popup_context_menu(
    response: &egui::Response,
    open_at: Option<egui::Pos2>,
    remembered: &mut Option<egui::Pos2>,
    menu: impl FnOnce(&mut egui::Ui),
) {
    let requested = open_at.is_some();
    if response.secondary_clicked() {
        *remembered = None;
    }
    let at = open_at.or(*remembered);
    if let Some(at) = at {
        *remembered = Some(at);
        let open = requested.then_some(egui::SetOpenCommand::Bool(true));
        let shown = egui::Popup::menu(response)
            .open_memory(open)
            .at_position(at)
            .show(menu);
        if shown.is_none() && !requested {
            *remembered = None;
        }
    } else {
        response.context_menu(menu);
    }
}

/// The menu of a right click in the document.
pub fn context_menu(
    ui: &mut Ui,
    texts: &Texts,
    format: &Formatting,
    profile: Profile,
    spelling: &[(String, Cmd)],
    at_change: bool,
    out: &mut Vec<Cmd>,
) {
    for (label, cmd) in spelling {
        if icons::menu_entry(ui, texts, ("", label), None, false, true).clicked() {
            out.push(cmd.clone());
            ui.close();
        }
    }
    if !spelling.is_empty() {
        ui.separator();
    }
    let mut ids = if profile.object_text && format.object.is_none() && !format.cursor {
        vec!["paste", "paste-plain", ""]
    } else {
        vec!["cut", "copy", "paste", "paste-plain", ""]
    };
    if profile.object_text {
        match format.context.as_str() {
            "Table" => ids.extend([
                "rows-above",
                "rows-below",
                "columns-left",
                "columns-right",
                "delete-rows",
                "delete-columns",
                "delete-table",
                "select-row",
                "merge-cells",
                "distribute-columns",
            ]),
            "Draw" | "MultiObject" => ids.extend([
                "object-edit-text",
                "object-duplicate",
                "object-size",
                "",
                "object-front",
                "object-back",
                "object-group",
                "object-ungroup",
            ]),
            "Graphic" => ids.extend([
                "object-duplicate",
                "object-size",
                "",
                "object-front",
                "object-back",
                "object-group",
                "object-ungroup",
            ]),
            "DrawText" | "TextObject" => ids.extend([
                "bold",
                "italic",
                "underline",
                "bullets",
                "numbering",
                "object-size",
            ]),
            _ => ids.extend([
                "slide-new",
                "slide-duplicate",
                "slide-delete",
                "slide-hide",
                "slide-reset",
                "ruler",
            ]),
        }
        ids.extend(["", "link", "comment"]);
    } else {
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
    }
    menu_entries(ui, texts, profile, &ids, format.cursor, out);
    if profile.object_text {
        let name = texts.get("slide-layout");
        icons::submenu(ui, texts, ("slide-layout", &name), |ui| {
            menu_entries(ui, texts, profile, LAYOUTS, format.cursor, out);
        });
        let background = format.value("SlideBackground").parse().unwrap_or(-1);
        let name = texts.get("slide-background");
        icons::submenu(ui, texts, ("slide-background", &name), |ui| {
            if let Some(color) = slide_background_menu(ui, texts, background) {
                out.push(Cmd::with(
                    "libregui:slide-background",
                    &[("Color", "long", color.into())],
                ));
            }
        });
    }
}

/// Shared menu entries for the document, thumbnails and slide sorter.
pub fn menu_entries(
    ui: &mut Ui,
    texts: &Texts,
    profile: Profile,
    ids: &[&str],
    cursor: bool,
    out: &mut Vec<Cmd>,
) {
    for &id in ids {
        if id.is_empty() {
            ui.separator();
            continue;
        }
        let command = commands::command(id);
        if !command.fits(profile) {
            continue;
        }
        let keys = keys::key_text_for(texts, id, profile.kind);
        let enabled =
            !profile.object_text || !matches!(id, "delete-rows" | "delete-columns") || cursor;
        let name = texts.get(id);
        if icons::menu_entry(ui, texts, (id, &name), keys, false, enabled).clicked() {
            out.push(Cmd::Run(command));
            ui.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    use super::*;

    #[test]
    fn missing_helper_disables_only_helper_dependent_slide_status_buttons() {
        let texts = Texts::new("en");
        let format = Formatting::default();
        let mut zoom = 1.0;
        let mut out = Vec::new();
        let labels =
            ["show-start", "view-sorter", "view-normal", "view-notes"].map(|id| texts.get(id));
        let mut harness = Harness::builder()
            .with_context_setup(common::icons::install)
            .build_ui(|ui| {
                status(ui, &texts, &format, Some((0, 1)), true, &mut zoom, &mut out);
            });
        harness.step();

        for (label, disabled) in labels.into_iter().zip([true, false, false, true]) {
            let node = harness
                .query_all_by(|node| {
                    node.role() == Role::Button && node.label().as_deref() == Some(&label)
                })
                .last()
                .unwrap_or_else(|| panic!("missing status button {label}"));
            assert_eq!(
                node.accesskit_node().is_disabled(),
                disabled,
                "unexpected enabled state for {label}"
            );
        }
        drop(harness);
        assert!(
            out.is_empty(),
            "merely painting status must not run commands"
        );
    }
}
