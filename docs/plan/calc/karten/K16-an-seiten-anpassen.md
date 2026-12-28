# K16: An Seiten anpassen

**Ergebnis:** Das Blatt auf eine Seite oder auf eine Seitenbreite verkleinern.

**Vorbild:** [03-menueband-weitere.md](../../../spec/excel-ui/03-menueband-weitere.md), Gruppe „An Format anpassen“

**Vorher fertig:** [K15](K15-zellenformatvorlagen.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("fit-page", Ask("page", r#"{"ScaleToPagesX":1,"ScaleToPagesY":1}"#)),
    c("fit-width", Ask("page", r#"{"ScaleToPagesX":1,"ScaleToPagesY":0}"#)),
    c("fit-none", Ask("page", r#"{"PageScale":100}"#)),
```

## Schritt 2: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
        Group { id: "group-header",
```

Ersetze sie durch:

```rust
        Group { id: "group-fit", more: "", columns: &[
            &[&[Small("fit-page")], &[Small("fit-width")], &[Small("fit-none")]],
        ]},
        Group { id: "group-header",
```

## Schritt 3: `crates/calc/src/ribbon.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
        // New icons go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
        "fit-page" => "one-page",
        "fit-none" => "zoom-100",
```

## Schritt 4: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Fit to pages
group-fit = An Format anpassen
fit-page = Auf einer Seite darstellen
fit-width = Alle Spalten auf einer Seite darstellen
fit-none = Keine Skalierung
```

## Schritt 5: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Fit to pages
group-fit = Scale to Fit
fit-page = Fit Sheet on One Page
fit-width = Fit All Columns on One Page
fit-none = No Scaling
```

## Schritt 6: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn fitting_to_pages() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k16", "a\n");
    let harness = &mut harness;
    run(harness, "fit-page");
    saved(harness, &files);
    let styles = xml(&files.join("saved.ods"), "styles.xml");
    assert!(styles.contains("style:scale-to-X=\"1\""), "{styles}");
    run(harness, "fit-none");
    saved(harness, &files);
    let styles = xml(&files.join("saved.ods"), "styles.xml");
    assert!(!styles.contains("style:scale-to-X=\"1\""), "{styles}");
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards fitting_to_pages
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test fitting_to_pages ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
