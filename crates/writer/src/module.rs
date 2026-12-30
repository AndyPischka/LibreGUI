// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! What Writer adds to the editor.

use common::programs::Program;
use common::settings::Settings;
use editor::DocKind;
use editor::commands::Command;
use editor::module::Module;
use editor::ribbon::{Group, Tab};
use editor::state::Formatting;

/// Word's features that are not here, each with the messages "missing-…" for
/// its name, the words it is searched by and what to do instead.
pub const MISSING: [&str; 17] = [
    "mail-merge",
    "smart-art",
    "dictate",
    "translate",
    "read-aloud",
    "themes",
    "thesaurus",
    "macros",
    "copilot",
    "drawing",
    "chart",
    "equation",
    "pictograms",
    "screenshot",
    "online-video",
    "citation",
    "share",
];

/// Text documents: the editor does nearly all of it.
#[derive(Default)]
pub struct WriterModule;

impl Module for WriterModule {
    const PROGRAM: Program = Program::Writer;
    const KIND: DocKind = DocKind::Text;
    const COMMANDS: &'static [Command] = &[];
    const HIDDEN: &'static [&'static str] = &["save-pptx", "new-design", "fit-slide"];
    const MISSING: &'static [&'static str] = &MISSING;
    const LANGUAGES: &'static [(&'static str, &'static str)] = crate::LANGUAGES;
    const SAVE_COPY: &'static str = "save-docx";
    const FORMATS: &'static [&'static str] = &["odt", "docx", "doc", "rtf", "txt"];
    const INSPECTS_FONTS: bool = true;

    fn tabs(format: &Formatting) -> Vec<Tab> {
        let mut tabs = vec![
            Tab::Home,
            Tab::Insert,
            Tab::Design,
            Tab::Layout,
            Tab::References,
            Tab::Review,
            Tab::View,
        ];
        if format.in_table() {
            tabs.push(Tab::TableDesign);
            tabs.push(Tab::Table);
        }
        if format.at_image() {
            tabs.push(Tab::Picture);
        }
        tabs
    }

    fn groups(tab: Tab) -> &'static [Group] {
        use Group as G;
        match tab {
            Tab::Home => &[G::Clipboard, G::Font, G::Paragraph, G::Styles, G::Editing],
            Tab::Insert => &[
                G::Pages,
                G::Tables,
                G::Illustrations,
                G::Links,
                G::Comments,
                G::HeaderFooter,
                G::Text,
                G::Symbols,
            ],
            Tab::Design => &[G::DocumentSpacing, G::PageBackground],
            Tab::Layout => &[G::PageSetup, G::IndentSpacing, G::Arrange],
            Tab::References => &[G::Contents, G::Footnotes, G::Captions, G::Index],
            Tab::Review => &[
                G::Proofing,
                G::Commenting,
                G::Tracking,
                G::Changes,
                G::Compare,
            ],
            Tab::View => &[G::Zoom, G::Show, G::Window],
            Tab::TableDesign => &[G::TableStyles, G::TableBorders],
            Tab::Table => &[
                G::Select,
                G::Delete,
                G::RowsColumns,
                G::Merge,
                G::CellSize,
                G::Alignment,
                G::Data,
            ],
            Tab::Picture => &[G::Wrap, G::Arrange],
            _ => &[],
        }
    }

    fn properties(format: &Formatting) -> &'static [Group] {
        use Group as G;
        if format.at_image() {
            &[G::Wrap, G::Arrange]
        } else if format.in_table() {
            &[G::Font, G::Paragraph, G::Alignment, G::TableBorders]
        } else {
            &[G::Font, G::Paragraph, G::PageSetup]
        }
    }

    fn usual_format(settings: &Settings) -> &str {
        &settings.default_format
    }
}

#[cfg(test)]
mod tests {
    use editor::commands::{check, missing, search, shortcuts};

    use super::*;
    use crate::texts;

    const WRITER: editor::module::Profile = WriterModule::PROFILE;

    #[test]
    fn modules_have_no_command_twice() {
        check::command_ids_are_unique(WRITER);
    }

    #[test]
    fn every_command_has_a_name_and_readable_keys() {
        check::every_command_has_a_name_and_readable_keys(WRITER, texts);
    }

    #[test]
    fn what_is_not_there_is_named_with_an_alternative() {
        check::every_missing_feature_has_an_alternative(WRITER, texts);
        let german = texts("de");
        assert_eq!(missing(&german, "Serienbrief", WRITER), ["mail-merge"]);
        assert_eq!(missing(&texts("en"), "thesaurus", WRITER), ["thesaurus"]);
        assert!(missing(&german, "fett", WRITER).is_empty());
    }

    #[test]
    fn word_terms_find_commands() {
        let first = |locale, query| search(&texts(locale), query, WRITER)[0].id;
        assert_eq!(first("de", "Querformat"), "landscape");
        assert_eq!(first("de", "Word-Dokument"), "save-docx");
        assert_eq!(first("de", "fett"), "bold");
        assert_eq!(first("en", "page break"), "page-break");
        assert!(search(&texts("de"), "  ", WRITER).is_empty());
    }

    #[test]
    fn more_modifiers_come_first() {
        let shortcuts = shortcuts(&texts("de"), WRITER);
        let place = |id| shortcuts.iter().position(|s| s.command.id == id).unwrap();
        assert!(place("bold") < place("save"));
    }

    #[test]
    fn every_ribbon_command_resolves() {
        let tabs = [
            Tab::Home,
            Tab::Insert,
            Tab::Design,
            Tab::Layout,
            Tab::References,
            Tab::Review,
            Tab::View,
            Tab::TableDesign,
            Tab::Table,
            Tab::Picture,
        ];
        for tab in tabs {
            for id in editor::ribbon::commands_on(WRITER, tab) {
                // The clipboard group names a dialog only Impress has; the
                // ribbon leaves it out here.
                if id != "paste-contents" {
                    WRITER.command(id);
                }
            }
        }
    }
}
