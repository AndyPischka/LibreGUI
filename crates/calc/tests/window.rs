// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The frame around the sheet: ribbon and command search.

mod common;

use common::*;
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable as _;

#[test]
fn group_names_stand_in_the_middle_of_their_group() {
    let (_, mut harness) = new_document("captions", "en");
    settle(&mut harness);
    let rect = |label| harness.get_by_label(label).rect();
    let left = rect("Paste").left();
    let right = rect("Cut").right().max(rect("Copy").right());
    let name = rect("Clipboard").center().x;
    assert!(
        (name - (left + right) / 2.0).abs() < 4.0,
        "name at {name}, group from {left} to {right}"
    );
    screenshot(&mut harness, "calc-ribbon.png");
}

#[test]
fn the_search_at_the_top_right_runs_a_command() {
    let (_, mut harness) = new_document("command-search", "en");
    settle(&mut harness);
    let field = harness.get_by_label("Search commands (Alt+Q)").rect();
    let tab = harness.get_by_label("Home").rect();
    assert!(
        field.right() > 1150.0 && field.bottom() <= tab.top(),
        "{field:?}"
    );
    press(&mut harness, Modifiers::ALT, Key::Q);
    text(&mut harness, "bold");
    settle(&mut harness);
    screenshot(&mut harness, "calc-command-search.png");
    press(&mut harness, Modifiers::NONE, Key::Enter);
    state_is(&mut harness, "Bold", "true");
}

#[test]
fn options_keep_what_another_program_saved() {
    use ::common::settings::Settings;

    let files = temporary("options");
    let mut harness = gui(files.join("backups"), "en");
    editor(&mut harness).run("options");
    for _ in 0..3 {
        harness.step();
    }
    // Writer changes a setting while the dialog is open.
    let store = files.join("settings.json");
    Settings::load(store.clone()).change(|settings| settings.ruler = true);
    click_label(&mut harness, "Show icons in context menus");
    click_label(&mut harness, "OK");

    let saved = Settings::load(store);
    assert!(saved.ruler && !saved.context_icons);
}
