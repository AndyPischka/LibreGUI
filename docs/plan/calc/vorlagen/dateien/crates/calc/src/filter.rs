// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The list behind a filter button. LibreOffice's own must never open: it
//! would block the engine.

use app::Texts;
use eframe::egui::{self, Pos2};
use serde_json::{Value, json};

use crate::Act;
use crate::grid::Filter;

pub struct Popup {
    filter: Filter,
    column: i32,
    at: Pos2,
    /// Shown text, value and whether it is chosen; `None` while they come.
    values: Option<Vec<(String, Value, bool)>>,
    search: String,
    fresh: bool,
}

impl Popup {
    pub fn new(filter: Filter, column: i32, at: Pos2) -> Self {
        Self {
            filter,
            column,
            at,
            values: None,
            search: String::new(),
            fresh: true,
        }
    }

    /// The arguments for the function "filter_values".
    pub fn question(&self) -> Value {
        json!({"Range": self.filter.range, "Column": self.column})
    }

    pub fn answered(&mut self, result: &Value) {
        let values = result["Values"].as_array().into_iter().flatten();
        self.values = Some(
            values
                .map(|entry| {
                    let text = entry[0].as_str().unwrap_or_default().to_owned();
                    let on = entry[2].as_bool().unwrap_or(true);
                    (text, entry[1].clone(), on)
                })
                .collect(),
        );
    }

    fn sort(&self, ascending: bool) -> Act {
        let column = self.column - self.filter.first;
        Act::ask(
            "sort",
            json!({"Range": self.filter.range, "Keys": [[column, ascending]], "Header": true}),
        )
    }

    fn set(&self, values: Option<Vec<Value>>) -> Act {
        Act::ask(
            "filter_set",
            json!({"Range": self.filter.range, "Column": self.column, "Values": values}),
        )
    }

    /// `false` once it is closed.
    pub fn show(&mut self, ctx: &egui::Context, texts: &Texts, out: &mut Vec<Act>) -> bool {
        let mut open = true;
        // What OK sets; done at the end, `self` is still in use before.
        let mut chosen_values = None;
        let area = egui::Area::new(egui::Id::unique("filter"))
            .order(egui::Order::Foreground)
            .fixed_pos(self.at)
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(240.0);
                    for (key, ascending) in [("sort-ascending", true), ("sort-descending", false)] {
                        if ui.button(texts.get(key)).clicked() {
                            out.push(self.sort(ascending));
                            open = false;
                        }
                    }
                    if ui.button(texts.get("filter-clear")).clicked() {
                        out.push(self.set(None));
                        open = false;
                    }
                    ui.separator();
                    let search = egui::TextEdit::singleline(&mut self.search)
                        .hint_text(texts.get("filter-search"));
                    let search = ui.add(search);
                    if self.fresh {
                        search.request_focus();
                    }
                    let Some(values) = &mut self.values else {
                        ui.spinner();
                        return;
                    };
                    let wanted = self.search.to_lowercase();
                    let fits = |text: &str| text.to_lowercase().contains(&wanted);
                    let shown = || values.iter().filter(|(text, ..)| fits(text));
                    let mut all = shown().all(|(.., on)| *on);
                    if ui
                        .checkbox(&mut all, texts.get("filter-select-all"))
                        .changed()
                    {
                        for (.., on) in values.iter_mut().filter(|(text, ..)| fits(text)) {
                            *on = all;
                        }
                    }
                    let rows: Vec<usize> =
                        (0..values.len()).filter(|&i| fits(&values[i].0)).collect();
                    egui::ScrollArea::vertical()
                        .max_height(200.0)
                        .auto_shrink(false)
                        .show_rows(ui, 18.0, rows.len(), |ui, seen| {
                            for &row in &rows[seen] {
                                let (text, _, on) = &mut values[row];
                                let name = match text.is_empty() {
                                    true => texts.get("filter-empty"),
                                    false => text.clone(),
                                };
                                ui.checkbox(on, name);
                            }
                        });
                    ui.separator();
                    ui.horizontal(|ui| {
                        // What the search hides is not chosen, as in Excel.
                        let chosen: Vec<Value> = values
                            .iter()
                            .filter(|(text, _, on)| *on && fits(text))
                            .map(|(_, value, _)| value.clone())
                            .collect();
                        let everything = chosen.len() == values.len();
                        let ok = egui::Button::new(texts.get("ok"));
                        if ui.add_enabled(!chosen.is_empty(), ok).clicked() {
                            chosen_values = Some((!everything).then_some(chosen));
                        }
                        if ui.button(texts.get("cancel")).clicked() {
                            open = false;
                        }
                    });
                });
            });
        if let Some(values) = chosen_values {
            out.push(self.set(values));
            open = false;
        }
        let outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !area.response.rect.contains(p))
        });
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let fresh = std::mem::take(&mut self.fresh);
        open && (fresh || !(outside || escape))
    }
}
