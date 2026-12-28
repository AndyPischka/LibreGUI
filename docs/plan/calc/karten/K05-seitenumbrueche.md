# K05: Seitenumbrüche

**Ergebnis:** Umbrüche einfügen, entfernen und alle zurücksetzen.

**Vorbild:** [03-menueband-weitere.md](../../../spec/excel-ui/03-menueband-weitere.md), Gruppe „Seite einrichten“

**Vorher fertig:** [K04](K04-einzelne-spurpfeile-entfernen.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("row-break", Uno(".uno:InsertRowBreak")),
    c("column-break", Uno(".uno:InsertColumnBreak")),
    c("row-break-delete", Uno(".uno:DeleteRowbreak")),
    c("column-break-delete", Uno(".uno:DeleteColumnbreak")),
    c("breaks-reset", Uno(".uno:DeleteAllBreaks")),
```

## Schritt 2: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
            &[&[Menu("print-area", Look::Big, &["print-area-set", "print-area-clear"])]],
```

Ersetze sie durch:

```rust
            &[&[Menu("print-area", Look::Big, &["print-area-set", "print-area-clear"])]],
            &[&[Menu("breaks", Look::Big, &["row-break", "column-break", "row-break-delete",
                "column-break-delete", "breaks-reset"])]],
```

## Schritt 3: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Page breaks
breaks = Umbrüche
row-break = Umbruch über der Zeile einfügen
column-break = Umbruch links der Spalte einfügen
row-break-delete = Umbruch über der Zeile entfernen
column-break-delete = Umbruch links der Spalte entfernen
breaks-reset = Alle Umbrüche zurücksetzen
```

## Schritt 4: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Page breaks
breaks = Breaks
row-break = Insert Break above Row
column-break = Insert Break left of Column
row-break-delete = Remove Break above Row
column-break-delete = Remove Break left of Column
breaks-reset = Reset All Page Breaks
```

## Schritt 5: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn page_breaks() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k05", "a\nb\nc\n");
    let harness = &mut harness;
    go(harness, "A2");
    run(harness, "row-break");
    let xml = saved(harness, &files);
    assert!(xml.contains("fo:break-before=\"page\""), "{xml}");
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards page_breaks
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test page_breaks ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
