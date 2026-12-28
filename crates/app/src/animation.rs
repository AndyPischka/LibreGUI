// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The animation pane and the names of effects reported by LibreOffice.

use eframe::egui::{self, Ui};

use crate::commands::Cmd;
use crate::i18n::Texts;
use crate::state::Effect;

/// The Fluent key for a preset, or the generic label for an unknown one.
pub fn effect_name(texts: &Texts, preset: &str) -> String {
    let key = match preset {
        "ooo-entrance-appear" => "effect-ooo-entrance-appear",
        "ooo-entrance-fade-in" => "effect-ooo-entrance-fade-in",
        "ooo-entrance-wipe" => "effect-ooo-entrance-wipe",
        _ => "effect-other",
    };
    texts.get(key)
}

/// Lists the effects of the current slide and edits their order and duration.
pub fn panel(
    ui: &mut Ui,
    texts: &Texts,
    effects: &[Effect],
    open: &mut bool,
    selected: &mut usize,
    focus_id: &mut Option<egui::Id>,
    out: &mut Vec<Cmd>,
) {
    egui::Panel::right("animation-pane")
        .default_size(250.0)
        .resizable(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong(texts.get("animation-pane"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let response = ui.small_button(texts.get("close-notice"));
                    *focus_id = Some(response.id);
                    if response.clicked() {
                        *open = false;
                    }
                });
            });
            ui.separator();
            *selected = (*selected).min(effects.len().saturating_sub(1));
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (index, effect) in effects.iter().enumerate() {
                    let name = effect_name(texts, &effect.preset);
                    let label = format!("{}  {name}", index + 1);
                    let response = ui.selectable_label(*selected == index, label);
                    if response.clicked() {
                        *selected = index;
                    }
                    if !effect.name.is_empty() {
                        ui.label(&effect.name);
                    }
                    ui.horizontal(|ui| {
                        ui.label(texts.get("animation-duration"));
                        let mut duration = effect.duration;
                        let response = ui.add(
                            egui::DragValue::new(&mut duration)
                                .range(0.0..=60.0)
                                .speed(0.1)
                                .suffix(" s"),
                        );
                        if response.changed() && *selected == index {
                            let values = [
                                ("Index", "long", index.into()),
                                ("Duration", "float", duration.into()),
                            ];
                            out.push(Cmd::with("libregui:duration-effect", &values));
                        }
                    });
                    ui.separator();
                }
            });
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        *selected > 0,
                        egui::Button::new(texts.get("animation-earlier")),
                    )
                    .clicked()
                {
                    out.push(Cmd::id("animation-earlier"));
                }
                if ui
                    .add_enabled(
                        effects.len() > 1 && *selected + 1 < effects.len(),
                        egui::Button::new(texts.get("animation-later")),
                    )
                    .clicked()
                {
                    out.push(Cmd::id("animation-later"));
                }
                if ui
                    .add_enabled(
                        !effects.is_empty(),
                        egui::Button::new(texts.get("animation-remove")),
                    )
                    .clicked()
                {
                    let values = [("Index", "long", (*selected).into())];
                    out.push(Cmd::with("libregui:remove-effect", &values));
                }
            });
        });
}

/// Draws the effect number at the upper-left corner of its target object.
pub fn paint_badges(ui: &Ui, badges: &[(egui::Rect, usize)], color: egui::Color32) {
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
