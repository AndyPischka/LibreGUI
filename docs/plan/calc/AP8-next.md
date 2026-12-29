# AP8: what needs design first

A proposal. Nothing here is built, and it is not for small models: each item needs
its own design. Agree on the items and their order before work starts.

## Proposed order

Sorted by how often the gap is likely to be noticed.

| # | Item | Starting point | Size |
|---|---|---|---|
| 1 | Function suggestions while typing | LibreOffice reports them through callbacks 47 and 71 as JSON; the engine drops them | medium |
| 2 | Coloured references while editing a formula | callback 45, JSON with rectangle and colour | medium |
| 3 | Selecting, moving and resizing pictures and charts; a Chart tab | the callback for the graphic selection; Writer handles it in `crates/app/src/view.rs` | large |
| 4 | Outline buttons beside the headers | the geometry data holds the groups; `axis` in `engine-host/src/calc.rs` does not read them | medium |
| 5 | Name manager and rule manager as lists | the helper function `names` returns all names | medium |
| 6 | Choice list on pivot tables | clicks are caught there, see `pivots` in `grid.rs` | medium |
| 7 | Icons of our own | extend `tools/glyphs.py`; needs `FluentSystemIcons-Regular.json` | small |
| 8 | Alt key tips | `crates/app/src/keytips.rs` knows only Writer's commands | small |
| 9 | Notes kept on display | LibreOfficeKit refuses it, so the grid would have to draw them | medium |

## Not proposed

- A print preview of our own: printing opens a PDF, which has one.
- Solver, scenarios, data tables, Power Query, macros and slicers.
