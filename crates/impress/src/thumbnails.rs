// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The small pictures of the slides on the left.

use crate::ImpressModule;
use common::widgets::accent;
use editor::Module as _;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, FontId, Key, Modifiers, Rect, Role, Sense,
    Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, WidgetInfo, pos2, vec2,
};
use protocol::{Edit, Request, Slide};

use common::engine::Engine;
use common::i18n::Texts;
use editor::commands::Cmd;
use editor::panels;
use editor::ribbon::{LAYOUTS, slide_background_menu};

/// Room for the number of the slide, in points.
const NUMBER: f32 = 26.0;
/// Pictures under way at once; the slide itself comes first.
pub(crate) const MAX_IN_FLIGHT: usize = 2;
/// Maximum wait from the first pending invalidation. Later notifications join
/// that request instead of restarting the wait or causing a duplicate.
const REQUEST_QUIET: Duration = Duration::from_millis(150);

pub(crate) struct Picture {
    pub(crate) texture: TextureHandle,
    pub(crate) stale: bool,
}

#[derive(Debug, Clone, Copy)]
struct Drag {
    part: u32,
    gap: usize,
}

/// Wall-clock request and reply counters for one slide thumbnail.
#[derive(Debug, Clone, Copy, Default)]
pub struct ThumbnailMetric {
    pub invalidations: u64,
    pub requests: u64,
    pub replies: u64,
    pub last_invalidation: Option<Instant>,
    pub last_request: Option<Instant>,
    pub last_reply: Option<Instant>,
    /// Whether the last reply was invalidated while it was in flight.
    pub last_reply_stale: bool,
}

#[derive(Default)]
pub struct Thumbnails {
    /// The slide being edited, counted from 0.
    pub current: u32,
    /// Whether the slide keys belong to this pane rather than the document.
    pub focused: bool,
    pub(crate) focused_id: Option<egui::Id>,
    /// Current slide response, available even before the first click.
    pub(crate) current_id: Option<egui::Id>,
    context_menu_at: Option<egui::Pos2>,
    pub(crate) pictures: HashMap<u32, Picture>,
    pub(crate) in_flight: HashSet<u32>,
    generations: HashMap<u32, u64>,
    invalidated_at: HashMap<u32, Instant>,
    requested_generations: HashMap<u32, u64>,
    metrics: HashMap<u32, ThumbnailMetric>,
    drag: Option<Drag>,
    last_current: u32,
}

/// The slides selected after a click on `clicked`.
pub(crate) fn chosen(
    before: &[u32],
    current: u32,
    clicked: u32,
    shift: bool,
    command: bool,
) -> Vec<u32> {
    if shift {
        return (current.min(clicked)..=current.max(clicked)).collect();
    }
    if !command {
        return vec![clicked];
    }
    let mut slides: Vec<u32> = before
        .iter()
        .copied()
        .filter(|slide| *slide != clicked)
        .collect();
    if slides.len() == before.len() {
        slides.push(clicked);
        slides.sort_unstable();
    }
    // At least one slide stays selected.
    if slides.is_empty() {
        vec![clicked]
    } else {
        slides
    }
}

/// The insertion position before the row whose centre is below the pointer.
fn gap(rows: &[Rect], y: f32) -> usize {
    rows.iter().filter(|row| row.center().y < y).count()
}

impl Thumbnails {
    /// `None` stands for every slide. In-flight requests keep their old
    /// generation, so their replies cannot overwrite a newer invalidation.
    pub fn invalidate(&mut self, part: Option<u32>) {
        let affected: HashSet<u32> = match part {
            Some(part) => [part].into_iter().collect(),
            None => self
                .pictures
                .keys()
                .chain(self.in_flight.iter())
                .chain(self.requested_generations.keys())
                .chain(self.generations.keys())
                .copied()
                .collect(),
        };
        let now = Instant::now();
        for number in affected {
            let generation = self.generations.entry(number).or_default();
            *generation += 1;
            self.invalidated_at.entry(number).or_insert(now);
            let metric = self.metrics.entry(number).or_default();
            metric.invalidations += 1;
            metric.last_invalidation = Some(now);
            if let Some(picture) = self.pictures.get_mut(&number) {
                picture.stale = true;
            }
        }
    }

    /// Counters since the last [`Self::reset_metrics`] call.
    pub fn metric(&self, part: u32) -> ThumbnailMetric {
        self.metrics.get(&part).copied().unwrap_or_default()
    }

    /// Clears counters, not cache generations or requests already in flight.
    pub fn reset_metrics(&mut self) {
        self.metrics.clear();
    }

    fn generation(&self, part: u32) -> u64 {
        self.generations.get(&part).copied().unwrap_or(0)
    }

    /// Marks one real request and returns the generation it belongs to.
    pub(crate) fn begin_request(&mut self, part: u32) -> Option<u64> {
        if self
            .invalidated_at
            .get(&part)
            .is_some_and(|changed| changed.elapsed() < REQUEST_QUIET)
        {
            return None;
        }
        if self.in_flight.len() >= MAX_IN_FLIGHT || self.in_flight.contains(&part) {
            return None;
        }
        let generation = self.generation(part);
        self.in_flight.insert(part);
        self.requested_generations.insert(part, generation);
        self.invalidated_at.remove(&part);
        let metric = self.metrics.entry(part).or_default();
        metric.requests += 1;
        metric.last_request = Some(Instant::now());
        Some(generation)
    }

    pub fn arrived(&mut self, ctx: &egui::Context, part: u32, size: [usize; 2], pixels: &[u8]) {
        let requested = self.requested_generations.remove(&part);
        self.in_flight.remove(&part);
        let valid = pixels.len() == size[0] * size[1] * 4;
        let stale = !valid || requested != Some(self.generation(part));
        let metric = self.metrics.entry(part).or_default();
        metric.replies += 1;
        metric.last_reply = Some(Instant::now());
        metric.last_reply_stale = stale;
        if valid {
            let image = ColorImage::from_rgba_premultiplied(size, pixels);
            let texture = ctx.load_texture("thumbnail", image, TextureOptions::LINEAR);
            self.pictures.insert(part, Picture { texture, stale });
        } else if let Some(picture) = self.pictures.get_mut(&part) {
            picture.stale = true;
        }
    }

    /// `size` is that of a slide in twips.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut Ui,
        texts: &Texts,
        slides: &[Slide],
        size: (i32, i32),
        background: i32,
        doc: u32,
        mut engine: Option<&mut Engine>,
        out: &mut Vec<Edit>,
        commands_out: &mut Vec<Cmd>,
        context_menu: bool,
    ) {
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                let width = (ui.available_width() - NUMBER - 8.0).max(40.0);
                let height = width * size.1 as f32 / size.0.max(1) as f32;
                let row_size = vec2(ui.available_width(), height + 10.0);
                let mut rows = Vec::with_capacity(slides.len());
                let mut current_response = None;
                for (number, slide) in (0u32..).zip(slides) {
                    let (rect, response) =
                        ui.allocate_exact_size(row_size, Sense::click_and_drag());
                    rows.push(rect);
                    let name = texts.with("slide-number", "number", &(number + 1).to_string());
                    response.widget_info(|| {
                        WidgetInfo::selected(Role::Button, true, slide.selected, &name)
                    });
                    let modifiers = ui.input(|input| input.modifiers);
                    if response.clicked() {
                        self.focused = true;
                        self.focused_id = Some(response.id);
                        response.request_focus();
                        self.select(slides, number, modifiers, out);
                    }
                    if response.secondary_clicked() {
                        self.focused = true;
                        self.focused_id = Some(response.id);
                        response.request_focus();
                        self.select(slides, number, Modifiers::NONE, out);
                    }
                    if response.drag_started() {
                        self.focused = true;
                        self.focused_id = Some(response.id);
                        response.request_focus();
                        self.drag = Some(Drag {
                            part: number,
                            gap: number as usize,
                        });
                    }
                    if number == self.current {
                        self.current_id = Some(response.id);
                        current_response = Some(response.clone());
                    }
                    panels::popup_context_menu(
                        &response,
                        context_menu.then(|| response.rect.center()),
                        &mut self.context_menu_at,
                        |ui| {
                            let kind = ImpressModule::PROFILE;
                            panels::menu_entries(
                                ui,
                                texts,
                                kind,
                                &["slide-new", "slide-duplicate", "slide-delete", ""],
                                true,
                                commands_out,
                            );
                            ui.menu_button(texts.get("slide-layout"), |ui| {
                                panels::menu_entries(ui, texts, kind, LAYOUTS, true, commands_out);
                            });
                            panels::menu_entries(
                                ui,
                                texts,
                                kind,
                                &["slide-reset", "ruler", "", "slide-hide", "comment"],
                                true,
                                commands_out,
                            );
                            ui.menu_button(texts.get("slide-background"), |ui| {
                                if let Some(color) = slide_background_menu(ui, texts, background) {
                                    commands_out.push(Cmd::with(
                                        "libregui:slide-background",
                                        &[("Color", "long", color.into())],
                                    ));
                                }
                            });
                        },
                    );
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let picture =
                        Rect::from_min_size(rect.min + vec2(NUMBER, 5.0), vec2(width, height));
                    self.paint(ui, rect, picture, number, slide);
                    self.ask(ui, picture, number, doc, engine.as_deref_mut());
                }

                let pointer = ui.input(|input| input.pointer.interact_pos());
                if let (Some(drag), Some(pointer)) = (&mut self.drag, pointer) {
                    drag.gap = gap(&rows, pointer.y);
                    let y = rows
                        .get(drag.gap)
                        .map_or_else(|| rows.last().map_or(0.0, |row| row.max.y), |row| row.min.y);
                    let x = rows.first().map_or(0.0, |row| row.min.x);
                    let right = rows.first().map_or(x, |row| row.max.x);
                    ui.painter()
                        .line_segment([pos2(x, y), pos2(right, y)], Stroke::new(2.0, accent(ui)));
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
                    let selected = slides
                        .get(drag.part as usize)
                        .is_some_and(|slide| slide.selected);
                    if !selected {
                        out.push(Edit::SelectSlides(vec![drag.part]));
                    }
                    out.push(Edit::MoveSlides(drag.gap as i32 - 1));
                }
                if self.last_current != self.current {
                    if let Some(response) = current_response {
                        response.scroll_to_me(None);
                    }
                    self.last_current = self.current;
                }
            });
    }

    fn select(
        &mut self,
        slides: &[Slide],
        clicked: u32,
        modifiers: Modifiers,
        out: &mut Vec<Edit>,
    ) {
        let before: Vec<u32> = slides
            .iter()
            .enumerate()
            .filter(|(_, slide)| slide.selected)
            .map(|(part, _)| part as u32)
            .collect();
        let selected = chosen(
            &before,
            self.current,
            clicked,
            modifiers.shift,
            modifiers.command,
        );
        if modifiers.is_none() {
            out.push(Edit::ShowSlide(clicked));
        }
        out.push(Edit::SelectSlides(selected));
    }

    pub(crate) fn paint(&self, ui: &Ui, row: Rect, rect: Rect, number: u32, slide: &Slide) {
        let painter = ui.painter();
        let text = ui.visuals().text_color();
        let place = row.min + vec2(4.0, 6.0);
        let label = painter.text(
            place,
            Align2::LEFT_TOP,
            number + 1,
            FontId::proportional(12.0),
            text,
        );
        if !slide.visible {
            // As PowerPoint: the number of a hidden slide is crossed out.
            let line = [label.left_top(), label.right_bottom()];
            painter.line_segment(line, Stroke::new(1.5, text));
        }
        painter.rect_filled(rect, CornerRadius::ZERO, Color32::WHITE);
        if let Some(picture) = self.pictures.get(&number) {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            let faded = if slide.visible { 255 } else { 110 };
            painter.image(
                picture.texture.id(),
                rect,
                uv,
                Color32::from_white_alpha(faded),
            );
        }
        if slide.selected {
            let color = accent(ui);
            painter.rect_filled(
                rect,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 77),
            );
        }
        let stroke = if number == self.current {
            Stroke::new(2.5, accent(ui))
        } else {
            Stroke::new(1.0, Color32::GRAY)
        };
        painter.rect_stroke(rect, 2.0, stroke, StrokeKind::Outside);
    }

    fn ask(&mut self, ui: &Ui, rect: Rect, part: u32, doc: u32, engine: Option<&mut Engine>) {
        let fresh = self.pictures.get(&part).is_some_and(|p| !p.stale);
        if fresh {
            return;
        }
        let Some(engine) = engine else { return };
        if self.begin_request(part).is_none() {
            return;
        }
        let pixels = rect.size() * ui.ctx().pixels_per_point();
        engine.send(&Request::Thumbnail {
            doc,
            part,
            width: pixels.x.round() as u32,
            height: pixels.y.round() as u32,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_follows_shift_and_command() {
        assert_eq!(chosen(&[1], 1, 3, true, false), [1, 2, 3]);
        assert_eq!(chosen(&[1, 3], 1, 3, false, true), [1]);
        assert_eq!(chosen(&[1], 1, 1, false, true), [1]);
        assert_eq!(chosen(&[1, 3], 1, 2, false, true), [1, 2, 3]);
        assert_eq!(chosen(&[1, 3], 1, 2, false, false), [2]);
    }

    #[test]
    fn insertion_gap_counts_rows_above_the_pointer() {
        let rows =
            [0.0, 100.0, 200.0].map(|y| Rect::from_min_size(pos2(0.0, y), vec2(150.0, 80.0)));
        assert_eq!(gap(&rows, 20.0), 0);
        assert_eq!(gap(&rows, 60.0), 1);
        assert_eq!(gap(&rows, 160.0), 2);
        assert_eq!(gap(&rows, 300.0), 3);
    }

    #[test]
    fn invalidation_during_a_request_cannot_mark_an_old_reply_fresh() {
        let context = egui::Context::default();
        let mut thumbnails = Thumbnails::default();
        assert_eq!(thumbnails.begin_request(0), Some(0));
        assert_eq!(thumbnails.begin_request(0), None, "no duplicate in flight");
        thumbnails.invalidate(Some(0));
        thumbnails.arrived(&context, 0, [1, 1], &[255; 4]);
        assert!(thumbnails.pictures[&0].stale);
        assert!(thumbnails.metric(0).last_reply_stale);

        thumbnails
            .invalidated_at
            .insert(0, Instant::now() - REQUEST_QUIET);
        assert_eq!(thumbnails.begin_request(0), Some(1));
        thumbnails.arrived(&context, 0, [1, 1], &[255; 4]);
        assert!(!thumbnails.pictures[&0].stale);
        assert!(!thumbnails.metric(0).last_reply_stale);
        assert_eq!(thumbnails.metric(0).requests, 2);
        assert_eq!(thumbnails.metric(0).replies, 2);
    }
}
