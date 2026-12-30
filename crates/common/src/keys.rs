// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Key combinations and the sizes the size keys step through.

use eframe::egui::{Event, InputState, Key, Modifiers};
use protocol::DocKind;

use crate::i18n::Texts;

/// Word's list of font sizes.
pub const SIZES: [u32; 16] = [8, 9, 10, 11, 12, 14, 16, 18, 20, 22, 24, 26, 28, 36, 48, 72];

/// The size after `current` in the list, or ten more beyond it.
pub fn next_size(current: f32, up: bool) -> f32 {
    let mut listed = SIZES.iter().map(|&size| size as f32);
    let next = if up {
        listed.find(|&size| size > current)
    } else {
        listed.rev().find(|&size| size < current)
    };
    next.unwrap_or(if up {
        (current / 10.0).floor() * 10.0 + 10.0
    } else {
        (current - 1.0).max(1.0)
    })
}

/// A key combination of the current language.
#[derive(Debug, Clone, Copy)]
pub struct Shortcut<C> {
    pub modifiers: Modifiers,
    pub key: Key,
    pub command: C,
}

/// Consumes a key only when its event has exactly the requested modifiers.
///
/// `InputState::consume_key` deliberately ignores extra Shift and Alt. That is
/// useful for some Writer shortcuts, but in Impress it turns Ctrl+Shift+J into
/// Ctrl+J and Alt+Arrow into Arrow. A logical Plus is the exception: keyboards
/// that produce it with Shift may report the extra Shift even for Ctrl+Plus.
pub fn consume_exact(input: &mut InputState, modifiers: Modifiers, key: Key) -> bool {
    let mut found = false;
    input.events.retain(|event| {
        let Event::Key {
            key: event_key,
            pressed: true,
            modifiers: held,
            ..
        } = event
        else {
            return true;
        };
        if *event_key != key {
            return true;
        }
        let matches = if key == Key::Plus && !modifiers.shift {
            held.alt == modifiers.alt && held.matches_logically(modifiers)
        } else {
            held.matches_exact(modifiers)
        };
        if matches {
            found = true;
            false
        } else {
            true
        }
    });
    found
}

/// "Ctrl+Shift+F", as written in the language files.
pub fn parse(text: &str) -> Option<(Modifiers, Key)> {
    let mut modifiers = Modifiers::NONE;
    let mut parts: Vec<&str> = text.split('+').collect();
    let key = parts.pop()?;
    for part in parts {
        modifiers = modifiers.plus(match part {
            "Ctrl" => Modifiers::COMMAND,
            "Shift" => Modifiers::SHIFT,
            "Alt" => Modifiers::ALT,
            _ => return None,
        });
    }
    let key = match key {
        "[" => Key::OpenBracket,
        "]" => Key::CloseBracket,
        "Plus" => Key::Plus,
        "Minus" => Key::Minus,
        "Period" => Key::Period,
        "Comma" => Key::Comma,
        name => Key::from_name(name)?,
    };
    Some((modifiers, key))
}

/// The key combination for this document kind, including `.slide-keys`.
pub fn key_text_for(texts: &Texts, id: &str, kind: DocKind) -> Option<String> {
    let keys = if kind == DocKind::Slides {
        texts
            .attribute(id, "slide-keys")
            .or_else(|| texts.attribute(id, "keys"))
    } else {
        texts.attribute(id, "keys")
    }?;
    let combinations: Vec<&str> = if kind == DocKind::Slides {
        keys.split_whitespace().collect()
    } else {
        vec![keys.split_whitespace().next()?]
    };
    let displayed = combinations
        .into_iter()
        .map(|combination| {
            combination
                .split('+')
                .map(|part| match part {
                    "Ctrl" => texts.get("key-ctrl"),
                    "Shift" => texts.get("key-shift"),
                    "Enter" => texts.get("key-enter"),
                    "Period" => ".".to_owned(),
                    "Colon" => ":".to_owned(),
                    "Semicolon" => ";".to_owned(),
                    "Equals" if kind == DocKind::Slides => "=".to_owned(),
                    part => part.to_owned(),
                })
                .collect::<Vec<String>>()
                .join("+")
        })
        .collect::<Vec<String>>()
        .join(" / ");
    Some(displayed)
}

/// Name and keys, as a tooltip.
pub fn hint(texts: &Texts, id: &str) -> String {
    hint_for(texts, id, DocKind::Text)
}

/// Name and the document kind's keys, as a tooltip.
pub fn hint_for(texts: &Texts, id: &str, kind: DocKind) -> String {
    let name = texts.get(id);
    let mut hint = match key_text_for(texts, id, kind) {
        Some(keys) => format!("{name} ({keys})"),
        None => name,
    };
    if let Some(explanation) = texts.attribute(id, "hint") {
        hint.push('\n');
        hint.push_str(&explanation);
    }
    hint
}
