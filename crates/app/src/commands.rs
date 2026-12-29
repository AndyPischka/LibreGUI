// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Every command, once. Ribbon, keyboard, menus and command search read this
//! table; names, keys and search terms come from the language files, under the
//! command's id and its attributes `.keys` and `.search`.

use eframe::egui::{Event, InputState, Key, Modifiers};
use protocol::DocKind;
use serde_json::{Value, json};

use crate::i18n::Texts;
use crate::settings::Settings;
use crate::slide_commands::SLIDE_COMMANDS;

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
    /// Zoom in percent.
    Zoom(u16),
    Gui(Gui),
}

/// What the window does itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gui {
    New,
    NewPresentation,
    HideSlide,
    DeleteSlide,
    DuplicateObject,
    RotateLeft,
    RotateRight,
    ObjectEditText,
    ShapeRectangle,
    ShapeEllipse,
    TextBox,
    SlideSizeCustom,
    SlideBackgroundAll,
    SlideFooter,
    SlideReset,
    ObjectSize,
    ViewNotes,
    ViewNotesPage,
    ViewNormal,
    ViewOutline,
    SelectionPane,
    ViewSorter,
    ViewMaster,
    MasterClose,
    ShowStart,
    ShowHere,
    ShowPresenter,
    AnimationPane,
    AnimationEarlier,
    AnimationLater,
    AnimationNone,
    AnimationTiming,
    TransitionAll,
    TransitionTiming,
    NewDesign,
    Open,
    Save,
    SaveAs,
    SaveDocx,
    SavePptx,
    ExportPdf,
    Print,
    Close,
    Quit,
    Help,
    Paste,
    PastePlain,
    PasteContents,
    Cut,
    Copy,
    Find,
    RepeatFind,
    Replace,
    FontDialog,
    ParagraphDialog,
    MarginsDialog,
    PaperDialog,
    TableDialog,
    GoTo,
    Options,
    Extensions,
    Link,
    Picture,
    Formula,
    ZoomIn,
    ZoomOut,
    Zoom100,
    FitWidth,
    Navigation,
    Sidebar,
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
    Bookmark,
    Symbol,
    Watermark,
    Caption,
    WordCount,
    Compare,
    ShowComments,
    DateShort,
    OnePage,
    NewWindow,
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
    /// One clipboard flavor chosen in the app-owned Paste Contents dialog.
    PasteContents(String),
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
    /// Where it is in the ribbon, as keys of the tab's and group's names.
    pub place: (&'static str, &'static str),
}

macro_rules! commands {
    ($($tab:literal $group:literal { $($id:literal, $run:expr;)* })*) => {
        &[$($(Command { id: $id, run: $run, place: ($tab, $group) },)*)*]
    };
}
pub(crate) use commands;

use Gui as G;
use Run::{
    FontStep, Footer, Gui as Own, Header, Margins, PageNumber, Paper, Spacing, Style, Uno, UnoWith,
};

pub static COMMANDS: &[Command] = commands! {
    "tab-file" "" {
        "new", Own(G::New);
        "new-presentation", Own(G::NewPresentation);
        "new-design", Own(G::NewDesign);
        "open", Own(G::Open);
        "save", Own(G::Save);
        "save-as", Own(G::SaveAs);
        "save-docx", Own(G::SaveDocx);
        "save-pptx", Own(G::SavePptx);
        "export-pdf", Own(G::ExportPdf);
        "print", Own(G::Print);
        "close-document", Own(G::Close);
        "options", Own(G::Options);
        "extensions", Own(G::Extensions);
    }
    "tab-home" "group-clipboard" {
        "paste", Own(G::Paste);
        "cut", Own(G::Cut);
        "copy", Own(G::Copy);
        "paste-plain", Own(G::PastePlain);
        "format-painter", Uno(".uno:FormatPaintbrush");
        "undo", Uno(".uno:Undo");
        "redo", Uno(".uno:Redo");
    }
    "tab-home" "group-font" {
        "grow", FontStep { up: true };
        "shrink", FontStep { up: false };
        "clear-format", Uno(".uno:ResetAttributes");
        "bold", Uno(".uno:Bold");
        "italic", Uno(".uno:Italic");
        "underline", Uno(".uno:Underline");
        "strikeout", Uno(".uno:Strikeout");
        "subscript", Uno(".uno:SubScript");
        "superscript", Uno(".uno:SuperScript");
        "font-dialog", Own(G::FontDialog);
        "copy-format", Run::Format { paste: false };
        "paste-format", Run::Format { paste: true };
        "case-sentence", Uno(".uno:ChangeCaseToSentenceCase");
        "case-lower", Uno(".uno:ChangeCaseToLower");
        "case-upper", Uno(".uno:ChangeCaseToUpper");
        "case-title", Uno(".uno:ChangeCaseToTitleCase");
        "case-toggle", Uno(".uno:ChangeCaseToToggleCase");
        "text-shadow", Uno(".uno:Shadowed");
        "text-outline", Uno(".uno:OutlineFont");
    }
    "tab-home" "group-paragraph" {
        "bullets", Uno(".uno:DefaultBullet");
        "numbering", Uno(".uno:DefaultNumbering");
        "outdent", Uno(".uno:DecrementIndent");
        "indent", Uno(".uno:IncrementIndent");
        "formatting-marks", Uno(".uno:ControlCodes");
        "align-left", Uno(".uno:LeftPara");
        "align-center", Uno(".uno:CenterPara");
        "align-right", Uno(".uno:RightPara");
        "align-justify", Uno(".uno:JustifyPara");
        "line-single", Spacing(100);
        "line-15", Spacing(150);
        "line-double", Spacing(200);
        "line-115", Spacing(115);
        "paragraph-dialog", Own(G::ParagraphDialog);
        "list-numbers", UnoWith("libregui:liststyle", r#"{"Name":{"type":"string","value":"Numbering 123"}}"#);
        "list-letters", UnoWith("libregui:liststyle", r#"{"Name":{"type":"string","value":"Numbering abc"}}"#);
        "list-roman", UnoWith("libregui:liststyle", r#"{"Name":{"type":"string","value":"Numbering IVX"}}"#);
        "list-symbols", UnoWith("libregui:liststyle", r#"{"Name":{"type":"string","value":"List 1"}}"#);
        "list-none", UnoWith("libregui:liststyle", r#"{"Name":{"type":"string","value":""}}"#);
        "sort-ascending", UnoWith("libregui:sort", r#"{"Descending":{"type":"boolean","value":false}}"#);
        "sort-descending", UnoWith("libregui:sort", r#"{"Descending":{"type":"boolean","value":true}}"#);
        "border-bottom", UnoWith("libregui:border", r#"{"Sides":{"type":"string","value":"B"}}"#);
        "border-top", UnoWith("libregui:border", r#"{"Sides":{"type":"string","value":"T"}}"#);
        "border-left", UnoWith("libregui:border", r#"{"Sides":{"type":"string","value":"L"}}"#);
        "border-right", UnoWith("libregui:border", r#"{"Sides":{"type":"string","value":"R"}}"#);
        "border-all", UnoWith("libregui:border", r#"{"Sides":{"type":"string","value":"TBLR"}}"#);
        "border-none", UnoWith("libregui:border", r#"{"Sides":{"type":"string","value":""}}"#);
        "space-before-toggle", UnoWith("libregui:togglespace", r#"{"Name":{"type":"string","value":"ParaTopMargin"}}"#);
        "space-after-toggle", UnoWith("libregui:togglespace", r#"{"Name":{"type":"string","value":"ParaBottomMargin"}}"#);
    }
    "tab-home" "group-styles" {
        "style-normal", Style("Standard");
        "style-heading1", Style("Heading 1");
        "style-heading2", Style("Heading 2");
        "style-heading3", Style("Heading 3");
        "style-title", Style("Title");
        "style-subtitle", Style("Subtitle");
        "style-quote", Style("Quotations");
    }
    "tab-home" "group-editing" {
        "find", Own(G::Find);
        "replace", Own(G::Replace);
        "goto", Own(G::GoTo);
        "select-all", Uno(".uno:SelectAll");
    }
    "tab-insert" "group-pages" {
        "page-break", Uno(".uno:InsertPagebreak");
        "blank-page", UnoWith("libregui:blankpage", r#"{}"#);
    }
    "tab-insert" "group-tables" {
        "table-dialog", Own(G::TableDialog);
    }
    "tab-insert" "group-illustrations" {
        "picture", Own(G::Picture);
        "shape-rectangle", Own(G::ShapeRectangle);
        "shape-ellipse", Own(G::ShapeEllipse);
        "shape-line", UnoWith("libregui:shape", r#"{"Kind":{"type":"string","value":"LineShape"}}"#);
    }
    "tab-insert" "group-links" {
        "link", Own(G::Link);
        "bookmark", Own(G::Bookmark);
    }
    "tab-insert" "group-header-footer" {
        "header", Header;
        "footer", Footer;
        "page-number-bottom", PageNumber { top: false };
        "page-number-top", PageNumber { top: true };
    }
    "tab-layout" "group-page-setup" {
        "margins-normal", Margins(2500, 2000, 2500, 2500);
        "margins-narrow", Margins(1270, 1270, 1270, 1270);
        "margins-moderate", Margins(2540, 2540, 1905, 1905);
        "margins-wide", Margins(2540, 2540, 5080, 5080);
        "margins-custom", Own(G::MarginsDialog);
        "portrait", Run::UnoWith(".uno:Orientation",
            r#"{"isLandscape":{"type":"boolean","value":false}}"#);
        "landscape", Run::UnoWith(".uno:Orientation",
            r#"{"isLandscape":{"type":"boolean","value":true}}"#);
        "paper-a4", Paper(21000, 29700);
        "paper-a5", Paper(14800, 21000);
        "paper-letter", Paper(21590, 27940);
        "paper-legal", Paper(21590, 35560);
        "paper-more", Own(G::PaperDialog);
        "columns-1", UnoWith("libregui:columns", r#"{"Count":{"type":"long","value":1}}"#);
        "columns-2", UnoWith("libregui:columns", r#"{"Count":{"type":"long","value":2}}"#);
        "columns-3", UnoWith("libregui:columns", r#"{"Count":{"type":"long","value":3}}"#);
        "column-break", Uno(".uno:InsertColumnBreak");
        "line-break", Uno(".uno:InsertLinebreak");
        "linenumbers-on", UnoWith("libregui:linenumbers", r#"{"On":{"type":"boolean","value":true}}"#);
        "linenumbers-off", UnoWith("libregui:linenumbers", r#"{"On":{"type":"boolean","value":false}}"#);
        "hyphenation-on", UnoWith("libregui:hyphenation", r#"{"On":{"type":"boolean","value":true}}"#);
        "hyphenation-off", UnoWith("libregui:hyphenation", r#"{"On":{"type":"boolean","value":false}}"#);
    }
    "tab-view" "group-zoom" {
        "zoom-in", Own(G::ZoomIn);
        "zoom-out", Own(G::ZoomOut);
        "zoom-100", Own(G::Zoom100);
        "fit-width", Own(G::FitWidth);
        "zoom-50", Run::Zoom(50);
        "zoom-150", Run::Zoom(150);
        "zoom-200", Run::Zoom(200);
        "one-page", Own(G::OnePage);
    }
    "tab-view" "group-show" {
        "navigation", Own(G::Navigation);
        "sidebar", Own(G::Sidebar);
        "toggle-ribbon", Own(G::ToggleRibbon);
        "ruler", Own(G::Ruler);
        "dark-mode", Own(G::DarkMode);
        "command-search", Own(G::Search);
    }
    "tab-references" "group-contents" {
        "contents", Own(G::Contents);
        "update-index", Uno(".uno:UpdateAllIndexes");
    }
    "tab-references" "group-footnotes" {
        "footnote", Uno(".uno:InsertFootnote");
        "endnote", Uno(".uno:InsertEndnote");
        "next-footnote", UnoWith("libregui:goto", r#"{"What":{"type":"string","value":"footnote"},"Number":{"type":"long","value":1},"Relative":{"type":"boolean","value":true}}"#);
    }
    "tab-review" "group-proofing" {
        "spelling", Uno(".uno:SpellOnline");
        "language", Own(G::Language);
        "word-count", Own(G::WordCount);
    }
    "tab-review" "group-comments" {
        "comment", Own(G::Comment);
        "author", Own(G::Author);
        "previous-comment", UnoWith("libregui:goto", r#"{"What":{"type":"string","value":"comment"},"Number":{"type":"long","value":-1},"Relative":{"type":"boolean","value":true}}"#);
        "next-comment", UnoWith("libregui:goto", r#"{"What":{"type":"string","value":"comment"},"Number":{"type":"long","value":1},"Relative":{"type":"boolean","value":true}}"#);
        "delete-comments", Uno(".uno:DeleteAllNotes");
        "show-comments", Own(G::ShowComments);
    }
    "tab-review" "group-tracking" {
        "track-changes", Uno(".uno:TrackChanges");
        "show-changes", Uno(".uno:ShowTrackedChanges");
    }
    "tab-review" "group-changes" {
        "accept", Own(G::Accept);
        "reject", Own(G::Reject);
        "previous-change", Uno(".uno:PreviousTrackedChange");
        "next-change", Uno(".uno:NextTrackedChange");
        "accept-all", Uno(".uno:AcceptAllTrackedChanges");
        "reject-all", Uno(".uno:RejectAllTrackedChanges");
    }
    "tab-table" "group-rows-columns" {
        "rows-above", Uno(".uno:InsertRowsBefore");
        "rows-below", Uno(".uno:InsertRowsAfter");
        "columns-left", Uno(".uno:InsertColumnsBefore");
        "columns-right", Uno(".uno:InsertColumnsAfter");
    }
    "tab-table" "group-delete" {
        "delete-rows", Uno(".uno:DeleteRows");
        "delete-columns", Uno(".uno:DeleteColumns");
        "delete-table", Uno(".uno:DeleteTable");
    }
    "tab-picture" "group-wrap" {
        "wrap-top-bottom", Uno(".uno:WrapOff");
        "wrap-square", Uno(".uno:WrapOn");
        "wrap-behind", Uno(".uno:WrapThrough");
    }
    "tab-insert" "group-text" {
        "text-box", Own(G::TextBox);
        "date-short", Own(G::DateShort);
        "date-field", UnoWith("libregui:datefield", r#"{"IsDate":{"type":"boolean","value":true}}"#);
        "time-field", UnoWith("libregui:datefield", r#"{"IsDate":{"type":"boolean","value":false}}"#);
        "drop-cap", UnoWith("libregui:dropcap", r#"{}"#);
    }
    "tab-insert" "group-symbols" {
        "symbol", Own(G::Symbol);
    }
    "tab-design" "group-page-background" {
        "watermark", Own(G::Watermark);
        "watermark-remove", UnoWith(".uno:Watermark", r#"{"Text":{"type":"string","value":""}}"#);
        "page-border-box", UnoWith("libregui:pageborder", r#"{"Sides":{"type":"string","value":"TBLR"}}"#);
        "page-border-none", UnoWith("libregui:pageborder", r#"{"Sides":{"type":"string","value":""}}"#);
    }
    "tab-design" "group-document-spacing" {
        "docspacing-none", UnoWith("libregui:docspacing", r#"{"After":{"type":"long","value":0},"Line":{"type":"long","value":100}}"#);
        "docspacing-compact", UnoWith("libregui:docspacing", r#"{"After":{"type":"long","value":141},"Line":{"type":"long","value":100}}"#);
        "docspacing-normal", UnoWith("libregui:docspacing", r#"{"After":{"type":"long","value":282},"Line":{"type":"long","value":108}}"#);
        "docspacing-open", UnoWith("libregui:docspacing", r#"{"After":{"type":"long","value":353},"Line":{"type":"long","value":115}}"#);
    }
    "tab-layout" "group-arrange" {
        "bring-front", Uno(".uno:BringToFront");
        "send-back", Uno(".uno:SendToBack");
        "object-left", UnoWith("libregui:alignobject", r#"{"Orient":{"type":"long","value":3}}"#);
        "object-center", UnoWith("libregui:alignobject", r#"{"Orient":{"type":"long","value":2}}"#);
        "object-right", UnoWith("libregui:alignobject", r#"{"Orient":{"type":"long","value":1}}"#);
    }
    "tab-references" "group-captions" {
        "caption", Own(G::Caption);
        "figure-index", UnoWith("libregui:figureindex", r#"{}"#);
    }
    "tab-references" "group-index" {
        "index-mark", UnoWith("libregui:indexmark", r#"{}"#);
        "index-insert", UnoWith("libregui:index", r#"{}"#);
    }
    "tab-review" "group-compare" {
        "compare", Own(G::Compare);
    }
    "tab-view" "group-window" {
        "new-window", Own(G::NewWindow);
    }
    "tab-table" "group-select" {
        "select-cell", Uno(".uno:EntireCell");
        "select-row", Uno(".uno:EntireRow");
        "select-column", Uno(".uno:EntireColumn");
        "select-table", Uno(".uno:SelectTable");
    }
    "tab-table" "group-merge" {
        "merge-cells", Uno(".uno:MergeCells");
        "split-cells", UnoWith("libregui:splitcell", r#"{}"#);
        "split-table", UnoWith("libregui:splittable", r#"{}"#);
    }
    "tab-table" "group-cell-size" {
        "autofit", Uno(".uno:SetOptimalColumnWidth");
        "distribute-rows", Uno(".uno:DistributeRows");
        "distribute-columns", Uno(".uno:DistributeColumns");
    }
    "tab-table" "group-alignment" {
        "cell-top", Uno(".uno:CellVertTop");
        "cell-middle", Uno(".uno:CellVertCenter");
        "cell-bottom", Uno(".uno:CellVertBottom");
    }
    "tab-table" "group-data" {
        "repeat-header", UnoWith("libregui:repeatheader", r#"{}"#);
        "table-to-text", UnoWith("libregui:totext", r#"{}"#);
        "table-sum", UnoWith("libregui:sumabove", r#"{}"#);
    }
    "tab-table-design" "group-table-styles" {
        "tablestyle-grid", UnoWith("libregui:tablestyle", r#"{"Name":{"type":"string","value":"Default Table Style"}}"#);
        "tablestyle-academic", UnoWith("libregui:tablestyle", r#"{"Name":{"type":"string","value":"Academic"}}"#);
        "tablestyle-blue", UnoWith("libregui:tablestyle", r#"{"Name":{"type":"string","value":"Box List Blue"}}"#);
        "tablestyle-elegant", UnoWith("libregui:tablestyle", r#"{"Name":{"type":"string","value":"Elegant"}}"#);
        "tablestyle-financial", UnoWith("libregui:tablestyle", r#"{"Name":{"type":"string","value":"Financial"}}"#);
    }
    "tab-table-design" "group-table-borders" {
        "table-borders-all", UnoWith("libregui:tableborder", r#"{"Outer":{"type":"boolean","value":true},"Inner":{"type":"boolean","value":true}}"#);
        "table-borders-outer", UnoWith("libregui:tableborder", r#"{"Outer":{"type":"boolean","value":true},"Inner":{"type":"boolean","value":false}}"#);
        "table-borders-none", UnoWith("libregui:tableborder", r#"{"Outer":{"type":"boolean","value":false},"Inner":{"type":"boolean","value":false}}"#);
    }
};

/// Commands of the text editor that presentations have as well.
const SHARED: &[&str] = &[
    "new",
    "new-presentation",
    "open",
    "save",
    "save-as",
    "export-pdf",
    "print",
    "close-document",
    "options",
    "extensions",
    "paste",
    "cut",
    "copy",
    "paste-plain",
    "copy-format",
    "paste-format",
    "format-painter",
    "undo",
    "redo",
    "grow",
    "shrink",
    "bold",
    "italic",
    "underline",
    "strikeout",
    "subscript",
    "superscript",
    "align-left",
    "align-center",
    "align-right",
    "align-justify",
    "bullets",
    "numbering",
    "case-sentence",
    "case-lower",
    "case-upper",
    "case-title",
    "case-toggle",
    "find",
    "replace",
    "select-all",
    "table-dialog",
    "rows-above",
    "rows-below",
    "columns-left",
    "columns-right",
    "delete-rows",
    "delete-columns",
    "delete-table",
    "select-row",
    "merge-cells",
    "distribute-columns",
    "cell-top",
    "cell-middle",
    "cell-bottom",
    "picture",
    "link",
    "symbol",
    "comment",
    "dark-mode",
    "ruler",
    "sidebar",
    "toggle-ribbon",
    "command-search",
    "zoom-in",
    "zoom-out",
    "zoom-100",
    "fit-width",
    "zoom-50",
    "zoom-150",
    "zoom-200",
    "one-page",
    "new-window",
    "shape-rectangle",
    "shape-ellipse",
    "text-box",
    "show-comments",
    "spelling",
];

/// Slide commands that the editor wraps in text selection when an object is
/// selected. The ribbon must leave them clickable even if UNO reports the
/// unwrapped command as unavailable in that context.
pub(crate) const SLIDE_NEEDS_TEXT: &[&str] = &[
    "bullets",
    "case-sentence",
    "case-lower",
    "case-upper",
    "case-title",
    "case-toggle",
    "level-up",
    "level-down",
    "lines-one",
    "lines-half",
    "lines-two",
];

pub fn all() -> impl Iterator<Item = &'static Command> {
    COMMANDS.iter().chain(SLIDE_COMMANDS)
}

pub fn command(id: &str) -> &'static Command {
    all()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("unknown command {id}"))
}

impl Command {
    /// Whether this command belongs to the open document kind.
    pub fn fits(&self, kind: DocKind) -> bool {
        let own = SLIDE_COMMANDS.iter().any(|command| command.id == self.id);
        match kind {
            DocKind::Text => !own && !matches!(self.id, "save-pptx" | "new-design" | "fit-slide"),
            DocKind::Slides => {
                own || matches!(self.id, "save-pptx" | "new-design") || SHARED.contains(&self.id)
            }
        }
    }

    /// The name under which LibreOffice reports whether it is on or possible.
    pub fn state_name(&self) -> Option<&'static str> {
        match self.run {
            Run::Uno(name) => name.strip_prefix(".uno:"),
            _ => None,
        }
    }
}

/// Keys that must not fall through to LibreOffice in Impress. Some would open
/// a native dialog; others would trigger a different PowerPoint command. An
/// effective localized command gets first chance to consume its event.
pub(crate) const BLOCKED_SLIDES: &[(Modifiers, Key)] = &[
    (Modifiers::COMMAND, Key::B),
    (Modifiers::COMMAND, Key::I),
    (Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::U),
    (Modifiers::COMMAND, Key::Num9),
    (Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::J),
    (Modifiers::COMMAND.plus(Modifiers::ALT), Key::V),
    (Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::C),
    (Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::V),
    (Modifiers::ALT.plus(Modifiers::SHIFT), Key::C),
    (Modifiers::ALT.plus(Modifiers::SHIFT), Key::V),
    (Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Tab),
    (Modifiers::ALT, Key::F10),
    (Modifiers::SHIFT, Key::F10),
    (Modifiers::COMMAND, Key::Q),
    (Modifiers::SHIFT, Key::F4),
    (Modifiers::NONE, Key::F1),
    (Modifiers::COMMAND, Key::T),
    (Modifiers::ALT, Key::Equals),
    (Modifiers::COMMAND, Key::Equals),
    (Modifiers::COMMAND, Key::Plus),
];

/// Keys the document itself handles; here they are only shown.
const TYPED: [&str; 15] = [
    "paste",
    "cut",
    "copy",
    "undo",
    "redo",
    "select-all",
    // The system takes these for copy and paste; see the release of the keys.
    "copy-format",
    "paste-format",
    // Slide navigation depends on which pane has the focus.
    "slide-up",
    "slide-down",
    "slide-first",
    "slide-last",
    "object-duplicate",
    "object-group",
    "object-ungroup",
];

/// A key combination of the current language.
#[derive(Debug, Clone, Copy)]
pub struct Shortcut {
    pub modifiers: Modifiers,
    pub key: Key,
    pub command: &'static Command,
}

/// Consumes a key only when its event has exactly the requested modifiers.
///
/// `InputState::consume_key` deliberately ignores extra Shift and Alt. That is
/// useful for some Writer shortcuts, but in Impress it turns Ctrl+Shift+J into
/// Ctrl+J and Alt+Arrow into Arrow. A logical Plus is the exception: keyboards
/// that produce it with Shift may report the extra Shift even for Ctrl+Plus.
pub(crate) fn consume_exact(input: &mut InputState, modifiers: Modifiers, key: Key) -> bool {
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

/// The shortcuts of a language, those with more modifiers first: egui lets
/// Ctrl+S match Ctrl+Shift+S too.
pub fn shortcuts(texts: &Texts, kind: DocKind) -> Vec<Shortcut> {
    let mut found = Vec::new();
    for command in all().filter(|command| command.fits(kind) && !TYPED.contains(&command.id)) {
        let keys = if kind == DocKind::Slides {
            texts
                .attribute(command.id, "slide-keys")
                .or_else(|| texts.attribute(command.id, "keys"))
        } else {
            texts.attribute(command.id, "keys")
        };
        let Some(keys) = keys else {
            continue;
        };
        for keys in keys.split_whitespace() {
            if let Some((modifiers, key)) = parse(keys) {
                found.push(Shortcut {
                    modifiers,
                    key,
                    command,
                });
            }
        }
    }
    found.sort_by_key(|s| {
        std::cmp::Reverse(
            [s.modifiers.command, s.modifiers.shift, s.modifiers.alt]
                .iter()
                .filter(|&&held| held)
                .count(),
        )
    });
    found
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

/// Commands whose name or search terms contain every word of `query`, names
/// that start with it first.
pub fn search(texts: &Texts, query: &str, kind: DocKind) -> Vec<&'static Command> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(u8, &Command)> = all()
        .filter(|command| command.fits(kind))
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

/// PowerPoint features with a useful alternative in a presentation.
pub const MISSING_SLIDES: [&str; 7] = [
    "smartart",
    "morph",
    "designer",
    "record",
    "video",
    "slide-compare",
    "section",
];

/// Those of [`MISSING`] whose name or search terms contain every word of
/// `query`.
pub fn missing(texts: &Texts, query: &str, kind: DocKind) -> Vec<&'static str> {
    let query = query.trim().to_lowercase();
    if query.len() < 3 {
        return Vec::new();
    }
    let missing: &[&str] = match kind {
        DocKind::Text => &MISSING,
        DocKind::Slides => &MISSING_SLIDES,
    };
    missing
        .iter()
        .copied()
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
            for kind in [DocKind::Text, DocKind::Slides] {
                let mut used = BTreeMap::new();
                for command in all().filter(|command| command.fits(kind)) {
                    assert_ne!(
                        texts.get(command.id),
                        command.id,
                        "{locale}: {}",
                        command.id
                    );
                    let (tab, group) = command.place;
                    assert_ne!(texts.get(tab), tab, "{locale}");
                    assert!(group.is_empty() || texts.get(group) != group, "{locale}");
                    let keys = if kind == DocKind::Slides {
                        texts
                            .attribute(command.id, "slide-keys")
                            .or_else(|| texts.attribute(command.id, "keys"))
                    } else {
                        texts.attribute(command.id, "keys")
                    }
                    .unwrap_or_default();
                    for keys in keys.split_whitespace() {
                        assert!(parse(keys).is_some(), "{locale}: {keys}");
                        let other = used.insert(keys.to_owned(), command.id);
                        assert_eq!(
                            other, None,
                            "{locale} {kind:?}: {keys} twice, {}",
                            command.id
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn command_ids_are_unique_and_shared_commands_exist() {
        let mut ids = std::collections::BTreeSet::new();
        for command in all() {
            assert!(ids.insert(command.id), "duplicate command {}", command.id);
        }
        for id in SHARED {
            assert!(COMMANDS.iter().any(|command| command.id == *id), "{id}");
        }
    }

    #[test]
    fn every_command_explains_itself() {
        for locale in ["de", "en"] {
            let texts = Texts::new(locale);
            for command in all() {
                let hint = texts.attribute(command.id, "hint").unwrap_or_default();
                assert!(hint.ends_with('.'), "{locale}: {} has no hint", command.id);
            }
        }
    }

    #[test]
    fn what_is_not_there_is_named_with_an_alternative() {
        for locale in ["de", "en"] {
            let texts = Texts::new(locale);
            for id in MISSING.into_iter().chain(MISSING_SLIDES) {
                let key = format!("missing-{id}");
                assert_ne!(texts.get(&key), key, "{locale}");
                assert!(
                    texts.attribute(&key, "instead").is_some(),
                    "{locale}: {key}"
                );
            }
        }
        let german = Texts::new("de");
        assert_eq!(
            missing(&german, "Serienbrief", DocKind::Text),
            ["mail-merge"]
        );
        assert_eq!(
            missing(&Texts::new("en"), "thesaurus", DocKind::Text),
            ["thesaurus"]
        );
        assert!(missing(&german, "fett", DocKind::Text).is_empty());
        assert_eq!(missing(&german, "Morphen", DocKind::Slides), ["morph"]);
    }

    #[test]
    fn word_terms_find_commands() {
        let first = |locale, query| search(&Texts::new(locale), query, DocKind::Text)[0].id;
        assert_eq!(first("de", "Querformat"), "landscape");
        assert_eq!(first("de", "Word-Dokument"), "save-docx");
        assert_eq!(first("de", "fett"), "bold");
        assert_eq!(first("en", "page break"), "page-break");
        assert!(search(&Texts::new("de"), "  ", DocKind::Text).is_empty());
        assert_eq!(
            search(&Texts::new("en"), "new presentation", DocKind::Slides)[0].id,
            "new-presentation"
        );
    }

    #[test]
    fn font_sizes_step_as_in_word() {
        assert_eq!(next_size(11.0, true), 12.0);
        assert_eq!(next_size(12.0, true), 14.0);
        assert_eq!(next_size(11.0, false), 10.0);
        assert_eq!(next_size(72.0, true), 80.0);
        assert_eq!(next_size(8.0, false), 7.0);
    }

    fn key_event(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn exact_shortcuts_reject_extra_shift_and_alt() {
        let mut input = InputState::default();
        input.events = vec![key_event(Key::U, Modifiers::COMMAND | Modifiers::SHIFT)];
        assert!(!consume_exact(&mut input, Modifiers::COMMAND, Key::U));
        assert_eq!(input.events.len(), 1, "an unmatched event stays queued");
        assert!(consume_exact(
            &mut input,
            Modifiers::COMMAND | Modifiers::SHIFT,
            Key::U
        ));
        assert!(input.events.is_empty());

        input.events = vec![key_event(Key::V, Modifiers::COMMAND | Modifiers::ALT)];
        assert!(!consume_exact(&mut input, Modifiers::COMMAND, Key::V));
        assert_eq!(input.events.len(), 1);
    }

    #[test]
    fn only_logical_plus_accepts_the_shift_that_produces_it() {
        let mut input = InputState::default();
        input.events = vec![key_event(Key::Plus, Modifiers::COMMAND | Modifiers::SHIFT)];
        assert!(consume_exact(&mut input, Modifiers::COMMAND, Key::Plus));

        input.events = vec![key_event(
            Key::Period,
            Modifiers::COMMAND | Modifiers::SHIFT,
        )];
        assert!(!consume_exact(&mut input, Modifiers::COMMAND, Key::Period));
        assert!(consume_exact(
            &mut input,
            Modifiers::COMMAND | Modifiers::SHIFT,
            Key::Period
        ));

        input.events = vec![key_event(
            Key::Plus,
            Modifiers::COMMAND | Modifiers::SHIFT | Modifiers::ALT,
        )];
        assert!(!consume_exact(&mut input, Modifiers::COMMAND, Key::Plus));
    }

    #[test]
    fn slides_show_every_key_combination_without_changing_writer() {
        let german = Texts::new("de");
        assert_eq!(
            key_text_for(&german, "save-as", DocKind::Text).as_deref(),
            Some("Strg+Umschalt+S")
        );
        assert_eq!(
            key_text_for(&german, "save-as", DocKind::Slides).as_deref(),
            Some("Strg+Umschalt+S / F12")
        );
        assert_eq!(
            key_text_for(&german, "zoom-in", DocKind::Slides).as_deref(),
            Some("Strg+Plus")
        );
        assert_eq!(
            key_text_for(&german, "formula", DocKind::Slides).as_deref(),
            Some("Alt+=")
        );
        let formula = shortcuts(&german, DocKind::Slides)
            .into_iter()
            .find(|shortcut| shortcut.command.id == "formula")
            .expect("formula shortcut");
        assert_eq!(formula.modifiers, Modifiers::ALT);
        assert_eq!(formula.key, Key::Equals);
    }

    #[test]
    fn more_modifiers_come_first() {
        let shortcuts = shortcuts(&Texts::new("de"), DocKind::Text);
        let place = |id| shortcuts.iter().position(|s| s.command.id == id).unwrap();
        assert!(place("bold") < place("save"));
    }
}
