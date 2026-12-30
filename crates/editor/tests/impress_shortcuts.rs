// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Real keyboard integration for Impress and its embedded show viewports.

mod common;

use common::*;
use editor::ImpressModule;
use eframe::egui::{self, Key, Modifiers};
use egui_kittest::kittest::Queryable as _;

/// Every window in these tests is one of Impress.
type Gui<'a> = common::Gui<'a, ImpressModule>;

fn presentation(harness: &mut Gui<'_>, count: usize) {
    editor(harness).new_presentation();
    ready_slides(harness, 1);
    for number in 2..=count {
        editor(harness).run("slide-new");
        run_until(harness, "new slide", |editor| {
            editor.slides().len() == number && editor.current_slide() == number as u32 - 1
        });
    }
    settle(harness);
}

fn edit_title(harness: &mut Gui<'_>) {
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
}

fn select_slide(harness: &mut Gui<'_>, number: usize) {
    harness.get_by_label(&format!("Folie {number}")).click();
    harness.step();
    run_until(harness, "selected slide", |editor| {
        editor.current_slide() == number as u32 - 1
    });
}

#[test]
fn ctrl_n_opens_another_presentation_not_a_writer_document() {
    if !installed() {
        return;
    }
    let files = temporary("impress-shortcut-new");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 2);
    save(&mut harness, &files.join("before-new.odp"));

    press(&mut harness, Modifiers::COMMAND, Key::N);
    ready_slides(&mut harness, 1);
    run_until(&mut harness, "new presentation context", |editor| {
        editor.context() == "DrawPage" && editor.document_size() == Some((19201, 10801))
    });
    assert_eq!(editor(&mut harness).slides().len(), 1);
    assert_eq!(editor(&mut harness).current_slide(), 0);
}

#[test]
fn german_text_shortcuts_reject_extra_modifiers_before_accepting_the_exact_key() {
    if !installed() {
        return;
    }
    let files = temporary("impress-shortcut-exact");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 1);
    edit_title(&mut harness);
    text(&mut harness, "Abc");
    press(&mut harness, Modifiers::COMMAND, Key::A);
    settle(&mut harness);

    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::U);
    settle(&mut harness);
    eprintln!(
        "after Ctrl+Shift+U: {}",
        editor(&mut harness).command_state("Underline")
    );
    assert_ne!(editor(&mut harness).command_state("Underline"), "true");
    press(&mut harness, Modifiers::COMMAND, Key::U);
    run_until(&mut harness, "exact Ctrl+U underlines", |editor| {
        editor.command_state("Underline") == "true"
    });

    press(&mut harness, Modifiers::COMMAND, Key::B);
    settle(&mut harness);
    eprintln!(
        "after Ctrl+B: {}",
        editor(&mut harness).command_state("Bold")
    );
    assert_ne!(editor(&mut harness).command_state("Bold"), "true");
    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    run_until(&mut harness, "exact Ctrl+Shift+F bolds", |editor| {
        editor.command_state("Bold") == "true"
    });

    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::J);
    settle(&mut harness);
    eprintln!(
        "after Ctrl+Shift+J: {}",
        editor(&mut harness).command_state("JustifyPara")
    );
    assert_ne!(editor(&mut harness).command_state("JustifyPara"), "true");
    press(&mut harness, Modifiers::COMMAND, Key::J);
    run_until(&mut harness, "exact Ctrl+J justifies", |editor| {
        editor.command_state("JustifyPara") == "true"
    });
}

#[test]
fn subscript_superscript_and_logical_plus_respect_the_text_context() {
    if !installed() {
        return;
    }
    let files = temporary("impress-shortcut-plus");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 1);
    edit_title(&mut harness);
    text(&mut harness, "X");
    press(&mut harness, Modifiers::COMMAND, Key::A);
    settle(&mut harness);
    let zoom = editor(&mut harness).zoom();

    press(&mut harness, Modifiers::COMMAND, Key::Equals);
    run_until(&mut harness, "Ctrl+Equals subscripts", |editor| {
        editor.command_state("SubScript") == "true"
    });
    assert_eq!(editor(&mut harness).zoom(), zoom);

    press(
        &mut harness,
        Modifiers::COMMAND | Modifiers::SHIFT,
        Key::Plus,
    );
    run_until(&mut harness, "Ctrl+Shift+Plus superscripts", |editor| {
        editor.command_state("SuperScript") == "true"
    });
    assert_eq!(editor(&mut harness).zoom(), zoom);

    for attempt in 0..3 {
        if editor(&mut harness).cursor().is_none() {
            break;
        }
        press(&mut harness, Modifiers::NONE, Key::Escape);
        settle(&mut harness);
        eprintln!(
            "escape {attempt}: cursor {:?}, object {:?}, context {}",
            editor(&mut harness).cursor(),
            editor(&mut harness).object(),
            editor(&mut harness).context()
        );
    }
    assert!(editor(&mut harness).cursor().is_none());
    press(
        &mut harness,
        Modifiers::COMMAND | Modifiers::SHIFT,
        Key::Plus,
    );
    run_until(
        &mut harness,
        "the same logical plus zooms outside text",
        |editor| editor.zoom() > zoom,
    );
}

#[test]
fn show_ignores_modified_navigation_but_accepts_the_plain_arrow() {
    if !installed() {
        return;
    }
    let files = temporary("impress-shortcut-show");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 2);
    press(&mut harness, Modifiers::NONE, Key::F5);
    run_until(&mut harness, "show starts", |editor| {
        editor.showing() && editor.show_position() == Some(0)
    });

    press(&mut harness, Modifiers::ALT, Key::ArrowRight);
    settle(&mut harness);
    assert!(editor(&mut harness).showing());
    assert_eq!(editor(&mut harness).show_position(), Some(0));
    press(&mut harness, Modifiers::NONE, Key::ArrowRight);
    run_until(&mut harness, "plain arrow advances once", |editor| {
        editor.showing() && editor.show_position() == Some(1)
    });
    press(&mut harness, Modifiers::NONE, Key::Escape);
    run_until(&mut harness, "show closes", |editor| !editor.showing());
}

#[test]
fn presenter_and_show_do_not_process_the_same_embedded_key_twice() {
    if !installed() {
        return;
    }
    let files = temporary("impress-shortcut-presenter");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 2);
    select_slide(&mut harness, 1);
    press(&mut harness, Modifiers::ALT, Key::F5);
    run_until(&mut harness, "presenter starts", |editor| {
        editor.showing() && editor.show_position() == Some(0)
    });

    press(&mut harness, Modifiers::NONE, Key::ArrowRight);
    run_until(&mut harness, "presenter advances once", |editor| {
        editor.showing() && editor.show_position() == Some(1)
    });
    settle(&mut harness);
    assert!(editor(&mut harness).showing());
    assert!(!editor(&mut harness).show_end());
    assert_eq!(editor(&mut harness).show_position(), Some(1));
    press(&mut harness, Modifiers::NONE, Key::Escape);
    run_until(&mut harness, "presenter closes", |editor| !editor.showing());
}

#[test]
fn f1_opens_localized_help_and_escape_closes_it() {
    if !installed() {
        return;
    }
    let files = temporary("impress-shortcut-help");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 1);
    let modified = editor(&mut harness).is_modified();

    press(&mut harness, Modifiers::NONE, Key::F1);
    assert!(harness.query_by_label("LibreGUI-Hilfe").is_some());
    assert!(
        harness
            .query_by_label(
                "Finde Befehle über das Menüband oder die Befehlssuche (Alt+Q). Mit Escape schließt du dieses Hilfefenster."
            )
            .is_some()
    );
    assert_eq!(editor(&mut harness).is_modified(), modified);

    press(&mut harness, Modifiers::NONE, Key::Escape);
    harness.step();
    assert!(harness.query_by_label("LibreGUI-Hilfe").is_none());
    assert_eq!(editor(&mut harness).is_modified(), modified);
}

#[test]
fn ctrl_q_uses_the_unsaved_window_close_guard_and_cancel_preserves_the_presentation() {
    if !installed() {
        return;
    }
    let files = temporary("impress-shortcut-quit");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 1);
    editor(&mut harness).run("slide-new");
    run_until(&mut harness, "dirty presentation", |editor| {
        editor.slides().len() == 2 && editor.is_modified()
    });
    settle(&mut harness);

    press(&mut harness, Modifiers::COMMAND, Key::Q);
    harness.step();
    harness.get_by_label("Abbrechen").click();
    harness.step();
    harness.step();
    assert!(harness.query_by_label("Abbrechen").is_none());
    assert!(editor(&mut harness).is_modified());
    assert_eq!(editor(&mut harness).slides().len(), 2);
}

#[test]
fn f6_and_shift_f6_traverse_visible_panes_in_opposite_directions() {
    if !installed() {
        return;
    }
    let files = temporary("impress-shortcut-panes");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 1);
    harness.get_by_label("Dokument").focus();
    harness.step();
    assert_eq!(editor(&mut harness).focused_pane(), Some("document"));

    for expected in ["thumbnails", "ribbon", "document"] {
        press(&mut harness, Modifiers::NONE, Key::F6);
        assert_eq!(editor(&mut harness).focused_pane(), Some(expected));
    }
    for expected in ["ribbon", "thumbnails", "document"] {
        press(&mut harness, Modifiers::SHIFT, Key::F6);
        assert_eq!(editor(&mut harness).focused_pane(), Some(expected));
    }

    editor(&mut harness).run("view-notes");
    editor(&mut harness).run("animation-pane");
    editor(&mut harness).run("find");
    harness.step();
    settle(&mut harness);
    harness.get_by_label("Dokument").focus();
    harness.step();
    assert_eq!(editor(&mut harness).focused_pane(), Some("document"));
    for expected in [
        "thumbnails",
        "ribbon",
        "notes",
        "animation",
        "navigation",
        "document",
    ] {
        press(&mut harness, Modifiers::NONE, Key::F6);
        assert_eq!(editor(&mut harness).focused_pane(), Some(expected));
    }
    for expected in [
        "navigation",
        "animation",
        "notes",
        "ribbon",
        "thumbnails",
        "document",
    ] {
        press(&mut harness, Modifiers::SHIFT, Key::F6);
        assert_eq!(editor(&mut harness).focused_pane(), Some(expected));
    }
}
