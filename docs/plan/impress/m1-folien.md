# M1: Folien öffnen, zeigen, speichern

Zurück zum [Plan](../impress-gui.md). Braucht M0.

## 1.1 Engine-Patch einbauen

**Schritte**

1. `git apply --index --3way docs/plan/impress/patches/02-engine-folien.patch`
   Konflikt in `crates/engine-host/src/lib.rs` ist zu erwarten: Neben
   `let mut review = Review::default();` haben zwei Änderungen je eine Zeile ergänzt. **Beide
   Seiten behalten** und nur die drei Markierungszeilen (`<<<<<<<`, `=======`, `>>>>>>>`)
   löschen.
2. `cargo clippy -p engine-host --all-targets -- -D warnings`
3. `cargo test -p engine-host`

Das Crate `app` kompiliert erst wieder nach 1.2. Beide Aufgaben zusammen committen.

**Was dazukommt**

| Protokoll | Zweck |
|---|---|
| `DocKind::{Text, Slides}` | Art des Dokuments, in `Request::New` und `Reply::Opened` |
| `TileId.part` | Folie der Kachel, in Textdokumenten 0 |
| `Request::Thumbnail` / `Reply::Thumbnail` | kleines Bild einer Folie |
| `Reply::Slides { current, slides }` | Liste und aktuelle Folie, bei jeder Änderung |
| `Reply::Invalidated.part` | geänderte Folie; `None` heißt alle |
| `Edit::ShowSlide(n)`, `SelectSlides(Vec)`, `MoveSlides(n)` | gehen, markieren, hinter *n* verschieben (-1 = Anfang) |

Dazu: `helper/pythonpath/libregui_slides.py`, `templates/blank.fodp` (erzeugt mit
`tools/make_impress_template.py`), das Probierprogramm `examples/probe.rs`.

**Fertig, wenn** `cargo test -p engine-host --test slides` „0 failure(s)“ meldet.

## 1.2 Oberflächen-Patch einbauen

**Schritte**

1. `git apply --index --3way docs/plan/impress/patches/03-oberflaeche-folien.patch`
2. Am Ende von `crates/app/locales/de.ftl` anfügen: `slide-number = Folie { $number }`
3. Am Ende von `crates/app/locales/en.ftl` anfügen: `slide-number = Slide { $number }`
4. Prüfbefehle ausführen.

**Was dazukommt:** `Editor.kind`, `Editor.slides`, `Editor::new_presentation()`,
`Editor::slides()`, `Editor::current_slide()`; `View::set_part`; `thumbnails.rs`; Sicherungen
als `.odp`; der Test `crates/app/tests/slides.rs` und dessen Helfer `ready_slides`.

**Fertig, wenn** `cargo test -p app --test slides` besteht und `out/slides-new.png` links eine
Miniatur mit der Nummer 1 und rechts die Folie zeigt.

**Falle:** Der Helfer `ready` wartet auf einen Textcursor. Den gibt es auf einer Folie erst
beim Schreiben. In Folientests immer `ready_slides(&mut harness, anzahl)` benutzen.

## 1.3 „Neue Präsentation“ im Menü

**Dateien:** `commands.rs`, `ribbon.rs`, `lib.rs`, beide `.ftl`, `tools/glyphs.py`, `glyphs.rs`.

1. `commands.rs`: in `enum Gui` nach `New` die Zeile `NewPresentation,` einfügen.
2. In `COMMANDS`, Block `"tab-file" ""`, nach `"new"`:
   `"new-presentation", Own(G::NewPresentation);`
3. `ribbon.rs`, `Ribbon::tabs`: im Feld des Datei-Menüs nach `"new",` einfügen
   `"new-presentation",`.
4. `lib.rs`, `run_gui`: `Gui::NewPresentation => self.new_presentation(),`
5. Zeichen: in `tools/glyphs.py` unter `new document` die Zeile `new-presentation slide_add`
   einfügen und in `glyphs.rs` passend ergänzen (Skript mit der Datei
   `FluentSystemIcons-Regular.json` ausführen, siehe Kopf des Skripts).
6. Texte:

```ftl
# de.ftl, nach dem Eintrag new
new-presentation = Neue Präsentation
    .search = folien powerpoint impress vortrag
    .hint = Beginnt eine leere Präsentation.
```
```ftl
# en.ftl, nach dem Eintrag new
new-presentation = New presentation
    .search = slides powerpoint impress talk
    .hint = Starts an empty presentation.
```

**Test** in `crates/app/tests/slides.rs`: `editor(&mut harness).run("new-presentation");`
und danach `ready_slides(&mut harness, 1);`.

**Fertig, wenn** der Eintrag im Datei-Menü und in der Befehlssuche steht und wirkt.

## 1.4 Folie an das Fenster anpassen

PowerPoint zeigt die Folie beim Öffnen ganz.

**Dateien:** `view.rs`, `lib.rs`. `View::fit_page(width)` gibt es schon (Befehl `one-page`).
Die Methode nimmt die Höhe aus `self.pages`; ist die Liste bei einer Präsentation leer,
geschieht nichts. Dann die Höhe aus `State::Open((width, height))` übergeben
(**Entwurf**):

```rust
/// A whole page in the window; `size` in twips.
pub fn fit_page(&mut self, (width, height): (i32, i32)) {
    let height = self.pages.first().map_or(height, |p| p.height);
    let room = self.size.y - 2.0 * MARGIN;
    self.fit_width(width);
    let zoom = self.zoom.min(room * TWIPS_PER_POINT / height as f32);
    self.set_zoom(zoom, Vec2::ZERO);
}
```

Die Aufrufstelle `Gui::OnePage` anpassen. In `Editor` ein Feld `fitted: bool`, in `start` auf
`false`. In `show`, nachdem die Folie gezeichnet wurde: Ist `kind == Slides`, das Dokument
offen und `fitted == false`, einmal `fit_page` aufrufen und `fitted = true` setzen. Erst nach
dem ersten Bild ist die Fenstergröße bekannt.

**Fertig, wenn** `out/slides-new.png` die ganze Folie mit Rand zeigt.

## 1.5 Statusleiste und Titel

**Datei:** `panels.rs`, Funktion `status`; `lib.rs`, Aufrufstelle.

1. `status` bekommt `slides: Option<(u32, usize)>` (aktuelle ab 0, Anzahl).
2. Bei `Some((n, count))` statt Seite und Wortzahl den Text `slide-of` zeigen, mit `n + 1`.
3. Schaltflächen rechts vor dem Zoom: Notizen, Normal, Foliensortierung,
   Bildschirmpräsentation. Sie kommen erst mit ihren Befehlen (5.3, 6.4, 5.5).
4. „Seitenbreite“ in der Leiste heißt bei Folien `fit-slide` und ruft 1.4 auf.

```ftl
slide-of = Folie { $number } von { $count }
fit-slide = An Fenster anpassen
    .hint = Zeigt die ganze Folie.
```
```ftl
slide-of = Slide { $number } of { $count }
fit-slide = Fit to window
    .hint = Shows the whole slide.
```

Zwei Werte einsetzen: `texts.with_all("slide-of", &[("number", &n), ("count", &c)])`.

**Fertig, wenn** „Folie 1 von 1“ erscheint und Writer weiter Seite und Wörter zeigt.

## 1.6 Öffnen, Speichern, Sicherung prüfen

Der Code kommt aus Patch 03; diese Aufgabe sichert ihn mit Tests in
`crates/app/tests/slides.rs`:

| Test | Ablauf | Erwartung |
|---|---|---|
| `a_pptx_keeps_its_format` | neu, `save_to("a.pptx")`, `open`, tippen, `run("save")` | Datei beginnt mit `PK`, lässt sich wieder öffnen, bleibt `.pptx` |
| `a_crash_loses_nothing_backed_up` | Text schreiben, auf Sicherung warten, `kill_engine()` | Folien und Text sind wieder da |
| `an_orphan_is_offered` | Ablauf wie der gleichnamige Writer-Test in `tests/editor.rs` | Wiederherstellung auch für `.odp` |

Text schreiben, ohne die Maus: Tab (`Key` 1282) markiert den Titel, Eingabe (1280) öffnet ihn,
dann `text(...)`.

**Schritte in `lib.rs`, falls ein Test scheitert:** `save_as`, `save_as_type`, `save_to`,
`choose_file` auf Vorkommen von `"odt"` durchsehen; jedes muss von `self.kind` abhängen. Den
Befehl `save-docx` bei Folien ausblenden und dafür `save-pptx` anbieten:

```ftl
save-pptx = Als PowerPoint-Präsentation speichern …
    .search = pptx powerpoint export
    .hint = Speichert eine Fassung für PowerPoint.
```
```ftl
save-pptx = Save as PowerPoint presentation …
    .search = pptx powerpoint export
    .hint = Saves a version for PowerPoint.
```

**Fertig, wenn** alle drei Tests bestehen und PDF-Export (`export-pdf`) einer Präsentation eine
Datei mit einer Seite je Folie schreibt.

**Aktueller Nachweis:** `target/impress-slides-current.log` bestand mit **12/12 Tests**. Das
umfasst neue Präsentation und Text, ODP/PPTX-Formate, Designs, Sicherung und Crash,
Waisenangebot, PDF-Seitenzahl, Foliengröße, alle elf Layouts, Übergänge, Animation und Notizen.
Die Engine-eigenen Folien- und Kachelprüfungen bestanden ebenfalls in
`target/engine-slides-current.log` und `target/engine-tiles-current.log` jeweils mit null
Fehlern. Writer-Kompatibilität ist durch `target/writer-editor-current.log` und
`target/writer-interface-current.log` gesondert bestätigt.

Der vollständige serielle Lauf `target/workspace-final-retry.log` endete mit **Exitcode 0**.
Darin bestand auch `paste_buttons_and_recent_files` innerhalb der **10/10 Interface-Tests**;
damit ist die in 1.5 ausdrücklich verlangte Writer-Anzeige von Seite und Wörtern positiv
nachgewiesen. Der native Writer-Öffnen/Tippen-Nachweis steht in
`target/writer-manual-native.log`.
