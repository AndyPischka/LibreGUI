// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Function names and argument hints while a formula is typed into a cell.
//!
//! LibreOffice says which functions fit, but not what has been typed of the
//! name. That is followed from the keys, and a name is only offered if it
//! begins with it, so a lost track shows nothing rather than something wrong.

use eframe::egui::{self, Event, Id, Key, Modifiers, Order, Rect, vec2};
use serde_json::Value;

/// As many names are visible at once.
const ROWS: usize = 8;

struct Function {
    name: String,
    signature: String,
    text: String,
    /// A named range takes no arguments.
    range: bool,
}

#[derive(Default)]
pub struct Suggest {
    /// The name being typed.
    typed: String,
    functions: Vec<Function>,
    /// The arguments of the function the cursor is in.
    hint: String,
    chosen: usize,
    /// Escape has closed the list for this name.
    closed: bool,
    /// Where the list was drawn last.
    area: Option<Rect>,
}

impl Suggest {
    /// The list of LibreOffice, or a word such as "hidetip".
    pub fn listed(&mut self, payload: &str) {
        let json: Value = serde_json::from_str(payload).unwrap_or_default();
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        self.functions = json
            .as_array()
            .into_iter()
            .flatten()
            .map(|one| {
                let signature = text(&one["signature"]);
                let name = signature.split('(').next().unwrap_or_default();
                Function {
                    name: name.trim().to_owned(),
                    text: text(&one["description"]),
                    range: one["namedRange"].as_bool().unwrap_or_default(),
                    signature,
                }
            })
            .collect();
        // The hint of an outer function would be in the way.
        if !self.functions.is_empty() {
            self.hint.clear();
        }
    }

    /// A tooltip of LibreOffice; only those about arguments are of interest.
    pub fn usage(&mut self, payload: &str) {
        let json: Value = serde_json::from_str(payload).unwrap_or_default();
        if json["type"] == "formulausage" {
            self.hint = json["text"].as_str().unwrap_or_default().to_owned();
        }
    }

    /// Editing has ended.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    fn offered(&self) -> Vec<&Function> {
        if self.closed || !self.typed.starts_with(char::is_alphabetic) {
            return Vec::new();
        }
        let typed = self.typed.to_uppercase();
        let fits = |f: &&Function| f.name.to_uppercase().starts_with(&typed);
        self.functions.iter().filter(fits).collect()
    }

    /// The keys that replace what was typed with the chosen name, as Excel
    /// does; the name ends the list.
    fn accept(&mut self) -> Vec<Event> {
        let offered = self.offered();
        let last = offered.len().checked_sub(1);
        let Some(one) = last.map(|last| offered[self.chosen.min(last)]) else {
            return Vec::new();
        };
        let mut name = one.name.clone();
        if !one.range {
            name.push('(');
        }
        let back = Event::Key {
            key: Key::Backspace,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let mut events = vec![back; self.typed.chars().count()];
        events.push(Event::Text(name));
        self.typed.clear();
        self.functions.clear();
        events
    }

    /// Looks at input that is on its way to the cell. Returns what is to be
    /// passed on: nothing for a key of the list.
    pub fn follow(&mut self, event: Event, editing: bool) -> Vec<Event> {
        let open = editing && !self.offered().is_empty();
        match &event {
            Event::Text(text) => {
                for c in text.chars() {
                    if c.is_alphanumeric() || c == '_' || c == '.' {
                        self.typed.push(c);
                    } else {
                        self.typed.clear();
                        self.closed = false;
                        if c == ')' {
                            self.hint.clear();
                        }
                    }
                }
                self.chosen = 0;
            }
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => match key {
                Key::ArrowDown if open && modifiers.is_none() => {
                    let last = self.offered().len() - 1;
                    self.chosen = (self.chosen + 1).min(last);
                    return Vec::new();
                }
                Key::ArrowUp if open && modifiers.is_none() => {
                    self.chosen = self.chosen.saturating_sub(1);
                    return Vec::new();
                }
                Key::Tab if open && modifiers.is_none() => {
                    return self.accept();
                }
                Key::Escape if open => {
                    self.closed = true;
                    return Vec::new();
                }
                Key::Backspace => {
                    self.typed.pop();
                    self.chosen = 0;
                }
                // The cursor goes elsewhere, or the cell is done.
                Key::Enter
                | Key::Tab
                | Key::Escape
                | Key::Delete
                | Key::ArrowLeft
                | Key::ArrowRight
                | Key::ArrowUp
                | Key::ArrowDown
                | Key::Home
                | Key::End
                | Key::PageUp
                | Key::PageDown => {
                    self.typed.clear();
                    self.hint.clear();
                }
                _ => {}
            },
            Event::Paste(_) | Event::Cut => self.typed.clear(),
            Event::PointerButton {
                pos, pressed: true, ..
            } if self.area.is_none_or(|area| !area.contains(*pos)) => self.typed.clear(),
            _ => {}
        }
        vec![event]
    }

    /// Draws the list or the hint below `at`, the text cursor. A double click
    /// on a name returns the keys that type it.
    pub fn show(&mut self, ctx: &egui::Context, at: Rect) -> Vec<Event> {
        let offered = self.offered();
        if offered.is_empty() && self.hint.is_empty() {
            self.area = None;
            return Vec::new();
        }
        let chosen = self.chosen.min(offered.len().saturating_sub(1));
        let (mut clicked, mut accept) = (None, false);
        let area = egui::Area::new(Id::unique("function-suggestions"))
            .order(Order::Foreground)
            .fixed_pos(at.left_bottom() + vec2(0.0, 4.0))
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(420.0);
                    if offered.is_empty() {
                        arguments(ui, &self.hint);
                        return;
                    }
                    let first = chosen.saturating_sub(ROWS - 1);
                    for (place, one) in offered.iter().enumerate().skip(first).take(ROWS) {
                        let entry = ui.selectable_label(place == chosen, &one.name);
                        if entry.clicked() {
                            clicked = Some(place);
                        }
                        accept |= entry.double_clicked();
                    }
                    ui.separator();
                    ui.strong(&offered[chosen].signature);
                    ui.label(&offered[chosen].text);
                });
            });
        self.area = Some(area.response.rect);
        if let Some(place) = clicked {
            self.chosen = place;
        }
        if accept { self.accept() } else { Vec::new() }
    }
}

/// Splits a hint of LibreOffice into what is before the argument the cursor
/// is in, that argument, what follows, and the description. LibreOffice marks
/// the argument with a character the fonts of the interface do not have.
fn split(hint: &str) -> [&str; 4] {
    let (signature, text) = hint.split_once(" : ").unwrap_or((hint, ""));
    let Some((before, rest)) = signature.split_once('\u{25ba}') else {
        return [signature.trim_end(), "", "", text];
    };
    let rest = rest.trim_start();
    let end = rest.find([';', ')']).unwrap_or(rest.len());
    let (argument, after) = rest.split_at(end);
    [before, argument.trim_end(), after.trim_end(), text]
}

/// The signature with the current argument marked, as Excel shows it.
fn arguments(ui: &mut egui::Ui, hint: &str) {
    let [before, argument, after, text] = split(hint);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.label(before);
        if !argument.is_empty() {
            // The space after the semicolon.
            if before.ends_with(';') {
                ui.label(" ");
            }
            ui.label(egui::RichText::new(argument).strong().underline());
        }
        ui.label(after);
    });
    if !text.is_empty() {
        ui.label(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"[
        {"signature": "SUM( Number 1 )", "description": "", "namedRange": false},
        {"signature": "SUBSTITUTE( Text )", "description": "", "namedRange": false}
    ]"#;

    fn text(suggest: &mut Suggest, text: &str) {
        suggest.follow(Event::Text(text.to_owned()), true);
    }

    fn key(suggest: &mut Suggest, key: Key) -> Vec<Event> {
        let event = Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        suggest.follow(event, true)
    }

    #[test]
    fn tab_types_the_rest_of_the_chosen_name() {
        let mut suggest = Suggest::default();
        for c in ["=", "s", "u"] {
            text(&mut suggest, c);
        }
        suggest.listed(LIST);
        assert!(key(&mut suggest, Key::ArrowDown).is_empty());
        let passed = key(&mut suggest, Key::Tab);
        // "su" goes, the whole name comes.
        assert_eq!(passed.len(), 3);
        assert_eq!(passed[2], Event::Text("SUBSTITUTE(".to_owned()));
    }

    #[test]
    fn the_current_argument_is_taken_out_of_the_hint() {
        let hint = "SUM( Number 1;\u{25ba} Number 2; ...  ) : Adds.";
        let parts = split(hint);
        assert_eq!(parts, ["SUM( Number 1;", "Number 2", "; ...  )", "Adds."]);
    }

    #[test]
    fn a_list_that_does_not_fit_is_not_offered() {
        let mut suggest = Suggest::default();
        text(&mut suggest, "x");
        suggest.listed(LIST);
        assert!(suggest.offered().is_empty());
        assert_eq!(key(&mut suggest, Key::Tab).len(), 1, "Tab stays a Tab");
    }

    #[test]
    fn escape_closes_the_list_until_the_next_name() {
        let mut suggest = Suggest::default();
        text(&mut suggest, "s");
        suggest.listed(LIST);
        assert!(key(&mut suggest, Key::Escape).is_empty());
        assert!(suggest.offered().is_empty());
        assert_eq!(key(&mut suggest, Key::Escape).len(), 1, "then it cancels");
    }
}
