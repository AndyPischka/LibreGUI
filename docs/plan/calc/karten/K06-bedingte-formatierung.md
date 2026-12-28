# K06: Bedingte Formatierung

**Ergebnis:** Ein Formular legt eine Regel mit einer von drei Farben an; ein zweiter Befehl löscht die Regeln der Auswahl.

**Vorbild:** [02-menueband-start-einfuegen.md](../../../spec/excel-ui/02-menueband-start-einfuegen.md), Gruppe „Formatvorlagen“

**Vorher fertig:** [K05](K05-seitenumbrueche.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("condition-add", Dialog(&forms::CONDITION)),
    c("condition-clear", Ask("condition_clear", "{}")),
```

## Schritt 2: `crates/calc/src/forms.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
// New forms go above this line.
```

Füge **direkt darüber** ein, gefolgt von einer Leerzeile. Die Zeile selbst bleibt stehen:

```rust
pub static CONDITION: Form = Form {
    title: "condition-add",
    read: "",
    run: "condition_simple",
    fixed: "{}",
    fields: &[
        f(
            "Operator",
            "condition-operator",
            Kind::Choice(&[
                ("GREATER", "operator-greater"),
                ("LESS", "operator-less"),
                ("BETWEEN", "operator-between"),
                ("EQUAL", "operator-equal"),
                ("NOT_EQUAL", "operator-not-equal"),
                ("FORMULA", "condition-formula"),
            ]),
            "\"GREATER\"",
        ),
        f("Formula1", "condition-first", Kind::Text, "\"\""),
        f("Formula2", "condition-second", Kind::Text, "\"\""),
        f(
            "Look",
            "condition-look",
            Kind::Choice(&[
                ("Red", "look-red"),
                ("Yellow", "look-yellow"),
                ("Green", "look-green"),
            ]),
            "\"Red\"",
        ),
    ],
    done: "",
};
```

## Schritt 3: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
        Group { id: "group-cells", more: "", columns: &[&[
```

Ersetze sie durch:

```rust
        Group { id: "group-styles", more: "", columns: &[&[
            &[Menu("condition-menu", Look::Small, &["condition-add", "condition-clear"])],
        ]]},
        Group { id: "group-cells", more: "", columns: &[&[
```

## Schritt 4: `crates/calc/src/ribbon.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
        // New icons go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
        "condition-menu" => "highlight",
```

## Schritt 5: `crates/engine-host/helper/pythonpath/libregui_calc.py`

Hänge **ans Ende der Datei** an (davor zwei Leerzeilen):

```python
# Background and text, as Excel's preset rules have them.
LOOKS = {"Red": (0xFFC7CE, 0x9C0006), "Yellow": (0xFFEB9C, 0x9C5700),
         "Green": (0xC6EFCE, 0x006100)}


def condition_simple(document, controller, arguments):
    back, color = LOOKS[arguments["Look"]]
    condition_add(document, controller, dict(
        arguments, Style="LibreGUI " + arguments["Look"], Back=back, Color=color))


def condition_clear(document, controller, arguments):
    cells = range_of(controller, arguments)
    rules = cells.ConditionalFormat
    rules.clear()
    cells.ConditionalFormat = rules
```

## Schritt 6: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Conditional formatting
group-styles = Formatvorlagen
condition-menu = Bedingte Formatierung
condition-add = Neue Regel …
condition-clear = Regeln in gewählten Zellen löschen
condition-operator = Zellwert ist:
condition-formula = Formel ergibt WAHR
condition-first = Wert oder Formel:
condition-second = Zweiter Wert (nur bei „zwischen“):
condition-look = Formatierung:
look-red = Hellrote Füllung, dunkelroter Text
look-yellow = Gelbe Füllung, dunkelgelber Text
look-green = Grüne Füllung, dunkelgrüner Text
```

## Schritt 7: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Conditional formatting
group-styles = Styles
condition-menu = Conditional Formatting
condition-add = New Rule…
condition-clear = Clear Rules from Selected Cells
condition-operator = Cell value is:
condition-formula = Formula is TRUE
condition-first = Value or formula:
condition-second = Second value (only for “between”):
condition-look = Format:
look-red = Light red fill, dark red text
look-yellow = Yellow fill, dark yellow text
look-green = Green fill, dark green text
```

## Schritt 8: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn conditional_formatting() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k06", "1\n9\n");
    let harness = &mut harness;
    go(harness, "A1:A2");
    run(harness, "condition-add");
    run_until(harness, "dialog", |e| e.has_dialog());
    settle(harness);
    let field = harness.get_by_label("Wert oder Formel:");
    field.focus();
    harness.step();
    text(harness, "5");
    click_label(harness, "OK");
    settle(harness);
    assert_eq!(editor(harness).notice(), None);
    screenshot(harness, "calc-k06.png");
    let xml = saved(harness, &files);
    assert!(xml.contains("calcext:conditional-format "), "{xml}");
    go(harness, "A1:A2");
    run(harness, "condition-clear");
    assert!(!saved(harness, &files).contains("calcext:conditional-format "));
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards conditional_formatting
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test conditional_formatting ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
