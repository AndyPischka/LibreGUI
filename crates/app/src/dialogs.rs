// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Our own dialogs. LibreOffice's cannot be shown, so these send the commands.

use eframe::egui::{self, Vec2};
use serde::Deserialize;

use crate::commands::Cmd;
use crate::i18n::Texts;
use crate::ribbon::{COLORS, rgb};

/// The formatting at the cursor, from the helper extension. Lengths are in
/// 1/100 mm.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Info {
    pub para_left_margin: i32,
    pub para_right_margin: i32,
    pub para_first_line_indent: i32,
    pub para_top_margin: i32,
    pub para_bottom_margin: i32,
    pub para_adjust: i32,
    pub line_spacing: i32,
    pub para_style_name: String,
    pub char_font_name: String,
    pub char_height: f32,
    pub char_weight: f32,
    pub char_posture: String,
    pub char_underline: i32,
    pub char_strikeout: i32,
    pub char_color: i32,
    pub char_escapement: i32,
    pub left_margin: i32,
    pub right_margin: i32,
    /// Of the page.
    pub width: i32,
    pub top_margin: i32,
    pub bottom_margin: i32,
    pub selection: String,
}

/// The languages offered for spelling, by LibreOffice's names.
const LANGUAGES: [(&str, &str); 9] = [
    ("German (Germany)", "language-german"),
    ("German (Austria)", "language-austrian"),
    ("German (Switzerland)", "language-swiss"),
    ("English (USA)", "language-english-us"),
    ("English (UK)", "language-english-uk"),
    ("French (France)", "language-french"),
    ("Spanish (Spain)", "language-spanish"),
    ("Italian (Italy)", "language-italian"),
    ("LANGUAGE_NONE", "language-none"),
];

/// Which dialog waits for [`Info`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Font,
    Paragraph,
    Margins,
    Link,
}

#[derive(Clone, PartialEq)]
pub struct Font {
    name: String,
    size: f32,
    bold: bool,
    italic: bool,
    underline: bool,
    strikeout: bool,
    superscript: bool,
    subscript: bool,
    color: i32,
}

#[derive(Clone, PartialEq)]
pub struct Paragraph {
    adjust: i32,
    left: i32,
    right: i32,
    first: i32,
    above: i32,
    below: i32,
    spacing: i32,
}

pub enum Dialog {
    Font {
        before: Font,
        now: Font,
    },
    Paragraph {
        before: Paragraph,
        now: Paragraph,
    },
    /// Top, bottom, left, right.
    Margins([i32; 4]),
    Link {
        text: String,
        address: String,
    },
    Language {
        chosen: &'static str,
        /// Text is selected; otherwise the paragraph is meant.
        selection: bool,
        whole_document: bool,
    },
    /// The name for comments and changes.
    Author(String),
}

impl Dialog {
    /// `current` is LibreOffice's name of the language at the cursor.
    pub fn language(current: &str, selection: bool) -> Self {
        let chosen = LANGUAGES
            .iter()
            .map(|&(name, _)| name)
            .find(|&name| name == current)
            .unwrap_or(LANGUAGES[0].0);
        Self::Language {
            chosen,
            selection,
            whole_document: false,
        }
    }

    pub fn new(kind: Kind, info: &Info) -> Self {
        match kind {
            Kind::Font => {
                let font = Font {
                    name: info.char_font_name.clone(),
                    size: info.char_height,
                    bold: info.char_weight > 100.0,
                    italic: info.char_posture == "ITALIC",
                    underline: info.char_underline != 0,
                    strikeout: info.char_strikeout != 0,
                    superscript: info.char_escapement > 0,
                    subscript: info.char_escapement < 0,
                    color: info.char_color,
                };
                Self::Font {
                    before: font.clone(),
                    now: font,
                }
            }
            Kind::Paragraph => {
                let paragraph = Paragraph {
                    adjust: info.para_adjust,
                    left: info.para_left_margin,
                    right: info.para_right_margin,
                    first: info.para_first_line_indent,
                    above: info.para_top_margin,
                    below: info.para_bottom_margin,
                    spacing: info.line_spacing,
                };
                Self::Paragraph {
                    before: paragraph.clone(),
                    now: paragraph,
                }
            }
            Kind::Margins => Self::Margins([
                info.top_margin,
                info.bottom_margin,
                info.left_margin,
                info.right_margin,
            ]),
            Kind::Link => Self::Link {
                text: info.selection.clone(),
                address: String::new(),
            },
        }
    }

    fn title(&self) -> &'static str {
        match self {
            Dialog::Font { .. } => "font-dialog",
            Dialog::Paragraph { .. } => "paragraph-dialog",
            Dialog::Margins(_) => "margins-custom",
            Dialog::Link { .. } => "link",
            Dialog::Language { .. } => "language",
            Dialog::Author(_) => "author",
        }
    }

    /// `false` once it is closed; with OK the commands are added to `out`.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        texts: &Texts,
        fonts: &[String],
        out: &mut Vec<Cmd>,
    ) -> bool {
        let mut answer = None;
        let modal = egui::Modal::new(egui::Id::unique("dialog")).show(ctx, |ui| {
            ui.set_width(360.0);
            // The menu entry's name, without its "…".
            ui.heading(texts.get(self.title()).trim_end_matches(" …"));
            ui.add_space(4.0);
            // Scrolls in a low window or at a large scale.
            let room = (ui.ctx().content_rect().height() - 140.0).max(80.0);
            egui::ScrollArea::vertical()
                .max_height(room)
                .show(ui, |ui| match self {
                    Dialog::Font { now, .. } => font(ui, texts, fonts, now),
                    Dialog::Paragraph { now, .. } => paragraph(ui, texts, now),
                    Dialog::Margins(margins) => {
                        egui::Grid::new("margins").num_columns(2).show(ui, |ui| {
                            let names =
                                ["margin-top", "margin-bottom", "margin-left", "margin-right"];
                            for (margin, name) in margins.iter_mut().zip(names) {
                                length(ui, texts, name, margin, 0..=10_000);
                            }
                        });
                    }
                    Dialog::Language {
                        chosen,
                        whole_document,
                        ..
                    } => {
                        for (name, key) in LANGUAGES {
                            ui.radio_value(chosen, name, texts.get(key));
                        }
                        ui.add_space(4.0);
                        ui.checkbox(whole_document, texts.get("whole-document"));
                    }
                    Dialog::Author(name) => {
                        let label = ui.label(texts.get("author-name"));
                        let field =
                            ui.add(egui::TextEdit::singleline(name).desired_width(f32::INFINITY));
                        field.labelled_by(label.id);
                    }
                    Dialog::Link { text, address } => {
                        egui::Grid::new("link").num_columns(2).show(ui, |ui| {
                            for (value, name) in [(text, "link-text"), (address, "link-address")] {
                                let label = ui.label(texts.get(name));
                                let field = ui.add(
                                    egui::TextEdit::singleline(value).desired_width(f32::INFINITY),
                                );
                                field.labelled_by(label.id);
                                ui.end_row();
                            }
                        });
                    }
                });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(texts.get("ok")).clicked() {
                    answer = Some(true);
                }
                if ui.button(texts.get("cancel")).clicked() {
                    answer = Some(false);
                }
            });
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            answer = answer.or(Some(true));
        }
        if modal.should_close() {
            answer = answer.or(Some(false));
        }
        if answer == Some(true) {
            self.apply(out);
        }
        answer.is_none()
    }

    fn apply(&self, out: &mut Vec<Cmd>) {
        match self {
            Dialog::Font { before, now } => {
                if now.name != before.name {
                    let value = now.name.as_str().into();
                    out.push(Cmd::with(
                        ".uno:CharFontName",
                        &[("CharFontName.FamilyName", "string", value)],
                    ));
                }
                if now.size != before.size {
                    let value = now.size.into();
                    out.push(Cmd::with(
                        ".uno:FontHeight",
                        &[("FontHeight.Height", "float", value)],
                    ));
                }
                for (id, changed) in [
                    ("bold", now.bold != before.bold),
                    ("italic", now.italic != before.italic),
                    ("underline", now.underline != before.underline),
                    ("strikeout", now.strikeout != before.strikeout),
                    ("superscript", now.superscript && !before.superscript),
                    ("subscript", now.subscript && !before.subscript),
                ] {
                    if changed {
                        out.push(Cmd::id(id));
                    }
                }
                // Both off: toggle the one that was on.
                if !now.superscript && !now.subscript {
                    if before.superscript {
                        out.push(Cmd::id("superscript"));
                    }
                    if before.subscript {
                        out.push(Cmd::id("subscript"));
                    }
                }
                if now.color != before.color {
                    let value = now.color.into();
                    out.push(Cmd::with(".uno:Color", &[("Color.Color", "long", value)]));
                }
            }
            Dialog::Paragraph { before, now } => {
                let values: Vec<_> = [
                    ("ParaAdjust", "short", now.adjust, before.adjust),
                    ("ParaLeftMargin", "long", now.left, before.left),
                    ("ParaRightMargin", "long", now.right, before.right),
                    ("ParaFirstLineIndent", "long", now.first, before.first),
                    ("ParaTopMargin", "long", now.above, before.above),
                    ("ParaBottomMargin", "long", now.below, before.below),
                    ("LineSpacing", "short", now.spacing, before.spacing),
                ]
                .into_iter()
                .filter(|(_, _, now, before)| now != before)
                .map(|(name, kind, now, _)| (name, kind, now.into()))
                .collect();
                if !values.is_empty() {
                    out.push(Cmd::with("libregui:paragraph", &values));
                }
            }
            Dialog::Margins([top, bottom, left, right]) => {
                out.push(Cmd::with(
                    "libregui:page",
                    &[
                        ("TopMargin", "long", (*top).into()),
                        ("BottomMargin", "long", (*bottom).into()),
                        ("LeftMargin", "long", (*left).into()),
                        ("RightMargin", "long", (*right).into()),
                    ],
                ));
            }
            Dialog::Language {
                chosen,
                selection,
                whole_document,
            } => {
                let scope = match (whole_document, selection) {
                    (true, _) => "Default_",
                    (false, true) => "Current_",
                    (false, false) => "Paragraph_",
                };
                let value = format!("{scope}{chosen}").into();
                out.push(Cmd::with(
                    ".uno:LanguageStatus",
                    &[("Language", "string", value)],
                ));
            }
            Dialog::Author(name) => {
                let name = name.trim();
                if !name.is_empty() {
                    out.push(Cmd::Author(name.to_owned()));
                }
            }
            Dialog::Link { text, address } => {
                let address = address.trim();
                if address.is_empty() {
                    return;
                }
                // As Word completes what is typed without a scheme.
                let url = if address.contains(':') {
                    address.to_owned()
                } else if address.contains('@') {
                    format!("mailto:{address}")
                } else {
                    format!("https://{address}")
                };
                let text = if text.is_empty() { address } else { text };
                out.push(Cmd::with(
                    ".uno:SetHyperlink",
                    &[
                        ("Hyperlink.Text", "string", text.into()),
                        ("Hyperlink.URL", "string", url.into()),
                    ],
                ));
            }
        }
    }
}

fn font(ui: &mut egui::Ui, texts: &Texts, fonts: &[String], font: &mut Font) {
    egui::Grid::new("font").num_columns(2).show(ui, |ui| {
        ui.label(texts.get("font-name"));
        egui::ComboBox::from_id_salt("name")
            .selected_text(&font.name)
            .width(220.0)
            .show_ui(ui, |ui| {
                for name in fonts {
                    ui.selectable_value(&mut font.name, name.clone(), name);
                }
            });
        ui.end_row();
        ui.label(texts.get("font-size"));
        ui.add(egui::DragValue::new(&mut font.size).range(1.0..=999.0));
        ui.end_row();
    });
    ui.label(texts.get("font-style"));
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut font.bold, texts.get("bold"));
        ui.checkbox(&mut font.italic, texts.get("italic"));
        ui.checkbox(&mut font.underline, texts.get("underline"));
        ui.checkbox(&mut font.strikeout, texts.get("strikeout"));
        if ui
            .checkbox(&mut font.superscript, texts.get("superscript"))
            .changed()
        {
            font.subscript = false;
        }
        if ui
            .checkbox(&mut font.subscript, texts.get("subscript"))
            .changed()
        {
            font.superscript = false;
        }
    });
    ui.label(texts.get("color"));
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut font.color, -1, texts.get("color-automatic"));
        for color in COLORS {
            let swatch = egui::Button::new("")
                .fill(rgb(color))
                .min_size(Vec2::splat(18.0))
                .selected(font.color == color);
            if ui.add(swatch).clicked() {
                font.color = color;
            }
        }
    });
}

fn paragraph(ui: &mut egui::Ui, texts: &Texts, paragraph: &mut Paragraph) {
    ui.label(texts.get("alignment"));
    ui.horizontal(|ui| {
        // LibreOffice's numbering of ParaAdjust.
        for (value, name) in [
            (0, "align-left"),
            (3, "align-center"),
            (1, "align-right"),
            (2, "align-justify"),
        ] {
            ui.selectable_value(&mut paragraph.adjust, value, texts.get(name));
        }
    });
    egui::Grid::new("paragraph").num_columns(2).show(ui, |ui| {
        length(ui, texts, "indent-left", &mut paragraph.left, 0..=15_000);
        length(ui, texts, "indent-right", &mut paragraph.right, 0..=15_000);
        length(
            ui,
            texts,
            "indent-first",
            &mut paragraph.first,
            -5_000..=5_000,
        );
        points(ui, texts, "space-before", &mut paragraph.above);
        points(ui, texts, "space-after", &mut paragraph.below);
        let label = ui.label(texts.get("line-factor"));
        let mut factor = paragraph.spacing as f32 / 100.0;
        let field = egui::DragValue::new(&mut factor)
            .range(0.5..=5.0)
            .speed(0.01);
        let response = ui.add(number(field, texts, 2));
        if response.changed() {
            paragraph.spacing = (factor * 100.0).round() as i32;
        }
        response.labelled_by(label.id);
        ui.end_row();
    });
}

/// Decimal comma where the language uses it.
fn number<'a>(field: egui::DragValue<'a>, texts: &Texts, decimals: usize) -> egui::DragValue<'a> {
    let comma = texts.decimal_comma();
    field
        .custom_formatter(move |value, _| {
            let text = format!("{value:.decimals$}");
            if comma { text.replace('.', ",") } else { text }
        })
        .custom_parser(|text| text.trim().replace(',', ".").parse().ok())
}

/// A row for a length in 1/100 mm, shown in centimetres or inches.
fn length(
    ui: &mut egui::Ui,
    texts: &Texts,
    name: &str,
    value: &mut i32,
    range: std::ops::RangeInclusive<i32>,
) {
    let (per_unit, unit) = if texts.metric() {
        (1000.0, " cm")
    } else {
        (2540.0, "\"")
    };
    let label = ui.label(texts.get(name));
    let mut shown = *value as f32 / per_unit;
    let limits = (*range.start() as f32 / per_unit)..=(*range.end() as f32 / per_unit);
    let field = egui::DragValue::new(&mut shown)
        .range(limits)
        .speed(0.01)
        .suffix(unit);
    let response = ui.add(number(field, texts, 2));
    if response.changed() {
        *value = (shown * per_unit).round() as i32;
    }
    response.labelled_by(label.id);
    ui.end_row();
}

/// A row for a length in 1/100 mm, shown in points.
fn points(ui: &mut egui::Ui, texts: &Texts, name: &str, value: &mut i32) {
    let per_point = 2540.0 / 72.0;
    let label = ui.label(texts.get(name));
    let mut shown = *value as f32 / per_point;
    let field = egui::DragValue::new(&mut shown)
        .range(0.0..=200.0)
        .suffix(" pt");
    let response = ui.add(number(field, texts, 0));
    if response.changed() {
        *value = (shown * per_point).round() as i32;
    }
    response.labelled_by(label.id);
    ui.end_row();
}
