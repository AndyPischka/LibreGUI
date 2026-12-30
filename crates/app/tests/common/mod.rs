// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Helpers for the tests that drive the editor against a real LibreOffice,
//! headlessly. Screenshots go to `out/`.
#![allow(dead_code, unused_imports)]

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use ::common::i18n::Texts;
use ::common::programs::EngineProgram;
use app::DocKind;
use app::Editor;
use eframe::egui::{self, Event, Key, Modifiers};
use egui_kittest::Harness;

/// A pause before backups, in the harness's time, which runs a quarter second
/// per frame. Long enough for LibreOffice to have handled the input.
pub const PAUSE: f64 = 30.0;

pub type Gui<'a> = Harness<'a, Option<Editor>>;

pub fn temporary(name: &str) -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    directory
}

pub fn gui<'a>(backups: PathBuf, language: &'static str) -> Gui<'a> {
    gui_with_kind(backups, language, DocKind::Text)
}

/// A window of Impress, for the tests of presentations.
pub fn gui_slides<'a>(backups: PathBuf, language: &'static str) -> Gui<'a> {
    gui_with_kind(backups, language, DocKind::Slides)
}

pub fn gui_with_kind<'a>(backups: PathBuf, language: &'static str, kind: DocKind) -> Gui<'a> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .wgpu()
        .build_ui_state(
            move |ui, editor: &mut Option<Editor>| {
                editor
                    .get_or_insert_with(|| {
                        Editor::new(
                            ui.ctx(),
                            kind,
                            EngineProgram {
                                path: env!("CARGO_BIN_EXE_app-test-engine").into(),
                                ignore_display_scaling: false,
                            },
                            Texts::new(language),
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

pub fn editor<'h>(harness: &'h mut Gui<'_>) -> &'h mut Editor {
    harness.state_mut().as_mut().expect("created")
}

pub fn run_until(harness: &mut Gui<'_>, what: &str, mut done: impl FnMut(&mut Editor) -> bool) {
    let start = Instant::now();
    loop {
        harness.step();
        if done(editor(harness)) {
            return;
        }
        if start.elapsed() > Duration::from_secs(60) {
            let editor = editor(harness);
            panic!(
                "timed out: {what}, error {:?}, notice {:?}, path {:?}, modified {}, complete {}, context {:?}, object {:?}, cursor {:?}, slide {} of {:?}",
                editor.error(),
                editor.notice(),
                editor.path(),
                editor.is_modified(),
                editor.is_complete(),
                editor.context(),
                editor.object(),
                editor.cursor(),
                editor.current_slide(),
                // Whether each slide is selected.
                editor
                    .slides()
                    .iter()
                    .map(|slide| slide.selected)
                    .collect::<Vec<_>>(),
            );
        }
        thread::sleep(Duration::from_millis(10));
    }
}

/// Lets LibreOffice work through queued input and repaint.
pub fn settle(harness: &mut Gui<'_>) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(600) {
        harness.step();
        thread::sleep(Duration::from_millis(10));
    }
    run_until(harness, "painting", |editor| editor.is_complete());
}

pub fn ready(harness: &mut Gui<'_>) {
    run_until(harness, "document", |editor| {
        editor.is_complete() && editor.cursor().is_some()
    });
}

/// A presentation has no text cursor at first.
pub fn ready_slides(harness: &mut Gui<'_>, count: usize) {
    run_until(harness, "slides", |editor| {
        editor.is_complete() && editor.slides().len() == count
    });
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

pub fn save(harness: &mut Gui<'_>, path: &Path) {
    editor(harness).save_to(path.to_owned());
    run_until(harness, "saving", |editor| {
        editor.path() == Some(path) && !editor.is_modified() && editor.is_complete()
    });
    assert_eq!(editor(harness).notice(), None);
}

/// The text of an ODT or DOCX file, without markup.
pub fn content(path: &Path) -> String {
    let member = match path.extension().unwrap().to_str().unwrap() {
        "docx" => "word/document.xml",
        _ => "content.xml",
    };
    let mut archive = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut xml = String::new();
    archive
        .by_name(member)
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    let mut plain = String::new();
    let mut tag = false;
    for c in xml.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => plain.push(c),
            _ => {}
        }
    }
    plain
}

pub fn screenshot(harness: &mut Gui<'_>, name: &str) {
    let image = harness.render().expect("render");
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out");
    fs::create_dir_all(&out).unwrap();
    image.save(out.join(name)).unwrap();
}

pub fn installed() -> bool {
    let installed = engine_host::program_dir().exists();
    if !installed {
        eprintln!("skipped: LibreOffice not found");
    }
    installed
}

/// A member of an ODT file as it is.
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

/// A new document in a window of the given width.
pub fn new_document<'a>(name: &str, language: &'static str, width: f32) -> (PathBuf, Gui<'a>) {
    let files = temporary(name);
    let mut harness = gui(files.join("backups"), language);
    harness.set_size(egui::vec2(width, 760.0));
    editor(&mut harness).new_document();
    ready(&mut harness);
    // LibreOffice reports the states when it is idle.
    run_until(&mut harness, "states", |e| {
        !e.command_state("StyleApply").is_empty()
    });
    (files, harness)
}

pub fn state_is(harness: &mut Gui<'_>, name: &str, value: &str) {
    let start = Instant::now();
    loop {
        harness.step();
        let current = editor(harness).command_state(name).to_owned();
        if current == value {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "{name} is {current:?}, not {value:?}"
        );
        thread::sleep(Duration::from_millis(10));
    }
}
