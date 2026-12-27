// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The ribbon: tabs and groups that shrink and collapse when space runs out.

use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui::{
    self, Color32, FontId, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, vec2,
};

use crate::commands::{self, Cmd, Command, SIZES};
use crate::i18n::Texts;
use crate::icons::{self, Icon};
use crate::keytips::{Act, Level, Tips};
use crate::state::Formatting;

const GROUP_HEIGHT: f32 = 56.0;
pub const ACCENT: Color32 = Color32::from_rgb(0, 95, 184);
pub const ACCENT_ON_DARK: Color32 = Color32::from_rgb(105, 180, 255);
/// Name, colour as LibreOffice counts it.
pub const COLORS: [i32; 16] = [
    0x000000, 0x595959, 0xa6a6a6, 0xffffff, 0xc00000, 0xff0000, 0xffc000, 0xffff00, 0x92d050,
    0x00b050, 0x00b0f0, 0x0070c0, 0x002060, 0x7030a0, 0x2f5496, 0x833c0b,
];
/// Largest table the grid offers.
const GRID: (u32, u32) = (10, 8);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Home,
    Insert,
    Layout,
    References,
    Review,
    View,
    Table,
    Picture,
}

impl Tab {
    fn key(self) -> &'static str {
        match self {
            Tab::Home => "tab-home",
            Tab::Insert => "tab-insert",
            Tab::Layout => "tab-layout",
            Tab::References => "tab-references",
            Tab::Review => "tab-review",
            Tab::View => "tab-view",
            Tab::Table => "tab-table",
            Tab::Picture => "tab-picture",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Group {
    Clipboard,
    Font,
    Paragraph,
    Styles,
    Editing,
    Pages,
    Tables,
    Illustrations,
    Links,
    HeaderFooter,
    PageSetup,
    Zoom,
    Show,
    RowsColumns,
    Delete,
    Wrap,
    Contents,
    Footnotes,
    Proofing,
    Comments,
    Tracking,
    Changes,
}

impl Group {
    fn key(self) -> &'static str {
        match self {
            Group::Clipboard => "group-clipboard",
            Group::Font => "group-font",
            Group::Paragraph => "group-paragraph",
            Group::Styles => "group-styles",
            Group::Editing => "group-editing",
            Group::Pages => "group-pages",
            Group::Tables => "group-tables",
            Group::Illustrations => "group-illustrations",
            Group::Links => "group-links",
            Group::HeaderFooter => "group-header-footer",
            Group::PageSetup => "group-page-setup",
            Group::Zoom => "group-zoom",
            Group::Show => "group-show",
            Group::RowsColumns => "group-rows-columns",
            Group::Delete => "group-delete",
            Group::Wrap => "group-wrap",
            Group::Contents => "group-contents",
            Group::Footnotes => "group-footnotes",
            Group::Proofing => "group-proofing",
            Group::Comments => "group-comments",
            Group::Tracking => "group-tracking",
            Group::Changes => "group-changes",
        }
    }

    /// The dialog behind the small arrow.
    fn launcher(self) -> Option<&'static str> {
        match self {
            Group::Font => Some("font-dialog"),
            Group::Paragraph => Some("paragraph-dialog"),
            _ => None,
        }
    }
}

/// One step of shrinking. Steps apply in order until the ribbon fits.
#[derive(Clone, Copy)]
enum Step {
    Gallery(usize),
    Collapse(Group),
}

fn groups(tab: Tab) -> (&'static [Group], &'static [Step]) {
    use Group as G;
    use Step::{Collapse, Gallery};
    match tab {
        Tab::Home => (
            &[G::Clipboard, G::Font, G::Paragraph, G::Styles, G::Editing],
            // Clipboard and editing are narrower open than collapsed.
            &[
                Gallery(4),
                Gallery(2),
                Collapse(G::Paragraph),
                Collapse(G::Font),
                Collapse(G::Styles),
            ],
        ),
        Tab::Insert => (
            &[
                G::Pages,
                G::Tables,
                G::Illustrations,
                G::Links,
                G::Comments,
                G::HeaderFooter,
            ],
            &[
                Collapse(G::Comments),
                Collapse(G::HeaderFooter),
                Collapse(G::Links),
                Collapse(G::Illustrations),
            ],
        ),
        Tab::Layout => (&[G::PageSetup], &[]),
        Tab::References => (&[G::Contents, G::Footnotes], &[]),
        Tab::Review => (
            &[G::Proofing, G::Comments, G::Tracking, G::Changes],
            &[
                Collapse(G::Changes),
                Collapse(G::Tracking),
                Collapse(G::Proofing),
            ],
        ),
        Tab::View => (&[G::Zoom, G::Show], &[Collapse(G::Show)]),
        Tab::Table => (&[G::RowsColumns, G::Delete], &[Collapse(G::Delete)]),
        Tab::Picture => (&[G::Wrap], &[]),
    }
}

/// How a group is shown: the number of gallery tiles, or collapsed.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Shape {
    Open(usize),
    Collapsed,
}

fn shapes(tab: Tab, steps: usize) -> Vec<(Group, Shape)> {
    let (groups, all) = groups(tab);
    let steps = &all[..steps.min(all.len())];
    groups
        .iter()
        .map(|&group| {
            let mut shape = Shape::Open(if group == Group::Styles { 6 } else { 0 });
            for step in steps {
                match *step {
                    Step::Gallery(tiles) if group == Group::Styles => shape = Shape::Open(tiles),
                    Step::Collapse(collapsed) if collapsed == group => shape = Shape::Collapsed,
                    _ => {}
                }
            }
            (group, shape)
        })
        .collect()
}

#[derive(Default)]
pub struct Ribbon {
    pub tab: Tab,
    /// Only the tabs are shown.
    pub hidden: bool,
    /// The current tab, where F6 puts the keyboard.
    pub focus_target: Option<egui::Id>,
    /// Measured widths; a shape that was never shown counts as zero wide.
    widths: HashMap<(Group, Shape), f32>,
}

/// What the drawing functions need.
struct Draw<'a> {
    tab: Tab,
    tips: &'a mut Tips,
    /// Which letters the drawn commands belong to.
    level: Level,
    texts: &'a Texts,
    format: &'a Formatting,
    out: &'a mut Vec<Cmd>,
}

impl Ribbon {
    /// For another language, whose labels are of other widths.
    pub fn forget_widths(&mut self) {
        self.widths.clear();
    }

    /// The row of tabs, with the File menu first.
    pub fn tabs(
        &mut self,
        ui: &mut Ui,
        texts: &Texts,
        format: &Formatting,
        recent: &[PathBuf],
        tips: &mut Tips,
        out: &mut Vec<Cmd>,
    ) {
        let mut draw = Draw {
            tab: self.tab,
            tips,
            level: Level::File,
            texts,
            format,
            out,
        };
        let mut tabs = vec![
            Tab::Home,
            Tab::Insert,
            Tab::Layout,
            Tab::References,
            Tab::Review,
            Tab::View,
        ];
        if format.in_table() {
            tabs.push(Tab::Table);
        }
        if format.at_image() {
            tabs.push(Tab::Picture);
        }
        // A contextual tab goes away with its context.
        if !tabs.contains(&self.tab) {
            self.tab = Tab::Home;
        }
        ui.horizontal(|ui| {
            let file = ui.menu_button(texts.get("tab-file"), |ui| {
                for id in [
                    "new",
                    "open",
                    "save",
                    "save-as",
                    "save-docx",
                    "export-pdf",
                    "print",
                    "close-document",
                    "options",
                ] {
                    draw.entry(ui, id);
                }
                if recent.is_empty() {
                    return;
                }
                ui.separator();
                ui.weak(texts.get("recent"));
                for path in recent {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    let entry = ui.button(name).on_hover_text(path.display().to_string());
                    if entry.clicked() {
                        draw.out.push(Cmd::Open(path.clone()));
                        ui.close();
                    }
                }
            });
            focus_ring(ui, &file.response);
            let menu = egui::Popup::default_response_id(&file.response);
            draw.tips.offer(
                Level::Tabs,
                texts.attribute("tab-file", "tip"),
                file.response.rect,
                Act::File(menu),
            );
            for tab in tabs {
                let mut name = RichText::new(texts.get(tab.key()));
                if matches!(tab, Tab::Table | Tab::Picture) {
                    name = name.color(accent(ui));
                }
                let response = ui.selectable_label(self.tab == tab && !self.hidden, name);
                focus_ring(ui, &response);
                if self.tab == tab {
                    self.focus_target = Some(response.id);
                }
                draw.tips.offer(
                    Level::Tabs,
                    texts.attribute(tab.key(), "tip"),
                    response.rect,
                    Act::Tab(tab),
                );
                if response.double_clicked() {
                    self.hidden = !self.hidden;
                } else if response.clicked() {
                    self.tab = tab;
                }
            }
        });
    }

    /// The groups of the current tab.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        texts: &Texts,
        format: &Formatting,
        tips: &mut Tips,
        out: &mut Vec<Cmd>,
    ) {
        if self.hidden {
            return;
        }
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        let steps = self.fit(ui.available_width(), ui.spacing().item_spacing.x);
        let mut draw = Draw {
            tab: self.tab,
            tips,
            level: Level::Commands,
            texts,
            format,
            out,
        };
        // Below the smallest shape the ribbon scrolls.
        egui::ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal_top(|ui| {
                for (group, shape) in shapes(self.tab, steps) {
                    let width = draw.group(ui, group, shape).rect.width();
                    if self.widths.insert((group, shape), width) != Some(width) {
                        ui.ctx().request_repaint();
                    }
                    ui.separator();
                }
            });
        });
    }

    /// The fewest steps with which the measured groups fit into `available`.
    fn fit(&self, available: f32, spacing: f32) -> usize {
        // A separator and the spacing around it.
        let between = 6.0 + 2.0 * spacing;
        let all = groups(self.tab).1.len();
        (0..=all)
            .find(|&steps| {
                let needed: f32 = shapes(self.tab, steps)
                    .iter()
                    .map(|key| self.widths.get(key).copied().unwrap_or(0.0) + between)
                    .sum();
                needed <= available
            })
            .unwrap_or(all)
    }
}

impl Ribbon {
    /// The few things shown right at a selection made with the mouse.
    pub fn mini(
        &mut self,
        ui: &mut Ui,
        texts: &Texts,
        format: &Formatting,
        tips: &mut Tips,
        out: &mut Vec<Cmd>,
    ) {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        let mut draw = Draw {
            tab: self.tab,
            tips,
            level: Level::Off,
            texts,
            format,
            out,
        };
        ui.horizontal(|ui| {
            draw.font_name(ui);
            draw.font_size(ui);
            draw.icon(ui, "grow");
            draw.icon(ui, "shrink");
        });
        ui.horizontal(|ui| {
            for id in ["bold", "italic", "underline"] {
                draw.icon(ui, id);
            }
            draw.colors(ui, true);
            draw.colors(ui, false);
            drop_button(ui, &texts.get("group-styles"), |ui| {
                for id in [
                    "style-normal",
                    "style-heading1",
                    "style-heading2",
                    "style-heading3",
                    "style-title",
                ] {
                    draw.entry(ui, id);
                }
            });
        });
    }
}

impl Draw<'_> {
    fn group(&mut self, ui: &mut Ui, group: Group, shape: Shape) -> Response {
        let name = self.texts.get(group.key());
        ui.push_id(group.key(), |ui| {
            ui.vertical(|ui| match shape {
                Shape::Collapsed => {
                    ui.add_space((GROUP_HEIGHT - 18.0) / 2.0);
                    let button = drop_button(ui, &name, |ui| self.contents(ui, group, 4));
                    self.offer_menu(&button, group.key());
                }
                Shape::Open(tiles) => {
                    let contents = ui.vertical(|ui| {
                        ui.set_min_height(GROUP_HEIGHT);
                        self.contents(ui, group, tiles);
                    });
                    self.caption(ui, group, contents.response.rect.width(), &name);
                }
            });
        })
        .response
    }

    /// The group's name under it, with the arrow to its dialog on the right.
    fn caption(&mut self, ui: &mut Ui, group: Group, width: f32, name: &str) {
        let font = egui::TextStyle::Small.resolve(ui.style());
        let color = ui.visuals().weak_text_color();
        let text = ui.painter().layout_no_wrap(name.to_owned(), font, color);
        let arrow = 14.0;
        let width = width.max(text.size().x);
        let (rect, _) = ui.allocate_exact_size(vec2(width, 14.0), Sense::hover());
        ui.painter()
            .galley(rect.center() - text.size() / 2.0, text, color);
        if let Some(dialog) = group.launcher() {
            let corner =
                Rect::from_min_size(rect.right_top() - vec2(arrow, 0.0), Vec2::splat(arrow));
            ui.scope_builder(egui::UiBuilder::new().max_rect(corner), |ui| {
                self.icon_sized(ui, dialog, Vec2::splat(arrow));
            });
        }
    }

    fn contents(&mut self, ui: &mut Ui, group: Group, tiles: usize) {
        match group {
            Group::Clipboard => {
                ui.horizontal_top(|ui| {
                    self.big(ui, "paste");
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            self.icon(ui, "cut");
                            self.icon(ui, "copy");
                        });
                        ui.horizontal(|ui| {
                            self.icon(ui, "paste-plain");
                            self.icon(ui, "format-painter");
                        });
                    });
                });
            }
            Group::Font => {
                ui.horizontal(|ui| {
                    self.font_name(ui);
                    self.font_size(ui);
                    for id in ["grow", "shrink", "clear-format"] {
                        self.icon(ui, id);
                    }
                });
                ui.horizontal(|ui| {
                    for id in [
                        "bold",
                        "italic",
                        "underline",
                        "strikeout",
                        "subscript",
                        "superscript",
                    ] {
                        self.icon(ui, id);
                    }
                    ui.separator();
                    self.colors(ui, false);
                    self.colors(ui, true);
                });
            }
            Group::Paragraph => {
                ui.horizontal(|ui| {
                    for id in [
                        "bullets",
                        "numbering",
                        "outdent",
                        "indent",
                        "formatting-marks",
                    ] {
                        self.icon(ui, id);
                    }
                });
                ui.horizontal(|ui| {
                    for id in ["align-left", "align-center", "align-right", "align-justify"] {
                        self.icon(ui, id);
                    }
                    ui.separator();
                    let spacing = egui::Button::new("").min_size(vec2(36.0, 22.0));
                    let button = egui::containers::menu::MenuButton::from_button(spacing)
                        .ui(ui, |ui| {
                            for id in ["line-single", "line-115", "line-15", "line-double"] {
                                self.entry(ui, id);
                            }
                        })
                        .0;
                    let color = ui.visuals().text_color();
                    let left = Rect::from_center_size(
                        button.rect.left_center() + vec2(13.0, 0.0),
                        Vec2::splat(14.0),
                    );
                    icons::paint(ui.painter(), left, Icon::LineSpacing, self.texts, color);
                    let arrow = button.rect.right_center() - vec2(7.0, 0.0);
                    icons::triangle(ui.painter(), arrow, 3.0, false, color);
                    name_widget(ui, &button, &self.texts.get("line-spacing"));
                    self.offer_menu(&button, "line-spacing");
                });
            }
            Group::Styles => self.gallery(ui, tiles),
            Group::Editing => {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        for id in ["find", "replace", "goto"] {
                            self.small(ui, id);
                        }
                    });
                    self.small(ui, "select-all");
                });
            }
            Group::Pages => self.big(ui, "page-break"),
            Group::Tables => self.table(ui),
            Group::Illustrations => self.big(ui, "picture"),
            Group::Links => self.big(ui, "link"),
            Group::HeaderFooter => {
                ui.horizontal_top(|ui| {
                    self.big(ui, "header");
                    self.big(ui, "footer");
                    let name = self.texts.get("page-number");
                    let button = drop_button(ui, &name, |ui| {
                        self.entry(ui, "page-number-top");
                        self.entry(ui, "page-number-bottom");
                    });
                    self.offer_menu(&button, "page-number");
                });
            }
            Group::PageSetup => {
                ui.horizontal(|ui| {
                    let name = self.texts.get("margins");
                    let button = drop_button(ui, &name, |ui| {
                        for id in [
                            "margins-normal",
                            "margins-narrow",
                            "margins-moderate",
                            "margins-wide",
                            "margins-custom",
                        ] {
                            self.entry(ui, id);
                        }
                    });
                    self.offer_menu(&button, "margins");
                    let name = self.texts.get("orientation");
                    let button = drop_button(ui, &name, |ui| {
                        self.entry(ui, "portrait");
                        self.entry(ui, "landscape");
                    });
                    self.offer_menu(&button, "orientation");
                    let name = self.texts.get("paper");
                    let button = drop_button(ui, &name, |ui| {
                        for id in [
                            "paper-a4",
                            "paper-a5",
                            "paper-letter",
                            "paper-legal",
                            "paper-more",
                        ] {
                            self.entry(ui, id);
                        }
                    });
                    self.offer_menu(&button, "paper");
                    self.small(ui, "page-break");
                });
            }
            Group::Zoom => {
                ui.horizontal(|ui| {
                    for id in ["zoom-out", "zoom-100", "zoom-in", "fit-width"] {
                        self.small(ui, id);
                    }
                });
            }
            Group::Show => {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        self.small(ui, "ruler");
                        self.small(ui, "navigation");
                        self.small(ui, "formatting-marks");
                    });
                    ui.vertical(|ui| {
                        self.small(ui, "dark-mode");
                        self.small(ui, "toggle-ribbon");
                    });
                });
            }
            Group::Contents => {
                ui.horizontal_top(|ui| {
                    self.big(ui, "contents");
                    self.small(ui, "update-index");
                });
            }
            Group::Footnotes => {
                ui.horizontal_top(|ui| {
                    self.big(ui, "footnote");
                    self.small(ui, "endnote");
                });
            }
            Group::Proofing => {
                ui.horizontal_top(|ui| {
                    self.big(ui, "spelling");
                    self.big(ui, "language");
                });
            }
            Group::Comments => {
                ui.horizontal_top(|ui| {
                    self.big(ui, "comment");
                    if self.tab == Tab::Review {
                        self.small(ui, "author");
                    }
                });
            }
            Group::Tracking => {
                ui.horizontal_top(|ui| {
                    self.big(ui, "track-changes");
                    self.small(ui, "show-changes");
                });
            }
            Group::Changes => {
                ui.horizontal_top(|ui| {
                    for pair in [
                        ["accept", "reject"],
                        ["previous-change", "next-change"],
                        ["accept-all", "reject-all"],
                    ] {
                        ui.vertical(|ui| {
                            for id in pair {
                                self.small(ui, id);
                            }
                        });
                    }
                });
            }
            Group::RowsColumns => {
                ui.horizontal(|ui| {
                    self.small(ui, "rows-above");
                    self.small(ui, "rows-below");
                });
                ui.horizontal(|ui| {
                    self.small(ui, "columns-left");
                    self.small(ui, "columns-right");
                });
            }
            Group::Delete => {
                for id in ["delete-rows", "delete-columns", "delete-table"] {
                    self.small(ui, id);
                }
            }
            Group::Wrap => {
                ui.horizontal(|ui| {
                    for id in ["wrap-top-bottom", "wrap-square", "wrap-behind"] {
                        self.big(ui, id);
                    }
                });
            }
        }
    }

    fn is_on(&self, command: &Command) -> bool {
        match command.id {
            "portrait" => !self.format.is_landscape(),
            "ruler" => self.format.ruler,
            "dark-mode" => self.format.dark,
            "landscape" => self.format.is_landscape(),
            id if id.starts_with("style-") => self.format.style() == Some(id),
            // Headings are numbered by the outline, which Word does not show.
            "numbering" => {
                let style = self.format.value("StyleApply");
                self.format.is_on("DefaultNumbering") && !style.starts_with("Heading")
            }
            _ => command
                .state_name()
                .is_some_and(|name| self.format.is_on(name)),
        }
    }

    fn is_possible(&self, command: &Command) -> bool {
        // A table of contents belongs into the text, not into a note, where
        // there can be no further note either.
        if command.id == "contents" {
            return self.format.is_possible("InsertFootnote");
        }
        // Contextual tabs only show what applies; LibreOffice reports it late.
        matches!(command.place.0, "tab-table" | "tab-picture")
            || command
                .state_name()
                .is_none_or(|name| self.format.is_possible(name))
    }

    /// Adds the widget for command `id`, runs it when clicked.
    fn command(
        &mut self,
        ui: &mut Ui,
        id: &str,
        add: impl FnOnce(&mut Ui, &Texts, &'static Command, bool) -> Response,
    ) -> Response {
        let command = commands::command(id);
        let on = self.is_on(command);
        let texts = self.texts;
        let response = ui
            .add_enabled_ui(self.is_possible(command), |ui| add(ui, texts, command, on))
            .inner
            .on_hover_text(commands::hint(texts, id));
        if response.clicked() {
            self.out.push(Cmd::Run(command));
        }
        focus_ring(ui, &response);
        if response.enabled() {
            let tip = self.texts.attribute(id, "tip");
            self.tips
                .offer(self.level, tip, response.rect, Act::Run(command));
        }
        response
    }

    /// Letters that open the menu of a button.
    fn offer_menu(&mut self, button: &Response, name: &str) {
        let menu = egui::Popup::default_response_id(button);
        let tip = self.texts.attribute(name, "tip");
        self.tips
            .offer(self.level, tip, button.rect, Act::Open(menu));
    }

    fn big(&mut self, ui: &mut Ui, id: &str) {
        self.command(ui, id, |ui, texts, command, on| {
            let button = egui::Button::selectable(on, texts.get(command.id));
            ui.add(button.min_size(vec2(52.0, GROUP_HEIGHT - 2.0)))
        });
    }

    fn small(&mut self, ui: &mut Ui, id: &str) {
        self.command(ui, id, |ui, texts, command, on| {
            ui.add(egui::Button::selectable(on, texts.get(command.id)).small())
        });
    }

    /// A menu entry: name and keys.
    fn entry(&mut self, ui: &mut Ui, id: &str) {
        let response = self.command(ui, id, |ui, texts, command, on| {
            let mut button = egui::Button::selectable(on, texts.get(command.id));
            if let Some(keys) = commands::key_text(texts, command.id) {
                button = button.shortcut_text(keys);
            }
            ui.add(button)
        });
        if response.clicked() {
            ui.close();
        }
    }

    fn icon(&mut self, ui: &mut Ui, id: &str) {
        self.icon_sized(ui, id, vec2(24.0, 22.0));
    }

    fn icon_sized(&mut self, ui: &mut Ui, id: &str, size: Vec2) {
        self.command(ui, id, |ui, texts, command, on| {
            icon_button(ui, texts, command.icon, &texts.get(command.id), on, size)
        });
    }

    fn font_name(&mut self, ui: &mut Ui) {
        let current = self.format.value("CharFontName").to_owned();
        let label: String = current.chars().take(18).collect();
        let button = drop_button_sized(ui, &label, 130.0, |ui| {
            ui.set_min_width(220.0);
            egui::ScrollArea::vertical().max_height(360.0).show_rows(
                ui,
                18.0,
                self.format.fonts.len(),
                |ui, rows| {
                    for font in &self.format.fonts[rows] {
                        if ui.selectable_label(*font == current, font).clicked() {
                            let value =
                                [("CharFontName.FamilyName", "string", font.as_str().into())];
                            self.out.push(Cmd::with(".uno:CharFontName", &value));
                            ui.close();
                        }
                    }
                },
            );
        });
        name_widget(ui, &button, &self.texts.get("font-name"));
        self.offer_menu(&button, "font-name");
    }

    fn font_size(&mut self, ui: &mut Ui) {
        let current = self.format.value("FontHeight").to_owned();
        let button = drop_button_sized(ui, &current, 46.0, |ui| {
            // Wide enough that the scroll bar does not cover the entries.
            ui.set_min_width(64.0);
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    for size in SIZES {
                        let name = size.to_string();
                        if ui.selectable_label(name == current, &name).clicked() {
                            let value = [("FontHeight.Height", "float", name.into())];
                            self.out.push(Cmd::with(".uno:FontHeight", &value));
                            ui.close();
                        }
                    }
                });
        });
        name_widget(ui, &button, &self.texts.get("font-size"));
        self.offer_menu(&button, "font-size");
    }

    fn colors(&mut self, ui: &mut Ui, highlight: bool) {
        let (key, state, command, argument, none) = if highlight {
            (
                "highlight",
                "CharBackColor",
                ".uno:CharBackColor",
                "CharBackColor.Color",
                "color-none",
            )
        } else {
            (
                "font-color",
                "Color",
                ".uno:Color",
                "Color.Color",
                "color-automatic",
            )
        };
        let current: i32 = self.format.value(state).parse().unwrap_or(-1);
        let letter = if highlight { "ab" } else { "A" };
        let button = ui
            .menu_button(format!("{letter}      "), |ui| {
                let mut choose = None;
                if ui.button(self.texts.get(none)).clicked() {
                    choose = Some(-1);
                }
                egui::Grid::new(key).spacing(vec2(2.0, 2.0)).show(ui, |ui| {
                    for (i, color) in COLORS.into_iter().enumerate() {
                        let name = format!("#{color:06x}");
                        let swatch = egui::Button::new("")
                            .fill(rgb(color))
                            .min_size(Vec2::splat(18.0))
                            .selected(color == current);
                        let swatch = ui.add(swatch);
                        name_widget(ui, &swatch, &name);
                        if swatch.clicked() {
                            choose = Some(color);
                        }
                        if i % 8 == 7 {
                            ui.end_row();
                        }
                    }
                });
                if let Some(color) = choose {
                    let value = [(argument, "long", color.into())];
                    self.out.push(Cmd::with(command, &value));
                    ui.close();
                }
            })
            .response;
        // A bar in the colour at the cursor, and the arrow.
        let rect = button.rect;
        let bar = Rect::from_min_size(
            rect.left_bottom() + vec2(4.0, -5.0),
            vec2(rect.width() - 20.0, 3.0),
        );
        let fill = match current {
            -1 if highlight => Color32::from_gray(200),
            -1 => Color32::BLACK,
            color => rgb(color),
        };
        ui.painter().rect_filled(bar, 0.0, fill);
        let arrow = rect.right_center() - vec2(8.0, 0.0);
        icons::triangle(ui.painter(), arrow, 3.5, false, ui.visuals().text_color());
        name_widget(ui, &button, &self.texts.get(key));
        self.offer_menu(&button, key);
    }

    fn gallery(&mut self, ui: &mut Ui, tiles: usize) {
        // Id, preview size and colour, as the new document's styles.
        const STYLES: [(&str, f32, i32); 6] = [
            ("style-normal", 13.0, 0x000000),
            ("style-heading1", 18.0, 0x2f5496),
            ("style-heading2", 16.0, 0x2f5496),
            ("style-heading3", 14.0, 0x1f3763),
            ("style-title", 21.0, 0x000000),
            ("style-subtitle", 13.0, 0x5a5a5a),
        ];
        let current = self.format.style();
        ui.horizontal(|ui| {
            // Keep the current style among the visible tiles.
            let selected = STYLES.iter().position(|s| Some(s.0) == current);
            let first = selected.map_or(0, |i| i.saturating_sub(tiles.saturating_sub(1)));
            for (id, size, color) in STYLES.into_iter().skip(first).take(tiles) {
                self.command(ui, id, |ui, texts, command, on| {
                    let name = texts.get(command.id);
                    let (rect, tile) = ui.allocate_exact_size(vec2(76.0, 52.0), Sense::click());
                    tile.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, on, &name));
                    paint_tile(ui, rect, &tile, on, &name, size, rgb(color));
                    tile
                });
            }
            let more = drop_button_sized(ui, "", 20.0, |ui| {
                for (id, ..) in STYLES {
                    self.entry(ui, id);
                }
            });
            name_widget(ui, &more, &self.texts.get("all-styles"));
        });
    }

    fn table(&mut self, ui: &mut Ui) {
        let name = self.texts.get("table");
        let button = ui
            .add_enabled_ui(!self.format.in_table(), |ui| {
                drop_button(ui, &name, |ui| {
                    self.table_grid(ui);
                    ui.separator();
                    self.entry(ui, "table-dialog");
                })
            })
            .inner;
        self.offer_menu(&button, "table-size");
        button.on_hover_text(name);
    }

    /// Cells to drag over, as in Word.
    fn table_grid(&mut self, ui: &mut Ui) {
        let cell = 18.0;
        let size = vec2(GRID.0 as f32, GRID.1 as f32) * cell;
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let hovered = response.hover_pos().map(|p| {
            let at = (p - rect.min) / cell;
            ((at.x as u32 + 1).min(GRID.0), (at.y as u32 + 1).min(GRID.1))
        });
        for column in 0..GRID.0 {
            for row in 0..GRID.1 {
                let min = rect.min + vec2(column as f32, row as f32) * cell;
                let square = Rect::from_min_size(min, Vec2::splat(cell - 2.0));
                let inside = hovered.is_some_and(|(c, r)| column < c && row < r);
                let color = if inside {
                    ACCENT
                } else {
                    ui.visuals().widgets.noninteractive.bg_stroke.color
                };
                ui.painter().rect_stroke(
                    square,
                    0.0,
                    Stroke::new(if inside { 2.0 } else { 1.0 }, color),
                    StrokeKind::Inside,
                );
            }
        }
        let chosen = hovered.unwrap_or((3, 2));
        let label = self
            .texts
            .with("table-size", "size", &format!("{}×{}", chosen.0, chosen.1));
        ui.label(label);
        name_widget(ui, &response, &self.texts.get("table"));
        if response.clicked() {
            let values = [
                ("Columns", "long", chosen.0.into()),
                ("Rows", "long", chosen.1.into()),
            ];
            self.out.push(Cmd::with(".uno:InsertTable", &values));
            ui.close();
        }
    }
}

/// The accent colour as text, readable on the panel.
pub fn accent(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        ACCENT_ON_DARK
    } else {
        ACCENT
    }
}

pub fn rgb(color: i32) -> Color32 {
    let [_, r, g, b] = color.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

/// Names a control without a visible label for screen readers and as tooltip.
fn name_widget(ui: &Ui, response: &Response, name: &str) {
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(name));
    response.clone().on_hover_text(name);
    focus_ring(ui, response);
}

pub fn icon_button(
    ui: &mut Ui,
    texts: &Texts,
    icon: Icon,
    name: &str,
    on: bool,
    size: Vec2,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, enabled, on, name));
    let visuals = ui.style().interact_selectable(&response, on);
    if on || response.hovered() {
        ui.painter().rect_filled(rect, 3.0, visuals.weak_bg_fill);
    }
    let color = if enabled {
        visuals.text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    icons::paint(ui.painter(), rect, icon, texts, color);
    response
}

/// A menu button with a drawn arrow.
fn drop_button(ui: &mut Ui, label: &str, content: impl FnOnce(&mut Ui)) -> Response {
    drop_button_sized(ui, label, 0.0, content)
}

fn drop_button_sized(
    ui: &mut Ui,
    label: &str,
    width: f32,
    content: impl FnOnce(&mut Ui),
) -> Response {
    // The spaces leave room for the arrow.
    let button = egui::Button::new(format!("{label}     ")).min_size(vec2(width, 0.0));
    let button = egui::containers::menu::MenuButton::from_button(button)
        .ui(ui, content)
        .0;
    let arrow = button.rect.right_center() - vec2(9.0, 0.0);
    icons::triangle(ui.painter(), arrow, 3.5, false, ui.visuals().text_color());
    focus_ring(ui, &button);
    button
}

fn paint_tile(
    ui: &Ui,
    rect: Rect,
    tile: &Response,
    selected: bool,
    name: &str,
    size: f32,
    color: Color32,
) {
    let visuals = ui.style().interact_selectable(tile, selected);
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    // White like the page, so that the colours of the styles show.
    painter.rect_filled(rect, 2.0, Color32::WHITE);
    let stroke = if selected {
        Stroke::new(2.0, ACCENT)
    } else if tile.hovered() {
        Stroke::new(1.0, ACCENT)
    } else {
        visuals.bg_stroke
    };
    painter.rect_stroke(rect, 2.0, stroke, StrokeKind::Inside);
    painter.text(
        rect.center_top() + vec2(0.0, 18.0),
        egui::Align2::CENTER_CENTER,
        "AaBbCc",
        FontId::proportional(size),
        color,
    );
    painter.text(
        rect.center_bottom() - vec2(0.0, 10.0),
        egui::Align2::CENTER_CENTER,
        name,
        FontId::proportional(10.0),
        Color32::from_gray(60),
    );
}

/// egui marks the focused widget like a hovered one, which is hard to see.
pub fn focus_ring(ui: &Ui, response: &Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(1.0),
            2.0,
            Stroke::new(2.0, ACCENT),
            StrokeKind::Outside,
        );
    }
}
