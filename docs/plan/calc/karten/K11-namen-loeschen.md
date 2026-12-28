# K11: Namen löschen

**Ergebnis:** Löscht einen Namen, den man eintippt.

**Vorbild:** [06-dialoge-daten-formeln.md](../../../spec/excel-ui/06-dialoge-daten-formeln.md), Dialog „Namens-Manager“

**Vorher fertig:** [K10](K10-suchen-und-ersetzen.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("name-remove", Dialog(&forms::NAME_REMOVE)),
```

## Schritt 2: `crates/calc/src/forms.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
// New forms go above this line.
```

Füge **direkt darüber** ein, gefolgt von einer Leerzeile. Die Zeile selbst bleibt stehen:

```rust
pub static NAME_REMOVE: Form = Form {
    title: "name-remove",
    read: "",
    run: "names",
    fixed: "{}",
    fields: &[f("Remove", "name-label", Kind::Text, "\"\"")],
    done: "",
};
```

## Schritt 3: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
columns: &[&[&[Big("define-name")]]]},
```

Ersetze sie durch:

```rust
columns: &[
            &[&[Big("define-name")]],
            &[&[Small("name-remove")]],
        ]},
```

## Schritt 4: `crates/calc/src/ribbon.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
        // New icons go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
        "name-remove" => "reject",
```

## Schritt 5: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Names
name-remove = Namen löschen …
```

## Schritt 6: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Names
name-remove = Delete Name…
```

## Schritt 7: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn names_come_and_go() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k11", "a\n");
    let harness = &mut harness;
    go(harness, "A1");
    fill_in(harness, "define-name", "Kosten");
    assert!(saved(harness, &files).contains("Kosten"));
    fill_in(harness, "name-remove", "Kosten");
    assert!(!saved(harness, &files).contains("Kosten"));
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards names_come_and_go
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test names_come_and_go ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
