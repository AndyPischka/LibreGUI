// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The data of a chart an extension has made, as PowerPoint shows it: the
//! cells of the data sheet the extension opens in the engine. It redraws the
//! chart after every change.

use common::forms::named;
use common::i18n::Texts;
use eframe::egui;
use serde_json::{Value, json};

#[derive(Default)]
pub struct ChartData {
    /// As the sheet shows them; `None` without a data sheet.
    cells: Option<Vec<Vec<String>>>,
    /// The cell being typed into and its text.
    typed: Option<(usize, usize, String)>,
    /// An extension may just have opened a sheet.
    pub look: bool,
}

/// Asks for the cells.
pub fn read() -> Value {
    json!({"Op": "chart-data", "Do": "read"})
}

fn column_name(column: usize) -> char {
    char::from(b'A' + column as u8)
}

impl ChartData {
    /// Takes over an answer of the engine; `false` if it is about something
    /// else.
    pub fn receive(&mut self, answer: &str) -> bool {
        let Ok(answer) = serde_json::from_str::<Value>(answer) else {
            return false;
        };
        if answer["Op"] != "chart-data" {
            // A panel of an extension has acted: it may have opened a sheet.
            self.look |= answer.get("Controls").is_some();
            return false;
        }
        if answer.get("Error").is_none() {
            self.cells = serde_json::from_value(answer["Cells"].clone()).unwrap_or_default();
        }
        true
    }

    /// The window with the cells; returns what to ask the engine.
    pub fn show(&mut self, ctx: &egui::Context, texts: &Texts) -> Option<Value> {
        let cells = self.cells.as_ref()?;
        let rows = cells.len() + 1;
        let columns = cells.first().map_or(0, Vec::len) + 1;
        let mut request = None;
        let mut close = false;
        egui::Window::new(texts.get("chart-data"))
            .id(egui::Id::unique("chart-data"))
            // Low down, where it hides little of the slide.
            .default_pos(ctx.content_rect().left_bottom() + egui::vec2(220.0, -230.0))
            .default_size([560.0, 170.0])
            .show(ctx, |ui| {
                // First, so that the cells cannot push it out of the window.
                close = ui.button(texts.get("chart-data-close")).clicked();
                // Fills whatever size the window is given.
                let cells_area = egui::ScrollArea::both().auto_shrink(false);
                cells_area.show(ui, |ui| {
                    egui::Grid::new("chart-data-cells").show(ui, |ui| {
                        ui.label("");
                        for column in 0..columns.min(26) {
                            ui.weak(column_name(column).to_string());
                        }
                        ui.end_row();
                        for row in 0..rows {
                            ui.weak((row + 1).to_string());
                            for column in 0..columns.min(26) {
                                let old = cells.get(row).and_then(|r| r.get(column));
                                let old = old.cloned().unwrap_or_default();
                                let mut text = match &self.typed {
                                    Some((r, c, text)) if (*r, *c) == (row, column) => text.clone(),
                                    _ => old.clone(),
                                };
                                let field = egui::TextEdit::singleline(&mut text);
                                let field = ui.add_sized([84.0, 20.0], field);
                                let name = format!("{}{}", column_name(column), row + 1);
                                named(&field, name);
                                if field.changed() {
                                    self.typed = Some((row, column, text.clone()));
                                }
                                if field.lost_focus() && text != old {
                                    self.typed = None;
                                    request = Some(json!({"Op": "chart-data", "Do": "set",
                                        "Row": row, "Column": column, "Value": text}));
                                }
                            }
                            ui.end_row();
                        }
                    });
                });
            });
        if close {
            self.cells = None;
            self.typed = None;
            request = Some(json!({"Op": "chart-data", "Do": "close"}));
        }
        request
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;

    #[test]
    fn the_window_can_be_enlarged() {
        let texts = Texts::new("de");
        let mut data = ChartData {
            cells: Some(vec![vec![String::new(); 12]; 40]),
            ..ChartData::default()
        };
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1200.0, 800.0))
            .build_ui(move |ui| {
                data.show(ui.ctx(), &texts);
            });
        harness.run();
        let window = |harness: &Harness| {
            let id = egui::Id::unique("chart-data");
            harness.ctx.memory(|memory| memory.area_rect(id)).unwrap()
        };
        let before = window(&harness);
        let corner = before.right_bottom() - egui::vec2(2.0, 2.0);
        harness.drag_at(corner);
        harness.step();
        harness.hover_at(corner + egui::vec2(200.0, 150.0));
        harness.step();
        harness.drop_at(corner + egui::vec2(200.0, 150.0));
        harness.run();
        let after = window(&harness);
        assert!(after.width() > before.width() + 150.0, "{before} {after}");
        assert!(after.height() > before.height() + 100.0, "{before} {after}");
    }
}
