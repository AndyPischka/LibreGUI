// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The editor: commands, files, backups and the conversation with the engine.

mod backup;
mod commands;
mod dialogs;
mod engine;
mod find;
mod i18n;
mod icons;
mod input;
mod keytips;
mod lock;
mod options;
mod panels;
mod recent;
mod review;
mod ribbon;
mod ruler;
mod settings;
mod state;
mod theme;
mod tiles;
mod view;

use std::path::{Path, PathBuf};
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, SystemTime};

use eframe::egui::{self, Vec2, ViewportCommand};
use protocol::{Area, Edit, Loss, Reply, Request};

use backup::{Orphan, Session};
use commands::{Cmd, Command, Gui, Run, Shortcut};
use dialogs::{Answer, Dialog, Info, Kind, Shape};
use engine::Engine;
use find::{Find, Page, Query};
pub use i18n::Texts;
use input::Translator;
use keytips::{Act, Level, Tips};
use lock::FileLock;
use panels::{Navigation, Palette};
use recent::Recent;
use review::Review;
use ribbon::Ribbon;
use ruler::Ruler;
use settings::Settings;
use state::Formatting;
use view::{Beside, View};

pub use review::Comment;

pub const ENGINE_FLAG: &str = "--engine";

/// A second crash within this time is not answered with another restart.
const CRASH_LOOP: f64 = 30.0;
/// LibreOffice handles input after receiving it. A backup sooner than this may
/// lack the latest keys.
const INPUT_PENDING: f64 = 0.5;
/// The cursor must rest this long before the ruler follows.
const RULER_DELAY: f64 = 0.25;
const SAVE_EXTENSIONS: [&str; 5] = ["odt", "docx", "doc", "rtf", "txt"];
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

/// What waits until unsaved changes have been dealt with.
#[derive(Debug, Clone)]
enum Action {
    New,
    Open(PathBuf),
    ChooseFile,
    CloseDocument,
    CloseWindow,
}

/// Where the engine gets the document from.
#[derive(Clone)]
enum Source {
    Empty,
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
    /// Time of the first change without a backup and of the latest change.
    first_change: Option<f64>,
    last_change: f64,
}

pub struct Editor {
    ctx: egui::Context,
    texts: Texts,
    /// The system's, for the units and for new documents.
    locale: String,
    document_language: String,
    program: PathBuf,
    engine: Option<Engine>,
    state: State,
    /// Number of the current document in the protocol.
    doc: u32,
    document: Document,
    view: View,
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
    session: Option<Session>,
    /// Backups an earlier run left behind.
    orphans: Vec<Orphan>,
    /// The orphan now open, kept until the document is saved or dropped.
    recovered: Option<Orphan>,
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
    ribbon: Ribbon,
    palette: Palette,
    /// The navigation pane, while shown.
    navigation: Option<Navigation>,
    dialog: Option<Dialog>,
    /// Word's window "Find and Replace".
    find: Option<Find>,
    /// What was searched for last.
    searched: String,
    /// The question on screen, to tell its first frame.
    question: Option<&'static str>,
    /// The dialog to open when the formatting at the cursor arrives.
    wanted: Option<Kind>,
    shortcuts: Vec<Shortcut>,
    /// The document had the keyboard in the last frame.
    view_focused: bool,
    /// A paste was asked for; `true` for text only.
    pasting: Option<bool>,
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

impl Editor {
    /// `program` is the executable to start as the engine process, `backups`
    /// the directory for backups.
    pub fn new(ctx: &egui::Context, program: PathBuf, texts: Texts, backups: PathBuf) -> Self {
        // Ctrl +/- zoom the document, not the whole user interface.
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        let settings = Settings::load(backups.with_file_name("settings.json"));
        theme::apply(ctx, settings.dark);
        let locale = texts.locale().to_owned();
        let document_language = texts.get("document-language");
        let texts = match settings.language.is_empty() {
            true => texts,
            false => Texts::in_language(&settings.language, &locale),
        };
        let session = Session::start(&backups);
        if let Err(error) = &session {
            eprintln!("no backups: {error}");
        }
        Self {
            ctx: ctx.clone(),
            shortcuts: commands::shortcuts(&texts),
            format: Formatting {
                dark: settings.dark,
                ruler: settings.ruler,
                ..Formatting::default()
            },
            ribbon: Ribbon::default(),
            palette: Palette::default(),
            navigation: None,
            dialog: None,
            find: None,
            searched: String::new(),
            question: None,
            wanted: None,
            view_focused: false,
            pasting: None,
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
            program,
            engine: None,
            state: State::Empty,
            doc: 0,
            document: Document::default(),
            view: View::default(),
            access: Access::Free,
            seen: None,
            overwrite: None,
            translator: Translator::default(),
            confirm: None,
            after_save: None,
            saving: false,
            orphans: backup::orphans(&backups),
            session: session.ok(),
            recovered: None,
            backup_delay: (2.0, 30.0),
            notice: None,
            crashed_at: f64::NEG_INFINITY,
            source: Source::Empty,
            retried: false,
            closing: false,
            title: String::new(),
        }
    }

    /// Starts an empty document, asking about unsaved changes first.
    pub fn new_document(&mut self) {
        self.request(Action::New);
    }

    pub fn open(&mut self, path: PathBuf) {
        self.request(Action::Open(path));
    }

    /// `true` once a document is shown and nothing visible is missing.
    pub fn is_complete(&self) -> bool {
        matches!(self.state, State::Open(_)) && self.view.complete && !self.saving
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
        self.document.modified || self.document.unsaved
    }

    pub fn path(&self) -> Option<&Path> {
        self.document.path.as_deref()
    }

    pub fn zoom(&self) -> f32 {
        self.view.zoom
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
    }

    /// The search text that was not found.
    pub fn not_found(&self) -> Option<&str> {
        let in_window = self
            .find
            .as_ref()
            .and_then(|find| find.not_found.as_deref());
        in_window.or_else(|| self.navigation.as_ref()?.not_found.as_deref())
    }

    /// For tests: ends the engine process the hard way.
    pub fn kill_engine(&mut self) {
        if let Some(engine) = &mut self.engine {
            engine.kill();
        }
    }

    fn request(&mut self, action: Action) {
        if self.is_modified() && matches!(self.state, State::Open(_)) {
            self.confirm = Some(action);
        } else {
            self.perform(action);
        }
    }

    fn perform(&mut self, action: Action) {
        match action {
            Action::New => self.load(Source::Empty, None),
            Action::Open(path) => {
                let path = std::path::absolute(&path).unwrap_or(path);
                self.load(Source::File(path.clone()), Some(path));
            }
            Action::ChooseFile => self.choose_file(),
            Action::CloseDocument => {
                self.forget_backups();
                self.doc += 1;
                self.document = Document::default();
                self.view.reset();
                self.access = Access::Free;
                self.state = State::Empty;
                self.engine = None;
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
            session.remove(self.doc);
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
        self.doc += 1;
        self.document = Document {
            path,
            ..Document::default()
        };
        self.view.reset();
        self.saving = false;
        self.after_save = None;
        self.source = source.clone();
        self.format = Formatting {
            dark: self.settings.dark,
            ruler: self.settings.ruler,
            ..Formatting::default()
        };
        self.dialog = None;
        self.find = None;
        self.wanted = None;
        self.printing = None;
        self.review = Review::default();
        self.spelling.clear();
        self.ruler.forget();

        if self.engine.is_none() {
            match Engine::start(&self.program, self.ctx.clone()) {
                Ok(engine) => self.engine = Some(engine),
                Err(e) => {
                    let detail = e.to_string();
                    let message = self.texts.with("error-engine-start", "detail", &detail);
                    self.state = State::Failed(message);
                    return;
                }
            }
        }
        let name = self.settings.author.clone();
        self.send(&Request::Author { name });
        let doc = self.doc;
        let request = match source {
            Source::File(path) => Request::Open { doc, path },
            Source::Empty => {
                let language = self.document_language.clone();
                Request::New { doc, language }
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
        if matches!(edit, Edit::ContextMenu { .. }) {
            self.spelling.clear();
        }
        if input::changes_content(&edit) {
            self.mark_changed();
        }
        let doc = self.doc;
        self.send(&Request::Edit { doc, edit });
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
            _ => &self.settings.default_format,
        };
        let first = first.to_owned();
        self.save_as_type(&first);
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
        let mut extensions = SAVE_EXTENSIONS;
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
        // A second save would find the file locked again by the first.
        if !matches!(self.state, State::Open(_)) || self.saving {
            return;
        }
        let mut path = std::path::absolute(&path).unwrap_or(path);
        let known = path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            let e = e.to_lowercase();
            SAVE_EXTENSIONS.contains(&e.as_str()) || e == "fodt"
        });
        if !known {
            let mut name = path.file_name().unwrap_or_default().to_owned();
            name.push(".");
            name.push(&self.settings.default_format);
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
        let extensions = ["odt", "fodt", "docx", "doc", "rtf", "txt"];
        let chosen = rfd::FileDialog::new()
            .add_filter(self.texts.get("filter-text"), &extensions)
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
        self.engine = None;
        self.saving = false;
        // LibreOffice now and then crashes while loading; a second try works.
        if matches!(self.state, State::Loading) && !self.retried {
            self.retried = true;
            let unsaved = self.document.unsaved;
            self.start(self.source.clone(), self.document.path.clone());
            self.document.unsaved = unsaved;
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

        let backup = self.session.as_ref().map(|session| session.file(self.doc));
        let backup = backup.filter(|file| file.exists());
        // A recovered document has no backup of its own yet.
        let recovered = self.recovered.as_ref().map(|orphan| orphan.file.clone());
        let backup = backup.or_else(|| recovered.filter(|file| file.exists()));
        let path = self.document.path.clone();
        let lost = self.is_modified() && !self.is_backed_up();
        let previous = self.doc;
        let (source, restored) = match (backup, &path) {
            (Some(file), _) => (Source::File(file), true),
            (None, Some(path)) => (Source::File(path.clone()), false),
            (None, None) => (Source::Empty, false),
        };
        // Keeps the backup of `previous` until the new document is saved.
        self.start(source, path.clone());
        // The crash may have come while saving, with the file released.
        if let (Access::Free, Some(path)) = (&self.access, &path) {
            self.lock(path);
        }
        if restored {
            self.document.unsaved = true;
            if let Some(session) = &self.session
                && session.file(previous).exists()
            {
                let file = session.file(previous);
                self.recovered = Some(Orphan {
                    file,
                    original: None,
                });
            }
        }
        self.notice = Some(self.texts.get(match (restored, lost) {
            (true, false) => "restarted-restored",
            (true, true) => "restarted-partly",
            (false, _) if lost => "restarted-lost",
            _ => "restarted",
        }));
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
                width,
                height,
                pages,
            }
            | Reply::Resized {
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
                // Fonts the document asks for and this computer lacks.
                if first && matches!(self.source, Source::File(_)) {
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
            Reply::Invalidated { doc, area } if doc == current => self.view.invalidate(area),
            Reply::Cursor { doc, area } if doc == current => {
                let time = self.ctx.input(|i| i.time);
                self.view.set_cursor(area, time);
                self.ruler_due = Some(time + RULER_DELAY);
            }
            Reply::CursorVisible { doc, visible } if doc == current => {
                self.view.cursor_visible = visible;
            }
            Reply::Selection { doc, areas } if doc == current => self.view.selection = areas,
            Reply::Modified { doc, modified } if doc == current => {
                self.document.modified = modified;
            }
            Reply::Copied { doc, text } if doc == current => {
                self.translator.copied(&text);
                self.ctx.copy_text(text);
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
            Reply::Context { doc, context } if doc == current => self.format.context = context,
            Reply::Graphic { doc, area } if doc == current => {
                self.format.graphic = area;
                self.view.graphic = area;
            }
            Reply::SearchNotFound { doc } if doc == current => {
                let text = Some(self.searched.clone());
                if let Some(find) = &mut self.find {
                    find.not_found = text;
                } else if let Some(navigation) = &mut self.navigation {
                    navigation.not_found = text;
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
            Reply::BackedUp { doc, error } if doc == current => match error {
                None => self.document.backed_up = self.document.requested,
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
                self.document.modified = false;
                self.document.unsaved = false;
                self.document.requested = self.document.changes;
                self.document.backed_up = self.document.changes;
                self.forget_backups();
                if let Some(action) = self.after_save.take() {
                    self.perform(action);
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
        session.remember(self.doc, document.path.as_deref());
        let request = Request::Backup {
            doc: self.doc,
            path: session.file(self.doc),
        };
        self.send(&request);
    }

    /// F6 moves the keyboard between the document and the ribbon, as in Word.
    fn switch_pane(&mut self, ctx: &egui::Context) {
        let pressed = ctx.input_mut(|i| {
            i.consume_key(egui::Modifiers::NONE, egui::Key::F6)
                || i.consume_key(egui::Modifiers::SHIFT, egui::Key::F6)
        });
        if !pressed {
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
            if ctx.input_mut(|input| input.consume_key(shortcut.modifiers, shortcut.key)) {
                self.run_command(shortcut.command);
            }
        }
    }

    fn perform_cmd(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Run(command) => self.run_command(command),
            Cmd::With { name, arguments } => self.command_with(name, arguments),
            Cmd::Open(path) => self.open(path),
            Cmd::Options(settings) => self.apply_settings(*settings),
        }
    }

    fn command_with(&mut self, name: &str, arguments: String) {
        let replaces = name == ".uno:ExecuteSearch" && arguments.contains("\"value\":3");
        if name == ".uno:ExecuteSearch"
            && let Ok(values) = serde_json::from_str::<serde_json::Value>(&arguments)
            && let Some(text) = values["SearchItem.SearchString"]["value"].as_str()
        {
            text.clone_into(&mut self.searched);
        }
        let name = name.to_owned();
        self.edit(Edit::CommandWith { name, arguments });
        // Searching does not count as a change, replacing does.
        if replaces {
            self.mark_changed();
        }
    }

    fn run_command(&mut self, command: &'static Command) {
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
        }
    }

    fn run_gui(&mut self, gui: Gui) {
        let open = matches!(self.state, State::Open(_));
        match gui {
            Gui::New => self.new_document(),
            Gui::Open => self.request(Action::ChooseFile),
            Gui::Save => self.save(),
            Gui::SaveAs => self.save_as(),
            Gui::SaveDocx => self.save_as_type("docx"),
            Gui::Close => self.request(Action::CloseDocument),
            Gui::ZoomIn => self.view.zoom_step(true),
            Gui::ZoomOut => self.view.zoom_step(false),
            Gui::Zoom100 => self.view.set_zoom(1.0, self.view.center()),
            Gui::FitWidth => {
                if let State::Open((width, _)) = self.state {
                    self.view.fit_width(width);
                }
            }
            Gui::ToggleRibbon => self.ribbon.hidden ^= true,
            Gui::DarkMode => {
                self.settings.dark ^= true;
                self.format.dark = self.settings.dark;
                self.settings.save();
                theme::apply(&self.ctx, self.settings.dark);
            }
            Gui::Ruler => {
                self.ruler_due = Some(self.ctx.input(|i| i.time));
                self.settings.ruler ^= true;
                self.format.ruler = self.settings.ruler;
                self.settings.save();
            }
            Gui::Search => self.palette.focus = true,
            Gui::Options => self.dialog = Some(Dialog::options(&self.settings, 0)),
            Gui::Author => self.dialog = Some(Dialog::options(&self.settings, 0)),
            // The rest needs a document.
            _ if !open => {}
            Gui::ExportPdf => self.export_pdf_as(),
            Gui::Print => self.print(),
            Gui::Paste | Gui::PastePlain => {
                self.pasting = Some(gui == Gui::PastePlain);
                self.ctx.send_viewport_cmd(ViewportCommand::RequestPaste);
            }
            Gui::Cut => self.edit(Edit::Cut),
            Gui::Copy => self.edit(Edit::Copy),
            // As in Word: Find is the pane, Replace and Go To are the window.
            Gui::Find => {
                let navigation = self.navigation.get_or_insert_default();
                navigation.focus = true;
            }
            Gui::Replace => self.show_find(Page::Replace),
            Gui::GoTo => self.show_find(Page::GoTo),
            Gui::TableDialog => self.dialog = Some(Dialog::table()),
            Gui::Navigation => match self.navigation {
                Some(_) => self.navigation = None,
                None => self.navigation = Some(Navigation::default()),
            },
            Gui::FontDialog => self.ask_formatting(Kind::Font),
            Gui::ParagraphDialog => self.ask_formatting(Kind::Paragraph),
            Gui::MarginsDialog => self.ask_formatting(Kind::Margins),
            Gui::PaperDialog => self.ask_formatting(Kind::Paper),
            Gui::Link => self.ask_formatting(Kind::Link),
            Gui::Comment => {
                if let Some(cursor) = self.view.cursor {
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
            self.shortcuts = commands::shortcuts(&self.texts);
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
        let directory = engine_host::app_dir().join("print");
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
        if let Some(mut dialog) = self.dialog.take() {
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
            shape.second = Some(self.texts.get("unsaved-discard"));
            if let Some(answer) = self.ask(ctx, "unsaved", shape, &text) {
                self.confirm = None;
                match answer {
                    Answer::Ok => {
                        self.after_save = Some(action);
                        self.save();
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
            // Keys typed before the dialog is there are not for the document.
            || self.wanted.is_some()
            || !self.orphans.is_empty()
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
                    self.ribbon
                        .mini(ui, &self.texts, &self.format, &mut self.tips, out);
                });
            });
    }

    /// Draws the whole editor into `ui`.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.receive();

        if ctx.input(|i| i.viewport().close_requested()) && !self.closing && self.is_modified() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.confirm = Some(Action::CloseWindow);
        }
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
        let name = self.name();
        let status = self.texts.get(if self.is_read_only() {
            "read-only"
        } else if self.is_modified() {
            "unsaved"
        } else {
            "saved"
        });
        egui::Panel::top("title").show(ui, |ui| {
            let document = open.then_some((name.as_str(), status.as_str()));
            panels::title(
                ui,
                &self.texts,
                &self.format,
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
                recent,
                &mut self.tips,
                &mut out,
            );
            ui.add_enabled_ui(open, |ui| {
                self.ribbon
                    .show(ui, &self.texts, &self.format, &mut self.tips, &mut out);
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
        if open {
            egui::Panel::bottom("status").show(ui, |ui| {
                let mut zoom = self.view.zoom;
                panels::status(ui, &self.texts, &self.format, &mut zoom, &mut out);
                self.view.set_zoom(zoom, self.view.center());
            });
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
        if open && self.settings.ruler {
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
                    let Some(engine) = &mut self.engine else {
                        return;
                    };
                    self.view.pinch(ui);
                    let document = (self.doc, size);
                    let (texts, format) = (&self.texts, &self.format);
                    let spelling = &self.spelling;
                    let menu = |ui: &mut egui::Ui| {
                        panels::context_menu(ui, texts, format, spelling, at_change, &mut out);
                    };
                    let beside = Beside {
                        review: &mut self.review,
                        texts,
                        out: &mut beside_out,
                    };
                    let (mouse, keyboard) = self
                        .view
                        .show(ui, document, engine, !busy_now, beside, menu);
                    focused = keyboard;
                    if !busy_now {
                        edits = mouse;
                    }
                    // A paste asked for by a button counts without the focus.
                    if focused || self.pasting.is_some() {
                        let (events, held) = ui.input(|i| (i.events.clone(), i.modifiers));
                        let format_keys = held.command && held.shift;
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
                                edits.extend(self.translator.translate(&event));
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

        let title = if matches!(self.state, State::Empty) {
            "LibreGui".to_owned()
        } else {
            let mark = if self.is_modified() { "* " } else { "" };
            format!("{mark}{} – LibreGui", self.name())
        };
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }
}

/// Shows a file in the program the system has for it.
fn open_with_system(path: &Path) {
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
