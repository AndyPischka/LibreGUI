// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Real LibreOffice integration tests for the Impress dialogs (M4.9–M4.10).

mod common;

use std::collections::HashSet;
use std::f64::consts::PI;
use std::thread;
use std::time::{Duration, Instant};

use common::*;
use editor::ImpressModule;
use eframe::egui::{self, Key, Modifiers, TextureId};
use egui_kittest::kittest::Queryable as _;
use protocol::Object;

/// Every window in these tests is one of Impress.
type Gui<'a> = common::Gui<'a, ImpressModule>;

fn click(harness: &mut Gui<'_>, label: &str) {
    harness.get_by_label(label).click();
    harness.step();
    harness.step();
}

/// Clicks the tab itself, not a same-named command in a group or menu.
fn tab(harness: &mut Gui<'_>, label: &str) {
    harness
        .get_all_by_label(label)
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .expect("ribbon tab")
        .click();
    harness.step();
    harness.step();
}

fn appears(harness: &mut Gui<'_>, label: &str) {
    let start = Instant::now();
    loop {
        harness.step();
        if harness.query_all_by_label(label).next().is_some() {
            harness.step();
            harness.step();
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(30), "no {label}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn replace_text(harness: &mut Gui<'_>, label: &str, value: &str) {
    harness.get_by_label(label).focus();
    harness.step();
    press(harness, Modifiers::COMMAND, Key::A);
    text(harness, value);
    harness.step();
}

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

fn saved_cm(tag: &str, name: &str) -> f64 {
    let value = attribute(tag, name).unwrap_or_else(|| panic!("missing {name} in {tag}"));
    value
        .strip_suffix("cm")
        .unwrap_or_else(|| panic!("{name} is not in cm: {value}"))
        .parse()
        .expect("numeric SVG length")
}

fn assert_saved_cm(tag: &str, name: &str, expected: f64, tolerance: f64) {
    let actual = saved_cm(tag, name);
    assert!(
        (actual - expected).abs() <= tolerance,
        "{name}: saved {actual} cm, expected {expected} cm +/- {tolerance}; {tag}"
    );
}

fn twips_to_cm(value: i32) -> f64 {
    f64::from(value) * 2.54 / 1440.0
}

fn saved_rotation(tag: &str) -> f64 {
    let Some(transform) = attribute(tag, "draw:transform") else {
        return 0.0;
    };
    let Some(start) = transform.find("rotate (") else {
        return 0.0;
    };
    let start = start + "rotate (".len();
    let end = transform[start..].find(')').expect("end of rotation") + start;
    transform[start..end].parse().expect("rotation in radians")
}

fn assert_same_rotation(saved: f64, object: Object) {
    let expected = (f64::from(object.angle) / 100.0).to_radians();
    let difference = (saved - expected + PI).rem_euclid(2.0 * PI) - PI;
    assert!(
        difference.abs() <= 0.02,
        "saved rotation {saved} rad, expected {expected} rad from {} hundredths of a degree",
        object.angle
    );
}

#[test]
fn object_size_ribbon_dialog_changes_only_width() {
    if !installed() {
        return;
    }
    let files = temporary("impress-object-size-dialog");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);

    // Insert and select a real rectangle. The command under test is opened by
    // mouse below, through its contextual ribbon tab and button.
    editor(&mut harness).run("shape-rectangle");
    harness.get_by_label("Dokument").click();
    harness.step();
    run_until(&mut harness, "rectangle selection", |editor| {
        editor.object().is_some_and(|object| object.kind == 33)
    });
    settle(&mut harness);
    run_until(&mut harness, "shape context", |editor| {
        editor.context() == "Draw"
    });

    // Keep the saved SVG frame unrotated: at a right angle ODF quite correctly
    // swaps the serialized width and height. The live and saved rotation are
    // nevertheless compared below to catch an accidental rotation by OK.
    let before = editor(&mut harness)
        .object()
        .expect("rectangle before dialog");

    tab(&mut harness, "Formformat");
    click(&mut harness, "Größe und Position …");
    appears(&mut harness, "Breite:");
    assert!(editor(&mut harness).has_dialog());
    replace_text(&mut harness, "Breite:", "10");
    screenshot(&mut harness, "impress-object-size.png");
    click(&mut harness, "OK");
    assert!(!editor(&mut harness).has_dialog());
    run_until(&mut harness, "ten centimetre width", |editor| {
        editor.object().is_some_and(|object| {
            (f64::from(object.area.width) - 10.0 * 1440.0 / 2.54).abs() <= 2.0
        })
    });
    settle(&mut harness);
    let after = editor(&mut harness)
        .object()
        .expect("rectangle after dialog");
    eprintln!("object before: {before:?}; object after: {after:?}");
    assert!(
        (after.area.x - before.area.x).abs() <= 2,
        "{before:?} -> {after:?}"
    );
    assert!(
        (after.area.y - before.area.y).abs() <= 2,
        "{before:?} -> {after:?}"
    );
    assert!(
        (after.area.height - before.area.height).abs() <= 2,
        "{before:?} -> {after:?}"
    );
    assert_eq!(after.angle, before.angle, "{before:?} -> {after:?}");

    let path = files.join("object-size.odp");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    let shape = start_tag(&saved, "<draw:custom-shape ");
    eprintln!("saved shape: {shape}");
    assert_saved_cm(shape, "svg:width", 10.0, 0.01);
    assert_saved_cm(shape, "svg:x", twips_to_cm(before.area.x), 0.02);
    assert_saved_cm(shape, "svg:y", twips_to_cm(before.area.y), 0.02);
    assert_saved_cm(shape, "svg:height", twips_to_cm(before.area.height), 0.02);
    assert_same_rotation(saved_rotation(shape), before);
}

fn footer_widget<'h>(harness: &'h Gui<'_>, role: egui::Role, what: &str) -> egui_kittest::Node<'h> {
    harness
        .query_all_by(move |node| {
            node.role() == role && node.label().as_deref() == Some("Fußzeile")
        })
        .next()
        .unwrap_or_else(|| panic!("missing {what}"))
}

fn footer_input<'h>(harness: &'h Gui<'_>) -> egui_kittest::Node<'h> {
    footer_widget(harness, egui::Role::TextInput, "footer text input")
}

/// Non-font image textures painted in the root output. Immediate viewports
/// are embedded by kittest, so their meshes are present here as well.
fn image_textures(harness: &Gui<'_>) -> HashSet<TextureId> {
    fn visit(shape: &egui::Shape, textures: &mut HashSet<TextureId>) {
        match shape {
            egui::Shape::Mesh(mesh) => {
                if let TextureId::Managed(id) = mesh.texture_id
                    && id != 0
                {
                    textures.insert(mesh.texture_id);
                }
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    visit(shape, textures);
                }
            }
            _ => {}
        }
    }

    let mut textures = HashSet::new();
    for clipped in &harness.output().shapes {
        visit(&clipped.shape, &mut textures);
    }
    textures
}

#[test]
fn slide_footer_ribbon_dialog_applies_to_all_saved_slides() {
    if !installed() {
        return;
    }
    let files = temporary("impress-footer-dialog");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 2);

    tab(&mut harness, "Einfügen");
    click(&mut harness, "Kopf- und Fußzeile …");
    appears(&mut harness, "Für alle übernehmen");
    assert!(editor(&mut harness).has_dialog());
    let toggle = footer_widget(&harness, egui::Role::CheckBox, "footer checkbox");
    toggle.click();
    harness.step();
    harness.step();
    footer_input(&harness).focus();
    harness.step();
    press(&mut harness, Modifiers::COMMAND, Key::A);
    text(&mut harness, "Test");
    harness.step();
    assert_eq!(footer_input(&harness).value().as_deref(), Some("Test"));
    screenshot(&mut harness, "impress-footer.png");

    click(&mut harness, "Für alle übernehmen");
    assert!(!editor(&mut harness).has_dialog());
    settle(&mut harness);
    run_until(&mut harness, "footer on current slide", |editor| {
        editor.slide_info().is_footer_visible && editor.slide_info().footer_text == "Test"
    });
    editor(&mut harness).refresh_show_info();
    run_until(&mut harness, "footer on both slides", |editor| {
        editor.show_info().len() == 2
            && editor
                .show_info()
                .iter()
                .all(|info| info.is_footer_visible && info.footer_text == "Test")
    });
    eprintln!(
        "footer properties before save: {:?}",
        editor(&mut harness).show_info()
    );

    let path = files.join("footer.odp");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    assert_eq!(saved.matches("<draw:page ").count(), 2, "{saved}");
    assert!(
        saved.contains("Test"),
        "footer missing from saved ODP: {saved}"
    );

    // Reopening proves that both per-slide footer settings survived the save,
    // rather than merely being present in the live document.
    editor(&mut harness).open(path);
    ready_slides(&mut harness, 2);
    settle(&mut harness);
    editor(&mut harness).refresh_show_info();
    run_until(&mut harness, "reopened footers", |editor| {
        editor.show_info().len() == 2
            && editor
                .show_info()
                .iter()
                .all(|info| info.is_footer_visible && info.footer_text == "Test")
    });
    for number in 1..=2 {
        harness.get_by_label(&format!("Folie {number}")).click();
        harness.step();
        run_until(&mut harness, "reopened slide footer", |editor| {
            editor.current_slide() == number as u32 - 1
                && editor.slide_info().is_footer_visible
                && editor.slide_info().footer_text == "Test"
        });
    }
    eprintln!(
        "footer properties after reopen: {:?}",
        editor(&mut harness).show_info()
    );

    // Capture the engine's clean slide-picture path (the slide show), without
    // selection handles, thumbnail chrome, or the dialog over the slide.
    harness.get_by_label("Folie 1").click();
    harness.step();
    run_until(&mut harness, "first slide", |editor| {
        editor.current_slide() == 0
    });
    settle(&mut harness);
    let root_textures = image_textures(&harness);
    press(&mut harness, Modifiers::NONE, Key::F5);
    run_until(&mut harness, "slide show", |editor| {
        editor.showing() && editor.show_position() == Some(0)
    });
    let start = Instant::now();
    loop {
        harness.step();
        if image_textures(&harness)
            .difference(&root_textures)
            .next()
            .is_some()
        {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "timed out waiting for the clean slide picture"
        );
        thread::sleep(Duration::from_millis(10));
    }
    screenshot(&mut harness, "impress-footer-slide.png");
    press(&mut harness, Modifiers::NONE, Key::Escape);
    run_until(&mut harness, "close slide show", |editor| !editor.showing());
}

#[test]
fn footer_fixed_and_automatic_date_and_page_number_survive_reopen() {
    if !installed() {
        return;
    }
    let files = temporary("impress-footer-date-number");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 1);

    editor(&mut harness).run("slide-footer");
    appears(&mut harness, "Für alle übernehmen");
    if !editor(&mut harness).slide_info().is_date_time_visible {
        click(&mut harness, "Datum und Uhrzeit");
    }
    if !editor(&mut harness).slide_info().is_date_time_fixed {
        click(&mut harness, "Fest");
    }
    let date = harness
        .query_all_by(|node| {
            node.role() == egui::Role::TextInput && node.label().as_deref() == Some("Fest")
        })
        .next()
        .expect("fixed date input");
    date.focus();
    harness.step();
    press(&mut harness, Modifiers::COMMAND, Key::A);
    text(&mut harness, "2026-12-27");
    click(&mut harness, "Foliennummer");
    click(&mut harness, "Übernehmen");
    run_until(&mut harness, "fixed date and page number", |editor| {
        let info = editor.slide_info();
        info.is_date_time_visible
            && info.is_date_time_fixed
            && info.date_time_text == "2026-12-27"
            && info.is_page_number_visible
    });

    let fixed = files.join("fixed.odp");
    save(&mut harness, &fixed);
    let saved = xml(&fixed, "content.xml");
    assert!(saved.contains("2026-12-27"), "{saved}");
    assert!(
        saved.contains("presentation:source=\"fixed\"")
            && saved.contains("presentation:display-page-number=\"true\""),
        "{saved}"
    );
    let masters = xml(&fixed, "styles.xml");
    assert!(masters.contains("<text:page-number"), "{masters}");
    editor(&mut harness).open(fixed);
    ready_slides(&mut harness, 1);
    run_until(&mut harness, "reopened fixed date and number", |editor| {
        let info = editor.slide_info();
        info.is_date_time_visible
            && info.is_date_time_fixed
            && info.date_time_text == "2026-12-27"
            && info.is_page_number_visible
    });

    editor(&mut harness).run("slide-footer");
    appears(&mut harness, "Für alle übernehmen");
    click(&mut harness, "Automatisch");
    click(&mut harness, "Übernehmen");
    run_until(&mut harness, "automatic date", |editor| {
        let info = editor.slide_info();
        info.is_date_time_visible && !info.is_date_time_fixed && info.is_page_number_visible
    });
    let automatic = files.join("automatic.odp");
    save(&mut harness, &automatic);
    editor(&mut harness).open(automatic);
    ready_slides(&mut harness, 1);
    run_until(
        &mut harness,
        "reopened automatic date and number",
        |editor| {
            let info = editor.slide_info();
            info.is_date_time_visible && !info.is_date_time_fixed && info.is_page_number_visible
        },
    );
}

#[test]
fn impress_link_dialog_inserts_an_independent_hyperlink_text_field() {
    if !installed() {
        return;
    }
    let files = temporary("impress-link-dialog");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);

    editor(&mut harness).run("link");
    appears(&mut harness, "Adresse:");
    replace_text(&mut harness, "Anzuzeigender Text:", "Example");
    replace_text(&mut harness, "Adresse:", "example.com");
    click(&mut harness, "OK");
    run_until(&mut harness, "hyperlink inserted", |editor| {
        !editor.has_dialog() && editor.is_modified()
    });

    let path = files.join("link.odp");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    assert!(saved.contains("<draw:frame"), "{saved}");
    assert!(saved.contains("<text:a"), "{saved}");
    assert!(
        saved.contains("xlink:href=\"https://example.com\"") && saved.contains("Example"),
        "{saved}"
    );
    editor(&mut harness).open(path.clone());
    ready_slides(&mut harness, 1);
    let reopened = xml(&path, "content.xml");
    assert!(
        reopened.contains("xlink:href=\"https://example.com\"") && reopened.contains("Example"),
        "{reopened}"
    );
}
