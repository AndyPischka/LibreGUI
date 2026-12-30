// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The sidebar of the spreadsheet.

mod common;

use common::*;
use egui_kittest::kittest::Queryable as _;

/// Draws until something with this name is on screen.
#[track_caller]
fn appears(harness: &mut Gui<'_>, label: &str) {
    let start = std::time::Instant::now();
    while harness.query_all_by_label(label).next().is_none() {
        assert!(
            start.elapsed() < std::time::Duration::from_secs(30),
            "no '{label}' on screen"
        );
        harness.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    harness.step();
}

#[test]
fn a_function_is_inserted_from_its_deck() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = new_document("sidebar-functions", "en");
    let harness = &mut harness;
    editor(harness).open_deck(Some("functions"));
    appears(harness, "ABS");
    harness.get_by_label("ABS").click();
    harness.step();
    harness.step();
    screenshot(harness, "calc-sidebar-functions.png");
    // The tab "Insert" of the ribbon has the same name; the button is further down.
    harness
        .get_all_by_label("Insert")
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .expect("the button")
        .click();
    for _ in 0..3 {
        harness.step();
    }
    run_until(harness, "formula", |e| e.typed_formula() == Some("=ABS("));
    editor(harness).open_deck(None);
}

#[test]
fn the_shared_decks_work_on_cells() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = new_document("sidebar-cells", "en");
    let harness = &mut harness;
    put(harness, "A1", "text");
    go(harness, "A1");

    editor(harness).open_deck(Some("properties"));
    harness.step();
    harness.step();
    screenshot(harness, "calc-sidebar-properties.png");

    editor(harness).open_deck(Some("styles"));
    appears(harness, "Good");
    click_label(harness, "Good");
    run_until(harness, "cell style", |e| e.is_modified());
    settle(harness);
    screenshot(harness, "calc-sidebar-styles.png");

    editor(harness).open_deck(Some("navigator"));
    appears(harness, "Sheets (1)");
    screenshot(harness, "calc-sidebar-navigator.png");

    editor(harness).open_deck(Some("gallery"));
    run_until(harness, "pictures", |e| !e.gallery_titles().is_empty());
    harness.step();
    screenshot(harness, "calc-sidebar-gallery.png");
    editor(harness).open_deck(None);
}
