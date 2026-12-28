// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

fn main() -> eframe::Result {
    let argument = std::env::args_os().nth(1);
    if argument.as_deref().is_some_and(|a| a == app::ENGINE_FLAG) {
        engine_host::serve();
    }
    let program = std::env::current_exe().map_err(|e| eframe::Error::AppCreation(e.into()))?;
    eframe::run_native(
        "LibreGui Calc",
        eframe::NativeOptions::default(),
        Box::new(move |cc| {
            let texts = app::Texts::from_system();
            let backups = app::backup_dir();
            let mut editor = calc::SheetEditor::new(&cc.egui_ctx, program, texts, backups);
            match argument {
                Some(path) => editor.open(PathBuf::from(path)),
                None => editor.new_document(),
            }
            Ok(Box::new(editor))
        }),
    )
}
