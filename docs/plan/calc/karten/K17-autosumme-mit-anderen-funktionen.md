# K17: AutoSumme mit anderen Funktionen

**Ergebnis:** Mittelwert, Anzahl, Maximum und Minimum schreiben eine Formel unter die Zahlen.

**Vorbild:** [03-menueband-weitere.md](../../../spec/excel-ui/03-menueband-weitere.md), Gruppe „Funktionsbibliothek“

**Vorher fertig:** [K16](K16-an-seiten-anpassen.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("auto-average", Ask("auto_function", r#"{"Function":"AVERAGE"}"#)),
    c("auto-count", Ask("auto_function", r#"{"Function":"COUNT"}"#)),
    c("auto-max", Ask("auto_function", r#"{"Function":"MAX"}"#)),
    c("auto-min", Ask("auto_function", r#"{"Function":"MIN"}"#)),
```

## Schritt 2: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
Group { id: "group-function-library", more: "", columns: &[&[&[Big("autosum")]]]},
```

Ersetze sie durch:

```rust
Group { id: "group-function-library", more: "", columns: &[
            &[&[Big("autosum")]],
            &[&[Menu("auto-menu", Look::Small, &["auto-average", "auto-count", "auto-max", "auto-min"])]],
        ]},
```

## Schritt 3: `crates/calc/src/ribbon.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
        // New icons go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
        "auto-menu" => "table-sum",
```

## Schritt 4: `crates/engine-host/helper/pythonpath/libregui_calc.py`

Hänge **ans Ende der Datei** an (davor zwei Leerzeilen):

```python
def auto_function(document, controller, arguments):
    """Function, by its English name, of the numbers above the active cell, or
    else of those left of it."""
    cell = range_of(controller, arguments).getCellByPosition(0, 0)
    sheet, here = sheet_of(controller), cell.CellAddress

    def is_number(column, row):
        one = sheet.getCellByPosition(column, row)
        return one.Type.value == "VALUE" or (
            one.Type.value == "FORMULA" and one.FormulaResultType2 == 1)

    row, column = here.Row, here.Column
    while row > 0 and is_number(here.Column, row - 1):
        row -= 1
    if row < here.Row:
        first = letters(column) + str(row + 1)
        last = letters(column) + str(here.Row)
    else:
        while column > 0 and is_number(column - 1, here.Row):
            column -= 1
        if column == here.Column:
            raise ValueError("no numbers next to the cell")
        first = letters(column) + str(here.Row + 1)
        last = letters(here.Column - 1) + str(here.Row + 1)
    cell.Formula = "=" + arguments["Function"] + "(" + first + ":" + last + ")"
```

## Schritt 5: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# AutoSum with other functions
auto-menu = Weitere Funktionen
auto-average = Mittelwert
auto-count = Anzahl
auto-max = Maximum
auto-min = Minimum
```

## Schritt 6: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# AutoSum with other functions
auto-menu = More Functions
auto-average = Average
auto-count = Count Numbers
auto-max = Max
auto-min = Min
```

## Schritt 7: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn functions_of_neighbours() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k17", "1\n3\n");
    let harness = &mut harness;
    go(harness, "A3");
    run(harness, "auto-average");
    expect(harness, "A3", "=MITTELWERT(A1:A2)");
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards functions_of_neighbours
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test functions_of_neighbours ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
