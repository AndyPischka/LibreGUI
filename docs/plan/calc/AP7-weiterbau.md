# AP7: Weiterbau

## Eine eigene Karte schreiben

Nimm [K02](karten/K02-zellen-einfuegen-und-loeschen-mit-versch.md) als Muster und gehe so vor:

1. **Vorbild lesen:** Beschriftung und Zugriffstaste stehen in
   [docs/spec/excel-ui](../../spec/excel-ui/README.md).
2. **Weg wählen**, in dieser Reihenfolge:

   | Fall | Eintrag in `commands.rs` |
   |---|---|
   | LibreOffice hat einen Befehl ohne Dialog | `c("id", Uno(".uno:Name")),` |
   | derselbe mit Argumenten | `c("id", UnoWith(".uno:Name", r#"{…}"#)),` |
   | es geht nur über die UNO-Schnittstelle | `c("id", Ask("funktion", r#"{…}"#)),` und die Funktion in `libregui_calc.py` |
   | der Mensch muss etwas eingeben | `c("id", Dialog(&forms::NAME)),` und ein Formular in `forms.rs` |

3. **Platz im Menüband** in `ribbon.rs`, bei Bedarf ein Symbol in `icon()`.
4. **Texte** in beiden Sprachdateien. Der Schlüssel ist die Id des Befehls.
5. **Test** in `tests/cards.rs`, der das Ergebnis liest: mit `expect` eine Zelle oder
   mit `saved` die gespeicherte Datei.

Regeln für Python-Funktionen: Sie heißen `name(document, controller, arguments)`,
geben ein `dict` oder nichts zurück und melden Fehler mit `raise ValueError("…")`.
Ändert eine Funktion nichts, gehört ihr Name in `READS`.

## Geprüfte Befehle

Diese Befehle liefen in LibreOffice 26.8.4 ohne Dialog, ohne Hänger und ohne
Fehlermeldung. Ob sie das Richtige bewirken, muss der Test der Karte zeigen.

| Id | UNO-Befehl | de | en | Register |
|---|---|---|---|---|
| `align-justify` | `.uno:CommonAlignJustified` | Blocksatz | Justify | Start |
| `clear-direct` | `.uno:ResetAttributes` | Direkte Formatierung löschen | Clear Direct Formatting | Start |
| `outline-auto` | `.uno:AutoOutline` | AutoGliederung | Auto Outline | Daten |
| `outline-clear` | `.uno:ClearOutline` | Gliederung entfernen | Clear Outline | Daten |
| `detail-show` | `.uno:ShowDetail` | Detail anzeigen | Show Detail | Daten |
| `detail-hide` | `.uno:HideDetail` | Detail ausblenden | Hide Detail | Daten |
| `filter-remove` | `.uno:DataFilterRemoveFilter` | Filter löschen | Clear Filter | Daten |
| `notes-show` | `.uno:ShowAllNotes` | Alle Notizen anzeigen | Show All Notes | Überprüfen |
| `notes-hide` | `.uno:HideAllNotes` | Alle Notizen ausblenden | Hide All Notes | Überprüfen |
| `date-now` | `.uno:InsertCurrentDate` | Heutiges Datum | Current Date | (nur Taste Strg+.) |
| `time-now` | `.uno:InsertCurrentTime` | Aktuelle Uhrzeit | Current Time | (nur Taste) |
| `calculate-auto` | `.uno:AutomaticCalculation` | Automatisch berechnen | Calculate Automatically | Formeln |
| `check-errors` | `.uno:ShowErrors` | Spur zum Fehler | Trace Error | Formeln |
| `select-row` | `.uno:SelectRow` | Zeile auswählen | Select Row | (nur Taste) |
| `select-column` | `.uno:SelectColumn` | Spalte auswählen | Select Column | (nur Taste) |
| `values-highlight` | `.uno:ViewValueHighlighting` | Werte hervorheben | Value Highlighting | Ansicht |

**Nicht verwenden:**

| Befehl | Was geschieht |
|---|---|
| `Delete`, `DeleteCell`, `InsertCell`, `SelectTables`, `Protect`, `ToggleRelative` | öffnet einen Dialog; die Engine schließt ihn, nichts geschieht |
| `InsertObjectChart`, `FormatCellDialog` und alles, was in LibreOffice auf „…“ endet | öffnet einen Dialog, kann hängen |
| `DataReApply`, `FillMode`, `ShowFormulas`, `NameTextWrap`, `ToggleAutoFilter`, `HardRecalc` | gibt es nicht |
| `Move` mit `Copy` | bringt die Reihenfolge der Blätter durcheinander; nimm `sheet_move` |

Fertige, einzeln getestete Python-Funktionen ohne Karte: `sheet_color`
(Registerfarbe), `freeze` (beliebig fixieren), `chart` mit `"Stacked": true` und
`"Title": "…"` (gestapelt, mit Titel).

## Was noch fehlt

Hierfür gibt es **keinen fertigen Code**. Diese Punkte brauchen Entwurfsarbeit und
sind eher etwas für ein größeres Modell oder einen Menschen.

| Thema | Ausgangspunkt |
|---|---|
| Eigene Symbole für Calc | `icon()` in `ribbon.rs` leiht Symbole von Writer. `tools/glyphs.py` um Namen erweitern; es braucht `FluentSystemIcons-Regular.json` von Microsoft. |
| Zugriffstasten mit Alt | `crates/app/src/keytips.rs` kennt nur die Befehle von Writer. Die Alt-Folgen stehen in der Excel-Spezifikation. |
| Funktionsvorschläge beim Tippen | LibreOffice meldet sie über Rückruf 47 und 71 als JSON; die Engine verwirft sie bisher. |
| Farbige Bezüge beim Bearbeiten einer Formel | Rückruf 45, JSON mit Rechteck und Farbe |
| Bilder und Diagramme anfassen, Kontextregister „Diagramm“ | Rückruf für die grafische Auswahl; Writer behandelt sie in `crates/app/src/view.rs` |
| Gliederungsknöpfe neben den Köpfen | Die Geometriedaten enthalten die Gruppen; `axis` in `engine-host/src/calc.rs` liest sie noch nicht. |
| Registerfarbe anzeigen | Feld in `protocol::Sheet` und in `sheet_tabs` |
| Namens-Manager und Regel-Manager als Liste | `names` liefert alle Namen |
| Auswahlliste an Pivot-Tabellen | Klicks werden dort abgefangen, siehe `pivots` in `grid.rs` |
| Seitenansicht und Drucken | Umweg wie bei Writer: PDF erzeugen und öffnen |
| Solver, Szenarien, Datentabelle, Power Query, Makros, Datenschnitte | nicht Teil dieses Plans |
