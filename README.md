# LibreGUI

English | [Deutsch](README.de.md)

> **Note:** LibreGUI is purely an exploratory project, an experiment to see what
> is possible. Expect rough edges and changes of direction.

## Project vision

**Familiar like Microsoft Office, free like LibreOffice, fast and lean.**

LibreGUI is a new user interface for the LibreOffice office suite, written in
Rust. Anyone who knows Word, PowerPoint and Excel should be able to carry on
working with free software without relearning.

- **Familiar to use:** ribbon, dialogs and shortcuts follow Microsoft Office.
  Switching should not require training.
- **Independence:** free software that runs locally, with no subscription, forced
  cloud or vendor lock-in, and that works with open file formats.
- **Fast and lean:** a native, uncluttered interface.

LibreGUI is for people moving away from Microsoft Office, for LibreOffice users
who want a more modern interface, and for companies and public authorities that
want to migrate away from Microsoft Office.

### Together with LibreOffice, not against it

LibreGUI is not meant to compete with LibreOffice. It aims to complement it with
a modern user interface and additional features. We expressly hope that, once
they are mature enough, the LibreOffice project will adopt parts of LibreGUI in
the long term.

That is also why the project has no brand name of its own: LibreGUI simply says
what it is, a GUI for LibreOffice.

### Long-term goals

These are goals, not features that exist today.

- **Switching without training:** anyone who knows Microsoft Office gets everyday
  tasks done without help.
- **The whole suite** on Windows, Linux and macOS, in this order: Writer and
  Impress, then Calc, then Draw and Math. Base is a far long-term goal.
- **Faithful files:** opening and saving loses nothing without telling you.
- **Accessibility:** screen readers can also read the document content.
- **An optional AI assistant**, similar to Copilot in Microsoft 365. Using it is
  voluntary.
- **A data importer similar to Power Query**, with the aim of running existing
  queries from Excel files.
- **New features for LibreOffice**, such as structured tables, also submitted to
  LibreOffice as contributions.

### Join in

More people are more than welcome to join the project. See
[CONTRIBUTING](CONTRIBUTING.md) and the [roadmap](ROADMAP.md).

### How it is built

LibreGUI does not reimplement office features: LibreOffice runs as an engine
without its own interface and is driven through LibreOfficeKit (LOK), see
[ADR 0001](docs/adr/0001-lok-frontend.md). The goal is the whole suite:

| Application | Modelled on | Status |
|---|---|---|
| Writer (word processing) | Word | usable, user testing still pending |
| Impress (presentations) | PowerPoint | available, with [known limitations](#presentations) |
| Calc (spreadsheets) | Excel | [preview](#calc) |
| Draw (drawings) | Visio | long-term |
| Math (formulas) | Word's equation editor | long-term |
| Base (databases) | Access | far long-term |

The design documents linked from this page are written in German.

## Status

Writer can write and format text, handle tables and images, set up pages, manage
comments and tracked changes, check spelling, and create tables of contents and
footnotes. It saves as `.odt`, `.docx` or PDF, prints, and keeps backups for
recovery. It also has key tips, a mini toolbar, the format painter, a ruler and a
dark theme (M1 to M5 in the [plan](docs/plan/writer-gui.md)). A new document
opens in a window of its own and leaves the open one as it is. The
[user test](docs/test/nutzertest.md) with Word users has not been run yet.

The target platforms are Windows, Linux and macOS. **So far it has only been
built and tested on Windows.**

## Requirements

- Rust (MSVC toolchain)
- LibreOffice 26.8 in `C:\Program Files\LibreOffice`
  (for another location, set `LOK_PROGRAM_PATH` to the folder containing the
  LibreOffice libraries)
- on Linux, LibreOffice 26.2 as shipped with Ubuntu 26.04 works as well
- on Linux, additionally `libreoffice-calc` and LibreOffice's Python bridge (`python3-uno`, see
  [ADR 0003](docs/adr/0003-helper-extension.md), and
  `libreoffice-script-provider-python`), `libreoffice-math` for formulas and the
  dictionaries (such as `hunspell-en-us`)

## Getting started

```powershell
cargo run -p writer                          # new document
cargo run -p writer -- testdata/sample.fodt  # open a document
cargo run -p impress                         # new presentation
cargo run -p calc                            # new spreadsheet
cargo run -p calc -- file.ods                # open a spreadsheet
```

`cargo xtask dist` builds the release and puts Writer, Impress, Calc, the engine
and the licenses into `dist/`; the programs start each other from there.

The interface follows the system language (German or English). You can fix it
under File → Options; `LIBREGUI_LANG=en` overrides the system language for one
run. Texts live in the `locales/` folders of `crates/common` and of the crates
that build on it.

## Sidebar and extensions

Writer, Calc and Impress have LibreOffice's sidebar at the right edge (Ctrl+F5):
Properties, Styles, Navigator, Gallery and, in Impress, Master Slides, Transitions and Animation. Panels that installed
extensions bring appear there too; LibreGUI draws them from their controls.

File → "Extensions" opens the Extension Manager: add an `.oxt` file after reading
its license, remove, enable and disable extensions, and check for updates.
LibreGUI keeps them for itself and leaves your LibreOffice installation alone; a
change takes effect when the engine restarts, which the dialog offers.

Calc has the same sidebar, with a Functions deck in place of the Impress decks.

Limits: dialogs that extensions open cannot be shown yet and are closed with a
notice; a panel that paints itself cannot be shown; toolbars and menu entries of
extensions do not appear. The design is
in [ADR 0007](docs/adr/0007-sidebar-and-extensions.md).

## Presentations

File → "New presentation" creates an `.odp`; an opened `.pptx` keeps its format.
The Impress interface includes thumbnails and the slide sorter, layouts, shapes
and objects, transitions, notes, comments, master and notes pages, slide show and
presenter view. In the show, animations are displayed as the final state of the
slide, with a one-time notice. Designs for new presentations come from installed
`.otp` templates.

The limitations are recorded in the
[completion plan](docs/plan/impress/m7-abschluss.md). Among other things,
LibreOffice can lose a transition effect when exchanging PPTX files, a cold start
of large presentations can miss the 3-second target, and native full-screen and
second-monitor display is untested. Linux, macOS, Wayland and a physical German
keyboard are likewise not verified.

When an extension such as LibreCharts opens a data sheet for a chart, Impress
shows its cells in a small window; the chart follows each change.

## Writer

The Writer interface is laid out like Word: a ribbon with the Home, Insert,
Layout, References, Review and View tabs, plus Table Layout and Picture Format
when the cursor is in a table or a picture is selected. "File" also lists recently
used documents. Command search (Alt+Q) knows Word's terms and tells you where a
command is.

Shortcuts follow Word in the respective language:

| Action | German | English |
|---|---|---|
| new, open, close document, print | Strg+N, O, W, P | Ctrl+N, O, W, P |
| save, save as | Strg+S; F12 or Strg+Umschalt+S | Ctrl+S; F12 or Ctrl+Shift+S |
| undo, redo | Strg+Z, Strg+Y | Ctrl+Z, Ctrl+Y |
| cut, copy, paste, select all | Strg+X, C, V, A | Ctrl+X, C, V, A |
| bold, italic, underline | Strg+Umschalt+F, K, U | Ctrl+B, I, U |
| increase, decrease font size | Strg+9, Strg+8 | Ctrl+], Ctrl+[ |
| align left, center, right, justify | Strg+L, E, R, B | Ctrl+L, E, R, J |
| line spacing 1.0, 1.5, 2.0 | Strg+1, 5, 2 | Ctrl+1, 5, 2 |
| Normal, Heading 1 to 3, bullets | Strg+Umschalt+N; Strg+Alt+1 to 3; Strg+Umschalt+L | Ctrl+Shift+N; Ctrl+Alt+1 to 3; Ctrl+Shift+L |
| font dialog, link, page break | Strg+D, Strg+K, Strg+Eingabe | Ctrl+D, Ctrl+K, Ctrl+Enter |
| comment | Strg+Alt+K | Ctrl+Alt+M |
| footnote, endnote | Strg+Alt+F, Strg+Alt+D | Ctrl+Alt+F, Ctrl+Alt+D |
| track changes | Strg+Umschalt+E | Ctrl+Shift+E |
| copy, apply formatting | Strg+Umschalt+C, V | Ctrl+Shift+C, V |
| show key tips | Alt or F10 | Alt or F10 |
| move between document and ribbon | F6, Umschalt+F6 | F6, Shift+F6 |
| find, replace, go to | Strg+F, Strg+H, Strg+G | Ctrl+F, Ctrl+H, Ctrl+G |
| command search, show/hide ribbon | Alt+Q, Strg+F1 | Alt+Q, Ctrl+F1 |
| zoom | Strg + mouse wheel, Strg +/−, Strg+0 | Ctrl + wheel, Ctrl +/−, Ctrl+0 |

As in Word, key tips show letters over the ribbon (in the German interface Alt+R
opens Home and Alt+D the File menu). The tab letters are taken from German Word,
the command letters from English Word and apply in both languages. On macOS only
F10 works, because the Option key types characters such as @ there.

Selecting text with the mouse brings up a small toolbar above it. The ruler
(View → Ruler) lets you drag page margins and indents. The format painter carries
paragraph formatting only when whole paragraphs are selected.

Comments appear as balloons next to the page, where you reply to, resolve and
delete them (Enter sends, Shift+Enter starts a new line). Spelling suggestions are
in the right-click menu. Comments and changes carry the account name, which you
can change under File → Options. There you also find the language, the save format
for new documents (`.odt` or `.docx`), the Quick Access Toolbar commands, the
mini toolbar, the icons of context menus, the ruler and the dark theme.

The dialogs follow Word's in layout and order: Font, Paragraph, Page Setup, Link,
Language, Insert Table, Find and Replace with "Go To", and the prompts when
saving. While a dialog is open it owns the keyboard; Enter presses the highlighted
button and Escape cancels.

If the computer lacks a font the document asks for, LibreGUI names it and the font
shown instead. When saving to a format that does not keep everything, it says what
will be lost. If you search for a Word feature that does not exist here, command
search says so and suggests another way.

Known limitations:

- LibreOffice reports the state at the cursor only when it has time. Pressed
  buttons and font details therefore lag by about a second.
- Only unformatted text is exchanged between programs.
- An edited comment loses its formatting.
- Spell checking is available for the languages whose dictionaries LibreOffice has
  installed. Under load, suggestions are sometimes missing; a second right-click
  helps.
- The table of contents covers headings 1 to 3.
- Printing creates a PDF and opens it with the system's application.
- Ribbon and dialogs are named for screen readers, the document content cannot be
  read aloud. Neither has been tested with a real screen reader yet.
- Compared with Word, the dialogs lack the preview, text effects, tab stops, "Set
  As Default" for font, paragraph and page, and the "Layout" tab in Page Setup.
  These have no Alt letters.
- The ribbon lacks commands that the specification lists as P2 or P3, such as
  merge cells, sort, columns and word count.

## Calc

The spreadsheet is a program of its own, laid out like Excel: ribbon, formula bar,
grid and sheet tabs, with command search (Alt+Q) at the top right. It is new, so treat it as a preview: it has passed the
acceptance by hand on Windows, and has not been tried on Linux or macOS.

It covers entry and selection, formatting, borders and number formats, cell styles
and conditional formatting, rows, columns and cells, filling, sorting, filtering,
subtotals, PivotTables with Excel's field list, find and replace, charts, hyperlinks, names, goal seek,
data validation, notes, sheet protection, freeze panes, page setup with header,
footer and page breaks, inserting functions, function names and arguments offered
while a formula is typed, outlines, tab colours, value
highlighting, recently used files, a dark theme and recovery after a crash. Pasting keeps formats, "Paste Values" leaves them
behind, and the icons of the context menu can be turned off under File,
Options. It saves `.ods`, `.xlsx`, `.xls` or `.csv`, exports
PDF and prints through a PDF that the system's application opens. The design is in [ADR 0006](docs/adr/0006-calc.md).

Known limitations:

- While a cell is being edited, only the first line of pasted text is taken.
- PivotTables have no calculated fields, date grouping, slicers, PivotChart or
  table styles. One refreshed in LibreOffice takes LibreOffice's look again.
- Function names are offered while typing in a cell, not in the formula bar.
- Pasting from other programs keeps the formats of Excel and LibreOffice, but
  not formatting that a web page describes in CSS.
- Notes cannot be kept on display; LibreOfficeKit does not allow it.
- Undo does not take back the colour of a sheet tab.
- On Windows, sheets are only drawn on x86-64 processors.
- Some ribbon buttons, such as most chart types, have no icon yet.

## Files and safety

An open document is locked: other programs can read it but cannot change, rename
or delete it. If it is already open elsewhere, LibreGUI opens it read-only. On
Linux and macOS such locks are only advisory, so LibreGUI also creates
LibreOffice's lock file `.~lock.<name>#`, which LibreOffice respects. If another
program has changed the file anyway, saving asks instead of overwriting.

The engine works on a copy of the document; saving replaces the file in one step,
releasing the lock only briefly for that. Backups of unsaved changes are kept in
`%LOCALAPPDATA%\LibreGUI\backup` and offered at the next start.

## Development

`cargo test` also checks tiles and the editor against the installed LibreOffice;
screenshots are written to `out/`.

### Feasibility test

```powershell
cargo run -p engine-host -- testdata/sample.fodt tile.png copy.odt
```

Loads the document, writes its upper part as a PNG and optionally saves an `.odt`
copy. LibreOffice uses its own user profile, so your own LibreOffice settings
remain untouched.

### Input test

```powershell
cargo run -p engine-host --example input_test -- testdata/sample.fodt after.png
```

Types, clicks and formats in the test document, then checks the text and
LibreOffice's callbacks. The document is not saved.

### LibreOfficeKit quirks on Windows

`lok` and `engine-host` work around these:

- UNO commands fail until the view has been activated
  (`Document::activate_view`).
- Without the `PART_IN_INVALIDATION_CALLBACK` feature, no repaint requests arrive.
- A normal program exit can hang and leave behind a process that cannot be killed.
  Use `lok::exit_process` instead.
- With display scaling, LibreOffice renders every tile too large, leaving gaps
  between tiles (`lok` corrects this, test: `engine-host/tests/tiles.rs`).
- A pending read on standard input can block loading a document. The engine
  therefore takes the pipe over privately.
- Two processes must not share a profile, or the second one dies. Each engine
  takes a free one from `%LOCALAPPDATA%\LibreGUI\profiles`.
- `saveAs` leaves the document marked as modified; only the `TakeOwnership` option
  resets that state.
- An open file is locked against other write access.
- Rarely, LibreOffice crashes in its window focus handling while loading. The
  editor then restarts the engine once and loads again.
- UNO commands cannot do everything, and LibreOffice's dialogs cannot be embedded.
  The engine therefore installs a small extension of its own into its profile
  ([ADR 0003](docs/adr/0003-helper-extension.md)).
- Outside the pages, LibreOffice draws black depending on the system theme; the
  GUI shows tiles only inside the pages.

## Crates

| Crate | Contents |
|---|---|
| `lok-sys` | Hand-written FFI bindings |
| `lok` | Safe Rust API |
| `engine-host` | Engine process in which LibreOffice runs; render test program |
| `protocol` | Messages between GUI and engine |
| `writer`, `impress` | The programs for text documents and presentations |
| `editor` | Editor library of Writer and Impress; starts the programs and the engine |
| `calc` | Spreadsheet; uses `common` |

The headers under `crates/lok-sys/include` come from `libreoffice-26.8.4.1` and
are licensed under the MPL 2.0. 26.8 removed entries from the middle of the
function tables, so `lok` chooses the layout by version, and a test checks this
against the header of 26.2.

## License

LibreGUI is dual-licensed like LibreOffice contributions. You may choose either

- the [Mozilla Public License 2.0](LICENSE), or
- the [GNU Lesser General Public License 3.0](LICENSE.LGPL-3.0) or later (it
  supplements the [GPL 3.0](LICENSE.GPL-3.0)).

Unless you state otherwise, any contribution you submit is licensed under both, so
that the LibreOffice project can adopt it.

Exceptions: `crates/lok-sys`, derived from the LibreOfficeKit headers, is MPL 2.0
only. The bundled Fluent System Icons font is under the
[MIT License](crates/common/assets/FluentSystemIcons-LICENSE).
