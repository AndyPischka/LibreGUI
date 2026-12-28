# K15: Zellenformatvorlagen

**Ergebnis:** Gut, Neutral, Schlecht, Überschrift, Ergebnis und Standard.

**Vorbild:** [02-menueband-start-einfuegen.md](../../../spec/excel-ui/02-menueband-start-einfuegen.md), Gruppe „Formatvorlagen“

**Vorher fertig:** [K14](K14-pivottable.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("style-default", Ask("style_apply", r#"{"Style":"Default"}"#)),
    c("style-good", Ask("style_apply", r#"{"Style":"Good"}"#)),
    c("style-neutral", Ask("style_apply", r#"{"Style":"Neutral"}"#)),
    c("style-bad", Ask("style_apply", r#"{"Style":"Bad"}"#)),
    c("style-heading", Ask("style_apply", r#"{"Style":"Heading 1"}"#)),
    c("style-total", Ask("style_apply", r#"{"Style":"Result"}"#)),
```

## Schritt 2: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
            &[Menu("condition-menu", Look::Small, &["condition-add", "condition-clear"])],
```

Ersetze sie durch:

```rust
            &[Menu("condition-menu", Look::Small, &["condition-add", "condition-clear"])],
            &[Menu("styles-menu", Look::Small, &["style-default", "style-good", "style-neutral",
                "style-bad", "style-heading", "style-total"])],
```

## Schritt 3: `crates/calc/src/ribbon.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
        // New icons go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
        "styles-menu" => "style-normal",
```

## Schritt 4: `crates/engine-host/helper/pythonpath/libregui_calc.py`

Hänge **ans Ende der Datei** an (davor zwei Leerzeilen):

```python
# What a style gets when the document does not have it yet.
STYLES = {
    "Good": {"CellBackColor": 0xC6EFCE, "CharColor": 0x006100},
    "Neutral": {"CellBackColor": 0xFFEB9C, "CharColor": 0x9C5700},
    "Bad": {"CellBackColor": 0xFFC7CE, "CharColor": 0x9C0006},
    "Heading 1": {"CharHeight": 15.0, "CharWeight": 150.0, "CharColor": 0x44546A},
    "Result": {"CharWeight": 150.0},
}


def style_apply(document, controller, arguments):
    name = arguments["Style"]
    styles = document.StyleFamilies.getByName("CellStyles")
    if name in STYLES and not styles.hasByName(name):
        style = document.createInstance("com.sun.star.style.CellStyle")
        styles.insertByName(name, style)
        for key, value in STYLES[name].items():
            setattr(style, key, value)
    range_of(controller, arguments).CellStyle = name
```

## Schritt 5: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Cell styles
styles-menu = Zellenformatvorlagen
style-default = Standard
style-good = Gut
style-neutral = Neutral
style-bad = Schlecht
style-heading = Überschrift 1
style-total = Ergebnis
```

## Schritt 6: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Cell styles
styles-menu = Cell Styles
style-default = Normal
style-good = Good
style-neutral = Neutral
style-bad = Bad
style-heading = Heading 1
style-total = Total
```

## Schritt 7: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn cell_styles() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k15", "a\nb\n");
    let harness = &mut harness;
    for (cell, id) in [("A1", "style-good"), ("A2", "style-heading")] {
        go(harness, cell);
        run(harness, id);
        assert_eq!(editor(harness).notice(), None, "{id}");
    }
    assert!(saved(harness, &files).contains("table:style-name=\"Good\""));
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards cell_styles
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test cell_styles ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
