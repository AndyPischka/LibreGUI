// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Every command, once. Ribbon, keyboard and menus read this table. The name
//! is the message with the command's id in `locales/`, the keys are its
//! attribute `.keys`, the explanation its attribute `.hint`.

use common::i18n::Texts;
use common::keys::parse;
use common::palette::{Found, rank};
use eframe::egui::{Key, Modifiers};

use crate::forms::{self, Form};

/// What a command does.
#[derive(Clone, Copy)]
pub enum Run {
    /// A UNO command without arguments. Only commands that open no dialog.
    Uno(&'static str),
    /// A UNO command with LibreOfficeKit's JSON arguments.
    UnoWith(&'static str, &'static str),
    /// A function of `helper/libregui_calc.py` with its arguments as JSON.
    Ask(&'static str, &'static str),
    /// Opens one of the dialogs described in `forms.rs`.
    Form(&'static Form),
    /// What the window does itself.
    Own(Own),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Own {
    New,
    Open,
    Save,
    SaveAs,
    ExportPdf,
    /// A PDF, opened in the program the system has for it.
    Print,
    Close,
    Cut,
    Copy,
    Paste,
    PasteValues,
    Options,
    /// Shows or hides the sidebar.
    Sidebar,
    /// The Extension Manager.
    Extensions,
    /// "Format Cells" with this tab in front.
    FormatCells(usize),
    FontStep {
        up: bool,
    },
    ZoomIn,
    ZoomOut,
    Zoom100,
    InsertSheet,
    NextSheet,
    PreviousSheet,
    FormulaBar,
    DarkMode,
    /// Puts the cursor into the command search.
    CommandSearch,
    Functions,
    /// A chart of the kind the helper knows, such as "column".
    Chart(&'static str),
    StackedChart(&'static str),
    PivotCreate,
    PivotRefresh,
    PivotDelete,
    PivotSource,
    PivotFields,
    /// Grand totals of rows and of columns.
    PivotGrand(bool, bool),
    PivotSubtotals(bool),
}

pub struct Command {
    pub id: &'static str,
    pub run: Run,
}

const fn c(id: &'static str, run: Run) -> Command {
    Command { id, run }
}

/// `.uno:InsertContents` for the values of what was copied here.
pub const PASTE_VALUES: &str = r#"{"Flags":{"type":"string","value":"SVD"},"FormulaCommand":{"type":"unsigned short","value":0},"SkipEmptyCells":{"type":"boolean","value":false},"Transpose":{"type":"boolean","value":false},"AsLink":{"type":"boolean","value":false},"MoveMode":{"type":"unsigned short","value":4}}"#;

use Own as O;
use Run::{Ask, Form as Dialog, Own as Do, Uno, UnoWith};

#[rustfmt::skip]
pub static COMMANDS: &[Command] = &[
    // File
    c("new", Do(O::New)),
    c("open", Do(O::Open)),
    c("save", Do(O::Save)),
    c("save-as", Do(O::SaveAs)),
    c("export-pdf", Do(O::ExportPdf)),
    c("close-document", Do(O::Close)),
    c("options", Do(O::Options)),
    c("extensions", Do(O::Extensions)),
    c("sidebar", Do(O::Sidebar)),
    // Home: clipboard
    c("paste", Do(O::Paste)),
    c("cut", Do(O::Cut)),
    c("copy", Do(O::Copy)),
    c("undo", Uno(".uno:Undo")),
    c("redo", Uno(".uno:Redo")),
    c("paste-values", Do(O::PasteValues)),
    c("paste-transpose", UnoWith(".uno:InsertContents", r#"{"Flags":{"type":"string","value":"A"},"FormulaCommand":{"type":"unsigned short","value":0},"SkipEmptyCells":{"type":"boolean","value":false},"Transpose":{"type":"boolean","value":true},"AsLink":{"type":"boolean","value":false},"MoveMode":{"type":"unsigned short","value":4}}"#)),
    // Home: font
    c("bold", Uno(".uno:Bold")),
    c("italic", Uno(".uno:Italic")),
    c("underline", Uno(".uno:Underline")),
    c("grow", Do(O::FontStep { up: true })),
    c("shrink", Do(O::FontStep { up: false })),
    c("font-dialog", Do(O::FormatCells(2))),
    c("border-bottom", Ask("border", r#"{"Sides":"B","Width":18}"#)),
    c("border-top", Ask("border", r#"{"Sides":"T","Width":18}"#)),
    c("border-left", Ask("border", r#"{"Sides":"L","Width":18}"#)),
    c("border-right", Ask("border", r#"{"Sides":"R","Width":18}"#)),
    c("border-all", Ask("border", r#"{"Sides":"TBLRHV","Width":18}"#)),
    c("border-outer", Ask("border", r#"{"Sides":"TBLR","Width":18}"#)),
    c("border-thick", Ask("border", r#"{"Sides":"TBLR","Width":71}"#)),
    c("border-none", Ask("border", r#"{"Sides":"TBLRHV","Width":0}"#)),
    // Home: alignment
    c("align-top", Uno(".uno:AlignTop")),
    c("align-middle", Uno(".uno:AlignVCenter")),
    c("align-bottom", Uno(".uno:AlignBottom")),
    c("align-left", Uno(".uno:CommonAlignLeft")),
    c("align-center", Uno(".uno:CommonAlignHorizontalCenter")),
    c("align-right", Uno(".uno:CommonAlignRight")),
    c("indent-less", Uno(".uno:DecrementIndent")),
    c("indent-more", Uno(".uno:IncrementIndent")),
    c("wrap-text", Uno(".uno:WrapText")),
    c("merge-center", Uno(".uno:ToggleMergeCells")),
    c("alignment-dialog", Do(O::FormatCells(1))),
    // Home: number
    c("number-general", Ask("format_code", r#"{"Code":"General","English":true}"#)),
    c("number-currency", Uno(".uno:NumberFormatCurrency")),
    c("number-percent", Uno(".uno:NumberFormatPercent")),
    c("number-thousands", Ask("format_code", r##"{"Code":"#,##0.00","English":true}"##)),
    c("number-date", Uno(".uno:NumberFormatDate")),
    c("number-time", Uno(".uno:NumberFormatTime")),
    c("number-scientific", Uno(".uno:NumberFormatScientific")),
    c("number-text", Ask("format_code", r#"{"Code":"@","English":true}"#)),
    c("decimals-more", Uno(".uno:NumberFormatIncDecimals")),
    c("decimals-less", Uno(".uno:NumberFormatDecDecimals")),
    c("number-dialog", Do(O::FormatCells(0))),
    // Home: cells
    c("insert-rows", Uno(".uno:InsertRowsBefore")),
    c("insert-columns", Uno(".uno:InsertColumnsBefore")),
    c("insert-sheet", Do(O::InsertSheet)),
    c("delete-rows", Uno(".uno:DeleteRows")),
    c("delete-columns", Uno(".uno:DeleteColumns")),
    c("row-height", Dialog(&forms::ROW_HEIGHT)),
    c("column-width", Dialog(&forms::COLUMN_WIDTH)),
    c("row-autofit", Ask("size", r#"{"Height":0}"#)),
    c("column-autofit", Ask("size", r#"{"Width":0}"#)),
    c("hide-rows", Uno(".uno:HideRow")),
    c("show-rows", Uno(".uno:ShowRow")),
    c("hide-columns", Uno(".uno:HideColumn")),
    c("show-columns", Uno(".uno:ShowColumn")),
    c("format-cells", Do(O::FormatCells(0))),
    // Home: editing
    c("autosum", Uno(".uno:AutoSum")),
    c("clear-all", Ask("clear", r#"{"Flags":1023}"#)),
    c("clear-formats", Ask("clear", r#"{"Flags":96}"#)),
    c("clear-contents", Ask("clear", r#"{"Flags":23}"#)),
    c("clear-notes", Ask("clear", r#"{"Flags":8}"#)),
    c("select-all", Uno(".uno:SelectAll")),
    c("go-to", Dialog(&forms::GO_TO)),
    // Insert
    c("chart-column", Do(O::Chart("column"))),
    c("chart-bar", Do(O::Chart("bar"))),
    c("chart-line", Do(O::Chart("line"))),
    c("chart-pie", Do(O::Chart("pie"))),
    c("chart-area", Do(O::Chart("area"))),
    c("chart-scatter", Do(O::Chart("scatter"))),
    // Page layout
    c("portrait", Ask("page_turn", r#"{"Landscape":false}"#)),
    c("landscape", Ask("page_turn", r#"{"Landscape":true}"#)),
    c("print-area-set", Ask("print_area", r#"{"On":true}"#)),
    c("print-area-clear", Ask("print_area", r#"{"On":false}"#)),
    c("page-setup", Dialog(&forms::PAGE)),
    // Formulas
    c("define-name", Dialog(&forms::NAME)),
    c("show-formulas", Uno(".uno:ToggleFormula")),
    c("trace-precedents", Uno(".uno:ShowPrecedents")),
    c("trace-dependents", Uno(".uno:ShowDependents")),
    c("trace-remove", Uno(".uno:ClearArrows")),
    c("calculate-now", Uno(".uno:CalculateHard")),
    // Data
    c("sort-ascending", Uno(".uno:SortAscending")),
    c("sort-descending", Uno(".uno:SortDescending")),
    c("filter", Ask("filter_toggle", "{}")),
    c("text-to-columns", Dialog(&forms::SPLIT)),
    c("remove-duplicates", Dialog(&forms::DUPLICATES)),
    c("validation", Dialog(&forms::VALIDATION)),
    c("goal-seek", Dialog(&forms::GOAL_SEEK)),
    c("group-rows", UnoWith(".uno:Group", r#"{"RowOrCol":{"type":"string","value":"R"}}"#)),
    c("ungroup-rows", UnoWith(".uno:Ungroup", r#"{"RowOrCol":{"type":"string","value":"R"}}"#)),
    // Review
    c("note", Dialog(&forms::NOTE)),
    c("note-delete", Uno(".uno:DeleteNote")),
    c("protect-sheet", Dialog(&forms::PROTECT)),
    c("unprotect-sheet", Dialog(&forms::UNPROTECT)),
    // View
    c("gridlines", Uno(".uno:ToggleSheetGrid")),
    c("formula-bar", Do(O::FormulaBar)),
    c("freeze-panes", Uno(".uno:FreezePanes")),
    c("freeze-row", Uno(".uno:FreezePanesRow")),
    c("freeze-column", Uno(".uno:FreezePanesColumn")),
    c("zoom-in", Do(O::ZoomIn)),
    c("zoom-out", Do(O::ZoomOut)),
    c("zoom-100", Do(O::Zoom100)),
    // Sheets
    c("next-sheet", Do(O::NextSheet)),
    c("previous-sheet", Do(O::PreviousSheet)),
    c("fill-down", Uno(".uno:FillDown")),
    c("fill-right", Uno(".uno:FillRight")),
    c("fill-up", Uno(".uno:FillUp")),
    c("fill-left", Uno(".uno:FillLeft")),
    c("cells-down", Uno(".uno:InsertCellsDown")),
    c("cells-right", Uno(".uno:InsertCellsRight")),
    c("cells-up", Ask("cells_remove", r#"{"Mode":"UP"}"#)),
    c("cells-left", Ask("cells_remove", r#"{"Mode":"LEFT"}"#)),
    c("strike", Uno(".uno:Strikeout")),
    c("superscript", Uno(".uno:SuperScript")),
    c("subscript", Uno(".uno:SubScript")),
    c("underline-double", Uno(".uno:UnderlineDouble")),
    c("trace-remove-precedents", Uno(".uno:ClearArrowPrecedents")),
    c("trace-remove-dependents", Uno(".uno:ClearArrowDependents")),
    c("row-break", Uno(".uno:InsertRowBreak")),
    c("column-break", Uno(".uno:InsertColumnBreak")),
    c("row-break-delete", Uno(".uno:DeleteRowbreak")),
    c("column-break-delete", Uno(".uno:DeleteColumnbreak")),
    c("breaks-reset", Uno(".uno:DeleteAllBreaks")),
    c("condition-add", Dialog(&forms::CONDITION)),
    c("condition-clear", Ask("condition_clear", "{}")),
    c("header-footer", Dialog(&forms::HEADER)),
    c("sort-dialog", Dialog(&forms::SORT)),
    c("subtotals", Dialog(&forms::SUBTOTALS)),
    c("subtotals-remove", Ask("subtotals_remove", "{}")),
    c("find", Dialog(&forms::FIND)),
    c("replace", Dialog(&forms::REPLACE)),
    c("name-remove", Dialog(&forms::NAME_REMOVE)),
    c("chart-doughnut", Do(O::Chart("doughnut"))),
    c("chart-radar", Do(O::Chart("radar"))),
    c("pivot", Do(O::PivotCreate)),
    c("pivot-refresh", Do(O::PivotRefresh)),
    c("pivot-delete", Do(O::PivotDelete)),
    c("pivot-source", Do(O::PivotSource)),
    c("pivot-fields", Do(O::PivotFields)),
    c("pivot-grand-on", Do(O::PivotGrand(true, true))),
    c("pivot-grand-off", Do(O::PivotGrand(false, false))),
    c("pivot-grand-rows", Do(O::PivotGrand(true, false))),
    c("pivot-grand-columns", Do(O::PivotGrand(false, true))),
    c("pivot-subtotals-show", Do(O::PivotSubtotals(true))),
    c("pivot-subtotals-hide", Do(O::PivotSubtotals(false))),
    c("style-default", Ask("style_apply", r#"{"Style":"Default"}"#)),
    c("style-good", Ask("style_apply", r#"{"Style":"Good"}"#)),
    c("style-neutral", Ask("style_apply", r#"{"Style":"Neutral"}"#)),
    c("style-bad", Ask("style_apply", r#"{"Style":"Bad"}"#)),
    c("style-heading", Ask("style_apply", r#"{"Style":"Heading 1"}"#)),
    c("style-total", Ask("style_apply", r#"{"Style":"Result"}"#)),
    c("fit-page", Ask("page", r#"{"ScaleToPagesX":1,"ScaleToPagesY":1}"#)),
    c("fit-width", Ask("page", r#"{"ScaleToPagesX":1,"ScaleToPagesY":0}"#)),
    c("fit-none", Ask("page", r#"{"PageScale":100}"#)),
    c("auto-average", Ask("auto_function", r#"{"Function":"AVERAGE"}"#)),
    c("auto-count", Ask("auto_function", r#"{"Function":"COUNT"}"#)),
    c("auto-max", Ask("auto_function", r#"{"Function":"MAX"}"#)),
    c("auto-min", Ask("auto_function", r#"{"Function":"MIN"}"#)),
    c("link", Dialog(&forms::LINK)),
    c("dark-mode", Do(O::DarkMode)),
    c("functions", Do(O::Functions)),
    c("align-justify", Uno(".uno:CommonAlignJustified")),
    c("clear-direct", Uno(".uno:ResetAttributes")),
    c("outline-auto", Uno(".uno:AutoOutline")),
    c("outline-clear", Uno(".uno:ClearOutline")),
    c("detail-show", Uno(".uno:ShowDetail")),
    c("detail-hide", Uno(".uno:HideDetail")),
    c("filter-remove", Uno(".uno:DataFilterRemoveFilter")),
    c("date-now", Uno(".uno:InsertCurrentDate")),
    c("time-now", Uno(".uno:InsertCurrentTime")),
    c("calculate-auto", Uno(".uno:AutomaticCalculation")),
    c("check-errors", Uno(".uno:ShowErrors")),
    c("select-row", Uno(".uno:SelectRow")),
    c("select-column", Uno(".uno:SelectColumn")),
    c("values-highlight", Uno(".uno:ViewValueHighlighting")),
    c("chart-column-stacked", Do(O::StackedChart("column"))),
    c("chart-bar-stacked", Do(O::StackedChart("bar"))),
    c("print", Do(O::Print)),
    c("command-search", Do(O::CommandSearch)),
    // New commands go above this line.
];

pub fn command(id: &str) -> &'static Command {
    COMMANDS
        .iter()
        .find(|command| command.id == id)
        .unwrap_or_else(|| panic!("unknown command {id}"))
}

/// The commands the search field offers for `query`, the best first.
pub fn search(texts: &Texts, query: &str) -> Vec<Found> {
    let mut found: Vec<_> = COMMANDS
        .iter()
        .filter(|command| command.id != "command-search")
        .filter_map(|command| Some((rank(texts, command.id, query)?, command.id)))
        .collect();
    found.sort_by_key(|(rank, _)| *rank);
    let found = found.into_iter().map(|(_, id)| Found {
        id,
        place: crate::ribbon::place(id),
    });
    found.collect()
}

impl Command {
    /// The name under which LibreOffice reports whether it is on or possible.
    pub fn state_name(&self) -> Option<&'static str> {
        match self.run {
            Uno(name) => name.strip_prefix(".uno:"),
            _ => None,
        }
    }
}

/// Keys that reach the sheet by themselves; here they are only shown.
const TYPED: [&str; 6] = ["paste", "cut", "copy", "undo", "redo", "select-all"];

/// The shortcuts of a language, those with more modifiers first: egui lets
/// Ctrl+S match Ctrl+Shift+S too.
pub fn shortcuts(texts: &Texts) -> Vec<(Modifiers, Key, &'static Command)> {
    let mut all = Vec::new();
    for command in COMMANDS.iter().filter(|c| !TYPED.contains(&c.id)) {
        let keys = texts.attribute(command.id, "keys").unwrap_or_default();
        for keys in keys.split_whitespace() {
            if let Some((modifiers, key)) = parse(keys) {
                all.push((modifiers, key, command));
            }
        }
    }
    let held = |m: &Modifiers| [m.command, m.shift, m.alt].iter().filter(|&&h| h).count();
    all.sort_by_key(|(modifiers, ..)| std::cmp::Reverse(held(modifiers)));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_keys_are_unique() {
        for language in ["de", "en"] {
            let mut ids: Vec<_> = COMMANDS.iter().map(|c| c.id).collect();
            ids.sort();
            let count = ids.len();
            ids.dedup();
            assert_eq!(ids.len(), count);
            let keys = shortcuts(&crate::texts(language));
            for (i, a) in keys.iter().enumerate() {
                for b in &keys[..i] {
                    let same = (a.0, a.1) == (b.0, b.1);
                    assert!(!same, "{language}: {} and {}", a.2.id, b.2.id);
                }
            }
        }
    }

    #[test]
    fn arguments_are_json() {
        for command in COMMANDS {
            if let Ask(_, json) | UnoWith(_, json) = command.run {
                let json: Result<serde_json::Value, _> = serde_json::from_str(json);
                assert!(json.is_ok_and(|j| j.is_object()), "{}", command.id);
            }
        }
    }
}
