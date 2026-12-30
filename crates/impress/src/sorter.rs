// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The slide sorter: a responsive grid of the shared slide thumbnails.
//!
//! The parent owns the document and the mode. This module only paints and
//! turns input into [`Action`]s, so it does not need an engine or command
//! dispatcher of its own.

use crate::ImpressModule;
use common::widgets::accent;
use editor::Module as _;
use eframe::egui::{
    self, Align2, FontId, Key, Modifiers, Pos2, Rect, Response, Role, Sense, Stroke, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};
use protocol::Slide;

use crate::thumbnails::{self, Thumbnails};
use common::i18n::Texts;
use editor::commands::Cmd;
use editor::panels;
use editor::ribbon::{LAYOUTS, slide_background_menu};
use editor::state::SlideInfo;
use editor::view::{ZOOM_MAX, ZOOM_MIN};

/// The thumbnail width at 100 % zoom, in points.
const BASE_WIDTH: f32 = 200.0;
/// Keep a narrow window usable instead of producing a zero-sized cell.
const MIN_WIDTH: f32 = 40.0;
/// Space between cells and around the grid, in points.
const GAP: f32 = 16.0;
const MARGIN: f32 = 12.0;
/// Room for the number and the transition duration below a picture.
const LABEL_HEIGHT: f32 = 38.0;
/// The engine clamps thumbnail requests to this edge length.
const MAX_THUMBNAIL_PIXELS: u32 = 1024;

/// What the parent should do with sorter input.
///
/// `Select` is the current-slide part of an unmodified click (`ShowSlide`).
/// `SelectSlides` is the exact selection calculated from `Slide.selected`.
/// For `Move`, the parent must first select `slides`, then send
/// `MoveSlides(gap as i32 - 1)`: `gap` is an insertion position in the old
/// order, with zero meaning the beginning and the document slide count the end.
/// `RequestThumbnail` dimensions are pixels; the parent adds the document
/// number and sends the request. Every such action has already been marked as
/// in flight in the shared cache, so the parent must send every request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    /// Open this slide in the normal view.
    Open(u32),
    /// Make this slide current.
    Select(u32),
    /// Replace the engine's slide selection with exactly these parts.
    SelectSlides(Vec<u32>),
    /// Move these parts to an insertion gap in the old slide order.
    Move { slides: Vec<u32>, gap: usize },
    /// Request a shared thumbnail as `(part, width, height)`, in pixels.
    RequestThumbnail(u32, u32, u32),
    /// Run an existing command by its id, for the thumbnail context menu.
    Command(&'static str),
    /// Set the current slide background to this LibreOffice colour; -1 clears it.
    Background(i32),
}

/// The document data needed for one sorter frame.
pub(crate) struct PaintInput<'a> {
    pub texts: &'a Texts,
    pub slides: &'a [Slide],
    /// Properties in slide order. Missing entries temporarily show zero.
    pub infos: &'a [SlideInfo],
    /// Document size in twips, used for the thumbnail aspect ratio.
    pub size: (i32, i32),
    /// The existing cache and current slide, shared with the thumbnail pane.
    pub thumbnails: &'a mut Thumbnails,
    /// Open the focused slide's menu from the keyboard.
    pub context_menu: bool,
}

#[derive(Debug, Clone, Copy)]
struct Drag {
    part: u32,
    gap: usize,
}

/// State belonging to the sorter rather than to the document.
pub(crate) struct Sorter {
    zoom: f32,
    drag: Option<Drag>,
    /// Whether slide keys, in particular Enter, belong to this view.
    pub(crate) focused: bool,
    pub(crate) focused_id: Option<egui::Id>,
    /// Current cell response, available even before the first click.
    pub(crate) current_id: Option<egui::Id>,
    context_menu_at: Option<Pos2>,
    last_current: Option<u32>,
}

impl Default for Sorter {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            drag: None,
            focused: false,
            focused_id: None,
            current_id: None,
            context_menu_at: None,
            last_current: None,
        }
    }
}

impl Sorter {
    pub(crate) fn zoom(&self) -> f32 {
        self.zoom
    }

    /// Set the thumbnail zoom, independently of the normal view's zoom.
    pub(crate) fn set_zoom(&mut self, zoom: f32) {
        if zoom.is_finite() {
            self.zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        }
    }

    /// Paint one frame and return the actions for the parent to apply.
    pub(crate) fn paint(&mut self, ui: &mut Ui, input: PaintInput<'_>) -> Vec<Action> {
        let PaintInput {
            texts,
            slides,
            infos,
            size,
            thumbnails,
            context_menu,
        } = input;
        let current = thumbnails.current;
        let mut actions = Vec::new();

        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                let available = ui.available_rect_before_wrap();
                let grid = grid_layout(available.width(), size, self.zoom(), slides.len());
                let spare = (available.width() - 2.0 * MARGIN - grid.width).max(0.0);
                let origin = available.min + vec2(MARGIN + spare / 2.0, MARGIN);
                let content_size = vec2(
                    available.width().max(grid.width + 2.0 * MARGIN),
                    available.height().max(grid.height + 2.0 * MARGIN),
                );
                // Reserve the whole scrolling content before placing cells at
                // absolute positions. The cells themselves remain interactive.
                let _ = ui.allocate_rect(
                    Rect::from_min_size(available.min, content_size),
                    Sense::hover(),
                );
                let cells = grid.cells(origin, slides.len());
                let mut current_response: Option<Response> = None;

                for (index, cell) in cells.iter().copied().enumerate() {
                    let part = index as u32;
                    let slide = &slides[index];
                    let response = ui.allocate_rect(cell.rect, Sense::click_and_drag());
                    let name = texts.with("slide-number", "number", &(part + 1).to_string());
                    response.widget_info(|| {
                        WidgetInfo::selected(Role::Button, true, slide.selected, &name)
                    });
                    let modifiers = ui.input(|input| input.modifiers);

                    if response.secondary_clicked() {
                        self.focused = true;
                        self.focused_id = Some(response.id);
                        response.request_focus();
                        select(slides, current, part, Modifiers::NONE, &mut actions);
                    }
                    if response.double_clicked() {
                        self.focused = true;
                        self.focused_id = Some(response.id);
                        response.request_focus();
                        select(slides, current, part, modifiers, &mut actions);
                        actions.push(Action::Open(part));
                    } else if response.clicked() {
                        self.focused = true;
                        self.focused_id = Some(response.id);
                        response.request_focus();
                        select(slides, current, part, modifiers, &mut actions);
                    }
                    if response.drag_started() {
                        self.focused = true;
                        self.focused_id = Some(response.id);
                        response.request_focus();
                        self.drag = Some(Drag { part, gap: index });
                    }
                    if part == current {
                        self.current_id = Some(response.id);
                        current_response = Some(response.clone());
                    }

                    // Keep the same commands as the existing thumbnail pane.
                    panels::popup_context_menu(
                        &response,
                        context_menu.then(|| response.rect.center()),
                        &mut self.context_menu_at,
                        |ui| {
                            let kind = ImpressModule::PROFILE;
                            let mut commands = Vec::new();
                            panels::menu_entries(
                                ui,
                                texts,
                                kind,
                                &["slide-new", "slide-duplicate", "slide-delete", ""],
                                true,
                                &mut commands,
                            );
                            ui.menu_button(texts.get("slide-layout"), |ui| {
                                panels::menu_entries(ui, texts, kind, LAYOUTS, true, &mut commands);
                            });
                            panels::menu_entries(
                                ui,
                                texts,
                                kind,
                                &["slide-reset", "ruler", "", "slide-hide", "comment"],
                                true,
                                &mut commands,
                            );
                            for command in commands {
                                if let Cmd::Run(command) = command {
                                    actions.push(Action::Command(command.id));
                                }
                            }
                            let background = infos.get(index).map_or(-1, |info| info.background);
                            ui.menu_button(texts.get("slide-background"), |ui| {
                                if let Some(color) = slide_background_menu(ui, texts, background) {
                                    actions.push(Action::Background(color));
                                }
                            });
                        },
                    );

                    if !ui.is_rect_visible(cell.rect) {
                        continue;
                    }
                    // `paint` supplies the texture, hidden-slide treatment,
                    // selection wash and current-slide frame. Its `row`
                    // argument is only the number-label anchor, so the number
                    // appears below the picture here rather than beside it.
                    thumbnails.paint(ui, cell.label, cell.picture, part, slide);
                    let duration = duration_text(texts, infos.get(index));
                    ui.painter().text(
                        cell.label.min + vec2(4.0, 23.0),
                        Align2::LEFT_TOP,
                        duration,
                        FontId::proportional(11.0),
                        ui.visuals().weak_text_color(),
                    );
                    if let Some(action) = request_thumbnail(thumbnails, ui, cell.picture, part) {
                        actions.push(action);
                    }
                }

                let pointer = ui.input(|input| input.pointer.interact_pos());
                if let (Some(drag), Some(pointer)) = (&mut self.drag, pointer) {
                    drag.gap = gap(&cells, grid.columns, pointer);
                    if let Some((from, to)) = insertion_marker(&cells, drag.gap) {
                        ui.painter()
                            .line_segment([from, to], Stroke::new(2.0, accent(ui)));
                    }
                }

                if self.drag.is_some() && ui.input(|input| input.key_pressed(Key::Escape)) {
                    self.drag = None;
                    ui.input_mut(|input| {
                        common::keys::consume_exact(input, Modifiers::NONE, Key::Escape);
                    });
                }
                if ui.input(|input| input.pointer.primary_released())
                    && let Some(drag) = self.drag.take()
                {
                    let moving = dragged_slides(slides, drag.part);
                    if !moving.is_empty() {
                        actions.push(Action::Move {
                            slides: moving,
                            gap: drag.gap.min(slides.len()),
                        });
                    }
                }

                if self.focused
                    && ui.input_mut(|input| {
                        common::keys::consume_exact(input, Modifiers::NONE, Key::Enter)
                    })
                    && slides.get(current as usize).is_some()
                {
                    actions.push(Action::Open(current));
                }
                if self.last_current != Some(current) {
                    if let Some(response) = current_response {
                        response.scroll_to_me(None);
                    }
                    self.last_current = Some(current);
                }
            });

        actions
    }
}

#[derive(Debug, Clone, Copy)]
struct Grid {
    columns: usize,
    cell: Vec2,
    picture: Vec2,
    /// Width and height of the cells, excluding the outer margin.
    width: f32,
    height: f32,
}

#[derive(Debug, Clone, Copy)]
struct Cell {
    rect: Rect,
    picture: Rect,
    label: Rect,
}

impl Grid {
    fn cells(self, origin: Pos2, count: usize) -> Vec<Cell> {
        (0..count)
            .map(|part| {
                let column = part % self.columns;
                let row = part / self.columns;
                let min = origin
                    + vec2(
                        column as f32 * (self.picture.x + GAP),
                        row as f32 * (self.cell.y + GAP),
                    );
                let rect = Rect::from_min_size(min, self.cell);
                let picture = Rect::from_min_size(min, self.picture);
                let label = Rect::from_min_max(pos2(min.x, picture.max.y), rect.max);
                Cell {
                    rect,
                    picture,
                    label,
                }
            })
            .collect()
    }
}

/// Calculate a row-major grid without doing any UI work.
fn grid_layout(available_width: f32, size: (i32, i32), zoom: f32, count: usize) -> Grid {
    let available = if available_width.is_finite() {
        available_width.max(0.0)
    } else {
        BASE_WIDTH + 2.0 * MARGIN
    };
    let inner = (available - 2.0 * MARGIN).max(1.0);
    let zoom = if zoom.is_finite() {
        zoom.clamp(ZOOM_MIN, ZOOM_MAX)
    } else {
        1.0
    };
    let wanted = (BASE_WIDTH * zoom).max(MIN_WIDTH);
    let fit = ((inner + GAP) / (wanted + GAP))
        .floor()
        .clamp(1.0, count.max(1) as f32) as usize;
    let columns = fit.max(1);
    let width =
        ((inner - GAP * columns.saturating_sub(1) as f32) / columns as f32).clamp(1.0, wanted);
    let aspect = if size.0 > 0 && size.1 > 0 {
        size.1 as f32 / size.0 as f32
    } else {
        9.0 / 16.0
    };
    let picture = vec2(width, (width * aspect).max(1.0));
    let cell = vec2(width, picture.y + LABEL_HEIGHT);
    let rows = count / columns + usize::from(!count.is_multiple_of(columns));
    let width = if count == 0 {
        0.0
    } else {
        columns as f32 * picture.x + columns.saturating_sub(1) as f32 * GAP
    };
    let height = if rows == 0 {
        0.0
    } else {
        rows as f32 * cell.y + rows.saturating_sub(1) as f32 * GAP
    };
    Grid {
        columns,
        cell,
        picture,
        width,
        height,
    }
}

/// The insertion position before the row whose centre is below the pointer,
/// and before the column whose centre is to its right. The result is in the
/// old, row-major slide order and is always in `0..=cells.len()`.
fn gap(cells: &[Cell], columns: usize, pointer: Pos2) -> usize {
    if cells.is_empty() || columns == 0 {
        return 0;
    }
    let row_count = cells.chunks(columns).count();
    let row = cells
        .chunks(columns)
        .take_while(|row| {
            row.first()
                .is_some_and(|cell| cell.picture.center().y < pointer.y)
        })
        .count();
    if row == row_count {
        return cells.len();
    }
    let start = row * columns;
    let end = (start + columns).min(cells.len());
    start
        + cells[start..end]
            .iter()
            .filter(|cell| cell.picture.center().x < pointer.x)
            .count()
}

/// A vertical accent line at an insertion gap.
fn insertion_marker(cells: &[Cell], gap: usize) -> Option<(Pos2, Pos2)> {
    if cells.is_empty() {
        return None;
    }
    let gap = gap.min(cells.len());
    let before = gap < cells.len();
    let cell = if before { cells[gap] } else { *cells.last()? };
    let x = if before {
        cell.rect.min.x - GAP / 2.0
    } else {
        cell.rect.max.x + GAP / 2.0
    };
    Some((pos2(x, cell.rect.min.y), pos2(x, cell.rect.max.y)))
}

/// The slides selected after a click, including literal Ctrl as well as the
/// platform command modifier used by the rest of the application.
fn selection(before: &[u32], current: u32, clicked: u32, modifiers: Modifiers) -> Vec<u32> {
    thumbnails::chosen(
        before,
        current,
        clicked,
        modifiers.shift,
        modifiers.command || modifiers.ctrl,
    )
}

fn selected_parts(slides: &[Slide]) -> Vec<u32> {
    slides
        .iter()
        .enumerate()
        .filter(|(_, slide)| slide.selected)
        .map(|(part, _)| part as u32)
        .collect()
}

fn select(
    slides: &[Slide],
    current: u32,
    clicked: u32,
    modifiers: Modifiers,
    out: &mut Vec<Action>,
) {
    if slides.get(clicked as usize).is_none() {
        return;
    }
    let before = selected_parts(slides);
    let current = current.min(slides.len().saturating_sub(1) as u32);
    let chosen = selection(&before, current, clicked, modifiers);
    if modifiers.is_none() {
        out.push(Action::Select(clicked));
    }
    out.push(Action::SelectSlides(chosen));
}

/// If the dragged slide was not selected, it becomes a one-slide move;
/// otherwise all slides marked by the engine move together.
fn dragged_slides(slides: &[Slide], part: u32) -> Vec<u32> {
    let Some(slide) = slides.get(part as usize) else {
        return Vec::new();
    };
    if slide.selected {
        selected_parts(slides)
    } else {
        vec![part]
    }
}

/// Mark a shared cache entry as requested and return the parent action.
/// This mirrors the in-flight bookkeeping in `Thumbnails::ask`, but leaves
/// transport to the parent.
fn request_thumbnail(
    thumbnails: &mut Thumbnails,
    ui: &Ui,
    rect: Rect,
    part: u32,
) -> Option<Action> {
    let pixels = rect.size() * ui.ctx().pixels_per_point();
    let width = pixels.x.round().clamp(1.0, MAX_THUMBNAIL_PIXELS as f32) as u32;
    let height = pixels.y.round().clamp(1.0, MAX_THUMBNAIL_PIXELS as f32) as u32;
    let size = [width as usize, height as usize];
    // A picture cached by the narrow pane may be too small for the sorter or
    // for a new zoom level. The size check makes that a one-time refresh,
    // while the engine's clamp keeps the comparison stable at large zooms.
    let fresh = thumbnails
        .pictures
        .get(&part)
        .is_some_and(|picture| !picture.stale && picture.texture.size() == size);
    if fresh {
        return None;
    }
    thumbnails.begin_request(part)?;
    Some(Action::RequestThumbnail(part, width, height))
}

fn duration_text(texts: &Texts, info: Option<&SlideInfo>) -> String {
    let seconds = info.map_or(0.0, |info| {
        if info.transition_duration.is_finite() {
            info.transition_duration.max(0.0)
        } else {
            0.0
        }
    });
    let mut value = format!("{:.1}", seconds);
    if texts.decimal_comma() {
        value = value.replace('.', ",");
    }
    texts.with("slide-duration", "seconds", &value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slide(selected: bool) -> Slide {
        Slide {
            name: String::new(),
            hash: String::new(),
            visible: true,
            selected,
        }
    }

    #[test]
    fn grid_is_responsive_and_preserves_the_slide_aspect() {
        let grid = grid_layout(1000.0, (1600, 900), 1.0, 10);
        assert_eq!(grid.columns, 4);
        assert_eq!(grid.picture.x, 200.0);
        assert!((grid.picture.y - 112.5).abs() < 0.001);
        let cells = grid.cells(pos2(20.0, 30.0), 10);
        assert_eq!(cells[1].rect.min.x, cells[0].rect.min.x + 216.0);
        assert_eq!(cells[4].rect.min.y, cells[0].rect.min.y + grid.cell.y + GAP);

        let narrow = grid_layout(100.0, (1600, 900), 1.0, 4);
        assert_eq!(narrow.columns, 1);
        assert_eq!(narrow.picture.x, 76.0);
        let zoomed = grid_layout(1000.0, (1600, 900), 2.0, 10);
        assert_eq!(zoomed.columns, 2);
        assert_eq!(zoomed.picture.x, 400.0);
    }

    #[test]
    fn insertion_gap_uses_row_then_column() {
        let grid = grid_layout(448.0, (1600, 900), 1.0, 5);
        assert_eq!(grid.columns, 2);
        let cells = grid.cells(pos2(20.0, 30.0), 5);
        let first = cells[0].picture.center();
        let second = cells[1].picture.center();
        let third = cells[2].picture.center();
        let fourth = cells[3].picture.center();

        assert_eq!(gap(&cells, 2, pos2(first.x - 1.0, first.y - 1.0)), 0);
        assert_eq!(gap(&cells, 2, pos2((first.x + second.x) / 2.0, first.y)), 1);
        assert_eq!(gap(&cells, 2, pos2(second.x + 1.0, first.y)), 2);
        assert_eq!(gap(&cells, 2, pos2(third.x - 1.0, third.y)), 2);
        assert_eq!(gap(&cells, 2, pos2((third.x + fourth.x) / 2.0, third.y)), 3);
        assert_eq!(
            gap(&cells, 2, pos2(0.0, cells[4].picture.center().y + 1.0),),
            5
        );
    }

    #[test]
    fn selection_follows_shift_and_ctrl() {
        assert_eq!(selection(&[1], 1, 3, Modifiers::SHIFT), [1, 2, 3]);
        assert_eq!(selection(&[1, 3], 1, 3, Modifiers::CTRL), [1]);
        assert_eq!(selection(&[1], 1, 1, Modifiers::COMMAND), [1]);
        assert_eq!(selection(&[1, 3], 1, 2, Modifiers::CTRL), [1, 2, 3]);
        assert_eq!(selection(&[1, 3], 1, 2, Modifiers::NONE), [2]);
    }

    #[test]
    fn dragging_an_unselected_slide_moves_only_that_slide() {
        let slides = vec![slide(false), slide(true), slide(true)];
        assert_eq!(dragged_slides(&slides, 0), [0]);
        assert_eq!(dragged_slides(&slides, 1), [1, 2]);
        assert!(dragged_slides(&slides, 9).is_empty());
    }
}
