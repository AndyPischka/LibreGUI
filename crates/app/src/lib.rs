//! The editor: toolbar, files, backups and the conversation with the engine.

mod backup;
mod engine;
mod i18n;
mod input;
mod lock;
mod tiles;
mod view;

use std::path::{Path, PathBuf};
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, SystemTime};

use eframe::egui::{self, Key, Modifiers, Vec2, ViewportCommand};
use protocol::{Area, Edit, Reply, Request};

use backup::{Orphan, Session};
use engine::Engine;
pub use i18n::Texts;
use input::Translator;
use lock::FileLock;
use view::View;

pub const ENGINE_FLAG: &str = "--engine";

/// A second crash within this time is not answered with another restart.
const CRASH_LOOP: f64 = 30.0;
/// LibreOffice handles input after receiving it. A backup sooner than this may
/// lack the latest keys.
const INPUT_PENDING: f64 = 0.5;
const SAVE_EXTENSIONS: [&str; 5] = ["odt", "docx", "doc", "rtf", "txt"];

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
}

impl Editor {
    /// `program` is the executable to start as the engine process, `backups`
    /// the directory for backups.
    pub fn new(ctx: &egui::Context, program: PathBuf, texts: Texts, backups: PathBuf) -> Self {
        // Ctrl +/- zoom the document, not the whole user interface.
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        let session = Session::start(&backups);
        if let Err(error) = &session {
            eprintln!("no backups: {error}");
        }
        Self {
            ctx: ctx.clone(),
            texts,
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
        let doc = self.doc;
        let request = match source {
            Source::File(path) => Request::Open { doc, path },
            Source::Empty => {
                let language = self.texts.get("document-language");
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
        let time = self.ctx.input(|i| i.time);
        if input::changes_content(&edit) {
            // Assume it until LibreOffice says otherwise, so that closing
            // right after typing still asks.
            self.document.modified = true;
            self.document.changes += 1;
            self.document.first_change.get_or_insert(time);
            self.document.last_change = time;
        }
        let doc = self.doc;
        self.send(&Request::Edit { doc, edit });
    }

    /// Saves where the document came from, or asks for a place.
    pub fn save(&mut self) {
        match self.document.path.clone() {
            Some(path) if !self.is_read_only() => self.save_to(path),
            _ => self.save_as(),
        }
    }

    fn save_as(&mut self) {
        if !matches!(self.state, State::Open(_)) {
            return;
        }
        let name = self.name();
        let stem = Path::new(&name).file_stem().unwrap_or_default();
        let mut dialog =
            rfd::FileDialog::new().set_file_name(format!("{}.odt", stem.to_string_lossy()));
        for extension in SAVE_EXTENSIONS {
            dialog = dialog.add_filter(format!("*.{extension}"), &[extension]);
        }
        match dialog.save_file() {
            Some(path) => self.save_to(path),
            None => self.after_save = None,
        }
    }

    /// Saves in the format of the extension; without a known one as ODT.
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
            name.push(".odt");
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
                self.state = State::Open((width, height));
                self.view.pages = pages;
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
            Reply::Saved { doc, path, error } if doc == current => self.saved(path, error),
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

    fn saved(&mut self, path: PathBuf, error: Option<String>) {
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

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let pressed = |modifiers, key| ctx.input_mut(|i| i.consume_key(modifiers, key));
        let command = |key| pressed(Modifiers::COMMAND, key);

        // Before Ctrl+S, which would match it too.
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::S)
            || pressed(Modifiers::NONE, Key::F12)
        {
            self.save_as();
        }
        if command(Key::S) {
            self.save();
        }
        if command(Key::N) {
            self.new_document();
        }
        if command(Key::O) {
            self.request(Action::ChooseFile);
        }
        if command(Key::W) {
            self.request(Action::CloseDocument);
        }
        if command(Key::Plus) || command(Key::Equals) {
            self.view.zoom_step(true);
        }
        if command(Key::Minus) {
            self.view.zoom_step(false);
        }
        if command(Key::Num0) {
            self.view.set_zoom(1.0, self.view.center());
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let open = matches!(self.state, State::Open(_));
            let button = |ui: &mut egui::Ui, texts: &Texts, key: &str| {
                let hint = texts.get(&format!("{key}-hint"));
                ui.button(texts.get(key)).on_hover_text(hint).clicked()
            };
            if button(ui, &self.texts, "new") {
                self.new_document();
            }
            if button(ui, &self.texts, "open") {
                self.request(Action::ChooseFile);
            }
            ui.add_enabled_ui(open, |ui| {
                if button(ui, &self.texts, "save") {
                    self.save();
                }
                if button(ui, &self.texts, "save-as") {
                    self.save_as();
                }
            });
            ui.separator();
            ui.add_enabled_ui(open, |ui| {
                if ui
                    .button("−")
                    .on_hover_text(self.texts.get("zoom-out-hint"))
                    .clicked()
                {
                    self.view.zoom_step(false);
                }
                let percent = format!("{:.0}", self.view.zoom * 100.0);
                let percent = self.texts.with("zoom-value", "percent", &percent);
                if ui
                    .button(percent)
                    .on_hover_text(self.texts.get("zoom-reset-hint"))
                    .clicked()
                {
                    self.view.set_zoom(1.0, self.view.center());
                }
                if ui
                    .button("+")
                    .on_hover_text(self.texts.get("zoom-in-hint"))
                    .clicked()
                {
                    self.view.zoom_step(true);
                }
                if ui.button(self.texts.get("fit-width")).clicked()
                    && let State::Open((width, _)) = self.state
                {
                    self.view.fit_width(width);
                }
            });
            ui.separator();
            if !matches!(self.state, State::Empty) {
                let mark = if self.is_modified() { " *" } else { "" };
                let read_only = match self.is_read_only() {
                    true => format!(" ({})", self.texts.get("read-only")),
                    false => String::new(),
                };
                ui.label(format!("{}{mark}{read_only}", self.name()));
            }
        });
    }

    /// Questions that need an answer before work goes on.
    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(action) = self.confirm.clone() {
            let mut answer = None;
            let modal = egui::Modal::new(egui::Id::unique("unsaved")).show(ctx, |ui| {
                ui.heading(self.texts.get("unsaved-title"));
                ui.label(self.texts.with("unsaved-text", "name", &self.name()));
                ui.horizontal(|ui| {
                    for key in ["unsaved-save", "unsaved-discard", "cancel"] {
                        if ui.button(self.texts.get(key)).clicked() {
                            answer = Some(key);
                        }
                    }
                });
            });
            if modal.should_close() {
                answer = answer.or(Some("cancel"));
            }
            if let Some(answer) = answer {
                self.confirm = None;
                match answer {
                    "unsaved-save" => {
                        self.after_save = Some(action);
                        self.save();
                    }
                    "unsaved-discard" => {
                        self.document.modified = false;
                        self.document.unsaved = false;
                        self.perform(action);
                    }
                    _ => {}
                }
            }
        } else if let Some(path) = self.overwrite.clone() {
            let mut answer = None;
            let modal = egui::Modal::new(egui::Id::unique("overwrite")).show(ctx, |ui| {
                ui.heading(self.texts.get("changed-title"));
                ui.label(self.texts.with("changed-text", "name", &self.name()));
                ui.horizontal(|ui| {
                    for key in ["changed-overwrite", "save-as", "cancel"] {
                        if ui.button(self.texts.get(key)).clicked() {
                            answer = Some(key);
                        }
                    }
                });
            });
            if modal.should_close() {
                answer = answer.or(Some("cancel"));
            }
            if let Some(answer) = answer {
                self.overwrite = None;
                match answer {
                    "changed-overwrite" => {
                        self.seen = stamp(&path);
                        self.save_to(path);
                    }
                    "save-as" => self.save_as(),
                    _ => self.after_save = None,
                }
            }
        } else if let Some(orphan) = self.orphans.first().cloned() {
            let name = orphan.original.as_deref().and_then(Path::file_name);
            let name = name.map_or_else(
                || self.texts.get("untitled"),
                |n| n.to_string_lossy().into_owned(),
            );
            let mut answer = None;
            egui::Modal::new(egui::Id::unique("recovery")).show(ctx, |ui| {
                ui.heading(self.texts.get("recovery-title"));
                ui.label(self.texts.with("recovery-text", "name", &name));
                ui.horizontal(|ui| {
                    for key in ["recovery-restore", "recovery-discard", "recovery-later"] {
                        if ui.button(self.texts.get(key)).clicked() {
                            answer = Some(key);
                        }
                    }
                });
            });
            match answer {
                Some("recovery-restore") => {
                    self.orphans.remove(0);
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
                Some("recovery-discard") => {
                    orphan.remove();
                    self.orphans.remove(0);
                }
                // Stays on disk and is offered again next time.
                Some(_) => self.orphans.clear(),
                None => {}
            }
        }
    }

    /// A question waits for an answer.
    fn is_busy(&self) -> bool {
        self.confirm.is_some() || self.overwrite.is_some() || !self.orphans.is_empty()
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
            let dropped =
                ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
            if let Some(path) = dropped {
                self.open(path);
            }
            self.shortcuts(&ctx);
        }

        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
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
        let mut edits = Vec::new();
        // Asked now: closing a dialog must not let the same click through.
        let busy_now = self.is_busy();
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
                    let (mouse, focused) = self.view.show(ui, document, engine, !busy_now);
                    if !busy_now {
                        edits = mouse;
                    }
                    if focused {
                        let events = ui.input(|i| i.events.clone());
                        edits.extend(events.iter().filter_map(|e| self.translator.translate(e)));
                    }
                }
            });
        for edit in edits {
            self.edit(edit);
        }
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

impl eframe::App for Editor {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
