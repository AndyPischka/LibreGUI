// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The dialog "Format Cells".

use app::Texts;
use app::dialogs::{Answer, Shape, choice, color, field, list, modal, tabs};
use eframe::egui::{self, Ui};
use serde_json::{Map, Value, json};

/// Categories and their formats, written as in English.
const NUMBERS: [(&str, &[&str]); 9] = [
    ("number-general", &["General"]),
    ("category-number", &["0", "0.00", "#,##0", "#,##0.00"]),
    (
        "number-currency",
        &["#,##0 [$€-407]", "#,##0.00 [$€-407]", "[$$-409]#,##0.00"],
    ),
    (
        "number-date",
        &[
            "YYYY-MM-DD",
            "DD.MM.YYYY",
            "MM/DD/YYYY",
            "D. MMMM YYYY",
            "MMM YY",
        ],
    ),
    ("number-time", &["HH:MM", "HH:MM:SS", "[HH]:MM:SS"]),
    ("number-percent", &["0%", "0.00%"]),
    ("category-fraction", &["# ?/?", "# ??/??"]),
    ("number-scientific", &["0.00E+00"]),
    ("number-text", &["@"]),
];

const TABS: [&str; 6] = [
    "tab-number",
    "tab-alignment",
    "tab-font",
    "tab-border",
    "tab-fill",
    "tab-protection",
];

const ACROSS: [(&str, &str); 6] = [
    ("STANDARD", "across-general"),
    ("LEFT", "across-left"),
    ("CENTER", "across-center"),
    ("RIGHT", "across-right"),
    ("BLOCK", "across-justify"),
    ("REPEAT", "across-fill"),
];
/// com.sun.star.table.CellVertJustify2
const DOWN: [(i64, &str); 4] = [
    (0, "down-standard"),
    (1, "down-top"),
    (2, "down-center"),
    (3, "down-bottom"),
];
/// 1/100 mm
const WIDTHS: [(i64, &str); 3] = [(18, "line-thin"), (53, "line-medium"), (88, "line-thick")];

#[derive(Clone, PartialEq)]
struct Values {
    /// `None` keeps what is there.
    code: Option<String>,
    across: &'static str,
    down: i64,
    indent: String,
    angle: String,
    wrap: bool,
    shrink: bool,
    font: String,
    size: String,
    bold: bool,
    italic: bool,
    underline: bool,
    strikeout: bool,
    color: i32,
    fill: i32,
    /// Such as "TBLR"; `None` keeps what is there.
    border: Option<&'static str>,
    line: i64,
    line_color: i32,
    locked: bool,
    formula_hidden: bool,
}

pub struct FormatCells {
    before: Values,
    now: Values,
    pub tab: usize,
    category: usize,
    /// The format of the cells, as their language writes it.
    code: String,
    /// The number of the first cell, to show it as an example.
    text: String,
    fresh: bool,
}

fn number(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse().ok()
}

impl FormatCells {
    /// `read` is the answer of the function "cell".
    pub fn new(read: &Value, tab: usize) -> Self {
        let long = |name: &str| read[name].as_i64().unwrap_or_default();
        let on = |name: &str| read[name].as_bool().unwrap_or_default();
        let across = read["HoriJustify"].as_str().unwrap_or("STANDARD");
        let values = Values {
            code: None,
            across: ACROSS
                .iter()
                .find(|(value, _)| *value == across)
                .map_or("STANDARD", |(value, _)| value),
            down: long("VertJustify").clamp(0, 3),
            indent: (long("ParaIndent") as f64 / 353.0).round().to_string(),
            angle: (long("RotateAngle") / 100).to_string(),
            wrap: on("IsTextWrapped"),
            shrink: on("ShrinkToFit"),
            font: read["CharFontName"].as_str().unwrap_or_default().to_owned(),
            size: read["CharHeight"].as_f64().unwrap_or(11.0).to_string(),
            bold: read["CharWeight"].as_f64().unwrap_or(100.0) > 100.0,
            italic: read["CharPosture"] == "ITALIC",
            underline: long("CharUnderline") != 0,
            strikeout: long("CharStrikeout") != 0,
            color: long("CharColor") as i32,
            fill: long("CellBackColor") as i32,
            border: None,
            line: 18,
            line_color: 0,
            locked: on("Locked"),
            formula_hidden: on("FormulaHidden"),
        };
        Self {
            before: values.clone(),
            now: values,
            tab,
            category: 0,
            code: read["FormatCode"].as_str().unwrap_or_default().to_owned(),
            text: read["Text"].as_str().unwrap_or_default().to_owned(),
            fresh: true,
        }
    }

    /// `false` once it is closed. `out` gets functions of the helper and their
    /// arguments, only for what was changed.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        texts: &Texts,
        fonts: &[String],
        out: &mut Vec<(&'static str, Value)>,
    ) -> bool {
        let mut shape = Shape::new(crate::title(texts, "format-cells"), 520.0);
        shape.ok_enabled = number(&self.now.size).is_some_and(|n| (1.0..=409.0).contains(&n))
            && number(&self.now.angle).is_some_and(|n| (-360.0..=360.0).contains(&n))
            && number(&self.now.indent).is_some_and(|n| (0.0..=250.0).contains(&n));
        let fresh = std::mem::take(&mut self.fresh);
        let answer = modal(ctx, texts, shape, fresh, |ui| {
            tabs(ui, texts, &TABS, &mut self.tab);
            ui.set_min_height(300.0);
            match self.tab {
                0 => self.numbers(ui, texts),
                1 => self.alignment(ui, texts),
                2 => self.font(ui, texts, fonts),
                3 => self.border(ui, texts),
                4 => color(ui, texts, "fill-color", &mut self.now.fill),
                _ => {
                    ui.checkbox(&mut self.now.locked, texts.get("cell-locked"));
                    ui.checkbox(&mut self.now.formula_hidden, texts.get("cell-hidden"));
                    ui.label(texts.get("cell-protection-note"));
                }
            }
        });
        if answer == Some(Answer::Ok) {
            self.apply(out);
        }
        answer.is_none()
    }

    fn numbers(&mut self, ui: &mut Ui, texts: &Texts) {
        ui.label(format!("{} {}", texts.get("example-label"), self.text));
        ui.horizontal_top(|ui| {
            list(ui, egui::Id::unique("categories"), 220.0, 170.0, |ui| {
                ui.vertical(|ui| {
                    for (place, (key, codes)) in NUMBERS.iter().enumerate() {
                        let on = place == self.category;
                        if ui.selectable_label(on, texts.get(key)).clicked() {
                            self.category = place;
                            self.now.code = Some(codes[0].to_owned());
                        }
                    }
                });
            });
            ui.vertical(|ui| {
                for code in NUMBERS[self.category].1 {
                    let on = self.now.code.as_deref() == Some(*code);
                    if ui.selectable_label(on, *code).clicked() {
                        self.now.code = Some((*code).to_owned());
                    }
                }
                ui.add_space(8.0);
                ui.label(texts.with("format-now", "code", &self.code));
            });
        });
    }

    fn alignment(&mut self, ui: &mut Ui, texts: &Texts) {
        let now = &mut self.now;
        choice(ui, texts, "align-across", &mut now.across, &ACROSS);
        choice(ui, texts, "align-down", &mut now.down, &DOWN);
        for (key, value) in [
            ("indent-label", &mut now.indent),
            ("angle-label", &mut now.angle),
        ] {
            let label = ui.label(texts.get(key));
            field(ui, value, 60.0, false).labelled_by(label.id);
        }
        ui.checkbox(&mut now.wrap, texts.get("wrap-text"));
        ui.checkbox(&mut now.shrink, texts.get("shrink-to-fit"));
    }

    fn font(&mut self, ui: &mut Ui, texts: &Texts, fonts: &[String]) {
        let now = &mut self.now;
        ui.horizontal_top(|ui| {
            list(ui, egui::Id::unique("fonts"), 220.0, 220.0, |ui| {
                ui.vertical(|ui| {
                    for font in fonts {
                        let one = ui.selectable_label(*font == now.font, font);
                        if one.clicked() {
                            now.font.clone_from(font);
                        }
                    }
                });
            });
            ui.vertical(|ui| {
                let label = ui.label(texts.get("size-label"));
                field(ui, &mut now.size, 60.0, false).labelled_by(label.id);
                ui.checkbox(&mut now.bold, texts.get("bold"));
                ui.checkbox(&mut now.italic, texts.get("italic"));
                ui.checkbox(&mut now.underline, texts.get("underline"));
                ui.checkbox(&mut now.strikeout, texts.get("strikeout"));
                color(ui, texts, "font-color", &mut now.color);
            });
        });
    }

    fn border(&mut self, ui: &mut Ui, texts: &Texts) {
        let now = &mut self.now;
        choice(ui, texts, "line-label", &mut now.line, &WIDTHS);
        color(ui, texts, "line-color", &mut now.line_color);
        ui.add_space(6.0);
        for (sides, key) in [
            ("", "border-none"),
            ("TBLR", "border-outer"),
            ("HV", "border-inner"),
            ("TBLRHV", "border-all"),
            ("T", "border-top"),
            ("B", "border-bottom"),
            ("L", "border-left"),
            ("R", "border-right"),
        ] {
            ui.radio_value(&mut now.border, Some(sides), texts.get(key));
        }
    }

    fn apply(&self, out: &mut Vec<(&'static str, Value)>) {
        let (old, new) = (&self.before, &self.now);
        if let Some(code) = &new.code {
            out.push(("format_code", json!({"Code": code, "English": true})));
        }
        let mut changed = Map::new();
        let mut set = |differs: bool, name: &str, value: Value| {
            if differs {
                changed.insert(name.to_owned(), value);
            }
        };
        set(old.across != new.across, "HoriJustify", new.across.into());
        set(old.down != new.down, "VertJustify", new.down.into());
        let indent = (number(&new.indent).unwrap_or_default() * 353.0) as i64;
        set(old.indent != new.indent, "ParaIndent", indent.into());
        let angle = (number(&new.angle).unwrap_or_default() * 100.0) as i64;
        let angle = angle.rem_euclid(36000);
        set(old.angle != new.angle, "RotateAngle", angle.into());
        set(old.wrap != new.wrap, "IsTextWrapped", new.wrap.into());
        set(old.shrink != new.shrink, "ShrinkToFit", new.shrink.into());
        set(
            old.font != new.font,
            "CharFontName",
            new.font.clone().into(),
        );
        let size = number(&new.size).unwrap_or(11.0);
        set(old.size != new.size, "CharHeight", size.into());
        let weight = if new.bold { 150.0 } else { 100.0 };
        set(old.bold != new.bold, "CharWeight", weight.into());
        let posture = if new.italic { "ITALIC" } else { "NONE" };
        set(old.italic != new.italic, "CharPosture", posture.into());
        let line = i64::from(new.underline);
        set(old.underline != new.underline, "CharUnderline", line.into());
        let line = i64::from(new.strikeout);
        set(old.strikeout != new.strikeout, "CharStrikeout", line.into());
        set(old.color != new.color, "CharColor", new.color.into());
        set(old.fill != new.fill, "CellBackColor", new.fill.into());
        let protection = (old.locked, old.formula_hidden) != (new.locked, new.formula_hidden);
        set(protection, "Locked", new.locked.into());
        set(protection, "FormulaHidden", new.formula_hidden.into());
        if !changed.is_empty() {
            out.push(("cell_set", changed.into()));
        }
        if let Some(sides) = new.border {
            let (sides, width) = match sides {
                "" => ("TBLRHV", 0),
                sides => (sides, new.line),
            };
            let color = new.line_color.max(0);
            out.push((
                "border",
                json!({"Sides": sides, "Width": width, "Color": color}),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_changed_is_sent() {
        let read = json!({"CharHeight": 11.0, "CharWeight": 100.0, "Locked": true});
        let mut dialog = FormatCells::new(&read, 0);
        let mut out = Vec::new();
        dialog.apply(&mut out);
        assert!(out.is_empty());

        dialog.now.bold = true;
        dialog.now.angle = "-45".into();
        dialog.now.border = Some("");
        dialog.apply(&mut out);
        assert_eq!(
            out,
            [
                (
                    "cell_set",
                    json!({"CharWeight": 150.0, "RotateAngle": 31500})
                ),
                ("border", json!({"Sides": "TBLRHV", "Width": 0, "Color": 0})),
            ]
        );
    }
}
