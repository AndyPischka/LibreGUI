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
| `ChangeCaseToUpper`, `ChangeCaseToTitleCase`, `ChangeCaseRotateCase` | **nein** | ja (die ersten zwei geprüft) |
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

`type`: 1 Gruppe, 16 Text, 20 Titel, 22 Bild, 33 Form, 35 Tabelle.
Kontexte: `DrawPage` nichts markiert, `Draw` Form, `DrawText` Text in einer Form,
`TextObject` Textplatzhalter, `Graphic`, `Table`, `MultiObject`, `MasterPage`, `NotesPage`,
`default`.

## 10. Ansichten

| Ansicht | hin | zurück | `edit_mode()` |
|---|---|---|---|
| Folienmaster | `.uno:SlideMasterPage` | `.uno:CloseMasterView` | 1 |
| Notizenseite (12241 × 15841 Twips) | `.uno:NotesMode` | `.uno:NormalMultiPaneGUI` | 2 |

In beiden zeichnet nur `paint_tile`, nicht `paint_part_tile`; `slides::paint` beachtet das.

## 11. Hilfsbefehle `libregui:`

Stehen in `crates/engine-host/helper/pythonpath/libregui_slides.py`. `All` boolean wirkt
auf alle Folien, sonst auf die aktuelle. Fragen (mit `File`) schreiben JSON in diese Datei.

| Befehl | Argumente |
|---|---|
| `ask-slide` | `File`. Antwort: alle Felder von `set-slide`, dazu `Layout`, `Visible`, `Notes`, `Background` (-1 = keiner), `Effects` |
| `set-slide` | `TransitionType`, `TransitionSubtype`, `TransitionFadeColor` long; `TransitionDirection` boolean; `TransitionDuration` float (s); `Change` long (0 Klick, 1 automatisch); `Duration` long (s); `IsFooterVisible`, `IsPageNumberVisible`, `IsDateTimeVisible`, `IsDateTimeFixed` boolean; `FooterText`, `DateTimeText` string; `All` |
| `slide-background` | `Color` long oder -1; `All` |
| `slide-notes` | `Text` string |
| `slide-picture` | `File`; `Slide`, `Width`, `Height` long; `Url` string (Ziel-PNG). 1920 × 1080 dauert etwa 0,1 s; leere Platzhalter fehlen wie gewünscht |
| `animate` | `Effect` string `appear`, `fade`, `wipe`; `Duration` float |
| `order-effect` | `Index` long, `Earlier` boolean |
| `remove-effect` | `Index` long |

Einzeln ausgeführt wurden alle acht. Bei `slide-background` ist `All`, bei `animate` ist
der Wert `appear` ungeprüft.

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
