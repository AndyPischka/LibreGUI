// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The Options dialog, with its categories on the left as in Word.

use common::forms::{field, section};
use eframe::egui::{self, Ui};

use common::i18n::Texts;
use common::settings::{LANGUAGES, QUICK, Settings};

const CATEGORIES: [&str; 4] = [
    "options-general",
    "options-save",
    "options-language",
    "options-quick",
];

pub fn show(ui: &mut Ui, texts: &Texts, chosen: &mut Settings, category: &mut usize, fresh: bool) {
    // The line between the columns is as tall as it may be, so say how tall.
    ui.set_max_height(250.0);
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(150.0);
            for (i, name) in CATEGORIES.iter().enumerate() {
                let item = ui.selectable_value(category, i, texts.get(name));
                if fresh && *category == i && i != 0 {
                    item.request_focus();
                }
            }
        });
        ui.separator();
        ui.vertical(|ui| {
            ui.set_width(360.0);
            ui.set_min_height(230.0);
            match *category {
                0 => general(ui, texts, chosen, fresh),
                1 => save(ui, texts, chosen),
                2 => language(ui, texts, chosen),
                _ => quick(ui, texts, chosen),
            }
        });
    });
}

fn general(ui: &mut Ui, texts: &Texts, chosen: &mut Settings, fresh: bool) {
    section(ui, texts, "options-personal");
    ui.horizontal(|ui| {
        let label = ui.label(texts.get("author-name"));
        field(ui, &mut chosen.author, 220.0, fresh).labelled_by(label.id);
    });
    section(ui, texts, "options-interface");
    ui.checkbox(&mut chosen.mini_toolbar, texts.get("options-mini-toolbar"));
    ui.checkbox(&mut chosen.ruler, texts.get("options-ruler"));
    ui.checkbox(
        &mut chosen.context_icons,
        texts.get("options-context-icons"),
    );
    ui.checkbox(&mut chosen.dark, texts.get("dark-mode"));
}

fn save(ui: &mut Ui, texts: &Texts, chosen: &mut Settings) {
    section(ui, texts, "options-save");
    ui.label(texts.get("options-format"));
    for (format, key) in [("odt", "format-odt"), ("docx", "format-docx")] {
        let checked = chosen.default_format == format;
        let radio = ui.radio(checked, texts.get(key));
        if radio.clicked() {
            chosen.default_format = format.into();
        }
    }
}

fn language(ui: &mut Ui, texts: &Texts, chosen: &mut Settings) {
    section(ui, texts, "options-language");
    ui.horizontal(|ui| {
        let label = ui.label(texts.get("options-display-language"));
        let name = |code: &str| {
            texts.get(match code {
                "de" => "language-de",
                "en" => "language-en",
                _ => "language-system",
            })
        };
        egui::ComboBox::from_id_salt("display-language")
            .selected_text(name(&chosen.language))
            .width(160.0)
            .show_ui(ui, |ui| {
                for code in LANGUAGES {
                    ui.selectable_value(&mut chosen.language, code.to_owned(), name(code));
                }
            })
            .response
            .labelled_by(label.id);
    });
    ui.add_space(6.0);
    ui.label(texts.get("options-language-note"));
}

fn quick(ui: &mut Ui, texts: &Texts, chosen: &mut Settings) {
    section(ui, texts, "options-quick");
    ui.label(texts.get("options-quick-note"));
    for id in QUICK {
        let mut on = chosen.quick.iter().any(|q| q == id);
        if ui.checkbox(&mut on, texts.get(id)).changed() {
            // In the order offered, whatever order they were ticked in.
            let old = std::mem::take(&mut chosen.quick);
            let keep = |q: &&str| {
                if *q == id {
                    on
                } else {
                    old.iter().any(|o| o == q)
                }
            };
            chosen.quick = QUICK.into_iter().filter(keep).map(str::to_owned).collect();
        }
    }
}
