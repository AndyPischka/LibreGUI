// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The deck "Functions" of the sidebar, as LibreOffice has it: a choice of
//! category, a search field, the list of the functions, the syntax and the
//! description of the chosen one, and a button that inserts it into the
//! current cell; a double click on a name does the same. The data is the
//! answer of "functions", shared with the dialog in `functions.rs`.

use common::forms::named;
use common::i18n::Texts;
use eframe::egui;

use crate::functions::Function;

/// The height of the list, so that the syntax and the button below it stay
/// visible while the list scrolls.
const LIST_HEIGHT: f32 = 200.0;

/// The categories of the list, each once, sorted; empty ones are left out.
fn categories(functions: &[Function]) -> Vec<&str> {
    let mut found: Vec<&str> = functions
        .iter()
        .map(|function| function.category.as_str())
        .filter(|category| !category.is_empty())
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// Whether the function is in the category; `None` means all.
fn in_category(function: &Function, category: Option<&str>) -> bool {
    category.is_none_or(|c| function.category == c)
}

/// Whether the function fits the category and the search text. `wanted` is
/// the search text in upper case, as the names of the functions are.
fn fits(function: &Function, wanted: &str, category: Option<&str>) -> bool {
    if !in_category(function, category) {
        return false;
    }
    function.name.to_uppercase().contains(wanted) || function.text.to_uppercase().contains(wanted)
}

/// What a changed search text or category chooses: the first function whose
/// name starts with the search text and that is in the category.
fn first_starting(functions: &[Function], wanted: &str, category: Option<&str>) -> Option<String> {
    for function in functions {
        let starts = function.name.to_uppercase().starts_with(wanted);
        if in_category(function, category) && starts {
            return Some(function.name.clone());
        }
    }
    None
}

#[derive(Default)]
pub struct FunctionsDeck {
    /// The chosen category; `None` shows all functions.
    category: Option<String>,
    search: String,
    /// The name of the chosen function rather than its place in the list,
    /// which is replaced when another document is opened.
    chosen: Option<String>,
}

impl FunctionsDeck {
    /// Draws the deck; the frame of the sidebar already has the title and a
    /// scroll area. Returns the name of the function to insert into the
    /// current cell.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        texts: &Texts,
        functions: &[Function],
    ) -> Option<String> {
        let mut insert: Option<String> = None;
        let mut category_changed = false;

        let found = categories(functions);
        let shown = self
            .category
            .clone()
            .unwrap_or_else(|| texts.get("functions-deck-all"));
        let combo = egui::ComboBox::from_id_salt("functions-deck-category")
            .selected_text(shown)
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                let all = texts.get("functions-deck-all");
                let on = self.category.is_none();
                if ui.selectable_label(on, all).clicked() && !on {
                    self.category = None;
                    category_changed = true;
                }
                for category in found {
                    let on = self.category.as_deref() == Some(category);
                    if ui.selectable_label(on, category).clicked() && !on {
                        self.category = Some(category.to_owned());
                        category_changed = true;
                    }
                }
            });
        named(&combo.response, texts.get("functions-deck-category"));

        let field = egui::TextEdit::singleline(&mut self.search).desired_width(f32::INFINITY);
        let search = ui.add(field);
        named(&search, texts.get("functions-deck-search"));

        // As in the dialog, typing chooses the first name that starts with it.
        let wanted = self.search.to_uppercase();
        if search.changed() || category_changed {
            self.chosen = first_starting(functions, &wanted, self.category.as_deref());
        }

        // A list of its own, so that what is below it keeps its place.
        // Cloned, so that the closure may change the chosen one.
        let category = self.category.clone();
        let frame = egui::Frame::group(ui.style()).inner_margin(2.0);
        frame.show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("functions-deck-list")
                .max_height(LIST_HEIGHT)
                .min_scrolled_height(LIST_HEIGHT)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for function in functions {
                        if !fits(function, &wanted, category.as_deref()) {
                            continue;
                        }
                        let on = self.chosen.as_deref() == Some(function.name.as_str());
                        let entry = ui.selectable_label(on, &function.name);
                        if entry.clicked() {
                            self.chosen = Some(function.name.clone());
                        }
                        if entry.double_clicked() {
                            insert = Some(function.name.clone());
                        }
                    }
                });
        });

        // Always there, so that the deck keeps its height.
        let chosen = self
            .chosen
            .as_deref()
            .and_then(|name| functions.iter().find(|f| f.name == name));
        let head = chosen.map(|f| format!("{}({})", f.name, f.arguments));
        ui.strong(head.unwrap_or_default());
        ui.label(chosen.map_or("", |f| f.text.as_str()));

        let label = texts.get("functions-deck-insert");
        let button = ui.add_enabled(chosen.is_some(), egui::Button::new(label));
        if button.clicked() {
            insert = chosen.map(|f| f.name.clone());
        }
        insert
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn function(name: &str, category: &str, text: &str) -> Function {
        Function {
            name: name.to_owned(),
            text: text.to_owned(),
            arguments: String::new(),
            category: category.to_owned(),
        }
    }

    fn listed() -> Vec<Function> {
        vec![
            function("ABS", "Math", "Returns the absolute value."),
            function("SUM", "Math", "Adds the numbers."),
            function("PV", "Fin", "Returns the present value."),
            function("TODAY", "Date", "Returns the current date."),
        ]
    }

    #[test]
    fn categories_are_sorted_and_come_once() {
        let mut functions = listed();
        functions.push(function("NOW", "", "No category."));
        functions.push(function("SUMIF", "Math", "Adds with a condition."));
        assert_eq!(categories(&functions), vec!["Date", "Fin", "Math"]);
    }

    #[test]
    fn the_search_looks_at_the_name_and_the_text() {
        let functions = listed();
        let sum = &functions[1];
        assert!(fits(sum, "SUM", None));
        assert!(fits(sum, "ADDS", None));
        assert!(!fits(sum, "VALUE", None));
        assert!(fits(sum, "SUM", Some("Math")));
        assert!(!fits(sum, "SUM", Some("Fin")));
        assert!(!fits(sum, "SUM", Some("Date")));
    }

    #[test]
    fn a_changed_search_chooses_the_first_starting_name() {
        let functions = listed();
        assert_eq!(
            first_starting(&functions, "S", None).as_deref(),
            Some("SUM")
        );
        assert_eq!(
            first_starting(&functions, "", Some("Fin")).as_deref(),
            Some("PV")
        );
        assert!(first_starting(&functions, "X", None).is_none());
        // SUM is not in this category.
        assert!(first_starting(&functions, "S", Some("Fin")).is_none());
    }
}
