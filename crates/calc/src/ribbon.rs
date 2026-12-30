// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The ribbon, described by the table [`TABS`].

use std::path::PathBuf;

use common::i18n::Texts;
use common::keys::hint;
use common::widgets::{COLORS, Look, button, menu, rgb};
use eframe::egui::{self, Color32, Ui, Vec2, vec2};
use protocol::DocKind;

use crate::Act;
use crate::States;
use crate::commands::{Command, command};

pub struct Tab {
    pub id: &'static str,
    pub groups: &'static [Group],
}

pub struct Group {
    pub id: &'static str,
    /// Next to each other.
    pub columns: &'static [Column],
    /// The command of the small arrow in the corner, or "".
    pub more: &'static str,
}

/// Up to three rows on top of each other.
pub type Column = &'static [&'static [Item]];

pub enum Item {
    /// A large button; alone in its column.
    Big(&'static str),
    /// Icon and name.
    Small(&'static str),
    /// Only the icon.
    Icon(&'static str),
    /// A button with a menu: its message, how it looks, the commands in it.
    Menu(&'static str, Look, &'static [&'static str]),
    FontName,
    FontSize,
    /// The message, the UNO command and its argument for a colour.
    Color(&'static str, &'static str, &'static str),
}

use Item::{Big, Color, FontName, FontSize, Icon, Menu, Small};

#[rustfmt::skip]
pub static TABS: &[Tab] = &[
    Tab { id: "tab-home", groups: &[
        Group { id: "group-clipboard", more: "", columns: &[
            &[&[Menu("paste-menu", Look::Big, &["paste", "paste-values", "paste-transpose"])]],
            &[&[Small("cut")], &[Small("copy")]],
        ]},
        Group { id: "group-font", more: "font-dialog", columns: &[&[
            &[FontName, FontSize, Icon("grow"), Icon("shrink")],
            &[Icon("bold"), Icon("italic"), Icon("underline"),
              Menu("borders", Look::Icon, &["border-bottom", "border-top", "border-left", "border-right",
                "border-none", "border-all", "border-outer", "border-thick"]),
              Menu("font-effects", Look::Icon, &["strike", "superscript", "subscript", "underline-double"]),
              Color("fill-color", ".uno:BackgroundColor", "BackgroundColor.Color"),
              Color("font-color", ".uno:Color", "Color.Color")],
        ]]},
        Group { id: "group-alignment", more: "alignment-dialog", columns: &[
            &[&[Icon("align-top"), Icon("align-middle"), Icon("align-bottom")],
              &[Icon("align-left"), Icon("align-center"), Icon("align-right"), Icon("align-justify"), Icon("indent-less"), Icon("indent-more")]],
            &[&[Small("wrap-text")], &[Small("merge-center")]],
        ]},
        Group { id: "group-number", more: "number-dialog", columns: &[&[
            &[Menu("number-format", Look::Small, &["number-general", "number-thousands", "number-currency",
                "number-date", "number-time", "number-percent", "number-scientific", "number-text", "number-dialog"])],
            &[Icon("number-currency"), Icon("number-percent"), Icon("number-thousands"), Icon("decimals-more"), Icon("decimals-less")],
        ]]},
        Group { id: "group-styles", more: "", columns: &[&[
            &[Menu("condition-menu", Look::Small, &["condition-add", "condition-clear"])],
            &[Menu("styles-menu", Look::Small, &["style-default", "style-good", "style-neutral",
                "style-bad", "style-heading", "style-total"])],
        ]]},
        Group { id: "group-cells", more: "", columns: &[&[
            &[Menu("insert-menu", Look::Small, &["cells-down", "cells-right", "insert-rows", "insert-columns", "insert-sheet"])],
            &[Menu("delete-menu", Look::Small, &["cells-up", "cells-left", "delete-rows", "delete-columns"])],
            &[Menu("format-menu", Look::Small, &["row-height", "row-autofit", "column-width", "column-autofit",
                "hide-rows", "show-rows", "hide-columns", "show-columns", "protect-sheet", "format-cells"])],
        ]]},
        Group { id: "group-editing", more: "", columns: &[&[
            &[Small("autosum")],
            &[Menu("clear-menu", Look::Small, &["clear-all", "clear-formats", "clear-contents", "clear-notes", "clear-direct"])],
            &[Menu("sort-filter-menu", Look::Small, &["sort-ascending", "sort-descending", "filter"])],
        ], &[
            &[Menu("fill-menu", Look::Small, &["fill-down", "fill-right", "fill-up", "fill-left"])],
            &[Menu("find-menu", Look::Small, &["find", "replace", "go-to"])],
        ]]},
    ]},
    Tab { id: "tab-insert", groups: &[
        Group { id: "group-tables", more: "", columns: &[&[&[Big("pivot")]]]},
        Group { id: "group-charts", more: "", columns: &[
            &[&[Big("chart-column")]],
            &[&[Small("chart-line")], &[Small("chart-pie")], &[Small("chart-bar")]],
            &[&[Small("chart-area")], &[Small("chart-scatter")],
              &[Menu("chart-stacked", Look::Small, &["chart-column-stacked", "chart-bar-stacked"])]],
            &[&[Small("chart-doughnut")], &[Small("chart-radar")]],
        ]},
        Group { id: "group-links", more: "", columns: &[&[&[Big("link")]]]},
    ]},
    Tab { id: "tab-page-layout", groups: &[
        Group { id: "group-page-setup", more: "page-setup", columns: &[
            &[&[Menu("orientation", Look::Big, &["portrait", "landscape"])]],
            &[&[Menu("print-area", Look::Big, &["print-area-set", "print-area-clear"])]],
            &[&[Menu("breaks", Look::Big, &["row-break", "column-break", "row-break-delete",
                "column-break-delete", "breaks-reset"])]],
        ]},
        Group { id: "group-fit", more: "", columns: &[
            &[&[Small("fit-page")], &[Small("fit-width")], &[Small("fit-none")]],
        ]},
        Group { id: "group-header", more: "", columns: &[&[&[Big("header-footer")]]]},
        Group { id: "group-sheet-options", more: "", columns: &[&[&[Small("gridlines")]]]},
    ]},
    Tab { id: "tab-formulas", groups: &[
        Group { id: "group-function-library", more: "", columns: &[
            &[&[Big("functions")]],
            &[&[Big("autosum")]],
            &[&[Menu("auto-menu", Look::Small, &["auto-average", "auto-count", "auto-max", "auto-min"])]],
        ]},
        Group { id: "group-names", more: "", columns: &[
            &[&[Big("define-name")]],
            &[&[Small("name-remove")]],
        ]},
        Group { id: "group-auditing", more: "", columns: &[
            &[&[Small("trace-precedents")], &[Small("trace-dependents")], &[Menu("trace-menu", Look::Small, &["trace-remove", "trace-remove-precedents", "trace-remove-dependents"])]],
            &[&[Small("show-formulas")], &[Small("check-errors")]],
        ]},
        Group { id: "group-calculation", more: "", columns: &[&[&[Big("calculate-now")]],
            &[&[Small("calculate-auto")]]]},
    ]},
    Tab { id: "tab-data", groups: &[
        Group { id: "group-sort-filter", more: "", columns: &[
            &[&[Small("sort-ascending")], &[Small("sort-descending")], &[Small("sort-dialog")]],
            &[&[Big("filter")]],
            &[&[Small("filter-remove")]],
        ]},
        Group { id: "group-data-tools", more: "", columns: &[
            &[&[Big("text-to-columns")]],
            &[&[Small("remove-duplicates")], &[Small("validation")]],
        ]},
        Group { id: "group-forecast", more: "", columns: &[&[&[Big("goal-seek")]]]},
        Group { id: "group-outline", more: "", columns: &[&[&[Small("group-rows")], &[Small("ungroup-rows")], &[Menu("subtotals-menu", Look::Small, &["subtotals", "subtotals-remove"])]], &[
            &[Menu("outline-menu", Look::Small, &["outline-auto", "outline-clear"])],
            &[Small("detail-show")],
            &[Small("detail-hide")],
        ]]},
    ]},
    Tab { id: "tab-review", groups: &[
        Group { id: "group-notes", more: "", columns: &[&[&[Big("note")]], &[&[Small("note-delete")]]]},
        Group { id: "group-protect", more: "", columns: &[&[&[Small("protect-sheet")], &[Small("unprotect-sheet")]]]},
    ]},
    Tab { id: "tab-view", groups: &[
        Group { id: "group-show", more: "", columns: &[&[&[Small("formula-bar")], &[Small("gridlines")], &[Small("dark-mode")]],
            &[&[Small("values-highlight")], &[Small("sidebar")]]]},
        Group { id: "group-zoom", more: "", columns: &[&[&[Big("zoom-100")]], &[&[Small("zoom-in")], &[Small("zoom-out")]]]},
        Group { id: "group-window", more: "", columns: &[
            &[&[Menu("freeze-menu", Look::Big, &["freeze-panes", "freeze-row", "freeze-column"])]],
        ]},
    ]},
    // The last two are only there while the cursor is in a PivotTable.
    Tab { id: "tab-pivot-analyze", groups: &[
        Group { id: "group-pivot", more: "", columns: &[
            &[&[Big("pivot-refresh")]],
            &[&[Small("pivot-source")], &[Small("pivot-delete")]],
        ]},
        Group { id: "group-pivot-show", more: "", columns: &[&[&[Big("pivot-fields")]]]},
    ]},
    Tab { id: "tab-pivot-design", groups: &[
        Group { id: "group-pivot-layout", more: "", columns: &[
            &[&[Menu("pivot-subtotals", Look::Big, &["pivot-subtotals-show", "pivot-subtotals-hide"])]],
            &[&[Menu("pivot-grand", Look::Big, &["pivot-grand-off", "pivot-grand-on",
                "pivot-grand-rows", "pivot-grand-columns"])]],
        ]},
    ]},
];

/// The tabs after these belong to a PivotTable.
const ALWAYS: usize = 7;

/// The entries of the menu "File".
pub const FILE: [&str; 9] = [
    "new",
    "open",
    "save",
    "save-as",
    "export-pdf",
    "print",
    "options",
    "extensions",
    "close-document",
];

const SIZES: [&str; 16] = [
    "8", "9", "10", "11", "12", "14", "16", "18", "20", "22", "24", "26", "28", "36", "48", "72",
];

/// The icon of the shared icon font for commands it does not know by name.
fn icon(id: &str) -> &str {
    match id {
        "merge-center" => "merge-cells",
        "fill-color" => "shading",
        "paste-menu" => "paste",
        "align-top" => "cell-top",
        "align-middle" => "cell-middle",
        "align-bottom" => "cell-bottom",
        "indent-less" => "outdent",
        "indent-more" => "indent",
        "autosum" => "table-sum",
        "clear-menu" => "clear-format",
        "sort-filter-menu" | "filter" => "sort",
        "insert-menu" => "rows-above",
        "delete-menu" => "delete-rows",
        "format-menu" => "autofit",
        "note" => "comment",
        "note-delete" => "delete-comments",
        "freeze-menu" => "repeat-header",
        "text-to-columns" => "columns",
        "define-name" => "index-mark",
        "print-area" => "print",
        "gridlines" => "table",
        "wrap-text" => "line-break",
        "number-format" => "word-count",
        "chart-column" => "sort-ascending",
        "remove-duplicates" => "delete-table",
        "validation" => "accept",
        "goal-seek" => "goto",
        "show-formulas" => "formatting-marks",
        "calculate-now" => "update-index",
        "trace-precedents" => "previous-change",
        "trace-dependents" => "next-change",
        "trace-remove" => "reject",
        "fill-menu" => "rows-below",
        "font-effects" => "strikeout",
        "trace-menu" => "reject",
        "condition-menu" => "highlight",
        "header-footer" => "header",
        "sort-dialog" => "sort",
        "subtotals-menu" => "table-sum",
        "find-menu" => "find",
        "name-remove" => "reject",
        "pivot" | "pivot-source" => "table",
        "pivot-refresh" => "update-index",
        "pivot-delete" => "delete-table",
        "pivot-fields" => "columns",
        "pivot-subtotals" | "pivot-grand" => "table-sum",
        "styles-menu" => "style-normal",
        "fit-page" => "one-page",
        "fit-none" => "zoom-100",
        "auto-menu" => "table-sum",
        "formula-bar" => "ruler",
        "functions" => "symbol",
        "paste-values" => "paste-plain",
        "insert-rows" => "rows-above",
        "insert-columns" => "columns-left",
        "clear-contents" => "clear-format",
        "format-cells" => "table-styles-menu",
        "clear-direct" => "clear-format",
        "outline-menu" | "outline-auto" => "multilevel",
        "outline-clear" | "filter-remove" => "reject",
        "detail-show" => "zoom-in",
        "detail-hide" => "zoom-out",
        "calculate-auto" => "update-index",
        "check-errors" => "spelling",
        "values-highlight" => "highlight",
        "chart-stacked" | "chart-column-stacked" => "sort-ascending",
        "chart-bar-stacked" => "chart-bar",
        "group-rows" => "object-group",
        "ungroup-rows" => "object-ungroup",
        // New icons go above this line.
        id => id,
    }
}

/// What is written on a button that has no icon.
fn sign(id: &str) -> Option<&'static str> {
    Some(match id {
        "number-currency" => "€",
        "number-percent" => "%",
        "number-thousands" => "000",
        "decimals-more" => "+,0",
        "decimals-less" => "−,0",
        _ => return None,
    })
}

pub struct Ribbon {
    pub tab: usize,
    /// The tab to return to from those of a PivotTable.
    pub left: usize,
    /// Only the tabs are shown.
    pub hidden: bool,
}

/// What the ribbon needs to draw itself.
pub struct Draw<'a> {
    pub texts: &'a Texts,
    pub states: &'a States,
    pub fonts: &'a [String],
    pub out: &'a mut Vec<Act>,
}

impl Ribbon {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        open: bool,
        pivot: bool,
        recent: &[PathBuf],
        draw: &mut Draw,
    ) {
        let tabs = if pivot { TABS.len() } else { ALWAYS };
        // Back to where it came from once the cursor has left the table.
        if self.tab >= tabs {
            self.tab = std::mem::take(&mut self.left);
        }
        ui.horizontal(|ui| {
            let file = draw.texts.get("tab-file");
            ui.menu_button(file, |ui| {
                for id in FILE {
                    draw.entry(ui, id);
                }
                if recent.is_empty() {
                    return;
                }
                ui.menu_button(draw.texts.get("recent-files"), |ui| {
                    for path in recent {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        let entry = ui.button(name).on_hover_text(path.to_string_lossy());
                        if entry.clicked() {
                            draw.out.push(Act::Open(path.clone()));
                            ui.close();
                        }
                    }
                });
            });
            for (place, tab) in TABS.iter().enumerate().take(tabs) {
                let on = place == self.tab && !self.hidden;
                let tab = ui.selectable_label(on, draw.texts.get(tab.id));
                if tab.double_clicked() {
                    self.hidden ^= true;
                } else if tab.clicked() {
                    if place >= ALWAYS && self.tab < ALWAYS {
                        self.left = self.tab;
                    }
                    self.tab = place;
                    self.hidden = false;
                }
            }
        });
        if self.hidden {
            return;
        }
        ui.separator();
        ui.add_enabled_ui(open, |ui| {
            egui::ScrollArea::horizontal().show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    for group in TABS[self.tab].groups {
                        draw.group(ui, group);
                        ui.separator();
                    }
                });
            });
        });
    }
}

/// Tab and group a command stands in, as message ids.
pub fn place(id: &str) -> (&'static str, &'static str) {
    for tab in TABS {
        for group in tab.groups {
            let items = group.columns.iter().flat_map(|c| c.iter());
            let holds = items.flat_map(|r| r.iter()).any(|item| match item {
                Big(command) | Small(command) | Icon(command) => *command == id,
                Menu(_, _, entries) => entries.contains(&id),
                Color(..) | FontName | FontSize => false,
            });
            if holds {
                return (tab.id, group.id);
            }
        }
    }
    let file = if FILE.contains(&id) { "tab-file" } else { "" };
    (file, "")
}

/// The groups of the Start tab that the Properties deck of the sidebar shows.
const PROPERTIES: [&str; 3] = ["group-font", "group-alignment", "group-number"];

impl Draw<'_> {
    /// The Properties deck: the format of cells, one group below the other.
    pub fn properties(&mut self, ui: &mut Ui) {
        for group in TABS[0].groups {
            if !PROPERTIES.contains(&group.id) {
                continue;
            }
            egui::CollapsingHeader::new(self.texts.get(group.id))
                .id_salt(group.id)
                .default_open(true)
                .show(ui, |ui| {
                    for row in group.columns.iter().flat_map(|column| column.iter()) {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for item in *row {
                                self.item(ui, item);
                            }
                        });
                    }
                    self.more(ui, group);
                });
        }
    }

    /// The small button that opens the dialog of a group.
    fn more(&mut self, ui: &mut Ui, group: &Group) {
        if group.more.is_empty() {
            return;
        }
        let more = ui.small_button("…");
        let more = more.on_hover_text(hint(self.texts, group.more));
        if more.clicked() {
            self.out.push(Act::Run(command(group.more)));
        }
    }

    fn group(&mut self, ui: &mut Ui, group: &Group) {
        ui.push_id(group.id, |ui| {
            ui.vertical(|ui| {
                let columns = ui.horizontal_top(|ui| {
                    ui.set_min_height(76.0);
                    for column in group.columns {
                        ui.vertical(|ui| {
                            for row in *column {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    for item in *row {
                                        self.item(ui, item);
                                    }
                                });
                            }
                        });
                    }
                });
                self.caption(ui, group, columns.response.rect.width());
            });
        });
    }

    /// The name of a group in the middle below it, the button for its dialog
    /// in the corner.
    fn caption(&mut self, ui: &mut Ui, group: &Group, width: f32) {
        const CORNER: f32 = 22.0;
        let name = self.texts.get(group.id);
        let font = egui::TextStyle::Small.resolve(ui.style());
        let color = ui.visuals().weak_text_color();
        let text = ui.painter().layout_no_wrap(name.clone(), font, color);
        // The corner counts on both sides, so that the name stays in the middle.
        let width = width.max(text.size().x + 2.0 * CORNER);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 18.0), egui::Sense::hover());
        ui.put(
            rect,
            egui::Label::new(egui::RichText::new(name).small().weak()),
        );
        let corner = egui::Rect::from_min_max(rect.right_top() - egui::vec2(CORNER, 0.0), rect.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(corner), |ui| {
            self.more(ui, group);
        });
    }

    fn item(&mut self, ui: &mut Ui, item: &Item) {
        match *item {
            Big(id) => self.command(ui, Look::Big, id),
            Small(id) => self.command(ui, Look::Small, id),
            Icon(id) => self.command(ui, Look::Icon, id),
            Menu(id, look, entries) => {
                let name = self.texts.get(id);
                menu(ui, self.texts, look, icon(id), &name, |ui| {
                    for entry in entries {
                        self.entry(ui, entry);
                    }
                });
            }
            FontName => {
                let current = self.states.value("CharFontName").to_owned();
                let combo = egui::ComboBox::from_id_salt("font-name")
                    .selected_text(&current)
                    .width(130.0)
                    .show_ui(ui, |ui| {
                        for font in self.fonts {
                            if ui.selectable_label(*font == current, font).clicked() {
                                self.out.push(Act::uno(
                                    ".uno:CharFontName",
                                    &[("CharFontName.FamilyName", "string", font.as_str().into())],
                                ));
                            }
                        }
                    });
                common::forms::named(&combo.response, self.texts.get("font-label"));
            }
            FontSize => {
                let current = self.states.value("FontHeight").to_owned();
                let combo = egui::ComboBox::from_id_salt("font-size")
                    .selected_text(&current)
                    .width(48.0)
                    .show_ui(ui, |ui| {
                        for size in SIZES {
                            if ui.selectable_label(size == current, size).clicked() {
                                self.out.push(Act::font_size(size));
                            }
                        }
                    });
                common::forms::named(&combo.response, self.texts.get("size-label"));
            }
            Color(id, name, argument) => self.colors(ui, id, name, argument),
        }
    }

    fn command(&mut self, ui: &mut Ui, look: Look, id: &'static str) {
        let command = command(id);
        let name = self.texts.get(id);
        ui.add_enabled_ui(self.is_possible(command), |ui| {
            let on = self.is_on(command);
            let button = button(ui, self.texts, look, icon(id), &name, on);
            if let Some(sign) = sign(id) {
                let font = egui::FontId::proportional(13.0);
                let color = ui.visuals().text_color();
                let center = button.rect.center();
                ui.painter()
                    .text(center, egui::Align2::CENTER_CENTER, sign, font, color);
            }
            if button.on_hover_text(hint(self.texts, id)).clicked() {
                self.out.push(Act::Run(command));
            }
        });
    }

    /// An entry of the menu of a right click on cells.
    pub fn context_entry(&mut self, ui: &mut Ui, id: &'static str) {
        let command = command(id);
        let keys = common::keys::key_text_for(self.texts, id, DocKind::Text);
        let name = self.texts.get(id);
        let entry = (icon(id), name.as_str());
        let (on, possible) = (self.is_on(command), self.is_possible(command));
        if common::icons::menu_entry(ui, self.texts, entry, keys, on, possible).clicked() {
            self.out.push(Act::Run(command));
            ui.close();
        }
    }

    pub fn entry(&mut self, ui: &mut Ui, id: &'static str) {
        let command = command(id);
        let keys = common::keys::key_text_for(self.texts, id, DocKind::Text).unwrap_or_default();
        let entry = egui::Button::new(self.texts.get(id))
            .shortcut_text(keys)
            .selected(self.is_on(command));
        if ui.add_enabled(self.is_possible(command), entry).clicked() {
            self.out.push(Act::Run(command));
            ui.close();
        }
    }

    fn colors(&mut self, ui: &mut Ui, id: &str, name: &'static str, argument: &'static str) {
        let label = self.texts.get(id);
        menu(ui, self.texts, Look::Icon, icon(id), &label, |ui| {
            let mut chosen = None;
            if ui.button(self.texts.get("color-automatic")).clicked() {
                chosen = Some(-1);
            }
            egui::Grid::new(id).spacing(vec2(2.0, 2.0)).show(ui, |ui| {
                for (place, color) in COLORS.into_iter().enumerate() {
                    let swatch = egui::Button::new("")
                        .fill(rgb(color))
                        .stroke(egui::Stroke::new(1.0, Color32::from_gray(128)))
                        .min_size(Vec2::splat(18.0));
                    let swatch = ui.add(swatch);
                    common::forms::named(&swatch, format!("#{color:06x}"));
                    if swatch.clicked() {
                        chosen = Some(color);
                    }
                    if place % 8 == 7 {
                        ui.end_row();
                    }
                }
            });
            if let Some(color) = chosen {
                self.out
                    .push(Act::uno(name, &[(argument, "long", color.into())]));
                ui.close();
            }
        });
    }

    fn is_on(&self, command: &Command) -> bool {
        // The alignment is reported under other names than it is set.
        let name = match command.id {
            "align-left" => "AlignLeft",
            "align-center" => "AlignHorizontalCenter",
            "align-right" => "AlignRight",
            _ => command.state_name().unwrap_or_default(),
        };
        self.states.value(name) == "true"
    }

    fn is_possible(&self, command: &Command) -> bool {
        let name = command.state_name().unwrap_or_default();
        self.states.value(name) != "disabled"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_in_the_ribbon_exists() {
        let texts = crate::texts("de");
        let named = |id: &str| assert_ne!(texts.get(id), id, "no message {id}");
        for tab in TABS {
            named(tab.id);
            for group in tab.groups {
                named(group.id);
                if !group.more.is_empty() {
                    command(group.more);
                }
                for item in group
                    .columns
                    .iter()
                    .flat_map(|c| c.iter())
                    .flat_map(|r| r.iter())
                {
                    match item {
                        Big(id) | Small(id) | Icon(id) => {
                            command(id);
                        }
                        Menu(id, _, entries) => {
                            named(id);
                            for id in *entries {
                                command(id);
                            }
                        }
                        Color(id, ..) => named(id),
                        FontName | FontSize => {}
                    }
                }
            }
        }
        for command in crate::commands::COMMANDS {
            named(command.id);
        }
    }
}
