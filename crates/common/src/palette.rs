// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The command search at the top right of every window: a field and, below
//! it, what it finds.

use eframe::egui::{self, Key, Modifiers, RichText, Ui, vec2};

use crate::forms::named;
use crate::i18n::Texts;

/// A command the search offers.
pub struct Found {
    pub id: &'static str,
    /// Tab and group it stands in, as message ids; empty where there is none.
    pub place: (&'static str, &'static str),
}

/// How well the command `id` answers `query`: the smaller, the better.
pub fn rank(texts: &Texts, id: &str, query: &str) -> Option<u8> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return None;
    }
    let name = texts.get(id).to_lowercase();
    let terms = texts.attribute(id, "search").unwrap_or_default();
    let all = format!("{name} {}", terms.to_lowercase());
    if name.starts_with(&query) {
        Some(0)
    } else if name.contains(&query) {
        Some(1)
    } else {
        query
            .split_whitespace()
            .all(|word| all.contains(word))
            .then_some(2)
    }
}

#[derive(Default)]
pub struct Palette {
    pub query: String,
    selected: usize,
    /// Take the keyboard in the next frame.
    pub focus: bool,
}

impl Palette {
    /// Draws the field and returns the id of the command that was chosen.
    /// `search` gives the commands a query finds and the features it names
    /// that the program lacks.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        texts: &Texts,
        search: impl FnOnce(&str) -> (Vec<Found>, Vec<&'static str>),
    ) -> Option<&'static str> {
        let (mut results, mut missing) = search(&self.query);
        results.truncate(8);
        missing.truncate(3);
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
                    run = results.get(self.selected).map(|found| found.id);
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
        named(&field, texts.get("command-field"));
        if std::mem::take(&mut self.focus) {
            field.request_focus();
        }
        if field.changed() {
            self.selected = 0;
        }
        if self.query.trim().is_empty() {
            return None;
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
                    for (i, found) in results.iter().enumerate() {
                        let (tab, group) = found.place;
                        let place = match (tab, group) {
                            ("", _) => String::new(),
                            (tab, "") => texts.get(tab),
                            (tab, group) => format!("{} › {}", texts.get(tab), texts.get(group)),
                        };
                        let button =
                            egui::Button::selectable(i == self.selected, texts.get(found.id))
                                .right_text(RichText::new(place).small())
                                .min_size(vec2(360.0, 0.0));
                        if ui.add(button).clicked() {
                            run = Some(found.id);
                        }
                    }
                    for id in &missing {
                        let key = format!("missing-{id}");
                        ui.strong(texts.with("not-yet", "name", &texts.get(&key)));
                        ui.label(texts.attribute(&key, "instead").unwrap_or_default());
                    }
                });
            });
        if run.is_some() {
            self.query.clear();
            field.surrender_focus();
        } else if field.lost_focus() && !area.response.contains_pointer() {
            self.query.clear();
        }
        run
    }
}
