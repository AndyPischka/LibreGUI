// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! App-owned Outline and Selection panes and their generation-checked data.

use eframe::egui::{self, Ui};
use protocol::{PaneKind, Request};

use crate::i18n::Texts;

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct OutlineRow {
    pub part: u32,
    pub text: String,
    pub level: i32,
    pub class: String,
    pub shape: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct OutlineSlide {
    part: u32,
    rows: Vec<OutlineRow>,
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct OutlineData {
    slides: Vec<OutlineSlide>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct ObjectRow {
    pub id: String,
    pub name: String,
    pub selected: bool,
    pub visible: bool,
    pub z_order: i32,
    pub depth: i32,
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct ObjectData {
    objects: Vec<ObjectRow>,
}

#[derive(Debug, Clone, Copy)]
struct Pending {
    part: u32,
    generation: u64,
}

/// Data and open state of both panes. A reply may never replace a newer request.
#[derive(Default)]
pub struct Panes {
    pub outline_open: bool,
    pub objects_open: bool,
    pub outline: Vec<OutlineRow>,
    pub objects: Vec<ObjectRow>,
    pub outline_focus_id: Option<egui::Id>,
    pub objects_focus_id: Option<egui::Id>,
    pub selected_object: Option<String>,
    outline_generation: u64,
    objects_generation: u64,
    outline_pending: Option<Pending>,
    objects_pending: Option<Pending>,
}

struct Slot<'a> {
    generation: &'a mut u64,
    pending: &'a mut Option<Pending>,
}

impl Panes {
    fn slot(&mut self, pane: PaneKind) -> Slot<'_> {
        match pane {
            PaneKind::Outline => Slot {
                generation: &mut self.outline_generation,
                pending: &mut self.outline_pending,
            },
            PaneKind::Objects => Slot {
                generation: &mut self.objects_generation,
                pending: &mut self.objects_pending,
            },
        }
    }

    /// Starts a request. `restart` supersedes an older request after a slide change.
    /// Only a restart clears rows; routine refreshes keep buttons stable for clicks.
    pub fn request(
        &mut self,
        pane: PaneKind,
        doc: u32,
        part: u32,
        restart: bool,
    ) -> Option<Request> {
        let slot = self.slot(pane);
        if slot.pending.is_some() && !restart {
            return None;
        }
        *slot.generation = slot.generation.wrapping_add(1);
        let generation = *slot.generation;
        *slot.pending = Some(Pending { part, generation });
        if restart {
            match pane {
                PaneKind::Outline => self.outline.clear(),
                PaneKind::Objects => {
                    self.objects.clear();
                    self.selected_object = None;
                }
            }
        }
        Some(Request::PaneData {
            doc,
            pane,
            part,
            generation,
        })
    }

    /// Applies only the newest answer for the slide that is still current.
    pub fn accept(
        &mut self,
        pane: PaneKind,
        part: u32,
        generation: u64,
        json: &str,
        current_part: u32,
    ) -> PaneReply {
        let slot = self.slot(pane);
        let Some(pending) = *slot.pending else {
            return PaneReply::Superseded;
        };
        if pending.generation != generation {
            return PaneReply::Superseded;
        }
        *slot.pending = None;
        if pending.part != part || part != current_part {
            return PaneReply::StalePart;
        }
        if json.is_empty() {
            return PaneReply::Invalid;
        }
        match pane {
            PaneKind::Outline => {
                let Ok(data) = serde_json::from_str::<OutlineData>(json) else {
                    return PaneReply::Invalid;
                };
                self.outline = data
                    .slides
                    .into_iter()
                    .flat_map(|slide| {
                        slide.rows.into_iter().map(move |mut row| {
                            row.part = slide.part;
                            row
                        })
                    })
                    .collect();
            }
            PaneKind::Objects => {
                let Ok(data) = serde_json::from_str::<ObjectData>(json) else {
                    return PaneReply::Invalid;
                };
                self.objects = data.objects;
                if self
                    .selected_object
                    .as_ref()
                    .is_some_and(|id| !self.objects.iter().any(|row| &row.id == id))
                {
                    self.selected_object = None;
                }
            }
        }
        PaneReply::Accepted
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneReply {
    Accepted,
    StalePart,
    Superseded,
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneEvent {
    ShowSlide(u32),
    SelectObject(String),
    SetObjectVisibility { id: String, visible: bool },
    OrderObject { id: String, command: &'static str },
}

/// Left pane with all title and outline paragraphs, replacing the thumbnails.
pub fn outline_panel(
    ui: &mut Ui,
    texts: &Texts,
    rows: &[OutlineRow],
    current: u32,
    open: &mut bool,
    focus_id: &mut Option<egui::Id>,
    out: &mut Vec<PaneEvent>,
) {
    egui::Panel::left("outline-pane")
        .default_size(230.0)
        .resizable(true)
        .show(ui, |ui| {
            let mut close_id = None;
            let mut focused_id = None;
            ui.horizontal(|ui| {
                ui.strong(texts.get("outline-pane"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let response = ui.small_button(texts.get("close-notice"));
                    close_id = Some(response.id);
                    if response.has_focus() {
                        focused_id = Some(response.id);
                    }
                    if response.clicked() {
                        *open = false;
                    }
                });
            });
            ui.separator();
            let mut first_id = None;
            let mut current_id = None;
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut previous_part = None;
                for row in rows {
                    let number = (previous_part != Some(row.part)).then(|| row.part + 1);
                    previous_part = Some(row.part);
                    let label = match number {
                        Some(number) => format!("{number}. {}", row.text),
                        None => row.text.clone(),
                    };
                    let response = ui
                        .horizontal(|ui| {
                            ui.add_space((row.level.max(0) as f32) * 14.0);
                            ui.selectable_label(current == row.part, label)
                        })
                        .inner;
                    first_id.get_or_insert(response.id);
                    if response.has_focus() {
                        focused_id = Some(response.id);
                    }
                    if current == row.part {
                        current_id = Some(response.id);
                    }
                    if response.clicked() {
                        out.push(PaneEvent::ShowSlide(row.part));
                    }
                }
            });
            if rows.is_empty() {
                ui.label(texts.get("outline-empty"));
            }
            *focus_id = focused_id.or(current_id).or(first_id).or(close_id);
        });
}

/// Right pane with stable object identity, visibility and z-order actions.
pub fn objects_panel(
    ui: &mut Ui,
    texts: &Texts,
    rows: &[ObjectRow],
    selected: &mut Option<String>,
    open: &mut bool,
    focus_id: &mut Option<egui::Id>,
    out: &mut Vec<PaneEvent>,
) {
    egui::Panel::right("selection-pane")
        .default_size(360.0)
        .resizable(true)
        .show(ui, |ui| {
            let mut close_id = None;
            let mut focused_id = None;
            ui.horizontal(|ui| {
                ui.strong(texts.get("selection-pane"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let response = ui.small_button(texts.get("close-notice"));
                    close_id = Some(response.id);
                    if response.has_focus() {
                        focused_id = Some(response.id);
                    }
                    if response.clicked() {
                        *open = false;
                    }
                });
            });
            ui.separator();
            let mut first_id = None;
            egui::ScrollArea::vertical().show(ui, |ui| {
                // PowerPoint lists the frontmost object first.
                for row in rows.iter().rev() {
                    let name = object_name(texts, &row.name);
                    let response = ui
                        .horizontal(|ui| {
                            ui.add_space((row.depth.max(0) as f32) * 14.0);
                            let visibility = if row.visible {
                                "selection-visible"
                            } else {
                                "selection-hidden"
                            };
                            let visibility_response = ui.small_button(texts.get(visibility));
                            if visibility_response.has_focus() {
                                focused_id = Some(visibility_response.id);
                            }
                            if visibility_response.clicked() {
                                out.push(PaneEvent::SetObjectVisibility {
                                    id: row.id.clone(),
                                    visible: !row.visible,
                                });
                            }
                            ui.selectable_label(
                                row.selected || selected.as_deref() == Some(row.id.as_str()),
                                name,
                            )
                        })
                        .inner;
                    first_id.get_or_insert(response.id);
                    if response.has_focus() {
                        focused_id = Some(response.id);
                    }
                    if response.clicked() {
                        *selected = Some(row.id.clone());
                        out.push(PaneEvent::SelectObject(row.id.clone()));
                    }
                    if row.selected || selected.as_deref() == Some(row.id.as_str()) {
                        for commands in [
                            [
                                ("object-back", "object-back"),
                                ("object-backward", "object-backward"),
                            ],
                            [
                                ("object-forward", "object-forward"),
                                ("object-front", "object-front"),
                            ],
                        ] {
                            ui.horizontal(|ui| {
                                ui.add_space((row.depth.max(0) as f32) * 14.0);
                                for (label, command) in commands {
                                    let response = ui.small_button(texts.get(label));
                                    if response.has_focus() {
                                        focused_id = Some(response.id);
                                    }
                                    if response.clicked() {
                                        out.push(PaneEvent::OrderObject {
                                            id: row.id.clone(),
                                            command,
                                        });
                                    }
                                }
                            });
                        }
                    }
                    ui.separator();
                }
            });
            if rows.is_empty() {
                ui.label(texts.get("selection-empty"));
            }
            *focus_id = focused_id.or(first_id).or(close_id);
        });
}

fn object_name(texts: &Texts, reported: &str) -> String {
    let key = if reported.ends_with("TitleTextShape") {
        "selection-object-title"
    } else if reported.ends_with("OutlinerShape") {
        "selection-object-outline"
    } else if reported.ends_with("SubtitleShape") || reported.ends_with("SubtitleTextShape") {
        "selection-object-subtitle"
    } else if reported.ends_with("GroupShape") {
        "selection-object-group"
    } else if reported.ends_with("GraphicObjectShape") {
        "selection-object-image"
    } else if reported.ends_with("TableShape") {
        "selection-object-table"
    } else if reported.ends_with("OLE2Shape") {
        "selection-object-ole"
    } else if reported.starts_with("com.sun.star.drawing.") {
        "selection-object-shape"
    } else if reported.starts_with("com.sun.star.presentation.") {
        "selection-object-text"
    } else {
        return reported.to_owned();
    };
    texts.get(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generation(request: Request) -> u64 {
        match request {
            Request::PaneData { generation, .. } => generation,
            _ => panic!("wrong request"),
        }
    }

    #[test]
    fn superseded_answers_do_not_clear_the_newest_request() {
        let mut panes = Panes::default();
        let first = panes
            .request(PaneKind::Objects, 7, 2, false)
            .map(generation)
            .unwrap();
        let second = panes
            .request(PaneKind::Objects, 7, 3, true)
            .map(generation)
            .unwrap();
        assert_ne!(first, second);
        assert_eq!(
            panes.accept(PaneKind::Objects, 2, first, "{}", 3),
            PaneReply::Superseded
        );
        // The second request is still pending and can therefore become stale,
        // rather than being mistaken for an already answered old generation.
        assert_eq!(
            panes.accept(PaneKind::Objects, 2, second, "", 3),
            PaneReply::StalePart
        );
        let third = panes
            .request(PaneKind::Objects, 7, 3, false)
            .map(generation)
            .unwrap();
        let json = r#"{"Objects":[{"Id":"object-1","Name":"Shape","Visible":true}]}"#;
        assert_eq!(
            panes.accept(PaneKind::Objects, 3, third, json, 3),
            PaneReply::Accepted
        );
        assert_eq!(panes.objects.len(), 1);
        assert_eq!(panes.objects[0].id, "object-1");
    }

    #[test]
    fn wrong_current_slide_and_invalid_answers_are_not_data() {
        let mut panes = Panes::default();
        let first = panes
            .request(PaneKind::Objects, 7, 1, false)
            .map(generation)
            .unwrap();
        assert_eq!(
            panes.accept(PaneKind::Objects, 1, first, "{}", 2),
            PaneReply::StalePart
        );
        let second = panes
            .request(PaneKind::Objects, 7, 2, false)
            .map(generation)
            .unwrap();
        assert_eq!(
            panes.accept(PaneKind::Objects, 2, second, "", 2),
            PaneReply::Invalid
        );
        let third = panes
            .request(PaneKind::Objects, 7, 2, false)
            .map(generation)
            .unwrap();
        assert_eq!(
            panes.accept(PaneKind::Objects, 2, third, "not json", 2),
            PaneReply::Invalid
        );
        let fourth = panes
            .request(PaneKind::Objects, 7, 2, false)
            .map(generation)
            .unwrap();
        assert_eq!(
            panes.accept(PaneKind::Objects, 2, fourth, r#"{"Objects":[]}"#, 2),
            PaneReply::Accepted
        );
        assert!(panes.objects.is_empty());
    }

    #[test]
    fn outline_flattens_rows_and_only_restarts_clear_old_rows() {
        let mut panes = Panes::default();
        let first = panes
            .request(PaneKind::Outline, 7, 0, false)
            .map(generation)
            .unwrap();
        let json = r#"{"Slides":[{"Part":0,"Rows":[{"Text":"Title","Level":0}]},{"Part":1,"Rows":[{"Text":"Body","Level":2}]}]}"#;
        assert_eq!(
            panes.accept(PaneKind::Outline, 0, first, json, 0),
            PaneReply::Accepted
        );
        assert_eq!(panes.outline.len(), 2);
        assert_eq!(panes.outline[1].part, 1);
        assert_eq!(panes.outline[1].level, 2);
        let _ = panes.request(PaneKind::Outline, 7, 0, false);
        assert_eq!(
            panes.outline.len(),
            2,
            "routine refresh keeps buttons stable"
        );
        let _ = panes.request(PaneKind::Outline, 7, 1, true);
        assert!(panes.outline.is_empty());
    }
}
