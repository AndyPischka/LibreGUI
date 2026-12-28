// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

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
    /// The speaker-notes panel below a presentation.
    pub notes: bool,
    /// Offered above what the mouse selects.
    pub mini_toolbar: bool,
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
            notes: false,
            mini_toolbar: true,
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
