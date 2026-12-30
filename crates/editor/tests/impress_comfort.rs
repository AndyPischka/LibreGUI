// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Impress access keys and localized hints for missing functions (M7.2/M7.3).

mod common;

use common::*;
use editor::ImpressModule;
use eframe::egui::{self, Event, Key, Modifiers};
use egui_kittest::kittest::Queryable as _;

/// Every window in these tests is one of Impress.
type Gui<'a> = common::Gui<'a, ImpressModule>;

const WIDTH: f32 = 1400.0;
const TRANSITION_COMMAND: &str = "Übergang auf alle anwenden";

fn new_presentation(harness: &mut Gui<'_>) {
    editor(harness).new_presentation();
    ready_slides(harness, 1);
    settle(harness);
}

fn key(harness: &mut Gui<'_>, modifiers: Modifiers, key: Key) {
    press(harness, modifiers, key);
    // Access-key offers and their badges follow their widgets by a frame.
    harness.step();
}

fn presentation(name: &str) -> (std::path::PathBuf, Gui<'static>) {
    let files = temporary(name);
    let mut harness = gui_slides(files.join("backups"), "de");
    harness.set_size(egui::vec2(WIDTH, 760.0));
    new_presentation(&mut harness);
    (files, harness)
}

/// Exact duplicates are ambiguous, and so is a tip that prefixes another one:
/// `Tips::press_text` accepts the shorter tip as soon as it is typed.
fn tip_collisions(tips: &[String]) -> Vec<String> {
    let mut collisions = Vec::new();
    for (i, a) in tips.iter().enumerate() {
        for (j, b) in tips.iter().enumerate().skip(i + 1) {
            if a == b {
                collisions.push(format!("duplicate {a:?} at visible positions {i} and {j}"));
            } else if b.starts_with(a) {
                collisions.push(format!("prefix collision: {a:?} prefixes {b:?}"));
            } else if a.starts_with(b) {
                collisions.push(format!("prefix collision: {b:?} prefixes {a:?}"));
            }
        }
    }
    collisions
}

#[test]
fn alt_and_f10_show_slide_tabs_and_the_active_tab_has_unique_command_tips() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = presentation("impress-comfort-tabs");

    key(&mut harness, Modifiers::NONE, Key::F10);
    let f10_tabs = editor(&mut harness).key_tips();
    println!("F10 Impress tab tips: {f10_tabs:?}");
    screenshot(&mut harness, "impress-keytips.png");

    key(&mut harness, Modifiers::NONE, Key::Escape);
    // A tap is Alt down in one frame and Alt up in the next. Not on macOS,
    // where Option types characters; F10 is the only way there.
    let alt_tabs = if cfg!(target_os = "macos") {
        f10_tabs.clone()
    } else {
        for modifiers in [Modifiers::ALT, Modifiers::NONE] {
            harness.event(Event::ModifiersChanged(modifiers));
            harness.step();
        }
        harness.step();
        editor(&mut harness).key_tips()
    };
    println!("Alt Impress tab tips: {alt_tabs:?}");

    key(&mut harness, Modifiers::NONE, Key::Escape);
    key(&mut harness, Modifiers::NONE, Key::F10);
    key(&mut harness, Modifiers::NONE, Key::R);
    harness.step();
    let command_tips = editor(&mut harness).key_tips();
    let collisions = tip_collisions(&command_tips);
    println!(
        "Active Start command tips ({}): {command_tips:?}",
        command_tips.len()
    );
    println!("Active Start access-tip collisions: {collisions:?}");
    // Capture the active tab as well, so the visible badges can be inspected.
    screenshot(&mut harness, "impress-keytips.png");

    for label in [
        "Start",
        "Einfügen",
        "Entwurf",
        "Übergänge",
        "Animationen",
        "Bildschirmpräsentation",
        "Überprüfen",
        "Ansicht",
    ] {
        assert!(
            harness.query_all_by_label(label).next().is_some(),
            "slide tab {label:?} is not visible"
        );
    }
    assert!(
        harness.query_all_by_label("Referenzen").next().is_none(),
        "Writer's Referenzen tab leaked into Impress"
    );
    assert_eq!(alt_tabs, f10_tabs, "Alt and F10 showed different tabs");
    assert!(
        !command_tips.is_empty(),
        "selecting Start with F10, R showed no command tips"
    );
    assert!(
        collisions.is_empty(),
        "visible access-tip collisions on Start: {collisions:#?}"
    );
    let expected: Vec<String> = ["D", "R", "I", "U", "Ä", "V", "L", "P", "F"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(
        f10_tabs, expected,
        "Impress tabs must include Ä for Übergänge, not only an ASCII fallback"
    );
}

#[test]
fn every_slide_tab_has_unique_visible_command_tips() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = presentation("impress-comfort-all-tabs");
    key(&mut harness, Modifiers::NONE, Key::F10);
    for (tab, shortcut) in [
        ("Start", Key::R),
        ("Einfügen", Key::I),
        ("Entwurf", Key::U),
        ("Animationen", Key::V),
        ("Bildschirmpräsentation", Key::L),
        ("Überprüfen", Key::P),
        ("Ansicht", Key::F),
    ] {
        key(&mut harness, Modifiers::NONE, shortcut);
        screenshot(&mut harness, &format!("impress-tips-{tab}.png"));
        let tips = editor(&mut harness).key_tips();
        let collisions = tip_collisions(&tips);
        eprintln!("{tab} command tips: {tips:?}; collisions: {collisions:?}");
        assert!(!tips.is_empty(), "no command tips on {tab}");
        assert!(collisions.is_empty(), "collisions on {tab}: {collisions:?}");
        key(&mut harness, Modifiers::NONE, Key::Escape);
    }

    // Übergänge uses a text event because egui::Key has no Ä variant.
    harness.event(Event::Text("ä".into()));
    harness.step();
    let tips = editor(&mut harness).key_tips();
    let collisions = tip_collisions(&tips);
    eprintln!("Übergänge command tips: {tips:?}; collisions: {collisions:?}");
    assert!(!tips.is_empty());
    assert!(
        collisions.is_empty(),
        "collisions on Übergänge: {collisions:?}"
    );
}

#[test]
fn umlaut_text_after_f10_selects_uebergaenge() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = presentation("impress-comfort-umlaut-text");
    key(&mut harness, Modifiers::NONE, Key::F10);
    let tabs = editor(&mut harness).key_tips();

    // German keyboards report the character as text; Key::name() has no Ä.
    event(&mut harness, Event::Text("ä".to_owned()));
    harness.step();
    harness.step();
    let selected = harness.query_by_label(TRANSITION_COMMAND).is_some();
    println!("F10 then Event::Text(\"ä\"): tabs={tabs:?}, transitions visible={selected}");

    assert!(
        tabs.contains(&"Ä".to_owned()),
        "the tab offer itself is not Ä: {tabs:?}"
    );
    assert!(
        selected,
        "Event::Text(\"ä\") did not select Übergänge; visible tips: {:?}",
        editor(&mut harness).key_tips()
    );
}

#[test]
fn direct_alt_plus_umlaut_text_selects_uebergaenge() {
    // macOS has no Alt access keys.
    if cfg!(target_os = "macos") || !installed() {
        return;
    }
    let (_files, mut harness) = presentation("impress-comfort-direct-alt-text");

    // Keep Alt held through the text frame. event_modifiers would queue the
    // release in the same frame, while direct text handling reads current Alt.
    harness.event(Event::ModifiersChanged(Modifiers::ALT));
    harness.event(Event::Text("Ä".to_owned()));
    harness.step();
    harness.event(Event::ModifiersChanged(Modifiers::NONE));
    harness.step();
    harness.step();

    let selected = harness.query_by_label(TRANSITION_COMMAND).is_some();
    println!("direct Alt + Event::Text(\"Ä\"): transitions visible={selected}");
    assert!(
        selected,
        "direct Alt + Event::Text(\"Ä\") did not select Übergänge"
    );
}

#[test]
fn impress_command_search_finds_localized_missing_hints_and_alternatives() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = presentation("impress-comfort-missing");
    key(&mut harness, Modifiers::ALT, Key::Q);

    let cases = [
        (
            "Abschnitte",
            "Abschnitte gibt es hier nicht.",
            "Bearbeite Namen und Grenzen der Abschnitte in LibreOffice Impress.",
        ),
        (
            "SmartArt",
            "SmartArt gibt es hier nicht.",
            "Formen über Start › Formen einfügen und bei Bedarf gruppieren.",
        ),
        (
            "Morphen",
            "Übergang „Morphen“ gibt es hier nicht.",
            "Verwende stattdessen den Übergang „Verblassen“.",
        ),
        (
            "Aufzeichnen",
            "Aufzeichnen gibt es hier nicht.",
            "Verwende ein Programm für Bildschirmaufnahmen.",
        ),
    ];
    let mut failures = Vec::new();
    for (query, hint, alternative) in cases {
        // Replace the preceding query through the real focused text field.
        key(&mut harness, Modifiers::COMMAND, Key::A);
        text(&mut harness, query);
        harness.step();
        harness.step();
        let hint_found = harness.query_by_label(hint).is_some();
        let alternative_found = harness.query_by_label(alternative).is_some();
        println!(
            "Impress search {query:?}: localized hint={hint_found}, alternative={alternative_found}; hint={hint:?}; alternative={alternative:?}"
        );
        if !hint_found {
            failures.push(format!("{query:?}: missing hint {hint:?}"));
        }
        if !alternative_found {
            failures.push(format!("{query:?}: missing alternative {alternative:?}"));
        }
    }
    assert!(
        failures.is_empty(),
        "localized Impress missing-function results failed: {failures:#?}"
    );
}
