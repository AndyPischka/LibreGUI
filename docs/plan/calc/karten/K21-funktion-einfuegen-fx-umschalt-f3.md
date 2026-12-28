# K21: Funktion einfügen (fx, Umschalt+F3)

**Ergebnis:** Ein Dialog mit Suche über alle Funktionen von Calc; OK schreibt den Anfang der Formel in die Bearbeitungsleiste.

**Vorbild:** [06-dialoge-daten-formeln.md](../../../spec/excel-ui/06-dialoge-daten-formeln.md), Funktion einfügen

**Vorher fertig:** [K20](K20-dunkles-design.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/calc/src/commands.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
    DarkMode,
```

Ersetze sie durch:

```rust
    DarkMode,
    Functions,
```

## Schritt 2: `crates/calc/src/commands.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
    // New commands go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
    c("functions", Do(O::Functions)),
```

## Schritt 3: `crates/calc/src/functions.rs`

Lege diese Datei neu an, mit genau diesem Inhalt:

```rust
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The dialog "Insert Function".

use app::Texts;
use app::dialogs::{Answer, Shape, field, list, modal, named};
use eframe::egui;
use serde_json::Value;

struct Function {
    name: String,
    text: String,
    /// Such as "Number1; Number2".
    arguments: String,
}

pub struct Functions {
    all: Vec<Function>,
    search: String,
    chosen: Option<usize>,
    fresh: bool,
}

impl Functions {
    /// `read` is the answer of the function "functions".
    pub fn new(read: &Value) -> Self {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let listed = read["Functions"].as_array().into_iter().flatten();
        let mut all: Vec<Function> = listed
            .map(|one| {
                let arguments = one["Arguments"].as_array().into_iter().flatten();
                let arguments: Vec<String> = arguments.map(|a| text(&a[0])).collect();
                Function {
                    name: text(&one["Name"]),
                    text: text(&one["Text"]),
                    arguments: arguments.join("; "),
                }
            })
            .collect();
        all.sort_by(|a, b| a.name.cmp(&b.name));
        Self {
            all,
            search: String::new(),
            chosen: None,
            fresh: true,
        }
    }

    /// `false` once it is closed. `out` gets the name of the function.
    pub fn show(&mut self, ctx: &egui::Context, texts: &Texts, out: &mut Option<String>) -> bool {
        let mut shape = Shape::new(crate::title(texts, "functions"), 460.0);
        shape.ok_enabled = self.chosen.is_some();
        let fresh = std::mem::take(&mut self.fresh);
        let answer = modal(ctx, texts, shape, fresh, |ui| {
            let search = field(ui, &mut self.search, 420.0, fresh);
            named(&search, texts.get("functions-search"));
            let wanted = self.search.to_uppercase();
            if search.changed() {
                let starts = |f: &Function| f.name.starts_with(&wanted);
                self.chosen = self.all.iter().position(starts);
            }
            list(ui, egui::Id::unique("functions"), 220.0, 420.0, |ui| {
                ui.vertical(|ui| {
                    for (place, one) in self.all.iter().enumerate() {
                        let fits = one.name.contains(&wanted)
                            || one.text.to_uppercase().contains(&wanted);
                        if !fits {
                            continue;
                        }
                        let on = self.chosen == Some(place);
                        if ui.selectable_label(on, &one.name).clicked() {
                            self.chosen = Some(place);
                        }
                    }
                });
            });
            // Always there, so that the dialog keeps its height.
            let one = self.chosen.map(|place| &self.all[place]);
            let head = one.map(|f| format!("{}({})", f.name, f.arguments));
            ui.strong(head.unwrap_or_default());
            ui.label(one.map_or("", |f| f.text.as_str()));
        });
        if answer == Some(Answer::Ok)
            && let Some(place) = self.chosen
        {
            *out = Some(self.all[place].name.clone());
        }
        answer.is_none()
    }
}
```

## Schritt 4: `crates/calc/src/lib.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
mod forms;
```

Ersetze sie durch:

```rust
mod forms;
mod functions;
```

## Schritt 5: `crates/calc/src/lib.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
use format::FormatCells;
```

Ersetze sie durch:

```rust
use format::FormatCells;
use functions::Functions;
```

## Schritt 6: `crates/calc/src/lib.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
    /// The entries of a validation are to be shown at this place.
```

Ersetze sie durch:

```rust
    Functions,
    /// The entries of a validation are to be shown at this place.
```

## Schritt 7: `crates/calc/src/lib.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
    FormatCells(Box<FormatCells>),
```

Ersetze sie durch:

```rust
    FormatCells(Box<FormatCells>),
    Functions(Functions),
```

## Schritt 8: `crates/calc/src/lib.rs`

Suche diese Zeilen. Sie kommen genau einmal vor:

```rust
    formula_typed: Option<String>,
    show_formula
```

Ersetze sie durch:

```rust
    formula_typed: Option<String>,
    /// The formula bar gets the keyboard in the next frame.
    focus_formula: bool,
    show_formula
```

## Schritt 9: `crates/calc/src/lib.rs`

Suche diese Zeilen. Sie kommen genau einmal vor:

```rust
            formula_typed: None,
            show_formula
```

Ersetze sie durch:

```rust
            formula_typed: None,
            focus_formula: false,
            show_formula
```

## Schritt 10: `crates/calc/src/lib.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
            Want::Choices(at) => {
```

Ersetze sie durch:

```rust
            Want::Functions => {
                self.dialog = Some(Dialog::Functions(Functions::new(result)));
            }
            Want::Choices(at) => {
```

## Schritt 11: `crates/calc/src/lib.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
            Own::ExportPdf => self.export_pdf(),
```

Ersetze sie durch:

```rust
            Own::ExportPdf => self.export_pdf(),
            Own::Functions => self.ask("functions", &json!({}), Want::Functions),
```

## Schritt 12: `crates/calc/src/lib.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
            dialogs::named(&field, self.texts.get("formula-bar"));
```

Ersetze sie durch:

```rust
            dialogs::named(&field, self.texts.get("formula-bar"));
            if std::mem::take(&mut self.focus_formula) {
                field.request_focus();
                // The text cursor goes behind the text.
                let mut state = egui::TextEdit::load_state(ui.ctx(), field.id).unwrap_or_default();
                let end = egui::text::CCursor::new(formula.chars().count());
                let range = egui::text::CCursorRange::one(end);
                state.cursor.set_char_range(Some(range));
                state.store(ui.ctx(), field.id);
            }
```

## Schritt 13: `crates/calc/src/lib.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
            Some(Dialog::Rename(old, new, fresh)) => {
```

Ersetze sie durch:

```rust
            Some(Dialog::Functions(dialog)) => {
                let mut name = None;
                let keep = dialog.show(ctx, &self.texts, &mut name);
                if let Some(name) = name {
                    self.formula_typed = Some(format!("={name}("));
                    self.show_formula = true;
                    self.focus_formula = true;
                }
                keep
            }
            Some(Dialog::Rename(old, new, fresh)) => {
```

## Schritt 14: `crates/calc/src/ribbon.rs`

Suche diese Zeilen. Sie kommen genau einmal vor:

```rust
            &[&[Big("autosum")]],
            &[&[Menu("auto-menu"
```

Ersetze sie durch:

```rust
            &[&[Big("functions")]],
            &[&[Big("autosum")]],
            &[&[Menu("auto-menu"
```

## Schritt 15: `crates/calc/src/ribbon.rs`

Suche diese Zeile. Sie kommt genau einmal vor:

```rust
        // New icons go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```rust
        "functions" => "symbol",
```

## Schritt 16: `crates/calc/locales/de.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Insert function
functions = Funktion einfügen …
    .keys = Shift+F3
functions-search = Funktion suchen
```

## Schritt 17: `crates/calc/locales/en.ftl`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```ini
# Insert function
functions = Insert Function…
    .keys = Shift+F3
functions-search = Search for a function
```

## Schritt 18: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn inserting_a_function() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k21", "1\n2\n");
    let harness = &mut harness;
    go(harness, "B1");
    run(harness, "functions");
    run_until(harness, "dialog", |e| e.has_dialog());
    settle(harness);
    text(harness, "SUMME");
    screenshot(harness, "calc-k21.png");
    click_label(harness, "OK");
    text(harness, "A1:A2)");
    press(harness, Modifiers::NONE, Key::Enter);
    settle(harness);
    expect(harness, "B1", "=SUMME(A1:A2)");
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards inserting_a_function
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test inserting_a_function ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
