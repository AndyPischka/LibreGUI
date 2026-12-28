# K14: PivotTable

**Ergebnis:** Legt aus der Tabelle um die aktive Zelle eine Pivot-Tabelle auf einem neuen Blatt an.

**Vorbild:** [07-dialoge-einfuegen-seite-sonstige.md](../../../spec/excel-ui/07-dialoge-einfuegen-seite-sonstige.md), PivotTable

**Vorher fertig:** [K13](K13-weitere-diagrammtypen.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("pivot", Dialog(&forms::PIVOT)),
```

## Schritt 2: `crates/calc/src/forms.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
// New forms go above this line.
```

Füge **direkt darüber** ein, gefolgt von einer Leerzeile. Die Zeile selbst bleibt stehen:

```rust
pub static PIVOT: Form = Form {
    title: "pivot",
    read: "",
    run: "pivot",
    fixed: "{}",
    fields: &[
        f("Rows", "pivot-rows", Kind::Text, "\"\""),
        f("Columns", "pivot-columns", Kind::Text, "\"\""),
        f("Values", "pivot-values", Kind::Text, "\"\""),
        f(
            "Function",
            "pivot-function",
            Kind::Choice(&[
                ("SUM", "pivot-sum"),
                ("COUNT", "pivot-count"),
                ("AVERAGE", "pivot-average"),
            ]),
            "\"SUM\"",
        ),
    ],
    done: "",
};
```

## Schritt 3: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
        Group { id: "group-charts",
```

Ersetze sie durch:

```rust
        Group { id: "group-tables", more: "", columns: &[&[&[Big("pivot")]]]},
        Group { id: "group-charts",
```

## Schritt 4: `crates/calc/src/ribbon.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
        // New icons go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
        "pivot" => "table",
```

## Schritt 5: `crates/engine-host/helper/pythonpath/libregui_calc.py`

Hänge **ans Ende der Datei** an (davor zwei Leerzeilen):

```python
def pivot(document, controller, arguments):
    """Rows, Columns and Values are headers of the table around the cursor."""
    source = table_around(controller, arguments).RangeAddress
    tables = sheet_of(controller).DataPilotTables
    descriptor = tables.createDataPilotDescriptor()
    descriptor.setSourceRange(source)
    fields = descriptor.DataPilotFields
    for name, role in (("Rows", "ROW"), ("Columns", "COLUMN"), ("Values", "DATA")):
        header = arguments[name].strip()
        if not header:
            continue
        if not fields.hasByName(header):
            raise ValueError("no column " + header)
        field = fields.getByName(header)
        field.Orientation = enum("sheet.DataPilotFieldOrientation", role)
        if role == "DATA":
            field.Function = enum("sheet.GeneralFunction", arguments["Function"])
    number = 1
    while document.Sheets.hasByName("Pivot" + str(number)):
        number += 1
    name = "Pivot" + str(number)
    index = source.Sheet + 1
    document.Sheets.insertNewByName(name, index)
    sheet = document.Sheets.getByIndex(index)
    place = sheet.getCellByPosition(0, 0).CellAddress
    sheet.DataPilotTables.insertNewByName(name, place, descriptor)
    controller.setActiveSheet(sheet)
```

## Schritt 6: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Pivot table
group-tables = Tabellen
pivot = PivotTable …
pivot-rows = Zeilen (Überschrift der Spalte):
pivot-columns = Spalten (Überschrift, darf leer sein):
pivot-values = Werte (Überschrift):
pivot-function = Werte zusammenfassen mit:
pivot-sum = Summe
pivot-count = Anzahl
pivot-average = Mittelwert
```

## Schritt 7: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Pivot table
group-tables = Tables
pivot = PivotTable…
pivot-rows = Rows (header of the column):
pivot-columns = Columns (header, may be empty):
pivot-values = Values (header):
pivot-function = Summarize values by:
pivot-sum = Sum
pivot-count = Count
pivot-average = Average
```

## Schritt 8: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn pivot_table() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k14", "Ort\tZahl\nx\t1\ny\t2\nx\t4\n");
    let harness = &mut harness;
    go(harness, "A2");
    run(harness, "pivot");
    run_until(harness, "dialog", |e| e.has_dialog());
    settle(harness);
    text(harness, "Ort");
    harness.get_by_label("Werte (Überschrift):").focus();
    harness.step();
    text(harness, "Zahl");
    click_label(harness, "OK");
    run_until(harness, "sheet", |e| {
        e.sheet_names() == ["Tabelle1", "Pivot1"] || e.notice().is_some()
    });
    settle(harness);
    assert_eq!(editor(harness).notice(), None);
    screenshot(harness, "calc-k14.png");
    // A click on the arrow must not open the list of LibreOffice.
    let at = editor(harness).cell_rect(0, 2).right_bottom() - vec2(6.0, 6.0);
    click(harness, at);
    run_until(harness, "click", |e| e.address() == "A3");
    expect(harness, "B4", "5");
    let xml = saved(harness, &files);
    assert!(xml.contains("table:data-pilot-table "), "{xml}");
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards pivot_table
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test pivot_table ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
