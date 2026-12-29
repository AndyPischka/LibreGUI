// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Spreadsheets. Everything here is reached only for documents of that kind.
//!
//! LibreOffice must never open a dialog, a list or a tooltip of its own: on
//! Windows that stops the engine for good. See docs/adr/0006-calc.md.

use std::thread;
use std::time::{Duration, Instant};

use protocol::{Axis, CalcReply, CalcRequest, Cell, Sheet, TILE_PX, tile_edge};

use crate::files::WorkDir;
use crate::{json_string, payload};

/// How long a function of the helper may take.
const PATIENCE: Duration = Duration::from_secs(60);

/// What was sent last, to send only what is new.
#[derive(Default)]
pub struct State {
    sheets: Option<(i32, Vec<Sheet>)>,
    geometry: Option<(i32, Axis, Axis)>,
}

impl State {
    /// The sheets and their geometry, as far as they differ from before.
    pub fn changes(&mut self, document: &lok::Document) -> Result<Vec<CalcReply>, lok::Error> {
        let mut replies = Vec::new();
        let sheets = (document.part()?, sheets(document)?);
        if self.sheets.as_ref() != Some(&sheets) {
            let (active, list) = sheets.clone();
            self.sheets = Some(sheets);
            replies.push(CalcReply::Sheets {
                active,
                sheets: list,
            });
        }
        let (columns, rows) = geometry(document)?;
        let geometry = (document.part()?, columns, rows);
        if self.geometry.as_ref() != Some(&geometry) {
            let (sheet, columns, rows) = geometry.clone();
            self.geometry = Some(geometry);
            replies.push(CalcReply::Geometry {
                sheet,
                columns,
                rows,
                density: lok::density(),
            });
        }
        Ok(replies)
    }

    pub fn request(
        &mut self,
        document: &lok::Document,
        work: &WorkDir,
        request: CalcRequest,
    ) -> Result<Vec<CalcReply>, lok::Error> {
        Ok(match request {
            // Handled where documents are opened.
            CalcRequest::New { .. } | CalcRequest::Language(_) => Vec::new(),
            CalcRequest::Tile { sheet, tile } => {
                if document.part()? != sheet {
                    return Ok(Vec::new());
                }
                let edge = tile_edge(tile.scale, lok::density());
                let pixels = document.paint_sheet_tile(TILE_PX, edge, (tile.col, tile.row))?;
                vec![CalcReply::Tile {
                    sheet,
                    tile,
                    pixels,
                }]
            }
            CalcRequest::Scale(scale) => {
                document.set_client_zoom(TILE_PX, tile_edge(scale, lok::density()))?;
                Vec::new()
            }
            CalcRequest::Sheet(number) => {
                document.set_part(number)?;
                self.changes(document)?
            }
            CalcRequest::Visible(area) => {
                document.set_visible_area(lok::Area {
                    x: area.x,
                    y: area.y,
                    width: area.width,
                    height: area.height,
                })?;
                Vec::new()
            }
            CalcRequest::Ask {
                id,
                name,
                arguments,
            } => {
                let json = ask(document, work, &name, &arguments);
                let mut replies = vec![CalcReply::Answer { id, json }];
                replies.extend(self.changes(document)?);
                replies
            }
        })
    }

    /// `None` for what is handled as in every other document.
    pub fn notification(
        &mut self,
        document: &lok::Document,
        event: &lok::Event,
    ) -> Result<Option<Vec<CalcReply>>, lok::Error> {
        use lok::callback;
        let text = event.payload.as_str();
        Ok(Some(match event.kind {
            callback::CELL_CURSOR => vec![CalcReply::Cell(cell(text))],
            callback::CELL_ADDRESS => vec![CalcReply::Address(text.to_owned())],
            callback::CELL_FORMULA => vec![CalcReply::Formula(text.to_owned())],
            callback::CALC_FUNCTION_LIST => vec![CalcReply::Functions(text.to_owned())],
            callback::TOOLTIP => vec![CalcReply::Tooltip(text.to_owned())],
            callback::CELL_AUTO_FILL_AREA => vec![CalcReply::FillHandle(payload::area(text))],
            callback::VALIDITY_LIST_BUTTON => vec![CalcReply::Choice(choice(text))],
            callback::SET_PART
            | callback::INVALIDATE_HEADER
            | callback::INVALIDATE_SHEET_GEOMETRY => self.changes(document)?,
            callback::WINDOW => match dialog(text) {
                Some((window, title)) => {
                    document.close_window(window)?;
                    vec![CalcReply::Refused { title }]
                }
                None => Vec::new(),
            },
            // Reports the sheets as well as the size.
            _ => return Ok(None),
        }))
    }
}

/// "x, y, width, height, column, row", or "EMPTY" while editing.
fn cell(payload: &str) -> Option<Cell> {
    let area = payload::area(payload)?;
    let mut rest = payload.split(',').skip(4).map(|n| n.trim().parse().ok());
    Some(Cell {
        area,
        column: rest.next()??,
        row: rest.next()??,
    })
}

/// "x, y, visible": the right edge and the top of the button.
fn choice(payload: &str) -> Option<protocol::Area> {
    let mut parts = payload.split(',').map(str::trim);
    let (x, y) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    (parts.next()? == "1").then_some(protocol::Area {
        x,
        y,
        width: 0,
        height: 0,
    })
}

/// The number and title of a dialog that has just been opened.
fn dialog(payload: &str) -> Option<(u32, String)> {
    let window: serde_json::Value = serde_json::from_str(payload).ok()?;
    if window["action"] != "created" || window["type"] != "dialog" {
        return None;
    }
    let number = window["id"].as_str()?.parse().ok()?;
    let title = window["title"].as_str().unwrap_or_default().to_owned();
    Some((number, title))
}

fn sheets(document: &lok::Document) -> Result<Vec<Sheet>, lok::Error> {
    (0..document.parts()?)
        .map(|number| {
            let info: serde_json::Value =
                serde_json::from_str(&document.part_info(number)?).unwrap_or_default();
            Ok(Sheet {
                name: document.part_name(number)?,
                visible: info["visible"] != "0",
                protected: info["protected"] == "1",
            })
        })
        .collect()
}

fn geometry(document: &lok::Document) -> Result<(Axis, Axis), lok::Error> {
    let json =
        document.command_values(c".uno:SheetGeometryData?columns=1&rows=1&sizes=1&hidden=1")?;
    let json: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let axis = |name: &str| {
        let part = |key: &str| json[name][key].as_str().unwrap_or_default();
        axis(part("sizes"), part("hidden"))
    };
    Ok((axis("columns"), axis("rows")))
}

/// `sizes` is "1280:2 2835:3 1280:16383 ": size and last index. `hidden` is
/// "0:0 2 1048575 ": shown up to 0, then hidden up to 2, then shown again.
fn axis(sizes: &str, hidden: &str) -> Axis {
    let sizes: Vec<(i32, i32)> = sizes
        .split_whitespace()
        .filter_map(|run| {
            let (size, last) = run.split_once(':')?;
            Some((size.parse().ok()?, last.parse().ok()?))
        })
        .collect();
    let mut off = hidden.starts_with('1');
    let mut runs: Vec<(i32, i32)> = Vec::new();
    let mut next = 0;
    let ends = hidden
        .split_whitespace()
        .filter_map(|end| end.rsplit(':').next()?.parse::<i32>().ok());
    for end in ends {
        for &(size, last) in &sizes {
            if last < next {
                continue;
            }
            let size = if off { 0 } else { size };
            let last = last.min(end);
            match runs.last_mut() {
                Some(run) if run.0 == size => run.1 = last,
                _ => runs.push((size, last)),
            }
            next = last + 1;
            if next > end {
                break;
            }
        }
        off = !off;
    }
    Axis { runs }
}

/// The helper writes its answer to a file. Any failure becomes `{"Error": …}`.
fn ask(document: &lok::Document, work: &WorkDir, name: &str, arguments: &str) -> String {
    let file = work.query_file();
    let _ = std::fs::remove_file(&file);
    let all = format!(
        r#"{{"File":{{"type":"string","value":{}}},"Name":{{"type":"string","value":{}}},"Arguments":{{"type":"string","value":{}}}}}"#,
        json_string(&file.to_string_lossy()),
        json_string(name),
        json_string(arguments),
    );
    let error = |text: &str| format!(r#"{{"Error":{}}}"#, json_string(text));
    if let Err(e) = document.post_command_with(c"libregui:calc", &all) {
        return error(&e.to_string());
    }
    let start = Instant::now();
    while start.elapsed() < PATIENCE {
        if let Ok(json) = std::fs::read_to_string(&file) {
            let _ = std::fs::remove_file(&file);
            return json;
        }
        thread::sleep(Duration::from_millis(5));
    }
    error("no answer")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_rows_have_no_height() {
        let rows = axis("850:0 256:4 276:1048575 ", "0:0 2 1048575 ");
        assert_eq!(rows.runs, [(850, 0), (0, 2), (256, 4), (276, 1048575)]);
        let plain = axis("1280:16383 ", "0:16383 ");
        assert_eq!(plain.runs, [(1280, 16383)]);
        let first = axis("1280:16383 ", "1:1 16383 ");
        assert_eq!(first.runs, [(0, 1), (1280, 16383)]);
    }

    #[test]
    fn cells() {
        let b2 = cell("1280, 256, 1269, 244, 1, 1").unwrap();
        assert_eq!((b2.area.x, b2.column, b2.row), (1280, 1, 1));
        assert_eq!(cell("EMPTY"), None);
    }

    #[test]
    fn only_new_dialogs_are_closed() {
        let new = r#"{"id":"1","action":"created","type":"dialog","size":"162, 107","title":"Information"}"#;
        assert_eq!(dialog(new), Some((1, "Information".into())));
        let size = r#"{"id":"1","action":"size_changed","size":"162, 107"}"#;
        assert_eq!(dialog(size), None);
    }
}
