# K10: Suchen und Ersetzen

**Ergebnis:** Zwei Formulare: weitersuchen ab der aktiven Zelle, und alles ersetzen.

**Vorbild:** [05-dialoge-zellen.md](../../../spec/excel-ui/05-dialoge-zellen.md), Dialog „Suchen und Ersetzen“

**Vorher fertig:** [K09](K09-teilergebnisse.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("find", Dialog(&forms::FIND)),
    c("replace", Dialog(&forms::REPLACE)),
```

## Schritt 2: `crates/calc/src/forms.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
// New forms go above this line.
```

Füge **direkt darüber** ein, gefolgt von einer Leerzeile. Die Zeile selbst bleibt stehen:

```rust
pub static FIND: Form = Form {
    title: "find",
    read: "",
    run: "find",
    fixed: "{}",
    fields: &[
        f("Text", "find-text", Kind::Text, "\"\""),
        f("Case", "find-case", Kind::Check, "false"),
        f("Whole", "find-whole", Kind::Check, "false"),
    ],
    done: "find-done",
};

pub static REPLACE: Form = Form {
    title: "replace",
    read: "",
    run: "replace_all",
    fixed: "{}",
    fields: &[
        f("Text", "find-text", Kind::Text, "\"\""),
        f("New", "replace-text", Kind::Text, "\"\""),
        f("Case", "find-case", Kind::Check, "false"),
        f("Whole", "find-whole", Kind::Check, "false"),
    ],
    done: "replace-done",
};
```

## Schritt 3: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
&["fill-down", "fill-right", "fill-up", "fill-left"])],
```

Ersetze sie durch:

```rust
&["fill-down", "fill-right", "fill-up", "fill-left"])],
            &[Menu("find-menu", Look::Small, &["find", "replace", "go-to"])],
```

## Schritt 4: `crates/calc/src/ribbon.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
        // New icons go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
        "find-menu" => "find",
```

## Schritt 5: `crates/engine-host/helper/pythonpath/libregui_calc.py`

Suche diese Zeile. Sie kommt genau einmal vor:

```python
    # New reading functions go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```python
    "find",
```

## Schritt 6: `crates/engine-host/helper/pythonpath/libregui_calc.py`

Hänge **ans Ende der Datei** an (davor zwei Leerzeilen):

```python
def find(document, controller, arguments):
    """Selects the next cell with the text, row by row and round again."""
    sheet = sheet_of(controller)
    wanted = sheet.createSearchDescriptor()
    wanted.SearchString = arguments["Text"]
    wanted.SearchCaseSensitive = arguments["Case"]
    wanted.SearchWords = arguments["Whole"]
    found = sheet.findAll(wanted) if arguments["Text"] else None
    places = []
    for index in range(found.Count if found else 0):
        area = found.getByIndex(index).RangeAddress
        for row in range(area.StartRow, area.EndRow + 1):
            for column in range(area.StartColumn, area.EndColumn + 1):
                places.append((row, column))
    if places:
        here = range_of(controller, {}).RangeAddress
        after = [p for p in sorted(places) if p > (here.StartRow, here.StartColumn)]
        row, column = after[0] if after else min(places)
        controller.select(sheet.getCellByPosition(column, row))
    return {"Count": len(places)}


def replace_all(document, controller, arguments):
    sheet = sheet_of(controller)
    wanted = sheet.createReplaceDescriptor()
    wanted.SearchString = arguments["Text"]
    wanted.ReplaceString = arguments["New"]
    wanted.SearchCaseSensitive = arguments["Case"]
    wanted.SearchWords = arguments["Whole"]
    return {"Count": sheet.replaceAll(wanted) if arguments["Text"] else 0}
```

## Schritt 7: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Find and replace
find-menu = Suchen und Auswählen
find = Suchen …
    .keys = Ctrl+F
replace = Ersetzen …
    .keys = Ctrl+H
find-text = Suchen nach:
replace-text = Ersetzen durch:
find-case = Groß-/Kleinschreibung beachten
find-whole = Gesamten Zellinhalt vergleichen
find-done = { $Count } Zellen gefunden.
replace-done = { $Count } Ersetzungen vorgenommen.
```

## Schritt 8: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Find and replace
find-menu = Find & Select
find = Find…
    .keys = Ctrl+F
replace = Replace…
    .keys = Ctrl+H
find-text = Find what:
replace-text = Replace with:
find-case = Match case
find-whole = Match entire cell contents
find-done = { $Count } cells found.
replace-done = { $Count } replacements made.
```

## Schritt 9: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn finding_and_replacing() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k10", "a\tHaus\nHausboot\tb\n");
    let harness = &mut harness;
    go(harness, "A1");
    fill_in(harness, "find", "haus");
    run_until(harness, "first", |e| e.address() == "B1");
    assert_eq!(editor(harness).take_notice().unwrap(), "2 Zellen gefunden.");
    fill_in(harness, "find", "haus");
    run_until(harness, "second", |e| e.address() == "A2");
    fill_in(harness, "replace", "Haus");
    expect(harness, "A2", "boot");
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards finding_and_replacing
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test finding_and_replacing ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
