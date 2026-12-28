# Referenz: Impress über LibreOfficeKit

Alles hier ist **geprüft** (2026-12-27, LibreOffice 26.8.4, Windows), wenn nichts anderes
dabeisteht. Zurück zum [Plan](../impress-gui.md).

## 1. Probierprogramm

Zeigt, was ein Befehl am Dokument ändert. Vorhanden ab Aufgabe 1.1.

```sh
cargo run -p engine-host --example probe -- versuch.txt target/probe-1
```

`versuch.txt`, ein Schritt je Zeile:

```text
uno .uno:AssignLayout {"WhatLayout":{"type":"long","value":20}}
uno .uno:BasicShapes.rectangle
uno .uno:FillColor {"FillColor":{"type":"long","value":12582912}}
key 0 1280
type Hallo
key 0 1281
shot folie.png
```

Nach jedem Schritt steht `changed …` oder `NOTHING`. Für jeden Lauf ein **neues**
Verzeichnis angeben. `NOTHING` heißt: falscher Name, falsche Argumente oder nichts
Passendes markiert.

## 2. Maße

- 1 Zoll = 1440 Twips = 2540 Hundertstelmillimeter (hmm). `twips = hmm * 1440 / 2540`.
- Folie 16:9: 33,867 × 19,05 cm = 33867 × 19050 hmm = 19201 × 10801 Twips.
- Ereignisse, Mausklicks und `TransformDialog` rechnen in **Twips**; Strichbreite,
  Foliengröße und Python in **hmm**.
- Folien werden im Protokoll ab 0 gezählt, in der Anzeige ab 1.

## 3. Argumente

`{"Name":{"type":"long","value":5}}`. Erlaubte Typen: `string`, `boolean`, `long`, `short`,
`unsigned short`, `float`. **`double` wird nicht verstanden**: Der Wert kommt leer an.
Im Rust-Code:

```rust
Cmd::with(".uno:FillColor", &[("FillColor", "long", 255.into())])
```

## 4. Folien

| Wirkung | Befehl |
|---|---|
| Neue Folie dahinter, gleiches Layout | `.uno:InsertPage` |
| Neue Folie mit Layout *n* | `.uno:InsertPage` mit `PageName` string `""`, `WhatLayout` long *n*, `IsPageBack` boolean true, `IsPageObj` boolean true |
| Duplizieren, löschen | `.uno:DuplicatePage`, `.uno:DeletePage` |
| Aus-/einblenden | `.uno:HideSlide`, `.uno:ShowSlide` (kein Ereignis; die Engine fragt nach) |
| Verschieben | `.uno:MovePageUp`, `MovePageDown`, `MovePageFirst`, `MovePageLast` |
| Umbenennen | `.uno:RenamePage` mit `Name` string |
| Layout ändern | `.uno:AssignLayout` mit `WhatLayout` long |
| Foliengröße | `.uno:AttributePageSize` mit `AttributePageSize.Width` und `.Height` long in hmm |
| Abschnitt anlegen, entfernen | `.uno:AddSlideSection`, `.uno:RemoveSlideSection` |
| Zu Folie gehen, markieren, verschieben | `Edit::ShowSlide`, `Edit::SelectSlides`, `Edit::MoveSlides` |

4:3 ist 25400 × 19050 hmm.

Layoutnummern:

| Nr. | Layout | Nr. | Layout |
|---|---|---|---|
| 0 | Titelfolie | 16 | oben zwei, unten eins |
| 1 | Titel und Inhalt | 18 | vier Inhalte |
| 3 | zwei Inhalte | 19 | nur Titel |
| 12 | links eins, rechts zwei | 20 | leer |
| 14 | oben und unten | 32 | zentrierter Text |
| 15 | links zwei, rechts eins | 34 | sechs Inhalte |

Für „Abschnittsüberschrift“, „Vergleich“, „Inhalt mit Überschrift“ und „Bild mit
Überschrift“ gibt es keine Entsprechung.

## 5. Objekte

| Wirkung | Befehl |
|---|---|
| Form einfügen (mittig, 8 × 5 cm, markiert) | `.uno:BasicShapes.<Name>`, `ArrowShapes`, `StarShapes`, `FlowChartShapes`, `CalloutShapes`, `SymbolShapes`; geprüft an `rectangle` und `ellipse` |
| Bild | `.uno:InsertGraphic` mit `FileName` string (Datei-URL); in der App vorhanden als `Edit::InsertImage` |
| Tabelle | `.uno:InsertTable` mit `Columns`, `Rows` long |
| Textfeld | `.uno:Text`, danach mit der Maus aufziehen; danach ist die Texteingabe an |
| Diagramm | `.uno:InsertObjectChart` (Beispieldaten) |
| Formel | `libregui:insert-formula` und `libregui:set-formula`; echte Math-OLE-Objekte, Details in Abschnitt 11 |
| Link als Textfeld | `.uno:SetHyperlink` mit `Hyperlink.Text`, `Hyperlink.URL` string, `Hyperlink.Type` long 1 |
| Lage, Größe | `.uno:TransformDialog` mit `TransformPosX`, `TransformPosY`, `TransformWidth`, `TransformHeight` long in Twips; einzelne Werte genügen |
| Drehen | `.uno:TransformDialog` mit `TransformRotationAngle` long in 1/100 Grad, **gegen** den Uhrzeigersinn, dazu `TransformRotationX`, `TransformRotationY` (Drehpunkt in Twips) |
| Füllung; keine | `.uno:FillColor` mit `FillColor` long; `.uno:FillStyle` mit `FillStyle` long 0 |
| Transparenz | `.uno:FillTransparence` mit `FillTransparence` long in % |
| Kontur; keine | `.uno:XLineColor` mit `XLineColor` long; `.uno:XLineStyle` mit `XLineStyle` long 0 |
| Strichbreite | `.uno:LineWidth` mit `LineWidth` long in hmm |
| Schatten umschalten | `.uno:FillShadow` |
| Reihenfolge | `.uno:BringToFront`, `.uno:SendToBack`, `.uno:Forward`, `.uno:Backward` |
| Ausrichten | `.uno:ObjectAlignLeft`, `AlignCenter`, `ObjectAlignRight`, `AlignUp`, `AlignMiddle`, `AlignDown` |
| Verteilen (ab drei Objekten) | `.uno:DistributeHorzDistance`, `.uno:DistributeVertDistance` |
| Gruppieren, aufheben | `.uno:FormatGroup`, `.uno:FormatUngroup` |
| Spiegeln | `.uno:FlipHorizontal`, `.uno:FlipVertical` |
| Formen vereinigen | `.uno:Merge`; `Substract` (so geschrieben), `Intersect`, `Combine` sind nur als Namen vorhanden |
| Löschen, kopieren, einfügen | `.uno:Delete`, `.uno:Copy`, `.uno:Cut`, `.uno:Paste` |
| Objekt duplizieren | gibt es nicht: `.uno:Copy`, `.uno:Paste`, dann `TransformDialog` mit versetzter Lage |

`SelectAll` samt Platzhaltern lässt sich nicht gruppieren (`NOTHING`); auf einer leeren
Folie mit Formen geht es.

## 6. Text

| Befehl | Objekt markiert | Text markiert |
|---|---|---|
| `Bold`, `Italic`, `Underline`, `Strikeout`, `Shadowed`, `SuperScript`, `SubScript` | ja | ja |
| `Grow`, `Shrink`, `FontHeight`, `CharFontName`, `Color`, `CharBackColor` | ja | wie in Writer |
| `LeftPara`, `CenterPara`, `RightPara`, `JustifyPara` | ja | – |
| `CellVertTop`, `CellVertCenter`, `CellVertBottom` (Text oben, Mitte, unten) | ja | – |
| `DefaultNumbering` | ja | ja |
| `DefaultBullet` | **nein** | ja |
| `ChangeCaseToUpper`, `ChangeCaseToTitleCase`, `ChangeCaseToToggleCase` | **nein** | ja (mit Textselection und `probe` geprüft) |
| `ChangeCaseRotateCase` | **nein** | in der Probe trotz nachweisbarer Selection ohne Wirkung; nicht verwenden |
| `OutlineRight`, `OutlineLeft` (Ebene tiefer, höher) | – | ja, in einer Liste |
| `SpacePara1`, `SpacePara15`, `SpacePara2`, `ParaspaceIncrease` | – | ja |
| `TextdirectionTopToBottom`, `TextdirectionLeftToRight` | – | ja |
| `SetDefault` (Formatierung löschen) | ja | entfernt auch die Formatierung der Form |

„–“ heißt: in dieser Lage nicht geprüft. Wirkt ein Befehl nur auf Text, muss die GUI bei
markiertem Objekt vorher Eingabe (`key 0 1280`) und `.uno:SelectAll` senden und nachher Esc.

Ohne Wirkung mit den versuchten Argumenten: `.uno:Spacing`, `.uno:InsertText`,
`.uno:InsertSymbol`, `.uno:InsertPageNumber`, `.uno:ResetAttributes` (nach `SetDefault`),
`.uno:TextFitToSize`. Zeichen deshalb als Text einfügen (`Edit::Commit`).

## 7. Tabellen

Nach einem Klick in eine Zelle: `InsertRowsBefore`, `InsertRowsAfter`, `InsertColumnsBefore`,
`InsertColumnsAfter`, `DeleteRows`, `DeleteColumns`, `DeleteTable`, `EntireRow` und danach
`MergeCells`, `DistributeColumns`, `CellVertCenter`, `FillColor`.
`UseFirstRowStyle`, `UseBandingRowStyle` und `UseFirstColumnStyle` blieben ohne Wirkung.
Falle: `DeleteRows` ohne vorherigen Klick in eine Zelle entfernt die ganze Tabelle.

## 8. Tasten

`Edit::Key { character, code }`:

| Taste | Code | | Taste | Code |
|---|---|---|---|---|
| Eingabe | 1280 | | Pfeil ab, auf, links, rechts | 1024, 1025, 1026, 1027 |
| Esc | 1281 | | Bild auf, Bild ab | 1030, 1031 |
| Tab | 1282 | | Entf | 1286 |
| Rücktaste | 1283 | | dazu Umschalt, Strg, Alt | +4096, +8192, +16384 |

Pfeiltasten verschieben ein markiertes Objekt um 1 mm. Strg+Eingabe (9472) geht in den
nächsten Platzhalter und legt am Ende eine Folie an. Tab markiert das nächste Objekt.

Klick markiert einen Platzhalter, Doppelklick beginnt die Eingabe. Esc beendet die Eingabe,
das Objekt bleibt markiert; ein zweites Esc hebt die Auswahl auf.

## 9. Ereignisse

| Nr. | Name | Inhalt |
|---|---|---|
| 0 | `INVALIDATE_TILES` | `x, y, w, h, Folie, Modus` oder `EMPTY, Folie, Modus` |
| 6 | `GRAPHIC_SELECTION` | `x, y, w, h, Winkel, {"id":…,"type":…,"OrdNum":…}` in Twips, oder `EMPTY` |
| 13 | `DOCUMENT_SIZE_CHANGED` | auch bei neuer oder gelöschter Folie |
| 14 | `SET_PART` | Nummer der Folie |
| 39 | `CONTEXT` | `<Dienst> <Kontext>` |

`type`: 1 Gruppe, 16 Text, 20 Titel, 22 Bild, 23 OLE (auch Math), 33 Form, 35 Tabelle.
Kontexte: `DrawPage` nichts markiert, `Draw` Form, `DrawText` Text in einer Form,
`TextObject` Textplatzhalter, `Graphic`, `Table`, `MultiObject`, `MasterPage`, `NotesPage`,
`default`.

## 10. Ansichten

| Ansicht | hin | zurück | `edit_mode()` |
|---|---|---|---|
| Folienmaster | `.uno:SlideMasterPage` | `.uno:CloseMasterView` | 1 |
| Notizenseite (12241 × 15841 Twips) | `.uno:NotesMode` | `.uno:NormalMultiPaneGUI` | 2 |

Raster und Führungslinien werden mit `.uno:GridVisible` und `.uno:HelplinesVisible` umgeschaltet.
Beide Namen stehen in der installierten Impress-Konfiguration und wurden mit `probe` aufgerufen.
Das Raster ist auf den exportierten Bildern eindeutig sichtbar. Bei den Führungslinien enthielt die
Probe keine Linie; ihre Sichtbarkeitsänderung war deshalb bildlich nicht unterscheidbar.

In beiden zeichnet nur `paint_tile`, nicht `paint_part_tile`; `slides::paint` beachtet das.

## 11. Hilfsbefehle `libregui:`

Stehen in `crates/engine-host/helper/handler.py` und
`crates/engine-host/helper/pythonpath/libregui_slides.py`. `All` boolean wirkt
auf alle Folien, sonst auf die aktuelle. Fragen (mit `File`) schreiben JSON in diese Datei.

| Befehl | Argumente |
|---|---|
| `flush` | `File`; arbeitet mit `processEventsToIdle` die ausstehende LibreOffice-Warteschlange ab und antwortet danach |
| `modified` | `File`, optional `Modified` boolean; liest `XModifiable.isModified` oder stellt den Flag ohne Undo-Schritt wieder her und antwortet mit dem tatsächlichen `Modified` |
| `ask-slide` | `File`. Antwort: alle Felder von `set-slide`, dazu `Layout`, `Visible`, `Notes`, `Background` (-1 = keiner), `Effects` |
| `ask-show` | `File`. Antwort: `Slides` mit denselben Folieninformationen, dazu `Masters` und `CurrentMaster` |
| `ask-masters` | `File`. Antwort: `Masters` und `Current` |
| `ask-outline` | `File`. Antwort: `Slides` mit `Part` und `Rows`; jede Zeile enthält `Text`, `Level` (0–8), `Class` (`TITLE`, `OUTLINE`, `SUBTITLE`, `TEXT`) und `Shape`. Liest `IsPresentationObject`, `ShapeType` und die `NumberingLevel` der Textabsätze |
| `ask-objects` | `File`. Antwort: `Objects` mit session-gültiger opaker `Id`, `Name`, `Selected`, `Visible`, `ZOrder` und `Depth`. Die ID beruht auf UNO-Objektgleichheit, nicht auf Name, Geometrie oder Position |
| `set-slide` | `TransitionType`, `TransitionSubtype`, `TransitionFadeColor` long; `TransitionDirection` boolean; `TransitionDuration` float (s); `Change` long (0 Klick, 1 automatisch); `Duration` long (s); `IsFooterVisible`, `IsPageNumberVisible`, `IsDateTimeVisible`, `IsDateTimeFixed` boolean; `FooterText`, `DateTimeText` string; `All` |
| `slide-background` | `Color` long oder -1; `All` |
| `slide-notes` | `Text` string |
| `slide-picture` | `File`; `Slide`, `Width`, `Height` long; `Url` string (Ziel-PNG). 1920 × 1080 dauert etwa 0,1 s; leere Platzhalter fehlen wie gewünscht |
| `animate` | `Effect` string `appear`, `fade`, `wipe`; `Duration` float |
| `order-effect` | `Index` long, `Earlier` boolean |
| `remove-effect` | `Index` long |
| `remove-selected-effects` | keine; entfernt die Effekte aller markierten Objekte, mit `probe` geprüft |
| `duration-effect` | `Index` long, `Duration` float (s); 1,25 s mit `probe` gesetzt und zurückgelesen |
| `copyformat` | keine; liest die Formatierung des ersten markierten Objekts als typisierte UNO-Werte, ohne Dokumentänderung oder Undo-Schritt |
| `pasteformat` | `Result` string (Antwortdatei, von der Engine ergänzt); wendet die gemerkten, für alle Ziele schreibbaren Formateigenschaften im selben Dokument an; Geometrie, Namen, Text und Identität bleiben ausgeschlossen. Alte Werte werden vor dem ersten Schreibzugriff gelesen; ein später Fehler macht alle versuchten Änderungen rückgängig |
| `select-last-shape` | keine; markiert das letzte Objekt der aktuellen Seite direkt über `controller.select`, auch bei hohlen Formen; read-only. Mit `probe` an einem Ring nach Escape und Ereignis 6 geprüft |
| `select-object` | `Id` string; löst die session-gültige ID auf der aktuellen Seite auf und markiert genau dieses Objekt über `controller.select`; read-only und ohne Dirty-Markierung |
| `set-object-visibility` | `Id` string, `Visible` boolean; setzt `Visible` und `Printable` gemeinsam. Präsentationsplatzhalter brauchen zusätzlich eine gespeicherte Hilfsebene `LibreGuiHidden:…`, weil LOK ihren Text sonst weiterzeichnet. Die ursprüngliche Ebene samt Flags steht im Namen; `controller.setCurrentPage` auf derselben Seite aktualisiert den LOK-Layer-Cache |
| `ungroup` | keine; akzeptiert nur eine einzelne `GroupShape`, merkt deren direkte Member samt Dokument und Seite vor `.uno:FormatUngroup` und prüft das Aufheben nach |
| `regroup` | keine; stellt genau die gemerkten Member auf derselben Seite mit einer `ShapeCollection` und `.uno:FormatGroup` wieder her; fremde Auswahl, falsche Seite und veraltete Member sind No-ops |
| `copyanimation` | keine; merkt vollständige Klick-/Gruppen-/Effektzweige der markierten Objekte als tiefe UNO-Klone im selben Dokument, read-only und ohne Undo-Schritt. Gruppen sind dabei flache Ziele: Effekte ihrer Member werden nicht rekursiv mitkopiert |
| `pasteanimation` | `Result` string (Antwortdatei, von der Engine ergänzt); fügt die Klone ein und liest jede neue `Target`-Zuweisung zurück. Eine Quelle darf auf viele Ziele wirken; bei gleicher Anzahl wird in Auswahlreihenfolge zugeordnet, mehrdeutige Fälle bleiben unverändert. Vor dem Anhängen werden alle Klone und Targets geprüft; ein Fehler beim Anhängen entfernt die bereits angehängten Klone wieder |
| `insert-formula` | `Formula` string; optional `X`, `Y`, `Width`, `Height` long in hmm und `Result` string (Antwortdatei). Erzeugt ein echtes Math-OLE und genau einen Undo-Schritt |
| `set-formula` | `Id` string, `Formula` string, `Result` string (Antwortdatei). Ändert Quelle und natürlichen Rahmen des aufgelösten Math-Objekts in genau einem Undo-Schritt |
| `ask-formula` | `File`, optional `Id` string. Antwort: `Found`, `Id`, `Formula`, `CLSID`, `ShapeType`. Ohne `Id` wird genau ein markiertes Math-Objekt gelesen; andernfalls ist das Ergebnis `Found = false` |

Die Referenz nennt achtundzwanzig Befehle. `appear` wird durch den eigenen Regressionstest
`appear_animation_survives_save_and_reopen` in `crates/app/tests/impress_catalog.rs`
gesondert abgedeckt. Format- und Animationsübertragung sind zusätzlich durch echte
Speichern-/Neuöffnen-Tests in `impress_objects.rs` und `impress_catalog.rs` abgedeckt.

Beide `paste…`-Helfer antworten in `Result` mit `{"Changed": boolean}`. `false` bedeutet
einen bestätigten sauberen No-op (etwa leere Auswahl, fremdes Dokument oder abgelehnte
Zuordnung); `true` bedeutet eine Änderung oder einen nicht vollständig rückgängig gemachten
Teilerfolg. Die Engine wartet auf diese separate Antwort und meldet `Reply::HelperMutated`.
Nur `Changed = false` ohne Fehler behandelt die App den Aufruf als sauberes No-op; eine
fehlende oder ungültige Antwort wird konservativ als mögliche Änderung behandelt. Der
Rollback des Format-Helfers ist zusätzlich mit simulierten späten UNO-Schreibfehlern in
`target/impress-format-rollback-unit.log` geprüft; die echten UNO-Abläufe decken die
App-Tests ab.

`Request::PaneData` und `Reply::PaneData` übertragen Gliederung und Objektdaten mit `doc`,
`pane`, `part` und `generation`. Die Engine antwortet mit der tatsächlich aktuellen Folie und
fragt bei einem Wechsel nicht die falsche Seite ab. Die App verwirft überholte Generationen,
fordert eine neueste Antwort mit falscher Folie erneut an und hält Routineaktualisierungen
stabil, damit Klicks nicht zwischen Down und Up verschwinden. Beide Anfragearten nehmen an den
Flush-Barrieren für vorherige Eingaben und initiale Metadaten teil. `impress_panes.rs` prüft
die echten Kürzel, F6 in beide Richtungen, Outline-Navigation, Auswahl ohne Dirty-Flag,
stabile IDs bei Z-Order sowie sichtbare und gespeicherte Hide/Show-Zustände nach dem Neuöffnen.
`objects-probe-9` zeigte zusätzlich im Kachelbild und im sauberen PNG-Export nur noch `Title`:
`First` und `Second` waren ausgeblendet; nach Show waren beide wieder da.

### Math-Formeln, Geometrie und Undo

`insert-formula` erzeugt `com.sun.star.drawing.OLE2Shape`, fügt ihn **zuerst** in die Seite
ein und setzt erst danach die registry-bestätigte Math-CLSID
`078B7ABA-54FC-457F-8551-6147E776A997`. Gelesen und geschrieben wird `shape.Model.Formula`.
Die Erkennung erfolgt über den Dienst `com.sun.star.formula.FormulaProperties`, nicht allein
über die aktuelle CLSID; dadurch funktionieren auch ältere Math-Dokumente. `Result` ist eine
separate Antwortdatei: Anders als `File` macht sie den Aufruf nicht read-only und erhält den
normalen Undo-Kontext. Die App übernimmt das Objekt erst nach nichtleerer ID und exaktem
Quelltext-Rücklesen.

Math meldet seine visuelle Fläche mit `getMapUnit(1) = 9` in **Twips**, die Foliengeometrie
dagegen in hmm. `sync_formula_frame` liest die von Math akzeptierte natürliche Fläche und
rechnet mit `hmm = twips * 2540 / 1440` um. Ein bloßes nachträgliches `shape.Size` streckt die
Formel nicht proportional; eine künstlich vergrößerte Visual Area lässt sie winzig in einem
leeren Rahmen. Die echte `a over b`-Formel hat daher nach Export und erneutem Öffnen den
gemessenen natürlichen Rahmen 178 × 569 Twips bei 2835/2835, nicht die anfänglich angefragte
Größe 8000 × 3000 hmm.

Direktes `page.add()` und das Setzen von `Formula` erzeugen keine native Undo-Aktion. Die
Helper registrieren deshalb eigene `XUndoAction`s: Einfügen gibt das Objekt beim Undo frei und
erzeugt es beim Redo neu; Bearbeiten stellt alten/neuen Quelltext und Rahmen gemeinsam wieder
her. Unter LibreOfficeKit prüft `ViewShell::ImpSidUndo/Redo` die native View-Shell-ID und
würde diese Python-Aktionen ablehnen. Die App ergänzt deshalb **nur für Impress** zentral bei
Tastatur und Menüband die in der SDI deklarierten Argumente:

```text
.uno:Undo {"Undo":{"type":"unsigned short","value":1},"Repair":{"type":"boolean","value":true}}
.uno:Redo {"Redo":{"type":"unsigned short","value":1},"Repair":{"type":"boolean","value":true}}
```

Der normale Dispatch einschließlich Slide-Sorter-Synchronisation bleibt bestehen; Writer wird
nicht verändert. `target/formula-undo-probe-4.log` und die beiden echten Tests in
`impress_formula.rs` belegen Einfügen/Bearbeiten, je einen Undo-/Redo-Schritt, ODP-MathML mit
exaktem `<annotation encoding="StarMath 5.0">…</annotation>`, erneutes Öffnen und Bearbeiten.

**PPTX-Grenze:** Der Export erzeugt natives OMML (`m:oMath`, hier `m:sSup` mit x/y/z) und einen
EMF-Fallback. PowerPoint 16.0 erkennt daraus über COM `TextFrame2.TextRange.MathZones(1,1)`
einen Math-Textbereich (`target/formula-powerpoint-probe.log`). LibreOffice 26.8.4 importiert
dieses AlternateContent dagegen als `CustomShape` (Typ 33), nicht als editierbares Math-OLE.
Ein editierbarer LibreOffice-PPTX-Roundtrip wird daher **nicht** behauptet; der zweite Test in
`impress_formula.rs` sichert Export und diese Grenze getrennt.

### Zwischenablage über LibreOfficeKit

`Document::clipboard(None)` fragt alle Flavors über `getClipboard` ab; eine Liste fragt gezielt
ein MIME ab. Alle zurückgegebenen Arrays, MIME-Strings und Streams werden mit LibreOffices
generischem `freeError` in dessen C-Runtime freigegeben, nicht mit dem Rust-`free`. Binärdaten
bleiben im Engine-Prozess. Vor dem Einfügen wird das gewählte Format erneut gelesen und mit dem
Query-Snapshot verglichen; eine geänderte Zwischenablage wird abgelehnt. Ein Fehler vor
`paste_bytes` bleibt ein sauberer No-op; `attempted = true` markiert dagegen einen Fehler
nach dem eigentlichen Paste-Versuch konservativ als mögliche Änderung.

Bei Impress durchläuft sowohl `Edit::Copy` als auch `.uno:Copy` eine eigene Transaktion:
unbedingter Flush, autoritativ vorherigen `XModifiable`-Stand lesen, Copy-Generation
beginnen, `.uno:Copy`, Flush, alten Stand ohne Undo-Schritt restaurieren, erneut Flush und
Generation beenden. Bereits beim Entry in den LibreOffice-Callback erhält jedes Ereignis
diese Generation. Die Engine verwirft dadurch **nur** copy-markierte `ModifiedStatus`-Meldungen,
auch wenn sie erst spät in der Queue ankommen; alle anderen Ereignisse und Status bleiben
unverändert. `Reply::CopyFinished` enthält den vorherigen Stand, Dispatch- und Fehlerstatus.
Die App führt offene Copies mit Seriennummern in FIFO-Reihenfolge und überschreibt weder
neuere Edits noch unabhängige Modified-Meldungen. `Copied` wird nur nach erfolgreichem
Dispatch ausgegeben. Eigene Text-/Objekt-Clipboard-Matcher werden beim Impress-Copy invalidiert;
natives Paste ist während offener Copies oder ungeklärter Dispatch-Fehler gesperrt und wird
explizit als Text ausgeführt. Eine batch-lokale Sperre gilt auch für Copy→Paste im selben Frame.
Ein späterer FIFO-Erfolg löst frühere Unsicherheit auf; Reset invalidiert offene oder
unaufgelöste Matcher, bevor deren Generationsdaten gelöscht werden. `Edit::Duplicate(area)`
führt Copy und nur bei Erfolg Paste, Flush, `.uno:TransformDialog` mit Positionsargumenten
und einen weiteren Flush **in derselben Engine-Transaktion** aus. DuplicateObject und
Ctrl-Drag verwenden diesen atomaren Pfad; Save, Folienwechsel und andere Requests können
Paste oder Position nicht dazwischen schieben oder nach einem Fehler ausführen. `Cut` und
der Writer-Copy-Pfad bleiben außerhalb dieser Transaktion. Unter Windows belegen
`target/duplicate-atomic-windows-units.log` (Workspace-Check, App 154/154, Engine 14/14 und
Clippy), `target/copy-clipboard-invalidation-windows-units.log` (`lok` 6/6) und
`target/duplicate-atomic-windows-real.log` (DuplicateObject und Ctrl-Drag je 1/1) die
Statusfilterung, Fehler- und Resetfälle, Same-Frame-Sperre, atomare Duplizierung mit
anschließendem Save, den zuvor roten Stale-Clipboard-Fall und eine echte Eingabe
unmittelbar nach Copy.

| Angebot im eigenen Dialog | MIME | Probe und Integration |
|---|---|---|
| Native Zeichnung | `application/x-openoffice-drawing;windows_formatname="Drawing Format"` | neue Form Typ 33 mit erhaltenem Rahmen |
| PNG-Bild | `image/png` | neues Bild Typ 22 |
| Rich Text (RTF) | `text/rtf` | neues Textobjekt, Fettdruck bleibt nachweisbar |
| Unformatierter Text | `text/plain;charset=utf-8` | neues Textobjekt ohne zusätzlichen Bold-Style |

`application/x-openoffice-embed-source-xml` blieb im Probe ohne Dokumentänderung und wird daher
nicht angeboten. Der echte App-Test deckt native Form, PNG, RTF, Plain Text, Undo, Cancel und
eine zwischen Query und OK geänderte Zwischenablage ab.

## 12. Übergänge

Aus LibreOffices eigener Liste gelesen. Richtung ist `true`, außer wo genannt.

| Name (de / en) | Typ | Untertyp | | Name (de / en) | Typ | Untertyp |
|---|---|---|---|---|---|---|
| Ohne / None | 0 | 0 | | Bedecken / Cover | 36 | 99 |
| Verblassen / Fade | 37 | 101 | | Auflösen / Dissolve | 40 | 0 |
| Schwarz / Through black | 37 | 104 | | Schachbrett / Checkerboard | 39 | 108 |
| Schieben / Push (von rechts) | 35 | 99 | | Zufällige Balken / Random bars | 38 | 13 |
| Schieben nach oben / Push up | 35 | 100 | | Jalousie / Blinds | 41 | 13 |
| Wischen / Wipe | 1 | 1 | | Uhr / Clock | 23 | 107 |
| Schnitt / Cut | 1 | 104 | | Form / Shape (Kreis) | 17 | 27 |
| Teilen / Split | 4 | 13 | | Kasten / Box | 12 | 25 |
| Aufdecken / Uncover (Richtung **false**) | 36 | 99 | | Kamm / Comb | 35 | 110 |

Bei „Schwarz“ zusätzlich `TransitionFadeColor` 0.

## 13. Fallen

| Falle | Folge | Abhilfe |
|---|---|---|
| Zwei Prozesse öffnen dieselbe Datei | zweites Dokument schreibgeschützt; Befehle wirken nicht | jeder Test nimmt eine eigene Kopie und ein eigenes Profil |
| `moveSelectedParts` mit Ziel ≥ Folienzahl | Prozess endet ohne Meldung mit Code 0 | `move_selected_parts` begrenzt den Wert |
| `.uno:SetBullet` mit Nummer | Prozess endet ohne Meldung | nicht senden |
| UNO-Methode in Python schlägt fehl (`getByIndex` auf leerer Seite) | Prozess kann trotz `try` enden | vorher `Count` oder `hasByName` prüfen |
| `Office::drop` auf dem Fenster-Thread | Programm endet nie | dort kein `ui_thread::run` |
| Dialogbefehl gesendet (`.uno:SaveAs`, `.uno:HeaderAndFooter`, `.uno:Position` …) | unsichtbares Fenster | eigenen Dialog bauen |
| `HideSlide` | kein Ereignis | Prüfung in der Engine-Schleife, ist eingebaut |
| Foliennamen („Folie 1“, „Slide 1“) | hängen von LibreOffices Sprache ab | eigene Nummer anzeigen |
| `///` im Makro `class!` | kompiliert nicht | dort nur `//` |
| Kommentare | Impress liefert ein Objekt, bei Kommentaren aus Writer eine Liste | Aufgabe 4.11 |
| Zeichnen über 8192 Pixel | Abbruch | Kacheln benutzen |
