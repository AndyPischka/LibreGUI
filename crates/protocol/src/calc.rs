// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! What only spreadsheets need. Writer's messages stay as they are; these
//! travel inside [`crate::Request::Calc`] and [`crate::Reply::Calc`].

use serde::{Deserialize, Serialize};

use crate::{Area, TILE_PX, TileId};

/// The edge of a tile in the units in which LibreOffice paints spreadsheets:
/// twips, enlarged by `density`, the system's DPI divided by 96.
///
/// Always a little less than exact. LibreOffice cuts the pixels of a column off
/// after the point; with the exact value 64 pixels could come out as 63.9999.
/// And a multiple of 8, so that the engine can paint a margin of an eighth
/// without changing the scale.
pub fn tile_edge(scale: u32, density: f64) -> i32 {
    let exact = f64::from(TILE_PX) * 15.0 * 1000.0 * density / f64::from(scale);
    ((exact.ceil() as i32 - 1) / 8 * 8).max(8)
}

/// Device pixels per twip, exactly as LibreOffice calculates them. The width
/// of a column in pixels is `(twips * this) as i32`, and at least 1.
pub fn pixels_per_twip(scale: u32, density: f64) -> f64 {
    f64::from(TILE_PX) * density / f64::from(tile_edge(scale, density))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CalcRequest {
    /// An empty spreadsheet; `sheet` is the name of its only sheet.
    New { language: String, sheet: String },
    /// How numbers and dates are written from the next document on, such as
    /// "de-DE". Without it "1,5" is a text.
    Language(String),
    /// Answered by [`CalcReply::Tile`], unless another sheet is active by then.
    Tile { sheet: i32, tile: TileId },
    /// The `scale` of the tiles from now on, in which cursors are reported.
    Scale(u32),
    /// Makes the sheet with this number, counted from 0, the active one.
    Sheet(i32),
    /// What is on screen, so that Page Down moves by a screen.
    Visible(Area),
    /// Calls the function `name` of `helper/libregui_calc.py`; `arguments` is
    /// a JSON object. Answered by [`CalcReply::Answer`] with the same `id`.
    Ask {
        id: u32,
        name: String,
        arguments: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sheet {
    pub name: String,
    pub visible: bool,
    pub protected: bool,
}

/// The widths of all columns or the heights of all rows: each entry is a size
/// in twips and the last index that has it. Hidden ones have the size 0.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Axis {
    pub runs: Vec<(i32, i32)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CalcReply {
    Sheets {
        active: i32,
        sheets: Vec<Sheet>,
    },
    Geometry {
        sheet: i32,
        columns: Axis,
        rows: Axis,
        /// For [`pixels_per_twip`].
        density: f64,
    },
    /// `TILE_PX` x `TILE_PX` premultiplied RGBA.
    Tile {
        sheet: i32,
        tile: TileId,
        #[serde(with = "serde_bytes")]
        pixels: Vec<u8>,
    },
    /// The cell with the cursor; `None` while it is being edited.
    Cell(Option<Cell>),
    /// Such as "B2" or "A1:C4".
    Address(String),
    /// What the formula bar shows.
    Formula(String),
    /// The small square that extends the selection.
    FillHandle(Option<Area>),
    /// The active cell has a list to choose from; its button is here.
    Choice(Option<Area>),
    /// The functions that fit what is being typed, as LibreOfficeKit's JSON,
    /// or a word such as "hidetip".
    Functions(String),
    /// A tooltip as LibreOfficeKit's JSON, such as the arguments of the
    /// function the cursor is in.
    Tooltip(String),
    /// LibreOffice wanted to show a message box; it has been closed.
    Refused {
        title: String,
    },
    /// What a function of the helper returned: `{"Result": ...}` or
    /// `{"Error": "..."}`.
    Answer {
        id: u32,
        json: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub area: Area,
    pub column: i32,
    pub row: i32,
}
