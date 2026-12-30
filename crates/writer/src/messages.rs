// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The messages only Writer shows, on top of those of the editor.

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
    fn no_message_is_defined_twice() {
        for ((common, editor), own) in COMMON.iter().zip(EDITOR).zip(LANGUAGES) {
            check::defined_once(&[common.1, editor.1, own.1]);
        }
    }
}
