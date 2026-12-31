// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The pages: scrolling, tiles, cursor, selection and the mouse.

use std::collections::HashMap;

use eframe::egui::{
    self, Color32, ColorImage, EventFilter, Id, Pos2, Rect, Sense, TextureOptions, Vec2, pos2, vec2,
};
use protocol::{Area, DocKind, Edit, MouseKind, Object, Request, TILE_PX, TileId};

use crate::commands::Cmd;
use crate::drawing::{self, Drawing, Pointer};
use crate::objects::{self, Grip};
use crate::panels;
use crate::review::{self, Review};
use crate::tiles::{self, Cache, TWIPS_PER_POINT};
use common::engine::Engine;
use common::i18n::Texts;
use common::input::{COMMAND, SHIFT};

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
    /// The comments are not hidden.
    pub comments: bool,
}

#[derive(Debug, Clone, Copy)]
struct ObjectDrag {
    grip: Grip,
    start: Pos2,
    original: Object,
    area: Area,
    angle: i32,
    moved: bool,
    forwarded: bool,
    command: bool,
    modifiers: i32,
}

pub struct View {
    pub zoom: f32,
    /// The room taken by comments, in points.
    beside: f32,
    /// The zoom of the last `fit_page` and the room it was made for.
    fit: Option<(f32, Vec2)>,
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
    /// Whether a slide has an active text or cell cursor, even if LibreOffice
    /// omits its rectangle from the corresponding notification.
    pub cursor_active: bool,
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
    /// The complete object selection on a slide.
    pub object: Option<Object>,
    /// Response to focus when F6 selects the document pane.
    pub focus_id: Option<Id>,
    object_drag: Option<ObjectDrag>,
    slides: bool,
    /// The slide shown; 0 in a text document.
    part: u32,
    /// The handle of the frame being dragged.
    handle: Option<usize>,
    /// Where the mouse just selected text, for the mini toolbar.
    pub selected_at: Option<Pos2>,
    /// Keyboard context-menu anchor, retained while the popup is open.
    context_menu_at: Option<Pos2>,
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
            fit: None,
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
            cursor_active: false,
            selection: Vec::new(),
            reveal: false,
            cursor_moved: 0.0,
            dragging: false,
            pointer: (0, 0),
            click: (f64::NEG_INFINITY, Pos2::ZERO, 0),
            graphic: None,
            object: None,
            focus_id: None,
            object_drag: None,
            slides: false,
            part: 0,
            handle: None,
            selected_at: None,
            context_menu_at: None,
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

    /// Shows another slide, from its top.
    pub fn set_part(&mut self, part: u32) {
        if part != self.part {
            self.part = part;
            self.cursor = None;
            self.cursor_active = false;
            self.selection.clear();
            self.graphic = None;
            self.object = None;
            self.object_drag = None;
            self.scroll_to = Some(Vec2::ZERO);
            self.complete = false;
        }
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
        self.complete = false;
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

    /// A whole page in the window; `size` is the document size in twips.
    pub fn fit_page(&mut self, (width, height): (i32, i32)) {
        let height = self.pages.first().map_or(height, |page| page.height);
        if width <= 0 || height <= 0 {
            return;
        }
        let room = (self.size.y - 2.0 * MARGIN).max(1.0);
        self.fit_width(width);
        let zoom = self.zoom.min(room * TWIPS_PER_POINT / height as f32);
        self.set_zoom(zoom, Vec2::ZERO);
        self.fit = Some((self.zoom, self.size));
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

    pub fn invalidate(&mut self, part: Option<u32>, area: Option<Area>) {
        self.cache.invalidate(part, area);
        for (tile, changed) in &mut self.in_flight {
            *changed |= part.is_none_or(|p| p == tile.part)
                && area.is_none_or(|a| tiles::overlaps(a, tiles::area(*tile)));
        }
    }

    /// Draws the pages and returns the mouse input for the document. With
    /// `keyboard`, the document takes the keyboard focus. `menu` is the menu
    /// of a right click.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        document: (u32, (i32, i32)),
        kind: DocKind,
        effects: &[crate::state::Effect],
        drawing: &mut Drawing,
        engine: &mut Engine,
        keyboard: bool,
        fit_initial: bool,
        context_menu: bool,
        beside: Beside,
        menu: impl FnOnce(&mut egui::Ui),
    ) -> (Vec<Edit>, bool) {
        let (doc, size) = document;
        self.slides = kind == DocKind::Slides;
        if !self.slides {
            drawing.cancel();
        }
        let view_size = ui.available_size();
        self.beside = if beside.comments && beside.review.is_shown() {
            review::WIDTH
        } else {
            0.0
        };
        // As in PowerPoint, a fitted slide stays fitted while its room changes
        // (the sidebar, the window), until the user chooses another zoom.
        let refit = self.slides
            && self
                .fit
                .is_some_and(|(zoom, room)| zoom == self.zoom && room != view_size);
        if fit_initial || refit {
            // Fit before the first tile request, not after an old-scale tile
            // has already made the view look complete.
            self.size = view_size;
            self.fit_page(size);
        }
        let points_per_twip = self.zoom / TWIPS_PER_POINT;
        let (right, span) = self.pages_across(size.0);
        let page = vec2(span as f32, size.1 as f32) * points_per_twip;
        let mut content = page + vec2(self.beside, 0.0) + Vec2::splat(2.0 * MARGIN);
        content.y = content.y.max(beside.review.bottom + 2.0 * MARGIN);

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
        let mut drawing_cancelled = false;
        let output = area.show(ui, |ui| {
            let view = ui.clip_rect();
            let (response, painter) =
                ui.allocate_painter(content.max(ui.available_size()), Sense::click_and_drag());
            self.focus_id = Some(response.id);
            // Centre the pages while they are narrower than the view.
            let spare = ((response.rect.width() - content.x) / 2.0).max(0.0);
            let origin = response.rect.min + vec2(spare + MARGIN, MARGIN);
            let first = self.pages.first().map_or(0, |page| page.x);
            self.left_edge = origin.x + first as f32 * points_per_twip;
            let dark = ui.visuals().dark_mode;
            painter.rect_filled(view, 0.0, Color32::from_gray(if dark { 45 } else { 225 }));
            self.paint_tiles(ui, &painter, origin, view, doc, size, engine);
            let badges: Vec<(Rect, usize)> = effects
                .iter()
                .enumerate()
                .filter(|(_, effect)| effect.width > 0 && effect.height > 0)
                .map(|(index, effect)| {
                    let twips = |value: i32| value.saturating_mul(1440) / 2540;
                    let area = Area {
                        x: twips(effect.x),
                        y: twips(effect.y),
                        width: twips(effect.width),
                        height: twips(effect.height),
                    };
                    (self.on_screen(origin, area), index)
                })
                .collect();
            paint_badges(ui, &badges, ui.visuals().selection.bg_fill);
            let label = beside.texts.get("document-label");
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_label(label));
            let balloons = if self.beside > 0.0 {
                beside.review.show(
                    ui,
                    beside.texts,
                    kind == DocKind::Text,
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
            let drawing_active = self.slides && drawing.active();
            if self.slides {
                if drawing_active {
                    drawing_cancelled =
                        self.drawing_mouse(ui, &response, origin, on_balloon, drawing, &mut edits);
                } else {
                    self.slide_mouse(ui, &response, origin, on_balloon, &mut edits);
                    self.slide_cursor(ui, &response, origin, on_balloon);
                }
            } else if !self.drag_handle(ui, &response, origin, &mut edits) {
                self.mouse(ui, &response, origin, on_balloon, false, &mut edits);
            }
            if response.secondary_clicked() && !on_balloon && !drawing_active {
                self.right_click(&response, origin, &mut edits);
            }
            self.hint_change(&response, origin, &beside);
            let open_at = (context_menu && !on_balloon && !drawing_active).then(|| {
                let area = self
                    .cursor
                    .or_else(|| self.object.map(|object| object.area))
                    .or_else(|| self.pages.get(self.part as usize).copied())
                    .or_else(|| self.pages.first().copied());
                area.map_or_else(
                    || response.rect.center(),
                    |area| self.on_screen(origin, area).center(),
                )
            });
            if let Some(at) = open_at {
                self.right_click_at(origin, at, &mut edits);
            }
            panels::popup_context_menu(&response, open_at, &mut self.context_menu_at, menu);
            // While a dialog is open, the keys are the dialog's. Drawing modes
            // also keep the parent's normal key translator out of the gesture.
            if keyboard && !drawing.active() && !drawing_cancelled {
                focused = focus(ui, response.id, response.clicked());
            } else {
                ui.memory_mut(|memory| memory.surrender_focus(response.id));
            }
            if keyboard {
                self.paint_cursor(ui, &painter, origin, focused);
            }
            self.paint_frame(&painter, origin, ui.input(|i| i.pointer.interact_pos()));
            if let Some(area) = drawing.preview() {
                let rect = self.on_screen(origin, area);
                let accent = Color32::from_rgb(0, 95, 184);
                painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(0, 95, 184, 38));
                painter.rect_stroke(
                    rect,
                    0.0,
                    egui::Stroke::new(1.5, accent),
                    egui::StrokeKind::Middle,
                );
            }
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

    fn begin_object_drag(
        &mut self,
        grip: Grip,
        start: Pos2,
        forwarded: bool,
        modifiers: egui::Modifiers,
    ) {
        let Some(original) = self.object else { return };
        self.object_drag = Some(ObjectDrag {
            grip,
            start,
            original,
            area: original.area,
            angle: original.angle,
            moved: false,
            forwarded,
            command: modifiers.command,
            modifiers: if modifiers.shift { SHIFT } else { 0 }
                | if modifiers.command { COMMAND } else { 0 },
        });
        self.dragging = false;
    }

    /// Mouse input for an armed insertion. The return value reports an Escape
    /// cancellation so this frame does not return keyboard focus to the parent.
    fn drawing_mouse(
        &self,
        ui: &egui::Ui,
        response: &egui::Response,
        origin: Pos2,
        covered: bool,
        drawing: &mut Drawing,
        edits: &mut Vec<Edit>,
    ) -> bool {
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) && drawing.active() {
            if let Some(edit) = drawing.escape() {
                edits.push(edit);
            }
            ui.input_mut(|input| {
                input.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
            });
            return true;
        }
        if drawing.shape_active() && response.contains_pointer() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        let (position, pressed, down, modifiers) = ui.input(|input| {
            (
                input
                    .pointer
                    .interact_pos()
                    .or_else(|| input.pointer.latest_pos()),
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.modifiers,
            )
        });
        let Some(position) = position else {
            return false;
        };
        if let Some(edit) = drawing.pointer(Pointer {
            position,
            origin,
            zoom: self.zoom,
            pressed,
            down,
            inside: response.contains_pointer() && !covered,
            shift: modifiers.shift,
            command: modifiers.command,
        }) {
            edits.push(edit);
        }
        false
    }

    /// Mouse input for slide objects. LibreOffice does not move shapes through
    /// LOK mouse events, so a drag is computed here and sent on release.
    fn slide_mouse(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        origin: Pos2,
        covered: bool,
        edits: &mut Vec<Edit>,
    ) {
        let (position, pressed, down, time, modifiers) = ui.input(|input| {
            (
                input.pointer.interact_pos(),
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.time,
                input.modifiers,
            )
        });
        if self.object_drag.is_some() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.object_drag = None;
            ui.input_mut(|input| {
                input.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
            });
            return;
        }
        let Some(position) = position else { return };

        if pressed && response.contains_pointer() && !covered {
            let (last, place, count) = self.click;
            let again = time - last < DOUBLE_CLICK && place.distance(position) < 4.0;
            let count = if again { count % 3 + 1 } else { 1 };
            self.click = (time, position, count);
            if !self.cursor_active
                && let Some(object) = self.object
            {
                let rect = self.on_screen(origin, object.area);
                let grip = grip_at(rect, object.angle, position);
                if let Some(grip) = grip {
                    self.begin_object_drag(grip, position, false, modifiers);
                    return;
                }
            }
        }

        // A click that has just selected an object can continue into a drag.
        if self.object_drag.is_none()
            && down
            && self.dragging
            && !self.cursor_active
            && let Some(object) = self.object
        {
            let rect = self.on_screen(origin, object.area);
            if rect.contains(position) {
                self.begin_object_drag(Grip::Move, self.click.1, true, modifiers);
                return;
            }
        }

        if let Some(mut drag) = self.object_drag {
            let start = self.twips(origin, drag.start);
            let now = self.twips(origin, position);
            let delta = (now.0 - start.0, now.1 - start.1);
            if position.distance(drag.start) > 4.0 {
                drag.moved = true;
            }
            match drag.grip {
                Grip::Move => {
                    drag.area = objects::moved(drag.original.area, delta, modifiers.shift);
                }
                Grip::Size(index) => {
                    let local = objects::turned(
                        pos2(delta.0 as f32, delta.1 as f32),
                        Pos2::ZERO,
                        -drag.original.angle,
                    );
                    let corner = matches!(index, 0 | 2 | 5 | 7);
                    let keep = modifiers.shift || drag.original.kind == 22 && corner;
                    drag.area = objects::resized(
                        drag.original.area,
                        index,
                        (local.x.round() as i32, local.y.round() as i32),
                        keep,
                        drag.command,
                    );
                }
                Grip::Turn => {
                    let center = self.on_screen(origin, drag.original.area).center();
                    drag.angle = objects::angle(center, position, modifiers.shift);
                }
            }
            if down {
                self.object_drag = Some(drag);
                return;
            }
            self.object_drag = None;
            self.dragging = false;
            if !drag.moved {
                let event = |kind| Edit::Mouse {
                    kind,
                    x: now.0,
                    y: now.1,
                    clicks: self.click.2,
                    modifiers: drag.modifiers,
                };
                if !drag.forwarded {
                    edits.push(event(MouseKind::Down));
                }
                edits.push(event(MouseKind::Up));
                return;
            }
            match drag.grip {
                Grip::Move => {
                    if drag.command {
                        edits.push(Edit::Duplicate(drag.area));
                    } else {
                        command_edit(edits, objects::position(drag.area));
                    }
                }
                Grip::Size(_) => command_edit(edits, objects::place(drag.area)),
                Grip::Turn => {
                    command_edit(edits, objects::rotation(drag.original.area, drag.angle))
                }
            }
            return;
        }
        // The press above already updated the click count. Counting it again
        // here would turn every change of selected object into a double-click.
        self.mouse(ui, response, origin, covered, true, edits);
    }

    /// The pointer shows what dragging here would do to the slide object.
    fn slide_cursor(&self, ui: &egui::Ui, response: &egui::Response, origin: Pos2, covered: bool) {
        use egui::CursorIcon as C;
        let (grip, angle, held) = if let Some(drag) = self.object_drag {
            (drag.grip, drag.original.angle, true)
        } else {
            let (Some(object), false, false) = (self.object, self.cursor_active, covered) else {
                return;
            };
            let rect = self.on_screen(origin, object.area);
            let Some(position) = response.hover_pos() else {
                return;
            };
            let Some(grip) = grip_at(rect, object.angle, position) else {
                return;
            };
            (grip, object.angle, false)
        };
        ui.ctx().set_cursor_icon(match grip {
            Grip::Move => C::Move,
            Grip::Turn if held => C::Grabbing,
            Grip::Turn => C::Grab,
            Grip::Size(index) => resize_icon(index, angle),
        });
    }

    fn mouse(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        origin: Pos2,
        covered: bool,
        click_counted: bool,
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
        let at = self.twips(origin, position);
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
            if !click_counted {
                let (last, place, count) = self.click;
                let again = time - last < DOUBLE_CLICK && place.distance(position) < 4.0;
                let count = if again { count % 3 + 1 } else { 1 };
                self.click = (time, position, count);
            }
            self.dragging = true;
            self.pointer = at;
            self.selected_at = None;
            self.moved = false;
            edits.push(event(MouseKind::Down, self.click.2));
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
        drawing::twips(origin, position, self.zoom)
    }

    /// LibreOffice moves the cursor unless the click is inside the selection,
    /// and tells us its spelling suggestions.
    fn right_click(&self, response: &egui::Response, origin: Pos2, edits: &mut Vec<Edit>) {
        if let Some(position) = response.interact_pointer_pos() {
            self.right_click_at(origin, position, edits);
        }
    }

    fn right_click_at(&self, origin: Pos2, position: Pos2, edits: &mut Vec<Edit>) {
        let (x, y) = self.twips(origin, position);
        edits.push(Edit::ContextMenu { x, y });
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
        if self.slides {
            self.paint_slide_frame(painter, origin);
            return;
        }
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

    fn paint_slide_frame(&self, painter: &egui::Painter, origin: Pos2) {
        let Some(object) = self.object else { return };
        let rect = self.on_screen(origin, object.area);
        let center = rect.center();
        let turn = |point| objects::turned(point, center, object.angle);
        let corners = [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ]
        .map(turn);
        let stroke = egui::Stroke::new(1.0, Color32::GRAY);
        if self.cursor.is_some() {
            let path = corners.into_iter().chain([corners[0]]).collect::<Vec<_>>();
            painter.extend(egui::Shape::dashed_line(&path, stroke, 6.0, 4.0));
            return;
        }
        for index in 0..4 {
            painter.line_segment([corners[index], corners[(index + 1) % 4]], stroke);
        }
        let (handles, rotation) = slide_grips(rect, object.angle);
        for handle in handles.into_iter().chain([rotation]) {
            painter.circle(
                handle,
                4.5,
                Color32::WHITE,
                egui::Stroke::new(1.0, Color32::GRAY),
            );
        }
        if let Some(drag) = self.object_drag.filter(|drag| drag.moved) {
            let rect = self.on_screen(origin, drag.area);
            let center = rect.center();
            let turn = |point| objects::turned(point, center, drag.angle);
            let corners = [
                rect.left_top(),
                rect.right_top(),
                rect.right_bottom(),
                rect.left_bottom(),
            ]
            .map(turn)
            .to_vec();
            let accent = Color32::from_rgb(0, 95, 184);
            painter.add(egui::Shape::convex_polygon(
                corners,
                Color32::from_rgba_unmultiplied(0, 95, 184, 38),
                egui::Stroke::new(1.5, accent),
            ));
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
        let wanted = tiles::covering(scale, self.part, visible, size);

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
            for (tile, entry) in self.cache.other_scales(scale, self.part) {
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
        let ahead = tiles::covering(scale, self.part, below, size);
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

fn slide_grips(rect: Rect, angle: i32) -> ([Pos2; 8], Pos2) {
    let center = rect.center();
    let turn = |point| objects::turned(point, center, angle);
    let handles = handles(rect).map(turn);
    let rotation = turn(pos2(rect.center().x, rect.min.y - 24.0));
    (handles, rotation)
}

/// What a press at `position` takes hold of, on a selected slide object.
fn grip_at(rect: Rect, angle: i32, position: Pos2) -> Option<Grip> {
    let (handles, turn) = slide_grips(rect, angle);
    if turn.distance(position) < GRAB {
        return Some(Grip::Turn);
    }
    handles
        .iter()
        .position(|handle| handle.distance(position) < GRAB)
        .map(Grip::Size)
        .or_else(|| rect.contains(position).then_some(Grip::Move))
}

/// The double arrow along the direction a handle of a turned object pulls.
fn resize_icon(index: usize, angle: i32) -> egui::CursorIcon {
    use egui::CursorIcon as C;
    let towards = handles(Rect::from_center_size(Pos2::ZERO, Vec2::splat(2.0)))[index];
    let towards = objects::turned(towards, Pos2::ZERO, angle);
    // Eighths of a half turn, clockwise from pointing right.
    let octant = (towards.y.atan2(towards.x).to_degrees().rem_euclid(180.0) / 45.0).round();
    match octant as i32 % 4 {
        0 => C::ResizeHorizontal,
        1 => C::ResizeNwSe,
        2 => C::ResizeVertical,
        _ => C::ResizeNeSw,
    }
}

fn command_edit(edits: &mut Vec<Edit>, command: Cmd) {
    if let Cmd::With { name, arguments } = command {
        edits.push(Edit::CommandWith {
            name: name.to_owned(),
            arguments,
        });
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

/// Draws the effect number at the upper-left corner of its target object.
fn paint_badges(ui: &egui::Ui, badges: &[(egui::Rect, usize)], color: egui::Color32) {
    let painter = ui.painter();
    for &(rect, number) in badges {
        let at = rect.left_top();
        let badge = egui::Rect::from_min_size(at, egui::vec2(18.0, 16.0));
        painter.rect_filled(badge, 2.0, color);
        painter.text(
            badge.center(),
            egui::Align2::CENTER_CENTER,
            (number + 1).to_string(),
            egui::FontId::proportional(10.0),
            ui.visuals().extreme_bg_color,
        );
    }
}
