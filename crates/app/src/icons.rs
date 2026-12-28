// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The icons of the commands: Microsoft's Fluent System Icons, a font under the
//! MIT licence, and the letters Word draws for bold, italic and underline.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, FontData, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke, vec2,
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
