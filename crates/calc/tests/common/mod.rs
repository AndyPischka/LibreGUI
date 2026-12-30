// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Helpers for the tests that drive the window against a real LibreOffice,
//! without showing it. Screenshots go to `out/`.
#![allow(dead_code)]

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use ::common::programs::EngineProgram;
use calc::SheetEditor;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

pub type Gui<'a> = Harness<'a, Option<SheetEditor>>;

/// Whether LibreOffice is there. Every test begins with this question.
pub fn installed() -> bool {
    let installed = engine_host::program_dir().exists();
    if !installed {
        eprintln!("skipped: LibreOffice not found");
    }
    installed
}

/// An empty directory for the files of one test.
pub fn temporary(name: &str) -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    directory
}

/// A window without a document.
pub fn gui<'a>(backups: PathBuf, language: &'static str) -> Gui<'a> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1200.0, 760.0))
        .wgpu()
        .build_ui_state(
            move |ui, editor: &mut Option<SheetEditor>| {
                editor
                    .get_or_insert_with(|| {
                        SheetEditor::new(
                            ui.ctx(),
                            EngineProgram {
                                path: env!("CARGO_BIN_EXE_calc").into(),
                                ignore_display_scaling: true,
                            },
                            calc::texts(language),
                            backups.clone(),
                        )
                    })
                    .show(ui);
            },
            None,
        );
    harness.step();
    harness
}

/// A window with an empty document, and the directory of the test.
pub fn new_document<'a>(name: &str, language: &'static str) -> (PathBuf, Gui<'a>) {
    let files = temporary(name);
    let mut harness = gui(files.join("backups"), language);
    editor(&mut harness).new_document();
    ready(&mut harness);
    (files, harness)
}

pub fn editor<'h>(harness: &'h mut Gui<'_>) -> &'h mut SheetEditor {
    harness.state_mut().as_mut().expect("created")
}

/// Draws until `done` is true.
#[track_caller]
pub fn run_until(
    harness: &mut Gui<'_>,
    what: &str,
    mut done: impl FnMut(&mut SheetEditor) -> bool,
) {
    let start = Instant::now();
    loop {
        harness.step();
        if done(editor(harness)) {
            return;
        }
        if start.elapsed() > Duration::from_secs(60) {
            let editor = editor(harness);
            panic!(
                "timed out: {what}, error {:?}, notice {:?}, at {:?}, formula {:?}, complete {}",
                editor.error(),
                editor.notice(),
                editor.address(),
                editor.formula(),
                editor.is_complete(),
            );
        }
        thread::sleep(Duration::from_millis(10));
    }
}

#[track_caller]
pub fn ready(harness: &mut Gui<'_>) {
    run_until(harness, "document", |editor| {
        editor.is_complete() && !editor.address().is_empty()
    });
}

/// Lets LibreOffice work through queued input and repaint.
#[track_caller]
pub fn settle(harness: &mut Gui<'_>) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(500) {
        harness.step();
        thread::sleep(Duration::from_millis(10));
    }
    run_until(harness, "painting", |editor| editor.is_complete());
}

pub fn event(harness: &mut Gui<'_>, event: Event) {
    harness.event(event);
    harness.step();
}

pub fn text(harness: &mut Gui<'_>, text: &str) {
    for c in text.chars() {
        event(harness, Event::Text(c.to_string()));
    }
}

pub fn press(harness: &mut Gui<'_>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.step();
}

/// Moves to `cell` and types `content` with Enter.
#[track_caller]
pub fn put(harness: &mut Gui<'_>, cell: &str, content: &str) {
    go(harness, cell);
    editor(harness).enter(content);
    settle(harness);
}

/// Selects `cells`, such as "B2" or "A1:C4", and waits until it is done.
#[track_caller]
pub fn go(harness: &mut Gui<'_>, cells: &str) {
    editor(harness).go_to(cells);
    run_until(harness, cells, |editor| editor.address() == cells);
}

/// `cell` contains `content`, as the formula bar shows it.
#[track_caller]
pub fn expect(harness: &mut Gui<'_>, cell: &str, content: &str) {
    go(harness, cell);
    run_until(harness, content, |editor| editor.formula() == content);
}

/// The language of LibreOffice itself, "de" or "en", as opposed to the
/// language of the window. The helper writes a formula with its English
/// name, which every LibreOffice understands, and the formula bar shows the
/// name in the language of the user interface. The probe works in Z100:Z102,
/// which no test uses, and undoes what it wrote, so the document is as it was.
#[track_caller]
pub fn libreoffice_language(harness: &mut Gui<'_>) -> &'static str {
    let back = editor(harness).address().to_owned();
    put(harness, "Z100", "1");
    put(harness, "Z101", "2");
    go(harness, "Z102");
    run(harness, "auto-average");
    // The formula of the current cell is reported when the cursor moves.
    go(harness, "Z102");
    run_until(harness, "the language of LibreOffice", |editor| {
        editor.formula().contains("AVERAGE") || editor.formula().contains("MITTELWERT")
    });
    let reported = editor(harness).formula();
    let language = match reported {
        "=MITTELWERT(Z100:Z101)" => "de",
        "=AVERAGE(Z100:Z101)" => "en",
        other => panic!("LibreOffice reports the probe formula as {other:?}"),
    };
    // Three entries went into the sheet; three undos take them out again.
    for _ in 0..3 {
        editor(harness).uno(".uno:Undo");
    }
    settle(harness);
    go(harness, &back);
    settle(harness);
    language
}

/// Runs a command by its id and waits for LibreOffice.
#[track_caller]
pub fn run(harness: &mut Gui<'_>, id: &str) {
    editor(harness).run(id);
    settle(harness);
}

/// LibreOffice reports `value` for a command, such as "Bold".
#[track_caller]
pub fn state_is(harness: &mut Gui<'_>, name: &str, value: &str) {
    run_until(harness, name, |editor| editor.command_state(name) == value);
}

pub fn click(harness: &mut Gui<'_>, at: Pos2) {
    drag(harness, at, at);
}

/// Clicks the button, entry or box with this name.
#[track_caller]
pub fn click_label(harness: &mut Gui<'_>, label: &str) {
    harness.get_by_label(label).click();
    // Pressing, letting go and what follows take a frame each.
    for _ in 0..3 {
        harness.step();
    }
}

/// Presses at `from`, moves to `to` and lets go.
pub fn drag(harness: &mut Gui<'_>, from: Pos2, to: Pos2) {
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    event(harness, Event::PointerMoved(from));
    event(harness, button(from, true));
    if from != to {
        event(harness, Event::PointerMoved(from + (to - from) * 0.5));
        event(harness, Event::PointerMoved(to));
    }
    event(harness, button(to, false));
}

#[track_caller]
pub fn save(harness: &mut Gui<'_>, path: &Path) {
    editor(harness).save_to(path.to_owned());
    run_until(harness, "saving", |editor| {
        editor.path() == Some(path) && !editor.is_modified() && editor.is_complete()
    });
    assert_eq!(editor(harness).notice(), None);
}

/// A member of an ODS or XLSX file, such as "content.xml".
pub fn xml(path: &Path, member: &str) -> String {
    let mut archive = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut xml = String::new();
    archive
        .by_name(member)
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

/// Saves the window as `out/<name>`. Look at it: tests do not see ugliness.
pub fn screenshot(harness: &mut Gui<'_>, name: &str) {
    let image = harness.render().expect("render");
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out");
    fs::create_dir_all(&out).unwrap();
    image.save(out.join(name)).unwrap();
}
