# M2: Mit Folien arbeiten

Zurück zum [Plan](../impress-gui.md). Braucht M1. Befehle: [Referenz, Abschnitt 4](referenz.md#4-folien).

## 2.1 Folienbefehle

**Dateien:** `commands.rs`, `lib.rs`, beide `.ftl`, `glyphs.rs`.

Neuer Block in `COMMANDS`:

```rust
    "tab-home" "group-slides" {
        "slide-new", Uno(".uno:InsertPage");
        "slide-duplicate", Uno(".uno:DuplicatePage");
        "slide-delete", Uno(".uno:DeletePage");
        "slide-hide", Own(G::HideSlide);
        "slide-up", Uno(".uno:MovePageUp");
        "slide-down", Uno(".uno:MovePageDown");
        "slide-first", Uno(".uno:MovePageFirst");
        "slide-last", Uno(".uno:MovePageLast");
    }
```

`Gui::HideSlide` in `run_gui`:

```rust
Gui::HideSlide => {
    let shown = self
        .slides
        .get(self.thumbnails.current as usize)
        .is_none_or(|slide| slide.visible);
    let name = if shown { ".uno:HideSlide" } else { ".uno:ShowSlide" };
    self.edit(Edit::Command(name.to_owned()));
}
```

Texte (de / en):

| Schlüssel | Deutsch | Englisch | `.keys` de und en |
|---|---|---|---|
| `group-slides` | Folien | Slides | – |
| `slide-new` | Neue Folie | New slide | `Ctrl+M` |
| `slide-duplicate` | Folie duplizieren | Duplicate slide | `Ctrl+Shift+D` |
| `slide-delete` | Folie löschen | Delete slide | – |
| `slide-hide` | Folie ausblenden | Hide slide | – |
| `slide-up`, `slide-down` | Folie nach oben, nach unten | Move slide up, down | siehe 2.2 |
| `slide-first`, `slide-last` | Folie an den Anfang, ans Ende | Move slide to start, to end | siehe 2.2 |

`.hint` für jeden, zum Beispiel „Fügt hinter der aktuellen eine Folie mit gleichem Layout
ein.“ / „Adds a slide with the same layout after this one.“

**Falle:** Diese Befehle dürfen in Writer nicht wirken. Bis Aufgabe 4.1 am Anfang von
`run_command` prüfen: `if command.id.starts_with("slide-") && self.kind != DocKind::Slides
{ return; }`. `Ctrl+M` kann in Writer belegt sein; dann entscheidet `self.kind` (4.1).

**Falle:** Die letzte Folie lässt sich nicht löschen. Bei `slides.len() == 1` nichts senden.

**Test:** `run("slide-new")` → `ready_slides(…, 2)`, `current_slide() == 1`;
`run("slide-hide")` → `slides()[1].visible == false`; `run("slide-delete")` → eine Folie.

## 2.2 Tastatur für Folien

**Datei:** `lib.rs`, dort, wo Tasten an die Engine gehen (`rg -n "Edit::Key|input::" crates/app/src/lib.rs`).

Neues Feld `thumbnails.focused: bool`: wahr nach Klick auf eine Miniatur, falsch nach Klick
auf die Folie. Nur bei `kind == Slides` und **nicht** beim Schreiben
(`self.view.cursor.is_none()`):

| Taste | Bedingung | Wirkung |
|---|---|---|
| Bild ab, Bild auf | immer | `ShowSlide(current ± 1)`, begrenzt auf 0 … Anzahl − 1 |
| Pfeil ab, auf | Miniaturen haben den Fokus | wie Bild ab, auf |
| Strg+Pfeil auf, ab | Miniaturen haben den Fokus | `slide-up`, `slide-down` |
| Strg+Umschalt+Pfeil auf, ab | Miniaturen haben den Fokus | `slide-first`, `slide-last` |
| Entf | Miniaturen haben den Fokus | `slide-delete` |
| Eingabe | Miniaturen haben den Fokus | `slide-new` |
| Pos1, Ende | Miniaturen haben den Fokus | erste, letzte Folie |

Die Tasten im `egui`-Eingabepuffer verbrauchen (`i.consume_key`), sonst gehen sie zusätzlich an
LibreOffice. In `Thumbnails::show` nach einem Wechsel zur aktuellen Miniatur rollen:
`response.scroll_to_me(None)`, wenn sich `current` seit dem letzten Bild geändert hat.

**Test:** drei Folien, zweimal Bild auf → `current_slide() == 0`.

## 2.3 Mehrere Folien markieren

**Datei:** `thumbnails.rs`. Die Engine meldet `Slide.selected` für jede Folie.

Reine Funktion mit eigenem Unit-Test:

```rust
/// The slides selected after a click on `clicked`.
fn chosen(before: &[u32], current: u32, clicked: u32, shift: bool, command: bool) -> Vec<u32> {
    if shift {
        return (current.min(clicked)..=current.max(clicked)).collect();
    }
    if !command {
        return vec![clicked];
    }
    let mut slides: Vec<u32> = before.iter().copied().filter(|s| *s != clicked).collect();
    if slides.len() == before.len() {
        slides.push(clicked);
        slides.sort_unstable();
    }
    // At least one slide stays selected.
    if slides.is_empty() { vec![clicked] } else { slides }
}
```

Beim Klick: ohne Zusatztaste `ShowSlide(clicked)`; danach in jedem Fall
`SelectSlides(chosen(…))`. Markierte Folien mit der Akzentfarbe hinterlegen (30 % Deckkraft).

**Unit-Test:** `chosen(&[1], 1, 3, true, false) == [1, 2, 3]`,
`chosen(&[1, 3], 1, 3, false, true) == [1]`, `chosen(&[1], 1, 1, false, true) == [1]`.

**Test:** zwei Folien markieren, `run("slide-delete")` → beide weg. **Versuch:** Löscht
LibreOffice nur eine, für jede markierte Folie von hinten nach vorn `ShowSlide`, `DeletePage`.

## 2.4 Folien durch Ziehen verschieben

**Datei:** `thumbnails.rs`.

1. `Sense::click()` durch `Sense::click_and_drag()` ersetzen.
2. Feld `drag: Option<u32>`; bei `response.drag_started()` setzen.
3. Während des Ziehens die Lücke bestimmen: `gap` ist die Zahl der Miniaturen, deren Mitte über
   dem Zeiger liegt (0 … Anzahl). Dort eine waagerechte Linie in Akzentfarbe zeichnen.
4. Beim Loslassen: Ist die gezogene Folie nicht markiert, zuerst `SelectSlides(vec![drag])`;
   dann `MoveSlides(gap as i32 - 1)`.
5. Esc bricht ab.

`MoveSlides(n)` heißt „hinter Folie n“, gezählt in der **alten** Reihenfolge; -1 ist der Anfang.

**Test:** vier Folien, Folie 4 ausblenden, `SelectSlides([3])`, `MoveSlides(-1)` →
`slides()[0].visible == false`.

## 2.5 Kontextmenü der Miniaturen

**Datei:** `thumbnails.rs`, `response.context_menu(|ui| …)`. Rechtsklick wählt die Folie zuerst
aus. Einträge nach Spezifikation 8, Zeile „Miniatur“:

`cut`, `copy`, `paste`, –, `slide-new`, `slide-duplicate`, `slide-delete`, –, Layout ▸ (4.4),
`slide-reset`, –, `slide-hide`, `slide-background` (4.6), `comment`.

Einträge, deren Befehl noch fehlt, weglassen, nicht grau zeigen. Für die Darstellung die Schleife
am Ende von `panels::context_menu` in eine Funktion `menu_entries(ui, texts, ids, out)`
herauslösen und hier mitbenutzen.

`slide-reset`: `.uno:AssignLayout` mit der Layoutnummer, die schon gilt (aus `ask-slide`, 5.1).
Bis dahin weglassen.

**Falle:** Ob `.uno:Copy` bei markierter Miniatur die Folie kopiert, ist nicht geprüft
(**Versuch**). Geht es nicht, `cut`, `copy` und `paste` hier weglassen.

**Fertig, wenn** jeder Eintrag im Test einmal ausgelöst wurde.

**Aktuelle Nachweise:** `target/impress-context-final-8.log` bestand mit **8/8 Tests**; der
Miniaturtest öffnet das Menü per Maus und `Umschalt+F10` und löst Neu, Duplizieren, Löschen,
Layout, Zurücksetzen, Lineal, Ausblenden, Hintergrund und Kommentar aus. Mehrfachauswahl,
Page-Keys, Ziehen und Identität sind in `target/impress-objects-final-14.log` (**14/14**) enthalten;
Sorter-Ziehen und die gespeicherte Reihenfolge zusätzlich in
`target/impress-views-thumbnail-metric.log` (**5/5 Views-Tests**). Deduplizierung und
Generationen veralteter Antworten prüfen die Unit-Tests im erfolgreichen Gesamtlauf
`target/workspace-final-retry.log` (**146/146 App-Unit-Tests**).
