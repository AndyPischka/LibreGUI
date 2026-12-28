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

### Umsetzungsstand und zeilenweiser Abgleich

Die genannten positiven Tasten sind implementiert. Ergänzt sind `Ctrl+Shift+[` und
`Ctrl+Shift+]` für eine Ebene hinten/vorn, `Ctrl+=` und `Ctrl+Shift+Plus` für
Tief-/Hochgestellt, `Ctrl+Leertaste` zum Formatieren löschen sowie
`Alt+Umschalt+Pfeil links/rechts` für die Absatzebene. `Ctrl+N` öffnet aus einer
Präsentation heraus eine weitere Präsentation, nicht ein Writer-Dokument.

| Spezifikation | Umsetzung und Grenze |
|---|---|
| 9.1 Fett, Kursiv, Unterstreichen, Ausrichtung, Schriftgröße | Positive deutsche und englische Belegung vorhanden. Die deutsche Spalte „ohne Wirkung“ wird aktiv gegen das Durchreichen an LibreOffice abgesichert. |
| QuickInfos `Ctrl+V`, `Ctrl+C`, `Ctrl+H`, `Ctrl+K`, `Ctrl+F1` | Vorhanden; `Ctrl+F1` schaltet das Menüband um. |
| Datei und Ansicht | Neu/öffnen/speichern/speichern unter, drucken/schließen, rückgängig/wiederholen, suchen/ersetzen, Befehlssuche, Menüband, Raster/Führungslinien und Zoom sind vorhanden. Ebenso implementiert und real getestet: `Ctrl+Q` mit Ungespeichert-Wächter, wiederholte Suche `Umschalt+F4`, eigene lokalisierte Hilfe `F1`, richtungsabhängiger Bereichswechsel `F6`/`Umschalt+F6`, Gliederung `Ctrl+Umschalt+Tab`, Auswahlbereich `Alt+F10` und fokussierte Kontextmenüs `Umschalt+F10`. |
| Folien | Neu/duplizieren, Bild auf/ab, verschieben sowie Anfang/Ende sind implementiert; die Bewegung verlangt den Fokus der Miniaturen oder Sortierung. |
| Objekte | Tab/Umschalt+Tab und Strg+A, Text bearbeiten/Esc, Duplizieren auch mit Strg+Ziehen, Gruppieren/Aufheben und Wiederherstellen, Ebenen, 15°-Drehung, Pfeile/fein/Größe sowie Link und Kommentar sind vorhanden. Format und Animation kopieren/einfügen, Inhalte einfügen mit Formatwahl und echte Math-Formeln über `Alt+=` sind ebenfalls implementiert und mit Speichern/Neuöffnen getestet. |
| Text | Groß-/Kleinschreibung, Tief-/Hochgestellt, Formatierung löschen und Absatzebene sind vorhanden. Der Schriftartdialog ist nach M4.3 nicht Bestandteil des Impress-Umfangs. Nächster Platzhalter, Absatz verschieben und Tabellen-Tab werden an LibreOffice weitergereicht, nicht als eigene Impress-Logik nachgebaut. |
| Bildschirmpräsentation | Alle Tasten aus M5.5 sind implementiert. Nicht zum Plan gehören „alle Folien“, Stift/Radierer, Anmerkungen, Taskleiste, Linkfokus, Mediensteuerung, Lautstärke und Probelauf. M5 behält bewusst `P` = zurück und `Strg+A` = normaler Zeiger; das weicht von der optionalen PowerPoint-Stiftbelegung ab. |

Nicht belegte oder außerhalb des Plans liegende Tasten werden nicht an einen
anderen Befehl „verliehen“. Sie werden bei Konflikten und möglicher nativer
Dialogöffnung abgefangen. Bei `Plus` entscheidet der Textkontext: Beim Schreiben
gilt Hochgestellt, außerhalb davon Zoom. Die Show konsumiert ihre Tastaturevents,
damit Show und Referentenansicht im eingebetteten Viewport nicht doppelt reagieren.

**Nachweise:** `cargo test -p app --test impress_shortcuts -- --nocapture
--test-threads=1` bestand zuletzt mit 8 Tests (`target/impress-shortcuts-current.log`):
`Ctrl+N`, `Ctrl+Q`, `F1`,
`F6`/`Umschalt+F6`, exakte deutsche Modifier, Tief-/Hochgestellt und logisches
`Plus`, modifizierte Show-Pfeile sowie genau eine Verarbeitung in Show und
Referentenansicht. Die Unit-Tests in `commands.rs` prüfen zusätzlich die
Eindeutigkeit für beide Dokumentarten und Sprachen, die exakte Modifier-Erkennung
sowie `Alt+=`. Eine physische deutsche Tastatur wurde nicht verwendet; die
shifted Keys wurden über echte `egui`-Events geprüft.

**Anzeige:** `key_text_for` verbindet bei Folien alle Kombinationen mit ` / `;
Writer behält bewusst nur die erste Kombination. `Alt+Equals` wird als `Alt+=`
angezeigt, ohne den Parser an `+` zu trennen. Nicht jeder Befehl erscheint in jedem
Menü; das ist eine Anzeigegrenze, keine zusätzliche Wirkung.

**Probe_Notizen zu Führungslinien (abgebrochen nach drei Ansätzen):** `command_values`
meldete „Unknown command, no values returned“; Controller und Seite boten keine Grid/Guide-
Eigenschaften und `getViewSettings` fehlt; `ViewData` war leer. Ein Bildvergleich ohne vorhandene
Führungslinie blieb ebenfalls ohne erkennbaren Unterschied. `.uno:HelplinesVisible` steht daher in
der Installation und wird aufgerufen, aber nicht als bildprüf verifiziert ausgegeben.

## 7.2 Zugriffstasten

Alt zeigt Buchstaben (`keytips.rs`). `Tips::press` nimmt nur ASCII an; PowerPoint nutzt Ä, Ö, Ü.

1. `Key::name()` kennt Umlaute nicht. Statt der Taste das Textereignis auswerten:
   `egui::Event::Text("ä")`, in Großbuchstaben gewandelt, zusätzlich an die Suche geben.
2. In `press` die Prüfung `is_ascii_alphanumeric` durch `is_alphanumeric` ersetzen.
3. Kommt bei gehaltenem Alt kein Textereignis (Versuch auf deutscher Tastatur), bei `K` für
   „Übergänge“ bleiben.

Zugriffstasten aus den eckigen Klammern der Spezifikation übernehmen, soweit eindeutig.

**Umgesetzt und geprüft:** Textereignisse werden in Großbuchstaben gewandelt und
akzeptieren `is_alphanumeric`; das gilt für den direkten Alt+Text-Weg und für
ausgeklappte Tipps. Deutsch verwendet für „Übergänge“ jetzt `Ä` statt `K`.
`cargo test -p app --test impress_comfort -- --nocapture --test-threads=1`
bestand zuletzt mit 5 Tests (`target/impress-comfort-current.log`). Alt und F10 zeigten `D R I U Ä V L P F`; beide
`Event::Text("ä")`-Wege öffneten die Übergänge. Auf Start waren 22 Befehlstipps
sichtbar, ohne doppelte oder präfixkollidierende Kürzel. `out/impress-keytips.png`
wurde angesehen. `keytips.rs` ist seit dem Audit auch in der i18n-Quellenliste registriert;
der genaue Test `i18n::tests::every_key_in_the_code_exists` bestand danach in
`target/i18n-keytips-registration.log`.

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
| `missing-section` | Abschnitte | Namen und Grenzen in LibreOffice Impress bearbeiten; keine Abfrage-API etabliert. |

Schlüssel, die es schon gibt, wiederverwenden.

**Geprüft:** Derselbe `impress_comfort`-Lauf fand für „Abschnitte“, „SmartArt“,
„Morphen“ und „Aufzeichnen“ jeweils den lokalisierten Fehlentext und die
Alternativangabe. Abschnitte bleiben wegen der nicht etablierten Abfrage von
Namen und Grenzen ausdrücklich nicht verfügbar.

## 7.4 Austausch mit PowerPoint prüfen

Muster: `examples/roundtrip` und `tools/word-probe.ps1`. Neu `tools/powerpoint-probe.ps1`: öffnet
eine `.pptx` über COM (`PowerPoint.Application`), zählt Folien, Formen je Folie, Übergänge und
Notizen und schreibt JSON.

Prüfdokument: Titelfolie, Aufzählung mit zwei Ebenen, Tabelle, Bild, drei Formen (eine gedreht),
Gruppe, Übergang, Notiz, Fußzeile, verborgene Folie. Ergebnis je Merkmal in einer Tabelle hier
festhalten, auch was verloren geht.

**Ausgeführt unter Windows mit PowerPoint 16.0:** Ein Prüfdokument wurde über COM erzeugt,
mit `cargo run -p engine-host --example roundtrip -- … pptx` unverändert durch LibreOffice
gespeichert und vor sowie nachher mit `tools/powerpoint-probe.ps1` ausgelesen. Die JSON-Ergebnisse
lagen in `target/powerpoint-source.json` und `target/powerpoint-libreoffice.json`.

| Merkmal | Ergebnis nach dem LibreOffice-Roundtrip |
|---|---|
| Titelfolie und Texte | Erhalten. |
| Aufzählung mit zwei Ebenen | Absatz-IndentLevel 1 und 2 erhalten. |
| Tabelle | 3 × 3 Zeilen und Spalten erhalten. |
| Bild | Als Picture (Typ 13) erhalten. |
| Drei Formen, eine gedreht | Formen und Drehung um 30° erhalten. |
| Gruppe | Gruppe mit zwei Unterformen erhalten. |
| Übergang | **Effekt verloren:** EntryEffect 513 wird 0. Dauer 0,7 s und AdvanceOnClick bleiben erhalten. |
| Notiz | „Sprechernotiz“ erhalten; automatische Foliennummern sind in der Probe herausgefiltert. |
| Fußzeile | Text und Sichtbarkeit erhalten. |
| Verborgene Folie | Hidden bleibt true. |

Formnamen werden lokalisiert und Geometrie minimal gerundet; das ist kein inhaltlicher Verlust.

**Zusätzlicher Formelnachweis:** `impress_formula.rs` exportiert eine echte Math-Formel als
PPTX mit nativem OMML (`m:oMath`, `m:sSup` und x/y/z) sowie EMF-Fallback. PowerPoint 16.0
erkennt über COM `TextFrame2.TextRange.MathZones(1,1)` einen Math-Textbereich; das Protokoll
liegt in `target/formula-powerpoint-probe.log`. LibreOffice 26.8.4 importiert das
AlternateContent jedoch als `CustomShape` (Typ 33), nicht als editierbares Math-OLE. Der
native PowerPoint-Export ist damit belegt, ein editierbarer LibreOffice-PPTX-Roundtrip
hingegen ausdrücklich **nicht**. Die ODP-Strecke mit MathML, exaktem StarMath-Quelltext,
erneutem Öffnen/Bearbeiten und Undo/Redo ist vollständig getestet.

## 7.5 Geschwindigkeit messen

| Messung | Ziel |
|---|---|
| Taste bis neue Kachel auf der Folie (Muster: `typing_latency` in `tests/editor.rs`) | 95 % unter 50 ms |
| Miniaturen nach einer Änderung | nicht mehr als eine Anfrage je Folie und 0,3 s |
| Wechsel der Folie in der Vorführung, Bild vorgeladen | unter 50 ms bis zum ersten Bild |
| Öffnen, 100 Folien | erste Folie unter 3 s, Bedienung nicht blockiert |

### Gemessen unter Windows mit LibreOffice 26.8.4

Alle Werte stammen aus dem alleinigen seriellen Release-Lauf
`target/impress-performance-final-all.log` (**4/4 Messprogramme abgeschlossen**), ohne
parallele Builds oder andere LibreOffice-Tests. Die Uhr läuft mit `Instant`, nicht
mit der in kittest beschleunigten UI-Zeit.

| Messung | Ergebnis | Bewertung |
|---|---:|---|
| 60 Tasten bis zur neuen Kachel | Median 10,708 ms; **p95 14,360 ms**; Maximum 113,616 ms | p95-Ziel unter 50 ms erreicht; der einzelne Ausreißer wird nicht verschwiegen. |
| Miniatur nach einer Textänderung | 2 Invalidierungen, **1 Request**, frische Antwort nach **157,642 ms** | Ziel erreicht; 30 weitere Frames erzeugten kein Duplikat, die andere Folie hatte 0 Requests. |
| Vorgeladener Show-Wechsel | **1,866 ms** von Pfeiltaste bis erstes Paint | Ziel unter 50 ms erreicht; beide Bilder waren nachweisbar vorher im Cache. |
| 100 Folien, Engine läuft bereits | erste vollständige Folie **1,148 s**, alle Metadaten 1,268 s | 3-s-Ziel in diesem gesonderten Fall erreicht; 557 UI-Schritte während des Ladens, längster Schritt 6,797 ms. |
| Dieselbe FODP mit Engine-Kaltstart | erste vollständige Folie **3,567 s**; warmer Wiederholungs-Kaltstart 3,646 s | Der gesondert ausgewiesene echte Kaltstart erreicht 3 s in diesem Lauf **nicht**. |
| Normalisierte ODP mit Engine-Kaltstart | erste vollständige Folie **5,119 s** | Ebenfalls über 3 s; die kleinere ZIP-Datei ist nicht schneller. |

Zur Öffnungsoptimierung nutzt `part_info` den bereits enthaltenen Foliennamen,
statt ihn nochmals abzufragen. `Opened` überträgt die aktuelle Folie; sichtbare
Kacheln haben Vorrang vor Schriften und der vollständigen Folienliste. Die
Initialisierung invalidiert diese frühen Kacheln nicht. Ein Fallback nach zehn
**Wanduhrsekunden** verhindert dauerhaft fehlende Metadaten. Miniaturen werden
150 ms nach der ersten noch nicht bedienten Invalidierung gebündelt; spätere
Impulse derselben Änderung ersetzen die Generation, statt einen doppelten Request
auszulösen. Eine während des Requests kommende Änderung markiert die alte Antwort
als veraltet und erzwingt eine neue.

Die Messprogramme sind `impress_typing_latency`,
`thumbnail_requests_are_deduplicated_and_timed`,
`preloaded_show_slide_changes_to_first_paint` und `open_hundred_slide_formats`.
Sie bleiben wegen maschinenabhängiger Zeiten als `#[ignore = "measurement"]`
kennzeichnet; die Deduplizierung wird zusätzlich assertiert.

**Kaltstart-Audit:** Die zunächst scheinbare 1,30-s-Lücke nach `start through size` war ein
Trace-scope-Fehler: Diese Meldung verwendet eine eigene Uhr und lässt den Engine-Boot außen vor.
Boot und Ladestufe erklären zusammen den beobachteten Open-State auf etwa 23 ms genau; vom
Open-State bis zur ersten vollständigen Folie vergingen nur 178,110 ms, davon 171,232 ms in
echten Paint-Batches. Es gibt damit keine versteckte App-/Metadaten-Runde, deren Entfernung das
Ziel sicher erreichen würde. Die offizielle Loader-Quelle bestätigt außerdem, dass `documentLoad`
bereits `documentLoadWithOptions(null)` mit standardmäßig deaktivierten Makros verwendet. Die
installierte Engine lädt mangels vorhandener `sofficeapp.dll` bereits die einzige vorhandene
`mergedlo.dll`; auch hier bleibt keine alternative Bootstrap-Bibliothek. Das 3-s-Kaltstartziel
bleibt deshalb offen und wird nicht durch den laufenden Engine-Fall ersetzt.

Der vollständige serielle Abnahme-Lauf `target/workspace-final-retry.log` endete unterdessen mit
**Exitcode 0**, einschließlich Writer, Impress, Engine-Host, `lok`, Protokoll und Doc-Tests.

## 7.6 Linux und macOS

1. CI aus 0.2 laufen lassen, sobald es ein Remote gibt.
2. `tests/slides.rs` der Engine ist der erste Prüfstein: Lädt die Präsentation ohne den
   Windows-Weg, reicht der direkte Aufruf.
3. macOS verlangt Fensteraufrufe auf dem Hauptthread. Bleibt das Laden stehen, den Hauptthread der
   Engine für LibreOffice freihalten und `run` für macOS entsprechend bauen. Erst mit einem
   echten Gerät entscheiden.
4. Vorführfenster unter Wayland: Vollbild ja, feste Lage nein; 5.7 im Fenster anbieten.

Nichts als unterstützt bezeichnen, was hier nicht gelaufen ist.

**Plattformstand:** Alle genannten Anwendungs-, COM- und Performance-Nachweise
stammen von Windows mit LibreOffice 26.8.4 und PowerPoint 16.0. `.github/workflows/ci.yml`
enthält Writer, Impress und `python3-uno` für einen künftigen Linux-Lauf; ein
Remote-Lauf hat nicht stattgefunden. Linux, macOS, Wayland, native
Mehrfenster-Vollbilddarstellung und die Positionierung auf einem zweiten
Bildschirm sind daher **nicht als geprüft oder unterstützt ausgewiesen**. Die
vorhandenen Tests verwenden unter kittest eingebettete Viewports; native
Viewport-Eingaben und Fensterplatzierung bleiben offen.
