// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Real egui pointer integration tests for the Impress context menus (M2.5/M3.7).

mod common;

use std::thread;
use std::time::{Duration, Instant};

use common::*;
use editor::ImpressModule;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, Role};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use protocol::{Area, Object};

/// Every window in these tests is one of Impress.
type Gui<'a> = common::Gui<'a, ImpressModule>;

const TWIPS_PER_POINT: f32 = 15.0;
const CUT: &str = "Ausschneiden";
const COPY: &str = "Kopieren";
const PASTE: &str = "Einfügen";
const LINK: &str = "Link …";
const COMMENT: &str = "Neuer Kommentar";

fn pointer_button(harness: &mut Gui<'_>, at: Pos2, button: PointerButton, pressed: bool) {
    event(
        harness,
        Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        },
    );
}

fn click_at(harness: &mut Gui<'_>, at: Pos2) {
    event(harness, Event::PointerMoved(at));
    pointer_button(harness, at, PointerButton::Primary, true);
    pointer_button(harness, at, PointerButton::Primary, false);
}

/// Opens a menu through egui's actual secondary-button path. In particular,
/// this does not call Editor::run or synthesize a menu command directly.
fn right_click(harness: &mut Gui<'_>, at: Pos2) {
    event(harness, Event::PointerMoved(at));
    pointer_button(harness, at, PointerButton::Secondary, true);
    pointer_button(harness, at, PointerButton::Secondary, false);
    harness.step();
}

fn drag(harness: &mut Gui<'_>, from: Pos2, to: Pos2) {
    event(harness, Event::PointerMoved(from));
    pointer_button(harness, from, PointerButton::Primary, true);
    event(harness, Event::PointerMoved(from + egui::vec2(8.0, 0.0)));
    event(harness, Event::PointerMoved(to));
    pointer_button(harness, to, PointerButton::Primary, false);
}

/// Only descendants of a visible egui Role::Menu are considered. Same-named
/// ribbon buttons therefore cannot make a missing context-menu entry pass.
fn entry_name(label: &str) -> &str {
    // AccessKit includes egui's shortcut_text in the accessible label.
    label.find(" Strg").map_or(label, |at| &label[..at])
}

fn menu_item(harness: &Gui<'_>, label: &str) -> Option<(Rect, bool)> {
    let mut found = None;
    for menu in harness.query_all_by(|node| node.role() == Role::Menu && !node.is_hidden()) {
        if let Some(node) = menu
            .query_all_by(|node| {
                node.role() == Role::Button
                    && !node.is_hidden()
                    && node.label().is_some_and(|text| entry_name(&text) == label)
            })
            .last()
        {
            found = Some((node.rect(), node.accesskit_node().is_disabled()));
        }
    }
    found
}

fn menu_labels(harness: &Gui<'_>) -> Vec<String> {
    let mut labels = Vec::new();
    for menu in harness.query_all_by(|node| node.role() == Role::Menu && !node.is_hidden()) {
        for node in menu.query_all_by(|node| {
            node.role() == Role::Button && node.label().is_some() && !node.is_hidden()
        }) {
            let label = node.accesskit_node().label().expect("filtered label");
            labels.push(entry_name(&label).to_owned());
        }
    }
    labels
}

fn wait_menu_item(harness: &mut Gui<'_>, label: &str) -> Rect {
    let start = Instant::now();
    loop {
        harness.step();
        if let Some((rect, _)) = menu_item(harness, label) {
            return rect;
        }
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "no menu entry {label:?}; visible menu labels: {:?}",
            menu_labels(harness)
        );
        thread::sleep(Duration::from_millis(10));
    }
}

fn click_menu(harness: &mut Gui<'_>, label: &str) {
    let at = wait_menu_item(harness, label).center();
    click_at(harness, at);
    harness.step();
    harness.step();
    eprintln!("clicked context-menu entry {label:?} at {at:?}");
}

fn click_label(harness: &mut Gui<'_>, label: &str) {
    let start = Instant::now();
    let at = loop {
        harness.step();
        let node = harness
            .query_all_by_label(label)
            .rfind(|node| !node.accesskit_node().is_hidden());
        if let Some(node) = node {
            break node.rect().center();
        }
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "no visible control labelled {label:?}"
        );
        thread::sleep(Duration::from_millis(10));
    };
    click_at(harness, at);
    harness.step();
    harness.step();
}

fn assert_menu(harness: &Gui<'_>, context: &str, required: &[&str], forbidden: &[&str]) {
    let labels = menu_labels(harness);
    eprintln!("{context} context-menu labels: {labels:?}");
    for label in required {
        assert!(
            labels.iter().any(|offered| offered == label),
            "{context} menu lacks {label:?}; actual labels: {labels:?}"
        );
    }
    for label in forbidden {
        assert!(
            !labels.iter().any(|offered| offered == label),
            "{context} menu unexpectedly offers {label:?}; actual labels: {labels:?}"
        );
    }
}

fn presentation(harness: &mut Gui<'_>) {
    editor(harness).new_presentation();
    ready_slides(harness, 1);
    settle(harness);
}

fn blank_presentation(harness: &mut Gui<'_>) {
    presentation(harness);
    // Fixture setup only. All menus below are opened with right_click.
    editor(harness).run("layout-blank");
    settle(harness);
    run_until(harness, "blank DrawPage context", |editor| {
        editor.context() == "DrawPage"
    });
    let editor = editor(harness);
    eprintln!(
        "blank fixture: context {:?}, object {:?}, cursor {:?}, layout {}",
        editor.context(),
        editor.object(),
        editor.cursor(),
        editor.slide_info().layout
    );
    assert_eq!(editor.context(), "DrawPage");
    assert!(editor.object().is_none());
    assert!(editor.cursor().is_none());
}

fn thumbnail_menu(harness: &mut Gui<'_>, number: usize) {
    let label = format!("Folie {number}");
    let at = harness.get_by_label(&label).rect().center();
    right_click(harness, at);
    run_until(harness, "secondary-click thumbnail selection", |editor| {
        editor.current_slide() == number as u32 - 1 && editor.slides()[number - 1].selected
    });
    settle(harness);
}

fn current_thumbnail_menu(harness: &mut Gui<'_>) {
    let number = editor(harness).current_slide() as usize + 1;
    thumbnail_menu(harness, number);
}

/// The accesskit document rectangle includes the current scroll position.
/// Pages are centred horizontally and have a twelve-point top margin.
fn document_rect(harness: &mut Gui<'_>, area: Area) -> Rect {
    let view = harness.get_by_label("Dokument").rect();
    let zoom = editor(harness).zoom();
    let width = editor(harness).document_size().expect("open document").0;
    let scale = zoom / TWIPS_PER_POINT;
    let origin = egui::pos2(
        view.center().x - width as f32 * scale / 2.0,
        view.top() + 12.0,
    );
    Rect::from_min_size(
        origin + egui::vec2(area.x as f32, area.y as f32) * scale,
        egui::vec2(area.width as f32, area.height as f32) * scale,
    )
}

fn document_point(harness: &mut Gui<'_>, x: i32, y: i32) -> Pos2 {
    document_rect(
        harness,
        Area {
            x,
            y,
            width: 0,
            height: 0,
        },
    )
    .left_top()
}

fn document_menu(harness: &mut Gui<'_>, at: Pos2) {
    right_click(harness, at);
    // Let LibreOffice answer Edit::ContextMenu and egui rebuild the popup
    // from the new DrawPage/Draw/DrawText/Graphic/Table formatting state.
    settle(harness);
}

fn selected_object(harness: &mut Gui<'_>, kind: i32, what: &str) -> Object {
    run_until(harness, what, |editor| {
        editor.object().is_some_and(|object| object.kind == kind)
    });
    editor(harness).object().expect("selected object")
}

fn saved_placeholder_counts(xml: &str) -> Vec<usize> {
    xml.match_indices("<draw:page ")
        .map(|(start, _)| {
            let page = &xml[start..];
            let end = page.find("</draw:page>").expect("end of saved slide");
            page[..end]
                .split("<presentation:notes")
                .next()
                .expect("slide body")
                .matches("presentation:placeholder=\"true\"")
                .count()
        })
        .collect()
}

fn insert_rectangle(harness: &mut Gui<'_>) -> Object {
    // The catalog arms insertion; a document click completes it with the
    // default centred rectangle. This is fixture setup, not menu activation.
    editor(harness).run("shape-rectangle");
    let at = harness.get_by_label("Dokument").rect().center();
    click_at(harness, at);
    let object = selected_object(harness, 33, "inserted rectangle");
    run_until(harness, "Draw shape context", |editor| {
        editor.context() == "Draw"
    });
    settle(harness);
    object
}

fn insert_text(harness: &mut Gui<'_>) -> Object {
    editor(harness).run("text-box");
    let start = document_point(harness, 3_000, 2_500);
    let end = document_point(harness, 10_000, 5_000);
    drag(harness, start, end);
    run_until(harness, "DrawText cursor", |editor| {
        editor.cursor().is_some()
            && editor.context() == "DrawText"
            && editor.object().is_some_and(|object| object.kind == 16)
    });
    text(harness, "Kontextmenü");
    settle(harness);
    editor(harness).object().expect("text object")
}

fn insert_table(harness: &mut Gui<'_>) -> Area {
    editor(harness).run("table-dialog");
    run_until(harness, "table dialog", |editor| editor.has_dialog());
    harness.step();
    harness.step();
    for (label, value) in [("Spaltenanzahl:", "3"), ("Zeilenanzahl:", "3")] {
        harness.get_by_label(label).focus();
        harness.step();
        press(harness, Modifiers::COMMAND, Key::A);
        text(harness, value);
        harness.step();
    }
    click_label(harness, "OK");
    let table = selected_object(harness, 35, "inserted table").area;
    let cell = document_point(
        harness,
        table.x + table.width / 6,
        table.y + table.height / 6,
    );
    click_at(harness, cell);
    run_until(harness, "Table cell cursor", |editor| {
        editor.cursor().is_some() && editor.context() == "Table"
    });
    settle(harness);
    table
}

#[test]
fn thumbnail_menu_triggers_every_offered_safe_entry() {
    if !installed() {
        return;
    }
    let files = temporary("impress-context-thumbnail");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness);

    thumbnail_menu(&mut harness, 1);
    screenshot(&mut harness, "impress-context-thumbnail.png");
    assert_menu(
        &harness,
        "thumbnail",
        &[
            "Neue Folie",
            "Folie duplizieren",
            "Folie löschen",
            "Layout",
            "Folie zurücksetzen",
            "Lineal",
            "Folie ausblenden",
            "Folienhintergrund",
            COMMENT,
        ],
        // Slide clipboard operations were probed not to work and must not be
        // offered as if they were safe thumbnail actions.
        &[CUT, COPY, PASTE],
    );

    click_menu(&mut harness, "Neue Folie");
    run_until(&mut harness, "menu-created slide", |editor| {
        editor.slides().len() == 2
    });
    settle(&mut harness);

    current_thumbnail_menu(&mut harness);
    click_menu(&mut harness, "Folie duplizieren");
    run_until(&mut harness, "menu-duplicated slide", |editor| {
        editor.slides().len() == 3
    });
    settle(&mut harness);

    current_thumbnail_menu(&mut harness);
    click_menu(&mut harness, "Folie löschen");
    run_until(&mut harness, "menu-deleted slide", |editor| {
        editor.slides().len() == 2
    });
    settle(&mut harness);

    let mut product_failures = Vec::new();
    current_thumbnail_menu(&mut harness);
    click_menu(&mut harness, "Layout");
    assert_menu(&harness, "thumbnail Layout submenu", &["Leer"], &[]);
    click_menu(&mut harness, "Leer");
    settle(&mut harness);
    let layout_part = editor(&mut harness).current_slide() as usize;
    let layout_path = files.join("layout.odp");
    save(&mut harness, &layout_path);
    let layout_counts = saved_placeholder_counts(&xml(&layout_path, "content.xml"));
    let layout_applied = layout_counts.get(layout_part) == Some(&0);
    eprintln!("layout menu saved placeholder counts: {layout_counts:?}");
    if !layout_applied {
        product_failures.push(format!(
            "Layout/Blank did not clear placeholders on slide {}: {layout_counts:?}",
            layout_part + 1
        ));
    }

    current_thumbnail_menu(&mut harness);
    click_menu(&mut harness, "Folie zurücksetzen");
    settle(&mut harness);
    let reset_path = files.join("reset.odp");
    save(&mut harness, &reset_path);
    let reset_counts = saved_placeholder_counts(&xml(&reset_path, "content.xml"));
    let reset_preserved_blank = reset_counts.get(layout_part) == Some(&0);
    eprintln!("reset menu saved placeholder counts: {reset_counts:?}");
    if !reset_preserved_blank {
        product_failures.push(format!(
            "Reset did not reapply the current blank layout on slide {}: {reset_counts:?}",
            layout_part + 1
        ));
    }
    assert_eq!(editor(&mut harness).notice(), None);

    let document_top = harness.get_by_label("Dokument").rect().top();
    current_thumbnail_menu(&mut harness);
    click_menu(&mut harness, "Lineal");
    settle(&mut harness);
    let ruler_document_top = harness.get_by_label("Dokument").rect().top();
    assert!(
        (ruler_document_top - document_top).abs() >= 10.0,
        "ruler did not change document top: {document_top} -> {ruler_document_top}"
    );

    let part = editor(&mut harness).current_slide() as usize;
    current_thumbnail_menu(&mut harness);
    click_menu(&mut harness, "Folie ausblenden");
    run_until(&mut harness, "menu-hid slide", |editor| {
        !editor.slides()[part].visible
    });
    settle(&mut harness);

    // The same offered toggle must also perform the show direction.
    current_thumbnail_menu(&mut harness);
    click_menu(&mut harness, "Folie ausblenden");
    run_until(&mut harness, "menu-showed slide", |editor| {
        editor.slides()[part].visible
    });
    settle(&mut harness);

    current_thumbnail_menu(&mut harness);
    click_menu(&mut harness, "Folienhintergrund");
    assert_menu(&harness, "thumbnail background submenu", &["#c00000"], &[]);
    click_menu(&mut harness, "#c00000");
    run_until(&mut harness, "menu-selected slide background", |editor| {
        editor.slide_info().background == 0x00c0_0000
    });
    settle(&mut harness);

    current_thumbnail_menu(&mut harness);
    click_menu(&mut harness, COMMENT);
    click_label(&mut harness, "Kommentartext");
    text(&mut harness, "Kommentar aus dem Miniaturmenü");
    click_label(&mut harness, "Senden");
    run_until(&mut harness, "menu-created slide comment", |editor| {
        editor
            .comments()
            .iter()
            .any(|comment| comment.text() == "Kommentar aus dem Miniaturmenü")
    });

    editor(&mut harness).run("slide-background-all");
    let count = editor(&mut harness).slides().len();
    let path = files.join("background-all.odp");
    save(&mut harness, &path);
    editor(&mut harness).open(path);
    ready_slides(&mut harness, count);
    editor(&mut harness).refresh_show_info();
    run_until(
        &mut harness,
        "background applied to every reopened slide",
        |editor| {
            let infos = editor.show_info();
            infos.len() == count && infos.iter().all(|info| info.background == 0x00c0_0000)
        },
    );
    assert_eq!(editor(&mut harness).error(), None);
    assert!(
        product_failures.is_empty(),
        "thumbnail menu product failures: {product_failures:?}"
    );
}

#[test]
fn empty_draw_page_menu_contains_the_planned_slide_entries() {
    if !installed() {
        return;
    }
    let files = temporary("impress-context-page");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    blank_presentation(&mut harness);
    let (width, height) = editor(&mut harness).document_size().expect("slide size");
    let at = document_point(&mut harness, width / 2, height / 2);
    document_menu(&mut harness, at);
    assert_menu(
        &harness,
        "DrawPage",
        &[PASTE, "Layout", "Lineal", "Folienhintergrund", COMMENT],
        &[CUT, COPY],
    );
}

#[test]
fn draw_shape_menu_contains_the_planned_object_entries() {
    if !installed() {
        return;
    }
    let files = temporary("impress-context-shape");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    blank_presentation(&mut harness);
    let object = insert_rectangle(&mut harness);
    let at = document_rect(&mut harness, object.area).center();
    document_menu(&mut harness, at);
    screenshot(&mut harness, "impress-context-shape.png");
    assert_menu(
        &harness,
        "Draw",
        &[
            CUT,
            COPY,
            PASTE,
            "Text bearbeiten",
            "Gruppieren",
            "Gruppierung aufheben",
            "In den Vordergrund",
            "In den Hintergrund",
            LINK,
            "Größe und Position …",
            COMMENT,
        ],
        &[],
    );
}

#[test]
fn draw_text_menu_contains_the_available_planned_text_entries() {
    if !installed() {
        return;
    }
    let files = temporary("impress-context-text");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    blank_presentation(&mut harness);
    let object = insert_text(&mut harness);
    let at = document_rect(&mut harness, object.area).center();
    document_menu(&mut harness, at);
    screenshot(&mut harness, "impress-context-text.png");
    // Font and paragraph dialogs are deliberately optional here: M3.7 says
    // to omit them until libregui:query exists for slides (task 4.3).
    assert_menu(
        &harness,
        "DrawText",
        &[CUT, COPY, PASTE, "Aufzählungszeichen", "Nummerierung", LINK],
        &[],
    );
}

#[test]
fn misspelling_offers_and_applies_a_real_suggestion() {
    if !installed() {
        return;
    }
    let files = temporary("impress-context-spelling");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    blank_presentation(&mut harness);
    editor(&mut harness).run("text-box");
    let start = document_point(&mut harness, 3_000, 2_500);
    let end = document_point(&mut harness, 10_000, 5_000);
    drag(&mut harness, start, end);
    run_until(&mut harness, "spelling text cursor", |editor| {
        editor.cursor().is_some() && editor.context() == "DrawText"
    });
    text(&mut harness, "Fehlerhafft");
    press(
        &mut harness,
        Modifiers::COMMAND | Modifiers::SHIFT,
        Key::ArrowLeft,
    );
    settle(&mut harness);
    let selected = editor(&mut harness)
        .selection()
        .first()
        .copied()
        .or_else(|| editor(&mut harness).cursor())
        .expect("selected misspelling");
    let at = document_rect(&mut harness, selected).center();
    eprintln!("spelling click {at:?}, selected {selected:?}");

    // Dictionaries can need a little longer under load. As in the Writer
    // test, close and ask again rather than accepting a missing suggestion.
    let mut found = false;
    for attempt in 0..5 {
        right_click(&mut harness, at);
        settle(&mut harness);
        if menu_item(&harness, "Fehlerhaft").is_some() {
            found = true;
            break;
        }
        assert!(
            attempt < 4,
            "no suggestion; labels: {:?}",
            menu_labels(&harness)
        );
        press(&mut harness, Modifiers::NONE, Key::Escape);
        settle(&mut harness);
    }
    assert!(found);
    screenshot(&mut harness, "impress-context-spelling.png");
    click_menu(&mut harness, "Fehlerhaft");

    let path = files.join("spelling.odp");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    assert!(saved.contains("Fehlerhaft"), "{saved}");
    assert!(!saved.contains("Fehlerhafft"), "{saved}");
}

#[test]
fn graphic_menu_contains_the_planned_picture_entries_when_insertion_is_supported() {
    if !installed() {
        return;
    }
    let files = temporary("impress-context-graphic");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    blank_presentation(&mut harness);
    let png = files.join("context-picture.png");
    let image = image::RgbImage::from_fn(160, 100, |x, y| image::Rgb([x as u8, 80, 255 - y as u8]));
    image.save(&png).unwrap();
    editor(&mut harness).insert_image(png);
    let object = selected_object(&mut harness, 22, "inserted Graphic");
    run_until(&mut harness, "Graphic context", |editor| {
        editor.context() == "Graphic"
    });
    settle(&mut harness);
    let at = document_rect(&mut harness, object.area).center();
    document_menu(&mut harness, at);
    screenshot(&mut harness, "impress-context-picture.png");
    assert_menu(
        &harness,
        "Graphic",
        &[
            CUT,
            COPY,
            PASTE,
            "Gruppieren",
            "Gruppierung aufheben",
            "In den Vordergrund",
            "In den Hintergrund",
            LINK,
            "Größe und Position …",
            COMMENT,
        ],
        &["Text bearbeiten"],
    );
}

#[test]
fn table_menu_contains_the_writer_table_entries_with_an_enabled_cell_cursor() {
    if !installed() {
        return;
    }
    let files = temporary("impress-context-table");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    blank_presentation(&mut harness);
    let table = insert_table(&mut harness);
    let at = document_point(
        &mut harness,
        table.x + table.width / 6,
        table.y + table.height / 6,
    );
    document_menu(&mut harness, at);
    screenshot(&mut harness, "impress-context-table.png");
    assert_menu(
        &harness,
        "Table",
        &[
            CUT,
            COPY,
            PASTE,
            "Zeile darüber einfügen",
            "Zeile darunter einfügen",
            "Spalte links einfügen",
            "Spalte rechts einfügen",
            "Zeilen löschen",
            "Spalten löschen",
            "Tabelle löschen",
            LINK,
            COMMENT,
        ],
        &[],
    );
    for label in ["Zeilen löschen", "Spalten löschen"] {
        let (_, disabled) = menu_item(&harness, label).expect("table menu entry");
        assert!(
            !disabled,
            "{label} must be enabled with a real table-cell cursor"
        );
    }
}

#[test]
fn shift_f10_opens_the_focused_document_and_thumbnail_menus() {
    if !installed() {
        return;
    }
    let files = temporary("impress-context-keyboard");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    blank_presentation(&mut harness);
    insert_rectangle(&mut harness);

    // No pointer event is sent for either menu opening below.
    press(&mut harness, Modifiers::SHIFT, Key::F10);
    settle(&mut harness);
    assert_menu(
        &harness,
        "keyboard Draw",
        &[CUT, COPY, PASTE, "Text bearbeiten", "Gruppieren"],
        &[],
    );
    screenshot(&mut harness, "impress-context-keyboard-document.png");
    press(&mut harness, Modifiers::NONE, Key::Escape);
    harness.step();

    harness.get_by_label("Folie 1").click();
    harness.step();
    settle(&mut harness);
    press(&mut harness, Modifiers::SHIFT, Key::F10);
    settle(&mut harness);
    assert_menu(
        &harness,
        "keyboard thumbnail",
        &["Neue Folie", "Folie duplizieren", "Folie löschen", "Layout"],
        &[CUT, COPY, PASTE],
    );
    screenshot(&mut harness, "impress-context-keyboard-thumbnail.png");
    click_menu(&mut harness, "Neue Folie");
    run_until(&mut harness, "keyboard menu created slide", |editor| {
        editor.slides().len() == 2
    });
}
