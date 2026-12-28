# K09: Teilergebnisse

**Ergebnis:** Fügt bei jedem Wechsel in einer Spalte eine Summe ein; ein zweiter Befehl entfernt sie.

**Vorbild:** [06-dialoge-daten-formeln.md](../../../spec/excel-ui/06-dialoge-daten-formeln.md), Dialog „Teilergebnisse“

**Vorher fertig:** [K08](K08-sortieren-nach-mehreren-spalten.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("subtotals", Dialog(&forms::SUBTOTALS)),
    c("subtotals-remove", Ask("subtotals_remove", "{}")),
```

## Schritt 2: `crates/calc/src/forms.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
// New forms go above this line.
```

Füge **direkt darüber** ein, gefolgt von einer Leerzeile. Die Zeile selbst bleibt stehen:

```rust
pub static SUBTOTALS: Form = Form {
    title: "subtotals",
    read: "",
    run: "subtotals",
    fixed: "{}",
    fields: &[
        f("Group", "subtotals-group", Kind::Text, "\"A\""),
        f(
            "Function",
            "subtotals-function",
            Kind::Choice(&[
                ("SUM", "function-sum"),
                ("COUNT", "function-count"),
                ("AVERAGE", "function-average"),
                ("MAX", "function-max"),
                ("MIN", "function-min"),
            ]),
            "\"SUM\"",
        ),
        f("Column", "subtotals-column", Kind::Text, "\"B\""),
    ],
    done: "",
};
```

## Schritt 3: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
&[&[Small("group-rows")], &[Small("ungroup-rows")]]
```

Ersetze sie durch:

```rust
&[&[Small("group-rows")], &[Small("ungroup-rows")], &[Menu("subtotals-menu", Look::Small, &["subtotals", "subtotals-remove"])]]
```

## Schritt 4: `crates/calc/src/ribbon.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
        // New icons go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
        "subtotals-menu" => "table-sum",
```

## Schritt 5: `crates/engine-host/helper/pythonpath/libregui_calc.py`

Hänge **ans Ende der Datei** an (davor zwei Leerzeilen):

```python
def subtotals(document, controller, arguments):
    """Group and Column are letters. The table is sorted by Group first."""
    cells = table_around(controller, arguments)
    start = cells.RangeAddress.StartColumn

    def place(name):
        cell = sheet_of(controller).getCellRangeByName(name.strip() + "1")
        return cell.RangeAddress.StartColumn - start

    column = uno.createUnoStruct("com.sun.star.sheet.SubTotalColumn")
    column.Column = place(arguments["Column"])
    column.Function = enum("sheet.GeneralFunction", arguments["Function"])
    descriptor = cells.createSubTotalDescriptor(True)
    descriptor.addNew((column,), place(arguments["Group"]))
    cells.applySubTotals(descriptor, True)


def subtotals_remove(document, controller, arguments):
    table_around(controller, arguments).removeSubTotals()
```

## Schritt 6: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Subtotals
subtotals-menu = Teilergebnis
subtotals = Teilergebnisse …
subtotals-remove = Teilergebnisse entfernen
subtotals-group = Gruppieren nach Spalte:
subtotals-function = Unter Verwendung von:
subtotals-column = Teilergebnis zu Spalte:
function-sum = Summe
function-count = Anzahl
function-average = Mittelwert
function-max = Maximum
function-min = Minimum
```

## Schritt 7: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Subtotals
subtotals-menu = Subtotal
subtotals = Subtotals…
subtotals-remove = Remove Subtotals
subtotals-group = At each change in column:
subtotals-function = Use function:
subtotals-column = Add subtotal to column:
function-sum = Sum
function-count = Count
function-average = Average
function-max = Max
function-min = Min
```

## Schritt 8: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn subtotals() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k09", "Ort\tZahl\nx\t1\nx\t2\ny\t4\n");
    let harness = &mut harness;
    go(harness, "A2");
    fill_in(harness, "subtotals", "");
    assert_eq!(editor(harness).notice(), None);
    expect(harness, "B4", "=TEILERGEBNIS(9;$B$2:$B$3)");
    go(harness, "A2");
    run(harness, "subtotals-remove");
    expect(harness, "B4", "4");
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards subtotals
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test subtotals ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
