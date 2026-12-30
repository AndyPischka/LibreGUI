# Nutzertest: Umstieg von Word

Anleitung für die Person, die den Test leitet. Grundlage sind die Zielwerte aus
[Abschnitt 2 der Spezifikation](../spec/writer-gui.md). Der Test ist noch nicht
durchgeführt.

## Ziele

| Kriterium | Ziel | So wird gemessen |
|---|---|---|
| Aufgaben ohne Hilfe gelöst | mindestens 90 % | 5 Personen × 10 Aufgaben: mindestens 45 von 50 |
| Richtige Registerkarte beim ersten Versuch | mindestens 80 % | erste geöffnete Registerkarte je Aufgabe |
| Zeit gegenüber Word | höchstens 1,25-fach | Summe LibreGUI ÷ Summe Word, nur Aufgaben, die in beiden gelöst wurden |
| Taste bis sichtbares Zeichen | höchstens 50 ms (95 %) | automatisch, ohne Testpersonen (unten) |

## Teilnehmer

- Vorabtest mit ein bis zwei Personen. Er prüft vor allem die Aufgabentexte und
  den Ablauf. Seine Werte zählen nicht.
- Haupttest mit fünf Personen, die Word regelmäßig nutzen und LibreGUI nicht
  kennen.
- Keine Einweisung. In den Notizen stehen nur Kürzel (P1 bis P5), keine Namen.
  Bildschirm oder Ton nur mit Einverständnis aufzeichnen.

## Vorbereitung

1. Rechner mit LibreOffice 26.8, deutschem Word und deutscher Tastatur.
2. LibreGUI bauen: `cargo build --release -p writer -p impress`. Die Programme
   liegen dann unter `target\release` (`writer.exe`, `impress.exe`). Die
   Oberfläche folgt der Systemsprache; `LIBREGUI_LANG=en` stellt auf Englisch.
3. Einmal selbst alle zehn Aufgaben durchspielen.
4. Latenz messen:
   `cargo test --release -p writer --test editor -- --ignored --nocapture`

**Vor jeder Person:**

- Den Ordner [material/de](material/de) (oder [material/en](material/en)) zweimal
  frisch kopieren, einmal für Word, einmal für LibreGUI.
- LibreGUI beenden, dann unter `%LOCALAPPDATA%\LibreGUI` die Dateien
  `recent*.txt` und `settings.json` löschen.
- Bietet LibreGUI beim Start eine Wiederherstellung an: verwerfen.

## Ablauf

Jede Person löst alle Aufgaben in beiden Programmen. P1, P3 und P5 beginnen mit
Word, P2 und P4 mit LibreGUI; so hebt sich der Übungseffekt ungefähr auf.

Die Aufgaben einzeln vorlegen, auf Papier. Die Zeit läuft vom Ende des Lesens
bis zum Ergebnis.

Sagen Sie zu Beginn: „Wir testen das Programm, nicht Sie. Sagen Sie bitte laut,
was Sie suchen und erwarten. Helfen werde ich nicht.“

**Wertung**

- *Gelöst:* Das Ergebnis ist erreicht, ohne Hilfe, innerhalb von fünf Minuten.
  Ein Hinweis der Testleitung macht die Aufgabe zu „nicht gelöst“.
- *Registerkarte:* die erste, die nach dem Lesen geöffnet wird. Die schon offene
  Registerkarte Start zählt, wenn die Person darin handelt. Wer ohne
  Registerkarte ans Ziel kommt (Tastenkürzel, rechte Maustaste, Befehlssuche),
  zählt für dieses Kriterium nicht mit.

## Aufgaben für die Testpersonen

### Deutsch

1. Schreiben Sie einen kurzen Brief (Anschrift, Betreff, zwei Sätze, Gruß) und
   speichern Sie ihn. Speichern Sie ihn dann so, dass jemand mit Word ihn öffnen
   kann.
2. Öffnen Sie „bericht“. Machen Sie „Ausgangslage“, „Vorschlag“ und „Nächste
   Schritte“ zu Überschriften und setzen Sie an den Anfang ein
   Inhaltsverzeichnis.
3. Legen Sie am Ende des Berichts eine Tabelle mit zwei Spalten und drei Zeilen
   an und füllen Sie sie. Ergänzen Sie danach eine vierte Zeile.
4. Fügen Sie das Bild „bild“ ein und lassen Sie den Text darum herum fließen.
5. Bringen Sie die Seitenzahl in die Fußzeile.
6. Ersetzen Sie im ganzen Bericht „Anbieter“ durch „Lieferant“.
7. Stellen Sie die Seite auf Querformat.
8. Öffnen Sie „angebot“. Übernehmen Sie die eingefügte Stelle und lehnen Sie die
   Löschung ab. Schalten Sie dann ein, dass Änderungen aufgezeichnet werden, und
   ändern Sie „zwei Wochen“ in „drei Wochen“.
9. Schreiben Sie zum Preis einen Kommentar: „Bitte prüfen“.
10. Erzeugen Sie aus dem Angebot eine PDF-Datei.

### English

1. Write a short letter (address, subject, two sentences, closing) and save it.
   Then save it so that someone with Word can open it.
2. Open "report". Turn "Current situation", "Proposal" and "Next steps" into
   headings and put a table of contents at the beginning.
3. At the end of the report create a table with two columns and three rows and
   fill it in. Then add a fourth row.
4. Insert the picture "picture" and let the text flow around it.
5. Put the page number into the footer.
6. Replace "vendor" with "supplier" throughout the report.
7. Change the page to landscape.
8. Open "offer". Keep the inserted passage and reject the deletion. Then switch
   on recording of changes and change "two weeks" to "three weeks".
9. Add a comment to the price: "Please check".
10. Create a PDF file of the offer.

## Erwartete Orte

Nur für die Testleitung.

| Nr. | Registerkarte | Ergebnis prüfen |
|---|---|---|
| 1 | Datei | zwei Dateien: `.odt` und `.docx` |
| 2 | Start, dann Referenzen | drei Überschriften, Verzeichnis mit drei Einträgen |
| 3 | Einfügen, dann Tabellenlayout | 2 × 4, ausgefüllt |
| 4 | Einfügen, dann Bildformat | Text steht neben oder um das Bild |
| 5 | Einfügen | Zahl unten auf jeder Seite |
| 6 | Start | kein „Anbieter“ bzw. „vendor“ mehr |
| 7 | Layout | Seite quer |
| 8 | Überprüfen | eine neue nachverfolgte Änderung, die alten sind entschieden |
| 9 | Überprüfen oder Einfügen | Kommentar am Preis |
| 10 | Datei | PDF-Datei vorhanden |

## Protokoll

Ein Blatt je Person. Kürzel: ____  Beginnt mit: Word / LibreGUI

| Nr. | Word: Zeit | LibreGUI: Zeit | gelöst (j/n) | erste Registerkarte | Stolperstellen, Zitate |
|---|---|---|---|---|---|
| 1 | | | | | |
| 2 | | | | | |
| 3 | | | | | |
| 4 | | | | | |
| 5 | | | | | |
| 6 | | | | | |
| 7 | | | | | |
| 8 | | | | | |
| 9 | | | | | |
| 10 | | | | | |

Am Ende fragen: Was war anders als erwartet? Was hat gefehlt? Würden Sie damit
arbeiten?

## Auswertung

1. Die vier Werte der Tabelle unter „Ziele“ berechnen.
2. Stolperstellen sammeln und zählen, wie viele Personen betroffen waren.
3. Zuerst beheben, was eine Aufgabe verhindert hat und bei mindestens zwei
   Personen auftrat.
4. Verfehlte Werte nach den Korrekturen mit neuen Personen wiederholen.

## Schon bekannt

Diese Punkte zählen in der Wertung normal mit; sie erklären aber Beobachtungen.

- Gedrückte Knöpfe und Schriftangaben folgen dem Cursor mit etwa einer Sekunde
  Verzögerung.
- Rechtschreibvorschläge fehlen unter Last gelegentlich.
- Zwischen Programmen wird nur unformatierter Text ausgetauscht.
- Die Buchstaben hinter Alt sind nur für die Registerkarten am deutschen Word
  abgelesen, die übrigen stammen vom englischen Word.
