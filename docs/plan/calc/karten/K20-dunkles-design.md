# K20: Dunkles Design

**Ergebnis:** Ein Befehl schaltet zwischen hellem und dunklem Fenster um; das Blatt bleibt weiß.

**Vorbild:** [08-optionen.md](../../../spec/excel-ui/08-optionen.md), Seite „Allgemein“

**Vorher fertig:** [K19](K19-zuletzt-verwendete-dateien.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
    FormulaBar,
```

Ersetze sie durch:

```rust
    FormulaBar,
    DarkMode,
```

## Schritt 2: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("dark-mode", Do(O::DarkMode)),
```

## Schritt 3: `crates/calc/src/lib.rs`

Suche diese Zeilen. Sie kommen genau einmal vor:

```rust
    show_formula: bool,
    ribbon:
```

Ersetze sie durch:

```rust
    show_formula: bool,
    dark: bool,
    ribbon:
```

## Schritt 4: `crates/calc/src/lib.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
            show_formula: true,
```

Ersetze sie durch:

```rust
            show_formula: true,
            dark: false,
```

## Schritt 5: `crates/calc/src/lib.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
            Own::FormulaBar => self.show_formula ^= true,
```

Ersetze sie durch:

```rust
            Own::FormulaBar => self.show_formula ^= true,
            Own::DarkMode => {
                self.dark ^= true;
                app::theme::apply(&self.ctx, self.dark);
            }
```

## Schritt 6: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
&[&[Small("formula-bar")], &[Small("gridlines")]]
```

Ersetze sie durch:

```rust
&[&[Small("formula-bar")], &[Small("gridlines")], &[Small("dark-mode")]]
```

## Schritt 7: `crates/calc/src/ribbon.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
        // New icons go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
        "formula-bar" => "ruler",
```

## Schritt 8: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Dark mode
dark-mode = Dunkles Design
```

## Schritt 9: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Dark mode
dark-mode = Dark Mode
```

## Schritt 10: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn dark_mode() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k20", "a\n");
    let harness = &mut harness;
    run(harness, "dark-mode");
    assert!(harness.ctx.global_style().visuals.dark_mode);
    screenshot(harness, "calc-k20.png");
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards dark_mode
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test dark_mode ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
