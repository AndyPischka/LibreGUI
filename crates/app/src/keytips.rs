// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Access keys as in Word: Alt or F10 shows letters, typing them acts.

use eframe::egui::{
    self, Align2, Color32, Event, FontId, Id, Key, LayerId, Order, Rect, Vec2, vec2,
};

use crate::commands::Command;
use crate::ribbon::Tab;

/// Which letters are shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Level {
    #[default]
    Off,
    /// The ribbon's tabs.
    Tabs,
    /// What the current tab shows.
    Commands,
    /// The entries of the File menu.
    File,
}

/// What letters stand for.
#[derive(Debug, Clone, Copy)]
pub enum Act {
    Tab(Tab),
    File(Id),
    Run(&'static Command),
    /// Opens the menu of a button.
    Open(Id),
}

type Offer = (String, Rect, Act);

/// Alt with no other modifier. Not on macOS, where Option types characters
/// such as "@" and Word has no access keys either; F10 works everywhere.
fn alt_alone(modifiers: egui::Modifiers) -> bool {
    !cfg!(target_os = "macos")
        && modifiers.alt
        && !modifiers.ctrl
        && !modifiers.command
        && !modifiers.shift
}

#[derive(Default)]
pub struct Tips {
    level: Level,
    typed: String,
    /// What this frame draws, and what the last one did.
    drawn: Vec<(Level, Offer)>,
    shown: Vec<(Level, Offer)>,
    /// Alt was held in the last frame; nothing else was pressed with it.
    held: bool,
    tap: bool,
}

impl Tips {
    pub fn level(&self) -> Level {
        self.level
    }

    pub fn is_on(&self) -> bool {
        self.level != Level::Off
    }

    /// The letters that can be typed now.
    pub fn letters(&self) -> Vec<String> {
        let now = self.drawn.iter().filter(|(level, _)| *level == self.level);
        now.map(|(_, (tip, ..))| tip.clone()).collect()
    }

    /// Called for everything that has letters, while it is drawn.
    pub fn offer(&mut self, level: Level, tip: Option<String>, rect: Rect, act: Act) {
        if let Some(tip) = tip {
            self.drawn.push((level, (tip, rect, act)));
        }
    }

    fn close(&mut self) {
        self.level = Level::Off;
        self.typed.clear();
    }

    /// Takes the keys meant for the letters, before anything else sees them.
    /// Returns what was chosen.
    pub fn input(&mut self, ctx: &egui::Context) -> Option<Act> {
        self.shown = std::mem::take(&mut self.drawn);
        let (events, modifiers) = ctx.input(|i| (i.events.clone(), i.modifiers));

        // A tap of Alt alone switches the letters on and off.
        let alt = alt_alone(modifiers);
        if alt && !self.held {
            self.tap = true;
        }
        let mut toggle = false;
        let mut chosen = None;
        let mut key_handled = false;
        let has_text = events.iter().any(|event| matches!(event, Event::Text(_)));
        for event in &events {
            match event {
                Event::PointerButton { pressed: true, .. } => {
                    self.tap = false;
                    self.close();
                }
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    self.tap = false;
                    let name = key.name();
                    key_handled = has_text
                        && name.chars().count() == 1
                        && name.chars().all(|c| c.is_alphanumeric());
                    if *key == Key::F10 && modifiers.is_none() {
                        toggle = true;
                    } else if alt_alone(*modifiers) {
                        // Alt and a tab's letter in one go.
                        chosen = chosen.or_else(|| self.direct(ctx, *key));
                    } else if self.is_on() && !key_handled {
                        chosen = chosen.or_else(|| self.press(*key));
                    }
                }
                Event::Text(text) if !key_handled => {
                    if alt_alone(modifiers) {
                        chosen = chosen.or_else(|| self.direct_text(text));
                    } else if self.is_on() {
                        chosen = chosen.or_else(|| self.press_text(text));
                    }
                }
                _ => {}
            }
        }
        if !alt && self.held && std::mem::take(&mut self.tap) {
            toggle = true;
        }
        self.held = alt;
        if toggle {
            match self.level {
                Level::Off => self.level = Level::Tabs,
                _ => self.close(),
            }
        }
        // While letters are shown, the keys are theirs.
        if self.is_on() || chosen.is_some() {
            ctx.input_mut(|input| {
                input
                    .events
                    .retain(|e| !matches!(e, Event::Key { .. } | Event::Text(_)));
            });
        }
        chosen
    }

    fn direct(&mut self, ctx: &egui::Context, key: Key) -> Option<Act> {
        let name = key.name();
        let act = self
            .shown
            .iter()
            .find(|(level, (tip, ..))| *level == Level::Tabs && tip == name)
            .map(|(_, (.., act))| *act)?;
        ctx.input_mut(|input| input.consume_key(egui::Modifiers::ALT, key));
        self.choose(act);
        Some(act)
    }

    fn direct_text(&mut self, text: &str) -> Option<Act> {
        let name = text.to_uppercase();
        let act = self
            .shown
            .iter()
            .find(|(level, (tip, ..))| *level == Level::Tabs && tip.as_str() == name.as_str())
            .map(|(_, (.., act))| *act)?;
        self.choose(act);
        Some(act)
    }

    fn press(&mut self, key: Key) -> Option<Act> {
        if key == Key::Escape {
            match self.level {
                Level::Commands | Level::File => self.level = Level::Tabs,
                _ => self.level = Level::Off,
            }
            self.typed.clear();
            return None;
        }
        self.press_text(key.name())
    }

    fn press_text(&mut self, text: &str) -> Option<Act> {
        let name = text.to_uppercase();
        if name.chars().count() != 1 || !name.chars().all(|c| c.is_alphanumeric()) {
            self.close();
            return None;
        }
        self.typed.push_str(&name);
        let mut matching = self
            .shown
            .iter()
            .filter(|(level, (tip, ..))| *level == self.level && tip.starts_with(&self.typed))
            .peekable();
        let Some((_, (tip, _, act))) = matching.peek() else {
            // No such letters: forget the last one.
            self.typed.pop();
            return None;
        };
        if *tip != self.typed {
            return None;
        }
        let act = *act;
        self.choose(act);
        Some(act)
    }

    fn choose(&mut self, act: Act) {
        self.typed.clear();
        self.level = match act {
            Act::Tab(_) => Level::Commands,
            Act::File(_) => Level::File,
            Act::Run(_) | Act::Open(_) => Level::Off,
        };
    }

    /// Draws the letters on top of everything, after the frame is laid out.
    pub fn paint(&self, ctx: &egui::Context) {
        if !self.is_on() {
            return;
        }
        let layer = LayerId::new(Order::Tooltip, Id::unique("key-tips"));
        let painter = ctx.layer_painter(layer);
        for (level, (tip, rect, _)) in &self.drawn {
            if *level != self.level || !tip.starts_with(&self.typed) {
                continue;
            }
            let font = FontId::proportional(12.0);
            let text = painter.layout_no_wrap(tip.clone(), font, Color32::WHITE);
            let centre = rect.center_bottom() - vec2(0.0, 6.0);
            let badge =
                Align2::CENTER_CENTER.anchor_size(centre, text.size() + Vec2::new(8.0, 2.0));
            painter.rect_filled(badge, 3.0, Color32::from_gray(40));
            painter.galley(badge.center() - text.size() / 2.0, text, Color32::WHITE);
        }
        // Letters appear with the next frame after their widgets.
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn umlauts_come_from_text_events() {
        let mut tips = Tips {
            level: Level::Tabs,
            shown: vec![(Level::Tabs, ("Ä".into(), Rect::ZERO, Act::Tab(Tab::Design)))],
            ..Tips::default()
        };
        assert!(matches!(tips.press_text("ä"), Some(Act::Tab(Tab::Design))));
        assert_eq!(tips.level, Level::Commands);
    }
}
