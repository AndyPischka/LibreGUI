# K18: Hyperlink

**Ergebnis:** Schreibt einen Link mit eigenem Text in die Zelle.

**Vorbild:** [02-menueband-start-einfuegen.md](../../../spec/excel-ui/02-menueband-start-einfuegen.md), Gruppe „Links“

**Vorher fertig:** [K17](K17-autosumme-mit-anderen-funktionen.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("link", Dialog(&forms::LINK)),
```

## Schritt 2: `crates/calc/src/forms.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
// New forms go above this line.
```

Füge **direkt darüber** ein, gefolgt von einer Leerzeile. Die Zeile selbst bleibt stehen:

```rust
pub static LINK: Form = Form {
    title: "link",
    read: "",
    run: "link",
    fixed: "{}",
    fields: &[
        f("Text", "link-text", Kind::Text, "\"\""),
        f("Address", "link-address", Kind::Text, "\"https://\""),
    ],
    done: "",
};
```

## Schritt 3: `crates/calc/src/ribbon.rs`

Suche diese Zeilen. Sie kommen genau einmal vor:

```rust
            &[&[Small("chart-doughnut")], &[Small("chart-radar")]],
        ]},
```

Ersetze sie durch:

```rust
            &[&[Small("chart-doughnut")], &[Small("chart-radar")]],
        ]},
        Group { id: "group-links", more: "", columns: &[&[&[Big("link")]]]},
```

## Schritt 4: `crates/engine-host/helper/pythonpath/libregui_calc.py`

Hänge **ans Ende der Datei** an (davor zwei Leerzeilen):

```python
def link(document, controller, arguments):
    cell = range_of(controller, arguments).getCellByPosition(0, 0)
    field = document.createInstance("com.sun.star.text.TextField.URL")
    field.URL = arguments["Address"]
    field.Representation = arguments["Text"] or arguments["Address"]
    cell.String = ""
    cell.insertTextContent(cell.createTextCursor(), field, False)
```

## Schritt 5: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Link
group-links = Links
link = Link …
    .keys = Ctrl+K
link-text = Anzuzeigender Text:
link-address = Adresse:
```

## Schritt 6: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Link
group-links = Links
link = Link…
    .keys = Ctrl+K
link-text = Text to display:
link-address = Address:
```

## Schritt 7: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn links() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k18", "");
    let harness = &mut harness;
    go(harness, "A1");
    fill_in(harness, "link", "Seite");
    assert_eq!(editor(harness).notice(), None);
    let xml = saved(harness, &files);
    assert!(xml.contains("xlink:href=\"https://") && xml.contains(">Seite<"), "{xml}");
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards links
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test links ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
