// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! What Writer adds to the editor.

use common::programs::Program;
use common::settings::Settings;
use protocol::DocKind;

use crate::commands::{self, Command};
use crate::module::Module;
use crate::ribbon::{Group, Tab};
use crate::state::Formatting;

/// Text documents: the editor does nearly all of it.
#[derive(Default)]
pub struct WriterModule;

impl Module for WriterModule {
    const PROGRAM: Program = Program::Writer;
    const KIND: DocKind = DocKind::Text;
    const COMMANDS: &'static [Command] = &[];
    const HIDDEN: &'static [&'static str] = &["save-pptx", "new-design", "fit-slide"];
    const MISSING: &'static [&'static str] = &commands::MISSING;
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
