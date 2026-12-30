// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! What all three programs share: texts, looks, the engine connection and the
//! sidebar.

use std::path::PathBuf;

pub mod backup;
pub mod deck_gallery;
pub mod deck_navigator;
pub mod deck_styles;
pub mod decks;
pub mod engine;
pub mod extension_manager;
pub mod extension_panels;
pub mod file;
pub mod forms;
pub mod glyphs;
pub mod i18n;
pub mod icons;
pub mod input;
pub mod keys;
pub mod palette;
pub mod programs;
pub mod recent;
pub mod settings;
pub mod sidebar;
pub mod theme;
pub mod widgets;
pub mod window;

/// Where the programs keep backups.
pub fn backup_dir() -> PathBuf {
    engine_host::app_dir().join("backup")
}
