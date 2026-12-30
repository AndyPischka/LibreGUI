// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Impress comments and search, against a real LibreOffice.

mod common;

use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use common::*;
use editor::ImpressModule;
use eframe::egui::{self, Key, Modifiers};
use egui_kittest::kittest::Queryable;

/// Every window in these tests is one of Impress.
type Gui<'a> = common::Gui<'a, ImpressModule>;

const WIDTH: f32 = 1400.0;

fn presentation<'a>(name: &str) -> (PathBuf, Gui<'a>) {
    let files = temporary(name);
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(WIDTH, 760.0));
    editor(&mut harness).run("new-presentation");
    ready_slides(&mut harness, 1);
    (files, harness)
}

/// Steps until the user interface shows something with this name.
fn appears(harness: &mut Gui<'_>, label: &str) {
    for _ in 0..600 {
        harness.step();
        if harness.query_all_by_label(label).next().is_some() {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("no {label}");
}

/// Selects a slide through its thumbnail and waits for LibreOffice's reply.
fn show_slide(harness: &mut Gui<'_>, slide: u32) {
    let label = format!("Folie {}", slide + 1);
    harness.get_by_label(&label).click();
    harness.step();
    run_until(harness, "slide selection", |editor| {
        editor.current_slide() == slide
    });
    settle(harness);
}

/// Focuses the document without clicking a shape, then edits its title.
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
    settle(harness);
    text(harness, title);
    run_until(harness, "slide title", |editor| editor.is_modified());
    settle(harness);
}

fn comment_is_present(harness: &mut Gui<'_>, expected: &str) {
    run_until(harness, "slide comment", |editor| {
        editor.current_slide() == 1
            && editor.comments().len() == 1
            && editor.comments()[0].text() == expected
    });
}

#[test]
fn a_comment_belongs_to_slide_two_and_survives_reopening() {
    if !installed() {
        return;
    }
    const COMMENT: &str = "Only on the second slide";

    let (files, mut harness) = presentation("impress-comment");
    editor(&mut harness).run("slide-new");
    run_until(&mut harness, "second slide", |editor| {
        editor.slides().len() == 2 && editor.current_slide() == 1
    });
    settle(&mut harness);

    // Use the same comment balloon and Post button as the ribbon command.
    editor(&mut harness).run("comment");
    appears(&mut harness, "Kommentartext");
    harness.get_by_label("Kommentartext").focus();
    harness.step();
    text(&mut harness, COMMENT);
    harness.get_by_label("Senden").click();
    harness.step();
    comment_is_present(&mut harness, COMMENT);

    show_slide(&mut harness, 0);
    assert!(editor(&mut harness).comments().is_empty());
    show_slide(&mut harness, 1);
    comment_is_present(&mut harness, COMMENT);
    show_slide(&mut harness, 0);
    assert!(editor(&mut harness).comments().is_empty());
    show_slide(&mut harness, 1);
    comment_is_present(&mut harness, COMMENT);

    let path = files.join("comment.odp");
    save(&mut harness, &path);
    assert!(xml(&path, "content.xml").contains(COMMENT));

    editor(&mut harness).open(path);
    ready_slides(&mut harness, 2);
    show_slide(&mut harness, 1);
    comment_is_present(&mut harness, COMMENT);
    show_slide(&mut harness, 0);
    assert!(editor(&mut harness).comments().is_empty());
    show_slide(&mut harness, 1);
    comment_is_present(&mut harness, COMMENT);
}

#[test]
fn find_moves_from_slide_one_to_the_slide_containing_the_text() {
    if !installed() {
        return;
    }
    const FIRST: &str = "First slide unique alpha marker";
    const SECOND: &str = "Second slide unique zebra marker";

    let (_files, mut harness) = presentation("impress-search");
    write_title(&mut harness, FIRST);
    editor(&mut harness).run("slide-new");
    run_until(&mut harness, "second slide", |editor| {
        editor.slides().len() == 2 && editor.current_slide() == 1
    });
    write_title(&mut harness, SECOND);
    show_slide(&mut harness, 0);

    press(&mut harness, Modifiers::COMMAND, Key::F);
    appears(&mut harness, "Suchen in diesem Dokument");
    harness.get_by_label("Suchen in diesem Dokument").focus();
    harness.step();
    text(&mut harness, SECOND);
    press(&mut harness, Modifiers::NONE, Key::Enter);

    run_until(&mut harness, "search result on slide two", |editor| {
        editor.current_slide() == 1
    });
    assert_eq!(editor(&mut harness).current_slide(), 1);
    assert_eq!(editor(&mut harness).not_found(), None);
}

#[test]
fn shift_f4_repeats_the_complete_search_after_the_pane_is_closed() {
    if !installed() {
        return;
    }
    const MARKER: &str = "Repeated CaseSensitive marker";

    let (_files, mut harness) = presentation("impress-search-repeat");
    write_title(&mut harness, "No marker on the first slide");
    for slide in 1..=2 {
        editor(&mut harness).run("slide-new");
        run_until(&mut harness, "slide for repeated search", |editor| {
            editor.slides().len() == slide + 1 && editor.current_slide() == slide as u32
        });
        write_title(&mut harness, MARKER);
    }
    show_slide(&mut harness, 0);

    press(&mut harness, Modifiers::COMMAND, Key::F);
    appears(&mut harness, "Suchen in diesem Dokument");
    harness.get_by_label("Suchen in diesem Dokument").focus();
    harness.step();
    text(&mut harness, MARKER);
    // Match-case is part of the saved command, not just the visible text.
    harness
        .get_by_label("Groß-/Kleinschreibung beachten")
        .click();
    harness.step();
    harness.get_by_label("Suchen in diesem Dokument").focus();
    harness.step();
    press(&mut harness, Modifiers::NONE, Key::Enter);
    run_until(&mut harness, "first repeated search result", |editor| {
        editor.current_slide() == 1
    });

    // Changing the visible field must not change the remembered command.
    harness.get_by_label("Suchen in diesem Dokument").focus();
    harness.step();
    press(&mut harness, Modifiers::COMMAND, Key::A);
    text(&mut harness, "a different visible query");
    editor(&mut harness).run("navigation");
    harness.step();
    press(&mut harness, Modifiers::SHIFT, Key::F4);
    run_until(&mut harness, "repeated search result", |editor| {
        editor.current_slide() == 2
    });
    assert_eq!(editor(&mut harness).not_found(), None);
}
