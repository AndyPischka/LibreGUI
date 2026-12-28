# K04: Einzelne Spurpfeile entfernen

**Ergebnis:** „Pfeile entfernen“ wird ein Menü mit drei Einträgen.

**Vorbild:** [03-menueband-weitere.md](../../../spec/excel-ui/03-menueband-weitere.md), Gruppe „Formelüberwachung“

**Vorher fertig:** [K03](K03-durchgestrichen-hoch-und-tiefgestellt-do.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("trace-remove-precedents", Uno(".uno:ClearArrowPrecedents")),
    c("trace-remove-dependents", Uno(".uno:ClearArrowDependents")),
```

## Schritt 2: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
&[Small("trace-remove")]
```

Ersetze sie durch:

```rust
&[Menu("trace-menu", Look::Small, &["trace-remove", "trace-remove-precedents", "trace-remove-dependents"])]
```

## Schritt 3: `crates/calc/src/ribbon.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
        // New icons go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
        "trace-menu" => "reject",
```

## Schritt 4: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Arrows
trace-menu = Pfeile entfernen
trace-remove-precedents = Spur zum Vorgänger entfernen
trace-remove-dependents = Spur zum Nachfolger entfernen
```

## Schritt 5: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Arrows
trace-menu = Remove Arrows
trace-remove-precedents = Remove Precedent Arrows
trace-remove-dependents = Remove Dependent Arrows
```

## Schritt 6: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn arrows_of_formulas() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k04", "1\n=A1\n");
    let harness = &mut harness;
    go(harness, "A2");
    for id in ["trace-precedents", "trace-remove-precedents", "trace-remove-dependents"] {
        run(harness, id);
        assert_eq!(editor(harness).notice(), None, "{id}");
    }
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards arrows_of_formulas
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test arrows_of_formulas ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
