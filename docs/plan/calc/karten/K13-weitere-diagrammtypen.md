# K13: Weitere Diagrammtypen

**Ergebnis:** Ring- und Netzdiagramm.

**Vorbild:** [02-menueband-start-einfuegen.md](../../../spec/excel-ui/02-menueband-start-einfuegen.md), Gruppe „Diagramme“

**Vorher fertig:** [K12](K12-auswahlliste-der-datenueberpruefung-alt.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("chart-doughnut", Do(O::Chart("doughnut"))),
    c("chart-radar", Do(O::Chart("radar"))),
```

## Schritt 2: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
            &[&[Small("chart-area")], &[Small("chart-scatter")]],
```

Ersetze sie durch:

```rust
            &[&[Small("chart-area")], &[Small("chart-scatter")]],
            &[&[Small("chart-doughnut")], &[Small("chart-radar")]],
```

## Schritt 3: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# More charts
chart-doughnut = Ringdiagramm
chart-radar = Netzdiagramm
```

## Schritt 4: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# More charts
chart-doughnut = Doughnut Chart
chart-radar = Radar Chart
```

## Schritt 5: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn more_charts() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k13", "\tx\na\t1\nb\t2\nc\t3\n");
    let harness = &mut harness;
    for id in ["chart-doughnut", "chart-radar"] {
        go(harness, "A1");
        run(harness, id);
        assert_eq!(editor(harness).notice(), None, "{id}");
    }
    screenshot(harness, "calc-k13.png");
    assert_eq!(saved(harness, &files).matches("<draw:object ").count(), 2);
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards more_charts
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test more_charts ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
