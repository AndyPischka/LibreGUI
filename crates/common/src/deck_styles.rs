// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The styles deck of the sidebar: the styles of the document, as the helper
//! reads them in LibreOffice. Clicking a style applies it to the selection;
//! the one in use at the cursor is marked. New and update by example are
//! offered where LibreOffice can do them.

use eframe::egui::{self, Ui};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::i18n::Texts;

/// Seconds between one look at the document and the next.
const REFRESH: f64 = 1.0;
/// Seconds after an action until LibreOffice has carried it out.
const SETTLE: f64 = 0.15;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct StyleEntry {
    /// The internal name, which the requests use.
    name: String,
    /// LibreOffice's localized name, which is shown.
    display: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct ListAnswer {
    families: Vec<String>,
    family: String,
    current: String,
    styles: Vec<StyleEntry>,
}

/// The Fluent key of a family's name, or None for one we do not know.
fn family_key(family: &str) -> Option<&'static str> {
    match family {
        "ParagraphStyles" => Some("styles-family-paragraph"),
        "CharacterStyles" => Some("styles-family-character"),
        "FrameStyles" => Some("styles-family-frame"),
        "PageStyles" => Some("styles-family-page"),
        "NumberingStyles" => Some("styles-family-list"),
        "CellStyles" => Some("styles-family-cell"),
        "graphics" => Some("styles-family-graphics"),
        _ => None,
    }
}

/// Whether the deck offers "new from selection" and "update from selection".
fn by_example(family: &str) -> bool {
    matches!(family, "ParagraphStyles" | "CharacterStyles" | "CellStyles")
}

/// The Fluent key of an error code of the helper.
fn error_key(code: &str) -> &'static str {
    match code {
        "exists" => "styles-error-exists",
        "no-current" => "styles-error-no-current",
        "missing" => "styles-error-missing",
        _ => "styles-error-failed",
    }
}

#[derive(Default)]
pub struct StylesDeck {
    /// The families of the document, as the helper named them.
    families: Vec<String>,
    /// The family whose styles are listed; None until the first answer.
    family: Option<String>,
    /// Only the styles in use, not all.
    used_only: bool,
    styles: Vec<StyleEntry>,
    /// The internal name of the style in use at the cursor.
    current: String,
    /// Requests sent whose answers are still to come.
    pending: u32,
    /// The next time a look at the document is due.
    due: f64,
    /// What is typed as the name of a new style.
    new_name: String,
    /// Why the last action failed, as a Fluent key.
    error: Option<String>,
}

impl StylesDeck {
    /// The request that lists the styles of the chosen family.
    fn list_request(&self) -> String {
        let mut request = json!({
            "Op": "styles", "What": "list", "Used": self.used_only,
        });
        if let Some(family) = self.family.clone() {
            request["Family"] = family.into();
        }
        request.to_string()
    }

    /// Sends an action and looks again once LibreOffice has carried it out.
    fn act(&mut self, actions: &mut Vec<String>, request: Value, now: f64) {
        actions.push(request.to_string());
        self.pending += 1;
        self.due = now + SETTLE;
    }

    /// JSON requests that are due while the deck is shown. Do not send a new
    /// question while one is unanswered; look again about once a second.
    pub fn refresh(&mut self, ctx: &egui::Context) -> Vec<String> {
        let now = ctx.input(|input| input.time);
        if now < self.due || self.pending > 0 {
            // The answer itself wakes the GUI; ask again when `due` comes,
            // at the latest in REFRESH seconds.
            let wait = if self.pending > 0 {
                REFRESH
            } else {
                (self.due - now).max(0.05)
            };
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
            return Vec::new();
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(REFRESH));
        self.due = now + REFRESH;
        self.pending += 1;
        vec![self.list_request()]
    }

    /// The helper's answer to one of our requests.
    pub fn receive(&mut self, ctx: &egui::Context, answer: &Value) {
        // The wiring may pass every sidebar answer; only ours count.
        if answer.get("Op").and_then(Value::as_str) != Some("styles") {
            return;
        }
        self.pending = self.pending.saturating_sub(1);
        ctx.request_repaint();
        self.error = answer
            .get("Error")
            .and_then(Value::as_str)
            .map(|code| error_key(code).to_owned());
        if answer.get("What").and_then(Value::as_str) != Some("list") {
            // An action; it may report the style now in use.
            if self.error.is_none()
                && let Some(current) = answer.get("Current").and_then(Value::as_str)
            {
                self.current = current.to_owned();
            }
            return;
        }
        let used = answer
            .get("Used")
            .and_then(Value::as_bool)
            .unwrap_or_default();
        let Ok(list) = serde_json::from_value::<ListAnswer>(answer.clone()) else {
            return;
        };
        // An answer for a family or filter no longer shown is dropped; the
        // next look asks again.
        if used != self.used_only {
            return;
        }
        if self
            .family
            .as_deref()
            .is_some_and(|family| family != list.family)
        {
            return;
        }
        self.families = list.families;
        self.family = Some(list.family);
        self.current = list.current;
        self.styles = list.styles;
    }

    /// Draws the deck (the frame already has the title and a vertical scroll
    /// area); returns requests to send.
    pub fn show(&mut self, ui: &mut Ui, texts: &Texts) -> Vec<String> {
        let mut actions = Vec::new();
        let now = ui.input(|input| input.time);

        // The choice of family, where the document has several.
        if self.families.len() > 1 {
            let families = self.families.clone();
            ui.horizontal_wrapped(|ui| {
                for family in families {
                    let label = match family_key(&family) {
                        Some(key) => texts.get(key),
                        None => family.clone(),
                    };
                    let on = self.family.as_deref() == Some(family.as_str());
                    if ui.radio(on, label).clicked() {
                        self.family = Some(family);
                        // Ask at once; an answer for the old family is dropped.
                        self.due = 0.0;
                    }
                }
            });
        }

        if ui
            .checkbox(&mut self.used_only, texts.get("styles-used-only"))
            .changed()
        {
            self.due = 0.0;
        }

        if let Some(key) = &self.error {
            ui.colored_label(ui.visuals().warn_fg_color, texts.get(key));
        }

        let family = self.family.clone().unwrap_or_default();
        let mut clicked = None;
        for style in &self.styles {
            if ui
                .selectable_label(style.name == self.current, &style.display)
                .clicked()
            {
                clicked = Some(style.name.clone());
            }
        }
        if self.styles.is_empty() {
            if self.family.is_none() && self.pending > 0 {
                // The first answer is still to come.
                ui.spinner();
            } else {
                ui.weak(texts.get("styles-empty"));
            }
        }
        if let Some(name) = clicked {
            let request = json!({
                "Op": "styles", "What": "apply",
                "Family": family.as_str(), "Name": name,
            });
            self.act(&mut actions, request, now);
        }

        // New and update by example, where LibreOffice can do them.
        if by_example(&family) {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(texts.get("styles-name"));
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.new_name)
                        .hint_text(texts.get("styles-name-hint"))
                        .desired_width(f32::INFINITY),
                );
                ui.ctx().accesskit_node_builder(field.id, |node| {
                    node.set_label(texts.get("styles-name"));
                });
            });
            let mut new = false;
            let mut update = false;
            ui.horizontal_wrapped(|ui| {
                new = ui
                    .add_enabled(
                        !self.new_name.is_empty(),
                        egui::Button::new(texts.get("styles-new")),
                    )
                    .clicked();
                update = ui
                    .add_enabled(
                        !self.current.is_empty(),
                        egui::Button::new(texts.get("styles-update")),
                    )
                    .clicked();
            });
            if new {
                let name = std::mem::take(&mut self.new_name);
                let request = json!({
                    "Op": "styles", "What": "new",
                    "Family": family.as_str(), "Name": name,
                });
                self.act(&mut actions, request, now);
            }
            if update {
                let request = json!({
                    "Op": "styles", "What": "update", "Family": family.as_str(),
                });
                self.act(&mut actions, request, now);
            }
        }
        actions
    }
}

#[cfg(test)]
// Each test sets just the state it is about.
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    #[test]
    fn families_have_their_keys() {
        assert_eq!(
            family_key("ParagraphStyles"),
            Some("styles-family-paragraph")
        );
        assert_eq!(family_key("CellStyles"), Some("styles-family-cell"));
        assert_eq!(family_key("graphics"), Some("styles-family-graphics"));
        assert_eq!(family_key("TableStyles"), None);
    }

    #[test]
    fn new_and_update_are_offered_where_libreoffice_can() {
        assert!(by_example("ParagraphStyles"));
        assert!(by_example("CharacterStyles"));
        assert!(by_example("CellStyles"));
        assert!(!by_example("PageStyles"));
        assert!(!by_example("graphics"));
    }

    #[test]
    fn error_codes_have_their_keys() {
        assert_eq!(error_key("exists"), "styles-error-exists");
        assert_eq!(error_key("no-current"), "styles-error-no-current");
        assert_eq!(error_key("missing"), "styles-error-missing");
        assert_eq!(error_key("anything"), "styles-error-failed");
    }

    #[test]
    fn the_first_question_names_no_family() {
        let deck = StylesDeck::default();
        let request: Value = serde_json::from_str(&deck.list_request()).unwrap();
        assert_eq!(request["Op"], "styles");
        assert_eq!(request["What"], "list");
        assert_eq!(request["Used"].as_bool(), Some(false));
        assert!(request.get("Family").is_none());
    }

    #[test]
    fn a_chosen_family_and_filter_are_asked_for() {
        let mut deck = StylesDeck::default();
        deck.family = Some("CellStyles".to_owned());
        deck.used_only = true;
        let request: Value = serde_json::from_str(&deck.list_request()).unwrap();
        assert_eq!(request["Family"], "CellStyles");
        assert_eq!(request["Used"].as_bool(), Some(true));
    }

    #[test]
    fn no_new_question_while_one_is_unanswered() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut deck = StylesDeck::default();
        assert_eq!(deck.refresh(&ctx).len(), 1);
        assert!(deck.refresh(&ctx).is_empty());
        ctx.end_pass().textures_delta.clear();
    }

    #[test]
    fn a_list_answer_fills_the_deck() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut deck = StylesDeck::default();
        deck.pending = 1;
        let answer = json!({
            "Op": "styles", "What": "list", "Used": false,
            "Families": ["ParagraphStyles", "CharacterStyles"],
            "Family": "ParagraphStyles",
            "Current": "Standard",
            "Styles": [
                {"Name": "Standard", "Display": "Default Paragraph Style"},
                {"Name": "Heading1", "Display": "Heading 1"},
            ],
        });
        deck.receive(&ctx, &answer);
        assert_eq!(deck.pending, 0);
        assert_eq!(deck.families.len(), 2);
        assert_eq!(deck.family.as_deref(), Some("ParagraphStyles"));
        assert_eq!(deck.current, "Standard");
        assert_eq!(deck.styles.len(), 2);
        assert_eq!(deck.styles[0].display, "Default Paragraph Style");
        ctx.end_pass().textures_delta.clear();
    }

    #[test]
    fn an_answer_for_an_old_family_is_dropped() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut deck = StylesDeck::default();
        deck.family = Some("CharacterStyles".to_owned());
        deck.pending = 1;
        let answer = json!({
            "Op": "styles", "What": "list", "Used": false,
            "Families": ["ParagraphStyles", "CharacterStyles"],
            "Family": "ParagraphStyles",
            "Current": "Standard",
            "Styles": [{"Name": "Standard", "Display": "Default"}],
        });
        deck.receive(&ctx, &answer);
        assert_eq!(deck.pending, 0);
        assert_eq!(deck.family.as_deref(), Some("CharacterStyles"));
        assert!(deck.styles.is_empty());
        ctx.end_pass().textures_delta.clear();
    }

    #[test]
    fn an_answer_of_another_deck_does_not_count() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut deck = StylesDeck::default();
        deck.pending = 1;
        deck.receive(&ctx, &json!({"Op": "decks", "Decks": []}));
        assert_eq!(deck.pending, 1);
        ctx.end_pass().textures_delta.clear();
    }

    #[test]
    fn an_error_is_shown_as_its_key() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut deck = StylesDeck::default();
        deck.pending = 1;
        let answer = json!({"Op": "styles", "What": "new", "Error": "exists"});
        deck.receive(&ctx, &answer);
        assert_eq!(deck.pending, 0);
        assert_eq!(deck.error.as_deref(), Some("styles-error-exists"));
        ctx.end_pass().textures_delta.clear();
    }

    #[test]
    fn an_action_reports_the_style_now_in_use() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut deck = StylesDeck::default();
        deck.pending = 1;
        let answer = json!({
            "Op": "styles", "What": "apply", "Current": "Heading1",
        });
        deck.receive(&ctx, &answer);
        assert_eq!(deck.current, "Heading1");
        ctx.end_pass().textures_delta.clear();
    }
}
