// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Presentations: what Impress adds to the editor.

use std::time::{Duration, Instant};

use common::i18n::Texts;
use common::keys::consume_exact;
use common::programs::Program;
use common::settings::Settings;
use common::sidebar;
use editor::commands::{self, Cmd, Command, Gui, Run, Shortcut};
use editor::dialogs::{Dialog, Info, Kind};
use editor::module::{DeckParts, Module, Overview};
use editor::ribbon::{Group, Tab};
use editor::state::{self, Formatting, SlideInfo};
use editor::{Action, Comment, DocKind, Editor, State, drawing, objects, panels, system_clipboard};
use eframe::egui;
use protocol::{Area, Edit, PaneKind, Reply, Request, Slide};
use serde_json::Value;

use crate::chart_data::{self, ChartData};
use crate::designs::{DesignDialog, DesignEvent};
use crate::formula::{FormulaDialog, FormulaEvent};
use crate::show_view::ShowView;
use crate::slide_commands::SLIDE_COMMANDS;
use crate::slide_panes::{PaneEvent, PaneReply, Panes};
use crate::thumbnails::{ThumbnailMetric, Thumbnails};
use crate::{ObjectRow, OutlineRow, Pointer, Screen};
use crate::{animation, deck_masters, formula, notes, slide_panes, sorter};

/// PowerPoint features with a useful alternative in a presentation, each with
/// the messages "missing-…" for its name, its search words and what to do.
pub const MISSING: [&str; 7] = [
    "smartart",
    "morph",
    "designer",
    "record",
    "video",
    "slide-compare",
    "section",
];

/// What the editor needs for presentations beyond the page it shares.
#[derive(Default)]
pub struct ImpressModule {
    /// Of the presentation, with a small picture of each.
    pub(crate) slides: Vec<Slide>,
    pub(crate) thumbnails: Thumbnails,
    pub(crate) sorter: sorter::Sorter,
    chart_data: ChartData,
    /// Properties of the current slide, asked for after it settles.
    pub(crate) slide_info: SlideInfo,
    pub(crate) slide_info_pending: bool,
    pub(crate) slide_info_due: Option<f64>,
    /// Wall-clock fallback for the first slide metadata; kittest's UI clock
    /// advances much faster than real time and must not trigger this early.
    initial_metadata_deadline: Option<Instant>,
    show_info: Vec<SlideInfo>,
    show_info_pending: bool,
    masters: Vec<String>,
    current_master: String,
    pub(crate) mode: Mode,
    notes_visible: bool,
    notes: notes::Notes,
    animation_selected: usize,
    masters_deck: deck_masters::MastersDeck,
    animation_focus_id: Option<egui::Id>,
    panes: Panes,
    panes_due: Option<f64>,
    master_focus_id: Option<egui::Id>,
    /// The active slide show, if any.
    pub(crate) show: Option<ShowView>,
    /// Show requested while a special view still has to return to Normal.
    show_after_view: Option<(bool, bool)>,
    show_view_resized: bool,
    show_view_context: bool,
    /// Defer an engine restart until cached show images are no longer needed.
    restart_after_show: bool,
    /// Slide to select once a deferred restart has opened the document.
    resume_part: Option<u32>,
    design_dialog: Option<DesignDialog>,
    formula_dialog: Option<FormulaDialog>,
    formula_query_pending: bool,
    /// All slide comments; `review.comments` holds only the current slide.
    all_comments: Vec<Comment>,
    /// Whether the slide helper holds a verified ungrouped member snapshot.
    regroup_available: bool,
    /// The context menu asked for by key is that of the thumbnails or the sorter.
    thumbnail_menu: bool,
    sorter_menu: bool,
}

impl Overview for sorter::Sorter {
    fn zoom(&self) -> f32 {
        sorter::Sorter::zoom(self)
    }

    fn set_zoom(&mut self, zoom: f32) {
        sorter::Sorter::set_zoom(self, zoom);
    }
}

/// The way a presentation is edited.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    #[default]
    Normal,
    Sorter,
    Notes,
    Master,
}

/// Object format and animation snapshots belong to the normal slide view.
fn command_fits_mode(mode: Mode, id: &str) -> bool {
    mode == Mode::Normal
        || !matches!(
            id,
            "copy-format" | "paste-format" | "animation-copy" | "animation-paste"
        )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FocusPane {
    Document,
    Thumbnails,
    Outline,
    Selection,
    Sorter,
    Masters,
    Ribbon,
    Notes,
    Animation,
    Navigation,
}

/// What a window of Impress can do beyond the editor.
pub trait SlideEditor {
    fn slides(&self) -> &[Slide];
    fn outline_rows(&self) -> &[OutlineRow];
    fn object_rows(&self) -> &[ObjectRow];
    fn outline_pane_open(&self) -> bool;
    fn selection_pane_open(&self) -> bool;
    /// The slide being edited, counted from 0.
    fn current_slide(&self) -> u32;
    /// Real thumbnail request/reply counters for performance measurements.
    fn thumbnail_metric(&self, part: u32) -> ThumbnailMetric;
    fn reset_thumbnail_metrics(&mut self);
    /// Whether a slide table currently has an active cell cursor. LibreOffice
    /// can report its visibility without sending a new cursor rectangle.
    fn in_table_cell(&self) -> bool;
    fn slide_info(&self) -> &SlideInfo;
    fn show_info(&self) -> &[SlideInfo];
    fn showing(&self) -> bool;
    /// The logical Impress pane that currently owns the keyboard.
    fn focused_pane(&self) -> Option<&'static str>;
    fn show_end(&self) -> bool;
    fn show_position(&self) -> Option<usize>;
    fn show_screen(&self) -> Option<Screen>;
    fn show_pointer(&self) -> Option<Pointer>;
    fn show_picture_arrived_at(&self, part: u32) -> Option<Instant>;
    fn show_picture_painted_at(&self, part: u32) -> Option<Instant>;
    fn formula_source(&self) -> Option<&str>;
    /// Requests transition, timing and notes for every slide.
    fn refresh_show_info(&mut self);
}

impl SlideEditor for Editor<ImpressModule> {
    fn slides(&self) -> &[Slide] {
        &self.module.slides
    }

    fn outline_rows(&self) -> &[OutlineRow] {
        &self.module.panes.outline
    }

    fn object_rows(&self) -> &[ObjectRow] {
        &self.module.panes.objects
    }

    fn outline_pane_open(&self) -> bool {
        self.module.panes.outline_open
    }

    fn selection_pane_open(&self) -> bool {
        self.module.panes.objects_open
    }

    /// The slide being edited, counted from 0.
    fn current_slide(&self) -> u32 {
        self.module.thumbnails.current
    }

    /// Real thumbnail request/reply counters for performance measurements.
    fn thumbnail_metric(&self, part: u32) -> ThumbnailMetric {
        self.module.thumbnails.metric(part)
    }

    fn reset_thumbnail_metrics(&mut self) {
        self.module.thumbnails.reset_metrics();
    }

    /// Whether a slide table currently has an active cell cursor. LibreOffice
    /// can report its visibility without sending a new cursor rectangle.
    fn in_table_cell(&self) -> bool {
        self.format.context == "Table" && self.view.cursor_active
    }

    fn slide_info(&self) -> &SlideInfo {
        &self.module.slide_info
    }

    fn show_info(&self) -> &[SlideInfo] {
        &self.module.show_info
    }

    fn showing(&self) -> bool {
        self.module.show.is_some()
    }

    /// The logical Impress pane that currently owns the keyboard.
    fn focused_pane(&self) -> Option<&'static str> {
        let focused = self.ctx.memory(|memory| memory.focused());
        self.slide_panes()
            .into_iter()
            .find(|(_, id)| Some(*id) == focused)
            .map(|(pane, _)| match pane {
                FocusPane::Document => "document",
                FocusPane::Thumbnails => "thumbnails",
                FocusPane::Outline => "outline",
                FocusPane::Selection => "selection",
                FocusPane::Sorter => "sorter",
                FocusPane::Masters => "masters",
                FocusPane::Ribbon => "ribbon",
                FocusPane::Notes => "notes",
                FocusPane::Animation => "animation",
                FocusPane::Navigation => "navigation",
            })
    }

    fn show_end(&self) -> bool {
        self.module.show.as_ref().is_some_and(ShowView::is_end)
    }

    fn show_position(&self) -> Option<usize> {
        self.module.show.as_ref().map(ShowView::position)
    }

    fn show_screen(&self) -> Option<Screen> {
        self.module.show.as_ref().map(ShowView::screen)
    }

    fn show_pointer(&self) -> Option<Pointer> {
        self.module.show.as_ref().map(ShowView::pointer)
    }

    fn show_picture_arrived_at(&self, part: u32) -> Option<Instant> {
        self.module.show.as_ref()?.picture_arrived_at(part)
    }

    fn show_picture_painted_at(&self, part: u32) -> Option<Instant> {
        self.module.show.as_ref()?.picture_painted_at(part)
    }

    fn formula_source(&self) -> Option<&str> {
        self.module
            .formula_dialog
            .as_ref()
            .map(|dialog| dialog.source.as_str())
    }

    /// Requests transition, timing and notes for every slide.
    fn refresh_show_info(&mut self) {
        self.ask_show_info();
    }
}

/// The same, for this crate itself.
pub(crate) trait Presentation {
    fn show_chart_data(&mut self);
    fn ask_slide_info(&mut self);
    fn ask_show_info(&mut self);
    fn ask_formula(&mut self);
    fn formula_source_arrived(&mut self, json: &str, error: Option<String>);
    fn formula_arrived(&mut self, json: &str, error: Option<String>);
    fn ask_pane(&mut self, pane: PaneKind, restart: bool);
    fn schedule_panes(&mut self);
    fn poll_panes(&mut self);
    fn poll_slide_info(&mut self);
    /// Sends one notes draft to its own slide, even if a late reply arrives
    /// after the user has already moved to another slide.
    fn send_notes_flush(&mut self, flush: notes::NotesFlush);
    /// Writes the current draft before an action that could change its slide.
    fn flush_notes(&mut self);
    fn sync_notes_slide(&mut self, part: u32);
    fn apply_notes_update(&mut self, update: notes::SlideUpdate);
    fn filter_slide_comments(&mut self);
    /// Visible focus targets in their forward traversal order.
    fn slide_panes(&self) -> Vec<(FocusPane, egui::Id)>;
    fn switch_slide_pane(&mut self, ctx: &egui::Context, reverse: bool);
    fn focus_document_pane(&mut self);
    /// Keys that apply to a selected object rather than to a slide or text.
    fn object_keys(&mut self, ctx: &egui::Context) -> bool;
    /// Slide navigation that depends on which pane has the keyboard.
    fn slide_keys(&mut self, ctx: &egui::Context);
    fn pane_event(&mut self, event: PaneEvent);
    /// Leaves master or notes-page mode before normal slide work resumes.
    fn leave_special_view(&mut self);
    /// Completes a shape gesture without re-arming the catalog command.
    fn complete_drawing(&mut self);
    fn continue_show_after_view(&mut self);
    fn start_show(&mut self, here: bool, presenter: bool);
    fn show_viewports(&mut self, ui: &mut egui::Ui);
    fn slides_arrived(&mut self, slide: u32, slides: Vec<Slide>);
    fn slide_info_arrived(&mut self, part: u32, json: &str);
    fn show_info_arrived(&mut self, json: &str);
    /// The commands of the window that only a presentation has; `false` to
    /// leave `gui` to the editor.
    fn slide_gui(&mut self, gui: Gui) -> bool;
    /// The selection pane.
    fn objects_pane(&mut self, ui: &mut egui::Ui);
    /// The panel on the left: masters, the outline or the thumbnails.
    fn slide_navigation(&mut self, ui: &mut egui::Ui, out: &mut Vec<Cmd>);
    fn slide_sorter(&mut self, ui: &mut egui::Ui, size: (i32, i32));
}

impl Presentation for Editor<ImpressModule> {
    fn show_chart_data(&mut self) {
        let data = &mut self.module.chart_data;
        let look = std::mem::take(&mut data.look).then(chart_data::read);
        let asked = data.show(&self.ctx, &self.texts);
        for request in look.into_iter().chain(asked) {
            let action = request.to_string();
            let doc = self.doc;
            self.send(&Request::Sidebar { doc, action });
        }
    }

    fn ask_slide_info(&mut self) {
        if self.module.mode != Mode::Normal
            || self.module.slide_info_pending
            || self.helper_missing
            || !matches!(self.state, State::Open(_))
        {
            return;
        }
        self.module.slide_info_pending = true;
        let doc = self.doc;
        self.send(&Request::SlideInfo { doc });
    }

    fn ask_show_info(&mut self) {
        if self.module.show_info_pending
            || self.helper_missing
            || !matches!(self.state, State::Open(_))
        {
            return;
        }
        self.module.show_info_pending = true;
        let doc = self.doc;
        self.send(&Request::ShowInfo { doc });
    }

    fn ask_formula(&mut self) {
        if self.module.mode != Mode::Normal
            || self.helper_missing
            || self.module.formula_query_pending
            || self.module.formula_dialog.is_some()
            || !matches!(self.state, State::Open(_))
        {
            return;
        }
        self.module.formula_query_pending = true;
        let doc = self.doc;
        self.send(&Request::FormulaSource { doc });
    }

    fn formula_source_arrived(&mut self, json: &str, error: Option<String>) {
        self.module.formula_query_pending = false;
        if let Some(error) = error {
            self.notice = Some(self.texts.with("formula-error", "detail", &error));
            return;
        }
        let Ok(data) = serde_json::from_str::<formula::SourceData>(json) else {
            self.notice = Some(self.texts.get("formula-readback"));
            return;
        };
        self.module.formula_dialog = Some(if data.found && !data.id.is_empty() {
            FormulaDialog::new(Some(data.id), data.formula)
        } else {
            FormulaDialog::new(None, "x^2".into())
        });
    }

    fn formula_arrived(&mut self, json: &str, error: Option<String>) {
        if error.is_some() {
            // The helper can mutate before its answer write or read-back fails.
            self.mark_changed();
        }
        if !self
            .module
            .formula_dialog
            .as_ref()
            .is_some_and(|dialog| dialog.pending)
        {
            return;
        }
        if let Some(error) = error {
            if let Some(dialog) = &mut self.module.formula_dialog {
                dialog.pending = false;
                dialog.error = Some(self.texts.with("formula-error", "detail", &error));
            }
            return;
        }
        let expected = self
            .module
            .formula_dialog
            .as_ref()
            .map(|dialog| dialog.source.clone());
        let data = serde_json::from_str::<formula::ResultData>(json);
        if let (Some(expected), Ok(data)) = (expected, data)
            && !data.id.is_empty()
            && data.formula == expected
        {
            self.module.formula_dialog = None;
            self.mark_changed();
            let part = self.module.thumbnails.current;
            self.view.invalidate(Some(part), None);
            self.module.thumbnails.invalidate(Some(part));
            self.module.slide_info_due = Some(self.ctx.input(|input| input.time) + 0.2);
            self.schedule_panes();
            return;
        }
        // A mismatch is not proof of a clean no-op; the native model may have
        // accepted only part of the requested formula.
        self.mark_changed();
        if let Some(dialog) = &mut self.module.formula_dialog {
            dialog.pending = false;
            dialog.error = Some(self.texts.get("formula-readback"));
        }
    }

    fn ask_pane(&mut self, pane: PaneKind, restart: bool) {
        let open = match pane {
            PaneKind::Outline => self.module.panes.outline_open,
            PaneKind::Objects => self.module.panes.objects_open,
        };
        if self.module.mode != Mode::Normal
            || self.helper_missing
            || !open
            || !matches!(self.state, State::Open(_))
        {
            return;
        }
        let part = self.module.thumbnails.current;
        let doc = self.doc;
        if let Some(request) = self.module.panes.request(pane, doc, part, restart) {
            self.send(&request);
        }
    }

    fn schedule_panes(&mut self) {
        if self.module.mode == Mode::Normal
            && (self.module.panes.outline_open || self.module.panes.objects_open)
        {
            self.module.panes_due = Some(self.ctx.input(|input| input.time) + 0.2);
        }
    }

    fn poll_panes(&mut self) {
        let time = self.ctx.input(|input| input.time);
        if self.module.panes_due.is_some_and(|due| due <= time) {
            self.module.panes_due = None;
            self.ask_pane(PaneKind::Outline, false);
            self.ask_pane(PaneKind::Objects, false);
        }
        if let Some(due) = self.module.panes_due {
            self.ctx
                .request_repaint_after(Duration::from_secs_f64((due - time).max(0.0)));
        }
    }

    fn poll_slide_info(&mut self) {
        let time = self.ctx.input(|input| input.time);
        if self.module.slides.is_empty() {
            if self.view.tiles_received > 0 && self.view.complete {
                // The first visible slide is ready; now collect fonts and metadata.
                self.module.slide_info_due = Some(time);
            } else if self
                .module
                .initial_metadata_deadline
                .is_some_and(|deadline| Instant::now() >= deadline)
            {
                self.module.slide_info_due = Some(time);
            }
        }
        if self.module.slide_info_due.is_some_and(|due| due <= time) {
            self.module.slide_info_due = None;
            self.ask_slide_info();
        }
        if let Some(due) = self.module.slide_info_due {
            self.ctx
                .request_repaint_after(Duration::from_secs_f64((due - time).max(0.0)));
        }
        if let Some(deadline) = self.module.initial_metadata_deadline {
            self.ctx
                .request_repaint_after(deadline.saturating_duration_since(Instant::now()));
        }
    }

    /// Sends one notes draft to its own slide, even if a late reply arrives
    /// after the user has already moved to another slide.
    fn send_notes_flush(&mut self, flush: notes::NotesFlush) {
        self.module.notes.clear_after_flush();
        if !matches!(self.state, State::Open(_)) {
            return;
        }
        let current = self.module.thumbnails.current;
        let elsewhere = flush.part != current;
        if elsewhere {
            self.edit(Edit::ShowSlide(flush.part));
        }
        let values = [("Text", "string", flush.text.into())];
        self.perform_cmd(Cmd::with("libregui:slide-notes", &values));
        if elsewhere {
            self.edit(Edit::ShowSlide(current));
        }
    }

    /// Writes the current draft before an action that could change its slide.
    fn flush_notes(&mut self) {
        if let Some(flush) = self.module.notes.flush() {
            self.send_notes_flush(flush);
        }
    }

    fn sync_notes_slide(&mut self, part: u32) {
        if let Some(flush) = self.module.notes.begin_slide(part) {
            self.send_notes_flush(flush);
            let _ = self.module.notes.begin_slide(part);
        }
    }

    fn apply_notes_update(&mut self, update: notes::SlideUpdate) {
        if let notes::SlideUpdate::Flush(flush) = update {
            self.send_notes_flush(flush);
        }
    }

    fn filter_slide_comments(&mut self) {
        let hash = self
            .module
            .slides
            .get(self.module.thumbnails.current as usize)
            .map(|slide| slide.hash.as_str())
            .unwrap_or_default();
        self.review.comments = self
            .module
            .all_comments
            .iter()
            .filter(|comment| comment.parthash.is_empty() || comment.parthash == hash)
            .cloned()
            .collect();
    }

    /// Visible focus targets in their forward traversal order.
    fn slide_panes(&self) -> Vec<(FocusPane, egui::Id)> {
        if !matches!(self.state, State::Open(_)) {
            return Vec::new();
        }
        let mut panes = Vec::new();
        match self.module.mode {
            Mode::Sorter => {
                if let Some(id) = self.module.sorter.current_id {
                    panes.push((FocusPane::Sorter, id));
                }
            }
            Mode::Normal | Mode::Notes | Mode::Master => {
                if let Some(id) = self.view.focus_id {
                    panes.push((FocusPane::Document, id));
                }
                match self.module.mode {
                    Mode::Normal => {
                        if self.module.panes.outline_open {
                            if let Some(id) = self.module.panes.outline_focus_id {
                                panes.push((FocusPane::Outline, id));
                            }
                        } else if let Some(id) = self.module.thumbnails.current_id {
                            panes.push((FocusPane::Thumbnails, id));
                        }
                    }
                    Mode::Master => {
                        if let Some(id) = self.module.master_focus_id {
                            panes.push((FocusPane::Masters, id));
                        }
                    }
                    Mode::Notes | Mode::Sorter => {}
                }
            }
        }
        if let Some(id) = self.ribbon.focus_target {
            panes.push((FocusPane::Ribbon, id));
        }
        if self.module.notes_visible && self.module.mode == Mode::Normal {
            panes.push((FocusPane::Notes, notes::focus_id()));
        }
        if self.deck_is("animation")
            && self.module.mode == Mode::Normal
            && let Some(id) = self.module.animation_focus_id
        {
            panes.push((FocusPane::Animation, id));
        }
        if self.module.panes.objects_open
            && self.module.mode == Mode::Normal
            && let Some(id) = self.module.panes.objects_focus_id
        {
            panes.push((FocusPane::Selection, id));
        }
        if self.navigation.is_some() {
            panes.push((FocusPane::Navigation, panels::navigation_focus_id()));
        }
        panes
    }

    fn switch_slide_pane(&mut self, ctx: &egui::Context, reverse: bool) {
        let panes = self.slide_panes();
        if panes.is_empty() {
            return;
        }
        let focused = ctx.memory(|memory| memory.focused());
        let current = panes.iter().position(|(_, id)| Some(*id) == focused);
        let next = match current {
            Some(index) if reverse => (index + panes.len() - 1) % panes.len(),
            Some(index) => (index + 1) % panes.len(),
            None if reverse => panes.len() - 1,
            None => 0,
        };
        let (pane, id) = panes[next];
        ctx.memory_mut(|memory| memory.request_focus(id));
        self.view_focused = pane == FocusPane::Document;
        self.module.thumbnails.focused = pane == FocusPane::Thumbnails;
        self.module.sorter.focused = pane == FocusPane::Sorter;
        match pane {
            FocusPane::Thumbnails => self.module.thumbnails.focused_id = Some(id),
            FocusPane::Sorter => self.module.sorter.focused_id = Some(id),
            FocusPane::Document
            | FocusPane::Outline
            | FocusPane::Selection
            | FocusPane::Masters
            | FocusPane::Ribbon
            | FocusPane::Notes
            | FocusPane::Animation
            | FocusPane::Navigation => {}
        }
    }

    fn focus_document_pane(&mut self) {
        if let Some(id) = self.view.focus_id {
            self.ctx.memory_mut(|memory| memory.request_focus(id));
            self.view_focused = true;
        } else if !self.module.panes.outline_open
            && let Some(id) = self.module.thumbnails.current_id
        {
            self.ctx.memory_mut(|memory| memory.request_focus(id));
            self.module.thumbnails.focused = true;
        }
    }

    /// Keys that apply to a selected object rather than to a slide or text.
    fn object_keys(&mut self, ctx: &egui::Context) -> bool {
        let thumbnail_focus = self.module.thumbnails.focused
            && ctx.memory(|memory| memory.focused()) == self.module.thumbnails.focused_id;
        let list_focus = self
            .focused_pane()
            .is_some_and(|pane| matches!(pane, "outline" | "selection"));
        if thumbnail_focus
            || list_focus
            || self.module.mode == Mode::Sorter
            || self.view.cursor_active
            || self.format.object.is_none()
        {
            return false;
        }
        use egui::{Key, Modifiers};
        let Some(object) = self.format.object else {
            return false;
        };
        for (key, dx, dy) in [
            (Key::ArrowLeft, -1, 0),
            (Key::ArrowRight, 1, 0),
            (Key::ArrowUp, 0, -1),
            (Key::ArrowDown, 0, 1),
        ] {
            if ctx.input_mut(|input| consume_exact(input, Modifiers::COMMAND, key)) {
                let area = Area {
                    x: object.area.x + dx * 15,
                    y: object.area.y + dy * 15,
                    ..object.area
                };
                self.perform_cmd(objects::position(area));
                return true;
            }
            if ctx.input_mut(|input| consume_exact(input, Modifiers::SHIFT, key)) {
                let area = objects::resized(
                    object.area,
                    7,
                    (dx * object.area.width / 20, dy * object.area.height / 20),
                    false,
                    false,
                );
                self.perform_cmd(objects::place(area));
                return true;
            }
            if dx != 0 && ctx.input_mut(|input| consume_exact(input, Modifiers::ALT, key)) {
                let direction = if dx < 0 { 1500 } else { -1500 };
                let angle = (object.angle + direction).rem_euclid(36_000);
                self.perform_cmd(objects::rotation(object.area, angle));
                return true;
            }
        }
        if ctx.input_mut(|input| consume_exact(input, Modifiers::COMMAND, Key::D)) {
            self.run("object-duplicate");
            return true;
        }
        if ctx
            .input_mut(|input| consume_exact(input, Modifiers::COMMAND | Modifiers::SHIFT, Key::G))
        {
            self.run("object-ungroup");
            return true;
        }
        if ctx.input_mut(|input| consume_exact(input, Modifiers::COMMAND, Key::G)) {
            self.run("object-group");
            return true;
        }
        if ctx.input_mut(|input| consume_exact(input, Modifiers::COMMAND, Key::C)) {
            self.object_clipboard = system_clipboard();
            self.object_copied = true;
            self.edit(Edit::Command(".uno:Copy".into()));
            return true;
        }
        if self.object_copied
            && self.native_clipboard_ready()
            && ctx.input_mut(|input| consume_exact(input, Modifiers::COMMAND, Key::V))
        {
            if system_clipboard() == self.object_clipboard {
                self.edit(Edit::Command(".uno:Paste".into()));
                return true;
            }
            // Somebody else changed the system clipboard: use the normal path.
            self.object_copied = false;
        }
        false
    }

    /// Slide navigation that depends on which pane has the keyboard.
    fn slide_keys(&mut self, ctx: &egui::Context) {
        if matches!(self.module.mode, Mode::Master | Mode::Notes) || self.view.cursor_active {
            return;
        }
        use egui::{Key, Modifiers};
        let memory_focus = ctx.memory(|memory| memory.focused());
        let thumbnail_focus =
            self.module.thumbnails.focused && memory_focus == self.module.thumbnails.focused_id;
        let sorter_focus =
            self.module.sorter.focused && memory_focus == self.module.sorter.focused_id;
        let document_focus = self.view_focused && self.module.mode == Mode::Normal;
        if memory_focus.is_some() && !thumbnail_focus && !sorter_focus && !document_focus {
            return;
        }
        let focused = thumbnail_focus || sorter_focus;
        let go = |editor: &mut Self, part: u32| {
            let last = editor.module.slides.len().saturating_sub(1) as u32;
            let part = part.min(last);
            editor.module.thumbnails.current = part;
            editor.edit(Edit::ShowSlide(part));
        };
        let page = |editor: &mut Self, ctx: &egui::Context, down: bool| {
            if ctx.input_mut(|input| {
                consume_exact(
                    input,
                    Modifiers::NONE,
                    if down { Key::PageDown } else { Key::PageUp },
                )
            }) {
                let current = editor.module.thumbnails.current;
                go(
                    editor,
                    if down {
                        current.saturating_add(1)
                    } else {
                        current.saturating_sub(1)
                    },
                );
                true
            } else {
                false
            }
        };
        if page(self, ctx, false) || page(self, ctx, true) {
            return;
        }
        if self.object_keys(ctx) {
            return;
        }
        if !focused {
            return;
        }
        for (key, down) in [(Key::ArrowUp, false), (Key::ArrowDown, true)] {
            if ctx
                .input_mut(|input| consume_exact(input, Modifiers::COMMAND | Modifiers::SHIFT, key))
            {
                self.run(if down { "slide-last" } else { "slide-first" });
                return;
            }
            if ctx.input_mut(|input| consume_exact(input, Modifiers::COMMAND, key)) {
                self.run(if down { "slide-down" } else { "slide-up" });
                return;
            }
            if ctx.input_mut(|input| consume_exact(input, Modifiers::NONE, key)) {
                let current = self.module.thumbnails.current;
                go(
                    self,
                    if down {
                        current.saturating_add(1)
                    } else {
                        current.saturating_sub(1)
                    },
                );
                return;
            }
        }
        for (key, command) in [(Key::Delete, "slide-delete"), (Key::Enter, "slide-new")] {
            if self.module.mode == Mode::Sorter && key == Key::Enter {
                continue;
            }
            if ctx.input_mut(|input| consume_exact(input, Modifiers::NONE, key)) {
                self.run(command);
                return;
            }
        }
        for (key, last) in [(Key::Home, false), (Key::End, true)] {
            if ctx.input_mut(|input| consume_exact(input, Modifiers::NONE, key)) {
                let part = if last {
                    self.module.slides.len().saturating_sub(1) as u32
                } else {
                    0
                };
                go(self, part);
                return;
            }
        }
    }

    fn pane_event(&mut self, event: PaneEvent) {
        let id = match &event {
            PaneEvent::ShowSlide(_) => None,
            PaneEvent::SelectObject(id)
            | PaneEvent::SetObjectVisibility { id, .. }
            | PaneEvent::OrderObject { id, .. } => Some(id),
        };
        if id.is_some_and(|id| !self.module.panes.objects.iter().any(|row| &row.id == id)) {
            return;
        }
        match event {
            PaneEvent::ShowSlide(part) if (part as usize) < self.module.slides.len() => {
                self.edit(Edit::ShowSlide(part));
            }
            PaneEvent::ShowSlide(_) => {}
            PaneEvent::SelectObject(id) => {
                self.module.panes.selected_object = Some(id.clone());
                for row in &mut self.module.panes.objects {
                    row.selected = row.id == id;
                }
                let values = [("Id", "string", id.into())];
                self.perform_cmd(Cmd::with("libregui:select-object", &values));
            }
            PaneEvent::SetObjectVisibility { id, visible } => {
                if let Some(row) = self
                    .module
                    .panes
                    .objects
                    .iter_mut()
                    .find(|row| row.id == id)
                {
                    row.visible = visible;
                }
                let values = [
                    ("Id", "string", id.into()),
                    ("Visible", "boolean", visible.into()),
                ];
                self.perform_cmd(Cmd::with("libregui:set-object-visibility", &values));
                // Placeholder layer changes do not consistently emit LOK tile
                // invalidation, so invalidate the affected slide explicitly.
                let part = self.module.thumbnails.current;
                self.view.invalidate(Some(part), None);
                self.module.thumbnails.invalidate(Some(part));
                self.schedule_panes();
            }
            PaneEvent::OrderObject { id, command } => {
                self.module.panes.selected_object = Some(id.clone());
                for row in &mut self.module.panes.objects {
                    row.selected = row.id == id;
                }
                let values = [("Id", "string", id.into())];
                self.perform_cmd(Cmd::with("libregui:select-object", &values));
                self.run(command);
            }
        }
    }

    /// Leaves master or notes-page mode before normal slide work resumes.
    fn leave_special_view(&mut self) {
        match self.module.mode {
            Mode::Master => self.edit(Edit::Command(".uno:CloseMasterView".into())),
            Mode::Notes => self.edit(Edit::Command(".uno:NormalMultiPaneGUI".into())),
            Mode::Normal | Mode::Sorter => {}
        }
        if matches!(self.module.mode, Mode::Master | Mode::Notes) {
            self.module.mode = Mode::Normal;
            self.module.sorter.focused = false;
            self.view.invalidate(None, None);
            self.module.thumbnails.invalidate(None);
        }
    }

    /// Completes a shape gesture without re-arming the catalog command.
    fn complete_drawing(&mut self) {
        for action in self.drawing.take_actions() {
            let drawing::Action::InsertShape { command, area } = action;
            match command {
                "shape-rectangle" => {
                    self.edit(Edit::Command(".uno:BasicShapes.rectangle".into()));
                }
                "shape-ellipse" => {
                    self.edit(Edit::Command(".uno:BasicShapes.ellipse".into()));
                }
                _ => match crate::command(command).run {
                    Run::Uno(name) => self.edit(Edit::Command(name.into())),
                    Run::UnoWith(name, arguments) => {
                        self.command_with(name, arguments.to_owned());
                    }
                    _ => {}
                },
            }
            if let Some(area) = area {
                self.perform_cmd(objects::frame(area));
            }
            // The UNO shape command also arms LibreOffice's native tool. Leave
            // it after the one app-driven gesture so the next click selects
            // rather than inserting an unexpected default-sized shape.
            self.edit(Edit::Key {
                character: 0,
                code: 1281,
            });
            // Escape also clears the selection. Select the new shape directly:
            // its centre is not clickable for hollow rings, frames and brackets.
            self.command_with("libregui:select-last-shape", "{}".into());
        }
    }

    fn continue_show_after_view(&mut self) {
        if self.module.show_view_resized
            && self.module.show_view_context
            && let Some((here, presenter)) = self.module.show_after_view.take()
        {
            self.start_show(here, presenter);
        }
    }

    fn start_show(&mut self, here: bool, presenter: bool) {
        self.flush_notes();
        self.cancel_drawing();
        if self.helper_missing {
            self.notice = Some(self.texts.get("helper-missing"));
            return;
        }
        if self.module.slides.is_empty() {
            // Do not start an empty show while the first metadata is pending.
            self.module.slide_info_due = Some(self.ctx.input(|input| input.time));
            return;
        }
        if matches!(self.module.mode, Mode::Master | Mode::Notes) {
            self.module.show_after_view = Some((here, presenter));
            self.module.show_view_resized = false;
            self.module.show_view_context = false;
            self.leave_special_view();
            return;
        }
        let State::Open(size) = self.state else {
            return;
        };
        self.ask_show_info();
        let start = if here {
            self.module.thumbnails.current
        } else {
            self.module
                .slides
                .iter()
                .position(|slide| slide.visible)
                .unwrap_or(0) as u32
        };
        self.module.show = Some(ShowView::new(
            &self.module.slides,
            &self.module.show_info,
            size,
            start,
            presenter,
        ));
    }

    fn show_viewports(&mut self, ui: &mut egui::Ui) {
        if self.module.show.is_none() {
            return;
        }
        let warn = self
            .module
            .show
            .as_mut()
            .is_some_and(|show| show.take_no_animation_warning());
        if warn {
            self.notice = Some(self.texts.get("show-no-animation"));
        }
        let ctx = ui.ctx().clone();
        let title = self.texts.get("tab-slide-show");
        let presenter_title = self.texts.get("show-presenter");
        let texts = &self.texts;
        let doc = self.doc;
        let engine = &mut self.engine;
        let Some(show) = self.module.show.as_mut() else {
            return;
        };
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("show"),
            egui::ViewportBuilder::default()
                .with_inner_size(ctx.viewport_rect().size())
                .with_fullscreen(true)
                .with_decorations(false)
                .with_title(title),
            |ui, _| show.paint_show(ui, texts, engine.as_mut(), doc),
        );
        if show.presenter() {
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("presenter"),
                egui::ViewportBuilder::default()
                    .with_title(presenter_title)
                    .with_inner_size([900.0, 600.0]),
                |ui, _| show.paint_presenter(ui, texts, engine.as_mut(), doc),
            );
        }
        let close = show.close();
        let return_to = show.return_to();
        if close {
            self.module.show = None;
            if self.module.restart_after_show {
                self.module.restart_after_show = false;
                self.engine_lost();
                // start() cleared this for the new load; restore it afterwards
                // so Opened can select the slide on which the show ended.
                self.module.resume_part = return_to;
            } else if let Some(part) = return_to {
                self.edit(Edit::ShowSlide(part));
            }
        }
    }

    fn slides_arrived(&mut self, slide: u32, slides: Vec<Slide>) {
        self.module.initial_metadata_deadline = None;
        // Part numbers are positions, not identities: reorder invalidates
        // every cache even when the number of slides stays the same. The
        // first metadata reply must not discard tiles painted before it.
        let initial = self.module.slides.is_empty();
        let reordered = !initial
            && (slides.len() != self.module.slides.len()
                || self
                    .module
                    .slides
                    .iter()
                    .zip(&slides)
                    .any(|(old, new)| old.hash != new.hash));
        let changed = self.module.thumbnails.current != slide;
        if reordered {
            self.view.invalidate(None, None);
            self.module.thumbnails.invalidate(None);
        }
        if changed || reordered {
            self.module.regroup_available = false;
            self.format.object = None;
            self.format.graphic = None;
            self.view.graphic = None;
            self.view.object = None;
        }
        self.module.slide_info_due = Some(self.ctx.input(|input| input.time) + 0.2);
        self.module.slides = slides;
        self.module.thumbnails.current = slide;
        if changed || reordered {
            self.review.cancel_writing();
            self.filter_slide_comments();
        }
        self.sync_notes_slide(slide);
        self.view.set_part(slide);
        self.ask_pane(PaneKind::Outline, true);
        self.ask_pane(PaneKind::Objects, true);
    }

    fn slide_info_arrived(&mut self, part: u32, json: &str) {
        self.module.slide_info_pending = false;
        if part != self.module.thumbnails.current {
            self.module.slide_info_due = Some(self.ctx.input(|input| input.time));
            return;
        }
        if json.is_empty() {
            self.helper_missing = true;
        } else {
            match serde_json::from_str::<SlideInfo>(json) {
                Ok(info) => {
                    let part = self.module.thumbnails.current;
                    let update = self.module.notes.update_slide(part, &info.notes);
                    self.module.slide_info = info;
                    self.apply_notes_update(update);
                }
                Err(error) => eprintln!("slide info: {error}"),
            }
        }
    }

    fn show_info_arrived(&mut self, json: &str) {
        self.module.show_info_pending = false;
        if json.is_empty() {
            self.helper_missing = true;
            return;
        }
        match serde_json::from_str::<Value>(json) {
            Ok(value) => {
                match serde_json::from_value(value["Slides"].clone()) {
                    Ok(info) => {
                        self.module.show_info = info;
                        let infos = self.module.show_info.clone();
                        if let Some(show) = &mut self.module.show {
                            show.set_info(&infos);
                        }
                    }
                    Err(error) => eprintln!("slide show info: {error}"),
                }
                self.module.masters =
                    serde_json::from_value(value["Masters"].clone()).unwrap_or_default();
                self.module.current_master = value["CurrentMaster"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned();
            }
            Err(error) => eprintln!("slide show info: {error}"),
        }
    }

    /// The commands of the window that only a presentation has; `false` to
    /// leave `gui` to the editor.
    fn slide_gui(&mut self, gui: Gui) -> bool {
        match gui {
            Gui::NewDesign => self.module.design_dialog = Some(DesignDialog::new()),
            Gui::HideSlide => {
                let current = self.module.thumbnails.current as usize;
                let shown = self
                    .module
                    .slides
                    .get(current)
                    .is_none_or(|slide| slide.visible);
                let name = if shown {
                    ".uno:HideSlide"
                } else {
                    ".uno:ShowSlide"
                };
                self.edit(Edit::Command(name.to_owned()));
            }
            Gui::DeleteSlide => {
                if self.module.slides.len() <= 1 {
                    return true;
                }
                let mut chosen: Vec<u32> = self
                    .module
                    .slides
                    .iter()
                    .enumerate()
                    .filter(|(_, slide)| slide.selected)
                    .map(|(part, _)| part as u32)
                    .collect();
                if chosen.is_empty() {
                    chosen.push(self.module.thumbnails.current);
                }
                // LibreOffice refuses to delete the only remaining slide.
                if chosen.len() == self.module.slides.len() {
                    chosen.retain(|&part| part != 0);
                }
                chosen.sort_unstable_by_key(|&part| std::cmp::Reverse(part));
                for part in chosen {
                    self.edit(Edit::ShowSlide(part));
                    self.edit(Edit::SelectSlides(vec![part]));
                    self.edit(Edit::Command(".uno:DeletePage".into()));
                }
            }
            Gui::ShapeRectangle => self.drawing.begin("shape-rectangle"),
            Gui::ShapeEllipse => self.drawing.begin("shape-ellipse"),
            Gui::TextBox => {
                self.edit(Edit::Command(".uno:Text".into()));
                self.drawing.begin_text();
            }
            // The rest needs a document.
            _ if !matches!(self.state, State::Open(_)) => return false,
            Gui::Formula => self.ask_formula(),
            Gui::ShowStart => self.start_show(false, false),
            Gui::ShowHere => self.start_show(true, false),
            Gui::ShowPresenter => self.start_show(true, true),
            Gui::SlideBackgroundAll => {
                let values = [
                    ("Color", "long", self.module.slide_info.background.into()),
                    ("All", "boolean", true.into()),
                ];
                self.perform_cmd(Cmd::with("libregui:slide-background", &values));
            }
            Gui::SlideReset => {
                let layout = self.module.slide_info.layout;
                let values = [("WhatLayout", "long", layout.into())];
                self.perform_cmd(Cmd::with(".uno:AssignLayout", &values));
            }
            Gui::ViewNotes => {
                self.flush_notes();
                self.module.notes_visible ^= true;
                let notes = self.module.notes_visible;
                self.settings.change(|settings| settings.notes = notes);
            }
            Gui::ViewNotesPage => {
                self.flush_notes();
                self.cancel_drawing();
                if self.module.mode == Mode::Notes {
                    self.leave_special_view();
                } else {
                    self.leave_special_view();
                    self.module.mode = Mode::Notes;
                    self.view.invalidate(None, None);
                    self.module.thumbnails.invalidate(None);
                    self.edit(Edit::Command(".uno:NotesMode".into()));
                }
            }
            Gui::ViewOutline => {
                if self.module.mode == Mode::Normal {
                    let return_focus =
                        self.module.panes.outline_open && self.focused_pane() == Some("outline");
                    self.module.panes.outline_open ^= true;
                    self.module.thumbnails.focused = false;
                    self.ask_pane(PaneKind::Outline, true);
                    if return_focus {
                        self.focus_document_pane();
                    }
                }
            }
            Gui::SelectionPane => {
                if self.module.mode == Mode::Normal {
                    let return_focus =
                        self.module.panes.objects_open && self.focused_pane() == Some("selection");
                    self.module.panes.objects_open ^= true;
                    self.ask_pane(PaneKind::Objects, true);
                    if return_focus {
                        self.focus_document_pane();
                    }
                }
            }
            Gui::ViewNormal | Gui::MasterClose => self.leave_special_view(),
            Gui::ViewSorter => {
                self.cancel_drawing();
                self.module.thumbnails.focused = false;
                self.leave_special_view();
                self.module.mode = Mode::Sorter;
                self.ask_show_info();
                self.view.invalidate(None, None);
                self.module.thumbnails.invalidate(None);
            }
            Gui::ViewMaster => {
                self.flush_notes();
                self.cancel_drawing();
                self.module.thumbnails.focused = false;
                self.module.sorter.focused = false;
                self.leave_special_view();
                self.module.mode = Mode::Master;
                self.ask_show_info();
                self.view.invalidate(None, None);
                self.module.thumbnails.invalidate(None);
                self.edit(Edit::Command(".uno:SlideMasterPage".into()));
            }
            Gui::AnimationPane => {
                if self.module.mode == Mode::Normal {
                    let open = !self.deck_is("animation");
                    self.open_deck(open.then_some("animation"));
                }
            }
            Gui::AnimationTiming => {
                if self.helper_missing || self.module.slide_info.effects.is_empty() {
                    return true;
                }
                let last = self.module.slide_info.effects.len() - 1;
                self.module.animation_selected = self.module.animation_selected.min(last);
                let selected = self.module.animation_selected;
                if let Some(effect) = self.module.slide_info.effects.get(selected).cloned() {
                    self.dialog = Some(Dialog::animation_timing(selected, &effect));
                }
            }
            Gui::AnimationEarlier | Gui::AnimationLater => {
                if self.module.slide_info.effects.is_empty() {
                    return true;
                }
                let count = self.module.slide_info.effects.len();
                self.module.animation_selected = self.module.animation_selected.min(count - 1);
                let selected = self.module.animation_selected;
                let earlier = gui == Gui::AnimationEarlier;
                if earlier && selected == 0 || !earlier && selected + 1 >= count {
                    return true;
                }
                let values = [
                    ("Index", "long", selected.into()),
                    ("Earlier", "boolean", earlier.into()),
                ];
                self.perform_cmd(Cmd::with("libregui:order-effect", &values));
            }
            Gui::AnimationNone => {
                self.perform_cmd(Cmd::with("libregui:remove-selected-effects", &[]));
            }
            Gui::TransitionTiming => {
                if !self.helper_missing {
                    self.dialog = Some(Dialog::slide_timing(&self.module.slide_info));
                }
            }
            Gui::TransitionAll => {
                let info = &self.module.slide_info;
                let values = [
                    ("TransitionType", "long", info.transition_type.into()),
                    ("TransitionSubtype", "long", info.transition_subtype.into()),
                    (
                        "TransitionDirection",
                        "boolean",
                        info.transition_direction.into(),
                    ),
                    (
                        "TransitionDuration",
                        "float",
                        info.transition_duration.into(),
                    ),
                    (
                        "TransitionFadeColor",
                        "long",
                        info.transition_fade_color.into(),
                    ),
                    ("Change", "long", info.change.into()),
                    ("Duration", "long", info.duration.into()),
                    ("All", "boolean", true.into()),
                ];
                self.perform_cmd(Cmd::with("libregui:set-slide", &values));
            }
            Gui::SlideSizeCustom => {
                if let State::Open(size) = self.state {
                    self.dialog = Some(Dialog::slide_size(size));
                }
            }
            Gui::SlideFooter => {
                if !self.helper_missing {
                    self.dialog = Some(Dialog::slide_footer(&self.module.slide_info));
                }
            }
            _ => return false,
        }
        true
    }

    /// The selection pane.
    fn objects_pane(&mut self, ui: &mut egui::Ui) {
        let open = matches!(self.state, State::Open(_));
        if !open || self.module.mode != Mode::Normal || !self.module.panes.objects_open {
            return;
        }
        let return_focus = self.focused_pane() == Some("selection");
        let mut events = Vec::new();
        let panes = &mut self.module.panes;
        slide_panes::objects_panel(
            ui,
            &self.texts,
            &panes.objects,
            &mut panes.selected_object,
            &mut panes.objects_open,
            &mut panes.objects_focus_id,
            &mut events,
        );
        for event in events {
            self.pane_event(event);
        }
        if return_focus && !self.module.panes.objects_open {
            self.focus_document_pane();
        }
    }

    /// The panel on the left: masters, the outline or the thumbnails.
    fn slide_navigation(&mut self, ui: &mut egui::Ui, out: &mut Vec<Cmd>) {
        if matches!(self.state, State::Open(_)) && self.module.mode == Mode::Master {
            let mut chosen = None;
            egui::Panel::left("masters")
                .default_size(190.0)
                .show(ui, |ui| {
                    ui.strong(self.texts.get("tab-slide-master"));
                    ui.separator();
                    for (part, name) in self.module.masters.iter().enumerate() {
                        let current = self.module.current_master == *name;
                        let response = ui.selectable_label(current, name);
                        if part == 0 || current {
                            self.module.master_focus_id = Some(response.id);
                        }
                        if response.clicked() {
                            chosen = Some((part as u32, name.clone()));
                        }
                    }
                });
            if let Some((part, name)) = chosen {
                self.module.current_master = name;
                self.view.set_part(part);
                self.view.invalidate(None, None);
                self.edit(Edit::ShowSlide(part));
                self.ask_show_info();
            }
        }
        let State::Open(size) = self.state else {
            return;
        };
        if self.module.mode != Mode::Normal {
            return;
        }
        if self.module.panes.outline_open {
            let return_focus = self.focused_pane() == Some("outline");
            let mut events = Vec::new();
            let panes = &mut self.module.panes;
            slide_panes::outline_panel(
                ui,
                &self.texts,
                &panes.outline,
                self.module.thumbnails.current,
                &mut panes.outline_open,
                &mut panes.outline_focus_id,
                &mut events,
            );
            for event in events {
                self.pane_event(event);
            }
            if return_focus && !self.module.panes.outline_open {
                self.focus_document_pane();
            }
        } else {
            let mut chosen = Vec::new();
            egui::Panel::left("thumbnails")
                .default_size(190.0)
                .show(ui, |ui| {
                    let module = &mut self.module;
                    module.thumbnails.show(
                        ui,
                        &self.texts,
                        &module.slides,
                        size,
                        module.slide_info.background,
                        self.doc,
                        self.engine.as_mut(),
                        &mut chosen,
                        out,
                        module.thumbnail_menu,
                    );
                });
            for edit in chosen {
                self.edit(edit);
            }
        }
    }

    fn slide_sorter(&mut self, ui: &mut egui::Ui, size: (i32, i32)) {
        let module = &mut self.module;
        let actions = module.sorter.paint(
            ui,
            sorter::PaintInput {
                texts: &self.texts,
                slides: &module.slides,
                infos: &module.show_info,
                size,
                thumbnails: &mut module.thumbnails,
                context_menu: module.sorter_menu,
            },
        );
        for action in actions {
            match action {
                sorter::Action::Open(part) => {
                    self.module.mode = Mode::Normal;
                    self.module.sorter.focused = false;
                    self.edit(Edit::ShowSlide(part));
                }
                sorter::Action::Select(part) => self.edit(Edit::ShowSlide(part)),
                sorter::Action::SelectSlides(parts) => self.edit(Edit::SelectSlides(parts)),
                sorter::Action::Move { slides, gap } => {
                    self.edit(Edit::SelectSlides(slides));
                    let gap = gap.min(i32::MAX as usize) as i32;
                    self.edit(Edit::MoveSlides(gap - 1));
                }
                sorter::Action::RequestThumbnail(part, width, height) => {
                    self.send(&Request::Thumbnail {
                        doc: self.doc,
                        part,
                        width,
                        height,
                    });
                }
                sorter::Action::Command(id) => self.run(id),
                sorter::Action::Background(color) => {
                    self.perform_cmd(Cmd::with(
                        "libregui:slide-background",
                        &[("Color", "long", color.into())],
                    ));
                }
            }
        }
    }
}

impl Module for ImpressModule {
    const PROGRAM: Program = Program::Impress;
    const KIND: DocKind = DocKind::Slides;
    const COMMANDS: &'static [Command] = SLIDE_COMMANDS;
    const ONLY: Option<&'static [&'static str]> = Some(commands::SHARED);
    const MISSING: &'static [&'static str] = &MISSING;
    const LANGUAGES: &'static [(&'static str, &'static str)] = crate::LANGUAGES;
    const KEYS_ATTRIBUTE: Option<&'static str> = Some("slide-keys");
    const BLOCKED: &'static [(egui::Modifiers, egui::Key)] = commands::BLOCKED_SLIDES;
    const SAVE_COPY: &'static str = "save-pptx";
    const FORMATS: &'static [&'static str] = &["odp", "pptx", "ppt"];
    const OBJECT_TEXT: bool = true;

    fn tabs(format: &Formatting) -> Vec<Tab> {
        let mut tabs = vec![
            Tab::SlideHome,
            Tab::SlideInsert,
            Tab::SlideDesign,
            Tab::Transitions,
            Tab::Animations,
            Tab::SlideShow,
            Tab::SlideReview,
            Tab::SlideView,
        ];
        match format.context.as_str() {
            "Draw" | "DrawText" | "MultiObject" => tabs.push(Tab::ShapeFormat),
            "Graphic" => tabs.push(Tab::PictureFormat),
            "Table" => tabs.push(Tab::Table),
            "MasterPage" => tabs.push(Tab::SlideMaster),
            _ => {}
        }
        tabs
    }

    fn groups(tab: Tab) -> &'static [Group] {
        use Group as G;
        match tab {
            Tab::Table => &[G::SlideTableRows, G::SlideTableCells],
            Tab::SlideHome => &[
                G::SlideClipboard,
                G::Slides,
                G::SlideFont,
                G::SlideParagraph,
                G::Drawing,
                G::Editing,
            ],
            Tab::SlideInsert => &[
                G::SlideNew,
                G::Tables,
                G::Pictures,
                G::SlideIllustrations,
                G::Links,
                G::Comments,
                G::SlideText,
                G::SlideSymbols,
            ],
            Tab::SlideDesign => &[G::SlideSize],
            Tab::Transitions => &[G::TransitionCatalog, G::TransitionTiming],
            Tab::Animations => &[G::Animation, G::AnimationTiming],
            Tab::SlideShow => &[G::SlideShow, G::SlideShowSetup],
            Tab::SlideReview => &[G::SlideReview],
            Tab::SlideView => &[
                G::SlideViews,
                G::SlideMasterViews,
                G::SlideShowHide,
                G::SlideZoom,
                G::Window,
            ],
            Tab::ShapeFormat => &[
                G::ShapeInsert,
                G::FormStyles,
                G::SlideArrange,
                G::ObjectSize,
            ],
            Tab::PictureFormat => &[G::FormStyles, G::SlideArrange, G::ObjectSize],
            Tab::SlideMaster => &[
                G::Master,
                G::SlideFont,
                G::SlideParagraph,
                G::Drawing,
                G::SlideSize,
            ],
            _ => &[],
        }
    }

    fn properties(format: &Formatting) -> &'static [Group] {
        use Group as G;
        match format.context.as_str() {
            "Draw" | "Graphic" | "MultiObject" => &[G::ObjectSize, G::SlideArrange, G::FormStyles],
            "DrawText" => &[G::SlideFont, G::SlideParagraph, G::ObjectSize],
            "Table" => &[G::SlideFont, G::SlideParagraph, G::SlideTableCells],
            _ => &[G::Slides, G::SlideSize],
        }
    }

    fn usual_format(_settings: &Settings) -> &str {
        "odp"
    }

    fn configure(&mut self, settings: &Settings) {
        self.notes_visible = settings.notes;
    }

    fn reset(&mut self) {
        *self = Self {
            notes_visible: self.notes_visible,
            ..Self::default()
        };
    }

    fn describe(&self) -> String {
        // Whether each slide is selected.
        let selected: Vec<bool> = self.slides.iter().map(|slide| slide.selected).collect();
        format!("slide {} of {selected:?}", self.thumbnails.current)
    }

    fn paints_page(&self) -> bool {
        // The slide sorter does not paint the page, so it never completes it.
        self.mode != Mode::Sorter
    }

    fn normal_view(&self) -> bool {
        self.mode == Mode::Normal
    }

    fn has_dialog(&self) -> bool {
        self.design_dialog.is_some() || self.formula_dialog.is_some() || self.formula_query_pending
    }

    fn is_busy(&self) -> bool {
        // A show and its presenter own the keyboard, not the editor behind
        // them. This also prevents duplicate input in embedded viewports.
        self.has_dialog() || self.show.is_some()
    }

    fn ribbon_info(&self) -> &SlideInfo {
        &self.slide_info
    }

    fn decks(&self, texts: &Texts) -> Vec<sidebar::Deck> {
        if self.mode != Mode::Normal {
            return Vec::new();
        }
        let deck = |id: &str, icon, key| sidebar::Deck {
            id: id.to_owned(),
            icon,
            name: texts.get(key),
            picture: None,
        };
        vec![
            deck("masters", "view-master", "masters-title"),
            deck("transitions", "transition", "sidebar-transitions"),
            deck("animation", "animation-pane", "sidebar-animation"),
        ]
    }

    fn overview(&mut self) -> Option<&mut dyn Overview> {
        match self.mode {
            Mode::Sorter => Some(&mut self.sorter),
            _ => None,
        }
    }

    fn part_count(&self) -> Option<(u32, usize)> {
        Some((self.thumbnails.current, self.slides.len()))
    }

    fn effects(&self, deck: Option<&str>) -> &[state::Effect] {
        if deck == Some("animation") && self.mode == Mode::Normal {
            &self.slide_info.effects
        } else {
            &[]
        }
    }

    fn document_clicked(&mut self) {
        self.thumbnails.focused = false;
    }

    fn fill_format(&self, format: &mut Formatting) {
        format.effect_count = self.slide_info.effects.len();
        format.effect_selected = self.animation_selected;
        format.states.insert(
            "SlideBackground".into(),
            self.slide_info.background.to_string(),
        );
        format.outline_pane = self.panes.outline_open;
        format.selection_pane = self.panes.objects_open;
    }

    fn deck(&mut self, parts: DeckParts, ui: &mut egui::Ui, id: &str) -> Option<Vec<String>> {
        let mut requests = Vec::new();
        match id {
            "transitions" => parts.ribbon.transitions(
                ui,
                parts.texts,
                parts.format,
                Self::PROFILE,
                &self.slide_info,
                parts.helper_missing,
                parts.tips,
                parts.out,
            ),
            "animation" => animation::contents(
                ui,
                parts.texts,
                &self.slide_info.effects,
                &mut self.animation_selected,
                parts.out,
            ),
            "masters" => {
                let slides: Vec<u32> = (0..)
                    .zip(&self.slides)
                    .filter(|(_, slide)| slide.selected)
                    .map(|(part, _)| part)
                    .collect();
                requests.extend(self.masters_deck.show(ui, parts.texts, &slides));
            }
            _ => return None,
        }
        Some(requests)
    }

    fn refresh_decks(&mut self, ctx: &egui::Context, open: Option<&str>) -> Vec<String> {
        let mut requests = Vec::new();
        if open == Some("masters") {
            requests.extend(self.masters_deck.refresh(ctx));
        }
        requests
    }

    fn deck_focus(&mut self, close: Option<egui::Id>, deck: Option<&str>) {
        self.animation_focus_id = close.filter(|_| deck == Some("animation"));
    }

    fn table_dialog() -> Dialog {
        Dialog::slide_table()
    }

    fn flush(editor: &mut Editor<Self>) {
        editor.flush_notes();
    }

    fn before_save(editor: &mut Editor<Self>) {
        editor.flush_notes();
        if matches!(editor.module.mode, Mode::Master | Mode::Notes) {
            editor.leave_special_view();
        }
    }

    fn before_frame(editor: &mut Editor<Self>) {
        editor.poll_slide_info();
        editor.poll_panes();
        editor.show_chart_data();
    }

    fn keys(editor: &mut Editor<Self>, ctx: &egui::Context) {
        editor.slide_keys(ctx);
    }

    fn menu_key(editor: &mut Editor<Self>, ctx: &egui::Context) -> bool {
        let focus = ctx.memory(|memory| memory.focused());
        let context_menu = !editor.is_busy()
            && ctx.input_mut(|input| consume_exact(input, egui::Modifiers::SHIFT, egui::Key::F10));
        let module = &mut editor.module;
        module.thumbnail_menu = context_menu
            && module.mode == Mode::Normal
            && module.thumbnails.focused
            && focus == module.thumbnails.focused_id;
        module.sorter_menu = context_menu
            && module.mode == Mode::Sorter
            && module.sorter.focused
            && focus == module.sorter.focused_id;
        context_menu
            && !module.thumbnail_menu
            && !module.sorter_menu
            && module.mode == Mode::Normal
            && (editor.view_focused || focus.is_none())
    }

    /// F6 moves through the visible Impress panes.
    fn switch_pane(editor: &mut Editor<Self>, ctx: &egui::Context) -> bool {
        let (forward, reverse) = ctx.input_mut(|i| {
            (
                consume_exact(i, egui::Modifiers::NONE, egui::Key::F6),
                consume_exact(i, egui::Modifiers::SHIFT, egui::Key::F6),
            )
        });
        if forward || reverse {
            editor.switch_slide_pane(ctx, reverse);
        }
        true
    }

    fn skips_shortcut(editor: &Editor<Self>, shortcut: Shortcut) -> bool {
        // On keyboards where Plus needs Shift, zoom and superscript share a
        // physical key. Text editing gets the text command; outside it, the
        // same key zooms as specified.
        (matches!(shortcut.command.id, "subscript" | "superscript") && !editor.view.cursor_active)
            || (shortcut.command.id == "zoom-in"
                && shortcut.key == egui::Key::Plus
                && editor.view.cursor_active)
    }

    fn edit(editor: &mut Editor<Self>, edit: Edit) -> Edit {
        // Python helper actions have no native view-shell ID. Impress otherwise
        // rejects their undo under LibreOfficeKit. Repair keeps the normal
        // dispatch and slide-sorter synchronization while allowing that action.
        // An extension's command may open a data sheet.
        if let Edit::Command(name) = &edit
            && !name.starts_with(".uno:")
        {
            editor.module.chart_data.look = true;
        }
        let edit = match edit {
            Edit::Command(name) if name == ".uno:Undo" => Edit::CommandWith {
                name,
                arguments: r#"{"Undo":{"type":"unsigned short","value":1},"Repair":{"type":"boolean","value":true}}"#.into(),
            },
            Edit::Command(name) if name == ".uno:Redo" => Edit::CommandWith {
                name,
                arguments: r#"{"Redo":{"type":"unsigned short","value":1},"Repair":{"type":"boolean","value":true}}"#.into(),
            },
            other => other,
        };
        if matches!(&edit, Edit::ShowSlide(_) | Edit::MoveSlides(_)) {
            editor.flush_notes();
        }
        if matches!(&edit, Edit::ShowSlide(part) if *part != editor.module.thumbnails.current) {
            editor.module.regroup_available = false;
        }
        edit
    }

    fn changed(editor: &mut Editor<Self>) {
        editor.schedule_panes();
    }

    fn reply(editor: &mut Editor<Self>, reply: Reply) -> Option<Reply> {
        let current = editor.doc;
        if let Reply::Sidebar { doc, json } = &reply
            && *doc == current
            && editor.module.chart_data.receive(json)
        {
            editor.ctx.request_repaint();
            return None;
        }
        match reply {
            Reply::Invalidated { doc, part, area } if doc == current => {
                editor.module.thumbnails.invalidate(part);
                return Some(Reply::Invalidated { doc, part, area });
            }
            Reply::Slides {
                doc,
                current: slide,
                slides,
            } if doc == current => editor.slides_arrived(slide, slides),
            Reply::Thumbnail {
                doc,
                part,
                width,
                height,
                pixels,
            } if doc == current => {
                let size = [width as usize, height as usize];
                editor
                    .module
                    .thumbnails
                    .arrived(&editor.ctx, part, size, &pixels);
            }
            Reply::Picture {
                doc,
                part,
                width,
                height,
                pixels,
            } if doc == current => {
                if let Some(show) = &mut editor.module.show {
                    show.arrived(&editor.ctx, part, width, height, &pixels);
                }
            }
            Reply::Sidebar { doc, json } if doc == current => {
                let answer: Value = serde_json::from_str(&json).unwrap_or_default();
                if answer["Op"] != "masters" {
                    return Some(Reply::Sidebar { doc, json });
                }
                editor.module.masters_deck.receive(&editor.ctx, &answer);
                editor.ctx.request_repaint();
            }
            Reply::SlideInfo { doc, part, json } if doc == current => {
                editor.slide_info_arrived(part, &json);
            }
            Reply::FormulaSource { doc, json, error } if doc == current => {
                editor.formula_source_arrived(&json, error);
            }
            Reply::Formula {
                doc,
                id: _,
                json,
                error,
            } if doc == current => editor.formula_arrived(&json, error),
            Reply::PaneData {
                doc,
                pane,
                part,
                generation,
                json,
            } if doc == current => {
                let current_part = editor.module.thumbnails.current;
                match editor
                    .module
                    .panes
                    .accept(pane, part, generation, &json, current_part)
                {
                    PaneReply::Accepted | PaneReply::Superseded => {}
                    PaneReply::StalePart => editor.ask_pane(pane, true),
                    PaneReply::Invalid => {
                        if json.is_empty() {
                            editor.helper_missing = true;
                        } else {
                            eprintln!("pane data: invalid helper answer");
                        }
                    }
                }
            }
            Reply::ShowInfo { doc, json } if doc == current => editor.show_info_arrived(&json),
            other => return Some(other),
        }
        None
    }

    fn opened(editor: &mut Editor<Self>, part: u32) {
        // LibreOffice reports the context only when it changes, and the first
        // report may come before anyone listens. Nothing is selected in a
        // presentation just opened.
        if editor.format.context.is_empty() {
            editor.format.context = "DrawPage".to_owned();
        }
        let target = editor.module.resume_part.take().unwrap_or(part);
        editor.view.set_part(target);
        editor.module.thumbnails.current = target;
        // Paint first. If painting fails, metadata still arrives after ten
        // wall-clock seconds instead of leaving the document blind.
        editor.module.slide_info_due = None;
        editor.module.initial_metadata_deadline = Some(Instant::now() + Duration::from_secs(10));
        if target != part {
            editor.edit(Edit::ShowSlide(target));
        }
    }

    fn resized(editor: &mut Editor<Self>) {
        if editor.module.show_after_view.is_some() {
            editor.module.show_view_resized = true;
            editor.continue_show_after_view();
        }
    }

    fn comments_read(editor: &mut Editor<Self>) {
        editor.module.all_comments = editor.review.comments.clone();
        editor.filter_slide_comments();
    }

    fn draw_page_shown(editor: &mut Editor<Self>) {
        if editor.module.show_after_view.is_some() {
            editor.module.show_view_context = true;
            editor.continue_show_after_view();
        }
    }

    fn defer_restart(editor: &mut Editor<Self>) -> bool {
        // ShowView owns decoded textures independently of the engine. Keep
        // them usable and restart only after the audience-facing show ends.
        editor.module.restart_after_show = editor.module.show.is_some();
        editor.module.restart_after_show
    }

    fn command_with(editor: &mut Editor<Self>, name: &str, arguments: String) {
        if name == ".uno:AttributePageSize" {
            editor.fitted = false;
        }
        if name == "libregui:text" {
            if let Ok(values) = serde_json::from_str::<Value>(&arguments)
                && let Some(text) = values["Text"]["value"].as_str()
            {
                editor.edit(Edit::Commit(text.to_owned()));
            }
            return;
        }
        let (name, arguments) = if name == "libregui:link" {
            let values = serde_json::from_str::<Value>(&arguments).unwrap_or(Value::Null);
            let text = values["Text"]["value"].as_str().unwrap_or_default();
            let url = values["URL"]["value"].as_str().unwrap_or_default();
            let arguments = serde_json::json!({
                "Hyperlink.Text": {"type": "string", "value": text},
                "Hyperlink.URL": {"type": "string", "value": url},
                "Hyperlink.Type": {"type": "long", "value": 1},
            })
            .to_string();
            (".uno:SetHyperlink".to_owned(), arguments)
        } else {
            (name.to_owned(), arguments)
        };
        let slide_helper = name.starts_with("libregui:");
        let assign_layout = name == ".uno:AssignLayout";
        let assigned_layout = if assign_layout {
            serde_json::from_str::<Value>(&arguments)
                .ok()
                .and_then(|values| values["WhatLayout"]["value"].as_i64())
                .and_then(|layout| i32::try_from(layout).ok())
        } else {
            None
        };
        let inserted_slide_comment = name == ".uno:InsertAnnotation";
        editor.send_command(name, arguments);
        if let Some(layout) = assigned_layout {
            // Keep Reset correct even when it immediately follows a layout click.
            editor.module.slide_info.layout = layout;
        }
        if inserted_slide_comment {
            // Impress leaves the context at "default" after inserting. A click
            // on the slide edge returns keyboard input to the document.
            for kind in [protocol::MouseKind::Down, protocol::MouseKind::Up] {
                editor.edit(Edit::Mouse {
                    kind,
                    x: 0,
                    y: 0,
                    clicks: 1,
                    modifiers: 0,
                });
            }
        }
        if slide_helper || assign_layout {
            editor.module.slide_info_due = Some(editor.ctx.input(|input| input.time) + 0.2);
            editor.schedule_panes();
        }
    }

    fn before_command(editor: &mut Editor<Self>, command: &'static Command) -> Option<bool> {
        if !command_fits_mode(editor.module.mode, command.id) {
            return None;
        }
        if (command.id == "object-ungroup"
            && (editor.helper_missing
                || !editor.format.object.is_some_and(|object| object.kind == 1)))
            || (command.id == "object-regroup"
                && (editor.helper_missing
                    || !editor.module.regroup_available
                    || editor.view.cursor_active))
        {
            // Do not optimistically dirty the document for a helper no-op.
            return None;
        }
        // UNO commands such as InsertPage, DuplicatePage and MovePageFirst
        // change the current part without an explicit Edit::ShowSlide. Flush
        // first so the draft cannot be applied to the new position.
        editor.flush_notes();
        if matches!(command.id, "delete-rows" | "delete-columns") && !editor.in_table_cell() {
            return None;
        }
        if command.id.starts_with("shape-") {
            editor.drawing.begin(command.id);
            return None;
        }
        // Every other executed command leaves an armed insertion. This central
        // path covers UNO, helper and own GUI commands alike; otherwise a later
        // document click could unexpectedly create another shape or text box.
        if editor.drawing.active() {
            editor.cancel_drawing();
        }
        const NEEDS_TEXT: &[&str] = &[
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
        let select_text = NEEDS_TEXT.contains(&command.id)
            && editor.format.object.is_some()
            && !editor.view.cursor_active;
        if select_text {
            editor.edit(Edit::Key {
                character: 0,
                code: 1280,
            });
            editor.edit(Edit::Command(".uno:SelectAll".into()));
        }
        if matches!(
            command.id,
            "animation-appear"
                | "animation-fade"
                | "animation-wipe"
                | "animation-none"
                | "animation-copy"
                | "animation-paste"
                | "copy-format"
                | "paste-format"
        ) && editor.view.cursor_active
        {
            editor.edit(Edit::Key {
                character: 0,
                code: 1281,
            });
        }
        match command.id {
            "object-ungroup" => editor.module.regroup_available = true,
            "object-regroup" => editor.module.regroup_available = false,
            _ => {}
        }
        Some(select_text)
    }

    fn after_command(editor: &mut Editor<Self>, command: &'static Command) {
        if matches!(command.id, "undo" | "redo") {
            editor.module.slide_info_due = Some(editor.ctx.input(|input| input.time) + 0.2);
        }
    }

    fn gui(editor: &mut Editor<Self>, gui: Gui) -> bool {
        editor.slide_gui(gui)
    }

    fn link(editor: &mut Editor<Self>) {
        editor.dialog = Some(Dialog::new(Kind::Link, &Info::default()));
    }

    fn comment_anchor(editor: &Editor<Self>) -> Option<Area> {
        Some(editor.view.cursor.unwrap_or_else(|| {
            editor.format.object.map_or(
                Area {
                    x: 0,
                    y: 0,
                    width: 1440,
                    height: 1440,
                },
                |object| object.area,
            )
        }))
    }

    fn drawn(editor: &mut Editor<Self>) {
        editor.complete_drawing();
    }

    fn dialogs(editor: &mut Editor<Self>, ctx: &egui::Context) -> bool {
        if let Some(mut dialog) = editor.module.design_dialog.take() {
            match dialog.show(ctx, &editor.texts) {
                None => editor.module.design_dialog = Some(dialog),
                Some(DesignEvent::Close) => {}
                Some(DesignEvent::Open(name)) => editor.request(Action::NewDesign(name)),
            }
        } else if let Some(mut dialog) = editor.module.formula_dialog.take() {
            match dialog.show(ctx, &editor.texts) {
                None => editor.module.formula_dialog = Some(dialog),
                Some(FormulaEvent::Close) => editor.module.formula_query_pending = false,
                Some(FormulaEvent::Submit { id, source }) => {
                    editor.module.formula_dialog = Some(dialog);
                    editor.send(&Request::Formula {
                        doc: editor.doc,
                        id,
                        source,
                    });
                }
            }
        } else {
            return false;
        }
        true
    }

    fn upper_panels(editor: &mut Editor<Self>, ui: &mut egui::Ui) {
        let open = matches!(editor.state, State::Open(_));
        if !open || !editor.module.notes_visible || editor.module.mode != Mode::Normal {
            return;
        }
        let mut events = Vec::new();
        notes::show(ui, &mut editor.module.notes, &editor.texts, |event| {
            events.push(event);
        });
        for event in events {
            match event {
                notes::NotesEvent::TextChanged => editor.mark_changed(),
                notes::NotesEvent::Flush(flush) => editor.send_notes_flush(flush),
            }
        }
    }

    fn right_panels(editor: &mut Editor<Self>, ui: &mut egui::Ui) {
        editor.objects_pane(ui);
    }

    fn left_panels(editor: &mut Editor<Self>, ui: &mut egui::Ui, out: &mut Vec<Cmd>) {
        editor.slide_navigation(ui, out);
    }

    fn center(editor: &mut Editor<Self>, ui: &mut egui::Ui, size: (i32, i32)) -> bool {
        if editor.module.mode != Mode::Sorter {
            return false;
        }
        editor.slide_sorter(ui, size);
        true
    }

    fn viewports(editor: &mut Editor<Self>, ui: &mut egui::Ui) {
        editor.show_viewports(ui);
    }
}

#[cfg(test)]
mod tests {
    use common::keys::key_text_for;
    use common::programs::EngineProgram;
    use editor::module::Profile;
    use eframe::egui::{Key, Modifiers};

    use super::*;

    const IMPRESS: Profile = ImpressModule::PROFILE;

    #[test]
    fn object_snapshots_are_only_used_in_normal_slide_view() {
        for id in [
            "copy-format",
            "paste-format",
            "animation-copy",
            "animation-paste",
        ] {
            assert!(command_fits_mode(Mode::Normal, id), "{id}");
            for mode in [Mode::Sorter, Mode::Notes, Mode::Master] {
                assert!(!command_fits_mode(mode, id), "{id} {mode:?}");
            }
        }
        assert!(command_fits_mode(Mode::Master, "bold"));
    }

    #[test]
    fn modules_have_no_command_twice() {
        commands::check::command_ids_are_unique(ImpressModule::PROFILE);
    }

    fn test_engine() -> EngineProgram {
        EngineProgram {
            path: std::path::PathBuf::new(),
            ignore_display_scaling: false,
        }
    }

    #[test]
    fn missing_helper_blocks_the_show_shortcut() {
        let ctx = egui::Context::default();
        let backups =
            std::env::temp_dir().join(format!("libregui-helper-missing-{}", std::process::id()));
        let mut editor =
            Editor::<ImpressModule>::new(&ctx, test_engine(), crate::texts("en"), backups);
        editor.state = State::Open((19_200, 10_800));
        editor.module.slides.push(Slide {
            name: "Slide 1".into(),
            hash: "one".into(),
            visible: true,
            selected: true,
        });
        editor.helper_missing = true;

        for id in ["show-start", "show-here", "show-presenter"] {
            editor.notice = None;
            editor.run(id);
            assert!(editor.module.show.is_none(), "{id}");
            assert_eq!(
                editor.notice.as_deref(),
                Some("The LibreOffice Python extension is missing. This command is unavailable."),
                "{id}"
            );
        }
    }

    #[test]
    fn every_command_has_a_name_and_readable_keys() {
        commands::check::every_command_has_a_name_and_readable_keys(IMPRESS, crate::texts);
        commands::check::every_command_explains_itself(IMPRESS, crate::texts);
    }

    #[test]
    fn what_is_not_there_is_named_with_an_alternative() {
        commands::check::every_missing_feature_has_an_alternative(IMPRESS, crate::texts);
        let german = crate::texts("de");
        assert_eq!(commands::missing(&german, "Morphen", IMPRESS), ["morph"]);
    }

    #[test]
    fn a_new_presentation_is_found_by_name() {
        let found = commands::search(&crate::texts("en"), "new presentation", IMPRESS);
        assert_eq!(found[0].id, "new-presentation");
    }

    #[test]
    fn slides_show_every_key_combination_without_changing_writer() {
        let german = crate::texts("de");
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
        let formula = commands::shortcuts(&german, IMPRESS)
            .into_iter()
            .find(|shortcut| shortcut.command.id == "formula")
            .expect("formula shortcut");
        assert_eq!(formula.modifiers, Modifiers::ALT);
        assert_eq!(formula.key, Key::Equals);
    }
}
