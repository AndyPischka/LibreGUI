# K03: Durchgestrichen, hoch- und tiefgestellt, doppelt unterstrichen

**Ergebnis:** Ein Menü mit vier Schrifteffekten.

**Vorbild:** [02-menueband-start-einfuegen.md](../../../spec/excel-ui/02-menueband-start-einfuegen.md), Gruppe „Schriftart“

**Vorher fertig:** [K02](K02-zellen-einfuegen-und-loeschen-mit-versch.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("strike", Uno(".uno:Strikeout")),
    c("superscript", Uno(".uno:SuperScript")),
    c("subscript", Uno(".uno:SubScript")),
    c("underline-double", Uno(".uno:UnderlineDouble")),
```

## Schritt 2: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
              Color("fill-color", ".uno:BackgroundColor", "BackgroundColor.Color"),
```

Ersetze sie durch:

```rust
              Menu("font-effects", Look::Icon, &["strike", "superscript", "subscript", "underline-double"]),
              Color("fill-color", ".uno:BackgroundColor", "BackgroundColor.Color"),
```

## Schritt 3: `crates/calc/src/ribbon.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
        // New icons go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
        "font-effects" => "strikeout",
```

## Schritt 4: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Font effects
font-effects = Schrifteffekte
strike = Durchstreichen
    .keys = Ctrl+5
superscript = Hochgestellt
subscript = Tiefgestellt
underline-double = Doppelt unterstrichen
```

## Schritt 5: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Font effects
font-effects = Font Effects
strike = Strike Through
    .keys = Ctrl+5
superscript = Superscript
subscript = Subscript
underline-double = Double Underline
```

## Schritt 6: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn font_effects() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k03", "a\n");
    let harness = &mut harness;
    go(harness, "A1");
    press(harness, Modifiers::COMMAND, Key::Num5);
    state_is(harness, "Strikeout", "true");
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards font_effects
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test font_effects ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
