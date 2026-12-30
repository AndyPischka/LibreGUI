// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The editor's own messages, loaded on top of those of `common`.

use common::i18n::Texts;

pub const LANGUAGES: &[(&str, &str)] = &[
    ("en", include_str!("../locales/en.ftl")),
    ("de", include_str!("../locales/de.ftl")),
];

/// `texts` with the editor's messages.
pub fn localized(mut texts: Texts) -> Texts {
    texts.extend(LANGUAGES);
    texts
}

/// The texts of a locale such as "de" or "de-AT".
pub fn texts(locale: &str) -> Texts {
    localized(Texts::new(locale))
}

#[cfg(test)]
mod tests {
    use common::i18n::{LANGUAGES as COMMON, check};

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
        let messages = [COMMON[0].1, LANGUAGES[0].1].join("\n");
        check::all_used(
            &[
                include_str!("animation.rs"),
                include_str!("backup.rs"),
                include_str!("commands.rs"),
                include_str!("deck_masters.rs"),
                include_str!("designs.rs"),
                include_str!("dialogs.rs"),
                include_str!("drawing.rs"),
                include_str!("find.rs"),
                include_str!("formula.rs"),
                include_str!("impress_module.rs"),
                include_str!("keytips.rs"),
                include_str!("lib.rs"),
                include_str!("module.rs"),
                include_str!("notes.rs"),
                include_str!("objects.rs"),
                include_str!("options.rs"),
                include_str!("panels.rs"),
                include_str!("review.rs"),
                include_str!("ribbon.rs"),
                include_str!("ruler.rs"),
                include_str!("show.rs"),
                include_str!("show_view.rs"),
                include_str!("slide_commands.rs"),
                include_str!("slide_panes.rs"),
                include_str!("sorter.rs"),
                include_str!("state.rs"),
                include_str!("thumbnails.rs"),
                include_str!("tiles.rs"),
                include_str!("view.rs"),
                include_str!("writer_module.rs"),
            ],
            &messages,
        );
    }

    #[test]
    fn no_message_is_defined_twice() {
        for (common, own) in COMMON.iter().zip(LANGUAGES) {
            check::defined_once(&[common.1, own.1]);
        }
    }

    #[test]
    fn regional_and_unknown_locales() {
        assert_eq!(texts("de-AT").get("fit-width"), "Seitenbreite");
        assert_eq!(texts("en_US").get("fit-width"), "Page Width");
        assert_eq!(texts("xx").get("fit-width"), "Page Width");
        let chosen = localized(Texts::in_language("de", "en_US"));
        assert_eq!(chosen.get("fit-width"), "Seitenbreite");
        assert!(!chosen.metric());
        assert_eq!(
            localized(Texts::in_language("", "de-AT")).get("fit-width"),
            "Seitenbreite"
        );
        assert_eq!(texts("de").with("zoom-value", "percent", "150"), "150 %");
        let words = |locale, count| texts(locale).with("status-words", "count", count);
        assert_eq!(words("de", "1"), "1 Wort");
        assert_eq!(words("de", "2"), "2 Wörter");
        assert_eq!(words("en", "1"), "1 word");
    }
}
