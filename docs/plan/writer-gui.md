# Umsetzungsplan: Writer-Oberfläche

Stand: 2026-12-27. Grundlage: [Spezifikation](../spec/writer-gui.md).

Der Plan ordnet nach Risiko und Abhängigkeit. Er nennt Umfang (S, M, L) statt
Kalenderzeiten, weil es noch keine Erfahrungswerte gibt. Jeder Meilenstein endet
mit einem benutzbaren Programm.

## Ausgangslage

| Vorhanden | Fehlt |
|---|---|
| Viewer mit Zoom, Scrollen, Kachel-Cache | Eingabe im Viewer |
| Tippen, Klicken, UNO-Befehle im Test nachgewiesen | Befehle und Zustände im Protokoll |
| Engine in eigenem Prozess | Speichern, Absturzbehandlung |
| Oberfläche auf Deutsch und Englisch | Tasten je Sprache, Sprachwahl |
| Tests gegen echtes LibreOffice (Windows) | Builds für Linux und macOS |

## Übersicht

| Nr. | Meilenstein | Umfang | Braucht |
|---|---|---|---|
| M0 | Risiken klären | M | – |
| M1 | Schreiben und Speichern | L | M0 |
| M2 | Menüband mit Register Start | L | M1 |
| M3 | Einfügen, Layout, Tabellen, Bilder | L | M2 |
| M4 | Überprüfen und Referenzen | L | M2 |
| M5 | Umstieg perfektionieren | M | M3, M4 |
| M6 | Drei Plattformen und Auslieferung | M | CI ab M0 |

## M0: Risiken klären

Kurze Versuche, deren Ergebnis den weiteren Weg bestimmt.

| Versuch | Gelungen, wenn | Sonst |
|---|---|---|
| Tippgeschwindigkeit: Taste bis Bild im Viewer | höchstens 50 ms (95 %) | kleinere Kacheln, nur geänderte Bereiche rendern |
| Texteingabe über `postWindowExtTextInputEvent` | Emoji, Tottasten und IME korrekt | Einfügen über LOK `paste` |
| AltGr in `egui` von Strg+Alt unterscheiden | @, € und µ lösen keinen Befehl aus | Patch in `winit` oder Zeichenereignis bevorzugen |
| LibreOffice-Dialog als Bild einbetten | Dialog sichtbar und bedienbar | alle benötigten Dialoge selbst bauen |
| Menüband-Prototyp: Register Start in `egui` | Umbruch der Gruppen, Galerie und Tastaturfokus überzeugen | Slint prüfen, ADR 0002 ändern |
| `getCommandValues` für Schriften und Vorlagen | Listen kommen vollständig | Listen selbst ermitteln |
| `.docx` öffnen, ändern, speichern, in Word prüfen | Beispieldokumente ohne sichtbaren Schaden | Grenzen dokumentieren |

### Ergebnis Tippgeschwindigkeit (2026-12-27, Windows)

Von der Taste bis zur gerenderten Kachel in der Engine, 95-%-Wert aus je 60 Tasten
(`cargo run --release -p engine-host --example typing -- <Dokument>`):

| Kachel | kurzes Dokument | 800 dichte Absätze |
|---|---|---|
| 512 × 512 | 7,9 ms | 31,5 ms |
| 256 × 256 | 4,8 ms | 6,9 ms |

Der Ansatz trägt. Für den Editor sind 256er-Kacheln vorzuziehen. Noch nicht
enthalten sind Pipe und Bildaufbau der GUI; das Ziel von 50 ms wird in M1 am
fertigen Editor gemessen.

Dazu am installierten Word: Tastenkombinationen, Zugriffstasten und Vorgabewerte
eines leeren Dokuments erfassen. Außerdem eine CI, die unter Windows, Linux und
macOS baut und dort, wo LibreOffice installierbar ist, testet.

**Entscheidung am Ende:** `egui` behalten? Dialoge einbetten oder selbst bauen?

## M1: Schreiben und Speichern

1. Protokoll erweitern: `Key`, `Text`, `Mouse`, `Command`, `Save` und
   Rückmeldungen für Cursor, Auswahl, Befehlszustand, Speicherergebnis.
2. Cursor und Auswahl in der GUI zeichnen; Cursor im sichtbaren Bereich halten.
3. Tastatur, Maus, Text und Systemzwischenablage anschließen.
4. Neu, Öffnen, Speichern, Speichern unter; `.odt` als Standard,
   geöffnete `.docx` behalten ihr Format. Zuerst in eine
   temporäre Datei schreiben, dann ersetzen.
5. Nachfrage bei ungespeicherten Änderungen, Sicherungskopien, Neustart der Engine
   nach einem Absturz.
6. Seitenhintergrund grau statt schwarz.

**Fertig, wenn** ein Brief geschrieben, als `.odt` gespeichert, als `.docx`
weitergegeben und in Word geöffnet werden kann und ein erzwungener Engine-Absturz höchstens die Arbeit seit der
letzten Sicherung kostet.

## M2: Menüband mit Register Start

1. **Befehlsregister** als zentrale Tabelle: Kennung, Symbol,
   UNO-Befehl, Ort. Bezeichnung, Tasten und Suchbegriffe kommen je Sprache dazu. Menüband, Tastatur, Kontextmenü und
   Befehlssuche lesen alle daraus.
2. Zustände aus `STATE_CHANGED`: gedrückt, deaktiviert, aktueller Wert.
3. Menüband: Register, Gruppen, Verkleinern, Ausblenden.
4. Register Start (P1), Formatvorlagen-Galerie, Dialoge Schriftart und Absatz.
5. Suchen im Navigationsbereich, Ersetzen.
6. Titel- und Statusleiste, Kontextmenü, Befehlssuche.

**Fertig, wenn** alle P1-Befehle in Start und die P1-Tasten funktionieren und ihre
Zustände dem Cursor folgen.

## M3: Einfügen, Layout, Tabellen, Bilder

1. Tabellenraster und Register Tabellenlayout.
2. Bild einfügen, Größe ziehen, Textumbruch.
3. Kopf-/Fußzeile, Seitenzahl, Seitenumbruch, Link.
4. Seitenränder, Ausrichtung, Papierformat.
5. Export als PDF, Drucken.

**Fertig, wenn** die Aufgaben Tabelle, Bild, Seitenzahl, Querformat und PDF gelingen.

## M4: Überprüfen und Referenzen

1. Kommentare als Sprechblasen, Antworten, Erledigen, Löschen.
2. Änderungen verfolgen, annehmen, ablehnen.
3. Rechtschreibung mit Vorschlägen im Kontextmenü, Sprachwahl.
4. Inhaltsverzeichnis, Fuß- und Endnoten.

**Fertig, wenn** ein in Word kommentiertes und überarbeitetes Dokument fertig
bearbeitet und zurückgegeben werden kann.

## M5: Umstieg perfektionieren

1. Nutzertest mit fünf Word-Nutzern nach den Kriterien der Spezifikation. Einen
   kleinen Vorabtest mit ein bis zwei Personen bereits nach M2 machen.
2. Häufigste Stolperstellen beheben, Test wiederholen.
3. P2-Funktionen nach Häufigkeit im Test: Zugriffstasten, Minisymbolleiste,
   Format übertragen, Lineal, dunkler Stil.
4. Barrierefreiheit prüfen.

**Fertig, wenn** die Zielwerte der Spezifikation erreicht sind.

## M6: Drei Plattformen und Auslieferung

1. Tests unter Linux und macOS grün, Tastenbelegung für macOS.
2. LibreOffice finden, Version prüfen, verständliche Meldung, wenn es fehlt.
3. Installationspakete; rechtliche Prüfung von Aussehen, Name und Lizenzen.

## Größte Risiken

| Risiko | Folge | Gegenmaßnahme |
|---|---|---|
| Rendern zu langsam zum Tippen | Kernnutzen fehlt | erster Versuch in M0 |
| Instabile LOK-Schnittstelle | Bruch bei Updates | Version festlegen, Tests gegen echte Version |
| Dialoge aufwendiger als gedacht | Verzögerung | nur P1 selbst bauen |
| `.docx` weicht von Word ab | Vertrauensverlust | Beispieldokumente als Dauertest, Grenzen offen nennen |
| LOK verhält sich unter macOS anders | Plattform fällt aus | CI ab M0 |

## Arbeitsweise

- Jede Funktion entsteht zugleich auf Deutsch und Englisch; keine festen Texte im
  Code. Bildschirmfotos werden in beiden Sprachen geprüft.
- Jeder Befehl bekommt einen Test gegen echtes LibreOffice: ausführen, Zustand und
  Dokument prüfen.
- Rendering wird zusätzlich am Bildschirmfoto kontrolliert; die Zahlen allein haben
  beim Viewer einen Darstellungsfehler übersehen.
- Grundsatzentscheidungen als ADR.

## Nächster Schritt

Die übrigen Versuche aus M0, zuerst Texteingabe mit Emoji und IME sowie AltGr.
