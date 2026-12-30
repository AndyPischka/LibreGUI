// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The sidebar, with the panel of the extension in `testdata/sidebar-extension`.

mod common;

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use common::*;
use egui_kittest::kittest::Queryable as _;

/// Packs the test extension into `store`, where engines take it from.
fn pack(store: &Path) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/sidebar-extension");
    fs::create_dir_all(store).unwrap();
    let file = fs::File::create(store.join("test.oxt")).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    for name in [
        "META-INF/manifest.xml",
        "description.xml",
        "LICENSE.txt",
        "Sidebar.xcu",
        "Factories.xcu",
        "panel.py",
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&fs::read(source.join(name)).unwrap())
            .unwrap();
    }
    zip.finish().unwrap();
}

fn wait_for_label<M: editor::Module>(harness: &mut Gui<'_, M>, label: &str) {
    let start = Instant::now();
    while harness.query_by_label(label).is_none() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "no '{label}' on screen"
        );
        harness.step();
        thread::sleep(Duration::from_millis(20));
    }
}

/// A new document of an editor whose engines know the test extension.
fn document_with_extension<'a>(name: &str) -> (PathBuf, Gui<'a>) {
    let data = temporary(&format!("{name}-data"));
    // SAFETY: tests run one at a time, and no engine of this test runs yet.
    unsafe { std::env::set_var("LIBREGUI_DATA", &data) };
    pack(&data.join("extensions"));
    let (_files, harness) = new_document(name, "en", 1280.0);
    (data, harness)
}

/// Lets the editor run until the style at the cursor is `style`.
fn wait_for_style(harness: &mut Gui<'_>, style: &str) {
    run_until(harness, style, |e| e.command_state("StyleApply") == style);
}

#[test]
fn styles_and_navigator_show_and_change_the_document() {
    if !installed() {
        return;
    }
    let (_data, mut harness) = document_with_extension("sidebar-styles");
    editor(&mut harness).open_deck(Some("styles"));
    wait_for_label(&mut harness, "Block Quotation");
    harness.get_by_label("Block Quotation").click();
    wait_for_style(&mut harness, "Block Quotation");

    editor(&mut harness).run("style-heading1");
    wait_for_style(&mut harness, "Heading 1");
    text(&mut harness, "Chapter");
    editor(&mut harness).open_deck(Some("navigator"));
    wait_for_label(&mut harness, "Headings (1)");
    screenshot(&mut harness, "sidebar-navigator.png");
    assert!(harness.query_by_label("Chapter").is_some());
}

#[test]
fn extension_manager_lists_and_disables() {
    if !installed() {
        return;
    }
    let (data, mut harness) = document_with_extension("sidebar-manager");
    editor(&mut harness).run("extensions");
    wait_for_label(&mut harness, "LibreGUI test panel");
    // The window centres itself once its size is known.
    for _ in 0..4 {
        harness.step();
    }
    harness.get_by_label("LibreGUI test panel").click();
    harness.step();
    harness.step();
    screenshot(&mut harness, "extension-manager.png");
    harness.get_by_label("Disable").click();
    harness.step();
    harness.step();
    assert!(data.join("extensions/test.oxt.off").exists());

    // The engine that starts anew no longer brings the deck.
    harness.get_by_label("Restart Now").click();
    ready(&mut harness);
    editor(&mut harness).open_deck(Some("extension:org.libregui.test.deck"));
    for _ in 0..150 {
        harness.step();
        thread::sleep(Duration::from_millis(20));
    }
    assert!(harness.query_by_label("Count: 0").is_none());
}

#[test]
fn panel_of_an_extension_is_shown_and_operated() {
    if !installed() {
        return;
    }
    let (_data, mut harness) = document_with_extension("sidebar");
    editor(&mut harness).open_deck(Some("extension:org.libregui.test.deck"));
    wait_for_label(&mut harness, "Count: 0");

    harness.get_by_label("Count").click();
    wait_for_label(&mut harness, "Count: 1");

    harness.get_by_value("One").click();
    harness.step();
    harness.step();
    screenshot(&mut harness, "sidebar-extension-list.png");
    harness.get_by_label("Two").click();
    wait_for_label(&mut harness, "Selected: Two");

    screenshot(&mut harness, "sidebar-extension.png");

    // A dialog nobody would see is closed, and the deck says so.
    harness.get_by_label("Dialog").click();
    wait_for_label(
        &mut harness,
        "The extension’s dialog “Test dialog” cannot be shown here yet and was closed.",
    );
    screenshot(&mut harness, "extension-dialog.png");
    harness.get_by_label("Count").click();
    wait_for_label(&mut harness, "Count: 2");

    editor(&mut harness).open_deck(Some("properties"));
    harness.step();
    harness.step();
    assert!(harness.query_by_label("Count: 1").is_none());
    harness.get_by_label("Close sidebar").click();
    harness.step();
    harness.step();
    assert!(harness.query_by_label("Close sidebar").is_none());
}

#[test]
fn a_picture_of_the_gallery_is_inserted() {
    if !installed() {
        return;
    }
    let (_data, mut harness) = document_with_extension("sidebar-gallery");
    editor(&mut harness).open_deck(Some("gallery"));
    run_until(&mut harness, "pictures", |e| !e.gallery_titles().is_empty());
    harness.step();
    screenshot(&mut harness, "sidebar-gallery.png");
    assert!(!editor(&mut harness).is_modified());
    let first = editor(&mut harness).gallery_titles().remove(0);
    harness.get_all_by_label(&first).next().unwrap().click();
    run_until(&mut harness, "inserted picture", |e| e.is_modified());
}

#[test]
fn a_transition_is_chosen_in_its_deck() {
    if !installed() {
        return;
    }
    let data = temporary("sidebar-transitions-data");
    // SAFETY: tests run one at a time, and no engine of this test runs yet.
    unsafe { std::env::set_var("LIBREGUI_DATA", &data) };
    let mut harness = gui_slides(data.join("backups"), "en");
    editor(&mut harness).run("new-presentation");
    ready_slides(&mut harness, 1);
    editor(&mut harness).open_deck(Some("transitions"));
    wait_for_label(&mut harness, "Through Black");
    screenshot(&mut harness, "sidebar-transitions.png");
    harness.get_by_label("Fade").click();
    run_until(&mut harness, "transition", |e| {
        e.slide_info().transition_type == 37
    });
}

#[test]
fn a_master_slide_is_applied_and_taken_back() {
    if !installed() {
        return;
    }
    let data = temporary("sidebar-masters-data");
    // SAFETY: tests run one at a time, and no engine of this test runs yet.
    unsafe { std::env::set_var("LIBREGUI_DATA", &data) };
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/two-masters.fodp");
    let path = data.join("masters.fodp");
    fs::create_dir_all(&data).unwrap();
    fs::copy(source, &path).unwrap();
    let mut harness = gui_slides(data.join("backups"), "en");
    editor(&mut harness).open(path.clone());
    ready_slides(&mut harness, 2);
    editor(&mut harness).open_deck(Some("masters"));
    wait_for_label(&mut harness, "Second");
    screenshot(&mut harness, "sidebar-masters.png");
    harness.get_by_label("Second").click();
    run_until(&mut harness, "new master", |e| e.is_modified());
    settle(&mut harness);
    let path = data.join("saved.odp");
    save(&mut harness, &path);
    let second = |path: &Path| {
        xml(path, "content.xml")
            .matches("draw:master-page-name=\"Second\"")
            .count()
    };
    assert_eq!(second(&path), 2);

    editor(&mut harness).run("undo");
    run_until(&mut harness, "undone", |e| e.is_modified());
    settle(&mut harness);
    save(&mut harness, &path);
    assert_eq!(second(&path), 1);
}
