// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Every command, once. Ribbon, keyboard, menus and command search read this
//! table; names, keys and search terms come from the language files, under the
//! command's id and its attributes `.keys` and `.search`.

use eframe::egui::{Key, Modifiers};
use serde_json::{Value, json};

use crate::i18n::Texts;
use crate::icons::Icon;
use crate::settings::Settings;

/// What a command does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Run {
    /// A UNO command without arguments.
    Uno(&'static str),
    /// A UNO command with LibreOfficeKit's JSON arguments.
    UnoWith(&'static str, &'static str),
    /// The next font size up or down, through Word's list.
    FontStep {
        up: bool,
    },
    /// A paragraph style by its programmatic name.
    Style(&'static str),
    /// Line spacing in percent.
    Spacing(u16),
    /// Page margins top, bottom, left, right in 1/100 mm.
    Margins(i32, i32, i32, i32),
    /// Paper width and height in 1/100 mm, portrait.
    Paper(i32, i32),
    /// Switches header or footer on and moves there.
    Header,
    Footer,
    PageNumber {
        top: bool,
    },
    /// Remembers the formatting at the cursor, or applies it.
    Format {
        paste: bool,
    },
    Gui(Gui),
}

/// What the window does itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gui {
    New,
    Open,
    Save,
    SaveAs,
    SaveDocx,
    ExportPdf,
    Print,
    Close,
    Paste,
    PastePlain,
    Cut,
    Copy,
    Find,
    Replace,
    FontDialog,
    ParagraphDialog,
    MarginsDialog,
    PaperDialog,
    TableDialog,
    GoTo,
    Options,
    Link,
    Picture,
    ZoomIn,
    ZoomOut,
    Zoom100,
    FitWidth,
    Navigation,
    ToggleRibbon,
    Search,
    DarkMode,
    Ruler,
    Comment,
    Author,
    Language,
    /// Accept or reject the change at the cursor, or go to the next one.
    Accept,
    Reject,
    Contents,
}

/// What the user interface asks the editor to do.
#[derive(Debug, Clone)]
pub enum Cmd {
    Run(&'static Command),
    /// One of the recent files.
    Open(std::path::PathBuf),
    /// What the Options dialog was left with.
    Options(Box<Settings>),
    /// A UNO or "libregui:" command with JSON arguments.
    With {
        name: &'static str,
        arguments: String,
    },
}

impl Cmd {
    pub fn id(id: &str) -> Self {
        Self::Run(command(id))
    }

    /// `values` are name, UNO type and value.
    pub fn with(name: &'static str, values: &[(&str, &str, Value)]) -> Self {
        let arguments: serde_json::Map<_, _> = values
            .iter()
            .map(|(key, kind, value)| (key.to_string(), json!({"type": kind, "value": value})))
            .collect();
        Self::With {
            name,
            arguments: Value::Object(arguments).to_string(),
        }
    }
}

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

#[derive(Debug)]
pub struct Command {
    /// Also the key of its name in the language files.
    pub id: &'static str,
    pub run: Run,
    pub icon: Icon,
    /// Where it is in the ribbon, as keys of the tab's and group's names.
    pub place: (&'static str, &'static str),
}

macro_rules! commands {
    ($($tab:literal $group:literal { $($id:literal, $icon:expr, $run:expr;)* })*) => {
        &[$($(Command { id: $id, run: $run, icon: $icon, place: ($tab, $group) },)*)*]
    };
}

use Gui as G;
use Icon as I;
use Run::{FontStep, Footer, Gui as Own, Header, Margins, PageNumber, Paper, Spacing, Style, Uno};

pub static COMMANDS: &[Command] = commands! {
    "tab-file" "" {
        "new", I::New, Own(G::New);
        "open", I::Open, Own(G::Open);
        "save", I::Save, Own(G::Save);
        "save-as", I::None, Own(G::SaveAs);
        "save-docx", I::None, Own(G::SaveDocx);
        "export-pdf", I::Pdf, Own(G::ExportPdf);
        "print", I::Print, Own(G::Print);
        "close-document", I::None, Own(G::Close);
        "options", I::None, Own(G::Options);
    }
    "tab-home" "group-clipboard" {
        "paste", I::None, Own(G::Paste);
        "cut", I::Cut, Own(G::Cut);
        "copy", I::Copy, Own(G::Copy);
        "paste-plain", I::PlainText, Own(G::PastePlain);
        "format-painter", I::Brush, Uno(".uno:FormatPaintbrush");
        "undo", I::Undo, Uno(".uno:Undo");
        "redo", I::Redo, Uno(".uno:Redo");
    }
    "tab-home" "group-font" {
        "grow", I::Grow, FontStep { up: true };
        "shrink", I::Shrink, FontStep { up: false };
        "clear-format", I::Clear, Uno(".uno:ResetAttributes");
        "bold", I::Bold, Uno(".uno:Bold");
        "italic", I::Italic, Uno(".uno:Italic");
        "underline", I::Underline, Uno(".uno:Underline");
        "strikeout", I::Strikeout, Uno(".uno:Strikeout");
        "subscript", I::Sub, Uno(".uno:SubScript");
        "superscript", I::Super, Uno(".uno:SuperScript");
        "font-dialog", I::Launcher, Own(G::FontDialog);
        "copy-format", I::None, Run::Format { paste: false };
        "paste-format", I::None, Run::Format { paste: true };
    }
    "tab-home" "group-paragraph" {
        "bullets", I::Bullets, Uno(".uno:DefaultBullet");
        "numbering", I::Numbering, Uno(".uno:DefaultNumbering");
        "outdent", I::Outdent, Uno(".uno:DecrementIndent");
        "indent", I::Indent, Uno(".uno:IncrementIndent");
        "formatting-marks", I::Letter("¶"), Uno(".uno:ControlCodes");
        "align-left", I::AlignLeft, Uno(".uno:LeftPara");
        "align-center", I::AlignCenter, Uno(".uno:CenterPara");
        "align-right", I::AlignRight, Uno(".uno:RightPara");
        "align-justify", I::Justify, Uno(".uno:JustifyPara");
        "line-single", I::None, Spacing(100);
        "line-15", I::None, Spacing(150);
        "line-double", I::None, Spacing(200);
        "line-115", I::None, Spacing(115);
        "paragraph-dialog", I::Launcher, Own(G::ParagraphDialog);
    }
    "tab-home" "group-styles" {
        "style-normal", I::None, Style("Standard");
        "style-heading1", I::None, Style("Heading 1");
        "style-heading2", I::None, Style("Heading 2");
        "style-heading3", I::None, Style("Heading 3");
        "style-title", I::None, Style("Title");
        "style-subtitle", I::None, Style("Subtitle");
    }
    "tab-home" "group-editing" {
        "find", I::None, Own(G::Find);
        "replace", I::None, Own(G::Replace);
        "goto", I::None, Own(G::GoTo);
        "select-all", I::None, Uno(".uno:SelectAll");
    }
    "tab-insert" "group-pages" {
        "page-break", I::None, Uno(".uno:InsertPagebreak");
    }
    "tab-insert" "group-tables" {
        "table-dialog", I::None, Own(G::TableDialog);
    }
    "tab-insert" "group-illustrations" {
        "picture", I::None, Own(G::Picture);
    }
    "tab-insert" "group-links" {
        "link", I::None, Own(G::Link);
    }
    "tab-insert" "group-header-footer" {
        "header", I::None, Header;
        "footer", I::None, Footer;
        "page-number-bottom", I::None, PageNumber { top: false };
        "page-number-top", I::None, PageNumber { top: true };
    }
    "tab-layout" "group-page-setup" {
        "margins-normal", I::None, Margins(2500, 2000, 2500, 2500);
        "margins-narrow", I::None, Margins(1270, 1270, 1270, 1270);
        "margins-moderate", I::None, Margins(2540, 2540, 1905, 1905);
        "margins-wide", I::None, Margins(2540, 2540, 5080, 5080);
        "margins-custom", I::None, Own(G::MarginsDialog);
        "portrait", I::None, Run::UnoWith(".uno:Orientation",
            r#"{"isLandscape":{"type":"boolean","value":false}}"#);
        "landscape", I::None, Run::UnoWith(".uno:Orientation",
            r#"{"isLandscape":{"type":"boolean","value":true}}"#);
        "paper-a4", I::None, Paper(21000, 29700);
        "paper-a5", I::None, Paper(14800, 21000);
        "paper-letter", I::None, Paper(21590, 27940);
        "paper-legal", I::None, Paper(21590, 35560);
        "paper-more", I::None, Own(G::PaperDialog);
    }
    "tab-view" "group-zoom" {
        "zoom-in", I::None, Own(G::ZoomIn);
        "zoom-out", I::None, Own(G::ZoomOut);
        "zoom-100", I::None, Own(G::Zoom100);
        "fit-width", I::None, Own(G::FitWidth);
    }
    "tab-view" "group-show" {
        "navigation", I::None, Own(G::Navigation);
        "toggle-ribbon", I::None, Own(G::ToggleRibbon);
        "ruler", I::None, Own(G::Ruler);
        "dark-mode", I::None, Own(G::DarkMode);
        "command-search", I::None, Own(G::Search);
    }
    "tab-references" "group-contents" {
        "contents", I::None, Own(G::Contents);
        "update-index", I::None, Uno(".uno:UpdateAllIndexes");
    }
    "tab-references" "group-footnotes" {
        "footnote", I::None, Uno(".uno:InsertFootnote");
        "endnote", I::None, Uno(".uno:InsertEndnote");
    }
    "tab-review" "group-proofing" {
        "spelling", I::Spelling, Uno(".uno:SpellOnline");
        "language", I::None, Own(G::Language);
    }
    "tab-review" "group-comments" {
        "comment", I::None, Own(G::Comment);
        "author", I::None, Own(G::Author);
    }
    "tab-review" "group-tracking" {
        "track-changes", I::None, Uno(".uno:TrackChanges");
        "show-changes", I::None, Uno(".uno:ShowTrackedChanges");
    }
    "tab-review" "group-changes" {
        "accept", I::None, Own(G::Accept);
        "reject", I::None, Own(G::Reject);
        "previous-change", I::None, Uno(".uno:PreviousTrackedChange");
        "next-change", I::None, Uno(".uno:NextTrackedChange");
        "accept-all", I::None, Uno(".uno:AcceptAllTrackedChanges");
        "reject-all", I::None, Uno(".uno:RejectAllTrackedChanges");
    }
    "tab-table" "group-rows-columns" {
        "rows-above", I::None, Uno(".uno:InsertRowsBefore");
        "rows-below", I::None, Uno(".uno:InsertRowsAfter");
        "columns-left", I::None, Uno(".uno:InsertColumnsBefore");
        "columns-right", I::None, Uno(".uno:InsertColumnsAfter");
    }
    "tab-table" "group-delete" {
        "delete-rows", I::None, Uno(".uno:DeleteRows");
        "delete-columns", I::None, Uno(".uno:DeleteColumns");
        "delete-table", I::None, Uno(".uno:DeleteTable");
    }
    "tab-picture" "group-wrap" {
        "wrap-top-bottom", I::None, Uno(".uno:WrapOff");
        "wrap-square", I::None, Uno(".uno:WrapOn");
        "wrap-behind", I::None, Uno(".uno:WrapThrough");
    }
};

pub fn command(id: &str) -> &'static Command {
    COMMANDS
        .iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("unknown command {id}"))
}

impl Command {
    /// The name under which LibreOffice reports whether it is on or possible.
    pub fn state_name(&self) -> Option<&'static str> {
        match self.run {
            Run::Uno(name) => name.strip_prefix(".uno:"),
            _ => None,
        }
    }
}

/// Keys the document itself handles; here they are only shown.
const TYPED: [&str; 8] = [
    "paste",
    "cut",
    "copy",
    "undo",
    "redo",
    "select-all",
    // The system takes these for copy and paste; see the release of the keys.
    "copy-format",
    "paste-format",
];

/// A key combination of the current language.
#[derive(Debug, Clone, Copy)]
pub struct Shortcut {
    pub modifiers: Modifiers,
    pub key: Key,
    pub command: &'static Command,
}

/// "Ctrl+Shift+F", as written in the language files.
fn parse(text: &str) -> Option<(Modifiers, Key)> {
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
        name => Key::from_name(name)?,
    };
    Some((modifiers, key))
}

/// The shortcuts of a language, those with more modifiers first: egui lets
/// Ctrl+S match Ctrl+Shift+S too.
pub fn shortcuts(texts: &Texts) -> Vec<Shortcut> {
    let mut all = Vec::new();
    for command in COMMANDS.iter().filter(|c| !TYPED.contains(&c.id)) {
        let Some(keys) = texts.attribute(command.id, "keys") else {
            continue;
        };
        for keys in keys.split_whitespace() {
            if let Some((modifiers, key)) = parse(keys) {
                all.push(Shortcut {
                    modifiers,
                    key,
                    command,
                });
            }
        }
    }
    all.sort_by_key(|s| {
        std::cmp::Reverse(
            [s.modifiers.command, s.modifiers.shift, s.modifiers.alt]
                .iter()
                .filter(|&&held| held)
                .count(),
        )
    });
    all
}

/// The first key combination of a command, with translated key names.
pub fn key_text(texts: &Texts, id: &str) -> Option<String> {
    let keys = texts.attribute(id, "keys")?;
    let first = keys.split_whitespace().next()?;
    let parts: Vec<String> = first
        .split('+')
        .map(|part| match part {
            "Ctrl" => texts.get("key-ctrl"),
            "Shift" => texts.get("key-shift"),
            "Enter" => texts.get("key-enter"),
            part => part.to_owned(),
        })
        .collect();
    Some(parts.join("+"))
}

/// Name and keys, as a tooltip.
pub fn hint(texts: &Texts, id: &str) -> String {
    let name = texts.get(id);
    let mut hint = match key_text(texts, id) {
        Some(keys) => format!("{name} ({keys})"),
        None => name,
    };
    if let Some(explanation) = texts.attribute(id, "hint") {
        hint.push('\n');
        hint.push_str(&explanation);
    }
    hint
}

/// Commands whose name or search terms contain every word of `query`, names
/// that start with it first.
pub fn search(texts: &Texts, query: &str) -> Vec<&'static Command> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(u8, &Command)> = COMMANDS
        .iter()
        .filter(|c| c.id != "command-search")
        .filter_map(|command| {
            let name = texts.get(command.id).to_lowercase();
            let terms = texts.attribute(command.id, "search").unwrap_or_default();
            let all = format!("{name} {}", terms.to_lowercase());
            let rank = if name.starts_with(&query) {
                0
            } else if name.contains(&query) {
                1
            } else if query.split_whitespace().all(|word| all.contains(word)) {
                2
            } else {
                return None;
            };
            Some((rank, command))
        })
        .collect();
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, command)| command).collect()
}

/// Word's features that are not here, each with the messages "missing-…" for
/// its name, the words it is searched by and what to do instead.
pub const MISSING: [&str; 20] = [
    "mail-merge",
    "smart-art",
    "dictate",
    "translate",
    "themes",
    "thesaurus",
    "word-count",
    "macros",
    "copilot",
    "drawing",
    "chart",
    "equation",
    "symbol",
    "watermark",
    "columns",
    "text-box",
    "bookmark",
    "citation",
    "compare",
    "share",
];

/// Those of [`MISSING`] whose name or search terms contain every word of
/// `query`.
pub fn missing(texts: &Texts, query: &str) -> Vec<&'static str> {
    let query = query.trim().to_lowercase();
    if query.len() < 3 {
        return Vec::new();
    }
    MISSING
        .into_iter()
        .filter(|id| {
            let key = format!("missing-{id}");
            let terms = texts.attribute(&key, "search").unwrap_or_default();
            let all = format!("{} {terms}", texts.get(&key)).to_lowercase();
            query.split_whitespace().all(|word| all.contains(word))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn every_command_has_a_name_and_readable_keys() {
        for locale in ["de", "en"] {
            let texts = Texts::new(locale);
            let mut used = BTreeMap::new();
            for command in COMMANDS {
                assert_ne!(
                    texts.get(command.id),
                    command.id,
                    "{locale}: {}",
                    command.id
                );
                let (tab, group) = command.place;
                assert_ne!(texts.get(tab), tab, "{locale}");
                assert!(group.is_empty() || texts.get(group) != group, "{locale}");
                let keys = texts.attribute(command.id, "keys").unwrap_or_default();
                for keys in keys.split_whitespace() {
                    assert!(parse(keys).is_some(), "{locale}: {keys}");
                    let other = used.insert(keys.to_owned(), command.id);
                    assert_eq!(other, None, "{locale}: {keys} twice, {}", command.id);
                }
            }
        }
    }

    #[test]
    fn every_command_explains_itself() {
        for locale in ["de", "en"] {
            let texts = Texts::new(locale);
            for command in COMMANDS {
                let hint = texts.attribute(command.id, "hint").unwrap_or_default();
                assert!(hint.ends_with('.'), "{locale}: {} has no hint", command.id);
            }
        }
    }

    #[test]
    fn what_is_not_there_is_named_with_an_alternative() {
        for locale in ["de", "en"] {
            let texts = Texts::new(locale);
            for id in MISSING {
                let key = format!("missing-{id}");
                assert_ne!(texts.get(&key), key, "{locale}");
                assert!(
                    texts.attribute(&key, "instead").is_some(),
                    "{locale}: {key}"
                );
            }
        }
        let german = Texts::new("de");
        assert_eq!(missing(&german, "Serienbrief"), ["mail-merge"]);
        assert_eq!(missing(&Texts::new("en"), "word count"), ["word-count"]);
        assert!(missing(&german, "fett").is_empty());
    }

    #[test]
    fn word_terms_find_commands() {
        let first = |locale, query| search(&Texts::new(locale), query)[0].id;
        assert_eq!(first("de", "Querformat"), "landscape");
        assert_eq!(first("de", "Word-Dokument"), "save-docx");
        assert_eq!(first("de", "fett"), "bold");
        assert_eq!(first("en", "page break"), "page-break");
        assert!(search(&Texts::new("de"), "  ").is_empty());
    }

    #[test]
    fn font_sizes_step_as_in_word() {
        assert_eq!(next_size(11.0, true), 12.0);
        assert_eq!(next_size(12.0, true), 14.0);
        assert_eq!(next_size(11.0, false), 10.0);
        assert_eq!(next_size(72.0, true), 80.0);
        assert_eq!(next_size(8.0, false), 7.0);
    }

    #[test]
    fn more_modifiers_come_first() {
        let shortcuts = shortcuts(&Texts::new("de"));
        let place = |id| shortcuts.iter().position(|s| s.command.id == id).unwrap();
        assert!(place("bold") < place("save"));
    }
}
