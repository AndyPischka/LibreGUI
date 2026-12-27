// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The dialogs: where keys go while one is open, and what each one does.

mod common;

use std::fs;
use std::thread;
use std::time::Duration;

use common::*;
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;

const WIDTH: f32 = 1200.0;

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

fn enter(harness: &mut Gui<'_>) {
    press(harness, Modifiers::NONE, Key::Enter);
}

/// Clicks the last of this name, which is the one on top, and lets the dialog
/// follow.
fn choose(harness: &mut Gui<'_>, label: &str) {
    harness.get_all_by_label(label).last().unwrap().click();
    harness.step();
    harness.step();
}

/// Saves and returns the text of the document.
fn written(harness: &mut Gui<'_>, files: &std::path::Path) -> String {
    let odt = files.join("written.odt");
    save(harness, &odt);
    content(&odt)
}

#[test]
fn typing_in_a_dialog_stays_out_of_the_document() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("dialog-keys", "de", WIDTH);
    text(&mut harness, "Text");
    settle(&mut harness);

    // The address is the first thing to type: its field has the focus.
    press(&mut harness, Modifiers::COMMAND, Key::K);
    appears(&mut harness, "OK");
    harness.step();
    text(&mut harness, "example.org");
    screenshot(&mut harness, "dialog-link.png");
    enter(&mut harness);
    settle(&mut harness);

    // Keys a dialog has no use for do not reach the text either.
    press(&mut harness, Modifiers::COMMAND, Key::D);
    appears(&mut harness, "OK");
    harness.step();
    text(&mut harness, "daneben");
    press(&mut harness, Modifiers::NONE, Key::Backspace);
    press(&mut harness, Modifiers::NONE, Key::Escape);
    settle(&mut harness);

    // Back in the document, it has the keyboard again.
    text(&mut harness, " weiter");
    settle(&mut harness);

    let text = written(&mut harness, &files);
    assert!(
        text.contains("Textexample.org weiter"),
        "typed into the wrong place: {text}"
    );
    assert!(!text.contains("daneben"), "{text}");
}

#[test]
fn a_dialog_opened_with_the_keyboard_stays_open() {
    if !installed() {
        return;
    }
    let (_, mut harness) = new_document("dialog-enter", "de", WIDTH);
    // Enter on the launcher of the paragraph group, without the mouse.
    harness.get_by_label("Absatz …").focus();
    harness.step();
    enter(&mut harness);
    appears(&mut harness, "Gliederungsebene:");
    settle(&mut harness);
    assert!(harness.query_by_label("Gliederungsebene:").is_some());
}

#[test]
fn the_question_about_unsaved_changes_saves_on_enter() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("dialog-unsaved", "de", WIDTH);
    let odt = files.join("unsaved.odt");
    save(&mut harness, &odt);
    text(&mut harness, "Neu");
    settle(&mut harness);

    press(&mut harness, Modifiers::COMMAND, Key::N);
    appears(&mut harness, "Nicht speichern");
    text(&mut harness, "daneben");
    screenshot(&mut harness, "dialog-unsaved.png");
    // As in Word, Enter saves.
    enter(&mut harness);
    run_until(&mut harness, "the next document", |editor| {
        editor.path().is_none() && editor.is_complete()
    });
    let text = content(&odt);
    assert!(text.contains("Neu") && !text.contains("daneben"), "{text}");
}

/// Every dialog in both languages, to be looked at.
#[test]
fn every_dialog_opens_and_closes() {
    if !installed() {
        return;
    }
    for language in ["de", "en"] {
        let name = format!("dialog-all-{language}");
        let (_, mut harness) = new_document(&name, language, WIDTH);
        for id in [
            "font-dialog",
            "paragraph-dialog",
            "margins-custom",
            "paper-more",
            "link",
            "language",
            "table-dialog",
            "options",
        ] {
            editor(&mut harness).run(id);
            appears(&mut harness, "OK");
            harness.step();
            screenshot(&mut harness, &format!("dialog-{id}-{language}.png"));
            press(&mut harness, Modifiers::NONE, Key::Escape);
            harness.step();
            assert!(harness.query_by_label("OK").is_none(), "{id} stayed open");
        }
        // Not modal, and without "OK".
        let hint = match language {
            "de" => "Nummer eingeben:",
            _ => "Enter number:",
        };
        editor(&mut harness).run("goto");
        appears(&mut harness, hint);
        harness.step();
        screenshot(&mut harness, &format!("dialog-goto-{language}.png"));
        press(&mut harness, Modifiers::NONE, Key::Escape);
        harness.step();
        assert!(harness.query_by_label(hint).is_none(), "goto stayed open");
        editor(&mut harness).run("replace");
        harness.step();
        harness.step();
        screenshot(&mut harness, &format!("dialog-replace-{language}.png"));
    }
}

/// "Go To" moves the cursor, and the options are kept.
#[test]
fn go_to_and_the_options() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("dialog-goto", "de", WIDTH);
    text(&mut harness, "eins");
    press(&mut harness, Modifiers::COMMAND, Key::Enter);
    text(&mut harness, "zwei");
    settle(&mut harness);

    press(&mut harness, Modifiers::COMMAND, Key::G);
    appears(&mut harness, "Nummer eingeben:");
    harness.step();
    text(&mut harness, "1");
    enter(&mut harness);
    settle(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::Escape);
    settle(&mut harness);
    text(&mut harness, "Seite ");
    settle(&mut harness);

    // Another language at once, and a file format kept for the next run.
    editor(&mut harness).run("options");
    appears(&mut harness, "Benutzername:");
    // A dialog finds its place in its second frame.
    harness.step();
    choose(&mut harness, "Sprache");
    choose(&mut harness, "Anzeigesprache:");
    choose(&mut harness, "Englisch");
    // The category; the title bar has a button of the same name before it.
    choose(&mut harness, "Speichern");
    choose(&mut harness, "Word-Dokument (*.docx)");
    screenshot(&mut harness, "dialog-options.png");
    choose(&mut harness, "Schnellzugriff");
    choose(&mut harness, "Neu");
    harness.get_by_label("OK").click();
    harness.step();
    harness.step();
    appears(&mut harness, "Insert");
    screenshot(&mut harness, "english.png");

    let named = files.join("ohne-endung");
    editor(&mut harness).save_to(named.clone());
    run_until(&mut harness, "saved", |e| !e.is_modified());
    let docx = files.join("ohne-endung.docx");
    assert_eq!(editor(&mut harness).path(), Some(docx.as_path()));
    let settings = fs::read_to_string(files.join("settings.json")).unwrap();
    assert!(settings.contains("\"docx\""), "{settings}");
    assert!(settings.contains("\"en\""), "{settings}");
    assert!(settings.contains("\"new\""), "{settings}");
    // Now in the title bar.
    assert!(harness.query_by_label("New").is_some());
    let written = xml(&docx, "word/document.xml");
    assert!(
        written.find("Seite ").unwrap() < written.find("eins").unwrap(),
        "went elsewhere: {written}"
    );
}

/// What Word has and this has not is named in the command search.
#[test]
fn the_command_search_says_what_is_not_there() {
    if !installed() {
        return;
    }
    let (_, mut harness) = new_document("dialog-missing", "de", WIDTH);
    press(&mut harness, Modifiers::ALT, Key::Q);
    harness.step();
    text(&mut harness, "Serienbrief");
    harness.step();
    harness.step();
    screenshot(&mut harness, "command-missing.png");
    assert!(
        harness
            .query_by_label("Serienbrief gibt es hier nicht.")
            .is_some()
    );
}

/// A flat ODF text in a font this computer does not have.
const FOREIGN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" office:version="1.3" office:mimetype="application/vnd.oasis.opendocument.text">
 <office:font-face-decls><style:font-face style:name="f" svg:font-family="'Niemandsschrift'"/></office:font-face-decls>
 <office:automatic-styles><style:style style:name="P1" style:family="paragraph"><style:text-properties style:font-name="f"/></style:style></office:automatic-styles>
 <office:body><office:text><text:p text:style-name="P1">Fremde Schrift</text:p></office:text></office:body>
</office:document>
"#;

#[test]
fn missing_fonts_and_what_a_format_drops_are_named() {
    if !installed() {
        return;
    }
    let files = temporary("dialog-notices");
    let source = files.join("fremd.fodt");
    fs::write(&source, FOREIGN).unwrap();
    let mut harness = gui(files.join("backups"), "de");
    editor(&mut harness).open(source);
    ready(&mut harness);
    run_until(&mut harness, "the fonts", |e| e.notice().is_some());
    let notice = editor(&mut harness).notice().unwrap().to_owned();
    assert!(
        notice.contains("Niemandsschrift (angezeigt als "),
        "{notice}"
    );
    // By its real name, not as a PDF spells it.
    assert!(!notice.contains("Deja Vu"), "{notice}");
    assert!(!editor(&mut harness).is_modified(), "only looked");
    screenshot(&mut harness, "notice-fonts.png");

    let plain = files.join("nur-text.txt");
    editor(&mut harness).save_to(plain.clone());
    run_until(&mut harness, "saved", |e| {
        e.path() == Some(plain.as_path()) && e.notice().is_some()
    });
    let notice = editor(&mut harness).notice().unwrap();
    assert!(notice.contains("die Formatierung"), "{notice}");
    screenshot(&mut harness, "notice-loss.png");
}

fn open_dialog(harness: &mut Gui<'_>, id: &str) {
    editor(harness).run(id);
    appears(harness, "OK");
    // A dialog finds its place in its second frame.
    harness.step();
    harness.step();
}

fn confirm(harness: &mut Gui<'_>) {
    choose(harness, "OK");
    assert!(!editor(harness).has_dialog());
    settle(harness);
}

#[test]
fn what_the_dialogs_offer_reaches_the_document() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("dialog-effects", "de", WIDTH);
    editor(&mut harness).run("style-heading1");
    settle(&mut harness);
    text(&mut harness, "Kapitel");
    settle(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::Enter);
    settle(&mut harness);

    open_dialog(&mut harness, "font-dialog");
    choose(&mut harness, "Kapitälchen");
    choose(&mut harness, "Doppelt durchgestrichen");
    confirm(&mut harness);
    open_dialog(&mut harness, "language");
    choose(&mut harness, "Französisch");
    confirm(&mut harness);
    text(&mut harness, "Wirkung ");
    settle(&mut harness);

    open_dialog(&mut harness, "paragraph-dialog");
    choose(&mut harness, "Zeilen- und Seitenumbruch");
    choose(&mut harness, "Seitenumbruch oberhalb");
    confirm(&mut harness);
    run_until(&mut harness, "a second page", |e| e.page_count() == 2);

    // A heading as the target of a link.
    open_dialog(&mut harness, "link");
    choose(&mut harness, "Aktuelles Dokument");
    choose(&mut harness, "Kapitel");
    confirm(&mut harness);

    open_dialog(&mut harness, "paper-more");
    choose(&mut harness, "Papierformat");
    choose(&mut harness, "A5");
    confirm(&mut harness);

    // Word's five columns and two rows, at a width of one's own.
    press(&mut harness, Modifiers::NONE, Key::Enter);
    settle(&mut harness);
    open_dialog(&mut harness, "table-dialog");
    harness.get_by_label("Feste Spaltenbreite:").focus();
    harness.step();
    press(&mut harness, Modifiers::COMMAND, Key::A);
    text(&mut harness, "1,5");
    harness.step();
    enter(&mut harness);
    run_until(&mut harness, "in table", |e| e.context() == "Table");
    settle(&mut harness);
    screenshot(&mut harness, "dialog-effects.png");

    let odt = files.join("effects.odt");
    save(&mut harness, &odt);
    let written = xml(&odt, "content.xml");
    for expected in [
        "fo:font-variant=\"small-caps\"",
        "style:text-line-through-type=\"double\"",
        "fo:language=\"fr\"",
        "fo:break-before=\"page\"",
        "xlink:href=\"#Kapitel|outline\"",
        "table:align=\"left\"",
        // Five columns of 1,5 cm, narrower than the page.
        "style:width=\"2.9528in\"",
    ] {
        assert!(written.contains(expected), "{expected}: {written}");
    }
    // 148 mm.
    let styles = xml(&odt, "styles.xml");
    assert!(styles.contains("fo:page-width=\"5.827"), "{styles}");
}
