# AGENTS.md

LibreGUI is a Rust user interface (egui) for LibreOffice, which runs as an engine
process through LibreOfficeKit. Read [ARCHITECTURE.md](ARCHITECTURE.md) before
changing how the parts talk to each other.

## Commands

```
cargo xtask setup     # once: Git hooks and dependencies
cargo xtask format
cargo xtask lint      # fmt check and clippy; the pre-commit hook
cargo xtask test      # all tests; slow, needs LibreOffice
cargo xtask check     # lint and test; what CI runs
cargo xtask dist      # release build of everything, collected in dist/
cargo run -p writer -- testdata/sample.fodt
cargo run -p impress
cargo run -p calc
```

A single test file: `cargo test -p impress --test impress_panes`. Setup requirements
and testing strategy are in [CONTRIBUTING.md](CONTRIBUTING.md).

## Map

| Path | Contents |
|---|---|
| `crates/common` | What all three programs share |
| `crates/editor` | The editor library of Writer and Impress |
| `crates/writer`, `crates/impress` | The programs (`cargo run -p writer`, `cargo run -p impress`), on `editor`; their `tests/` drive them against a real LibreOffice |
| `crates/calc` | The spreadsheet (`cargo run -p calc`), built on `common` |
| `crates/engine-host` | Engine process, and the Python helper extension in `helper/` |
| `crates/protocol` | Messages between the two |
| `crates/lok`, `crates/lok-sys` | Safe wrapper and hand-written bindings |
| `crates/test-support` | The harness of those tests |
| `crates/xtask` | The commands above |
| `docs/adr`, `docs/spec`, `docs/plan` | Decisions, interface specifications, plans |

Older specifications and plans are in German.

## Conventions

- Code, comments, commit messages and new documentation are in English. The
  maintainer may write to you in German; answer in German then.
- Every interface text exists in German and English, in `crates/common/locales/` (all programs), `crates/editor/locales/` or `crates/calc/locales/`.
- Commands are defined once, in `crates/editor/src/commands.rs`; Impress's own in
  `crates/impress/src/slide_commands.rs`.
- The interface follows Microsoft Office: Word for Writer and for dialogs,
  PowerPoint for Impress, Excel (Microsoft 365) for Calc. Where Office has no
  model, follow LibreOffice. Do not copy Microsoft's texts.
- The default format for new documents is `.odt` (`.odp` for presentations).
- Write code for Windows, Linux and macOS. Only Windows is tested locally.
- The name is spelled **LibreGUI**. It complements LibreOffice; never word it as
  a competitor.
- New source files start with the three-line SPDX header of the existing ones.
  `crates/lok-sys` is MPL 2.0 only, see
  [ADR 0005](docs/adr/0005-dual-license.md).

## Pitfalls

- End LibreOffice processes with `lok::exit_process`; a normal return can hang.
- On Windows, call LibreOffice through `ui_thread::run`
  ([ADR 0004](docs/adr/0004-fensterthread.md)).
- An uncaught exception in the Python helper ends the engine.
- Keep macro execution disabled in the engine's profile.
- Give a `lok-sys` entry its real signature before calling it.
- Tests run one at a time (`cargo xtask test` sets this). Parallel runs can fail
  with `unopkg failed`.
- The `tiles` and `slides` tests of `engine-host` have their own `main`
  (`harness = false`).

## Boundaries

Editing, building, testing and committing to a branch other than `main` need no
permission. Ask first before you:

- commit to `main`, push or merge
- add or replace a dependency
- change license files, CI workflows, or the vision and goals in the READMEs
- install anything globally or change system settings

Another session may be working in the same checkout. Do not revert or commit
changes you did not make.

## Workflow

Work on a short-lived branch and open a pull request against `main`; it needs a
green CI run, except for changes to Markdown files alone, which start
none. Commit subjects are imperative English sentences, as in `git log`.

For a larger feature, first write a plan in `docs/plan/` and have it agreed on.
When it is done, move lasting decisions into an ADR and delete the plan.

## Definition of done

1. `cargo xtask check` passes. If you could not run all of it, say what is left.
2. Changed behaviour has a test.
3. New texts exist in both languages.
4. The documentation below is up to date.

## Keep the docs current

| Change | Update |
|---|---|
| New dependency or architectural decision | a new ADR in `docs/adr/` |
| New module or moved boundary | `ARCHITECTURE.md` |
| New or changed command | `AGENTS.md` and both READMEs |
| Milestone reached or moved | `ROADMAP.md` |
| Change users notice | both READMEs |
