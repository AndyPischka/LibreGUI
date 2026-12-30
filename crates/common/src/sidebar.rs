// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The sidebar at the right edge, as LibreOffice has it: a strip of icons, each
//! opening one deck. Office has no equivalent.

use crate::widgets::focus_ring;
use eframe::egui::{self, Sense, Ui, Vec2, WidgetInfo, vec2};

use crate::i18n::Texts;
use crate::icons;

/// One entry of the strip.
pub struct Deck {
    /// Stable, as it is kept in the settings.
    pub id: String,
    /// The command or menu whose icon stands for it.
    pub icon: &'static str,
    pub name: String,
    /// Shown instead of the icon, for decks of extensions.
    pub picture: Option<egui::TextureHandle>,
}

/// Draws the strip and the open deck, if it is one of `decks`. `contents` gets
/// the id of the open deck; a click on an icon changes `open`. Returns the
/// button that closes the deck, for the keyboard.
pub fn show(
    ui: &mut Ui,
    texts: &Texts,
    decks: &[Deck],
    open: &mut Option<String>,
    contents: impl FnOnce(&mut Ui, &str),
) -> Option<egui::Id> {
    egui::Panel::right("sidebar-strip")
        .resizable(false)
        .exact_size(36.0)
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                for deck in decks {
                    let on = open.as_deref() == Some(deck.id.as_str());
                    if icon(ui, texts, deck, on).clicked() {
                        *open = (!on).then(|| deck.id.clone());
                    }
                }
            });
        });
    let deck = decks
        .iter()
        .find(|d| open.as_deref() == Some(d.id.as_str()))?;
    let mut closer = None;
    egui::Panel::right("sidebar-deck")
        .default_size(300.0)
        .resizable(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading(&deck.name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let close = ui
                        .small_button("×")
                        .on_hover_text(texts.get("sidebar-close"));
                    close.widget_info(|| {
                        WidgetInfo::labeled(egui::Role::Button, true, texts.get("sidebar-close"))
                    });
                    closer = Some(close.id);
                    if close.clicked() {
                        *open = None;
                    }
                });
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| contents(ui, &deck.id));
        });
    closer
}

fn icon(ui: &mut Ui, texts: &Texts, deck: &Deck, on: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let label = texts.with("sidebar-deck", "name", &deck.name);
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, on, &label));
    let visuals = ui.style().interact_selectable(&response, on);
    if on || response.hovered() {
        ui.painter().rect_filled(rect, 3.0, visuals.weak_bg_fill);
    }
    let centre = rect.center() + vec2(0.0, 0.5);
    if let Some(picture) = &deck.picture {
        let at = egui::Rect::from_center_size(centre, Vec2::splat(20.0));
        egui::Image::new(picture).paint_at(ui, at);
    } else {
        icons::paint(
            ui.painter(),
            centre,
            deck.icon,
            texts,
            20.0,
            visuals.text_color(),
        );
    }
    focus_ring(ui, &response);
    response.on_hover_text(&deck.name)
}
