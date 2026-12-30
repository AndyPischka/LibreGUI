// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The list behind a filter button. LibreOffice's own must never open: it
//! would block the engine.

use common::i18n::Texts;
use eframe::egui::{self, Pos2};
use serde_json::{Value, json};

use crate::Act;
use crate::grid::Filter;

/// What the list is about.
enum Of {
    Filter {
        filter: Filter,
        column: i32,
    },
    Pivot {
        table: String,
        field: String,
        /// The fields to choose from, if the arrow stands for several.
        fields: Vec<String>,
    },
}

pub struct Popup {
    of: Of,
    at: Pos2,
    /// Shown text, value and whether it is chosen; `None` while they come.
    values: Option<Vec<(String, Value, bool)>>,
    search: String,
    fresh: bool,
    /// Another field has been chosen: its entries are to be asked for.
    pub ask_again: bool,
}

impl Popup {
    pub fn new(filter: Filter, column: i32, at: Pos2) -> Self {
        Self::of(Of::Filter { filter, column }, at)
    }

    /// The list of a field of a PivotTable; `fields` must not be empty.
    pub fn pivot(table: String, fields: Vec<String>, at: Pos2) -> Self {
        let field = fields.first().cloned().unwrap_or_default();
        Self::of(
            Of::Pivot {
                table,
                field,
                fields,
            },
            at,
        )
    }

    fn of(of: Of, at: Pos2) -> Self {
        Self {
            of,
            at,
            values: None,
            search: String::new(),
            fresh: true,
            ask_again: false,
        }
    }

    /// The function that lists the entries, and its arguments.
    pub fn question(&self) -> (&'static str, Value) {
        match &self.of {
            Of::Filter { filter, column } => (
                "filter_values",
                json!({"Range": filter.range, "Column": column}),
            ),
            Of::Pivot { table, field, .. } => {
                ("pivot_items", json!({"Name": table, "Field": field}))
            }
        }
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
        match &self.of {
            Of::Filter { filter, column } => {
                let column = column - filter.first;
                Act::ask(
                    "sort",
                    json!({"Range": filter.range, "Keys": [[column, ascending]], "Header": true}),
                )
            }
            Of::Pivot { table, field, .. } => Act::ask(
                "pivot_item_set",
                json!({"Name": table, "Field": field, "Ascending": ascending}),
            ),
        }
    }

    /// `None` shows everything.
    fn set(&self, values: Option<Vec<Value>>) -> Act {
        match &self.of {
            Of::Filter { filter, column } => Act::ask(
                "filter_set",
                json!({"Range": filter.range, "Column": column, "Values": values}),
            ),
            Of::Pivot { table, field, .. } => Act::ask(
                "pivot_item_set",
                json!({"Name": table, "Field": field, "Shown": values}),
            ),
        }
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
                    if let Of::Pivot { field, fields, .. } = &mut self.of
                        && fields.len() > 1
                    {
                        ui.label(texts.get("pivot-field"));
                        for name in fields.iter() {
                            if ui.radio_value(field, name.clone(), name).changed() {
                                self.values = None;
                                self.search.clear();
                                self.ask_again = true;
                            }
                        }
                        ui.separator();
                    }
                    // Entries of a menu: flat, as wide as the list.
                    ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                        let entry = |ui: &mut egui::Ui, key: &str| {
                            let button =
                                egui::Button::new(texts.get(key)).frame_when_inactive(false);
                            ui.add(button).clicked()
                        };
                        for (key, ascending) in
                            [("sort-ascending", true), ("sort-descending", false)]
                        {
                            if entry(ui, key) {
                                out.push(self.sort(ascending));
                                open = false;
                            }
                        }
                        if entry(ui, "filter-clear") {
                            out.push(self.set(None));
                            open = false;
                        }
                    });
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
