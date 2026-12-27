// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pages: scrolling, tiles, cursor, selection and the mouse.

use std::collections::HashMap;

use eframe::egui::{
    self, Color32, ColorImage, EventFilter, Id, Pos2, Rect, Sense, TextureOptions, Vec2, pos2, vec2,
};
use protocol::{Area, Edit, MouseKind, Request, TILE_PX, TileId};

use crate::commands::Cmd;
use crate::engine::Engine;
use crate::i18n::Texts;
use crate::input::{COMMAND, SHIFT};
use crate::review::{self, Review};
use crate::tiles::{self, Cache, TWIPS_PER_POINT};

pub const ZOOM_MIN: f32 = 0.25;
pub const ZOOM_MAX: f32 = 4.0;
const ZOOM_STEPS: [f32; 11] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0];
/// Tile requests under way at once; more would delay the reaction to typing.
const MAX_IN_FLIGHT: usize = 6;
/// Space around the pages, in points.
const MARGIN: f32 = 12.0;
/// Space kept between the cursor and the edge of the view.
const CURSOR_ROOM: f32 = 30.0;
/// Half a period of the blinking cursor, in seconds.
const BLINK: f64 = 0.53;
/// Clicks closer together than this count as double and triple clicks.
const DOUBLE_CLICK: f64 = 0.4;
/// How close to a handle of an image the pointer grabs it, in points.
const GRAB: f32 = 7.0;

/// What stands beside the pages.
pub struct Beside<'a> {
    pub review: &'a mut Review,
    pub texts: &'a Texts,
    pub out: &'a mut Vec<Cmd>,
}

pub struct View {
    pub zoom: f32,
    /// The room taken by comments, in points.
    beside: f32,
    cache: Cache,
    /// Requested tiles; `true` if they changed while on their way.
    in_flight: HashMap<TileId, bool>,
    /// Scroll position and size of the view in the last frame, in points.
    pub offset: Vec2,
    size: Vec2,
    /// Scroll position to apply in the next frame.
    scroll_to: Option<Vec2>,
    /// Whether every visible tile is current.
    pub complete: bool,
    /// Where the pages are, in twips.
    pub pages: Vec<Area>,
    pub tiles_received: u64,
    pub cursor: Option<Area>,
    pub cursor_visible: bool,
    pub selection: Vec<Area>,
    /// Scroll to the cursor in the next frame.
    reveal: bool,
    cursor_moved: f64,
    dragging: bool,
    pointer: (i32, i32),
    /// Time, position and count of the last click.
    click: (f64, Pos2, i32),
    /// The frame of the selected image, in twips.
    pub graphic: Option<Area>,
    /// The handle of the frame being dragged.
    handle: Option<usize>,
    /// Where the mouse just selected text, for the mini toolbar.
    pub selected_at: Option<Pos2>,
    /// The pointer moved while its button was down.
    moved: bool,
    /// The left edge of the pages on screen, for the ruler.
    pub left_edge: f32,
}

impl Default for View {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            beside: 0.0,
            cache: Cache::default(),
            in_flight: HashMap::new(),
            offset: Vec2::ZERO,
            size: Vec2::ZERO,
            scroll_to: None,
            complete: false,
            pages: Vec::new(),
            tiles_received: 0,
            cursor: None,
            cursor_visible: true,
            selection: Vec::new(),
            reveal: false,
            cursor_moved: 0.0,
            dragging: false,
            pointer: (0, 0),
            click: (f64::NEG_INFINITY, Pos2::ZERO, 0),
            graphic: None,
            handle: None,
            selected_at: None,
            moved: false,
            left_edge: 0.0,
        }
    }
}

impl View {
    /// Forgets the document but keeps the zoom.
    pub fn reset(&mut self) {
        *self = Self {
            zoom: self.zoom,
            size: self.size,
            scroll_to: Some(Vec2::ZERO),
            ..Self::default()
        };
    }

    pub fn cached_tiles(&self) -> usize {
        self.cache.len()
    }

    /// Changes the zoom, keeping the point `anchor` of the view in place.
    pub fn set_zoom(&mut self, zoom: f32, anchor: Vec2) {
        let zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        if (zoom - self.zoom).abs() < 0.001 {
            return;
        }
        let current = self.scroll_to.unwrap_or(self.offset);
        let margin = Vec2::splat(MARGIN);
        let new = (current + anchor - margin) * (zoom / self.zoom) + margin - anchor;
        self.scroll_to = Some(new.max(Vec2::ZERO));
        self.zoom = zoom;
    }

    /// Screen points per twip.
    pub fn scale(&self) -> f32 {
        self.zoom / TWIPS_PER_POINT
    }

    pub fn center(&self) -> Vec2 {
        self.size / 2.0
    }

    pub fn zoom_step(&mut self, up: bool) {
        let next = if up {
            ZOOM_STEPS.iter().find(|s| **s > self.zoom + 0.001)
        } else {
            ZOOM_STEPS.iter().rev().find(|s| **s < self.zoom - 0.001)
        };
        if let Some(&next) = next {
            self.set_zoom(next, self.center());
        }
    }

    pub fn fit_width(&mut self, width: i32) {
        let available = self.size.x - 2.0 * MARGIN - self.beside;
        let (_, span) = self.pages_across(width);
        self.set_zoom(available * TWIPS_PER_POINT / span as f32, Vec2::ZERO);
    }

    /// The right edge of the pages and their width with equal borders, in
    /// twips. LibreOffice's own width includes room for its comments, which we
    /// draw ourselves.
    fn pages_across(&self, width: i32) -> (i32, i32) {
        let left = self.pages.iter().map(|p| p.x).min();
        let right = self.pages.iter().map(|p| p.x + p.width).max();
        match (left, right) {
            (Some(left), Some(right)) => (right, left + right),
            _ => (width, width),
        }
    }

    /// Zoom by the mouse wheel or a pinch, around the pointer.
    pub fn pinch(&mut self, ui: &egui::Ui) {
        let zoom = ui.input(|i| i.zoom_delta());
        if zoom != 1.0 {
            let area = ui.available_rect_before_wrap();
            let pointer = ui.input(|i| i.pointer.hover_pos());
            let anchor = pointer.map_or(self.center(), |p| p - (area.max - self.size));
            self.set_zoom(self.zoom * zoom, anchor.max(Vec2::ZERO));
        }
    }

    pub fn set_cursor(&mut self, area: Area, time: f64) {
        // The first position comes from loading; the view stays at the top.
        self.reveal |= self.cursor.is_some_and(|old| old != area);
        self.cursor = Some(area);
        self.cursor_moved = time;
    }

    pub fn tile_arrived(&mut self, ctx: &egui::Context, tile: TileId, pixels: &[u8]) {
        let stale = self.in_flight.remove(&tile).unwrap_or(false);
        self.tiles_received += 1;
        let size = [TILE_PX as usize; 2];
        if pixels.len() == size[0] * size[1] * 4 {
            let image = ColorImage::from_rgba_premultiplied(size, pixels);
            let texture = ctx.load_texture("tile", image, TextureOptions::LINEAR);
            self.cache.insert(tile, texture, stale);
        }
    }

    pub fn invalidate(&mut self, area: Option<Area>) {
        self.cache.invalidate(area);
        for (tile, changed) in &mut self.in_flight {
            *changed |= area.is_none_or(|a| tiles::overlaps(a, tiles::area(*tile)));
        }
    }

    /// Draws the pages and returns the mouse input for the document. With
    /// `keyboard`, the document takes the keyboard focus. `menu` is the menu
    /// of a right click.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        document: (u32, (i32, i32)),
        engine: &mut Engine,
        keyboard: bool,
        beside: Beside,
        menu: impl FnOnce(&mut egui::Ui),
    ) -> (Vec<Edit>, bool) {
        let (doc, size) = document;
        let points_per_twip = self.zoom / TWIPS_PER_POINT;
        let (right, span) = self.pages_across(size.0);
        self.beside = if beside.review.is_shown() {
            review::WIDTH
        } else {
            0.0
        };
        let page = vec2(span as f32, size.1 as f32) * points_per_twip;
        let mut content = page + vec2(self.beside, 0.0) + Vec2::splat(2.0 * MARGIN);
        content.y = content.y.max(beside.review.bottom + 2.0 * MARGIN);
        let view_size = ui.available_size();

        if std::mem::take(&mut self.reveal) {
            self.scroll_to_cursor(view_size, content.x);
        }
        let mut area = egui::ScrollArea::both().auto_shrink(false);
        if let Some(offset) = self.scroll_to.take() {
            let limit = (content - view_size).max(Vec2::ZERO);
            area = area.scroll_offset(offset.min(limit));
        }
        let mut edits = Vec::new();
        let mut focused = false;
        let output = area.show(ui, |ui| {
            let view = ui.clip_rect();
            let (response, painter) =
                ui.allocate_painter(content.max(ui.available_size()), Sense::click_and_drag());
            // Centre the pages while they are narrower than the view.
            let spare = ((response.rect.width() - content.x) / 2.0).max(0.0);
            let origin = response.rect.min + vec2(spare + MARGIN, MARGIN);
            let first = self.pages.first().map_or(0, |page| page.x);
            self.left_edge = origin.x + first as f32 * points_per_twip;
            let dark = ui.visuals().dark_mode;
            painter.rect_filled(view, 0.0, Color32::from_gray(if dark { 45 } else { 225 }));
            self.paint_tiles(ui, &painter, origin, view, doc, size, engine);
            let label = beside.texts.get("document-label");
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_label(label));
            let balloons = if self.beside > 0.0 {
                beside.review.show(
                    ui,
                    beside.texts,
                    origin,
                    points_per_twip,
                    origin.x + right as f32 * points_per_twip,
                    beside.out,
                )
            } else {
                Vec::new()
            };
            let on_balloon = ui
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|p| balloons.iter().any(|b| b.contains(p)));
            if !self.drag_handle(ui, &response, origin, &mut edits) {
                self.mouse(ui, &response, origin, on_balloon, &mut edits);
            }
            if response.secondary_clicked() && !on_balloon {
                self.right_click(&response, origin, &mut edits);
            }
            self.hint_change(&response, origin, &beside);
            response.context_menu(menu);
            // While a dialog is open, the keys are the dialog's.
            if keyboard {
                focused = focus(ui, response.id, response.clicked());
            } else {
                ui.memory_mut(|memory| memory.surrender_focus(response.id));
            }
            if keyboard {
                self.paint_cursor(ui, &painter, origin, focused);
            }
            self.paint_frame(&painter, origin, ui.input(|i| i.pointer.interact_pos()));
        });
        self.offset = output.state.clamped_offset();
        self.size = output.inner_rect.size();
        (edits, focused)
    }

    fn scroll_to_cursor(&mut self, view: Vec2, content_width: f32) {
        let Some(cursor) = self.cursor else { return };
        let points_per_twip = self.zoom / TWIPS_PER_POINT;
        let spare = ((view.x - content_width) / 2.0).max(0.0);
        let min =
            vec2(cursor.x as f32, cursor.y as f32) * points_per_twip + vec2(spare + MARGIN, MARGIN);
        let max = min + vec2(cursor.width as f32, cursor.height as f32) * points_per_twip;
        let current = self.scroll_to.unwrap_or(self.offset);
        let along = |offset: f32, view: f32, min: f32, max: f32| {
            if min - CURSOR_ROOM < offset {
                (min - CURSOR_ROOM).max(0.0)
            } else if max + CURSOR_ROOM > offset + view {
                max + CURSOR_ROOM - view
            } else {
                offset
            }
        };
        let new = vec2(
            along(current.x, view.x, min.x, max.x),
            along(current.y, view.y, min.y, max.y),
        );
        if new != current {
            self.scroll_to = Some(new);
        }
    }

    fn mouse(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        origin: Pos2,
        covered: bool,
        edits: &mut Vec<Edit>,
    ) {
        let (position, pressed, down, time, modifiers) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.time,
                i.modifiers,
            )
        });
        let Some(position) = position else { return };
        let twips = (position - origin) * (TWIPS_PER_POINT / self.zoom);
        let at = (twips.x.round() as i32, twips.y.round() as i32);
        let held =
            if modifiers.shift { SHIFT } else { 0 } | if modifiers.command { COMMAND } else { 0 };
        let event = |kind, clicks| Edit::Mouse {
            kind,
            x: at.0,
            y: at.1,
            clicks,
            modifiers: held,
        };

        if pressed && response.contains_pointer() && !covered {
            let (last, place, count) = self.click;
            let again = time - last < DOUBLE_CLICK && place.distance(position) < 4.0;
            let count = if again { count % 3 + 1 } else { 1 };
            self.click = (time, position, count);
            self.dragging = true;
            self.pointer = at;
            self.selected_at = None;
            self.moved = false;
            edits.push(event(MouseKind::Down, count));
        } else if self.dragging && down && self.pointer != at {
            self.pointer = at;
            self.moved = true;
            edits.push(event(MouseKind::Move, 1));
        }
        if self.dragging && !down {
            self.dragging = false;
            if self.moved || self.click.2 >= 2 {
                self.selected_at = Some(position);
            }
            edits.push(event(MouseKind::Up, self.click.2));
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
        }
    }

    fn twips(&self, origin: Pos2, position: Pos2) -> (i32, i32) {
        let twips = (position - origin) * (TWIPS_PER_POINT / self.zoom);
        (twips.x.round() as i32, twips.y.round() as i32)
    }

    /// LibreOffice moves the cursor unless the click is inside the selection,
    /// and tells us its spelling suggestions.
    fn right_click(&self, response: &egui::Response, origin: Pos2, edits: &mut Vec<Edit>) {
        if let Some(position) = response.interact_pointer_pos() {
            let (x, y) = self.twips(origin, position);
            edits.push(Edit::ContextMenu { x, y });
        }
    }

    /// Who made the tracked change under the pointer.
    fn hint_change(&self, response: &egui::Response, origin: Pos2, beside: &Beside) {
        let Some(pointer) = response.hover_pos() else {
            return;
        };
        let under = beside.review.changes.iter().find(|change| {
            change
                .areas()
                .any(|area| self.on_screen(origin, area).contains(pointer))
        });
        if let Some(change) = under {
            response
                .clone()
                .on_hover_text_at_pointer(change.hint(beside.texts));
        }
    }

    /// Resizing the selected image by its handles. `true` while the pointer
    /// belongs to it.
    fn drag_handle(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        origin: Pos2,
        edits: &mut Vec<Edit>,
    ) -> bool {
        let Some(graphic) = self.graphic else {
            self.handle = None;
            return false;
        };
        let handles = handles(self.on_screen(origin, graphic));
        let (position, pressed, down) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
            )
        });
        let Some(position) = position else {
            return self.handle.is_some();
        };
        let over = handles.iter().position(|h| h.distance(position) < GRAB);
        if let Some(index) = self.handle.or(over) {
            use egui::CursorIcon as C;
            ui.ctx().set_cursor_icon(match index {
                0 | 7 => C::ResizeNwSe,
                2 | 5 => C::ResizeNeSw,
                1 | 6 => C::ResizeVertical,
                _ => C::ResizeHorizontal,
            });
        }
        if pressed && response.contains_pointer() {
            self.handle = over;
        }
        let Some(index) = self.handle else {
            return false;
        };
        if !down {
            self.handle = None;
            let (x, y) = self.twips(origin, handles[index]);
            let (to_x, to_y) = self.twips(origin, position);
            edits.push(Edit::Handle {
                release: false,
                x,
                y,
            });
            edits.push(Edit::Handle {
                release: true,
                x: to_x,
                y: to_y,
            });
        }
        true
    }

    fn paint_frame(&self, painter: &egui::Painter, origin: Pos2, pointer: Option<Pos2>) {
        let Some(graphic) = self.graphic else { return };
        let accent = Color32::from_rgb(0, 95, 184);
        let stroke = egui::Stroke::new(1.0, accent);
        let rect = self.on_screen(origin, graphic);
        painter.rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Outside);
        for handle in handles(rect) {
            let square = Rect::from_center_size(handle, Vec2::splat(7.0));
            painter.rect_filled(square, 0.0, Color32::WHITE);
            painter.rect_stroke(square, 0.0, stroke, egui::StrokeKind::Inside);
        }
        // Where the frame is being dragged to.
        if let (Some(index), Some(pointer)) = (self.handle, pointer) {
            let mut new = rect;
            if [0, 3, 5].contains(&index) {
                new.min.x = pointer.x;
            }
            if [2, 4, 7].contains(&index) {
                new.max.x = pointer.x;
            }
            if index < 3 {
                new.min.y = pointer.y;
            }
            if index > 4 {
                new.max.y = pointer.y;
            }
            painter.rect_stroke(new, 0.0, stroke, egui::StrokeKind::Middle);
        }
    }

    fn on_screen(&self, origin: Pos2, area: Area) -> Rect {
        let points_per_twip = self.zoom / TWIPS_PER_POINT;
        Rect::from_min_size(
            origin + vec2(area.x as f32, area.y as f32) * points_per_twip,
            vec2(area.width as f32, area.height as f32) * points_per_twip,
        )
    }

    fn paint_cursor(&self, ui: &egui::Ui, painter: &egui::Painter, origin: Pos2, focused: bool) {
        for &area in &self.selection {
            let color = Color32::from_rgba_unmultiplied(0, 95, 184, 70);
            painter.rect_filled(self.on_screen(origin, area), 0.0, color);
        }
        let Some(cursor) = self.cursor else { return };
        let mut rect = self.on_screen(origin, cursor);
        rect.set_width(rect.width().max(1.5));
        if focused {
            // Where the input method shows its candidates.
            ui.ctx().output_mut(|o| {
                o.ime = Some(egui::output::IMEOutput {
                    purpose: egui::IMEPurpose::Normal,
                    rect,
                    cursor_rect: rect,
                    should_interrupt_composition: false,
                });
            });
        }
        if !self.cursor_visible || !focused {
            return;
        }
        let since = ui.input(|i| i.time) - self.cursor_moved;
        if (since / BLINK).floor() as i64 % 2 == 0 {
            painter.rect_filled(rect, 0.0, Color32::BLACK);
        }
        let next = BLINK - since.rem_euclid(BLINK);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(next.max(0.01)));
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_tiles(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        origin: Pos2,
        view: Rect,
        doc: u32,
        size: (i32, i32),
        engine: &mut Engine,
    ) {
        let points_per_twip = self.zoom / TWIPS_PER_POINT;
        let twips = |points: f32| (points / points_per_twip) as i32;
        let visible = Area {
            x: twips(view.min.x - origin.x),
            y: twips(view.min.y - origin.y),
            width: twips(view.width()) + 1,
            height: twips(view.height()) + 1,
        };
        let scale = tiles::scale(self.zoom, ui.ctx().pixels_per_point());
        let wanted = tiles::covering(scale, visible, size);

        // LibreOffice paints its own background between the pages, so tiles
        // are only shown inside them.
        let whole = [Area {
            x: 0,
            y: 0,
            width: size.0,
            height: size.1,
        }];
        let pages = if self.pages.is_empty() {
            &whole[..]
        } else {
            &self.pages[..]
        };
        let pages: Vec<Rect> = pages
            .iter()
            .map(|&page| self.on_screen(origin, page).intersect(view))
            .filter(|page| page.is_positive())
            .collect();
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let paint = |texture: egui::TextureId, rect: Rect| {
            for &page in &pages {
                if page.intersects(rect) {
                    let painter = painter.with_clip_rect(page);
                    painter.image(texture, rect, uv, Color32::WHITE);
                }
            }
        };
        // A white page while its tiles are on their way.
        for &page in &pages {
            painter.rect_filled(page, 0.0, Color32::WHITE);
        }
        if wanted.iter().any(|tile| self.cache.get(*tile).is_none()) {
            for (tile, entry) in self.cache.other_scales(scale) {
                paint(
                    entry.texture.id(),
                    self.on_screen(origin, tiles::area(tile)),
                );
            }
        }
        let mut complete = true;
        for &tile in &wanted {
            let rect = self.on_screen(origin, tiles::area(tile));
            match self.cache.get(tile) {
                Some(entry) => {
                    paint(entry.texture.id(), rect);
                    complete &= !entry.stale;
                }
                None => complete = false,
            }
        }
        self.complete = complete;

        // Visible tiles first, then one screen further down.
        let below = Area {
            y: visible.y.saturating_add(visible.height),
            ..visible
        };
        let ahead = tiles::covering(scale, below, size);
        for tile in wanted.into_iter().chain(ahead) {
            if self.in_flight.len() >= MAX_IN_FLIGHT {
                break;
            }
            let current = self.cache.get(tile).is_some_and(|entry| !entry.stale);
            if current || self.in_flight.contains_key(&tile) {
                continue;
            }
            let area = tiles::area(tile);
            engine.send(&Request::Tile { doc, tile, area });
            self.in_flight.insert(tile, false);
        }
    }
}

/// The corners and edge centres, row by row.
fn handles(rect: Rect) -> [Pos2; 8] {
    [
        rect.left_top(),
        rect.center_top(),
        rect.right_top(),
        rect.left_center(),
        rect.right_center(),
        rect.left_bottom(),
        rect.center_bottom(),
        rect.right_bottom(),
    ]
}

/// Gives the document the keyboard when nothing else wants it, including keys
/// that would otherwise move the focus.
fn focus(ui: &egui::Ui, id: Id, clicked: bool) -> bool {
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
