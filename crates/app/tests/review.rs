// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Comments, tracked changes, spelling and references, against a real
//! LibreOffice.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use common::*;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;

const WIDTH: f32 = 1400.0;

/// Clicks what has this name, waiting for it: LibreOffice reports late.
fn click(harness: &mut Gui<'_>, label: &str) {
    appears(harness, label);
    harness.get_by_label(label).click();
    harness.step();
    harness.step();
}

fn tab(harness: &mut Gui<'_>, name: &str) {
    harness
        .get_all_by_label(name)
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .expect("tab")
        .click();
    harness.step();
    harness.step();
}

fn enter(harness: &mut Gui<'_>) {
    press(harness, Modifiers::NONE, Key::Enter);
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
    screenshot(harness, "missing.png");
    panic!("no {label}");
}

/// The review document, opened in German; comments are made by "Max Prüfer".
fn reviewed<'a>(name: &str) -> (PathBuf, Gui<'a>) {
    let files = temporary(name);
    let settings = r#"{"author": "Max Prüfer"}"#;
    fs::write(files.join("settings.json"), settings).unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/review.fodt");
    let document = files.join("review.fodt");
    fs::copy(source, &document).unwrap();
    let mut harness = gui(files.join("backups"), "de");
    harness.set_size(egui::vec2(WIDTH, 760.0));
    editor(&mut harness).open(document);
    ready(&mut harness);
    (files, harness)
}

fn right_click(harness: &mut Gui<'_>, at: egui::Pos2) {
    harness.event(Event::PointerMoved(at));
    harness.step();
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.step();
    }
}

/// Selects the next occurrence through the search pane.
fn find(harness: &mut Gui<'_>, word: &str) {
    press(harness, Modifiers::COMMAND, Key::F);
    harness.step();
    text(harness, word);
    enter(harness);
    run_until(harness, "found", |e| !e.selection().is_empty());
    settle(harness);
    click(harness, "Schließen");
    harness.step();
}

#[test]
fn comments_are_answered_resolved_added_and_deleted() {
    if !installed() {
        return;
    }
    let (files, mut harness) = reviewed("comments");
    run_until(&mut harness, "the comment", |e| e.comments().len() == 1);
    assert_eq!(editor(&mut harness).comments()[0].author, "Erika Muster");
    appears(&mut harness, "Bitte den Termin prüfen.");

    click(&mut harness, "Antworten");
    text(&mut harness, "Mache ich.");
    enter(&mut harness);
    run_until(&mut harness, "the reply", |e| {
        let comments = e.comments();
        comments.len() == 2 && comments[1].text() == "Mache ich."
    });
    let reply = editor(&mut harness).comments()[1].clone();
    assert_eq!((reply.author.as_str(), reply.parent_id), ("Max Prüfer", 1));
    assert!(editor(&mut harness).is_modified());

    click(&mut harness, "Erledigen");
    run_until(&mut harness, "resolved", |e| e.comments()[0].is_resolved());
    appears(&mut harness, "Wieder öffnen");
    screenshot(&mut harness, "review-resolved.png");
    click(&mut harness, "Wieder öffnen");
    run_until(&mut harness, "open", |e| !e.comments()[0].is_resolved());

    // A new comment on a word, with the keys of German Word.
    find(&mut harness, "Preis");
    press(&mut harness, Modifiers::COMMAND | Modifiers::ALT, Key::K);
    harness.step();
    text(&mut harness, "Ist das netto?");
    enter(&mut harness);
    run_until(&mut harness, "three comments", |e| e.comments().len() == 3);
    settle(&mut harness);
    screenshot(&mut harness, "review.png");

    let odt = files.join("review.odt");
    save(&mut harness, &odt);
    let written = xml(&odt, "content.xml");
    for text in ["Mache ich.", "Ist das netto?", "Max Prüfer"] {
        assert!(written.contains(text), "{text}: {written}");
    }

    // The first thread goes with its reply. The buttons from the top: the
    // reply's own, then the first thread's, then the new one's.
    let buttons: Vec<_> = harness.get_all_by_label("Löschen").collect();
    buttons[1].click();
    drop(buttons);
    harness.step();
    run_until(&mut harness, "one comment", |e| e.comments().len() == 1);
    assert_eq!(editor(&mut harness).comments()[0].text(), "Ist das netto?");
}

#[test]
fn tracked_changes_are_accepted_rejected_and_recorded() {
    if !installed() {
        return;
    }
    let (files, mut harness) = reviewed("changes");
    run_until(&mut harness, "the change", |e| e.change_count() == 1);

    // Recording, with German keys.
    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::E);
    press(&mut harness, Modifiers::COMMAND, Key::End);
    text(&mut harness, " Neu getippt.");
    run_until(&mut harness, "two changes", |e| e.change_count() == 2);

    tab(&mut harness, "Überprüfen");
    settle(&mut harness);
    screenshot(&mut harness, "tab-review.png");
    // From the start, "accept" first goes to the change.
    press(&mut harness, Modifiers::COMMAND, Key::Home);
    settle(&mut harness);
    click(&mut harness, "Annehmen");
    settle(&mut harness);
    assert_eq!(editor(&mut harness).change_count(), 2);
    click(&mut harness, "Annehmen");
    run_until(&mut harness, "accepted", |e| e.change_count() == 1);
    click(&mut harness, "Alle ablehnen");
    run_until(&mut harness, "rejected", |e| e.change_count() == 0);

    let odt = files.join("changes.odt");
    save(&mut harness, &odt);
    let written = content(&odt);
    assert!(
        written.contains("Der Preis gilt bis Ende Juni unverändert."),
        "{written}"
    );
    assert!(!written.contains("Neu getippt"), "{written}");
}

#[test]
fn spelling_suggestions_and_language() {
    if !installed() {
        return;
    }
    let (files, mut harness) = reviewed("spelling");
    find(&mut harness, "Fehlerhafft");
    let area = editor(&mut harness).selection()[0];
    press(&mut harness, Modifiers::NONE, Key::Home);
    settle(&mut harness);

    // At 100 % a point is 15 twips; the pages are centred beside the comments.
    let view = harness.get_by_label("Dokument").rect();
    let origin = egui::pos2(view.center().x - 12474.0 / 30.0 - 125.0, view.top() + 12.0);
    let at = origin
        + egui::vec2(
            (area.x + area.width / 2) as f32,
            (area.y + area.height / 2) as f32,
        ) / 15.0;
    // Under load the dictionary sometimes runs out of time for suggestions;
    // then, as a user would, ask again.
    for attempt in 0.. {
        right_click(&mut harness, at);
        appears(&mut harness, "Zum Wörterbuch hinzufügen");
        if harness.query_by_label("Fehlerhaft").is_some() {
            break;
        }
        assert!(attempt < 4, "no suggestion");
        press(&mut harness, Modifiers::NONE, Key::Escape);
        settle(&mut harness);
    }
    screenshot(&mut harness, "spelling.png");
    click(&mut harness, "Fehlerhaft");
    settle(&mut harness);

    // The language of the whole document.
    press(&mut harness, Modifiers::COMMAND, Key::A);
    settle(&mut harness);
    click(&mut harness, "Deutsch");
    screenshot(&mut harness, "dialog-language.png");
    click(&mut harness, "Englisch (USA)");
    click(&mut harness, "OK");
    run_until(&mut harness, "English", |e| {
        e.command_state("LanguageStatus").ends_with("en-US")
    });

    let odt = files.join("spelling.odt");
    save(&mut harness, &odt);
    let written = content(&odt);
    assert!(written.contains("ist Fehlerhaft geschrieben"), "{written}");
}

#[test]
fn footnotes_endnotes_and_a_table_of_contents() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("references", "de", WIDTH);
    enter(&mut harness);
    press(&mut harness, Modifiers::COMMAND | Modifiers::ALT, Key::Num1);
    text(&mut harness, "Erstes Kapitel");
    enter(&mut harness);
    text(&mut harness, "Ein Satz");
    press(&mut harness, Modifiers::COMMAND | Modifiers::ALT, Key::F);
    settle(&mut harness);
    text(&mut harness, "Die Fußnote.");
    settle(&mut harness);

    // Back from the note into the text, then to its start.
    find(&mut harness, "Satz");
    press(&mut harness, Modifiers::COMMAND, Key::Home);
    settle(&mut harness);
    tab(&mut harness, "Referenzen");
    click(&mut harness, "Inhaltsverzeichnis");
    settle(&mut harness);
    click(&mut harness, "Verzeichnis aktualisieren");
    settle(&mut harness);
    screenshot(&mut harness, "contents.png");

    let odt = files.join("references.odt");
    save(&mut harness, &odt);
    let written = xml(&odt, "content.xml");
    assert!(written.contains("text:table-of-content"), "{written}");
    assert!(written.contains("note-class=\"footnote\""), "{written}");
    let listed = content(&odt).matches("Erstes Kapitel").count();
    assert!(listed >= 2, "{written}");
}
