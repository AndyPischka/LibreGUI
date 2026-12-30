# Umsetzungsplan: LibreGUI für Calc

Dieser Plan baut ein neues Programm `libregui-calc`: eine Tabellenkalkulation, die
aussieht und sich bedient wie Excel und mit LibreOffice Calc rechnet.

Er ist für kleine Sprachmodelle geschrieben. Du musst nichts entwerfen: Der
gesamte Code liegt bei, ist übersetzt und gegen ein echtes LibreOffice 26.8 unter
Windows getestet. Du kopierst Dateien, wendest Änderungen an und führst die
Prüfbefehle aus.

## So arbeitest du

1. Bearbeite **einen Auftrag pro Sitzung**. Lies nur diese Seite und die Datei
   des Auftrags.
2. Halte die Reihenfolge der Tabelle ein. Spätere Aufträge suchen nach Text, den
   frühere eingefügt haben.
3. Führe am Ende die Befehle unter „Prüfen“ aus. Erst wenn alle bestehen, ist der
   Auftrag fertig.
4. Trage das Ergebnis in die Spalte „Stand“ ein: `fertig` oder
   `offen: <Fehlermeldung in einer Zeile>`.
5. Schlägt etwas fehl, sieh in [FEHLER.md](FEHLER.md) nach. Steht es dort nicht:
   **höre auf und melde die Ausgabe wörtlich.** Rate nicht.

## Aufträge

| Auftrag | Inhalt | Stand |
|---|---|---|
| [AP1](AP1-vorbereitung.md) | Ausgangslage prüfen | fertig |
| [AP2](AP2-engine.md) | Engine: Tabellen laden, zeichnen, steuern | fertig |
| [AP3](AP3-app-bibliothek.md) | Bausteine des Writer-Programms freigeben | fertig |
| [AP4](AP4-fenster.md) | Das Fenster: Raster, Menüband, Dialoge | fertig |
| Karten K01 bis K21 | je eine weitere Funktion, siehe unten | fertig |
| [AP5](AP5-projekt.md) | Automatische Prüfung, Entscheidung festhalten, README | fertig |
| [AP6](AP6-abnahme.md) | Abnahme von Hand | fertig (Windows) |
| [AP7](AP7-weiterbau.md) | Eigene Karten schreiben; geprüfte Befehle | fertig |
| [AP8](AP8-next.md) | What needs design first | in progress: items 1 and 6 done |

### Karten

| Karte | Funktion | Ergebnis |
|---|---|---|
| [K01](karten/K01-fuellen-strg-u-strg-r.md) | Füllen (Strg+U, Strg+R) | Vier Befehle füllen die Auswahl von der ersten Zelle aus nach unten, rechts, oben oder links. |
| [K02](karten/K02-zellen-einfuegen-und-loeschen-mit-versch.md) | Zellen einfügen und löschen mit Verschieben | Einzelne Zellen einfügen oder löschen; der Rest rückt nach. |
| [K03](karten/K03-durchgestrichen-hoch-und-tiefgestellt-do.md) | Durchgestrichen, hoch- und tiefgestellt, doppelt unterstrichen | Ein Menü mit vier Schrifteffekten. |
| [K04](karten/K04-einzelne-spurpfeile-entfernen.md) | Einzelne Spurpfeile entfernen | „Pfeile entfernen“ wird ein Menü mit drei Einträgen. |
| [K05](karten/K05-seitenumbrueche.md) | Seitenumbrüche | Umbrüche einfügen, entfernen und alle zurücksetzen. |
| [K06](karten/K06-bedingte-formatierung.md) | Bedingte Formatierung | Ein Formular legt eine Regel mit einer von drei Farben an; ein zweiter Befehl löscht die Regeln der Auswahl. |
| [K07](karten/K07-kopf-und-fusszeile.md) | Kopf- und Fußzeile | Ein Formular liest und setzt die sechs Felder. |
| [K08](karten/K08-sortieren-nach-mehreren-spalten.md) | Sortieren nach mehreren Spalten | Ein Formular mit bis zu drei Spalten, angegeben als Buchstaben. |
| [K09](karten/K09-teilergebnisse.md) | Teilergebnisse | Fügt bei jedem Wechsel in einer Spalte eine Summe ein; ein zweiter Befehl entfernt sie. |
| [K10](karten/K10-suchen-und-ersetzen.md) | Suchen und Ersetzen | Zwei Formulare: weitersuchen ab der aktiven Zelle, und alles ersetzen. |
| [K11](karten/K11-namen-loeschen.md) | Namen löschen | Löscht einen Namen, den man eintippt. |
| [K12](karten/K12-auswahlliste-der-datenueberpruefung-alt.md) | Auswahlliste der Datenüberprüfung (Alt+Pfeil unten) | Alt+Pfeil unten zeigt bei einer Zelle mit erlaubter Liste die Einträge; ein Klick trägt den Eintrag ein. |
| [K13](karten/K13-weitere-diagrammtypen.md) | Weitere Diagrammtypen | Ring- und Netzdiagramm. |
| [K14](karten/K14-pivottable.md) | PivotTable | Ersetzt durch „PivotTable erstellen“ mit Feldliste wie in Excel, siehe `crates/calc/src/pivot.rs`. |
| [K15](karten/K15-zellenformatvorlagen.md) | Zellenformatvorlagen | Gut, Neutral, Schlecht, Überschrift, Ergebnis und Standard. |
| [K16](karten/K16-an-seiten-anpassen.md) | An Seiten anpassen | Das Blatt auf eine Seite oder auf eine Seitenbreite verkleinern. |
| [K17](karten/K17-autosumme-mit-anderen-funktionen.md) | AutoSumme mit anderen Funktionen | Mittelwert, Anzahl, Maximum und Minimum schreiben eine Formel unter die Zahlen. |
| [K18](karten/K18-hyperlink.md) | Hyperlink | Schreibt einen Link mit eigenem Text in die Zelle. |
| [K19](karten/K19-zuletzt-verwendete-dateien.md) | Zuletzt verwendete Dateien | Ein Untermenü im Menü „Datei“ öffnet eine der letzten Dateien. |
| [K20](karten/K20-dunkles-design.md) | Dunkles Design | Ein Befehl schaltet zwischen hellem und dunklem Fenster um; das Blatt bleibt weiß. |
| [K21](karten/K21-funktion-einfuegen-fx-umschalt-f3.md) | Funktion einfügen (fx, Umschalt+F3) | Ein Dialog mit Suche über alle Funktionen von Calc; OK schreibt den Anfang der Formel in die Bearbeitungsleiste. |

Nach AP4 läuft das Programm bereits mit: Eingabe, Auswahl, Formatierung, Rahmen,
Zahlenformaten, Zeilen und Spalten, Blättern, Sortieren, Filtern, Diagrammen,
Druckbereich, Namen, Zielwertsuche, Datenüberprüfung, Notizen, Blattschutz,
Fixieren, Zoom, Öffnen, Speichern, PDF und Wiederherstellung nach einem Absturz.

## Feste Regeln

| Regel | Grund |
|---|---|
| Ändere nur Dateien, die der Auftrag nennt. | Writer und Impress sollen gleich bleiben. |
| Öffne nie einen Dialog, eine Liste oder ein Menü **von LibreOffice**. | LibreOffice wartet dann auf eine Antwort, die nie kommt, und hängt. Dialoge baut immer `crates/calc`. |
| Jeder sichtbare Text steht in `de.ftl` **und** `en.ftl`. | Ein Test vergleicht beide Dateien. |
| Kein `unwrap()` und kein `expect()` außerhalb von Tests. | Das Fenster darf nicht abstürzen. |
| Kommentare im Code auf Englisch, Texte dieses Plans auf Deutsch. | So ist es im ganzen Projekt. |
| Lösche oder ändere keinen Test, damit er besteht. | Dann prüft er nichts mehr. |
| Kein `cargo fmt --all`, nur `cargo fmt -p calc`. | Es würde fremde Dateien umschreiben. |
| Kein Commit ohne Auftrag des Menschen. | |

## Wie das Programm aufgebaut ist

```text
libregui-calc            Fenster (crates/calc), nutzt Bausteine aus crates/app
   |  Nachrichten aus crates/protocol über stdin und stdout
libregui-calc --engine   Engine (crates/engine-host), lädt LibreOffice
   |  LibreOfficeKit (crates/lok, crates/lok-sys)
LibreOffice Calc
   |  UNO
libregui_calc.py         Python-Funktionen für alles, was kein UNO-Befehl kann
```

| Datei in `crates/calc/src` | Aufgabe |
|---|---|
| `commands.rs` | Tabelle aller Befehle |
| `ribbon.rs` | Tabelle des Menübands und wie es gezeichnet wird |
| `forms.rs` | Tabelle einfacher Dialoge |
| `format.rs` | Dialog „Zellen formatieren“ |
| `filter.rs` | Liste hinter dem Filterknopf |
| `grid.rs` | Raster: Köpfe, Kacheln, Auswahl, Bildlauf, Maus |
| `lines.rs` | rechnet zwischen Zeile oder Spalte und Pixeln um |
| `lib.rs` | Fenster: Dateien, Nachrichten, Bearbeitungsleiste, Blattregister |

Eine neue Funktion ist fast immer: eine Zeile in `commands.rs`, eine Stelle in
`ribbon.rs`, zwei Texte und ein Test. Genau das tun die Karten.
