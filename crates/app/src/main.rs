// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! LibreGUI. The same program also runs as the engine process (`--engine`).

// No console window behind the GUI in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use app::window::Start;

fn main() -> eframe::Result {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    if arguments.first().is_some_and(|a| a == app::ENGINE_FLAG) {
        engine_host::serve();
    }
    let program = std::env::current_exe().map_err(|e| eframe::Error::AppCreation(e.into()))?;
    let engine = program.with_file_name(format!("libregui-engine{}", std::env::consts::EXE_SUFFIX));
    eframe::run_native(
        "LibreGUI",
        eframe::NativeOptions::default(),
        Box::new(move |cc| {
            let texts = app::Texts::from_system();
            let mut editor = app::Editor::new(&cc.egui_ctx, engine, texts, app::backup_dir());
            match Start::from_arguments(&arguments) {
                Some(Start::Text) => editor.new_document(),
                Some(Start::Slides) => editor.new_presentation(),
                Some(Start::Design(name)) => editor.new_presentation_from_design(&name),
                None => match arguments.first() {
                    Some(path) => editor.open(PathBuf::from(path)),
                    // Like Word, but recovery is asked about first.
                    None => editor.new_document(),
                },
            }
            // Only now: the first document belongs in this window.
            editor.open_new_in(app::window::opener(program));
            Ok(Box::new(editor))
        }),
    )
}
