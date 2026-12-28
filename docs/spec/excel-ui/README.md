# Referenz: Oberfläche von Microsoft Excel für Windows

Nachschlagewerk für LibreGUI. Beschrieben ist, **wie Excel aussieht und sich
bedient**, mit dem Ziel Microsoft 365. Was LibreGUI davon übernimmt, steht nicht
hier, sondern gehört in eine eigene Spezifikation.

## Kapitel

| Datei | Inhalt | Herkunft |
|---|---|---|
| [01-fenster.md](01-fenster.md) | Fensteraufbau, Bearbeitungsleiste, Raster, Blattregister, Statusleiste, Datei-Menü | Fachwissen |
| [02-menueband-start-einfuegen.md](02-menueband-start-einfuegen.md) | Register Start, Einfügen | gemessen |
| [03-menueband-weitere.md](03-menueband-weitere.md) | Seitenlayout, Formeln, Daten, Überprüfen, Ansicht, Hilfe | gemessen |
| [04-kontextregister.md](04-kontextregister.md) | Tabelle, Diagramm, PivotTable, Form, Bild u. a. | gemessen |
| [05-dialoge-zellen.md](05-dialoge-zellen.md) | Zellen formatieren, Suchen, Einfügen, Formatregeln … | gemessen |
| [06-dialoge-daten-formeln.md](06-dialoge-daten-formeln.md) | Sortieren, Datenüberprüfung, Namen, Funktionen … | gemessen |
| [07-dialoge-einfuegen-seite-sonstige.md](07-dialoge-einfuegen-seite-sonstige.md) | Diagramm, PivotTable, Seite einrichten, Schutz, Makros … | gemessen |
| [08-optionen.md](08-optionen.md) | alle Seiten der Excel-Optionen | gemessen |
| [09-kontextmenues.md](09-kontextmenues.md) | Kontextmenüs | gemessen |
| [10-tastatur-verhalten.md](10-tastatur-verhalten.md) | Tastenkürzel, Maus, Eingabemodi, Fehlerwerte, Grenzwerte | Microsoft Support, Fachwissen |
| [11-microsoft-365.md](11-microsoft-365.md) | was Microsoft 365 gegenüber dem gemessenen Stand zusätzlich hat | Microsoft, Fachwissen |

## Herkunft und Verlässlichkeit

- **Gemessen:** am 27.12.2026 aus dem installierten Excel (Version 16.0, Build
  14334, Oberfläche de-DE) ausgelesen: Menüband über UI Automation, klassische
  Dialoge über MSAA, Kontextmenüs über das Objektmodell. Beschriftungen und
  Zugriffstasten sind damit wörtlich.
  Die Messskripte liegen in [tools/excel-probe](../../../tools/excel-probe/README.md).
- **Microsoft:** von Seiten von Microsoft übernommen, Link steht dabei.
- **Fachwissen:** ohne Nachmessung aufgeschrieben. Vor einer Entscheidung, die
  davon abhängt, am Programm prüfen.

**Build 14334 ist nicht der aktuelle Stand von Microsoft 365.** Neuere
Funktionen und das neuere Aussehen fehlen in den gemessenen Kapiteln; sie stehen
in [11-microsoft-365.md](11-microsoft-365.md).

## Lücken

„Vollständig“ ist diese Referenz nicht in jedem Punkt:

- Englische Beschriftungen fehlen; gemessen wurde nur die deutsche Oberfläche.
- Dialoge, die einen besonderen Zustand brauchen, sind nicht oder nur teilweise
  erfasst: Funktionsargumente, Zielwertstatus, Fehlerüberprüfung,
  Formelauswertung, Objekt formatieren (in Excel ein Aufgabenbereich),
  Verknüpfungen, Zeitachse, Prognoseblatt, Textkonvertierungs-Assistent ab
  Schritt 2, Power Query, Power Pivot, Solver.
- Systemdialoge (Öffnen, Speichern unter, Drucker einrichten) kommen von Windows
  und sind nicht beschrieben.
- Aufgabenbereiche (Diagramm formatieren, PivotTable-Felder, Abfragen) sind nur
  in [01-fenster.md](01-fenster.md) umrissen.
- Lange Listen (Schriftarten, Symbole, Kataloge) sind gekürzt.
- Untermenüs der Menüs sind nicht aufgeklappt (etwa unter „Bedingte
  Formatierung“); die wichtigsten stehen nach Fachwissen am Ende von
  [02-menueband-start-einfuegen.md](02-menueband-start-einfuegen.md).
- Das Register „Kopf- und Fußzeile“ und einige seltene Kontextregister sind nur
  aus Fachwissen beschrieben.
- Katalogeinträge, die nur aus Bildern bestehen, erscheinen mit dem Namen, den
  Excel Hilfstechnik meldet, oder gar nicht.

Excel, Microsoft 365 und Windows sind Marken von Microsoft.
