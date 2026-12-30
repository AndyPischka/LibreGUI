// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Dirty speaker notes must follow slide identity across immediate commands.

mod common;

use common::*;
use editor::ImpressModule;
use eframe::egui::{self, Key, Modifiers};
use egui_kittest::kittest::{NodeT as _, Queryable};

/// Every window in these tests is one of Impress.
type Gui<'a> = common::Gui<'a, ImpressModule>;

fn notes_input<'h>(harness: &'h Gui<'_>) -> egui_kittest::Node<'h> {
    harness
        .get_all_by_label("Notizen")
        .find(|node| node.accesskit_node().role() == egui::Role::TextInput)
        .expect("notes text input")
}

fn replace_notes(harness: &mut Gui<'_>, value: &str) {
    notes_input(harness).focus();
    harness.step();
    press(harness, Modifiers::COMMAND, Key::A);
    // One character plus focus and Select All stays below the one-second
    // debounce even with kittest's quarter-second frames.
    assert_eq!(value.chars().count(), 1);
    text(harness, value);
}

fn saved_notes(path: &std::path::Path) -> Vec<String> {
    let saved = xml(path, "content.xml");
    saved
        .split("<draw:page ")
        .skip(1)
        .map(|page| {
            let page = page.split("</draw:page>").next().expect("saved slide");
            page.split_once("<presentation:notes")
                .expect("presentation notes")
                .1
                .split("</presentation:notes>")
                .next()
                .expect("end of notes")
                .to_owned()
        })
        .collect()
}

#[test]
fn dirty_notes_flush_before_new_duplicate_reorder_and_save() {
    if !installed() {
        return;
    }
    let files = temporary("impress-dirty-notes");
    let mut harness = gui_slides(files.join("backups"), "de");
    editor(&mut harness).run("new-presentation");
    ready_slides(&mut harness, 1);
    editor(&mut harness).run("view-notes");
    harness.step();

    replace_notes(&mut harness, "A");
    editor(&mut harness).run("slide-new");
    run_until(&mut harness, "slide created after dirty notes", |editor| {
        editor.slides().len() == 2
            && editor.current_slide() == 1
            && editor.slide_info().notes.is_empty()
    });

    replace_notes(&mut harness, "B");
    editor(&mut harness).run("slide-duplicate");
    run_until(
        &mut harness,
        "slide duplicated after dirty notes",
        |editor| editor.slides().len() == 3,
    );

    harness.get_by_label("Folie 1").click();
    harness.step();
    run_until(&mut harness, "first slide selected", |editor| {
        editor.current_slide() == 0 && editor.slide_info().notes == "A"
    });
    replace_notes(&mut harness, "X");
    editor(&mut harness).run("slide-last");
    run_until(&mut harness, "dirty slide moved to end", |editor| {
        editor.current_slide() == 2 && editor.slide_info().notes == "X"
    });

    let path = files.join("notes.odp");
    save(&mut harness, &path);
    let notes = saved_notes(&path);
    assert_eq!(notes.len(), 3, "{notes:?}");
    assert!(notes[0].contains("B"), "{notes:?}");
    assert!(notes[1].contains("B"), "{notes:?}");
    assert!(notes[2].contains("X"), "{notes:?}");
    assert!(!notes.iter().any(|notes| notes.contains("A")), "{notes:?}");

    // Save is another implicit barrier: do not wait for the debounce here.
    replace_notes(&mut harness, "Z");
    let immediate = files.join("immediate.odp");
    save(&mut harness, &immediate);
    let notes = saved_notes(&immediate);
    assert!(notes[2].contains("Z"), "{notes:?}");
}
