// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Real mouse integration tests for Impress slides, objects and tables (M2–M4).

mod common;

use std::f64::consts::PI;

use common::*;
use editor::Editor;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect};
use egui_kittest::kittest::Queryable as _;
use impress::ImpressModule;
use protocol::{Area, Object};

const TWIPS_PER_POINT: f32 = 15.0;
const AREA_TOLERANCE: i32 = 90;
const SAVED_CM_TOLERANCE: f64 = 0.02;

fn presentation(harness: &mut Gui<'_>, count: usize) {
    editor(harness).run("new-presentation");
    ready_slides(harness, 1);
    for number in 2..=count {
        editor(harness).run("slide-new");
        run_until(harness, "new slide", |editor| {
            editor.slides().len() == number && editor.current_slide() == number as u32 - 1
        });
    }
    settle(harness);
}

fn pointer_button(harness: &mut Gui<'_>, at: Pos2, pressed: bool, modifiers: Modifiers) {
    event(
        harness,
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers,
        },
    );
}

fn click_at(harness: &mut Gui<'_>, at: Pos2, modifiers: Modifiers) {
    event(harness, Event::PointerMoved(at));
    event(harness, Event::ModifiersChanged(modifiers));
    pointer_button(harness, at, true, modifiers);
    pointer_button(harness, at, false, modifiers);
    event(harness, Event::ModifiersChanged(Modifiers::NONE));
}

fn click_label(harness: &mut Gui<'_>, label: &str, modifiers: Modifiers) {
    let at = harness.get_by_label(label).rect().center();
    click_at(harness, at, modifiers);
}

/// Drags through distinct egui frames, as the document and thumbnail views
/// require; a single synthesized jump would not exercise their drag state.
fn drag(harness: &mut Gui<'_>, from: Pos2, to: Pos2) {
    drag_with_modifiers(harness, from, to, Modifiers::NONE);
}

fn drag_with_modifiers(harness: &mut Gui<'_>, from: Pos2, to: Pos2, modifiers: Modifiers) {
    event(harness, Event::PointerMoved(from));
    event(harness, Event::ModifiersChanged(modifiers));
    pointer_button(harness, from, true, modifiers);
    event(harness, Event::PointerMoved(from + egui::vec2(8.0, 0.0)));
    event(harness, Event::PointerMoved(to));
    pointer_button(harness, to, false, modifiers);
    event(harness, Event::ModifiersChanged(Modifiers::NONE));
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

fn screen_delta_in_twips(harness: &mut Gui<'_>, delta: egui::Vec2) -> (i32, i32) {
    let scale = TWIPS_PER_POINT / editor(harness).zoom();
    (
        (delta.x * scale).round() as i32,
        (delta.y * scale).round() as i32,
    )
}

fn area_close(actual: Area, expected: Area) -> bool {
    (actual.x - expected.x).abs() <= AREA_TOLERANCE
        && (actual.y - expected.y).abs() <= AREA_TOLERANCE
        && (actual.width - expected.width).abs() <= AREA_TOLERANCE
        && (actual.height - expected.height).abs() <= AREA_TOLERANCE
}

fn selected_object(harness: &mut Gui<'_>, kind: i32, what: &str) -> Object {
    run_until(harness, what, |editor| {
        editor.object().is_some_and(|object| object.kind == kind)
    });
    editor(harness).object().expect("selected object")
}

fn insert_rectangle(harness: &mut Gui<'_>, area: Area) -> Object {
    editor(harness).run("shape-rectangle");
    let start = document_point(harness, area.x, area.y);
    let end = document_point(harness, area.x + area.width, area.y + area.height);
    drag(harness, start, end);
    run_until(harness, "inserted rectangle geometry", |editor| {
        editor
            .object()
            .is_some_and(|object| object.kind == 33 && area_close(object.area, area))
    });
    editor(harness).object().expect("inserted rectangle")
}

fn angle_distance(actual: i32, expected: i32) -> i32 {
    (actual - expected)
        .rem_euclid(36_000)
        .min((expected - actual).rem_euclid(36_000))
}

fn order_matches(editor: &Editor<ImpressModule>, hashes: &[String], visibility: &[bool]) -> bool {
    editor.slides().len() == hashes.len()
        && editor.slides().len() == visibility.len()
        && editor
            .slides()
            .iter()
            .zip(hashes)
            .zip(visibility)
            .all(|((slide, hash), visible)| {
                slide.hash == hash.as_str() && slide.visible == *visible
            })
}

fn start_tag<'a>(xml: &'a str, opening: &str) -> &'a str {
    let start = xml
        .find(opening)
        .unwrap_or_else(|| panic!("missing {opening}"));
    let end = xml[start..].find('>').expect("end of start tag") + start;
    &xml[start..=end]
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')? + start;
    Some(&tag[start..end])
}

fn custom_shape_tags(xml: &str) -> Vec<&str> {
    xml.match_indices("<draw:custom-shape ")
        .map(|(start, _)| {
            let end = xml[start..].find('>').expect("end of shape tag") + start;
            &xml[start..=end]
        })
        .collect()
}

fn custom_shape_blocks(xml: &str) -> Vec<&str> {
    const CLOSING: &str = "</draw:custom-shape>";
    xml.match_indices("<draw:custom-shape ")
        .map(|(start, _)| {
            let end = xml[start..].find(CLOSING).expect("end of shape") + start + CLOSING.len();
            &xml[start..end]
        })
        .collect()
}

fn saved_twips(tag: &str, name: &str) -> i32 {
    let value = attribute(tag, name).unwrap_or_else(|| panic!("missing {name} in {tag}"));
    let centimetres = value
        .strip_suffix("cm")
        .unwrap_or_else(|| panic!("{name} is not in cm: {value}"))
        .parse::<f64>()
        .expect("numeric SVG length");
    (centimetres * 1440.0 / 2.54).round() as i32
}

fn saved_area(tag: &str) -> Area {
    Area {
        x: saved_twips(tag, "svg:x"),
        y: saved_twips(tag, "svg:y"),
        width: saved_twips(tag, "svg:width"),
        height: saved_twips(tag, "svg:height"),
    }
}

fn page_tags(xml: &str) -> Vec<&str> {
    xml.match_indices("<draw:page ")
        .map(|(start, _)| {
            let end = xml[start..].find('>').expect("end of page tag") + start;
            &xml[start..=end]
        })
        .collect()
}

fn shape_style_blocks(xml: &str) -> Vec<&str> {
    xml.match_indices("<draw:custom-shape ")
        .map(|(start, _)| {
            let tag_end = xml[start..].find('>').expect("shape tag") + start;
            let style =
                attribute(&xml[start..=tag_end], "draw:style-name").expect("shape style name");
            let opening = format!("<style:style style:name=\"{style}\"");
            let start = xml.find(&opening).expect("referenced shape style");
            let end = xml[start..]
                .find("</style:style>")
                .expect("shape style end")
                + start;
            &xml[start..end]
        })
        .collect()
}

fn graphic_property<'a>(block: &'a str, name: &str) -> Option<&'a str> {
    let start = block.find("<style:graphic-properties ")?;
    let end = block[start..].find('>')? + start;
    attribute(&block[start..=end], name)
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

fn saved_hidden_pages(xml: &str) -> Vec<bool> {
    page_tags(xml)
        .iter()
        .map(|page| {
            let style = attribute(page, "draw:style-name").expect("page style");
            let opening = format!("<style:style style:name=\"{style}\"");
            let start = xml.find(&opening).expect("referenced page style");
            let end = xml[start..].find("</style:style>").expect("page style end") + start;
            xml[start..end].contains("presentation:visibility=\"hidden\"")
        })
        .collect()
}

fn assert_saved_length(tag: &str, name: &str, twips: i32) {
    let value = attribute(tag, name).unwrap_or_else(|| panic!("missing {name} in {tag}"));
    let centimetres = value
        .strip_suffix("cm")
        .unwrap_or_else(|| panic!("{name} is not in cm: {value}"))
        .parse::<f64>()
        .expect("numeric SVG length");
    let expected = f64::from(twips) * 2.54 / 1440.0;
    assert!(
        (centimetres - expected).abs() <= SAVED_CM_TOLERANCE,
        "{name}: saved {centimetres} cm, expected {expected} cm from {twips} twips; {tag}"
    );
}

fn table_counts(xml: &str) -> (usize, usize, usize) {
    (
        xml.matches("<table:table ").count(),
        xml.matches("<table:table-column ").count(),
        xml.matches("<table:table-row ").count(),
    )
}

fn click_first_cell(harness: &mut Gui<'_>) {
    let table = selected_object(harness, 35, "table before cell click").area;
    let cell = document_point(
        harness,
        table.x + table.width / 6,
        table.y + table.height / 6,
    );
    click_at(harness, cell, Modifiers::NONE);
    settle(harness);
    let entered = editor(harness).in_table_cell();
    if !entered {
        // After a structural table edit LibreOffice sometimes needs one click
        // to select the object and a second to enter its cell.
        click_at(harness, cell, Modifiers::NONE);
    }
    run_until(harness, "cursor in first cell", |editor| {
        editor.in_table_cell()
    });
    settle(harness);
}

#[test]
fn thumbnail_multiselect_and_sorter_drag_preserve_slide_identity() {
    if !installed() {
        return;
    }
    let files = temporary("impress-slide-mouse-order");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 4);

    // Distinct placeholder counts make every slide identifiable in saved ODF,
    // independently of LibreOffice's locale-dependent and renumbered names.
    for (number, command) in [
        (1, "layout-blank"),
        (2, "layout-title-only"),
        (3, "layout-title"),
        (4, "layout-two"),
    ] {
        let label = format!("Folie {number}");
        click_label(&mut harness, &label, Modifiers::NONE);
        run_until(&mut harness, "layout slide", |editor| {
            editor.current_slide() == number - 1
        });
        editor(&mut harness).run(command);
        settle(&mut harness);
    }

    // Select slides 2 and 3 with real thumbnail clicks and Ctrl held.
    click_label(&mut harness, "Folie 2", Modifiers::NONE);
    run_until(&mut harness, "second thumbnail", |editor| {
        editor.current_slide() == 1
            && editor
                .slides()
                .iter()
                .filter(|slide| slide.selected)
                .count()
                == 1
            && editor.slides()[1].selected
    });
    click_label(&mut harness, "Folie 3", Modifiers::COMMAND);
    run_until(&mut harness, "multiple thumbnails", |editor| {
        let selected: Vec<u32> = editor
            .slides()
            .iter()
            .enumerate()
            .filter(|(_, slide)| slide.selected)
            .map(|(part, _)| part as u32)
            .collect();
        selected == [1, 2]
    });

    // Hide slide 4, then drag that single slide to the first sorter gap.
    click_label(&mut harness, "Folie 4", Modifiers::NONE);
    run_until(&mut harness, "fourth thumbnail", |editor| {
        editor.current_slide() == 3 && editor.slides()[3].selected
    });
    editor(&mut harness).run("slide-hide");
    run_until(&mut harness, "hidden fourth slide", |editor| {
        !editor.slides()[3].visible
    });
    settle(&mut harness);

    let hashes: Vec<String> = editor(&mut harness)
        .slides()
        .iter()
        .map(|slide| slide.hash.clone())
        .collect();
    assert_eq!(hashes.len(), 4);
    assert!(hashes.iter().all(|hash| !hash.is_empty()));
    let mut expected_hashes = hashes.clone();
    expected_hashes.rotate_right(1);
    let expected_visibility = [false, true, true, true];

    editor(&mut harness).run("view-sorter");
    settle(&mut harness);
    let fourth = harness.get_by_label("Folie 4").rect().center();
    let first = harness.get_by_label("Folie 1").rect();
    drag(
        &mut harness,
        fourth,
        first.left_top() + egui::vec2(2.0, 2.0),
    );
    run_until(&mut harness, "slide four moved to start", |editor| {
        order_matches(editor, &expected_hashes, &expected_visibility)
    });

    // The shared save helper waits for normal-view painting. Enter opens the
    // focused sorter slide; the default 250 ms harness step makes a synthetic
    // double-click unreliable.
    press(&mut harness, Modifiers::NONE, Key::Enter);
    ready_slides(&mut harness, 4);

    let path = files.join("reordered.odp");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    assert_eq!(saved_placeholder_counts(&saved), [3, 0, 1, 2], "{saved}");
    assert_eq!(
        saved_hidden_pages(&saved),
        expected_visibility.map(|visible| !visible),
        "{saved}"
    );

    // Delete two selected thumbnail slides in reverse part order.
    click_label(&mut harness, "Folie 2", Modifiers::NONE);
    // Ctrl-click adds to the selection last reported, so wait for it too.
    run_until(&mut harness, "first deletion selection", |editor| {
        let slides = editor.slides();
        editor.current_slide() == 1
            && slides
                .iter()
                .enumerate()
                .all(|(part, slide)| slide.selected == (part == 1))
    });
    click_label(&mut harness, "Folie 3", Modifiers::COMMAND);
    run_until(&mut harness, "two deletion selections", |editor| {
        editor
            .slides()
            .iter()
            .filter(|slide| slide.selected)
            .count()
            == 2
    });
    press(&mut harness, Modifiers::NONE, Key::Delete);
    run_until(&mut harness, "two slides deleted", |editor| {
        editor.slides().len() == 2
    });
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    assert_eq!(saved_placeholder_counts(&saved), [3, 2], "{saved}");
    assert_eq!(saved_hidden_pages(&saved), [true, false], "{saved}");

    // The normal vertical thumbnail pane uses the same identity-preserving
    // drag path as the sorter, not only the direct MoveSlides request.
    let hashes: Vec<String> = editor(&mut harness)
        .slides()
        .iter()
        .map(|slide| slide.hash.clone())
        .collect();
    let expected_hashes = [hashes[1].clone(), hashes[0].clone()];
    let second = harness.get_by_label("Folie 2").rect().center();
    let first = harness.get_by_label("Folie 1").rect();
    drag(
        &mut harness,
        second,
        first.left_top() + egui::vec2(2.0, 2.0),
    );
    run_until(
        &mut harness,
        "normal thumbnail dragged to start",
        |editor| order_matches(editor, &expected_hashes, &[true, false]),
    );
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    assert_eq!(saved_placeholder_counts(&saved), [2, 3], "{saved}");
    assert_eq!(saved_hidden_pages(&saved), [false, true], "{saved}");
}

#[test]
fn thumbnail_page_keys_navigate_and_document_page_keys_still_work() {
    if !installed() {
        return;
    }
    let files = temporary("impress-thumbnail-page-keys");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 3);
    click_label(&mut harness, "Folie 3", Modifiers::NONE);
    run_until(&mut harness, "last thumbnail", |editor| {
        editor.current_slide() == 2
    });
    press(&mut harness, Modifiers::NONE, Key::PageUp);
    run_until(&mut harness, "first page up", |editor| {
        editor.current_slide() == 1
    });
    press(&mut harness, Modifiers::NONE, Key::PageUp);
    run_until(&mut harness, "second page up", |editor| {
        editor.current_slide() == 0
    });

    let at = harness.get_by_label("Dokument").rect().left_top() + egui::vec2(4.0, 4.0);
    click_at(&mut harness, at, Modifiers::NONE);
    press(&mut harness, Modifiers::NONE, Key::PageDown);
    run_until(&mut harness, "page down outside thumbnails", |editor| {
        editor.current_slide() == 1
    });
}

#[test]
fn rectangle_mouse_geometry_rotation_and_text_passthrough_survive_save() {
    if !installed() {
        return;
    }
    let files = temporary("impress-object-mouse-geometry");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);

    // The catalog arms insertion; this drag chooses the actual frame.
    let requested = Area {
        x: 2_000,
        y: 1_800,
        width: 3_000,
        height: 1_800,
    };
    editor(&mut harness).run("shape-rectangle");
    let start = document_point(&mut harness, requested.x, requested.y);
    let end = document_point(
        &mut harness,
        requested.x + requested.width,
        requested.y + requested.height,
    );
    drag(&mut harness, start, end);
    run_until(&mut harness, "drag-drawn rectangle", |editor| {
        editor
            .object()
            .is_some_and(|object| object.kind == 33 && area_close(object.area, requested))
    });
    settle(&mut harness);

    // Move the selected rectangle by dragging its interior.
    let before = selected_object(&mut harness, 33, "rectangle before move").area;
    let from = document_rect(&mut harness, before).center();
    let to = from + egui::vec2(36.0, 18.0);
    let (dx, dy) = screen_delta_in_twips(&mut harness, to - from);
    let moved = Area {
        x: before.x + dx,
        y: before.y + dy,
        ..before
    };
    drag(&mut harness, from, to);
    run_until(&mut harness, "mouse-moved rectangle", |editor| {
        editor
            .object()
            .is_some_and(|object| area_close(object.area, moved))
    });
    settle(&mut harness);

    // Drag the bottom-right grip, then check the saved unrotated SVG frame.
    let before = selected_object(&mut harness, 33, "rectangle before resize").area;
    let frame = document_rect(&mut harness, before);
    let from = frame.right_bottom();
    let to = from + egui::vec2(30.0, 15.0);
    let (dx, dy) = screen_delta_in_twips(&mut harness, to - from);
    let resized = Area {
        width: before.width + dx,
        height: before.height + dy,
        ..before
    };
    drag(&mut harness, from, to);
    run_until(&mut harness, "mouse-resized rectangle", |editor| {
        editor
            .object()
            .is_some_and(|object| area_close(object.area, resized))
    });
    settle(&mut harness);
    let resized = selected_object(&mut harness, 33, "saved rectangle frame").area;

    let path = files.join("objects.odp");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    let shape = start_tag(&saved, "<draw:custom-shape ");
    assert_saved_length(shape, "svg:x", resized.x);
    assert_saved_length(shape, "svg:y", resized.y);
    assert_saved_length(shape, "svg:width", resized.width);
    assert_saved_length(shape, "svg:height", resized.height);

    // The rotation grip is 24 points above the top centre. Drag it to the
    // right of the frame centre for a counterclockwise angle of 27000.
    let before = selected_object(&mut harness, 33, "rectangle before rotation");
    let frame = document_rect(&mut harness, before.area);
    let from = egui::pos2(frame.center().x, frame.min.y - 24.0);
    let to = frame.center() + egui::vec2(80.0, 0.0);
    drag(&mut harness, from, to);
    run_until(&mut harness, "mouse-rotated rectangle", |editor| {
        editor
            .object()
            .is_some_and(|object| object.kind == 33 && angle_distance(object.angle, 27_000) <= 150)
    });
    settle(&mut harness);
    let rotated = selected_object(&mut harness, 33, "saved rectangle angle");
    // Rotating may round the size by a twip.
    assert!((rotated.area.width - before.area.width).abs() <= 1);
    assert!((rotated.area.height - before.area.height).abs() <= 1);
    let angle = rotated.angle;
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    let shape = start_tag(&saved, "<draw:custom-shape ");
    let transform = attribute(shape, "draw:transform").expect("saved rotation");
    let start = transform.find("rotate (").expect("rotate transform") + "rotate (".len();
    let end = transform[start..].find(')').expect("end of rotation") + start;
    let saved_angle = transform[start..end]
        .parse::<f64>()
        .expect("rotation in radians");
    let expected_angle = (f64::from(angle) / 100.0).to_radians();
    let difference = (saved_angle - expected_angle + PI).rem_euclid(2.0 * PI) - PI;
    assert!(
        difference.abs() <= 0.02,
        "saved rotation {saved_angle} rad, expected {expected_angle} rad; {shape}"
    );

    let left = (angle + 9_000) % 36_000;
    editor(&mut harness).run("rotate-left");
    run_until(&mut harness, "command-rotated rectangle", |editor| {
        editor
            .object()
            .is_some_and(|object| object.kind == 33 && angle_distance(object.angle, left) <= 1)
    });
    save(&mut harness, &path);
    if left == 0 {
        // A full turn correctly removes the transform. Turn once more so this
        // test also proves that Rotate Left writes a non-zero saved angle.
        editor(&mut harness).run("rotate-left");
        run_until(&mut harness, "second command-rotated rectangle", |editor| {
            editor
                .object()
                .is_some_and(|object| object.kind == 33 && angle_distance(object.angle, 9_000) <= 1)
        });
        save(&mut harness, &path);
    }
    let saved = xml(&path, "content.xml");
    let shape = start_tag(&saved, "<draw:custom-shape ");
    assert!(attribute(shape, "draw:transform").is_some_and(|value| value.contains("rotate (")));

    // Reconstruct the same unrotated frame from handles after a real reopen,
    // not only from the preceding in-memory selection.
    let expected = selected_object(&mut harness, 33, "rectangle before reopen");
    editor(&mut harness).open(path.clone());
    ready_slides(&mut harness, 1);
    settle(&mut harness);
    let center = document_point(
        &mut harness,
        expected.area.x + expected.area.width / 2,
        expected.area.y + expected.area.height / 2,
    );
    click_at(&mut harness, center, Modifiers::NONE);
    run_until(
        &mut harness,
        "rotated rectangle selected after reopen",
        |editor| {
            editor.object().is_some_and(|object| {
                object.kind == 33
                    && angle_distance(object.angle, expected.angle) <= 1
                    && area_close(object.area, expected.area)
            })
        },
    );
    // The click can enter text editing directly, or just select the object.
    // Escape leaves text editing for the object frame; only a further Escape
    // deselects an object that was never in text editing.
    if editor(&mut harness).cursor().is_some() {
        press(&mut harness, Modifiers::NONE, Key::Escape);
        run_until(
            &mut harness,
            "rotated object frame after text editing",
            |editor| editor.object().is_some() && editor.cursor().is_none(),
        );
    }
    settle(&mut harness);
    screenshot(&mut harness, "impress-rotated-object.png");

    press(&mut harness, Modifiers::NONE, Key::Escape);
    run_until(&mut harness, "deselected rectangle", |editor| {
        editor.object().is_none() && editor.cursor().is_none()
    });
    settle(&mut harness);

    // Text insertion deliberately passes Down/Move/Up through to LibreOffice.
    editor(&mut harness).run("text-box");
    let start = document_point(&mut harness, 12_000, 6_500);
    let end = document_point(&mut harness, 15_000, 8_000);
    drag(&mut harness, start, end);
    run_until(&mut harness, "text box cursor", |editor| {
        editor.cursor().is_some()
            && editor.context() == "DrawText"
            && editor.object().is_some_and(|object| object.kind == 16)
    });
    text(&mut harness, "Mouse passthrough");
    settle(&mut harness);
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    let slide = saved
        .split_once("<draw:page ")
        .expect("saved slide")
        .1
        .split("<presentation:notes")
        .next()
        .expect("slide body");
    assert!(slide.contains("<draw:text-box"), "{slide}");
    assert!(content(&path).contains("Mouse passthrough"), "{saved}");
}

#[test]
fn object_duplicate_writes_two_shapes() {
    if !installed() {
        return;
    }
    let files = temporary("impress-object-duplicate");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);

    editor(&mut harness).run("shape-rectangle");
    let start = document_point(&mut harness, 3_000, 3_000);
    let end = document_point(&mut harness, 7_000, 5_500);
    drag(&mut harness, start, end);
    selected_object(&mut harness, 33, "rectangle before duplication");
    editor(&mut harness).run("object-duplicate");

    let path = files.join("duplicate.odp");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    assert_eq!(saved.matches("<draw:custom-shape ").count(), 2, "{saved}");
}

#[test]
fn format_copy_and_paste_preserve_target_content_and_survive_reopen() {
    if !installed() {
        return;
    }
    let files = temporary("impress-format-copy");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);

    editor(&mut harness).run("shape-rectangle");
    let start = document_point(&mut harness, 2_000, 2_000);
    let end = document_point(&mut harness, 6_000, 4_500);
    drag(&mut harness, start, end);
    selected_object(&mut harness, 33, "format source");
    editor(&mut harness).run("transparency-50");
    editor(&mut harness).run("line-three");
    settle(&mut harness);
    let path = files.join("format.odp");
    save(&mut harness, &path);
    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::C);
    settle(&mut harness);
    assert!(!editor(&mut harness).is_modified());

    // A copied format with no target must not create an unsaved change.
    press(&mut harness, Modifiers::NONE, Key::Escape);
    run_until(&mut harness, "empty format paste selection", |editor| {
        editor.object().is_none() && editor.cursor().is_none()
    });
    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::V);
    settle(&mut harness);
    assert!(!editor(&mut harness).is_modified());

    editor(&mut harness).run("shape-ellipse");
    let start = document_point(&mut harness, 9_000, 6_000);
    let end = document_point(&mut harness, 13_000, 8_500);
    drag(&mut harness, start, end);
    run_until(&mut harness, "format target", |editor| {
        editor
            .object()
            .is_some_and(|object| object.kind == 33 && object.area.x == 9_000)
    });
    editor(&mut harness).run("object-edit-text");
    text(&mut harness, "Target text");
    press(&mut harness, Modifiers::NONE, Key::Escape);
    settle(&mut harness);
    editor(&mut harness).run("transparency-0");
    editor(&mut harness).run("line-quarter");
    settle(&mut harness);
    let target = editor(&mut harness).object().expect("target before paste");

    // Format paste leaves text editing first, then applies to the selected
    // object rather than inserting a helper command into the text.
    editor(&mut harness).run("object-edit-text");
    run_until(&mut harness, "format paste text cursor", |editor| {
        editor.cursor().is_some()
    });
    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::V);
    settle(&mut harness);
    assert!(
        editor(&mut harness).cursor().is_none(),
        "format paste did not leave text editing"
    );
    let pasted = selected_object(&mut harness, 33, "format pasted target");
    assert!(area_close(pasted.area, target.area));
    assert!(
        editor(&mut harness).is_modified(),
        "the confirmed format paste must be dirty"
    );

    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    let styles = shape_style_blocks(&saved);
    assert_eq!(styles.len(), 2, "{saved}");
    let source_transparency = graphic_property(styles[0], "draw:opacity");
    let target_transparency = graphic_property(styles[1], "draw:opacity");
    assert!(source_transparency.is_some(), "{styles:?}");
    assert_eq!(target_transparency, source_transparency);
    let source_width = graphic_property(styles[0], "svg:stroke-width");
    assert!(source_width.is_some(), "{styles:?}");
    assert_eq!(
        graphic_property(styles[1], "svg:stroke-width"),
        source_width
    );
    assert!(saved.contains("Target text"), "{saved}");

    editor(&mut harness).open(path.clone());
    ready_slides(&mut harness, 1);
    settle(&mut harness);
    let center = document_rect(&mut harness, target.area).center();
    click_at(&mut harness, center, Modifiers::NONE);
    run_until(&mut harness, "format target after reopen", |editor| {
        editor
            .object()
            .is_some_and(|object| area_close(object.area, target.area))
    });
    if editor(&mut harness).cursor().is_some() {
        press(&mut harness, Modifiers::NONE, Key::Escape);
        settle(&mut harness);
    }
    let reopened = selected_object(&mut harness, 33, "reopened format target");
    assert!(area_close(reopened.area, target.area));
    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::V);
    settle(&mut harness);
    assert!(
        !editor(&mut harness).is_modified(),
        "a snapshot from the replaced UNO document must be a clean no-op"
    );
}

#[test]
fn table_delete_guards_require_a_cell_cursor_before_row_and_column_edits() {
    if !installed() {
        return;
    }
    let files = temporary("impress-table-cell-cursor");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);

    editor(&mut harness).run("table-dialog");
    run_until(&mut harness, "table dialog", |editor| editor.has_dialog());
    harness.step();
    harness.step();
    for (label, value) in [("Spaltenanzahl:", "3"), ("Zeilenanzahl:", "3")] {
        harness.get_by_label(label).focus();
        harness.step();
        press(&mut harness, Modifiers::COMMAND, Key::A);
        text(&mut harness, value);
        harness.step();
    }
    harness.get_by_label("OK").click();
    harness.step();
    selected_object(&mut harness, 35, "inserted three by three table");

    // Insertion selects the table, not a cell. Escape as well if a particular
    // LibreOffice version initially puts the cursor in its first cell.
    for _ in 0..2 {
        if !editor(&mut harness).in_table_cell() {
            break;
        }
        press(&mut harness, Modifiers::NONE, Key::Escape);
        settle(&mut harness);
    }
    assert!(!editor(&mut harness).in_table_cell());
    selected_object(&mut harness, 35, "table without a cell cursor");

    // Both commands are guarded in the editor and must not reach UNO here.
    editor(&mut harness).run("delete-rows");
    editor(&mut harness).run("delete-columns");
    let path = files.join("table.odp");
    save(&mut harness, &path);
    assert_eq!(table_counts(&xml(&path, "content.xml")), (1, 3, 3));
    selected_object(&mut harness, 35, "table intact after guarded deletes");

    // A real click in the first cell supplies the cursor required by UNO.
    click_first_cell(&mut harness);
    editor(&mut harness).run("rows-above");
    save(&mut harness, &path);
    assert_eq!(table_counts(&xml(&path, "content.xml")), (1, 3, 4));

    // Row insertion moves LibreOffice's actual cell context even if the
    // editor still reports a cursor. Re-establish it before deleting a column.
    click_first_cell(&mut harness);
    editor(&mut harness).run("delete-columns");
    save(&mut harness, &path);
    assert_eq!(table_counts(&xml(&path, "content.xml")), (1, 2, 4));
}

#[test]
fn ctrl_shift_j_restores_the_last_ungrouped_members_after_save_and_reopen() {
    if !installed() {
        return;
    }
    let files = temporary("impress-restore-group");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);

    let first = Area {
        x: 2_000,
        y: 2_000,
        width: 4_000,
        height: 2_500,
    };
    let second = Area {
        x: 9_000,
        y: 6_000,
        width: 4_000,
        height: 2_500,
    };
    editor(&mut harness).run("shape-rectangle");
    let start = document_point(&mut harness, first.x, first.y);
    let end = document_point(&mut harness, first.x + first.width, first.y + first.height);
    drag(&mut harness, start, end);
    selected_object(&mut harness, 33, "first group member");
    editor(&mut harness).run("shape-ellipse");
    let start = document_point(&mut harness, second.x, second.y);
    let end = document_point(
        &mut harness,
        second.x + second.width,
        second.y + second.height,
    );
    drag(&mut harness, start, end);
    selected_object(&mut harness, 33, "second group member");

    // Add the first shape to the second shape's selection, then use the real
    // object shortcuts rather than calling the Python helpers directly.
    let center = document_rect(&mut harness, first).center();
    click_at(&mut harness, center, Modifiers::SHIFT);
    settle(&mut harness);
    let path = files.join("group.odp");
    save(&mut harness, &path);

    // Ungroup on an ordinary multi-selection is a clean no-op, not a snapshot
    // that could later group these unrelated objects.
    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::G);
    settle(&mut harness);
    assert!(!editor(&mut harness).is_modified());

    press(&mut harness, Modifiers::COMMAND, Key::G);
    run_until(&mut harness, "initial group", |editor| {
        editor.object().is_some_and(|object| object.kind == 1)
    });
    save(&mut harness, &path);
    assert_eq!(xml(&path, "content.xml").matches("<draw:g ").count(), 1);

    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::G);
    settle(&mut harness);
    save(&mut harness, &path);
    let ungrouped = xml(&path, "content.xml");
    assert_eq!(ungrouped.matches("<draw:g ").count(), 0, "{ungrouped}");
    assert_eq!(ungrouped.matches("<draw:custom-shape ").count(), 2);

    // Restore is suppressed in text editing and does not dirty the document.
    // Clear the multi-selection and enter one member explicitly.
    press(&mut harness, Modifiers::NONE, Key::Escape);
    settle(&mut harness);
    let center = document_rect(&mut harness, first).center();
    click_at(&mut harness, center, Modifiers::NONE);
    run_until(
        &mut harness,
        "single member before text editing",
        |editor| {
            editor
                .object()
                .is_some_and(|object| area_close(object.area, first))
        },
    );
    press(&mut harness, Modifiers::NONE, Key::Enter);
    run_until(&mut harness, "member text editing", |editor| {
        editor.cursor().is_some()
    });
    save(&mut harness, &path);
    assert!(editor(&mut harness).cursor().is_some());
    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::J);
    settle(&mut harness);
    assert!(editor(&mut harness).cursor().is_some());
    assert!(!editor(&mut harness).is_modified());
    press(&mut harness, Modifiers::NONE, Key::Escape);
    settle(&mut harness);

    // Change the selection to an unrelated third shape. Restore must use the
    // remembered A+B members, not whatever happens to be selected now.
    let third = Area {
        x: 14_000,
        y: 2_000,
        width: 2_000,
        height: 2_000,
    };
    editor(&mut harness).run("shape-rectangle");
    let start = document_point(&mut harness, third.x, third.y);
    let end = document_point(&mut harness, third.x + third.width, third.y + third.height);
    drag(&mut harness, start, end);
    run_until(&mut harness, "unrelated third shape", |editor| {
        editor
            .object()
            .is_some_and(|object| area_close(object.area, third))
    });

    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::J);
    run_until(&mut harness, "restored group", |editor| {
        editor.object().is_some_and(|object| object.kind == 1)
    });
    let restored = editor(&mut harness).object().expect("restored group frame");
    let union = Area {
        x: first.x,
        y: first.y,
        width: second.x + second.width - first.x,
        height: second.y + second.height - first.y,
    };
    assert!(area_close(restored.area, union), "{restored:?}");
    save(&mut harness, &path);
    let regrouped = xml(&path, "content.xml");
    assert_eq!(regrouped.matches("<draw:g ").count(), 1, "{regrouped}");
    assert_eq!(regrouped.matches("<draw:custom-shape ").count(), 3);
    let start = regrouped.find("<draw:g ").expect("restored group XML");
    let end = start + regrouped[start..].find("</draw:g>").expect("group end") + "</draw:g>".len();
    let group = &regrouped[start..end];
    assert_eq!(group.matches("<draw:custom-shape ").count(), 2, "{group}");
    let outside = format!("{}{}", &regrouped[..start], &regrouped[end..]);
    assert_eq!(outside.matches("<draw:custom-shape ").count(), 1);

    // The snapshot is consumed; a second restore is a clean no-op.
    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::J);
    settle(&mut harness);
    assert!(!editor(&mut harness).is_modified());

    editor(&mut harness).open(path);
    ready_slides(&mut harness, 1);
    settle(&mut harness);
    let center = document_rect(&mut harness, first).center();
    click_at(&mut harness, center, Modifiers::NONE);
    run_until(&mut harness, "group after reopen", |editor| {
        editor.object().is_some_and(|object| object.kind == 1)
    });
}

#[test]
fn paste_contents_dialog_pastes_native_drawing_and_png_and_cancel_is_clean() {
    if !installed() {
        return;
    }
    let files = temporary("impress-paste-contents");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);

    let original = Area {
        x: 2_000,
        y: 2_000,
        width: 4_000,
        height: 2_500,
    };
    editor(&mut harness).run("shape-rectangle");
    let start = document_point(&mut harness, original.x, original.y);
    let end = document_point(
        &mut harness,
        original.x + original.width,
        original.y + original.height,
    );
    drag(&mut harness, start, end);
    selected_object(&mut harness, 33, "clipboard original");
    press(&mut harness, Modifiers::COMMAND, Key::C);
    settle(&mut harness);
    let empty = document_point(&mut harness, 12_000, 7_000);
    click_at(&mut harness, empty, Modifiers::NONE);
    settle(&mut harness);

    press(&mut harness, Modifiers::COMMAND | Modifiers::ALT, Key::V);
    run_until(&mut harness, "paste contents dialog", |editor| {
        editor.has_dialog()
    });
    harness.step();
    harness.step();
    harness.get_by_label("Native Zeichnung");
    harness.get_by_label("PNG-Bild");
    screenshot(&mut harness, "impress-paste-contents.png");
    click_label(&mut harness, "Native Zeichnung", Modifiers::NONE);
    click_label(&mut harness, "OK", Modifiers::NONE);
    run_until(&mut harness, "native drawing pasted", |editor| {
        editor.object().is_some_and(|object| object.kind == 33)
    });
    let path = files.join("contents.odp");
    save(&mut harness, &path);
    assert_eq!(
        xml(&path, "content.xml")
            .matches("<draw:custom-shape ")
            .count(),
        2
    );

    // One undo removes only the pasted drawing. Copy the original again:
    // paste intentionally replaces the clipboard with the selected flavor.
    press(&mut harness, Modifiers::COMMAND, Key::Z);
    settle(&mut harness);
    save(&mut harness, &path);
    assert_eq!(
        xml(&path, "content.xml")
            .matches("<draw:custom-shape ")
            .count(),
        1
    );
    let center = document_rect(&mut harness, original).center();
    click_at(&mut harness, center, Modifiers::NONE);
    run_until(&mut harness, "original selected for PNG", |editor| {
        editor
            .object()
            .is_some_and(|object| area_close(object.area, original))
    });
    press(&mut harness, Modifiers::COMMAND, Key::C);
    settle(&mut harness);
    click_at(&mut harness, empty, Modifiers::NONE);
    settle(&mut harness);

    press(&mut harness, Modifiers::COMMAND | Modifiers::ALT, Key::V);
    run_until(&mut harness, "PNG paste contents dialog", |editor| {
        editor.has_dialog()
    });
    harness.step();
    harness.step();
    click_label(&mut harness, "PNG-Bild", Modifiers::NONE);
    click_label(&mut harness, "OK", Modifiers::NONE);
    run_until(&mut harness, "PNG pasted", |editor| {
        editor.object().is_some_and(|object| object.kind == 22)
    });
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    assert_eq!(saved.matches("<draw:custom-shape ").count(), 1, "{saved}");
    assert_eq!(saved.matches("<draw:image ").count(), 1, "{saved}");

    // The last paste left PNG on the clipboard. Cancel opens no editor edit
    // and leaves the saved document clean.
    press(&mut harness, Modifiers::COMMAND | Modifiers::ALT, Key::V);
    run_until(&mut harness, "cancel paste contents dialog", |editor| {
        editor.has_dialog()
    });
    harness.step();
    harness.step();
    click_label(&mut harness, "Abbrechen", Modifiers::NONE);
    settle(&mut harness);
    assert!(!editor(&mut harness).has_dialog());
    assert!(!editor(&mut harness).is_modified());

    // Format a real text selection, then choose RTF in the same app dialog.
    click_at(&mut harness, center, Modifiers::NONE);
    run_until(&mut harness, "original selected for RTF", |editor| {
        editor
            .object()
            .is_some_and(|object| area_close(object.area, original))
    });
    press(&mut harness, Modifiers::NONE, Key::Enter);
    run_until(&mut harness, "RTF source text editing", |editor| {
        editor.cursor().is_some()
    });
    text(&mut harness, "Hello");
    press(&mut harness, Modifiers::COMMAND, Key::A);
    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    editor(&mut harness).run("copy");
    settle(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::Escape);
    settle(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::Escape);
    settle(&mut harness);
    click_at(&mut harness, empty, Modifiers::NONE);
    save(&mut harness, &path);
    let before = xml(&path, "content.xml");
    let bold_before = before.matches("fo:font-weight=\"bold\"").count();
    assert_eq!(content(&path).matches("Hello").count(), 1, "{before}");

    press(&mut harness, Modifiers::COMMAND | Modifiers::ALT, Key::V);
    run_until(&mut harness, "RTF paste contents dialog", |editor| {
        editor.has_dialog()
    });
    harness.step();
    harness.step();
    harness.get_by_label("Rich Text (RTF)");
    harness.get_by_label("Unformatierter Text");
    click_label(&mut harness, "Rich Text (RTF)", Modifiers::NONE);
    click_label(&mut harness, "OK", Modifiers::NONE);
    run_until(&mut harness, "RTF pasted", |editor| {
        editor.object().is_some_and(|object| object.kind == 16)
    });
    save(&mut harness, &path);
    let rich = xml(&path, "content.xml");
    assert_eq!(content(&path).matches("Hello").count(), 2, "{rich}");
    let bold_rich = rich.matches("fo:font-weight=\"bold\"").count();
    assert!(bold_rich > bold_before, "{rich}");

    // Re-copy the formatted source and choose Plain text. The new text object
    // adds Hello without adding another bold style.
    click_at(&mut harness, center, Modifiers::NONE);
    run_until(&mut harness, "original selected for plain text", |editor| {
        editor
            .object()
            .is_some_and(|object| area_close(object.area, original))
    });
    press(&mut harness, Modifiers::NONE, Key::Enter);
    run_until(&mut harness, "plain source text editing", |editor| {
        editor.cursor().is_some()
    });
    press(&mut harness, Modifiers::COMMAND, Key::A);
    editor(&mut harness).run("copy");
    settle(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::Escape);
    settle(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::Escape);
    settle(&mut harness);
    click_at(&mut harness, empty, Modifiers::NONE);
    save(&mut harness, &path);

    press(&mut harness, Modifiers::COMMAND | Modifiers::ALT, Key::V);
    run_until(&mut harness, "plain paste contents dialog", |editor| {
        editor.has_dialog()
    });
    harness.step();
    harness.step();
    click_label(&mut harness, "Unformatierter Text", Modifiers::NONE);
    click_label(&mut harness, "OK", Modifiers::NONE);
    settle(&mut harness);
    save(&mut harness, &path);
    let plain = xml(&path, "content.xml");
    assert_eq!(content(&path).matches("Hello").count(), 3, "{plain}");
    assert_eq!(
        plain.matches("fo:font-weight=\"bold\"").count(),
        bold_rich,
        "{plain}"
    );

    // Query one flavor, then replace the clipboard while the dialog is open.
    // OK must reject the stale snapshot instead of pasting it or dirtying the
    // document. The direct command models an external clipboard owner.
    press(&mut harness, Modifiers::COMMAND | Modifiers::ALT, Key::V);
    run_until(&mut harness, "stale clipboard dialog", |editor| {
        editor.has_dialog()
    });
    harness.step();
    harness.step();
    editor(&mut harness).run("copy");
    settle(&mut harness);
    click_label(&mut harness, "OK", Modifiers::NONE);
    run_until(&mut harness, "stale clipboard rejected", |editor| {
        editor.notice().is_some()
    });
    settle(&mut harness);
    assert!(
        !editor(&mut harness).is_modified(),
        "stale paste was not clean; notice {:?}",
        editor(&mut harness).notice()
    );
    assert!(
        editor(&mut harness)
            .notice()
            .is_some_and(|notice| notice.contains("Zwischenablage"))
    );
    save(&mut harness, &path);
    assert_eq!(content(&path).matches("Hello").count(), 3);
}

#[test]
fn typing_during_copy_remains_modified_and_saved() {
    if !installed() {
        return;
    }
    let files = temporary("impress-copy-newer-edit");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);
    let original = Area {
        x: 2_000,
        y: 2_000,
        width: 4_000,
        height: 2_500,
    };
    insert_rectangle(&mut harness, original);
    press(&mut harness, Modifiers::NONE, Key::Enter);
    run_until(&mut harness, "copy race text editing", |editor| {
        editor.cursor().is_some()
    });
    text(&mut harness, "Hello");
    press(&mut harness, Modifiers::NONE, Key::Escape);
    settle(&mut harness);
    let path = files.join("copy-race.odp");
    save(&mut harness, &path);
    assert!(!editor(&mut harness).is_modified());

    let center = document_rect(&mut harness, original).center();
    click_at(&mut harness, center, Modifiers::NONE);
    run_until(&mut harness, "copy race object selected", |editor| {
        editor.object().is_some()
    });
    press(&mut harness, Modifiers::NONE, Key::Enter);
    run_until(&mut harness, "copy race selection editing", |editor| {
        editor.cursor().is_some()
    });
    press(&mut harness, Modifiers::COMMAND, Key::A);
    editor(&mut harness).run("copy");
    // Do not settle between Copy and this real edit. The engine must finish the
    // Copy transaction first, and the app must not restore the older clean state.
    text(&mut harness, "X");
    settle(&mut harness);
    assert!(
        editor(&mut harness).is_modified(),
        "typing during Copy was cleared by a late status"
    );
    save(&mut harness, &path);
    let saved = content(&path);
    assert!(saved.contains('X'), "{saved}");
    assert!(!saved.contains("Hello"), "{saved}");
}

#[test]
fn ctrl_drag_duplicates_the_shape_at_the_requested_position() {
    if !installed() {
        return;
    }
    let files = temporary("impress-ctrl-drag-duplicate");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);
    let original = Area {
        x: 2_000,
        y: 2_000,
        width: 3_000,
        height: 1_800,
    };
    insert_rectangle(&mut harness, original);

    let from = document_rect(&mut harness, original).center();
    let to = from + egui::vec2(36.0, 18.0);
    let (dx, dy) = screen_delta_in_twips(&mut harness, to - from);
    let expected = Area {
        x: original.x + dx,
        y: original.y + dy,
        ..original
    };
    drag_with_modifiers(&mut harness, from, to, Modifiers::COMMAND);
    run_until(&mut harness, "Ctrl-dragged copy", |editor| {
        editor
            .object()
            .is_some_and(|object| area_close(object.area, expected))
    });

    let path = files.join("ctrl-drag.odp");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    let shapes = custom_shape_tags(&saved);
    assert_eq!(shapes.len(), 2, "{saved}");
    let areas: Vec<Area> = shapes.iter().map(|tag| saved_area(tag)).collect();
    assert!(areas.iter().any(|area| area_close(*area, original)));
    assert!(areas.iter().any(|area| area_close(*area, expected)));
}

#[test]
fn arrange_commands_change_the_saved_z_order() {
    if !installed() {
        return;
    }
    let files = temporary("impress-arrange-order");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);
    let areas = [
        Area {
            x: 1_000,
            y: 1_000,
            width: 2_000,
            height: 1_200,
        },
        Area {
            x: 5_000,
            y: 3_000,
            width: 2_200,
            height: 1_400,
        },
        Area {
            x: 9_000,
            y: 5_000,
            width: 2_400,
            height: 1_600,
        },
    ];
    for area in areas {
        insert_rectangle(&mut harness, area);
    }
    let path = files.join("arrange.odp");
    let check_order = |harness: &mut Gui<'_>, expected: &[Area]| {
        save(harness, &path);
        let saved = xml(&path, "content.xml");
        let tags = custom_shape_tags(&saved);
        assert_eq!(tags.len(), expected.len(), "{saved}");
        let actual: Vec<Area> = tags.iter().map(|tag| saved_area(tag)).collect();
        eprintln!("arrange expected {expected:?}, actual {actual:?}");
        for (tag, expected) in tags.iter().zip(expected) {
            assert!(area_close(saved_area(tag), *expected), "{saved}");
        }
    };

    check_order(&mut harness, &areas);
    let center = document_rect(&mut harness, areas[0]).center();
    click_at(&mut harness, center, Modifiers::NONE);
    run_until(&mut harness, "first shape selected", |editor| {
        editor
            .object()
            .is_some_and(|object| area_close(object.area, areas[0]))
    });
    editor(&mut harness).run("object-forward");
    check_order(&mut harness, &[areas[1], areas[2], areas[0]]);
    editor(&mut harness).run("object-backward");
    check_order(&mut harness, &areas);

    let center = document_rect(&mut harness, areas[2]).center();
    click_at(&mut harness, center, Modifiers::NONE);
    run_until(&mut harness, "last shape selected", |editor| {
        editor
            .object()
            .is_some_and(|object| area_close(object.area, areas[2]))
    });
    editor(&mut harness).run("object-back");
    check_order(&mut harness, &[areas[2], areas[0], areas[1]]);
    editor(&mut harness).run("object-front");
    check_order(&mut harness, &areas);
}

#[test]
fn alignment_and_distribution_have_saved_geometric_effects() {
    if !installed() {
        return;
    }
    let files = temporary("impress-align-distribute");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);
    let areas = [
        Area {
            x: 1_000,
            y: 1_000,
            width: 2_000,
            height: 1_000,
        },
        Area {
            x: 5_000,
            y: 4_000,
            width: 3_000,
            height: 1_500,
        },
        Area {
            x: 10_000,
            y: 8_000,
            width: 1_000,
            height: 2_000,
        },
    ];
    for area in areas {
        insert_rectangle(&mut harness, area);
    }
    press(&mut harness, Modifiers::COMMAND, Key::A);
    settle(&mut harness);
    let path = files.join("align.odp");
    let saved_areas = |harness: &mut Gui<'_>| {
        save(harness, &path);
        let saved = xml(&path, "content.xml");
        custom_shape_tags(&saved)
            .iter()
            .map(|tag| saved_area(tag))
            .collect::<Vec<_>>()
    };

    editor(&mut harness).run("align-object-left");
    let aligned = saved_areas(&mut harness);
    assert!(
        aligned.iter().all(|area| area.x == aligned[0].x),
        "{aligned:?}"
    );
    editor(&mut harness).run("align-object-top");
    let aligned = saved_areas(&mut harness);
    assert!(
        aligned.iter().all(|area| area.y == aligned[0].y),
        "{aligned:?}"
    );
    editor(&mut harness).run("align-object-right");
    let aligned = saved_areas(&mut harness);
    let right = aligned[0].x + aligned[0].width;
    assert!(
        aligned
            .iter()
            .all(|area| (area.x + area.width - right).abs() <= 90),
        "{aligned:?}"
    );
    editor(&mut harness).run("align-object-bottom");
    let aligned = saved_areas(&mut harness);
    let bottom = aligned[0].y + aligned[0].height;
    assert!(
        aligned
            .iter()
            .all(|area| (area.y + area.height - bottom).abs() <= 90),
        "{aligned:?}"
    );
    editor(&mut harness).run("align-object-center");
    let aligned = saved_areas(&mut harness);
    let center = aligned[0].x + aligned[0].width / 2;
    assert!(
        aligned
            .iter()
            .all(|area| (area.x + area.width / 2 - center).abs() <= 90),
        "{aligned:?}"
    );
    editor(&mut harness).run("align-object-middle");
    let aligned = saved_areas(&mut harness);
    let middle = aligned[0].y + aligned[0].height / 2;
    assert!(
        aligned
            .iter()
            .all(|area| (area.y + area.height / 2 - middle).abs() <= 90),
        "{aligned:?}"
    );

    // Fresh, separated objects make the expected equal gaps unambiguous.
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);
    for area in areas {
        insert_rectangle(&mut harness, area);
    }
    press(&mut harness, Modifiers::COMMAND, Key::A);
    settle(&mut harness);
    editor(&mut harness).run("spread-across");
    let mut distributed = saved_areas(&mut harness);
    distributed.sort_by_key(|area| area.x);
    let gaps: Vec<i32> = distributed
        .windows(2)
        .map(|pair| pair[1].x - (pair[0].x + pair[0].width))
        .collect();
    assert_eq!(gaps.len(), 2, "{distributed:?}");
    assert!((gaps[0] - gaps[1]).abs() <= 180, "{distributed:?}");

    editor(&mut harness).run("spread-down");
    let mut distributed = saved_areas(&mut harness);
    distributed.sort_by_key(|area| area.y);
    let gaps: Vec<i32> = distributed
        .windows(2)
        .map(|pair| pair[1].y - (pair[0].y + pair[0].height))
        .collect();
    assert_eq!(gaps.len(), 2, "{distributed:?}");
    assert!((gaps[0] - gaps[1]).abs() <= 180, "{distributed:?}");
}

#[test]
fn horizontal_and_vertical_flips_save_mirror_flags() {
    if !installed() {
        return;
    }
    let files = temporary("impress-flips");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);
    insert_rectangle(
        &mut harness,
        Area {
            x: 2_000,
            y: 2_000,
            width: 4_000,
            height: 2_000,
        },
    );
    let path = files.join("flips.odp");

    editor(&mut harness).run("flip-horizontal");
    save(&mut harness, &path);
    let horizontal = xml(&path, "content.xml");
    let horizontal = custom_shape_blocks(&horizontal)[0].to_owned();
    println!("horizontal flip: {horizontal}");
    assert!(
        horizontal.contains("draw:mirror-horizontal=\"true\""),
        "{horizontal}"
    );

    editor(&mut harness).run("flip-vertical");
    save(&mut harness, &path);
    let vertical = xml(&path, "content.xml");
    let vertical = custom_shape_blocks(&vertical)[0].to_owned();
    println!("vertical flip: {vertical}");
    assert!(
        vertical.contains("draw:mirror-horizontal=\"true\"")
            && vertical.contains("draw:mirror-vertical=\"true\""),
        "{vertical}"
    );
    editor(&mut harness).open(path.clone());
    ready_slides(&mut harness, 1);
    let reopened = xml(&path, "content.xml");
    let reopened = custom_shape_blocks(&reopened)[0];
    assert!(
        reopened.contains("draw:mirror-horizontal=\"true\"")
            && reopened.contains("draw:mirror-vertical=\"true\""),
        "{reopened}"
    );
}

#[test]
fn picture_format_changes_saved_size_transparency_and_z_order() {
    if !installed() {
        return;
    }
    let files = temporary("impress-picture-format");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);
    let png = files.join("picture.png");
    let image = image::RgbImage::from_fn(160, 100, |x, y| image::Rgb([x as u8, 80, 255 - y as u8]));
    image.save(&png).expect("picture fixture");
    editor(&mut harness).insert_image(png);
    selected_object(&mut harness, 22, "picture before formatting");

    editor(&mut harness).run("transparency-50");
    editor(&mut harness).run("object-size");
    run_until(&mut harness, "picture size dialog", |editor| {
        editor.has_dialog()
    });
    harness.step();
    harness.step();
    harness.get_by_label("Breite:").focus();
    harness.step();
    press(&mut harness, Modifiers::COMMAND, Key::A);
    text(&mut harness, "10");
    click_label(&mut harness, "OK", Modifiers::NONE);
    run_until(&mut harness, "picture size applied", |editor| {
        !editor.has_dialog()
    });
    let picture = selected_object(&mut harness, 22, "formatted picture");
    let rectangle = Area {
        x: picture.area.x + picture.area.width + 500,
        y: picture.area.y,
        width: 2_000,
        height: 1_500,
    };
    insert_rectangle(&mut harness, rectangle);
    let center = document_rect(&mut harness, picture.area).center();
    click_at(&mut harness, center, Modifiers::NONE);
    run_until(&mut harness, "picture reselected", |editor| {
        editor.object().is_some_and(|object| object.kind == 22)
    });

    let path = files.join("picture.odp");
    editor(&mut harness).run("object-front");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    assert!(saved.contains("draw:opacity=\"50%\""), "{saved}");
    let frame = start_tag(&saved, "<draw:frame ");
    assert!(
        (saved_twips(frame, "svg:width") - 5_669).abs() <= 20,
        "{frame}"
    );
    assert!(
        saved.find("<draw:custom-shape") < saved.find("<draw:frame"),
        "the picture was not brought in front: {saved}"
    );

    editor(&mut harness).run("object-back");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    assert!(
        saved.find("<draw:frame") < saved.find("<draw:custom-shape"),
        "the picture was not sent behind: {saved}"
    );
}

#[test]
fn object_keyboard_move_resize_rotate_duplicate_and_clipboard_reach_libreoffice() {
    if !installed() {
        return;
    }
    let files = temporary("impress-object-keyboard");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);
    let initial = insert_rectangle(
        &mut harness,
        Area {
            x: 2_000,
            y: 2_000,
            width: 4_000,
            height: 2_000,
        },
    );
    let mut expected = initial.area;

    for (key, dx, dy) in [
        (Key::ArrowRight, 1, 0),
        (Key::ArrowDown, 0, 1),
        (Key::ArrowLeft, -1, 0),
        (Key::ArrowUp, 0, -1),
    ] {
        expected.x += dx * 15;
        expected.y += dy * 15;
        press(&mut harness, Modifiers::COMMAND, key);
        run_until(&mut harness, "fine object movement", |editor| {
            editor
                .object()
                .is_some_and(|object| area_close(object.area, expected))
        });
    }

    for (key, dx, dy) in [
        (Key::ArrowRight, 1, 0),
        (Key::ArrowDown, 0, 1),
        (Key::ArrowLeft, -1, 0),
        (Key::ArrowUp, 0, -1),
    ] {
        let width = dx * expected.width / 20;
        let height = dy * expected.height / 20;
        expected.width += width;
        expected.height += height;
        press(&mut harness, Modifiers::SHIFT, key);
        run_until(&mut harness, "keyboard object resize", |editor| {
            editor
                .object()
                .is_some_and(|object| area_close(object.area, expected))
        });
    }

    let mut angle = initial.angle;
    for (key, direction) in [(Key::ArrowLeft, 1_500), (Key::ArrowRight, -1_500)] {
        angle = (angle + direction).rem_euclid(36_000);
        press(&mut harness, Modifiers::ALT, key);
        run_until(&mut harness, "keyboard object rotation", |editor| {
            editor.object().is_some_and(|object| object.angle == angle)
        });
    }

    let path = files.join("keyboard.odp");
    press(&mut harness, Modifiers::COMMAND, Key::D);
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    assert_eq!(saved.matches("<draw:custom-shape ").count(), 2, "{saved}");

    press(&mut harness, Modifiers::COMMAND, Key::C);
    settle(&mut harness);
    press(&mut harness, Modifiers::COMMAND, Key::V);
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    assert_eq!(saved.matches("<draw:custom-shape ").count(), 3, "{saved}");
}

#[test]
fn the_pointer_shows_what_dragging_the_object_would_do() {
    if !installed() {
        return;
    }
    let files = temporary("impress-object-pointer");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);
    let area = Area {
        x: 2_000,
        y: 1_800,
        width: 3_000,
        height: 1_800,
    };
    let area = insert_rectangle(&mut harness, area).area;
    settle(&mut harness);
    let rect = document_rect(&mut harness, area);
    let inside = rect.left_center().lerp(rect.center(), 0.5);
    for (at, expected) in [
        (rect.left_top(), egui::CursorIcon::ResizeNwSe),
        (rect.right_bottom(), egui::CursorIcon::ResizeNwSe),
        (rect.right_top(), egui::CursorIcon::ResizeNeSw),
        (rect.left_bottom(), egui::CursorIcon::ResizeNeSw),
        (rect.center_top(), egui::CursorIcon::ResizeVertical),
        (rect.right_center(), egui::CursorIcon::ResizeHorizontal),
        (inside, egui::CursorIcon::Move),
        (
            rect.center_top() - egui::vec2(0.0, 24.0),
            egui::CursorIcon::Grab,
        ),
    ] {
        event(&mut harness, Event::PointerMoved(at));
        harness.step();
        assert_eq!(
            harness.output().platform_output.cursor_icon,
            expected,
            "at {at}"
        );
    }
}
