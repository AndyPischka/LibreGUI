// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The horizontal ruler: page margins and the paragraph's indents, draggable.

use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2,
};
use serde_json::Value;

use crate::commands::Cmd;
use crate::dialogs::Info;
use crate::i18n::Texts;

const HEIGHT: f32 = 22.0;
/// Twips per 1/100 mm, the unit of LibreOffice's measures.
const TWIPS: f32 = 1440.0 / 2540.0;

/// What can be dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    LeftMargin,
    RightMargin,
    FirstLine,
    LeftIndent,
    RightIndent,
}

#[derive(Default)]
pub struct Ruler {
    /// The formatting at the cursor, once known.
    info: Option<Info>,
    dragged: Option<(Marker, f32)>,
}

impl Ruler {
    pub fn update(&mut self, info: Info) {
        self.info = Some(info);
    }

    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// Where a marker is, in 1/100 mm from the left edge of the page.
    fn position(info: &Info, marker: Marker) -> i32 {
        let left = info.left_margin;
        let right = info.width - info.right_margin;
        match marker {
            Marker::LeftMargin => left,
            Marker::RightMargin => right,
            Marker::LeftIndent => left + info.para_left_margin,
            Marker::FirstLine => left + info.para_left_margin + info.para_first_line_indent,
            Marker::RightIndent => right - info.para_right_margin,
        }
    }

    /// The command that moves `marker` to `to`, snapped to the ruler's steps.
    fn command(info: &Info, marker: Marker, to: i32, metric: bool) -> Option<Cmd> {
        let step = if metric { 250.0 } else { 317.5 };
        let snap = |value: i32| ((value as f32 / step).round() * step).round() as i32;
        let from_left = snap(to - info.left_margin);
        let from_right = snap(info.width - info.right_margin - to);
        let (command, name, value) = match marker {
            Marker::LeftMargin => ("libregui:page", "LeftMargin", snap(to).max(0)),
            Marker::RightMargin => ("libregui:page", "RightMargin", snap(info.width - to).max(0)),
            Marker::LeftIndent => ("libregui:paragraph", "ParaLeftMargin", from_left.max(0)),
            Marker::FirstLine => (
                "libregui:paragraph",
                "ParaFirstLineIndent",
                from_left - info.para_left_margin,
            ),
            Marker::RightIndent => ("libregui:paragraph", "ParaRightMargin", from_right.max(0)),
        };
        let unchanged = Self::position(info, marker);
        (snap(to - info.left_margin) != snap(unchanged - info.left_margin))
            .then(|| Cmd::with(command, &[(name, "long", Value::from(value))]))
    }

    /// `page` is the left edge of the page on screen, `scale` points per twip.
    pub fn show(&mut self, ui: &mut Ui, texts: &Texts, page: f32, scale: f32, out: &mut Vec<Cmd>) {
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
        let Some(info) = self.info.clone() else {
            return;
        };
        let x = |measure: i32| page + measure as f32 * TWIPS * scale;
        let painter = ui.painter_at(area);
        let (top, bottom) = (area.top() + 3.0, area.bottom() - 3.0);
        let strip = |from: f32, to: f32| Rect::from_min_max(pos2(from, top), pos2(to, bottom));
        painter.rect_filled(strip(x(0), x(info.width)), 0.0, Color32::from_gray(190));
        let text_area = strip(x(info.left_margin), x(info.width - info.right_margin));
        painter.rect_filled(text_area, 0.0, Color32::WHITE);

        // Ticks counted from the left margin, as Word numbers them.
        let (unit, parts) = if texts.metric() {
            (1000.0, 4)
        } else {
            (2540.0, 8)
        };
        let first = (-info.left_margin as f32 / unit * parts as f32).ceil() as i32;
        let last = ((info.width - info.left_margin) as f32 / unit * parts as f32).floor() as i32;
        let ink = Color32::from_gray(70);
        let middle = area.center().y;
        for tick in first..=last {
            let measure = info.left_margin + (tick as f32 * unit / parts as f32) as i32;
            let at = x(measure);
            if tick % parts == 0 && tick != 0 {
                let number = (tick / parts).abs().to_string();
                let font = FontId::proportional(10.0);
                painter.text(pos2(at, middle), Align2::CENTER_CENTER, number, font, ink);
            } else {
                let length = if tick % (parts / 2) == 0 { 4.0 } else { 2.0 };
                let line = [
                    pos2(at, middle - length / 2.0),
                    pos2(at, middle + length / 2.0),
                ];
                painter.line_segment(line, Stroke::new(1.0, ink));
            }
        }

        // The ruler is light in both styles, like the page.
        let fill = Color32::from_gray(235);
        let edge = Stroke::new(1.0, ink);
        for (marker, name) in [
            (Marker::LeftMargin, "ruler-left-margin"),
            (Marker::RightMargin, "ruler-right-margin"),
            (Marker::LeftIndent, "indent-left"),
            (Marker::FirstLine, "indent-first"),
            (Marker::RightIndent, "indent-right"),
        ] {
            let held = self.dragged.filter(|(m, _)| *m == marker);
            let at = held.map_or(x(Self::position(&info, marker)), |(_, at)| at);
            let grip = match marker {
                Marker::LeftMargin | Marker::RightMargin => strip(at - 3.0, at + 3.0),
                Marker::FirstLine => {
                    Rect::from_min_max(pos2(at - 5.0, area.top()), pos2(at + 5.0, middle))
                }
                _ => Rect::from_min_max(pos2(at - 5.0, middle), pos2(at + 5.0, area.bottom())),
            };
            let response = ui.interact(grip, egui::Id::unique(("ruler", name)), Sense::drag());
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Slider, true, texts.get(name))
            });
            let response = response.on_hover_text(texts.get(name));
            match marker {
                Marker::LeftMargin | Marker::RightMargin => {
                    if response.hovered() || response.dragged() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    }
                }
                Marker::FirstLine => {
                    let points = triangle(pos2(at, middle - 1.0), -8.0);
                    painter.add(Shape::convex_polygon(points, fill, edge));
                }
                _ => {
                    let points = triangle(pos2(at, middle + 1.0), 8.0);
                    painter.add(Shape::convex_polygon(points, fill, edge));
                }
            }
            if response.dragged()
                && let Some(pointer) = response.interact_pointer_pos()
            {
                self.dragged = Some((marker, pointer.x));
            }
            if response.drag_stopped()
                && let Some((_, at)) = self.dragged.take()
            {
                let to = ((at - page) / scale / TWIPS).round() as i32;
                out.extend(Self::command(&info, marker, to, texts.metric()));
            }
        }
    }
}

/// With its point at `tip`, `height` downwards if positive.
fn triangle(tip: Pos2, height: f32) -> Vec<Pos2> {
    vec![tip, tip + vec2(5.0, height), tip + vec2(-5.0, height)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_snaps_and_gives_the_measure() {
        let info = Info {
            width: 21_000,
            left_margin: 2_500,
            right_margin: 2_500,
            para_left_margin: 500,
            ..Info::default()
        };
        let arguments = |marker, to| match Ruler::command(&info, marker, to, true) {
            Some(Cmd::With { arguments, .. }) => arguments,
            _ => String::new(),
        };
        assert!(arguments(Marker::LeftIndent, 3_730).contains(r#""value":1250"#));
        // The first line counts from the left indent.
        assert!(arguments(Marker::FirstLine, 3_500).contains(r#""value":500"#));
        assert!(arguments(Marker::RightIndent, 17_500).contains(r#""value":1000"#));
        assert!(arguments(Marker::RightMargin, 19_000).contains(r#""value":2000"#));
        // A tiny move changes nothing.
        assert!(arguments(Marker::LeftIndent, 3_010).is_empty());
    }
}
