# LibreGUI

[English](README.md) | Deutsch

> **Hinweis:** LibreGUI ist ein rein exploratives Projekt, ein Versuch, um zu
> sehen, was möglich ist. Mit Ecken, Kanten und Richtungswechseln ist zu rechnen.

## Projektvision

**Vertraut wie Microsoft Office, frei wie LibreOffice, schnell und schlank.**

LibreGUI ist eine neue Oberfläche für die Office-Suite LibreOffice, geschrieben
in Rust. Wer Word, PowerPoint und Excel kennt, soll ohne Umlernen mit freier
Software weiterarbeiten können.

- **Vertraute Bedienung:** Menüband, Dialoge und Tasten folgen Microsoft Office.
  Der Wechsel soll keine Schulung brauchen.
- **Unabhängigkeit:** freie Software, die lokal läuft, ohne Abo, Cloud-Zwang oder
  Herstellerbindung, und die mit offenen Dateiformaten arbeitet.
- **Schnell und schlank:** eine native, aufgeräumte Oberfläche.

LibreGUI richtet sich an Umsteiger von Microsoft Office, an LibreOffice-Nutzer,
die sich eine modernere Oberfläche wünschen, und an Firmen und Behörden, die von
Microsoft Office wegmigrieren wollen.

### Mit LibreOffice, nicht gegen LibreOffice

LibreGUI soll keine Konkurrenz zu LibreOffice sein, sondern es um eine moderne
Oberfläche und weitere Funktionen ergänzen. Es ist ausdrücklich unser Wunsch,
dass das LibreOffice-Projekt langfristig Teile von LibreGUI übernimmt, sobald
sie reif genug sind.

Deshalb hat das Projekt auch keinen eigenen Markennamen: LibreGUI sagt schlicht,
was es ist, eine GUI für LibreOffice.

### Langfristige Ziele

Das sind Ziele, keine Funktionen, die es heute schon gibt.

- **Umstieg ohne Schulung:** Wer Microsoft Office kennt, erledigt die
  alltäglichen Aufgaben ohne Hilfe.
- **Die ganze Suite** unter Windows, Linux und macOS, in dieser Reihenfolge:
  Writer und Impress, dann Calc, dann Draw und Math. Base ist ein sehr fernes
  Ziel.
- **Treue Dateien:** Beim Öffnen und Speichern geht nichts verloren, ohne dass du
  es erfährst.
- **Barrierefreiheit:** Screenreader können auch den Dokumentinhalt vorlesen.
- **Ein optionaler KI-Assistent**, ähnlich wie Copilot in Microsoft 365. Die
  Nutzung ist freiwillig.
- **Ein Datenimporteur ähnlich Power Query**, mit dem Ziel, vorhandene Abfragen
  aus Excel-Dateien auszuführen.
- **Neue Funktionen für LibreOffice**, etwa strukturierte Tabellen, die auch bei
  LibreOffice als Beitrag eingereicht werden.

### Mitmachen

Weitere Personen, die dem Projekt beitreten, sind mehr als erwünscht. Siehe
[CONTRIBUTING](CONTRIBUTING.md) und die [Roadmap](ROADMAP.md) (beide englisch).

### Aufbau

LibreGUI baut die Office-Funktionen nicht neu: LibreOffice läuft als Engine ohne
eigene Oberfläche und wird über LibreOfficeKit (LOK) angesteuert, siehe
[ADR 0001](docs/adr/0001-lok-frontend.md). Ziel ist die ganze Suite:

| Programm | Vorbild | Stand |
|---|---|---|
| Writer (Textverarbeitung) | Word | nutzbar, Nutzertest steht aus |
| Impress (Präsentationen) | PowerPoint | vorhanden, mit [bekannten Grenzen](#präsentationen) |
| Calc (Tabellenkalkulation) | Excel | [Vorschau](#calc) |
| Draw (Zeichnungen) | Visio | langfristig |
| Math (Formeln) | Formeleditor in Word | langfristig |
| Base (Datenbanken) | Access | sehr fernes Ziel |

## Stand

Stand Writer: schreiben, formatieren, Tabellen, Bilder, Seite einrichten, Kommentare,
Änderungsverfolgung, Rechtschreibung, Inhaltsverzeichnis und Fußnoten; speichern
als `.odt`, `.docx` oder PDF, drucken, Sicherungen und Wiederherstellung, dazu
Zugriffstasten, Minisymbolleiste, Format übertragen, Lineal und dunkler Stil (M1
bis M5 im [Plan](docs/plan/writer-gui.md)). Ein neues Dokument öffnet sich in
einem eigenen Fenster; das geöffnete bleibt, wie es ist. Der
[Nutzertest](docs/test/nutzertest.md) mit Word-Nutzern steht noch aus.

Ziel sind Windows, Linux und macOS. **Gebaut und getestet ist bisher nur
Windows.**

## Starten

```powershell
cargo run -p writer                          # neues Dokument
cargo run -p writer -- testdata/sample.fodt  # Dokument öffnen
cargo run -p impress                         # neue Präsentation
cargo run -p calc                            # neue Tabelle
cargo run -p calc -- datei.ods               # Tabelle öffnen
```

`cargo xtask dist` baut die Release-Fassung und legt Writer, Impress, Calc, die
Engine und die Lizenzen in `dist/` ab; von dort starten die Programme einander.

Die Oberfläche folgt der Systemsprache (Deutsch oder Englisch); unter Datei →
Optionen lässt sie sich festlegen; `LIBREGUI_LANG=en` ersetzt für den Start die
Systemsprache. Texte: die Ordner `locales/` in `crates/common` und in den Crates
darüber.

## Seitenleiste und Erweiterungen

Writer, Calc und Impress haben rechts die Seitenleiste von LibreOffice (Strg+F5):
Eigenschaften, Formatvorlagen, Navigator, Galerie und in Impress Masterfolien, Übergänge und Animation. Auch die
Seitenbereiche installierter Erweiterungen erscheinen dort; LibreGUI zeichnet
sie aus ihren Bedienelementen.

Datei → „Erweiterungen" öffnet den Erweiterungs-Manager: eine `.oxt`-Datei nach
Anzeige ihrer Lizenz hinzufügen, Erweiterungen entfernen, aktivieren und
deaktivieren und nach Updates suchen. LibreGUI verwaltet sie für sich und lässt
Ihre LibreOffice-Installation unberührt; eine Änderung wirkt nach einem Neustart
der Engine, den der Dialog anbietet.

Calc hat dieselbe Seitenleiste, mit der Funktionsliste anstelle der
Impress-Ansichten.

Grenzen: Dialoge von Erweiterungen lassen sich noch nicht anzeigen und werden
mit einem Hinweis geschlossen; ein Seitenbereich, der sich selbst zeichnet,
lässt sich nicht anzeigen; Symbolleisten und Menüeinträge von Erweiterungen
erscheinen nicht. Der Entwurf steht in
[ADR 0007](docs/adr/0007-sidebar-and-extensions.md).

## Präsentationen

Datei → „Neue Präsentation“ erzeugt ein `.odp`; ein geöffnetes `.pptx` behält sein
Format. Die Impress-Oberfläche enthält Miniaturen und Foliensortierung, Layouts,
Formen und Objekte, Übergänge, Notizen, Kommentare, Master- und Notizseiten sowie
Bildschirmpräsentation und Referentenansicht. Animationen werden in der Show als
Folien-Endzustand mit einem einmaligen Hinweis dargestellt. Designs stehen für neue
Präsentationen aus installierten `.otp`-Vorlagen zur Verfügung.

Die Grenzen sind im [Abschlussplan](docs/plan/impress/m7-abschluss.md) festgehalten:
Unter anderem kann LibreOffice beim PPTX-Austausch einen Übergangseffekt verlieren,
der Kaltstart großer Präsentationen das 3-Sekunden-Ziel verfehlen, und native
Vollbild-/Zweitmonitor-Darstellung ist nicht geprüft. Linux, macOS, Wayland und
eine physische deutsche Tastatur sind ebenfalls nicht als verifiziert ausgewiesen.

Öffnet eine Erweiterung wie LibreCharts ein Datenblatt zu einem Diagramm, zeigt
Impress dessen Zellen in einem kleinen Fenster; das Diagramm folgt jeder
Änderung.

## Writer

Die Writer-Oberfläche ist wie in Word aufgebaut: Menüband mit den Registern Start,
Einfügen, Layout, Referenzen, Überprüfen und Ansicht, dazu Tabellenlayout und Bildformat, sobald der
Cursor in einer Tabelle steht oder ein Bild markiert ist. „Datei“ zeigt auch die
zuletzt verwendeten Dokumente. Die Befehlssuche (Alt+Q) kennt die Begriffe aus
Word und nennt, wo ein Befehl liegt.

Die Tasten folgen dem Word der jeweiligen Sprache:

| Wirkung | Deutsch | Englisch |
|---|---|---|
| neu, öffnen, Dokument schließen, drucken | Strg+N, O, W, P | Ctrl+N, O, W, P |
| speichern, speichern unter | Strg+S; F12 oder Strg+Umschalt+S | Ctrl+S; F12 or Ctrl+Shift+S |
| rückgängig, wiederholen | Strg+Z, Strg+Y | Ctrl+Z, Ctrl+Y |
| ausschneiden, kopieren, einfügen, alles markieren | Strg+X, C, V, A | Ctrl+X, C, V, A |
| fett, kursiv, unterstrichen | Strg+Umschalt+F, K, U | Ctrl+B, I, U |
| Schrift größer, kleiner | Strg+9, Strg+8 | Ctrl+], Ctrl+[ |
| links, zentriert, rechts, Blocksatz | Strg+L, E, R, B | Ctrl+L, E, R, J |
| Zeilenabstand 1,0, 1,5, 2,0 | Strg+1, 5, 2 | Ctrl+1, 5, 2 |
| Standard, Überschrift 1 bis 3, Aufzählung | Strg+Umschalt+N; Strg+Alt+1 bis 3; Strg+Umschalt+L | Ctrl+Shift+N; Ctrl+Alt+1 to 3; Ctrl+Shift+L |
| Schriftart-Dialog, Link, Seitenumbruch | Strg+D, Strg+K, Strg+Eingabe | Ctrl+D, Ctrl+K, Ctrl+Enter |
| Kommentar | Strg+Alt+K | Ctrl+Alt+M |
| Fußnote, Endnote | Strg+Alt+F, Strg+Alt+D | Ctrl+Alt+F, Ctrl+Alt+D |
| Änderungen nachverfolgen | Strg+Umschalt+E | Ctrl+Shift+E |
| Format kopieren, anwenden | Strg+Umschalt+C, V | Ctrl+Shift+C, V |
| Zugriffstasten zeigen | Alt oder F10 | Alt or F10 |
| zwischen Dokument und Menüband wechseln | F6, Umschalt+F6 | F6, Shift+F6 |
| suchen, ersetzen, gehe zu | Strg+F, Strg+H, Strg+G | Ctrl+F, Ctrl+H, Ctrl+G |
| Befehlssuche, Menüband ein/aus | Alt+Q, Strg+F1 | Alt+Q, Ctrl+F1 |
| Zoom | Strg + Mausrad, Strg +/−, Strg+0 | Ctrl + wheel, Ctrl +/−, Ctrl+0 |

Die Zugriffstasten blenden wie in Word Buchstaben über dem Menüband ein (Alt+R
öffnet Start, Alt+D das Menü Datei). Die Buchstaben der Registerkarten sind am
deutschen Word abgelesen, die der Befehle stammen aus dem englischen Word und
gelten in beiden Sprachen. Unter macOS gibt es nur F10, weil die Wahltaste dort
Zeichen wie @ schreibt.

Wer Text mit der Maus markiert, bekommt darüber eine kleine Symbolleiste. Das
Lineal (Ansicht → Lineal) verschiebt Seitenränder und Einzüge mit der Maus. Format
übertragen nimmt die Absatzformatierung nur mit, wenn ganze Absätze markiert
sind.

Kommentare stehen als Sprechblasen neben der Seite; dort wird geantwortet,
erledigt und gelöscht (Enter sendet, Umschalt+Enter beginnt eine neue Zeile).
Rechtschreibvorschläge stehen im Menü der rechten Maustaste. Kommentare und
Änderungen tragen den Kontonamen; unter Datei → Optionen lässt er sich ändern.
Dort stehen auch Sprache, Speicherformat für neue Dokumente (`.odt` oder
`.docx`), die Befehle im Schnellzugriff, Minisymbolleiste, Symbole der Kontextmenüs, Lineal und dunkler
Stil.

Die Dialoge folgen denen von Word in Aufbau und Reihenfolge: Schriftart, Absatz,
Seite einrichten, Link, Sprache, Tabelle einfügen, Suchen und Ersetzen mit „Gehe
zu“ und die Fragen beim Speichern. Solange ein Dialog offen ist, gehört ihm die
Tastatur; Eingabe drückt den hervorgehobenen Knopf, Escape bricht ab.

Fehlt dem Rechner eine Schrift, die das Dokument verlangt, nennt LibreGUI sie
und die Schrift, die stattdessen angezeigt wird. Beim Speichern in ein Format,
das nicht alles behält, sagt es, was nicht erhalten bleibt. Wer in der
Befehlssuche eine Word-Funktion sucht, die es hier nicht gibt, bekommt das
gesagt und einen anderen Weg genannt.

Bekannte Grenzen:

- LibreOffice meldet den Zustand am Cursor erst, wenn es Zeit hat. Gedrückte
  Knöpfe und Schriftangaben folgen deshalb mit etwa einer Sekunde Verzögerung.
- Zwischen Programmen wird nur unformatierter Text ausgetauscht.
- Ein bearbeiteter Kommentar verliert seine Formatierung.
- Rechtschreibung gibt es für die Sprachen, deren Wörterbücher LibreOffice
  installiert hat. Unter Last fehlen manchmal die Vorschläge; ein zweiter
  Rechtsklick hilft.
- Das Inhaltsverzeichnis erfasst die Überschriften 1 bis 3.
- Drucken erstellt ein PDF und öffnet es mit dem Programm des Systems.
- Für Screenreader sind Menüband und Dialoge benannt, der Dokumentinhalt ist nicht
  vorlesbar. Mit einem echten Screenreader ist beides noch nicht geprüft.
- Gegenüber Word fehlen in den Dialogen die Vorschau, Texteffekte, Tabstopps,
  „Als Standard festlegen“ bei Schrift, Absatz und Seite sowie das Register
  „Layout“ unter „Seite einrichten“. Sie haben keine Alt-Buchstaben.
- Im Menüband fehlen Befehle, die die Spezifikation mit P2 oder P3 führt, etwa
  Zellen verbinden, Sortieren, Spalten und „Wörter zählen“.

Ein geöffnetes Dokument ist gesperrt: Andere Programme können es lesen, aber
nicht ändern, umbenennen oder löschen. Ist es schon anderswo geöffnet, öffnet
LibreGUI es schreibgeschützt. Unter Linux und macOS sind solche Sperren nur
Vereinbarungen; dafür legt LibreGUI zusätzlich LibreOffices Sperrdatei
`.~lock.<Name>#` an, die auch LibreOffice beachtet. Hat ein anderes Programm die
Datei trotzdem geändert, fragt Speichern nach, statt zu überschreiben.

Die Engine arbeitet mit einer Kopie des Dokuments; Speichern ersetzt die Datei
in einem Schritt, die Sperre wird nur dafür kurz gelöst. Sicherungen ungespeicherter Änderungen liegen unter
`%LOCALAPPDATA%\LibreGUI\backup` und werden beim nächsten Start angeboten.

`cargo test` prüft auch Kacheln und Editor gegen das installierte LibreOffice;
Bildschirmfotos landen in `out/`.

## Calc

Die Tabellenkalkulation ist ein eigenes Programm, aufgebaut wie Excel: Menüband,
Bearbeitungsleiste, Raster und Blattregister, oben rechts die Befehlssuche (Alt+Q). Sie ist neu und deshalb als
Vorschau zu verstehen: Unter Windows hat sie die Abnahme von Hand bestanden,
unter Linux und macOS ist sie noch nicht ausprobiert.

Sie kann Eingabe und Auswahl, Formatierung, Rahmen und Zahlenformate,
Zellenformatvorlagen und bedingte Formatierung, Zeilen, Spalten und Zellen,
Ausfüllen, Sortieren, Filtern, Teilergebnisse, PivotTables mit Feldliste wie in
Excel, Suchen und
Ersetzen, Diagramme, Hyperlinks, Namen, Zielwertsuche, Datenüberprüfung, Notizen,
Blattschutz, Fixieren, Seite einrichten mit Kopf- und Fußzeile und
Seitenumbrüchen, Funktion einfügen, Vorschläge für Funktionsnamen und Argumente
beim Tippen einer Formel, Gliederungen, Registerfarben, Hervorheben
der Werte, zuletzt verwendete Dateien, dunkles Design und Wiederherstellung nach
einem Absturz. Einfügen behält die Formatierung,
„Werte einfügen“ lässt sie weg, und die Symbole im Kontextmenü lassen sich unter
Datei → Optionen abschalten. Sie speichert `.ods`, `.xlsx`, `.xls`
oder `.csv`, exportiert PDF und druckt
über ein PDF, das die Anwendung des Systems öffnet. Der Aufbau steht in
[ADR 0006](docs/adr/0006-calc.md).

Bekannte Grenzen:

- Während eine Zelle bearbeitet wird, übernimmt Einfügen nur die erste Zeile.
- PivotTables haben keine berechneten Felder, Datumsgruppen, Datenschnitte,
  PivotCharts oder Formatvorlagen. Wird eine in LibreOffice aktualisiert, sieht
  sie wieder wie dort aus.
- Funktionsnamen werden beim Tippen in der Zelle vorgeschlagen, nicht in der
  Bearbeitungsleiste.
- Beim Einfügen aus anderen Programmen bleiben die Formate aus Excel und
  LibreOffice erhalten, nicht aber die Gestaltung, die eine Webseite in CSS
  beschreibt.
- Notizen lassen sich nicht dauerhaft einblenden; LibreOfficeKit lässt das nicht
  zu.
- Rückgängig nimmt die Farbe eines Blattregisters nicht zurück.
- Unter Windows werden Blätter nur auf x86-64-Prozessoren gezeichnet.
- Einige Schaltflächen im Menüband, etwa die meisten Diagrammarten, haben noch
  kein Symbol.

Für das sichere Arbeiten mit Dateien gilt dasselbe wie bei Writer, siehe oben.

## Voraussetzungen

- Rust (MSVC-Toolchain)
- LibreOffice 26.8 unter `C:\Program Files\LibreOffice`
  (anderer Ort: `LOK_PROGRAM_PATH` auf den Ordner mit den LibreOffice-Bibliotheken
  setzen)
- unter Linux genügt auch LibreOffice 26.2, wie es Ubuntu 26.04 mitbringt
- unter Linux zusätzlich `libreoffice-calc`, LibreOffices Python-Anbindung (`python3-uno`, siehe
  [ADR 0003](docs/adr/0003-helper-extension.md), und
  `libreoffice-script-provider-python`), `libreoffice-math` für Formeln und die
  Wörterbücher (etwa `hunspell-de-de`)

## Machbarkeitstest

```powershell
cargo run -p engine-host -- testdata/sample.fodt tile.png copy.odt
```

Lädt das Dokument, schreibt den oberen Teil als PNG und speichert optional eine
`.odt`-Kopie. LibreOffice nutzt ein eigenes Benutzerprofil, die eigenen
LibreOffice-Einstellungen bleiben unberührt.

## Eingabetest

```powershell
cargo run -p engine-host --example input_test -- testdata/sample.fodt after.png
```

Tippt, klickt und formatiert im Testdokument, prüft den Text und die
Rückmeldungen von LibreOffice. Das Dokument wird nicht gespeichert.

## Eigenheiten von LibreOfficeKit unter Windows

`lok` und `engine-host` fangen diese Punkte ab:

- UNO-Kommandos schlagen fehl, bis die Ansicht aktiviert wurde
  (`Document::activate_view`).
- Ohne das Feature `PART_IN_INVALIDATION_CALLBACK` kommen keine Aufforderungen
  zum Neuzeichnen.
- Ein normales Programmende kann hängen und einen nicht beendbaren Prozess
  hinterlassen. Deshalb `lok::exit_process` verwenden.

- Bei Bildschirmskalierung rendert LibreOffice jede Kachel zu groß; zwischen
  den Kacheln fehlen dann Streifen (`lok` korrigiert das, Test:
  `engine-host/tests/tiles.rs`).
- Ein wartender Lesevorgang auf der Standardeingabe kann das Laden eines
  Dokuments blockieren. Die Engine übernimmt die Pipe deshalb privat.
- Zwei Prozesse dürfen sich kein Profil teilen, sonst stirbt der zweite. Jede
  Engine nimmt ein freies aus `%LOCALAPPDATA%\LibreGUI\profiles`.
- `saveAs` lässt das Dokument als geändert gelten; erst die Option
  `TakeOwnership` setzt den Status zurück.
- Eine geöffnete Datei ist für andere Schreibzugriffe gesperrt.
- Selten stürzt LibreOffice beim Laden in seiner Fensterfokus-Behandlung ab. Der
  Editor startet die Engine dann einmal neu und lädt erneut.
- UNO-Befehle können nicht alles, und die Dialoge von LibreOffice lassen sich
  nicht einbetten. Die Engine installiert deshalb eine eigene kleine Erweiterung
  in ihr Profil ([ADR 0003](docs/adr/0003-helper-extension.md)).
- Außerhalb der Seiten zeichnet LibreOffice je nach Systemthema schwarz; die GUI
  zeigt Kacheln nur innerhalb der Seiten.

## Crates

| Crate | Inhalt |
|---|---|
| `lok-sys` | Handgeschriebene FFI-Bindings |
| `lok` | Sichere Rust-API |
| `engine-host` | Engine-Prozess, in dem LibreOffice läuft; Render-Testprogramm |
| `protocol` | Nachrichten zwischen GUI und Engine |
| `writer`, `impress` | Die Programme für Textdokumente und Präsentationen |
| `editor` | Editor-Bibliothek von Writer und Impress; startet die Programme und die Engine |
| `calc` | Tabellenkalkulation; verwendet `common` |

Die Header unter `crates/lok-sys/include` stammen aus
`libreoffice-26.8.4.1` und stehen unter der MPL 2.0. 26.8 hat Einträge aus der
Mitte der Funktionstabellen entfernt; `lok` richtet sich deshalb nach der
Version, und ein Test prüft das gegen den Header von 26.2.

## Lizenz

LibreGUI steht wie Beiträge zu LibreOffice unter einer Doppellizenz. Du wählst
selbst zwischen

- der [Mozilla Public License 2.0](LICENSE) und
- der [GNU Lesser General Public License 3.0](LICENSE.LGPL-3.0) oder neuer (sie
  ergänzt die [GPL 3.0](LICENSE.GPL-3.0)).

Sofern du nichts anderes erklärst, steht jeder eingereichte Beitrag unter beiden
Lizenzen, damit das LibreOffice-Projekt ihn übernehmen kann.

Ausnahmen: `crates/lok-sys`, abgeleitet aus den LibreOfficeKit-Headern, steht nur
unter der MPL 2.0. Die mitgelieferte Schrift Fluent System Icons steht unter der
[MIT-Lizenz](crates/common/assets/FluentSystemIcons-LICENSE).
