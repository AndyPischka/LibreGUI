// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What LibreOffice reports about the place where the cursor is.

use std::collections::HashMap;

use protocol::Area;

#[derive(Default)]
pub struct Formatting {
    /// Chosen by the user rather than reported, shown as pressed buttons.
    pub dark: bool,
    pub ruler: bool,
    /// By command name without ".uno:".
    pub states: HashMap<String, String>,
    /// Such as "Text", "Table" or "Graphic".
    pub context: String,
    /// The frame of the selected image, in twips.
    pub graphic: Option<Area>,
    /// The installed fonts.
    pub fonts: Vec<String>,
}

impl Formatting {
    pub fn value(&self, name: &str) -> &str {
        self.states.get(name).map_or("", String::as_str)
    }

    /// Whether a toggle is on.
    pub fn is_on(&self, name: &str) -> bool {
        self.value(name) == "true"
    }

    pub fn is_possible(&self, name: &str) -> bool {
        self.value(name) != "disabled"
    }

    pub fn is_landscape(&self) -> bool {
        self.value("Orientation") == "IsLandscape"
    }

    pub fn in_table(&self) -> bool {
        self.context == "Table"
    }

    pub fn at_image(&self) -> bool {
        self.graphic.is_some() && self.context == "Graphic"
    }

    /// The gallery's style at the cursor, by command id.
    pub fn style(&self) -> Option<&'static str> {
        // LibreOfficeKit reports its English names.
        Some(match self.value("StyleApply") {
            "Default Paragraph Style" | "Standard" => "style-normal",
            "Heading 1" => "style-heading1",
            "Heading 2" => "style-heading2",
            "Heading 3" => "style-heading3",
            "Title" => "style-title",
            "Subtitle" => "style-subtitle",
            _ => return None,
        })
    }

    /// The font names in LibreOfficeKit's answer for ".uno:CharFontName".
    pub fn set_fonts(&mut self, json: &str) {
        let Ok(values) = serde_json::from_str::<serde_json::Value>(json) else {
            return;
        };
        if let Some(fonts) = values["commandValues"].as_object() {
            self.fonts = fonts.keys().cloned().collect();
            self.fonts.sort_by_key(|name| name.to_lowercase());
        }
    }
}
