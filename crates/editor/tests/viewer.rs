// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Runs the viewer headlessly against a real LibreOffice: open, scroll, zoom.
//! Skipped when LibreOffice is not installed. Screenshots go to `out/`.

use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use ::common::i18n::Texts;
use ::common::programs::EngineProgram;
use editor::{Editor, WriterModule};
use eframe::egui::{self, Key, Modifiers};
use egui_kittest::Harness;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn harness<'a>() -> Harness<'a, Option<Editor<WriterModule>>> {
    Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .wgpu()
        .build_ui_state(
            |ui, editor: &mut Option<Editor<WriterModule>>| {
                editor
                    .get_or_insert_with(|| {
                        Editor::new(
                            ui.ctx(),
                            EngineProgram {
                                path: env!("CARGO_BIN_EXE_editor-test-engine").into(),
                                ignore_display_scaling: false,
                            },
                            Texts::new("en"),
                            Path::new(env!("CARGO_TARGET_TMPDIR")).join("viewer-backups"),
                        )
                    })
                    .show(ui);
            },
            None,
        )
}

fn editor<'h>(
    harness: &'h mut Harness<'_, Option<Editor<WriterModule>>>,
) -> &'h mut Editor<WriterModule> {
    harness
        .state_mut()
        .as_mut()
        .expect("created in the first frame")
}

/// Runs frames until the visible part of the document is on screen.
fn wait_for_document(harness: &mut Harness<'_, Option<Editor<WriterModule>>>) -> Duration {
    let start = Instant::now();
    // Input takes a frame or two to show, so never accept the old state.
    for _ in 0..3 {
        harness.step();
    }
    loop {
        harness.step();
        let editor = editor(harness);
        assert_eq!(editor.error(), None);
        if editor.is_complete() {
            return start.elapsed();
        }
        assert!(start.elapsed() < Duration::from_secs(60), "timed out");
        thread::sleep(Duration::from_millis(10));
    }
}

fn screenshot(
    harness: &mut Harness<'_, Option<Editor<WriterModule>>>,
    name: &str,
) -> image::RgbaImage {
    let image = harness.render().expect("render");
    std::fs::create_dir_all(workspace().join("out")).unwrap();
    image.save(workspace().join("out").join(name)).unwrap();
    image
}

fn press(harness: &mut Harness<'_, Option<Editor<WriterModule>>>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
}

/// A document of several pages, each starting with its number.
fn long_document() -> PathBuf {
    let sample = std::fs::read_to_string(workspace().join("testdata/sample.fodt")).unwrap();
    let style = r#"<style:style style:name="Break" style:family="paragraph">
      <style:paragraph-properties fo:break-before="page"/>
    </style:style>
  </office:automatic-styles>"#;
    let pages: String = (2..=5)
        .map(|n| format!(r#"<text:p text:style-name="Break">Seite {n}</text:p>"#))
        .collect();
    let document = sample
        .replace("</office:automatic-styles>", style)
        .replace("</office:text>", &format!("{pages}</office:text>"));
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("long.fodt");
    std::fs::write(&path, document).unwrap();
    path
}

#[test]
fn open_scroll_and_zoom() {
    if !engine_host::program_dir().exists() {
        eprintln!("skipped: LibreOffice not found");
        return;
    }
    let mut harness = harness();
    harness.step();

    editor(&mut harness).open(long_document());
    println!("open       {:?}", wait_for_document(&mut harness));
    let first = screenshot(&mut harness, "viewer.png");

    // The view follows the text cursor.
    press(&mut harness, Modifiers::COMMAND, Key::End);
    let start = Instant::now();
    while editor(&mut harness).scroll_offset().y < 500.0 {
        harness.step();
        assert!(start.elapsed() < Duration::from_secs(20), "not scrolled");
        thread::sleep(Duration::from_millis(10));
    }
    println!("end        {:?}", wait_for_document(&mut harness));
    assert_ne!(first, screenshot(&mut harness, "viewer-end.png"));

    press(&mut harness, Modifiers::COMMAND, Key::Home);
    let start = Instant::now();
    while editor(&mut harness).scroll_offset().y > 200.0 {
        harness.step();
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "not scrolled back"
        );
        thread::sleep(Duration::from_millis(10));
    }
    wait_for_document(&mut harness);

    press(&mut harness, Modifiers::COMMAND, Key::Plus);
    press(&mut harness, Modifiers::COMMAND, Key::Plus);
    println!("zoom       {:?}", wait_for_document(&mut harness));
    assert_eq!(editor(&mut harness).zoom(), 1.5);
    screenshot(&mut harness, "viewer-zoomed.png");

    println!("tiles      {}", editor(&mut harness).cached_tiles());

    editor(&mut harness).open(workspace().join("testdata/sample.fodt"));
    println!("reopen     {:?}", wait_for_document(&mut harness));

    editor(&mut harness).open(workspace().join("testdata/missing.odt"));
    let start = Instant::now();
    while editor(&mut harness).error().is_none() {
        harness.step();
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "no error reported"
        );
        thread::sleep(Duration::from_millis(10));
    }
}
