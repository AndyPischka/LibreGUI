// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The editor: commands, files, backups and the conversation with the engine.

mod animation;
mod backup;
pub mod commands;
mod deck_gallery;
mod deck_masters;
mod deck_navigator;
mod deck_styles;
pub mod decks;
mod designs;
pub mod dialogs;
mod drawing;
pub mod engine;
mod extension_manager;
mod extension_panels;
mod find;
mod formula;
mod glyphs;
pub mod i18n;
pub mod icons;
pub mod input;
mod keytips;
pub mod lock;
mod notes;
mod objects;
mod options;
mod panels;
pub mod programs;
pub mod recent;
mod review;
pub mod ribbon;
mod ruler;
pub mod settings;
mod show;
mod show_view;
pub mod sidebar;
mod slide_commands;
mod slide_panes;
mod sorter;
mod state;
pub mod theme;
mod thumbnails;
mod tiles;
mod view;

use std::path::{Path, PathBuf};
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, Vec2, ViewportCommand};
pub use protocol::DocKind;
use protocol::{Area, Edit, Loss, Object, PaneKind, Reply, Request, Slide};

use backup::{Orphan, Session};
use commands::{Cmd, Command, Gui, Run, Shortcut, consume_exact};
use designs::{DesignDialog, DesignEvent};
use dialogs::{Answer, Dialog, Info, Kind, Shape};
use drawing::Drawing;
use engine::Engine;
use find::{Find, Page, Query};
use formula::{FormulaDialog, FormulaEvent};
pub use i18n::Texts;
use input::Translator;
use keytips::{Act, Level, Tips};
use lock::FileLock;
use panels::{Navigation, Palette};
use programs::{EngineProgram, Launcher, Program, Start};
use recent::Recent;
use review::Review;
use ribbon::Ribbon;
use ruler::Ruler;
use settings::Settings;
pub use show::{Pointer, Screen};
use show_view::ShowView;
pub use slide_panes::{ObjectRow, OutlineRow};
use slide_panes::{PaneEvent, PaneReply, Panes};
use state::{Formatting, SlideInfo};
use thumbnails::Thumbnails;
use view::{Beside, View};

pub use review::Comment;
pub use thumbnails::ThumbnailMetric;

pub use engine_host::ENGINE_FLAG;

/// A second crash within this time is not answered with another restart.
const CRASH_LOOP: f64 = 30.0;
/// LibreOffice handles input after receiving it. A backup sooner than this may
/// lack the latest keys.
const INPUT_PENDING: f64 = 0.5;
/// The cursor must rest this long before the ruler follows.
const RULER_DELAY: f64 = 0.25;
const TEXT_EXTENSIONS: &[&str] = &["odt", "docx", "doc", "rtf", "txt"];
const SLIDE_EXTENSIONS: &[&str] = &["odp", "pptx", "ppt"];

/// The formats a document can be saved in, the usual one first.
fn extensions(kind: DocKind) -> &'static [&'static str] {
    match kind {
        DocKind::Text => TEXT_EXTENSIONS,
        DocKind::Slides => SLIDE_EXTENSIONS,
    }
}

const IMAGE_EXTENSIONS: [&str; 8] = ["png", "jpg", "jpeg", "gif", "svg", "bmp", "tif", "webp"];

/// Where the program keeps backups.
pub fn backup_dir() -> PathBuf {
    engine_host::app_dir().join("backup")
}

enum State {
    Empty,
    Loading,
    /// Document size in twips.
    Open((i32, i32)),
    Failed(String),
}

/// The way a presentation is edited.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Normal,
    Sorter,
    Notes,
    Master,
}

/// Object format and animation snapshots belong to the normal slide view.
fn command_fits_mode(kind: DocKind, mode: Mode, id: &str) -> bool {
    kind != DocKind::Slides
        || mode == Mode::Normal
        || !matches!(
            id,
            "copy-format" | "paste-format" | "animation-copy" | "animation-paste"
        )
}

fn is_copy(edit: &Edit) -> bool {
    matches!(edit, Edit::Copy | Edit::Duplicate(_))
        || matches!(edit, Edit::Command(name) if name == ".uno:Copy")
}

fn translate_clipboard_event(
    translator: &mut Translator,
    event: &egui::Event,
    native_ready: &mut bool,
) -> Option<Edit> {
    let translated = if *native_ready {
        translator.translate(event)
    } else {
        translator.translate_with_native_paste(event, false)
    };
    if translated.as_ref().is_some_and(is_copy) {
        // edit() runs only after the event batch. A following Paste must not
        // use the readiness from before this Copy.
        *native_ready = false;
    }
    translated
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FocusPane {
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

/// What waits until unsaved changes have been dealt with.
#[derive(Debug, Clone)]
enum Action {
    New(DocKind),
    NewDesign(String),
    Open(PathBuf),
    ChooseFile,
    CloseDocument,
    CloseWindow,
}

/// Where the engine gets the document from.
#[derive(Clone)]
enum Source {
    Empty(DocKind),
    Design(String),
    File(PathBuf),
}

/// What we may do with the file the document came from.
#[derive(Default)]
enum Access {
    /// Nothing is held: no file yet, or being saved.
    #[default]
    Free,
    Locked(FileLock),
    /// Another program has it: saving needs another name.
    ReadOnly,
}

/// Tells whether a file has been written since we last saw it.
type Stamp = (SystemTime, u64);

fn stamp(path: &Path) -> Option<Stamp> {
    let metadata = std::fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

#[derive(Default)]
struct Document {
    /// Where it is saved; `None` until it has been saved once.
    path: Option<PathBuf>,
    /// LibreOffice reports unsaved changes.
    modified: bool,
    /// Unsaved although LibreOffice does not know: recovered or save failed.
    unsaved: bool,
    /// Counts edits, to tell when a new backup is due.
    changes: u64,
    /// The changes the latest backup was asked for, and confirmed to hold.
    requested: u64,
    backed_up: u64,
    /// Generation confirmed in the backup file and in document.path separately.
    backup_generation: u64,
    saved_generation: u64,
    /// Time of the first change without a backup and of the latest change.
    first_change: Option<f64>,
    last_change: f64,
}

#[derive(Clone, Copy)]
struct CopyGuard {
    doc: u32,
    serial: u64,
    changes: u64,
    saw_noncopy_modified: bool,
    duplicate: bool,
}

#[derive(Clone, Copy)]
struct SaveInterruption {
    /// Whether recovery can reopen something older than the latest edits.
    recovery_lost: bool,
    /// Whether the selected recovery source is a backup, including on retry.
    restored: bool,
}

fn save_interruption_notice(restored: bool, recovery_lost: bool) -> &'static str {
    match (restored, recovery_lost) {
        (true, false) => "save-interrupted-restored",
        (true, true) => "save-interrupted-partly",
        (false, true) => "save-interrupted-lost",
        (false, false) => "save-interrupted",
    }
}

pub struct Editor {
    ctx: egui::Context,
    texts: Texts,
    /// The system's, for the units and for new documents.
    locale: String,
    document_language: String,
    engine_program: EngineProgram,
    engine: Option<Engine>,
    state: State,
    /// Number of the current document in the protocol.
    doc: u32,
    kind: DocKind,
    /// Of a presentation, with a small picture of each.
    slides: Vec<Slide>,
    thumbnails: Thumbnails,
    sorter: sorter::Sorter,
    document: Document,
    /// Presentation Copy transactions, in engine reply order.
    copy_guards: Vec<CopyGuard>,
    /// Latest Copy started and latest dispatched error not superseded by success.
    copy_serial: u64,
    copy_error_serial: Option<u64>,
    view: View,
    drawing: Drawing,
    /// Whether a presentation has already been fitted to its first image.
    fitted: bool,
    /// Kept apart from `document`, which an engine restart replaces.
    access: Access,
    /// The document's file as we loaded or wrote it, also kept across restarts.
    seen: Option<Stamp>,
    /// Someone else wrote the file; whether to overwrite it is being asked.
    overwrite: Option<PathBuf>,
    translator: Translator,
    /// Unsaved changes are being asked about.
    confirm: Option<Action>,
    after_save: Option<Action>,
    saving: bool,
    /// Change generation captured for the in-flight Save.
    save_generation: Option<u64>,
    /// An interrupted save and its recovery state, until recovery opens.
    interrupted_save: Option<SaveInterruption>,
    session: Option<Session>,
    /// Backups an earlier run left behind.
    orphans: Vec<Orphan>,
    /// The orphan now open, kept until the document is saved or dropped.
    recovered: Option<Orphan>,
    /// Starts new windows and other programs. Without it a new document
    /// replaces this one.
    launcher: Option<Launcher>,
    /// A recovered backup that a newer save has overtaken, kept until that file
    /// has opened.
    superseded: Option<Orphan>,
    /// Back up after this long without input, or after this long at all.
    backup_delay: (f64, f64),
    notice: Option<String>,
    crashed_at: f64,
    /// What is being loaded, to try once more if LibreOffice dies over it.
    source: Source,
    retried: bool,
    closing: bool,
    title: String,
    format: Formatting,
    /// Properties of the current slide, asked for after it settles.
    slide_info: SlideInfo,
    slide_info_pending: bool,
    slide_info_due: Option<f64>,
    /// Wall-clock fallback for the first slide metadata; kittest's UI clock
    /// advances much faster than real time and must not trigger this early.
    initial_metadata_deadline: Option<Instant>,
    show_info: Vec<SlideInfo>,
    show_info_pending: bool,
    masters: Vec<String>,
    current_master: String,
    helper_missing: bool,
    mode: Mode,
    notes_visible: bool,
    notes: notes::Notes,
    animation_selected: usize,
    shared_decks: decks::Decks,
    masters_deck: deck_masters::MastersDeck,
    animation_focus_id: Option<egui::Id>,
    panes: Panes,
    panes_due: Option<f64>,
    master_focus_id: Option<egui::Id>,
    /// The active slide show, if any.
    show: Option<ShowView>,
    /// Show requested while a special view still has to return to Normal.
    show_after_view: Option<(bool, bool)>,
    show_view_resized: bool,
    show_view_context: bool,
    /// Defer an engine restart until cached show images are no longer needed.
    restart_after_show: bool,
    /// Slide to select once a deferred restart has opened the document.
    resume_part: Option<u32>,
    ribbon: Ribbon,
    palette: Palette,
    /// The navigation pane, while shown.
    navigation: Option<Navigation>,
    dialog: Option<Dialog>,
    design_dialog: Option<DesignDialog>,
    formula_dialog: Option<FormulaDialog>,
    formula_query_pending: bool,
    /// The app-owned, localized help window.
    help_visible: bool,
    /// Word's window "Find and Replace".
    find: Option<Find>,
    /// What was searched for last.
    searched: String,
    /// The complete last find command, including direction and every option.
    last_search: Option<Cmd>,
    /// The question on screen, to tell its first frame.
    question: Option<&'static str>,
    /// The dialog to open when the formatting at the cursor arrives.
    wanted: Option<Kind>,
    clipboard_query_pending: bool,
    paste_contents_pending: bool,
    shortcuts: Vec<Shortcut>,
    /// The document had the keyboard in the last frame.
    view_focused: bool,
    /// A paste was asked for; `true` for text only.
    pasting: Option<bool>,
    /// System text when an object was copied, to recognise our own paste.
    object_clipboard: Option<String>,
    object_copied: bool,
    /// Whether the slide helper holds a verified ungrouped member snapshot.
    regroup_available: bool,
    /// The PDF to open for printing once it is written.
    printing: Option<PathBuf>,
    recent: Recent,
    review: Review,
    /// All slide comments; `review.comments` holds only the current slide.
    all_comments: Vec<Comment>,
    /// LibreOffice's suggestions for the last right click.
    spelling: Vec<(String, Cmd)>,
    settings: Settings,
    tips: Tips,
    ruler: Ruler,
    /// When to read the formatting for the ruler again.
    ruler_due: Option<f64>,
}

impl Editor {
    /// `kind` is the document kind of this window, `engine` the process to
    /// start as the engine, `backups` the directory for backups.
    pub fn new(
        ctx: &egui::Context,
        kind: DocKind,
        engine: EngineProgram,
        texts: Texts,
        backups: PathBuf,
    ) -> Self {
        // Ctrl +/- zoom the document, not the whole user interface.
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        let settings = Settings::load(backups.with_file_name("settings.json"));
        theme::apply(ctx, settings.dark);
        icons::install(ctx);
        let locale = texts.locale().to_owned();
        let document_language = texts.get("document-language");
        let texts = match settings.language.is_empty() {
            true => texts,
            false => Texts::in_language(&settings.language, &locale),
        };
        let notes_visible = settings.notes;
        let session = Session::start(&backups);
        if let Err(error) = &session {
            eprintln!("no backups: {error}");
        }
        Self {
            ctx: ctx.clone(),
            shortcuts: commands::shortcuts(&texts, kind),
            format: Formatting {
                dark: settings.dark,
                ruler: settings.ruler,
                comments: true,
                ..Formatting::default()
            },
            ribbon: Ribbon::default(),
            palette: Palette::default(),
            navigation: None,
            dialog: None,
            design_dialog: None,
            formula_dialog: None,
            formula_query_pending: false,
            help_visible: false,
            find: None,
            searched: String::new(),
            last_search: None,
            question: None,
            wanted: None,
            clipboard_query_pending: false,
            paste_contents_pending: false,
            view_focused: false,
            pasting: None,
            object_clipboard: None,
            object_copied: false,
            regroup_available: false,
            printing: None,
            // Next to the directory of the backups.
            recent: Recent::load(backups.with_file_name("recent.txt")),
            review: Review::default(),
            all_comments: Vec::new(),
            spelling: Vec::new(),
            settings,
            tips: Tips::default(),
            ruler: Ruler::default(),
            ruler_due: None,
            texts,
            locale,
            document_language,
            engine_program: engine,
            engine: None,
            state: State::Empty,
            doc: 0,
            kind,
            slides: Vec::new(),
            thumbnails: Thumbnails::default(),
            sorter: sorter::Sorter::default(),
            document: Document::default(),
            copy_guards: Vec::new(),
            copy_serial: 0,
            copy_error_serial: None,
            view: View::default(),
            drawing: Drawing::default(),
            fitted: false,
            access: Access::Free,
            seen: None,
            overwrite: None,
            translator: Translator::default(),
            confirm: None,
            after_save: None,
            saving: false,
            save_generation: None,
            interrupted_save: None,
            orphans: backup::orphans(&backups),
            session: session.ok(),
            recovered: None,
            launcher: None,
            superseded: None,
            backup_delay: (2.0, 30.0),
            notice: None,
            crashed_at: f64::NEG_INFINITY,
            source: Source::Empty(kind),
            retried: false,
            closing: false,
            title: String::new(),
            slide_info: SlideInfo::default(),
            slide_info_pending: false,
            slide_info_due: None,
            initial_metadata_deadline: None,
            show_info: Vec::new(),
            show_info_pending: false,
            masters: Vec::new(),
            current_master: String::new(),
            helper_missing: false,
            mode: Mode::Normal,
            notes_visible,
            notes: notes::Notes::default(),
            animation_selected: 0,
            shared_decks: Default::default(),
            masters_deck: Default::default(),
            animation_focus_id: None,
            panes: Panes::default(),
            panes_due: None,
            master_focus_id: None,
            show: None,
            show_after_view: None,
            show_view_resized: false,
            show_view_context: false,
            restart_after_show: false,
            resume_part: None,
        }
    }

    /// Starts an empty document, asking about unsaved changes first.
    pub fn new_document(&mut self) {
        self.request(Action::New(DocKind::Text));
    }

    /// Starts an empty presentation, likewise.
    pub fn new_presentation(&mut self) {
        self.request(Action::New(DocKind::Slides));
    }

    /// Starts an untitled presentation from an exact installed design name.
    pub fn new_presentation_from_design(&mut self, name: &str) {
        self.request(Action::NewDesign(name.to_owned()));
    }

    pub fn slides(&self) -> &[Slide] {
        &self.slides
    }

    pub fn outline_rows(&self) -> &[OutlineRow] {
        &self.panes.outline
    }

    pub fn object_rows(&self) -> &[ObjectRow] {
        &self.panes.objects
    }

    pub fn outline_pane_open(&self) -> bool {
        self.panes.outline_open
    }

    pub fn selection_pane_open(&self) -> bool {
        self.panes.objects_open
    }

    /// The slide being edited, counted from 0.
    pub fn current_slide(&self) -> u32 {
        self.thumbnails.current
    }

    /// How new windows and other programs are started. Without a launcher a
    /// new document replaces this one.
    pub fn open_programs_with(&mut self, launcher: Launcher) {
        self.launcher = Some(launcher);
    }

    pub fn open(&mut self, path: PathBuf) {
        self.request(Action::Open(path));
    }

    /// `true` once a document is shown and nothing visible is missing.
    pub fn is_complete(&self) -> bool {
        // The slide sorter does not paint the page, so it never completes it.
        let painted = self.view.complete || self.mode == Mode::Sorter;
        matches!(self.state, State::Open(_)) && painted && !self.saving
    }

    pub fn error(&self) -> Option<&str> {
        match &self.state {
            State::Failed(message) => Some(message),
            _ => None,
        }
    }

    /// The message below the toolbar, such as a failed save.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn is_modified(&self) -> bool {
        self.document.modified
            || self.document.unsaved
            || self.copy_guards.iter().any(|guard| guard.duplicate)
    }

    pub fn path(&self) -> Option<&Path> {
        self.document.path.as_deref()
    }

    pub fn zoom(&self) -> f32 {
        self.view.zoom
    }

    /// Whether the initial whole-slide fit has been issued.
    pub fn is_fitted(&self) -> bool {
        self.fitted
    }

    pub fn scroll_offset(&self) -> Vec2 {
        self.view.offset
    }

    /// How many tiles the engine has delivered for this document.
    pub fn tiles_received(&self) -> u64 {
        self.view.tiles_received
    }

    pub fn cached_tiles(&self) -> usize {
        self.view.cached_tiles()
    }

    /// Real thumbnail request/reply counters for performance measurements.
    pub fn thumbnail_metric(&self, part: u32) -> ThumbnailMetric {
        self.thumbnails.metric(part)
    }

    pub fn reset_thumbnail_metrics(&mut self) {
        self.thumbnails.reset_metrics();
    }

    /// The text cursor in twips.
    pub fn cursor(&self) -> Option<Area> {
        self.view.cursor
    }

    pub fn selection(&self) -> &[Area] {
        &self.view.selection
    }

    /// Whether the current changes are in a backup.
    pub fn is_backed_up(&self) -> bool {
        self.document.changes == self.document.backed_up
            && !self.copy_guards.iter().any(|guard| guard.duplicate)
    }

    /// Whether the document was opened while another program had it.
    pub fn is_read_only(&self) -> bool {
        matches!(self.access, Access::ReadOnly)
    }

    /// Seconds without input, and at most, until changes are backed up.
    pub fn set_backup_delay(&mut self, idle: f64, at_most: f64) {
        self.backup_delay = (idle, at_most);
    }

    /// Runs a command of the ribbon by its id, such as "bold".
    pub fn run(&mut self, id: &str) {
        self.run_command(commands::command(id));
    }

    /// What LibreOffice reports for a command such as "Bold" or "StyleApply".
    pub fn command_state(&self, name: &str) -> &str {
        self.format.value(name)
    }

    /// Where the cursor is: "Text", "Table", "Graphic" and so on.
    pub fn context(&self) -> &str {
        &self.format.context
    }

    /// Whether a slide table currently has an active cell cursor. LibreOffice
    /// can report its visibility without sending a new cursor rectangle.
    pub fn in_table_cell(&self) -> bool {
        self.kind == DocKind::Slides && self.format.context == "Table" && self.view.cursor_active
    }

    /// The frame of the selected image in twips.
    pub fn graphic(&self) -> Option<Area> {
        self.format.graphic
    }

    /// The selected slide object, including its angle and LibreOffice kind.
    pub fn object(&self) -> Option<Object> {
        self.format.object
    }

    pub fn slide_info(&self) -> &SlideInfo {
        &self.slide_info
    }

    pub fn show_info(&self) -> &[SlideInfo] {
        &self.show_info
    }

    pub fn showing(&self) -> bool {
        self.show.is_some()
    }

    /// The logical Impress pane that currently owns the keyboard.
    pub fn focused_pane(&self) -> Option<&'static str> {
        if self.kind != DocKind::Slides {
            return None;
        }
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

    pub fn show_end(&self) -> bool {
        self.show.as_ref().is_some_and(ShowView::is_end)
    }

    pub fn show_position(&self) -> Option<usize> {
        self.show.as_ref().map(ShowView::position)
    }

    pub fn show_screen(&self) -> Option<Screen> {
        self.show.as_ref().map(ShowView::screen)
    }

    pub fn show_pointer(&self) -> Option<Pointer> {
        self.show.as_ref().map(ShowView::pointer)
    }

    pub fn show_picture_arrived_at(&self, part: u32) -> Option<Instant> {
        self.show.as_ref()?.picture_arrived_at(part)
    }

    pub fn show_picture_painted_at(&self, part: u32) -> Option<Instant> {
        self.show.as_ref()?.picture_painted_at(part)
    }

    pub fn page_count(&self) -> usize {
        self.view.pages.len()
    }

    /// Size of the whole document in twips.
    pub fn document_size(&self) -> Option<(i32, i32)> {
        match self.state {
            State::Open(size) => Some(size),
            _ => None,
        }
    }

    /// Whether one of the formatting dialogs is open.
    pub fn has_dialog(&self) -> bool {
        self.dialog.is_some()
            || self.design_dialog.is_some()
            || self.formula_dialog.is_some()
            || self.formula_query_pending
    }

    pub fn formula_source(&self) -> Option<&str> {
        self.formula_dialog
            .as_ref()
            .map(|dialog| dialog.source.as_str())
    }

    fn deck_is(&self, id: &str) -> bool {
        self.settings.sidebar.as_deref() == Some(id)
    }

    /// The pictures the Gallery deck shows.
    pub fn gallery_titles(&self) -> Vec<String> {
        self.shared_decks.gallery_titles()
    }

    /// Opens a deck of the sidebar by its id, or closes the sidebar.
    pub fn open_deck(&mut self, id: Option<&str>) {
        self.settings
            .change(|settings| settings.sidebar = id.map(str::to_owned));
    }

    /// The decks of the sidebar that fit the document and the view.
    fn decks(&self) -> Vec<sidebar::Deck> {
        let deck = |id: &str, icon, key| sidebar::Deck {
            id: id.to_owned(),
            icon,
            name: self.texts.get(key),
            picture: None,
        };
        let mut decks = vec![deck("properties", "options", "sidebar-properties")];
        decks.extend(self.shared_decks.list(&self.texts));
        if self.kind == DocKind::Slides && self.mode == Mode::Normal {
            decks.push(deck("masters", "view-master", "masters-title"));
            decks.push(deck("transitions", "transition", "sidebar-transitions"));
            decks.push(deck("animation", "animation-pane", "sidebar-animation"));
        }
        decks
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, out: &mut Vec<Cmd>) {
        let mut requests = Vec::new();
        if !self.helper_missing {
            let open = self.settings.sidebar.as_deref();
            requests.extend(self.shared_decks.refresh(&self.ctx, open));
            if open == Some("masters") {
                requests.extend(self.masters_deck.refresh(&self.ctx));
            }
        }
        let decks = self.decks();
        let mut deck = self.settings.sidebar.clone();
        let close = sidebar::show(ui, &self.texts, &decks, &mut deck, |ui, id| match id {
            "properties" => self.ribbon.properties(
                ui,
                &self.texts,
                &self.format,
                self.kind,
                &self.slide_info,
                self.helper_missing,
                &mut self.tips,
                out,
            ),
            "transitions" => self.ribbon.transitions(
                ui,
                &self.texts,
                &self.format,
                self.kind,
                &self.slide_info,
                self.helper_missing,
                &mut self.tips,
                out,
            ),
            "animation" => animation::contents(
                ui,
                &self.texts,
                &self.slide_info.effects,
                &mut self.animation_selected,
                out,
            ),
            "masters" => {
                let slides: Vec<u32> = (0..)
                    .zip(&self.slides)
                    .filter(|(_, slide)| slide.selected)
                    .map(|(part, _)| part)
                    .collect();
                requests.extend(self.masters_deck.show(ui, &self.texts, &slides));
            }
            _ => requests.extend(self.shared_decks.show(ui, &self.texts, id)),
        });
        let doc = self.doc;
        for action in requests {
            self.send(&Request::Sidebar { doc, action });
        }
        // Where F6 puts the keyboard.
        self.animation_focus_id = close.filter(|_| deck.as_deref() == Some("animation"));
        if deck != self.settings.sidebar {
            self.open_deck(deck.as_deref());
        }
    }

    /// The Extension Manager.
    fn show_sidebar_windows(&mut self) {
        let windows = self.shared_decks.windows(&self.ctx, &self.texts);
        let doc = self.doc;
        for action in windows.requests {
            self.send(&Request::Sidebar { doc, action });
        }
        if windows.restart {
            self.restart_engine();
        }
    }

    /// Ends LibreOffice and opens the document again, so that it loads the
    /// extensions as they are now. Only a saved document is safe to reopen.
    fn restart_engine(&mut self) {
        if self.is_modified() {
            self.notice = Some(self.texts.get("extensions-save-first"));
            return;
        }
        let source = match &self.document.path {
            Some(path) => Source::File(path.clone()),
            None => Source::Empty(self.kind),
        };
        let path = self.document.path.clone();
        self.engine = None;
        self.doc += 1;
        self.load(source, path);
    }

    /// The search text that was not found.
    pub fn not_found(&self) -> Option<&str> {
        let in_window = self
            .find
            .as_ref()
            .and_then(|find| find.not_found.as_deref());
        in_window.or_else(|| self.navigation.as_ref()?.not_found.as_deref())
    }

    /// Identifies the current document generation for restart handling.
    pub fn document_generation(&self) -> u32 {
        self.doc
    }

    /// For tests: ends the engine process the hard way.
    pub fn kill_engine(&mut self) {
        if let Some(engine) = &mut self.engine {
            engine.kill();
        }
    }

    fn request(&mut self, action: Action) {
        self.flush_notes();
        if self.route_to_program(&action) {
            return;
        }
        if self.open_in_window(&action) {
            return;
        }
        // Recovery is already marked unsaved while Loading or Failed. Never
        // let a new action delete its only backup without an explicit answer.
        if self.is_modified() {
            self.confirm = Some(action);
        } else {
            self.perform(action);
        }
    }

    /// The program this window belongs to.
    fn program(&self) -> Program {
        Program::for_kind(self.kind)
    }

    /// What belongs to another program is handed over, before any question
    /// about unsaved changes: this window keeps its document. `false` when
    /// this window shows it itself, or no launcher is installed.
    fn route_to_program(&mut self, action: &Action) -> bool {
        let (program, start) = match action {
            Action::Open(path) => match Program::for_file(path) {
                Some(program) if program != self.program() => (program, Start::File(path.clone())),
                _ => return false,
            },
            Action::New(kind) if *kind != self.kind => (Program::for_kind(*kind), Start::New),
            Action::NewDesign(name) if self.kind != DocKind::Slides => {
                (Program::Impress, Start::Design(name.clone()))
            }
            _ => return false,
        };
        let Some(launch) = self.launcher.as_mut() else {
            return false;
        };
        if let Err(error) = launch(program, &start) {
            let detail = error.to_string();
            let name = self.texts.get(program.text_key());
            self.notice = Some(self.texts.with_all(
                "program-missing",
                &[("program", &name), ("detail", &detail)],
            ));
        }
        true
    }

    /// A new document leaves the one shown alone and gets a window of its own,
    /// as in Word. `false` if this window is the one to show it.
    fn open_in_window(&mut self, action: &Action) -> bool {
        let start = match action {
            Action::New(_) => Start::New,
            Action::NewDesign(name) => Start::Design(name.clone()),
            _ => return false,
        };
        let vacant = matches!(self.state, State::Empty | State::Failed(_)) && !self.is_modified();
        let program = self.program();
        let Some(launch) = self.launcher.as_mut().filter(|_| !vacant) else {
            return false;
        };
        if let Err(error) = launch(program, &start) {
            let error = error.to_string();
            self.notice = Some(self.texts.with("new-window-failed", "detail", &error));
        }
        true
    }

    fn perform(&mut self, action: Action) {
        self.flush_notes();
        // The file dialog and a deferred action reach here directly.
        if self.route_to_program(&action) {
            return;
        }
        match action {
            Action::New(kind) => self.load(Source::Empty(kind), None),
            Action::NewDesign(name) => self.load(Source::Design(name), None),
            Action::Open(path) => {
                let path = std::path::absolute(&path).unwrap_or(path);
                self.load(Source::File(path.clone()), Some(path));
            }
            Action::ChooseFile => self.choose_file(),
            Action::CloseDocument => {
                self.forget_backups();
                self.doc += 1;
                self.document = Document::default();
                self.reset_copy_state();
                self.view.reset();
                self.access = Access::Free;
                self.state = State::Empty;
                self.engine = None;
                self.saving = false;
                self.save_generation = None;
                self.after_save = None;
                self.interrupted_save = None;
            }
            Action::CloseWindow => {
                self.forget_backups();
                self.access = Access::Free;
                self.closing = true;
                self.ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    /// The current document is saved or given up.
    fn forget_backups(&mut self) {
        if let Some(session) = &self.session {
            session.remove(self.doc, self.kind);
        }
        if let Some(orphan) = self.recovered.take() {
            orphan.remove();
        }
    }

    fn load(&mut self, source: Source, path: Option<PathBuf>) {
        self.forget_backups();
        self.notice = None;
        // Release first, so that the same file can be opened again.
        self.access = Access::Free;
        self.seen = path.as_deref().and_then(stamp);
        self.overwrite = None;
        self.retried = false;
        self.interrupted_save = None;
        self.superseded = None;
        self.start(source, path.clone());
        if let Some(path) = path {
            self.lock(&path);
        }
    }

    /// Holds the document's file, or notes that someone else does.
    fn lock(&mut self, path: &Path) {
        self.access = match FileLock::acquire(path) {
            Ok(lock) => Access::Locked(lock),
            // A missing file is reported when loading it.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Access::Free,
            Err(e) => {
                eprintln!("{}: {e}", path.display());
                let name = self.name();
                self.notice = Some(self.texts.with("opened-read-only", "name", &name));
                Access::ReadOnly
            }
        };
    }

    fn start(&mut self, source: Source, path: Option<PathBuf>) {
        self.flush_notes();
        self.doc += 1;
        self.document = Document {
            path,
            ..Document::default()
        };
        self.reset_copy_state();
        self.view.reset();
        self.drawing = Drawing::default();
        self.regroup_available = false;
        self.fitted = false;
        self.saving = false;
        self.save_generation = None;
        self.after_save = None;
        self.source = source.clone();
        self.format = Formatting {
            dark: self.settings.dark,
            ruler: self.settings.ruler,
            comments: self.format.comments,
            ..Formatting::default()
        };
        self.dialog = None;
        self.design_dialog = None;
        self.formula_dialog = None;
        self.formula_query_pending = false;
        self.find = None;
        self.wanted = None;
        self.clipboard_query_pending = false;
        self.paste_contents_pending = false;
        self.slide_info = SlideInfo::default();
        self.slide_info_pending = false;
        self.slide_info_due = None;
        self.initial_metadata_deadline = None;
        self.show_info.clear();
        self.show_info_pending = false;
        self.masters.clear();
        self.current_master.clear();
        self.mode = Mode::Normal;
        self.notes = notes::Notes::default();
        self.animation_selected = 0;
        self.shared_decks = Default::default();
        self.masters_deck = Default::default();
        self.panes = Panes::default();
        self.panes_due = None;
        self.show = None;
        self.show_after_view = None;
        self.show_view_resized = false;
        self.show_view_context = false;
        self.restart_after_show = false;
        self.resume_part = None;
        self.printing = None;
        // Until LibreOffice has opened a file, its extension tells the kind.
        // With a launcher, files of another program never reach this window.
        self.kind = match &source {
            Source::Empty(kind) => *kind,
            Source::Design(_) => DocKind::Slides,
            Source::File(file) => Program::for_file(file)
                .and_then(Program::kind)
                .unwrap_or(self.kind),
        };
        self.shortcuts = commands::shortcuts(&self.texts, self.kind);
        self.slides.clear();
        self.thumbnails = Thumbnails::default();
        self.sorter = sorter::Sorter::default();
        self.review = Review::default();
        self.all_comments.clear();
        self.spelling.clear();
        self.ruler.forget();

        if self.engine.is_none() {
            match Engine::start(&self.engine_program, self.ctx.clone()) {
                Ok(engine) => self.engine = Some(engine),
                Err(e) => {
                    let detail = e.to_string();
                    let message = self.texts.with("error-engine-start", "detail", &detail);
                    self.state = State::Failed(message);
                    return;
                }
            }
            let name = self.settings.author.clone();
            self.send(&Request::Author { name });
        }
        let doc = self.doc;
        let request = match source {
            Source::File(path) => Request::Open { doc, path },
            Source::Design(design) => {
                let language = self.document_language.clone();
                Request::New {
                    doc,
                    kind: DocKind::Slides,
                    language,
                    design: Some(design),
                }
            }
            Source::Empty(kind) => {
                let language = self.document_language.clone();
                Request::New {
                    doc,
                    kind,
                    language,
                    design: None,
                }
            }
        };
        self.send(&request);
        self.state = State::Loading;
    }

    fn send(&mut self, request: &Request) {
        if let Some(engine) = &mut self.engine {
            engine.send(request);
        }
    }

    fn ask_slide_info(&mut self) {
        if self.kind != DocKind::Slides
            || self.mode != Mode::Normal
            || self.slide_info_pending
            || self.helper_missing
            || !matches!(self.state, State::Open(_))
        {
            return;
        }
        self.slide_info_pending = true;
        let doc = self.doc;
        self.send(&Request::SlideInfo { doc });
    }

    /// Requests transition, timing and notes for every slide.
    pub fn refresh_show_info(&mut self) {
        self.ask_show_info();
    }

    fn ask_show_info(&mut self) {
        if self.kind != DocKind::Slides
            || self.show_info_pending
            || self.helper_missing
            || !matches!(self.state, State::Open(_))
        {
            return;
        }
        self.show_info_pending = true;
        let doc = self.doc;
        self.send(&Request::ShowInfo { doc });
    }

    fn ask_formula(&mut self) {
        if self.kind != DocKind::Slides
            || self.mode != Mode::Normal
            || self.helper_missing
            || self.formula_query_pending
            || self.formula_dialog.is_some()
            || !matches!(self.state, State::Open(_))
        {
            return;
        }
        self.formula_query_pending = true;
        let doc = self.doc;
        self.send(&Request::FormulaSource { doc });
    }

    fn formula_source_arrived(&mut self, json: &str, error: Option<String>) {
        self.formula_query_pending = false;
        if let Some(error) = error {
            self.notice = Some(self.texts.with("formula-error", "detail", &error));
            return;
        }
        let Ok(data) = serde_json::from_str::<formula::SourceData>(json) else {
            self.notice = Some(self.texts.get("formula-readback"));
            return;
        };
        self.formula_dialog = Some(if data.found && !data.id.is_empty() {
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
            .formula_dialog
            .as_ref()
            .is_some_and(|dialog| dialog.pending)
        {
            return;
        }
        if let Some(error) = error {
            if let Some(dialog) = &mut self.formula_dialog {
                dialog.pending = false;
                dialog.error = Some(self.texts.with("formula-error", "detail", &error));
            }
            return;
        }
        let expected = self
            .formula_dialog
            .as_ref()
            .map(|dialog| dialog.source.clone());
        let data = serde_json::from_str::<formula::ResultData>(json);
        if let (Some(expected), Ok(data)) = (expected, data)
            && !data.id.is_empty()
            && data.formula == expected
        {
            self.formula_dialog = None;
            self.mark_changed();
            let part = self.thumbnails.current;
            self.view.invalidate(Some(part), None);
            self.thumbnails.invalidate(Some(part));
            self.slide_info_due = Some(self.ctx.input(|input| input.time) + 0.2);
            self.schedule_panes();
            return;
        }
        // A mismatch is not proof of a clean no-op; the native model may have
        // accepted only part of the requested formula.
        self.mark_changed();
        if let Some(dialog) = &mut self.formula_dialog {
            dialog.pending = false;
            dialog.error = Some(self.texts.get("formula-readback"));
        }
    }

    fn ask_pane(&mut self, pane: PaneKind, restart: bool) {
        let open = match pane {
            PaneKind::Outline => self.panes.outline_open,
            PaneKind::Objects => self.panes.objects_open,
        };
        if self.kind != DocKind::Slides
            || self.mode != Mode::Normal
            || self.helper_missing
            || !open
            || !matches!(self.state, State::Open(_))
        {
            return;
        }
        let part = self.thumbnails.current;
        let doc = self.doc;
        if let Some(request) = self.panes.request(pane, doc, part, restart) {
            self.send(&request);
        }
    }

    fn schedule_panes(&mut self) {
        if self.kind == DocKind::Slides
            && self.mode == Mode::Normal
            && (self.panes.outline_open || self.panes.objects_open)
        {
            self.panes_due = Some(self.ctx.input(|input| input.time) + 0.2);
        }
    }

    fn poll_panes(&mut self) {
        let time = self.ctx.input(|input| input.time);
        if self.panes_due.is_some_and(|due| due <= time) {
            self.panes_due = None;
            self.ask_pane(PaneKind::Outline, false);
            self.ask_pane(PaneKind::Objects, false);
        }
        if let Some(due) = self.panes_due {
            self.ctx
                .request_repaint_after(Duration::from_secs_f64((due - time).max(0.0)));
        }
    }

    fn poll_slide_info(&mut self) {
        let time = self.ctx.input(|input| input.time);
        if self.kind == DocKind::Slides && self.slides.is_empty() {
            if self.view.tiles_received > 0 && self.view.complete {
                // The first visible slide is ready; now collect fonts and metadata.
                self.slide_info_due = Some(time);
            } else if self
                .initial_metadata_deadline
                .is_some_and(|deadline| Instant::now() >= deadline)
            {
                self.slide_info_due = Some(time);
            }
        }
        if self.slide_info_due.is_some_and(|due| due <= time) {
            self.slide_info_due = None;
            self.ask_slide_info();
        }
        if let Some(due) = self.slide_info_due {
            self.ctx
                .request_repaint_after(Duration::from_secs_f64((due - time).max(0.0)));
        }
        if let Some(deadline) = self.initial_metadata_deadline {
            self.ctx
                .request_repaint_after(deadline.saturating_duration_since(Instant::now()));
        }
    }

    fn edit(&mut self, edit: Edit) {
        if !matches!(self.state, State::Open(_)) {
            return;
        }
        // Python helper actions have no native view-shell ID. Impress otherwise
        // rejects their undo under LibreOfficeKit. Repair keeps the normal
        // dispatch and slide-sorter synchronization while allowing that action.
        let edit = match edit {
            Edit::Command(name)
                if self.kind == DocKind::Slides && name == ".uno:Undo" =>
            {
                Edit::CommandWith {
                    name,
                    arguments: r#"{"Undo":{"type":"unsigned short","value":1},"Repair":{"type":"boolean","value":true}}"#.into(),
                }
            }
            Edit::Command(name)
                if self.kind == DocKind::Slides && name == ".uno:Redo" =>
            {
                Edit::CommandWith {
                    name,
                    arguments: r#"{"Redo":{"type":"unsigned short","value":1},"Repair":{"type":"boolean","value":true}}"#.into(),
                }
            }
            other => other,
        };
        if self.kind == DocKind::Slides && matches!(&edit, Edit::ShowSlide(_) | Edit::MoveSlides(_))
        {
            self.flush_notes();
        }
        if self.kind == DocKind::Slides
            && matches!(&edit, Edit::ShowSlide(part) if *part != self.thumbnails.current)
        {
            self.regroup_available = false;
        }
        if matches!(edit, Edit::ContextMenu { .. }) {
            self.spelling.clear();
        }
        // In Impress, Tab outside a text only selects the next object.
        let selects = self.kind == DocKind::Slides
            && !self.view.cursor_active
            && matches!(edit, Edit::Key { character: 9, .. });
        if input::changes_content(&edit, self.kind) && !selects {
            self.mark_changed();
            self.schedule_panes();
        }
        if self.kind == DocKind::Slides && is_copy(&edit) {
            // A later Copied reply re-arms text; an object Copy deliberately
            // leaves the old text matcher invalid. The guard records the
            // optimistic change counter before the engine can mutate.
            self.translator.invalidate_copy();
            self.copy_serial = self.copy_serial.wrapping_add(1);
            self.copy_guards.push(CopyGuard {
                doc: self.doc,
                serial: self.copy_serial,
                changes: self.document.changes,
                saw_noncopy_modified: false,
                duplicate: matches!(&edit, Edit::Duplicate(_)),
            });
        }
        let doc = self.doc;
        self.send(&Request::Edit { doc, edit });
    }

    /// Sends one notes draft to its own slide, even if a late reply arrives
    /// after the user has already moved to another slide.
    fn send_notes_flush(&mut self, flush: notes::NotesFlush) {
        self.notes.clear_after_flush();
        if self.kind != DocKind::Slides || !matches!(self.state, State::Open(_)) {
            return;
        }
        let current = self.thumbnails.current;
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
        if let Some(flush) = self.notes.flush() {
            self.send_notes_flush(flush);
        }
    }

    fn sync_notes_slide(&mut self, part: u32) {
        if let Some(flush) = self.notes.begin_slide(part) {
            self.send_notes_flush(flush);
            let _ = self.notes.begin_slide(part);
        }
    }

    fn apply_notes_update(&mut self, update: notes::SlideUpdate) {
        if let notes::SlideUpdate::Flush(flush) = update {
            self.send_notes_flush(flush);
        }
    }

    fn filter_slide_comments(&mut self) {
        if self.kind != DocKind::Slides {
            return;
        }
        let hash = self
            .slides
            .get(self.thumbnails.current as usize)
            .map(|slide| slide.hash.as_str())
            .unwrap_or_default();
        self.review.comments = self
            .all_comments
            .iter()
            .filter(|comment| comment.parthash.is_empty() || comment.parthash == hash)
            .cloned()
            .collect();
    }

    /// Whether an own-clipboard match can safely select LibreOffice's native paste.
    fn native_clipboard_ready(&self) -> bool {
        self.copy_error_serial.is_none() && self.copy_guards.is_empty()
    }

    /// Drops per-document Copy bookkeeping without losing clipboard uncertainty.
    fn reset_copy_state(&mut self) {
        if self.copy_error_serial.is_some() || !self.copy_guards.is_empty() {
            // An outstanding or failed dispatch may already have replaced
            // LibreOffice's clipboard, even if no completion will arrive now.
            self.translator.invalidate_copy();
            self.object_copied = false;
            self.object_clipboard = None;
        }
        self.copy_guards.clear();
        self.copy_serial = 0;
        self.copy_error_serial = None;
    }

    /// Assume a change until LibreOffice says otherwise, so that closing right
    /// after typing still asks.
    fn mark_changed(&mut self) {
        let time = self.ctx.input(|i| i.time);
        self.document.modified = true;
        self.document.changes += 1;
        self.document.first_change.get_or_insert(time);
        self.document.last_change = time;
    }

    /// Saves where the document came from, or asks for a place.
    pub fn save(&mut self) {
        match self.document.path.clone() {
            Some(path) if !self.is_read_only() => self.save_to(path),
            _ => self.save_as(),
        }
    }

    fn save_as(&mut self) {
        // As the document is, so that a Word file does not quietly turn into
        // something else; a new one gets the chosen format.
        let own = self.document.path.as_deref().and_then(Path::extension);
        let own = own.and_then(|e| e.to_str()).map(str::to_lowercase);
        let first = match own.as_deref() {
            Some("odt") => "odt",
            Some("docx") => "docx",
            Some("pptx") => "pptx",
            _ => self.usual_format(),
        };
        let first = first.to_owned();
        self.save_as_type(&first);
    }

    /// The format for a document that has none yet.
    fn usual_format(&self) -> &str {
        match self.kind {
            DocKind::Text => &self.settings.default_format,
            DocKind::Slides => "odp",
        }
    }

    /// Asks for a name, suggesting `first` as the format.
    fn save_as_type(&mut self, first: &str) {
        if !matches!(self.state, State::Open(_)) {
            return;
        }
        let name = self.name();
        let stem = Path::new(&name).file_stem().unwrap_or_default();
        let mut dialog =
            rfd::FileDialog::new().set_file_name(format!("{}.{first}", stem.to_string_lossy()));
        let mut extensions = extensions(self.kind).to_vec();
        extensions.sort_by_key(|e| *e != first);
        for extension in extensions {
            dialog = dialog.add_filter(format!("*.{extension}"), &[extension]);
        }
        match dialog.save_file() {
            Some(path) => self.save_to(path),
            None => self.after_save = None,
        }
    }

    /// Saves in the format of the extension; without a known one in the
    /// chosen one.
    pub fn save_to(&mut self, path: PathBuf) {
        self.flush_notes();
        if matches!(self.mode, Mode::Master | Mode::Notes) {
            self.leave_special_view();
        }
        // A second save would find the file locked again by the first.
        if !matches!(self.state, State::Open(_)) || self.saving {
            return;
        }
        let mut path = std::path::absolute(&path).unwrap_or(path);
        let known = path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            let e = e.to_lowercase();
            extensions(self.kind).contains(&e.as_str()) || e == "fodt" || e == "fodp"
        });
        if !known {
            let mut name = path.file_name().unwrap_or_default().to_owned();
            name.push(".");
            name.push(self.usual_format());
            path.set_file_name(name);
        }
        // Gone is fine, changed is not: someone else's work would be lost.
        if self.path() == Some(&path)
            && !self.is_read_only()
            && stamp(&path).is_some_and(|now| Some(now) != self.seen)
        {
            self.overwrite = Some(path);
            return;
        }
        if let Err(key) = self.release_for_saving(&path) {
            self.notice = Some(self.texts.get(key));
            self.after_save = None;
            return;
        }
        self.save_generation = Some(self.document.changes);
        self.saving = true;
        self.notice = None;
        let doc = self.doc;
        self.send(&Request::Save { doc, path });
    }

    /// Makes sure nobody else has `target` and lets go of it, so that the
    /// engine can replace it. On failure returns the key of the message.
    fn release_for_saving(&mut self, target: &Path) -> Result<(), &'static str> {
        if self.is_read_only() && self.path() == Some(target) {
            return Err("save-read-only");
        }
        match &self.access {
            Access::Locked(lock) if lock.path() == target => self.access = Access::Free,
            _ if target.exists() => {
                FileLock::acquire(target).map_err(|_| "save-in-use")?;
            }
            _ => {}
        }
        Ok(())
    }

    fn name(&self) -> String {
        match self.document.path.as_deref().and_then(Path::file_name) {
            Some(name) => name.to_string_lossy().into_owned(),
            None => self.texts.get("untitled"),
        }
    }

    fn choose_file(&mut self) {
        // The program's own types first, then all files.
        let program = self.program();
        let chosen = rfd::FileDialog::new()
            .add_filter(self.texts.get(program.text_key()), program.extensions())
            .add_filter(self.texts.get("filter-all"), &["*"])
            .pick_file();
        // Unsaved changes have been dealt with before the dialog.
        if let Some(path) = chosen {
            self.perform(Action::Open(path));
        }
    }

    fn receive(&mut self) {
        loop {
            let Some(engine) = &self.engine else { return };
            let reply = match engine.replies.try_recv() {
                Ok(reply) => reply,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.engine_lost();
                    return;
                }
            };
            self.handle(reply);
        }
    }

    /// Restarts the engine with the latest backup, or else the saved file.
    fn engine_lost(&mut self) {
        // Capture loss before marking the interrupted save as unsaved. The
        // stored value survives a deferred show and further loading crashes.
        let recovery_lost = self.interrupted_save.map_or_else(
            || self.is_modified() && !self.is_backed_up(),
            |interruption| interruption.recovery_lost,
        );
        if self.saving && self.interrupted_save.is_none() {
            self.interrupted_save = Some(SaveInterruption {
                recovery_lost,
                restored: false,
            });
        }
        let mut interruption = self.interrupted_save;
        self.engine = None;
        self.reset_copy_state();
        self.saving = false;
        self.save_generation = None;
        if interruption.is_some() {
            // A one-shot save must never be replayed against a new document.
            self.after_save = None;
            self.document.unsaved = true;
            self.notice = Some(self.texts.get("save-interrupted"));
        }
        if self.show.is_some() {
            // ShowView owns decoded textures independently of the engine. Keep
            // them usable and restart only after the audience-facing show ends.
            self.restart_after_show = true;
            return;
        }
        self.restart_after_show = false;
        // LibreOffice now and then crashes while loading; a second try works.
        if matches!(self.state, State::Loading) && !self.retried {
            self.retried = true;
            let unsaved = self.document.unsaved;
            self.start(self.source.clone(), self.document.path.clone());
            self.document.unsaved = unsaved;
            if let Some(interruption) = interruption {
                self.notice = Some(self.texts.get(save_interruption_notice(
                    interruption.restored,
                    interruption.recovery_lost,
                )));
            }
            return;
        }
        let time = self.ctx.input(|i| i.time);
        let again = time - self.crashed_at < CRASH_LOOP;
        self.crashed_at = time;
        if again || !matches!(self.state, State::Open(_)) {
            if !matches!(self.state, State::Failed(_)) {
                self.state = State::Failed(self.texts.get("error-engine-stopped"));
            }
            return;
        }

        let backup = self
            .session
            .as_ref()
            .map(|session| session.file(self.doc, self.kind));
        let backup = backup.filter(|file| file.exists());
        // A recovered document has no backup of its own yet.
        let recovered = self.recovered.as_ref().map(|orphan| orphan.file.clone());
        let backup = backup.or_else(|| recovered.filter(|file| file.exists()));
        let path = self.document.path.clone();
        let saved_generation = self.document.saved_generation;
        let backup_generation = self.document.backup_generation;
        // Starting again changes both.
        let (previous, kind) = (self.doc, self.kind);
        let (source, restored) = match (backup, &path) {
            (Some(file), _) if saved_generation == 0 || backup_generation > saved_generation => {
                (Source::File(file), true)
            }
            (_, Some(path)) => (Source::File(path.clone()), false),
            (Some(file), None) => (Source::File(file), true),
            (None, None) => match &self.source {
                Source::Design(name) => (Source::Design(name.clone()), false),
                _ => (Source::Empty(kind), false),
            },
        };
        if let Some(pending) = interruption.as_mut() {
            pending.restored = restored;
        }
        self.interrupted_save = interruption;
        // The saved file won over an older backup. A further crash, with the
        // generations counted anew, must not fall back to that one.
        if !restored && path.is_some() && self.recovered.is_some() {
            self.superseded = self.recovered.take();
        }
        // Keeps the backup of `previous` until the new document is saved.
        self.start(source, path.clone());
        // The crash may have come while saving, with the file released.
        if let (Access::Free, Some(path)) = (&self.access, &path) {
            self.lock(path);
        }
        if restored {
            self.document.unsaved = true;
            if let Some(session) = &self.session
                && session.file(previous, kind).exists()
            {
                let file = session.file(previous, kind);
                self.recovered = Some(Orphan {
                    file,
                    original: None,
                });
            }
        }
        if interruption.is_some() {
            self.document.unsaved = true;
        }
        let notice = match interruption {
            Some(interruption) => {
                save_interruption_notice(interruption.restored, interruption.recovery_lost)
            }
            None => match (restored, recovery_lost) {
                (true, false) => "restarted-restored",
                (true, true) => "restarted-partly",
                (false, _) if recovery_lost => "restarted-lost",
                _ => "restarted",
            },
        };
        self.notice = Some(self.texts.get(notice));
    }

    fn handle(&mut self, reply: Reply) {
        let current = self.doc;
        match reply {
            Reply::Ready => {}
            Reply::Fatal { message } => {
                let message = self.texts.with("error-engine-start", "detail", &message);
                self.state = State::Failed(message);
            }
            Reply::Opened {
                doc,
                kind,
                width,
                height,
                pages,
                part,
            } if doc == current => {
                // The content decides over the extension: a document of
                // another program is handed over, and this window is left
                // empty. Late replies for it are dropped by the new number.
                if kind != self.kind
                    && self.launcher.is_some()
                    && let Some(path) = self.document.path.clone()
                {
                    let program = Program::for_kind(kind);
                    self.perform(Action::CloseDocument);
                    let start = Start::File(path);
                    let result = self.launcher.as_mut().expect("launcher")(program, &start);
                    if let Err(error) = result {
                        let detail = error.to_string();
                        let name = self.texts.get(program.text_key());
                        self.notice = Some(self.texts.with_all(
                            "program-missing",
                            &[("program", &name), ("detail", &detail)],
                        ));
                    }
                    return;
                }
                // The recovery generation now exists; a later crash is new.
                self.interrupted_save = None;
                if let Some(orphan) = self.superseded.take() {
                    orphan.remove();
                }
                self.kind = kind;
                self.shortcuts = commands::shortcuts(&self.texts, kind);
                self.handle(Reply::Resized {
                    doc,
                    width,
                    height,
                    pages,
                });
                if kind == DocKind::Slides {
                    // LibreOffice reports the context only when it changes, and
                    // the first report may come before anyone listens. Nothing
                    // is selected in a presentation just opened.
                    if self.format.context.is_empty() {
                        self.format.context = "DrawPage".to_owned();
                    }
                    let target = self.resume_part.take().unwrap_or(part);
                    self.view.set_part(target);
                    self.thumbnails.current = target;
                    // Paint first. If painting fails, metadata still arrives
                    // after ten wall-clock seconds instead of leaving the document blind.
                    self.slide_info_due = None;
                    self.initial_metadata_deadline = Some(Instant::now() + Duration::from_secs(10));
                    if target != part {
                        self.edit(Edit::ShowSlide(target));
                    }
                }
            }
            Reply::Resized {
                doc,
                width,
                height,
                pages,
            } if doc == current => {
                // Loaded from its own file, not from a backup.
                if matches!(self.state, State::Loading)
                    && let Source::File(file) = &self.source
                    && self.document.path.as_ref() == Some(file)
                {
                    self.recent.add(file);
                }
                let first = matches!(self.state, State::Loading);
                self.state = State::Open((width, height));
                self.view.pages = pages;
                if self.show_after_view.is_some() {
                    self.show_view_resized = true;
                    self.continue_show_after_view();
                }
                // Fonts the document asks for and this computer lacks.
                if first && self.kind == DocKind::Text && matches!(self.source, Source::File(_)) {
                    self.send(&Request::Inspect { doc: current });
                }
            }
            Reply::Failed { doc, message } if doc == current => {
                let message = self.texts.with("error-open", "detail", &message);
                self.state = State::Failed(message);
            }
            Reply::Tile { doc, tile, pixels } if doc == current => {
                self.view.tile_arrived(&self.ctx, tile, &pixels);
            }
            Reply::Invalidated { doc, part, area } if doc == current => {
                self.view.invalidate(part, area);
                self.thumbnails.invalidate(part);
                self.schedule_panes();
            }
            Reply::Slides {
                doc,
                current: slide,
                slides,
            } if doc == current => {
                self.initial_metadata_deadline = None;
                // Part numbers are positions, not identities: reorder invalidates
                // every cache even when the number of slides stays the same. The
                // first metadata reply must not discard tiles painted before it.
                let initial = self.slides.is_empty();
                let reordered = !initial
                    && (slides.len() != self.slides.len()
                        || self
                            .slides
                            .iter()
                            .zip(&slides)
                            .any(|(old, new)| old.hash != new.hash));
                let changed = self.thumbnails.current != slide;
                if reordered {
                    self.view.invalidate(None, None);
                    self.thumbnails.invalidate(None);
                }
                if changed || reordered {
                    self.regroup_available = false;
                    self.format.object = None;
                    self.format.graphic = None;
                    self.view.graphic = None;
                    self.view.object = None;
                }
                self.slide_info_due = Some(self.ctx.input(|input| input.time) + 0.2);
                self.slides = slides;
                self.thumbnails.current = slide;
                if changed || reordered {
                    self.review.cancel_writing();
                    self.filter_slide_comments();
                }
                self.sync_notes_slide(slide);
                self.view.set_part(slide);
                self.ask_pane(PaneKind::Outline, true);
                self.ask_pane(PaneKind::Objects, true);
            }
            Reply::Thumbnail {
                doc,
                part,
                width,
                height,
                pixels,
            } if doc == current => {
                let size = [width as usize, height as usize];
                self.thumbnails.arrived(&self.ctx, part, size, &pixels);
            }
            Reply::Picture {
                doc,
                part,
                width,
                height,
                pixels,
            } if doc == current => {
                if let Some(show) = &mut self.show {
                    show.arrived(&self.ctx, part, width, height, &pixels);
                }
            }
            Reply::Sidebar { doc, json } if doc == current => {
                let answer: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
                if answer["Op"] == "masters" {
                    self.masters_deck.receive(&self.ctx, &answer);
                } else {
                    self.shared_decks.receive(&self.ctx, &json);
                }
                self.ctx.request_repaint();
            }
            Reply::SlideInfo { doc, part, json } if doc == current => {
                self.slide_info_pending = false;
                if part != self.thumbnails.current {
                    self.slide_info_due = Some(self.ctx.input(|input| input.time));
                    return;
                }
                if json.is_empty() {
                    self.helper_missing = true;
                } else {
                    match serde_json::from_str::<SlideInfo>(&json) {
                        Ok(info) => {
                            let part = self.thumbnails.current;
                            let update = self.notes.update_slide(part, &info.notes);
                            self.slide_info = info;
                            self.apply_notes_update(update);
                        }
                        Err(error) => eprintln!("slide info: {error}"),
                    }
                }
            }
            Reply::FormulaSource { doc, json, error } if doc == current => {
                self.formula_source_arrived(&json, error);
            }
            Reply::Formula {
                doc,
                id: _,
                json,
                error,
            } if doc == current => self.formula_arrived(&json, error),
            Reply::PaneData {
                doc,
                pane,
                part,
                generation,
                json,
            } if doc == current => {
                let current_part = self.thumbnails.current;
                match self
                    .panes
                    .accept(pane, part, generation, &json, current_part)
                {
                    PaneReply::Accepted | PaneReply::Superseded => {}
                    PaneReply::StalePart => self.ask_pane(pane, true),
                    PaneReply::Invalid => {
                        if json.is_empty() {
                            self.helper_missing = true;
                        } else {
                            eprintln!("pane data: invalid helper answer");
                        }
                    }
                }
            }
            Reply::ShowInfo { doc, json } if doc == current => {
                self.show_info_pending = false;
                if json.is_empty() {
                    self.helper_missing = true;
                } else {
                    match serde_json::from_str::<serde_json::Value>(&json) {
                        Ok(value) => {
                            match serde_json::from_value(value["Slides"].clone()) {
                                Ok(info) => {
                                    self.show_info = info;
                                    let infos = self.show_info.clone();
                                    if let Some(show) = &mut self.show {
                                        show.set_info(&infos);
                                    }
                                }
                                Err(error) => eprintln!("slide show info: {error}"),
                            }
                            self.masters = serde_json::from_value(value["Masters"].clone())
                                .unwrap_or_default();
                            self.current_master = value["CurrentMaster"]
                                .as_str()
                                .unwrap_or_default()
                                .to_owned();
                        }
                        Err(error) => eprintln!("slide show info: {error}"),
                    }
                }
            }
            Reply::Cursor { doc, area } if doc == current => {
                let time = self.ctx.input(|i| i.time);
                self.view.set_cursor(area, time);
                if self.kind == DocKind::Slides {
                    self.view.cursor_active = true;
                }
                self.ruler_due = Some(time + RULER_DELAY);
            }
            Reply::CursorVisible { doc, visible } if doc == current => {
                self.view.cursor_visible = visible;
                if self.kind == DocKind::Slides {
                    self.view.cursor_active = visible && self.format.context != "DrawPage";
                    if !visible {
                        self.view.cursor = None;
                        self.view.selection.clear();
                    }
                }
            }
            Reply::Selection { doc, areas } if doc == current => self.view.selection = areas,
            Reply::Modified { doc, modified } if doc == current => {
                // The engine has already removed Copy-tagged statuses, even
                // when their delivery was late. Every other status stays authoritative.
                self.document.modified = modified;
                for guard in &mut self.copy_guards {
                    if guard.doc == doc {
                        guard.saw_noncopy_modified = true;
                    }
                }
            }
            Reply::HelperMutated {
                doc,
                changed,
                error,
            } if doc == current => {
                // A missing answer is exceptional and may follow a partial
                // mutation, so only a confirmed clean no-op stays clean.
                if changed || error.is_some() {
                    self.mark_changed();
                    self.schedule_panes();
                }
                if let Some(error) = error {
                    eprintln!("slide helper mutation: {error}");
                }
            }
            Reply::Copied { doc, text } if doc == current => {
                self.translator.copied(&text);
                self.ctx.copy_text(text);
            }
            Reply::CopyFinished {
                doc,
                prior_modified,
                dispatched,
                error,
                text: _,
            } if doc == current => {
                if let Some(index) = self.copy_guards.iter().position(|guard| guard.doc == doc) {
                    let guard = self.copy_guards.remove(index);
                    if dispatched && error.is_some() {
                        self.translator.invalidate_copy();
                        self.copy_error_serial = Some(guard.serial);
                    } else if error.is_none() {
                        // FIFO success supersedes every earlier clipboard error.
                        self.copy_error_serial = None;
                    }
                    if guard.serial == self.copy_serial && self.copy_error_serial.is_some() {
                        // No newer Copy can resolve this uncertainty. LibreOffice
                        // may hold the new flavor although no Copied reply was safe.
                        self.translator.invalidate_copy();
                        self.object_copied = false;
                        self.object_clipboard = None;
                    }
                    if let Some(error) = &error {
                        eprintln!("presentation copy: {error}");
                    }
                    if self.document.changes != guard.changes {
                        // Newer work wins even when Copy itself failed before dispatch.
                        self.document.modified = true;
                    } else if error.is_some() {
                        if dispatched {
                            // Dispatch may have happened before the failure.
                            self.mark_changed();
                        } else if guard.duplicate {
                            // The atomic engine rejected the dependent mutation.
                            // Keep the optimistic counter, but restore the flag.
                            self.document.modified = prior_modified.unwrap_or(true);
                        }
                    } else if !guard.saw_noncopy_modified {
                        if let Some(prior) = prior_modified {
                            self.document.modified = prior;
                        } else {
                            self.mark_changed();
                        }
                    }
                    if dispatched && error.is_none() && guard.duplicate {
                        // The optimistic edit was counted before dispatch; the
                        // engine has now completed Paste and positioning too.
                        self.document.modified = true;
                        self.schedule_panes();
                    }
                } else if dispatched && error.is_some() {
                    self.mark_changed();
                }
            }
            Reply::Saved {
                doc,
                path,
                error,
                lost,
            } if doc == current => self.saved(path, error, &lost),
            Reply::Inspected { doc, missing } if doc == current => self.inspected(&missing),
            Reply::Fonts { doc, json } if doc == current => self.format.set_fonts(&json),
            Reply::Comments { doc, json } if doc == current => {
                if let Some(cmd) = self.review.set_comments(&json) {
                    self.perform_cmd(cmd);
                }
                if self.kind == DocKind::Slides {
                    self.all_comments = self.review.comments.clone();
                    self.filter_slide_comments();
                }
            }
            Reply::Changes { doc, json } if doc == current => self.review.set_changes(&json),
            Reply::Menu { doc, json } if doc == current => {
                self.spelling = review::spelling(&self.texts, &json);
            }
            Reply::State {
                doc,
                command,
                value,
            } if doc == current => {
                self.format.states.insert(command, value);
            }
            Reply::Context { doc, context } if doc == current => {
                let draw_page = self.kind == DocKind::Slides && context == "DrawPage";
                if draw_page {
                    self.view.cursor = None;
                    self.view.cursor_active = false;
                    self.view.selection.clear();
                }
                self.format.context = context;
                if draw_page && self.show_after_view.is_some() {
                    self.show_view_context = true;
                    self.continue_show_after_view();
                }
            }
            Reply::Graphic { doc, area, object } if doc == current => {
                self.format.graphic = area;
                self.format.object = object;
                self.view.graphic = area;
                self.view.object = object;
                self.schedule_panes();
            }
            Reply::SearchNotFound { doc } if doc == current => {
                let text = Some(self.searched.clone());
                if let Some(find) = &mut self.find {
                    find.not_found = text;
                } else if let Some(navigation) = &mut self.navigation {
                    navigation.not_found = text;
                }
            }
            Reply::ClipboardFormats {
                doc,
                formats,
                error,
            } if doc == current && self.clipboard_query_pending => {
                self.clipboard_query_pending = false;
                if let Some(error) = error {
                    self.notice = Some(self.texts.with("paste-contents-error", "detail", &error));
                } else {
                    self.dialog = Some(Dialog::paste_contents(formats));
                }
            }
            Reply::PasteContents {
                doc,
                error,
                attempted,
            } if doc == current && self.paste_contents_pending => {
                self.paste_contents_pending = false;
                if let Some(error) = error {
                    if attempted {
                        // paste_bytes can fail after changing the native model.
                        self.mark_changed();
                    }
                    self.notice = Some(self.texts.with("paste-contents-error", "detail", &error));
                } else {
                    self.mark_changed();
                }
            }
            Reply::Info { doc, json } if doc == current => {
                match serde_json::from_str::<Info>(&json) {
                    Ok(info) => {
                        if let Some(kind) = self.wanted.take() {
                            self.dialog = Some(Dialog::new(kind, &info));
                        }
                        self.ruler.update(info);
                    }
                    Err(e) => eprintln!("formatting: {e}"),
                }
            }
            Reply::Exported { doc, path, error } if doc == current => self.exported(path, error),
            Reply::BackedUp {
                doc,
                error,
                generation,
                flushed,
            } if doc == current => match error {
                None => {
                    // Without the flush the file may lack input, so it does not
                    // count as holding that generation. It was still written
                    // after everything saved before it, so it may serve recovery.
                    if flushed {
                        self.document.backed_up = self.document.backed_up.max(generation);
                    }
                    self.document.backup_generation =
                        self.document.backup_generation.max(generation);
                }
                Some(error) => {
                    eprintln!("backup failed: {error}");
                    // Try again after the next pause.
                    self.document.requested = 0;
                    self.document.last_change = self.ctx.input(|i| i.time);
                }
            },
            // Replies for a document that has been replaced.
            _ => {}
        }
    }

    /// Says which fonts are missing and what is shown in their place.
    fn inspected(&mut self, missing: &[(String, Option<String>)]) {
        if missing.is_empty() || self.notice.is_some() {
            return;
        }
        // A PDF writes "DejaVu Sans" as one word; the list of fonts knows where
        // the spaces go.
        let installed = |name: &str| {
            let same = |f: &&String| f.replace(' ', "") == name.replace(' ', "");
            let found = self.format.fonts.iter().find(same);
            found.map_or(name, String::as_str).to_owned()
        };
        let fonts: Vec<String> = missing
            .iter()
            .map(|(font, substitute)| match substitute {
                Some(substitute) => self.texts.with_all(
                    "font-replaced",
                    &[("font", font), ("substitute", &installed(substitute))],
                ),
                None => font.clone(),
            })
            .collect();
        let fonts = fonts.join(", ");
        self.notice = Some(self.texts.with("fonts-missing", "fonts", &fonts));
    }

    fn saved(&mut self, path: PathBuf, error: Option<String>, lost: &[Loss]) {
        let generation = self.save_generation.take().unwrap_or(self.document.changes);
        let edited_later = self.document.changes != generation;
        self.saving = false;
        match error {
            Some(error) => {
                // LibreOffice may already count the document as saved.
                self.document.unsaved = true;
                self.after_save = None;
                if let (Access::Free, Some(own)) = (&self.access, self.document.path.clone()) {
                    self.lock(&own);
                }
                self.notice = Some(self.texts.with("save-failed", "detail", &error));
            }
            None => {
                self.access = Access::Free;
                self.lock(&path);
                self.seen = stamp(&path);
                self.recent.add(&path);
                if !lost.is_empty() {
                    let what: Vec<String> = lost
                        .iter()
                        .map(|loss| {
                            self.texts.get(match loss {
                                Loss::Formatting => "lost-formatting",
                                Loss::Frames => "lost-frames",
                                Loss::Macros => "lost-macros",
                            })
                        })
                        .collect();
                    let what = what.join(", ");
                    self.notice = Some(self.texts.with("saved-with-loss", "what", &what));
                }
                self.document.path = Some(path);
                self.document.modified = edited_later;
                self.document.unsaved = false;
                self.interrupted_save = None;
                self.document.requested = self.document.requested.max(generation);
                self.document.backed_up = self.document.backed_up.max(generation);
                self.document.saved_generation = self.document.saved_generation.max(generation);
                if !edited_later {
                    self.forget_backups();
                }
                if let Some(action) = self.after_save.take() {
                    if edited_later {
                        // The requested action predates newer edits; ask again.
                        self.confirm = Some(action);
                    } else {
                        self.perform(action);
                    }
                }
            }
        }
    }

    fn back_up(&mut self) {
        let document = &mut self.document;
        let Some(session) = &self.session else { return };
        let due = (document.modified || document.unsaved)
            && document.changes > document.requested
            && !self.saving
            && matches!(self.state, State::Open(_));
        if !due {
            return;
        }
        let time = self.ctx.input(|i| i.time);
        let (idle, at_most) = self.backup_delay;
        let first = document.first_change.unwrap_or(time);
        let wait = (document.last_change + idle).min(first + at_most) - time;
        if wait > 0.0 {
            self.ctx
                .request_repaint_after(Duration::from_secs_f64(wait));
            return;
        }
        document.requested = document.changes;
        if time - document.last_change < INPUT_PENDING {
            // Forced by typing without a pause: back up once more later.
            document.requested -= 1;
        }
        document.first_change = None;
        session.remember(self.doc, self.kind, document.path.as_deref());
        let request = Request::Backup {
            doc: self.doc,
            path: session.file(self.doc, self.kind),
            generation: document.changes,
        };
        self.send(&request);
    }

    /// F6 moves through the visible Impress panes; Writer keeps its old toggle.
    fn switch_pane(&mut self, ctx: &egui::Context) {
        let slides = self.kind == DocKind::Slides;
        let (forward, reverse) = ctx.input_mut(|i| {
            if slides {
                (
                    consume_exact(i, egui::Modifiers::NONE, egui::Key::F6),
                    consume_exact(i, egui::Modifiers::SHIFT, egui::Key::F6),
                )
            } else {
                (
                    i.consume_key(egui::Modifiers::NONE, egui::Key::F6),
                    i.consume_key(egui::Modifiers::SHIFT, egui::Key::F6),
                )
            }
        });
        if slides {
            if forward || reverse {
                self.switch_slide_pane(ctx, reverse);
            }
            return;
        }
        if !forward && !reverse {
            return;
        }
        let ribbon = self.ribbon.focus_target.filter(|_| self.view_focused);
        ctx.memory_mut(|memory| match ribbon {
            Some(tab) => memory.request_focus(tab),
            // The document takes the keyboard when nothing has it.
            None => {
                if let Some(focused) = memory.focused() {
                    memory.surrender_focus(focused);
                }
            }
        });
    }

    /// Visible focus targets in their forward traversal order.
    fn slide_panes(&self) -> Vec<(FocusPane, egui::Id)> {
        if !matches!(self.state, State::Open(_)) {
            return Vec::new();
        }
        let mut panes = Vec::new();
        match self.mode {
            Mode::Sorter => {
                if let Some(id) = self.sorter.current_id {
                    panes.push((FocusPane::Sorter, id));
                }
            }
            Mode::Normal | Mode::Notes | Mode::Master => {
                if let Some(id) = self.view.focus_id {
                    panes.push((FocusPane::Document, id));
                }
                match self.mode {
                    Mode::Normal => {
                        if self.panes.outline_open {
                            if let Some(id) = self.panes.outline_focus_id {
                                panes.push((FocusPane::Outline, id));
                            }
                        } else if let Some(id) = self.thumbnails.current_id {
                            panes.push((FocusPane::Thumbnails, id));
                        }
                    }
                    Mode::Master => {
                        if let Some(id) = self.master_focus_id {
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
        if self.notes_visible && self.mode == Mode::Normal {
            panes.push((FocusPane::Notes, notes::focus_id()));
        }
        if self.deck_is("animation")
            && self.mode == Mode::Normal
            && let Some(id) = self.animation_focus_id
        {
            panes.push((FocusPane::Animation, id));
        }
        if self.panes.objects_open
            && self.mode == Mode::Normal
            && let Some(id) = self.panes.objects_focus_id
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
        self.thumbnails.focused = pane == FocusPane::Thumbnails;
        self.sorter.focused = pane == FocusPane::Sorter;
        match pane {
            FocusPane::Thumbnails => self.thumbnails.focused_id = Some(id),
            FocusPane::Sorter => self.sorter.focused_id = Some(id),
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
        } else if !self.panes.outline_open
            && let Some(id) = self.thumbnails.current_id
        {
            self.ctx.memory_mut(|memory| memory.request_focus(id));
            self.thumbnails.focused = true;
        }
    }

    /// Keys that apply to a selected object rather than to a slide or text.
    fn object_keys(&mut self, ctx: &egui::Context) -> bool {
        let thumbnail_focus = self.thumbnails.focused
            && ctx.memory(|memory| memory.focused()) == self.thumbnails.focused_id;
        let list_focus = self
            .focused_pane()
            .is_some_and(|pane| matches!(pane, "outline" | "selection"));
        if self.kind != DocKind::Slides
            || thumbnail_focus
            || list_focus
            || self.mode == Mode::Sorter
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
        if self.kind != DocKind::Slides
            || matches!(self.mode, Mode::Master | Mode::Notes)
            || self.view.cursor_active
        {
            return;
        }
        use egui::{Key, Modifiers};
        let memory_focus = ctx.memory(|memory| memory.focused());
        let thumbnail_focus = self.thumbnails.focused && memory_focus == self.thumbnails.focused_id;
        let sorter_focus = self.sorter.focused && memory_focus == self.sorter.focused_id;
        let document_focus = self.view_focused && self.mode == Mode::Normal;
        if memory_focus.is_some() && !thumbnail_focus && !sorter_focus && !document_focus {
            return;
        }
        let focused = thumbnail_focus || sorter_focus;
        let go = |editor: &mut Self, part: u32| {
            let last = editor.slides.len().saturating_sub(1) as u32;
            let part = part.min(last);
            editor.thumbnails.current = part;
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
                let current = editor.thumbnails.current;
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
                let current = self.thumbnails.current;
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
            if self.mode == Mode::Sorter && key == Key::Enter {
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
                    self.slides.len().saturating_sub(1) as u32
                } else {
                    0
                };
                go(self, part);
                return;
            }
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        // A text field gets its own keys; only commands of the window remain.
        let elsewhere = !self.view_focused && ctx.memory(|m| m.focused()).is_some();
        let slides = self.kind == DocKind::Slides;
        for i in 0..self.shortcuts.len() {
            let shortcut = self.shortcuts[i];
            if elsewhere && !matches!(shortcut.command.run, Run::Gui(_)) {
                continue;
            }
            if slides
                && ((matches!(shortcut.command.id, "subscript" | "superscript")
                    && !self.view.cursor_active)
                    || (shortcut.command.id == "zoom-in"
                        && shortcut.key == egui::Key::Plus
                        && self.view.cursor_active))
            {
                // On keyboards where Plus needs Shift, zoom and superscript
                // share a physical key. Text editing gets the text command;
                // outside it, the same key zooms as specified.
                continue;
            }
            let pressed = ctx.input_mut(|input| {
                if slides {
                    consume_exact(input, shortcut.modifiers, shortcut.key)
                } else {
                    input.consume_key(shortcut.modifiers, shortcut.key)
                }
            });
            if pressed {
                self.run_command(shortcut.command);
            }
        }
        if slides {
            for &(modifiers, key) in commands::BLOCKED_SLIDES {
                ctx.input_mut(|input| consume_exact(input, modifiers, key));
            }
        }
    }

    fn perform_cmd(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Run(command) => self.run_command(command),
            Cmd::With { name, arguments } => self.command_with(name, arguments),
            Cmd::PasteContents(mime) => {
                self.paste_contents_pending = true;
                let doc = self.doc;
                self.send(&Request::PasteContents { doc, mime });
            }
            Cmd::Open(path) => self.open(path),
            Cmd::Options(settings) => self.apply_settings(*settings),
        }
    }

    fn pane_event(&mut self, event: PaneEvent) {
        let id = match &event {
            PaneEvent::ShowSlide(_) => None,
            PaneEvent::SelectObject(id)
            | PaneEvent::SetObjectVisibility { id, .. }
            | PaneEvent::OrderObject { id, .. } => Some(id),
        };
        if id.is_some_and(|id| !self.panes.objects.iter().any(|row| &row.id == id)) {
            return;
        }
        match event {
            PaneEvent::ShowSlide(part) if (part as usize) < self.slides.len() => {
                self.edit(Edit::ShowSlide(part));
            }
            PaneEvent::ShowSlide(_) => {}
            PaneEvent::SelectObject(id) => {
                self.panes.selected_object = Some(id.clone());
                for row in &mut self.panes.objects {
                    row.selected = row.id == id;
                }
                let values = [("Id", "string", id.into())];
                self.perform_cmd(Cmd::with("libregui:select-object", &values));
            }
            PaneEvent::SetObjectVisibility { id, visible } => {
                if let Some(row) = self.panes.objects.iter_mut().find(|row| row.id == id) {
                    row.visible = visible;
                }
                let values = [
                    ("Id", "string", id.into()),
                    ("Visible", "boolean", visible.into()),
                ];
                self.perform_cmd(Cmd::with("libregui:set-object-visibility", &values));
                // Placeholder layer changes do not consistently emit LOK tile
                // invalidation, so invalidate the affected slide explicitly.
                let part = self.thumbnails.current;
                self.view.invalidate(Some(part), None);
                self.thumbnails.invalidate(Some(part));
                self.schedule_panes();
            }
            PaneEvent::OrderObject { id, command } => {
                self.panes.selected_object = Some(id.clone());
                for row in &mut self.panes.objects {
                    row.selected = row.id == id;
                }
                let values = [("Id", "string", id.into())];
                self.perform_cmd(Cmd::with("libregui:select-object", &values));
                self.run(command);
            }
        }
    }

    fn cancel_drawing(&mut self) {
        self.drawing.cancel();
        let _ = self.drawing.take_actions();
    }

    /// Leaves master or notes-page mode before normal slide work resumes.
    fn leave_special_view(&mut self) {
        match self.mode {
            Mode::Master => self.edit(Edit::Command(".uno:CloseMasterView".into())),
            Mode::Notes => self.edit(Edit::Command(".uno:NormalMultiPaneGUI".into())),
            Mode::Normal | Mode::Sorter => {}
        }
        if matches!(self.mode, Mode::Master | Mode::Notes) {
            self.mode = Mode::Normal;
            self.sorter.focused = false;
            self.view.invalidate(None, None);
            self.thumbnails.invalidate(None);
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
                _ => match commands::command(command).run {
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

    fn command_with(&mut self, name: &str, arguments: String) {
        if self.kind == DocKind::Slides && name == ".uno:AttributePageSize" {
            self.fitted = false;
        }
        if self.kind == DocKind::Slides && name == "libregui:text" {
            if let Ok(values) = serde_json::from_str::<serde_json::Value>(&arguments)
                && let Some(text) = values["Text"]["value"].as_str()
            {
                self.edit(Edit::Commit(text.to_owned()));
            }
            return;
        }
        let (name, arguments) = if self.kind == DocKind::Slides && name == "libregui:link" {
            let values = serde_json::from_str::<serde_json::Value>(&arguments)
                .unwrap_or(serde_json::Value::Null);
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
        let replaces = name == ".uno:ExecuteSearch" && arguments.contains("\"value\":3");
        if name == ".uno:ExecuteSearch"
            && let Ok(values) = serde_json::from_str::<serde_json::Value>(&arguments)
            && let Some(text) = values["SearchItem.SearchString"]["value"].as_str()
        {
            text.clone_into(&mut self.searched);
        }
        if name == ".uno:ExecuteSearch"
            && serde_json::from_str::<serde_json::Value>(&arguments)
                .ok()
                .is_some_and(|values| values["SearchItem.Command"]["value"].as_i64() == Some(0))
        {
            self.last_search = Some(Cmd::With {
                name: ".uno:ExecuteSearch",
                arguments: arguments.clone(),
            });
        }
        let slide_helper = self.kind == DocKind::Slides && name.starts_with("libregui:");
        let assign_layout = self.kind == DocKind::Slides && name == ".uno:AssignLayout";
        let assigned_layout = if assign_layout {
            serde_json::from_str::<serde_json::Value>(&arguments)
                .ok()
                .and_then(|values| values["WhatLayout"]["value"].as_i64())
                .and_then(|layout| i32::try_from(layout).ok())
        } else {
            None
        };
        let inserted_slide_comment =
            self.kind == DocKind::Slides && name == ".uno:InsertAnnotation";
        self.edit(Edit::CommandWith { name, arguments });
        if let Some(layout) = assigned_layout {
            // Keep Reset correct even when it immediately follows a layout click.
            self.slide_info.layout = layout;
        }
        if inserted_slide_comment {
            // Impress leaves the context at "default" after inserting. A click
            // on the slide edge returns keyboard input to the document.
            for kind in [protocol::MouseKind::Down, protocol::MouseKind::Up] {
                self.edit(Edit::Mouse {
                    kind,
                    x: 0,
                    y: 0,
                    clicks: 1,
                    modifiers: 0,
                });
            }
        }
        if slide_helper || assign_layout {
            self.slide_info_due = Some(self.ctx.input(|input| input.time) + 0.2);
            self.schedule_panes();
        }
        // Searching does not count as a change, replacing does.
        if replaces {
            self.mark_changed();
        }
    }

    fn run_command(&mut self, command: &'static Command) {
        if !command.fits(self.kind) {
            return;
        }
        if !command_fits_mode(self.kind, self.mode, command.id) {
            return;
        }
        if self.kind == DocKind::Slides
            && ((command.id == "object-ungroup"
                && (self.helper_missing
                    || !self.format.object.is_some_and(|object| object.kind == 1)))
                || (command.id == "object-regroup"
                    && (self.helper_missing || !self.regroup_available || self.view.cursor_active)))
        {
            // Do not optimistically dirty the document for a helper no-op.
            return;
        }
        if self.kind == DocKind::Slides {
            // UNO commands such as InsertPage, DuplicatePage and MovePageFirst
            // change the current part without an explicit Edit::ShowSlide.
            // Flush first so the draft cannot be applied to the new position.
            self.flush_notes();
        }
        if self.kind == DocKind::Slides
            && matches!(command.id, "delete-rows" | "delete-columns")
            && !self.in_table_cell()
        {
            return;
        }
        if self.kind == DocKind::Slides && command.id.starts_with("shape-") {
            self.drawing.begin(command.id);
            return;
        }
        // Every other executed command leaves an armed insertion. This central
        // path covers UNO, helper and own GUI commands alike; otherwise a later
        // document click could unexpectedly create another shape or text box.
        if self.kind == DocKind::Slides && self.drawing.active() {
            self.cancel_drawing();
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
        let select_text = self.kind == DocKind::Slides
            && NEEDS_TEXT.contains(&command.id)
            && self.format.object.is_some()
            && !self.view.cursor_active;
        if select_text {
            self.edit(Edit::Key {
                character: 0,
                code: 1280,
            });
            self.edit(Edit::Command(".uno:SelectAll".into()));
        }
        if self.kind == DocKind::Slides
            && matches!(
                command.id,
                "animation-appear"
                    | "animation-fade"
                    | "animation-wipe"
                    | "animation-none"
                    | "animation-copy"
                    | "animation-paste"
                    | "copy-format"
                    | "paste-format"
            )
            && self.view.cursor_active
        {
            self.edit(Edit::Key {
                character: 0,
                code: 1281,
            });
        }
        if self.kind == DocKind::Slides {
            match command.id {
                "object-ungroup" => self.regroup_available = true,
                "object-regroup" => self.regroup_available = false,
                _ => {}
            }
        }
        let helper = |editor: &mut Self, cmd: Cmd| editor.perform_cmd(cmd);
        match command.run {
            Run::Uno(name) => self.edit(Edit::Command(name.to_owned())),
            Run::UnoWith(name, arguments) => self.command_with(name, arguments.to_owned()),
            Run::FontStep { up } => match self.format.value("FontHeight").parse() {
                Ok(current) => {
                    let size = commands::next_size(current, up).to_string();
                    let value = [("FontHeight.Height", "float", size.into())];
                    self.perform_cmd(Cmd::with(".uno:FontHeight", &value));
                }
                // Mixed sizes in the selection: LibreOffice steps each.
                Err(_) => {
                    let name = if up { ".uno:Grow" } else { ".uno:Shrink" };
                    self.edit(Edit::Command(name.to_owned()));
                }
            },
            Run::Style(style) => helper(
                self,
                Cmd::with("libregui:style", &[("Name", "string", style.into())]),
            ),
            Run::Spacing(percent) => helper(
                self,
                Cmd::with(
                    "libregui:paragraph",
                    &[("LineSpacing", "short", percent.into())],
                ),
            ),
            Run::Margins(top, bottom, left, right) => helper(
                self,
                Cmd::with(
                    "libregui:page",
                    &[
                        ("TopMargin", "long", top.into()),
                        ("BottomMargin", "long", bottom.into()),
                        ("LeftMargin", "long", left.into()),
                        ("RightMargin", "long", right.into()),
                    ],
                ),
            ),
            Run::Paper(width, height) => {
                let landscape = self.format.is_landscape();
                let (width, height) = match landscape {
                    true => (height, width),
                    false => (width, height),
                };
                let values = [
                    ("Width", "long", width.into()),
                    ("Height", "long", height.into()),
                    ("IsLandscape", "boolean", landscape.into()),
                ];
                helper(self, Cmd::with("libregui:page", &values));
            }
            Run::Header => self.command_with("libregui:header", "{}".into()),
            Run::Footer => self.command_with("libregui:footer", "{}".into()),
            Run::PageNumber { top } => helper(
                self,
                Cmd::with("libregui:pagenumber", &[("Top", "boolean", top.into())]),
            ),
            Run::Format { paste: false } => {
                self.command_with("libregui:copyformat", "{}".into());
            }
            Run::Format { paste: true } => {
                self.command_with("libregui:pasteformat", "{}".into());
            }
            Run::Gui(gui) => self.run_gui(gui),
            Run::Zoom(percent) => {
                let zoom = f32::from(percent) / 100.0;
                if self.mode == Mode::Sorter {
                    self.sorter.set_zoom(zoom);
                } else {
                    self.view.set_zoom(zoom, self.view.center());
                }
            }
        }
        if select_text {
            self.edit(Edit::Key {
                character: 0,
                code: 1281,
            });
        }
        if self.kind == DocKind::Slides && matches!(command.id, "undo" | "redo") {
            self.slide_info_due = Some(self.ctx.input(|input| input.time) + 0.2);
        }
    }

    fn run_gui(&mut self, gui: Gui) {
        let open = matches!(self.state, State::Open(_));
        match gui {
            Gui::New if self.kind == DocKind::Slides => self.new_presentation(),
            Gui::New => self.new_document(),
            Gui::NewPresentation => self.new_presentation(),
            Gui::NewDesign => self.design_dialog = Some(DesignDialog::new()),
            Gui::HideSlide => {
                let current = self.thumbnails.current as usize;
                let shown = self.slides.get(current).is_none_or(|slide| slide.visible);
                let name = if shown {
                    ".uno:HideSlide"
                } else {
                    ".uno:ShowSlide"
                };
                self.edit(Edit::Command(name.to_owned()));
            }
            Gui::DeleteSlide => {
                if self.slides.len() <= 1 {
                    return;
                }
                let mut chosen: Vec<u32> = self
                    .slides
                    .iter()
                    .enumerate()
                    .filter(|(_, slide)| slide.selected)
                    .map(|(part, _)| part as u32)
                    .collect();
                if chosen.is_empty() {
                    chosen.push(self.thumbnails.current);
                }
                // LibreOffice refuses to delete the only remaining slide.
                if chosen.len() == self.slides.len() {
                    chosen.retain(|&part| part != 0);
                }
                chosen.sort_unstable_by_key(|&part| std::cmp::Reverse(part));
                for part in chosen {
                    self.edit(Edit::ShowSlide(part));
                    self.edit(Edit::SelectSlides(vec![part]));
                    self.edit(Edit::Command(".uno:DeletePage".into()));
                }
            }
            Gui::DuplicateObject => {
                if let Some(object) = self.format.object {
                    let area = Area {
                        x: object.area.x + 300,
                        y: object.area.y + 300,
                        ..object.area
                    };
                    self.edit(Edit::Duplicate(area));
                }
            }
            Gui::RotateLeft | Gui::RotateRight => {
                if let Some(object) = self.format.object {
                    let direction = if gui == Gui::RotateLeft { 9000 } else { -9000 };
                    let angle = (object.angle + direction).rem_euclid(36_000);
                    self.perform_cmd(objects::rotation(object.area, angle));
                }
            }
            Gui::ObjectEditText => {
                self.edit(Edit::Key {
                    character: 0,
                    code: 1280,
                });
            }
            Gui::ShapeRectangle | Gui::ShapeEllipse => {
                let rectangle = gui == Gui::ShapeRectangle;
                if self.kind == DocKind::Text {
                    let kind = if rectangle {
                        "RectangleShape"
                    } else {
                        "EllipseShape"
                    };
                    self.perform_cmd(Cmd::with(
                        "libregui:shape",
                        &[("Kind", "string", kind.into())],
                    ));
                } else {
                    self.drawing.begin(if rectangle {
                        "shape-rectangle"
                    } else {
                        "shape-ellipse"
                    });
                }
            }
            Gui::TextBox => {
                if self.kind == DocKind::Text {
                    self.command_with("libregui:textbox", "{}".into());
                } else {
                    self.edit(Edit::Command(".uno:Text".into()));
                    self.drawing.begin_text();
                }
            }
            Gui::Open => self.request(Action::ChooseFile),
            Gui::Save => self.save(),
            Gui::SaveAs => self.save_as(),
            Gui::SaveDocx if self.kind == DocKind::Text => self.save_as_type("docx"),
            Gui::SavePptx if self.kind == DocKind::Slides => self.save_as_type("pptx"),
            Gui::SaveDocx | Gui::SavePptx => {}
            Gui::Close => self.request(Action::CloseDocument),
            Gui::Quit => self.request(Action::CloseWindow),
            Gui::Help => self.help_visible = true,
            Gui::ZoomIn => {
                if self.mode == Mode::Sorter {
                    self.sorter.set_zoom(self.sorter.zoom() * 1.25);
                } else {
                    self.view.zoom_step(true);
                }
            }
            Gui::ZoomOut => {
                if self.mode == Mode::Sorter {
                    self.sorter.set_zoom(self.sorter.zoom() / 1.25);
                } else {
                    self.view.zoom_step(false);
                }
            }
            Gui::Zoom100 => {
                if self.mode == Mode::Sorter {
                    self.sorter.set_zoom(1.0);
                } else {
                    self.view.set_zoom(1.0, self.view.center());
                }
            }
            Gui::FitWidth => {
                if let State::Open((width, _)) = self.state {
                    self.view.fit_width(width);
                }
            }
            Gui::ToggleRibbon => self.ribbon.hidden ^= true,
            Gui::DarkMode => {
                let dark = !self.settings.dark;
                self.settings.change(|settings| settings.dark = dark);
                self.format.dark = dark;
                theme::apply(&self.ctx, self.settings.dark);
            }
            Gui::Ruler => {
                self.ruler_due = Some(self.ctx.input(|i| i.time));
                let ruler = !self.settings.ruler;
                self.settings.change(|settings| settings.ruler = ruler);
                self.format.ruler = ruler;
            }
            Gui::Search => self.palette.focus = true,
            Gui::ShowComments => self.format.comments ^= true,
            Gui::NewWindow => {
                // A new window with a new document of this program's kind.
                let program = self.program();
                if let Some(launch) = self.launcher.as_mut()
                    && let Err(error) = launch(program, &Start::New)
                {
                    let error = error.to_string();
                    self.notice = Some(self.texts.with("new-window-failed", "detail", &error));
                }
            }
            Gui::Options => self.dialog = Some(Dialog::options(&self.settings, 0)),
            Gui::Extensions => self.shared_decks.open_manager(),
            Gui::Author => self.dialog = Some(Dialog::options(&self.settings, 0)),
            // The rest needs a document.
            _ if !open => {}
            Gui::ExportPdf => self.export_pdf_as(),
            Gui::Print => self.print(),
            Gui::PasteContents => {
                if self.mode == Mode::Normal {
                    self.clipboard_query_pending = true;
                    let doc = self.doc;
                    self.send(&Request::ClipboardFormats { doc });
                }
            }
            Gui::Paste | Gui::PastePlain => {
                if gui == Gui::Paste
                    && self.kind == DocKind::Slides
                    && self.object_copied
                    && self.native_clipboard_ready()
                    && system_clipboard() == self.object_clipboard
                {
                    self.edit(Edit::Command(".uno:Paste".into()));
                } else {
                    self.pasting = Some(gui == Gui::PastePlain);
                    self.ctx.send_viewport_cmd(ViewportCommand::RequestPaste);
                }
            }
            Gui::Cut | Gui::Copy
                if self.kind == DocKind::Slides
                    && self.format.object.is_some()
                    && !self.view.cursor_active =>
            {
                self.object_clipboard = system_clipboard();
                self.object_copied = true;
                let name = if gui == Gui::Cut {
                    ".uno:Cut"
                } else {
                    ".uno:Copy"
                };
                self.edit(Edit::Command(name.into()));
            }
            Gui::Cut => self.edit(Edit::Cut),
            Gui::Copy => self.edit(Edit::Copy),
            // As in Word: Find is the pane, Replace and Go To are the window.
            Gui::Find => {
                let navigation = self.navigation.get_or_insert_default();
                navigation.focus = true;
            }
            Gui::RepeatFind => {
                if let Some(command) = self.last_search.clone() {
                    self.perform_cmd(command);
                }
            }
            Gui::Replace => self.show_find(Page::Replace),
            Gui::GoTo => self.show_find(Page::GoTo),
            Gui::TableDialog => {
                self.dialog = Some(if self.kind == DocKind::Slides {
                    Dialog::slide_table()
                } else {
                    Dialog::table()
                });
            }
            Gui::Sidebar => {
                let open = self.settings.sidebar.is_none();
                self.open_deck(open.then_some("properties"));
            }
            Gui::Navigation => match self.navigation {
                Some(_) => self.navigation = None,
                None => self.navigation = Some(Navigation::default()),
            },
            Gui::FontDialog => self.ask_formatting(Kind::Font),
            Gui::ParagraphDialog => self.ask_formatting(Kind::Paragraph),
            Gui::MarginsDialog => self.ask_formatting(Kind::Margins),
            Gui::PaperDialog => self.ask_formatting(Kind::Paper),
            Gui::Link => {
                if self.kind == DocKind::Slides {
                    self.dialog = Some(Dialog::new(Kind::Link, &Info::default()));
                } else {
                    self.ask_formatting(Kind::Link);
                }
            }
            Gui::Bookmark => self.dialog = Some(Dialog::bookmark()),
            Gui::Symbol => self.dialog = Some(Dialog::symbol()),
            Gui::Watermark => self.dialog = Some(Dialog::watermark()),
            Gui::Caption => {
                self.dialog = Some(Dialog::caption(self.format.in_table()));
            }
            Gui::WordCount => self.ask_formatting(Kind::WordCount),
            Gui::OnePage => {
                if let State::Open(size) = self.state {
                    self.view.fit_page(size);
                    self.fitted = true;
                }
            }
            Gui::DateShort => {
                let format = self.texts.get("date-format");
                let values = [("Format", "string", format.into())];
                self.perform_cmd(Cmd::with("libregui:today", &values));
            }
            Gui::Compare => {
                let chosen = rfd::FileDialog::new()
                    .add_filter(self.texts.get("filter-all"), &["*"])
                    .pick_file();
                if let Some(path) = chosen {
                    self.compare(&path);
                }
            }
            Gui::Comment => {
                self.format.comments = true;
                if self.kind == DocKind::Slides {
                    let anchor = self.view.cursor.unwrap_or_else(|| {
                        self.format.object.map_or(
                            Area {
                                x: 0,
                                y: 0,
                                width: 1440,
                                height: 1440,
                            },
                            |object| object.area,
                        )
                    });
                    self.review.start_comment(anchor);
                } else if let Some(cursor) = self.view.cursor {
                    self.review.start_comment(cursor);
                }
            }
            Gui::Language => {
                let status = self.format.value("LanguageStatus");
                let current = status.split(';').next().unwrap_or_default();
                let selection = !self.view.selection.is_empty();
                self.dialog = Some(Dialog::language(current, selection));
            }
            Gui::Accept => self.on_change(".uno:AcceptTrackedChangeToNext"),
            Gui::Reject => self.on_change(".uno:RejectTrackedChangeToNext"),
            Gui::Contents => {
                let title = self.texts.get("contents-title");
                let values = [("Title", "string", title.into())];
                self.perform_cmd(Cmd::with("libregui:contents", &values));
            }
            Gui::Picture => {
                let chosen = rfd::FileDialog::new()
                    .add_filter(self.texts.get("filter-images"), &IMAGE_EXTENSIONS)
                    .add_filter(self.texts.get("filter-all"), &["*"])
                    .pick_file();
                if let Some(path) = chosen {
                    self.insert_image(path);
                }
            }
            Gui::Formula => self.ask_formula(),
            Gui::ShowStart => self.start_show(false, false),
            Gui::ShowHere => self.start_show(true, false),
            Gui::ShowPresenter => self.start_show(true, true),
            Gui::SlideBackgroundAll => {
                let values = [
                    ("Color", "long", self.slide_info.background.into()),
                    ("All", "boolean", true.into()),
                ];
                self.perform_cmd(Cmd::with("libregui:slide-background", &values));
            }
            Gui::SlideReset => {
                let values = [("WhatLayout", "long", self.slide_info.layout.into())];
                self.perform_cmd(Cmd::with(".uno:AssignLayout", &values));
            }
            Gui::ViewNotes => {
                self.flush_notes();
                self.notes_visible ^= true;
                let notes = self.notes_visible;
                self.settings.change(|settings| settings.notes = notes);
            }
            Gui::ViewNotesPage => {
                self.flush_notes();
                self.cancel_drawing();
                if self.mode == Mode::Notes {
                    self.leave_special_view();
                } else {
                    self.leave_special_view();
                    self.mode = Mode::Notes;
                    self.view.invalidate(None, None);
                    self.thumbnails.invalidate(None);
                    self.edit(Edit::Command(".uno:NotesMode".into()));
                }
            }
            Gui::ViewOutline => {
                if self.kind == DocKind::Slides && self.mode == Mode::Normal {
                    let return_focus =
                        self.panes.outline_open && self.focused_pane() == Some("outline");
                    self.panes.outline_open ^= true;
                    self.thumbnails.focused = false;
                    self.ask_pane(PaneKind::Outline, true);
                    if return_focus {
                        self.focus_document_pane();
                    }
                }
            }
            Gui::SelectionPane => {
                if self.kind == DocKind::Slides && self.mode == Mode::Normal {
                    let return_focus =
                        self.panes.objects_open && self.focused_pane() == Some("selection");
                    self.panes.objects_open ^= true;
                    self.ask_pane(PaneKind::Objects, true);
                    if return_focus {
                        self.focus_document_pane();
                    }
                }
            }
            Gui::ViewNormal | Gui::MasterClose => self.leave_special_view(),
            Gui::ViewSorter => {
                self.cancel_drawing();
                self.thumbnails.focused = false;
                self.leave_special_view();
                self.mode = Mode::Sorter;
                self.ask_show_info();
                self.view.invalidate(None, None);
                self.thumbnails.invalidate(None);
            }
            Gui::ViewMaster => {
                self.flush_notes();
                self.cancel_drawing();
                self.thumbnails.focused = false;
                self.sorter.focused = false;
                self.leave_special_view();
                self.mode = Mode::Master;
                self.ask_show_info();
                self.view.invalidate(None, None);
                self.thumbnails.invalidate(None);
                self.edit(Edit::Command(".uno:SlideMasterPage".into()));
            }
            Gui::AnimationPane => {
                if self.mode == Mode::Normal {
                    let open = !self.deck_is("animation");
                    self.open_deck(open.then_some("animation"));
                }
            }
            Gui::AnimationTiming => {
                if self.helper_missing || self.slide_info.effects.is_empty() {
                    return;
                }
                self.animation_selected = self
                    .animation_selected
                    .min(self.slide_info.effects.len() - 1);
                if let Some(effect) = self
                    .slide_info
                    .effects
                    .get(self.animation_selected)
                    .cloned()
                {
                    self.dialog = Some(Dialog::animation_timing(self.animation_selected, &effect));
                }
            }
            Gui::AnimationEarlier | Gui::AnimationLater => {
                if self.slide_info.effects.is_empty() {
                    return;
                }
                self.animation_selected = self
                    .animation_selected
                    .min(self.slide_info.effects.len() - 1);
                let earlier = gui == Gui::AnimationEarlier;
                if earlier && self.animation_selected == 0
                    || !earlier && self.animation_selected + 1 >= self.slide_info.effects.len()
                {
                    return;
                }
                let values = [
                    ("Index", "long", self.animation_selected.into()),
                    ("Earlier", "boolean", earlier.into()),
                ];
                self.perform_cmd(Cmd::with("libregui:order-effect", &values));
            }
            Gui::AnimationNone => {
                self.perform_cmd(Cmd::with("libregui:remove-selected-effects", &[]));
            }
            Gui::TransitionTiming => {
                if !self.helper_missing {
                    self.dialog = Some(Dialog::slide_timing(&self.slide_info));
                }
            }
            Gui::TransitionAll => {
                let info = &self.slide_info;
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
                    self.dialog = Some(Dialog::slide_footer(&self.slide_info));
                }
            }
            Gui::ObjectSize => {
                if let Some(object) = self.format.object {
                    self.dialog = Some(Dialog::place(object));
                }
            }
        }
    }

    fn continue_show_after_view(&mut self) {
        if self.show_view_resized
            && self.show_view_context
            && let Some((here, presenter)) = self.show_after_view.take()
        {
            self.start_show(here, presenter);
        }
    }

    fn start_show(&mut self, here: bool, presenter: bool) {
        self.flush_notes();
        self.cancel_drawing();
        if self.kind != DocKind::Slides {
            return;
        }
        if self.helper_missing {
            self.notice = Some(self.texts.get("helper-missing"));
            return;
        }
        if self.slides.is_empty() {
            // Do not start an empty show while the first metadata is pending.
            self.slide_info_due = Some(self.ctx.input(|input| input.time));
            return;
        }
        if matches!(self.mode, Mode::Master | Mode::Notes) {
            self.show_after_view = Some((here, presenter));
            self.show_view_resized = false;
            self.show_view_context = false;
            self.leave_special_view();
            return;
        }
        let State::Open(size) = self.state else {
            return;
        };
        self.ask_show_info();
        let start = if here {
            self.thumbnails.current
        } else {
            self.slides
                .iter()
                .position(|slide| slide.visible)
                .unwrap_or(0) as u32
        };
        self.show = Some(ShowView::new(
            &self.slides,
            &self.show_info,
            size,
            start,
            presenter,
        ));
    }

    fn show_viewports(&mut self, ui: &mut egui::Ui) {
        if self.show.is_none() {
            return;
        }
        let warn = self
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
        let Some(show) = self.show.as_mut() else {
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
            self.show = None;
            if self.restart_after_show {
                self.restart_after_show = false;
                self.engine_lost();
                // start() cleared this for the new load; restore it afterwards
                // so Opened can select the slide on which the show ended.
                self.resume_part = return_to;
            } else if let Some(part) = return_to {
                self.edit(Edit::ShowSlide(part));
            }
        }
    }

    fn at_change(&self) -> bool {
        // The state is exact but late, the position early but rough.
        self.format.value("AcceptTrackedChange") == "enabled"
            || self.view.cursor.is_some_and(|c| self.review.at_change(c))
    }

    /// As Word: with no change at the cursor, go to the next one.
    fn on_change(&mut self, command: &str) {
        let command = if self.at_change() {
            command
        } else {
            ".uno:NextTrackedChange"
        };
        self.edit(Edit::Command(command.to_owned()));
    }

    fn show_find(&mut self, page: Page) {
        match &mut self.find {
            Some(find) => find.show_page(page),
            None => {
                // What the pane was searching for comes along.
                let pane = self.navigation.as_ref();
                let query = pane.map_or_else(Query::default, |n| n.query.clone());
                self.find = Some(Find::new(page, query));
            }
        }
    }

    /// What the Options dialog was left with.
    fn apply_settings(&mut self, chosen: Settings) {
        let old = std::mem::replace(&mut self.settings, chosen);
        self.settings.save();
        if old.dark != self.settings.dark {
            theme::apply(&self.ctx, self.settings.dark);
        }
        self.format.dark = self.settings.dark;
        self.format.ruler = self.settings.ruler;
        if self.settings.ruler && !old.ruler {
            self.ruler_due = Some(self.ctx.input(|i| i.time));
        }
        if old.author != self.settings.author {
            let name = self.settings.author.clone();
            self.send(&Request::Author { name });
        }
        if old.language != self.settings.language {
            self.texts = Texts::in_language(&self.settings.language, &self.locale);
            self.shortcuts = commands::shortcuts(&self.texts, self.kind);
            self.ribbon.forget_widths();
            // Holds a message in the old language.
            self.notice = None;
        }
    }

    /// The access keys on screen.
    pub fn key_tips(&self) -> Vec<String> {
        self.tips.letters()
    }

    pub fn comments(&self) -> &[Comment] {
        &self.review.comments
    }

    /// The number of tracked changes.
    pub fn change_count(&self) -> usize {
        self.review.changes.len()
    }

    fn ask_formatting(&mut self, kind: Kind) {
        self.wanted = Some(kind);
        let doc = self.doc;
        self.send(&Request::Query { doc });
    }

    pub fn insert_image(&mut self, path: PathBuf) {
        let path = std::path::absolute(&path).unwrap_or(path);
        self.edit(Edit::InsertImage(path));
    }

    /// Shows how the document differs from another version, as changes.
    pub fn compare(&mut self, other: &Path) {
        let Ok(path) = std::path::absolute(other) else {
            return;
        };
        let Ok(url) = url::Url::from_file_path(&path) else {
            return;
        };
        let values = [("URL", "string", url.as_str().into())];
        self.perform_cmd(Cmd::with(".uno:CompareDocuments", &values));
        self.mark_changed();
    }

    fn export_pdf_as(&mut self) {
        let name = self.name();
        let stem = Path::new(&name).file_stem().unwrap_or_default();
        let chosen = rfd::FileDialog::new()
            .set_file_name(format!("{}.pdf", stem.to_string_lossy()))
            .add_filter(self.texts.get("filter-pdf"), &["pdf"])
            .save_file();
        if let Some(path) = chosen {
            self.export_pdf(path);
        }
    }

    pub fn export_pdf(&mut self, path: PathBuf) {
        if matches!(self.state, State::Open(_)) {
            let path = std::path::absolute(&path).unwrap_or(path);
            self.notice = None;
            let doc = self.doc;
            self.send(&Request::Export { doc, path });
        }
    }

    /// As the specification has it: a PDF, handed to the system to print.
    fn print(&mut self) {
        // One directory for each window: two of them may print "Untitled".
        let directory = engine_host::app_dir()
            .join("print")
            .join(std::process::id().to_string());
        if std::fs::create_dir_all(&directory).is_err() {
            return;
        }
        let name = self.name();
        let stem = Path::new(&name).file_stem().unwrap_or_default();
        let file = directory.join(format!("{}.pdf", stem.to_string_lossy()));
        self.printing = Some(file.clone());
        self.export_pdf(file);
    }

    fn exported(&mut self, path: PathBuf, error: Option<String>) {
        let printing = self.printing.take().is_some_and(|wanted| wanted == path);
        self.notice = match error {
            Some(error) => Some(self.texts.with("export-failed", "detail", &error)),
            None if printing => {
                open_with_system(&path);
                None
            }
            None => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                Some(self.texts.with("exported", "name", &name))
            }
        };
    }

    /// Questions that need an answer before work goes on.
    fn dialogs(&mut self, ctx: &egui::Context) {
        if self.help_visible {
            let title = self.texts.get("help-title");
            let body = self.texts.get("help-body");
            let close_text = self.texts.get("close-notice");
            let mut open = true;
            let mut close = false;
            egui::Window::new(title)
                .open(&mut open)
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label(body);
                    ui.separator();
                    if ui.button(close_text).clicked() {
                        close = true;
                    }
                });
            let escape =
                ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            if !open || close || escape {
                self.help_visible = false;
            }
        } else if let Some(mut dialog) = self.design_dialog.take() {
            match dialog.show(ctx, &self.texts) {
                None => self.design_dialog = Some(dialog),
                Some(DesignEvent::Close) => {}
                Some(DesignEvent::Open(name)) => self.request(Action::NewDesign(name)),
            }
        } else if let Some(mut dialog) = self.formula_dialog.take() {
            match dialog.show(ctx, &self.texts) {
                None => self.formula_dialog = Some(dialog),
                Some(FormulaEvent::Close) => self.formula_query_pending = false,
                Some(FormulaEvent::Submit { id, source }) => {
                    self.formula_dialog = Some(dialog);
                    self.send(&Request::Formula {
                        doc: self.doc,
                        id,
                        source,
                    });
                }
            }
        } else if let Some(mut dialog) = self.dialog.take() {
            let mut out = Vec::new();
            if dialog.show(ctx, &self.texts, &self.format.fonts, &mut out) {
                self.dialog = Some(dialog);
            }
            for cmd in out {
                self.perform_cmd(cmd);
            }
        } else if let Some(action) = self.confirm.clone() {
            // Word's question, with its three answers.
            let name = self.name();
            let text = self.texts.with("unsaved-text", "name", &name);
            let mut shape = Shape::new(self.texts.get("unsaved-title"), 420.0);
            shape.ok = Some(self.texts.get("unsaved-save"));
            shape.ok_enabled = matches!(self.state, State::Open(_));
            shape.enter_ok = shape.ok_enabled;
            shape.second = Some(self.texts.get("unsaved-discard"));
            if let Some(answer) = self.ask(ctx, "unsaved", shape, &text) {
                self.confirm = None;
                match answer {
                    Answer::Ok if matches!(self.state, State::Open(_)) => {
                        self.after_save = Some(action);
                        self.save();
                    }
                    Answer::Ok => {
                        // A disabled Save cannot submit this branch; keep the
                        // question safe if another input path ever produces it.
                        self.confirm = Some(action);
                    }
                    Answer::Extra => {
                        self.document.modified = false;
                        self.document.unsaved = false;
                        self.perform(action);
                    }
                    Answer::Cancel => {}
                }
            }
        } else if let Some(path) = self.overwrite.clone() {
            let name = self.name();
            let text = self.texts.with("changed-text", "name", &name);
            let mut shape = Shape::new(self.texts.get("changed-title"), 440.0);
            // Enter takes the way that loses nothing.
            shape.ok = Some(self.texts.get("save-as"));
            shape.second = Some(self.texts.get("changed-overwrite"));
            if let Some(answer) = self.ask(ctx, "overwrite", shape, &text) {
                self.overwrite = None;
                match answer {
                    Answer::Ok => self.save_as(),
                    Answer::Extra => {
                        self.seen = stamp(&path);
                        self.save_to(path);
                    }
                    Answer::Cancel => self.after_save = None,
                }
            }
        } else if let Some(orphan) = self.orphans.first().cloned() {
            let name = orphan.original.as_deref().and_then(Path::file_name);
            let name = name.map_or_else(
                || self.texts.get("untitled"),
                |n| n.to_string_lossy().into_owned(),
            );
            let mut text = self.texts.with("recovery-text", "name", &name);
            if self.orphans.len() > 1 {
                let more = (self.orphans.len() - 1).to_string();
                text.push_str("\n\n");
                text.push_str(&self.texts.with("recovery-more", "count", &more));
            }
            let mut shape = Shape::new(self.texts.get("recovery-title"), 440.0);
            shape.ok = Some(self.texts.get("recovery-restore"));
            shape.second = Some(self.texts.get("recovery-discard"));
            shape.cancel = Some(self.texts.get("recovery-later"));
            match self.ask(ctx, "recovery", shape, &text) {
                Some(Answer::Ok) => {
                    // One window shows one document: restoring the next would
                    // drop this one's backup. The others come at the next
                    // start.
                    self.orphans.clear();
                    let source = Source::File(orphan.file.clone());
                    let backed_up = stamp(&orphan.file);
                    self.load(source, orphan.original.clone());
                    // Written after the backup: not what we would replace.
                    if self.seen.zip(backed_up).is_some_and(|(s, b)| s.0 > b.0) {
                        self.seen = None;
                    }
                    self.document.unsaved = true;
                    self.recovered = Some(orphan);
                }
                Some(Answer::Extra) => {
                    orphan.remove();
                    self.orphans.remove(0);
                    // The next one is a new question.
                    self.question = None;
                }
                // Stays on disk and is offered again next time.
                Some(Answer::Cancel) => self.orphans.clear(),
                None => {}
            }
        }
    }

    /// One of the questions that have no fields, with OK as the default.
    fn ask(
        &mut self,
        ctx: &egui::Context,
        which: &'static str,
        mut shape: Shape,
        text: &str,
    ) -> Option<Answer> {
        let fresh = self.question.replace(which) != Some(which);
        shape.focus_ok = true;
        let answer = dialogs::modal(ctx, &self.texts, shape, fresh, |ui| {
            ui.label(text);
        });
        if answer.is_some() {
            self.question = None;
        }
        answer
    }

    /// A question waits for an answer.
    fn is_busy(&self) -> bool {
        self.confirm.is_some()
            || self.overwrite.is_some()
            || self.dialog.is_some()
            || self.design_dialog.is_some()
            || self.formula_dialog.is_some()
            || self.formula_query_pending
            || self.help_visible
            // A show and its presenter own the keyboard, not the editor behind
            // them. This also prevents duplicate input in embedded viewports.
            || self.show.is_some()
            // Keys typed before the dialog is there are not for the document.
            || self.wanted.is_some()
            || self.clipboard_query_pending
            || self.paste_contents_pending
            || !self.orphans.is_empty()
            || self.shared_decks.busy()
    }

    fn access_keys(&mut self, ctx: &egui::Context) {
        let was = self.tips.level();
        let chosen = self.tips.input(ctx);
        // The File menu goes with its letters.
        if was == Level::File && self.tips.level() != Level::File {
            egui::Popup::close_all(ctx);
        }
        match chosen {
            Some(Act::Tab(tab)) => {
                self.ribbon.tab = tab;
                self.ribbon.hidden = false;
            }
            Some(Act::File(menu) | Act::Open(menu)) => egui::Popup::open_id(ctx, menu),
            Some(Act::Run(command)) => self.run_command(command),
            None => {}
        }
    }

    /// Reads the formatting for the ruler once the cursor has settled.
    fn refresh_ruler(&mut self) {
        let Some(due) = self.ruler_due else { return };
        if !self.settings.ruler || !matches!(self.state, State::Open(_)) {
            return;
        }
        let time = self.ctx.input(|i| i.time);
        if time < due {
            let wait = Duration::from_secs_f64(due - time);
            self.ctx.request_repaint_after(wait);
            return;
        }
        self.ruler_due = None;
        if self.kind == DocKind::Slides {
            return;
        }
        let doc = self.doc;
        self.send(&Request::Query { doc });
    }

    /// The bar with the most used formatting, above what the mouse selected.
    fn mini_toolbar(&mut self, ctx: &egui::Context, out: &mut Vec<Cmd>) {
        let Some(at) = self.view.selected_at else {
            return;
        };
        let typing = ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Text(_) | egui::Event::Key { pressed: true, .. }
                )
            })
        });
        if typing {
            self.view.selected_at = None;
        }
        let off = !self.settings.mini_toolbar || self.is_busy();
        if typing || off || self.view.selection.is_empty() {
            return;
        }
        egui::Area::new(egui::Id::unique("mini-toolbar"))
            .order(egui::Order::Foreground)
            .fixed_pos(at - egui::vec2(20.0, 90.0))
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    self.ribbon.mini(
                        ui,
                        &self.texts,
                        &self.format,
                        self.kind,
                        &mut self.tips,
                        out,
                    );
                });
            });
    }

    /// Draws the whole editor into `ui`.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        icons::set_menu_icons(ui.ctx(), self.settings.context_icons);
        let ctx = ui.ctx().clone();
        self.receive();
        self.poll_slide_info();
        self.poll_panes();

        let close_requested = ctx.input(|i| i.viewport().close_requested());
        if close_requested {
            self.flush_notes();
        }
        if close_requested && !self.closing && self.is_modified() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.confirm = Some(Action::CloseWindow);
        }
        let focus = ctx.memory(|memory| memory.focused());
        let context_menu = self.kind == DocKind::Slides
            && !self.is_busy()
            && ctx.input_mut(|input| consume_exact(input, egui::Modifiers::SHIFT, egui::Key::F10));
        let thumbnail_menu = context_menu
            && self.mode == Mode::Normal
            && self.thumbnails.focused
            && focus == self.thumbnails.focused_id;
        let sorter_menu = context_menu
            && self.mode == Mode::Sorter
            && self.sorter.focused
            && focus == self.sorter.focused_id;
        let document_menu = context_menu
            && !thumbnail_menu
            && !sorter_menu
            && self.mode == Mode::Normal
            && (self.view_focused || focus.is_none());
        if !self.is_busy() {
            self.access_keys(&ctx);
            self.switch_pane(&ctx);
            let dropped =
                ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
            if let Some(path) = dropped {
                self.open(path);
            }
            self.shortcuts(&ctx);
        }

        let mut out = Vec::new();
        let open = matches!(self.state, State::Open(_));
        if open && !self.is_busy() {
            self.slide_keys(&ctx);
        }
        self.format.cursor = if self.kind == DocKind::Slides {
            self.view.cursor_active
        } else {
            self.view.cursor.is_some()
        };
        self.format.effect_count = self.slide_info.effects.len();
        self.format.effect_selected = self.animation_selected;
        self.format.states.insert(
            "SlideBackground".into(),
            self.slide_info.background.to_string(),
        );
        let name = self.name();
        let status = self.texts.get(if self.is_read_only() {
            "read-only"
        } else if self.is_modified() {
            "unsaved"
        } else {
            "saved"
        });
        self.format.outline_pane = self.panes.outline_open;
        self.format.selection_pane = self.panes.objects_open;
        self.format.sidebar = self.settings.sidebar.is_some();
        egui::Panel::top("title").show(ui, |ui| {
            let document = open.then_some((name.as_str(), status.as_str()));
            panels::title(
                ui,
                &self.texts,
                &self.format,
                self.kind,
                document,
                &self.settings.quick,
                &mut self.palette,
                &mut out,
            );
        });
        egui::Panel::top("ribbon").show(ui, |ui| {
            let recent = &self.recent.files;
            self.ribbon.tabs(
                ui,
                &self.texts,
                &self.format,
                self.kind,
                recent,
                &mut self.tips,
                &mut out,
            );
            ui.add_enabled_ui(open, |ui| {
                self.ribbon.show_with_slide(
                    ui,
                    &self.texts,
                    &self.format,
                    self.kind,
                    &self.slide_info,
                    self.helper_missing,
                    &mut self.tips,
                    &mut out,
                );
            });
        });
        if let Some(notice) = self.notice.clone() {
            egui::Panel::top("notice").show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(ui.visuals().warn_fg_color, notice);
                    if ui.button(self.texts.get("close-notice")).clicked() {
                        self.notice = None;
                    }
                });
            });
        }
        if open && self.kind == DocKind::Slides && self.notes_visible && self.mode == Mode::Normal {
            let mut events = Vec::new();
            notes::show(ui, &mut self.notes, &self.texts, |event| {
                events.push(event);
            });
            for event in events {
                match event {
                    notes::NotesEvent::TextChanged => self.mark_changed(),
                    notes::NotesEvent::Flush(flush) => self.send_notes_flush(flush),
                }
            }
        }
        if open {
            egui::Panel::bottom("status").show(ui, |ui| {
                let mut zoom = if self.mode == Mode::Sorter {
                    self.sorter.zoom()
                } else {
                    self.view.zoom
                };
                let slides = (self.kind == DocKind::Slides)
                    .then_some((self.thumbnails.current, self.slides.len()));
                panels::status(
                    ui,
                    &self.texts,
                    &self.format,
                    slides,
                    self.helper_missing,
                    &mut zoom,
                    &mut out,
                );
                if self.mode == Mode::Sorter {
                    self.sorter.set_zoom(zoom);
                } else {
                    self.view.set_zoom(zoom, self.view.center());
                }
            });
        }
        if open {
            self.sidebar(ui, &mut out);
            if !self.helper_missing {
                self.show_sidebar_windows();
            }
        }
        if open
            && self.kind == DocKind::Slides
            && self.mode == Mode::Normal
            && self.panes.objects_open
        {
            let return_focus = self.focused_pane() == Some("selection");
            let mut events = Vec::new();
            let panes = &mut self.panes;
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
            if return_focus && !self.panes.objects_open {
                self.focus_document_pane();
            }
        }
        if let Some(navigation) = &mut self.navigation {
            let mut keep = true;
            egui::Panel::left("navigation")
                .default_size(240.0)
                .show(ui, |ui| keep = navigation.show(ui, &self.texts, &mut out));
            if !keep {
                self.navigation = None;
            }
        }
        if open && self.kind == DocKind::Slides && self.mode == Mode::Master {
            let mut chosen = None;
            egui::Panel::left("masters")
                .default_size(190.0)
                .show(ui, |ui| {
                    ui.strong(self.texts.get("tab-slide-master"));
                    ui.separator();
                    for (part, name) in self.masters.iter().enumerate() {
                        let response = ui.selectable_label(self.current_master == *name, name);
                        if part == 0 || self.current_master == *name {
                            self.master_focus_id = Some(response.id);
                        }
                        if response.clicked() {
                            chosen = Some((part as u32, name.clone()));
                        }
                    }
                });
            if let Some((part, name)) = chosen {
                self.current_master = name;
                self.view.set_part(part);
                self.view.invalidate(None, None);
                self.edit(Edit::ShowSlide(part));
                self.ask_show_info();
            }
        }
        if let State::Open(size) = self.state
            && self.kind == DocKind::Slides
            && self.mode == Mode::Normal
        {
            if self.panes.outline_open {
                let return_focus = self.focused_pane() == Some("outline");
                let mut events = Vec::new();
                let panes = &mut self.panes;
                slide_panes::outline_panel(
                    ui,
                    &self.texts,
                    &panes.outline,
                    self.thumbnails.current,
                    &mut panes.outline_open,
                    &mut panes.outline_focus_id,
                    &mut events,
                );
                for event in events {
                    self.pane_event(event);
                }
                if return_focus && !self.panes.outline_open {
                    self.focus_document_pane();
                }
            } else {
                let mut chosen = Vec::new();
                egui::Panel::left("thumbnails")
                    .default_size(190.0)
                    .show(ui, |ui| {
                        self.thumbnails.show(
                            ui,
                            &self.texts,
                            &self.slides,
                            size,
                            self.slide_info.background,
                            self.doc,
                            self.engine.as_mut(),
                            &mut chosen,
                            &mut out,
                            thumbnail_menu,
                        );
                    });
                for edit in chosen {
                    self.edit(edit);
                }
            }
        }
        if open
            && self.settings.ruler
            && (self.kind == DocKind::Text
                || self.kind == DocKind::Slides && self.mode == Mode::Normal)
        {
            egui::Panel::top("ruler").show(ui, |ui| {
                let (left, scale) = (self.view.left_edge, self.view.scale());
                self.ruler.show(ui, &self.texts, left, scale, &mut out);
            });
        }
        let mut edits = Vec::new();
        let mut beside_out = Vec::new();
        let at_change = self.at_change();
        // Asked now: closing a dialog must not let the same click through.
        let busy_now = self.is_busy();
        let mut focused = false;
        // Of the last frame: Escape in a field already takes the focus away.
        let typed_elsewhere = !self.view_focused;
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show(ui, |ui| match &self.state {
                State::Empty => {
                    ui.centered_and_justified(|ui| {
                        ui.label(self.texts.get("open-hint"));
                    });
                }
                State::Loading => {
                    ui.centered_and_justified(|ui| ui.spinner());
                }
                State::Failed(message) => {
                    ui.centered_and_justified(|ui| {
                        ui.colored_label(ui.visuals().error_fg_color, message);
                    });
                }
                &State::Open(size) => {
                    if self.mode == Mode::Sorter {
                        let actions = self.sorter.paint(
                            ui,
                            sorter::PaintInput {
                                texts: &self.texts,
                                slides: &self.slides,
                                infos: &self.show_info,
                                size,
                                thumbnails: &mut self.thumbnails,
                                context_menu: sorter_menu,
                            },
                        );
                        for action in actions {
                            match action {
                                sorter::Action::Open(part) => {
                                    self.mode = Mode::Normal;
                                    self.sorter.focused = false;
                                    self.edit(Edit::ShowSlide(part));
                                }
                                sorter::Action::Select(part) => {
                                    self.edit(Edit::ShowSlide(part));
                                }
                                sorter::Action::SelectSlides(parts) => {
                                    self.edit(Edit::SelectSlides(parts));
                                }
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
                        return;
                    }
                    let Some(engine) = &mut self.engine else {
                        return;
                    };
                    self.view.pinch(ui);
                    let document = (self.doc, size);
                    let (texts, format) = (&self.texts, &self.format);
                    let kind = self.kind;
                    let effects = if self.settings.sidebar.as_deref() == Some("animation")
                        && self.mode == Mode::Normal
                    {
                        self.slide_info.effects.as_slice()
                    } else {
                        &[]
                    };
                    let spelling = &self.spelling;
                    let menu = |ui: &mut egui::Ui| {
                        panels::context_menu(
                            ui, texts, format, kind, spelling, at_change, &mut out,
                        );
                    };
                    let beside = Beside {
                        review: &mut self.review,
                        comments: self.format.comments,
                        texts,
                        out: &mut beside_out,
                    };
                    let fit_initial = self.kind == DocKind::Slides && !self.fitted;
                    let (mouse, keyboard) = self.view.show(
                        ui,
                        document,
                        self.kind,
                        effects,
                        &mut self.drawing,
                        engine,
                        !busy_now,
                        fit_initial,
                        document_menu,
                        beside,
                        menu,
                    );
                    self.fitted |= fit_initial;
                    focused = keyboard;
                    if mouse.iter().any(|edit| {
                        matches!(
                            edit,
                            Edit::Mouse {
                                kind: protocol::MouseKind::Down,
                                ..
                            }
                        )
                    }) {
                        self.thumbnails.focused = false;
                    }
                    if !busy_now {
                        edits = mouse;
                        self.complete_drawing();
                    } else {
                        self.cancel_drawing();
                    }
                    // A paste asked for by a button counts without the focus.
                    if focused || self.pasting.is_some() {
                        let (events, held) = ui.input(|i| (i.events.clone(), i.modifiers));
                        let format_keys = held.command && held.shift;
                        let mut native_ready =
                            self.native_clipboard_ready() && !edits.iter().any(is_copy);
                        for event in events {
                            if let egui::Event::Key {
                                key,
                                pressed: false,
                                modifiers,
                                ..
                            } = event
                                && modifiers.command
                                && modifiers.shift
                                && focused
                            {
                                match key {
                                    egui::Key::C => out.push(Cmd::id("copy-format")),
                                    egui::Key::V => out.push(Cmd::id("paste-format")),
                                    _ => {}
                                }
                            } else if format_keys
                                && matches!(event, egui::Event::Copy | egui::Event::Paste(_))
                            {
                                // Ctrl+Shift+C and V are not copy and paste.
                            } else if let egui::Event::Paste(text) = &event
                                && self.pasting.take() == Some(true)
                            {
                                edits.push(Edit::Paste(text.clone()));
                            } else if focused || matches!(event, egui::Event::Paste(_)) {
                                let translated = translate_clipboard_event(
                                    &mut self.translator,
                                    &event,
                                    &mut native_ready,
                                );
                                edits.extend(translated);
                            }
                        }
                    }
                }
            });
        self.view_focused = focused;
        self.mini_toolbar(&ctx, &mut beside_out);
        if let Some(find) = &mut self.find
            && !find.show(&ctx, &self.texts, typed_elsewhere, &mut beside_out)
        {
            self.find = None;
        }
        self.refresh_ruler();
        for cmd in out.into_iter().chain(beside_out) {
            self.perform_cmd(cmd);
        }
        for edit in edits {
            self.edit(edit);
        }
        self.tips.paint(&ctx);
        self.back_up();
        self.dialogs(&ctx);
        self.show_viewports(ui);

        let program = self.texts.get(self.program().text_key());
        let title = if matches!(self.state, State::Empty) {
            program
        } else {
            let mark = if self.is_modified() { "* " } else { "" };
            format!("{mark}{} – {program}", self.name())
        };
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }
}

/// The current system text, if the clipboard can be read on this platform.
fn system_clipboard() -> Option<String> {
    arboard::Clipboard::new()
        .ok()
        .and_then(|mut clipboard| clipboard.get_text().ok())
}

/// Shows a file in the program the system has for it.
pub fn open_with_system(path: &Path) {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(e) = std::process::Command::new(program).arg(path).spawn() {
        eprintln!("{}: {e}", path.display());
    }
}

impl eframe::App for Editor {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_engine() -> EngineProgram {
        EngineProgram {
            path: PathBuf::new(),
            ignore_display_scaling: false,
        }
    }

    fn copy_editor(name: &str) -> Editor {
        let ctx = egui::Context::default();
        let backups =
            std::env::temp_dir().join(format!("libregui-copy-{name}-{}", std::process::id()));
        let mut editor = Editor::new(
            &ctx,
            DocKind::Slides,
            test_engine(),
            Texts::new("en"),
            backups,
        );
        editor.state = State::Open((100, 100));
        editor
    }

    #[test]
    fn tab_marks_a_presentation_only_when_it_types() {
        let mut editor = copy_editor("tab");
        let tab = Edit::Key {
            character: 9,
            code: 1282,
        };
        editor.edit(tab.clone());
        assert!(!editor.is_modified(), "Tab selects the next object");
        editor.view.cursor_active = true;
        editor.edit(tab);
        assert!(editor.is_modified(), "Tab types into a text");
    }

    fn copy_finished(
        editor: &mut Editor,
        prior_modified: Option<bool>,
        dispatched: bool,
        error: Option<String>,
    ) {
        let doc = editor.doc;
        editor.handle(Reply::CopyFinished {
            doc,
            prior_modified,
            dispatched,
            error,
            text: None,
        });
    }

    #[test]
    fn copy_completion_uses_prior_state_and_preserves_reply_order() {
        let mut editor = copy_editor("ordered");
        editor.edit(Edit::Copy);
        editor.edit(Edit::Command(".uno:Copy".into()));
        assert_eq!(editor.copy_guards.len(), 2);
        copy_finished(&mut editor, Some(false), true, None);
        assert_eq!(editor.copy_guards.len(), 1);
        assert!(!editor.is_modified());
        copy_finished(&mut editor, Some(false), true, None);
        assert!(editor.copy_guards.is_empty());
        assert!(!editor.is_modified());

        editor.mark_changed();
        editor.edit(Edit::Copy);
        copy_finished(&mut editor, Some(true), true, None);
        assert!(editor.is_modified());
    }

    #[test]
    fn newer_edits_and_unrelated_status_survive_copy_completion() {
        let mut editor = copy_editor("newer");
        editor.edit(Edit::Copy);
        editor.edit(Edit::Commit("new".into()));
        let doc = editor.doc;
        editor.handle(Reply::Modified {
            doc,
            modified: false,
        });
        copy_finished(&mut editor, Some(false), true, None);
        assert!(editor.is_modified());

        let mut editor = copy_editor("unrelated");
        editor.edit(Edit::Copy);
        let doc = editor.doc;
        editor.handle(Reply::Modified {
            doc,
            modified: true,
        });
        copy_finished(&mut editor, Some(false), true, None);
        assert!(
            editor.is_modified(),
            "a non-Copy mutation must not be overwritten by prior state"
        );
    }

    #[test]
    fn copy_errors_are_conservative_only_after_dispatch() {
        let mut editor = copy_editor("errors");
        editor.edit(Edit::Copy);
        copy_finished(&mut editor, None, false, Some("before dispatch".into()));
        assert!(!editor.is_modified());
        assert!(editor.copy_guards.is_empty());

        editor.edit(Edit::Copy);
        copy_finished(
            &mut editor,
            Some(false),
            true,
            Some("after dispatch".into()),
        );
        assert!(editor.is_modified());
        assert!(editor.copy_guards.is_empty());

        let mut editor = copy_editor("error-newer");
        editor.edit(Edit::Copy);
        editor.edit(Edit::Commit("new".into()));
        let doc = editor.doc;
        editor.handle(Reply::Modified {
            doc,
            modified: false,
        });
        copy_finished(&mut editor, None, false, Some("before dispatch".into()));
        assert!(
            editor.is_modified(),
            "a pre-dispatch Copy error must not erase a newer edit"
        );

        let mut editor = copy_editor("clipboard-error");
        editor.translator.copied("A");
        editor.object_copied = true;
        editor.object_clipboard = Some("A".into());
        editor.edit(Edit::Copy);
        copy_finished(
            &mut editor,
            Some(false),
            true,
            Some("after dispatch".into()),
        );
        let pasted = editor.translator.translate(&egui::Event::Paste("A".into()));
        assert_eq!(
            pasted,
            Some(Edit::Paste("A".into())),
            "A -> failed B -> Paste(A) must not become native Paste(B)"
        );
        assert!(!editor.object_copied);
        assert!(editor.object_clipboard.is_none());
    }

    #[test]
    fn repeated_copy_clipboard_error_is_generation_aware() {
        let mut editor = copy_editor("repeat-queued");
        editor.object_copied = true;
        editor.object_clipboard = Some("A".into());
        editor.edit(Edit::Command(".uno:Copy".into()));
        editor.object_clipboard = Some("B".into());
        editor.edit(Edit::Command(".uno:Copy".into()));
        copy_finished(&mut editor, Some(false), true, Some("first failed".into()));
        assert!(
            editor.object_copied && editor.object_clipboard.as_deref() == Some("B"),
            "an earlier error must not invalidate a later queued object Copy"
        );
        copy_finished(&mut editor, Some(false), true, None);
        assert!(editor.object_copied && editor.object_clipboard.as_deref() == Some("B"));

        let mut editor = copy_editor("repeat-later");
        editor.object_copied = true;
        editor.object_clipboard = Some("A".into());
        editor.edit(Edit::Command(".uno:Copy".into()));
        copy_finished(&mut editor, Some(false), true, Some("first failed".into()));
        assert!(!editor.object_copied);
        editor.object_copied = true;
        editor.object_clipboard = Some("B".into());
        editor.edit(Edit::Command(".uno:Copy".into()));
        copy_finished(&mut editor, Some(false), true, None);
        assert!(
            editor.object_copied && editor.object_clipboard.as_deref() == Some("B"),
            "a later successful object Copy re-arms its optimistic state"
        );

        let mut editor = copy_editor("repeat-unresolved");
        editor.translator.copied("A");
        editor.object_copied = true;
        editor.edit(Edit::Command(".uno:Copy".into()));
        editor.edit(Edit::Command(".uno:Copy".into()));
        copy_finished(&mut editor, Some(false), true, Some("first failed".into()));
        copy_finished(
            &mut editor,
            None,
            false,
            Some("second did not dispatch".into()),
        );
        let pasted = editor.translator.translate(&egui::Event::Paste("A".into()));
        assert_eq!(pasted, Some(Edit::Paste("A".into())));
        assert!(!editor.object_copied);
    }

    #[test]
    fn duplicate_guard_tracks_atomic_completion() {
        let area = Area {
            x: 300,
            y: 300,
            width: 100,
            height: 100,
        };
        let mut editor = copy_editor("duplicate-success");
        editor.edit(Edit::Duplicate(area));
        assert!(editor.copy_guards[0].duplicate);
        assert!(editor.is_modified(), "a pending duplicate protects close");
        assert!(
            !editor.is_backed_up(),
            "an unacknowledged atomic mutation is never considered backed up"
        );
        editor.save_to(PathBuf::from("duplicate.odp"));
        assert!(editor.saving, "Save is ordered by the engine, not deferred");
        copy_finished(&mut editor, Some(false), true, None);
        assert!(editor.copy_guards.is_empty());
        assert!(editor.is_modified(), "atomic success marks the new content");

        let mut editor = copy_editor("duplicate-error");
        editor.edit(Edit::Duplicate(area));
        copy_finished(
            &mut editor,
            Some(false),
            false,
            Some("before dispatch".into()),
        );
        assert!(editor.copy_guards.is_empty());
        assert!(
            !editor.is_modified(),
            "pre-dispatch failure is a clean no-op"
        );

        let mut editor = copy_editor("duplicate-late-error");
        editor.edit(Edit::Duplicate(area));
        copy_finished(
            &mut editor,
            Some(false),
            true,
            Some("after dispatch".into()),
        );
        assert!(editor.is_modified(), "late failure remains conservative");

        let mut editor = copy_editor("duplicate-reset");
        editor.edit(Edit::Duplicate(area));
        editor.reset_copy_state();
        assert!(editor.copy_guards.is_empty());
        assert!(editor.is_modified());
        assert!(
            !editor.is_backed_up(),
            "reset must not turn an unacknowledged mutation into a clean recovery"
        );
    }

    #[test]
    fn save_reply_does_not_cover_a_later_duplicate() {
        let area = Area {
            x: 300,
            y: 300,
            width: 100,
            height: 100,
        };
        let mut editor = copy_editor("save-race");
        let path = PathBuf::from("save-race.odp");
        editor.save_to(path.clone());
        editor.edit(Edit::Duplicate(area));

        editor.saved(path, None, &[]);
        assert!(editor.is_modified());
        assert_eq!(editor.document.changes, 1);
        assert_eq!(editor.document.requested, 0);
        assert_eq!(editor.document.backed_up, 0);
        assert!(!editor.is_backed_up());
        copy_finished(&mut editor, Some(false), true, None);
        assert!(editor.is_modified());
        assert!(!editor.is_backed_up());
        assert!(editor.is_modified() && !editor.is_backed_up());

        let expected = editor.texts.get("restarted-lost");
        editor.engine_lost();
        assert_eq!(editor.notice(), Some(expected.as_str()));
    }

    #[test]
    fn recovery_prefers_the_newer_confirmed_generation() {
        let mut editor = copy_editor("recovery-newer-save");
        let path =
            std::env::temp_dir().join(format!("libregui-newer-save-{}.odp", std::process::id()));
        let backup = editor
            .session
            .as_ref()
            .expect("test session")
            .file(editor.doc, editor.kind);
        std::fs::write(&path, b"newer save").expect("save fixture");
        std::fs::write(&backup, b"older backup").expect("backup fixture");
        editor.document.path = Some(path.clone());
        editor.document.changes = 2;
        editor.document.requested = 1;
        editor.document.backed_up = 1;
        editor.document.saved_generation = 1;
        editor.document.backup_generation = 0;
        editor.document.modified = true;
        editor.engine_lost();
        assert!(matches!(&editor.source, Source::File(source) if source == &path));
        let expected = editor.texts.get("restarted-lost");
        assert_eq!(editor.notice(), Some(expected.as_str()));

        let mut editor = copy_editor("recovery-newer-backup");
        let path =
            std::env::temp_dir().join(format!("libregui-older-save-{}.odp", std::process::id()));
        let backup = editor
            .session
            .as_ref()
            .expect("test session")
            .file(editor.doc, editor.kind);
        std::fs::write(&path, b"older save").expect("save fixture");
        std::fs::write(&backup, b"newer backup").expect("backup fixture");
        editor.document.path = Some(path);
        editor.document.changes = 2;
        editor.document.requested = 2;
        editor.document.backed_up = 2;
        editor.document.saved_generation = 1;
        editor.document.backup_generation = 2;
        editor.engine_lost();
        assert!(matches!(&editor.source, Source::File(source) if source == &backup));
        let expected = editor.texts.get("restarted-restored");
        assert_eq!(editor.notice(), Some(expected.as_str()));
    }

    fn backed_up(editor: &mut Editor, generation: u64, flushed: bool) {
        let doc = editor.doc;
        editor.handle(Reply::BackedUp {
            doc,
            error: None,
            generation,
            flushed,
        });
    }

    #[test]
    fn a_backup_that_may_lack_input_does_not_count() {
        let mut editor = copy_editor("unflushed-backup");
        // Forced while still typing: due at once, and marked for a second one.
        editor.backup_delay = (0.0, 0.0);
        editor.edit(Edit::Key {
            character: 120,
            code: 0,
        });
        editor.back_up();
        assert_eq!(editor.document.requested, 0);
        backed_up(&mut editor, 1, false);
        assert!(!editor.is_backed_up());

        let expected = editor.texts.get("restarted-lost");
        editor.engine_lost();
        assert_eq!(editor.notice(), Some(expected.as_str()));
    }

    #[test]
    fn a_second_crash_keeps_to_the_newer_save() {
        let mut editor = copy_editor("second-crash");
        let folder = std::env::temp_dir().join(format!("libregui-second-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("folder");
        let saved = folder.join("saved.odp");
        let old = folder.join("old.odp");
        std::fs::write(&saved, b"newer save").expect("save fixture");
        std::fs::write(&old, b"older orphan").expect("orphan fixture");
        editor.recovered = Some(Orphan {
            file: old.clone(),
            original: None,
        });
        editor.document.path = Some(saved.clone());
        editor.document.changes = 2;
        editor.document.saved_generation = 1;
        editor.document.modified = true;
        editor.engine_lost();
        assert!(matches!(&editor.source, Source::File(source) if source == &saved));
        assert!(old.exists(), "kept until the newer file has opened");

        // Recovery has opened; a good while later it crashes again.
        editor.state = State::Open((100, 100));
        editor.crashed_at = f64::NEG_INFINITY;
        editor.engine_lost();
        assert!(matches!(&editor.source, Source::File(source) if source == &saved));

        let doc = editor.doc;
        editor.handle(Reply::Opened {
            doc,
            kind: DocKind::Slides,
            width: 100,
            height: 100,
            pages: Vec::new(),
            part: 0,
        });
        assert!(!old.exists(), "superseded once the newer file is open");
    }

    #[test]
    fn included_modified_notification_does_not_block_after_save() {
        let mut editor = copy_editor("included-modified");
        editor.document.changes = 1;
        editor.document.modified = true;
        let path = PathBuf::from("included-modified.odp");
        editor.save_to(path.clone());
        let doc = editor.doc;
        editor.handle(Reply::Modified {
            doc,
            modified: true,
        });
        editor.after_save = Some(Action::CloseWindow);
        editor.saved(path, None, &[]);
        assert!(!editor.is_modified());
        assert_eq!(editor.document.requested, 1);
        assert_eq!(editor.document.backed_up, 1);
        assert!(editor.closing);
        assert!(editor.confirm.is_none());
    }

    #[test]
    fn same_frame_copy_disables_native_paste_for_the_next_event() {
        let mut translator = Translator::default();
        translator.copied("A");
        let mut native_ready = true;
        let copied =
            translate_clipboard_event(&mut translator, &egui::Event::Copy, &mut native_ready);
        assert_eq!(copied, Some(Edit::Copy));
        assert!(!native_ready);
        let pasted = translate_clipboard_event(
            &mut translator,
            &egui::Event::Paste("A".into()),
            &mut native_ready,
        );
        assert_eq!(pasted, Some(Edit::Paste("A".into())));
    }

    #[test]
    fn paste_is_explicit_while_copy_uncertainty_is_pending() {
        let mut editor = copy_editor("paste-pending");
        editor.translator.copied("A");
        editor.object_copied = true;
        editor.edit(Edit::Command(".uno:Copy".into()));
        editor.edit(Edit::Command(".uno:Copy".into()));
        copy_finished(&mut editor, Some(false), true, Some("first failed".into()));
        // Even a late old Copied reply cannot re-enable native paste while the
        // newer Copy and the earlier dispatch error are unresolved.
        editor.translator.copied("A");
        assert!(!editor.native_clipboard_ready());
        let native_ready = editor.native_clipboard_ready();
        let pasted = editor
            .translator
            .translate_with_native_paste(&egui::Event::Paste("A".into()), native_ready);
        assert_eq!(pasted, Some(Edit::Paste("A".into())));

        copy_finished(&mut editor, Some(false), true, None);
        assert!(editor.native_clipboard_ready());
    }

    #[test]
    fn reset_preserves_copy_clipboard_uncertainty() {
        let mut editor = copy_editor("reset-uncertain");
        editor.translator.copied("A");
        editor.object_copied = true;
        editor.object_clipboard = Some("A".into());
        editor.edit(Edit::Command(".uno:Copy".into()));
        editor.edit(Edit::Command(".uno:Copy".into()));
        copy_finished(&mut editor, Some(false), true, Some("first failed".into()));
        assert!(
            editor.object_copied,
            "the later Copy still defers invalidation"
        );

        editor.reset_copy_state();
        assert!(editor.copy_guards.is_empty());
        assert_eq!(editor.copy_serial, 0);
        assert!(editor.copy_error_serial.is_none());
        assert!(!editor.object_copied);
        assert!(editor.object_clipboard.is_none());
        let pasted = editor.translator.translate(&egui::Event::Paste("A".into()));
        assert_eq!(pasted, Some(Edit::Paste("A".into())));

        let mut editor = copy_editor("reset-clean");
        editor.translator.copied("A");
        editor.object_copied = true;
        editor.reset_copy_state();
        let pasted = editor.translator.translate(&egui::Event::Paste("A".into()));
        assert_eq!(
            pasted,
            Some(Edit::Command(".uno:Paste".into())),
            "a resolved clipboard keeps its previous cross-document behavior"
        );
        assert!(editor.object_copied);
    }

    #[test]
    fn quit_closes_the_window_when_no_changes_are_pending() {
        let ctx = egui::Context::default();
        let backups = std::env::temp_dir().join(format!("libregui-quit-{}", std::process::id()));
        let mut editor = Editor::new(
            &ctx,
            DocKind::Text,
            test_engine(),
            Texts::new("en"),
            backups,
        );
        editor.run_gui(Gui::Quit);
        assert!(editor.closing);
        assert!(editor.confirm.is_none());
    }

    #[test]
    fn object_snapshots_are_only_used_in_normal_slide_view() {
        for id in [
            "copy-format",
            "paste-format",
            "animation-copy",
            "animation-paste",
        ] {
            assert!(command_fits_mode(DocKind::Slides, Mode::Normal, id), "{id}");
            for mode in [Mode::Sorter, Mode::Notes, Mode::Master] {
                assert!(
                    !command_fits_mode(DocKind::Slides, mode, id),
                    "{id} {mode:?}"
                );
            }
            assert!(command_fits_mode(DocKind::Text, Mode::Master, id), "{id}");
        }
        assert!(command_fits_mode(DocKind::Slides, Mode::Master, "bold"));
    }

    #[test]
    fn missing_helper_blocks_the_show_shortcut() {
        let ctx = egui::Context::default();
        let backups =
            std::env::temp_dir().join(format!("libregui-helper-missing-{}", std::process::id()));
        let mut editor = Editor::new(
            &ctx,
            DocKind::Slides,
            test_engine(),
            Texts::new("en"),
            backups,
        );
        editor.state = State::Open((19_200, 10_800));
        editor.slides.push(Slide {
            name: "Slide 1".into(),
            hash: "one".into(),
            visible: true,
            selected: true,
        });
        editor.helper_missing = true;

        for id in ["show-start", "show-here", "show-presenter"] {
            editor.notice = None;
            editor.run(id);
            assert!(editor.show.is_none(), "{id}");
            assert_eq!(
                editor.notice.as_deref(),
                Some("The LibreOffice Python extension is missing. This command is unavailable."),
                "{id}"
            );
        }
    }
}
