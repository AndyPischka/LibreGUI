// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Prototype of the Home tab: groups that shrink and collapse, a style gallery
//! and keyboard focus. The buttons do nothing yet.
//!
//! Usage: ribbon            opens a window
//!        ribbon <folder>   writes screenshots and checks the layout

use std::collections::{HashMap, HashSet};
use std::path::Path;

use common::i18n::Texts;
use eframe::egui::{
    self, Color32, FontId, Id, Key, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo,
};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

const GROUP_HEIGHT: f32 = 62.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Group {
    Clipboard,
    Font,
    Paragraph,
    Styles,
    Editing,
}

const GROUPS: [Group; 5] = [
    Group::Clipboard,
    Group::Font,
    Group::Paragraph,
    Group::Styles,
    Group::Editing,
];

/// One step of shrinking. Steps apply in order until the ribbon fits.
#[derive(Clone, Copy)]
enum Step {
    Gallery(usize),
    Collapse(Group),
}

const STEPS: [Step; 7] = [
    Step::Gallery(4),
    Step::Gallery(2),
    Step::Collapse(Group::Editing),
    Step::Collapse(Group::Clipboard),
    Step::Collapse(Group::Paragraph),
    Step::Collapse(Group::Font),
    Step::Collapse(Group::Styles),
];

/// How a group is shown; `Open` carries the number of gallery tiles.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Shape {
    Open(usize),
    Collapsed,
}

fn shapes(steps: usize) -> [(Group, Shape); 5] {
    let mut gallery = 6;
    let mut collapsed = [false; 5];
    for step in &STEPS[..steps] {
        match *step {
            Step::Gallery(tiles) => gallery = tiles,
            Step::Collapse(group) => collapsed[group as usize] = true,
        }
    }
    GROUPS.map(|group| {
        let shape = match group {
            _ if collapsed[group as usize] => Shape::Collapsed,
            Group::Styles => Shape::Open(gallery),
            _ => Shape::Open(0),
        };
        (group, shape)
    })
}

struct Ribbon {
    texts: Texts,
    /// Measured widths; a shape that was never shown counts as zero wide.
    widths: HashMap<(Group, Shape), f32>,
    steps: usize,
    used_width: f32,
    font: usize,
    size: u32,
    style: usize,
    toggled: [bool; 3],
    align: usize,
}

impl Ribbon {
    fn new(locale: &str) -> Self {
        Self {
            texts: editor::messages::texts(locale),
            widths: HashMap::new(),
            steps: 0,
            used_width: 0.0,
            font: 0,
            size: 11,
            style: 0,
            toggled: [false; 3],
            align: 0,
        }
    }

    fn show(&mut self, ui: &mut Ui) {
        egui::Panel::top("ribbon").show(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.horizontal(|ui| {
                let tabs = ["home", "insert", "layout", "review", "view"];
                for (i, tab) in tabs.into_iter().enumerate() {
                    let name = self.texts.get(&format!("tab-{tab}"));
                    let response = ui.selectable_label(i == 0, name);
                    focus_ring(ui, &response);
                }
            });
            ui.separator();
            self.fit(ui.available_width(), ui.spacing().item_spacing.x);
            // Below the smallest shape the ribbon scrolls.
            let row = egui::ScrollArea::horizontal().show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    for (group, shape) in shapes(self.steps) {
                        let width = self.group(ui, group, shape).rect.width();
                        if self.widths.insert((group, shape), width) != Some(width) {
                            ui.ctx().request_repaint();
                        }
                        ui.separator();
                    }
                });
            });
            self.used_width = row.content_size.x;
        });
        egui::CentralPanel::default().show(ui, |_| {});
    }

    /// The fewest steps with which the measured groups fit into `available`.
    fn fit(&mut self, available: f32, spacing: f32) {
        // A separator and the spacing around it.
        let between = 6.0 + 2.0 * spacing;
        self.steps = (0..=STEPS.len())
            .find(|&steps| {
                let needed: f32 = shapes(steps)
                    .iter()
                    .map(|key| self.widths.get(key).copied().unwrap_or(0.0) + between)
                    .sum();
                needed <= available
            })
            .unwrap_or(STEPS.len());
    }

    fn group(&mut self, ui: &mut Ui, group: Group, shape: Shape) -> Response {
        let name = self.texts.get(match group {
            Group::Clipboard => "group-clipboard",
            Group::Font => "group-font",
            Group::Paragraph => "group-paragraph",
            Group::Styles => "group-styles",
            Group::Editing => "group-editing",
        });
        ui.push_id(name.clone(), |ui| {
            ui.vertical(|ui| match shape {
                Shape::Collapsed => {
                    ui.add_space((GROUP_HEIGHT - 20.0) / 2.0);
                    let menu = drop_button(ui, &name, |ui| self.contents(ui, group, 4));
                    focus_ring(ui, &menu);
                }
                Shape::Open(gallery) => {
                    let contents = ui.vertical(|ui| {
                        ui.set_min_height(GROUP_HEIGHT);
                        self.contents(ui, group, gallery);
                    });
                    let width = contents.response.rect.width();
                    ui.allocate_ui_with_layout(
                        Vec2::new(width, 14.0),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| ui.label(RichText::new(&name).small().weak()),
                    );
                }
            });
        })
        .response
    }

    fn contents(&mut self, ui: &mut Ui, group: Group, gallery: usize) {
        match group {
            Group::Clipboard => {
                ui.horizontal_top(|ui| {
                    let label = self.texts.get("paste");
                    let paste = ui.add(egui::Button::new(label).min_size(Vec2::new(52.0, 56.0)));
                    focus_ring(ui, &paste);
                    ui.vertical(|ui| self.buttons(ui, &["cut", "copy", "format-painter"]));
                });
            }
            Group::Font => {
                ui.horizontal(|ui| {
                    const FONTS: [&str; 3] = ["Liberation Serif", "Liberation Sans", "Carlito"];
                    // Menus, not combo boxes: a combo box inside the popup of a
                    // collapsed group would close that popup.
                    let font = drop_button(ui, FONTS[self.font], |ui| {
                        for (i, font) in FONTS.into_iter().enumerate() {
                            ui.selectable_value(&mut self.font, i, font);
                        }
                    });
                    self.name(ui, &font, "font-name");
                    focus_ring(ui, &font);
                    let size = drop_button(ui, &self.size.to_string(), |ui| {
                        for size in [8, 10, 11, 12, 14, 16, 18, 24, 36] {
                            ui.selectable_value(&mut self.size, size, size.to_string());
                        }
                    });
                    self.name(ui, &size, "font-size");
                    focus_ring(ui, &size);
                });
                ui.horizontal(|ui| {
                    let marks = [
                        ("bold-letter", "bold"),
                        ("italic-letter", "italic"),
                        ("underline-letter", "underline"),
                    ];
                    for (i, (letter, hint)) in marks.into_iter().enumerate() {
                        let text = RichText::new(self.texts.get(letter));
                        let text = match i {
                            0 => text.strong(),
                            1 => text.italics(),
                            _ => text.underline(),
                        };
                        let button = egui::Button::selectable(self.toggled[i], text)
                            .min_size(Vec2::splat(22.0));
                        let button = ui.add(button).on_hover_text(self.texts.get(hint));
                        if button.clicked() {
                            self.toggled[i] ^= true;
                        }
                        focus_ring(ui, &button);
                    }
                });
            }
            Group::Paragraph => {
                ui.horizontal(|ui| self.buttons(ui, &["bullets", "numbering"]));
                ui.horizontal(|ui| {
                    let kinds = ["align-left", "align-center", "align-right", "align-justify"];
                    for (i, key) in kinds.into_iter().enumerate() {
                        let button = align_button(ui, i, self.align == i, &self.texts.get(key));
                        if button.clicked() {
                            self.align = i;
                        }
                        focus_ring(ui, &button);
                    }
                });
            }
            Group::Styles => self.gallery(ui, gallery),
            Group::Editing => self.buttons(ui, &["find", "replace", "select-all"]),
        }
    }

    /// Names a control without a visible label for screen readers and as tooltip.
    fn name(&self, ui: &Ui, response: &Response, key: &str) {
        let name = self.texts.get(key);
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_label(name.clone()));
        response.clone().on_hover_text(name);
    }

    fn buttons(&self, ui: &mut Ui, keys: &[&str]) {
        for key in keys {
            let button = ui.small_button(self.texts.get(key));
            focus_ring(ui, &button);
        }
    }

    fn gallery(&mut self, ui: &mut Ui, tiles: usize) {
        const STYLES: [(&str, f32); 6] = [
            ("style-normal", 13.0),
            ("style-heading1", 19.0),
            ("style-heading2", 17.0),
            ("style-heading3", 15.0),
            ("style-title", 22.0),
            ("style-subtitle", 14.0),
        ];
        ui.horizontal(|ui| {
            // Keep the current style among the visible tiles.
            let first = self.style.saturating_sub(tiles - 1);
            for (i, (key, size)) in STYLES.iter().enumerate().skip(first).take(tiles) {
                let name = self.texts.get(key);
                let (rect, tile) = ui.allocate_exact_size(Vec2::new(78.0, 56.0), Sense::click());
                tile.widget_info(|| {
                    WidgetInfo::selected(egui::Role::Button, true, i == self.style, &name)
                });
                paint_tile(ui, rect, &tile, i == self.style, &name, *size);
                if tile.clicked() {
                    self.style = i;
                }
                focus_ring(ui, &tile);
            }
            let more = drop_button(ui, "", |ui| {
                for (i, (key, _)) in STYLES.iter().enumerate() {
                    ui.selectable_value(&mut self.style, i, self.texts.get(key));
                }
            });
            self.name(ui, &more, "all-styles");
            focus_ring(ui, &more);
        });
    }
}

/// A menu button with a drawn arrow; egui's default fonts have no such symbol.
fn drop_button(ui: &mut Ui, label: &str, content: impl FnOnce(&mut Ui)) -> Response {
    // The spaces leave room for the arrow.
    let button = ui.menu_button(format!("{label}     "), content).response;
    let tip = button.rect.right_center() - Vec2::new(9.0, -2.0);
    ui.painter().add(egui::Shape::convex_polygon(
        vec![tip + Vec2::new(-3.5, -4.0), tip + Vec2::new(3.5, -4.0), tip],
        ui.visuals().text_color(),
        Stroke::NONE,
    ));
    button
}

fn paint_tile(ui: &Ui, rect: Rect, tile: &Response, selected: bool, name: &str, size: f32) {
    let visuals = ui.style().interact_selectable(tile, selected);
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect(
        rect,
        2.0,
        visuals.weak_bg_fill,
        visuals.bg_stroke,
        StrokeKind::Inside,
    );
    let color = visuals.text_color();
    painter.text(
        rect.center_top() + Vec2::new(0.0, 18.0),
        egui::Align2::CENTER_CENTER,
        "AaBbCc",
        FontId::proportional(size),
        color,
    );
    painter.text(
        rect.center_bottom() - Vec2::new(0.0, 10.0),
        egui::Align2::CENTER_CENTER,
        name,
        FontId::proportional(10.0),
        color,
    );
}

/// The alignment icons are drawn; the built-in fonts have none.
fn align_button(ui: &mut Ui, kind: usize, selected: bool, name: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, selected, name));
    let visuals = ui.style().interact_selectable(&response, selected);
    ui.painter().rect_filled(rect, 2.0, visuals.weak_bg_fill);
    let inner = rect.shrink(5.0);
    for (line, short) in [false, true, false, true].into_iter().enumerate() {
        // Justified text has lines of equal length.
        let width = match short && kind != 3 {
            true => inner.width() * 0.6,
            false => inner.width(),
        };
        let left = match kind {
            1 => inner.center().x - width / 2.0,
            2 => inner.right() - width,
            _ => inner.left(),
        };
        let y = inner.top() + line as f32 * inner.height() / 3.0;
        let stroke = Stroke::new(1.5, visuals.text_color());
        ui.painter().hline(left..=left + width, y, stroke);
    }
    response.on_hover_text(name)
}

/// egui marks the focused widget like a hovered one, which is hard to see.
fn focus_ring(ui: &Ui, response: &Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(1.0),
            2.0,
            Stroke::new(2.0, Color32::from_rgb(0, 95, 184)),
            StrokeKind::Outside,
        );
    }
}

struct Window(Ribbon);

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.0.show(ui);
    }
}

fn check(folder: &Path) {
    std::fs::create_dir_all(folder).expect("create folder");
    for locale in ["de", "en"] {
        let mut harness = Harness::builder()
            .with_size(Vec2::new(1400.0, 150.0))
            .wgpu()
            .build_ui_state(
                |ui, ribbon: &mut Ribbon| {
                    ui.ctx().set_theme(egui::Theme::Light);
                    ribbon.show(ui);
                },
                Ribbon::new(locale),
            );
        // Narrowing and then widening again: collapsed groups must come back.
        for width in [1400.0, 1000.0, 760.0, 600.0, 1400.0] {
            harness.set_size(Vec2::new(width, 150.0));
            harness.run_steps(8);
            let ribbon = harness.state();
            println!(
                "{locale} {width}: {} steps, ribbon {:.0} wide",
                ribbon.steps, ribbon.used_width
            );
            assert!(ribbon.used_width <= width, "ribbon is cut off");
            let image = harness.render().expect("render");
            let name = format!("ribbon-{locale}-{width}.png");
            image.save(folder.join(name)).expect("save");
        }

        // A list inside a collapsed group must not close the group's popup.
        harness.set_size(Vec2::new(600.0, 300.0));
        harness.run_steps(8);
        let group = harness.state().texts.get("group-font");
        let font = harness.state().texts.get("font-name");
        harness.get_by_label(&format!("{group}     ")).click();
        harness.run_steps(4);
        harness.get_by_label(&font).click();
        harness.run_steps(4);
        let image = harness.render().expect("render");
        let name = format!("ribbon-{locale}-popup.png");
        image.save(folder.join(name)).expect("save");
        harness.get_by_label("Carlito").click();
        harness.run_steps(4);
        assert_eq!(harness.state().font, 2, "font not chosen");
        println!("{locale}: chose a font inside a collapsed group");
        harness.key_press(Key::Escape);
        harness.set_size(Vec2::new(1400.0, 150.0));
        harness.run_steps(8);

        // Keyboard: Tab enters the ribbon and moves on, arrows move too.
        let mut visited: Vec<Id> = Vec::new();
        for key in std::iter::repeat_n(Key::Tab, 10).chain([Key::ArrowRight]) {
            harness.key_press(key);
            harness.run_steps(2);
            let focused = harness.ctx.memory(|m| m.focused());
            visited.push(focused.expect("keyboard focus"));
        }
        let distinct: HashSet<_> = visited.iter().collect();
        println!("{locale}: {} widgets reached with 11 keys", distinct.len());
        let image = harness.render().expect("render");
        let name = format!("ribbon-{locale}-focus.png");
        image.save(folder.join(name)).expect("save");
    }
}

fn main() -> eframe::Result {
    if let Some(folder) = std::env::args_os().nth(1) {
        check(Path::new(&folder));
        return Ok(());
    }
    eframe::run_native(
        "Ribbon",
        eframe::NativeOptions::default(),
        Box::new(|_| Ok(Box::new(Window(Ribbon::new("de"))))),
    )
}
