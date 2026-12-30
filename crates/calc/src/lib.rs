// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The window of a spreadsheet: files, commands, the conversation with the
//! engine, and what surrounds the sheet.

mod backup;
mod commands;
mod deck_functions;
mod filter;
mod format;
mod forms;
mod functions;
mod grid;
mod lines;
mod pivot;
mod ribbon;
mod suggest;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant, SystemTime};

use common::decks::Decks;
use common::engine::Engine;
use common::forms::{self as dialogs, Answer, Shape};
use common::i18n::Texts;
use common::input::Translator;
use common::lock::FileLock;
use common::palette::Palette;
use common::programs::{EngineProgram, Launcher, Program, Start};
use common::recent::Recent;
use common::settings::Settings;
use common::widgets::{COLORS, rgb};
use eframe::egui::{self, Event, Key, Modifiers, Ui, ViewportCommand};
use protocol::{CalcReply, CalcRequest, DocKind, Edit, Reply, Request, Sheet};
use serde_json::{Map, Value, json};

use backup::{Orphan, Session};
use commands::{Command, Own, Run, command};
use deck_functions::FunctionsDeck;
use filter::Popup;
use format::FormatCells;
use functions::{Function, Functions};
use grid::{Action, Filter, Grid, ZOOM_MAX, ZOOM_MIN};
use ribbon::{Draw, Ribbon};
use suggest::Suggest;

const LANGUAGES: [(&str, &str); 2] = [
    ("en", include_str!("../locales/en.ftl")),
    ("de", include_str!("../locales/de.ftl")),
];
/// The first one is the default.
const SAVE_EXTENSIONS: [&str; 4] = ["ods", "xlsx", "xls", "csv"];
const OPEN_EXTENSIONS: [&str; 8] = ["ods", "fods", "ots", "xlsx", "xlsm", "xls", "csv", "tsv"];
/// Back up after this long without input, or after this long at all.
const BACKUP: (f64, f64) = (2.0, 30.0);
/// An engine that has not answered for this long is stuck in a dialog of
/// LibreOffice and is started again.
const STUCK: Duration = Duration::from_secs(90);
/// A second crash within this time is not answered with another restart.
const CRASH_LOOP: f64 = 30.0;

/// The shared messages and our own.
pub fn texts(locale: &str) -> Texts {
    let mut texts = Texts::new(locale);
    texts.extend(&LANGUAGES);
    texts
}

/// The ids of all commands, for the tests.
pub fn command_ids() -> impl Iterator<Item = &'static str> {
    commands::COMMANDS.iter().map(|command| command.id)
}

/// The name of a command as the title of its dialog, without the dots.
fn title(texts: &Texts, id: &str) -> String {
    let name = texts.get(id);
    name.trim_end_matches('…').trim_end().to_owned()
}

/// What LibreOffice reports about commands, by name without ".uno:".
#[derive(Default)]
pub struct States(HashMap<String, String>);

impl States {
    pub fn value(&self, name: &str) -> &str {
        self.0.get(name).map_or("", String::as_str)
    }
}

/// What ribbon, bars and dialogs ask the window to do.
pub enum Act {
    Run(&'static Command),
    Uno {
        name: &'static str,
        arguments: String,
    },
    Ask {
        name: &'static str,
        arguments: Value,
    },
    Edit(Edit),
    Sheet(i32),
    Rename(String),
    Open(PathBuf),
}

impl Act {
    /// `values` are name, UNO type and value.
    pub fn uno(name: &'static str, values: &[(&str, &str, Value)]) -> Self {
        let arguments: Map<_, _> = values
            .iter()
            .map(|(key, kind, value)| ((*key).to_owned(), json!({"type": kind, "value": value})))
            .collect();
        let arguments = Value::Object(arguments).to_string();
        Self::Uno { name, arguments }
    }

    pub fn font_size(size: &str) -> Self {
        Self::uno(
            ".uno:FontHeight",
            &[("FontHeight.Height", "float", size.into())],
        )
    }

    pub fn ask(name: &'static str, arguments: Value) -> Self {
        Self::Ask { name, arguments }
    }
}

/// What to do with an answer of the helper.
enum Want {
    /// Only a failure is of interest.
    Nothing,
    /// A dialog of `forms.rs` is to open with these values.
    Form(&'static forms::Form),
    /// This message is to show the values of the answer.
    Tell(&'static str),
    FormatCells(usize),
    Filters,
    FilterValues,
    Functions,
    /// The functions for the deck of the sidebar.
    FunctionList,
    /// What the engine does not report: tab colours and two switches.
    Sheets,
    /// The table under the cursor, for the field list.
    Pivot,
    /// What "Create PivotTable" is to start with; or the name of the table
    /// whose source is to be changed.
    PivotSource(Option<(String, String)>),
    /// A PivotTable has been created or changed.
    PivotDone,
    /// The entries of a validation are to be shown at this place.
    Choices(egui::Pos2),
}

enum State {
    Empty,
    Loading,
    Open,
    Failed(String),
}

/// What waits until unsaved changes have been dealt with.
#[derive(Clone)]
enum After {
    New,
    Open(PathBuf),
    ChooseFile,
    CloseDocument,
    CloseWindow,
}

enum Dialog {
    Form(forms::Open),
    FormatCells(Box<FormatCells>),
    Functions(Functions),
    Pivot(pivot::Create),
    /// New name for the sheet named first.
    Rename(String, String, bool),
    /// Icons in context menus; and whether the dialog is new.
    Options(bool, bool),
}

#[derive(Default)]
struct File {
    /// `None` until it has been saved once.
    path: Option<PathBuf>,
    /// Held while open; `None` if somebody else has it or while saving.
    lock: Option<FileLock>,
    read_only: bool,
    /// As we loaded or wrote it.
    seen: Option<(SystemTime, u64)>,
    modified: bool,
    /// Comes from a backup, so LibreOffice takes it for unchanged.
    unsaved: bool,
    /// Counts changes, those in the backup that was asked for last and those
    /// the engine has confirmed to be in one.
    changes: u64,
    requested: u64,
    backed_up: u64,
    first_change: Option<f64>,
    last_change: f64,
}

fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let metadata = std::fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

pub struct SheetEditor {
    ctx: egui::Context,
    texts: Texts,
    engine_program: EngineProgram,
    engine: Option<Engine>,
    state: State,
    doc: u32,
    file: File,
    saving: bool,
    confirm: Option<After>,
    after_save: Option<After>,
    /// The file was written by somebody else; whether to overwrite it.
    overwrite: Option<PathBuf>,
    question: Option<&'static str>,
    session: Option<Session>,
    orphans: Vec<Orphan>,
    recovered: Option<Orphan>,
    crashed_at: f64,
    recent: Recent,
    notice: Option<String>,
    closing: bool,
    title: String,

    grid: Grid,
    sheets: Vec<Sheet>,
    states: States,
    fonts: Vec<String>,
    address: String,
    /// The name box while it is typed into.
    address_typed: Option<String>,
    formula: String,
    /// The formula bar while it is typed into.
    formula_typed: Option<String>,
    /// The formula bar gets the keyboard in the next frame.
    focus_formula: bool,
    show_formula: bool,
    dark: bool,
    ribbon: Ribbon,
    palette: Palette,
    dialog: Option<Dialog>,
    popup: Option<Popup>,
    /// The entries of a validation and where they are shown.
    choices: Option<(egui::Pos2, Vec<String>)>,
    asked: HashMap<u32, Want>,
    next_ask: u32,
    /// When the oldest unanswered question was asked or the engine last spoke.
    heard: Instant,
    /// When to ask for the filter buttons again.
    filters_due: Option<f64>,
    translator: Translator,
    suggest: Suggest,
    /// Whether a cell was edited in the last frame.
    was_editing: bool,
    /// The field list, while the cursor is in a PivotTable.
    pivot: Option<pivot::Pane>,
    /// The cells of that table.
    pivot_at: Option<lines::Range>,
    pivot_closed: bool,
    /// The colour of each sheet's tab that has one.
    tab_colors: HashMap<String, i32>,
    /// The PDF that is to be opened once it is written.
    printing: Option<PathBuf>,
    open_file: Box<dyn FnMut(&Path)>,
    /// Starts new windows and other programs. Without it a new workbook
    /// replaces this one.
    launcher: Option<Launcher>,
    /// Until when what is pasted is to be taken as values only.
    values_until: Option<f64>,
    settings: Settings,
    shortcuts: Vec<(Modifiers, Key, &'static Command)>,
    focused: bool,
    /// Where the cells were in the last frame.
    cells: egui::Rect,
    decks: Decks,
    functions_deck: FunctionsDeck,
    /// Asked for when the Functions deck is first shown.
    function_list: Option<Vec<Function>>,
    functions_asked: bool,
}

impl SheetEditor {
    /// `engine` is the process to start as the engine, `backups` the
    /// directory for backups.
    pub fn new(
        ctx: &egui::Context,
        engine: EngineProgram,
        mut texts: Texts,
        backups: PathBuf,
    ) -> Self {
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        common::theme::apply(ctx, false);
        common::icons::install(ctx);
        texts.extend(&LANGUAGES);
        let settings = Settings::load(backups.with_file_name("settings.json"));
        Self {
            ctx: ctx.clone(),
            shortcuts: commands::shortcuts(&texts),
            texts,
            engine_program: engine,
            engine: None,
            state: State::Empty,
            doc: 0,
            file: File::default(),
            saving: false,
            confirm: None,
            after_save: None,
            overwrite: None,
            question: None,
            orphans: backup::orphans(&backups),
            session: Session::start(&backups).ok(),
            recovered: None,
            crashed_at: f64::NEG_INFINITY,
            recent: Recent::load(backups.with_file_name("recent-sheets.txt")),
            notice: None,
            closing: false,
            title: String::new(),
            grid: Grid::default(),
            sheets: Vec::new(),
            states: States::default(),
            fonts: Vec::new(),
            address: String::new(),
            address_typed: None,
            formula: String::new(),
            formula_typed: None,
            focus_formula: false,
            show_formula: true,
            dark: false,
            palette: Palette::default(),
            ribbon: Ribbon {
                tab: 0,
                left: 0,
                hidden: false,
            },
            dialog: None,
            popup: None,
            choices: None,
            asked: HashMap::new(),
            next_ask: 0,
            heard: Instant::now(),
            filters_due: None,
            translator: Translator::default(),
            suggest: Suggest::default(),
            was_editing: false,
            pivot: None,
            pivot_at: None,
            pivot_closed: false,
            tab_colors: HashMap::new(),
            printing: None,
            open_file: Box::new(common::widgets::open_with_system),
            launcher: None,
            values_until: None,
            settings,
            focused: false,
            cells: egui::Rect::ZERO,
            decks: Decks::default(),
            functions_deck: FunctionsDeck::default(),
            function_list: None,
            functions_asked: false,
        }
    }

    // --- For the tests ---------------------------------------------------

    /// A document is shown and nothing visible is missing.
    pub fn is_complete(&self) -> bool {
        matches!(self.state, State::Open)
            && self.grid.complete
            && !self.saving
            && self.asked.is_empty()
            && self.filters_due.is_none()
    }

    pub fn error(&self) -> Option<&str> {
        match &self.state {
            State::Failed(message) => Some(message),
            _ => None,
        }
    }

    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// The notice, which is gone then.
    pub fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }

    pub fn is_modified(&self) -> bool {
        self.file.modified || self.file.unsaved
    }

    pub fn path(&self) -> Option<&Path> {
        self.file.path.as_deref()
    }

    /// Such as "B2" or "A1:C4".
    pub fn address(&self) -> &str {
        &self.address
    }

    pub fn formula(&self) -> &str {
        &self.formula
    }

    pub fn command_state(&self, name: &str) -> &str {
        self.states.value(name)
    }

    pub fn sheet_names(&self) -> Vec<&str> {
        self.sheets.iter().map(|s| s.name.as_str()).collect()
    }

    pub fn active_sheet(&self) -> usize {
        self.grid.sheet as usize
    }

    pub fn has_dialog(&self) -> bool {
        self.dialog.is_some()
    }

    /// Where a visible cell is in the window.
    pub fn cell_rect(&self, column: i32, row: i32) -> egui::Rect {
        self.grid.cell_rect(self.cells, column, row)
    }

    pub fn kill_engine(&mut self) {
        if let Some(engine) = &mut self.engine {
            engine.kill();
        }
    }

    /// Runs a command by its id, such as "bold".
    pub fn run(&mut self, id: &str) {
        self.run_command(command(id));
    }

    /// Moves to a cell or selects cells.
    pub fn go_to(&mut self, address: &str) {
        let value = [("ToPoint", "string", address.into())];
        self.perform(Act::uno(".uno:GoToCell", &value));
    }

    /// Puts text into the active cell as if it had been typed.
    pub fn enter(&mut self, text: &str) {
        let value = [("StringName", "string", text.into())];
        self.perform(Act::uno(".uno:EnterString", &value));
    }

    /// Runs a UNO command by its name, such as ".uno:Bold".
    pub fn uno(&mut self, name: &str) {
        self.edit(Edit::Command(name.to_owned()));
    }

    /// The colour of the tab of the sheet with this name, if it has one.
    pub fn tab_color(&self, sheet: &str) -> Option<i32> {
        self.tab_colors.get(sheet).copied()
    }

    /// What shows a printed PDF; tests do not want another program to start.
    pub fn on_open_file(&mut self, open: impl FnMut(&Path) + 'static) {
        self.open_file = Box::new(open);
    }

    /// Pastes text from the active cell on.
    pub fn paste_text(&mut self, text: &str) {
        self.perform(Act::ask("paste_text", json!({"Text": text})));
    }

    // --- Files -----------------------------------------------------------

    /// How new windows and other programs are started. Without a launcher a
    /// new workbook replaces this one.
    pub fn open_programs_with(&mut self, launcher: Launcher) {
        self.launcher = Some(launcher);
    }

    pub fn new_document(&mut self) {
        // A new workbook leaves the one shown alone, as in Excel.
        let vacant = matches!(self.state, State::Empty | State::Failed(_)) && !self.is_modified();
        match self.launcher.as_mut().filter(|_| !vacant) {
            Some(launch) => {
                if let Err(error) = launch(Program::Calc, &Start::New) {
                    let error = error.to_string();
                    self.notice = Some(self.texts.with("new-window-failed", "detail", &error));
                }
            }
            None => self.request(After::New),
        }
    }

    pub fn open(&mut self, path: PathBuf) {
        self.request(After::Open(path));
    }

    /// A file of another program is handed over, before any question about
    /// unsaved changes: this window keeps its workbook. `false` when this
    /// window shows it itself, or no launcher is installed.
    fn route_to_program(&mut self, after: &After) -> bool {
        let After::Open(path) = after else {
            return false;
        };
        let Some(program) = Program::for_file(path) else {
            return false;
        };
        if program == Program::Calc {
            return false;
        }
        let Some(launch) = self.launcher.as_mut() else {
            return false;
        };
        let start = Start::File(path.clone());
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

    /// Asks about unsaved changes first.
    fn request(&mut self, after: After) {
        if self.route_to_program(&after) {
            return;
        }
        if self.is_modified() && matches!(self.state, State::Open) {
            self.confirm = Some(after);
        } else {
            self.go_on(after);
        }
    }

    fn go_on(&mut self, after: After) {
        // The file dialog and a deferred action reach here directly.
        if self.route_to_program(&after) {
            return;
        }
        match after {
            After::New => self.load(None, None),
            After::Open(path) => {
                let path = std::path::absolute(&path).unwrap_or(path);
                self.load(Some(path.clone()), Some(path));
            }
            After::ChooseFile => {
                let chosen = rfd::FileDialog::new()
                    .add_filter(self.texts.get("filter-sheets"), &OPEN_EXTENSIONS)
                    .add_filter(self.texts.get("filter-all"), &["*"])
                    .pick_file();
                if let Some(path) = chosen {
                    self.go_on(After::Open(path));
                }
            }
            After::CloseDocument => {
                self.forget_backups();
                self.doc += 1;
                self.file = File::default();
                self.state = State::Empty;
                self.engine = None;
            }
            After::CloseWindow => {
                self.forget_backups();
                self.file.lock = None;
                self.closing = true;
                self.ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    /// The document is saved or given up.
    fn forget_backups(&mut self) {
        if let Some(session) = &self.session {
            session.remove(self.doc);
        }
        if let Some(orphan) = self.recovered.take() {
            orphan.remove();
        }
    }

    /// Loads `source`, or an empty document, that belongs to `path`.
    fn load(&mut self, source: Option<PathBuf>, path: Option<PathBuf>) {
        self.forget_backups();
        self.notice = None;
        // Released first, so that the same file can be opened again.
        self.file = File::default();
        self.start(source, path);
    }

    fn start(&mut self, source: Option<PathBuf>, path: Option<PathBuf>) {
        self.doc += 1;
        self.file = File {
            seen: path.as_deref().and_then(stamp),
            ..File::default()
        };
        if let Some(path) = &path {
            self.lock(path);
            self.recent.add(path);
        }
        self.file.path = path;
        self.saving = false;
        self.after_save = None;
        let zoom = self.grid.zoom;
        self.grid = Grid::default();
        self.grid.set_zoom(zoom);
        self.sheets.clear();
        self.states = States::default();
        self.formula_typed = None;
        self.address_typed = None;
        self.dialog = None;
        self.popup = None;
        self.choices = None;
        self.asked.clear();
        self.filters_due = None;
        self.decks = Decks::default();
        self.function_list = None;
        self.functions_asked = false;
        if self.engine.is_none() {
            match Engine::start(&self.engine_program, self.ctx.clone()) {
                Ok(engine) => {
                    self.engine = Some(engine);
                    let language = self.texts.get("document-language");
                    self.calc(CalcRequest::Language(language));
                }
                Err(e) => {
                    let detail = e.to_string();
                    let message = self.texts.with("error-engine-start", "detail", &detail);
                    self.state = State::Failed(message);
                    return;
                }
            }
        }
        let doc = self.doc;
        self.send(&match source {
            Some(path) => Request::Open { doc, path },
            None => Request::Calc {
                doc,
                request: CalcRequest::New {
                    language: self.texts.get("document-language"),
                    sheet: self.texts.with("sheet-name", "number", "1"),
                },
            },
        });
        self.state = State::Loading;
    }

    /// Holds the file, or notes that somebody else does.
    fn lock(&mut self, path: &Path) {
        match FileLock::acquire(path) {
            Ok(lock) => self.file.lock = Some(lock),
            // Reported when loading it.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => {
                self.file.read_only = true;
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                self.notice = Some(self.texts.with("opened-read-only", "name", &name));
            }
        }
    }

    fn save(&mut self) {
        match self.file.path.clone() {
            Some(path) if !self.file.read_only => self.save_to(path),
            _ => self.save_as(),
        }
    }

    fn name(&self) -> String {
        match self.file.path.as_deref().and_then(Path::file_name) {
            Some(name) => name.to_string_lossy().into_owned(),
            None => self.texts.get("untitled-sheet"),
        }
    }

    fn save_as(&mut self) {
        let own = self.file.path.as_deref().and_then(Path::extension);
        let own = own
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_lowercase();
        let mut extensions = SAVE_EXTENSIONS;
        // As the document is, so that an Excel file stays one.
        extensions.sort_by_key(|e| *e != own);
        let name = self.name();
        let stem = Path::new(&name).file_stem().unwrap_or_default();
        let mut dialog = rfd::FileDialog::new().set_file_name(format!(
            "{}.{}",
            stem.to_string_lossy(),
            extensions[0]
        ));
        for extension in extensions {
            dialog = dialog.add_filter(format!("*.{extension}"), &[extension]);
        }
        match dialog.save_file() {
            Some(path) => self.save_to(path),
            None => self.after_save = None,
        }
    }

    /// Saves in the format of the extension, without a known one as ODS.
    pub fn save_to(&mut self, path: PathBuf) {
        if !matches!(self.state, State::Open) || self.saving {
            return;
        }
        let mut path = std::path::absolute(&path).unwrap_or(path);
        let extension = path.extension().and_then(|e| e.to_str());
        let extension = extension.unwrap_or_default().to_lowercase();
        if !SAVE_EXTENSIONS.contains(&extension.as_str()) && extension != "fods" {
            let mut name = path.file_name().unwrap_or_default().to_owned();
            name.push(".ods");
            path.set_file_name(name);
        }
        let own = self.path() == Some(&path);
        let changed = stamp(&path).is_some_and(|now| Some(now) != self.file.seen);
        if own && !self.file.read_only && changed {
            self.overwrite = Some(path);
            return;
        }
        let refused = if own && self.file.read_only {
            Some("save-read-only")
        } else if own {
            self.file.lock = None;
            None
        } else if path.exists() && FileLock::acquire(&path).is_err() {
            Some("save-in-use")
        } else {
            None
        };
        if let Some(key) = refused {
            self.notice = Some(self.texts.get(key));
            self.after_save = None;
            return;
        }
        self.finish_editing();
        self.saving = true;
        self.notice = None;
        let doc = self.doc;
        self.send(&Request::Save { doc, path });
    }

    fn saved(&mut self, path: PathBuf, error: Option<String>) {
        self.saving = false;
        if let Some(error) = error {
            self.after_save = None;
            self.file.modified = true;
            if let Some(own) = self.file.path.clone() {
                self.lock(&own);
            }
            self.notice = Some(self.texts.with("save-failed", "detail", &error));
            return;
        }
        self.file.lock = None;
        self.file.read_only = false;
        self.lock(&path);
        self.file.seen = stamp(&path);
        self.recent.add(&path);
        self.file.path = Some(path);
        self.file.modified = false;
        self.file.unsaved = false;
        self.file.requested = self.file.changes;
        self.file.backed_up = self.file.changes;
        self.forget_backups();
        if let Some(after) = self.after_save.take() {
            self.go_on(after);
        }
    }

    fn export_pdf(&mut self) {
        let name = self.name();
        let stem = Path::new(&name).file_stem().unwrap_or_default();
        let chosen = rfd::FileDialog::new()
            .set_file_name(format!("{}.pdf", stem.to_string_lossy()))
            .add_filter("*.pdf", &["pdf"])
            .save_file();
        if let Some(path) = chosen {
            let doc = self.doc;
            self.send(&Request::Export { doc, path });
        }
    }

    fn print(&mut self) {
        // One directory for each window: two of them may print "Untitled".
        let directory = engine_host::app_dir()
            .join("print")
            .join(std::process::id().to_string());
        if let Err(e) = std::fs::create_dir_all(&directory) {
            eprintln!("{}: {e}", directory.display());
            return;
        }
        let name = self.name();
        let stem = Path::new(&name).file_stem().unwrap_or_default();
        let path = directory.join(format!("{}.pdf", stem.to_string_lossy()));
        self.printing = Some(path.clone());
        let doc = self.doc;
        self.send(&Request::Export { doc, path });
    }

    /// Asks for what the engine does not report by itself.
    fn refresh_sheets(&mut self) {
        self.ask("sheets", &json!({}), Want::Sheets);
    }

    fn mark_changed(&mut self) {
        let time = self.ctx.input(|i| i.time);
        self.file.modified = true;
        self.file.changes += 1;
        self.file.first_change.get_or_insert(time);
        self.file.last_change = time;
    }

    fn back_up(&mut self) {
        let file = &mut self.file;
        let Some(session) = &self.session else { return };
        // A backup would end the editing of a cell.
        let due = file.modified && file.changes > file.requested && !self.saving;
        if !due || self.grid.editing || !matches!(self.state, State::Open) {
            return;
        }
        let time = self.ctx.input(|i| i.time);
        let first = file.first_change.unwrap_or(time);
        let wait = (file.last_change + BACKUP.0).min(first + BACKUP.1) - time;
        if wait > 0.0 {
            self.ctx
                .request_repaint_after(Duration::from_secs_f64(wait));
            return;
        }
        file.requested = file.changes;
        file.first_change = None;
        session.remember(self.doc, file.path.as_deref());
        let request = Request::Backup {
            doc: self.doc,
            path: session.file(self.doc),
            generation: file.changes,
        };
        self.send(&request);
    }

    /// Starts the engine again with the backup, or else with the saved file.
    fn engine_lost(&mut self) {
        self.engine = None;
        let time = self.ctx.input(|i| i.time);
        let again = time - self.crashed_at < CRASH_LOOP;
        self.crashed_at = time;
        if again || !matches!(self.state, State::Open) {
            if !matches!(self.state, State::Failed(_)) {
                self.state = State::Failed(self.texts.get("error-engine-stopped"));
            }
            return;
        }
        let path = self.file.path.clone();
        let backup = self.session.as_ref().map(|session| session.file(self.doc));
        let backup = backup.filter(|file| file.exists());
        let backup = backup.or_else(|| self.recovered.as_ref().map(|o| o.file.clone()));
        let restored = backup.is_some();
        let lost = self.file.modified && self.file.changes > self.file.backed_up;
        self.file.lock = None;
        self.start(backup.clone().or_else(|| path.clone()), path);
        if let Some(file) = backup {
            self.file.unsaved = true;
            self.recovered = Some(Orphan {
                file,
                original: None,
            });
        }
        self.notice = Some(self.texts.get(match (restored, lost) {
            (true, false) => "restarted-restored",
            (true, true) => "restarted-partly",
            (false, true) => "restarted-lost",
            (false, false) => "restarted",
        }));
    }

    // --- The engine ------------------------------------------------------

    fn send(&mut self, request: &Request) {
        if let Some(engine) = &mut self.engine {
            engine.send(request);
        }
    }

    fn calc(&mut self, request: CalcRequest) {
        let doc = self.doc;
        self.send(&Request::Calc { doc, request });
    }

    fn edit(&mut self, edit: Edit) {
        if !matches!(self.state, State::Open) {
            return;
        }
        // These only change what is selected or how it is shown.
        let looks = match &edit {
            Edit::CommandWith { name, .. } => name == ".uno:GoToCell",
            Edit::Command(name) => [
                ".uno:SelectRow",
                ".uno:SelectColumn",
                ".uno:ViewValueHighlighting",
            ]
            .contains(&name.as_str()),
            _ => false,
        };
        // Only presentations differ from Writer here.
        if common::input::changes_content(&edit, DocKind::Text) && !looks {
            self.mark_changed();
        }
        // The engine does not say when these switches change.
        let asks_again = matches!(&edit, Edit::Command(name) if [
            ".uno:AutomaticCalculation",
            ".uno:ViewValueHighlighting",
        ]
        .contains(&name.as_str()));
        let doc = self.doc;
        self.send(&Request::Edit { doc, edit });
        if asks_again {
            self.refresh_sheets();
        }
    }

    fn ask(&mut self, name: &str, arguments: &Value, want: Want) {
        if !matches!(self.state, State::Open) {
            return;
        }
        if self.asked.is_empty() {
            self.heard = Instant::now();
        }
        self.next_ask += 1;
        let id = self.next_ask;
        self.asked.insert(id, want);
        self.calc(CalcRequest::Ask {
            id,
            name: name.to_owned(),
            arguments: arguments.to_string(),
        });
    }

    /// The buttons of filters move with what is above them.
    fn filters_changed(&mut self) {
        self.filters_due = Some(self.ctx.input(|i| i.time) + 0.05);
    }

    fn receive(&mut self) {
        loop {
            let Some(engine) = &self.engine else { return };
            match engine.replies.try_recv() {
                Ok(reply) => {
                    self.heard = Instant::now();
                    self.handle(reply);
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => return self.engine_lost(),
            }
        }
    }

    fn handle(&mut self, reply: Reply) {
        let current = self.doc;
        match reply {
            Reply::Fatal { message } => {
                let message = self.texts.with("error-engine-start", "detail", &message);
                self.state = State::Failed(message);
            }
            Reply::Failed { doc, message } if doc == current => {
                let message = self.texts.with("error-open", "detail", &message);
                self.state = State::Failed(message);
            }
            Reply::Opened {
                doc, width, height, ..
            } if doc == current => {
                self.state = State::Open;
                self.grid.used = (width, height);
                self.filters_changed();
                self.refresh_sheets();
            }
            Reply::Resized {
                doc, width, height, ..
            } if doc == current => self.grid.used = (width, height),
            Reply::Calc { doc, reply } if doc == current => self.handle_calc(reply),
            Reply::Sidebar { doc, json } if doc == current => {
                self.decks.receive(&self.ctx, &json);
                self.ctx.request_repaint();
            }
            Reply::Invalidated { doc, area, .. } if doc == current => self.grid.invalidate(area),
            Reply::Cursor { doc, area } if doc == current => self.grid.caret = Some(area),
            Reply::Selection { doc, areas } if doc == current => self.grid.blocks = areas,
            Reply::Modified { doc, modified } if doc == current => self.file.modified = modified,
            Reply::Fonts { doc, json } if doc == current => {
                let json: Value = serde_json::from_str(&json).unwrap_or_default();
                let fonts = json["commandValues"].as_object();
                self.fonts = fonts.into_iter().flat_map(|f| f.keys().cloned()).collect();
                self.fonts.sort_by_key(|name| name.to_lowercase());
            }
            Reply::State {
                doc,
                command,
                value,
            } if doc == current => {
                if command.starts_with("FreezePanes") {
                    self.states.0.insert(command, value);
                    // "1 / 0": the count, then the number of the sheet.
                    let count = |name| {
                        let value = self.states.value(name);
                        let count = value.split('/').next().unwrap_or_default();
                        count.trim().parse().unwrap_or_default()
                    };
                    let (columns, rows) = (count("FreezePanesColumn"), count("FreezePanesRow"));
                    self.grid.freeze(columns, rows);
                } else {
                    self.states.0.insert(command, value);
                }
            }
            Reply::Copied { doc, text } if doc == current => {
                self.translator.copied(&text);
                self.ctx.copy_text(text);
            }
            Reply::Saved {
                doc, path, error, ..
            } if doc == current => self.saved(path, error),
            Reply::Exported { doc, path, error } if doc == current => {
                let printing = self.printing.take().is_some_and(|wanted| wanted == path);
                self.notice = match error {
                    Some(error) => Some(self.texts.with("save-failed", "detail", &error)),
                    None if printing => {
                        (self.open_file)(&path);
                        None
                    }
                    None => {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        Some(self.texts.with("exported", "name", &name))
                    }
                };
            }
            Reply::BackedUp {
                doc,
                error,
                generation,
                flushed,
            } if doc == current => {
                if error.is_some() {
                    // Tried again after the next pause.
                    self.file.requested = 0;
                    self.file.last_change = self.ctx.input(|i| i.time);
                } else if flushed {
                    // Without the flush the backup may lack the last input.
                    self.file.backed_up = self.file.backed_up.max(generation);
                }
            }
            // Replies for a document that has been replaced, and Writer's.
            _ => {}
        }
    }

    fn handle_calc(&mut self, reply: CalcReply) {
        match reply {
            CalcReply::Sheets { active, sheets } => {
                self.sheets = sheets;
                self.grid.show_sheet(active);
                self.filters_changed();
                self.refresh_sheets();
            }
            CalcReply::Geometry {
                sheet,
                columns,
                rows,
                density,
            } => {
                self.grid.set_geometry(sheet, columns, rows, density);
                self.filters_changed();
            }
            CalcReply::Tile {
                sheet,
                tile,
                pixels,
            } => self.grid.tile_arrived(&self.ctx, sheet, tile, &pixels),
            CalcReply::Cell(cell) => self.grid.set_cell(cell),
            CalcReply::Address(address) => {
                self.grid.range = lines::parse_range(&address);
                self.address = address;
            }
            CalcReply::Formula(formula) => self.formula = formula,
            CalcReply::Choice(button) => self.grid.choice = button,
            CalcReply::Functions(payload) => self.suggest.listed(&payload),
            CalcReply::Tooltip(payload) => self.suggest.usage(&payload),
            // We draw and drag the square ourselves.
            CalcReply::FillHandle(_) => {}
            CalcReply::Refused { title } => {
                self.notice = Some(self.texts.with("refused", "title", &title));
            }
            CalcReply::Answer { id, json } => {
                let json: Value = serde_json::from_str(&json).unwrap_or_default();
                let Some(want) = self.asked.remove(&id) else {
                    return;
                };
                if let Some(error) = json["Error"].as_str() {
                    self.notice = Some(self.texts.with("helper-failed", "detail", error));
                    return;
                }
                self.answered(want, &json["Result"]);
            }
        }
    }

    fn answered(&mut self, want: Want, result: &Value) {
        match want {
            Want::Sheets => {
                for (command, key) in [
                    ("AutomaticCalculation", "Automatic"),
                    ("ViewValueHighlighting", "Highlight"),
                ] {
                    let on = result[key].as_bool().unwrap_or_default();
                    self.states.0.insert(command.to_owned(), on.to_string());
                }
                let sheets = result["Sheets"].as_array().into_iter().flatten();
                self.tab_colors = sheets
                    .filter_map(|sheet| {
                        let color = i32::try_from(sheet["Color"].as_i64()?).ok()?;
                        let name = sheet["Name"].as_str()?.to_owned();
                        (color >= 0).then_some((name, color))
                    })
                    .collect();
            }
            Want::Nothing => self.filters_changed(),
            Want::Form(form) => {
                let open = forms::Open::new(form, result, &self.texts);
                self.dialog = Some(Dialog::Form(open));
            }
            Want::Tell(message) => {
                let values: Vec<(&str, String)> = result
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(name, value)| (name.as_str(), value.to_string()))
                    .collect();
                let values: Vec<(&str, &str)> =
                    values.iter().map(|(n, v)| (*n, v.as_str())).collect();
                self.notice = Some(self.texts.with_all(message, &values));
                self.filters_changed();
            }
            Want::FormatCells(tab) => {
                let dialog = FormatCells::new(result, tab);
                self.dialog = Some(Dialog::FormatCells(Box::new(dialog)));
            }
            Want::Filters => {
                let number = |value: &Value| value.as_i64().unwrap_or_default() as i32;
                let pivots = result["Pivots"].as_array().into_iter().flatten();
                self.grid.pivots = pivots
                    .filter_map(|range| lines::parse_range(range.as_str()?))
                    .collect();
                let buttons = result["Buttons"].as_array().into_iter().flatten();
                self.grid.pivot_buttons = buttons
                    .filter_map(|button| {
                        Some(grid::PivotButton {
                            table: button[0].as_str()?.to_owned(),
                            fields: button[1]
                                .as_array()?
                                .iter()
                                .filter_map(|name| name.as_str().map(str::to_owned))
                                .collect(),
                            filtered: button[4].as_bool().unwrap_or_default(),
                            column: i32::try_from(button[2].as_i64()?).ok()?,
                            row: i32::try_from(button[3].as_i64()?).ok()?,
                        })
                    })
                    .collect();
                let filters = result["Filters"].as_array().into_iter().flatten();
                self.grid.filters = filters
                    .map(|filter| Filter {
                        range: filter["Range"].as_str().unwrap_or_default().to_owned(),
                        row: number(&filter["Row"]),
                        first: number(&filter["First"]),
                        filtered: filter["Filtered"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(number)
                            .collect(),
                        last: number(&filter["Last"]),
                    })
                    .collect();
            }
            Want::Functions => {
                self.dialog = Some(Dialog::Functions(Functions::new(result)));
            }
            Want::FunctionList => self.function_list = Some(functions::parse(result)),
            Want::Choices(at) => {
                let values = result["Values"].as_array().into_iter().flatten();
                let values = values.filter_map(|v| v.as_str().map(str::to_owned));
                let values: Vec<String> = values.collect();
                self.choices = (!values.is_empty()).then_some((at, values));
            }
            Want::Pivot => {
                let search = self.pivot.take().map(|pane| pane.search);
                self.pivot = pivot::Table::read(&result["Table"]).map(|table| pivot::Pane {
                    table,
                    search: search.unwrap_or_default(),
                });
            }
            Want::PivotSource(change) => {
                let dialog = match change {
                    Some((name, source)) => pivot::Create::new(source, Some(name)),
                    None => {
                        let source = result["Source"].as_str().unwrap_or_default();
                        pivot::Create::new(source.to_owned(), None)
                    }
                };
                self.dialog = Some(Dialog::Pivot(dialog));
            }
            Want::PivotDone => {
                if let Some(problem) = result["Problem"].as_str() {
                    let message = format!("pivot-problem-{problem}");
                    self.notice = Some(self.texts.get(&message));
                }
                self.filters_changed();
                self.refresh_sheets();
                self.ask("pivot_read", &json!({}), Want::Pivot);
            }
            Want::FilterValues => {
                if let Some(popup) = &mut self.popup {
                    popup.answered(result);
                }
            }
        }
    }

    /// Name and state of the workbook, and at the right the command search.
    fn title_row(&mut self, ui: &mut Ui, open: bool, out: &mut Vec<Act>) {
        ui.horizontal(|ui| {
            if open {
                let status = self.texts.get(if self.file.read_only {
                    "read-only"
                } else if self.is_modified() {
                    "unsaved"
                } else {
                    "saved"
                });
                ui.strong(self.name());
                ui.label(egui::RichText::new(format!("– {status}")).weak());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let texts = &self.texts;
                let found = |query: &str| (commands::search(texts, query), Vec::new());
                if let Some(id) = self.palette.show(ui, texts, found) {
                    out.push(Act::Run(command(id)));
                }
            });
        });
    }

    // --- Commands --------------------------------------------------------

    fn perform(&mut self, act: Act) {
        match act {
            Act::Run(command) => self.run_command(command),
            Act::Uno { name, arguments } => self.edit(Edit::CommandWith {
                name: name.to_owned(),
                arguments,
            }),
            Act::Ask {
                name,
                mut arguments,
            } => {
                self.mark_changed();
                let want = if name.starts_with("pivot_") {
                    // The helper writes these into the table.
                    arguments["Captions"] = pivot::captions(&self.texts);
                    Want::PivotDone
                } else {
                    Want::Nothing
                };
                self.ask(name, &arguments, want);
                if name == "sheet_color" {
                    self.refresh_sheets();
                }
            }
            Act::Edit(edit) => self.edit(edit),
            Act::Sheet(number) => self.show_sheet(number),
            Act::Open(path) => self.open(path),
            Act::Rename(name) => {
                self.dialog = Some(Dialog::Rename(name.clone(), name, true));
            }
        }
    }

    fn show_sheet(&mut self, number: i32) {
        self.finish_editing();
        self.calc(CalcRequest::Sheet(number));
    }

    /// What is being typed counts, as when leaving a cell in Excel.
    fn finish_editing(&mut self) {
        if self.grid.editing {
            // Return, with the cell the cursor goes to left out of it.
            self.edit(Edit::Key {
                character: 13,
                code: 1280,
            });
        }
    }

    fn run_command(&mut self, command: &'static Command) {
        let open = matches!(self.state, State::Open);
        match command.run {
            Run::Own(own) => self.run_own(own, open),
            _ if !open => {}
            Run::Uno(name) => self.edit(Edit::Command(name.to_owned())),
            Run::UnoWith(name, arguments) => self.edit(Edit::CommandWith {
                name: name.to_owned(),
                arguments: arguments.to_owned(),
            }),
            Run::Ask(name, arguments) => {
                self.mark_changed();
                let arguments = serde_json::from_str(arguments).unwrap_or_default();
                self.ask(name, &arguments, Want::Nothing);
            }
            Run::Form(form) => match form.read {
                "" => self.answered(Want::Form(form), &Value::Null),
                read => self.ask(read, &json!({}), Want::Form(form)),
            },
        }
    }

    fn run_own(&mut self, own: Own, open: bool) {
        match own {
            Own::New => self.new_document(),
            Own::Open => self.request(After::ChooseFile),
            Own::Close => self.request(After::CloseDocument),
            Own::ZoomIn => self
                .grid
                .set_zoom(((self.grid.zoom * 10.0).floor() + 1.0) / 10.0),
            Own::ZoomOut => self
                .grid
                .set_zoom(((self.grid.zoom * 10.0).ceil() - 1.0) / 10.0),
            Own::Zoom100 => self.grid.set_zoom(1.0),
            Own::FormulaBar => self.show_formula ^= true,
            Own::DarkMode => {
                self.dark ^= true;
                common::theme::apply(&self.ctx, self.dark);
            }
            Own::CommandSearch => self.palette.focus = true,
            Own::Options => {
                self.settings.reload();
                self.dialog = Some(Dialog::Options(self.settings.context_icons, true));
            }
            Own::Sidebar => {
                let open = self.settings.sidebar.is_none();
                self.open_deck(open.then_some("properties"));
            }
            // The rest needs a document.
            _ if !open => {}
            Own::Extensions => self.decks.open_manager(),
            Own::Save => self.save(),
            Own::SaveAs => self.save_as(),
            Own::ExportPdf => self.export_pdf(),
            Own::Print => self.print(),
            Own::Functions => self.ask("functions", &json!({}), Want::Functions),
            Own::PivotCreate => {
                self.pivot_closed = false;
                self.ask("pivot_source", &json!({}), Want::PivotSource(None));
            }
            Own::PivotRefresh => {
                if let Some(pane) = &self.pivot {
                    let arguments = json!({"Name": pane.table.name});
                    self.perform(Act::ask("pivot_refresh", arguments));
                }
            }
            Own::PivotDelete => {
                if let Some(pane) = &self.pivot {
                    let arguments = json!({"Name": pane.table.name});
                    self.perform(Act::ask("pivot_delete", arguments));
                }
            }
            Own::PivotSource => {
                if let Some(pane) = &self.pivot {
                    let change = (pane.table.name.clone(), pane.table.source.clone());
                    let want = Want::PivotSource(Some(change));
                    self.ask("pivot_source", &json!({}), want);
                }
            }
            Own::PivotFields => self.pivot_closed = !self.pivot_closed,
            Own::PivotGrand(rows, columns) => self.change_pivot(|table| {
                table.row_grand = rows;
                table.column_grand = columns;
            }),
            Own::PivotSubtotals(on) => self.change_pivot(|table| table.subtotals = on),
            Own::Cut => self.edit(Edit::Cut),
            Own::Copy => self.edit(Edit::Copy),
            Own::Paste => self.ctx.send_viewport_cmd(ViewportCommand::RequestPaste),
            Own::PasteValues => {
                self.values_until = Some(self.ctx.input(|i| i.time) + 1.0);
                self.ctx.send_viewport_cmd(ViewportCommand::RequestPaste);
            }
            Own::FormatCells(tab) => self.ask("cell", &json!({}), Want::FormatCells(tab)),
            Own::FontStep { up } => {
                let current = self.states.value("FontHeight").parse().unwrap_or(11.0);
                let size = common::keys::next_size(current, up);
                self.perform(Act::font_size(&size.to_string()));
            }
            Own::InsertSheet => {
                let index = self.grid.sheet + 1;
                let mut number = self.sheets.len() + 1;
                let mut name = String::new();
                while name.is_empty() || self.sheets.iter().any(|s| s.name == name) {
                    let count = number.to_string();
                    name = self.texts.with("sheet-name", "number", &count);
                    number += 1;
                }
                let arguments = json!({"Name": name, "Index": index});
                self.perform(Act::ask("sheet_insert", arguments));
            }
            Own::NextSheet | Own::PreviousSheet => {
                let step = if own == Own::NextSheet { 1 } else { -1 };
                let mut number = self.grid.sheet + step;
                while let Some(sheet) = self.sheets.get(number as usize) {
                    if sheet.visible {
                        return self.show_sheet(number);
                    }
                    number += step;
                }
            }
            Own::Chart(kind) => {
                let name = self.texts.get("chart-name");
                self.perform(Act::ask("chart", json!({"Kind": kind, "Name": name})));
            }
            Own::StackedChart(kind) => {
                let name = self.texts.get("chart-name");
                let arguments = json!({"Kind": kind, "Name": name, "Stacked": true});
                self.perform(Act::ask("chart", arguments));
            }
        }
    }

    fn act_on(&mut self, action: Action) {
        match action {
            Action::Edit(edit) => {
                // A click elsewhere ends what is typed into the formula bar.
                self.edit(edit);
            }
            Action::Select(cells) => self.go_to(&cells),
            Action::SelectAll => self.run("select-all"),
            Action::Fill { source, target } => {
                let arguments = json!({"Source": source.name(), "Target": target.name()});
                self.perform(Act::ask("fill", arguments));
            }
            Action::Resize {
                columns,
                first,
                last,
                size,
            } => {
                // From twips to 1/100 mm.
                let size = size.map_or(0, |s| ((f64::from(s) * 127.0 / 72.0) as i64).max(1));
                let (range, name) = match columns {
                    true => (((first, 0), (last, 0)), "Width"),
                    false => (((0, first), (0, last)), "Height"),
                };
                let range = lines::Range {
                    first: range.0,
                    last: range.1,
                };
                let mut arguments = json!({"Range": range.name()});
                arguments[name] = size.into();
                self.perform(Act::ask("size", arguments));
            }
            Action::Filter { index, column } => self.open_filter(index, column),
            Action::PivotList(index) => self.open_pivot_list(index),
            Action::Choose => self.choose(),
        }
    }

    fn open_filter(&mut self, index: usize, column: i32) {
        let Some(filter) = self.grid.filters.get(index).cloned() else {
            return;
        };
        let at = self.cell_rect(column, filter.row).left_bottom();
        let popup = Popup::new(filter, column, at);
        let (name, question) = popup.question();
        self.popup = Some(popup);
        self.ask(name, &question, Want::FilterValues);
    }

    fn open_pivot_list(&mut self, index: usize) {
        let Some(button) = self.grid.pivot_buttons.get(index).cloned() else {
            return;
        };
        let cell = self.cell_rect(button.column, button.row);
        let popup = Popup::pivot(button.table, button.fields, cell.left_bottom());
        let (name, question) = popup.question();
        self.popup = Some(popup);
        self.ask(name, &question, Want::FilterValues);
    }

    /// The field list follows the cursor.
    fn follow_pivot(&mut self) {
        let at = self.grid.cell.and_then(|cell| {
            let holds = |p: &&lines::Range| p.contains(cell.column, cell.row);
            self.grid.pivots.iter().find(holds).copied()
        });
        // While a cell is edited there is none; leave things as they are.
        if self.grid.editing || at == self.pivot_at {
            return;
        }
        self.pivot_at = at;
        if at.is_some() {
            self.ask("pivot_read", &json!({}), Want::Pivot);
        } else {
            self.pivot = None;
        }
    }

    /// Sends the layout of the field list.
    fn change_pivot(&mut self, change: impl FnOnce(&mut pivot::Table)) {
        let Some(pane) = &mut self.pivot else { return };
        change(&mut pane.table);
        let arguments = pane.table.arguments();
        self.perform(Act::ask("pivot_change", arguments));
    }

    /// The list of the active cell: a filter, or what the validation allows.
    fn choose(&mut self) {
        let Some(cell) = self.grid.cell else { return };
        let on = |f: &Filter| f.row == cell.row && (f.first..=f.last).contains(&cell.column);
        if let Some(index) = self.grid.filters.iter().position(on) {
            self.open_filter(index, cell.column);
        } else {
            let at = self.cell_rect(cell.column, cell.row).left_bottom();
            self.ask("choices", &json!({}), Want::Choices(at));
        }
    }

    // --- Drawing ---------------------------------------------------------

    fn is_busy(&self) -> bool {
        self.confirm.is_some()
            || self.overwrite.is_some()
            || self.dialog.is_some()
            || self.popup.is_some()
            || self.choices.is_some()
            || !self.orphans.is_empty()
            || self.decks.busy()
    }

    fn keys(&mut self, ctx: &egui::Context) {
        // A text field gets its own keys; only commands of the window remain.
        let elsewhere = !self.focused && ctx.memory(|m| m.focused()).is_some();
        for i in 0..self.shortcuts.len() {
            let (modifiers, key, command) = self.shortcuts[i];
            if elsewhere && !matches!(command.run, Run::Own(_)) {
                continue;
            }
            // While a cell is typed into, a space is a space.
            if key == Key::Space && self.grid.editing {
                continue;
            }
            if ctx.input_mut(|input| input.consume_key(modifiers, key)) {
                if key == Key::Space {
                    ctx.input_mut(|input| {
                        input
                            .events
                            .retain(|e| !matches!(e, Event::Text(text) if text == " "));
                    });
                }
                self.run_command(command);
            }
        }
    }

    /// Keys, clipboard and input method while the sheet has the keyboard.
    fn typed(&mut self, ui: &Ui) {
        let mut events = Vec::new();
        for event in ui.input(|i| i.events.clone()) {
            events.extend(self.suggest.follow(event, self.grid.editing));
        }
        for event in events {
            if let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            {
                if key == Key::ArrowDown && modifiers.alt {
                    self.choose();
                    continue;
                }
                if let Some(code) = grid::function_key(key).filter(|_| modifiers.is_none()) {
                    self.edit(Edit::Key { character: 0, code });
                    continue;
                }
            }
            let edit = self.translator.translate(&event);
            // What is on the clipboard comes from here, or else from outside.
            let here = matches!(&edit, Some(Edit::Command(name)) if name == ".uno:Paste");
            let values = (here || matches!(edit, Some(Edit::Paste(_))))
                && self
                    .values_until
                    .take()
                    .is_some_and(|until| ui.input(|i| i.time) <= until);
            match edit {
                Some(_) if here && values => self.edit(Edit::CommandWith {
                    name: ".uno:InsertContents".into(),
                    arguments: commands::PASTE_VALUES.into(),
                }),
                // LibreOffice would ask how to import it, see the engine.
                Some(Edit::Paste(text)) if !self.grid.editing => {
                    let arguments = json!({"Text": text, "Plain": values});
                    self.perform(Act::ask("paste_text", arguments));
                }
                Some(Edit::Paste(text)) => {
                    let line = text.lines().next().unwrap_or_default().to_owned();
                    self.edit(Edit::Paste(line));
                }
                Some(edit) => self.edit(edit),
                None => {}
            }
        }
    }

    fn formula_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let mut address = self.address_typed.clone().unwrap_or(self.address.clone());
            let name = ui.add(egui::TextEdit::singleline(&mut address).desired_width(90.0));
            dialogs::named(&name, self.texts.get("name-box"));
            if name.has_focus() {
                self.address_typed = Some(address.clone());
            }
            if name.lost_focus() {
                self.address_typed = None;
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    self.go_to(&address.to_uppercase());
                }
            }
            ui.separator();
            let mut formula = self.formula_typed.clone().unwrap_or(self.formula.clone());
            let field = egui::TextEdit::singleline(&mut formula)
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Monospace);
            let field = ui.add(field);
            dialogs::named(&field, self.texts.get("formula-bar"));
            if std::mem::take(&mut self.focus_formula) {
                field.request_focus();
                // The text cursor goes behind the text.
                let mut state = egui::TextEdit::load_state(ui.ctx(), field.id).unwrap_or_default();
                let end = egui::text::CCursor::new(formula.chars().count());
                let range = egui::text::CCursorRange::one(end);
                state.cursor.set_char_range(Some(range));
                state.store(ui.ctx(), field.id);
            }
            if field.gained_focus() && self.grid.editing {
                // The text comes along; LibreOffice stops editing.
                self.edit(Edit::Key {
                    character: 0,
                    code: 1281,
                });
            }
            if field.has_focus() {
                self.formula_typed = Some(formula.clone());
            }
            if field.lost_focus()
                && let Some(typed) = self.formula_typed.take()
                && !ui.input(|i| i.key_pressed(Key::Escape))
                && typed != self.formula
            {
                self.enter(&typed);
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    self.edit(Edit::Key {
                        character: 0,
                        code: 1024,
                    });
                }
            }
        });
    }

    fn sheet_tabs(&mut self, ui: &mut Ui, out: &mut Vec<Act>) {
        egui::ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal(|ui| {
                for (number, sheet) in self.sheets.iter().enumerate() {
                    if !sheet.visible {
                        continue;
                    }
                    let number = number as i32;
                    let on = number == self.grid.sheet;
                    let tab = ui.selectable_label(on, &sheet.name);
                    if let Some(&color) = self.tab_colors.get(&sheet.name) {
                        let line = egui::Stroke::new(3.0, rgb(color));
                        ui.painter()
                            .hline(tab.rect.x_range(), tab.rect.bottom() - 1.5, line);
                    }
                    if tab.double_clicked() {
                        out.push(Act::Rename(sheet.name.clone()));
                    } else if tab.clicked() || tab.secondary_clicked() {
                        out.push(Act::Sheet(number));
                    }
                    tab.context_menu(|ui| self.sheet_menu(ui, number, sheet, out));
                }
                let plus = ui.button("+").on_hover_text(self.texts.get("insert-sheet"));
                if plus.clicked() {
                    out.push(Act::Run(command("insert-sheet")));
                }
            });
        });
    }

    fn sheet_menu(&self, ui: &mut Ui, number: i32, sheet: &Sheet, out: &mut Vec<Act>) {
        let name = &sheet.name;
        let count = self.sheets.len() as i32;
        let copy = format!("{name} (2)");
        let entries = [
            ("sheet-rename", true, Act::Rename(name.clone())),
            (
                "sheet-delete",
                count > 1,
                Act::ask("sheet_remove", json!({"Name": name})),
            ),
            (
                "sheet-left",
                number > 0,
                Act::ask("sheet_move", json!({"Name": name, "Index": number - 1})),
            ),
            (
                "sheet-right",
                number + 1 < count,
                Act::ask("sheet_move", json!({"Name": name, "Index": number + 2})),
            ),
            (
                "sheet-copy",
                true,
                Act::ask(
                    "sheet_move",
                    json!({"Name": name, "Index": number + 1, "Copy": true, "New": copy}),
                ),
            ),
            (
                "sheet-hide",
                count > 1,
                Act::ask("sheet_show", json!({"Name": name, "Visible": false})),
            ),
        ];
        for (key, possible, act) in entries {
            let icon = match key {
                "sheet-rename" => "text-box",
                "sheet-delete" => "reject",
                "sheet-left" => "previous-change",
                "sheet-right" => "next-change",
                "sheet-copy" => "object-duplicate",
                _ => "slide-hide",
            };
            let name = self.texts.get(key);
            let entry = (icon, name.as_str());
            if common::icons::menu_entry(ui, &self.texts, entry, None, false, possible).clicked() {
                out.push(act);
                ui.close();
            }
        }
        let label = self.texts.get("sheet-color");
        common::icons::submenu(ui, &self.texts, ("shading", &label), |ui| {
            let mut chosen = None;
            if ui.button(self.texts.get("no-color")).clicked() {
                chosen = Some(-1);
            }
            egui::Grid::new("tab-colors")
                .spacing(egui::vec2(2.0, 2.0))
                .show(ui, |ui| {
                    for (place, color) in COLORS.into_iter().enumerate() {
                        let swatch = egui::Button::new("")
                            .fill(rgb(color))
                            .stroke(egui::Stroke::new(1.0, egui::Color32::from_gray(128)))
                            .min_size(egui::Vec2::splat(18.0));
                        let swatch = ui.add(swatch);
                        dialogs::named(&swatch, format!("#{color:06x}"));
                        if swatch.clicked() {
                            chosen = Some(color);
                        }
                        if place % 6 == 5 {
                            ui.end_row();
                        }
                    }
                });
            if let Some(color) = chosen {
                let arguments = json!({"Name": name, "Color": color});
                out.push(Act::ask("sheet_color", arguments));
                ui.close();
            }
        });
        for hidden in self.sheets.iter().filter(|s| !s.visible) {
            let label = self.texts.with("sheet-show", "name", &hidden.name);
            let entry = ("view-normal", label.as_str());
            if common::icons::menu_entry(ui, &self.texts, entry, None, false, true).clicked() {
                let arguments = json!({"Name": hidden.name, "Visible": true});
                out.push(Act::ask("sheet_show", arguments));
                ui.close();
            }
        }
    }

    fn status(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let key = if self.grid.editing {
                "status-edit"
            } else {
                "status-ready"
            };
            ui.label(self.texts.get(key));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut zoom = self.grid.zoom;
                ui.label(format!("{:.0} %", zoom * 100.0));
                let slider = egui::Slider::new(&mut zoom, ZOOM_MIN..=ZOOM_MAX);
                if ui.add(slider.logarithmic(true).show_value(false)).changed() {
                    self.grid.set_zoom(zoom);
                }
                ui.separator();
                ui.label(self.states.value("StateTableCell"));
            });
        });
    }

    /// The entries that the validation of the active cell allows.
    fn show_choices(&mut self, ctx: &egui::Context) {
        let Some((at, values)) = self.choices.take() else {
            return;
        };
        let mut chosen = None;
        let area = egui::Area::new(egui::Id::unique("choices"))
            .order(egui::Order::Foreground)
            .fixed_pos(at)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(200.0)
                        .show(ui, |ui| {
                            for value in &values {
                                if ui.selectable_label(false, value).clicked() {
                                    chosen = Some(value.clone());
                                }
                            }
                        });
                });
            });
        if let Some(value) = chosen {
            return self.enter(&value);
        }
        let inside = area.response.rect;
        let outside = ctx.input(|i| {
            let at = i.pointer.interact_pos();
            i.pointer.any_pressed() && at.is_some_and(|p| !inside.contains(p))
        });
        if !outside && !ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.choices = Some((at, values));
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        self.show_choices(ctx);
        if let Some(popup) = &mut self.popup {
            let mut out = Vec::new();
            let open = popup.show(ctx, &self.texts, &mut out);
            let question = std::mem::take(&mut popup.ask_again).then(|| popup.question());
            if !open {
                self.popup = None;
            }
            if let Some((name, question)) = question {
                self.ask(name, &question, Want::FilterValues);
            }
            for act in out {
                self.perform(act);
            }
        }
        let keep = match &mut self.dialog {
            None => true,
            Some(Dialog::Form(open)) => {
                let form = open.form;
                let mut values = None;
                let keep = open.show(ctx, &self.texts, &mut values);
                if let Some(values) = values {
                    self.submit(form, values);
                }
                keep
            }
            Some(Dialog::FormatCells(dialog)) => {
                let mut out = Vec::new();
                let keep = dialog.show(ctx, &self.texts, &self.fonts, &mut out);
                for (name, arguments) in out {
                    self.perform(Act::ask(name, arguments));
                }
                keep
            }
            Some(Dialog::Functions(dialog)) => {
                let mut name = None;
                let keep = dialog.show(ctx, &self.texts, &mut name);
                if let Some(name) = name {
                    self.begin_function(&name);
                }
                keep
            }
            Some(Dialog::Pivot(create)) => match create.show(ctx, &self.texts) {
                None => true,
                Some(asked) => {
                    if let Some((name, arguments)) = asked {
                        self.pivot_closed = false;
                        self.perform(Act::ask(name, arguments));
                    }
                    false
                }
            },
            Some(Dialog::Options(icons, fresh)) => {
                let shape = Shape::new(self.texts.get("options-title"), 360.0);
                let first = std::mem::take(fresh);
                let label = self.texts.get("options-context-icons");
                let answer = dialogs::modal(ctx, &self.texts, shape, first, |ui| {
                    ui.checkbox(icons, label);
                });
                if answer == Some(Answer::Ok) {
                    self.settings.reload();
                    self.settings.context_icons = *icons;
                    self.settings.save();
                }
                answer.is_none()
            }
            Some(Dialog::Rename(old, new, fresh)) => {
                let mut shape = Shape::new(self.texts.get("sheet-rename"), 300.0);
                // What Excel forbids in the name of a sheet.
                let wrong = |c: char| "\\/?*[]:".contains(c);
                shape.ok_enabled = !new.trim().is_empty()
                    && new.chars().count() <= 31
                    && !new.contains(wrong)
                    && !self.sheets.iter().any(|s| s.name == *new && s.name != *old);
                let first = std::mem::take(fresh);
                let answer = dialogs::modal(ctx, &self.texts, shape, first, |ui| {
                    dialogs::field(ui, new, 280.0, first);
                });
                if answer == Some(Answer::Ok) {
                    let arguments = json!({"Name": old.clone(), "New": new.trim()});
                    self.perform(Act::ask("sheet_rename", arguments));
                }
                answer.is_none()
            }
        };
        if !keep {
            self.dialog = None;
        }
    }

    fn submit(&mut self, form: &'static forms::Form, values: Map<String, Value>) {
        if form.run.starts_with(".uno:") {
            let values: Vec<(&str, &str, Value)> = values
                .iter()
                .map(|(name, value)| (name.as_str(), "string", value.clone()))
                .collect();
            return self.perform(Act::uno(form.run, &values));
        }
        // Searching only moves the cursor; there is nothing to save then.
        if form.run != "find" {
            self.mark_changed();
        }
        let want = match form.done {
            "" => Want::Nothing,
            message => Want::Tell(message),
        };
        self.ask(form.run, &values.into(), want);
    }

    /// The questions about unsaved, changed and recovered files.
    fn questions(&mut self, ctx: &egui::Context) {
        if let Some(after) = self.confirm.clone() {
            let text = self.texts.with("unsaved-text", "name", &self.name());
            let mut shape = Shape::new(self.texts.get("unsaved-title"), 440.0);
            shape.ok = Some(self.texts.get("unsaved-save"));
            shape.second = Some(self.texts.get("unsaved-discard"));
            if let Some(answer) = self.question(ctx, "unsaved", shape, &text) {
                self.confirm = None;
                match answer {
                    Answer::Ok => {
                        self.after_save = Some(after);
                        self.save();
                    }
                    Answer::Extra => {
                        self.file.modified = false;
                        self.file.unsaved = false;
                        self.go_on(after);
                    }
                    Answer::Cancel => {}
                }
            }
        } else if let Some(path) = self.overwrite.clone() {
            let text = self.texts.with("changed-text", "name", &self.name());
            let mut shape = Shape::new(self.texts.get("changed-title"), 440.0);
            shape.ok = Some(self.texts.get("save-as"));
            shape.second = Some(self.texts.get("changed-overwrite"));
            if let Some(answer) = self.question(ctx, "overwrite", shape, &text) {
                self.overwrite = None;
                match answer {
                    Answer::Ok => self.save_as(),
                    Answer::Extra => {
                        self.file.seen = stamp(&path);
                        self.save_to(path);
                    }
                    Answer::Cancel => self.after_save = None,
                }
            }
        } else if let Some(orphan) = self.orphans.first().cloned() {
            let name = orphan.original.as_deref().and_then(Path::file_name);
            let name = name.map(|n| n.to_string_lossy().into_owned());
            let name = name.unwrap_or_else(|| self.texts.get("untitled-sheet"));
            let text = self.texts.with("recovery-text", "name", &name);
            let mut shape = Shape::new(self.texts.get("recovery-title"), 440.0);
            shape.ok = Some(self.texts.get("recovery-restore"));
            shape.second = Some(self.texts.get("recovery-discard"));
            shape.cancel = Some(self.texts.get("recovery-later"));
            match self.question(ctx, "recovery", shape, &text) {
                Some(Answer::Ok) => {
                    // The others are offered at the next start.
                    self.orphans.clear();
                    self.load(Some(orphan.file.clone()), orphan.original.clone());
                    self.file.unsaved = true;
                    self.recovered = Some(orphan);
                }
                Some(Answer::Extra) => {
                    orphan.remove();
                    self.orphans.remove(0);
                }
                Some(Answer::Cancel) => self.orphans.clear(),
                None => {}
            }
        }
    }

    fn question(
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

    /// Starts a formula with the function in the formula bar.
    fn begin_function(&mut self, name: &str) {
        self.formula_typed = Some(format!("={name}("));
        self.show_formula = true;
        self.focus_formula = true;
    }

    /// Opens a deck of the sidebar by its id, or closes the sidebar.
    pub fn open_deck(&mut self, id: Option<&str>) {
        self.settings
            .change(|settings| settings.sidebar = id.map(str::to_owned));
    }

    /// The pictures the Gallery deck shows.
    pub fn gallery_titles(&self) -> Vec<String> {
        self.decks.gallery_titles()
    }

    /// What is in the formula bar while it is typed into.
    pub fn typed_formula(&self) -> Option<&str> {
        self.formula_typed.as_deref()
    }

    fn sidebar(&mut self, ui: &mut Ui, out: &mut Vec<Act>) {
        let open = self.settings.sidebar.clone();
        let mut requests = self.decks.refresh(&self.ctx, open.as_deref());
        if open.as_deref() == Some("functions") && !self.functions_asked {
            self.functions_asked = true;
            self.ask("functions", &json!({}), Want::FunctionList);
        }
        let deck = |id: &str, icon, key| common::sidebar::Deck {
            id: id.to_owned(),
            icon,
            name: self.texts.get(key),
            picture: None,
        };
        let mut decks = vec![deck("properties", "options", "sidebar-properties")];
        decks.extend(self.decks.list(&self.texts));
        // Before those of extensions, as in LibreOffice.
        decks.insert(4, deck("functions", "symbol", "sidebar-functions"));
        let mut now = open.clone();
        let mut chosen = None;
        let busy = self.is_busy();
        common::sidebar::show(ui, &self.texts, &decks, &mut now, |ui, id| {
            ui.add_enabled_ui(!busy, |ui| match id {
                "properties" => Draw {
                    texts: &self.texts,
                    states: &self.states,
                    fonts: &self.fonts,
                    out,
                }
                .properties(ui),
                "functions" => match &self.function_list {
                    Some(list) => chosen = self.functions_deck.show(ui, &self.texts, list),
                    None => {
                        ui.spinner();
                    }
                },
                _ => requests.extend(self.decks.show(ui, &self.texts, id)),
            });
        });
        if let Some(name) = chosen {
            self.begin_function(&name);
        }
        if now != open {
            self.open_deck(now.as_deref());
        }
        self.tell_sidebar(requests);
    }

    fn tell_sidebar(&mut self, requests: Vec<String>) {
        let doc = self.doc;
        for action in requests {
            self.send(&Request::Sidebar { doc, action });
        }
    }

    /// The Extension Manager.
    fn sidebar_windows(&mut self, ctx: &egui::Context) {
        let windows = self.decks.windows(ctx, &self.texts);
        self.tell_sidebar(windows.requests);
        if !windows.restart {
            return;
        }
        // Only a saved document is safe to reopen.
        if self.is_modified() {
            self.notice = Some(self.texts.get("extensions-save-first"));
            return;
        }
        let path = self.file.path.clone();
        self.engine = None;
        self.load(path.clone(), path);
    }

    fn pivot_pane(&mut self, ui: &mut Ui) {
        let busy = self.is_busy();
        let Some(pane) = &mut self.pivot else { return };
        let panel = egui::Panel::right("pivot-pane")
            .default_size(300.0)
            .resizable(true);
        let done = panel.show(ui, |ui| {
            ui.add_enabled_ui(!busy, |ui| pane.show(ui, &self.texts))
                .inner
        });
        match done.inner {
            pivot::Done::Nothing => {}
            pivot::Done::Changed => self.change_pivot(|_| {}),
            pivot::Done::Close => self.pivot_closed = true,
        }
    }

    fn suggestions(&mut self, ctx: &egui::Context) {
        let editing = self.grid.editing;
        // The first keys of a cell arrive before it is known to be edited.
        if self.was_editing && !editing {
            self.suggest.clear();
        }
        self.was_editing = editing;
        if let Some(at) = self.grid.caret_at.filter(|_| editing) {
            for event in self.suggest.show(ctx, at) {
                if let Some(edit) = self.translator.translate(&event) {
                    self.edit(edit);
                }
            }
        }
    }

    /// Draws the whole window into `ui`.
    pub fn show(&mut self, ui: &mut Ui) {
        common::icons::set_menu_icons(ui.ctx(), self.settings.context_icons);
        let ctx = ui.ctx().clone();
        self.receive();
        if ctx.input(|i| i.viewport().close_requested()) && !self.closing && self.is_modified() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.confirm = Some(After::CloseWindow);
        }
        if let Some(due) = self.filters_due {
            let wait = due - ctx.input(|i| i.time);
            if wait <= 0.0 {
                self.filters_due = None;
                self.ask("filters", &json!({}), Want::Filters);
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(wait));
            }
        }
        if !self.asked.is_empty() {
            if self.heard.elapsed() > STUCK {
                self.asked.clear();
                self.kill_engine();
            }
            ctx.request_repaint_after(Duration::from_secs(5));
        }
        let busy = self.is_busy();
        if !busy {
            let dropped =
                ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
            if let Some(path) = dropped {
                self.open(path);
            }
            self.keys(&ctx);
        }

        let mut out = Vec::new();
        let open = matches!(self.state, State::Open);
        egui::Panel::top("title").show(ui, |ui| self.title_row(ui, open, &mut out));
        egui::Panel::top("ribbon").show(ui, |ui| {
            let mut draw = Draw {
                texts: &self.texts,
                states: &self.states,
                fonts: &self.fonts,
                out: &mut out,
            };
            let pivot = self.pivot.is_some();
            self.ribbon
                .show(ui, open, pivot, &self.recent.files, &mut draw);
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
        if open && self.show_formula {
            egui::Panel::top("formula").show(ui, |ui| self.formula_bar(ui));
        }
        if open {
            egui::Panel::bottom("status").show(ui, |ui| self.status(ui));
            egui::Panel::bottom("sheets").show(ui, |ui| self.sheet_tabs(ui, &mut out));
        }
        // First, so that it is at the very edge.
        if open {
            self.sidebar(ui, &mut out);
        }
        if open && !self.pivot_closed {
            self.pivot_pane(ui);
        }
        let mut actions = Vec::new();
        let was_focused = self.focused;
        self.focused = false;
        // Filled: a window starts out nearly black behind what is not painted.
        let background = egui::Frame::new().fill(ui.visuals().panel_fill);
        let empty = egui::CentralPanel::default().frame(background);
        empty.show(ui, |ui| match &self.state {
            State::Empty => {
                ui.centered_and_justified(|ui| ui.label(self.texts.get("open-hint")));
            }
            State::Loading => {
                ui.centered_and_justified(|ui| ui.spinner());
            }
            State::Failed(message) => {
                let color = ui.visuals().error_fg_color;
                ui.centered_and_justified(|ui| ui.colored_label(color, message));
            }
            State::Open => {
                let Some(engine) = &mut self.engine else {
                    return;
                };
                let mut draw = Draw {
                    texts: &self.texts,
                    states: &self.states,
                    fonts: &self.fonts,
                    out: &mut out,
                };
                let in_pivot = self.pivot.is_some();
                let menu = |ui: &mut Ui| {
                    let pivot: &[&str] = match in_pivot {
                        true => &PIVOT_MENU,
                        false => &[],
                    };
                    for &id in CELL_MENU.iter().chain(pivot) {
                        match id {
                            "" => drop(ui.separator()),
                            id => draw.context_entry(ui, id),
                        }
                    }
                };
                let mut send = |request: &Request| engine.send(request);
                let (did, focused, cells) =
                    self.grid
                        .show(ui, &self.texts, self.doc, !busy, &mut send, menu);
                actions = did;
                self.focused = focused;
                self.cells = cells;
            }
        });
        if !busy {
            for action in actions {
                self.act_on(action);
            }
            // The key that has just left a text field is not for the sheet.
            if self.focused && was_focused {
                self.typed(ui);
            }
        }
        for act in out {
            self.perform(act);
        }
        self.suggestions(&ctx);
        self.follow_pivot();
        self.back_up();
        self.dialogs(&ctx);
        self.questions(&ctx);
        if open {
            self.sidebar_windows(&ctx);
        }
        let star = if self.is_modified() { "*" } else { "" };
        let program = self.texts.get("program-calc");
        let title = format!("{}{star} – {program}", self.name());
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }
}

/// The menu of a right click on cells; "" is a line.
const CELL_MENU: [&str; 15] = [
    "cut",
    "copy",
    "paste",
    "paste-values",
    "",
    "insert-rows",
    "insert-columns",
    "delete-rows",
    "delete-columns",
    "clear-contents",
    "",
    "sort-ascending",
    "sort-descending",
    "",
    "format-cells",
];

/// What the menu adds inside a PivotTable.
const PIVOT_MENU: [&str; 4] = ["", "pivot-refresh", "pivot-delete", "pivot-fields"];

impl common::window::Window for SheetEditor {
    fn show(&mut self, ui: &mut Ui) {
        SheetEditor::show(self, ui);
    }

    fn is_complete(&self) -> bool {
        SheetEditor::is_complete(self)
    }

    fn describe(&self) -> String {
        format!(
            "error {:?}, notice {:?}, at {:?}, formula {:?}, complete {}",
            self.error(),
            self.notice(),
            self.address(),
            self.formula(),
            self.is_complete(),
        )
    }
}

impl eframe::App for SheetEditor {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use fluent_bundle::FluentResource;

    use super::*;

    /// Messages and their attributes.
    fn keys(source: &str) -> BTreeSet<String> {
        assert!(FluentResource::try_new(source.to_owned()).is_ok());
        let mut message = "";
        let mut keys = BTreeSet::new();
        for line in source.lines().filter(|line| !line.starts_with('#')) {
            let Some((key, _)) = line.split_once(" =") else {
                continue;
            };
            if let Some(attribute) = key.strip_prefix("    .") {
                keys.insert(format!("{message}.{attribute}"));
            } else if !key.starts_with(' ') {
                message = key;
                keys.insert(key.to_owned());
            }
        }
        keys
    }

    #[test]
    fn no_message_is_defined_twice() {
        for (common, own) in common::i18n::LANGUAGES.iter().zip(LANGUAGES) {
            common::i18n::check::defined_once(&[common.1, own.1]);
        }
    }

    #[test]
    fn both_languages_define_the_same_messages() {
        assert_eq!(keys(LANGUAGES[0].1), keys(LANGUAGES[1].1));
    }

    #[test]
    fn every_message_in_the_code_exists() {
        let texts = texts("de");
        let code = [
            include_str!("lib.rs"),
            include_str!("grid.rs"),
            include_str!("filter.rs"),
            include_str!("format.rs"),
            include_str!("ribbon.rs"),
            include_str!("deck_functions.rs"),
        ]
        .concat();
        // In parts, so that this test does not find itself.
        for call in ["get", "with", "with_all"] {
            for rest in code.split(&format!("texts.{call}(\"")).skip(1) {
                let key = rest.split('"').next().unwrap();
                assert_ne!(texts.get(key), key, "unknown message");
            }
        }
        // Tables name their messages after these fields.
        for command in commands::COMMANDS {
            let Run::Form(form) = command.run else {
                continue;
            };
            let mut used = vec![form.title];
            if !form.done.is_empty() {
                used.push(form.done);
            }
            for field in form.fields {
                used.push(field.label);
                if let forms::Kind::Choice(options) = field.kind {
                    used.extend(options.iter().map(|(_, key)| key));
                }
            }
            for key in used {
                assert_ne!(texts.get(key), key, "unknown message");
            }
        }
    }
}
