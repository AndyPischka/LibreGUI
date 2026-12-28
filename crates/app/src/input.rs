// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Turns keyboard, clipboard and input method events into document edits.

use eframe::egui::{Event, ImeEvent, Key, Modifiers};
use protocol::{DocKind, Edit};

// `com.sun.star.awt.Key` and `KeyModifier`.
const DOWN: i32 = 1024;
const UP: i32 = 1025;
const LEFT: i32 = 1026;
const RIGHT: i32 = 1027;
const HOME: i32 = 1028;
const END: i32 = 1029;
const PAGE_UP: i32 = 1030;
const PAGE_DOWN: i32 = 1031;
const RETURN: i32 = 1280;
const ESCAPE: i32 = 1281;
const TAB: i32 = 1282;
const BACKSPACE: i32 = 1283;
const DELETE: i32 = 1286;
pub const SHIFT: i32 = 0x1000;
pub const COMMAND: i32 = 0x2000;
const ALT: i32 = 0x4000;

pub struct Translator {
    composing: bool,
    /// What was last copied, to recognise it when it comes back. None means
    /// that LibreOffice may already hold a different clipboard after an error.
    copied: Option<String>,
}

impl Default for Translator {
    fn default() -> Self {
        Self {
            composing: false,
            // Preserve the Writer path's previous empty-string initial value.
            copied: Some(String::new()),
        }
    }
}

fn lines(text: &str) -> String {
    text.replace("\r\n", "\n")
}

impl Translator {
    pub fn copied(&mut self, text: &str) {
        self.copied = Some(lines(text));
    }

    pub fn invalidate_copy(&mut self) {
        self.copied = None;
    }

    pub fn translate(&mut self, event: &Event) -> Option<Edit> {
        self.translate_with_native_paste(event, true)
    }

    pub fn translate_with_native_paste(
        &mut self,
        event: &Event,
        allow_native: bool,
    ) -> Option<Edit> {
        match event {
            Event::Text(text) => Some(typed(text)),
            Event::Ime(ImeEvent::Preedit { text, .. }) => {
                if text.is_empty() && !self.composing {
                    return None;
                }
                self.composing = !text.is_empty();
                Some(Edit::Compose(text.clone()))
            }
            Event::Ime(ImeEvent::Commit(text)) => {
                self.composing = false;
                Some(Edit::Commit(text.clone()))
            }
            Event::Copy => Some(Edit::Copy),
            Event::Cut => Some(Edit::Cut),
            // Our own text is still in LibreOffice's clipboard with formatting.
            Event::Paste(text)
                if allow_native
                    && self
                        .copied
                        .as_ref()
                        .is_some_and(|copied| copied == &lines(text)) =>
            {
                Some(Edit::Command(".uno:Paste".into()))
            }
            Event::Paste(text) => Some(Edit::Paste(lines(text))),
            &Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => pressed(key, modifiers),
            _ => None,
        }
    }
}

/// Single characters go as key presses, so that auto-correction sees them.
fn typed(text: &str) -> Edit {
    let mut characters = text.chars();
    match (characters.next(), characters.next()) {
        (Some(c), None) if c <= '\u{ffff}' => Edit::Key {
            character: c as i32,
            code: 0,
        },
        _ => Edit::Commit(text.to_owned()),
    }
}

fn pressed(key: Key, modifiers: Modifiers) -> Option<Edit> {
    if modifiers.command && !modifiers.alt {
        let command = match key {
            Key::Z => Some(".uno:Undo"),
            Key::Y => Some(".uno:Redo"),
            Key::A => Some(".uno:SelectAll"),
            _ => None,
        };
        if let Some(command) = command {
            return Some(Edit::Command(command.into()));
        }
    }
    let (character, code) = match key {
        Key::ArrowDown => (0, DOWN),
        Key::ArrowUp => (0, UP),
        Key::ArrowLeft => (0, LEFT),
        Key::ArrowRight => (0, RIGHT),
        Key::Home => (0, HOME),
        Key::End => (0, END),
        Key::PageUp => (0, PAGE_UP),
        Key::PageDown => (0, PAGE_DOWN),
        Key::Enter => (13, RETURN),
        Key::Escape => (0, ESCAPE),
        Key::Tab => (9, TAB),
        Key::Backspace => (0, BACKSPACE),
        Key::Delete => (0, DELETE),
        _ => return None,
    };
    let mut code = code;
    for (held, bit) in [
        (modifiers.shift, SHIFT),
        (modifiers.command, COMMAND),
        (modifiers.alt, ALT),
    ] {
        if held {
            code |= bit;
        }
    }
    Some(Edit::Key { character, code })
}

/// Whether an edit may change the content, as far as the GUI can tell before
/// LibreOffice reports it.
pub fn changes_content(edit: &Edit, kind: DocKind) -> bool {
    match edit {
        Edit::Key { character, code } => {
            let plain = code & !(SHIFT | COMMAND | ALT);
            *character != 0 || plain == BACKSPACE || plain == DELETE
        }
        Edit::Commit(text) => !text.is_empty(),
        Edit::Paste(_) | Edit::Cut | Edit::InsertImage(_) => true,
        // Mark before the engine mutates, so crash recovery never considers a
        // completed but unacknowledged duplicate backed up.
        Edit::Duplicate(_) => true,
        Edit::Command(name) => {
            let view_only = kind == DocKind::Slides
                && matches!(
                    name.as_str(),
                    ".uno:CloseMasterView"
                        | ".uno:NormalMultiPaneGUI"
                        | ".uno:NotesMode"
                        | ".uno:SlideMasterPage"
                );
            !view_only
                && !matches!(
                    name.as_str(),
                    ".uno:SelectAll"
                        | ".uno:Copy"
                        | ".uno:Escape"
                        | ".uno:ControlCodes"
                        | ".uno:SpellOnline"
                        | ".uno:ShowTrackedChanges"
                        | ".uno:NextTrackedChange"
                        | ".uno:PreviousTrackedChange"
                )
        }
        // Searching changes nothing; replacing is counted where it is asked for.
        // Slide helper pastes wait for HelperMutated: empty selections, stale
        // snapshots and rejected remaps must not optimistically dirty the file.
        Edit::CommandWith { name, .. } => {
            let slide_paste = kind == DocKind::Slides
                && matches!(
                    name.as_str(),
                    "libregui:pasteformat" | "libregui:pasteanimation"
                );
            !slide_paste
                && !matches!(
                    name.as_str(),
                    ".uno:ExecuteSearch"
                        | "libregui:copyformat"
                        | "libregui:copyanimation"
                        | "libregui:select-last-shape"
                        | "libregui:select-object"
                )
        }
        Edit::Handle { release, .. } => *release,
        Edit::MoveSlides(_) => true,
        Edit::ShowSlide(_) | Edit::SelectSlides(_) => false,
        Edit::Compose(_) | Edit::Mouse { .. } | Edit::ContextMenu { .. } | Edit::Copy => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn characters_and_longer_text() {
        let mut translator = Translator::default();
        let at = translator.translate(&Event::Text("@".into()));
        assert_eq!(
            at,
            Some(Edit::Key {
                character: 64,
                code: 0
            })
        );
        let emoji = translator.translate(&Event::Text("😀".into()));
        assert_eq!(emoji, Some(Edit::Commit("😀".into())));
    }

    #[test]
    fn shortcuts_and_cursor_keys() {
        let mut translator = Translator::default();
        let undo = translator.translate(&key(Key::Z, Modifiers::COMMAND));
        assert_eq!(undo, Some(Edit::Command(".uno:Undo".into())));
        let select = translator.translate(&key(Key::End, Modifiers::SHIFT));
        assert_eq!(
            select,
            Some(Edit::Key {
                character: 0,
                code: END | SHIFT
            })
        );
        assert_eq!(translator.translate(&key(Key::Q, Modifiers::NONE)), None);
    }

    #[test]
    fn own_text_is_pasted_with_formatting() {
        let mut translator = Translator::default();
        translator.copied("a\r\nb");
        let own = translator.translate(&Event::Paste("a\nb".into()));
        assert_eq!(own, Some(Edit::Command(".uno:Paste".into())));
        let other = translator.translate(&Event::Paste("c".into()));
        assert_eq!(other, Some(Edit::Paste("c".into())));

        let gated = translator.translate_with_native_paste(&Event::Paste("a\nb".into()), false);
        assert_eq!(
            gated,
            Some(Edit::Paste("a\nb".into())),
            "a valid matcher must not bypass the native-paste gate"
        );

        translator.invalidate_copy();
        let uncertain = translator.translate(&Event::Paste("a\nb".into()));
        assert_eq!(
            uncertain,
            Some(Edit::Paste("a\nb".into())),
            "an invalidated own-copy match must paste explicit text"
        );
    }

    #[test]
    fn slide_helper_noops_and_view_changes_are_not_optimistic_edits() {
        for name in ["libregui:pasteformat", "libregui:pasteanimation"] {
            let edit = Edit::CommandWith {
                name: name.into(),
                arguments: "{}".into(),
            };
            assert!(!changes_content(&edit, DocKind::Slides), "{name}");
            if name == "libregui:pasteformat" {
                assert!(changes_content(&edit, DocKind::Text), "Writer is unchanged");
            }
        }
        for name in [
            ".uno:CloseMasterView",
            ".uno:NormalMultiPaneGUI",
            ".uno:NotesMode",
            ".uno:SlideMasterPage",
        ] {
            let edit = Edit::Command(name.into());
            assert!(!changes_content(&edit, DocKind::Slides), "{name}");
            assert!(changes_content(&edit, DocKind::Text), "Writer is unchanged");
        }
    }

    #[test]
    fn an_emptied_composition_is_cleared_once() {
        let mut translator = Translator::default();
        let preedit = |text: &str| {
            Event::Ime(ImeEvent::Preedit {
                text: text.into(),
                active_range_chars: None,
            })
        };
        assert_eq!(translator.translate(&preedit("")), None);
        assert!(translator.translate(&preedit("n")).is_some());
        assert_eq!(
            translator.translate(&preedit("")),
            Some(Edit::Compose(String::new()))
        );
        assert_eq!(translator.translate(&preedit("")), None);
    }
}
