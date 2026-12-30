// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! LibreGUI Calc: the program for spreadsheets.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use common::programs::{Program, Start};

/// What this executable is; the three programs differ only in these
/// constants and in the argument of `engine`.
const PROGRAM: Program = Program::Calc;
const TITLE: &str = "LibreGUI Calc";

fn main() -> eframe::Result {
    // As the engine process when the command line asks for it; never
    // returns then. Calc draws as on a screen of 96 DPI (ADR 0006).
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
    let engine =
        common::programs::engine(true).map_err(|e| eframe::Error::AppCreation(e.into()))?;
    eframe::run_native(
        TITLE,
        eframe::NativeOptions::default(),
        Box::new(move |cc| {
            let texts = common::i18n::Texts::from_system();
            let backups = common::backup_dir();
            let mut editor = calc::SheetEditor::new(&cc.egui_ctx, engine, texts, backups);
            match &start {
                Start::File(path) => editor.open(path.clone()),
                // A design belongs to Impress and was handed over above.
                _ => editor.new_document(),
            }
            // Only now: the first workbook belongs in this window.
            editor.open_programs_with(common::programs::launcher());
            Ok(Box::new(editor))
        }),
    )
}
