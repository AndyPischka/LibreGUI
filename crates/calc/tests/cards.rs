// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! One test for each function added by a card of the plan.
#![allow(unused_imports)]
// The first cards do not need every function below yet.
#![allow(dead_code)]

mod common;

use common::*;
use eframe::egui::{self, Key, Modifiers, pos2, vec2};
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

#[test]
fn filling_with_commands() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k01", "7\n\n\n");
    let harness = &mut harness;
    go(harness, "A1:A3");
    run(harness, "fill-down");
    expect(harness, "A3", "7");
    go(harness, "A3:C3");
    run(harness, "fill-right");
    expect(harness, "C3", "7");
}

#[test]
fn cells_move() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k02", "a\tb\nc\td\n");
    let harness = &mut harness;
    go(harness, "A1");
    run(harness, "cells-down");
    expect(harness, "A2", "a");
    expect(harness, "B1", "b");
    go(harness, "A1");
    run(harness, "cells-up");
    expect(harness, "A1", "a");
    run(harness, "cells-left");
    expect(harness, "A1", "b");
}

#[test]
fn font_effects() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k03", "a\n");
    let harness = &mut harness;
    go(harness, "A1");
    press(harness, Modifiers::COMMAND, Key::Num5);
    state_is(harness, "Strikeout", "true");
}

#[test]
fn arrows_of_formulas() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k04", "1\n=A1\n");
    let harness = &mut harness;
    go(harness, "A2");
    for id in [
        "trace-precedents",
        "trace-remove-precedents",
        "trace-remove-dependents",
    ] {
        run(harness, id);
        assert_eq!(editor(harness).notice(), None, "{id}");
    }
}

#[test]
fn page_breaks() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k05", "a\nb\nc\n");
    let harness = &mut harness;
    go(harness, "A2");
    run(harness, "row-break");
    let xml = saved(harness, &files);
    assert!(xml.contains("fo:break-before=\"page\""), "{xml}");
}

#[test]
fn conditional_formatting() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k06", "1\n9\n");
    let harness = &mut harness;
    go(harness, "A1:A2");
    run(harness, "condition-add");
    run_until(harness, "dialog", |e| e.has_dialog());
    settle(harness);
    let field = harness.get_by_label("Wert oder Formel:");
    field.focus();
    harness.step();
    text(harness, "5");
    click_label(harness, "OK");
    settle(harness);
    assert_eq!(editor(harness).notice(), None);
    screenshot(harness, "calc-k06.png");
    let xml = saved(harness, &files);
    assert!(xml.contains("calcext:conditional-format "), "{xml}");
    go(harness, "A1:A2");
    run(harness, "condition-clear");
    assert!(!saved(harness, &files).contains("calcext:conditional-format "));
}

#[test]
fn header_and_footer() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k07", "a\n");
    let harness = &mut harness;
    fill_in(harness, "header-footer", "Entwurf");
    assert_eq!(editor(harness).notice(), None);
    saved(harness, &files);
    assert!(xml(&files.join("saved.ods"), "styles.xml").contains("Entwurf"));
}

#[test]
fn sorting_by_columns() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k08", "Name\tZahl\nc\t1\na\t2\nb\t3\n");
    let harness = &mut harness;
    go(harness, "A2");
    fill_in(harness, "sort-dialog", "");
    assert_eq!(editor(harness).notice(), None);
    expect(harness, "A1", "Name");
    expect(harness, "A2", "a");
    expect(harness, "B4", "1");
}

#[test]
fn subtotals() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k09", "Ort\tZahl\nx\t1\nx\t2\ny\t4\n");
    let harness = &mut harness;
    go(harness, "A2");
    fill_in(harness, "subtotals", "");
    assert_eq!(editor(harness).notice(), None);
    expect(harness, "B4", "=TEILERGEBNIS(9;$B$2:$B$3)");
    go(harness, "A2");
    run(harness, "subtotals-remove");
    expect(harness, "B4", "4");
}

#[test]
fn finding_and_replacing() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k10", "a\tHaus\nHausboot\tb\n");
    let harness = &mut harness;
    saved(harness, &files);
    go(harness, "A1");
    fill_in(harness, "find", "haus");
    run_until(harness, "first", |e| e.address() == "B1");
    assert_eq!(editor(harness).take_notice().unwrap(), "2 Zellen gefunden.");
    fill_in(harness, "find", "haus");
    run_until(harness, "second", |e| e.address() == "A2");
    assert!(!editor(harness).is_modified(), "searching changes nothing");
    fill_in(harness, "replace", "Haus");
    expect(harness, "A2", "boot");
}

#[test]
fn names_come_and_go() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k11", "a\n");
    let harness = &mut harness;
    go(harness, "A1");
    fill_in(harness, "define-name", "Kosten");
    assert!(saved(harness, &files).contains("Kosten"));
    fill_in(harness, "name-remove", "Kosten");
    assert!(!saved(harness, &files).contains("Kosten"));
}

#[test]
fn the_list_of_a_validation() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k12", "");
    let harness = &mut harness;
    go(harness, "B2");
    run(harness, "validation");
    run_until(harness, "dialog", |e| e.has_dialog());
    settle(harness);
    harness.get_by_value("Jeden Wert").click();
    harness.step();
    harness.step();
    click_label(harness, "Liste");
    harness.get_by_label("Minimum, Wert oder Quelle:").focus();
    harness.step();
    text(harness, "ja;nein");
    click_label(harness, "OK");
    settle(harness);
    assert_eq!(editor(harness).notice(), None);
    go(harness, "B2");
    press(harness, Modifiers::ALT, Key::ArrowDown);
    settle(harness);
    screenshot(harness, "calc-k12.png");
    click_label(harness, "nein");
    settle(harness);
    expect(harness, "B2", "nein");
}

#[test]
fn more_charts() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k13", "\tx\na\t1\nb\t2\nc\t3\n");
    let harness = &mut harness;
    for id in ["chart-doughnut", "chart-radar"] {
        go(harness, "A1");
        run(harness, id);
        assert_eq!(editor(harness).notice(), None, "{id}");
    }
    screenshot(harness, "calc-k13.png");
    assert_eq!(saved(harness, &files).matches("<draw:object ").count(), 2);
}

#[test]
fn pivot_table() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k14", "Ort\tZahl\nx\t1\ny\t2\nx\t4\n");
    let harness = &mut harness;
    go(harness, "A2");
    run(harness, "pivot");
    run_until(harness, "dialog", |e| e.has_dialog());
    settle(harness);
    text(harness, "Ort");
    harness.get_by_label("Werte (Überschrift):").focus();
    harness.step();
    text(harness, "Zahl");
    click_label(harness, "OK");
    run_until(harness, "sheet", |e| {
        e.sheet_names() == ["Tabelle1", "Pivot1"] || e.notice().is_some()
    });
    settle(harness);
    assert_eq!(editor(harness).notice(), None);
    screenshot(harness, "calc-k14.png");
    // A click on the arrow must not open the list of LibreOffice.
    let at = editor(harness).cell_rect(0, 2).right_bottom() - vec2(6.0, 6.0);
    click(harness, at);
    run_until(harness, "click", |e| e.address() == "A3");
    expect(harness, "B4", "5");
    let xml = saved(harness, &files);
    assert!(xml.contains("table:data-pilot-table "), "{xml}");
}

#[test]
fn cell_styles() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k15", "a\nb\n");
    let harness = &mut harness;
    for (cell, id) in [("A1", "style-good"), ("A2", "style-heading")] {
        go(harness, cell);
        run(harness, id);
        assert_eq!(editor(harness).notice(), None, "{id}");
    }
    assert!(saved(harness, &files).contains("table:style-name=\"Good\""));
}

#[test]
fn fitting_to_pages() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k16", "a\n");
    let harness = &mut harness;
    run(harness, "fit-page");
    saved(harness, &files);
    let styles = xml(&files.join("saved.ods"), "styles.xml");
    assert!(styles.contains("style:scale-to-X=\"1\""), "{styles}");
    run(harness, "fit-none");
    saved(harness, &files);
    let styles = xml(&files.join("saved.ods"), "styles.xml");
    assert!(!styles.contains("style:scale-to-X=\"1\""), "{styles}");
}

#[test]
fn functions_of_neighbours() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k17", "1\n3\n");
    let harness = &mut harness;
    go(harness, "A3");
    run(harness, "auto-average");
    expect(harness, "A3", "=MITTELWERT(A1:A2)");
}

#[test]
fn links() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k18", "");
    let harness = &mut harness;
    go(harness, "A1");
    fill_in(harness, "link", "Seite");
    assert_eq!(editor(harness).notice(), None);
    let xml = saved(harness, &files);
    assert!(
        xml.contains("xlink:href=\"https://") && xml.contains(">Seite<"),
        "{xml}"
    );
}

#[test]
fn recent_files() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k19", "a\n");
    let harness = &mut harness;
    saved(harness, &files);
    editor(harness).new_document();
    ready(harness);
    settle(harness);
    click_label(harness, "Datei");
    harness.get_by_label_contains("Zuletzt verwendet").click();
    harness.step();
    harness.step();
    click_label(harness, "saved.ods");
    run_until(harness, "opening", |e| {
        e.is_complete() && e.path().is_some_and(|p| p.ends_with("saved.ods"))
    });
    expect(harness, "A1", "a");
}

#[test]
fn dark_mode() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k20", "a\n");
    let harness = &mut harness;
    run(harness, "dark-mode");
    assert!(harness.ctx.global_style().visuals.dark_mode);
    screenshot(harness, "calc-k20.png");
}

#[test]
fn inserting_a_function() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k21", "1\n2\n");
    let harness = &mut harness;
    go(harness, "B1");
    run(harness, "functions");
    run_until(harness, "dialog", |e| e.has_dialog());
    settle(harness);
    text(harness, "SUMME");
    screenshot(harness, "calc-k21.png");
    click_label(harness, "OK");
    text(harness, "A1:A2)");
    press(harness, Modifiers::NONE, Key::Enter);
    settle(harness);
    expect(harness, "B1", "=SUMME(A1:A2)");
}

#[test]
fn justifying_and_clearing_direct_formatting() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("ap7-format", "a long text\n");
    let harness = &mut harness;
    go(harness, "A1");
    run(harness, "align-justify");
    let xml = saved(harness, &files);
    assert!(xml.contains("fo:text-align=\"justify\""), "{xml}");
    go(harness, "A1");
    run(harness, "clear-direct");
    let xml = saved(harness, &files);
    assert!(!xml.contains("fo:text-align=\"justify\""), "{xml}");
}

#[test]
fn outlines_and_their_details() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("ap7-outline", "1\n2\n=SUMME(A1:A2)\n");
    let harness = &mut harness;
    go(harness, "A1");
    run(harness, "outline-auto");
    let xml = saved(harness, &files);
    assert!(xml.contains("<table:table-row-group"), "{xml}");
    go(harness, "A1");
    run(harness, "detail-hide");
    let xml = saved(harness, &files);
    assert!(xml.contains("table:display=\"false\""), "{xml}");
    go(harness, "A1:A3");
    run(harness, "detail-show");
    let xml = saved(harness, &files);
    assert!(!xml.contains("table:display=\"false\""), "{xml}");
    run(harness, "outline-clear");
    let xml = saved(harness, &files);
    assert!(!xml.contains("<table:table-row-group"), "{xml}");
}

#[test]
fn date_and_time_of_now() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("ap7-now", "");
    let harness = &mut harness;
    go(harness, "A1");
    press(harness, Modifiers::COMMAND, Key::Period);
    settle(harness);
    go(harness, "A2");
    press(harness, Modifiers::COMMAND, Key::Colon);
    settle(harness);
    let xml = saved(harness, &files);
    assert!(xml.contains("office:value-type=\"date\""), "{xml}");
    assert!(xml.contains("office:value-type=\"time\""), "{xml}");
}

#[test]
fn selecting_rows_and_columns() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("ap7-select", "a\tb\n");
    let harness = &mut harness;
    saved(harness, &files);
    go(harness, "B2");
    // A keyboard reports the key and the character in the same frame.
    let key = egui::Event::Key {
        key: Key::Space,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::SHIFT,
    };
    let character = egui::Event::Text(" ".to_owned());
    harness.input_mut().events.extend([key, character]);
    harness.step();
    run_until(harness, "row", |e| e.address().starts_with("A2:"));
    go(harness, "D5");
    press(harness, Modifiers::COMMAND, Key::Space);
    run_until(harness, "column", |e| e.address().starts_with("D1:"));
    assert!(!editor(harness).is_modified(), "selecting changes nothing");
}

#[test]
fn values_get_colours_without_a_change() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("ap7-values", "1\n=A1\n");
    let harness = &mut harness;
    saved(harness, &files);
    run(harness, "values-highlight");
    state_is(harness, "ViewValueHighlighting", "true");
    screenshot(harness, "calc-ap7-values.png");
    assert!(!editor(harness).is_modified());
}

#[test]
fn calculating_by_itself_can_be_turned_off() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("ap7-calculate", "1\n=A1\n");
    let harness = &mut harness;
    run(harness, "calculate-auto");
    state_is(harness, "AutomaticCalculation", "false");
    put(harness, "A1", "5");
    go(harness, "A2");
    screenshot(harness, "calc-ap7-calculate.png");
    run(harness, "calculate-auto");
    state_is(harness, "AutomaticCalculation", "true");
}

#[test]
fn clearing_a_filter() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("ap7-filter", "Name\nb\na\nb\n");
    let harness = &mut harness;
    go(harness, "A1");
    run(harness, "filter");
    // The button at the lower right corner of the header.
    let at = editor(harness).cell_rect(0, 0).right_bottom() - vec2(6.0, 6.0);
    click(harness, at);
    settle(harness);
    click_label(harness, "b");
    click_label(harness, "OK");
    settle(harness);
    let xml = saved(harness, &files);
    assert!(xml.contains("table:visibility=\"filter\""), "{xml}");
    go(harness, "A1");
    run(harness, "filter-remove");
    let xml = saved(harness, &files);
    assert!(!xml.contains("table:visibility=\"filter\""), "{xml}");
}

#[test]
fn tracing_an_error() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("ap7-error", "0\n=1/A1\n=A2\n");
    let harness = &mut harness;
    go(harness, "A3");
    run(harness, "check-errors");
    assert_eq!(editor(harness).notice(), None);
    screenshot(harness, "calc-ap7-error.png");
    let xml = saved(harness, &files);
    assert!(xml.contains("<table:detective>"), "{xml}");
}

#[test]
fn stacked_charts() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("ap7-stacked", "\tx\ty\na\t1\t2\nb\t2\t3\n");
    let harness = &mut harness;
    go(harness, "A1");
    run(harness, "chart-column-stacked");
    assert_eq!(editor(harness).notice(), None);
    saved(harness, &files);
    let chart = xml(&files.join("saved.ods"), "Diagramm 1/content.xml");
    assert!(chart.contains("chart:stacked=\"true\""), "{chart}");
}

#[test]
fn colours_of_tabs() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("ap7-tab", "a\n");
    let harness = &mut harness;
    let name = editor(harness).sheet_names()[0].to_owned();
    harness.get_by_label(&name).click_secondary();
    for _ in 0..3 {
        harness.step();
    }
    harness.get_by_label_contains("Registerfarbe").click();
    harness.step();
    harness.step();
    click_label(harness, "#c00000");
    run_until(harness, "colour", |e| e.tab_color(&name) == Some(0xc00000));
    screenshot(harness, "calc-ap7-tab.png");
    let xml = saved(harness, &files);
    assert!(xml.contains("tab-color=\"#c00000\""), "{xml}");
    // Undo does not cover the colour of a tab; taking it away does.
    harness.get_by_label(&name).click_secondary();
    for _ in 0..3 {
        harness.step();
    }
    harness.get_by_label_contains("Registerfarbe").click();
    harness.step();
    harness.step();
    click_label(harness, "Keine Farbe");
    run_until(harness, "none", |e| e.tab_color(&name).is_none());
    assert!(!saved(harness, &files).contains("tab-color=\"#c00000\""));
}

#[test]
fn printing_through_a_pdf() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("ap7-print", "a\n");
    let harness = &mut harness;
    let opened = std::rc::Rc::new(std::cell::RefCell::new(None));
    let seen = opened.clone();
    editor(harness).on_open_file(move |path| *seen.borrow_mut() = Some(path.to_owned()));
    press(harness, Modifiers::COMMAND, Key::P);
    run_until(harness, "printing", |_| opened.borrow().is_some());
    let path = opened.borrow().clone().unwrap();
    assert!(std::fs::read(&path).unwrap().starts_with(b"%PDF"));
    let _ = std::fs::remove_file(path);
}
