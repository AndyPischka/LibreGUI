# K12: Auswahlliste der Datenüberprüfung (Alt+Pfeil unten)

**Ergebnis:** Alt+Pfeil unten zeigt bei einer Zelle mit erlaubter Liste die Einträge; ein Klick trägt den Eintrag ein.

**Vorbild:** [06-dialoge-daten-formeln.md](../../../spec/excel-ui/06-dialoge-daten-formeln.md), Dialog „Datenüberprüfung“

**Vorher fertig:** [K11](K11-namen-loeschen.md)

Führe die Schritte genau in dieser Reihenfolge aus. Schreibe jeden Block Zeichen für
Zeichen ab, auch die Einrückung. Ändere sonst nichts.

## Schritt 1: `crates/engine-host/helper/pythonpath/libregui_calc.py`

Suche diese Zeile. Sie kommt genau einmal vor:

```python
    # New reading functions go above this line.
```

Füge **direkt darüber** ein. Die Zeile selbst bleibt stehen:

```python
    "choices",
```

## Schritt 2: `crates/engine-host/helper/pythonpath/libregui_calc.py`

Hänge **ans Ende der Datei** an (davor zwei Leerzeilen):

```python
def choices(document, controller, arguments):
    """What the validation of the active cell allows, as texts."""
    rule = range_of(controller, arguments).Validation
    if rule.Type.value != "LIST":
        return {"Values": []}
    source = rule.getFormula1()
    if source.startswith('"'):
        return {"Values": re.findall('"([^"]*)"', source)}
    source = source.replace("$", "")
    sheet = sheet_of(controller)
    if "." in source:
        name, source = source.rsplit(".", 1)
        sheet = document.Sheets.getByName(name.strip("'"))
    elif document.NamedRanges.hasByName(source):
        cells = document.NamedRanges.getByName(source).ReferredCells
        return {"Values": [text for row in cells.FormulaArray for text in row]}
    cells = sheet.getCellRangeByName(source)
    found = []
    address = cells.RangeAddress
    for row in range(address.EndRow - address.StartRow + 1):
        for column in range(address.EndColumn - address.StartColumn + 1):
            found.append(cells.getCellByPosition(column, row).String)
    return {"Values": found}
```

## Schritt 3: `crates/calc/src/lib.rs`

Suche diese Zeilen. Sie kommen genau einmal vor:

```rust
    Filters,
    FilterValues,
}
```

Ersetze sie durch:

```rust
    Filters,
    FilterValues,
    /// The entries of a validation are to be shown at this place.
    Choices(egui::Pos2),
}
```

## Schritt 4: `crates/calc/src/lib.rs`

Suche diese Zeilen. Sie kommen genau einmal vor:

```rust
    popup: Option<Popup>,
    asked:
```

Ersetze sie durch:

```rust
    popup: Option<Popup>,
    /// The entries of a validation and where they are shown.
    choices: Option<(egui::Pos2, Vec<String>)>,
    asked:
```

## Schritt 5: `crates/calc/src/lib.rs`

Suche diese Zeilen. Sie kommen genau einmal vor:

```rust
            popup: None,
            asked:
```

Ersetze sie durch:

```rust
            popup: None,
            choices: None,
            asked:
```

## Schritt 6: `crates/calc/src/lib.rs`

Suche diese Zeilen. Sie kommen genau einmal vor:

```rust
        self.popup = None;
        self.asked.clear();
```

Ersetze sie durch:

```rust
        self.popup = None;
        self.choices = None;
        self.asked.clear();
```

## Schritt 7: `crates/calc/src/lib.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
            Want::FilterValues => {
```

Ersetze sie durch:

```rust
            Want::Choices(at) => {
                let values = result["Values"].as_array().into_iter().flatten();
                let values = values.filter_map(|v| v.as_str().map(str::to_owned));
                let values: Vec<String> = values.collect();
                self.choices = (!values.is_empty()).then_some((at, values));
            }
            Want::FilterValues => {
```

## Schritt 8: `crates/calc/src/lib.rs`

Suche diese Zeilen. Sie kommen genau einmal vor:

```rust
            self.open_filter(index, cell.column);
        }
        // The list of a validation is work package K12.
```

Ersetze sie durch:

```rust
            self.open_filter(index, cell.column);
        } else {
            let at = self.cell_rect(cell.column, cell.row).left_bottom();
            self.ask("choices", &json!({}), Want::Choices(at));
        }
```

## Schritt 9: `crates/calc/src/lib.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
            || self.popup.is_some()
```

Ersetze sie durch:

```rust
            || self.popup.is_some()
            || self.choices.is_some()
```

## Schritt 10: `crates/calc/src/lib.rs`

Suche diese Stelle. Sie kommt genau einmal vor:

```rust
    fn dialogs(&mut self, ctx: &egui::Context) {
```

Ersetze sie durch:

```rust
    /// The entries that the validation of the active cell allows.
    fn show_choices(&mut self, ctx: &egui::Context) {
        let Some((at, values)) = self.choices.take() else {
            return;
        };
        let mut chosen = None;
        let area = egui::Area::new(egui::Id::unique("choices"))
            .order(egui::Order::Foreground)
            .fixed_pos(at)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(200.0)
                        .show(ui, |ui| {
                            for value in &values {
                                if ui.selectable_label(false, value).clicked() {
                                    chosen = Some(value.clone());
                                }
                            }
                        });
                });
            });
        if let Some(value) = chosen {
            return self.enter(&value);
        }
        let inside = area.response.rect;
        let outside = ctx.input(|i| {
            let at = i.pointer.interact_pos();
            i.pointer.any_pressed() && at.is_some_and(|p| !inside.contains(p))
        });
        if !outside && !ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.choices = Some((at, values));
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        self.show_choices(ctx);
```

## Schritt 11: `crates/calc/tests/cards.rs`

Hänge **ans Ende der Datei** an (davor eine Leerzeile):

```rust
#[test]
fn the_list_of_a_validation() {
    if !installed() {
        return;
    }
    let (_files, mut harness) = table("k12", "");
    let harness = &mut harness;
    go(harness, "B2");
    run(harness, "validation");
    run_until(harness, "dialog", |e| e.has_dialog());
    settle(harness);
    harness.get_by_value("Jeden Wert").click();
    harness.step();
    harness.step();
    click_label(harness, "Liste");
    harness.get_by_label("Minimum, Wert oder Quelle:").focus();
    harness.step();
    text(harness, "ja;nein");
    click_label(harness, "OK");
    settle(harness);
    assert_eq!(editor(harness).notice(), None);
    go(harness, "B2");
    press(harness, Modifiers::ALT, Key::ArrowDown);
    settle(harness);
    screenshot(harness, "calc-k12.png");
    click_label(harness, "nein");
    settle(harness);
    expect(harness, "B2", "nein");
}
```

## Prüfen

```sh
cargo fmt -p calc
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc --lib
cargo test -p calc --test cards the_list_of_a_validation
```

**Fertig, wenn** alle vier Befehle ohne Fehler enden und der letzte
`test the_list_of_a_validation ... ok` ausgibt. Sonst: [Fehlertabelle](../FEHLER.md).
