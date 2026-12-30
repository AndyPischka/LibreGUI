// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Real Outline and Selection pane integration with LibreOffice.

mod common;

use common::*;
use editor::Editor;
use editor::ImpressModule;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect};
use egui_kittest::kittest::Queryable as _;
use protocol::Area;

/// Every window in these tests is one of Impress.
type Gui<'a> = common::Gui<'a, ImpressModule>;

const TWIPS_PER_POINT: f32 = 15.0;

fn write_title(harness: &mut Gui<'_>, title: &str) {
    settle(harness);
    let at = harness.get_by_label("Dokument").rect().left_top() + egui::vec2(4.0, 4.0);
    harness.drag_at(at);
    harness.step();
    harness.drop_at(at);
    harness.step();
    press(harness, Modifiers::NONE, Key::Tab);
    settle(harness);
    press(harness, Modifiers::NONE, Key::Enter);
    run_until(harness, "title text cursor", |editor| {
        editor.cursor().is_some()
    });
    text(harness, title);
    settle(harness);
}

fn outline_presentation(harness: &mut Gui<'_>, second_slide: bool) {
    editor(harness).new_presentation();
    ready_slides(harness, 1);
    editor(harness).run("layout-content");
    settle(harness);
    write_title(harness, "Title");
    press(harness, Modifiers::NONE, Key::Escape);
    press(harness, Modifiers::NONE, Key::Tab);
    press(harness, Modifiers::NONE, Key::Enter);
    run_until(harness, "outline text cursor", |editor| {
        editor.cursor().is_some()
    });
    text(harness, "First");
    press(harness, Modifiers::NONE, Key::Enter);
    text(harness, "Second");
    editor(harness).run("level-down");
    press(harness, Modifiers::NONE, Key::Escape);
    press(harness, Modifiers::NONE, Key::Escape);
    settle(harness);
    if second_slide {
        editor(harness).run("slide-new");
        ready_slides(harness, 2);
        write_title(harness, "Second slide");
        press(harness, Modifiers::NONE, Key::Escape);
        press(harness, Modifiers::NONE, Key::Escape);
        settle(harness);
    }
}

fn pointer_button(harness: &mut Gui<'_>, at: Pos2, pressed: bool) {
    event(
        harness,
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        },
    );
}

fn drag(harness: &mut Gui<'_>, from: Pos2, to: Pos2) {
    event(harness, Event::PointerMoved(from));
    pointer_button(harness, from, true);
    event(harness, Event::PointerMoved(from + egui::vec2(8.0, 0.0)));
    event(harness, Event::PointerMoved(to));
    pointer_button(harness, to, false);
}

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

fn insert_rectangle(harness: &mut Gui<'_>) {
    editor(harness).run("shape-rectangle");
    let start = document_point(harness, 2_000, 2_000);
    let end = document_point(harness, 6_000, 4_500);
    drag(harness, start, end);
    run_until(harness, "inserted rectangle", |editor| {
        editor.object().is_some_and(|object| object.kind == 33)
    });
    settle(harness);
}

fn object_id(editor: &Editor<ImpressModule>, suffix: &str) -> String {
    editor
        .object_rows()
        .iter()
        .find(|row| row.name.ends_with(suffix))
        .unwrap_or_else(|| panic!("missing {suffix}: {:?}", editor.object_rows()))
        .id
        .clone()
}

fn click_row_button(harness: &mut Gui<'_>, row_label: &str, button_label: &str) {
    let row_y = harness.get_by_label(row_label).rect().center().y;
    harness
        .get_all_by_label(button_label)
        .min_by(|a, b| {
            let a = (a.rect().center().y - row_y).abs();
            let b = (b.rect().center().y - row_y).abs();
            a.total_cmp(&b)
        })
        .expect("visibility button")
        .click();
    harness.step();
}

#[test]
fn outline_shortcut_navigates_and_f6_traverses_both_new_panes() {
    if !installed() {
        return;
    }
    let files = temporary("impress-outline-pane");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    outline_presentation(&mut harness, true);

    press(
        &mut harness,
        Modifiers::COMMAND | Modifiers::SHIFT,
        Key::Tab,
    );
    run_until(&mut harness, "outline rows", |editor| {
        editor.outline_pane_open() && editor.outline_rows().len() == 4
    });
    {
        let editor = editor(&mut harness);
        let rows = editor.outline_rows();
        assert_eq!(rows[0].text, "Title");
        assert_eq!(rows[0].class, "TITLE");
        assert_eq!(rows[1].text, "First");
        assert_eq!(rows[1].level, 0);
        assert_eq!(rows[2].text, "Second");
        assert_eq!(rows[2].level, 1);
        assert_eq!(rows[1].class, "OUTLINE");
        assert_eq!(rows[3].part, 1);
        assert_eq!(rows[3].text, "Second slide");
    }
    assert!(harness.query_by_label("Folie 1").is_none());
    screenshot(&mut harness, "impress-outline.png");

    press(&mut harness, Modifiers::ALT, Key::F10);
    run_until(&mut harness, "selection beside outline", |editor| {
        editor.selection_pane_open() && !editor.object_rows().is_empty()
    });
    harness.get_by_label("Dokument").focus();
    harness.step();
    for expected in ["outline", "ribbon", "selection", "document"] {
        press(&mut harness, Modifiers::NONE, Key::F6);
        assert_eq!(editor(&mut harness).focused_pane(), Some(expected));
    }
    for expected in ["selection", "ribbon", "outline", "document"] {
        press(&mut harness, Modifiers::SHIFT, Key::F6);
        assert_eq!(editor(&mut harness).focused_pane(), Some(expected));
    }

    harness.get_by_label("2. Second slide").click();
    harness.step();
    run_until(
        &mut harness,
        "outline navigates to second slide",
        |editor| {
            editor.current_slide() == 1
                && editor.object_rows().len() == 2
                && editor
                    .object_rows()
                    .iter()
                    .any(|row| row.name.ends_with("TitleTextShape"))
        },
    );
    harness.get_by_label("1. Title").click();
    harness.step();
    run_until(&mut harness, "outline navigates back", |editor| {
        editor.current_slide() == 0 && editor.object_rows().len() == 2
    });

    press(
        &mut harness,
        Modifiers::COMMAND | Modifiers::SHIFT,
        Key::Tab,
    );
    harness.step();
    assert!(!editor(&mut harness).outline_pane_open());
    assert!(harness.query_by_label("Folie 1").is_some());
}

#[test]
fn selection_pane_preserves_ids_visibility_zorder_and_reopen() {
    if !installed() {
        return;
    }
    let files = temporary("impress-selection-pane");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    outline_presentation(&mut harness, false);
    insert_rectangle(&mut harness);
    let path = files.join("selection.odp");
    save(&mut harness, &path);

    press(&mut harness, Modifiers::ALT, Key::F10);
    run_until(&mut harness, "three selection rows", |editor| {
        editor.selection_pane_open() && editor.object_rows().len() == 3
    });
    let title = object_id(editor(&mut harness), "TitleTextShape");
    let outline = object_id(editor(&mut harness), "OutlinerShape");
    let rectangle = object_id(editor(&mut harness), "CustomShape");
    let mut original_ids = vec![title.clone(), outline.clone(), rectangle.clone()];
    original_ids.sort();

    // Selection is read-only, even though it refreshes the pane.
    harness.get_by_label("Form").click();
    harness.step();
    run_until(&mut harness, "rectangle selected by ID", |editor| {
        editor.object().is_some_and(|object| object.kind == 33)
            && editor
                .object_rows()
                .iter()
                .any(|row| row.id == rectangle && row.selected)
    });
    settle(&mut harness);
    assert!(!editor(&mut harness).is_modified());

    click_row_button(&mut harness, "Form", "In den Vordergrund");
    run_until(&mut harness, "rectangle moved to front", |editor| {
        let rows = editor.object_rows();
        rows.len() == 3
            && rows
                .iter()
                .find(|row| row.id == rectangle)
                .is_some_and(|row| row.z_order == 2)
    });
    let mut reordered_ids: Vec<String> = editor(&mut harness)
        .object_rows()
        .iter()
        .map(|row| row.id.clone())
        .collect();
    reordered_ids.sort();
    assert_eq!(reordered_ids, original_ids);
    assert!(editor(&mut harness).is_modified());
    save(&mut harness, &path);

    // Hide both a presentation placeholder and an ordinary shape through the
    // actual row buttons. The placeholder needs the hidden-layer workaround.
    click_row_button(&mut harness, "Inhalt", "Sichtbar");
    run_until(&mut harness, "outline hidden", |editor| {
        editor
            .object_rows()
            .iter()
            .find(|row| row.id == outline)
            .is_some_and(|row| !row.visible)
    });
    click_row_button(&mut harness, "Form", "Sichtbar");
    run_until(&mut harness, "rectangle hidden", |editor| {
        editor
            .object_rows()
            .iter()
            .find(|row| row.id == rectangle)
            .is_some_and(|row| !row.visible)
    });
    assert!(editor(&mut harness).is_modified());
    screenshot(&mut harness, "impress-selection.png");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    assert!(saved.contains("LibreGUIHidden:"), "{saved}");
    assert!(
        saved.matches("drawooo:display=\"none\"").count() >= 2,
        "{saved}"
    );

    editor(&mut harness).open(path.clone());
    ready_slides(&mut harness, 1);
    press(&mut harness, Modifiers::ALT, Key::F10);
    run_until(&mut harness, "hidden states after reopen", |editor| {
        editor.selection_pane_open()
            && editor.object_rows().len() == 3
            && editor
                .object_rows()
                .iter()
                .any(|row| row.name.ends_with("OutlinerShape") && !row.visible)
            && editor
                .object_rows()
                .iter()
                .any(|row| row.name.ends_with("CustomShape") && !row.visible)
    });
    click_row_button(&mut harness, "Inhalt", "Ausgeblendet");
    run_until(&mut harness, "outline visible again", |editor| {
        editor
            .object_rows()
            .iter()
            .any(|row| row.name.ends_with("OutlinerShape") && row.visible)
    });
    click_row_button(&mut harness, "Form", "Ausgeblendet");
    run_until(&mut harness, "rectangle visible again", |editor| {
        editor
            .object_rows()
            .iter()
            .any(|row| row.name.ends_with("CustomShape") && row.visible)
    });
    save(&mut harness, &path);
    let restored = xml(&path, "content.xml");
    assert_eq!(restored.matches("drawooo:display=\"none\"").count(), 0);
    assert!(!editor(&mut harness).is_modified());
    assert!(title != outline && outline != rectangle);
}
