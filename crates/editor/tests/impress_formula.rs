// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Real embedded LibreOffice Math integration through the app-owned editor.

mod common;

use std::fs;
use std::io::Read as _;
use std::path::Path;

use common::*;
use editor::ImpressModule;
use eframe::egui::{self, Key, Modifiers};
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// Every window in these tests is one of Impress.
type Gui<'a> = common::Gui<'a, ImpressModule>;

fn formula_input<'h>(harness: &'h Gui<'_>) -> egui_kittest::Node<'h> {
    harness.get_by_label("StarMath-Quelltext")
}

fn replace_source(harness: &mut Gui<'_>, source: &str) {
    formula_input(harness).focus();
    harness.step();
    press(harness, Modifiers::COMMAND, Key::A);
    text(harness, source);
    harness.step();
    harness.step();
}

fn open_formula(harness: &mut Gui<'_>, expected: &str) {
    press(harness, Modifiers::ALT, Key::Equals);
    run_until(harness, "formula source dialog", |editor| {
        editor.formula_source() == Some(expected) && editor.has_dialog()
    });
    // AccessKit needs the frames after the dialog becomes visible.
    harness.step();
    harness.step();
}

fn submit_formula(harness: &mut Gui<'_>) {
    harness.get_by_label("OK").click();
    run_until(harness, "formula read-back", |editor| {
        !editor.has_dialog() && editor.object().is_some_and(|object| object.kind == 23)
    });
    settle(harness);
}

fn select_formula(harness: &mut Gui<'_>) {
    press(harness, Modifiers::NONE, Key::Tab);
    run_until(harness, "selected Math OLE object", |editor| {
        editor.object().is_some_and(|object| object.kind == 23)
    });
}

/// ODP stores Math in its embedded object rather than in the slide XML.
fn math_xml(path: &Path) -> String {
    let mut archive = zip::ZipArchive::new(fs::File::open(path).expect("saved ODP"))
        .expect("readable ODP archive");
    let names: Vec<String> = (0..archive.len())
        .filter_map(|index| {
            archive
                .by_index(index)
                .ok()
                .map(|member| member.name().to_owned())
        })
        .collect();
    for name in names {
        if !name.ends_with("content.xml") {
            continue;
        }
        let mut xml = String::new();
        archive
            .by_name(&name)
            .expect("embedded content.xml")
            .read_to_string(&mut xml)
            .expect("embedded Math XML");
        if xml.contains("StarMath 5.0") {
            return xml;
        }
    }
    panic!("no embedded StarMath document in {path:?}");
}

#[test]
fn formula_shortcut_insert_edit_save_and_reopen_real_math() {
    if !installed() {
        return;
    }
    let files = temporary("impress-formula");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    editor(&mut harness).new_presentation();
    ready_slides(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);
    let path = files.join("formula.odp");
    save(&mut harness, &path);

    // The physical shortcut opens the app-owned dialog. Structurally incomplete
    // source stays local, preserves the text, disables OK and never reaches UNO.
    open_formula(&mut harness, "x^2");
    replace_source(&mut harness, "{a + b");
    assert_eq!(editor(&mut harness).formula_source(), Some("{a + b"));
    assert!(harness.get_by_label("OK").accesskit_node().is_disabled());
    assert!(
        harness
            .query_by_label(
                "Die Formel ist unvollständig. Prüfen Sie Klammern, Anführungszeichen und Operatoren.",
            )
            .is_some()
    );
    press(&mut harness, Modifiers::NONE, Key::Enter);
    assert_eq!(
        editor(&mut harness).formula_source(),
        Some("{a + b\n"),
        "Enter is a newline in the multiline editor, not OK"
    );
    assert!(editor(&mut harness).has_dialog());
    harness.get_by_label("Abbrechen").click();
    harness.step();
    harness.step();
    assert!(!editor(&mut harness).has_dialog());
    assert!(!editor(&mut harness).is_modified());
    assert!(editor(&mut harness).object().is_none());

    // Insert a genuine Math OLE object, not text or a picture substitute.
    open_formula(&mut harness, "x^2");
    let first = "x^2 + y^2 = z^2";
    replace_source(&mut harness, first);
    assert!(!harness.get_by_label("OK").accesskit_node().is_disabled());
    submit_formula(&mut harness);
    let inserted = editor(&mut harness).object().expect("inserted formula");
    assert_eq!(inserted.kind, 23);
    assert!(inserted.area.width > 0 && inserted.area.height > 0);
    assert!(inserted.area.x > 0 && inserted.area.y > 0);
    assert!(editor(&mut harness).is_modified());

    // Insertion is one container undo step, not a property change without undo.
    press(&mut harness, Modifiers::COMMAND, Key::Z);
    settle(&mut harness);
    save(&mut harness, &path);
    assert!(!xml(&path, "content.xml").contains("<draw:object"));
    press(&mut harness, Modifiers::COMMAND, Key::Y);
    settle(&mut harness);
    save(&mut harness, &path);
    let saved = math_xml(&path);
    assert!(saved.contains("<math"), "{saved}");
    assert!(
        saved.contains(&format!(
            "<annotation encoding=\"StarMath 5.0\">{first}</annotation>"
        )),
        "{saved}"
    );

    // Reopen, rediscover the session-scoped object by selection, and edit its
    // exact StarMath source through the same physical shortcut.
    editor(&mut harness).open(path.clone());
    ready_slides(&mut harness, 1);
    select_formula(&mut harness);
    open_formula(&mut harness, first);
    let second = "a over b";
    replace_source(&mut harness, second);
    submit_formula(&mut harness);

    // Editing the source is also exactly one undo/redo step and never removes
    // the containing OLE object.
    press(&mut harness, Modifiers::COMMAND, Key::Z);
    settle(&mut harness);
    save(&mut harness, &path);
    let undone = math_xml(&path);
    assert!(
        undone.contains(&format!(
            "<annotation encoding=\"StarMath 5.0\">{first}</annotation>"
        )),
        "{undone}"
    );
    press(&mut harness, Modifiers::COMMAND, Key::Y);
    settle(&mut harness);
    save(&mut harness, &path);
    let edited = math_xml(&path);
    assert!(edited.contains("<mfrac>"), "{edited}");
    assert!(
        edited.contains(&format!(
            "<annotation encoding=\"StarMath 5.0\">{second}</annotation>"
        )),
        "{edited}"
    );
    assert!(!edited.contains(&format!(">{first}</annotation>")));

    editor(&mut harness).open(path.clone());
    ready_slides(&mut harness, 1);
    select_formula(&mut harness);
    let area = editor(&mut harness)
        .object()
        .expect("reopened formula")
        .area;
    // Math's natural a-over-b visual area is 178 × 569 Twips at 5 cm / 5 cm.
    // These values catch both the old non-uniform scaling and an empty 8 × 3 cm
    // frame, while allowing serialization rounding. The size follows the fonts
    // of the system: on Linux it is 239 × 599.
    let (dx, dy) = if cfg!(windows) { (3, 3) } else { (80, 50) };
    assert!((area.x - 2835).abs() <= 2, "{area:?}");
    assert!((area.y - 2835).abs() <= 2, "{area:?}");
    assert!((area.width - 178).abs() <= dx, "{area:?}");
    assert!((area.height - 569).abs() <= dy, "{area:?}");
    open_formula(&mut harness, second);
    harness.get_by_label("Abbrechen").click();
    harness.step();
    harness.step();
    assert!(!editor(&mut harness).has_dialog());
    assert!(!editor(&mut harness).is_modified());
    press(&mut harness, Modifiers::NONE, Key::Escape);
    run_until(&mut harness, "deselected formula", |editor| {
        editor.object().is_none()
    });
    settle(&mut harness);
    screenshot(&mut harness, "impress-formula.png");
}

#[test]
fn formula_pptx_export_has_omml_and_reimport_limit_is_explicit() {
    if !installed() {
        return;
    }
    let files = temporary("impress-formula-pptx");
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(1400.0, 900.0));
    editor(&mut harness).new_presentation();
    ready_slides(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);

    open_formula(&mut harness, "x^2");
    let first = "x^2 + y^2 = z^2";
    replace_source(&mut harness, first);
    submit_formula(&mut harness);
    let path = files.join("formula.pptx");
    save(&mut harness, &path);
    let mut archive =
        zip::ZipArchive::new(fs::File::open(&path).expect("saved PPTX")).expect("readable PPTX");
    let names: Vec<String> = (0..archive.len())
        .filter_map(|index| {
            archive
                .by_index(index)
                .ok()
                .map(|member| member.name().to_owned())
        })
        .collect();
    let slide = xml(&path, "ppt/slides/slide1.xml");
    assert!(slide.contains("<m:oMath"), "{slide}");
    assert!(slide.contains("<m:sSup>"), "{slide}");
    for variable in [">x<", ">y<", ">z<"] {
        assert!(slide.contains(variable), "missing {variable}: {slide}");
    }
    assert!(
        names.iter().any(|name| name.ends_with(".emf")),
        "missing visual fallback: {names:?}"
    );

    editor(&mut harness).open(path.clone());
    ready_slides(&mut harness, 1);
    press(&mut harness, Modifiers::NONE, Key::Tab);
    settle(&mut harness);
    let imported = editor(&mut harness).object().expect("reimported equation");
    // LibreOffice 26.8.4 imports the OMML/EMF AlternateContent as a custom
    // shape, not as an editable Math OLE object. The native PowerPoint export
    // is proven above; do not claim an editable LibreOffice PPTX roundtrip.
    assert_eq!(imported.kind, 33, "{imported:?}");
    assert!(!editor(&mut harness).is_modified());
}
