// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the user has chosen, kept for the next run.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The name for comments and changes.
    pub author: String,
    pub dark: bool,
    pub ruler: bool,
    #[serde(skip)]
    store: PathBuf,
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
