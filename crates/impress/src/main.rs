// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! LibreGUI Impress: the program for presentations.

// No console window behind the GUI in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use app::DocKind;
use common::i18n::Texts;
use common::programs::{Program, Start};

/// What this executable is; the three programs differ only in these
/// constants and in the argument of `engine`.
const PROGRAM: Program = Program::Impress;
const KIND: DocKind = DocKind::Slides;
const TITLE: &str = "LibreGUI Impress";
const IGNORE_DISPLAY_SCALING: bool = false;

fn main() -> eframe::Result {
    // As the engine process when the command line asks for it; never
    // returns then.
    engine_host::serve_if_asked();
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let start = Start::from_arguments(&arguments).unwrap_or(Start::New);
    // What belongs to another program starts there, by its full path, and
    // this process ends without a window.
    if let Some(program) = start.program()
        && program != PROGRAM
    {
        program
            .open(&start)
            .map_err(|e| eframe::Error::AppCreation(e.into()))?;
        return Ok(());
    }
    let engine = common::programs::engine(IGNORE_DISPLAY_SCALING)
        .map_err(|e| eframe::Error::AppCreation(e.into()))?;
    eframe::run_native(
        TITLE,
        eframe::NativeOptions::default(),
        Box::new(move |cc| {
            let texts = Texts::from_system();
            let mut editor =
                app::Editor::new(&cc.egui_ctx, KIND, engine, texts, common::backup_dir());
            match &start {
                Start::New => match KIND {
                    DocKind::Text => editor.new_document(),
                    DocKind::Slides => editor.new_presentation(),
                },
                Start::File(path) => editor.open(path.clone()),
                Start::Design(name) => editor.new_presentation_from_design(name),
            }
            // Only now: the first document belongs in this window.
            editor.open_programs_with(common::programs::launcher());
            Ok(Box::new(editor))
        }),
    )
}
