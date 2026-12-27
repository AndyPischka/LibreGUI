// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Icons, drawn: egui's default fonts have neither most symbols nor bold.

use eframe::egui::{
    self, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2,
};

use crate::i18n::Texts;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// Shown as text.
    None,
    Letter(&'static str),
    Save,
    New,
    Open,
    Print,
    Pdf,
    Spelling,
    Cut,
    Copy,
    PlainText,
    Brush,
    Clear,
    LineSpacing,
    Undo,
    Redo,
    Grow,
    Shrink,
    Bold,
    Italic,
    Underline,
    Strikeout,
    Sub,
    Super,
    Bullets,
    Numbering,
    Outdent,
    Indent,
    AlignLeft,
    AlignCenter,
    AlignRight,
    Justify,
    /// The small arrow that opens a group's dialog.
    Launcher,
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

pub fn paint(painter: &Painter, rect: Rect, icon: Icon, texts: &Texts, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    let inner = Rect::from_center_size(rect.center(), vec2(14.0, 14.0));
    let at = |x: f32, y: f32| inner.min + vec2(x, y);
    let line = |x1: f32, y1: f32, x2: f32, y2: f32| {
        painter.line_segment([at(x1, y1), at(x2, y2)], stroke);
    };
    let letter = |text: &str, centre: Pos2, size: f32| {
        painter.text(
            centre,
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(size),
            color,
        )
    };
    match icon {
        Icon::None => {}
        Icon::Letter(text) => {
            letter(text, rect.center(), 15.0);
        }
        Icon::Bold => {
            // Twice, a little apart: the fonts have no bold face.
            let text = texts.get("bold-letter");
            letter(&text, rect.center(), 15.0);
            letter(&text, rect.center() + vec2(0.8, 0.0), 15.0);
        }
        Icon::Italic => {
            let mut job = egui::text::LayoutJob::default();
            let format = egui::TextFormat {
                font_id: FontId::proportional(15.0),
                color,
                italics: true,
                ..Default::default()
            };
            job.append(&texts.get("italic-letter"), 0.0, format);
            let galley = painter.layout_job(job);
            painter.galley(rect.center() - galley.size() / 2.0, galley, color);
        }
        Icon::Underline => {
            let text = letter(&texts.get("underline-letter"), rect.center(), 14.0);
            painter.hline(text.x_range(), text.bottom() - 1.0, stroke);
        }
        Icon::Strikeout => {
            let text = letter("ab", rect.center(), 14.0);
            painter.hline(text.x_range().expand(1.0), text.center().y + 1.0, stroke);
        }
        Icon::Sub | Icon::Super => {
            letter("x", at(5.0, 7.0), 14.0);
            let y = if icon == Icon::Sub { 11.0 } else { 3.0 };
            letter("2", at(11.5, y), 9.0);
        }
        Icon::Grow | Icon::Shrink => {
            letter("A", at(5.0, 8.0), 15.0);
            triangle(painter, at(12.0, 3.0), 3.0, icon == Icon::Grow, color);
        }
        Icon::Save => {
            painter.rect_stroke(inner.shrink(0.5), 1.0, stroke, StrokeKind::Inside);
            let top = Rect::from_min_max(at(4.0, 0.5), at(10.0, 5.0));
            painter.rect_stroke(top, 0.0, stroke, StrokeKind::Inside);
            let label = Rect::from_min_max(at(3.0, 8.0), at(11.0, 13.5));
            painter.rect_stroke(label, 0.0, stroke, StrokeKind::Inside);
        }
        Icon::New => {
            let points = [
                (3.0, 0.5),
                (8.5, 0.5),
                (12.0, 4.0),
                (12.0, 13.5),
                (3.0, 13.5),
            ];
            let points = points.map(|(x, y)| at(x, y)).to_vec();
            painter.add(Shape::closed_line(points, stroke));
            line(8.5, 0.5, 8.5, 4.0);
            line(8.5, 4.0, 12.0, 4.0);
        }
        Icon::Open => {
            let points = [
                (0.5, 2.5),
                (5.0, 2.5),
                (6.5, 4.5),
                (12.0, 4.5),
                (12.0, 12.0),
                (0.5, 12.0),
            ];
            let points = points.map(|(x, y)| at(x, y)).to_vec();
            painter.add(Shape::closed_line(points, stroke));
            line(2.5, 7.0, 14.0, 7.0);
            line(14.0, 7.0, 12.0, 12.0);
        }
        Icon::Print => {
            let body = Rect::from_min_max(at(0.5, 5.0), at(13.5, 10.5));
            painter.rect_stroke(body, 1.0, stroke, StrokeKind::Middle);
            line(3.5, 5.0, 3.5, 1.0);
            line(3.5, 1.0, 10.5, 1.0);
            line(10.5, 1.0, 10.5, 5.0);
            let paper = Rect::from_min_max(at(3.5, 8.5), at(10.5, 13.5));
            painter.rect_stroke(paper, 0.0, stroke, StrokeKind::Middle);
        }
        Icon::Pdf => {
            painter.rect_stroke(inner.shrink(0.5), 1.0, stroke, StrokeKind::Inside);
            letter("PDF", inner.center(), 7.0);
        }
        Icon::Spelling => {
            letter("abc", at(7.0, 4.0), 9.0);
            line(3.0, 10.0, 6.0, 13.0);
            line(6.0, 13.0, 12.0, 8.0);
        }
        Icon::Cut => {
            painter.circle_stroke(at(3.0, 11.5), 2.2, stroke);
            painter.circle_stroke(at(11.0, 11.5), 2.2, stroke);
            line(4.3, 9.7, 11.0, 0.5);
            line(9.7, 9.7, 3.0, 0.5);
        }
        Icon::Copy => {
            let back = Rect::from_min_max(at(1.0, 0.5), at(9.0, 10.0));
            painter.rect_stroke(back, 1.0, stroke, StrokeKind::Middle);
            let front = Rect::from_min_max(at(5.0, 4.0), at(13.0, 13.5));
            painter.rect_filled(front, 1.0, Color32::WHITE);
            painter.rect_stroke(front, 1.0, stroke, StrokeKind::Middle);
        }
        Icon::PlainText => {
            let board = Rect::from_min_max(at(1.0, 2.0), at(13.0, 14.0));
            painter.rect_stroke(board, 1.0, stroke, StrokeKind::Middle);
            line(5.0, 1.0, 9.0, 1.0);
            letter("A", at(7.0, 8.5), 10.0);
        }
        Icon::Brush => {
            let head = Rect::from_min_max(at(2.0, 1.0), at(12.0, 5.0));
            painter.rect_stroke(head, 1.0, stroke, StrokeKind::Middle);
            line(2.0, 7.0, 12.0, 7.0);
            line(2.0, 5.0, 2.0, 7.0);
            line(12.0, 5.0, 12.0, 7.0);
            line(7.0, 7.0, 7.0, 13.5);
        }
        Icon::Clear => {
            letter("A", at(5.0, 6.0), 14.0);
            line(7.0, 13.0, 13.0, 7.0);
            line(9.5, 14.0, 14.0, 9.5);
            line(7.0, 13.0, 9.5, 14.0);
        }
        Icon::LineSpacing => {
            for y in [2.0, 7.0, 12.0] {
                line(6.0, y, 14.0, y);
            }
            line(2.0, 1.0, 2.0, 13.0);
            triangle(painter, at(2.0, 2.0), 2.5, true, color);
            triangle(painter, at(2.0, 12.0), 2.5, false, color);
        }
        Icon::Undo | Icon::Redo => {
            let flip = |x: f32| if icon == Icon::Undo { x } else { 14.0 - x };
            let bow = [
                (2.0, 5.0),
                (9.0, 5.0),
                (11.5, 7.0),
                (11.5, 9.5),
                (9.0, 12.0),
            ];
            painter.add(Shape::line(
                bow.iter().map(|&(x, y)| at(flip(x), y)).collect(),
                stroke,
            ));
            line(flip(2.0), 5.0, flip(5.0), 2.0);
            line(flip(2.0), 5.0, flip(5.0), 8.0);
        }
        Icon::Bullets => {
            for y in [2.0, 7.0, 12.0] {
                painter.circle_filled(at(1.5, y), 1.5, color);
                line(5.0, y, 14.0, y);
            }
        }
        Icon::Numbering => {
            for (i, y) in [2.0, 7.0, 12.0].into_iter().enumerate() {
                letter(&(i + 1).to_string(), at(1.5, y), 7.0);
                line(5.0, y, 14.0, y);
            }
        }
        Icon::Indent | Icon::Outdent => {
            line(0.0, 1.0, 14.0, 1.0);
            line(0.0, 13.0, 14.0, 13.0);
            line(7.0, 5.0, 14.0, 5.0);
            line(7.0, 9.0, 14.0, 9.0);
            let (tip, back) = if icon == Icon::Indent {
                (5.0, 0.5)
            } else {
                (0.5, 5.0)
            };
            painter.add(Shape::convex_polygon(
                vec![at(back, 4.0), at(tip, 7.0), at(back, 10.0)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::AlignLeft | Icon::AlignCenter | Icon::AlignRight | Icon::Justify => {
            for (i, short) in [false, true, false, true].into_iter().enumerate() {
                let width = match short && icon != Icon::Justify {
                    true => 9.0,
                    false => 14.0,
                };
                let left = match icon {
                    Icon::AlignCenter => (14.0 - width) / 2.0,
                    Icon::AlignRight => 14.0 - width,
                    _ => 0.0,
                };
                let y = 1.5 + i as f32 * 3.7;
                line(left, y, left + width, y);
            }
        }
        Icon::Launcher => {
            let small = Rect::from_center_size(rect.center(), vec2(7.0, 7.0));
            painter.line_segment([small.left_top(), pos2(small.right(), small.top())], stroke);
            painter.line_segment(
                [small.left_top(), pos2(small.left(), small.bottom())],
                stroke,
            );
            let end = small.right_bottom();
            painter.line_segment([small.center(), end], stroke);
            painter.line_segment([end, end - vec2(3.0, 0.0)], stroke);
            painter.line_segment([end, end - vec2(0.0, 3.0)], stroke);
        }
    }
}
