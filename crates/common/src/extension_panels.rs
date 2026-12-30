// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The sidebar panels of installed extensions. The helper reads their controls
//! inside LibreOffice; here they are drawn with our own widgets, and what is
//! done with them goes back.

use std::collections::HashMap;

use eframe::egui::{self, Ui, WidgetInfo, vec2};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::i18n::Texts;

/// Seconds between looks at an open panel, which changes with the selection.
const REFRESH: f64 = 0.7;
/// Seconds after an action until LibreOffice has carried it out.
const SETTLE: f64 = 0.15;
/// Ids of extension decks in the sidebar begin so.
const PREFIX: &str = "extension:";

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Deck {
    pub id: String,
    pub title: String,
    /// A PNG file, or empty.
    pub icon: String,
    pub panels: Vec<PanelName>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct PanelName {
    pub url: String,
    pub title: String,
}

/// One control of a panel, placed in pixels of the panel.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Control {
    pub id: u32,
    pub kind: String,
    pub x: i32,
    pub y: i32,
    #[serde(rename = "W")]
    pub width: i32,
    #[serde(rename = "H")]
    pub height: i32,
    pub enabled: bool,
    pub tip: String,
    pub text: String,
    pub multiline: bool,
    pub read_only: bool,
    pub on: bool,
    pub items: Vec<String>,
    pub selected: Vec<usize>,
    pub fraction: f32,
    pub image: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Answer {
    decks: Option<Vec<Deck>>,
    panel: String,
    width: i32,
    controls: Vec<Control>,
    error: Option<String>,
    /// The title of a dialog that had to be closed.
    closed: Option<String>,
}

#[derive(Default)]
struct Panel {
    width: i32,
    controls: Vec<Control>,
    error: Option<String>,
}

#[derive(Default)]
pub struct ExtensionPanels {
    pub decks: Vec<Deck>,
    decks_asked: bool,
    panels: HashMap<String, Panel>,
    /// The panels whose answers are still to come.
    waiting: Vec<String>,
    due: f64,
    /// What is being typed, by panel and control.
    typed: HashMap<(String, u32), String>,
    pictures: HashMap<String, Option<egui::TextureHandle>>,
    /// The title of the dialog closed last, until the next action.
    closed: Option<String>,
}

impl ExtensionPanels {
    /// The request for the decks, once per document.
    pub fn ask_decks(&mut self) -> Option<String> {
        if std::mem::replace(&mut self.decks_asked, true) {
            return None;
        }
        Some(json!({"Op": "decks"}).to_string())
    }

    pub fn id(deck: &Deck) -> String {
        format!("{PREFIX}{}", deck.id)
    }

    /// The names of the panels of the deck with this sidebar id.
    fn panels_of(&self, id: &str) -> Vec<PanelName> {
        let id = id.strip_prefix(PREFIX);
        let deck = self.decks.iter().find(|deck| Some(deck.id.as_str()) == id);
        deck.map_or_else(Vec::new, |deck| deck.panels.clone())
    }

    /// The requests that are due while the deck with this id is shown.
    pub fn refresh(&mut self, ctx: &egui::Context, id: &str) -> Vec<String> {
        let panels = self.panels_of(id);
        if panels.is_empty() {
            return Vec::new();
        }
        let now = ctx.input(|input| input.time);
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(SETTLE));
        if now < self.due || !self.waiting.is_empty() {
            return Vec::new();
        }
        self.due = now + REFRESH;
        panels
            .into_iter()
            .map(|panel| {
                self.waiting.push(panel.url.clone());
                json!({"Op": "show", "Panel": panel.url}).to_string()
            })
            .collect()
    }

    /// Takes the helper's answer.
    pub fn receive(&mut self, ctx: &egui::Context, json: &str) {
        // Without an answer the oldest question counts as answered.
        let answer: Answer = serde_json::from_str(json).unwrap_or_default();
        if let Some(decks) = answer.decks {
            for deck in &decks {
                load(&mut self.pictures, ctx, &deck.icon);
            }
            self.decks = decks;
            return;
        }
        let at = self.waiting.iter().position(|url| *url == answer.panel);
        if at.is_some() || !self.waiting.is_empty() {
            self.waiting.remove(at.unwrap_or(0));
        }
        if !answer.panel.is_empty() {
            if answer.closed.is_some() {
                self.closed = answer.closed;
            }
            self.panels.insert(
                answer.panel,
                Panel {
                    width: answer.width,
                    controls: answer.controls,
                    error: answer.error,
                },
            );
        }
    }

    /// The texture of a picture that has been loaded, see [`Self::load`].
    pub fn picture(&self, path: &str) -> Option<egui::TextureHandle> {
        self.pictures.get(path).cloned().flatten()
    }

    /// Draws the deck with this sidebar id; returns what to tell the helper.
    pub fn show(&mut self, ui: &mut Ui, texts: &Texts, id: &str) -> Vec<String> {
        let mut actions = Vec::new();
        let names = self.panels_of(id);
        if let Some(title) = &self.closed {
            let title = drawable(ui.ctx(), title);
            let notice = texts.with("sidebar-dialog-closed", "title", &title);
            ui.colored_label(ui.visuals().warn_fg_color, notice);
        }
        for name in &names {
            let Some(panel) = self.panels.get(&name.url) else {
                ui.spinner();
                continue;
            };
            if names.len() > 1 {
                ui.strong(&name.title);
            }
            if panel.error.is_some() || panel.controls.is_empty() {
                ui.label(texts.get("sidebar-unsupported"));
                if let Some(error) = &panel.error {
                    ui.weak(error);
                }
                continue;
            }
            let mut view = View {
                url: &name.url,
                scale: (ui.available_width() - 8.0).max(100.0) / panel.width.max(1) as f32,
                typed: &mut self.typed,
                pictures: &mut self.pictures,
                actions: &mut actions,
            };
            ui.push_id(&name.url, |ui| {
                for row in rows(&panel.controls) {
                    ui.horizontal_wrapped(|ui| {
                        let alone = row.len() == 1;
                        for control in row {
                            view.control(ui, control, alone);
                        }
                    });
                }
            });
        }
        if !actions.is_empty() {
            self.closed = None;
            // Look again as soon as LibreOffice has done it.
            self.due = ui.input(|input| input.time) + SETTLE;
            self.waiting.clear();
        }
        actions
    }
}

/// Extensions write with any character, our fonts have not all of them.
fn drawable(ctx: &egui::Context, text: &str) -> String {
    let font = egui::FontId::default();
    ctx.fonts_mut(|fonts| {
        text.chars()
            .map(|c| match c {
                c if c.is_whitespace() || fonts.has_glyph(&font, c) => c,
                '▾' | '▼' => 'v',
                '▸' | '▶' | '►' => '>',
                _ => '·',
            })
            .collect()
    })
}

/// The PNG file at `path` as a texture, loaded once.
fn load(
    pictures: &mut HashMap<String, Option<egui::TextureHandle>>,
    ctx: &egui::Context,
    path: &str,
) -> Option<egui::TextureHandle> {
    if path.is_empty() {
        return None;
    }
    pictures
        .entry(path.to_owned())
        .or_insert_with(|| {
            let bytes = std::fs::read(path).ok()?;
            let (width, height, pixels) = engine_host::decode_png(&bytes).ok()?;
            let size = [width as usize, height as usize];
            let image = egui::ColorImage::from_rgba_unmultiplied(size, &pixels);
            Some(ctx.load_texture(path, image, egui::TextureOptions::LINEAR))
        })
        .clone()
}

/// The controls in lines, as they stand above each other in the panel.
fn rows(controls: &[Control]) -> Vec<Vec<&Control>> {
    let mut sorted: Vec<&Control> = controls.iter().collect();
    sorted.sort_by_key(|c| (c.y, c.x));
    let mut rows: Vec<Vec<&Control>> = Vec::new();
    let mut end = i32::MIN;
    for control in sorted {
        // Labels sit a little lower than the fields beside them.
        let middle = control.y + control.height / 2;
        match rows.last_mut() {
            Some(row) if middle < end => row.push(control),
            _ => {
                end = control.y + control.height;
                rows.push(vec![control]);
            }
        }
    }
    for row in &mut rows {
        row.sort_by_key(|c| c.x);
    }
    rows
}

struct View<'a> {
    url: &'a str,
    /// Our width per pixel of the panel.
    scale: f32,
    typed: &'a mut HashMap<(String, u32), String>,
    pictures: &'a mut HashMap<String, Option<egui::TextureHandle>>,
    actions: &'a mut Vec<String>,
}

impl View<'_> {
    fn act(&mut self, control: &Control, what: &str, value: Value) {
        self.actions.push(
            json!({
                "Op": "act", "Panel": self.url, "Control": control.id,
                "What": what, "Value": value,
            })
            .to_string(),
        );
    }

    fn control(&mut self, ui: &mut Ui, control: &Control, alone: bool) {
        ui.add_enabled_ui(control.enabled, |ui| {
            // A mnemonic mark has no use here.
            let plain = control.text.replace('~', "");
            // Buttons that start with a triangle fold a part of the panel.
            let fold = (control.kind == "button")
                .then(|| {
                    let open = plain.strip_prefix('▾').map(|rest| (true, rest));
                    open.or_else(|| plain.strip_prefix('▸').map(|rest| (false, rest)))
                })
                .flatten();
            if let Some((open, rest)) = fold {
                let title = drawable(ui.ctx(), rest.trim());
                self.header(ui, control, &title, open);
                return;
            }
            let text = drawable(ui.ctx(), &plain);
            let tip = drawable(ui.ctx(), &control.tip);
            let items: Vec<String> = control
                .items
                .iter()
                .map(|item| drawable(ui.ctx(), item))
                .collect();
            let width = control.width as f32 * self.scale;
            let response = match control.kind.as_str() {
                "button" => Some(self.button(ui, control, &text, width)),
                "link" => {
                    let response = ui.link(text);
                    if response.clicked() {
                        self.act(control, "click", Value::Null);
                    }
                    Some(response)
                }
                "check" => {
                    let mut on = control.on;
                    let response = ui.checkbox(&mut on, text);
                    if response.changed() {
                        self.act(control, "check", on.into());
                    }
                    Some(response)
                }
                "radio" => {
                    let response = ui.radio(control.on, text);
                    if response.clicked() && !control.on {
                        self.act(control, "check", true.into());
                    }
                    Some(response)
                }
                "edit" => Some(self.edit(ui, control, width)),
                "combo" => {
                    let response = self.edit(ui, control, (width - 30.0).max(40.0));
                    egui::ComboBox::from_id_salt(control.id)
                        .width(20.0)
                        .show_ui(ui, |ui| {
                            for (item, shown) in control.items.iter().zip(&items) {
                                if ui.selectable_label(control.text == *item, shown).clicked() {
                                    self.typed.remove(&(self.url.to_owned(), control.id));
                                    self.act(control, "text", item.clone().into());
                                }
                            }
                        });
                    Some(response)
                }
                "list" => {
                    self.list(ui, control, &items, width);
                    None
                }
                "label" | "group" => {
                    let label = match control.kind.as_str() {
                        "group" => egui::Label::new(egui::RichText::new(text).strong()),
                        _ => egui::Label::new(text),
                    };
                    // Alone it may use the whole line.
                    let width = if alone { ui.available_width() } else { width };
                    ui.allocate_ui(vec2(width, 0.0), |ui| ui.add(label.wrap()));
                    None
                }
                "line" => {
                    ui.separator();
                    None
                }
                "progress" => Some(ui.add(egui::ProgressBar::new(control.fraction))),
                "image" => load(self.pictures, ui.ctx(), &control.image).map(|texture| {
                    let size = vec2(width, control.height as f32 * self.scale);
                    ui.add(egui::Image::new(&texture).fit_to_exact_size(size))
                }),
                _ => None,
            };
            if let Some(response) = response
                && !tip.is_empty()
            {
                response.on_hover_text(tip);
            }
        });
    }

    fn header(&mut self, ui: &mut Ui, control: &Control, title: &str, open: bool) {
        ui.horizontal(|ui| {
            let size = vec2(ui.spacing().indent, ui.spacing().interact_size.y);
            let (_, arrow) = ui.allocate_exact_size(size, egui::Sense::click());
            egui::collapsing_header::paint_default_icon(ui, f32::from(u8::from(open)), &arrow);
            let name = egui::RichText::new(title).strong();
            let title_response = ui.add(egui::Button::new(name).frame(false));
            if arrow.clicked() || title_response.clicked() {
                self.act(control, "click", Value::Null);
            }
        });
    }

    fn button(&mut self, ui: &mut Ui, control: &Control, text: &str, width: f32) -> egui::Response {
        let picture = load(self.pictures, ui.ctx(), &control.image);
        let response = match picture {
            Some(texture) => {
                let side = (control.height as f32 - 6.0).clamp(16.0, 48.0);
                let image = egui::Image::new(&texture).fit_to_exact_size(vec2(side, side));
                let button = if text.is_empty() {
                    egui::Button::image(image)
                } else {
                    egui::Button::image_and_text(image, text)
                };
                ui.add(button)
            }
            None => {
                // Wide buttons stay wide, the others fit their text.
                let wide = width > ui.available_width() * 0.6;
                let size = vec2(if wide { width } else { 0.0 }, 0.0);
                ui.add(egui::Button::new(text).min_size(size))
            }
        };
        if text.is_empty() {
            let name = control.tip.clone();
            response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &name));
        }
        if response.clicked() {
            self.act(control, "click", Value::Null);
        }
        response
    }

    fn edit(&mut self, ui: &mut Ui, control: &Control, width: f32) -> egui::Response {
        let key = (self.url.to_owned(), control.id);
        let mut text = self.typed.get(&key).unwrap_or(&control.text).clone();
        let field = if control.multiline {
            egui::TextEdit::multiline(&mut text)
        } else {
            egui::TextEdit::singleline(&mut text)
        };
        let field = field
            .interactive(!control.read_only)
            .desired_width(width.max(40.0));
        let response = ui.add(field);
        if response.changed() {
            self.typed.insert(key, text);
        } else if !response.has_focus()
            && let Some(typed) = self.typed.remove(&key)
            && typed != control.text
        {
            self.act(control, "text", typed.into());
        }
        response
    }

    fn list(&mut self, ui: &mut Ui, control: &Control, items: &[String], width: f32) {
        let selected = control.selected.first().copied();
        // Low ones are dropdowns.
        if control.height < 40 {
            let shown = selected
                .and_then(|at| items.get(at))
                .map_or("", String::as_str);
            egui::ComboBox::from_id_salt(control.id)
                .width(width.max(40.0))
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (at, item) in items.iter().enumerate() {
                        let response = ui.selectable_label(selected == Some(at), item);
                        if response.clicked() {
                            self.act(control, "select", at.into());
                        }
                    }
                });
            return;
        }
        egui::Frame::group(ui.style()).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(control.id)
                .max_height(control.height as f32)
                .show(ui, |ui| {
                    ui.set_width(width.max(40.0));
                    for (at, item) in items.iter().enumerate() {
                        let on = control.selected.contains(&at);
                        if ui.selectable_label(on, item).clicked() {
                            self.act(control, "select", at.into());
                        }
                    }
                });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(id: u32, x: i32, y: i32, height: i32) -> Control {
        Control {
            id,
            x,
            y,
            height,
            ..Control::default()
        }
    }

    #[test]
    fn controls_beside_each_other_form_a_row() {
        let controls = [at(1, 100, 10, 24), at(0, 8, 14, 16), at(2, 8, 40, 24)];
        let rows: Vec<Vec<u32>> = rows(&controls)
            .iter()
            .map(|row| row.iter().map(|c| c.id).collect())
            .collect();
        assert_eq!(rows, [vec![0, 1], vec![2]]);
    }
}
