// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The frame and the fields of a dialog, as Word has them.

use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::{self, Color32, CornerRadius, Key, Layout, RichText, Stroke, Ui, Vec2};

use crate::i18n::Texts;
use crate::widgets::{COLORS, accent, rgb};

/// What the buttons of a dialog said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Ok,
    Cancel,
    /// The button on the left, where a dialog has one.
    Extra,
}

/// What surrounds the contents of a dialog.
pub struct Shape {
    pub title: String,
    pub width: f32,
    /// Instead of "OK".
    pub ok: Option<String>,
    pub ok_enabled: bool,
    /// A further button on the left.
    pub extra: Option<String>,
    /// A button between OK and Cancel, such as "Don't Save".
    pub second: Option<String>,
    /// Instead of "Cancel".
    pub cancel: Option<String>,
    /// Give OK the keyboard, for a question without fields.
    pub focus_ok: bool,
    /// Whether Enter outside another button accepts the dialog. Multiline
    /// editors disable this so Enter remains a newline.
    pub enter_ok: bool,
}

impl Shape {
    pub fn new(title: String, width: f32) -> Self {
        Self {
            title,
            width,
            ok: None,
            ok_enabled: true,
            extra: None,
            second: None,
            cancel: None,
            focus_ok: false,
            enter_ok: true,
        }
    }
}

/// A dialog in the middle of the window, with OK and Cancel as Word has them.
pub fn modal(
    ctx: &egui::Context,
    texts: &Texts,
    shape: Shape,
    fresh: bool,
    body: impl FnOnce(&mut Ui),
) -> Option<Answer> {
    // A list that is open takes Enter and Escape for itself.
    let listing = egui::Popup::is_any_open(ctx);
    let mut answer = None;
    // Enter is OK wherever the keyboard is, except on another button. Taken
    // before the contents see it, so that it does not also tick a box.
    let buttons = egui::Id::unique("dialog-buttons");
    let others: Vec<egui::Id> = ctx.data(|d| d.get_temp(buttons)).unwrap_or_default();
    let on_other = !fresh
        && ctx
            .memory(|m| m.focused())
            .is_some_and(|f| others.contains(&f));
    if shape.enter_ok && !listing && !on_other {
        let pressed = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
        // Not the Enter that has just opened the dialog.
        if pressed && !fresh && shape.ok_enabled {
            answer = Some(Answer::Ok);
        }
    }
    let mut others = Vec::new();
    let modal = egui::Modal::new(egui::Id::unique("dialog")).show(ctx, |ui| {
        ui.set_width(shape.width);
        ui.horizontal(|ui| {
            ui.heading(&shape.title);
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                let close = ui.small_button("×");
                named(&close, texts.get("close-notice"));
                others.push(close.id);
                if close.clicked() {
                    answer = Some(Answer::Cancel);
                }
            });
        });
        ui.add_space(4.0);
        // Scrolls in a low window or at a large scale.
        let room = (ui.ctx().content_rect().height() - 140.0).max(80.0);
        egui::ScrollArea::vertical().max_height(room).show(ui, body);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if let Some(extra) = &shape.extra {
                let extra = ui.button(extra);
                others.push(extra.id);
                if extra.clicked() {
                    answer = Some(Answer::Extra);
                }
            }
            // Right-aligned, yet first in the order of the Tab key.
            // Their width is known from the second frame on. Guessing it too
            // small would widen the dialog for a frame and make it jump.
            let id = ui.scope_id().with("buttons");
            let width: Option<f32> = ui.data(|d| d.get_temp(id)).filter(|_| !fresh);
            let space = width.map_or(0.0, |width| ui.available_width() - width);
            ui.add_space(space.max(0.0));
            let ok = shape.ok.clone().unwrap_or_else(|| texts.get("ok"));
            let ok = ui.add_enabled(shape.ok_enabled, default_button(ui, ok));
            if fresh && shape.focus_ok {
                ok.request_focus();
            }
            if let Some(second) = &shape.second {
                let second = ui.button(second);
                others.push(second.id);
                if second.clicked() {
                    answer = Some(Answer::Extra);
                }
            }
            let cancel = shape.cancel.clone();
            let cancel = ui.button(cancel.unwrap_or_else(|| texts.get("cancel")));
            others.push(cancel.id);
            if ok.clicked() {
                answer = Some(Answer::Ok);
            }
            if cancel.clicked() {
                answer = Some(Answer::Cancel);
            }
            let used = cancel.rect.right() - ok.rect.left();
            ui.data_mut(|d| d.insert_temp(id, used));
        });
    });
    ctx.data_mut(|d| d.insert_temp(buttons, others));
    if modal.should_close() {
        answer = answer.or(Some(Answer::Cancel));
    }
    answer
}

/// The button that Enter presses, marked as Word marks it.
pub fn default_button(ui: &Ui, text: String) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).strong())
        .stroke(Stroke::new(1.5, accent(ui)))
        .corner_radius(CornerRadius::same(3))
        .min_size(Vec2::new(72.0, 0.0))
}

/// A name for screen readers where only a symbol is shown.
pub fn named(response: &egui::Response, name: String) {
    response
        .ctx
        .accesskit_node_builder(response.id, |node| node.set_label(name));
}

/// Tabs as at the top of Word's dialogs.
pub fn tabs(ui: &mut Ui, texts: &Texts, names: &[&str], chosen: &mut usize) {
    ui.horizontal(|ui| {
        for (i, name) in names.iter().enumerate() {
            ui.selectable_value(chosen, i, texts.get(name));
        }
    });
    ui.separator();
}

/// The heading of a section, with a line as in Word.
pub fn section(ui: &mut Ui, texts: &Texts, name: &str) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.strong(texts.get(name));
        ui.add(egui::Separator::default().horizontal());
    });
}

/// A text field; `fresh` gives it the keyboard with its text selected, so that
/// typing replaces it.
pub fn field(ui: &mut Ui, text: &mut String, width: f32, fresh: bool) -> egui::Response {
    let mut output = egui::TextEdit::singleline(text)
        .desired_width(width)
        .show(ui);
    if fresh {
        output.response.request_focus();
        let all = CCursorRange::two(CCursor::new(0), CCursor::new(text.chars().count()));
        output.state.cursor.set_char_range(Some(all));
        output.state.store(ui.ctx(), output.response.id);
    }
    output.response.response
}

/// A list to choose from, a column of lines.
pub fn list(ui: &mut Ui, name: egui::Id, height: f32, width: f32, items: impl FnOnce(&mut Ui)) {
    egui::Frame::group(ui.style())
        .inner_margin(2.0)
        .show(ui, |ui| {
            ui.set_width(width);
            egui::ScrollArea::vertical()
                .id_salt(name)
                .max_height(height)
                .min_scrolled_height(height)
                .auto_shrink(false)
                .show(ui, items);
        });
}

/// A drop-down list with a label before it, both in the current row.
pub fn choice<T: PartialEq + Copy>(
    ui: &mut Ui,
    texts: &Texts,
    name: &str,
    value: &mut T,
    options: &[(T, &str)],
) -> egui::Response {
    let label = ui.label(texts.get(name));
    let shown = options.iter().find(|(option, _)| option == value);
    let shown = shown.map(|(_, key)| texts.get(key)).unwrap_or_default();
    let combo = egui::ComboBox::from_id_salt(name)
        .selected_text(shown)
        .width(120.0)
        .show_ui(ui, |ui| {
            for &(option, key) in options {
                ui.selectable_value(value, option, texts.get(key));
            }
        });
    combo.response.labelled_by(label.id)
}

/// A colour, or -1 for the automatic one.
pub fn color(ui: &mut Ui, texts: &Texts, name: &str, value: &mut i32) {
    let label = ui.label(texts.get(name));
    let shown = if *value < 0 {
        RichText::new(texts.get("color-automatic"))
    } else {
        // Spaces on the colour; the font may lack a block character.
        RichText::new("        ").background_color(rgb(*value))
    };
    let combo = egui::ComboBox::from_id_salt(name)
        .selected_text(shown)
        .width(120.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(value, -1, texts.get("color-automatic"));
            egui::Grid::new(name).spacing([2.0, 2.0]).show(ui, |ui| {
                for (i, color) in COLORS.into_iter().enumerate() {
                    let swatch = egui::Button::new("")
                        .fill(rgb(color))
                        .stroke(Stroke::new(1.0, Color32::from_gray(128)))
                        .min_size(Vec2::splat(18.0))
                        .selected(*value == color);
                    let swatch = ui.add(swatch);
                    named(&swatch, format!("#{color:06x}"));
                    if swatch.clicked() {
                        *value = color;
                        ui.close();
                    }
                    if i % 8 == 7 {
                        ui.end_row();
                    }
                }
            });
        });
    combo.response.labelled_by(label.id);
}
