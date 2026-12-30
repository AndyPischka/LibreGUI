// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Helpers for the tests that drive Writer against a real LibreOffice,
//! headlessly. Screenshots go to `out/`.
#![allow(dead_code, unused_imports)]

use std::path::{Path, PathBuf};
use std::time::Duration;

use ::common::i18n::Texts;
use ::common::programs::EngineProgram;
use editor::Editor;
use eframe::egui;
use std::thread;
use std::time::Instant;
use writer::WriterModule;

pub use test_support::window as editor;
pub use test_support::{content, event, installed, press, run_until, screenshot, text, xml};

/// A pause before backups, in the harness's time, which runs a quarter second
/// per frame. Long enough for LibreOffice to have handled the input.
pub const PAUSE: f64 = 30.0;

pub type Gui<'a> = test_support::Gui<'a, Editor<WriterModule>>;

pub fn temporary(name: &str) -> PathBuf {
    test_support::temporary(env!("CARGO_TARGET_TMPDIR"), name)
}

/// A window without a document.
pub fn gui<'a>(backups: PathBuf, language: &'static str) -> Gui<'a> {
    test_support::gui(egui::vec2(1000.0, 700.0), move |ctx| {
        Editor::new(
            ctx,
            EngineProgram {
                path: env!("CARGO_BIN_EXE_writer").into(),
                ignore_display_scaling: false,
            },
            Texts::new(language),
            backups.clone(),
        )
    })
}

/// Lets LibreOffice work through queued input and repaint.
pub fn settle(harness: &mut Gui<'_>) {
    test_support::settle(harness, Duration::from_millis(600));
}

pub fn ready(harness: &mut Gui<'_>) {
    run_until(harness, "document", |editor| {
        editor.is_complete() && editor.cursor().is_some()
    });
}

pub fn save(harness: &mut Gui<'_>, path: &Path) {
    editor(harness).save_to(path.to_owned());
    run_until(harness, "saving", |editor| {
        editor.path() == Some(path) && !editor.is_modified() && editor.is_complete()
    });
    assert_eq!(editor(harness).notice(), None);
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
