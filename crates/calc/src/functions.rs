// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The dialog "Insert Function".

use app::Texts;
use app::dialogs::{Answer, Shape, field, list, modal, named};
use eframe::egui;
use serde_json::Value;

struct Function {
    name: String,
    text: String,
    /// Such as "Number1; Number2".
    arguments: String,
}

pub struct Functions {
    all: Vec<Function>,
    search: String,
    chosen: Option<usize>,
    fresh: bool,
}

impl Functions {
    /// `read` is the answer of the function "functions".
    pub fn new(read: &Value) -> Self {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let listed = read["Functions"].as_array().into_iter().flatten();
        let mut all: Vec<Function> = listed
            .map(|one| {
                let arguments = one["Arguments"].as_array().into_iter().flatten();
                let arguments: Vec<String> = arguments.map(|a| text(&a[0])).collect();
                Function {
                    name: text(&one["Name"]),
                    text: text(&one["Text"]),
                    arguments: arguments.join("; "),
                }
            })
            .collect();
        all.sort_by(|a, b| a.name.cmp(&b.name));
        Self {
            all,
            search: String::new(),
            chosen: None,
            fresh: true,
        }
    }

    /// `false` once it is closed. `out` gets the name of the function.
    pub fn show(&mut self, ctx: &egui::Context, texts: &Texts, out: &mut Option<String>) -> bool {
        let mut shape = Shape::new(crate::title(texts, "functions"), 460.0);
        shape.ok_enabled = self.chosen.is_some();
        let fresh = std::mem::take(&mut self.fresh);
        let answer = modal(ctx, texts, shape, fresh, |ui| {
            let search = field(ui, &mut self.search, 420.0, fresh);
            named(&search, texts.get("functions-search"));
            let wanted = self.search.to_uppercase();
            if search.changed() {
                let starts = |f: &Function| f.name.starts_with(&wanted);
                self.chosen = self.all.iter().position(starts);
            }
            list(ui, egui::Id::unique("functions"), 220.0, 420.0, |ui| {
                ui.vertical(|ui| {
                    for (place, one) in self.all.iter().enumerate() {
                        let fits =
                            one.name.contains(&wanted) || one.text.to_uppercase().contains(&wanted);
                        if !fits {
                            continue;
                        }
                        let on = self.chosen == Some(place);
                        if ui.selectable_label(on, &one.name).clicked() {
                            self.chosen = Some(place);
                        }
                    }
                });
            });
            // Always there, so that the dialog keeps its height.
            let one = self.chosen.map(|place| &self.all[place]);
            let head = one.map(|f| format!("{}({})", f.name, f.arguments));
            ui.strong(head.unwrap_or_default());
            ui.label(one.map_or("", |f| f.text.as_str()));
        });
        if answer == Some(Answer::Ok)
            && let Some(place) = self.chosen
        {
            *out = Some(self.all[place].name.clone());
        }
        answer.is_none()
    }
}
