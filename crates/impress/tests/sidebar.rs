// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The sidebar decks of presentations.

mod common;

use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use common::*;
use egui_kittest::kittest::Queryable as _;

fn wait_for_label(harness: &mut Gui<'_>, label: &str) {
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
