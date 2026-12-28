# M5: Übergänge, Notizen, Vorführung

Zurück zum [Plan](../impress-gui.md). Braucht M4. Hilfsbefehle und Übergangsnummern:
[Referenz, Abschnitte 11 und 12](referenz.md#11-hilfsbefehle-libregui).

## 5.1 Folieneigenschaften in der GUI

Die GUI muss Übergang, Fußzeile, Notizen und Effekte der aktuellen Folie kennen.

**Dateien:** `protocol`, `engine-host/src/lib.rs`, `app/src/state.rs`, `app/src/lib.rs`.

1. Protokoll: `Request::SlideInfo { doc }`, `Reply::SlideInfo { doc, json: String }`.
2. Engine: wie `Request::Query`, aber
   `ask(document, &work, c"libregui:ask-slide")`. Die Funktion `ask` ist vorhanden.
3. App, neu in `state.rs`:

```rust
/// What the helper tells about the current slide.
#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct SlideInfo {
    pub transition_type: i32,
    pub transition_subtype: i32,
    pub transition_direction: bool,
    pub transition_duration: f32,
    /// 0 on click, 1 by itself.
    pub change: i32,
    /// Seconds until the next slide.
    pub duration: i32,
    pub is_footer_visible: bool,
    pub footer_text: String,
    pub is_page_number_visible: bool,
    pub is_date_time_visible: bool,
    pub is_date_time_fixed: bool,
    pub date_time_text: String,
    pub layout: i32,
    pub notes: String,
    /// -1 without one.
    pub background: i32,
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Effect {
    pub preset: String,
    pub start: i32,
    /// Place of the object on the slide; -1 if unknown.
    pub shape: i32,
}
```

4. Anfragen: nach dem Öffnen, nach jedem Folienwechsel (0,2 s warten, damit schnelles
   Blättern nicht jede Folie abfragt), nach jedem `libregui:`-Befehl auf Folien und nach
   Rückgängig. Nie zwei Anfragen gleichzeitig.

**Falle:** `ask` wartet, bis der Helfer antwortet. Es darf nicht innerhalb von
`ui_thread::run` laufen, sonst wartet der Thread auf sich selbst.
**Falle:** Fehlt der Python-Helfer (Linux ohne `python3-uno`), kommt nach 5 s keine Antwort.
Dann merken, dass er fehlt, nicht weiter fragen und die betroffenen Befehle grau zeigen.

**Test:** `set-slide` mit `TransitionType` 37 senden → `SlideInfo.transition_type == 37`.

## 5.2 Register Übergänge

| Gruppe | Inhalt |
|---|---|
| Übergang zu dieser Folie | Katalog mit den 18 Übergängen der Referenz; `transition-…` |
| Anzeigedauer | Dauer in Sekunden (`TransitionDuration`), `transition-all`; „Nächste Folie“: ☑ Bei Mausklick, ☐ Nach … Sekunden |

Je Übergang ein Befehl, zum Beispiel:

```rust
"transition-fade", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":37},"TransitionSubtype":{"type":"long","value":101},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":0.7}}"#);
```

Vorgaben für die Dauer: Verblassen 0,7 s; Schieben, Wischen, Aufdecken, Bedecken 1 s; Schnitt
0,1 s; alle anderen 1,2 s. „Bei Mausklick“ aus und „Nach“ an setzt `Change` 1 und `Duration`.
`transition-all`: `set-slide` mit allen Übergangswerten der aktuellen Folie und `All` = true.

Der gewählte Übergang ist im Katalog hervorgehoben (Vergleich von Typ, Untertyp und Richtung
mit `SlideInfo`). In den Miniaturen unter der Nummer einen Stern ★ zeigen, wenn die Folie einen
Übergang oder eine Animation hat; dafür braucht `protocol::Slide` ein Feld, das der Helfer
füllt. Zurückstellen, wenn das zu viel wird.

**Test:** je Übergang setzen, speichern, neu laden, `ask-slide` → dieselben Zahlen.
Der Roundtrip mit allen 18 Übergängen bestätigt Typ, Untertyp und Richtung sowie die Dauern
aller 17 echten Übergänge und die schwarze Fade-Farbe. Bei „Ohne“ enthält ODP kein
`transitionFilter`; LibreOffice setzt deshalb nur diese wirkungslose Dauer nach dem Öffnen
von 1,2 auf seinen Standard von 1,0 s zurück. Das ist im Test ausdrücklich ausgenommen.

## 5.3 Notizenbereich

**Datei:** neu `crates/app/src/notes.rs`; ein `egui::Panel::bottom("notes")`, Höhe 90 Punkt,
änderbar. Ein mehrzeiliges `TextEdit` mit dem Hinweis „Klicken Sie, um Notizen hinzuzufügen“.

1. Beim Folienwechsel den Text aus `SlideInfo.notes` übernehmen.
2. Senden mit `libregui:slide-notes`, wenn das Feld den Fokus verliert, spätestens 1 s nach der
   letzten Taste, **und vor** jedem Folienwechsel, Speichern und Schließen.
3. Kommt `SlideInfo`, während im Feld geschrieben wird, den Text nicht überschreiben.

Befehl `view-notes` (Statusleiste und Register Ansicht) schaltet den Bereich um, gemerkt in den
Einstellungen (`settings.rs`).

```ftl
notes-hint = Klicken Sie, um Notizen hinzuzufügen
view-notes = Notizen
    .search = notizen sprechertext
    .hint = Zeigt unter der Folie das Feld für Notizen.
```
```ftl
notes-hint = Click to add notes
view-notes = Notes
    .search = notes speaker
    .hint = Shows the field for notes below the slide.
```

Die Ansprache (du oder Sie) an die übrigen Texte in `de.ftl` anpassen.

**Test:** Notiz auf Folie 1, Folie 2 anlegen, zurück → Text steht wieder da und in der Datei
unter `<presentation:notes`.

## 5.4 Folienbilder erzeugen

**Protokoll:** `Request::Picture { doc, part, width, height }`,
`Reply::Picture { doc, part, width, height, pixels }`.

**Engine** (`slides.rs`):

1. Zieldatei im Arbeitsverzeichnis: `work.root/…/show-{part}.png`; als Datei-URL übergeben
   (`url::Url::from_file_path`, wie in `helper.rs`).
2. `libregui:slide-picture` senden, wie in `ask` auf die Antwortdatei warten.
3. PNG einlesen und nach RGBA wandeln, Datei löschen. `png` ist bisher nur
   Dev-Abhängigkeit; nach `[dependencies]` verschieben. Auf `ColorType` achten: Der Export kann
   RGB ohne Alpha liefern; `png::Transformations::ALPHA | EXPAND | STRIP_16` setzen
   (Schreibweise für `png` 0.17 prüfen).

Alternative ohne Umweg: Die Antwort enthält nur den Pfad, die GUI lädt das Bild. Der
Protokollweg ist vorzuziehen, weil die Engine das Verzeichnis selbst aufräumt.

**Zeit:** etwa 0,1 s je Folie bei 1920 × 1080 (geprüft, nur der Export).

**Test:** Bild anfordern, Größe stimmt, mindestens ein Pixel ist nicht weiß, und eine Folie mit
leerem Platzhalter ist weiß.

**Nachweis:** `picture_exports_clean_blank_and_rectangle` prüft genau diese Fälle einschließlich
Abmessungen und aufgeräumter Exportdatei. Der Test bestand im seriellen Gesamtlauf
`target/workspace-final-retry.log` innerhalb der **12/12 Engine-Host-Unit-Tests**; die realen
PNG-Antworten werden zusätzlich in der Show-Suite tatsächlich gezeichnet.

## 5.5 Bildschirmpräsentation

**Datei:** neu `crates/app/src/show.rs`.

```rust
pub struct Show {
    /// The slides shown, hidden ones left out.
    slides: Vec<u32>,
    /// Index into `slides`; `slides.len()` is the black end screen.
    at: usize,
    pictures: HashMap<u32, TextureHandle>,
    in_flight: HashSet<u32>,
    screen: Screen,
    typed: String,
    pointer: Pointer,
}

enum Screen { Slide, Black, White }
enum Pointer { Auto, Hidden, Laser }

pub enum Step { Next, Back, First, Last, To(usize), Black, White, End }
```

**Logik von der Anzeige trennen:** `Show::step(&mut self, Step) -> bool` (`false` = beenden) ist
rein und hat Unit-Tests.

**Fenster:** eigenes Viewport, bildschirmfüllend:

```rust
ctx.show_viewport_immediate(
    egui::ViewportId::from_hash_of("show"),
    egui::ViewportBuilder::default()
        .with_fullscreen(true)
        .with_decorations(false)
        .with_title(title),
    |ui, _| { /* zeichnen, Eingaben lesen */ },
);
```

(**Entwurf**; die Signatur der installierten `egui`-Version 0.37 prüfen.) Fehlt ein zweites
Fenster, etwa im Test, die Vorführung im Hauptfenster über alles zeichnen.

**Zeichnen:** schwarzer Grund, Bild größtmöglich und mittig, Seitenverhältnis behalten.
Bildgröße in echten Pixeln anfordern (`rect.size() * pixels_per_point`).

**Vorausladen:** aktuelle, nächste, vorige Folie, in dieser Reihenfolge, eine Anfrage zur Zeit.
Höchstens fünf Bilder behalten. Ist ein Bild noch nicht da, das alte stehen lassen.

**Tasten:**

| Taste | Schritt |
|---|---|
| N, Eingabe, Bild ab, →, ↓, Leertaste, Mausklick, Rad ab | `Next` |
| P, Bild auf, ←, ↑, Rücktaste, Rad auf | `Back` |
| Ziffern, dann Eingabe | `To(n - 1)`, Nummer der Folie im Dokument |
| Pos1, Ende | `First`, `Last` |
| B oder Punkt; W oder Komma | `Black`; `White`, nochmals zurück |
| Strg+L, Strg+H, Strg+A | Laserpunkt; Zeiger aus; Zeiger normal |
| Esc | `End` |

Der Mauszeiger verschwindet nach 3 s Ruhe. Nach der letzten Folie ein schwarzer Bildschirm mit
„Ende der Präsentation. Zum Beenden klicken.“; ein weiterer Schritt beendet.

**Automatisch weiter:** Hat eine Folie `change == 1`, nach `duration` Sekunden `Next`. Dazu
`SlideInfo` aller Folien beim Start holen: Hilfsbefehl `ask-show` schreiben, der eine Liste mit
`TransitionType`, `TransitionSubtype`, `TransitionDirection`, `TransitionDuration`, `Change`,
`Duration` und `Notes` je Folie liefert (Muster: `ask_slide`, Schleife über
`document.DrawPages`). In `SLIDES` eintragen.

**Befehle:** `show-start` (F5, ab Anfang), `show-here` (Umschalt+F5, ab aktueller Folie).

```ftl
show-start = Von Beginn an
    .keys = F5
    .search = vorführen präsentieren starten bildschirmpräsentation
    .hint = Führt die Präsentation ab der ersten Folie vor.
show-here = Ab aktueller Folie
    .keys = Shift+F5
    .search = vorführen präsentieren
    .hint = Führt die Präsentation ab dieser Folie vor.
show-end = Ende der Präsentation. Zum Beenden klicken.
```
```ftl
show-start = From beginning
    .keys = F5
    .search = present start slide show
    .hint = Presents from the first slide.
show-here = From current slide
    .keys = Shift+F5
    .search = present slide show
    .hint = Presents from this slide.
show-end = End of slide show, click to exit.
```

Nach dem Beenden zur zuletzt gezeigten Folie gehen (`Edit::ShowSlide`). Vor dem Start offene
Notizen senden (5.3).

**Unit-Tests für `step`:** verborgene Folien fehlen; `Back` am Anfang bleibt; `Next` am Ende
zeigt den Endbildschirm, nochmals `Next` ergibt `false`; `To` außerhalb ändert nichts; `Black`
zweimal zeigt wieder die Folie.

**Test:** drei Folien, mittlere verborgen: F5, → , → erreicht den Endbildschirm.

**Falle:** Stürzt die Engine während der Vorführung ab, die geladenen Bilder weiter zeigen und
erst nach dem Ende neu starten.

## 5.6 Übergänge zeichnen

**Datei:** `show.rs`. Funktion `paint(painter, rect, old, new, transition, t)` mit `t` von 0 bis
1 (`t = vergangene Zeit / TransitionDuration`, sanft: `t * t * (3.0 - 2.0 * t)`). Solange `t < 1`,
`ctx.request_repaint()`. `B` ist die Breite, `H` die Höhe.

| Übergang | Zeichnen |
|---|---|
| Ohne, Schnitt | sofort das neue Bild |
| Verblassen | altes Bild, darüber das neue mit Deckkraft `t` |
| Schwarz | bis 0,5 altes Bild mit Deckkraft `1 - 2t`, danach neues mit `2t - 1` |
| Schieben | altes Bild um `-t·B`, neues um `(1 - t)·B` versetzt |
| Bedecken | altes ruht, neues um `(1 - t)·B` versetzt |
| Aufdecken | neues ruht, altes darüber um `-t·B` versetzt |
| Wischen | neues Bild beschnitten auf den Streifen von links bis `t·B` |
| Teilen | neues Bild beschnitten auf die Mitte, Breite `t·B` |
| Kasten | neues Bild beschnitten auf ein Rechteck aus der Mitte, `t·B` × `t·H` |
| Jalousie | 8 Streifen, jeder bis zum Anteil `t` offen |
| Zufällige Balken | 40 Streifen, jeder erscheint, wenn `t` seine feste Zufallszahl erreicht |
| Schachbrett | 10 × 6 Felder, gerade Felder in der ersten, ungerade in der zweiten Hälfte |
| Kamm | 10 Streifen, abwechselnd von links und rechts hereingeschoben |
| Auflösen, Uhr, Form | wie Verblassen, bis jemand sie eigens zeichnet |

Beschneiden mit `painter.with_clip_rect(rect)`. Beim Zurückgehen kein Übergang.

**Unit-Test:** Eine Hilfsfunktion, die für Übergang und `t` die sichtbaren Rechtecke des neuen
Bilds liefert: bei `t = 0` leer, bei `t = 1` die ganze Fläche.

## 5.7 Referentenansicht

Zweites Fenster: aktuelle Folie groß, nächste Folie klein, Notizen, Uhr, Zeit seit Beginn,
Schaltflächen Zurück und Weiter. Beide Fenster teilen `Show`; Tasten wirken in beiden.

`egui` nennt die Bildschirme des Systems nicht vollständig. **Versuch:** das Vorführfenster auf
den zweiten Bildschirm legen (`ViewportBuilder::with_position` und danach Vollbild). Geht es
nicht, öffnet sich die Referentenansicht als normales Fenster, das der Nutzer verschiebt.

Befehl `show-presenter`, `.keys = Alt+F5`: „Referentenansicht“ / „Presenter view“.

**Fertig, wenn** `out/presenter.png` beide Folien und die Notizen zeigt und die Zeit läuft.

**Umsetzungsstand:** Die Referentenansicht nutzt den erlaubten Fallback als verschiebbares
normales Fenster; eine native Platzierung auf einem zweiten Bildschirm wird nicht behauptet.
`target/impress-show-full-current.log` bestand mit **5/5 Tests**. Darin sind der
Endzustands-Fallback ohne Animation, verborgene Folien, Engine-Neustart, Referentenuhr und
Notizen sowie die echte automatische Weiterschaltung nach Dialog und Neuöffnen nachgewiesen.
Dirty Notizen werden vor Folienbefehlen, Speichern, Schließen und Show geflusht;
`target/impress-notes-current.log` bestand mit **1/1 Test**.

**Erweiterte Gesamtnachweise:** `target/impress-show-final-7.log` bestand mit **7/7 Tests**.
Der Eingabetest treibt die laufende Show über echte `egui`-Events und bestätigt Ziffernsprung
mit Eingabe, alle Weiter-/Zurück-Tasten, Pos1/Ende, beide Schwarz- und Weiß-Tasten, alle drei
Zeigermodi, primären Mausklick, beide Mausrad-Richtungen und Escape. Der Übergangstest setzt
„Schieben“ an der zweiten Folie über den realen LibreOffice-Helfer, wartet auf beide echten
Folien-PNGs und misst bei t = 0,250 s zwei gleichzeitig gezeichnete Texturen mit entgegengesetzten
horizontalen Versätzen sowie einem teilweisen Clip des eingehenden Bilds. Damit ist das Zeichnen
eines nicht standardmäßigen Übergangs nachgewiesen, nicht nur seine gespeicherte Metadaten.
Der Zwischenframe liegt als `out/impress-transition-push.png` vor.
