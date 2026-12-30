// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! PivotTables as Excel has them: "Create PivotTable", and the pane in which
//! the fields are put into the areas of the table. Every change is sent as the
//! whole layout; the helper builds the table anew from it.

use common::forms::{self as dialogs, Answer, Shape, field, named};
use common::i18n::Texts;
use eframe::egui::{self, Sense, Ui};
use serde_json::{Value, json};

use crate::title;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Filters,
    Columns,
    Rows,
    Values,
}

impl Area {
    /// The order of Excel's four boxes, row by row.
    const ALL: [Self; 4] = [Self::Filters, Self::Columns, Self::Rows, Self::Values];

    fn message(self) -> &'static str {
        match self {
            Self::Filters => "pivot-filters",
            Self::Columns => "pivot-columns",
            Self::Rows => "pivot-rows",
            Self::Values => "pivot-values",
        }
    }
}

/// The name of LibreOffice, of the function and of "Sum of ...".
const FUNCTIONS: [(&str, &str, &str); 6] = [
    ("SUM", "pivot-sum", "pivot-sum-of"),
    ("COUNT", "pivot-count", "pivot-count-of"),
    ("AVERAGE", "pivot-average", "pivot-average-of"),
    ("MAX", "pivot-max", "pivot-max-of"),
    ("MIN", "pivot-min", "pivot-min-of"),
    ("PRODUCT", "pivot-product", "pivot-product-of"),
];

/// The texts the helper writes into a table.
pub fn captions(texts: &Texts) -> Value {
    let of: serde_json::Map<_, _> = FUNCTIONS
        .iter()
        .map(|(code, _, of)| ((*code).to_owned(), texts.with(of, "name", "{}").into()))
        .collect();
    json!({
        "Total": texts.get("pivot-total"),
        "Values": texts.get("pivot-values"),
        "Of": of,
    })
}

/// What is dragged or what a menu is about.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// A field of the list.
    Field(String),
    /// A place in an area.
    Entry(Area, usize),
    /// The entry that stands for the values, among the rows or columns.
    Values,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Table {
    pub name: String,
    pub source: String,
    /// The columns of the source, and whether they hold numbers.
    pub fields: Vec<(String, bool)>,
    /// Filters, columns and rows.
    lines: [Vec<String>; 3],
    /// Field and function.
    values: Vec<(String, String)>,
    values_in_rows: bool,
    /// Totals at the foot of the columns and at the end of the rows.
    pub column_grand: bool,
    pub row_grand: bool,
    pub subtotals: bool,
}

impl Table {
    /// From what the function "pivot_read" returns in "Table".
    pub fn read(value: &Value) -> Option<Self> {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
        let on = |key: &str| value[key].as_bool().unwrap_or_default();
        Some(Self {
            name: value["Name"].as_str()?.to_owned(),
            source: text(&value["Source"]),
            fields: list(&value["Fields"])
                .iter()
                .map(|f| (text(&f[0]), f[1].as_bool().unwrap_or_default()))
                .collect(),
            lines: ["Filters", "Columns", "Rows"]
                .map(|area| list(&value[area]).iter().map(text).collect()),
            values: list(&value["Values"])
                .iter()
                .map(|v| (text(&v[0]), text(&v[1])))
                .collect(),
            values_in_rows: on("ValuesInRows"),
            column_grand: on("ColumnGrand"),
            row_grand: on("RowGrand"),
            subtotals: on("Subtotals"),
        })
    }

    /// The arguments for the function "pivot_change".
    pub fn arguments(&self) -> Value {
        let [filters, columns, rows] = &self.lines;
        json!({
            "Name": self.name,
            "Filters": filters,
            "Columns": columns,
            "Rows": rows,
            "Values": self.values,
            "ValuesInRows": self.values_in_rows,
            "ColumnGrand": self.column_grand,
            "RowGrand": self.row_grand,
            "Subtotals": self.subtotals,
        })
    }

    fn numeric(&self, field: &str) -> bool {
        self.fields.iter().any(|(name, n)| name == field && *n)
    }

    fn used(&self, field: &str) -> bool {
        self.lines.iter().flatten().any(|name| name == field)
            || self.values.iter().any(|(name, _)| name == field)
    }

    /// The check box of a field: numbers are summed, the rest makes rows.
    pub fn tick(&mut self, field: &str, on: bool) {
        if !on {
            for line in &mut self.lines {
                line.retain(|name| name != field);
            }
            self.values.retain(|(name, _)| name != field);
        } else if !self.used(field) {
            let area = if self.numeric(field) {
                Area::Values
            } else {
                Area::Rows
            };
            self.put(&Item::Field(field.to_owned()), area, usize::MAX);
        }
    }

    /// Puts `item` before place `at` of `area`.
    pub fn put(&mut self, item: &Item, area: Area, mut at: usize) {
        let (name, mut function) = match item {
            Item::Values => {
                if matches!(area, Area::Rows | Area::Columns) {
                    self.values_in_rows = area == Area::Rows;
                }
                return;
            }
            Item::Field(name) => (name.clone(), None),
            Item::Entry(Area::Values, place) => match self.values.get(*place) {
                Some((name, function)) => (name.clone(), Some(function.clone())),
                None => return,
            },
            Item::Entry(from, place) => match self.lines[*from as usize].get(*place) {
                Some(name) => (name.clone(), None),
                None => return,
            },
        };
        // What moves leaves its old place; a place behind it moves up.
        match *item {
            Item::Entry(Area::Values, place) => {
                self.values.remove(place);
                if area == Area::Values && place < at {
                    at -= 1;
                }
            }
            Item::Entry(from, place) if area == Area::Values => {
                self.lines[from as usize].remove(place);
            }
            _ => {}
        }
        if area == Area::Values {
            let fallback = if self.numeric(&name) { "SUM" } else { "COUNT" };
            let function = function.take().unwrap_or_else(|| fallback.to_owned());
            let at = at.min(self.values.len());
            self.values.insert(at, (name, function));
            return;
        }
        // A field is in only one of filters, columns and rows.
        for (number, line) in self.lines.iter_mut().enumerate() {
            if let Some(place) = line.iter().position(|n| *n == name) {
                line.remove(place);
                if number == area as usize && place < at {
                    at -= 1;
                }
            }
        }
        let line = &mut self.lines[area as usize];
        line.insert(at.min(line.len()), name);
    }

    pub fn remove(&mut self, item: &Item) {
        match item {
            Item::Field(name) => {
                let name = name.clone();
                self.tick(&name, false);
            }
            Item::Entry(Area::Values, place) if *place < self.values.len() => {
                self.values.remove(*place);
            }
            Item::Entry(area, place) if *area != Area::Values => {
                let line = &mut self.lines[*area as usize];
                if *place < line.len() {
                    line.remove(*place);
                }
            }
            _ => {}
        }
    }

    fn length(&self, area: Area) -> usize {
        match area {
            Area::Values => self.values.len(),
            _ => self.lines[area as usize].len(),
        }
    }

    /// What an entry of an area is called.
    fn caption(&self, texts: &Texts, area: Area, place: usize) -> String {
        if area != Area::Values {
            return self.lines[area as usize][place].clone();
        }
        let (name, function) = &self.values[place];
        let known = FUNCTIONS.iter().find(|(code, ..)| code == function);
        let caption = match known {
            Some((.., of)) => texts.with(of, "name", name),
            None => format!("{function}: {name}"),
        };
        // Numbered from the second on, as Excel does.
        let same = |other: &&(String, String)| **other == self.values[place];
        match self.values[..place].iter().filter(same).count() {
            0 => caption,
            earlier => format!("{caption}{}", earlier + 1),
        }
    }
}

/// What happened in the pane.
#[derive(Debug, PartialEq)]
pub enum Done {
    Nothing,
    Changed,
    Close,
}

enum Change {
    Put(Item, Area, usize),
    Remove(Item),
    Function(usize, &'static str),
    Tick(String, bool),
}

pub struct Pane {
    pub table: Table,
    pub search: String,
}

impl Pane {
    pub fn show(&mut self, ui: &mut Ui, texts: &Texts) -> Done {
        let mut change = None;
        let mut close = false;
        ui.horizontal(|ui| {
            ui.heading(texts.get("pivot-pane"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let button = ui.small_button("×");
                named(&button, texts.get("pivot-close"));
                close = button.clicked();
            });
        });
        ui.label(texts.get("pivot-choose-fields"));
        let search = egui::TextEdit::singleline(&mut self.search)
            .hint_text(texts.get("pivot-search"))
            .desired_width(f32::INFINITY);
        named(&ui.add(search), texts.get("pivot-search"));
        self.field_list(ui, &mut change);
        ui.separator();
        ui.label(texts.get("pivot-drag"));
        egui::ScrollArea::vertical()
            .id_salt("pivot-areas")
            .show(ui, |ui| {
                for pair in Area::ALL.chunks(2) {
                    ui.columns(2, |columns| {
                        for (ui, &area) in columns.iter_mut().zip(pair) {
                            self.area(ui, texts, area, &mut change);
                        }
                    });
                }
            });

        let before = self.table.clone();
        match change {
            Some(Change::Put(item, area, at)) => self.table.put(&item, area, at),
            Some(Change::Remove(item)) => self.table.remove(&item),
            Some(Change::Tick(name, on)) => self.table.tick(&name, on),
            Some(Change::Function(place, function)) => {
                if let Some(value) = self.table.values.get_mut(place) {
                    value.1 = function.to_owned();
                }
            }
            None => {}
        }
        match () {
            () if close => Done::Close,
            () if before != self.table => Done::Changed,
            () => Done::Nothing,
        }
    }

    fn field_list(&self, ui: &mut Ui, change: &mut Option<Change>) {
        let wanted = self.search.to_lowercase();
        let height = (ui.available_height() * 0.4).max(60.0);
        // Dragging an entry back here takes it out of the table.
        let (_, dropped) = ui.dnd_drop_zone::<Item, _>(egui::Frame::group(ui.style()), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("pivot-fields")
                .max_height(height)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    for (name, _) in &self.table.fields {
                        if !name.to_lowercase().contains(&wanted) {
                            continue;
                        }
                        let mut on = self.table.used(name);
                        let entry = ui.checkbox(&mut on, name);
                        if entry.changed() {
                            *change = Some(Change::Tick(name.clone(), on));
                        }
                        let drag = entry.interact(Sense::drag());
                        drag.dnd_set_drag_payload(Item::Field(name.clone()));
                    }
                });
        });
        if let Some(item) = dropped
            && !matches!(*item, Item::Field(_) | Item::Values)
        {
            *change = Some(Change::Remove((*item).clone()));
        }
    }

    fn area(&self, ui: &mut Ui, texts: &Texts, area: Area, change: &mut Option<Change>) {
        let title = texts.get(area.message());
        ui.strong(&title);
        let table = &self.table;
        // The values have a place among the rows or columns of their own.
        let values_here = table.values.len() > 1
            && area
                == if table.values_in_rows {
                    Area::Rows
                } else {
                    Area::Columns
                };
        let mut on_entry = false;
        let frame = egui::Frame::group(ui.style()).inner_margin(3.0);
        let (zone, dropped) = ui.dnd_drop_zone::<Item, _>(frame, |ui| {
            ui.set_min_height(54.0);
            ui.set_min_width(ui.available_width());
            for place in 0..table.length(area) {
                let item = Item::Entry(area, place);
                let caption = table.caption(texts, area, place);
                on_entry |= self.entry(ui, texts, &item, &title, &caption, change);
            }
            if values_here {
                let caption = texts.get("pivot-values-entry");
                on_entry |= self.entry(ui, texts, &Item::Values, &title, &caption, change);
            }
        });
        named(&zone.response, title);
        if let Some(item) = dropped
            && !on_entry
        {
            *change = Some(Change::Put((*item).clone(), area, usize::MAX));
        }
    }

    /// One entry of an area, with its menu. `true` if something was dropped on
    /// it.
    fn entry(
        &self,
        ui: &mut Ui,
        texts: &Texts,
        item: &Item,
        area_title: &str,
        caption: &str,
        change: &mut Option<Change>,
    ) -> bool {
        // A button, not a label: screen readers take the name of a label from
        // its text.
        let button = egui::Button::new(caption)
            .truncate()
            .frame(false)
            .sense(Sense::click_and_drag());
        let entry = ui.add(button).on_hover_cursor(egui::CursorIcon::Grab);
        // The same name may stand in the list and in several areas.
        named(&entry, format!("{area_title}: {caption}"));
        entry.dnd_set_drag_payload(item.clone());
        // Clicked like a button, so that no drag is needed.
        // One menu for both buttons of the mouse: two would share their state
        // and close each other.
        let clicked = entry.clicked() || entry.secondary_clicked();
        egui::Popup::menu(&entry)
            .open_memory(clicked.then_some(egui::SetOpenCommand::Toggle))
            .show(|ui| self.menu(ui, texts, item, change));
        let Some(dropped) = entry.dnd_release_payload::<Item>() else {
            return false;
        };
        let target = match item {
            Item::Entry(area, place) => Some((*area, *place)),
            _ => None,
        };
        if let Some((area, place)) = target {
            *change = Some(Change::Put((*dropped).clone(), area, place));
        }
        target.is_some()
    }

    fn menu(&self, ui: &mut Ui, texts: &Texts, item: &Item, change: &mut Option<Change>) {
        let from = match item {
            Item::Entry(area, place) => Some((*area, *place)),
            _ => None,
        };
        if let Some((area, place)) = from {
            let up = egui::Button::new(texts.get("pivot-move-up"));
            if ui.add_enabled(place > 0, up).clicked() {
                *change = Some(Change::Put(item.clone(), area, place - 1));
                ui.close();
            }
            let down = egui::Button::new(texts.get("pivot-move-down"));
            let last = place + 1 >= self.table.length(area);
            if ui.add_enabled(!last, down).clicked() {
                *change = Some(Change::Put(item.clone(), area, place + 2));
                ui.close();
            }
            ui.separator();
        }
        for area in Area::ALL {
            let possible = match item {
                Item::Values => matches!(area, Area::Rows | Area::Columns),
                _ => from.is_none_or(|(own, _)| own != area),
            };
            if possible {
                let name = texts.get(area.message());
                if ui
                    .button(texts.with("pivot-move-to", "area", &name))
                    .clicked()
                {
                    *change = Some(Change::Put(item.clone(), area, usize::MAX));
                    ui.close();
                }
            }
        }
        if from.is_none() {
            return;
        }
        if ui.button(texts.get("pivot-remove")).clicked() {
            *change = Some(Change::Remove(item.clone()));
            ui.close();
        }
        if let Some((Area::Values, place)) = from {
            ui.separator();
            ui.label(texts.get("pivot-summarize"));
            let now = &self.table.values[place].1;
            for (code, name, _) in FUNCTIONS {
                if ui.radio(now == code, texts.get(name)).clicked() {
                    *change = Some(Change::Function(place, code));
                    ui.close();
                }
            }
        }
    }
}

/// "Create PivotTable", and "Change PivotTable Data Source".
pub struct Create {
    source: String,
    new_sheet: bool,
    location: String,
    /// The table whose source is changed.
    change: Option<String>,
    fresh: bool,
}

impl Create {
    pub fn new(source: String, change: Option<String>) -> Self {
        Self {
            source,
            new_sheet: true,
            location: String::new(),
            change,
            fresh: true,
        }
    }

    /// `None` while it is open; then the function and its arguments, if any.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        texts: &Texts,
    ) -> Option<Option<(&'static str, Value)>> {
        let message = match self.change {
            Some(_) => "pivot-source",
            None => "pivot-create",
        };
        let mut shape = Shape::new(title(texts, message), 380.0);
        let complete = self.new_sheet || self.change.is_some() || !self.location.is_empty();
        shape.ok_enabled = complete && !self.source.is_empty();
        let fresh = std::mem::take(&mut self.fresh);
        let answer = dialogs::modal(ctx, texts, shape, fresh, |ui| {
            ui.label(texts.get("pivot-choose-data"));
            ui.label(texts.get("pivot-range"));
            let source = field(ui, &mut self.source, 340.0, fresh);
            named(&source, texts.get("pivot-range"));
            if self.change.is_some() {
                return;
            }
            ui.add_space(8.0);
            ui.label(texts.get("pivot-place"));
            ui.radio_value(&mut self.new_sheet, true, texts.get("pivot-new-sheet"));
            ui.radio_value(&mut self.new_sheet, false, texts.get("pivot-old-sheet"));
            ui.label(texts.get("pivot-location"));
            ui.add_enabled_ui(!self.new_sheet, |ui| {
                let location = field(ui, &mut self.location, 340.0, false);
                named(&location, texts.get("pivot-location"));
            });
        })?;
        if answer != Answer::Ok {
            return Some(None);
        }
        Some(Some(match &self.change {
            Some(name) => ("pivot_change", json!({"Name": name, "Source": self.source})),
            None => (
                "pivot_create",
                json!({"Source": self.source, "NewSheet": self.new_sheet,
                       "Location": self.location}),
            ),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Table {
        Table::read(&json!({
            "Name": "T",
            "Fields": [["Town", false], ["Year", false], ["Sales", true]],
            "Filters": [], "Columns": [], "Rows": [], "Values": [],
        }))
        .unwrap()
    }

    fn field(name: &str) -> Item {
        Item::Field(name.to_owned())
    }

    #[test]
    fn ticking_sums_numbers_and_makes_rows_of_the_rest() {
        let mut table = table();
        table.tick("Town", true);
        table.tick("Sales", true);
        assert_eq!(table.arguments()["Rows"], json!(["Town"]));
        assert_eq!(table.arguments()["Values"], json!([["Sales", "SUM"]]));
        table.tick("Town", false);
        assert_eq!(table.arguments()["Rows"], json!([]));
    }

    #[test]
    fn a_field_is_in_one_line_but_may_also_be_a_value() {
        let mut table = table();
        table.put(&field("Town"), Area::Rows, 0);
        table.put(&field("Year"), Area::Rows, 0);
        assert_eq!(table.arguments()["Rows"], json!(["Year", "Town"]));
        table.put(&field("Town"), Area::Columns, 0);
        table.put(&field("Town"), Area::Values, 0);
        assert_eq!(table.arguments()["Rows"], json!(["Year"]));
        assert_eq!(table.arguments()["Columns"], json!(["Town"]));
        assert_eq!(table.arguments()["Values"], json!([["Town", "COUNT"]]));
    }

    #[test]
    fn entries_change_their_order_and_area() {
        let mut table = table();
        for name in ["Town", "Year"] {
            table.put(&field(name), Area::Rows, usize::MAX);
        }
        // Before the place behind the next one: one down.
        table.put(&Item::Entry(Area::Rows, 0), Area::Rows, 2);
        assert_eq!(table.arguments()["Rows"], json!(["Year", "Town"]));
        table.put(&field("Sales"), Area::Values, 0);
        table.put(&field("Sales"), Area::Values, 1);
        table.values[1].1 = "MAX".to_owned();
        table.put(&Item::Entry(Area::Values, 1), Area::Values, 0);
        assert_eq!(table.values[0].1, "MAX");
        table.put(&Item::Entry(Area::Values, 0), Area::Filters, 0);
        assert_eq!(table.arguments()["Filters"], json!(["Sales"]));
        assert_eq!(table.arguments()["Values"], json!([["Sales", "SUM"]]));
        table.remove(&Item::Entry(Area::Rows, 1));
        assert_eq!(table.arguments()["Rows"], json!(["Year"]));
        table.put(&Item::Values, Area::Rows, 0);
        assert_eq!(table.arguments()["ValuesInRows"], json!(true));
    }
}
