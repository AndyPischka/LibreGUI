// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! PivotTables, made and changed as in Excel.

mod common;

use common::*;
use eframe::egui::{accesskit::Role, vec2};
use egui_kittest::kittest::Queryable as _;

const DATA: &str = "Ort\tJahr\tZahl\nx\t2025\t1\ny\t2025\t2\nx\t2026\t4\n";

/// A German window with [`DATA`] and the dialog "Create PivotTable" open.
fn asking<'a>(name: &str) -> (std::path::PathBuf, Gui<'a>) {
    let (files, mut harness) = new_document(name, "de");
    editor(&mut harness).paste_text(DATA);
    settle(&mut harness);
    go(&mut harness, "A2");
    run(&mut harness, "pivot");
    run_until(&mut harness, "dialog", |e| e.has_dialog());
    settle(&mut harness);
    (files, harness)
}

/// An empty PivotTable on a new sheet, with its field list.
fn empty<'a>(name: &str) -> (std::path::PathBuf, Gui<'a>) {
    let (files, mut harness) = asking(name);
    click_label(&mut harness, "OK");
    run_until(&mut harness, "sheet", |e| e.sheet_names().len() == 2);
    settle(&mut harness);
    assert_eq!(editor(&mut harness).notice(), None);
    (files, harness)
}

/// Checks or unchecks a field of the list.
#[track_caller]
fn tick(harness: &mut Gui<'_>, field: &str) {
    harness.get_by_role_and_label(Role::CheckBox, field).click();
    for _ in 0..3 {
        harness.step();
    }
    settle(harness);
}

/// Opens the menu of an entry of an area and chooses from it.
#[track_caller]
fn choose(harness: &mut Gui<'_>, entry: &str, item: &str) {
    click_label(harness, entry);
    click_label(harness, item);
    settle(harness);
}

/// The contents of a block of cells, row by row, "|" between the columns.
fn cells(harness: &mut Gui<'_>, columns: &str, rows: std::ops::RangeInclusive<u32>) -> Vec<String> {
    let mut lines = Vec::new();
    for row in rows {
        let mut line = Vec::new();
        for column in columns.chars() {
            go(harness, &format!("{column}{row}"));
            settle(harness);
            line.push(editor(harness).formula().to_owned());
        }
        lines.push(line.join("|"));
    }
    // Back into the table, so that its field list stays.
    go(harness, "A3");
    settle(harness);
    lines
}

/// Clicks the arrow of the field button in this cell.
fn arrow(harness: &mut Gui<'_>, column: i32, row: i32) {
    let at = editor(harness).cell_rect(column, row).right_bottom() - vec2(6.0, 6.0);
    click(harness, at);
    settle(harness);
}

#[test]
fn fields_go_into_the_areas() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = empty("pivot-areas");
    let harness = &mut harness;
    assert_eq!(editor(harness).sheet_names(), ["Tabelle1", "Pivot1"]);
    assert_eq!(editor(harness).address(), "A3");
    screenshot(harness, "calc-pivot-empty.png");

    // Text makes rows, numbers are summed.
    tick(harness, "Ort");
    tick(harness, "Zahl");
    assert_eq!(
        cells(harness, "AB", 3..=6),
        ["Ort|Summe von Zahl", "x|5", "y|2", "Gesamtergebnis|7"]
    );

    choose(harness, "Werte: Summe von Zahl", "Anzahl");
    assert_eq!(
        cells(harness, "AB", 4..=6),
        ["x|2", "y|1", "Gesamtergebnis|3"]
    );

    tick(harness, "Jahr");
    choose(harness, "Werte: Summe von Jahr", "In Spalten verschieben");
    screenshot(harness, "calc-pivot-columns.png");
    assert_eq!(
        cells(harness, "ABCD", 4..=7),
        [
            "Ort|2025|2026|Gesamtergebnis",
            "x|1|1|2",
            "y|1||1",
            "Gesamtergebnis|2|1|3"
        ]
    );

    // The two tabs that show up inside a PivotTable.
    for (tab, name) in [
        ("PivotTable-Analyse", "calc-pivot-analyze.png"),
        ("Entwurf", "calc-pivot-design.png"),
    ] {
        click_label(harness, tab);
        settle(harness);
        screenshot(harness, name);
    }
    click_label(harness, "Start");

    // Unchecked, a field leaves the table.
    tick(harness, "Jahr");
    assert_eq!(cells(harness, "AB", 4..=4), ["x|2"]);
}

/// Drags the middle of one widget onto another.
#[track_caller]
fn drag_to(harness: &mut Gui<'_>, from: &str, to: &str) {
    // A field of the list shares its name with the text of its check box.
    let from = match harness.query_by_role_and_label(Role::CheckBox, from) {
        Some(field) => field.rect().center(),
        None => harness.get_by_label(from).rect().center(),
    };
    let to = harness.get_by_label(to).rect().center();
    drag(harness, from, to);
    settle(harness);
}

#[test]
fn fields_are_dragged_and_keep_their_order() {
    if !installed() {
        return;
    }
    let (files, mut harness) = empty("pivot-drag");
    let harness = &mut harness;
    // The heading over the row fields is written by LibreOffice itself.
    let rows = if libreoffice_language(harness) == "de" {
        "Zeilenbeschriftungen"
    } else {
        "Row Labels"
    };
    tick(harness, "Ort");
    tick(harness, "Zahl");
    // Jahr is summed at first; dragged in front of Ort, it makes rows.
    tick(harness, "Jahr");
    drag_to(harness, "Werte: Summe von Jahr", "Zeilen: Ort");
    screenshot(harness, "calc-pivot-two-rows.png");
    // Both row fields share a column, as in the compact layout of Excel.
    assert_eq!(
        cells(harness, "AB", 3..=5),
        [
            format!("{rows}|Summe von Zahl"),
            "2025|3".to_owned(),
            "x|1".to_owned()
        ]
    );
    choose(harness, "Zeilen: Jahr", "Nach unten");
    screenshot(harness, "calc-pivot-compact.png");
    assert_eq!(cells(harness, "AB", 4..=5), ["x|5", "2025|1"]);

    // Their one arrow asks for the field.
    arrow(harness, 0, 2);
    harness
        .get_by_role_and_label(Role::RadioButton, "Jahr")
        .click();
    settle(harness);
    screenshot(harness, "calc-pivot-popup-fields.png");
    tick(harness, "2026");
    click_label(harness, "OK");
    settle(harness);
    assert_eq!(cells(harness, "AB", 6..=6), ["y|2"]);
    screenshot(harness, "calc-pivot-funnel.png");
    arrow(harness, 0, 2);
    harness
        .get_by_role_and_label(Role::RadioButton, "Jahr")
        .click();
    settle(harness);
    click_label(harness, "Filter löschen");
    settle(harness);

    // Subtotals and grand totals.
    run(harness, "pivot-subtotals-hide");
    assert_eq!(cells(harness, "AB", 4..=4), ["x|"]);
    run(harness, "pivot-subtotals-show");
    assert_eq!(cells(harness, "AB", 4..=4), ["x|5"]);
    run(harness, "pivot-grand-off");
    assert!(
        !cells(harness, "A", 3..=12)
            .iter()
            .any(|c| c == "Gesamtergebnis")
    );
    run(harness, "pivot-grand-on");

    // Two values: their entry may go to the rows.
    drag_to(harness, "Zahl", "Werte: Summe von Zahl");
    harness.get_by_label("Werte: Summe von Zahl");
    choose(harness, "Werte: Summe von Zahl2", "Maximum");
    screenshot(harness, "calc-pivot-two-values.png");
    choose(harness, "Spalten: Σ Werte", "In Zeilen verschieben");
    click_label(harness, "Zeilen: Σ Werte");
    settle(harness);

    // Dragged back to the list, a field is gone.
    drag_to(harness, "Zeilen: Jahr", "Suchen");

    let path = files.join("saved.ods");
    save(harness, &path);
    let content = xml(&path, "content.xml");
    assert!(content.contains("table:data-pilot-table "), "{content}");
}

#[test]
fn the_buttons_sort_and_filter() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = empty("pivot-buttons");
    let harness = &mut harness;
    tick(harness, "Ort");
    tick(harness, "Zahl");

    arrow(harness, 0, 2);
    screenshot(harness, "calc-pivot-popup.png");
    click_label(harness, "Von Z bis A sortieren");
    settle(harness);
    assert_eq!(cells(harness, "AB", 4..=5), ["y|2", "x|5"]);

    arrow(harness, 0, 2);
    tick(harness, "y");
    click_label(harness, "OK");
    settle(harness);
    assert_eq!(cells(harness, "AB", 4..=5), ["x|5", "Gesamtergebnis|5"]);

    // What was hidden and sorted stays so when the table is built anew.
    tick(harness, "Jahr");
    // Two values have a line of their own above the field names.
    assert_eq!(cells(harness, "A", 5..=6), ["x", "Gesamtergebnis"]);
    arrow(harness, 0, 3);
    click_label(harness, "Filter löschen");
    settle(harness);
    assert_eq!(cells(harness, "A", 5..=6), ["y", "x"]);

    // A field above the table filters all of it.
    choose(harness, "Werte: Summe von Jahr", "In Filter verschieben");
    screenshot(harness, "calc-pivot-page.png");
    assert_eq!(cells(harness, "A", 3..=3), ["Jahr"]);
    arrow(harness, 1, 2);
    tick(harness, "2026");
    click_label(harness, "OK");
    settle(harness);
    screenshot(harness, "calc-pivot-filtered.png");
    assert_eq!(cells(harness, "AB", 6..=7), ["y|2", "x|1"]);
}

#[test]
fn refresh_source_and_delete() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = empty("pivot-refresh");
    let harness = &mut harness;
    tick(harness, "Ort");
    tick(harness, "Zahl");

    click_label(harness, "Tabelle1");
    settle(harness);
    put(harness, "C2", "10");
    put(harness, "A5", "z");
    put(harness, "C5", "8");
    click_label(harness, "Pivot1");
    settle(harness);
    go(harness, "A3");
    settle(harness);
    press(harness, eframe::egui::Modifiers::ALT, eframe::egui::Key::F5);
    settle(harness);
    assert_eq!(cells(harness, "AB", 4..=4), ["x|14"]);

    run(harness, "pivot-source");
    run_until(harness, "dialog", |e| e.has_dialog());
    settle(harness);
    text(harness, "Tabelle1!A1:C5");
    click_label(harness, "OK");
    settle(harness);
    assert_eq!(editor(harness).notice(), None);
    assert_eq!(cells(harness, "AB", 6..=7), ["z|8", "Gesamtergebnis|24"]);

    run(harness, "pivot-delete");
    assert_eq!(cells(harness, "AB", 3..=7), ["|", "|", "|", "|", "|"]);
}

#[test]
fn on_an_existing_sheet() {
    if !installed() {
        return;
    }
    let (files, mut harness) = asking("pivot-here");
    let harness = &mut harness;
    click_label(harness, "Vorhandenes Arbeitsblatt");
    harness
        .get_by_role_and_label(Role::TextInput, "Ziel:")
        .focus();
    harness.step();
    // On top of the data.
    text(harness, "B2");
    click_label(harness, "OK");
    settle(harness);
    assert_eq!(
        editor(harness).take_notice().as_deref(),
        Some("Dort stehen schon Daten, die die PivotTable überdecken würde.")
    );
    assert_eq!(cells(harness, "ABC", 2..=2), ["x|2025|1"]);

    go(harness, "A2");
    run(harness, "pivot");
    run_until(harness, "dialog", |e| e.has_dialog());
    settle(harness);
    click_label(harness, "Vorhandenes Arbeitsblatt");
    harness
        .get_by_role_and_label(Role::TextInput, "Ziel:")
        .focus();
    harness.step();
    text(harness, "E3");
    click_label(harness, "OK");
    settle(harness);
    assert_eq!(editor(harness).notice(), None);
    assert_eq!(editor(harness).sheet_names(), ["Tabelle1"]);
    assert_eq!(editor(harness).address(), "E3");
    tick(harness, "Ort");
    tick(harness, "Zahl");
    go(harness, "F4");
    settle(harness);
    assert_eq!(editor(harness).formula(), "5");

    // Growing onto data: the table stays as it was, and so do the data.
    put(harness, "G3", "bleibt");
    go(harness, "E3");
    settle(harness);
    tick(harness, "Jahr");
    assert_eq!(
        editor(harness).take_notice().as_deref(),
        Some("Dort stehen schon Daten, die die PivotTable überdecken würde.")
    );
    go(harness, "G3");
    settle(harness);
    assert_eq!(editor(harness).formula(), "bleibt");
    go(harness, "F4");
    settle(harness);
    assert_eq!(editor(harness).formula(), "5");
    go(harness, "E3");
    settle(harness);

    // A file that has one shows the list again.
    let path = files.join("saved.ods");
    save(harness, &path);
    let mut harness = gui(files.join("backups"), "de");
    editor(&mut harness).open(path);
    ready(&mut harness);
    go(&mut harness, "E3");
    settle(&mut harness);
    harness.get_by_label("Zeilen: Ort");
    harness.get_by_label("Werte: Summe von Zahl");
    screenshot(&mut harness, "calc-pivot-reopened.png");
    // The file keeps what was written into the table.
    go(&mut harness, "F3");
    settle(&mut harness);
    assert_eq!(editor(&mut harness).formula(), "Summe von Zahl");
}

#[test]
fn refreshing_keeps_what_is_below() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = empty("pivot-refresh-below");
    let harness = &mut harness;
    tick(harness, "Ort");
    tick(harness, "Zahl");
    let before = cells(harness, "AB", 3..=6);

    put(harness, "A7", "bleibt");
    click_label(harness, "Tabelle1");
    settle(harness);
    // The last x becomes a third row-field entry, without extending the source.
    put(harness, "A4", "z");
    click_label(harness, "Pivot1");
    settle(harness);
    go(harness, "A3");
    settle(harness);
    run(harness, "pivot-refresh");
    assert_eq!(
        editor(harness).take_notice().as_deref(),
        Some("Dort stehen schon Daten, die die PivotTable überdecken würde.")
    );
    expect(harness, "A7", "bleibt");
    assert_eq!(cells(harness, "AB", 3..=6), before);

    go(harness, "A7");
    run(harness, "clear-contents");
    go(harness, "A3");
    settle(harness);
    run(harness, "pivot-refresh");
    assert_eq!(editor(harness).notice(), None);
    assert_eq!(cells(harness, "AB", 6..=7), ["z|4", "Gesamtergebnis|7"]);
}

#[test]
fn a_second_table_on_a_new_sheet() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = empty("pivot-second-sheet");
    let harness = &mut harness;
    click_label(harness, "Tabelle1");
    settle(harness);
    go(harness, "A2");
    run(harness, "pivot");
    run_until(harness, "dialog", |e| e.has_dialog());
    settle(harness);
    click_label(harness, "OK");
    run_until(harness, "second sheet", |e| {
        e.sheet_names().contains(&"Pivot2")
    });
    settle(harness);
    assert_eq!(editor(harness).notice(), None);
    {
        let sheets = editor(harness).sheet_names();
        assert_eq!(sheets.len(), 3);
        assert!(sheets.contains(&"Pivot1"));
        assert!(sheets.contains(&"Pivot2"));
    }

    tick(harness, "Ort");
    harness.get_by_label("Zeilen: Ort");
    assert_eq!(editor(harness).notice(), None);
}
