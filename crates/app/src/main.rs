//! LibreGui. The same program also runs as the engine process (`--engine`).

// No console window behind the GUI in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

fn main() -> eframe::Result {
    let argument = std::env::args_os().nth(1);
    if argument.as_deref().is_some_and(|a| a == app::ENGINE_FLAG) {
        engine_host::serve();
    }
    let program = std::env::current_exe().map_err(|e| eframe::Error::AppCreation(e.into()))?;
    eframe::run_native(
        "LibreGui",
        eframe::NativeOptions::default(),
        Box::new(move |cc| {
            let mut viewer = app::Viewer::new(&cc.egui_ctx, program, app::Texts::from_system());
            if let Some(path) = argument {
                viewer.open(PathBuf::from(path));
            }
            Ok(Box::new(viewer))
        }),
    )
}
