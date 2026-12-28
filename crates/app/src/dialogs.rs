// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Our own dialogs; LibreOffice's cannot be shown, so these send the commands.
//! Their contents and order follow the German and English Word 16, so that the
//! hand finds what it looks for. They have the keyboard while they are open:
//! Enter is the highlighted button, Escape cancels.

use eframe::egui::{
    self, Color32, CornerRadius, Key, Layout, RichText, Stroke, Ui, Vec2, text::CCursor,
    text::CCursorRange,
};
use protocol::{ClipboardFormat, Object};
use serde::Deserialize;

use crate::commands::{Cmd, SIZES};
use crate::i18n::Texts;
use crate::options;
use crate::ribbon::{COLORS, accent, rgb};
use crate::settings::Settings;
use crate::state::{Effect, SlideInfo};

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
    pub para_context_margin: bool,
    pub para_widows: i32,
    pub para_orphans: i32,
    pub para_keep_together: bool,
    pub para_split: bool,
    pub para_is_hyphenation: bool,
    pub para_line_number_count: bool,
    pub outline_level: i32,
    pub break_type: String,
    pub line_spacing: i32,
    pub line_spacing_mode: i32,
    pub para_style_name: String,
    pub char_font_name: String,
    pub char_height: f32,
    pub char_weight: f32,
    pub char_posture: String,
    pub char_underline: i32,
    pub char_underline_color: i32,
    pub char_underline_has_color: bool,
    pub char_word_mode: bool,
    pub char_strikeout: i32,
    pub char_color: i32,
    pub char_escapement: i32,
    pub char_case_map: i32,
    pub char_hidden: bool,
    pub left_margin: i32,
    pub right_margin: i32,
    /// Of the page.
    pub width: i32,
    pub height: i32,
    pub is_landscape: bool,
    pub top_margin: i32,
    pub bottom_margin: i32,
    pub gutter_margin: i32,
    pub selection: String,
    #[serde(rename = "HyperLinkURL")]
    pub hyper_link_url: String,
    pub headings: Vec<String>,
    pub page_count: i32,
    pub word_count: i32,
    pub character_count: i32,
    pub paragraph_count: i32,
}

/// The languages offered for spelling, by LibreOffice's names.
const LANGUAGES: [(&str, &str); 8] = [
    ("German (Germany)", "language-german"),
    ("German (Austria)", "language-austrian"),
    ("German (Switzerland)", "language-swiss"),
    ("English (USA)", "language-english-us"),
    ("English (UK)", "language-english-uk"),
    ("French (France)", "language-french"),
    ("Spanish (Spain)", "language-spanish"),
    ("Italian (Italy)", "language-italian"),
];
const NO_LANGUAGE: &str = "LANGUAGE_NONE";

/// Which dialog waits for [`Info`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Font,
    Paragraph,
    Margins,
    Paper,
    Link,
    WordCount,
}

/// What the buttons of a dialog said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Ok,
    Cancel,
    /// The button on the left, where a dialog has one.
    Extra,
}

pub struct Dialog {
    body: Body,
    /// In its first frame, which puts the keyboard into its first field.
    fresh: bool,
}

enum Body {
    Font {
        before: Font,
        now: Font,
    },
    Paragraph {
        before: Paragraph,
        now: Paragraph,
        tab: usize,
    },
    Page {
        before: Page,
        now: Page,
        tab: usize,
    },
    Place {
        before: Place,
        now: Place,
    },
    SlideSize {
        before: SlideSize,
        now: SlideSize,
    },
    SlideFooter(SlideFooter),
    SlideTiming(SlideTiming),
    AnimationTiming(AnimationTiming),
    Link(Link),
    Language {
        chosen: &'static str,
        /// No spelling check.
        none: bool,
        /// Text is selected; otherwise the paragraph is meant.
        selection: bool,
    },
    Table {
        columns: u32,
        rows: u32,
        /// Of each column in 1/100 mm; 0 fills the width of the page.
        column_width: i32,
        /// Writer's helper can set this; Impress has no equivalent command.
        allow_column_width: bool,
    },
    Options {
        chosen: Box<Settings>,
        category: usize,
    },
    Bookmark(String),
    Watermark(String),
    Caption {
        /// Of a table rather than of a figure.
        table: bool,
        text: String,
    },
    Symbol(Option<char>),
    /// Pages, words, characters with spaces and paragraphs.
    WordCount([i32; 4]),
    PasteContents {
        formats: Vec<PasteFormat>,
        selected: usize,
    },
}

struct PasteFormat {
    mime: String,
    label: &'static str,
    size: usize,
}

/// Characters a keyboard lacks, as Word's list of recent symbols and more.
const SYMBOLS: &str =
    "€£¥¢©®™§¶°±×÷≠≤≥≈∞µΩπΣΔαβγδλφ½¼¾²³‰…–—‚‘’„“”«»‹›•·†‡←↑→↓↔✓✗☐☒★☆♥♦♣♠☺¿¡ÆæŒœØøÅåÇçÑñß";

impl Dialog {
    fn of(body: Body) -> Self {
        Self { body, fresh: true }
    }

    /// `current` is LibreOffice's name of the language at the cursor.
    pub fn language(current: &str, selection: bool) -> Self {
        let chosen = LANGUAGES
            .iter()
            .map(|&(name, _)| name)
            .find(|&name| name == current)
            .unwrap_or(LANGUAGES[0].0);
        Self::of(Body::Language {
            chosen,
            none: current == NO_LANGUAGE,
            selection,
        })
    }

    /// Word's defaults: five columns and two rows.
    pub fn table() -> Self {
        Self::table_with_column_width(true)
    }

    /// Impress inserts through UNO and has no supported column-width helper.
    pub fn slide_table() -> Self {
        Self::table_with_column_width(false)
    }

    fn table_with_column_width(allow_column_width: bool) -> Self {
        Self::of(Body::Table {
            columns: 5,
            rows: 2,
            column_width: 0,
            allow_column_width,
        })
    }

    pub fn bookmark() -> Self {
        Self::of(Body::Bookmark(String::new()))
    }

    pub fn watermark() -> Self {
        Self::of(Body::Watermark(String::new()))
    }

    pub fn caption(table: bool) -> Self {
        Self::of(Body::Caption {
            table,
            text: String::new(),
        })
    }

    pub fn symbol() -> Self {
        Self::of(Body::Symbol(None))
    }

    pub fn options(settings: &Settings, category: usize) -> Self {
        Self::of(Body::Options {
            chosen: Box::new(settings.clone()),
            category,
        })
    }

    pub fn new(kind: Kind, info: &Info) -> Self {
        Self::of(match kind {
            Kind::Font => {
                let font = Font::of(info);
                Body::Font {
                    before: font.clone(),
                    now: font,
                }
            }
            Kind::Paragraph => {
                let paragraph = Paragraph::of(info);
                Body::Paragraph {
                    before: paragraph.clone(),
                    now: paragraph,
                    tab: 0,
                }
            }
            Kind::Margins | Kind::Paper => {
                let page = Page::of(info);
                Body::Page {
                    before: page.clone(),
                    now: page,
                    tab: usize::from(kind == Kind::Paper),
                }
            }
            Kind::Link => Body::Link(Link::of(info)),
            Kind::WordCount => Body::WordCount([
                info.page_count,
                info.word_count,
                info.character_count,
                info.paragraph_count,
            ]),
        })
    }

    /// Size, position and rotation of a selected slide object.
    pub fn place(object: Object) -> Self {
        let place = Place::of(object);
        Self::of(Body::Place {
            before: place.clone(),
            now: place,
        })
    }

    /// Custom slide size from `State::Open`'s dimensions in twips.
    pub fn slide_size(size: (i32, i32)) -> Self {
        let size = SlideSize::of(size);
        Self::of(Body::SlideSize {
            before: size.clone(),
            now: size,
        })
    }

    /// Date, slide number and footer of the current slide.
    pub fn slide_footer(info: &SlideInfo) -> Self {
        Self::of(Body::SlideFooter(SlideFooter::of(info)))
    }

    /// Transition duration and automatic advance of the current slide.
    pub fn slide_timing(info: &SlideInfo) -> Self {
        Self::of(Body::SlideTiming(SlideTiming {
            transition: info.transition_duration,
            automatic: info.change == 1,
            after: info.duration.max(0),
        }))
    }

    /// Duration of one animation effect.
    pub fn animation_timing(index: usize, effect: &Effect) -> Self {
        Self::of(Body::AnimationTiming(AnimationTiming {
            index,
            duration: effect.duration,
        }))
    }

    /// Only formats whose selected-mime paste was proved with `probe`.
    pub fn paste_contents(formats: Vec<ClipboardFormat>) -> Self {
        let formats = formats
            .into_iter()
            .filter_map(|format| {
                let label = match format.mime.as_str() {
                    "application/x-openoffice-drawing;windows_formatname=\"Drawing Format\"" => {
                        "paste-format-native"
                    }
                    "image/png" => "paste-format-png",
                    "text/rtf" => "paste-format-rtf",
                    "text/plain;charset=utf-8" => "paste-format-plain",
                    _ => return None,
                };
                Some(PasteFormat {
                    mime: format.mime,
                    label,
                    size: format.size,
                })
            })
            .collect();
        Self::of(Body::PasteContents {
            formats,
            selected: 0,
        })
    }

    /// `false` once it is closed; with OK the commands are added to `out`.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        texts: &Texts,
        fonts: &[String],
        out: &mut Vec<Cmd>,
    ) -> bool {
        let fresh = std::mem::take(&mut self.fresh);
        let (title, width) = match &self.body {
            Body::Font { .. } => ("font-title", 470.0),
            Body::Paragraph { .. } => ("paragraph-title", 420.0),
            Body::Page { .. } => ("page-title", 400.0),
            Body::Place { .. } => ("object-size", 400.0),
            Body::SlideSize { .. } => ("slide-size-custom", 360.0),
            Body::SlideFooter(_) => ("slide-footer", 420.0),
            Body::SlideTiming(_) => ("transition-timing", 360.0),
            Body::AnimationTiming(_) => ("animation-timing", 340.0),
            Body::Link(link) if link.editing => ("link-edit-title", 500.0),
            Body::Link(_) => ("link-title", 500.0),
            Body::Language { .. } => ("language-title", 340.0),
            Body::Table { .. } => ("table-title", 300.0),
            Body::Options { .. } => ("options-title", 540.0),
            Body::Bookmark(_) => ("bookmark-title", 340.0),
            Body::Watermark(_) => ("watermark-title", 340.0),
            Body::Caption { .. } => ("caption-title", 380.0),
            Body::Symbol(_) => ("symbol-title", 400.0),
            Body::WordCount(_) => ("word-count-title", 280.0),
            Body::PasteContents { .. } => ("paste-contents", 460.0),
        };
        let mut shape = Shape::new(texts.get(title), width);
        match &self.body {
            Body::Page { now, .. } => shape.ok_enabled = now.fits(),
            Body::SlideFooter(_) => {
                shape.ok = Some(texts.get("footer-apply"));
                shape.extra = Some(texts.get("footer-apply-all"));
            }
            Body::Link(link) => {
                shape.ok_enabled = !link.address.trim().is_empty();
                shape.extra = link.editing.then(|| texts.get("link-remove"));
            }
            Body::Language { .. } => shape.extra = Some(texts.get("set-default")),
            Body::Bookmark(name) => shape.ok_enabled = !name.trim().is_empty(),
            Body::Watermark(text) => shape.ok_enabled = !text.trim().is_empty(),
            Body::Symbol(chosen) => shape.ok_enabled = chosen.is_some(),
            Body::PasteContents { formats, .. } => shape.ok_enabled = !formats.is_empty(),
            _ => {}
        }
        let answer = modal(ctx, texts, shape, fresh, |ui| match &mut self.body {
            Body::Font { now, .. } => now.show(ui, texts, fonts, fresh),
            Body::Paragraph { now, tab, .. } => now.show(ui, texts, tab, fresh),
            Body::Page { now, tab, .. } => now.show(ui, texts, tab, fresh),
            Body::Place { now, .. } => now.show(ui, texts, fresh),
            Body::SlideSize { now, .. } => now.show(ui, texts, fresh),
            Body::SlideFooter(footer) => footer.show(ui, texts, fresh),
            Body::SlideTiming(timing) => timing.show(ui, texts, fresh),
            Body::AnimationTiming(timing) => timing.show(ui, texts, fresh),
            Body::Link(link) => link.show(ui, texts, fresh),
            Body::Language { chosen, none, .. } => {
                ui.label(texts.get("language-mark"));
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for (name, key) in LANGUAGES {
                        let item = ui.selectable_value(chosen, name, texts.get(key));
                        if fresh && *chosen == name {
                            item.request_focus();
                        }
                    }
                });
                ui.checkbox(none, texts.get("language-none"));
            }
            Body::Table {
                columns,
                rows,
                column_width,
                allow_column_width,
            } => table(
                ui,
                texts,
                columns,
                rows,
                column_width,
                *allow_column_width,
                fresh,
            ),
            Body::Options { chosen, category } => options::show(ui, texts, chosen, category, fresh),
            Body::Bookmark(name) => {
                ui.label(texts.get("bookmark-name"));
                field(ui, name, 300.0, fresh);
            }
            Body::Watermark(text) => {
                ui.label(texts.get("watermark-text"));
                field(ui, text, 300.0, fresh);
            }
            Body::Caption { table, text } => {
                ui.label(texts.get("caption-text"));
                field(ui, text, 340.0, fresh);
                ui.radio_value(table, false, texts.get("caption-figure"));
                ui.radio_value(table, true, texts.get("caption-table"));
            }
            Body::Symbol(chosen) => {
                // A grid rather than wrapped text, whose height settles only
                // after several frames and moves the dialog meanwhile.
                let font = egui::TextStyle::Button.resolve(ui.style());
                // A character the fonts lack would end the program.
                let known: Vec<char> = SYMBOLS
                    .chars()
                    .filter(|&c| ui.fonts_mut(|f| f.has_glyph(&font, c)))
                    .collect();
                egui::Grid::new("symbols").show(ui, |ui| {
                    for (i, &symbol) in known.iter().enumerate() {
                        let button = egui::Button::new(symbol.to_string())
                            .selected(*chosen == Some(symbol))
                            .min_size(Vec2::splat(28.0));
                        if ui.add(button).clicked() {
                            *chosen = Some(symbol);
                        }
                        if i % 10 == 9 {
                            ui.end_row();
                        }
                    }
                });
            }
            Body::WordCount(counts) => {
                let names = [
                    "count-pages",
                    "count-words",
                    "count-characters",
                    "count-paragraphs",
                ];
                egui::Grid::new("counts").num_columns(2).show(ui, |ui| {
                    for (name, count) in names.into_iter().zip(counts) {
                        ui.label(texts.get(name));
                        ui.label(count.to_string());
                        ui.end_row();
                    }
                });
            }
            Body::PasteContents { formats, selected } => {
                if formats.is_empty() {
                    ui.label(texts.get("paste-contents-empty"));
                }
                for (index, format) in formats.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let response = ui.radio_value(selected, index, texts.get(format.label));
                        if fresh && index == *selected {
                            response.request_focus();
                        }
                        ui.label(format.size.to_string());
                    });
                }
            }
        });
        match answer {
            None => true,
            Some(Answer::Cancel) => false,
            Some(answer) => {
                self.apply(texts, answer, out);
                false
            }
        }
    }

    fn apply(&self, texts: &Texts, answer: Answer, out: &mut Vec<Cmd>) {
        match &self.body {
            Body::Font { before, now } => now.apply(before, out),
            Body::Paragraph { before, now, .. } => now.apply(before, out),
            Body::Page { before, now, .. } => now.apply(before, out),
            Body::Place { before, now } => now.apply(before, out),
            Body::SlideSize { before, now } => now.apply(before, out),
            Body::SlideFooter(footer) => footer.apply(answer, out),
            Body::SlideTiming(timing) => timing.apply(out),
            Body::AnimationTiming(timing) => timing.apply(out),
            Body::Link(link) if answer == Answer::Extra => {
                out.push(Cmd::with("libregui:unlink", &[]));
                debug_assert!(link.editing);
            }
            Body::Link(link) => link.apply(out),
            Body::Language {
                chosen,
                none,
                selection,
            } => {
                let scope = match (answer, selection) {
                    (Answer::Extra, _) => "Default_",
                    (_, true) => "Current_",
                    (_, false) => "Paragraph_",
                };
                let language = if *none { NO_LANGUAGE } else { chosen };
                let value = format!("{scope}{language}").into();
                out.push(Cmd::with(
                    ".uno:LanguageStatus",
                    &[("Language", "string", value)],
                ));
            }
            Body::Table {
                columns,
                rows,
                column_width,
                allow_column_width,
            } => {
                let mut values = vec![
                    ("Columns", "long", (*columns).into()),
                    ("Rows", "long", (*rows).into()),
                ];
                // With a width the helper inserts, which can then set it: the
                // table of the plain command is not there yet when it returns.
                let name = if *allow_column_width && *column_width > 0 {
                    values.push(("Column", "long", (*column_width).into()));
                    "libregui:table"
                } else {
                    ".uno:InsertTable"
                };
                out.push(Cmd::with(name, &values));
            }
            Body::Options { chosen, .. } => out.push(Cmd::Options(chosen.clone())),
            Body::Bookmark(name) => out.push(Cmd::with(
                "libregui:bookmark",
                &[("Name", "string", name.trim().into())],
            )),
            Body::Watermark(text) => out.push(Cmd::with(
                ".uno:Watermark",
                &[("Text", "string", text.trim().into())],
            )),
            Body::Caption { table, text } => {
                let key = if *table {
                    "caption-table"
                } else {
                    "caption-figure"
                };
                out.push(Cmd::with(
                    "libregui:caption",
                    &[
                        ("Table", "boolean", (*table).into()),
                        ("Label", "string", texts.get(key).into()),
                        ("Text", "string", text.as_str().into()),
                    ],
                ));
            }
            Body::Symbol(chosen) => {
                if let Some(symbol) = chosen {
                    out.push(Cmd::with(
                        "libregui:text",
                        &[("Text", "string", symbol.to_string().into())],
                    ));
                }
            }
            Body::WordCount(_) => {}
            Body::PasteContents { formats, selected } => {
                if let Some(format) = formats.get(*selected) {
                    out.push(Cmd::PasteContents(format.mime.clone()));
                }
            }
        }
    }
}

/// What surrounds the contents of a dialog.
pub struct Shape {
    pub title: String,
    pub width: f32,
    /// Instead of "OK".
    pub ok: Option<String>,
    pub ok_enabled: bool,
    /// A further button on the left.
    pub extra: Option<String>,
    /// A button between OK and Cancel, such as "Don't Save".
    pub second: Option<String>,
    /// Instead of "Cancel".
    pub cancel: Option<String>,
    /// Give OK the keyboard, for a question without fields.
    pub focus_ok: bool,
    /// Whether Enter outside another button accepts the dialog. Multiline
    /// editors disable this so Enter remains a newline.
    pub enter_ok: bool,
}

impl Shape {
    pub fn new(title: String, width: f32) -> Self {
        Self {
            title,
            width,
            ok: None,
            ok_enabled: true,
            extra: None,
            second: None,
            cancel: None,
            focus_ok: false,
            enter_ok: true,
        }
    }
}

/// A dialog in the middle of the window, with OK and Cancel as Word has them.
pub fn modal(
    ctx: &egui::Context,
    texts: &Texts,
    shape: Shape,
    fresh: bool,
    body: impl FnOnce(&mut Ui),
) -> Option<Answer> {
    // A list that is open takes Enter and Escape for itself.
    let listing = egui::Popup::is_any_open(ctx);
    let mut answer = None;
    // Enter is OK wherever the keyboard is, except on another button. Taken
    // before the contents see it, so that it does not also tick a box.
    let buttons = egui::Id::unique("dialog-buttons");
    let others: Vec<egui::Id> = ctx.data(|d| d.get_temp(buttons)).unwrap_or_default();
    let on_other = !fresh
        && ctx
            .memory(|m| m.focused())
            .is_some_and(|f| others.contains(&f));
    if shape.enter_ok && !listing && !on_other {
        let pressed = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
        // Not the Enter that has just opened the dialog.
        if pressed && !fresh && shape.ok_enabled {
            answer = Some(Answer::Ok);
        }
    }
    let mut others = Vec::new();
    let modal = egui::Modal::new(egui::Id::unique("dialog")).show(ctx, |ui| {
        ui.set_width(shape.width);
        ui.horizontal(|ui| {
            ui.heading(&shape.title);
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                let close = ui.small_button("×");
                named(&close, texts.get("close-notice"));
                others.push(close.id);
                if close.clicked() {
                    answer = Some(Answer::Cancel);
                }
            });
        });
        ui.add_space(4.0);
        // Scrolls in a low window or at a large scale.
        let room = (ui.ctx().content_rect().height() - 140.0).max(80.0);
        egui::ScrollArea::vertical().max_height(room).show(ui, body);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if let Some(extra) = &shape.extra {
                let extra = ui.button(extra);
                others.push(extra.id);
                if extra.clicked() {
                    answer = Some(Answer::Extra);
                }
            }
            // Right-aligned, yet first in the order of the Tab key.
            // Their width is known from the second frame on. Guessing it too
            // small would widen the dialog for a frame and make it jump.
            let id = ui.scope_id().with("buttons");
            let width: Option<f32> = ui.data(|d| d.get_temp(id)).filter(|_| !fresh);
            let space = width.map_or(0.0, |width| ui.available_width() - width);
            ui.add_space(space.max(0.0));
            let ok = shape.ok.clone().unwrap_or_else(|| texts.get("ok"));
            let ok = ui.add_enabled(shape.ok_enabled, default_button(ui, ok));
            if fresh && shape.focus_ok {
                ok.request_focus();
            }
            if let Some(second) = &shape.second {
                let second = ui.button(second);
                others.push(second.id);
                if second.clicked() {
                    answer = Some(Answer::Extra);
                }
            }
            let cancel = shape.cancel.clone();
            let cancel = ui.button(cancel.unwrap_or_else(|| texts.get("cancel")));
            others.push(cancel.id);
            if ok.clicked() {
                answer = Some(Answer::Ok);
            }
            if cancel.clicked() {
                answer = Some(Answer::Cancel);
            }
            let used = cancel.rect.right() - ok.rect.left();
            ui.data_mut(|d| d.insert_temp(id, used));
        });
    });
    ctx.data_mut(|d| d.insert_temp(buttons, others));
    if modal.should_close() {
        answer = answer.or(Some(Answer::Cancel));
    }
    answer
}

/// The button that Enter presses, marked as Word marks it.
pub fn default_button(ui: &Ui, text: String) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).strong())
        .stroke(Stroke::new(1.5, accent(ui)))
        .corner_radius(CornerRadius::same(3))
        .min_size(Vec2::new(72.0, 0.0))
}

/// A name for screen readers where only a symbol is shown.
pub fn named(response: &egui::Response, name: String) {
    response
        .ctx
        .accesskit_node_builder(response.id, |node| node.set_label(name));
}

/// Tabs as at the top of Word's dialogs.
pub fn tabs(ui: &mut Ui, texts: &Texts, names: &[&str], chosen: &mut usize) {
    ui.horizontal(|ui| {
        for (i, name) in names.iter().enumerate() {
            ui.selectable_value(chosen, i, texts.get(name));
        }
    });
    ui.separator();
}

/// The heading of a section, with a line as in Word.
pub fn section(ui: &mut Ui, texts: &Texts, name: &str) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.strong(texts.get(name));
        ui.add(egui::Separator::default().horizontal());
    });
}

/// A text field; `fresh` gives it the keyboard with its text selected, so that
/// typing replaces it.
pub fn field(ui: &mut Ui, text: &mut String, width: f32, fresh: bool) -> egui::Response {
    let mut output = egui::TextEdit::singleline(text)
        .desired_width(width)
        .show(ui);
    if fresh {
        output.response.request_focus();
        let all = CCursorRange::two(CCursor::new(0), CCursor::new(text.chars().count()));
        output.state.cursor.set_char_range(Some(all));
        output.state.store(ui.ctx(), output.response.id);
    }
    output.response.response
}

/// A list to choose from, a column of lines.
fn list(ui: &mut Ui, name: egui::Id, height: f32, width: f32, items: impl FnOnce(&mut Ui)) {
    egui::Frame::group(ui.style())
        .inner_margin(2.0)
        .show(ui, |ui| {
            ui.set_width(width);
            egui::ScrollArea::vertical()
                .id_salt(name)
                .max_height(height)
                .min_scrolled_height(height)
                .auto_shrink(false)
                .show(ui, items);
        });
}

/// A drop-down list with a label before it, both in the current row.
fn choice<T: PartialEq + Copy>(
    ui: &mut Ui,
    texts: &Texts,
    name: &str,
    value: &mut T,
    options: &[(T, &str)],
) -> egui::Response {
    let label = ui.label(texts.get(name));
    let shown = options.iter().find(|(option, _)| option == value);
    let shown = shown.map(|(_, key)| texts.get(key)).unwrap_or_default();
    let combo = egui::ComboBox::from_id_salt(name)
        .selected_text(shown)
        .width(120.0)
        .show_ui(ui, |ui| {
            for &(option, key) in options {
                ui.selectable_value(value, option, texts.get(key));
            }
        });
    combo.response.labelled_by(label.id)
}

/// A colour, or -1 for the automatic one.
fn color(ui: &mut Ui, texts: &Texts, name: &str, value: &mut i32) {
    let label = ui.label(texts.get(name));
    let shown = if *value < 0 {
        RichText::new(texts.get("color-automatic"))
    } else {
        // Spaces on the colour; the font may lack a block character.
        RichText::new("        ").background_color(rgb(*value))
    };
    let combo = egui::ComboBox::from_id_salt(name)
        .selected_text(shown)
        .width(120.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(value, -1, texts.get("color-automatic"));
            egui::Grid::new(name).spacing([2.0, 2.0]).show(ui, |ui| {
                for (i, color) in COLORS.into_iter().enumerate() {
                    let swatch = egui::Button::new("")
                        .fill(rgb(color))
                        .stroke(Stroke::new(1.0, Color32::from_gray(128)))
                        .min_size(Vec2::splat(18.0))
                        .selected(*value == color);
                    let swatch = ui.add(swatch);
                    named(&swatch, format!("#{color:06x}"));
                    if swatch.clicked() {
                        *value = color;
                        ui.close();
                    }
                    if i % 8 == 7 {
                        ui.end_row();
                    }
                }
            });
        });
    combo.response.labelled_by(label.id);
}

#[derive(Clone, PartialEq)]
struct Font {
    name: String,
    size: String,
    bold: bool,
    italic: bool,
    /// LibreOffice's FontUnderline; -1 is Word's "words only".
    underline: i32,
    underline_color: i32,
    /// 1 single, 2 double.
    strikeout: i32,
    /// Above 0 raised, below lowered.
    escapement: i32,
    color: i32,
    /// LibreOffice's CaseMap: 1 capitals, 4 small capitals.
    case: i32,
    hidden: bool,
}

const UNDERLINES: [(i32, &str); 8] = [
    (0, "underline-none"),
    (-1, "underline-words"),
    (1, "underline-single"),
    (2, "underline-double"),
    (12, "underline-thick"),
    (3, "underline-dotted"),
    (5, "underline-dashed"),
    (10, "underline-wave"),
];

const STYLES: [(bool, bool, &str); 4] = [
    (false, false, "style-regular"),
    (false, true, "italic"),
    (true, false, "bold"),
    (true, true, "style-bold-italic"),
];

/// "10,5" or "10.5".
fn number_of(text: &str) -> Option<f32> {
    let value: f32 = text.trim().replace(',', ".").parse().ok()?;
    (1.0..=999.0).contains(&value).then_some(value)
}

impl Font {
    fn of(info: &Info) -> Self {
        let underline = if info.char_word_mode && info.char_underline == 1 {
            -1
        } else {
            info.char_underline
        };
        let size = info.char_height.to_string();
        Self {
            name: info.char_font_name.clone(),
            size,
            bold: info.char_weight > 100.0,
            italic: info.char_posture == "ITALIC",
            underline,
            underline_color: if info.char_underline_has_color {
                info.char_underline_color
            } else {
                -1
            },
            strikeout: info.char_strikeout,
            escapement: info.char_escapement.signum(),
            color: info.char_color,
            case: info.char_case_map,
            hidden: info.char_hidden,
        }
    }

    fn show(&mut self, ui: &mut Ui, texts: &Texts, fonts: &[String], fresh: bool) {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                let label = ui.label(texts.get("font-label"));
                let typed = field(ui, &mut self.name, 190.0, fresh).labelled_by(label.id);
                let wanted = self.name.to_lowercase();
                let match_ = typed
                    .changed()
                    .then(|| fonts.iter().find(|f| f.to_lowercase().starts_with(&wanted)));
                list(ui, ui.scope_id().with("fonts"), 110.0, 186.0, |ui| {
                    for font in fonts {
                        let chosen = *font == self.name;
                        let item = ui.selectable_label(chosen, font);
                        if item.clicked() {
                            self.name.clone_from(font);
                        }
                        // The list follows what is typed, and starts there.
                        if match_ == Some(Some(font)) || fresh && chosen {
                            item.scroll_to_me(Some(egui::Align::TOP));
                        }
                    }
                });
            });
            ui.vertical(|ui| {
                ui.label(texts.get("style-label"));
                ui.add_space(22.0);
                list(ui, ui.scope_id().with("styles"), 110.0, 100.0, |ui| {
                    for (bold, italic, key) in STYLES {
                        let chosen = self.bold == bold && self.italic == italic;
                        let item = ui.selectable_label(chosen, texts.get(key));
                        if item.clicked() {
                            (self.bold, self.italic) = (bold, italic);
                        }
                    }
                });
            });
            ui.vertical(|ui| {
                let label = ui.label(texts.get("size-label"));
                field(ui, &mut self.size, 60.0, false).labelled_by(label.id);
                list(ui, ui.scope_id().with("sizes"), 110.0, 56.0, |ui| {
                    let current = number_of(&self.size);
                    for size in SIZES {
                        let chosen = current == Some(size as f32);
                        let item = ui.selectable_label(chosen, size.to_string());
                        if item.clicked() {
                            self.size = size.to_string();
                        }
                        if fresh && chosen {
                            item.scroll_to_me(Some(egui::Align::Center));
                        }
                    }
                });
            });
        });
        ui.add_space(4.0);
        egui::Grid::new("font-colors")
            .num_columns(4)
            .show(ui, |ui| {
                color(ui, texts, "font-color-label", &mut self.color);
                choice(
                    ui,
                    texts,
                    "underline-label",
                    &mut self.underline,
                    &UNDERLINES,
                );
                ui.end_row();
                ui.add_enabled_ui(self.underline != 0, |ui| {
                    color(
                        ui,
                        texts,
                        "underline-color-label",
                        &mut self.underline_color,
                    );
                });
                ui.end_row();
            });
        section(ui, texts, "effects");
        ui.columns(2, |columns| {
            let ui = &mut columns[0];
            for (value, key) in [(1, "strikeout"), (2, "double-strikeout")] {
                let mut on = self.strikeout == value;
                if ui.checkbox(&mut on, texts.get(key)).changed() {
                    self.strikeout = if on { value } else { 0 };
                }
            }
            for (value, key) in [(1, "superscript"), (-1, "subscript")] {
                let mut on = self.escapement == value;
                if ui.checkbox(&mut on, texts.get(key)).changed() {
                    self.escapement = if on { value } else { 0 };
                }
            }
            let ui = &mut columns[1];
            for (value, key) in [(4, "small-caps"), (1, "all-caps")] {
                let mut on = self.case == value;
                if ui.checkbox(&mut on, texts.get(key)).changed() {
                    self.case = if on { value } else { 0 };
                }
            }
            ui.checkbox(&mut self.hidden, texts.get("hidden-text"));
        });
    }

    fn apply(&self, before: &Self, out: &mut Vec<Cmd>) {
        let mut values: Vec<(&str, &str, serde_json::Value)> = Vec::new();
        let name = self.name.trim();
        if name != before.name && !name.is_empty() {
            values.push(("CharFontName", "string", name.into()));
        }
        if self.size != before.size
            && let Some(size) = number_of(&self.size)
        {
            values.push(("CharHeight", "float", size.into()));
        }
        if self.bold != before.bold {
            let weight = if self.bold { 150 } else { 100 };
            values.push(("CharWeight", "float", weight.into()));
        }
        if self.italic != before.italic {
            values.push(("CharPosture", "boolean", self.italic.into()));
        }
        if self.underline != before.underline {
            let style = if self.underline < 0 {
                1
            } else {
                self.underline
            };
            values.push(("CharUnderline", "short", style.into()));
            values.push(("CharWordMode", "boolean", (self.underline < 0).into()));
        }
        if self.underline_color != before.underline_color {
            let colored = self.underline_color >= 0;
            values.push(("CharUnderlineColor", "long", self.underline_color.into()));
            values.push(("CharUnderlineHasColor", "boolean", colored.into()));
        }
        if self.strikeout != before.strikeout {
            values.push(("CharStrikeout", "short", self.strikeout.into()));
        }
        if self.escapement != before.escapement {
            values.push(("CharEscapement", "short", self.escapement.into()));
        }
        if self.color != before.color {
            values.push(("CharColor", "long", self.color.into()));
        }
        if self.case != before.case {
            values.push(("CharCaseMap", "short", self.case.into()));
        }
        if self.hidden != before.hidden {
            values.push(("CharHidden", "boolean", self.hidden.into()));
        }
        if !values.is_empty() {
            out.push(Cmd::with("libregui:character", &values));
        }
    }
}

#[derive(Clone, PartialEq)]
struct Paragraph {
    adjust: i32,
    outline: i32,
    left: i32,
    right: i32,
    /// 0 none, 1 first line, 2 hanging.
    special: i32,
    by: i32,
    above: i32,
    below: i32,
    /// Word's kinds of line spacing, see [`SPACINGS`].
    rule: i32,
    /// Lines in percent, or a length in 1/100 mm.
    spacing: i32,
    context: bool,
    widows: bool,
    keep_next: bool,
    keep_together: bool,
    break_before: bool,
    no_numbers: bool,
    no_hyphens: bool,
}

const SPACINGS: [(i32, &str); 6] = [
    (0, "spacing-single"),
    (1, "spacing-15"),
    (2, "spacing-double"),
    (3, "spacing-at-least"),
    (4, "spacing-exactly"),
    (5, "spacing-multiple"),
];

impl Paragraph {
    fn of(info: &Info) -> Self {
        let first = info.para_first_line_indent;
        let (rule, spacing) = match (info.line_spacing_mode, info.line_spacing) {
            (1, height) => (3, height),
            (3, height) => (4, height),
            (0, 100) => (0, 100),
            (0, 150) => (1, 150),
            (0, 200) => (2, 200),
            (0, percent) => (5, percent),
            _ => (0, 100),
        };
        Self {
            // Newer LibreOffice says "start" (5) and "end" (6), which in the
            // writing from left to right offered here are left and right.
            adjust: match info.para_adjust {
                5 => 0,
                6 => 1,
                other => other,
            },
            outline: info.outline_level,
            left: info.para_left_margin,
            right: info.para_right_margin,
            special: match first {
                0 => 0,
                1.. => 1,
                _ => 2,
            },
            by: first.abs(),
            above: info.para_top_margin,
            below: info.para_bottom_margin,
            rule,
            spacing,
            context: info.para_context_margin,
            widows: info.para_widows > 0 || info.para_orphans > 0,
            keep_next: info.para_keep_together,
            keep_together: !info.para_split,
            break_before: info.break_type == "PAGE_BEFORE",
            no_numbers: !info.para_line_number_count,
            no_hyphens: !info.para_is_hyphenation,
        }
    }

    fn show(&mut self, ui: &mut Ui, texts: &Texts, tab: &mut usize, fresh: bool) {
        tabs(ui, texts, &["paragraph-indents", "paragraph-breaks"], tab);
        if *tab == 1 {
            section(ui, texts, "pagination");
            let widows = ui.checkbox(&mut self.widows, texts.get("widow-control"));
            if fresh {
                widows.request_focus();
            }
            ui.checkbox(&mut self.keep_next, texts.get("keep-next"));
            ui.checkbox(&mut self.keep_together, texts.get("keep-together"));
            ui.checkbox(&mut self.break_before, texts.get("page-break-before"));
            section(ui, texts, "exceptions");
            ui.checkbox(&mut self.no_numbers, texts.get("no-line-numbers"));
            ui.checkbox(&mut self.no_hyphens, texts.get("no-hyphenation"));
            return;
        }
        section(ui, texts, "general");
        egui::Grid::new("general").num_columns(2).show(ui, |ui| {
            // LibreOffice's numbering of ParaAdjust.
            let alignments = [
                (0, "align-left"),
                (3, "align-center"),
                (1, "align-right"),
                (2, "align-justify"),
            ];
            let adjust = choice(ui, texts, "alignment", &mut self.adjust, &alignments);
            if fresh {
                adjust.request_focus();
            }
            ui.end_row();
            let label = ui.label(texts.get("outline-level"));
            let level = |level| match level {
                0 => texts.get("outline-body"),
                level => texts.with("outline-number", "level", &format!("{level}")),
            };
            egui::ComboBox::from_id_salt("outline")
                .selected_text(level(self.outline))
                .width(120.0)
                .show_ui(ui, |ui| {
                    for n in 0..=9 {
                        ui.selectable_value(&mut self.outline, n, level(n));
                    }
                })
                .response
                .labelled_by(label.id);
            ui.end_row();
        });
        section(ui, texts, "indent-section");
        egui::Grid::new("indent").num_columns(4).show(ui, |ui| {
            length(ui, texts, "indent-before", &mut self.left, 0..=15_000);
            let kinds = [
                (0, "special-none"),
                (1, "special-first"),
                (2, "special-hanging"),
            ];
            if choice(ui, texts, "special-indent", &mut self.special, &kinds).changed()
                && self.by == 0
            {
                // Word's half inch.
                self.by = 1270;
            }
            ui.end_row();
            length(ui, texts, "indent-after", &mut self.right, 0..=15_000);
            ui.add_enabled_ui(self.special != 0, |ui| ui.label(texts.get("by")));
            ui.add_enabled_ui(self.special != 0, |ui| {
                length_field(ui, texts, &mut self.by, 0..=5_000)
            });
            ui.end_row();
        });
        section(ui, texts, "spacing");
        egui::Grid::new("spacing").num_columns(4).show(ui, |ui| {
            points(ui, texts, "space-before", &mut self.above);
            let before = self.rule;
            choice(ui, texts, "line-spacing-label", &mut self.rule, &SPACINGS);
            if self.rule != before {
                self.spacing = match self.rule {
                    0 => 100,
                    1 => 150,
                    2 => 200,
                    // 12 points.
                    3 | 4 => 423,
                    _ => 108,
                };
            }
            ui.end_row();
            points(ui, texts, "space-after", &mut self.below);
            if self.rule >= 3 {
                let label = ui.label(texts.get("at"));
                if self.rule == 5 {
                    let mut factor = self.spacing as f32 / 100.0;
                    let field = egui::DragValue::new(&mut factor)
                        .range(0.5..=5.0)
                        .speed(0.01);
                    let response = ui.add(number(field, texts, 2));
                    if response.changed() {
                        self.spacing = (factor * 100.0).round() as i32;
                    }
                    response.labelled_by(label.id);
                } else {
                    point_field(ui, texts, &mut self.spacing).labelled_by(label.id);
                }
            }
            ui.end_row();
        });
        ui.checkbox(&mut self.context, texts.get("context-spacing"));
    }

    fn apply(&self, before: &Self, out: &mut Vec<Cmd>) {
        let first = |p: &Self| match p.special {
            1 => p.by,
            2 => -p.by,
            _ => 0,
        };
        let mut values: Vec<(&str, &str, serde_json::Value)> = [
            ("ParaAdjust", "short", self.adjust, before.adjust),
            ("OutlineLevel", "short", self.outline, before.outline),
            ("ParaLeftMargin", "long", self.left, before.left),
            ("ParaRightMargin", "long", self.right, before.right),
            ("ParaFirstLineIndent", "long", first(self), first(before)),
            ("ParaTopMargin", "long", self.above, before.above),
            ("ParaBottomMargin", "long", self.below, before.below),
        ]
        .into_iter()
        .filter(|(_, _, now, before)| now != before)
        .map(|(name, kind, now, _)| (name, kind, now.into()))
        .collect();
        if (self.rule, self.spacing) != (before.rule, before.spacing) {
            let mode = match self.rule {
                3 => 1,
                4 => 3,
                _ => 0,
            };
            values.push(("LineSpacing", "short", self.spacing.into()));
            values.push(("LineSpacingMode", "short", mode.into()));
        }
        for (name, now, before) in [
            ("ParaContextMargin", self.context, before.context),
            ("ParaKeepTogether", self.keep_next, before.keep_next),
        ] {
            if now != before {
                values.push((name, "boolean", now.into()));
            }
        }
        // These are the opposite of what the box says.
        for (name, now, before) in [
            ("ParaSplit", self.keep_together, before.keep_together),
            ("ParaLineNumberCount", self.no_numbers, before.no_numbers),
            ("ParaIsHyphenation", self.no_hyphens, before.no_hyphens),
        ] {
            if now != before {
                values.push((name, "boolean", (!now).into()));
            }
        }
        if self.widows != before.widows {
            let lines = if self.widows { 2 } else { 0 };
            values.push(("ParaWidows", "byte", lines.into()));
            values.push(("ParaOrphans", "byte", lines.into()));
        }
        if self.break_before != before.break_before {
            let kind = if self.break_before {
                "PAGE_BEFORE"
            } else {
                "NONE"
            };
            values.push(("BreakType", "string", kind.into()));
        }
        if !values.is_empty() {
            out.push(Cmd::with("libregui:paragraph", &values));
        }
    }
}

#[derive(Clone, PartialEq)]
struct Page {
    /// Top, bottom, left, right.
    margins: [i32; 4],
    gutter: i32,
    landscape: bool,
    width: i32,
    height: i32,
}

/// Portrait width and height.
const PAPERS: [(&str, i32, i32); 4] = [
    ("A4", 21000, 29700),
    ("A5", 14800, 21000),
    ("Letter", 21590, 27940),
    ("Legal", 21590, 35560),
];

impl Page {
    fn of(info: &Info) -> Self {
        Self {
            margins: [
                info.top_margin,
                info.bottom_margin,
                info.left_margin,
                info.right_margin,
            ],
            gutter: info.gutter_margin,
            landscape: info.is_landscape,
            width: info.width,
            height: info.height,
        }
    }

    /// Whether at least a centimetre of text is left each way.
    fn fits(&self) -> bool {
        let [top, bottom, left, right] = self.margins;
        left + right + self.gutter <= self.width - 1000 && top + bottom <= self.height - 1000
    }

    fn turn(&mut self, landscape: bool) {
        if self.landscape != landscape {
            self.landscape = landscape;
            std::mem::swap(&mut self.width, &mut self.height);
        }
    }

    fn show(&mut self, ui: &mut Ui, texts: &Texts, tab: &mut usize, fresh: bool) {
        tabs(ui, texts, &["group-margins", "paper-tab"], tab);
        if *tab == 0 {
            section(ui, texts, "group-margins");
            egui::Grid::new("margins").num_columns(4).show(ui, |ui| {
                let [top, bottom, left, right] = &mut self.margins;
                let first = length(ui, texts, "margin-top", top, 0..=50_000);
                if fresh {
                    first.request_focus();
                }
                length(ui, texts, "margin-bottom", bottom, 0..=50_000);
                ui.end_row();
                length(ui, texts, "margin-left", left, 0..=50_000);
                length(ui, texts, "margin-right", right, 0..=50_000);
                ui.end_row();
                length(ui, texts, "gutter", &mut self.gutter, 0..=10_000);
                ui.end_row();
            });
            section(ui, texts, "orientation");
            ui.horizontal(|ui| {
                for (landscape, key) in [(false, "portrait"), (true, "landscape")] {
                    let chosen = self.landscape == landscape;
                    if ui.selectable_label(chosen, texts.get(key)).clicked() {
                        self.turn(landscape);
                    }
                }
            });
        } else {
            section(ui, texts, "paper-size");
            let (short, long) = (self.width.min(self.height), self.width.max(self.height));
            let current = PAPERS
                .iter()
                .find(|(_, w, h)| (w - short).abs() < 10 && (h - long).abs() < 10);
            let custom = texts.get("paper-custom");
            let shown = current.map_or(custom.as_str(), |&(name, ..)| name);
            let combo = egui::ComboBox::from_id_salt("paper")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for &(name, width, height) in &PAPERS {
                        let chosen = current.is_some_and(|&(n, ..)| n == name);
                        if ui.selectable_label(chosen, name).clicked() {
                            (self.width, self.height) = (width, height);
                            if self.landscape {
                                std::mem::swap(&mut self.width, &mut self.height);
                            }
                        }
                    }
                });
            named(&combo.response, texts.get("paper-size"));
            if fresh {
                combo.response.request_focus();
            }
            egui::Grid::new("paper-size").num_columns(2).show(ui, |ui| {
                length(ui, texts, "width", &mut self.width, 5_000..=200_000);
                ui.end_row();
                length(ui, texts, "height", &mut self.height, 5_000..=200_000);
                ui.end_row();
            });
            self.landscape = self.width > self.height;
        }
        if !self.fits() {
            ui.colored_label(ui.visuals().error_fg_color, texts.get("margins-too-large"));
        }
    }

    fn apply(&self, before: &Self, out: &mut Vec<Cmd>) {
        let mut values: Vec<(&str, &str, serde_json::Value)> = Vec::new();
        let names = ["TopMargin", "BottomMargin", "LeftMargin", "RightMargin"];
        for ((name, now), before) in names.into_iter().zip(self.margins).zip(before.margins) {
            if now != before {
                values.push((name, "long", now.into()));
            }
        }
        if self.gutter != before.gutter {
            values.push(("GutterMargin", "long", self.gutter.into()));
        }
        let size = |p: &Self| (p.width, p.height, p.landscape);
        if size(self) != size(before) {
            values.push(("IsLandscape", "boolean", self.landscape.into()));
            values.push(("Width", "long", self.width.into()));
            values.push(("Height", "long", self.height.into()));
        }
        if !values.is_empty() {
            out.push(Cmd::with("libregui:page", &values));
        }
    }
}

fn twips_to_hmm(value: i32) -> i32 {
    (f64::from(value) * 2540.0 / 1440.0).round() as i32
}

fn hmm_to_twips(value: i32) -> i32 {
    (f64::from(value) * 1440.0 / 2540.0).round() as i32
}

/// A slide object's geometry, with lengths edited in 1/100 mm.
#[derive(Clone, PartialEq)]
struct Place {
    object: Object,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    /// Counterclockwise in 1/100 degree.
    angle: i32,
    lock: bool,
}

impl Place {
    fn of(object: Object) -> Self {
        let area = object.area;
        Self {
            object,
            x: twips_to_hmm(area.x),
            y: twips_to_hmm(area.y),
            width: twips_to_hmm(area.width),
            height: twips_to_hmm(area.height),
            angle: object.angle.rem_euclid(36_000),
            lock: false,
        }
    }

    fn show(&mut self, ui: &mut Ui, texts: &Texts, fresh: bool) {
        egui::Grid::new("place-size").num_columns(2).show(ui, |ui| {
            let response = length(ui, texts, "height", &mut self.height, 1..=1_000_000);
            if fresh {
                response.request_focus();
            }
            if response.changed() {
                self.keep_ratio(false);
            }
            ui.end_row();
            let response = length(ui, texts, "width", &mut self.width, 1..=1_000_000);
            if response.changed() {
                self.keep_ratio(true);
            }
            ui.end_row();
        });
        ui.horizontal(|ui| {
            let label = ui.label(texts.get("place-turn"));
            let mut degrees = self.angle as f32 / 100.0;
            let field = egui::DragValue::new(&mut degrees)
                .range(0.0..=360.0)
                .speed(1.0)
                .suffix(" °");
            let response = ui.add(number(field, texts, 2)).labelled_by(label.id);
            if response.changed() {
                self.angle = ((degrees * 100.0).round() as i32).rem_euclid(36_000);
            }
        });
        ui.checkbox(&mut self.lock, texts.get("place-lock"));
        egui::Grid::new("place-position")
            .num_columns(2)
            .show(ui, |ui| {
                length(ui, texts, "place-x", &mut self.x, -1_000_000..=1_000_000);
                ui.end_row();
                length(ui, texts, "place-y", &mut self.y, -1_000_000..=1_000_000);
                ui.end_row();
            });
    }

    /// Adjusts the other side after an edit while the aspect ratio is locked.
    fn keep_ratio(&mut self, width_changed: bool) {
        if !self.lock {
            return;
        }
        let area = self.object.area;
        if width_changed && area.width > 0 {
            self.height = (f64::from(self.width) * f64::from(area.height) / f64::from(area.width))
                .round() as i32;
            self.height = self.height.clamp(1, 1_000_000);
        } else if !width_changed && area.height > 0 {
            self.width = (f64::from(self.height) * f64::from(area.width) / f64::from(area.height))
                .round() as i32;
            self.width = self.width.clamp(1, 1_000_000);
        }
    }

    fn apply(&self, before: &Self, out: &mut Vec<Cmd>) {
        let original = before.object.area;
        // Keep the exact protocol value for an untouched field. Converting it
        // to hmm and back could otherwise move it by a twip.
        let converted = |now: i32, old: i32, original: i32| {
            if now == old {
                original
            } else {
                hmm_to_twips(now)
            }
        };
        let area = protocol::Area {
            x: converted(self.x, before.x, original.x),
            y: converted(self.y, before.y, original.y),
            width: converted(self.width, before.width, original.width),
            height: converted(self.height, before.height, original.height),
        };
        let mut values: Vec<(&str, &str, serde_json::Value)> = Vec::new();
        for (name, now, old) in [
            ("TransformPosX", area.x, original.x),
            ("TransformPosY", area.y, original.y),
            ("TransformWidth", area.width, original.width),
            ("TransformHeight", area.height, original.height),
        ] {
            if now != old {
                values.push((name, "long", now.into()));
            }
        }
        if self.angle != before.angle {
            values.push(("TransformRotationAngle", "long", self.angle.into()));
            values.push((
                "TransformRotationX",
                "long",
                (area.x + area.width / 2).into(),
            ));
            values.push((
                "TransformRotationY",
                "long",
                (area.y + area.height / 2).into(),
            ));
        }
        if !values.is_empty() {
            out.push(Cmd::with(".uno:TransformDialog", &values));
        }
    }
}

/// Custom slide dimensions in 1/100 mm.
#[derive(Clone, PartialEq)]
struct SlideSize {
    width: i32,
    height: i32,
    landscape: bool,
}

impl SlideSize {
    fn of((width, height): (i32, i32)) -> Self {
        Self {
            // `getDocumentSize` includes the right and bottom extent, one
            // twip beyond the slide's width and height.
            width: twips_to_hmm(width.saturating_sub(1)),
            height: twips_to_hmm(height.saturating_sub(1)),
            landscape: width > height,
        }
    }

    fn turn(&mut self, landscape: bool) {
        if self.landscape != landscape {
            self.landscape = landscape;
            std::mem::swap(&mut self.width, &mut self.height);
        }
    }

    fn show(&mut self, ui: &mut Ui, texts: &Texts, fresh: bool) {
        egui::Grid::new("slide-size").num_columns(2).show(ui, |ui| {
            let response = length(ui, texts, "width", &mut self.width, 2_000..=142_000);
            if fresh {
                response.request_focus();
            }
            ui.end_row();
            length(ui, texts, "height", &mut self.height, 2_000..=142_000);
            ui.end_row();
        });
        self.landscape = self.width > self.height;
        section(ui, texts, "orientation");
        ui.horizontal(|ui| {
            for (landscape, key) in [(false, "portrait"), (true, "landscape")] {
                let chosen = self.landscape == landscape;
                if ui.selectable_label(chosen, texts.get(key)).clicked() {
                    self.turn(landscape);
                }
            }
        });
    }

    fn apply(&self, before: &Self, out: &mut Vec<Cmd>) {
        if self == before {
            return;
        }
        out.push(Cmd::with(
            ".uno:AttributePageSize",
            &[
                ("AttributePageSize.Width", "long", self.width.into()),
                ("AttributePageSize.Height", "long", self.height.into()),
            ],
        ));
    }
}

/// Duration of one effect in the animation pane.
struct AnimationTiming {
    index: usize,
    duration: f32,
}

impl AnimationTiming {
    fn show(&mut self, ui: &mut Ui, texts: &Texts, fresh: bool) {
        ui.horizontal(|ui| {
            let label = ui.label(texts.get("animation-duration"));
            let field = egui::DragValue::new(&mut self.duration)
                .range(0.0..=60.0)
                .speed(0.1)
                .suffix(" s");
            let response = ui.add(number(field, texts, 2)).labelled_by(label.id);
            if fresh {
                response.request_focus();
            }
        });
    }

    fn apply(&self, out: &mut Vec<Cmd>) {
        out.push(Cmd::with(
            "libregui:duration-effect",
            &[
                ("Index", "long", self.index.into()),
                ("Duration", "float", self.duration.max(0.0).into()),
            ],
        ));
    }
}

/// Transition duration and the choice of manual or automatic advance.
struct SlideTiming {
    transition: f32,
    automatic: bool,
    after: i32,
}

impl SlideTiming {
    fn show(&mut self, ui: &mut Ui, texts: &Texts, fresh: bool) {
        ui.horizontal(|ui| {
            let label = ui.label(texts.get("transition-duration"));
            let field = egui::DragValue::new(&mut self.transition)
                .range(0.0..=60.0)
                .speed(0.1)
                .suffix(" s");
            let response = ui.add(number(field, texts, 1)).labelled_by(label.id);
            if fresh {
                response.request_focus();
            }
        });
        ui.separator();
        ui.radio_value(&mut self.automatic, false, texts.get("transition-on-click"));
        ui.horizontal(|ui| {
            ui.radio_value(&mut self.automatic, true, texts.get("transition-after"));
            ui.add_enabled_ui(self.automatic, |ui| {
                let field = egui::DragValue::new(&mut self.after)
                    .range(0..=3600)
                    .suffix(" s");
                ui.add(number(field, texts, 0));
            });
        });
    }

    fn apply(&self, out: &mut Vec<Cmd>) {
        let change = if self.automatic { 1 } else { 0 };
        out.push(Cmd::with(
            "libregui:set-slide",
            &[
                (
                    "TransitionDuration",
                    "float",
                    self.transition.max(0.0).into(),
                ),
                ("Change", "long", change.into()),
                ("Duration", "long", self.after.clamp(0, 3600).into()),
            ],
        ));
    }
}

/// The footer fields supported by `libregui:set-slide`.
#[derive(Clone, PartialEq)]
struct SlideFooter {
    date_time: bool,
    fixed: bool,
    date_time_text: String,
    page_number: bool,
    footer: bool,
    footer_text: String,
}

impl SlideFooter {
    fn of(info: &SlideInfo) -> Self {
        Self {
            date_time: info.is_date_time_visible,
            fixed: info.is_date_time_fixed,
            date_time_text: info.date_time_text.clone(),
            page_number: info.is_page_number_visible,
            // LibreOffice can report a visible footer whose text is empty.
            footer: info.is_footer_visible && !info.footer_text.is_empty(),
            footer_text: info.footer_text.clone(),
        }
    }

    fn show(&mut self, ui: &mut Ui, texts: &Texts, fresh: bool) {
        let response = ui.checkbox(&mut self.date_time, texts.get("date-time-menu"));
        if fresh {
            response.request_focus();
        }
        let date_time = self.date_time;
        ui.add_enabled_ui(date_time, |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.fixed, false, texts.get("footer-date-automatic"));
                let fixed = ui.radio_value(&mut self.fixed, true, texts.get("footer-date-fixed"));
                let enabled = self.fixed;
                ui.add_enabled_ui(enabled, |ui| {
                    field(ui, &mut self.date_time_text, 180.0, false).labelled_by(fixed.id);
                });
            });
        });
        ui.checkbox(&mut self.page_number, texts.get("footer-page-number"));
        ui.horizontal(|ui| {
            let footer = ui.checkbox(&mut self.footer, texts.get("footer"));
            let enabled = self.footer;
            ui.add_enabled_ui(enabled, |ui| {
                field(ui, &mut self.footer_text, 280.0, false).labelled_by(footer.id);
            });
        });
    }

    fn apply(&self, answer: Answer, out: &mut Vec<Cmd>) {
        let mut values: Vec<(&str, &str, serde_json::Value)> = vec![
            ("IsDateTimeVisible", "boolean", self.date_time.into()),
            ("IsDateTimeFixed", "boolean", self.fixed.into()),
            (
                "DateTimeText",
                "string",
                self.date_time_text.as_str().into(),
            ),
            ("IsPageNumberVisible", "boolean", self.page_number.into()),
            (
                "IsFooterVisible",
                "boolean",
                (self.footer && !self.footer_text.is_empty()).into(),
            ),
            ("FooterText", "string", self.footer_text.as_str().into()),
        ];
        if answer == Answer::Extra {
            values.push(("All", "boolean", true.into()));
        }
        out.push(Cmd::with("libregui:set-slide", &values));
    }
}

/// Where a link leads, as Word's column "Link to".
#[derive(Clone, Copy, PartialEq)]
enum Target {
    Web,
    Document,
    Mail,
}

struct Link {
    /// The cursor is on a link already.
    editing: bool,
    target: Target,
    text: String,
    address: String,
    subject: String,
    headings: Vec<String>,
}

impl Link {
    fn of(info: &Info) -> Self {
        let url = &info.hyper_link_url;
        let mut link = Self {
            editing: !url.is_empty(),
            target: Target::Web,
            text: info.selection.clone(),
            address: url.clone(),
            subject: String::new(),
            headings: info.headings.clone(),
        };
        if let Some(mail) = url.strip_prefix("mailto:") {
            let (address, subject) = mail.split_once("?subject=").unwrap_or((mail, ""));
            link.target = Target::Mail;
            link.address = address.to_owned();
            link.subject = subject.to_owned();
        } else if url.starts_with('#') {
            link.target = Target::Document;
        }
        link
    }

    fn show(&mut self, ui: &mut Ui, texts: &Texts, fresh: bool) {
        // As tall for every kind of target, so that nothing jumps.
        ui.set_max_height(230.0);
        ui.set_min_height(230.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(130.0);
                ui.label(texts.get("link-to"));
                for (target, key) in [
                    (Target::Web, "link-web"),
                    (Target::Document, "link-document"),
                    (Target::Mail, "link-mail"),
                ] {
                    let chosen = self.target == target;
                    if ui.selectable_label(chosen, texts.get(key)).clicked() && !chosen {
                        self.target = target;
                        self.address.clear();
                    }
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                let label = ui.label(texts.get("link-text"));
                field(ui, &mut self.text, 340.0, false).labelled_by(label.id);
                ui.add_space(4.0);
                match self.target {
                    Target::Web => {
                        let label = ui.label(texts.get("link-address"));
                        field(ui, &mut self.address, 340.0, fresh).labelled_by(label.id);
                        if ui.button(texts.get("link-browse")).clicked()
                            && let Some(path) = rfd::FileDialog::new().pick_file()
                            && let Ok(url) = url::Url::from_file_path(path)
                        {
                            self.address = url.into();
                        }
                    }
                    Target::Document => {
                        ui.label(texts.get("link-place"));
                        if self.headings.is_empty() {
                            ui.label(texts.get("link-no-headings"));
                        }
                        list(ui, ui.scope_id().with("headings"), 120.0, 336.0, |ui| {
                            for heading in &self.headings {
                                let url = format!("#{heading}|outline");
                                let chosen = self.address == url;
                                let item = ui.selectable_label(chosen, heading);
                                if item.clicked() {
                                    self.address = url;
                                    if self.text.is_empty() {
                                        self.text.clone_from(heading);
                                    }
                                }
                            }
                        });
                    }
                    Target::Mail => {
                        let label = ui.label(texts.get("link-mail-address"));
                        field(ui, &mut self.address, 340.0, fresh).labelled_by(label.id);
                        let label = ui.label(texts.get("link-subject"));
                        field(ui, &mut self.subject, 340.0, false).labelled_by(label.id);
                    }
                }
            });
        });
    }

    /// The address as LibreOffice wants it.
    fn url(&self) -> String {
        let address = self.address.trim();
        match self.target {
            Target::Document => address.to_owned(),
            Target::Mail => {
                let address = address.trim_start_matches("mailto:");
                match self.subject.trim() {
                    "" => format!("mailto:{address}"),
                    subject => format!("mailto:{address}?subject={subject}"),
                }
            }
            // As Word completes what is typed without a scheme.
            Target::Web if address.contains(':') => address.to_owned(),
            Target::Web if address.contains('@') => format!("mailto:{address}"),
            Target::Web => format!("https://{address}"),
        }
    }

    fn apply(&self, out: &mut Vec<Cmd>) {
        let address = self.address.trim();
        if address.is_empty() {
            return;
        }
        let text = if self.text.is_empty() {
            address
        } else {
            &self.text
        };
        out.push(Cmd::with(
            "libregui:link",
            &[
                ("Text", "string", text.into()),
                ("URL", "string", self.url().into()),
            ],
        ));
    }
}

/// Word's "Insert Table".
fn table(
    ui: &mut Ui,
    texts: &Texts,
    columns: &mut u32,
    rows: &mut u32,
    column_width: &mut i32,
    allow_column_width: bool,
    fresh: bool,
) {
    section(ui, texts, "table-dimensions");
    egui::Grid::new("table-dimensions")
        .num_columns(2)
        .show(ui, |ui| {
            for (value, key, most) in [(columns, "table-columns", 63), (rows, "table-rows", 500)] {
                let label = ui.label(texts.get(key));
                let response = ui.add(egui::DragValue::new(value).range(1..=most).speed(0.05));
                if fresh && key == "table-columns" {
                    response.request_focus();
                }
                response.labelled_by(label.id);
                ui.end_row();
            }
        });
    if allow_column_width {
        section(ui, texts, "table-autofit");
        ui.horizontal(|ui| {
            let label = ui.label(texts.get("table-column-width"));
            let (per_unit, unit) = unit(texts);
            let mut shown = *column_width as f32 / per_unit;
            let automatic = texts.get("table-auto");
            let comma = texts.decimal_comma();
            let field = egui::DragValue::new(&mut shown)
                .range(0.0..=(30_000.0 / per_unit))
                .speed(0.01)
                .custom_formatter(move |value, _| {
                    if value <= 0.0 {
                        return automatic.clone();
                    }
                    let text = format!("{value:.2}{unit}");
                    if comma { text.replace('.', ",") } else { text }
                })
                .custom_parser(|text| text.trim().replace(',', ".").parse().ok());
            let response = ui.add(field);
            if response.changed() {
                *column_width = (shown * per_unit).round() as i32;
            }
            response.labelled_by(label.id);
        });
    }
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

/// How many 1/100 mm the region's unit of length has, and its sign.
fn unit(texts: &Texts) -> (f32, &'static str) {
    if texts.metric() {
        (1000.0, " cm")
    } else {
        (2540.0, "\"")
    }
}

fn length_field(
    ui: &mut Ui,
    texts: &Texts,
    value: &mut i32,
    range: std::ops::RangeInclusive<i32>,
) -> egui::Response {
    let (per_unit, unit) = unit(texts);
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
    response
}

/// Label and field for a length in 1/100 mm, shown in centimetres or inches.
fn length(
    ui: &mut Ui,
    texts: &Texts,
    name: &str,
    value: &mut i32,
    range: std::ops::RangeInclusive<i32>,
) -> egui::Response {
    let label = ui.label(texts.get(name));
    length_field(ui, texts, value, range).labelled_by(label.id)
}

fn point_field(ui: &mut Ui, texts: &Texts, value: &mut i32) -> egui::Response {
    let per_point = 2540.0 / 72.0;
    let mut shown = *value as f32 / per_point;
    let field = egui::DragValue::new(&mut shown)
        .range(0.0..=1584.0)
        .suffix(" pt");
    let response = ui.add(number(field, texts, 0));
    if response.changed() {
        *value = (shown * per_point).round() as i32;
    }
    response
}

/// Label and field for a length in 1/100 mm, shown in points.
fn points(ui: &mut Ui, texts: &Texts, name: &str, value: &mut i32) {
    let label = ui.label(texts.get(name));
    point_field(ui, texts, value).labelled_by(label.id);
}

#[cfg(test)]
mod tests {
    use protocol::Area;
    use serde_json::{Value, json};

    use super::*;

    fn object() -> Object {
        Object {
            area: Area {
                x: 100,
                y: 200,
                width: 400,
                height: 300,
            },
            angle: 0,
            kind: 33,
        }
    }

    fn command(command: Cmd) -> (&'static str, Value) {
        match command {
            Cmd::With { name, arguments } => (
                name,
                serde_json::from_str(&arguments).expect("valid arguments"),
            ),
            other => panic!("expected a command with arguments, got {other:?}"),
        }
    }

    #[test]
    fn start_and_end_are_left_and_right() {
        for (reported, offered) in [(0, 0), (5, 0), (1, 1), (6, 1), (3, 3)] {
            let info = Info {
                para_adjust: reported,
                ..Info::default()
            };
            assert_eq!(Paragraph::of(&info).adjust, offered);
        }
    }

    #[test]
    fn slide_lengths_convert_between_twips_and_hmm() {
        assert_eq!(twips_to_hmm(1_440), 2_540);
        assert_eq!(twips_to_hmm(19_201), 33_868);
        assert_eq!(hmm_to_twips(2_540), 1_440);
        assert_eq!(hmm_to_twips(33_867), 19_200);
        assert_eq!(hmm_to_twips(10_000), 5_669);
    }

    #[test]
    fn place_sends_only_changed_values_and_preserves_untouched_twips() {
        let before = Place::of(object());
        let mut out = Vec::new();
        before.apply(&before, &mut out);
        assert!(out.is_empty());

        let mut now = before.clone();
        now.width = 10_000;
        now.apply(&before, &mut out);
        assert_eq!(out.len(), 1);
        let (name, arguments) = command(out.remove(0));
        assert_eq!(name, ".uno:TransformDialog");
        assert_eq!(
            arguments,
            json!({"TransformWidth": {"type": "long", "value": 5_669}})
        );
    }

    #[test]
    fn place_rotation_includes_its_center() {
        let before = Place::of(object());
        let mut now = before.clone();
        now.angle = 4_500;
        let mut out = Vec::new();
        now.apply(&before, &mut out);
        let (name, arguments) = command(out.remove(0));
        assert_eq!(name, ".uno:TransformDialog");
        assert_eq!(
            arguments,
            json!({
                "TransformRotationAngle": {"type": "long", "value": 4_500},
                "TransformRotationX": {"type": "long", "value": 300},
                "TransformRotationY": {"type": "long", "value": 350}
            })
        );
    }

    #[test]
    fn place_lock_adjusts_the_other_dimension() {
        let mut place = Place::of(object());
        place.lock = true;
        place.width = 1_000;
        place.keep_ratio(true);
        assert_eq!(place.height, 750);
        place.height = 1_000;
        place.keep_ratio(false);
        assert_eq!(place.width, 1_333);
    }

    #[test]
    fn custom_slide_size_uses_hmm_and_orientation_swaps_dimensions() {
        let standard = SlideSize::of((14_401, 10_801));
        assert_eq!((standard.width, standard.height), (25_400, 19_050));
        let before = SlideSize::of((19_201, 10_801));
        assert_eq!((before.width, before.height), (33_867, 19_050));
        assert!(before.landscape);
        let mut out = Vec::new();
        before.apply(&before, &mut out);
        assert!(out.is_empty());

        let mut now = before.clone();
        now.turn(false);
        assert_eq!((now.width, now.height), (19_050, 33_867));
        assert!(!now.landscape);
        now.apply(&before, &mut out);
        let (name, arguments) = command(out.remove(0));
        assert_eq!(name, ".uno:AttributePageSize");
        assert_eq!(
            arguments,
            json!({
                "AttributePageSize.Width": {"type": "long", "value": 19_050},
                "AttributePageSize.Height": {"type": "long", "value": 33_867}
            })
        );
        assert!(out.is_empty());

        let mut resized = before.clone();
        resized.width = 30_000;
        resized.apply(&before, &mut out);
        assert_eq!(out.len(), 1, "size alone needs no orientation command");
    }

    #[test]
    fn slide_table_never_uses_the_writer_column_width_helper() {
        for (allow_column_width, expected) in
            [(true, "libregui:table"), (false, ".uno:InsertTable")]
        {
            let dialog = Dialog::of(Body::Table {
                columns: 3,
                rows: 2,
                column_width: 1_000,
                allow_column_width,
            });
            let mut out = Vec::new();
            dialog.apply(&Texts::new("en"), Answer::Ok, &mut out);
            let (name, _) = command(out.remove(0));
            assert_eq!(name, expected);
        }
    }

    #[test]
    fn footer_requires_text_and_all_is_only_for_extra() {
        let info = SlideInfo {
            is_date_time_visible: true,
            is_date_time_fixed: true,
            date_time_text: "today".into(),
            is_page_number_visible: true,
            is_footer_visible: true,
            footer_text: "Test".into(),
            ..SlideInfo::default()
        };
        let footer = SlideFooter::of(&info);
        assert!(footer.footer);
        let mut out = Vec::new();
        footer.apply(Answer::Ok, &mut out);
        let (name, arguments) = command(out.remove(0));
        assert_eq!(name, "libregui:set-slide");
        assert_eq!(
            arguments,
            json!({
                "IsDateTimeVisible": {"type": "boolean", "value": true},
                "IsDateTimeFixed": {"type": "boolean", "value": true},
                "DateTimeText": {"type": "string", "value": "today"},
                "IsPageNumberVisible": {"type": "boolean", "value": true},
                "IsFooterVisible": {"type": "boolean", "value": true},
                "FooterText": {"type": "string", "value": "Test"}
            })
        );

        footer.apply(Answer::Extra, &mut out);
        let (_, arguments) = command(out.remove(0));
        assert_eq!(arguments["All"], json!({"type": "boolean", "value": true}));

        let empty = SlideFooter::of(&SlideInfo {
            is_footer_visible: true,
            ..SlideInfo::default()
        });
        assert!(!empty.footer);
        let mut checked = empty.clone();
        checked.footer = true;
        checked.apply(Answer::Ok, &mut out);
        let (_, arguments) = command(out.remove(0));
        assert_eq!(
            arguments["IsFooterVisible"],
            json!({"type": "boolean", "value": false})
        );
    }
}
