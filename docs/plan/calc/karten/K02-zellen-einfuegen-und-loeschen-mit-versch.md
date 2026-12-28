# K02: Zellen einfügen und löschen mit Verschieben

**Ergebnis:** Einzelne Zellen einfügen oder löschen; der Rest rückt nach.

**Vorbild:** [02-menueband-start-einfuegen.md](../../../spec/excel-ui/02-menueband-start-einfuegen.md), Gruppe „Zellen“

**Vorher fertig:** [K01](K01-fuellen-strg-u-strg-r.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("cells-down", Uno(".uno:InsertCellsDown")),
    c("cells-right", Uno(".uno:InsertCellsRight")),
    c("cells-up", Ask("cells_remove", r#"{"Mode":"UP"}"#)),
    c("cells-left", Ask("cells_remove", r#"{"Mode":"LEFT"}"#)),
```

## Schritt 2: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
&["insert-rows", "insert-columns", "insert-sheet"]
```

Ersetze sie durch:

```rust
&["cells-down", "cells-right", "insert-rows", "insert-columns", "insert-sheet"]
```

## Schritt 3: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
&["delete-rows", "delete-columns"]
```

Ersetze sie durch:

```rust
&["cells-up", "cells-left", "delete-rows", "delete-columns"]
```

## Schritt 4: `crates/engine-host/helper/pythonpath/libregui_calc.py`

Hänge **ans Ende der Datei** an (davor zwei Leerzeilen):

```python
def cells_remove(document, controller, arguments):
    """Mode is UP or LEFT: where the cells behind move to."""
    address = range_of(controller, arguments).RangeAddress
    mode = enum("sheet.CellDeleteMode", arguments["Mode"])
    sheet_of(controller).removeRange(address, mode)
```

## Schritt 5: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Cells that move
cells-down = Zellen einfügen, Rest nach unten
cells-right = Zellen einfügen, Rest nach rechts
cells-up = Zellen löschen, Rest nach oben
cells-left = Zellen löschen, Rest nach links
```

## Schritt 6: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Cells that move
cells-down = Insert Cells, Shift Down
cells-right = Insert Cells, Shift Right
cells-up = Delete Cells, Shift Up
cells-left = Delete Cells, Shift Left
```

## Schritt 7: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn cells_move() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k02", "a\tb\nc\td\n");
    let harness = &mut harness;
    go(harness, "A1");
    run(harness, "cells-down");
    expect(harness, "A2", "a");
    expect(harness, "B1", "b");
    go(harness, "A1");
    run(harness, "cells-up");
    expect(harness, "A1", "a");
    run(harness, "cells-left");
    expect(harness, "A1", "b");
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards cells_move
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test cells_move ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
