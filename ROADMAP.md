# Roadmap

The vision and the long-term goals are in the [README](README.md). Single tasks
belong in the issue tracker.

## Next milestone: Calc

A spreadsheet that looks and works like Excel and calculates with LibreOffice
Calc.

The [Calc plan](docs/plan/calc/README.md) is applied up to AP7: the program,
its cards, [ADR 0006](docs/adr/0006-calc.md), the acceptance by hand on Windows
and the commands that needed no design. Open:

1. Run `cargo xtask check` with the new tests.
2. What needs design first, listed in [AP8](docs/plan/calc/AP8-next.md); the
   suggestions while typing a formula and PivotTables as in Excel are done.

Before the first pull request: CI is green on all three platforms, and `main`
requires it.

## Sidebar and extensions

Writer, Calc and Impress have the sidebar and the Extension Manager
([ADR 0007](docs/adr/0007-sidebar-and-extensions.md)). Open: the dialogs that
extensions open from their panels.

## Also open

- [User test](docs/test/nutzertest.md) of Writer with Word users.
- The known limitations of Writer and Impress, listed in the README.
- Installers, file associations and a start window for the three programs, which
  `cargo xtask dist` collects in one folder (#4).
- Verification on Linux and macOS by hand.

## Not goals

- **No engine of our own.** File formats, layout and calculation stay with
  LibreOffice. Improvements to them belong in LibreOffice.
