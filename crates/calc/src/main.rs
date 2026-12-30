// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

fn main() -> eframe::Result {
    let argument = std::env::args_os().nth(1);
    if argument.as_deref().is_some_and(|a| a == app::ENGINE_FLAG) {
        // Before LibreOffice is loaded.
        engine_host::ignore_display_scaling();
        engine_host::serve();
    }
    let program = std::env::current_exe().map_err(|e| eframe::Error::AppCreation(e.into()))?;
    let window = program.clone();
    eframe::run_native(
        "LibreGUI Calc",
        eframe::NativeOptions::default(),
        Box::new(move |cc| {
            let texts = app::Texts::from_system();
            let backups = app::backup_dir();
            let mut editor = calc::SheetEditor::new(&cc.egui_ctx, program, texts, backups);
            match argument {
                Some(path) => editor.open(PathBuf::from(path)),
                None => editor.new_document(),
            }
            // Only now: the first workbook belongs in this window.
            editor.open_new_in(Box::new(move || {
                std::process::Command::new(&window).spawn()?;
                Ok(())
            }));
            Ok(Box::new(editor))
        }),
    )
}
