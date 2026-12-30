// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The editor: commands, files, backups and the conversation with the engine.

mod animation;
mod backup;
pub mod commands;
mod deck_masters;
mod designs;
pub mod dialogs;
mod drawing;
mod find;
mod formula;
mod impress_module;
mod keytips;
pub mod messages;
pub mod module;
mod notes;
mod objects;
mod options;
mod panels;
mod review;
pub mod ribbon;
mod ruler;
mod show;
mod show_view;
mod slide_commands;
mod slide_panes;
mod sorter;
mod state;
mod thumbnails;
mod tiles;
mod view;
mod writer_module;

use common::decks;
use common::engine;
use common::forms;
use common::forms::{Answer, Shape};
use common::icons;
use common::input;
use common::keys;
use common::keys::consume_exact;
use common::lock;
use common::programs;
use common::recent;
use common::settings;
use common::sidebar;
use common::theme;
use common::widgets;
use std::path::{Path, PathBuf};
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant, SystemTime};
use widgets::open_with_system;

use common::i18n::Texts;
use eframe::egui::{self, Vec2, ViewportCommand};
pub use protocol::DocKind;
use protocol::{Area, Edit, Loss, Object, PaneKind, Reply, Request, Slide};

use backup::{Orphan, Session};
use commands::{Cmd, Command, Gui, Run, Shortcut};
use designs::{DesignDialog, DesignEvent};
use dialogs::{Dialog, Info, Kind};
use drawing::Drawing;
use engine::Engine;
use find::{Find, Page, Query};
use formula::{FormulaDialog, FormulaEvent};
pub use impress_module::ImpressModule;
use input::Translator;
use keytips::{Act, Level, Tips};
use lock::FileLock;
use module::DeckParts;
pub use module::{Module, Profile};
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
pub use writer_module::WriterModule;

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
const IMAGE_EXTENSIONS: [&str; 8] = ["png", "jpg", "jpeg", "gif", "svg", "bmp", "tif", "webp"];

enum State {
    Empty,
    Loading,
    /// Document size in twips.
    Open((i32, i32)),
    Failed(String),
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

/// What waits until unsaved changes have been dealt with.
#[derive(Debug, Clone)]
enum Action {
    New(Program),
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

pub struct Editor<M: Module> {
    /// What Writer or Impress has of its own.
    pub module: M,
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
    helper_missing: bool,
    shared_decks: decks::Decks,
    ribbon: Ribbon,
    palette: Palette,
    /// The navigation pane, while shown.
    navigation: Option<Navigation>,
    dialog: Option<Dialog>,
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
    /// The PDF to open for printing once it is written.
    printing: Option<PathBuf>,
    recent: Recent,
    review: Review,
    /// LibreOffice's suggestions for the last right click.
    spelling: Vec<(String, Cmd)>,
    settings: Settings,
    tips: Tips,
    ruler: Ruler,
    /// When to read the formatting for the ruler again.
    ruler_due: Option<f64>,
}

impl<M: Module> Editor<M> {
    /// `engine` is the process to start as the engine, `backups` the directory for backups.
    pub fn new(ctx: &egui::Context, engine: EngineProgram, texts: Texts, backups: PathBuf) -> Self {
        // Ctrl +/- zoom the document, not the whole user interface.
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        let settings = Settings::load(backups.with_file_name("settings.json"));
        theme::apply(ctx, settings.dark);
        icons::install(ctx);
        let locale = texts.locale().to_owned();
        let document_language = texts.get("document-language");
        let mut texts = match settings.language.is_empty() {
            true => messages::localized(texts),
            false => messages::localized(Texts::in_language(&settings.language, &locale)),
        };
        texts.extend(M::LANGUAGES);
        let mut module = M::default();
        module.configure(&settings);
        let session = Session::start(&backups);
        if let Err(error) = &session {
            eprintln!("no backups: {error}");
        }
        Self {
            ctx: ctx.clone(),
            shortcuts: commands::shortcuts(&texts, M::PROFILE),
            module,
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
            printing: None,
            // Next to the directory of the backups.
            recent: Recent::load(backups.with_file_name("recent.txt")),
            review: Review::default(),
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
            orphans: backup::orphans(&backups, backup::extension(M::KIND)),
            session: session.ok(),
            recovered: None,
            launcher: None,
            superseded: None,
            backup_delay: (2.0, 30.0),
            notice: None,
            crashed_at: f64::NEG_INFINITY,
            source: Source::Empty(M::KIND),
            retried: false,
            closing: false,
            title: String::new(),
            helper_missing: false,
            shared_decks: Default::default(),
        }
    }

    /// Starts an empty document, asking about unsaved changes first.
    pub fn new_document(&mut self) {
        self.request(Action::New(Program::Writer));
    }

    /// Starts an empty presentation, likewise.
    pub fn new_presentation(&mut self) {
        self.request(Action::New(Program::Impress));
    }

    /// Starts an untitled presentation from an exact installed design name.
    pub fn new_presentation_from_design(&mut self, name: &str) {
        self.request(Action::NewDesign(name.to_owned()));
    }

    /// For the message of a test that waits in vain.
    pub fn describe(&self) -> String {
        self.module.describe()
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
        let painted = self.view.complete || !self.module.paints_page();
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

    /// The frame of the selected image in twips.
    pub fn graphic(&self) -> Option<Area> {
        self.format.graphic
    }

    /// The selected slide object, including its angle and LibreOffice kind.
    pub fn object(&self) -> Option<Object> {
        self.format.object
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
        self.dialog.is_some() || self.module.has_dialog()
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
        decks.extend(self.module.decks(&self.texts));
        decks
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, out: &mut Vec<Cmd>) {
        let mut requests = Vec::new();
        if !self.helper_missing {
            let open = self.settings.sidebar.as_deref();
            requests.extend(self.shared_decks.refresh(&self.ctx, open));
            requests.extend(self.module.refresh_decks(&self.ctx, open));
        }
        let decks = self.decks();
        let mut deck = self.settings.sidebar.clone();
        let close = sidebar::show(ui, &self.texts, &decks, &mut deck, |ui, id| {
            if id == "properties" {
                self.ribbon.properties(
                    ui,
                    &self.texts,
                    &self.format,
                    M::PROFILE,
                    self.module.ribbon_info(),
                    self.helper_missing,
                    &mut self.tips,
                    out,
                );
                return;
            }
            let parts = DeckParts {
                texts: &self.texts,
                format: &self.format,
                ribbon: &mut self.ribbon,
                tips: &mut self.tips,
                helper_missing: self.helper_missing,
                out: &mut *out,
            };
            match self.module.deck(parts, ui, id) {
                Some(own) => requests.extend(own),
                None => requests.extend(self.shared_decks.show(ui, &self.texts, id)),
            }
        });
        let doc = self.doc;
        for action in requests {
            self.send(&Request::Sidebar { doc, action });
        }
        // Where F6 puts the keyboard.
        self.module.deck_focus(close, deck.as_deref());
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
            None => Source::Empty(M::KIND),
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
        M::flush(self);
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

    /// What belongs to another program is handed over, before any question
    /// about unsaved changes: this window keeps its document. `false` when
    /// this window shows it itself, or no launcher is installed.
    fn route_to_program(&mut self, action: &Action) -> bool {
        let (program, start) = match action {
            Action::Open(path) => match Program::for_file(path) {
                Some(program) if program != M::PROGRAM => (program, Start::File(path.clone())),
                _ => return false,
            },
            Action::New(program) if *program != M::PROGRAM => (*program, Start::New),
            Action::NewDesign(name) if M::PROGRAM != Program::Impress => {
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
        let Some(launch) = self.launcher.as_mut().filter(|_| !vacant) else {
            return false;
        };
        if let Err(error) = launch(M::PROGRAM, &start) {
            let error = error.to_string();
            self.notice = Some(self.texts.with("new-window-failed", "detail", &error));
        }
        true
    }

    fn perform(&mut self, action: Action) {
        M::flush(self);
        // The file dialog and a deferred action reach here directly.
        if self.route_to_program(&action) {
            return;
        }
        match action {
            // Another program's, and no way to start it.
            Action::New(program) if program != M::PROGRAM => {}
            Action::NewDesign(_) if M::PROGRAM != Program::Impress => {}
            Action::New(_) => self.load(Source::Empty(M::KIND), None),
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
            session.remove(self.doc, M::KIND);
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
        M::flush(self);
        self.doc += 1;
        self.document = Document {
            path,
            ..Document::default()
        };
        self.reset_copy_state();
        self.view.reset();
        self.drawing = Drawing::default();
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
        self.find = None;
        self.wanted = None;
        self.clipboard_query_pending = false;
        self.paste_contents_pending = false;
        self.module.reset();
        self.shared_decks = Default::default();
        self.printing = None;
        self.review = Review::default();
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
                    kind: M::KIND,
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

    fn edit(&mut self, edit: Edit) {
        if !matches!(self.state, State::Open(_)) {
            return;
        }
        let edit = M::edit(self, edit);
        if matches!(edit, Edit::ContextMenu { .. }) {
            self.spelling.clear();
        }
        // Outside a text on a slide, Tab only selects the next object.
        let selects = M::OBJECT_TEXT
            && !self.view.cursor_active
            && matches!(edit, Edit::Key { character: 9, .. });
        if input::changes_content(&edit, M::KIND) && !selects {
            self.mark_changed();
            M::changed(self);
        }
        if M::OBJECT_TEXT && is_copy(&edit) {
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
        M::usual_format(&self.settings)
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
        let mut extensions = M::FORMATS.to_vec();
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
        M::before_save(self);
        // A second save would find the file locked again by the first.
        if !matches!(self.state, State::Open(_)) || self.saving {
            return;
        }
        let mut path = std::path::absolute(&path).unwrap_or(path);
        let known = path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            let e = e.to_lowercase();
            M::FORMATS.contains(&e.as_str()) || e == "fodt" || e == "fodp"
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
        let program = M::PROGRAM;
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
        if M::defer_restart(self) {
            return;
        }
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
            .map(|session| session.file(self.doc, M::KIND));
        let backup = backup.filter(|file| file.exists());
        // A recovered document has no backup of its own yet.
        let recovered = self.recovered.as_ref().map(|orphan| orphan.file.clone());
        let backup = backup.or_else(|| recovered.filter(|file| file.exists()));
        let path = self.document.path.clone();
        let saved_generation = self.document.saved_generation;
        let backup_generation = self.document.backup_generation;
        // Starting again changes both.
        let (previous, kind) = (self.doc, M::KIND);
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
        let Some(reply) = M::reply(self, reply) else {
            return;
        };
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
                if kind != M::KIND {
                    let program = Program::for_kind(kind);
                    let name = self.texts.get(program.text_key());
                    let path = self.document.path.clone();
                    self.perform(Action::CloseDocument);
                    match (self.launcher.as_mut(), path) {
                        (Some(launch), Some(path)) => {
                            if let Err(error) = launch(program, &Start::File(path)) {
                                let detail = error.to_string();
                                self.notice = Some(self.texts.with_all(
                                    "program-missing",
                                    &[("program", &name), ("detail", &detail)],
                                ));
                            }
                        }
                        _ => {
                            let message = self.texts.with("error-open", "detail", &name);
                            self.state = State::Failed(message);
                        }
                    }
                    return;
                }
                // The recovery generation now exists; a later crash is new.
                self.interrupted_save = None;
                if let Some(orphan) = self.superseded.take() {
                    orphan.remove();
                }
                self.handle(Reply::Resized {
                    doc,
                    width,
                    height,
                    pages,
                });
                M::opened(self, part);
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
                M::resized(self);
                // Fonts the document asks for and this computer lacks.
                if first && M::INSPECTS_FONTS && matches!(self.source, Source::File(_)) {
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
                M::changed(self);
            }
            Reply::Sidebar { doc, json } if doc == current => {
                self.shared_decks.receive(&self.ctx, &json);
                self.ctx.request_repaint();
            }
            Reply::Cursor { doc, area } if doc == current => {
                let time = self.ctx.input(|i| i.time);
                self.view.set_cursor(area, time);
                if M::OBJECT_TEXT {
                    self.view.cursor_active = true;
                }
                self.ruler_due = Some(time + RULER_DELAY);
            }
            Reply::CursorVisible { doc, visible } if doc == current => {
                self.view.cursor_visible = visible;
                if M::OBJECT_TEXT {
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
                    M::changed(self);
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
                        M::changed(self);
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
                M::comments_read(self);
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
                let draw_page = M::OBJECT_TEXT && context == "DrawPage";
                if draw_page {
                    self.view.cursor = None;
                    self.view.cursor_active = false;
                    self.view.selection.clear();
                }
                self.format.context = context;
                if draw_page {
                    M::draw_page_shown(self);
                }
            }
            Reply::Graphic { doc, area, object } if doc == current => {
                self.format.graphic = area;
                self.format.object = object;
                self.view.graphic = area;
                self.view.object = object;
                M::changed(self);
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
        session.remember(self.doc, M::KIND, document.path.as_deref());
        let request = Request::Backup {
            doc: self.doc,
            path: session.file(self.doc, M::KIND),
            generation: document.changes,
        };
        self.send(&request);
    }

    /// F6 moves through the visible Impress panes; Writer keeps its old toggle.
    fn switch_pane(&mut self, ctx: &egui::Context) {
        if M::switch_pane(self, ctx) {
            return;
        }
        let (forward, reverse) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::F6),
                i.consume_key(egui::Modifiers::SHIFT, egui::Key::F6),
            )
        });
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

    fn shortcuts(&mut self, ctx: &egui::Context) {
        // A text field gets its own keys; only commands of the window remain.
        let elsewhere = !self.view_focused && ctx.memory(|m| m.focused()).is_some();
        for i in 0..self.shortcuts.len() {
            let shortcut = self.shortcuts[i];
            if elsewhere && !matches!(shortcut.command.run, Run::Gui(_)) {
                continue;
            }
            if M::skips_shortcut(self, shortcut) {
                continue;
            }
            let pressed = ctx.input_mut(|input| {
                if M::OBJECT_TEXT {
                    consume_exact(input, shortcut.modifiers, shortcut.key)
                } else {
                    input.consume_key(shortcut.modifiers, shortcut.key)
                }
            });
            if pressed {
                self.run_command(shortcut.command);
            }
        }
        for &(modifiers, key) in M::BLOCKED {
            ctx.input_mut(|input| consume_exact(input, modifiers, key));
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

    fn cancel_drawing(&mut self) {
        self.drawing.cancel();
        let _ = self.drawing.take_actions();
    }

    fn command_with(&mut self, name: &str, arguments: String) {
        M::command_with(self, name, arguments);
    }

    /// Sends a command with arguments to the document, and remembers a search.
    fn send_command(&mut self, name: String, arguments: String) {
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
        self.edit(Edit::CommandWith { name, arguments });
        // Searching does not count as a change, replacing does.
        if replaces {
            self.mark_changed();
        }
    }

    fn run_command(&mut self, command: &'static Command) {
        if !command.fits(M::PROFILE) {
            return;
        }
        let Some(select_text) = M::before_command(self, command) else {
            return;
        };
        let helper = |editor: &mut Self, cmd: Cmd| editor.perform_cmd(cmd);
        match command.run {
            Run::Uno(name) => self.edit(Edit::Command(name.to_owned())),
            Run::UnoWith(name, arguments) => self.command_with(name, arguments.to_owned()),
            Run::FontStep { up } => match self.format.value("FontHeight").parse() {
                Ok(current) => {
                    let size = keys::next_size(current, up).to_string();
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
                self.set_zoom(zoom);
            }
        }
        if select_text {
            self.edit(Edit::Key {
                character: 0,
                code: 1281,
            });
        }
        M::after_command(self, command);
    }

    /// Of the overview if one is shown, else of the page.
    fn zoom_factor(&mut self) -> f32 {
        match self.module.overview() {
            Some(overview) => overview.zoom(),
            None => self.view.zoom,
        }
    }

    fn set_zoom(&mut self, zoom: f32) {
        match self.module.overview() {
            Some(overview) => overview.set_zoom(zoom),
            None => self.view.set_zoom(zoom, self.view.center()),
        }
    }

    fn run_gui(&mut self, gui: Gui) {
        if M::gui(self, gui) {
            return;
        }
        let open = matches!(self.state, State::Open(_));
        match gui {
            Gui::New => self.request(Action::New(M::PROGRAM)),
            Gui::NewPresentation => self.new_presentation(),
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
                let kind = if gui == Gui::ShapeRectangle {
                    "RectangleShape"
                } else {
                    "EllipseShape"
                };
                self.perform_cmd(Cmd::with(
                    "libregui:shape",
                    &[("Kind", "string", kind.into())],
                ));
            }
            Gui::TextBox => self.command_with("libregui:textbox", "{}".into()),
            Gui::Open => self.request(Action::ChooseFile),
            Gui::Save => self.save(),
            Gui::SaveAs => self.save_as(),
            Gui::SaveDocx if M::SAVE_COPY == "save-docx" => self.save_as_type("docx"),
            Gui::SavePptx if M::SAVE_COPY == "save-pptx" => self.save_as_type("pptx"),
            Gui::SaveDocx | Gui::SavePptx => {}
            Gui::Close => self.request(Action::CloseDocument),
            Gui::Quit => self.request(Action::CloseWindow),
            Gui::Help => self.help_visible = true,
            Gui::ZoomIn => match self.module.overview() {
                Some(overview) => overview.set_zoom(overview.zoom() * 1.25),
                None => self.view.zoom_step(true),
            },
            Gui::ZoomOut => match self.module.overview() {
                Some(overview) => overview.set_zoom(overview.zoom() / 1.25),
                None => self.view.zoom_step(false),
            },
            Gui::Zoom100 => self.set_zoom(1.0),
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
                let program = M::PROGRAM;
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
                if self.module.normal_view() {
                    self.clipboard_query_pending = true;
                    let doc = self.doc;
                    self.send(&Request::ClipboardFormats { doc });
                }
            }
            Gui::Paste | Gui::PastePlain => {
                if gui == Gui::Paste
                    && M::OBJECT_TEXT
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
                if M::OBJECT_TEXT && self.format.object.is_some() && !self.view.cursor_active =>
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
            Gui::TableDialog => self.dialog = Some(M::table_dialog()),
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
            Gui::Link => M::link(self),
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
                if let Some(anchor) = M::comment_anchor(self) {
                    self.review.start_comment(anchor);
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
            // Handled by the module that has them.
            Gui::NewDesign
            | Gui::HideSlide
            | Gui::DeleteSlide
            | Gui::Formula
            | Gui::ShowStart
            | Gui::ShowHere
            | Gui::ShowPresenter
            | Gui::SlideBackgroundAll
            | Gui::SlideReset
            | Gui::ViewNotes
            | Gui::ViewNotesPage
            | Gui::ViewOutline
            | Gui::SelectionPane
            | Gui::ViewNormal
            | Gui::MasterClose
            | Gui::ViewSorter
            | Gui::ViewMaster
            | Gui::AnimationPane
            | Gui::AnimationTiming
            | Gui::AnimationEarlier
            | Gui::AnimationLater
            | Gui::AnimationNone
            | Gui::TransitionTiming
            | Gui::TransitionAll
            | Gui::SlideSizeCustom
            | Gui::SlideFooter => {}
            Gui::ObjectSize => {
                if let Some(object) = self.format.object {
                    self.dialog = Some(Dialog::place(object));
                }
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
            self.texts =
                messages::localized(Texts::in_language(&self.settings.language, &self.locale));
            self.texts.extend(M::LANGUAGES);
            self.shortcuts = commands::shortcuts(&self.texts, M::PROFILE);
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
        } else if M::dialogs(self, ctx) {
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
        let answer = forms::modal(ctx, &self.texts, shape, fresh, |ui| {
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
            || self.help_visible
            || self.module.is_busy()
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
        if M::OBJECT_TEXT {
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
                        M::PROFILE,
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
        M::before_frame(self);

        let close_requested = ctx.input(|i| i.viewport().close_requested());
        if close_requested {
            M::flush(self);
        }
        if close_requested && !self.closing && self.is_modified() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.confirm = Some(Action::CloseWindow);
        }
        let document_menu = M::menu_key(self, &ctx);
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
            M::keys(self, &ctx);
        }
        self.format.cursor = if M::OBJECT_TEXT {
            self.view.cursor_active
        } else {
            self.view.cursor.is_some()
        };
        self.module.fill_format(&mut self.format);
        let name = self.name();
        let status = self.texts.get(if self.is_read_only() {
            "read-only"
        } else if self.is_modified() {
            "unsaved"
        } else {
            "saved"
        });
        self.format.sidebar = self.settings.sidebar.is_some();
        egui::Panel::top("title").show(ui, |ui| {
            let document = open.then_some((name.as_str(), status.as_str()));
            panels::title(
                ui,
                &self.texts,
                &self.format,
                M::PROFILE,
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
                M::PROFILE,
                recent,
                &mut self.tips,
                &mut out,
            );
            ui.add_enabled_ui(open, |ui| {
                self.ribbon.show_with_slide(
                    ui,
                    &self.texts,
                    &self.format,
                    M::PROFILE,
                    self.module.ribbon_info(),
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
        M::upper_panels(self, ui);
        if open {
            egui::Panel::bottom("status").show(ui, |ui| {
                let mut zoom = self.zoom_factor();
                let parts = self.module.part_count();
                panels::status(
                    ui,
                    &self.texts,
                    &self.format,
                    parts,
                    self.helper_missing,
                    &mut zoom,
                    &mut out,
                );
                self.set_zoom(zoom);
            });
        }
        if open {
            self.sidebar(ui, &mut out);
            if !self.helper_missing {
                self.show_sidebar_windows();
            }
        }
        M::right_panels(self, ui);
        if let Some(navigation) = &mut self.navigation {
            let mut keep = true;
            egui::Panel::left("navigation")
                .default_size(240.0)
                .show(ui, |ui| keep = navigation.show(ui, &self.texts, &mut out));
            if !keep {
                self.navigation = None;
            }
        }
        M::left_panels(self, ui, &mut out);
        if open && self.settings.ruler && self.module.normal_view() {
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
                    if M::center(self, ui, size) {
                        return;
                    }
                    let Some(engine) = &mut self.engine else {
                        return;
                    };
                    self.view.pinch(ui);
                    let document = (self.doc, size);
                    let (texts, format) = (&self.texts, &self.format);
                    let effects = self.module.effects(self.settings.sidebar.as_deref());
                    let spelling = &self.spelling;
                    let menu = |ui: &mut egui::Ui| {
                        panels::context_menu(
                            ui,
                            texts,
                            format,
                            M::PROFILE,
                            spelling,
                            at_change,
                            &mut out,
                        );
                    };
                    let beside = Beside {
                        review: &mut self.review,
                        comments: self.format.comments,
                        texts,
                        out: &mut beside_out,
                    };
                    let fit_initial = M::OBJECT_TEXT && !self.fitted;
                    let (mouse, keyboard) = self.view.show(
                        ui,
                        document,
                        M::KIND,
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
                        self.module.document_clicked();
                    }
                    if !busy_now {
                        edits = mouse;
                        M::drawn(self);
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
        M::viewports(self, ui);

        let program = self.texts.get(M::PROGRAM.text_key());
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

impl<M: Module> eframe::App for Editor<M> {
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

    fn copy_editor(name: &str) -> Editor<ImpressModule> {
        let ctx = egui::Context::default();
        let backups =
            std::env::temp_dir().join(format!("libregui-copy-{name}-{}", std::process::id()));
        let mut editor =
            Editor::<ImpressModule>::new(&ctx, test_engine(), messages::texts("en"), backups);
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
        editor: &mut Editor<ImpressModule>,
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
            .file(editor.doc, DocKind::Slides);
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
            .file(editor.doc, DocKind::Slides);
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

    fn backed_up(editor: &mut Editor<ImpressModule>, generation: u64, flushed: bool) {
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
        let mut editor =
            Editor::<WriterModule>::new(&ctx, test_engine(), messages::texts("en"), backups);
        editor.run_gui(Gui::Quit);
        assert!(editor.closing);
        assert!(editor.confirm.is_none());
    }

    #[test]
    fn missing_helper_blocks_the_show_shortcut() {
        let ctx = egui::Context::default();
        let backups =
            std::env::temp_dir().join(format!("libregui-helper-missing-{}", std::process::id()));
        let mut editor =
            Editor::<ImpressModule>::new(&ctx, test_engine(), messages::texts("en"), backups);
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
}
