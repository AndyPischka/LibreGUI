// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Buttons, colours and other widgets every program draws the same way.

use std::path::Path;

use eframe::egui::{
    self, Color32, FontId, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, vec2,
};

use crate::i18n::Texts;
use crate::icons;

use Look::{Big, Icon, Small};

/// Three rows of small buttons, as in Word.
/// Three rows of small buttons; every group is this high, as in PowerPoint.
pub const GROUP_HEIGHT: f32 = 66.0;

pub const ROW_HEIGHT: f32 = 22.0;

pub const ACCENT: Color32 = Color32::from_rgb(0, 95, 184);

pub const ACCENT_ON_DARK: Color32 = Color32::from_rgb(105, 180, 255);

/// Name, colour as LibreOffice counts it.
pub const COLORS: [i32; 16] = [
    0x000000, 0x595959, 0xa6a6a6, 0xffffff, 0xc00000, 0xff0000, 0xffc000, 0xffff00, 0x92d050,
    0x00b050, 0x00b0f0, 0x0070c0, 0x002060, 0x7030a0, 0x2f5496, 0x833c0b,
];

/// How a button looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Look {
    /// A large icon over the name.
    Big,
    /// A small icon before the name.
    Small,
    /// The icon alone.
    Icon,
}

/// The accent colour as text, readable on the panel.
pub fn accent(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        ACCENT_ON_DARK
    } else {
        ACCENT
    }
}

pub fn rgb(color: i32) -> Color32 {
    let [_, r, g, b] = color.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

/// Names a control without a visible label for screen readers and as tooltip.
pub fn name_widget(ui: &Ui, response: &Response, name: &str) {
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(name));
    response.clone().on_hover_text(name);
    focus_ring(ui, response);
}

/// The name in at most two lines, broken near the middle, as under Word's
/// large buttons.
pub fn two_lines(name: &str) -> String {
    let name = name.trim_end_matches(" …");
    let middle = name.chars().count() / 2;
    let broken = name
        .char_indices()
        .enumerate()
        .filter(|(_, (_, c))| *c == ' ')
        .min_by_key(|(place, _)| place.abs_diff(middle));
    match broken {
        Some((_, (at, _))) if name.chars().count() > 10 => {
            format!("{}\n{}", &name[..at], &name[at + 1..])
        }
        _ => name.to_owned(),
    }
}

pub fn label(ui: &Ui, look: Look, name: &str, color: Color32) -> std::sync::Arc<egui::Galley> {
    let (text, size) = match look {
        Big => (two_lines(name), 11.0),
        _ => (name.to_owned(), 12.5),
    };
    let mut job =
        egui::text::LayoutJob::simple(text, FontId::proportional(size), color, f32::INFINITY);
    job.halign = match look {
        Big => egui::Align::Center,
        _ => egui::Align::LEFT,
    };
    ui.painter().layout_job(job)
}

pub fn size_of(ui: &Ui, look: Look, name: &str, arrow: bool) -> Vec2 {
    let arrow = if arrow { 10.0 } else { 0.0 };
    match look {
        Big => {
            let text = label(ui, look, name, Color32::BLACK);
            vec2((text.size().x + 8.0 + arrow).max(46.0), GROUP_HEIGHT)
        }
        Small => {
            let text = label(ui, look, name, Color32::BLACK);
            vec2(text.size().x + 28.0 + arrow, ROW_HEIGHT)
        }
        Icon => vec2(24.0 + arrow, ROW_HEIGHT),
    }
}

/// Icon, name and arrow onto a button already allocated.
#[allow(clippy::too_many_arguments)]
pub fn draw_button(
    ui: &Ui,
    texts: &Texts,
    response: &Response,
    look: Look,
    id: &str,
    name: &str,
    on: bool,
    arrow: bool,
) {
    let rect = response.rect;
    let visuals = ui.style().interact_selectable(response, on);
    if on || response.hovered() {
        ui.painter().rect_filled(rect, 3.0, visuals.weak_bg_fill);
    }
    let color = if ui.is_enabled() {
        visuals.text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    let painter = ui.painter();
    let tip = match look {
        Big => {
            let top = rect.center_top();
            icons::paint(painter, top + vec2(0.0, 18.0), id, texts, 28.0, color);
            let text = label(ui, look, name, color);
            let room = if arrow { 5.0 } else { 0.0 };
            let at = top + vec2(-room, 34.0);
            let last = text.rows.last().map_or(0.0, |row| row.rect().right());
            painter.galley(at, text.clone(), color);
            at + vec2(last + 6.0, text.size().y - 7.0)
        }
        Small => {
            let left = rect.left_center();
            icons::paint(painter, left + vec2(12.0, 0.0), id, texts, 17.0, color);
            let text = label(ui, look, name, color);
            painter.galley(left + vec2(24.0, -text.size().y / 2.0), text, color);
            rect.right_center() - vec2(7.0, 0.0)
        }
        Icon => {
            let centre = rect.left_center() + vec2(12.0, 0.0);
            icons::paint(painter, centre, id, texts, 18.0, color);
            rect.right_center() - vec2(6.0, 0.0)
        }
    };
    if arrow {
        icons::triangle(painter, tip, 3.0, false, color);
    }
    focus_ring(ui, response);
}

/// A button of the ribbon; `id` picks its icon.
pub fn button(ui: &mut Ui, texts: &Texts, look: Look, id: &str, name: &str, on: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(size_of(ui, look, name, false), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, enabled, on, name));
    debug_assert_eq!(rect, response.rect);
    draw_button(ui, texts, &response, look, id, name, on, false);
    response
}

/// A button of the ribbon that opens a menu.
pub fn menu(
    ui: &mut Ui,
    texts: &Texts,
    look: Look,
    id: &str,
    name: &str,
    content: impl FnOnce(&mut Ui),
) -> Response {
    let size = size_of(ui, look, name, true);
    let empty = egui::Button::new("").frame(false).min_size(size);
    let response = egui::containers::menu::MenuButton::from_button(empty)
        .ui(ui, content)
        .0;
    draw_button(ui, texts, &response, look, id, name, false, true);
    name_widget(ui, &response, name);
    response
}

pub fn icon_button(
    ui: &mut Ui,
    texts: &Texts,
    id: &str,
    name: &str,
    on: bool,
    size: Vec2,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, enabled, on, name));
    let visuals = ui.style().interact_selectable(&response, on);
    if on || response.hovered() {
        ui.painter().rect_filled(rect, 3.0, visuals.weak_bg_fill);
    }
    let color = if enabled {
        visuals.text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    icons::paint(ui.painter(), rect.center(), id, texts, 18.0, color);
    response
}

/// egui marks the focused widget like a hovered one, which is hard to see.
pub fn focus_ring(ui: &Ui, response: &Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(1.0),
            2.0,
            Stroke::new(2.0, ACCENT),
            StrokeKind::Outside,
        );
    }
}

/// Shows a file in the program the system has for it.
pub fn open_with_system(path: &Path) {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(e) = std::process::Command::new(program).arg(path).spawn() {
        eprintln!("{}: {e}", path.display());
    }
}
