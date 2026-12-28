# Spezifikation: Writer-Oberfläche nach dem Vorbild von Microsoft Word

Status: Entwurf, 2026-12-27. Umsetzung: [Umsetzungsplan](../plan/writer-gui.md).

## 1. Ziel

Wer täglich mit Word arbeitet, soll in LibreGUI ohne Einarbeitung weiterarbeiten
können: Befehle liegen dort, wo die Hand sie erwartet, heißen wie gewohnt und
reagieren auf dieselben Tasten.

**Maßstab ist Word für Windows (Microsoft 365) in der jeweiligen Sprache,
zunächst Deutsch und Englisch.** Weicht etwas ab,
gilt diese Rangfolge:

1. Gleiche Tastenkombination und gleiches Verhalten beim Schreiben
2. Gleicher Ort (Registerkarte und Gruppe)
3. Gleiche Bezeichnung
4. Ähnliches Aussehen

### Nicht-Ziele

- Pixelgenaue Kopie. Symbole, Farben und Name sind eigene; Microsoft-Symbole und
  -Marken werden nicht verwendet. Vor einer Veröffentlichung ist die Nähe zur
  Word-Oberfläche rechtlich zu prüfen.
- Calc und Impress.
- Copilot, gemeinsames Bearbeiten, OneDrive, VBA-Makros, SmartArt-Bearbeitung,
  Übersetzer, Diktat, Freihandzeichnen.

## 2. Woran wir den Erfolg messen

Fünf Personen, die Word regelmäßig nutzen, erhalten keine Einweisung.

| Kriterium | Ziel |
|---|---|
| Standardaufgaben (Liste unten) ohne Hilfe gelöst | mindestens 90 % |
| Richtige Registerkarte beim ersten Versuch | mindestens 80 % |
| Zeit gegenüber Word | höchstens 1,25-fach |
| Taste bis sichtbares Zeichen | höchstens 50 ms (95 %) |

Standardaufgaben: Brief schreiben und speichern und als `.docx` weitergeben · Überschriften
zuweisen und Inhaltsverzeichnis einfügen · Tabelle anlegen, Zeile ergänzen · Bild
einfügen, Text umfließen lassen · Seitenzahl in die Fußzeile · Text suchen und
ersetzen · Seite auf Querformat · Änderungen verfolgen, annehmen, ablehnen ·
Kommentar einfügen · als PDF exportieren.

## 3. Fensteraufbau

```text
┌──────────────────────────────────────────────────────────────────────┐
│ [Speichern][↶][↷]   Bericht.odt – Gespeichert    [Suchen Alt+Q]  _ □ x│ Titelleiste
├──────────────────────────────────────────────────────────────────────┤
│ Datei Start Einfügen Entwurf Layout Referenzen Sendungen Überprüfen   │ Register
│ Ansicht Hilfe                     (Tabellenentwurf, Tabellenlayout …) │
├──────────────────────────────────────────────────────────────────────┤
│ Zwischenablage │ Schriftart │ Absatz │ Formatvorlagen │ Bearbeiten    │ Menüband
├───────────┬──────────────────────────────────────────────┬───────────┤
│ Navigation│  ┌ Lineal ─────────────────────────────┐     │ Aufgaben- │
│ (Strg+F)  │  │ Seite                               │     │ bereich / │
│           │  │                                     │     │ Kommentare│
├───────────┴──────────────────────────────────────────────┴───────────┤
│ Seite 2 von 5 │ 1.204 Wörter │ Deutsch        Ansichten  − ──●── + 100 %│ Statusleiste
└──────────────────────────────────────────────────────────────────────┘
```

- **Titelleiste:** Schnellzugriff links (Speichern, Rückgängig, Wiederholen;
  anpassbar), Dokumentname mit Speicherstatus, Suchfeld für Befehle.
- **Menüband:** bei wenig Breite werden Gruppen erst kompakter, dann zu einem
  Knopf mit Ausklappfläche. Strg+F1 oder Doppelklick auf ein Register blendet es
  ein und aus.
- **Statusleiste:** Klick auf die Seitenzahl öffnet die Navigation, auf die
  Wortzahl den Zähldialog, auf die Sprache die Sprachwahl.
- **Darstellung:** heller Stil als Standard, dunkler Stil wählbar. Die Seite liegt
  auf grauem Grund.

## 4. Menüband

Priorität: **P1** = nötig für die Standardaufgaben, **P2** = häufig genutzt,
**P3** = später. Alle `.uno:`-Namen sind in LibreOffice 26.8.4.1 definiert. Dass
sie auch über LibreOfficeKit wie gewünscht wirken, wird je Befehl getestet.

### Datei (Vollbildansicht wie in Word)

| Eintrag | Umsetzung | Prio |
|---|---|---|
| Neu | leeres Dokument; Vorlagen später | P1 |
| Öffnen, zuletzt verwendet | eigene Liste und Dateidialog | P1 |
| Speichern, Speichern unter | LOK `saveAs`, Standardformat `.odt`, `.docx` wählbar | P1 |
| Exportieren als PDF | LOK `saveAs` mit `pdf` | P1 |
| Drucken mit Vorschau | PDF erzeugen, an das System übergeben | P2 |
| Informationen | `.uno:SetDocumentProperties` | P3 |
| Optionen | eigene Seite, nur unsere Einstellungen | P2 |

### Start

| Gruppe | Befehle | Prio |
|---|---|---|
| Zwischenablage | `.uno:Paste`, `.uno:PasteUnformatted`, `.uno:Cut`, `.uno:Copy` | P1 |
| | `.uno:FormatPaintbrush`, `.uno:PasteSpecial` | P2 |
| Schriftart | `.uno:CharFontName`, `.uno:FontHeight`, `.uno:Grow`, `.uno:Shrink`, `.uno:Bold`, `.uno:Italic`, `.uno:Underline`, `.uno:Strikeout`, `.uno:Color`, `.uno:CharBackColor`, `.uno:ResetAttributes` | P1 |
| | `.uno:SubScript`, `.uno:SuperScript`, `.uno:ChangeCaseToUpper`, `.uno:ChangeCaseToLower`, `.uno:ChangeCaseToTitleCase` | P2 |
| Absatz | `.uno:DefaultBullet`, `.uno:DefaultNumbering`, `.uno:IncrementIndent`, `.uno:DecrementIndent`, `.uno:LeftPara`, `.uno:CenterPara`, `.uno:RightPara`, `.uno:JustifyPara`, `.uno:SpacePara1`, `.uno:SpacePara15`, `.uno:SpacePara2`, `.uno:ControlCodes` | P1 |
| | `.uno:SetOutline`, `.uno:BackgroundColor`, `.uno:BorderDialog`, `.uno:SortDialog` | P2 |
| Formatvorlagen | Galerie mit Vorschau über `.uno:StyleApply` | P1 |
| | `.uno:StyleNewByExample`, `.uno:StyleUpdateByExample`, `.uno:EditStyle` | P2 |
| Bearbeiten | Suchen (Navigationsbereich), Ersetzen, `.uno:SelectAll` | P1 |

Der kleine Pfeil rechts unten in einer Gruppe öffnet wie in Word den
ausführlichen Dialog (Schriftart, Absatz).

### Einfügen

| Gruppe | Befehle | Prio |
|---|---|---|
| Seiten | `.uno:InsertPagebreak` | P1 |
| Tabellen | Raster zum Aufziehen mit `.uno:InsertTable` | P1 |
| | `.uno:ConvertTextToTable` | P3 |
| Illustrationen | `.uno:InsertGraphic` | P1 |
| | `.uno:BasicShapes`, `.uno:InsertObjectChart` | P3 |
| Links | `.uno:HyperlinkDialog` | P1 |
| | `.uno:InsertBookmark`, `.uno:InsertReferenceField` | P2 |
| Kommentare | `.uno:InsertAnnotation` | P1 |
| Kopf- und Fußzeile | `.uno:InsertPageHeader`, `.uno:InsertPageFooter`, `.uno:InsertPageNumberField` | P1 |
| Text | `.uno:InsertFrame`, `.uno:InsertDateField`, `.uno:FormatDropcap`, `.uno:FontworkGalleryFloater` | P3 |
| Symbole | `.uno:InsertSymbol`, `.uno:InsertObjectStarMath` | P2 |

### Entwurf und Layout

| Gruppe | Befehle | Prio |
|---|---|---|
| Entwurf: Designs | `.uno:ThemeDialog` | P3 |
| Entwurf: Seitenhintergrund | `.uno:Watermark` | P2 |
| Layout: Seite einrichten | `.uno:PageMargin`, `.uno:Orientation`, `.uno:AttributePageSize` | P1 |
| | `.uno:FormatColumns`, `.uno:InsertBreak`, `.uno:Hyphenate`, `.uno:LineNumberingDialog` | P2 |
| Layout: Absatz | `.uno:ParaspaceIncrease`, `.uno:ParaspaceDecrease`, Eingabefelder für Einzug und Abstand | P2 |

### Referenzen und Sendungen

| Gruppe | Befehle | Prio |
|---|---|---|
| Inhaltsverzeichnis | `.uno:InsertMultiIndex`, `.uno:UpdateCurIndex`, `.uno:UpdateAllIndexes` | P1 |
| Fußnoten | `.uno:InsertFootnote`, `.uno:InsertEndnote` | P1 |
| Beschriftungen | `.uno:InsertCaptionDialog` | P2 |
| Zitate, Index | `.uno:InsertAuthoritiesEntry`, `.uno:InsertIndexesEntry` | P3 |
| Sendungen: Seriendruck | `.uno:MailMergeWizard` | P3 |

### Überprüfen

| Gruppe | Befehle | Prio |
|---|---|---|
| Rechtschreibung | `.uno:SpellOnline`, Vorschläge im Kontextmenü | P1 |
| | `.uno:SpellingAndGrammarDialog`, `.uno:ThesaurusDialog`, `.uno:WordCountDialog` | P2 |
| Barrierefreiheit | `.uno:AccessibilityCheck` | P3 |
| Kommentare | `.uno:InsertAnnotation`, `.uno:ReplyComment`, `.uno:ResolveComment`, `.uno:DeleteComment` | P1 |
| Nachverfolgung | `.uno:TrackChanges`, `.uno:ShowTrackedChanges` | P1 |
| Änderungen | `.uno:AcceptTrackedChangeToNext`, `.uno:RejectTrackedChangeToNext`, `.uno:NextTrackedChange`, `.uno:PreviousTrackedChange`, `.uno:AcceptAllTrackedChanges`, `.uno:RejectAllTrackedChanges` | P1 |
| Vergleichen | `.uno:CompareDocuments` | P3 |

### Ansicht

| Gruppe | Umsetzung | Prio |
|---|---|---|
| Ansichten | Seitenlayout; `.uno:BrowseView` als Weblayout | P2 |
| Anzeigen | `.uno:Ruler` (eigenes Lineal), Navigationsbereich, `.uno:GridVisible` | P2 |
| Zoom | im Viewer vorhanden: Stufen, 100 %, Seitenbreite | P1 |

### Register, die nur bei Bedarf erscheinen

| Auslöser | Register | Befehle | Prio |
|---|---|---|---|
| Cursor in Tabelle | Tabellenlayout | `.uno:InsertRowsBefore`, `.uno:InsertRowsAfter`, `.uno:InsertColumnsBefore`, `.uno:InsertColumnsAfter`, `.uno:DeleteRows`, `.uno:DeleteColumns`, `.uno:DeleteTable` | P1 |
| | | `.uno:MergeCells`, `.uno:SplitCell`, `.uno:SplitTable`, `.uno:DistributeRows`, `.uno:DistributeColumns`, `.uno:HeadingRowsRepeat`, `.uno:ConvertTableToText` | P2 |
| | Tabellenentwurf | `.uno:AutoFormat`, `.uno:TableDialog` | P2 |
| Bild markiert | Bildformat | `.uno:WrapOff`, `.uno:WrapOn`, `.uno:WrapThrough`, Größe | P1 |
| Cursor in Kopf-/Fußzeile | Kopf- und Fußzeile | Seitenzahl, Datum, schließen | P2 |

Auslöser ist die LOK-Rückmeldung `CONTEXT_CHANGED`. Wie in Word erscheint das
Register, ohne den Nutzer dorthin umzuschalten.

## 5. Tastatur

P1 sind folgende Kombinationen. Die deutsche Belegung ist am installierten
deutschen Word 16 ausgelesen (`tools/word-probe.ps1 -Mode survey`):

| Bereich | Tasten |
|---|---|
| Datei | Strg+N, Strg+O, Strg+S, Strg+W, Strg+P |
| Bearbeiten | Strg+Z, Strg+Y, Strg+X, Strg+C, Strg+V, Strg+A |
| Format übertragen | Strg+Umschalt+C kopieren, Strg+Umschalt+V anwenden |
| Zeichen | Strg+Umschalt+F Fett, Strg+Umschalt+K Kursiv, Strg+Umschalt+U Unterstrichen, Strg+D Schriftart-Dialog, Strg+9 größer, Strg+8 kleiner |
| Suchen | Strg+F Navigationsbereich, Strg+H Ersetzen, Strg+G Gehe zu |
| Absatz | Strg+L links, Strg+E zentriert, Strg+R rechts, Strg+B Blocksatz; Strg+1, Strg+5, Strg+2 Zeilenabstand |
| Vorlagen | Strg+Umschalt+N Standard, Strg+Umschalt+L Aufzählung |
| Einfügen | Strg+Eingabe Seitenumbruch, Strg+K Link, Strg+Alt+K Kommentar, Strg+Alt+F Fußnote |
| Überprüfen | Strg+Umschalt+E Änderungen verfolgen |
| Navigation | Strg+Pfeile, Strg+Pos1/Ende, Umschalt erweitert die Auswahl |

**Noch offen:** Strg+Alt+1 bis 3 für Überschriften, Strg+Eingabe, die
Navigationstasten und die Zugriffstasten (Alt-Buchstaben) hat die Abfrage nicht
erfasst. Die englische Belegung ließ sich mangels englischem Word nicht auslesen.

Regeln:

- Die Belegung steht in einer Datei je Sprache und ist änderbar, denn deutsches
  und englisches Word unterscheiden sich, auch bei den Zugriffstasten.
- Die Tabelle oben zeigt die deutsche Belegung; die englische folgt Microsofts
  englischer Liste und wird am englischen Word abgeglichen, sobald eines vorliegt.
- **AltGr ist nicht Strg+Alt.** AltGr+Q, E und M müssen auf deutschen Tastaturen
  @, € und µ schreiben und dürfen keinen Befehl auslösen.
- Alt oder F10 blendet Zugriffstasten über dem Menüband ein (P2). Unter macOS nur
  F10, weil die Wahltaste dort Zeichen wie @ schreibt.
- macOS verwendet Cmd statt Strg.

## 6. Verhalten im Dokument

- **Mausrad, Doppel- und Dreifachklick, Ziehen** markieren und blättern wie in Word.
- **Minisymbolleiste** über einer Markierung: Schriftart, Größe, Fett, Kursiv,
  Farbe, Formatvorlage (P2).
- **Kontextmenü** aus der LOK-Rückmeldung `CONTEXT_MENU`: Rechtschreibvorschläge
  oben, dann Ausschneiden, Kopieren, Einfügeoptionen (P1).
- **Rückgängig** arbeitet mit dem Verlauf von LibreOffice.
- **Kommentare** stehen als Sprechblasen rechts neben der Seite.
- **Emoji, Tottasten und Eingabemethoden** müssen funktionieren. Emoji scheitern
  derzeit über Tastaturereignisse.

## 7. Dateien

- **`.odt` ist das Standardformat für neue Dokumente.** Das ist eine bewusste
  Abweichung von Word. In den Optionen lässt sich `.docx` als Standard wählen.
- Eine geöffnete `.docx` bleibt beim Speichern eine `.docx`, ohne Nachfrage.
- „Speichern unter“ zeigt `.odt` und `.docx` nebeneinander. Die Befehlssuche
  findet „Word-Dokument“ und führt zum Speichern als `.docx`.
- Kann etwas nicht verlustfrei gespeichert werden und ist das erkennbar, erscheint
  ein unaufdringlicher Hinweis statt eines Dialogs.
- Neue Dokumente beginnen mit Rändern, Schriftgröße, Zeilenabstand und Vorlagen
  wie in Word. Die Werte werden an einem leeren Word-Dokument abgelesen.
- **Schriften:** Aptos und Calibri liefern wir nicht mit. Fehlt eine Schrift, nennt
  LibreGUI die Ersatzschrift. Abweichende Umbrüche sind dann möglich.
- Schließen mit ungespeicherten Änderungen fragt: Speichern, Nicht speichern,
  Abbrechen.
- Regelmäßige Sicherungskopien; nach einem Absturz der Engine wird die letzte
  angeboten. Die GUI bleibt dabei offen.

## 8. Dialoge

Die LOK-Header von 26.8.4.1 enthalten keine Rückmeldung mit Dialogbeschreibungen.
Es bleiben zwei Wege:

| Weg | Einsatz |
|---|---|
| **Eigener Dialog** in `egui`, der UNO-Befehle mit Parametern sendet | Alles in P1: Suchen/Ersetzen, Link, Schriftart, Absatz, Tabelle, Seitenränder |
| **Eingebetteter LibreOffice-Dialog** als Bild (`WINDOW`-Rückmeldung, `paintWindow`, `postWindowMouseEvent`) | Seltene Dialoge in P2 und P3 |

Eingebettete Dialoge sehen fremd aus und sind für Hilfstechnik nicht zugänglich.
Sie sind eine Übergangslösung.

## 9. Hilfe beim Umstieg

- **Befehlssuche (Alt+Q)** findet Word-Begriffe und Synonyme, zeigt den Ort im
  Menüband und führt den Befehl aus (P1). Ein Treffer, den es bei uns nicht gibt,
  sagt das und nennt eine Alternative.
- Hinweise beim Überfahren: Name, Tastenkombination, ein Satz Erklärung.
- Keine Einführungstour und kein Assistent beim ersten Start.

## 10. Mehrsprachigkeit

- **Deutsch und Englisch entstehen immer gemeinsam.** Eine Funktion ist erst
  fertig, wenn beide Sprachen vollständig sind. Ein Test erzwingt gleiche Schlüssel.
- Alle sichtbaren Texte stehen in Fluent-Dateien (`crates/app/locales/`), auch
  Tastennamen (Strg/Ctrl), Suchbegriffe und Fehlermeldungen.
- Die Oberfläche folgt der Systemsprache, sonst Englisch; in den Optionen änderbar.
- **Oberflächensprache und Dokumentsprache sind getrennt.** Letztere steuert
  Rechtschreibung und Silbentrennung.
- Bezeichnungen folgen dem jeweiligen Word (Start/Home, Referenzen/References).
- Zahlen, Datum und Maßeinheiten (cm/Zoll) richten sich nach der Region.
- Vorlagennamen von LibreOffice werden übersetzt angezeigt, intern aber mit ihrem
  festen Namen angesprochen.
- Layouts vertragen 40 % längere Texte. Weitere Sprachen brauchen nur neue Dateien.
  Für Sprachen von rechts nach links ist `egui` vorher zu prüfen.

## 11. Barrierefreiheit

- Jede Funktion ist per Tastatur erreichbar, der Fokus sichtbar.
- Menüband und eigene Dialoge sind über AccessKit für Screenreader lesbar. Der
  Dokumentinhalt folgt in P3 über die `A11Y`-Rückmeldungen von LOK.
- Kontrast nach WCAG 2.2 AA; Bedienung bei 200 % Skalierung.

## 12. Entscheidungen

| Frage | Stand |
|---|---|
| Klassischer oder heutiger Word-Stil? | Vorschlag: heutiger Stil, klassisches Menüband (dreizeilig) |
| Standardformat? | Entschieden: `.odt`, `.docx` wählbar |
| Sprachen? | Entschieden: Deutsch und Englisch von Anfang an |
| Reicht `egui` für das Menüband? | Offen: im Prototyp entscheiden, siehe Umsetzungsplan |
