// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! App-owned StarMath source editor for real embedded LibreOffice Math objects.

use eframe::egui::{self, TextEdit};
use serde::Deserialize;

use crate::dialogs::{Answer, Shape, modal, named};
use crate::i18n::Texts;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct SourceData {
    pub found: bool,
    pub id: String,
    pub formula: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct ResultData {
    pub id: String,
    pub formula: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormulaEvent {
    Close,
    Submit { id: Option<String>, source: String },
}

pub struct FormulaDialog {
    pub id: Option<String>,
    pub source: String,
    pub error: Option<String>,
    pub pending: bool,
    fresh: bool,
}

impl FormulaDialog {
    pub fn new(id: Option<String>, source: String) -> Self {
        Self {
            id,
            source,
            error: None,
            pending: false,
            fresh: true,
        }
    }

    /// `None` keeps the dialog open. Cancel is ignored while the engine answers.
    pub fn show(&mut self, ctx: &egui::Context, texts: &Texts) -> Option<FormulaEvent> {
        let fresh = std::mem::take(&mut self.fresh);
        let valid = valid_formula_source(&self.source);
        let mut shape = Shape::new(
            texts.get(if self.id.is_some() {
                "formula-edit"
            } else {
                "formula-insert"
            }),
            540.0,
        );
        shape.ok_enabled = valid && !self.pending;
        shape.enter_ok = false;
        let answer = modal(ctx, texts, shape, fresh, |ui| {
            ui.label(texts.get("formula-help"));
            let response = ui.add(
                TextEdit::multiline(&mut self.source)
                    .desired_rows(7)
                    .desired_width(500.0),
            );
            named(&response, texts.get("formula-source"));
            if fresh {
                response.request_focus();
            }
            if response.changed() {
                self.error = None;
            }
            if !self.source.trim().is_empty() && !valid {
                ui.colored_label(ui.visuals().error_fg_color, texts.get("formula-invalid"));
            }
            if let Some(error) = &self.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
            if self.pending {
                ui.spinner();
            }
        });
        match answer {
            Some(Answer::Ok) if valid && !self.pending => {
                self.pending = true;
                Some(FormulaEvent::Submit {
                    id: self.id.clone(),
                    source: self.source.clone(),
                })
            }
            Some(Answer::Cancel) if !self.pending => Some(FormulaEvent::Close),
            _ => None,
        }
    }
}

/// StarMath accepts incomplete input and renders empty nodes. Catch the clear
/// structural errors here instead of saving a formula the user cannot use.
/// Unknown words are identifiers and intentionally remain valid.
pub fn valid_formula_source(source: &str) -> bool {
    let source = source.trim();
    if source.is_empty()
        || source
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return false;
    }
    let mut stacks: Vec<(char, usize)> = Vec::new();
    let mut quoted = false;
    let mut escaped = false;
    for c in source.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
            continue;
        }
        if c == '"' {
            quoted = !quoted;
            continue;
        }
        if quoted {
            continue;
        }
        match c {
            '{' | '(' | '[' => stacks.push((c, 0)),
            '}' | ')' | ']' => {
                let expected = match c {
                    '}' => '{',
                    ')' => '(',
                    _ => '[',
                };
                if stacks.pop().is_none_or(|(open, _)| open != expected) {
                    return false;
                }
            }
            _ => {}
        }
    }
    if quoted || escaped || !stacks.is_empty() {
        return false;
    }
    let first_word = source
        .split(|c: char| c.is_whitespace() || matches!(c, '{' | '}' | '(' | ')' | '[' | ']'))
        .find(|word| !word.is_empty());
    if first_word == Some("over") {
        return false;
    }
    let last_word = source
        .split(|c: char| c.is_whitespace() || matches!(c, '{' | '}' | '(' | ')' | '[' | ']'))
        .rfind(|word| !word.is_empty());
    if last_word.is_some_and(|word| {
        matches!(
            word,
            "over" | "sqrt" | "root" | "left" | "right" | "+" | "-" | "*" | "/" | "=" | "^" | "_"
        )
    }) {
        return false;
    }
    !source
        .trim_end()
        .ends_with(['+', '-', '*', '/', '=', '^', '_'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_validation_accepts_math_and_rejects_incomplete_input() {
        for valid in [
            "x^2 + y^2 = z^2",
            "a over b",
            "sqrt {a + b}",
            "thiscommanddoesnotexist",
            "\"a { b\"",
            "-x + 1",
        ] {
            assert!(valid_formula_source(valid), "{valid}");
        }
        for invalid in [
            "",
            "   ",
            "{a + b",
            "a + b}",
            "a over",
            "over b",
            "x^",
            "a +",
            "\"unterminated",
            "sqrt",
        ] {
            assert!(!valid_formula_source(invalid), "{invalid}");
        }
    }
}
