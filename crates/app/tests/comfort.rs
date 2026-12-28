// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! What makes the change from Word easier (M5): access keys, the mini toolbar,
//! the ruler, copying formatting, the dark style and accessibility.

mod common;

use std::thread;
use std::time::Duration;

use common::*;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;

const WIDTH: f32 = 1400.0;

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

fn click(harness: &mut Gui<'_>, label: &str) {
    appears(harness, label);
    harness.get_by_label(label).click();
    harness.step();
    harness.step();
}

fn keys(harness: &mut Gui<'_>, keys: &[Key]) {
    for &key in keys {
        press(harness, Modifiers::NONE, key);
        // The letters follow their widgets by a frame.
        harness.step();
    }
}

/// Where the start of a new A4 document's first line is, at 100 %.
fn first_line(harness: &mut Gui<'_>) -> egui::Pos2 {
    let cursor = editor(harness).cursor().unwrap();
    let view = harness.get_by_label("Dokument").rect();
    let origin = egui::pos2(view.center().x - 12474.0 / 30.0, view.top() + 12.0);
    origin + egui::vec2(cursor.x as f32, (cursor.y + cursor.height / 2) as f32) / 15.0
}

fn drag(harness: &mut Gui<'_>, from: egui::Pos2, to: egui::Pos2) {
    harness.drag_at(from);
    harness.step();
    harness.hover_at(to);
    harness.step();
    harness.drop_at(to);
    harness.step();
}

#[test]
fn access_keys_reach_the_ribbon_and_the_file_menu() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("keytips", "de", WIDTH);
    text(&mut harness, "Wort");
    press(&mut harness, Modifiers::COMMAND, Key::A);
    settle(&mut harness);

    // F10, R for "Start", 1 for bold. The letters do not reach the text.
    keys(&mut harness, &[Key::F10]);
    screenshot(&mut harness, "keytips-tabs.png");
    keys(&mut harness, &[Key::R]);
    screenshot(&mut harness, "keytips-home.png");
    keys(&mut harness, &[Key::Num1]);
    state_is(&mut harness, "Bold", "true");

    // Alt on its own does what F10 does; Escape leaves again.
    // Not on macOS, where Option types characters; F10 is the way there.
    if cfg!(not(target_os = "macos")) {
        for modifiers in [Modifiers::ALT, Modifiers::NONE] {
            harness.event(Event::ModifiersChanged(modifiers));
            harness.step();
        }
        keys(&mut harness, &[Key::F, Key::Escape, Key::Escape]);

        // Alt and a tab's letter together.
        press(&mut harness, Modifiers::ALT, Key::C);
        harness.step();
        appears(&mut harness, "Inhaltsverzeichnis");
    }

    // D opens the File menu, N makes a new document.
    keys(&mut harness, &[Key::F10, Key::D]);
    screenshot(&mut harness, "keytips-file.png");
    let odt = files.join("keys.odt");
    keys(&mut harness, &[Key::Escape, Key::Escape]);
    save(&mut harness, &odt);
    let written = content(&odt);
    assert!(
        written.contains("Wort") && !written.contains("Wortr"),
        "{written}"
    );
    keys(&mut harness, &[Key::F10, Key::D, Key::N]);
    run_until(&mut harness, "new", |e| {
        e.path().is_none() && e.is_complete()
    });
}

/// No letters may be the beginning of others on the same screen.
fn distinct(harness: &mut Gui<'_>, place: &str) {
    harness.step();
    let letters = editor(harness).key_tips();
    assert!(letters.len() > 1, "{place}: {letters:?}");
    for (i, a) in letters.iter().enumerate() {
        for (j, b) in letters.iter().enumerate() {
            assert!(i == j || !b.starts_with(a.as_str()), "{place}: {a} and {b}");
        }
    }
}

#[test]
fn no_two_access_keys_get_in_each_others_way() {
    if !installed() {
        return;
    }
    // The letter of the File menu, then those of the other tabs.
    for (language, file, tabs) in [
        (
            "de",
            Key::D,
            [Key::R, Key::I, Key::S, Key::C, Key::P, Key::F],
        ),
        (
            "en",
            Key::F,
            [Key::H, Key::N, Key::P, Key::S, Key::R, Key::W],
        ),
    ] {
        let name = format!("tips-{language}");
        let (_, mut harness) = new_document(&name, language, WIDTH);
        keys(&mut harness, &[Key::F10]);
        distinct(&mut harness, &format!("{language} tabs"));
        keys(&mut harness, &[file]);
        distinct(&mut harness, &format!("{language} file menu"));
        keys(&mut harness, &[Key::Escape, Key::Escape]);
        for tab in tabs {
            keys(&mut harness, &[Key::F10, tab]);
            distinct(&mut harness, &format!("{language} tab {tab:?}"));
            keys(&mut harness, &[Key::Escape, Key::Escape]);
        }
    }
}

#[test]
fn a_selection_with_the_mouse_offers_the_mini_toolbar() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("mini", "de", WIDTH);
    let start = first_line(&mut harness);
    text(&mut harness, "Markiere diese Worte");
    settle(&mut harness);
    drag(&mut harness, start, start + egui::vec2(200.0, 0.0));
    run_until(&mut harness, "selection", |e| !e.selection().is_empty());
    harness.step();
    // Bold is in the ribbon and, lower, in the toolbar.
    let bold = harness.query_all_by_label("Fett").count();
    assert_eq!(bold, 2);
    screenshot(&mut harness, "mini-toolbar.png");
    harness
        .get_all_by_label("Fett")
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap()
        .click();
    harness.step();
    state_is(&mut harness, "Bold", "true");
    let odt = files.join("mini.odt");
    save(&mut harness, &odt);
    assert!(xml(&odt, "content.xml").contains("fo:font-weight=\"bold\""));

    // Typing puts it away.
    press(&mut harness, Modifiers::NONE, Key::End);
    harness.step();
    assert_eq!(harness.query_all_by_label("Fett").count(), 1);
}

#[test]
fn formatting_is_copied_and_applied() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("format", "de", WIDTH);
    text(&mut harness, "Vorlage");
    press(&mut harness, Modifiers::NONE, Key::Enter);
    text(&mut harness, "Ziel");
    press(&mut harness, Modifiers::COMMAND, Key::Home);
    press(&mut harness, Modifiers::SHIFT, Key::End);
    // Keys and commands reach LibreOffice by different queues.
    settle(&mut harness);
    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    state_is(&mut harness, "Bold", "true");
    settle(&mut harness);
    let format = |harness: &mut Gui<'_>, key| {
        // The system reports only the release of these.
        let modifiers = Modifiers::COMMAND | Modifiers::SHIFT;
        let release = Event::Key {
            key,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers,
        };
        harness.event_modifiers(release, modifiers);
        harness.step();
        settle(harness);
    };
    format(&mut harness, Key::C);
    press(&mut harness, Modifiers::COMMAND, Key::End);
    press(&mut harness, Modifiers::SHIFT, Key::Home);
    settle(&mut harness);
    format(&mut harness, Key::V);
    state_is(&mut harness, "Bold", "true");
    let odt = files.join("format.odt");
    save(&mut harness, &odt);
    let written = xml(&odt, "content.xml");
    // The target's paragraph is bold now.
    let end = written.find(">Ziel<").expect("the line");
    let style = written[..end].rsplit("text:style-name=\"").next().unwrap();
    let style = style.split('"').next().unwrap();
    let start = format!("style:name=\"{style}\"");
    let properties = written.split(&start).nth(1).expect("style");
    let properties = properties.split("</style:style>").next().unwrap();
    assert!(properties.contains("fo:font-weight=\"bold\""), "{written}");
}

#[test]
fn the_ruler_shows_and_moves_indents() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("ruler", "de", WIDTH);
    text(&mut harness, "Ein Absatz mit Einzug.");
    click(&mut harness, "Ansicht");
    click(&mut harness, "Lineal");
    appears(&mut harness, "Einzug links");
    settle(&mut harness);
    let marker = harness.get_by_label("Einzug links").rect().center();
    // Two centimetres are 1134 twips, 75.6 points at 100 %.
    drag(&mut harness, marker, marker + egui::vec2(76.0, 0.0));
    settle(&mut harness);
    screenshot(&mut harness, "ruler.png");
    let moved = harness.get_by_label("Einzug links").rect().center();
    assert!(
        (moved.x - marker.x - 75.6).abs() < 4.0,
        "{marker:?} {moved:?}"
    );
    let odt = files.join("ruler.odt");
    save(&mut harness, &odt);
    let written = xml(&odt, "content.xml");
    assert!(
        written.contains("fo:margin-left=\"2cm\"") || written.contains("fo:margin-left=\"0.787"),
        "{written}"
    );
}

#[test]
fn the_dark_style_is_kept_and_f6_leaves_the_document() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("dark", "de", WIDTH);
    click(&mut harness, "Ansicht");
    click(&mut harness, "Dunkler Stil");
    settle(&mut harness);
    assert!(harness.ctx.global_style().visuals.dark_mode);
    screenshot(&mut harness, "dark.png");
    let settings = std::fs::read_to_string(files.join("settings.json")).unwrap();
    assert!(settings.contains("\"dark\": true"), "{settings}");

    // With the keyboard on the ribbon, typed letters stay out of the text.
    click(&mut harness, "Start");
    text(&mut harness, "a");
    settle(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::F6);
    harness.step();
    harness.step();
    text(&mut harness, "nicht im Text");
    press(&mut harness, Modifiers::NONE, Key::F6);
    harness.step();
    harness.step();
    text(&mut harness, "bc");
    let odt = files.join("dark.odt");
    save(&mut harness, &odt);
    let written = content(&odt);
    assert!(written.contains("abc"), "{written}");
    assert!(!written.contains("nicht im Text"), "{written}");
}

/// Everything a screen reader can act on has a name, on every tab.
#[test]
fn every_control_has_a_name() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = new_document("names", "de", WIDTH);
    let mut unnamed = Vec::new();
    for tab in [
        "Start",
        "Einfügen",
        "Entwurf",
        "Layout",
        "Referenzen",
        "Überprüfen",
        "Ansicht",
    ] {
        harness
            .get_all_by_label(tab)
            .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
            .unwrap()
            .click();
        harness.step();
        harness.step();
        use egui::Role as R;
        let found = harness.query_all(egui_kittest::kittest::By::new().predicate(|node| {
            matches!(
                node.role(),
                R::Button | R::CheckBox | R::RadioButton | R::Slider | R::TextInput | R::ComboBox
            ) && node.label().is_none_or(|label| label.trim().is_empty())
        }));
        for node in found {
            unnamed.push(format!("{tab}: {:?}", node.rect()));
        }
    }
    assert!(unnamed.is_empty(), "{unnamed:#?}");
}

/// Screenshots at 200 % scaling in a window of a small laptop.
#[test]
fn everything_fits_at_twice_the_scale() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = new_document("scale", "de", WIDTH);
    harness.set_pixels_per_point(2.0);
    harness.set_size(egui::vec2(640.0, 360.0));
    settle(&mut harness);
    screenshot(&mut harness, "scale-200.png");
    editor(&mut harness).run("paragraph-dialog");
    appears(&mut harness, "OK");
    harness.step();
    screenshot(&mut harness, "scale-200-dialog.png");
    let ok = harness.get_by_label("OK").rect();
    assert!(ok.bottom() <= 360.0, "{ok:?}");
    let button = harness.get_by_label("OK").rect().center();
    harness.event(Event::PointerMoved(button));
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos: button,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.step();
    }
    assert!(!editor(&mut harness).has_dialog());
}
