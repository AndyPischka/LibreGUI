# Three programs on shared libraries: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> or superpowers:executing-plans to implement this plan task by task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

Status: decisions made on 2026-12-30, for
[issue #31](https://github.com/AndyPischka/LibreGUI/issues/31). Implementation has not
started and waits for the maintainer's go-ahead.

**Goal:** Writer, Impress and Calc are three executables. Everything two of them
need lives in a library; a program holds only what is its own.

**Architecture:** Two library layers: `common` for all three programs, `editor` for
the page-based two. Writer and Impress plug into `Editor<M: Module>` with a
module of their own; Calc keeps its own window and builds on `common` only.

**Tech stack:** Rust, egui/eframe 0.37, Fluent. No new dependency.

## Where we start

| Fact | Consequence |
|---|---|
| `crates/app` holds Writer *and* Impress and is also Calc's library | Calc links all of the Writer and Impress code |
| `lib.rs` of `app` has 5,045 lines and about 95 mentions of `DocKind` | The kind is decided at run time, in one large type |
| Calc has its own copy of `backup.rs`, of the file lock and of the restart after a crash | Fixes have to be made twice |
| `app` uses `rfd` 0.18, Calc 0.17 | Two versions of the same library are built |
| A stripped Linux release build is 28 MB (`libregui`), 28 MB (`libregui-calc`), 1.6 MB (`libregui-engine`) | Three programs and the engine: about 86 MB |

## Decisions

Made by the maintainer.

1. **Shared libraries are Cargo crates, linked into each program.** The source
   exists once, each executable stands alone. The alternative, one shared
   `.dll`/`.so` beside the programs, would save up to about 55 MB. But Rust has no
   stable library interface: all files would have to come from the same build,
   and Windows limits a DLL to 65,535 exports. Rejected.
2. **Names:** the programs are `writer`, `impress` and `calc` (`writer.exe` and so on);
   the shared engine stays `libregui-engine`. Window titles are "LibreGUI Writer",
   "LibreGUI Impress" and "LibreGUI Calc". Windows' calculator is also called
   `calc.exe`: programs start each other by their full path only, never by name.
3. **A file of another kind opens in its own program.** Opening `talk.odp` in Writer
   starts Impress; Writer keeps its document.

## Target

```
     writer            impress            calc           programs
        \            /                    |
           editor                         |             library: pages, ribbon, dialogs
                \                        /
                        common                          library: all three
                          |
              engine-host, protocol, lok, lok-sys       as today
```

| Crate | Contents | From |
|---|---|---|
| `common` | `engine`, `i18n`, `icons`, `glyphs`, `theme`, `input`, `recent`, `settings`, `sidebar`, `decks`, `deck_{styles,navigator,gallery}`, `extension_{manager,panels}`; new: `programs`, `widgets`, `forms`, `backup`, `file` | `app`, `calc` |
| `editor` | `Editor<M>`, `Module`, `view`, `tiles`, `ribbon`, `commands`, `dialogs`, `panels`, `find`, `review`, `ruler`, `keytips`, `options`, `state`, `objects`, `drawing` | `app` |
| `writer` | `main.rs`, `WriterModule`: tabs, groups, commands and texts of Writer | `app` |
| `impress` | `main.rs`, `ImpressModule`, `animation`, `deck_masters`, `designs`, `formula`, `notes`, `show`, `show_view`, `slide_commands`, `slide_panes`, `sorter`, `thumbnails` | `app` |
| `calc` | as today, without its copies | `calc` |
| `test-support` | the harness for tests; `publish = false`, only a dev-dependency | both `tests/common` |

`crates/app` no longer exists at the end. `view`, `objects` and `drawing` stay in
`editor` although Impress uses more of them: Writer has pictures too, and
splitting the canvas would copy more than it separates.

**Measure of success:** about 5,000 lines move to `common`, about 5,500 to
`impress`; `writer` stays under 1,000. `calc` no longer depends on `editor`.

## Global constraints

- Prerequisite: PR #30 is merged. It adds `window.rs` and
  `Settings::change`, on which Task 2 builds.
- One pull request per task, each with green CI; after each one all programs work.
- Moves and changes are separate commits. Move with `git mv`, so that history stays.
- No visible change except those named in Task 2 and the recent files in Task 6.
- New files start with the three-line SPDX header. Texts exist in German and English.
- The GUI process never calls LibreOffice. Dependencies point downwards only.
- No test is dropped, skipped or loosened. Each task lists the number of tests
  before and after (`cargo test --workspace -- --list`).
- Windows, Linux and macOS; `cargo xtask check` passes. CI has tests that fail
  now and then without a change (macOS above all): compare with `main` before
  blaming a move.

## Review focus

1. A file with a misleading extension (a presentation named `.odt`): the engine
   reports its real kind; the right program takes over instead of an empty or
   broken window. → Task 2
2. The other program is missing, for example only one file was copied: a notice
   names it, the open document stays. → Task 2
3. Writer opens a presentation while its own document has unsaved changes: no
   question, no loss, the document stays. → Task 2
4. After an update, backups and recent files of the old common program are
   still found, each by the right program. → Task 6
5. Two programs change settings at the same time: neither loses the other's. PR #30
   covers two windows; Calc's options still use `reload` and `save`. → Task 6

---

## Task 1: Record the decision, unify dependencies

**Files:** create `docs/adr/0008-three-programs.md`; modify `docs/adr/0006-calc.md`
(status line), `Cargo.toml`, `crates/app/Cargo.toml`, `crates/calc/Cargo.toml`.

- [ ] Write ADR 0008 from "Decisions" and "Target". Rejected: one program
      for everything (reasons in ADR 0006), a shared DLL, three independent copies.
- [ ] Point ADR 0006 to it: "Uses `crates/app` as a library" is superseded by 0008.
- [ ] Move versions used by several crates to `[workspace.dependencies]`: `rfd`
      0.18, `serde`, `serde_json`, `url`, `fluent-bundle`, `image`, `zip`, `egui_kittest`.
      Raising `rfd` in Calc needs the maintainer's approval (AGENTS.md).
- [ ] Verify: `cargo tree -d` no longer lists `rfd`; `cargo xtask check` passes.
- [ ] Commit: `Record the split into three programs`.

## Task 2: Three executables

The visible goal is reached here; the later tasks only separate the code. Writer
and Impress are still the same library, each with a fixed `DocKind`.

**Files**
- Create: `crates/writer/{Cargo.toml,src/main.rs}`, `crates/impress/{Cargo.toml,src/main.rs}`,
  `crates/app/src/programs.rs`, `crates/engine-host/src/bin/libregui-engine.rs`
- Modify: `crates/app/src/{lib,engine,window}.rs`, `crates/engine-host/src/{lib,main}.rs`,
  `crates/calc/src/{main,lib}.rs`, both locales
- Delete: `crates/app/src/main.rs`, `crates/app/src/bin/`

**Interfaces**

```rust
// programs.rs
pub enum Program { Writer, Impress, Calc }
impl Program {
    pub fn for_file(path: &Path) -> Option<Program>;   // by extension, None if unknown
    pub fn executable(self) -> io::Result<PathBuf>;    // full path beside current_exe(), with EXE_SUFFIX
    pub fn open(self, start: &Start) -> io::Result<()>;
}
pub enum Start { New, File(PathBuf), Design(String) }  // replaces window::Start
pub struct EngineProgram { pub path: PathBuf, pub ignore_display_scaling: bool }
pub fn engine(ignore_display_scaling: bool) -> io::Result<EngineProgram>;

// lib.rs
pub fn new(ctx: &egui::Context, kind: DocKind, engine: EngineProgram, texts: Texts, backups: PathBuf) -> Editor;

// engine-host
pub fn serve_if_asked();   // with --engine: serves and never returns
```

| Program | Extensions |
|---|---|
| Writer | `odt fodt docx doc rtf txt` |
| Impress | `odp fodp pptx ppt` |
| Calc | `ods fods ots xlsx xlsm xls csv tsv` |

- `engine()` returns `libregui-engine` from beside the program in release builds, and
  the program itself if that file is missing. Debug builds always start themselves:
  `cargo run -p writer` does not rebuild the engine, and an outdated one would speak
  another protocol.
- Calc passes `--ignore-display-scaling`. `serve_if_asked` applies it before
  LibreOffice is loaded; Writer and Impress must not get it (ADR 0006).

- [ ] **Failing unit tests** in `programs.rs`: `every_extension_belongs_to_one_program`
      (the table, plus `.ODP` in capitals → Impress, `.xyz` → `None`) and
      `a_program_understands_what_opens_it` (each `Start` survives the command line,
      including a file named `--new`).
- [ ] Implement `programs.rs`; remove `window.rs`, Calc's `WindowOpener` and
      `kind_of`. Tests replace the launcher through
      `open_programs_with(Box<dyn FnMut(Program, &Start) -> io::Result<()>>)`.
- [ ] **Failing editor tests** in `crates/app/tests/editor.rs`, with a recording launcher:
  - `another_kind_of_file_opens_in_its_program`: unsaved text, then
    `open("talk.odp")`; the launcher got `(Impress, File)`, no question, the text is
    still there and unsaved.
  - `a_missing_program_is_reported`: the launcher fails; `notice()` contains
    "LibreGUI Impress".
  - `content_decides_over_the_extension`: an ODP renamed to `.odt`; after
    `Reply::Opened` the launcher got `(Impress, File)` and this window is empty.
- [ ] Implement: `request(Action::Open)` asks `Program::for_file` first, before the
      question about unsaved changes. `Reply::Opened` with another `kind` hands the
      file over. "New presentation" in Writer starts Impress. Texts:
      `program-missing`, and `program-writer`, `program-impress`, `program-calc`.
- [ ] The file dialog offers the program's own types first, then all files.
- [ ] Rename Calc's program from `libregui-calc` to `calc`, also in its tests
      (`CARGO_BIN_EXE_calc`) and in the documents.
- [ ] The three `main.rs` differ only in module, title ("LibreGUI Writer", "LibreGUI
      Impress", "LibreGUI Calc") and `engine()` argument. A wrong file on the command
      line starts the right program and ends this one, without a window.
- [ ] Tests of `app` need an executable: until Task 5, `crates/app` keeps a
      test-only binary `app-test-engine` that calls `serve_if_asked()`.
- [ ] Verify: `cargo build --workspace` produces the four executables;
      `cargo xtask check` passes. By hand on Windows: open each kind from each
      program, "New" in each, sharp cells in Calc at 150 % scaling.
- [ ] Update commands in `AGENTS.md`, both READMEs and `ARCHITECTURE.md`.
- [ ] Commit: `Give Writer, Impress and Calc a program each`.

## Task 3: The library `common`

**Files:** create `crates/common`; move the modules from the table "Target"; modify
`crates/{app,calc}`.

**Interfaces**
- `common::widgets`: `ACCENT`, `ACCENT_ON_DARK`, `COLORS`, `Look`, `accent`, `rgb`, `button`,
  `menu`, `icon_button`, `focus_ring` (from `ribbon.rs`), `open_with_system`.
- `common::forms`: `Answer`, `Shape`, `modal`, `default_button`, `named`, `tabs`, `section`,
  `field`, `list`, `choice`, `color` (from `dialogs.rs`).
- `common::keys`: `Shortcut<C>`, `parse`, `next_size`, `consume_exact` (from `commands.rs`).
- `Texts::extend(&mut self, languages: &[(&str, &str)])` stays as it is.

- [ ] First commit, inside `app`: cut `widgets`, `forms` and `keys` out of `ribbon.rs`,
      `dialogs.rs` and `commands.rs`. After it, no module meant for `common` may import
      `ribbon`, `dialogs`, `commands`, `state` or `view`.
- [ ] Second commit: `git mv` the modules and the icon font with its license to
      `crates/common`. `app` re-exports nothing; imports are changed.
- [ ] Move the messages these modules use to `crates/common/locales/`. A message has
      one home: `common`, else `editor`, else a program.
- [ ] Turn the two locale tests into helpers used by every crate with texts:
      `common::i18n::check::same_messages(de, en)` and
      `check::all_used(sources: &[&str], messages: &str)`. Add
      `no_message_is_defined_twice` in each program, over all files it loads.
- [ ] Calc depends on `common` instead of `app`.
- [ ] Verify: `cargo tree -p calc` does not contain `app`; `cargo xtask check` passes.
- [ ] Commit: `Move what all programs share into a library`.

## Task 4: The seam between editor and program

`crates/app` becomes `crates/editor` (`git mv`). `Editor` gets a type parameter, but
the presentation code stays where it is until Task 5. This is the riskiest task
and therefore moves nothing else.

**Interfaces:** `crates/editor/src/module.rs`

```rust
pub trait Module: Default + 'static {
    const PROGRAM: Program;
    const KIND: DocKind;
    /// Commands of this program, besides the shared ones.
    const COMMANDS: &'static [Command];
    /// Ids of shared commands that do not fit here.
    const HIDDEN: &'static [&'static str];
    const LANGUAGES: &'static [(&'static str, &'static str)];
    const MISSING: &'static [&'static str];

    fn tabs(format: &Formatting) -> Vec<Tab>;
    fn groups(tab: Tab, format: &Formatting) -> &'static [Group];
    /// A command with `Run::Module`.
    fn run(editor: &mut Editor<Self>, id: &'static str) where Self: Sized;

    // With an empty body, so that Writer names only what it needs:
    fn reset(&mut self) {}
    fn before_frame(editor: &mut Editor<Self>, ctx: &egui::Context) where Self: Sized {}
    fn keys(editor: &mut Editor<Self>, ctx: &egui::Context) where Self: Sized {}
    fn panels(editor: &mut Editor<Self>, ui: &mut Ui, out: &mut Vec<Cmd>) where Self: Sized {}
    /// Draws the middle instead of the page; `true` if it did.
    fn center(editor: &mut Editor<Self>, ui: &mut Ui) -> bool where Self: Sized { false }
    fn dialogs(editor: &mut Editor<Self>, ctx: &egui::Context) where Self: Sized {}
    fn viewports(editor: &mut Editor<Self>, ui: &mut Ui) where Self: Sized {}
    /// Sees every reply first; gives back what it did not use.
    fn reply(editor: &mut Editor<Self>, reply: Reply) -> Option<Reply> where Self: Sized { Some(reply) }
    /// Sees every edit first; gives back what is to be sent.
    fn edit(editor: &mut Editor<Self>, edit: Edit) -> Option<Edit> where Self: Sized { Some(edit) }
    fn decks(&self, texts: &Texts) -> Vec<Deck> { Vec::new() }
}

pub struct Editor<M: Module> { pub module: M, /* shared state */ }
```

- Hooks take the whole editor, not `&mut self`: today's functions use shared and
  presentation state together, and `self` becomes `editor` almost mechanically.
- `Run::Module` replaces the presentation entries of the enum `Gui`.
- The kind stays a plain value where it only selects data: `view`, `input` and `panels`.

- [ ] Write `Module`, and `WriterModule` and `ImpressModule` provisionally in
      `crates/editor`. Both programs use `Editor<…Module>`.
- [ ] Replace one group of `DocKind` branches after the other by a hook; tests after
      each: commands and shortcuts, ribbon, replies, keys, edits, panels, dialogs, show.
- [ ] Move the presentation fields of `Editor` (`slides`, `thumbnails`, `sorter`,
      `slide_info*`, `show*`, `masters*`, `notes*`, `animation_*`, `panes*`, `design_dialog`,
      `formula_*`, `mode`, `all_comments`, `resume_part`) into `ImpressModule`.
- [ ] Unit test `modules_have_no_command_twice`: ids are unique across the shared
      and the program's commands, for both modules.
- [ ] Verify: `grep -rn "DocKind::Slides" crates/editor/src` finds only `module`
      implementations, `view`, `input`, `panels` and tests; `cargo xtask check` passes.
- [ ] Commit: `Separate the editor from what is Writer's and Impress's`.

## Task 5: Impress and Writer move out

**Files:** the modules of the table "Target" to `crates/impress/src/`;
`WriterModule` to `crates/writer/src/`; tests as below; new `crates/test-support`.

| Tests | New home |
|---|---|
| `impress_*.rs`, `slides.rs` | `crates/impress/tests/` |
| `comfort`, `dialogs`, `editor`, `features`, `interface`, `review`, `viewer` | `crates/writer/tests/` |
| `sidebar.rs` | transitions and master slides to `impress`, the rest to `writer` |

**Interfaces:** `test-support` offers `installed`, `temporary`, `gui`, `run_until`, `settle`,
`event`, `text`, `press`, `screenshot`, `xml`, `content`, generic over

```rust
pub trait Window { fn show(&mut self, ui: &mut Ui); fn is_complete(&self) -> bool; fn describe(&self) -> String; }
```

The path of the program comes from the test itself (`env!("CARGO_BIN_EXE_impress")`):
Cargo sets it only within the crate that builds the program.

- [ ] Create `test-support`, use it in all three programs, delete the copies.
- [ ] Move Impress: code, `SLIDE_COMMANDS`, its texts, its tests. What it needs from
      `editor` becomes `pub`; nothing in `editor` may name `impress`.
- [ ] Move Writer in the same way. Remove `app-test-engine`.
- [ ] Run `impress_performance` on all platforms. The tests start the program itself
      as the engine, which loads more slowly than `libregui-engine`. If a limit is
      missed, build and pass `libregui-engine` in that test; do not raise the limit.
- [ ] Verify: `cargo tree -p writer` does not contain `impress` and vice versa; the
      number of tests is that of Task 4; `cargo xtask check` passes.
- [ ] Commit: `Move Impress and Writer into crates of their own`.

## Task 6: One implementation for files, backups and restarts

**Files:** create `crates/common/src/{backup,file}.rs`; delete `crates/calc/src/backup.rs`,
`crates/editor/src/backup.rs`, `lock.rs` (goes into `file.rs`); modify `editor` and `calc`.

**Interfaces**

```rust
// backup.rs: one implementation, the format is a parameter
impl Session {
    pub fn start(directory: &Path, extension: &'static str) -> io::Result<Self>;
    pub fn file(&self, doc: u32) -> PathBuf;
    pub fn remember(&self, doc: u32, original: Option<&Path>);
    pub fn remove(&self, doc: u32);
}
pub fn orphans(directory: &Path, extension: &str) -> Vec<Orphan>;
/// When the next backup is due: after `idle` seconds without input, or `at_most`.
pub struct Schedule { pub idle: f64, pub at_most: f64, /* private */ }

// file.rs: path, lock, read-only and the state on disk belong together
pub struct OpenFile { /* private */ }
pub enum SaveCheck { Ready, ChangedOnDisk, ReadOnly, InUse }
impl OpenFile {
    pub fn acquire(path: Option<&Path>) -> Self;   // read-only if somebody holds it
    pub fn check_save(&mut self, target: &Path) -> SaveCheck;
    pub fn saved(&mut self, path: &Path);
    pub fn path(&self) -> Option<&Path>;
    pub fn is_read_only(&self) -> bool;
}
```

- [ ] **Failing unit tests:** `each_program_finds_only_its_backups` (an `.odt`, `.odp` and
      `.ods` of ended sessions in one directory, one found per extension);
      `a_file_changed_by_others_is_noticed`; `a_file_held_by_others_is_read_only`;
      `saving_elsewhere_checks_the_new_place`.
- [ ] Implement, then move first Calc and then `editor` over. The more careful save
      of `editor` (generations, `SaveInterruption`) stays in `editor`.
- [ ] Recent files: Writer keeps `recent.txt`, Impress gets `recent-slides.txt`, Calc
      keeps `recent-sheets.txt`. At its first start, Impress takes the presentations
      over from `recent.txt`; Writer ignores them. Test: `old_recent_files_are_divided`.
- [ ] Calc's options use `Settings::change`. Test: `options_keep_what_another_program_saved`.
- [ ] Verify: the crash and backup tests of all three programs pass
      (`the_engine_may_crash`, `editor.rs`, `slides.rs`); `cargo xtask check` passes.
- [ ] Commit: `Share backups and file handling between the programs`.

## Task 7: One folder with everything

**Files:** modify `crates/xtask/src/main.rs`, `.gitignore`, `AGENTS.md`, both READMEs,
`ARCHITECTURE.md`, `ROADMAP.md`, `CONTRIBUTING.md`.

- [ ] `cargo xtask dist` builds with `--release` and puts exactly the four executables, the
      licenses and the icon font's license into `dist/`. It replaces only a
      `dist/` that it made itself (marker file) and stops otherwise.
- [ ] `xtask` has its own list of names, so that it need not build egui. Unit test
      `dist_lists_every_program`: it holds `writer`, `impress`, `calc` and
      `libregui-engine`, and each is a program of a crate in the workspace.
- [ ] By hand on Windows, from `dist/`: start all three, open each kind from each
      program; the engine in the Task Manager is `libregui-engine.exe`. Then delete
      it: the programs still work.
- [ ] Record the sizes in ADR 0008. If they are more than 10 % above 86 MB, find
      out why before merging.
- [ ] Bring the documents up to date, move what lasts into ADR 0008, delete this plan
      and close #31.
- [ ] Commit: `Collect the programs in one folder`.

Installers, file associations and a start window (#4) are not part of this plan.

---

## Order and risk

| Task | Depends on | Risk | Why |
|---|---|---|---|
| 1 | PR #30 | low | documents and versions |
| 2 | 1 | medium | visible change; engine start on three platforms |
| 3 | 2 | low | moves; the compiler finds mistakes |
| 4 | 3 | **high** | changes how the 5,000-line editor is built |
| 5 | 4 | medium | many files, little logic |
| 6 | 3 | medium | protects users' data; independent of 4 and 5 |
| 7 | 2 | low | `dist` can come early; removing the plan and closing #31 come last |

Work on other features of `app` collides with Tasks 3 to 5. Merge open branches first
and do these tasks one right after the other. Stopping after Task 2 or 3 is
possible: three programs then exist, only the separation of Writer's and
Impress's code is still missing.
