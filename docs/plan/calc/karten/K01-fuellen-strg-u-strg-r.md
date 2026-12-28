# K01: Füllen (Strg+U, Strg+R)

**Ergebnis:** Vier Befehle füllen die Auswahl von der ersten Zelle aus nach unten, rechts, oben oder links.

**Vorbild:** [02-menueband-start-einfuegen.md](../../../spec/excel-ui/02-menueband-start-einfuegen.md), Gruppe „Bearbeiten“

**Vorher fertig:** [AP4](../AP4-fenster.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("fill-down", Uno(".uno:FillDown")),
    c("fill-right", Uno(".uno:FillRight")),
    c("fill-up", Uno(".uno:FillUp")),
    c("fill-left", Uno(".uno:FillLeft")),
```

## Schritt 2: `crates/calc/src/ribbon.rs`

Suche diese Zeilen. Sie kommen genau einmal vor:

```rust
            &[Menu("sort-filter-menu", Look::Small, &["sort-ascending", "sort-descending", "filter"])],
        ]]},
```

Ersetze sie durch:

```rust
            &[Menu("sort-filter-menu", Look::Small, &["sort-ascending", "sort-descending", "filter"])],
        ], &[
            &[Menu("fill-menu", Look::Small, &["fill-down", "fill-right", "fill-up", "fill-left"])],
        ]]},
```

## Schritt 3: `crates/calc/src/ribbon.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
        // New icons go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
        "fill-menu" => "rows-below",
```

## Schritt 4: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Fill
fill-menu = Füllbereich
fill-down = Unten
    .keys = Ctrl+U
fill-right = Rechts
    .keys = Ctrl+R
fill-up = Oben
fill-left = Links
```

## Schritt 5: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Fill
fill-menu = Fill
fill-down = Down
    .keys = Ctrl+D
fill-right = Right
    .keys = Ctrl+R
fill-up = Up
fill-left = Left
```

## Schritt 6: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn filling_with_commands() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k01", "7\n\n\n");
    let harness = &mut harness;
    go(harness, "A1:A3");
    run(harness, "fill-down");
    expect(harness, "A3", "7");
    go(harness, "A3:C3");
    run(harness, "fill-right");
    expect(harness, "C3", "7");
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards filling_with_commands
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test filling_with_commands ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
