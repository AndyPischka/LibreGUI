// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Choice of an installed presentation design.

use std::{io, path::Path};

use eframe::egui::{
    self, ColorImage, FontId, Rect, Sense, Stroke, StrokeKind, TextureOptions, WidgetInfo, vec2,
};

use crate::dialogs::{Answer, Shape, modal};
use crate::i18n::Texts;
use crate::ribbon::accent;

struct Design {
    file: String,
    name: String,
    /// Decoded `Thumbnails/thumbnail.png`, until its texture has been created.
    thumbnail: Option<engine_host::DesignThumbnail>,
    /// Kept for the whole dialog; a dropped handle frees the texture before painting.
    texture: Option<egui::TextureHandle>,
}

pub struct DesignDialog {
    designs: Vec<Design>,
    selected: usize,
    error: Option<io::Error>,
    fresh: bool,
}

pub enum DesignEvent {
    Close,
    Open(String),
}

impl DesignDialog {
    pub fn new() -> Self {
        match engine_host::presentation_designs() {
            Ok(files) => {
                let designs = files
                    .into_iter()
                    .map(|file| {
                        let name = Path::new(&file)
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .replace('_', " ");
                        // A missing or damaged preview must not make an otherwise
                        // usable installed template impossible to open.
                        let thumbnail = engine_host::presentation_design_thumbnail(&file)
                            .ok()
                            .flatten();
                        Design {
                            file,
                            name,
                            thumbnail,
                            texture: None,
                        }
                    })
                    .collect();
                Self {
                    designs,
                    selected: 0,
                    error: None,
                    fresh: true,
                }
            }
            Err(error) => Self {
                designs: Vec::new(),
                selected: 0,
                error: Some(error),
                fresh: true,
            },
        }
    }

    /// `None` keeps the dialog open.
    pub fn show(&mut self, ctx: &egui::Context, texts: &Texts) -> Option<DesignEvent> {
        for (index, design) in self.designs.iter_mut().enumerate() {
            if design.texture.is_none() {
                let uri = format!("libregui-design-{index}-{}", design.file);
                design.texture = design.thumbnail.take().map(|thumbnail| {
                    let image = ColorImage::from_rgba_unmultiplied(
                        [thumbnail.width as usize, thumbnail.height as usize],
                        &thumbnail.pixels,
                    );
                    ctx.load_texture(uri, image, TextureOptions::LINEAR)
                });
            }
        }
        let fresh = std::mem::take(&mut self.fresh);
        self.selected = self.selected.min(self.designs.len().saturating_sub(1));
        let mut shape = Shape::new(texts.get("new-design"), 420.0);
        shape.ok_enabled = !self.designs.is_empty();
        let answer = modal(ctx, texts, shape, fresh, |ui| {
            if let Some(error) = &self.error {
                let message = if error.kind() == io::ErrorKind::Unsupported {
                    texts.get("designs-unsupported")
                } else {
                    texts.with("designs-error", "detail", &error.to_string())
                };
                ui.colored_label(ui.visuals().error_fg_color, message);
            } else if self.designs.is_empty() {
                ui.label(texts.get("designs-empty"));
            } else {
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .show(ui, |ui| {
                        egui::Grid::new("design-previews")
                            .num_columns(2)
                            .spacing(vec2(8.0, 8.0))
                            .show(ui, |ui| {
                                for (index, design) in self.designs.iter().enumerate() {
                                    let selected = self.selected == index;
                                    let (rect, response) =
                                        ui.allocate_exact_size(vec2(180.0, 132.0), Sense::click());
                                    response.widget_info(|| {
                                        WidgetInfo::selected(
                                            egui::Role::Button,
                                            true,
                                            selected,
                                            &design.name,
                                        )
                                    });
                                    let visuals =
                                        ui.style().interact_selectable(&response, selected);
                                    if selected || response.hovered() {
                                        ui.painter().rect_filled(rect, 3.0, visuals.weak_bg_fill);
                                    }
                                    let picture = Rect::from_min_size(
                                        rect.min + vec2(4.0, 4.0),
                                        vec2(172.0, 92.0),
                                    );
                                    if let Some(texture) = &design.texture {
                                        let image = egui::Image::from_texture(texture)
                                            .fit_to_exact_size(picture.size())
                                            .sense(Sense::hover());
                                        let _ = ui.put(picture, image);
                                    } else {
                                        ui.painter().rect_filled(
                                            picture,
                                            2.0,
                                            ui.visuals().faint_bg_color,
                                        );
                                        ui.painter().text(
                                            picture.center(),
                                            egui::Align2::CENTER_CENTER,
                                            texts.get("design-no-preview"),
                                            FontId::proportional(11.0),
                                            ui.visuals().weak_text_color(),
                                        );
                                    }
                                    let stroke = if selected || response.hovered() {
                                        Stroke::new(2.0, accent(ui))
                                    } else {
                                        ui.visuals().widgets.noninteractive.bg_stroke
                                    };
                                    ui.painter().rect_stroke(
                                        picture,
                                        2.0,
                                        stroke,
                                        StrokeKind::Inside,
                                    );
                                    ui.painter().text(
                                        rect.center_bottom() - vec2(0.0, 13.0),
                                        egui::Align2::CENTER_CENTER,
                                        &design.name,
                                        FontId::proportional(12.0),
                                        visuals.text_color(),
                                    );
                                    if fresh && selected {
                                        response.request_focus();
                                    }
                                    if response.clicked() {
                                        self.selected = index;
                                    }
                                    if index % 2 == 1 {
                                        ui.end_row();
                                    }
                                }
                            });
                    });
            }
        });
        match answer {
            None => None,
            Some(Answer::Cancel) => Some(DesignEvent::Close),
            Some(Answer::Ok | Answer::Extra) => self
                .designs
                .get(self.selected)
                .map(|design| DesignEvent::Open(design.file.clone()))
                .or(Some(DesignEvent::Close)),
        }
    }
}
