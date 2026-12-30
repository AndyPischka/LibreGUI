// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! What LibreOffice reports about the place where the cursor is.

use std::collections::HashMap;

use protocol::{Area, Object};

#[derive(Default)]
pub struct Formatting {
    /// Chosen by the user rather than reported, shown as pressed buttons.
    pub dark: bool,
    pub ruler: bool,
    /// The balloons beside the pages.
    pub comments: bool,
    /// App-owned presentation panes, chosen by the user rather than UNO state.
    pub outline_pane: bool,
    pub selection_pane: bool,
    pub sidebar: bool,
    /// By command name without ".uno:".
    pub states: HashMap<String, String>,
    /// Such as "Text", "Table" or "Graphic".
    pub context: String,
    /// Whether text input is active in a table cell or another text object.
    pub cursor: bool,
    /// Animation rows and the selected row, for command availability.
    pub effect_count: usize,
    pub effect_selected: usize,
    /// The frame of the selected image, in twips.
    pub graphic: Option<Area>,
    /// The complete selection on a slide, including angle and kind.
    pub object: Option<Object>,
    /// The installed fonts.
    pub fonts: Vec<String>,
}

/// What the helper reports about one slide.
#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct SlideInfo {
    pub transition_type: i32,
    pub transition_subtype: i32,
    pub transition_direction: bool,
    pub transition_duration: f32,
    pub transition_fade_color: i32,
    /// 0 on click, 1 automatically.
    pub change: i32,
    /// Seconds until the next slide.
    pub duration: i32,
    pub is_footer_visible: bool,
    pub footer_text: String,
    pub is_page_number_visible: bool,
    pub is_date_time_visible: bool,
    pub is_date_time_fixed: bool,
    pub date_time_text: String,
    pub layout: i32,
    pub visible: bool,
    pub notes: String,
    /// -1 without a solid background.
    pub background: i32,
    pub effects: Vec<Effect>,
}

/// One animation effect and its target object.
#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Effect {
    pub preset: String,
    pub start: i32,
    /// Place of the object on the slide; -1 if unknown.
    pub shape: i32,
    pub name: String,
    /// Geometry in 1/100 mm.
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub duration: f32,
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
