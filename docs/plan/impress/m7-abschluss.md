# M7: Abschluss

Zurück zum [Plan](../impress-gui.md).

## 7.1 Tastenbelegung vollständig

[Spezifikation, Abschnitt 9](../../spec/powerpoint-oberflaeche.md#9-tastatur) Zeile für Zeile
abgleichen. Die geprüften Tasten aus 9.1 gehen vor.

| Wirkung | Deutsch | Englisch |
|---|---|---|
| Fett, Kursiv, Unterstrichen | Strg+Umschalt+F, Strg+Umschalt+K, Strg+U | Ctrl+B, Ctrl+I, Ctrl+U |
| Links, zentriert, rechts, Blocksatz | Strg+L, E, R, J | gleich |
| Schrift größer, kleiner | Strg+Umschalt+Punkt, Strg+Umschalt+Komma † | Ctrl+Shift+Period, Ctrl+Shift+Comma |
| Neue Folie, duplizieren | Strg+M, Strg+Umschalt+D | gleich |
| Objekt duplizieren, gruppieren | Strg+D, Strg+G, Strg+Umschalt+G | gleich |
| Kommentar, Link | Strg+Alt+M, Strg+K | gleich |
| Raster, Führungslinien | Umschalt+F9, Alt+F9 | gleich |
| Groß-/Kleinschreibung | Umschalt+F3 | gleich |

† Verkleinern ist aus dem Gegenstück geschlossen, nicht belegt.

`grow` hat in Writer Strg+9. Bei Folien gilt eine andere Taste: Attribut `.slide-keys` einführen,
das `shortcuts` und `key_text` bei `DocKind::Slides` vorziehen. Der Test auf gleiche Schlüssel
beider Sprachen muss das Attribut mitprüfen. `parse` um `"Period"` und `"Comma"` ergänzen, falls
`Key::from_name` sie nicht kennt.

**Falle:** Mit Umschalt meldet `egui` je nach Tastatur das umgeschaltete Zeichen. Auf einer
deutschen Tastatur prüfen, nicht nur im Test.

**Fertig, wenn** der Test „jede Tastenkombination einmalig“ für beide Arten und Sprachen besteht.

## 7.2 Zugriffstasten

Alt zeigt Buchstaben (`keytips.rs`). `Tips::press` nimmt nur ASCII an; PowerPoint nutzt Ä, Ö, Ü.

1. `Key::name()` kennt Umlaute nicht. Statt der Taste das Textereignis auswerten:
   `egui::Event::Text("ä")`, in Großbuchstaben gewandelt, zusätzlich an die Suche geben.
2. In `press` die Prüfung `is_ascii_alphanumeric` durch `is_alphanumeric` ersetzen.
3. Kommt bei gehaltenem Alt kein Textereignis (Versuch auf deutscher Tastatur), bei `K` für
   „Übergänge“ bleiben.

Zugriffstasten aus den eckigen Klammern der Spezifikation übernehmen, soweit eindeutig.

## 7.3 Hinweise auf fehlende Funktionen

`commands.rs` hat eine Liste `MISSING`; die Texte heißen `missing-…` mit `.search` und
`.instead`. Für Folien eine zweite Liste `MISSING_SLIDES` anlegen und in `missing` nach
Dokumentart wählen.

| Schlüssel | Name | Anderer Weg (`.instead`) |
|---|---|---|
| `missing-smartart` | SmartArt | Formen einfügen und gruppieren. |
| `missing-morph` | Übergang „Morphen“ | „Verblassen“ verwenden. |
| `missing-designer` | Entwurfsvorschläge | Layout unter „Start“ wählen. |
| `missing-record` | Aufzeichnen | Mit einem Programm für Bildschirmaufnahmen. |
| `missing-video` | Audio und Video | Die Datei während des Vortrags getrennt abspielen. |
| `missing-slide-compare` | Präsentationen vergleichen | Zwei Fenster nebeneinander öffnen. |

Schlüssel, die es schon gibt, wiederverwenden.

## 7.4 Austausch mit PowerPoint prüfen

Muster: `examples/roundtrip` und `tools/word-probe.ps1`. Neu `tools/powerpoint-probe.ps1`: öffnet
eine `.pptx` über COM (`PowerPoint.Application`), zählt Folien, Formen je Folie, Übergänge und
Notizen und schreibt JSON.

Prüfdokument: Titelfolie, Aufzählung mit zwei Ebenen, Tabelle, Bild, drei Formen (eine gedreht),
Gruppe, Übergang, Notiz, Fußzeile, verborgene Folie. Ergebnis je Merkmal in einer Tabelle hier
festhalten, auch was verloren geht.

## 7.5 Geschwindigkeit messen

| Messung | Ziel |
|---|---|
| Taste bis neue Kachel auf der Folie (Muster: `typing_latency` in `tests/editor.rs`) | 95 % unter 50 ms |
| Miniaturen nach einer Änderung | nicht mehr als eine Anfrage je Folie und 0,3 s |
| Wechsel der Folie in der Vorführung, Bild vorgeladen | unter 50 ms bis zum ersten Bild |
| Öffnen, 100 Folien | erste Folie unter 3 s, Bedienung nicht blockiert |

Bisher bekannt: ganze Folie mit 960 × 540 Pixeln 45 bis 110 ms (geprüft). Tippen deshalb so
messen, wie es die GUI tut, mit einzelnen Kacheln. Sind die Miniaturen beim Tippen im Weg, die
Miniatur der aktuellen Folie erst 0,5 s nach der letzten Änderung anfordern.

## 7.6 Linux und macOS

1. CI aus 0.2 laufen lassen, sobald es ein Remote gibt.
2. `tests/slides.rs` der Engine ist der erste Prüfstein: Lädt die Präsentation ohne den
   Windows-Weg, reicht der direkte Aufruf.
3. macOS verlangt Fensteraufrufe auf dem Hauptthread. Bleibt das Laden stehen, den Hauptthread der
   Engine für LibreOffice freihalten und `run` für macOS entsprechend bauen. Erst mit einem
   echten Gerät entscheiden.
4. Vorführfenster unter Wayland: Vollbild ja, feste Lage nein; 5.7 im Fenster anbieten.

Nichts als unterstützt bezeichnen, was hier nicht gelaufen ist.
