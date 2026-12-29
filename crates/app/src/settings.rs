// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! What the user has chosen, kept for the next run.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// What can be chosen as the language of the interface; "" is the system's.
pub const LANGUAGES: [&str; 3] = ["", "de", "en"];

/// What the quick access bar in the title can hold.
pub const QUICK: [&str; 8] = [
    "new",
    "open",
    "save",
    "print",
    "export-pdf",
    "undo",
    "redo",
    "spelling",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The name for comments and changes.
    pub author: String,
    pub dark: bool,
    pub ruler: bool,
    /// The open deck of the sidebar.
    pub sidebar: Option<String>,
    /// The speaker-notes panel below a presentation.
    pub notes: bool,
    /// Offered above what the mouse selects.
    pub mini_toolbar: bool,
    /// In the menus of a right click.
    pub context_icons: bool,
    /// "odt" or "docx", for new documents.
    pub default_format: String,
    pub language: String,
    pub quick: Vec<String>,
    #[serde(skip)]
    store: PathBuf,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            author: String::new(),
            dark: false,
            ruler: false,
            sidebar: None,
            notes: false,
            mini_toolbar: true,
            context_icons: true,
            default_format: "odt".into(),
            language: String::new(),
            quick: ["save", "undo", "redo"].map(str::to_owned).into(),
            store: PathBuf::new(),
        }
    }
}

impl Settings {
    pub fn load(store: PathBuf) -> Self {
        let text = fs::read_to_string(&store).unwrap_or_default();
        let mut settings: Self = serde_json::from_str(&text).unwrap_or_else(|e| {
            if !text.is_empty() {
                eprintln!("{}: {e}", store.display());
            }
            Self::default()
        });
        if settings.author.is_empty() {
            let account = std::env::var("USERNAME").or_else(|_| std::env::var("USER"));
            settings.author = account.unwrap_or_default();
        }
        // Only what is offered; the file may have been edited.
        if settings.default_format != "docx" {
            settings.default_format = "odt".into();
        }
        settings.store = store;
        settings
    }

    /// Takes over what another program of ours has saved since.
    pub fn reload(&mut self) {
        *self = Self::load(std::mem::take(&mut self.store));
    }

    /// Changes one setting here and in the file, keeping what other windows
    /// have saved there.
    pub fn change(&mut self, change: impl Fn(&mut Settings)) {
        change(self);
        let mut saved = Self::load(self.store.clone());
        change(&mut saved);
        saved.save();
    }

    pub fn save(&self) {
        if let Some(directory) = self.store.parent() {
            let _ = fs::create_dir_all(directory);
        }
        let text = serde_json::to_string_pretty(self).expect("plain data");
        if let Err(e) = fs::write(&self.store, text) {
            eprintln!("{}: {e}", self.store.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_keeps_what_another_window_saved() {
        let directory =
            std::env::temp_dir().join(format!("libregui-settings-{}", std::process::id()));
        let store = directory.join("settings.json");
        let mut first = Settings::load(store.clone());
        let mut second = Settings::load(store.clone());
        first.change(|settings| settings.dark = true);
        second.change(|settings| settings.ruler = true);
        let saved = Settings::load(store);
        assert!(saved.dark && saved.ruler);
        fs::remove_dir_all(directory).unwrap();
    }
}
