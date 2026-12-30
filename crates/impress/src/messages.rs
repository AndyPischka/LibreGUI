// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The messages only Impress shows, on top of those of the editor.

use common::i18n::Texts;

pub const LANGUAGES: &[(&str, &str)] = &[
    ("en", include_str!("../locales/en.ftl")),
    ("de", include_str!("../locales/de.ftl")),
];

/// All messages this program shows in a locale such as "de" or "de-AT".
pub fn texts(locale: &str) -> Texts {
    let mut texts = editor::messages::texts(locale);
    texts.extend(LANGUAGES);
    texts
}

#[cfg(test)]
mod tests {
    use common::i18n::{LANGUAGES as COMMON, check};
    use editor::messages::LANGUAGES as EDITOR;

    use super::*;

    #[test]
    fn all_languages_define_the_same_messages() {
        check::same_messages(LANGUAGES[0].1, LANGUAGES[1].1);
    }

    #[test]
    fn every_character_can_be_drawn() {
        check::drawable(LANGUAGES);
    }

    #[test]
    fn every_key_in_the_code_exists() {
        let messages = [COMMON[0].1, EDITOR[0].1, LANGUAGES[0].1].join("\n");
        check::all_used(
            &[
                include_str!("animation.rs"),
                include_str!("deck_masters.rs"),
                include_str!("designs.rs"),
                include_str!("formula.rs"),
                include_str!("lib.rs"),
                include_str!("module.rs"),
                include_str!("chart_data.rs"),
                include_str!("notes.rs"),
                include_str!("show.rs"),
                include_str!("show_view.rs"),
                include_str!("slide_commands.rs"),
                include_str!("slide_panes.rs"),
                include_str!("sorter.rs"),
                include_str!("thumbnails.rs"),
            ],
            &messages,
        );
    }

    #[test]
    fn no_message_is_defined_twice() {
        for ((common, editor), own) in COMMON.iter().zip(EDITOR).zip(LANGUAGES) {
            check::defined_once(&[common.1, editor.1, own.1]);
        }
    }
}
