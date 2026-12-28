# K07: Kopf- und Fußzeile

**Ergebnis:** Ein Formular liest und setzt die sechs Felder.

**Vorbild:** [07-dialoge-einfuegen-seite-sonstige.md](../../../spec/excel-ui/07-dialoge-einfuegen-seite-sonstige.md), Dialog „Seite einrichten“

**Vorher fertig:** [K06](K06-bedingte-formatierung.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("header-footer", Dialog(&forms::HEADER)),
```

## Schritt 2: `crates/calc/src/forms.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
// New forms go above this line.
```

Füge **direkt darüber** ein, gefolgt von einer Leerzeile. Die Zeile selbst bleibt stehen:

```rust
pub static HEADER: Form = Form {
    title: "header-footer",
    read: "header_all",
    run: "header_all",
    fixed: "{}",
    fields: &[
        f("HeaderLeft", "header-left", Kind::Text, "\"\""),
        f("HeaderCenter", "header-center", Kind::Text, "\"\""),
        f("HeaderRight", "header-right", Kind::Text, "\"\""),
        f("FooterLeft", "footer-left", Kind::Text, "\"\""),
        f("FooterCenter", "footer-center", Kind::Text, "\"\""),
        f("FooterRight", "footer-right", Kind::Text, "\"\""),
    ],
    done: "",
};
```

## Schritt 3: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
        Group { id: "group-sheet-options", more: "", columns: 
```

Ersetze sie durch:

```rust
        Group { id: "group-header", more: "", columns: &[&[&[Big("header-footer")]]]},
        Group { id: "group-sheet-options", more: "", columns: 
```

## Schritt 4: `crates/calc/src/ribbon.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
        // New icons go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
        "header-footer" => "header",
```

## Schritt 5: `crates/engine-host/helper/pythonpath/libregui_calc.py`

Hänge **ans Ende der Datei** an (davor zwei Leerzeilen):

```python
def header_all(document, controller, arguments):
    """Sets the parts given, such as HeaderLeft, and returns all six. A part
    that does not change is left alone: it may contain fields."""
    styles = document.StyleFamilies.getByName("PageStyles")
    style = styles.getByName(sheet_of(controller).PageStyle)
    result = {}
    for which in ("Header", "Footer"):
        for part in ("Left", "Center", "Right"):
            name = which + part
            content = getattr(style, "RightPage" + which + "Content")
            text = getattr(content, part + "Text")
            if name in arguments and text.String != arguments[name]:
                text.String = arguments[name]
                setattr(style, which + "IsOn", True)
                setattr(style, "RightPage" + which + "Content", content)
            result[name] = arguments.get(name, text.String)
    return result
```

## Schritt 6: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Header and footer
group-header = Kopf- und Fußzeile
header-footer = Kopf- und Fußzeile …
header-left = Kopfzeile links:
header-center = Kopfzeile Mitte:
header-right = Kopfzeile rechts:
footer-left = Fußzeile links:
footer-center = Fußzeile Mitte:
footer-right = Fußzeile rechts:
```

## Schritt 7: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Header and footer
group-header = Header & Footer
header-footer = Header & Footer…
header-left = Header left:
header-center = Header center:
header-right = Header right:
footer-left = Footer left:
footer-center = Footer center:
footer-right = Footer right:
```

## Schritt 8: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn header_and_footer() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k07", "a\n");
    let harness = &mut harness;
    fill_in(harness, "header-footer", "Entwurf");
    assert_eq!(editor(harness).notice(), None);
    saved(harness, &files);
    assert!(xml(&files.join("saved.ods"), "styles.xml").contains("Entwurf"));
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards header_and_footer
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test header_and_footer ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
