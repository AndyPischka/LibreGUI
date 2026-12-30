// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Ribbon, dialogs and documents, against a real LibreOffice.

mod common;

use std::fs;

use common::*;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;

fn click(harness: &mut Gui<'_>, label: &str) {
    harness.get_by_label(label).click();
    harness.step();
    harness.step();
}

/// Clicks a tab: of the things with that name, the highest one.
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

/// The `style:text-properties` of the automatic style used for `text`.
fn properties_of(content: &str, text: &str) -> String {
    let end = content.find(&format!(">{text}<")).expect("text in a span");
    let name = content[..end]
        .rsplit("text:style-name=\"")
        .next()
        .and_then(|rest| rest.split('"').next())
        .expect("style name");
    let style = content
        .split(&format!("style:name=\"{name}\""))
        .nth(1)
        .expect("style");
    style.split("</style:style>").next().unwrap().to_owned()
}

#[test]
fn formatting_follows_the_cursor_with_german_keys() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("keys-de", "de", 1400.0);
    let bold = Modifiers::COMMAND | Modifiers::SHIFT;
    text(&mut harness, "Normal und ");
    press(&mut harness, bold, Key::F);
    state_is(&mut harness, "Bold", "true");
    text(&mut harness, "fett");
    screenshot(&mut harness, "ribbon-de.png");
    press(&mut harness, Modifiers::NONE, Key::Home);
    state_is(&mut harness, "Bold", "false");
    press(&mut harness, Modifiers::NONE, Key::End);
    state_is(&mut harness, "Bold", "true");

    // Ctrl+B is justified in German Word, not bold.
    press(&mut harness, Modifiers::COMMAND, Key::B);
    state_is(&mut harness, "JustifyPara", "true");
    press(&mut harness, Modifiers::COMMAND, Key::E);
    state_is(&mut harness, "CenterPara", "true");
    press(&mut harness, Modifiers::COMMAND, Key::Num5);
    state_is(&mut harness, "SpacePara15", "true");
    press(&mut harness, Modifiers::COMMAND, Key::Num9);
    state_is(&mut harness, "FontHeight", "12");
    press(&mut harness, Modifiers::COMMAND | Modifiers::ALT, Key::Num1);
    state_is(&mut harness, "StyleApply", "Heading 1");
    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::N);
    state_is(&mut harness, "StyleApply", "Default Paragraph Style");

    settle(&mut harness);
    let odt = files.join("keys.odt");
    save(&mut harness, &odt);
    let content = xml(&odt, "content.xml");
    assert!(properties_of(&content, "fett").contains("fo:font-weight=\"bold\""));
}

#[test]
fn english_keys_and_the_buttons_of_the_ribbon() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("buttons", "en", 1400.0);
    press(&mut harness, Modifiers::COMMAND, Key::B);
    state_is(&mut harness, "Bold", "true");
    click(&mut harness, "Italic");
    state_is(&mut harness, "Italic", "true");
    // The document keeps the keyboard after a button.
    text(&mut harness, "Both");
    click(&mut harness, "Bold");
    state_is(&mut harness, "Bold", "false");
    click(&mut harness, "Italic");
    state_is(&mut harness, "Italic", "false");
    enter(&mut harness);

    click(&mut harness, "Heading 2");
    state_is(&mut harness, "StyleApply", "Heading 2");
    text(&mut harness, "Chapter");
    enter(&mut harness);
    state_is(&mut harness, "StyleApply", "Default Paragraph Style");
    click(&mut harness, "Bullets");
    state_is(&mut harness, "DefaultBullet", "true");
    text(&mut harness, "Item");
    enter(&mut harness);
    click(&mut harness, "Bullets");
    state_is(&mut harness, "DefaultBullet", "false");
    click(&mut harness, "Font Size");
    click(&mut harness, "14");
    state_is(&mut harness, "FontHeight", "14");
    text(&mut harness, "Large");
    settle(&mut harness);
    screenshot(&mut harness, "ribbon-en.png");
    // Run by id: the colour swatches and the menu entries share it.
    editor(&mut harness).run("undo");
    settle(&mut harness);
    editor(&mut harness).run("redo");
    settle(&mut harness);

    let odt = files.join("buttons.odt");
    save(&mut harness, &odt);
    let content = xml(&odt, "content.xml");
    let both = properties_of(&content, "Both");
    assert!(both.contains("fo:font-weight=\"bold\""), "{both}");
    assert!(both.contains("fo:font-style=\"italic\""), "{both}");
    assert!(content.contains("Heading_20_2"), "{content}");
    assert!(content.contains("<text:list "), "{content}");
    assert!(properties_of(&content, "Large").contains("fo:font-size=\"14pt\""));
}

#[test]
fn the_dialogs_change_font_paragraph_and_link() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("dialogs", "de", 1400.0);
    press(&mut harness, Modifiers::COMMAND, Key::D);
    run_until(&mut harness, "font dialog", |e| e.has_dialog());
    harness.step();
    screenshot(&mut harness, "dialog-font.png");
    // The ribbon's button has the same name; the check box comes last.
    harness
        .get_all_by_label("Durchgestrichen")
        .last()
        .unwrap()
        .click();
    harness.step();
    click(&mut harness, "OK");
    assert!(!editor(&mut harness).has_dialog());
    state_is(&mut harness, "Strikeout", "true");
    text(&mut harness, "Weg");
    press(&mut harness, Modifiers::COMMAND, Key::D);
    run_until(&mut harness, "font dialog", |e| e.has_dialog());
    harness.step();
    click(&mut harness, "Abbrechen");
    assert!(!editor(&mut harness).has_dialog());

    enter(&mut harness);
    editor(&mut harness).run("paragraph-dialog");
    run_until(&mut harness, "paragraph dialog", |e| e.has_dialog());
    harness.step();
    screenshot(&mut harness, "dialog-paragraph.png");
    // A dialog and its lists find their place in their second frame.
    harness.step();
    harness.get_by_label("Ausrichtung:").click();
    harness.step();
    harness.step();
    harness
        .get_all_by_label("Rechtsbündig")
        .last()
        .unwrap()
        .click();
    harness.step();
    harness.step();
    screenshot(&mut harness, "dialog-paragraph-chosen.png");
    click(&mut harness, "OK");
    state_is(&mut harness, "RightPara", "true");

    enter(&mut harness);
    press(&mut harness, Modifiers::COMMAND, Key::K);
    run_until(&mut harness, "link dialog", |e| e.has_dialog());
    harness.step();
    text(&mut harness, "example.org");
    screenshot(&mut harness, "dialog-link.png");
    click(&mut harness, "OK");
    settle(&mut harness);

    let odt = files.join("dialogs.odt");
    save(&mut harness, &odt);
    let content = xml(&odt, "content.xml");
    assert!(properties_of(&content, "Weg").contains("text-line-through"));
    assert!(
        content.contains("xlink:href=\"https://example.org\""),
        "{content}"
    );
}

#[test]
fn search_and_replace_and_the_command_search() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("search", "de", 1400.0);
    text(&mut harness, "Alte Welt, alte Stadt.");
    settle(&mut harness);
    press(&mut harness, Modifiers::COMMAND, Key::Home);
    settle(&mut harness);
    press(&mut harness, Modifiers::COMMAND, Key::F);
    harness.step();
    text(&mut harness, "Welt");
    enter(&mut harness);
    run_until(&mut harness, "found", |e| !e.selection().is_empty());
    harness.step();
    screenshot(&mut harness, "search.png");

    let field = "Suchen in diesem Dokument";
    harness.get_by_label(field).focus();
    harness.step();
    press(&mut harness, Modifiers::COMMAND, Key::A);
    text(&mut harness, "Mond");
    enter(&mut harness);
    run_until(&mut harness, "not found", |e| e.not_found().is_some());

    harness.get_by_label(field).focus();
    harness.step();
    press(&mut harness, Modifiers::COMMAND, Key::A);
    text(&mut harness, "alte");
    // The window of Word, with what the pane was searching for.
    press(&mut harness, Modifiers::COMMAND, Key::H);
    harness.step();
    harness.get_by_label("Ersetzen durch:").focus();
    harness.step();
    text(&mut harness, "neue");
    screenshot(&mut harness, "replace.png");
    click(&mut harness, "Alle ersetzen");
    settle(&mut harness);
    assert!(editor(&mut harness).is_modified());
    click(&mut harness, "Abbrechen");
    click(&mut harness, "Schließen");

    // Alt+Q finds Word's terms.
    press(&mut harness, Modifiers::ALT, Key::Q);
    harness.step();
    text(&mut harness, "Querf");
    harness.step();
    screenshot(&mut harness, "command-search.png");
    enter(&mut harness);
    state_is(&mut harness, "Orientation", "IsLandscape");
    settle(&mut harness);

    let odt = files.join("search.odt");
    save(&mut harness, &odt);
    let written = content(&odt);
    assert!(written.contains("neue Welt, neue Stadt."), "{written}");
    assert!(xml(&odt, "styles.xml").contains("style:print-orientation=\"landscape\""));
}

#[test]
fn tables_are_inserted_and_changed() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("table", "de", 1400.0);
    tab(&mut harness, "Einfügen");
    screenshot(&mut harness, "tab-insert.png");
    click(&mut harness, "Tabelle");
    harness.step();
    screenshot(&mut harness, "table-grid.png");
    // Its centre: six columns, five rows.
    harness.get_all_by_label("Tabelle").last().unwrap().click();
    harness.step();
    run_until(&mut harness, "in table", |e| e.context() == "Table");
    text(&mut harness, "Zelle");
    settle(&mut harness);
    click(&mut harness, "Tabellenlayout");
    screenshot(&mut harness, "tab-table.png");
    click(&mut harness, "Zeile darunter einfügen");
    settle(&mut harness);
    click(&mut harness, "Spalte rechts einfügen");
    settle(&mut harness);
    let odt = files.join("table.odt");
    save(&mut harness, &odt);
    let content = xml(&odt, "content.xml");
    assert_eq!(content.matches("<table:table-row>").count(), 6, "{content}");
    // Seven columns: the cells of the first row.
    let first_row = content.split("</table:table-row>").next().unwrap();
    assert_eq!(
        first_row.matches("<table:table-cell ").count(),
        7,
        "{content}"
    );

    click(&mut harness, "Tabelle löschen");
    run_until(&mut harness, "out of table", |e| e.context() == "Text");
    settle(&mut harness);
    save(&mut harness, &odt);
    assert!(!xml(&odt, "content.xml").contains("<table:table "));
    assert!(harness.query_by_label("Tabellenlayout").is_none());
}

/// An 200 x 120 gradient as PNG.
fn picture(path: &std::path::Path) {
    let image = image::RgbImage::from_fn(200, 120, |x, y| image::Rgb([x as u8, 90, 200 - y as u8]));
    image.save(path).unwrap();
}

#[test]
fn a_picture_is_inserted_wrapped_and_resized() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("picture", "de", 1400.0);
    let png = files.join("Bild mit Leerzeichen.png");
    picture(&png);
    text(&mut harness, "Ein Bild: ");
    editor(&mut harness).insert_image(png);
    run_until(&mut harness, "picture", |e| {
        e.graphic().is_some() && e.context() == "Graphic"
    });
    settle(&mut harness);
    click(&mut harness, "Bildformat");
    click(&mut harness, "Quadrat");
    settle(&mut harness);
    screenshot(&mut harness, "picture.png");

    // Drag the lower right handle inwards.
    let before = editor(&mut harness).graphic().unwrap();
    let view = harness.get_by_label("Dokument").rect();
    let width = editor(&mut harness).document_size().unwrap().0;
    // At 100 % a point is 15 twips; the pages are centred.
    let origin = egui::pos2(view.center().x - width as f32 / 30.0, view.top() + 12.0);
    let twips = |x: i32, y: i32| origin + egui::vec2(x as f32, y as f32) / 15.0;
    let from = twips(before.x + before.width, before.y + before.height);
    let to = from - egui::vec2(60.0, 36.0);
    harness.drag_at(from);
    harness.step();
    harness.hover_at(to);
    harness.step();
    harness.drop_at(to);
    harness.step();
    run_until(&mut harness, "resized", |e| {
        e.graphic().is_some_and(|g| g.width < before.width - 300)
    });
    settle(&mut harness);

    let odt = files.join("picture.odt");
    save(&mut harness, &odt);
    let content = xml(&odt, "content.xml");
    assert!(content.contains("<draw:image"), "{content}");
    assert!(content.contains("style:wrap=\"parallel\""), "{content}");
}

#[test]
fn page_setup_header_footer_and_export() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("pages", "en", 1400.0);
    text(&mut harness, "First page");
    press(&mut harness, Modifiers::COMMAND, Key::Enter);
    text(&mut harness, "Second page");
    run_until(&mut harness, "two pages", |e| e.page_count() == 2);

    tab(&mut harness, "Insert");
    click(&mut harness, "Page Number");
    click(&mut harness, "Page Number at Bottom");
    settle(&mut harness);
    click(&mut harness, "Header");
    settle(&mut harness);
    text(&mut harness, "Letterhead");
    settle(&mut harness);

    let width = editor(&mut harness).document_size().unwrap().0;
    tab(&mut harness, "Layout");
    screenshot(&mut harness, "tab-layout.png");
    click(&mut harness, "Size");
    click(&mut harness, "Paper Size A5");
    run_until(&mut harness, "narrower", |e| {
        e.document_size().is_some_and(|size| size.0 < width)
    });
    click(&mut harness, "Margins");
    click(&mut harness, "Margins: Narrow");
    settle(&mut harness);
    click(&mut harness, "Orientation");
    click(&mut harness, "Landscape");
    state_is(&mut harness, "Orientation", "IsLandscape");
    settle(&mut harness);
    screenshot(&mut harness, "page-setup.png");

    let pdf = files.join("Pages.pdf");
    editor(&mut harness).export_pdf(pdf.clone());
    run_until(&mut harness, "exported", |e| e.notice().is_some());
    assert!(fs::read(&pdf).unwrap().starts_with(b"%PDF"));

    let odt = files.join("pages.odt");
    save(&mut harness, &odt);
    let styles = xml(&odt, "styles.xml");
    assert!(styles.contains("<text:page-number"), "{styles}");
    // LibreOffice may write one word in several pieces.
    let mut markup = false;
    let plain: String = styles
        .chars()
        .filter(|&c| {
            markup |= c == '<';
            let text = !markup;
            markup &= c != '>';
            text
        })
        .collect();
    assert!(plain.contains("Letterhead"), "{styles}");
    assert!(
        styles.contains("style:print-orientation=\"landscape\""),
        "{styles}"
    );
    // 210 x 148 mm with margins of 12.7 mm.
    assert!(styles.contains("fo:page-width=\"8.2681in\""), "{styles}");
    assert!(styles.contains("fo:margin-left=\"0.5in\""), "{styles}");
}

#[test]
fn a_right_click_offers_the_menu() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = new_document("menu", "de", 1000.0);
    text(&mut harness, "Wort");
    settle(&mut harness);
    let at = harness.get_by_label("Dokument").rect().center_top() + egui::vec2(0.0, 200.0);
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
    harness.step();
    screenshot(&mut harness, "context-menu.png");
    assert!(harness.query_by_label_contains("Absatz …").is_some());
}

#[test]
fn paste_buttons_and_recent_files() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("recent", "de", 1400.0);
    // The system answers a paste request with this event.
    click(&mut harness, "Nur Text einfügen");
    event(&mut harness, Event::Paste("Aus der Ablage".into()));
    settle(&mut harness);
    let first = files.join("Erster.odt");
    save(&mut harness, &first);
    assert!(content(&first).contains("Aus der Ablage"));

    editor(&mut harness).new_document();
    ready(&mut harness);
    // The status bar fills again for the next document.
    run_until(&mut harness, "page and words", |e| {
        !e.command_state("StatePageNumber").is_empty()
            && !e.command_state("StateWordCount").is_empty()
    });
    click(&mut harness, "Datei");
    settle(&mut harness);
    screenshot(&mut harness, "file-menu.png");
    click(&mut harness, "Erster.odt");
    run_until(&mut harness, "reopened", |e| {
        e.path() == Some(first.as_path()) && e.is_complete()
    });
}

/// Every tab in both languages and a narrow window, to look at.
#[test]
fn every_tab_can_be_shown() {
    if !installed() {
        return;
    }
    for (language, tabs) in [
        (
            "de",
            [
                "Start",
                "Einfügen",
                "Entwurf",
                "Layout",
                "Referenzen",
                "Überprüfen",
                "Ansicht",
            ],
        ),
        (
            "en",
            [
                "Home",
                "Insert",
                "Design",
                "Layout",
                "References",
                "Review",
                "View",
            ],
        ),
    ] {
        let (_files, mut harness) = new_document(&format!("tabs-{language}"), language, 1400.0);
        for (i, name) in tabs.iter().enumerate() {
            self::tab(&mut harness, name);
            harness.step();
            screenshot(&mut harness, &format!("tabs-{language}-{i}.png"));
        }
        tab(&mut harness, tabs[0]);
        for width in [1000.0, 700.0, 500.0] {
            harness.set_size(egui::vec2(width, 600.0));
            for _ in 0..8 {
                harness.step();
            }
            screenshot(&mut harness, &format!("narrow-{language}-{width}.png"));
        }
    }
}

#[test]
fn writer_has_no_status_views_and_no_new_design() {
    if !installed() {
        return;
    }
    const NEW_DESIGN: &str = "New Presentation from Design …";
    let files = temporary("writer-status");
    let mut harness = gui(files.join("backups"), "en");
    harness.set_size(egui::vec2(1400.0, 900.0));
    editor(&mut harness).new_document();
    ready(&mut harness);
    settle(&mut harness);

    harness.get_by_label("File").click();
    harness.step();
    harness.step();
    assert!(harness.query_by_label(NEW_DESIGN).is_none());
    press(&mut harness, egui::Modifiers::NONE, egui::Key::Escape);
    harness.step();

    let in_status = |harness: &Gui<'_>, label| {
        harness
            .query_all_by_label(label)
            .any(|node| node.rect().top() > 800.0)
    };
    assert!(in_status(&harness, "Page Width"));
    for label in ["Notes", "Normal", "Slide Sorter", "From Beginning"] {
        assert!(!in_status(&harness, label), "Writer shows {label}");
    }
}
