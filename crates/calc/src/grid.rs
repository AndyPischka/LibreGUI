// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The sheet: headers, cells, selection, frozen parts, scrolling, the mouse.
//!
//! All positions are device pixels at the current scale, counted from the
//! corner of cell A1. Twips appear only where LibreOffice is spoken to.

use std::collections::HashMap;

use common::i18n::Texts;
use common::input::{COMMAND, SHIFT};
use eframe::egui::{
    self, Align2, Color32, ColorImage, CursorIcon, EventFilter, FontId, Id, Key, Pos2, Rect, Sense,
    Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};
use protocol::{
    Area, Axis, CalcRequest, Cell, Edit, MouseKind, Request, TILE_PX, TileId, pixels_per_twip,
};

use crate::lines::{Lines, Range, cell_name, letters};

pub const ZOOM_MIN: f32 = 0.25;
pub const ZOOM_MAX: f32 = 4.0;
/// Tile requests under way at once; more would delay the reaction to typing.
const MAX_IN_FLIGHT: usize = 6;
/// Enough for about 160 MiB of textures.
const CAPACITY: usize = 640;
/// Points taken by the row numbers, the column letters and the scroll bars.
const ROW_HEADER: f32 = 44.0;
const COLUMN_HEADER: f32 = 20.0;
const BAR: f32 = 14.0;
/// How close to the edge of a header the pointer resizes it, in points.
const GRAB: f32 = 4.0;
/// Edge of the square that extends the selection, in points.
const HANDLE: f32 = 6.0;
/// Edge of the buttons of filters and lists at 100 %, in points.
const BUTTON: f32 = 20.0;
/// Edge of the arrows that LibreOffice draws into filtered headings at 100 %,
/// which ours cover together with their frame.
const ARROW: f32 = 19.0;
const DOUBLE_CLICK: f64 = 0.4;
const ACCENT: Color32 = Color32::from_rgb(16, 124, 65);

/// What the user did on the sheet.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Edit(Edit),
    /// Select cells, written like "B2", "A1:C4", "B:C" or "2:3".
    Select(String),
    SelectAll,
    /// Extend `source` over `target`, which contains it.
    Fill {
        source: Range,
        target: Range,
    },
    /// New size of columns or rows in twips; `None` for the best one.
    Resize {
        columns: bool,
        first: i32,
        last: i32,
        size: Option<i32>,
    },
    /// The button of a filter was clicked: place in [`Grid::filters`], column.
    Filter {
        index: usize,
        column: i32,
    },
    /// The arrow of a field of a PivotTable was clicked: place in
    /// [`Grid::pivot_buttons`].
    PivotList(usize),
    /// The list button beside the active cell was clicked.
    Choose,
}

/// The cell with the arrow of a field of a PivotTable.
#[derive(Debug, Clone, PartialEq)]
pub struct PivotButton {
    pub table: String,
    /// One, or all row fields behind the one arrow of the compact layout.
    pub fields: Vec<String>,
    /// Some entries are hidden.
    pub filtered: bool,
    pub column: i32,
    pub row: i32,
}

/// Where the filter buttons are.
#[derive(Debug, Clone, PartialEq)]
pub struct Filter {
    /// The whole table, such as "A1:C20".
    pub range: String,
    pub row: i32,
    pub first: i32,
    pub last: i32,
    /// The columns that have a condition.
    pub filtered: Vec<i32>,
}

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Cells,
    /// From this column or row on.
    Headers {
        columns: bool,
        from: i32,
    },
    Size {
        columns: bool,
        index: i32,
    },
    Fill,
}

struct Tile {
    texture: TextureHandle,
    stale: bool,
    used: u64,
}

/// A part of the window that scrolls as one; without frozen cells the only one.
#[derive(Clone, Copy)]
struct Pane {
    rect: Rect,
    /// The position in its upper left corner.
    from: (i64, i64),
}

pub struct Grid {
    pub zoom: f32,
    scale: u32,
    density: f64,
    axes: (Axis, Axis),
    columns: Lines,
    rows: Lines,
    pub sheet: i32,
    /// Frozen columns and rows.
    frozen: (i32, i32),
    /// The first position of the part that scrolls.
    offset: (i64, i64),
    /// Where the other sheets were scrolled to: first column and row.
    places: HashMap<i32, (i32, i32)>,
    tiles: HashMap<TileId, Tile>,
    clock: u64,
    in_flight: HashMap<TileId, bool>,
    /// Every visible tile is current.
    pub complete: bool,
    pub cell: Option<Cell>,
    /// The selection, if it is one block.
    pub range: Option<Range>,
    /// The selection as LibreOffice draws it, for several blocks. In twips.
    pub blocks: Vec<Area>,
    /// The text cursor while a cell is edited, in twips.
    pub caret: Option<Area>,
    pub editing: bool,
    /// Where the text cursor was drawn, while a cell is edited.
    pub caret_at: Option<Rect>,
    pub filters: Vec<Filter>,
    /// The pivot tables of the sheet. Their cells open lists of LibreOffice
    /// when clicked, which would block it, so clicks only move the cursor.
    pub pivots: Vec<Range>,
    pub pivot_buttons: Vec<PivotButton>,
    /// Right edge and top of the list button, in twips.
    pub choice: Option<Area>,
    /// The end of the used cells, in twips.
    pub used: (i32, i32),
    reveal: bool,
    drag: Option<Drag>,
    pointer: Pos2,
    click: (f64, Pos2, i32),
    /// The size of the scrolling part in pixels.
    size: (i64, i64),
    /// What was last told to LibreOffice.
    told: (u32, Option<Area>),
    /// Pixels per point of the window.
    dense: f32,
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            scale: 0,
            density: 1.0,
            axes: Default::default(),
            columns: Lines::default(),
            rows: Lines::default(),
            sheet: 0,
            frozen: (0, 0),
            offset: (0, 0),
            places: HashMap::new(),
            tiles: HashMap::new(),
            clock: 0,
            in_flight: HashMap::new(),
            complete: false,
            cell: None,
            range: None,
            blocks: Vec::new(),
            caret: None,
            editing: false,
            caret_at: None,
            filters: Vec::new(),
            pivots: Vec::new(),
            pivot_buttons: Vec::new(),
            choice: None,
            used: (0, 0),
            reveal: false,
            drag: None,
            pointer: Pos2::ZERO,
            click: (f64::NEG_INFINITY, Pos2::ZERO, 0),
            size: (0, 0),
            told: (0, None),
            dense: 1.0,
        }
    }
}

impl Grid {
    fn ratio(&self) -> f64 {
        pixels_per_twip(self.scale.max(1), self.density)
    }

    fn pixels(&self, twips: i32) -> i64 {
        (f64::from(twips) * self.ratio()).round() as i64
    }

    fn twips(&self, pixels: i64) -> i32 {
        ((pixels as f64 + 0.5) / self.ratio()) as i32
    }

    /// Another sheet is shown from now on.
    pub fn show_sheet(&mut self, sheet: i32) {
        if sheet == self.sheet {
            return;
        }
        let here = (self.columns.at(self.offset.0), self.rows.at(self.offset.1));
        self.places.insert(self.sheet, here);
        self.sheet = sheet;
        self.tiles.clear();
        self.in_flight.clear();
        self.filters.clear();
        self.pivots.clear();
        self.pivot_buttons.clear();
        self.choice = None;
        self.drag = None;
        self.told.1 = None;
    }

    pub fn set_geometry(&mut self, sheet: i32, columns: Axis, rows: Axis, density: f64) {
        self.show_sheet(sheet);
        let place = self
            .places
            .remove(&sheet)
            .unwrap_or((self.columns.at(self.offset.0), self.rows.at(self.offset.1)));
        self.density = density;
        self.axes = (columns, rows);
        self.measure(place);
        self.invalidate(None);
    }

    /// Calculates the positions anew and scrolls to the cell `place`.
    fn measure(&mut self, place: (i32, i32)) {
        let ratio = self.ratio();
        self.columns = Lines::new(&self.axes.0, ratio);
        self.rows = Lines::new(&self.axes.1, ratio);
        self.offset = (self.columns.start(place.0), self.rows.start(place.1));
        self.limit();
    }

    pub fn freeze(&mut self, columns: i32, rows: i32) {
        self.frozen = (columns, rows);
        self.limit();
    }

    /// The frozen part never scrolls into view a second time.
    fn limit(&mut self) {
        let (x, y) = (
            self.columns.start(self.frozen.0),
            self.rows.start(self.frozen.1),
        );
        let last_x = self.columns.start(self.columns.count() - 1);
        let last_y = self.rows.start(self.rows.count() - 1);
        self.offset.0 = self.offset.0.min(last_x).max(x);
        self.offset.1 = self.offset.1.min(last_y).max(y);
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
    }

    /// Follows zoom and window; `true` if positions changed.
    fn rescale(&mut self, dense: f32) {
        self.dense = dense;
        let scale = (self.zoom * dense * 1000.0).round() as u32;
        if scale != self.scale {
            let place = (self.columns.at(self.offset.0), self.rows.at(self.offset.1));
            self.scale = scale;
            self.tiles.clear();
            self.in_flight.clear();
            self.measure(place);
        }
    }

    pub fn set_cell(&mut self, cell: Option<Cell>) {
        if cell.is_some() && self.cell != cell {
            self.reveal = true;
        }
        self.cell = cell.or(self.cell);
        self.editing = cell.is_none();
    }

    pub fn invalidate(&mut self, area: Option<Area>) {
        let edge = i64::from(TILE_PX);
        // One pixel more on each side: LibreOffice rounds.
        let area = area.map(|a| {
            (
                self.pixels(a.x) - 1,
                self.pixels(a.y) - 1,
                self.pixels(a.x.saturating_add(a.width)) + 1,
                self.pixels(a.y.saturating_add(a.height)) + 1,
            )
        });
        let hit = |tile: &TileId| {
            let (x, y) = (i64::from(tile.col) * edge, i64::from(tile.row) * edge);
            area.is_none_or(|(x0, y0, x1, y1)| x < x1 && x + edge > x0 && y < y1 && y + edge > y0)
        };
        for (id, tile) in &mut self.tiles {
            tile.stale |= hit(id);
        }
        for (id, changed) in &mut self.in_flight {
            *changed |= hit(id);
        }
    }

    pub fn tile_arrived(&mut self, ctx: &egui::Context, sheet: i32, id: TileId, pixels: &[u8]) {
        if sheet != self.sheet || id.scale != self.scale {
            return;
        }
        let stale = self.in_flight.remove(&id).unwrap_or(false);
        let size = [TILE_PX as usize; 2];
        if pixels.len() != size[0] * size[1] * 4 {
            return;
        }
        let image = ColorImage::from_rgba_premultiplied(size, pixels);
        let texture = ctx.load_texture("cells", image, TextureOptions::NEAREST);
        self.clock += 1;
        let used = self.clock;
        self.tiles.insert(
            id,
            Tile {
                texture,
                stale,
                used,
            },
        );
        while self.tiles.len() > CAPACITY {
            let oldest = self.tiles.iter().min_by_key(|(_, t)| t.used);
            let Some(oldest) = oldest.map(|(id, _)| *id) else {
                break;
            };
            self.tiles.remove(&oldest);
        }
    }

    /// The frozen parts and the one that scrolls, inside `cells`.
    fn panes(&self, cells: Rect) -> Vec<Pane> {
        let frozen = (
            self.columns.start(self.frozen.0),
            self.rows.start(self.frozen.1),
        );
        let part = |start: f32, end: f32, frozen: i64, offset: i64| {
            let middle = (start + frozen as f32 / self.dense).min(end);
            let mut parts = vec![(middle, end, offset)];
            if frozen > 0 {
                parts.push((start, middle, 0));
            }
            parts
        };
        let across = part(cells.left(), cells.right(), frozen.0, self.offset.0);
        let down = part(cells.top(), cells.bottom(), frozen.1, self.offset.1);
        let mut panes = Vec::new();
        for &(top, bottom, y) in &down {
            for &(left, right, x) in &across {
                panes.push(Pane {
                    rect: Rect::from_min_max(pos2(left, top), pos2(right, bottom)),
                    from: (x, y),
                });
            }
        }
        panes
    }

    /// Where the block from (x0, y0) to (x1, y1) is on screen.
    fn on_screen(&self, pane: &Pane, (x0, y0, x1, y1): (i64, i64, i64, i64)) -> Rect {
        let at = |x: i64, y: i64| {
            pane.rect.min + vec2((x - pane.from.0) as f32, (y - pane.from.1) as f32) / self.dense
        };
        Rect::from_min_max(at(x0, y0), at(x1, y1))
    }

    fn block(&self, range: &Range) -> (i64, i64, i64, i64) {
        (
            self.columns.start(range.first.0),
            self.rows.start(range.first.1),
            self.columns.start(range.last.0 + 1),
            self.rows.start(range.last.1 + 1),
        )
    }

    fn block_of(&self, area: &Area) -> (i64, i64, i64, i64) {
        (
            self.pixels(area.x),
            self.pixels(area.y),
            self.pixels(area.x.saturating_add(area.width)),
            self.pixels(area.y.saturating_add(area.height)),
        )
    }

    /// The active cell; merged ones are larger than their column and row.
    fn cell_block(&self) -> Option<(i64, i64, i64, i64)> {
        let cell = self.cell?;
        let one = Range {
            first: (cell.column, cell.row),
            last: (cell.column, cell.row),
        };
        let (x0, y0, x1, y1) = self.block(&one);
        let (_, _, a, b) = self.block_of(&cell.area);
        // A pixel of difference is rounding, not merging.
        let right = if a > x1 + 2 { a } else { x1 };
        let bottom = if b > y1 + 2 { b } else { y1 };
        Some((x0, y0, right, bottom))
    }

    /// The position under a point of the window.
    fn position(&self, cells: Rect, at: Pos2) -> (i64, i64) {
        let inside = at.clamp(cells.min, cells.max - Vec2::splat(1.0));
        let panes = self.panes(cells);
        let pane = panes
            .iter()
            .rev()
            .find(|pane| pane.rect.contains(inside))
            .unwrap_or(&panes[0]);
        let moved = (at - pane.rect.min) * self.dense;
        (
            pane.from.0 + moved.x.floor() as i64,
            pane.from.1 + moved.y.floor() as i64,
        )
    }

    /// Where a cell is on screen, for tests and popups; it must be visible.
    pub fn cell_rect(&self, cells: Rect, column: i32, row: i32) -> Rect {
        let one = Range {
            first: (column, row),
            last: (column, row),
        };
        let block = self.block(&one);
        let panes = self.panes(cells);
        let holds = |pane: &&Pane| {
            pane.rect
                .contains(self.on_screen(pane, block).min + Vec2::splat(1.0))
        };
        let pane = panes.iter().rev().find(holds).unwrap_or(&panes[0]);
        self.on_screen(pane, block)
    }

    fn scroll_to_cell(&mut self) {
        let Some((x0, y0, x1, y1)) = self.cell_block() else {
            return;
        };
        let Some(cell) = self.cell else { return };
        let frozen = (
            self.columns.start(self.frozen.0),
            self.rows.start(self.frozen.1),
        );
        let along = |offset: i64, room: i64, start: i64, end: i64| {
            if start < offset {
                start
            } else if end > offset + room {
                (end - room).min(start)
            } else {
                offset
            }
        };
        if cell.column >= self.frozen.0 {
            self.offset.0 = along(self.offset.0, self.size.0, x0, x1).max(frozen.0);
        }
        if cell.row >= self.frozen.1 {
            self.offset.1 = along(self.offset.1, self.size.1, y0, y1).max(frozen.1);
        }
    }

    /// Draws the sheet. `keyboard` is false while a dialog is open. Returns
    /// what the user did, whether the sheet has the keyboard, and where the
    /// cells are in the window.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        texts: &Texts,
        doc: u32,
        keyboard: bool,
        send: &mut dyn FnMut(&Request),
        menu: impl FnOnce(&mut Ui),
    ) -> (Vec<Action>, bool, Rect) {
        self.rescale(ui.ctx().pixels_per_point());
        let whole = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(whole, Sense::click_and_drag());
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_label(texts.get("sheet-label"));
        });
        // On whole device pixels, so that the cells stay sharp.
        let snap = |v: f32| (v * self.dense).round() / self.dense;
        let cells = Rect::from_min_max(
            pos2(
                snap(whole.left() + ROW_HEADER),
                snap(whole.top() + COLUMN_HEADER),
            ),
            pos2(snap(whole.right() - BAR), snap(whole.bottom() - BAR)),
        );
        if !cells.is_positive() {
            return (Vec::new(), false, cells);
        }
        let main = self.panes(cells)[0];
        self.size = (
            (main.rect.width() * self.dense) as i64,
            (main.rect.height() * self.dense) as i64,
        );
        self.wheel(ui, &response);
        self.scroll_bars(ui, whole, cells);
        if std::mem::take(&mut self.reveal) {
            self.scroll_to_cell();
        }
        self.limit();
        self.tell(doc, send);

        let panes = self.panes(cells);
        let painter = ui.painter_at(whole);
        painter.rect_filled(cells, 0.0, Color32::WHITE);
        self.paint_tiles(&painter, &panes, doc, send);
        self.paint_selection(ui, &painter, &panes);
        self.paint_headers(ui, &painter, whole, cells);
        if !self.editing {
            self.caret_at = None;
        }

        let mut actions = Vec::new();
        self.mouse(ui, &response, cells, &mut actions);
        response.context_menu(menu);
        let focused = if keyboard {
            focus(ui, response.id, response.clicked())
        } else {
            ui.memory_mut(|memory| memory.surrender_focus(response.id));
            false
        };
        (actions, focused, cells)
    }

    /// Tells LibreOffice scale and visible part when they change.
    fn tell(&mut self, doc: u32, send: &mut dyn FnMut(&Request)) {
        if self.told.0 != self.scale {
            self.told.0 = self.scale;
            let request = CalcRequest::Scale(self.scale);
            send(&Request::Calc { doc, request });
        }
        let visible = Area {
            x: self.twips(self.offset.0),
            y: self.twips(self.offset.1),
            width: self.twips(self.size.0),
            height: self.twips(self.size.1),
        };
        if self.told.1 != Some(visible) {
            self.told.1 = Some(visible);
            let request = CalcRequest::Visible(visible);
            send(&Request::Calc { doc, request });
        }
    }

    fn wheel(&mut self, ui: &Ui, response: &egui::Response) {
        if !response.contains_pointer() {
            return;
        }
        let (zoom, scroll) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta()));
        if zoom != 1.0 {
            self.set_zoom(self.zoom * zoom);
        } else {
            self.offset.0 -= (scroll.x * self.dense).round() as i64;
            self.offset.1 -= (scroll.y * self.dense).round() as i64;
        }
    }

    fn scroll_bars(&mut self, ui: &mut Ui, whole: Rect, cells: Rect) {
        let across = Rect::from_min_max(cells.left_bottom(), pos2(cells.right(), whole.bottom()));
        let down = Rect::from_min_max(cells.right_top(), pos2(whole.right(), cells.bottom()));
        let used = (self.pixels(self.used.0), self.pixels(self.used.1));
        for (columns, bar) in [(true, across), (false, down)] {
            let (offset, room, used, total) = match columns {
                true => (self.offset.0, self.size.0, used.0, self.columns.total()),
                false => (self.offset.1, self.size.1, used.1, self.rows.total()),
            };
            // As Excel: up to the used cells and a screen more, not to the
            // end of the sheet, else the handle would be useless.
            let end = (used + room).max(offset + room * 2).min(total).max(1);
            let length = if columns { bar.width() } else { bar.height() };
            let size = (length * room as f32 / end as f32).clamp(24.0, length.max(24.0));
            let free = (length - size).max(1.0);
            let place = free * offset as f32 / (end - room).max(1) as f32;
            let handle = match columns {
                true => {
                    Rect::from_min_size(bar.min + vec2(place.min(free), 3.0), vec2(size, BAR - 6.0))
                }
                false => {
                    Rect::from_min_size(bar.min + vec2(3.0, place.min(free)), vec2(BAR - 6.0, size))
                }
            };
            let id = ui.scope_id().with(("scroll", columns));
            let response = ui.interact(bar, id, Sense::click_and_drag());
            ui.painter()
                .rect_filled(bar, 0.0, ui.visuals().faint_bg_color);
            let fill = ui.style().interact(&response).bg_stroke.color;
            let fill = if fill == Color32::TRANSPARENT {
                ui.visuals().weak_text_color()
            } else {
                fill
            };
            ui.painter().rect_filled(handle, 3.0, fill);
            let moved = response.drag_delta();
            let moved = if columns { moved.x } else { moved.y };
            let mut by = (moved * (end - room).max(0) as f32 / free) as i64;
            if response.clicked()
                && let Some(at) = response.interact_pointer_pos()
                && !handle.contains(at)
            {
                let before = if columns {
                    at.x < handle.left()
                } else {
                    at.y < handle.top()
                };
                by = if before { -room } else { room };
            }
            match columns {
                true => self.offset.0 += by,
                false => self.offset.1 += by,
            }
        }
    }

    fn paint_tiles(
        &mut self,
        painter: &egui::Painter,
        panes: &[Pane],
        doc: u32,
        send: &mut dyn FnMut(&Request),
    ) {
        let edge = i64::from(TILE_PX);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let (width, height) = (self.columns.total(), self.rows.total());
        let mut complete = true;
        let mut wanted = Vec::new();
        for pane in panes {
            let end = (
                (pane.from.0 + (pane.rect.width() * self.dense).ceil() as i64).min(width),
                (pane.from.1 + (pane.rect.height() * self.dense).ceil() as i64).min(height),
            );
            let clipped = painter.with_clip_rect(pane.rect);
            for row in pane.from.1 / edge..(end.1 + edge - 1) / edge {
                for col in pane.from.0 / edge..(end.0 + edge - 1) / edge {
                    let id = TileId {
                        // Sheets have a number of their own beside it.
                        part: 0,
                        scale: self.scale,
                        col: col as u32,
                        row: row as u32,
                    };
                    let (x, y) = (col * edge, row * edge);
                    let rect = self.on_screen(pane, (x, y, x + edge, y + edge));
                    self.clock += 1;
                    let mut current = false;
                    if let Some(tile) = self.tiles.get_mut(&id) {
                        tile.used = self.clock;
                        clipped.image(tile.texture.id(), rect, uv, Color32::WHITE);
                        current = !tile.stale;
                    }
                    if !current {
                        complete = false;
                        wanted.push(id);
                    }
                }
            }
        }
        self.complete = complete;
        for tile in wanted {
            if self.in_flight.len() >= MAX_IN_FLIGHT {
                break;
            }
            if self.in_flight.contains_key(&tile) {
                continue;
            }
            self.in_flight.insert(tile, false);
            let sheet = self.sheet;
            let request = CalcRequest::Tile { sheet, tile };
            send(&Request::Calc { doc, request });
        }
    }

    fn selection(&self) -> Vec<(i64, i64, i64, i64)> {
        match &self.range {
            Some(range) => vec![self.block(range)],
            None => self.blocks.iter().map(|area| self.block_of(area)).collect(),
        }
    }

    /// The square at the lower right corner of the selection.
    fn handle(&self, pane: &Pane) -> Option<Rect> {
        let range = self.range.filter(|_| !self.editing)?;
        let rect = self.on_screen(pane, self.block(&range));
        Some(Rect::from_center_size(rect.max, Vec2::splat(HANDLE)))
    }

    fn paint_selection(&mut self, ui: &Ui, painter: &egui::Painter, panes: &[Pane]) {
        for pane in panes {
            let painter = painter.with_clip_rect(pane.rect);
            self.paint_buttons(&painter, pane);
            let several = self.range.is_none_or(|r| r.first != r.last);
            if !self.editing {
                for block in self.selection() {
                    let rect = self.on_screen(pane, block);
                    if several {
                        let shade = Color32::from_rgba_unmultiplied(16, 124, 65, 28);
                        painter.rect_filled(rect, 0.0, shade);
                    }
                    let stroke = Stroke::new(2.0, ACCENT);
                    painter.rect_stroke(rect, 0.0, stroke, StrokeKind::Middle);
                }
                if let Some(block) = self.cell_block().filter(|_| several) {
                    let rect = self.on_screen(pane, block);
                    let stroke = Stroke::new(1.0, ACCENT);
                    painter.rect_stroke(rect, 0.0, stroke, StrokeKind::Inside);
                }
                if let Some(handle) = self.handle(pane) {
                    painter.rect_filled(handle.expand(1.0), 0.0, Color32::WHITE);
                    painter.rect_filled(handle, 0.0, ACCENT);
                }
            }
            if self.drag == Some(Drag::Fill)
                && let Some(target) = self.fill_target(panes)
            {
                let rect = self.on_screen(pane, self.block(&target));
                let stroke = Stroke::new(1.0, Color32::from_gray(90));
                painter.rect_stroke(rect, 0.0, stroke, StrokeKind::Middle);
            }
            if let Some(caret) = self.caret.filter(|_| self.editing) {
                let mut rect = self.on_screen(pane, self.block_of(&caret));
                rect.set_width(1.5);
                if pane.rect.contains(rect.center()) {
                    self.caret_at = Some(rect);
                }
                if ui.input(|i| i.time).rem_euclid(1.06) < 0.53 {
                    painter.rect_filled(rect, 0.0, Color32::BLACK);
                }
                let soon = std::time::Duration::from_millis(265);
                ui.ctx().request_repaint_after(soon);
                ui.ctx().output_mut(|o| {
                    o.ime = Some(egui::output::IMEOutput {
                        purpose: egui::IMEPurpose::Normal,
                        rect,
                        cursor_rect: rect,
                        should_interrupt_composition: false,
                    });
                });
            }
            if let Some(button) = self.choice_rect(pane) {
                painter.rect_filled(button, 2.0, ui.visuals().widgets.inactive.weak_bg_fill);
                let color = ui.visuals().text_color();
                common::icons::triangle(&painter, button.center(), 4.0, false, color);
            }
        }
        // The edge of the frozen part.
        let main = &panes[0];
        let line = Stroke::new(1.0, Color32::from_gray(120));
        let whole = panes.iter().fold(main.rect, |r, p| r.union(p.rect));
        if self.frozen.0 > 0 {
            painter.vline(main.rect.left(), whole.y_range(), line);
        }
        if self.frozen.1 > 0 {
            painter.hline(whole.x_range(), main.rect.top(), line);
        }
    }

    /// Flat arrows as in Excel, for filters and PivotTables.
    fn paint_buttons(&self, painter: &egui::Painter, pane: &Pane) {
        let filters = self.filters.iter().flat_map(|f| {
            (f.first..=f.last).map(move |column| (column, f.row, f.filtered.contains(&column)))
        });
        let pivots = self
            .pivot_buttons
            .iter()
            .map(|b| (b.column, b.row, b.filtered));
        for (column, row, filtered) in filters.chain(pivots) {
            let one = Range {
                first: (column, row),
                last: (column, row),
            };
            let cell = self.on_screen(pane, self.block(&one));
            // Nothing in a hidden column or row.
            if cell.width() < 1.0 || cell.height() < 1.0 {
                continue;
            }
            let edge = ARROW * self.zoom;
            let place = Rect::from_min_max(cell.max - vec2(edge, edge), cell.max);
            if pane.rect.intersects(place) {
                arrow_button(painter, place, filtered);
            }
        }
    }

    /// The list button stands to the right of the active cell.
    fn choice_rect(&self, pane: &Pane) -> Option<Rect> {
        self.choice.filter(|_| !self.editing)?;
        let (_, _, right, bottom) = self.cell_block()?;
        let corner = self.on_screen(pane, (right, bottom, right, bottom)).min;
        let edge = BUTTON.min(16.0 * self.zoom.max(1.0));
        Some(Rect::from_min_max(
            corner + vec2(1.0, -edge),
            corner + vec2(1.0 + edge, 0.0),
        ))
    }

    fn paint_headers(&self, ui: &Ui, painter: &egui::Painter, whole: Rect, cells: Rect) {
        let visuals = ui.visuals();
        let line = Stroke::new(1.0, visuals.widgets.noninteractive.bg_stroke.color);
        let top = Rect::from_min_max(pos2(cells.left(), whole.top()), cells.right_top());
        let left = Rect::from_min_max(pos2(whole.left(), cells.top()), cells.left_bottom());
        let corner = Rect::from_min_max(whole.min, cells.min);
        for part in [top, left, corner] {
            painter.rect_filled(part, 0.0, visuals.panel_fill);
        }
        let font = FontId::proportional(12.0);
        for (columns, lines, bar) in [(true, &self.columns, top), (false, &self.rows, left)] {
            for pane in self.panes(cells) {
                let (start, room, from) = match columns {
                    true => (pane.rect.left(), pane.rect.width(), pane.from.0),
                    false => (pane.rect.top(), pane.rect.height(), pane.from.1),
                };
                if room <= 0.0 {
                    continue;
                }
                let clip = match columns {
                    true => Rect::from_x_y_ranges(pane.rect.x_range(), bar.y_range()),
                    false => Rect::from_x_y_ranges(bar.x_range(), pane.rect.y_range()),
                };
                let painter = painter.with_clip_rect(clip);
                let end = from + (room * self.dense).ceil() as i64;
                for index in lines.at(from)..=lines.at(end) {
                    let size = lines.size(index);
                    if size == 0 {
                        continue;
                    }
                    let a = start + (lines.start(index) - from) as f32 / self.dense;
                    let b = a + size as f32 / self.dense;
                    let rect = match columns {
                        true => Rect::from_x_y_ranges(a..=b, bar.y_range()),
                        false => Rect::from_x_y_ranges(bar.x_range(), a..=b),
                    };
                    let on = self.range.is_some_and(|r| match columns {
                        true => (r.first.0..=r.last.0).contains(&index),
                        false => (r.first.1..=r.last.1).contains(&index),
                    });
                    let (text, color) = if on {
                        painter.rect_filled(rect, 0.0, ACCENT.gamma_multiply(0.18));
                        (visuals.strong_text_color(), ACCENT)
                    } else {
                        (visuals.text_color(), line.color)
                    };
                    let name = match columns {
                        true => letters(index),
                        false => (index + 1).to_string(),
                    };
                    let room = if columns { rect.width() } else { rect.height() };
                    if room > 9.0 {
                        let at = rect.center();
                        painter.text(at, Align2::CENTER_CENTER, name, font.clone(), text);
                    }
                    let stroke = Stroke::new(1.0, color);
                    // LibreOffice draws its grid lines into the last pixel of
                    // a cell; a line on the edge would land one further.
                    let inside = 0.5 / self.dense;
                    let (right, bottom) = (rect.right() - inside, rect.bottom() - inside);
                    match columns {
                        true => {
                            painter.vline(right, rect.y_range(), line);
                            painter.hline(rect.x_range(), rect.bottom(), stroke);
                        }
                        false => {
                            painter.hline(rect.x_range(), bottom, line);
                            painter.vline(rect.right(), rect.y_range(), stroke);
                        }
                    }
                }
            }
        }
        // The triangle of "select all".
        let tip = corner.right_bottom() - vec2(3.0, 3.0);
        painter.add(egui::Shape::convex_polygon(
            vec![tip, tip - vec2(10.0, 0.0), tip - vec2(0.0, 10.0)],
            visuals.weak_text_color(),
            Stroke::NONE,
        ));
    }

    /// The header whose far edge is near the pointer.
    fn edge_at(&self, cells: Rect, at: Pos2, columns: bool) -> Option<i32> {
        let (x, y) = self.position(cells, at);
        let (lines, position) = match columns {
            true => (&self.columns, x),
            false => (&self.rows, y),
        };
        let near = (GRAB * self.dense) as i64;
        let index = lines.at(position);
        if lines.start(index) + lines.size(index) - position <= near {
            return Some(index);
        }
        // Just behind the edge of the one before; hidden ones count.
        (index > 0 && position - lines.start(index) < near).then(|| index - 1)
    }

    /// The selection extended to the pointer, along the longer way.
    fn fill_target(&self, panes: &[Pane]) -> Option<Range> {
        let source = self.range?;
        let whole = panes.iter().fold(panes[0].rect, |r, p| r.union(p.rect));
        let (x, y) = self.position(whole, self.pointer);
        let (column, row) = (self.columns.at(x), self.rows.at(y));
        let beyond = |value: i32, first: i32, last: i32| {
            if value > last {
                value - last
            } else {
                (first - value).max(0)
            }
        };
        let right = beyond(column, source.first.0, source.last.0);
        let down = beyond(row, source.first.1, source.last.1);
        let mut target = source;
        if down >= right {
            target.first.1 = target.first.1.min(row);
            target.last.1 = target.last.1.max(row);
        } else {
            target.first.0 = target.first.0.min(column);
            target.last.0 = target.last.0.max(column);
        }
        Some(target)
    }

    fn headers(&self, columns: bool, from: i32, to: i32) -> String {
        let (first, last) = (from.min(to), from.max(to));
        match columns {
            true => format!("{}:{}", letters(first), letters(last)),
            false => format!("{}:{}", first + 1, last + 1),
        }
    }

    fn mouse(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        cells: Rect,
        actions: &mut Vec<Action>,
    ) {
        let (at, pressed, second, down, time, modifiers) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed(),
                i.pointer.secondary_pressed(),
                i.pointer.primary_down(),
                i.time,
                i.modifiers,
            )
        });
        let Some(at) = at else { return };
        let over = response.contains_pointer();
        let (x, y) = self.position(cells, at);
        let (column, row) = (self.columns.at(x), self.rows.at(y));
        let on_top = at.y < cells.top() && at.x >= cells.left() && at.x < cells.right();
        let on_left = at.x < cells.left() && at.y >= cells.top() && at.y < cells.bottom();
        let on_cells = cells.contains(at);
        let panes = self.panes(cells);
        let on_handle = on_cells
            && panes
                .iter()
                .filter(|pane| pane.rect.contains(at))
                .filter_map(|pane| self.handle(pane))
                .any(|handle| handle.expand(2.0).contains(at));
        let edge = match (on_top, on_left) {
            (true, _) => self.edge_at(cells, at, true),
            (_, true) => self.edge_at(cells, at, false),
            _ => None,
        };
        if over && self.drag.is_none() {
            let icon = match (on_handle, edge, on_top || on_left) {
                (true, ..) => CursorIcon::Crosshair,
                (_, Some(_), _) if on_top => CursorIcon::ResizeColumn,
                (_, Some(_), _) => CursorIcon::ResizeRow,
                (_, _, true) => CursorIcon::Default,
                _ if on_cells => CursorIcon::Cell,
                _ => CursorIcon::Default,
            };
            ui.ctx().set_cursor_icon(icon);
        }
        let held =
            if modifiers.shift { SHIFT } else { 0 } | if modifiers.command { COMMAND } else { 0 };
        let event = |grid: &Self, kind, clicks| {
            Action::Edit(Edit::Mouse {
                kind,
                x: grid.twips(x.max(0)),
                y: grid.twips(y.max(0)),
                clicks,
                modifiers: held,
            })
        };

        // A right click outside the selection moves there first, as in Excel.
        if second && over && !self.editing {
            let inside = self.range.is_some_and(|r| {
                (on_left || (r.first.0..=r.last.0).contains(&column))
                    && (on_top || (r.first.1..=r.last.1).contains(&row))
            });
            if !inside && on_cells {
                actions.push(event(self, MouseKind::Down, 1));
                actions.push(event(self, MouseKind::Up, 1));
            } else if !inside && on_top {
                actions.push(Action::Select(self.headers(true, column, column)));
            } else if !inside && on_left {
                actions.push(Action::Select(self.headers(false, row, row)));
            }
        }

        if pressed && over {
            let (last, place, count) = self.click;
            let again = time - last < DOUBLE_CLICK && place.distance(at) < 4.0;
            let count = if again { count % 3 + 1 } else { 1 };
            self.click = (time, at, count);
            self.pointer = at;
            if let Some(index) = edge {
                let columns = on_top;
                if count == 2 {
                    let (first, last) = self.sized(columns, index);
                    actions.push(Action::Resize {
                        columns,
                        first,
                        last,
                        size: None,
                    });
                } else {
                    self.drag = Some(Drag::Size { columns, index });
                }
            } else if on_top || on_left {
                let to = if on_top { column } else { row };
                let active = self.cell.map(|c| if on_top { c.column } else { c.row });
                let from = active.filter(|_| modifiers.shift).unwrap_or(to);
                self.drag = Some(Drag::Headers {
                    columns: on_top,
                    from,
                });
                actions.push(Action::Select(self.headers(on_top, from, to)));
            } else if on_handle {
                self.drag = Some(Drag::Fill);
            } else if on_cells {
                // LibreOffice's own lists would block it for good, so clicks
                // on their buttons must never reach it.
                if let Some(index) = self.filter_at(cells, at, column, row) {
                    actions.push(Action::Filter { index, column });
                } else if panes
                    .iter()
                    .filter_map(|pane| self.choice_rect(pane))
                    .any(|button| button.contains(at))
                {
                    actions.push(Action::Choose);
                } else if let Some(index) = self.pivot_button_at(cells, at, column, row) {
                    actions.push(Action::PivotList(index));
                } else if self.pivots.iter().any(|p| p.contains(column, row)) {
                    actions.push(Action::Select(cell_name(column, row)));
                } else {
                    self.drag = Some(Drag::Cells);
                    actions.push(event(self, MouseKind::Down, count));
                }
            } else if at.x < cells.left() && at.y < cells.top() {
                actions.push(Action::SelectAll);
            }
        } else if down && let Some(drag) = self.drag {
            if self.pointer != at {
                self.pointer = at;
                match drag {
                    Drag::Cells => actions.push(event(self, MouseKind::Move, 1)),
                    Drag::Headers { columns, from } => {
                        let to = if columns { column } else { row };
                        actions.push(Action::Select(self.headers(columns, from, to)));
                    }
                    Drag::Size { .. } | Drag::Fill => {}
                }
            }
            if let Drag::Size { columns, .. } = drag {
                let line = Stroke::new(1.0, ACCENT);
                match columns {
                    true => ui.painter().vline(at.x, cells.y_range(), line),
                    false => ui.painter().hline(cells.x_range(), at.y, line),
                };
            } else if !cells.contains(at) {
                self.scroll_while_dragging(ui, cells, at);
            }
        }
        if !down && let Some(drag) = self.drag.take() {
            match drag {
                Drag::Cells => actions.push(event(self, MouseKind::Up, self.click.2)),
                Drag::Headers { .. } => {}
                Drag::Size { columns, index } => {
                    let (lines, position) = match columns {
                        true => (&self.columns, x),
                        false => (&self.rows, y),
                    };
                    let size = (position - lines.start(index)).max(0);
                    if size != lines.size(index) && self.click.1.distance(at) > 1.0 {
                        let (first, last) = self.sized(columns, index);
                        actions.push(Action::Resize {
                            columns,
                            first,
                            last,
                            size: Some(self.twips(size)),
                        });
                    }
                }
                Drag::Fill => {
                    if let (Some(source), Some(target)) = (self.range, self.fill_target(&panes))
                        && source != target
                    {
                        actions.push(Action::Fill { source, target });
                    }
                }
            }
        }
    }

    fn scroll_while_dragging(&mut self, ui: &Ui, cells: Rect, at: Pos2) {
        let step = |at: f32, min: f32, max: f32| {
            if at < min {
                -20.0
            } else if at > max {
                20.0
            } else {
                0.0
            }
        };
        self.offset.0 += (step(at.x, cells.left(), cells.right()) * self.dense) as i64;
        self.offset.1 += (step(at.y, cells.top(), cells.bottom()) * self.dense) as i64;
        self.limit();
        // The pointer rests, but the cells under it move.
        self.pointer = Pos2::ZERO;
        ui.ctx().request_repaint();
    }

    /// All selected columns or rows if `index` is one of them, wholly
    /// selected; else only that one.
    fn sized(&self, columns: bool, index: i32) -> (i32, i32) {
        let whole = self.range.filter(|r| match columns {
            true => r.first.1 == 0 && r.last.1 == self.rows.count() - 1,
            false => r.first.0 == 0 && r.last.0 == self.columns.count() - 1,
        });
        let range = whole.map(|r| match columns {
            true => (r.first.0, r.last.0),
            false => (r.first.1, r.last.1),
        });
        range
            .filter(|(first, last)| (*first..=*last).contains(&index))
            .unwrap_or((index, index))
    }

    fn pivot_button_at(&self, cells: Rect, at: Pos2, column: i32, row: i32) -> Option<usize> {
        let index = self
            .pivot_buttons
            .iter()
            .position(|b| b.row == row && b.column == column)?;
        let cell = self.cell_rect(cells, column, row);
        // Larger than LibreOffice draws it: a miss would block the engine.
        let edge = BUTTON * self.zoom.max(1.0);
        (cell.right() - at.x < edge && cell.bottom() - at.y < edge).then_some(index)
    }

    fn filter_at(&self, cells: Rect, at: Pos2, column: i32, row: i32) -> Option<usize> {
        let index = self
            .filters
            .iter()
            .position(|f| f.row == row && (f.first..=f.last).contains(&column))?;
        let cell = self.cell_rect(cells, column, row);
        // Larger than LibreOffice draws it: a miss would block the engine.
        let edge = BUTTON * self.zoom.max(1.0);
        (cell.right() - at.x < edge && cell.bottom() - at.y < edge).then_some(index)
    }
}

/// The arrow of a heading; a funnel once something is hidden.
fn arrow_button(painter: &egui::Painter, place: Rect, filtered: bool) {
    painter.rect_filled(place, 0.0, Color32::WHITE);
    let line = Stroke::new(1.0, Color32::from_gray(190));
    painter.rect_stroke(place.shrink(1.5), 3.0, line, StrokeKind::Inside);
    let unit = place.width() / ARROW;
    let at = |x: f32, y: f32| place.center() + vec2(x, y) * unit;
    if filtered {
        let funnel = [(-4.5, -4.0), (4.5, -4.0), (1.0, 0.0), (-1.0, 0.0)];
        let funnel = funnel.map(|(x, y)| at(x, y)).to_vec();
        painter.add(egui::Shape::convex_polygon(funnel, ACCENT, Stroke::NONE));
        painter.line_segment(
            [at(0.0, -0.5), at(0.0, 4.0)],
            Stroke::new(2.0 * unit, ACCENT),
        );
    } else {
        let stroke = Stroke::new(1.5 * unit, Color32::from_gray(70));
        let chevron = vec![at(-3.5, -1.5), at(0.0, 2.0), at(3.5, -1.5)];
        painter.add(egui::Shape::line(chevron, stroke));
    }
}

/// Gives the sheet the keyboard when nothing else wants it, including keys
/// that would otherwise move the focus.
fn focus(ui: &Ui, id: Id, clicked: bool) -> bool {
    ui.memory_mut(|memory| {
        if clicked || memory.focused().is_none() {
            memory.request_focus(id);
        }
        let focused = memory.has_focus(id);
        if focused {
            let filter = EventFilter {
                tab: true,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            };
            memory.set_focus_lock_filter(id, filter);
        }
        focused
    })
}

/// Keys of the sheet that the shared translator does not know.
pub fn function_key(key: Key) -> Option<i32> {
    match key {
        Key::F2 => Some(769),
        // Turns A1 into $A$1 while editing.
        Key::F4 => Some(771),
        _ => None,
    }
}
