# Architecture

## Two processes

```
GUI process (writer, impress, calc over crates/app)   Engine process (crates/engine-host)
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
| `writer`, `impress` | The programs for text documents and presentations; thin mains over `app`. |
| `app` | The editor library of Writer and Impress, with `programs.rs` for starting the programs. Talks to the engine through `engine.rs`. |
| `calc` | The spreadsheet, a program of its own. Uses `app` as a library. |
| `engine-host` | Runs LibreOffice, answers requests, owns files on disk; also the `libregui-engine` binary. |
| `protocol` | The message types and their framing. No LibreOffice, no egui. |
| `lok` | Safe API over LibreOfficeKit; thread and process quirks live here. |
| `lok-sys` | FFI bindings mirroring the LibreOfficeKit headers. |
| `xtask` | Development tasks. Not part of the product. |

`app`, `calc`, `writer` and `impress` also depend on `engine-host`, to be able
to start as the engine.
Spreadsheet messages travel inside `Request::Calc` and `Reply::Calc`; the
reasons are in [ADR 0006](docs/adr/0006-calc.md), the plan is in
[docs/plan/calc](docs/plan/calc/README.md).

## Inside `app`

- `commands.rs` is the single table of commands. Ribbon, keyboard, menus and
  command search read it.
- `i18n.rs` and `locales/` hold all texts.
- `programs.rs` starts new windows and hands documents of another kind to
  their program: a program starts the executable beside itself, with what it
  opens on the command line. Each window has its own engine.
- Views that only paint (`sorter.rs`, `show.rs`) stay free of engine calls.
- `sidebar.rs` is the frame of the sidebar; `decks.rs` gathers what `app` and
  `calc` share, from the `deck_*.rs` files and `extension_panels.rs`. They exchange JSON with the helper through
  `Request::Sidebar` and `Reply::Sidebar`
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
