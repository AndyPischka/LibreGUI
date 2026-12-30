// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The window against a real LibreOffice.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use ::common::programs::{Program, Start};
use common::*;
use eframe::egui::{Event, Key, Modifiers, PointerButton, pos2, vec2};
use egui_kittest::kittest::Queryable as _;

/// LibreOffice runs a command later than a click that follows it.
#[test]
fn a_click_does_not_overtake_a_command() {
    if !installed() {
        return;
    }
    let (_, mut harness) = new_document("click-after-command", "de");
    let harness = &mut harness;
    let at = editor(harness).cell_rect(1, 1).center();
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    event(harness, Event::PointerMoved(at));
    for round in 0..8 {
        put(harness, "B3", "=B2*2");
        // Both reach LibreOffice in one go, as on a busy computer.
        editor(harness).go_to("B3");
        harness.event(button(true));
        harness.step();
        harness.event(button(false));
        harness.step();
        settle(harness);
        assert_eq!(editor(harness).address(), "B2", "round {round}");
    }
}

#[test]
fn typing_selecting_and_saving() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("typing", "de");
    let harness = &mut harness;
    assert_eq!(editor(harness).address(), "A1");
    assert_eq!(editor(harness).sheet_names(), ["Tabelle1"]);

    // By mouse and keyboard, into the cell that was clicked.
    let at = editor(harness).cell_rect(1, 1).center();
    click(harness, at);
    run_until(harness, "click", |e| e.address() == "B2");
    text(harness, "12,5");
    press(harness, Modifiers::NONE, Key::Enter);
    run_until(harness, "next cell", |e| e.address() == "B3");
    expect(harness, "B2", "12,5");
    put(harness, "B3", "=B2*2");
    expect(harness, "B3", "=B2*2");
    assert!(editor(harness).is_modified());

    let (from, to) = {
        let editor = editor(harness);
        (
            editor.cell_rect(1, 1).center(),
            editor.cell_rect(3, 5).center(),
        )
    };
    drag(harness, from, to);
    run_until(harness, "dragging", |e| e.address() == "B2:D6");
    settle(harness);
    screenshot(harness, "calc-typing.png");

    let path = files.join("a.ods");
    save(harness, &path);
    assert!(xml(&path, "content.xml").contains("office:value=\"25\""));
    let path = files.join("a.xlsx");
    save(harness, &path);
    assert!(xml(&path, "xl/worksheets/sheet1.xml").contains("B2*2"));

    editor(harness).open(files.join("a.ods"));
    run_until(harness, "opening", |e| {
        e.is_complete() && e.path().is_some_and(|p| p.ends_with("a.ods"))
    });
    expect(harness, "B3", "=B2*2");
}

#[test]
fn sheets() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = new_document("sheets", "de");
    let harness = &mut harness;
    put(harness, "A1", "eins");
    run(harness, "insert-sheet");
    run_until(harness, "new sheet", |e| {
        e.sheet_names() == ["Tabelle1", "Tabelle2"] && e.active_sheet() == 1
    });
    put(harness, "A1", "zwei");
    press(harness, Modifiers::COMMAND, Key::PageUp);
    run_until(harness, "first sheet", |e| e.active_sheet() == 0);
    expect(harness, "A1", "eins");
    press(harness, Modifiers::COMMAND, Key::PageDown);
    run_until(harness, "second sheet", |e| e.active_sheet() == 1);
    expect(harness, "A1", "zwei");
}

#[test]
fn formatting() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = new_document("formatting", "de");
    let harness = &mut harness;
    put(harness, "A1", "1234,5");
    go(harness, "A1");
    // Ctrl+Shift+F is bold in German.
    press(harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    state_is(harness, "Bold", "true");
    run(harness, "align-center");
    state_is(harness, "AlignHorizontalCenter", "true");
    run(harness, "wrap-text");
    state_is(harness, "WrapText", "true");
    for id in [
        "border-thick",
        "number-thousands",
        "number-currency",
        "decimals-more",
    ] {
        run(harness, id);
        assert_eq!(editor(harness).notice(), None, "{id}");
    }
    run(harness, "format-cells");
    run_until(harness, "dialog", |e| e.has_dialog());
    settle(harness);
    screenshot(harness, "calc-format-cells.png");
    press(harness, Modifiers::NONE, Key::Escape);
    run_until(harness, "closed", |e| !e.has_dialog());
}

/// Runs every command whose place in the table leaves this rest divided by
/// three, in parts so that they run side by side. None may be refused by
/// LibreOffice or fail in the helper.
fn commands_run(rest: usize) {
    if !installed() {
        return;
    }
    let (_files, mut harness) = new_document(&format!("commands{rest}"), "en");
    let harness = &mut harness;
    editor(harness).paste_text("Name\tCount\nb;c\t2\na\t1\n");
    settle(harness);
    expect(harness, "B3", "1");
    // These open a dialog of the system or need something in the clipboard.
    const FILES: [&str; 7] = [
        "new",
        "open",
        "save",
        "save-as",
        "export-pdf",
        "close-document",
        "paste",
    ];
    let mut wrong = Vec::new();
    for (place, id) in calc::command_ids().enumerate() {
        if FILES.contains(&id) || place % 3 != rest {
            continue;
        }
        let mut cell = "A2";
        if id.starts_with("auto-") {
            // These need numbers above the cell.
            go(harness, "F1");
            editor(harness).paste_text("1\n2\n");
            settle(harness);
            cell = "F3";
        }
        go(harness, cell);
        run(harness, id);
        if let Some(notice) = editor(harness).take_notice() {
            wrong.push(format!("{id}: {notice}"));
        }
        if editor(harness).has_dialog() {
            press(harness, Modifiers::NONE, Key::Escape);
            run_until(harness, "closed", |e| !e.has_dialog());
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn commands_run_first_part() {
    commands_run(0);
}

#[test]
fn commands_run_second_part() {
    commands_run(1);
}

#[test]
fn commands_run_third_part() {
    commands_run(2);
}

#[test]
fn filtering() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("filter", "de");
    let harness = &mut harness;
    editor(harness).paste_text("Name\nb\na\nb\n");
    settle(harness);
    go(harness, "A1");
    run(harness, "filter");
    // The button at the lower right corner of the header.
    let at = editor(harness).cell_rect(0, 0).right_bottom() - vec2(6.0, 6.0);
    click(harness, at);
    settle(harness);
    screenshot(harness, "calc-filter-list.png");
    click_label(harness, "b");
    click_label(harness, "OK");
    settle(harness);
    assert_eq!(editor(harness).notice(), None);
    screenshot(harness, "calc-filter.png");
    let path = files.join("filter.ods");
    save(harness, &path);
    let xml = xml(&path, "content.xml");
    assert!(xml.contains("table:visibility=\"filter\""), "{xml}");
}

#[test]
fn filling_and_resizing() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = new_document("fill", "de");
    let harness = &mut harness;
    editor(harness).paste_text("1\n2\n");
    settle(harness);
    go(harness, "A1:A2");
    settle(harness);
    let (from, to) = {
        let editor = editor(harness);
        (
            editor.cell_rect(0, 1).right_bottom(),
            editor.cell_rect(0, 4).center(),
        )
    };
    drag(harness, from, to);
    settle(harness);
    assert_eq!(editor(harness).notice(), None);
    expect(harness, "A5", "5");

    let before = editor(harness).cell_rect(1, 0);
    let edge = pos2(before.right(), before.top() - 10.0);
    drag(harness, edge, edge + vec2(40.0, 0.0));
    settle(harness);
    let after = editor(harness).cell_rect(1, 0);
    assert!(
        (after.width() - before.width() - 40.0).abs() < 1.5,
        "{after:?}"
    );
}

#[test]
fn dialogs() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("dialogs", "de");
    let harness = &mut harness;
    put(harness, "B2", "Text");
    go(harness, "B2");
    run(harness, "note");
    run_until(harness, "dialog", |e| e.has_dialog());
    settle(harness);
    text(harness, "Hinweis");
    click_label(harness, "OK");
    settle(harness);
    assert_eq!(editor(harness).notice(), None);

    run(harness, "define-name");
    run_until(harness, "dialog", |e| e.has_dialog());
    settle(harness);
    text(harness, "Kosten");
    screenshot(harness, "calc-name.png");
    click_label(harness, "OK");
    settle(harness);
    assert_eq!(editor(harness).notice(), None);

    run(harness, "validation");
    run_until(harness, "dialog", |e| e.has_dialog());
    settle(harness);
    screenshot(harness, "calc-validation.png");
    press(harness, Modifiers::NONE, Key::Escape);

    go(harness, "C3");
    run(harness, "freeze-panes");
    settle(harness);
    screenshot(harness, "calc-frozen.png");
    state_is(harness, "FreezePanesRow", "2 / 0");

    let path = files.join("dialogs.ods");
    save(harness, &path);
    let xml = xml(&path, "content.xml");
    assert!(xml.contains("Hinweis"));
    assert!(xml.contains("table:name=\"Kosten\""));
}

/// The engine is killed; the window starts it again with the backup.
#[test]
fn the_engine_may_crash() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = new_document("crash", "de");
    let harness = &mut harness;
    put(harness, "A1", "wichtig");
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(3) {
        settle(harness);
    }
    editor(harness).kill_engine();
    run_until(harness, "restart", |e| {
        e.notice().is_some() && e.is_complete()
    });
    expect(harness, "A1", "wichtig");
    assert!(editor(harness).is_modified());
}

/// Fails on Windows with display scaling if LibreOffice is not told 96 DPI:
/// the typed text then appears cells away.
#[test]
fn typed_text_appears_in_its_cell() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = new_document("typing", "de");
    let harness = &mut harness;
    go(harness, "H20");
    let cell = editor(harness).cell_rect(7, 19).shrink(3.0);
    text(harness, "12345");
    settle(harness);
    screenshot(harness, "calc-typing.png");

    let image = harness.render().expect("render");
    let dark = |from: f32, to: f32| {
        (from as u32..to as u32)
            .flat_map(|x| (cell.top() as u32..cell.bottom() as u32).map(move |y| (x, y)))
            .filter(|&(x, y)| image.get_pixel(x, y).0[..3].iter().all(|&c| c < 100))
            .count()
    };
    let third = cell.width() / 3.0;
    // Numbers are aligned to the right.
    assert!(dark(cell.right() - third * 2.0, cell.right()) > 20);
    assert_eq!(dark(cell.left(), cell.left() + third / 2.0), 0);
}

/// LibreOffice does not draw grid lines up to the edge of what it paints, which
/// must not show where two tiles meet.
#[test]
fn grid_lines_have_no_gaps() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = new_document("gaps", "de");
    let harness = &mut harness;
    // Lines now cross tile edges between other lines in both directions.
    run(harness, "zoom-in");
    // Away from the selection, whose handle has a white edge.
    let first = editor(harness).cell_rect(2, 1);
    let last = editor(harness).cell_rect(9, 19);
    screenshot(harness, "calc-grid.png");

    let image = harness.render().expect("render");
    let white = |x: f32, y: f32| image.get_pixel(x as u32, y as u32).0[..3] == [255; 3];
    let down = (first.top() as u32..last.bottom() as u32)
        .filter(|&y| white(first.right() - 1.0, y as f32))
        .collect::<Vec<_>>();
    let across = (first.left() as u32..last.right() as u32)
        .filter(|&x| white(x as f32, first.bottom() - 1.0))
        .collect::<Vec<_>>();
    assert_eq!((down, across), (Vec::new(), Vec::new()));
}

/// Pasting from other programs with formats reads the system clipboard, which
/// a test must not overwrite; "values only" does without it.
#[test]
fn pasting_values_leaves_formats_behind() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = new_document("values", "de");
    let harness = &mut harness;
    put(harness, "A1", "x");
    go(harness, "A1");
    run(harness, "bold");
    run(harness, "copy");

    go(harness, "B1");
    editor(harness).run("paste-values");
    event(harness, eframe::egui::Event::Paste("x".into()));
    settle(harness);
    expect(harness, "B1", "x");
    state_is(harness, "Bold", "false");

    // From elsewhere.
    go(harness, "C1");
    editor(harness).run("paste-values");
    event(harness, eframe::egui::Event::Paste("1\t2\n".into()));
    settle(harness);
    expect(harness, "D1", "2");
}

#[test]
fn icons_of_context_menus_can_be_turned_off() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("options", "de");
    let harness = &mut harness;
    run(harness, "options");
    click_label(harness, "Symbole im Kontextmenü anzeigen");
    click_label(harness, "OK");
    let settings = std::fs::read_to_string(files.join("settings.json")).unwrap();
    assert!(settings.contains("\"context_icons\": false"), "{settings}");
}

#[test]
fn function_names_are_offered_while_typing() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = new_document("suggest", "de");
    let harness = &mut harness;
    // ABS is called so in German and in English, and no other name starts like
    // it, so the order of LibreOffice's list does not matter.
    put(harness, "A1", "7");
    go(harness, "B1");
    text(harness, "=abs");
    settle(harness);
    assert!(harness.query_by_label("ABS").is_some());
    screenshot(harness, "calc-suggest.png");
    press(harness, Modifiers::NONE, Key::ArrowDown);
    press(harness, Modifiers::NONE, Key::ArrowUp);
    press(harness, Modifiers::NONE, Key::Tab);
    settle(harness);
    // The list is gone, the arguments are shown.
    assert!(harness.query_by_label("ABS").is_none());
    let hinted = harness.query_by_label_contains("ABS(").is_some();
    screenshot(harness, "calc-suggest-hint.png");
    text(harness, "A1)");
    press(harness, Modifiers::NONE, Key::Enter);
    settle(harness);
    // The cell first: it tells what was taken over if the hint is missing.
    expect(harness, "B1", "=ABS(A1)");
    assert!(hinted, "no arguments were shown after Tab");

    // Escape closes the list and keeps the cell; a double click takes a name.
    go(harness, "C1");
    text(harness, "=mi");
    settle(harness);
    press(harness, Modifiers::NONE, Key::Escape);
    settle(harness);
    assert!(harness.query_by_label("MIN").is_none());
    text(harness, "n");
    press(harness, Modifiers::NONE, Key::Escape);
    settle(harness);
    go(harness, "C1");
    text(harness, "=max");
    settle(harness);
    let name = harness.get_by_label("MAXA").rect().center();
    // Both clicks in one frame: the steps of a test are too far apart.
    let button = |pressed| Event::PointerButton {
        pos: name,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    event(harness, Event::PointerMoved(name));
    let clicks = [button(true), button(false), button(true), button(false)];
    harness.input_mut().events.extend(clicks);
    harness.step();
    settle(harness);
    text(harness, "A1)");
    press(harness, Modifiers::NONE, Key::Enter);
    settle(harness);
    expect(harness, "C1", "=MAXA(A1)");

    // Nothing is offered for plain text.
    go(harness, "D1");
    text(harness, "abs");
    settle(harness);
    assert!(harness.query_by_label("ABS").is_none());
}

#[test]
fn a_new_workbook_gets_a_window_of_its_own() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = new_document("new-window", "de");
    let opened = Rc::new(RefCell::new(Vec::new()));
    let record = Rc::clone(&opened);
    editor(&mut harness).open_programs_with(Box::new(move |program, start| {
        record.borrow_mut().push((program, start.clone()));
        Ok(())
    }));
    put(&mut harness, "A1", "bleibt hier");
    editor(&mut harness).new_document();
    settle(&mut harness);
    assert_eq!(*opened.borrow(), [(Program::Calc, Start::New)]);
    go(&mut harness, "A1");
    assert_eq!(editor(&mut harness).formula(), "bleibt hier");
}
