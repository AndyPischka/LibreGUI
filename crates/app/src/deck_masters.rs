// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The Master Slides deck of the sidebar: the master pages of the
//! presentation with their names, the one of the current slide marked. A
//! click applies the master to the selected slides; the helper makes one
//! undo step of it.

use eframe::egui::{self, Ui};
use serde::Deserialize;
use serde_json::{Value, json};

use common::i18n::Texts;

/// Seconds between one look at the document and the next.
const REFRESH: f64 = 1.0;
/// Seconds after an action until LibreOffice has carried it out.
const SETTLE: f64 = 0.15;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct ListAnswer {
    masters: Vec<String>,
    current: String,
}

/// The Fluent key of an error code of the helper.
fn error_key(code: &str) -> &'static str {
    match code {
        "missing" => "masters-error-missing",
        _ => "masters-error-failed",
    }
}

#[derive(Default)]
pub struct MastersDeck {
    /// The names of the master pages, in the order of the document.
    masters: Vec<String>,
    /// The name of the master page of the current slide.
    current: String,
    /// Requests sent whose answers are still to come.
    pending: u32,
    /// The next time a look at the document is due.
    due: f64,
    /// Why the last action failed, as a Fluent key.
    error: Option<String>,
}

impl MastersDeck {
    /// The question that lists the master pages and the current one.
    fn list_request(&self) -> String {
        json!({"Op": "masters", "What": "list"}).to_string()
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
        if answer.get("Op").and_then(Value::as_str) != Some("masters") {
            return;
        }
        self.pending = self.pending.saturating_sub(1);
        ctx.request_repaint();
        self.error = answer
            .get("Error")
            .and_then(Value::as_str)
            .map(|code| error_key(code).to_owned());
        if answer.get("What").and_then(Value::as_str) != Some("list") {
            // An action; it may report the master now in use.
            if self.error.is_none()
                && let Some(current) = answer.get("Current").and_then(Value::as_str)
            {
                self.current = current.to_owned();
            }
            return;
        }
        // A failed question carries no list; the old one stays.
        if answer.get("Masters").is_none() {
            return;
        }
        let Ok(list) = serde_json::from_value::<ListAnswer>(answer.clone()) else {
            return;
        };
        self.masters = list.masters;
        self.current = list.current;
    }

    /// Draws the deck (the frame already has the title and a vertical scroll
    /// area); returns requests to send. A master is applied to `slides`.
    pub fn show(&mut self, ui: &mut Ui, texts: &Texts, slides: &[u32]) -> Vec<String> {
        let mut actions = Vec::new();
        let now = ui.input(|input| input.time);
        if let Some(key) = &self.error {
            ui.colored_label(ui.visuals().warn_fg_color, texts.get(key));
        }
        let current = self.current.as_str();
        let mut clicked = None;
        for name in &self.masters {
            if ui
                .selectable_label(name.as_str() == current, name)
                .clicked()
            {
                clicked = Some(name.clone());
            }
        }
        if self.masters.is_empty() {
            if self.pending > 0 {
                // The first answer is still to come.
                ui.spinner();
            } else {
                ui.weak(texts.get("masters-empty"));
            }
        }
        if let Some(name) = clicked {
            let request = json!({
                "Op": "masters", "What": "apply", "Name": name, "Slides": slides,
            });
            self.act(&mut actions, request, now);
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
    fn error_codes_have_their_keys() {
        assert_eq!(error_key("missing"), "masters-error-missing");
        assert_eq!(error_key("anything"), "masters-error-failed");
    }

    #[test]
    fn the_question_asks_for_the_list() {
        let deck = MastersDeck::default();
        let request: Value = serde_json::from_str(&deck.list_request()).unwrap();
        assert_eq!(request["Op"], "masters");
        assert_eq!(request["What"], "list");
    }

    #[test]
    fn no_new_question_while_one_is_unanswered() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut deck = MastersDeck::default();
        assert_eq!(deck.refresh(&ctx).len(), 1);
        assert!(deck.refresh(&ctx).is_empty());
        ctx.end_pass().textures_delta.clear();
    }

    #[test]
    fn a_list_answer_fills_the_deck() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut deck = MastersDeck::default();
        deck.pending = 1;
        let answer = json!({
            "Op": "masters", "What": "list",
            "Masters": ["Default", "Title"],
            "Current": "Default",
        });
        deck.receive(&ctx, &answer);
        assert_eq!(deck.pending, 0);
        assert_eq!(deck.masters, ["Default", "Title"]);
        assert_eq!(deck.current, "Default");
        ctx.end_pass().textures_delta.clear();
    }

    #[test]
    fn an_answer_of_another_deck_does_not_count() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut deck = MastersDeck::default();
        deck.pending = 1;
        deck.receive(&ctx, &json!({"Op": "styles", "What": "list"}));
        assert_eq!(deck.pending, 1);
        ctx.end_pass().textures_delta.clear();
    }

    #[test]
    fn a_failed_question_keeps_the_old_list() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut deck = MastersDeck::default();
        deck.masters = vec!["Default".to_owned()];
        deck.pending = 1;
        let answer = json!({"Op": "masters", "What": "list", "Error": "failed"});
        deck.receive(&ctx, &answer);
        assert_eq!(deck.pending, 0);
        assert_eq!(deck.masters, ["Default"]);
        assert_eq!(deck.error.as_deref(), Some("masters-error-failed"));
        ctx.end_pass().textures_delta.clear();
    }

    #[test]
    fn an_error_is_shown_as_its_key() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut deck = MastersDeck::default();
        deck.pending = 1;
        let answer = json!({"Op": "masters", "What": "apply", "Error": "missing"});
        deck.receive(&ctx, &answer);
        assert_eq!(deck.pending, 0);
        assert_eq!(deck.error.as_deref(), Some("masters-error-missing"));
        ctx.end_pass().textures_delta.clear();
    }

    #[test]
    fn an_action_reports_the_master_now_in_use() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut deck = MastersDeck::default();
        deck.pending = 1;
        let answer = json!({
            "Op": "masters", "What": "apply", "Current": "Title",
        });
        deck.receive(&ctx, &answer);
        assert_eq!(deck.current, "Title");
        ctx.end_pass().textures_delta.clear();
    }
}
