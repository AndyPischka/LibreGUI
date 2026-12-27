// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Writes, saves and recovers against a real LibreOffice, headlessly.
//! Skipped when LibreOffice is not installed. Screenshots go to `out/`.

mod common;

use std::fs;
use std::thread;
use std::time::{Duration, Instant};

use common::*;
use eframe::egui::{self, Event, ImeEvent, Key, Modifiers};
use egui_kittest::kittest::Queryable;

#[test]
fn write_format_and_save() {
    if !installed() {
        return;
    }
    let files = temporary("write");
    let mut harness = gui(files.join("backups"), "de");
    editor(&mut harness).new_document();
    ready(&mut harness);
    assert!(!editor(&mut harness).is_modified());

    text(&mut harness, "Sehr geehrte Damen und Herren,");
    press(&mut harness, Modifiers::NONE, Key::Enter);
    text(&mut harness, "Preis: 5 € @ Stück ");
    event(
        &mut harness,
        Event::Ime(ImeEvent::Preedit {
            text: "にほ".into(),
            active_range_chars: None,
        }),
    );
    event(&mut harness, Event::Ime(ImeEvent::Commit("日本 😀".into())));
    text(&mut harness, "xy");
    press(&mut harness, Modifiers::NONE, Key::Backspace);
    press(&mut harness, Modifiers::NONE, Key::Backspace);
    settle(&mut harness);
    assert!(editor(&mut harness).is_modified());
    screenshot(&mut harness, "editor.png");

    let odt = files.join("Brief.odt");
    save(&mut harness, &odt);
    let written = content(&odt);
    assert!(
        written.contains("Sehr geehrte Damen und Herren,"),
        "{written}"
    );
    assert!(written.contains("5 € @ Stück 日本 😀"), "{written}");
    assert!(!written.contains("😀x"), "{written}");
    assert!(!written.contains("にほ"), "{written}");
    let leftovers: Vec<_> = fs::read_dir(&files)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        // The list of recent files lies next to the backups.
        .filter(|name| {
            let expected = ["Brief.odt", "backups", "recent.txt", ".~lock.Brief.odt#"];
            !expected.iter().any(|expected| name == *expected)
        })
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");

    // Select the last line, copy and paste it twice; undo once.
    press(&mut harness, Modifiers::SHIFT, Key::Home);
    run_until(&mut harness, "selection", |e| !e.selection().is_empty());
    settle(&mut harness);
    screenshot(&mut harness, "editor-selection.png");
    event(&mut harness, Event::Copy);
    settle(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::End);
    event(
        &mut harness,
        Event::Paste("Preis: 5 € @ Stück 日本 😀".into()),
    );
    settle(&mut harness);
    event(&mut harness, Event::Paste(" von außen".into()));
    settle(&mut harness);
    press(&mut harness, Modifiers::COMMAND, Key::Z);
    settle(&mut harness);

    // Saving again writes to the same file; `.docx` is another format.
    press(&mut harness, Modifiers::COMMAND, Key::S);
    run_until(&mut harness, "saved again", |e| !e.is_modified());
    settle(&mut harness);
    let written = content(&odt);
    assert_eq!(written.matches("Preis:").count(), 2, "{written}");
    assert!(!written.contains("von außen"), "{written}");

    let docx = files.join("Brief.docx");
    save(&mut harness, &docx);
    assert!(content(&docx).contains("Sehr geehrte Damen"));

    // Open what was saved; a click moves the cursor.
    editor(&mut harness).open(odt.clone());
    ready(&mut harness);
    settle(&mut harness);
    let before = editor(&mut harness).cursor().unwrap();
    let click = egui::pos2(400.0, 300.0);
    harness.drag_at(click);
    harness.step();
    harness.drop_at(click);
    run_until(&mut harness, "cursor", |e| e.cursor() != Some(before));
    assert!(!editor(&mut harness).is_modified());
}

#[test]
fn unsaved_changes_are_asked_about() {
    if !installed() {
        return;
    }
    let files = temporary("ask");
    let mut harness = gui(files.join("backups"), "en");
    editor(&mut harness).new_document();
    ready(&mut harness);
    text(&mut harness, "draft");

    // Closing the window asks too.
    let root = harness.input_mut().viewports.entry(egui::ViewportId::ROOT);
    root.or_default().events.push(egui::ViewportEvent::Close);
    harness.step();
    let root = harness
        .input_mut()
        .viewports
        .get_mut(&egui::ViewportId::ROOT);
    root.expect("added above").events.clear();
    harness.step();
    harness.get_by_label("Cancel").click();
    harness.step();
    harness.step();
    assert!(harness.query_by_label("Cancel").is_none());

    press(&mut harness, Modifiers::COMMAND, Key::N);
    harness.step();
    screenshot(&mut harness, "editor-unsaved.png");
    harness.get_by_label("Cancel").click();
    harness.step();
    harness.step();
    assert!(editor(&mut harness).is_modified(), "cancel keeps the text");

    press(&mut harness, Modifiers::COMMAND, Key::N);
    harness.step();
    harness.get_by_label("Don't Save").click();
    harness.step();
    harness.step();
    ready(&mut harness);
    assert!(!editor(&mut harness).is_modified());
}

#[test]
fn a_crashed_engine_costs_nothing_that_was_backed_up() {
    if !installed() {
        return;
    }
    let files = temporary("crash");
    let backups = files.join("backups");
    let mut harness = gui(backups.clone(), "de");
    editor(&mut harness).set_backup_delay(PAUSE, 1e6);
    editor(&mut harness).new_document();
    ready(&mut harness);
    text(&mut harness, "Nicht verlieren");
    run_until(&mut harness, "backup", |e| e.is_backed_up());
    settle(&mut harness);

    editor(&mut harness).kill_engine();
    run_until(&mut harness, "restart", |e| {
        e.notice().is_some() && e.is_complete()
    });
    assert!(editor(&mut harness).is_modified());
    screenshot(&mut harness, "editor-recovered.png");
    let saved = files.join("danach.odt");
    save(&mut harness, &saved);
    assert!(content(&saved).contains("Nicht verlieren"));

    // A crash while loading is answered by loading again.
    editor(&mut harness).open(saved.clone());
    editor(&mut harness).kill_engine();
    ready(&mut harness);
    assert!(!editor(&mut harness).is_modified());
}

#[test]
fn backups_of_an_earlier_run_are_offered() {
    if !installed() {
        return;
    }
    let files = temporary("earlier");
    let backups = files.join("backups");
    {
        let mut harness = gui(backups.clone(), "de");
        editor(&mut harness).set_backup_delay(PAUSE, 1e6);
        editor(&mut harness).new_document();
        ready(&mut harness);
        text(&mut harness, "Von gestern");
        run_until(&mut harness, "backup", |e| e.is_backed_up());
        settle(&mut harness);
        // Dropped without saving or discarding, like a crash of the program.
    }
    let mut harness = gui(backups.clone(), "de");
    harness.step();
    harness.get_by_label("Wiederherstellen").click();
    harness.step();
    harness.step();
    ready(&mut harness);
    assert!(editor(&mut harness).is_modified());
    // A crash before the next backup must not fall back to less.
    editor(&mut harness).kill_engine();
    run_until(&mut harness, "restart", |e| {
        e.notice().is_some() && e.is_complete()
    });
    assert!(editor(&mut harness).is_modified());
    let saved = files.join("wieder.odt");
    save(&mut harness, &saved);
    let found = content(&saved);
    assert!(found.contains("Von gestern"), "found: {found:?}");
    let left = fs::read_dir(&backups)
        .unwrap()
        .filter(|e| e.as_ref().unwrap().path().extension().unwrap() != "lock")
        .count();
    assert_eq!(left, 0, "backups are removed once saved");
}

/// There is one window: restoring a second backup over the first would drop
/// the first one's.
#[test]
fn restoring_one_backup_keeps_the_others() {
    if !installed() {
        return;
    }
    let files = temporary("two-backups");
    let backups = files.join("backups");
    for written in ["Eins", "Zwei"] {
        let mut harness = gui(backups.clone(), "de");
        // The second run is offered the first one's backup.
        if written == "Zwei" {
            harness.step();
            harness.get_by_label("Später").click();
            harness.step();
            harness.step();
        }
        editor(&mut harness).set_backup_delay(PAUSE, 1e6);
        editor(&mut harness).new_document();
        ready(&mut harness);
        text(&mut harness, written);
        run_until(&mut harness, "backup", |e| e.is_backed_up());
        settle(&mut harness);
    }
    let kept = || {
        fs::read_dir(&backups)
            .unwrap()
            .filter(|e| e.as_ref().unwrap().path().extension().unwrap() == "odt")
            .count()
    };
    assert_eq!(kept(), 2);

    let mut harness = gui(backups.clone(), "de");
    harness.step();
    harness.get_by_label("Wiederherstellen").click();
    harness.step();
    harness.step();
    ready(&mut harness);
    assert!(harness.query_by_label("Wiederherstellen").is_none());
    assert_eq!(kept(), 2, "both are still there");
}

#[test]
fn the_open_file_is_locked() {
    if !installed() {
        return;
    }
    let files = temporary("lock");
    let file = files.join("Brief.odt");
    let mut first = gui(files.join("backups"), "de");
    editor(&mut first).new_document();
    ready(&mut first);
    text(&mut first, "Eins");
    settle(&mut first);
    save(&mut first, &file);

    // Others cannot write it, saving still can.
    #[cfg(windows)]
    assert!(fs::File::options().write(true).open(&file).is_err());
    text(&mut first, " zwei");
    settle(&mut first);
    save(&mut first, &file);
    assert!(content(&file).contains("Eins zwei"));

    // A second window opens it read-only and cannot overwrite it.
    let mut second = gui(files.join("backups"), "de");
    editor(&mut second).open(file.clone());
    ready(&mut second);
    assert!(editor(&mut second).is_read_only());
    assert!(editor(&mut second).notice().is_some());
    text(&mut second, "Fremd ");
    settle(&mut second);
    screenshot(&mut second, "editor-read-only.png");
    editor(&mut second).save_to(file.clone());
    second.step();
    assert!(editor(&mut second).is_modified());
    assert!(!content(&file).contains("Fremd"));
    let copy = files.join("Kopie.odt");
    save(&mut second, &copy);
    assert!(!editor(&mut second).is_read_only());
    assert!(content(&copy).contains("Fremd"));

    // Nor may it save over the file the first one holds.
    editor(&mut second).save_to(file.clone());
    second.step();
    assert!(editor(&mut second).notice().is_some());
    assert!(!content(&file).contains("Fremd"));

    // Closing the document releases the file.
    press(&mut first, Modifiers::COMMAND, Key::W);
    first.step();
    fs::File::options()
        .write(true)
        .open(&file)
        .expect("released");
    assert!(!files.join(".~lock.Brief.odt#").exists());
}

#[test]
fn changes_by_others_are_not_overwritten_unasked() {
    if !installed() {
        return;
    }
    let files = temporary("changed");
    let backups = files.join("backups");
    let file = files.join("Brief.odt");
    {
        let mut harness = gui(backups.clone(), "de");
        editor(&mut harness).set_backup_delay(PAUSE, 1e6);
        editor(&mut harness).new_document();
        ready(&mut harness);
        text(&mut harness, "Eins");
        settle(&mut harness);
        save(&mut harness, &file);
        text(&mut harness, " Zwei");
        run_until(&mut harness, "backup", |e| e.is_backed_up());
        settle(&mut harness);
        // Ends like a crash of the program, which releases the file.
    }
    // Someone else writes it before the backup is restored.
    thread::sleep(Duration::from_millis(100));
    let mut bytes = fs::read(&file).unwrap();
    bytes.extend_from_slice(b"changed elsewhere");
    fs::write(&file, &bytes).unwrap();

    let mut harness = gui(backups.clone(), "de");
    harness.step();
    harness.get_by_label("Wiederherstellen").click();
    harness.step();
    harness.step();
    ready(&mut harness);

    editor(&mut harness).save_to(file.clone());
    harness.step();
    harness.step();
    screenshot(&mut harness, "editor-changed.png");
    harness.get_by_label("Abbrechen").click();
    harness.step();
    harness.step();
    assert_eq!(fs::read(&file).unwrap(), bytes, "cancel leaves it alone");
    assert!(editor(&mut harness).is_modified());

    press(&mut harness, Modifiers::COMMAND, Key::S);
    harness.step();
    harness.get_by_label("Überschreiben").click();
    run_until(&mut harness, "overwritten", |e| !e.is_modified());
    assert!(content(&file).contains("Eins Zwei"));
}

/// Key to repainted tiles through the whole program, without the GPU drawing.
/// Run with `cargo test --release -p app --test editor -- --ignored --nocapture`.
#[test]
#[ignore = "measurement"]
fn typing_latency() {
    if !installed() {
        return;
    }
    let files = temporary("latency");
    let mut harness = gui(files.join("backups"), "de");
    editor(&mut harness).set_backup_delay(1e9, 1e9);
    editor(&mut harness).new_document();
    ready(&mut harness);
    settle(&mut harness);

    let mut times = Vec::new();
    for i in 0..60 {
        let before = editor(&mut harness).tiles_received();
        let start = Instant::now();
        let letter = if i % 8 == 7 { " " } else { "n" };
        harness.event(Event::Text(letter.into()));
        loop {
            harness.step();
            let editor = editor(&mut harness);
            if editor.tiles_received() > before && editor.is_complete() {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(5), "no repaint");
            thread::sleep(Duration::from_micros(200));
        }
        times.push(start.elapsed());
        // Further repaints, such as spell checking, are not part of the next key.
        thread::sleep(Duration::from_millis(30));
        harness.step();
    }
    times.sort();
    println!(
        "median {:?}, 95% {:?}, max {:?}",
        times[30], times[56], times[59]
    );
}
