# ADR 0008: Three programs on shared libraries

Status: accepted (2026-12-30)

## Context

Writer, Impress and Calc are to be three executables. Everything two of them
need lives in a library; a program holds only what is its own. Today
`crates/app` holds Writer *and* Impress and is also Calc's library, so Calc
links all of the Writer and Impress code, and Calc keeps its own copies of
`backup.rs`, of the file lock and of the restart after a crash: fixes have to
be made twice. The plan is
[docs/plan/three-programs.md](../plan/three-programs.md), issue #31.

## Decision

- Shared libraries are Cargo crates, linked into each program. The source
  exists once, each executable stands alone.
- The programs are named `writer`, `impress` and `calc` (`writer.exe` and so
  on); the shared engine stays `libregui-engine`. Window titles are
  "LibreGUI Writer", "LibreGUI Impress" and "LibreGUI Calc". Programs start
  each other by their full path only, never by name: Windows' calculator is
  also called `calc.exe`.
- A file of another kind opens in its own program. Opening `talk.odp` in
  Writer starts Impress; Writer keeps its document.
- Two library layers: `common` for all three programs, `editor` for the
  page-based two. Writer and Impress plug into `Editor<M: Module>` with a
  module of their own; Calc keeps its own window and builds on `common` only.

Target crate layout:

| Crate | Contents | From |
|---|---|---|
| `common` | `engine`, `i18n`, `icons`, `glyphs`, `theme`, `input`, `recent`, `settings`, `sidebar`, `decks`, `deck_{styles,navigator,gallery}`, `extension_{manager,panels}`; new: `programs`, `widgets`, `forms`, `backup`, `file` | `app`, `calc` |
| `editor` | `Editor<M>`, `Module`, `view`, `tiles`, `ribbon`, `commands`, `dialogs`, `panels`, `find`, `review`, `ruler`, `keytips`, `options`, `state`, `objects`, `drawing` | `app` |
| `writer` | `main.rs`, `WriterModule`: tabs, groups, commands and texts of Writer | `app` |
| `impress` | `main.rs`, `ImpressModule`, `animation`, `deck_masters`, `designs`, `formula`, `notes`, `show`, `show_view`, `slide_commands`, `slide_panes`, `sorter`, `thumbnails` | `app` |
| `calc` | as today, without its copies | `calc` |
| `test-support` | the harness for tests; `publish = false`, only a dev-dependency | both `tests/common` |

`crates/app` no longer exists at the end. `engine-host`, `protocol`, `lok` and
`lok-sys` stay as they are.

## Rejected alternatives

- One shared `.dll`/`.so` beside the programs: it would save up to about 55 MB.
  But Rust has no stable library interface, so all files would have to come
  from the same build, and Windows limits a DLL to 65,535 exports.
- One program for everything: the reasons are in
  [ADR 0006](0006-calc.md) — a spreadsheet needs a grid instead of pages,
  other commands and other dialogs, and LibreOffice cannot be embedded for
  spreadsheets without workarounds.
- Three independent copies: the source would exist two or three times, and
  every fix would have to be made in each copy.

## Consequences

- The versions used by several crates are centralized in the workspace root.
  `calc` was raised from `rfd` 0.17 to 0.18 with the maintainer's approval, so
  that only one version is built; 0.18 replaces the Linux ashpd portal backend
  with its own D-Bus client and raises the MSRV to 1.92.
- About 5,000 lines move to `common`, about 5,500 to `impress`; `writer` stays
  under 1,000. `calc` no longer depends on `editor`.
- `view`, `objects` and `drawing` stay in `editor` although Impress uses more
  of them: Writer has pictures too, and splitting the canvas would copy more
  than it separates.
- Three programs and the engine together are about 86 MB (a stripped Linux
  release build today: 28 MB `libregui`, 28 MB `libregui-calc`, 1.6 MB
  `libregui-engine`).
- Measured after the split, Windows release build: `writer` 21.8 MB, `impress`
  23.1 MB, `calc` 21.5 MB, `libregui-engine` 1.9 MB, together 68.3 MB.
  `cargo xtask dist` collects them with the licenses in `dist/`.
- Writer and Impress plug into the editor through the trait `Module` and a
  `Profile` value with their commands, tabs and groups. The trait `Window` in
  `common` is what the tests of all three programs drive.
