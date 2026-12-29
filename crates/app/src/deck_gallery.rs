// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The Gallery deck of the sidebar: a choice of the gallery's themes and,
//! below it, the pictures of the chosen theme as a grid of thumbnails whose
//! titles are their tooltips. A click inserts the picture into the document.
//! The helper answers one question at a time; the deck asks about once a
//! second.

use std::collections::HashMap;
use std::time::Duration;

use eframe::egui::{self, Sense, Ui, Vec2, WidgetInfo};
use serde::Deserialize;
use serde_json::json;

use crate::i18n::Texts;

/// Seconds between looks at the deck while it is shown.
const REFRESH: f64 = 1.0;
/// The engine stops waiting for an answer after five seconds.
const ANSWER_TIMEOUT: f64 = 6.0;
/// The side of a thumbnail's cell, in points.
const CELL: f32 = 72.0;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Theme {
    name: String,
    title: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Item {
    url: String,
    title: String,
    /// A PNG file below the temp directory, or empty.
    thumbnail: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Answer {
    ask: String,
    themes: Vec<Theme>,
    theme: String,
    from: usize,
    items: Vec<Item>,
    more: bool,
    error: Option<String>,
}

/// The one question whose answer is still to come.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Question {
    Themes,
    Items { theme: String, from: usize },
    Insert { url: String },
}

/// A decoded thumbnail, with its pixel size for the fit into the cell.
struct Picture {
    texture: egui::TextureHandle,
    size: Vec2,
}

#[derive(Default)]
pub struct GalleryDeck {
    /// The themes, once their answer has come.
    themes: Option<Vec<Theme>>,
    /// The theme whose pictures are shown.
    chosen: Option<String>,
    /// The theme the pictures below belong to.
    items_theme: Option<String>,
    items: Vec<Item>,
    /// The theme has pictures beyond these.
    more: bool,
    /// The unanswered question and when it was sent.
    waiting: Option<(Question, f64)>,
    /// When to look again.
    due: f64,
    pictures: HashMap<String, Option<Picture>>,
    error: Option<String>,
}

impl GalleryDeck {
    /// JSON requests that are due while the deck is shown. Do not send a new
    /// question while one is unanswered; look again about once a second.
    pub fn refresh(&mut self, ctx: &egui::Context) -> Vec<String> {
        let now = ctx.input(|input| input.time);
        // Look again about once a second, even when nothing happens.
        ctx.request_repaint_after(Duration::from_secs_f64(REFRESH));
        // An answer that never came must not block the deck forever.
        let timed_out = matches!(&self.waiting, Some((_, sent)) if now - *sent > ANSWER_TIMEOUT);
        if timed_out {
            self.waiting = None;
        }
        if self.waiting.is_some() || now < self.due {
            return Vec::new();
        }
        self.due = now + REFRESH;
        match self.question() {
            Some(question) => self.ask(question, now).into_iter().collect(),
            None => Vec::new(),
        }
    }

    /// The helper's answer to one of our requests.
    pub fn receive(&mut self, ctx: &egui::Context, answer: &serde_json::Value) {
        if answer.get("Op").and_then(serde_json::Value::as_str) != Some("gallery") {
            return;
        }
        // The answer counts as the reply to the oldest question, even when it
        // carries none of ours; what does not fit is dropped below.
        self.waiting = None;
        let answer: Answer = serde_json::from_value(answer.clone()).unwrap_or_default();
        if let Some(error) = answer.error {
            // The next look asks again; an error must not stop the deck.
            self.error = Some(error);
            return;
        }
        self.error = None;
        match answer.ask.as_str() {
            "themes" => {
                if self.chosen.is_none() {
                    self.chosen = answer.themes.first().map(|theme| theme.name.clone());
                    // Ask for its pictures at once, not after a second.
                    self.due = 0.0;
                }
                self.themes = Some(answer.themes);
            }
            "items" => {
                if !self.take_items(&answer.theme, answer.from, answer.items, answer.more) {
                    return;
                }
                // Decode the pictures now, not while painting.
                for item in &self.items {
                    load(&mut self.pictures, ctx, &item.thumbnail);
                }
            }
            // An insert changes the document, not the deck.
            _ => {}
        }
    }

    /// Draws the deck (the frame already has the title and a vertical scroll
    /// area); returns requests to send.
    pub fn show(&mut self, ui: &mut Ui, texts: &Texts) -> Vec<String> {
        let mut requests = Vec::new();
        let now = ui.input(|input| input.time);
        // The combo needs the list while the deck changes its own choice.
        let Some(themes) = self.themes.clone() else {
            // The first answer is still on its way.
            ui.spinner();
            return requests;
        };
        if themes.is_empty() {
            ui.label(texts.get("gallery-empty"));
            return requests;
        }
        let mut picked: Option<String> = None;
        ui.horizontal(|ui| {
            ui.label(texts.get("gallery-theme"));
            let chosen = self.chosen.as_deref().unwrap_or_default();
            let shown = themes
                .iter()
                .find(|theme| theme.name == chosen)
                .map_or("", |theme| theme.title.as_str());
            egui::ComboBox::from_id_salt("gallery-theme")
                .selected_text(drawable(ui.ctx(), shown))
                .show_ui(ui, |ui| {
                    for theme in &themes {
                        let title = drawable(ui.ctx(), &theme.title);
                        if ui.selectable_label(theme.name == chosen, title).clicked() {
                            picked = Some(theme.name.clone());
                        }
                    }
                });
        });
        if let Some(name) = picked
            && self.chosen.as_deref() != Some(name.as_str())
        {
            self.chosen = Some(name.clone());
            let question = Question::Items {
                theme: name,
                from: 0,
            };
            if let Some(request) = self.ask(question, now) {
                requests.push(request);
            }
        }
        let Some(theme) = self.chosen.clone() else {
            ui.label(texts.get("gallery-empty"));
            return requests;
        };
        if let Some(error) = &self.error {
            let message = texts.with("gallery-error", "detail", error);
            ui.colored_label(ui.visuals().error_fg_color, message);
        }
        // The pictures as a grid that follows the width of the deck.
        let mut clicked: Option<usize> = None;
        {
            let items = &self.items;
            let pictures = &self.pictures;
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.horizontal_wrapped(|ui| {
                for (index, item) in items.iter().enumerate() {
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::splat(CELL), Sense::click());
                    // The gallery writes with any character; our fonts have
                    // not all of them.
                    let title = drawable(ui.ctx(), &item.title);
                    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &title));
                    let visuals = ui.style().interact_selectable(&response, false);
                    if response.hovered() {
                        ui.painter().rect_filled(rect, 3.0, visuals.weak_bg_fill);
                    }
                    let inside = rect.shrink(4.0);
                    match pictures.get(&item.thumbnail) {
                        Some(Some(picture)) => {
                            // Painted, not put as a widget: nothing lies over
                            // the click and the tooltip of the cell.
                            let painter = ui.painter();
                            painter.image(
                                picture.texture.id(),
                                fitted(picture.size, inside),
                                uv,
                                egui::Color32::WHITE,
                            );
                        }
                        _ => {
                            let painter = ui.painter();
                            painter.rect_filled(inside, 2.0, ui.visuals().faint_bg_color);
                        }
                    }
                    if response.clicked() {
                        clicked = Some(index);
                    }
                    response.on_hover_text(&title);
                }
            });
        }
        if let Some(index) = clicked {
            let url = self.items[index].url.clone();
            if let Some(request) = self.ask(Question::Insert { url }, now) {
                requests.push(request);
            }
        }
        if self.waiting.is_some() {
            ui.spinner();
        } else if self.items.is_empty() && !self.more && self.error.is_none() {
            ui.label(texts.get("gallery-empty"));
        }
        if self.more && ui.button(texts.get("gallery-more")).clicked() {
            let from = self.items.len();
            let question = Question::Items { theme, from };
            if let Some(request) = self.ask(question, now) {
                requests.push(request);
            }
        }
        requests
    }

    /// The names of the pictures shown.
    pub fn titles(&self) -> impl Iterator<Item = &str> {
        self.items.iter().map(|item| item.title.as_str())
    }

    /// What is to be asked next, without looking at time or answers.
    fn question(&self) -> Option<Question> {
        if self.themes.is_none() {
            return Some(Question::Themes);
        }
        let theme = self.chosen.clone()?;
        if self.items_theme.as_deref() == Some(theme.as_str()) {
            None
        } else {
            Some(Question::Items { theme, from: 0 })
        }
    }

    /// The JSON of a question, unless one is already unanswered.
    fn ask(&mut self, question: Question, now: f64) -> Option<String> {
        if self.waiting.is_some() {
            return None;
        }
        let json = match &question {
            Question::Themes => json!({"Op": "gallery", "Ask": "themes"}),
            Question::Items { theme, from } => {
                if *from == 0 {
                    // The pictures shown belong to the previous theme.
                    self.items.clear();
                    self.more = false;
                }
                json!({"Op": "gallery", "Ask": "items", "Theme": theme, "From": from})
            }
            Question::Insert { url } => {
                json!({"Op": "gallery", "Ask": "insert", "Url": url})
            }
        };
        self.waiting = Some((question, now));
        Some(json.to_string())
    }

    /// Applies the pictures of an answer; false when they belong to another
    /// theme or to another end of the list than what is shown.
    fn take_items(&mut self, theme: &str, from: usize, fresh: Vec<Item>, more: bool) -> bool {
        if self.chosen.as_deref() != Some(theme) {
            // A late answer of a theme long left must not fill the grid.
            return false;
        }
        if from == 0 {
            self.items = fresh;
        } else if from == self.items.len() {
            self.items.extend(fresh);
        } else {
            return false;
        }
        self.items_theme = Some(theme.to_owned());
        self.more = more;
        true
    }
}

/// The gallery writes with any character; our fonts have not all of them.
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

/// The PNG file at `path` as a texture, decoded once.
fn load(pictures: &mut HashMap<String, Option<Picture>>, ctx: &egui::Context, path: &str) {
    if path.is_empty() {
        return;
    }
    pictures.entry(path.to_owned()).or_insert_with(|| {
        let bytes = std::fs::read(path).ok()?;
        let (width, height, pixels) = engine_host::decode_png(&bytes).ok()?;
        let size = [width as usize, height as usize];
        let image = egui::ColorImage::from_rgba_unmultiplied(size, &pixels);
        let texture = ctx.load_texture(path, image, egui::TextureOptions::LINEAR);
        Some(Picture {
            texture,
            size: egui::vec2(width as f32, height as f32),
        })
    });
}

/// The rectangle inside `inside` that keeps the proportions of `size`.
fn fitted(size: Vec2, inside: egui::Rect) -> egui::Rect {
    let factor = (inside.width() / size.x).min(inside.height() / size.y);
    egui::Rect::from_center_size(inside.center(), size * factor)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme(name: &str) -> Theme {
        Theme {
            name: name.to_owned(),
            title: name.to_owned(),
        }
    }

    fn item(url: &str) -> Item {
        Item {
            url: url.to_owned(),
            title: url.to_owned(),
            thumbnail: String::new(),
        }
    }

    fn made(chosen: Option<&str>, items_theme: Option<&str>) -> GalleryDeck {
        GalleryDeck {
            themes: Some(vec![theme("first"), theme("second")]),
            chosen: chosen.map(str::to_owned),
            items_theme: items_theme.map(str::to_owned),
            ..GalleryDeck::default()
        }
    }

    #[test]
    fn the_themes_are_asked_before_any_pictures() {
        assert_eq!(GalleryDeck::default().question(), Some(Question::Themes));
        assert_eq!(made(None, None).question(), None);
    }

    #[test]
    fn pictures_are_asked_only_for_a_theme_not_yet_loaded() {
        let first = Question::Items {
            theme: "first".to_owned(),
            from: 0,
        };
        assert_eq!(made(Some("first"), None).question(), Some(first));
        assert_eq!(made(Some("first"), Some("first")).question(), None);
        let second = Question::Items {
            theme: "second".to_owned(),
            from: 0,
        };
        assert_eq!(made(Some("second"), Some("first")).question(), Some(second));
    }

    #[test]
    fn only_one_question_is_out_at_a_time() {
        let mut deck = made(Some("first"), None);
        let question = Question::Items {
            theme: "first".to_owned(),
            from: 0,
        };
        assert!(deck.ask(question.clone(), 1.0).is_some());
        assert_eq!(deck.ask(question, 2.0), None);
    }

    #[test]
    fn a_new_theme_empties_the_grid_until_its_answer() {
        let mut deck = made(Some("first"), Some("first"));
        deck.items = vec![item("a")];
        deck.more = true;
        let question = Question::Items {
            theme: "second".to_owned(),
            from: 0,
        };
        assert!(deck.ask(question, 1.0).is_some());
        assert!(deck.items.is_empty());
        assert!(!deck.more);
    }

    #[test]
    fn an_answer_of_another_theme_is_dropped() {
        let mut deck = made(Some("first"), None);
        assert!(!deck.take_items("second", 0, vec![item("b")], false));
        assert!(deck.items.is_empty());
        assert_eq!(deck.items_theme, None);
    }

    #[test]
    fn a_first_answer_replaces_and_a_further_one_appends() {
        let mut deck = made(Some("first"), None);
        assert!(deck.take_items("first", 0, vec![item("a")], true));
        assert!(deck.take_items("first", 1, vec![item("b")], false));
        let urls: Vec<&str> = deck.items.iter().map(|item| item.url.as_str()).collect();
        assert_eq!(urls, ["a", "b"]);
        assert!(!deck.more);
        // An answer that fits neither end of the list changes nothing.
        assert!(!deck.take_items("first", 5, vec![item("c")], false));
        assert_eq!(deck.items.len(), 2);
    }

    #[test]
    fn a_picture_keeps_its_proportions_in_the_cell() {
        let inside = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(64.0, 64.0));
        let wide = fitted(egui::vec2(128.0, 64.0), inside);
        assert_eq!(wide.width(), 64.0);
        assert_eq!(wide.height(), 32.0);
        assert_eq!(wide.center(), inside.center());
        let tall = fitted(egui::vec2(64.0, 128.0), inside);
        assert_eq!(tall.width(), 32.0);
        assert_eq!(tall.height(), 64.0);
        assert_eq!(tall.center(), inside.center());
    }
}
