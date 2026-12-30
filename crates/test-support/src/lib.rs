// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Helpers for the tests that drive a program's window against a real
//! LibreOffice, without showing it. Screenshots go to `out/`.

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use common::window::Window;
use eframe::egui::{self, Event, Key, Modifiers, Vec2};
use egui_kittest::Harness;

/// A window of the program `W`, created in its first frame.
pub type Gui<'a, W> = Harness<'a, Option<W>>;

/// Whether LibreOffice is there. Every test begins with this question.
pub fn installed() -> bool {
    let installed = engine_host::program_dir().exists();
    if !installed {
        eprintln!("skipped: LibreOffice not found");
    }
    installed
}

/// An empty directory below `base` for the files of one test; `base` is the
/// test's `CARGO_TARGET_TMPDIR`.
pub fn temporary(base: &str, name: &str) -> PathBuf {
    let directory = Path::new(base).join(name);
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    directory
}

/// A window of `size` that `create` fills.
pub fn gui<'a, W: Window + 'a>(
    size: Vec2,
    mut create: impl FnMut(&egui::Context) -> W + 'a,
) -> Gui<'a, W> {
    let mut harness = Harness::builder().with_size(size).wgpu().build_ui_state(
        move |ui, window: &mut Option<W>| {
            window.get_or_insert_with(|| create(ui.ctx())).show(ui);
        },
        None,
    );
    harness.step();
    harness
}

pub fn window<'h, W>(harness: &'h mut Gui<'_, W>) -> &'h mut W {
    harness.state_mut().as_mut().expect("created")
}

/// Draws until `done` is true.
#[track_caller]
pub fn run_until<W: Window>(
    harness: &mut Gui<'_, W>,
    what: &str,
    mut done: impl FnMut(&mut W) -> bool,
) {
    let start = Instant::now();
    loop {
        harness.step();
        if done(window(harness)) {
            return;
        }
        if start.elapsed() > Duration::from_secs(60) {
            panic!("timed out: {what}, {}", window(harness).describe());
        }
        thread::sleep(Duration::from_millis(10));
    }
}

/// Lets LibreOffice work through queued input and repaint, for at least
/// `pause`.
#[track_caller]
pub fn settle<W: Window>(harness: &mut Gui<'_, W>, pause: Duration) {
    let start = Instant::now();
    while start.elapsed() < pause {
        harness.step();
        thread::sleep(Duration::from_millis(10));
    }
    run_until(harness, "painting", |window| window.is_complete());
}

pub fn event<W>(harness: &mut Gui<'_, W>, event: Event) {
    harness.event(event);
    harness.step();
}

pub fn text<W>(harness: &mut Gui<'_, W>, text: &str) {
    for c in text.chars() {
        event(harness, Event::Text(c.to_string()));
    }
}

pub fn press<W>(harness: &mut Gui<'_, W>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.step();
}

/// Saves the window as `out/<name>`. Look at it: tests do not see ugliness.
pub fn screenshot<W>(harness: &mut Gui<'_, W>, name: &str) {
    let image = harness.render().expect("render");
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out");
    fs::create_dir_all(&out).unwrap();
    image.save(out.join(name)).unwrap();
}

/// A member of a document file, such as "content.xml".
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

/// The text of an ODT, ODP or DOCX file, without markup.
pub fn content(path: &Path) -> String {
    let member = match path.extension().unwrap().to_str().unwrap() {
        "docx" => "word/document.xml",
        _ => "content.xml",
    };
    let mut plain = String::new();
    let mut tag = false;
    for c in xml(path, member).chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => plain.push(c),
            _ => {}
        }
    }
    plain
}
