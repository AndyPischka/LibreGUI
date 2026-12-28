# K19: Zuletzt verwendete Dateien

**Ergebnis:** Ein Untermenü im Menü „Datei“ öffnet eine der letzten Dateien.

**Vorbild:** [01-fenster.md](../../../spec/excel-ui/01-fenster.md), „Datei-Menü (Backstage)“

**Vorher fertig:** [K18](K18-hyperlink.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/lib.rs`

Suche diese Zeilen. Sie kommen genau einmal vor:

```rust
    Sheet(i32),
    Rename(String),
}

impl Act {
```

Ersetze sie durch:

```rust
    Sheet(i32),
    Rename(String),
    Open(PathBuf),
}

impl Act {
```

## Schritt 2: `crates/calc/src/lib.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
            Act::Sheet(number) => self.show_sheet(number),
```

Ersetze sie durch:

```rust
            Act::Sheet(number) => self.show_sheet(number),
            Act::Open(path) => self.open(path),
```

## Schritt 3: `crates/calc/src/lib.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
            self.ribbon.show(ui, open, &mut draw);
```

Ersetze sie durch:

```rust
            self.ribbon.show(ui, open, &self.recent.files, &mut draw);
```

## Schritt 4: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
    pub fn show(&mut self, ui: &mut Ui, open: bool, draw: &mut Draw) {
```

Ersetze sie durch:

```rust
    pub fn show(&mut self, ui: &mut Ui, open: bool, recent: &[PathBuf], draw: &mut Draw) {
```

## Schritt 5: `crates/calc/src/ribbon.rs`

Suche diese Zeilen. Sie kommen genau einmal vor:

```rust
                for id in FILE {
                    draw.entry(ui, id);
                }
```

Ersetze sie durch:

```rust
                for id in FILE {
                    draw.entry(ui, id);
                }
                if recent.is_empty() {
                    return;
                }
                ui.menu_button(draw.texts.get("recent-files"), |ui| {
                    for path in recent {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        let entry = ui.button(name).on_hover_text(path.to_string_lossy());
                        if entry.clicked() {
                            draw.out.push(Act::Open(path.clone()));
                            ui.close();
                        }
                    }
                });
```

## Schritt 6: `crates/calc/src/ribbon.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
use app::commands::hint;
```

Ersetze sie durch:

```rust
use std::path::PathBuf;

use app::commands::hint;
```

## Schritt 7: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Recent files
recent-files = Zuletzt verwendet
```

## Schritt 8: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Recent files
recent-files = Recent
```

## Schritt 9: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn recent_files() {
    if !installed() {
        return;
    }
    let (files, mut harness) = table("k19", "a\n");
    let harness = &mut harness;
    saved(harness, &files);
    editor(harness).new_document();
    ready(harness);
    settle(harness);
    click_label(harness, "Datei");
    harness.get_by_label_contains("Zuletzt verwendet").click();
    harness.step();
    harness.step();
    click_label(harness, "saved.ods");
    run_until(harness, "opening", |e| {
        e.is_complete() && e.path().is_some_and(|p| p.ends_with("saved.ods"))
    });
    expect(harness, "A1", "a");
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards recent_files
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test recent_files ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
