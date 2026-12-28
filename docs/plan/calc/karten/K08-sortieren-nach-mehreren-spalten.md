# K08: Sortieren nach mehreren Spalten

**Ergebnis:** Ein Formular mit bis zu drei Spalten, angegeben als Buchstaben.

**Vorbild:** [06-dialoge-daten-formeln.md](../../../spec/excel-ui/06-dialoge-daten-formeln.md), Dialog „Sortieren“

**Vorher fertig:** [K07](K07-kopf-und-fusszeile.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("sort-dialog", Dialog(&forms::SORT)),
```

## Schritt 2: `crates/calc/src/forms.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
// New forms go above this line.
```

Füge **direkt darüber** ein, gefolgt von einer Leerzeile. Die Zeile selbst bleibt stehen:

```rust
const DIRECTIONS: Kind = Kind::Choice(&[("up", "sort-up"), ("down", "sort-down")]);

pub static SORT: Form = Form {
    title: "sort-dialog",
    read: "",
    run: "sort_by",
    fixed: "{}",
    fields: &[
        f("Column1", "sort-first", Kind::Text, "\"A\""),
        f("Order1", "sort-order", DIRECTIONS, "\"up\""),
        f("Column2", "sort-second", Kind::Text, "\"\""),
        f("Order2", "sort-order", DIRECTIONS, "\"up\""),
        f("Column3", "sort-third", Kind::Text, "\"\""),
        f("Order3", "sort-order", DIRECTIONS, "\"up\""),
        f("Header", "has-headers", Kind::Check, "true"),
    ],
    done: "",
};
```

## Schritt 3: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
            &[&[Small("sort-ascending")], &[Small("sort-descending")]],
```

Ersetze sie durch:

```rust
            &[&[Small("sort-ascending")], &[Small("sort-descending")], &[Small("sort-dialog")]],
```

## Schritt 4: `crates/calc/src/ribbon.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
        // New icons go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
        "sort-dialog" => "sort",
```

## Schritt 5: `crates/engine-host/helper/pythonpath/libregui_calc.py`

Hänge **ans Ende der Datei** an (davor zwei Leerzeilen):

```python
def sort_by(document, controller, arguments):
    """Up to three columns by their letters."""
    start = table_around(controller, arguments).RangeAddress.StartColumn
    keys = []
    for number in "123":
        name = arguments["Column" + number].strip()
        if name:
            place = sheet_of(controller).getCellRangeByName(name + "1").RangeAddress
            keys.append([place.StartColumn - start, arguments["Order" + number] == "up"])
    sort(document, controller, {"Keys": keys, "Header": arguments["Header"]})
```

## Schritt 6: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Sort dialog
sort-dialog = Benutzerdefiniertes Sortieren …
sort-first = Sortieren nach Spalte:
sort-second = Dann nach Spalte:
sort-third = Zuletzt nach Spalte:
sort-order = Reihenfolge:
sort-up = Aufsteigend
sort-down = Absteigend
```

## Schritt 7: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Sort dialog
sort-dialog = Custom Sort…
sort-first = Sort by column:
sort-second = Then by column:
sort-third = Last by column:
sort-order = Order:
sort-up = Ascending
sort-down = Descending
```

## Schritt 8: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn sorting_by_columns() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k08", "Name\tZahl\nc\t1\na\t2\nb\t3\n");
    let harness = &mut harness;
    go(harness, "A2");
    fill_in(harness, "sort-dialog", "");
    assert_eq!(editor(harness).notice(), None);
    expect(harness, "A1", "Name");
    expect(harness, "A2", "a");
    expect(harness, "B4", "1");
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards sorting_by_columns
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test sorting_by_columns ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
