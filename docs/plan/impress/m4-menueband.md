# M4: Menüband und Dialoge

Zurück zum [Plan](../impress-gui.md). Braucht M3. Inhalt der Register:
[Spezifikation, Abschnitt 2](../../spec/powerpoint-oberflaeche.md#2-menüband).

**So entsteht ein Befehl.** Diese Liste gilt für jeden neuen Befehl in M4 bis M6:

1. Zeile in die Befehlstabelle: `"id", Uno(".uno:Name");` oder `UnoWith(…, r#"{…}"#)` oder
   `Own(G::Name)`.
2. Bei `Own`: Eintrag in `enum Gui` und Zweig in `Editor::run_gui`.
3. Name und `.hint` in `de.ftl` **und** `en.ftl`, wenn sinnvoll `.search`, `.keys`, `.tip`.
4. Zeichen in `tools/glyphs.py` und `glyphs.rs`.
5. Stelle im Menüband: `Group::columns` in `ribbon.rs`.
6. Test mit `run("id")` und Prüfung der gespeicherten Datei.

## 4.1 Befehle nach Dokumentart trennen

**Dateien:** neu `slide_commands.rs`; `commands.rs`, `lib.rs`, `i18n.rs`.

1. `slide_commands.rs`: `pub static SLIDE_COMMANDS: &[Command] = commands! { … };` Die Blöcke
   aus M2 und M3 hierher verschieben. Das Makro `commands!` davor mit
   `pub(crate) use commands;` nach der Definition verfügbar machen.
2. `commands.rs`:

```rust
/// Commands of the text editor that presentations have as well.
const SHARED: &[&str] = &[
    "new", "new-presentation", "open", "save", "save-as", "export-pdf", "print",
    "close-document", "options", "paste", "cut", "copy", "paste-plain", "format-painter",
    "undo", "redo", "grow", "shrink", "bold", "italic", "underline", "strikeout",
    "subscript", "superscript", "align-left", "align-center", "align-right", "align-justify",
    "bullets", "numbering", "find", "replace", "select-all",
    "table-dialog", "picture", "link", "symbol", "comment", "dark-mode", "toggle-ribbon", "command-search",
    "zoom-in", "zoom-out", "zoom-100", "one-page", "new-window",
];

pub fn all() -> impl Iterator<Item = &'static Command> {
    COMMANDS.iter().chain(SLIDE_COMMANDS)
}

impl Command {
    pub fn fits(&self, kind: DocKind) -> bool {
        let own = SLIDE_COMMANDS.iter().any(|c| c.id == self.id);
        match kind {
            DocKind::Text => !own,
            DocKind::Slides => own || SHARED.contains(&self.id),
        }
    }
}
```

   Alle Namen standen beim Schreiben des Plans in `COMMANDS`; der Unit-Test unten sichert das.
3. `command(id)`, `search`, `shortcuts` und die Tests auf `all()` umstellen. `search` und
   `shortcuts` bekommen `kind: DocKind` und filtern mit `fits`. `Editor` berechnet
   `self.shortcuts` neu, wenn sich `kind` ändert (in `handle`, `Reply::Opened`, und in `start`).
4. Am Anfang von `run_command`: `if !command.fits(self.kind) { return; }`. Die vorläufige
   Prüfung aus 2.1 entfernen. Falle: „Neu“ und „Öffnen“ müssen ohne Dokument gehen; sie sind
   für beide Arten erlaubt.

**Unit-Tests:** Jede `id` kommt nur einmal in `all()` vor. Jeder Name in `SHARED` steht in
`COMMANDS`. Innerhalb einer Dokumentart und Sprache ist jede Tastenkombination einmalig.

## 4.2 Register je Dokumentart

**Datei:** `ribbon.rs`.

1. `enum Tab` ergänzen: `SlideHome`, `SlideInsert`, `SlideDesign`, `Transitions`, `Animations`,
   `SlideShow`, `SlideReview`, `SlideView`, `ShapeFormat`, `PictureFormat`.
   Eigene Varianten statt gemeinsamer, damit Writer unberührt bleibt.
2. `Tab::key`: `SlideHome` → `"tab-home"`, `SlideInsert` → `"tab-insert"`,
   `SlideReview` → `"tab-review"`, `SlideView` → `"tab-view"`; neue Schlüssel unten.
3. `Ribbon::tabs` bekommt `kind`. Bei Folien:

```rust
let mut tabs = vec![
    Tab::SlideHome, Tab::SlideInsert, Tab::SlideDesign, Tab::Transitions,
    Tab::Animations, Tab::SlideShow, Tab::SlideReview, Tab::SlideView,
];
match format.context.as_str() {
    "Draw" | "DrawText" | "MultiObject" => tabs.push(Tab::ShapeFormat),
    "Graphic" => tabs.push(Tab::PictureFormat),
    "Table" => tabs.push(Tab::Table),
    _ => {}
}
```

   Die Regel „Register gibt es nicht mehr → erstes Register“ auf `tabs[0]` umstellen statt fest
   auf `Tab::Home`.
4. Register, die noch leer sind, **weglassen**: `Transitions` erst mit 5.2, `Animations` mit 6.1,
   `SlideShow` mit 5.5.

| Schlüssel | Deutsch | Englisch | `.tip` de / en |
|---|---|---|---|
| `tab-slide-design` | Entwurf | Design | U / G |
| `tab-transitions` | Übergänge | Transitions | K / K |
| `tab-animations` | Animationen | Animations | V / A |
| `tab-slide-show` | Bildschirmpräsentation | Slide Show | L / S |
| `tab-shape-format` | Formformat | Shape Format | JD / JD |
| `tab-picture-format` | Bildformat | Picture Format | JP / JP |

PowerPoint nutzt für „Übergänge“ das Ä; Aufgabe 7.2 kümmert sich darum. Meldet ein Test
doppelte Zugriffstasten, einen freien Buchstaben nehmen.

**Test:** Bei einer Präsentation sind „Übergänge“ und „Referenzen“ nicht zu sehen, „Entwurf“
schon; bei einem Text umgekehrt.

## Layout wie in PowerPoint

Verbindlich für alle Register und Vorrang vor den Spaltenlisten weiter unten, die den ersten
Entwurf zeigen. Maßgeblich ist `Group::columns` in `ribbon.rs`.

- Jede Gruppe ist gleich hoch: höchstens drei Zeilen kleiner Knöpfe (66 px).
- Große Knöpfe stehen nebeneinander, nie übereinander (jeder in einer eigenen Spalte).
- Wo PowerPoint einen Katalog zeigt (Übergänge, Animationen, Ansichten), steht eine Reihe großer
  Knöpfe, keine Textliste.

## 4.3 Register Start

**Gruppen in dieser Reihenfolge:** Zwischenablage, Folien, Schriftart, Absatz, Zeichnen,
Bearbeiten.

```rust
Group::Slides => &[
    &[&[C(Big, "slide-new")]],
    &[
        &[M(Small, "slide-layout", &["layout-title", "layout-content", "layout-two",
            "layout-title-only", "layout-blank"])],
        &[C(Small, "slide-duplicate")],
        &[C(Small, "slide-hide")],
    ],
],
Group::Drawing => &[
    &[&[M(Big, "shapes", SHAPES)]],
    &[
        &[M(Small, "arrange", ARRANGE)],
        &[Color(Small, &FILL)],
        &[Color(Small, &OUTLINE)],
    ],
],
```

`Clipboard` und `Editing` sind die vorhandenen Gruppen. Für Schriftart und Absatz eigene
Gruppen `SlideFont` und `SlideParagraph` anlegen, mit demselben Schlüssel (`group-font`,
`group-paragraph`), aber **ohne** Gruppenpfeil:

- SlideFont: `FontName`, `FontSize`, `grow`, `shrink`, `slide-clear-format` / `bold`,
  `italic`, `underline`, `slide-shadow`, `strikeout`, `HIGHLIGHT`, `FONT_COLOR`, Menü
  Groß-/Kleinschreibung.
- SlideParagraph: `bullets`, `numbering`, `level-up`, `level-down`, Menü Zeilenabstand (1; 1,5; 2) /
  `align-left`, `align-center`, `align-right`, `align-justify`, Menü „Text ausrichten“ (oben, Mitte,
  unten).

| id | Befehl |
|---|---|
| `slide-shadow` | `Uno(".uno:Shadowed")` |
| `slide-clear-format` | `Uno(".uno:SetDefault")` |
| `text-top`, `text-middle`, `text-bottom` | `Uno(".uno:CellVertTop")`, `CellVertCenter`, `CellVertBottom` |
| `level-up`, `level-down` | `Uno(".uno:OutlineLeft")`, `Uno(".uno:OutlineRight")` |
| `lines-one`, `lines-half`, `lines-two` | `Uno(".uno:SpacePara1")`, `SpacePara15`, `SpacePara2` |
| `object-front`, `object-back`, `object-forward`, `object-backward` | `BringToFront`, `SendToBack`, `Forward`, `Backward` |
| `object-group`, `object-ungroup` | `FormatGroup`, `FormatUngroup` |
| `align-object-left`, `-center`, `-right`, `-top`, `-middle`, `-bottom` | `ObjectAlignLeft`, `AlignCenter`, `ObjectAlignRight`, `AlignUp`, `AlignMiddle`, `AlignDown` |
| `spread-across`, `spread-down` | `DistributeHorzDistance`, `DistributeVertDistance` |

**Einzug:** `indent` und `outdent` senden in Writer `IncrementIndent` und `DecrementIndent`. Bei
Folien ändert der Knopf die Listenebene, deshalb die eigenen Befehle `level-up` und `level-down`.

**Nur bei Textauswahl wirksam** sind Aufzählung, Groß-/Kleinschreibung, Zeilenabstand, Ebene.
Ist ein Objekt markiert und wird nicht geschrieben, in `run_command` einrahmen:

```rust
const NEEDS_TEXT: &[&str] = &[/* die ids dieser Befehle */];
if self.kind == DocKind::Slides
    && NEEDS_TEXT.contains(&command.id)
    && self.format.object.is_some()
    && self.view.cursor.is_none()
{
    self.edit(Edit::Key { character: 0, code: 1280 });
    self.edit(Edit::Command(".uno:SelectAll".into()));
    // der Befehl selbst
    self.edit(Edit::Key { character: 0, code: 1281 });
}
```

**Falle:** Leere Platzhalter haben keinen Text zum Markieren; der Befehl bleibt dann wirkungslos.

**Schriftart- und Absatzdialog** für Folien sind hier nicht enthalten. Sie brauchen in
`libregui_slides.py` Gegenstücke zu `query`, `font` und `paragraph` aus `handler.py`, die auf
`controller.getSelection()` arbeiten. Als eigene Aufgabe nach M5 anlegen, wenn gewünscht.

**Test:** Text schreiben, Objekt markieren, `run("bold")`, `run("bullets")`, `run("text-top")` →
die Datei enthält `fo:font-weight="bold"`, `<text:list`, `textarea-vertical-align="top"`.

## 4.4 Layoutkatalog

Je Layout ein Befehl:
`"layout-title", UnoWith(".uno:AssignLayout", r#"{"WhatLayout":{"type":"long","value":0}}"#);`

| id | Nr. | Deutsch | Englisch |
|---|---|---|---|
| `layout-title` | 0 | Titelfolie | Title Slide |
| `layout-content` | 1 | Titel und Inhalt | Title and Content |
| `layout-two` | 3 | Zwei Inhalte | Two Content |
| `layout-title-only` | 19 | Nur Titel | Title Only |
| `layout-blank` | 20 | Leer | Blank |
| `layout-center` | 32 | Zentrierter Text | Centered Text |
| `layout-one-two` | 12 | Ein Inhalt links, zwei rechts | One Left, Two Right |
| `layout-two-one` | 15 | Zwei Inhalte links, einer rechts | Two Left, One Right |
| `layout-over` | 14 | Inhalte untereinander | Content over Content |
| `layout-four` | 18 | Vier Inhalte | Four Content |
| `layout-six` | 34 | Sechs Inhalte | Six Content |

`slide-layout` (Menüname): „Layout“ / „Layout“. Erste Fassung: Menü mit Namen. Danach kleine
Vorschaubilder zeichnen: je Layout eine Liste von Rechtecken in Anteilen der Folie, zum
Beispiel für Nr. 1: Titel (0,07; 0,05; 0,86; 0,19), Inhalt (0,07; 0,27; 0,86; 0,63).

„Neue Folie“ ist ein geteilter Knopf: oben `slide-new`, unten derselbe Katalog. Der Eintrag
sendet `.uno:InsertPage` mit `WhatLayout` (Argumente in der Referenz, Abschnitt 4).

**Test:** je Layout die Zahl der `presentation:placeholder="true"` in der gespeicherten Folie.
Mit LibreOffice 26.8.4 unter Windows wurden in der Reihenfolge der Tabelle tatsächlich
`[2, 2, 3, 1, 0, 1, 4, 4, 3, 5, 7]` gezählt. Damit haben die vier zunächst nur aus Bildern
abgeleiteten Layouts folgende gespeicherte Werte: zentrierter Text 1, ein Inhalt links/zwei
rechts 4, zwei Inhalte links/einer rechts 4 und Inhalte untereinander 3. Der Test
`every_layout_has_the_expected_saved_placeholders` sichert jetzt alle elf exakten Anzahlen.

## 4.5 Register Einfügen und Formenkatalog

**Gruppen:** Folien (`slide-new`), Tabellen (`Table`), Bilder (`picture`), Illustrationen
(`shapes`, `chart`), Links (`link`), Kommentare (`comment`), Text (`text-box`,
`slide-footer`), Symbole (`formula`, `symbol`).

**Formel:** `formula` öffnet über `Alt+=` einen eigenen mehrzeiligen StarMath-Editor und fügt
ein echtes LibreOffice-Math-OLE ein oder bearbeitet das markierte. Ungültige strukturelle
Eingaben bleiben lokal, OK wartet auf exaktes Rücklesen. `impress_formula.rs` belegt Einfügen,
Bearbeiten, ODP-MathML, erneutes Öffnen und je einen Undo-/Redo-Schritt; die PPTX-Grenze steht
in der Referenz und M7.

**Formenkatalog.** Die Namen (alle in LibreOffices Befehlsliste gefunden):

| Gruppe (de / en) | Befehl `.uno:` + | Namen |
|---|---|---|
| Rechtecke / Rectangles | `BasicShapes.` | `rectangle` `round-rectangle` `quadrat` `round-quadrat` |
| Standardformen / Basic Shapes | `BasicShapes.` | `ellipse` `circle` `isosceles-triangle` `right-triangle` `trapezoid` `diamond` `parallelogram` `pentagon` `hexagon` `octagon` `cross` `ring` `block-arc` `circle-pie` `can` `cube` `paper` `frame` |
| Symbole / Symbols | `SymbolShapes.` | `smiley` `sun` `moon` `lightning` `heart` `flower` `cloud` `forbidden` `puzzle` `left-bracket` `right-bracket` `left-brace` `right-brace` |
| Blockpfeile / Block Arrows | `ArrowShapes.` | `right-arrow` `left-arrow` `up-arrow` `down-arrow` `left-right-arrow` `up-down-arrow` `quad-arrow` `chevron` `pentagon-right` `striped-right-arrow` `notched-right-arrow` `circular-arrow` |
| Flussdiagramm / Flowchart | `FlowChartShapes.` | `flowchart-process` `flowchart-decision` `flowchart-data` `flowchart-document` `flowchart-terminator` `flowchart-preparation` `flowchart-manual-input` `flowchart-connector` |
| Sterne / Stars and Banners | `StarShapes.` | `star4` `star5` `star6` `star8` `star12` `star24` `bang` `vertical-scroll` `horizontal-scroll` `signet` |
| Legenden / Callouts | `CalloutShapes.` | `rectangular-callout` `round-rectangular-callout` `round-callout` `cloud-callout` |

Befehls-ids: `shape-` + Name, zum Beispiel `"shape-rectangle", Uno(".uno:BasicShapes.rectangle");`.
Zuerst Rechtecke, Standardformen und Blockpfeile, dann den Rest.

**Falle:** `Uno(".uno:BasicShapes.rectangle")` fügt sofort eine Form in der Mitte ein; es
gibt kein Aufziehen. Aufziehen nachbauen: Der Katalog setzt `self.drawing = Some(id)` und das
Fadenkreuz; Ziehen auf der Folie merkt das Rechteck; beim Loslassen den Befehl senden, dann
`TransformDialog` mit diesem Rechteck. Klick ohne Ziehen: nur der Befehl. Esc beendet den Modus.
Umschalt macht Breite und Höhe gleich.

`text-box`: `.uno:Text` senden und die folgenden Mausereignisse an LibreOffice durchlassen.
Einrahmen, damit 3.3 sie nicht abfängt: Feld `passing: bool`, wahr bis zum Loslassen.

`chart`: `Uno(".uno:InsertObjectChart")`. Bearbeiten der Daten ist nicht im Umfang; der Hinweis
sagt das. `picture` und `Table` sind vorhanden.

**Falle:** `link` öffnet in Writer einen Dialog, der über `libregui:` arbeitet. Für Folien den
Dialog wiederverwenden und `.uno:SetHyperlink` senden (Referenz, Abschnitt 5). Das legt immer
ein eigenes Textfeld an.

**Test:** jede Form der Tabelle einfügen (eine Schleife, eine Folie je Gruppe) → ebenso viele
`<draw:custom-shape` in der Datei.

## 4.6 Register Entwurf

| Gruppe | Befehle |
|---|---|
| Anpassen | Menü `slide-size`: `slide-size-standard`, `slide-size-wide`, `slide-size-custom`; `slide-background` |
| Designs | erst mit 6.6 |

```rust
"slide-size-wide", UnoWith(".uno:AttributePageSize", r#"{"AttributePageSize.Width":{"type":"long","value":33867},"AttributePageSize.Height":{"type":"long","value":19050}}"#);
"slide-size-standard", UnoWith(".uno:AttributePageSize", r#"{"AttributePageSize.Width":{"type":"long","value":25400},"AttributePageSize.Height":{"type":"long","value":19050}}"#);
```

`slide-size-custom` öffnet einen Dialog mit Breite und Höhe (`dialogs::length`, 2 bis 142 cm)
und Hoch-/Querformat. Nach dem Ändern `fitted = false` (1.4).

`slide-background` als Farbknopf: neue `Paint`-Konstante mit `command:
"libregui:slide-background"`, `argument: "Color"`, `none: "color-none"`. Prüfen, was
`Draw::colors` für „keine“ sendet; der Hilfsbefehl erwartet `Color` = -1. Danach „Auf alle
anwenden“ als eigener Eintrag mit `All` = true.

**Vorlage:** Soll die leere Präsentation andere Schriften haben, `tools/make_impress_template.py`
ändern und neu ausführen, nicht die `.fodp` von Hand. Danach die Zeile `<office:meta>`
entfernen, sie enthält Zeitangaben.

**Test:** `slide-size-standard` → `document.size()` bzw. `State::Open` = 14401 × 10801.

## 4.7 Register Formformat

| Gruppe | Inhalt |
|---|---|
| Formen einfügen | `shapes`, `text-box`; Menü „Formen zusammenführen“: `shapes-merge` (`Merge`) |
| Formenarten | `FILL`, `OUTLINE`, Menü Strichstärke, Menü Transparenz, `object-shadow` |
| Anordnen | wie in 4.3, dazu Menü Drehen (3.5) |
| Größe | `object-size` (Dialog 4.9) |

```rust
const FILL: Paint = Paint {
    key: "object-fill", state: "FillColor", command: ".uno:FillColor",
    argument: "FillColor", none: "color-none",
};
const OUTLINE: Paint = Paint {
    key: "object-outline", state: "XLineColor", command: ".uno:XLineColor",
    argument: "XLineColor", none: "color-none",
};
```

„Keine Farbe“ geht hier **nicht** über den Farbbefehl: `.uno:FillStyle` mit `FillStyle` 0,
`.uno:XLineStyle` mit `XLineStyle` 0. `Paint` um ein Feld `clear: Option<(&str, &str)>` (Befehl,
Argument) erweitern und in `Draw::colors` auswerten.

Strichstärken: `LineWidth` in hmm: ¼ pt 9, ½ pt 18, ¾ pt 26, 1 pt 35, 1½ pt 53, 2¼ pt 79,
3 pt 106, 4½ pt 159, 6 pt 212. Transparenz: `FillTransparence` 0, 15, 30, 50, 65, 80, 95.

**Falle:** Nach „Keine Kontur“ bleibt eine Farbe ohne Wirkung, bis der Stil wieder 1 ist. Beim
Wählen einer Konturfarbe deshalb zuerst `XLineStyle` 1 senden (**Versuch**, mit `probe` prüfen).

**Test:** Füllung rot, Kontur keine, Strich 3 pt → `draw:fill-color="#c00000"`,
`draw:stroke="none"`, `svg:stroke-width`.

## 4.8 Bild und Tabelle

**Bildformat:** Anordnen, Größe, Transparenz. Zuschneiden, Korrekturen und Farbe zurückstellen.

**Tabelle:** Das vorhandene Register `Tab::Table` nutzt UNO-Befehle. Mit Abschnitt 7 der
Referenz abgleichen; Befehle mit `libregui:` (zum Beispiel `cell-shading`, Tabellenstile,
Summe, Sortieren) gehen bei Folien nicht. Eigene Gruppen `SlideTableRows` und `SlideTableCells`
mit den geprüften Befehlen anlegen, Schattierung über `.uno:FillColor`.

**Vor `DeleteRows` und `DeleteColumns`** muss der Cursor in einer Zelle stehen
(`self.view.cursor.is_some()`), sonst verschwindet die Tabelle. Ohne Cursor die Befehle grau
zeigen.

**Test:** Tabelle 3 × 3, in eine Zelle klicken, Zeile anfügen, Spalte löschen → vier
`<table:table-row`, zwei `<table:table-column`.

## 4.9 Dialog „Größe und Position“

**Datei:** `dialogs.rs`, neuer `Body::Place`. Muster: der vorhandene Dialog mit `length`-Feldern.

Felder: Höhe, Breite, Drehung (Grad), ☐ Seitenverhältnis sperren; Horizontal, Vertikal (von der
linken oberen Ecke). Vorbelegt aus `format.object`; Umrechnung Twips ↔ hmm nach der Referenz.
OK sendet einen `TransformDialog` mit allen Werten. Nur geänderte Werte senden, damit Rundung
nichts verschiebt.

```ftl
object-size = Größe und Position …
    .search = breite höhe lage maße
    .hint = Setzt Größe, Lage und Drehung genau.
place-lock = Seitenverhältnis sperren
place-turn = Drehung
place-x = Horizontal
place-y = Vertikal
```
```ftl
object-size = Size and position …
    .search = width height place dimensions
    .hint = Sets size, position and rotation exactly.
place-lock = Lock aspect ratio
place-turn = Rotation
place-x = Horizontal
place-y = Vertical
```

**Test:** Dialog öffnen, Breite 10 cm, OK → `svg:width="10cm"` (Abweichung bis 0,01 cm zulassen).

## 4.10 Dialog „Kopf- und Fußzeile“

**Dateien:** `dialogs.rs` (`Body::SlideFooter`), braucht 5.1 für die aktuellen Werte.

Felder: ☐ Datum und Uhrzeit (○ automatisch, ○ fest mit Textfeld), ☐ Foliennummer, ☐ Fußzeile
mit Textfeld, ☐ auf Titelfolie nicht zeigen (zurückstellen). Schaltflächen: „Für alle
übernehmen“, „Übernehmen“, „Abbrechen“.

Senden: `libregui:set-slide` mit `IsDateTimeVisible`, `IsDateTimeFixed`, `DateTimeText`,
`IsPageNumberVisible`, `IsFooterVisible`, `FooterText`, bei „alle“ `All` = true.

**Falle:** Neue Folien melden `IsFooterVisible` = true mit leerem Text. Im Dialog das Häkchen
nur setzen, wenn auch Text da ist.

**Test:** Fußzeile „Test“ für alle, zwei Folien, speichern → Text in der Datei; ein Bild über
`slide-picture` zeigt ihn.

## 4.11 Überprüfen: Kommentare und Suche

**Kommentare.** `.uno:ViewAnnotations` liefert in Impress
`{"comments":{"comment66":{"id":…,"author":…,"dateTime":…,"text":…,"parthash":…,"rectangle":…}}}`,
in Writer eine Liste. In `review.rs` beim Einlesen beide Formen zulassen:

```rust
let comments = &json["comments"];
let entries: Vec<&serde_json::Value> = match comments {
    serde_json::Value::Array(list) => list.iter().collect(),
    serde_json::Value::Object(map) => map.values().collect(),
    _ => Vec::new(),
};
```

Neuer Kommentar: `.uno:InsertAnnotation` mit `Text` string. Den vorhandenen Weg von
`Gui::Comment` darauf prüfen. Danach ist der Kontext `default`; LibreOffice braucht einen Klick
auf die Folie, bevor Tasten wieder wirken.

Kommentare je Folie: `parthash` entspricht dem Feld `hash` in `part_info`. Dafür in
`protocol::Slide` ein Feld `hash: String` aufnehmen und in `slides::read` füllen
(**Entwurf**; den Typ des Felds im JSON zuerst ansehen, Zahl oder Text). Rechts nur
Kommentare der aktuellen Folie zeigen.

**Suche.** `.uno:ExecuteSearch` sucht über alle Folien und wechselt sie selbst (`SET_PART`).
Der Treffer kommt als `SEARCH_RESULT_SELECTION` mit JSON. Der vorhandene Suchbereich sollte
ohne Änderung laufen; mit einem Test über zwei Folien belegen.

**Fertig, wenn** ein Kommentar auf Folie 2 nur dort erscheint und die Suche von Folie 1 zu
Folie 2 springt.

**Aktuelle Nachweise:** `target/impress-dialogs-full-current.log` bestand mit **4/4 Tests**:
Größe und Position, Fußzeile für alle Folien, fester und automatischer Datumseintrag mit
Foliennummer sowie ein unabhängiger Hyperlink-Textrahmen mit `xlink:href` nach dem Neuöffnen.
`target/impress-ribbon-current.log` bestand mit **6/6 Tests** für Designs, Einfügen und
Diagramm, Layouts, Formformat, Statusansichten und Übergangskatalog. Der vollständige
Objektlauf `target/impress-objects-final-14.log` bestand mit **14/14 Tests** unter anderem
für Strg+Ziehen, Z-Reihenfolge, Ausrichtung/Verteilung, Spiegelung, Bildformatierung und die
vollständige Objekt-Tastaturmatrix; der um Textmodus und Rollback erweiterte Format-Test bestand
zusätzlich einzeln in `target/impress-format-text-rollback-final.log`.
`target/impress-catalog-stale-final.log` bestand mit **5/5 Tests**, einschließlich aller 69
Katalogformen und vollständiger Animationszweige; der Animations-Test nach dem Format-Rollback
bestand erneut einzeln in `target/impress-animation-after-rollback.log`. Alle diese Suiten sind
zusätzlich im erfolgreichen seriellen Gesamtlauf `target/workspace-final-retry.log` enthalten.
