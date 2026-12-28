# Fensteraufbau

> Fachwissen (nicht nachgemessen), außer wo anders vermerkt. Stand Microsoft 365.

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ AutoSpeichern ▢  💾 ↶ ↷ ▾   Mappe1 – Excel    [ Suchen (Alt+Q) ]   👤 – ▢ ✕ │ Titelleiste
│ Datei Start Einfügen Seitenlayout Formeln Daten Überprüfen Ansicht …  💬 Teilen │ Registerleiste
│ ┌ Zwischenablage ┬ Schriftart ┬ Ausrichtung ┬ Zahl ┬ Formatvorlagen ┬ … ┐  ^ │ Menüband
│ [ A1        ▾]  ✕ ✓ fx  [                                               ] ▾  │ Bearbeitungsleiste
│ ◢ │  A  │  B  │  C  │  D  │ …                                              ▲ │
│ 1 │     │     │     │     │                                                │ │ Raster
│ 2 │     │     │     │     │                                                ▼ │
│ ◀ ▶  Tabelle1  (+)                         ◀━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━▶   │ Blattregister
│ Bereit   Barrierefreiheit         Mittelwert Anzahl Summe   ▦ ▤ ▥  – ━┿━ + 100 % │ Statusleiste
└──────────────────────────────────────────────────────────────────────────────┘
```

## Titelleiste

- **AutoSpeichern** (Schalter): nur für Dateien auf OneDrive/SharePoint aktiv.
- **Symbolleiste für den Schnellzugriff:** Speichern, Rückgängig (mit Verlaufsliste),
  Wiederholen; anpassbar; Tasten Alt 1–9. Wahlweise unter dem Menüband.
- **Dateiname** mit Zustand („Gespeichert“, „Schreibgeschützt“,
  „Kompatibilitätsmodus“); Klick öffnet Umbenennen, Speicherort, Versionsverlauf.
- **Suchfeld** (Alt+Q): Befehle ausführen, Hilfe, Treffer in der Mappe.
- Kontobild, Fensterknöpfe.

## Menüband

- Register: Datei, Start, Einfügen, (Zeichnen), Seitenlayout, Formeln, Daten,
  Überprüfen, Ansicht, (Automatisieren), (Entwicklertools), Hilfe; danach
  kontextbezogene Register.
- Anzeigemodi: immer anzeigen, nur Registerkarten, Vollbildmodus. Umschalten mit
  Strg+F1 oder Doppelklick auf ein Register.
- Schmales Fenster: Gruppen verlieren erst Beschriftungen, dann klappen sie zu
  einem Knopf mit Menü zusammen.
- **Zugriffstasten:** Alt oder F10 blendet Buchstaben ein. Gemessene Register:
  Start Alt R, Einfügen Alt I, Seitenlayout Alt S, Formeln Alt O, Daten Alt V,
  Überprüfen Alt P, Ansicht Alt F, Hilfe Alt H, Datei Alt D.
- Gruppen mit Pfeil unten rechts öffnen den zugehörigen Dialog.
- **Geteilte Schaltfläche:** obere Hälfte führt die zuletzt gewählte Variante aus
  (z. B. Füllfarbe), der Pfeil öffnet die Auswahl.
- **Livevorschau:** Zeigen auf Schrift, Farbe oder Vorlage zeigt das Ergebnis,
  ohne es zu übernehmen.
- **QuickInfo:** Name, Kürzel, Erklärung.

## Bearbeitungsleiste

| Element | Verhalten |
|---|---|
| Namenfeld | zeigt aktive Zelle bzw. Namen; beim Aufziehen „3Z x 2S“; Eingabe springt zu Adresse oder Namen, ein neuer Name benennt die Auswahl; Liste aller Namen |
| ✕ / ✓ | Eingabe verwerfen / übernehmen; nur während der Eingabe aktiv |
| fx | Funktion einfügen (Umschalt+F3) |
| Eingabefeld | Inhalt der aktiven Zelle; Höhe ziehbar, Strg+Umschalt+U klappt auf |

Während der Formeleingabe:

- **AutoVervollständigen:** Liste passender Funktionen und Namen mit Kurzbeschreibung; Tab übernimmt.
- **Argument-QuickInfo:** `SUMME(Zahl1; [Zahl2]; …)`, aktuelles Argument fett, Name verlinkt zur Hilfe.
- Bezüge sind farbig; dieselbe Farbe umrahmt die Zellen im Raster, der Rahmen ist verschiebbar.
- Klick ins Raster fügt den Bezug ein; F4 wechselt `A1` → `$A$1` → `A$1` → `$A1`.
- Listentrennzeichen ist in de-DE `;`, Dezimaltrennzeichen `,` (gemessen).

## Raster

- Spalten A … XFD, Zeilen 1 … 1 048 576; wahlweise Z1S1-Schreibweise.
- **Alles markieren:** Ecke links oben.
- **Aktive Zelle:** kräftiger Rahmen; Zeilen- und Spaltenkopf hervorgehoben.
- **Auswahl:** getönt, aktive Zelle bleibt weiß; mehrere Bereiche mit Strg.
- **Ausfüllkästchen** unten rechts: Ziehen setzt Reihen fort, Doppelklick füllt
  bis zum Ende der Nachbarspalte; danach erscheint „Auto-Ausfülloptionen“.
- **Rahmen ziehen** verschiebt, mit Strg kopiert, mit Umschalt fügt ein.
- **Spaltenbreite/Zeilenhöhe:** Trennlinie ziehen (Wert in QuickInfo),
  Doppelklick passt optimal an; wirkt auf alle markierten.
- **Ausrichtung ohne Vorgabe:** Text links, Zahlen rechts, Wahrheits- und
  Fehlerwerte zentriert.
- Zu breiter Text läuft in leere Nachbarzellen; zu breite Zahlen zeigen `####`.
- **Markierungen in der Zelle:** grünes Dreieck links oben (Fehlerprüfung, mit
  Ausrufezeichen-Knopf), rotes Dreieck rechts oben (Notiz), Sprechblasenmarke
  (Kommentar), blauer Rahmen (dynamisches Überlaufen), ▾ (Filter, Auswahlliste).
- **Fliegende Knöpfe:** Einfügeoptionen (Strg), Schnellanalyse (Strg+Q),
  Auto-Ausfülloptionen, Blitzvorschau-Optionen.
- **Fensterteilung:** Fixieren (oberste Zeile, erste Spalte, an Auswahl), Teilen
  mit ziehbarem Balken.
- **Ansichten:** Normal, Seitenlayout (Seiten mit Lineal, Kopf-/Fußzeile direkt
  bearbeitbar), Umbruchvorschau (blaue ziehbare Umbrüche).

## Blattregister

- Pfeile blättern (Rechtsklick: Liste aller Blätter), **+** fügt ein.
- Klick wählt, Strg/Umschalt-Klick gruppiert („[Gruppe]“ in der Titelleiste;
  Eingaben wirken auf alle), Doppelklick benennt um, Ziehen verschiebt, mit Strg
  kopiert.
- Blattnamen: höchstens 31 Zeichen, nicht `\ / ? * [ ] :`.
- Kontextmenü: siehe [09-kontextmenues.md](09-kontextmenues.md).

## Statusleiste

- Links der **Modus:** Bereit, Eingeben, Bearbeiten, Zeigen; dazu „Erweitern“,
  „Hinzufügen“, „Beenden-Modus“, „Berechnen“, Zirkelbezug.
- Mitte bei Auswahl: **Mittelwert, Anzahl, Summe**; per Rechtsklick auch
  Numerische Zahl, Minimum, Maximum.
- Rechts Ansichtsknöpfe und Zoom 10–400 %.

## Datei-Menü (Backstage)

Ersetzt das ganze Fenster; Esc oder ← führt zurück.

| Seite | Inhalt |
|---|---|
| Start | Vorlagen, Zuletzt verwendet, Angeheftet, Für mich freigegeben |
| Neu | leere Arbeitsmappe, Vorlagensuche |
| Öffnen | Zuletzt, OneDrive, Dieser PC, Durchsuchen, nicht gespeicherte Mappen wiederherstellen |
| Informationen | Arbeitsmappe schützen, prüfen (Dokument, Barrierefreiheit, Kompatibilität), Versionen verwalten, Eigenschaften |
| Speichern / Speichern unter / Kopie speichern | Ort, Name, Dateityp |
| Drucken | links Kopien, Drucker, Was (Blätter/Mappe/Auswahl), Seiten, Sortierung, Ausrichtung, Format, Ränder, Skalierung; rechts Vorschau |
| Freigeben | Link, Kopie senden |
| Exportieren | PDF/XPS, Dateityp ändern |
| Veröffentlichen | Power BI |
| Schließen | |
| Konto, Feedback, Optionen | Optionen: [08-optionen.md](08-optionen.md) |

Dateitypen: `.xlsx` (Standard), `.xlsm`, `.xlsb`, `.xls`, CSV (mehrere
Kodierungen), Text, PDF, XPS, `.ods`, `.xltx`, `.xltm`, XML, Webseite.

## Aufgabenbereiche

Rechts andockbar, verschiebbar, F6 wechselt den Fokus. Wirken sofort, ohne OK.

| Bereich | Aufbau |
|---|---|
| Format (Diagramm, Form, Bild) | Elementauswahl oben; Symbolreiter Füllung & Linie, Effekte, Größe, elementeigene Optionen; aufklappbare Abschnitte |
| PivotTable-Felder | Feldliste mit Suche und Häkchen; vier Felder Filter, Spalten, Zeilen, Werte; „Layoutupdate zurückstellen“ |
| Diagrammfelder, Auswahlbereich, Zwischenablage, Kommentare, Abfragen und Verbindungen, Hilfe, Navigation | Liste mit Aktionen je Eintrag |

## Meldungen

- Rückfrage beim Schließen: Speichern, Nicht speichern, Abbrechen.
- Gelbe Leisten über dem Blatt: Geschützte Ansicht, Makros deaktiviert, externe Verknüpfungen.
- Formelfehler beim Übernehmen: Meldung mit Korrekturvorschlag; die Eingabe bleibt offen.
- Unwiderrufliches (Blatt löschen) fragt nach.
