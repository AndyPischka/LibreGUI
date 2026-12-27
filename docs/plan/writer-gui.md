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

### Ergebnisse der übrigen Versuche (2026-12-27, Windows)

| Versuch | Ergebnis |
|---|---|
| Texteingabe | **Gelungen.** `postWindowExtTextInputEvent` überträgt Emoji und jedes Unicode-Zeichen, die IME-Komposition wird ersetzt; `paste` ebenso (`examples/input_test`). |
| AltGr | **Laut Quelltext gelöst, nicht an der Tastatur getestet.** `winit` meldet bei rechtem AltGr weder Strg noch Alt, `egui` liefert also @, € und µ als Text. Linkes Strg+Alt als AltGr-Ersatz gilt als Kürzel, der Text entfällt. |
| Dialoge einbetten | **Nicht gelungen.** LibreOffice meldet Dialog, Titel und Größe, `paintWindow` zeichnet aber nichts (sieben Dialoge, `examples/dialog`). Ein Dialog blockierte beim Schließen, `.uno:PageFormatDialog` ließ sich nicht öffnen. Die JSDialog-Schnittstelle ist nicht untersucht. |
| Menüband-Prototyp | **Gelungen** (`crates/app/examples/ribbon.rs`): Gruppen klappen stufenweise ein, deutsch und englisch ab 600 Punkt Breite, darunter wird gescrollt; Tastatur erreicht die Elemente. |
| `getCommandValues` | **Gelungen.** Schriften und Vorlagen kommen als JSON. |
| `.docx` mit Word | **Gelungen mit Einschränkung.** Überschrift, Tabelle, Fußnote, Kommentar, nachverfolgte Änderung, Ränder und Seitenzahl bleiben erhalten; Words Positionsrahmen der Seitenzahl wird zum Textfeld (`examples/roundtrip`, `tools/word-probe.ps1`). Bilder und größere Dokumente sind ungeprüft. |

Folgen für den Editor, aus dem Prototyp:

- Die Standardschrift von `egui` hat weder Pfeilsymbole noch einen fetten Schnitt;
  eigene Schriften und Symbole sind nötig.
- Ein `ComboBox` in einer eingeklappten Gruppe schließt deren Popup. Auswahllisten
  im Menüband sind deshalb Untermenüs.
- Den Tastaturfokus müssen wir selbst deutlich zeichnen.

**Word-Vorgaben** (deutsches Word 16, `Normal.dotm` dieses Rechners): Calibri 11,
8 pt Abstand nach dem Absatz, Zeilenabstand mehrfach 1,08; A4, Ränder 2,5 cm,
unten 2 cm. Die Tastenkombinationen stehen in der Spezifikation. Die
Zugriffstasten lassen sich nicht per Automatisierung auslesen und sind noch offen.

**CI** (`.github/workflows/ci.yml`) ist geschrieben, aber noch nie gelaufen, weil
es kein Remote gibt. Lokal bestehen alle Crates die Typprüfung für
`x86_64-unknown-linux-gnu` und `aarch64-apple-darwin`; gebaut und getestet wurde
dort noch nicht.

**Empfehlung zum Abschluss von M0:** `egui` behalten. Dialoge selbst bauen; was
über P1 hinausgeht, vorerst weglassen.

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

### Stand M1 (2026-12-27, Windows)

Alle sechs Punkte sind umgesetzt und gegen echtes LibreOffice ohne sichtbares
Fenster getestet (`crates/app/tests/editor.rs`). Das Abschlusskriterium ist
erfüllt: schreiben, als `.odt` speichern, als `.docx` in Word öffnen, und ein
beendeter Engine-Prozess verliert nichts Gesichertes. Gesichert wird nach
2 Sekunden Pause, spätestens nach 30 Sekunden.

Das geöffnete Dokument ist gesperrt. Word bemerkt die Sperre; LibreOffice
erkennt die Sperrdatei, nennt den Benutzer und öffnet nur schreibgeschützt. Hat
ein anderes Programm die Datei trotzdem geändert, fragt Speichern vorher nach.

Tippzeit von der Taste bis zur neuen Kachel im ganzen Programm, ohne Zeichnen
auf der Grafikkarte: Median 6 ms, 95 % 11 ms, größter Wert 174 ms
(`--test editor -- --ignored`, Release).

Am echten Fenster mit deutschem Tastaturlayout geprüft (gezielte
Fenstermeldungen, keine echte Tastatur): Text, Umschalt, AltGr mit @, € und µ,
Nachfrage beim Schließen, Wiederherstellen nach beendetem Programm.

**Von Hand auszuprobieren:** IME und Tottasten, Systemzwischenablage, Dateidialoge,
Tastenkürzel.

LibreOffice stürzt beim Laden selten mit einer Zugriffsverletzung in seiner
Fokusbehandlung ab (beobachtet nur, wenn mehrere Engines gleichzeitig liefen).
Der Editor lädt dann einmal neu.

Offen und bewusst verschoben:

- Zwischen Programmen wird nur unformatierter Text ausgetauscht.
- Bilder, Rahmen und Tabellenzellen lassen sich noch nicht sichtbar markieren (M3).
- Beim Speichern ist die Sperre kurz gelöst. Unter Linux und macOS kann ein
  Programm, das Sperren nicht beachtet, die Datei trotzdem ändern.
- Relativ verknüpfte Bilder findet die Arbeitskopie nicht.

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

### Stand M2 (2026-12-27, Windows)

Alle sechs Punkte sind umgesetzt und gegen echtes LibreOffice getestet
(`crates/app/tests/interface.rs`), auf Deutsch und Englisch. Die Zustände folgen
dem Cursor mit 0,6 bis 1,2 Sekunden Verzögerung, weil LibreOffice sie erst im
Leerlauf meldet. Was UNO-Befehle nicht können, erledigt eine eigene Erweiterung
([ADR 0003](../adr/0003-helper-extension.md)).

Offen: die P1-Tasten, die erst M4 braucht (Kommentar, Fußnote, Änderungen
verfolgen), Strg+G „Gehe zu“ und die Abfrage am englischen Word.

Der Vorabtest mit ein bis zwei Word-Nutzern (siehe M5) steht aus.

## M3: Einfügen, Layout, Tabellen, Bilder

1. Tabellenraster und Register Tabellenlayout.
2. Bild einfügen, Größe ziehen, Textumbruch.
3. Kopf-/Fußzeile, Seitenzahl, Seitenumbruch, Link.
4. Seitenränder, Ausrichtung, Papierformat.
5. Export als PDF, Drucken.

**Fertig, wenn** die Aufgaben Tabelle, Bild, Seitenzahl, Querformat und PDF gelingen.

### Stand M3 (2026-12-27, Windows)

Alle fünf Punkte sind umgesetzt; die genannten Aufgaben gelingen in den Tests
gegen echtes LibreOffice. Gedruckt wird über ein PDF, das das System öffnet.
Die Dateidialoge und das Öffnen des PDFs sind nur von Hand prüfbar und noch
nicht ausprobiert.

## M4: Überprüfen und Referenzen

1. Kommentare als Sprechblasen, Antworten, Erledigen, Löschen.
2. Änderungen verfolgen, annehmen, ablehnen.
3. Rechtschreibung mit Vorschlägen im Kontextmenü, Sprachwahl.
4. Inhaltsverzeichnis, Fuß- und Endnoten.

**Fertig, wenn** ein in Word kommentiertes und überarbeitetes Dokument fertig
bearbeitet und zurückgegeben werden kann.

### Stand M4 (2026-12-27, Windows)

Alle vier Punkte sind umgesetzt und gegen echtes LibreOffice getestet
(`crates/app/tests/review.rs`). Das Abschlusskriterium ist mit Word nachgeprüft:
ein in Word erzeugtes `.docx` mit Kommentar und nachverfolgter Änderung wurde
beantwortet, erledigt, die Änderung angenommen, eine eigene nachverfolgt und
gespeichert. Word zeigt die Antwort im Thread, beide als erledigt und die neue
Änderung mit Namen.

- Kommentar- und Änderungslisten liest die Engine neu, sobald LibreOffice zur
  Ruhe gekommen ist; LibreOfficeKit meldet nicht jede Änderung.
- Die Sprechblasen zeichnet LibreGui selbst; die Kommentarspalte, die
  LibreOffice in die Kacheln malt, wird abgeschnitten.
- Wörter zählen, Thesaurus und der Grammatikdialog (P2) fehlen noch.

## M5: Umstieg perfektionieren

1. Nutzertest mit fünf Word-Nutzern nach den Kriterien der Spezifikation. Einen
   kleinen Vorabtest mit ein bis zwei Personen bereits nach M2 machen.
2. Häufigste Stolperstellen beheben, Test wiederholen.
3. P2-Funktionen nach Häufigkeit im Test: Zugriffstasten, Minisymbolleiste,
   Format übertragen, Lineal, dunkler Stil.
4. Barrierefreiheit prüfen.

**Fertig, wenn** die Zielwerte der Spezifikation erreicht sind.

### Stand M5 (2026-12-27, Windows)

**Nicht abgeschlossen:** Der Nutzertest (Punkte 1 und 2) braucht Testpersonen und
steht aus, damit auch der Nachweis der Zielwerte. Anleitung und Material liegen
unter [docs/test](../test/nutzertest.md).

Punkt 3 ist vollständig umgesetzt und gegen echtes LibreOffice getestet
(`crates/app/tests/comfort.rs`). Die Funktionen sind alle gebaut, weil es noch
keine Häufigkeiten aus einem Test gibt.

Punkt 4, geprüft per Test: Menüband über die Tastatur erreichbar, jedes
Bedienelement mit Namen für AccessKit, Kontrast der Textfarben nach WCAG AA (egui
lag bei blassem Text und Warnfarben darunter), Bedienung bei 200 %. Nicht geprüft:
mit einem echten Screenreader. Der Dokumentinhalt ist nicht vorlesbar (P3).

Nachgezogen aus der Spezifikation, in keinem Meilenstein eingeplant: `.docx` als
wählbares Standardformat, Wahl der Oberflächensprache, „Gehe zu“, Hinweis auf
Ersatzschriften und auf Verluste beim Speichern, ein erklärender Satz zu jedem
Befehl, anpassbarer Schnellzugriff, Treffer der Befehlssuche für Befehle, die es
nicht gibt. Die Dialoge sind nach Word 16 aufgebaut
(`crates/app/tests/dialogs.rs`).

Offen: die Ribbon-Befehle aus §4 der Spezifikation mit P2 oder P3, etwa Zellen
verbinden, Sortieren, Spalten und „Wörter zählen“.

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

Nutzertest durchführen (M5), danach M6.
