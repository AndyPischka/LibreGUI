# Umsetzungsplan: Impress-Oberfläche

Stand: 2026-12-27. Grundlagen: [Spezifikation PowerPoint](../spec/powerpoint-oberflaeche.md),
[Plan der Writer-Oberfläche](writer-gui.md), LibreOffice 26.8.4 unter Windows.

LibreGUI bekommt eine zweite Dokumentart: Präsentationen. Es bleibt ein Programm
(`libregui`) mit einer Engine. Aussehen und Bedienung folgen PowerPoint, fehlende
Vorgaben folgen LibreOffice.

## So wird mit dem Plan gearbeitet

Der Plan besteht aus kleinen Aufgaben. Jede ist für sich lösbar.

1. Diese Datei ganz lesen.
2. [Referenz](impress/referenz.md) lesen. Nur Befehle benutzen, die dort stehen.
3. Die nächste offene Aufgabe aus der [Aufgabenliste](#aufgabenliste) nehmen und nur
   ihre Datei lesen. Die Reihenfolge einhalten.
4. Schritte der Aufgabe der Reihe nach ausführen.
5. Prüfen (siehe [Prüfbefehle](#prüfbefehle)). Erst wenn „Fertig, wenn“ erfüllt ist,
   in der Aufgabenliste `[ ]` durch `[x]` ersetzen.

Kennzeichen im Plan:

| Zeichen | Bedeutung |
|---|---|
| **geprüft** | am 2026-12-27 mit LibreOffice 26.8.4 unter Windows ausgeführt |
| **Entwurf** | Code ist nicht kompiliert; Namen und Typen beim Einbau prüfen |
| **Versuch** | Ausgang unbekannt; die Aufgabe nennt einen Ersatzweg |

## Vorbedingung

Im Arbeitsverzeichnis lag beim Schreiben des Plans unfertige Arbeit an der
Writer-Oberfläche (neues Menüband, `glyphs.rs`, `features.rs`). **Erst beginnen, wenn sie
committet ist** und die Prüfbefehle ohne Fehler laufen. Dann einen Branch anlegen:
`git switch -c impress`.

Der Plan nennt Funktionen mit Namen statt Zeilennummern. Finden mit
`rg -n "fn perform_cmd" crates/app/src`.

## Regeln für jede Aufgabe

1. **Nichts erfinden.** Einen UNO-Befehl, der nicht in der Referenz steht, zuerst mit dem
   Probierprogramm testen (Referenz, Abschnitt 1).
2. **Deutsch und Englisch zusammen.** Jeder sichtbare Text steht in
   `crates/app/locales/de.ftl` und `en.ftl` unter demselben Schlüssel. Kein Text im Code.
   Jeder Befehl braucht einen Namen und `.hint` mit Punkt am Ende.
3. **Lizenzkopf.** Jede neue Quelldatei beginnt mit den drei Zeilen zur MPL, wie
   `crates/app/src/view.rs`.
4. **Writer darf sich nicht ändern.** Neues Verhalten hängt immer an
   `self.kind == DocKind::Slides`.
5. **Keine LibreOffice-Dialoge.** Befehle, die einen Dialog öffnen, nie senden. Sie öffnen
   unsichtbare Fenster und blockieren.
6. **Kein `unwrap()`** auf Werte, die von LibreOffice, aus Dateien oder vom Nutzer kommen.
7. **Neue Dateien in `crates/app/src`** in `lib.rs` als `mod` eintragen und in `i18n.rs`
   im Test `every_key_in_the_code_exists` mit `include_str!` ergänzen.
8. **Standardformat ist `.odp`.** `.pptx` bleibt `.pptx`, wenn es so geöffnet wurde.
9. **Je Aufgabe ein Test**, der mit echtem LibreOffice die Wirkung prüft, möglichst an der
   gespeicherten Datei.
10. **Plattformen:** Nur unter Windows Geprüftes nicht als „läuft unter Linux“ bezeichnen.
11. **Nach drei erfolglosen Versuchen** an demselben Fehler anhalten und unter der Aufgabe
    notieren, was versucht wurde und welche Meldung kam.

## Prüfbefehle

Während der Arbeit, schnell:

```sh
cargo fmt --all
cargo clippy -p app --all-targets -- -D warnings
cargo test -p app --lib
cargo test -p app --test slides
```

Vor dem Abhaken, vollständig:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Meldet der Linker `LNK1102` (zu wenig Speicher), mit `-j 2` wiederholen und andere Builds
abwarten. Das ist kein Fehler im Code. Bilder aus Tests liegen in `out/`; bei jeder
sichtbaren Änderung eines ansehen.

## Aufbau

```text
app (egui)                 protocol              engine-host            lok              LibreOffice
Editor.kind = Slides  -->  Request/Edit     -->  apply(), slides.rs --> ui_thread::run --> Fenster-Thread
Miniaturen, Folie     <--  Reply::Slides,   <--  notification()     <-- Rückrufe
                           Thumbnail, Tile
                                                 handler.py + pythonpath/libregui_slides.py  (libregui:...)
```

| Teil | Wo | Aufgabe |
|---|---|---|
| Fenster-Thread | `crates/lok/src/ui_thread.rs` | alle Aufrufe auf LibreOffices eigenem Thread |
| Folien der Engine | `crates/engine-host/src/slides.rs` | Folienliste, Kacheln, Miniaturen |
| Hilfsbefehle | `crates/engine-host/helper/pythonpath/libregui_slides.py` | Übergang, Hintergrund, Notizen, Bilder, Animation |
| Miniaturen | `crates/app/src/thumbnails.rs` | linke Leiste |
| Folienbefehle | `crates/app/src/slide_commands.rs` (neu in M4) | Befehlstabelle |
| Vorführung | `crates/app/src/show.rs` (neu in M5) | Bildschirmpräsentation |

### Drei Entscheidungen, die alles Weitere bestimmen

1. **LibreOffice wird unter Windows nur auf seinem Fenster-Thread aufgerufen.** Sonst
   bleibt schon das Laden einer Präsentation für immer stehen. Geprüft; die Tests der
   Writer-Oberfläche laufen damit weiter. Siehe [ADR 0004](../adr/0004-fensterthread.md).
2. **Bewegen, Vergrößern und Drehen rechnet die GUI** und sendet beim Loslassen ein
   `.uno:TransformDialog`. Mausziehen über LibreOfficeKit bewegt keine Formen (geprüft).
3. **Die Bildschirmpräsentation zeigt Bilder**, die LibreOffice je Folie exportiert.
   Übergänge zeichnet `egui`. Die Vorführfunktion von LibreOfficeKit lieferte im Versuch
   nur leere Bilder, und Kacheln enthalten Platzhaltertexte und Rechtschreibwellen.

### Fertige Patches

Der Grundstock ist geschrieben, kompiliert und getestet. Die Patches passten am
2026-12-27 auf Commit `a03fb1f`. Auf dem Arbeitsstand vom selben Abend gab es einen Konflikt
aus zwei hinzugefügten Zeilen (Aufgabe 1.1 beschreibt ihn). Je weiter der Code sich seitdem
geändert hat, desto eher kommen weitere dazu. Dann gilt: Bei reinen Ergänzungen beide Seiten
behalten; hat eine Seite Code umgebaut, die umgebaute Fassung nehmen und die Ergänzung des
Patches dort neu einsetzen.

| Datei | Inhalt | Geprüft mit |
|---|---|---|
| [01-fensterthread.patch](impress/patches/01-fensterthread.patch) | `lok`: Aufrufe auf dem Fenster-Thread | Writer-Tests `editor`, `interface`, `comfort`, `review`, `dialogs`; Kacheltest der Engine |
| [02-engine-folien.patch](impress/patches/02-engine-folien.patch) | LOK-Funktionen, Protokoll, Engine, Hilfsbefehle, Vorlage, Probierprogramm | Clippy, `tests/slides.rs`; Hilfsbefehle einzeln am echten Dokument |
| [03-oberflaeche-folien.patch](impress/patches/03-oberflaeche-folien.patch) | Dokumentart in der GUI, Folienansicht, Miniaturen, Speichern | Clippy, `crates/app/tests/slides.rs` |

## Aufgabenliste

Umfang: S = eine Funktion, M = eine Datei, L = mehrere Dateien.

### [M0: Grundlage](impress/m0-grundlage.md)
- [ ] 0.1 Fenster-Thread einbauen (S)
- [x] 0.2 CI für Impress (S)
- [x] 0.3 ADR 0004 schreiben (S)

### [M1: Folien öffnen, zeigen, speichern](impress/m1-folien.md)
- [x] 1.1 Engine-Patch einbauen (S)
- [x] 1.2 Oberflächen-Patch einbauen (S)
- [x] 1.3 „Neue Präsentation“ im Menü (S)
- [x] 1.4 Folie an das Fenster anpassen (S)
- [x] 1.5 Statusleiste und Titel (S)
- [x] 1.6 Öffnen, Speichern, Sicherung prüfen (M)

### [M2: Mit Folien arbeiten](impress/m2-miniaturen.md)
- [x] 2.1 Folienbefehle (M)
- [x] 2.2 Tastatur für Folien (S)
- [x] 2.3 Mehrere Folien markieren (M)
- [x] 2.4 Folien durch Ziehen verschieben (M)
- [x] 2.5 Kontextmenü der Miniaturen (S)

### [M3: Objekte und Text](impress/m3-objekte.md)
- [x] 3.1 Auswahl vollständig übertragen (M)
- [x] 3.2 Auswahlrahmen und Griffe (M)
- [x] 3.3 Verschieben (M)
- [x] 3.4 Größe ändern (M)
- [x] 3.5 Drehen (S)
- [x] 3.6 Tastatur für Objekte (M)
- [x] 3.7 Kontextmenüs der Folie (S)

### [M4: Menüband und Dialoge](impress/m4-menueband.md)
- [x] 4.1 Befehle nach Dokumentart trennen (M)
- [x] 4.2 Register je Dokumentart (M)
- [x] 4.3 Register Start (M)
- [x] 4.4 Layoutkatalog (S)
- [x] 4.5 Register Einfügen und Formenkatalog (M)
- [x] 4.6 Register Entwurf (M)
- [x] 4.7 Register Formformat (M)
- [x] 4.8 Bild und Tabelle (M)
- [x] 4.9 Dialog „Größe und Position“ (M)
- [x] 4.10 Dialog „Kopf- und Fußzeile“ (M)
- [x] 4.11 Überprüfen: Kommentare und Suche (M)

### [M5: Übergänge, Notizen, Vorführung](impress/m5-vorfuehrung.md)
- [x] 5.1 Folieneigenschaften in der GUI (M)
- [x] 5.2 Register Übergänge (M)
- [x] 5.3 Notizenbereich (M)
- [x] 5.4 Folienbilder erzeugen (M)
- [x] 5.5 Bildschirmpräsentation (L)
- [x] 5.6 Übergänge zeichnen (M)
- [x] 5.7 Referentenansicht (M)

### [M6: Animationen und weitere Ansichten](impress/m6-animationen.md)
- [x] 6.1 Register Animationen (M)
- [x] 6.2 Animationsbereich (M)
- [x] 6.3 Animationen in der Vorführung (M, Versuch)
- [x] 6.4 Foliensortierung (M)
- [x] 6.5 Folienmaster (M)
- [x] 6.6 Designs (M, Versuch)
- [x] 6.7 Abschnitte (S)

### [M7: Abschluss](impress/m7-abschluss.md)
- [x] 7.1 Tastenbelegung vollständig (M)
- [x] 7.2 Zugriffstasten (M)
- [x] 7.3 Hinweise auf fehlende Funktionen (S)
- [x] 7.4 Austausch mit PowerPoint prüfen (M)
- [ ] 7.5 Geschwindigkeit messen (S)
- [ ] 7.6 Linux und macOS (L)

**Audit-Stand und Evidenzgrenzen:** Die Häkchen beruhen auf den in den Meilensteinen genannten
Tests und dem erfolgreichen seriellen Lauf `target/workspace-final-retry.log`. Bei 5.5 und 5.7
sind die Viewports in kittest eingebettet; native Mehrfenster-Vollbilddarstellung und die Platzierung
auf einem zweiten Bildschirm werden nicht als geprüft ausgegeben. Bei 7.1 und 7.2 wurden echte
`egui`-Events, aber keine physische deutsche Tastatur verwendet. Offen bleibt 0.1 wegen der in
`m0-grundlage.md` dokumentierten Bootstrap-Regelabweichung, 7.5 wegen des echten Kaltstarts über
3 s und 7.6 weil keine remote Linux-/macOS-Läufe stattgefunden haben.

Nach M3 lässt sich eine einfache Präsentation erstellen, nach M5 auch vorführen.

## Nicht im Umfang

Diese Teile der Spezifikation werden nicht gebaut, weil LibreOffice sie nicht hat, ein
Onlinedienst nötig ist oder der Aufwand den Nutzen übersteigt:

SmartArt · Übergang „Morphen“ · Designer · Cameo und Aufzeichnen · 3D-Modelle ·
Piktogramme · Formulare · Diktieren, Übersetzen, Untertitel · Coach · gemeinsame
Bearbeitung · Add-Ins · Zoom-Objekte · Präsentationen vergleichen · künstlerische
Bildeffekte · Export als Video · Fotoalbum.

Die geläufigen davon findet die Befehlssuche und nennt einen anderen Weg (Aufgabe 7.3).
Zurückgestellt, aber möglich: Diagramme bearbeiten, Audio und Video, intelligente
Führungslinien, Handzettelmaster, zielgruppenorientierte Präsentationen, Freihand.

## Risiken

| Risiko | Folge | Vorgehen |
|---|---|---|
| Suche nach dem Fenster-Thread hängt an der Fensterklasse `SALCOMWND` | bricht mit einer neuen LibreOffice-Version | `attach()` meldet `false`; der Test `tests/slides.rs` der Engine fällt auf |
| Animationen in der Vorführung (6.3) | nur ganze Folien | Folie im Endzustand zeigen |
| Designs auf bestehende Dokumente (6.6) | nur bei neuen Präsentationen | „Neue Präsentation aus Design“ |
| Linux und macOS ungetestet | Laden oder Zeichnen kann scheitern | CI ab Aufgabe 0.2 |
| Fonts in Platzhaltern (Vorlage nutzt LibreOffices Standard) | sieht anders aus als PowerPoint | Vorlage in 4.6 anpassen |
