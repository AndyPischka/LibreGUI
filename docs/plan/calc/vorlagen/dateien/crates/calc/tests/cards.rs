// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One test for each function added by a card of the plan.
#![allow(unused_imports)]
// The first cards do not need every function below yet.
#![allow(dead_code)]

mod common;

use common::*;
use eframe::egui::{Key, Modifiers, pos2, vec2};
use egui_kittest::kittest::Queryable as _;

/// A German window with this table; tabs part columns, "\n" lines.
fn table<'a>(name: &str, content: &str) -> (std::path::PathBuf, Gui<'a>) {
    let (files, mut harness) = new_document(name, "de");
    editor(&mut harness).paste_text(content);
    settle(&mut harness);
    (files, harness)
}

/// Opens a dialog, writes into its first field and presses OK.
fn fill_in(harness: &mut Gui<'_>, id: &str, first: &str) {
    run(harness, id);
    run_until(harness, "dialog", |e| e.has_dialog());
    settle(harness);
    text(harness, first);
    click_label(harness, "OK");
    settle(harness);
}

/// Saves as ODS and returns `content.xml`.
fn saved(harness: &mut Gui<'_>, files: &std::path::Path) -> String {
    let path = files.join("saved.ods");
    save(harness, &path);
    xml(&path, "content.xml")
}
