// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The icons of the commands: Microsoft's Fluent System Icons, a font under the
//! MIT licence, and the letters Word draws for bold, italic and underline.

use std::sync::Arc;

use eframe::egui::text::LayoutJob;
use eframe::egui::{
    self, Align, Align2, Button, Color32, Context, FontData, FontFamily, FontId, Id, Painter, Pos2,
    Rect, Response, Shape, Stroke, TextFormat, TextStyle, Ui, vec2,
};

use crate::glyphs::GLYPHS;
use crate::i18n::Texts;

const FONT: &str = "fluent";

/// Adds the icon font; its family is used for nothing else.
pub fn install(ctx: &egui::Context) {
    let font = include_bytes!("../assets/FluentSystemIcons-Regular.ttf");
    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert(FONT.to_owned(), Arc::new(FontData::from_static(font)));
    fonts
        .families
        .insert(FontFamily::Name(FONT.into()), vec![FONT.to_owned()]);
    ctx.set_fonts(fonts);
}

/// The character of a command's or menu's icon in the icon font.
pub fn glyph(id: &str) -> Option<char> {
    GLYPHS
        .iter()
        .find(|(name, _)| *name == id)
        .map(|&(_, glyph)| glyph)
}

pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT.into()))
}

/// A filled triangle pointing down (`up` false) or up, `half` wide.
pub fn triangle(painter: &Painter, centre: Pos2, half: f32, up: bool, color: Color32) {
    let tip = if up { -0.6 } else { 0.6 } * half;
    painter.add(Shape::convex_polygon(
        vec![
            centre + vec2(-half, -tip),
            centre + vec2(half, -tip),
            centre + vec2(0.0, tip),
        ],
        color,
        Stroke::NONE,
    ));
}

/// Whether the menus of a right click show icons, as chosen in the options.
pub fn set_menu_icons(ctx: &Context, on: bool) {
    ctx.data_mut(|data| data.insert_temp(menu_icons_id(), on));
}

fn menu_icons(ui: &Ui) -> bool {
    ui.data(|data| data.get_temp(menu_icons_id()))
        .unwrap_or(true)
}

fn menu_icons_id() -> Id {
    Id::unique("menu-icons")
}

/// Text of a menu, with room in front of it for an icon.
fn menu_text(ui: &Ui, name: &str) -> LayoutJob {
    let format = TextFormat {
        font_id: TextStyle::Button.resolve(ui.style()),
        color: ui.visuals().text_color(),
        valign: Align::Center,
        ..Default::default()
    };
    let mut job = LayoutJob::default();
    job.append(name, if menu_icons(ui) { 24.0 } else { 0.0 }, format);
    job
}

fn menu_icon(ui: &Ui, response: &Response, id: &str, texts: &Texts, enabled: bool) {
    if menu_icons(ui) {
        let color = if enabled {
            ui.visuals().text_color()
        } else {
            ui.visuals().weak_text_color()
        };
        let centre = response.rect.left_center() + vec2(14.0, 0.0);
        paint(ui.painter(), centre, id, texts, 16.0, color);
    }
}

/// An entry of the menu of a right click. An `icon` without a picture keeps
/// the name in line with the others.
pub fn menu_entry(
    ui: &mut Ui,
    texts: &Texts,
    (icon, name): (&str, &str),
    keys: Option<String>,
    selected: bool,
    enabled: bool,
) -> Response {
    let mut button = Button::selectable(selected, menu_text(ui, name));
    if let Some(keys) = keys {
        button = button.shortcut_text(keys);
    }
    let response = ui.add_enabled(enabled, button);
    menu_icon(ui, &response, icon, texts, enabled);
    response
}

/// A submenu in the menu of a right click.
pub fn submenu(
    ui: &mut Ui,
    texts: &Texts,
    (icon, name): (&str, &str),
    contents: impl FnOnce(&mut Ui),
) {
    let response = ui.menu_button(menu_text(ui, name), contents).response;
    menu_icon(ui, &response, icon, texts, true);
}

/// The icon of `id` around `centre`, about `size` high.
pub fn paint(painter: &Painter, centre: Pos2, id: &str, texts: &Texts, size: f32, color: Color32) {
    let letter = |text: &str, centre: Pos2| {
        painter.text(
            centre,
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(size * 0.85),
            color,
        )
    };
    match id {
        "bold" => {
            // Twice, a little apart: the fonts have no bold face.
            let text = texts.get("bold-letter");
            letter(&text, centre);
            letter(&text, centre + vec2(0.8, 0.0));
        }
        "italic" => {
            let mut job = egui::text::LayoutJob::default();
            let format = egui::TextFormat {
                font_id: FontId::proportional(size * 0.85),
                color,
                italics: true,
                ..Default::default()
            };
            job.append(&texts.get("italic-letter"), 0.0, format);
            let galley = painter.layout_job(job);
            painter.galley(centre - galley.size() / 2.0, galley, color);
        }
        "underline" => {
            let text = letter(&texts.get("underline-letter"), centre);
            painter.hline(text.x_range(), text.bottom() - 1.0, Stroke::new(1.4, color));
        }
        _ => {
            if let Some(glyph) = glyph(id) {
                painter.text(centre, Align2::CENTER_CENTER, glyph, font(size), color);
            }
        }
    }
}

/// The small arrow that opens a group's dialog.
pub fn launcher(painter: &Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.2, color);
    let small = Rect::from_center_size(rect.center(), vec2(7.0, 7.0));
    let end = small.right_bottom();
    for line in [
        [small.left_top(), small.right_top()],
        [small.left_top(), small.left_bottom()],
        [small.center(), end],
        [end, end - vec2(3.0, 0.0)],
        [end, end - vec2(0.0, 3.0)],
    ] {
        painter.line_segment(line, stroke);
    }
}
