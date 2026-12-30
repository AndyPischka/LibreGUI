# Architecture

## Two processes

```
GUI process (writer, impress, calc)                Engine process (crates/engine-host)
egui: ribbon, dialogs, tiles   <-pipes->  LibreOfficeKit (crates/lok, lok-sys)
                             (protocol)     + Python helper extension
```

LibreOffice renders tiles and takes input and UNO commands; it shows no interface
of its own ([ADR 0001](docs/adr/0001-lok-frontend.md)). Each program starts
itself again as the engine (`--engine`, see `engine_host::serve_if_asked`);
`libregui-engine` is a lightweight binary for that role.

## Crates

Dependencies point downwards only.

| Crate | Role |
|---|---|
| `writer`, `impress` | The programs for text documents and presentations; their tabs, dialogs and texts, on `editor`. |
| `editor` | The editor library of Writer and Impress, on `common`. |
| `calc` | The spreadsheet, a program of its own, on `common` only. |
| `common` | What all three programs share: texts, looks, widgets, dialog frames, keys, the engine connection (`engine.rs`), `programs.rs` for starting the programs, and the sidebar. |
| `engine-host` | Runs LibreOffice, answers requests, owns files on disk; also the `libregui-engine` binary. |
| `protocol` | The message types and their framing. No LibreOffice, no egui. |
| `lok` | Safe API over LibreOfficeKit; thread and process quirks live here. |
| `lok-sys` | FFI bindings mirroring the LibreOfficeKit headers. |
| `test-support` | The harness of the window tests of all three programs. Not part of the product. |
| `xtask` | Development tasks, among them `dist`, which collects the programs in one folder. Not part of the product. |

`common`, `editor`, `calc`, `writer` and `impress` also depend on `engine-host`, to be able
to start as the engine.
Spreadsheet messages travel inside `Request::Calc` and `Reply::Calc`; the
reasons are in [ADR 0006](docs/adr/0006-calc.md), the plan is in
[docs/plan/calc](docs/plan/calc/README.md).

## Inside `common` and `editor`

- `editor/src/commands.rs` is the table of the commands Writer and Impress share
  and of Writer's; Impress's own are in `impress/src/slide_commands.rs`. Ribbon,
  keyboard, menus and command search read them through the module's `Profile`.
- `Editor<M: Module>` holds what both programs do; `M` (`editor/src/module.rs`)
  adds what only Writer or Impress has: tabs, panels, dialogs, keys and replies
  of its own. A window stays the program it was started as.
- Texts: `common/src/i18n.rs` with `common/locales/` holds what all programs
  show; `editor` and `calc` load their own `locales/` on top, `writer` and `impress`
  theirs on top of `editor`. A message has one home.
- `common/src/palette.rs` is the command search at the top right; each program
  says what a query finds.
- `common/src/file.rs` holds the open document's path, lock and state on disk,
  `backup.rs` the backups and when they are due, `recent.rs` the list of each
  program.
- `common/src/programs.rs` starts new windows and hands documents of another
  kind to their program: a program starts the executable beside itself, with
  what it opens on the command line. Each window has its own engine.
- Views that only paint (`sorter.rs`, `show.rs`) stay free of engine calls.
- `common/src/sidebar.rs` is the frame of the sidebar; `decks.rs` gathers the
  decks, from the `deck_*.rs` files and `extension_panels.rs`. They exchange
  JSON with the helper through `Request::Sidebar` and `Reply::Sidebar`
  ([ADR 0007](docs/adr/0007-sidebar-and-extensions.md)).

## Invariants

- The GUI process never calls LibreOffice itself.
- The engine works on a copy of the document; saving replaces the user's file in
  one step.
- Each engine has its own LibreOffice profile. The user's profile is not touched.
- Replies carry the document number, so late ones for an earlier document are
  dropped.
- What UNO commands cannot do goes into the helper extension
  ([ADR 0003](docs/adr/0003-helper-extension.md)).
- The order of the `lok-sys` table entries matches the header;
  `tests/layout.rs` checks it.
