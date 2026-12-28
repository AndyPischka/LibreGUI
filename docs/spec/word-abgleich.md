# Abgleich mit Word

Stand: 27.12.2026. Verglichen wurde das Menüband des deutschen Word (Microsoft 365)
mit LibreGui, Register für Register.

- **da**: vorhanden
- **vereinfacht**: vorhanden, mit weniger Möglichkeiten als in Word
- **offen**: mit LibreOffice machbar, noch nicht gebaut
- **nicht**: mit LibreOffice nicht oder nicht sinnvoll machbar

Die Symbole stammen aus Microsofts „Fluent System Icons“ (MIT-Lizenz,
`crates/app/assets/`). Fett, Kursiv und Unterstrichen zeigen wie Word Buchstaben
der Sprache (F, K, U).

## Start

| Word | Stand | Anmerkung |
|---|---|---|
| Einfügen, Ausschneiden, Kopieren, Format übertragen | da | Die Einfügeoptionen beschränken sich auf „Nur Text“. |
| Zwischenablage-Bereich | nicht | |
| Schriftart, Größe, größer, kleiner, Formatierung löschen | da | |
| Groß-/Kleinschreibung | da | |
| Fett, Kursiv, Unterstreichen, Durchstreichen, Tief, Hoch | da | Unterstreichungsarten nur im Dialog „Schriftart“. |
| Texteffekte | vereinfacht | Schatten und Kontur. |
| Texthervorhebungsfarbe, Schriftfarbe | da | |
| Aufzählung, Nummerierung, Liste mit mehreren Ebenen | vereinfacht | Feste Listenvorlagen, keine eigenen definieren. |
| Einzug, Sortieren, Alle anzeigen | vereinfacht | Sortiert wird nach dem Text, ohne Dialog. |
| Ausrichtung, Zeilenabstand, Schattierung, Rahmen | vereinfacht | Rahmen als dünne schwarze Linie. |
| Formatvorlagen | vereinfacht | Sieben Vorlagen; keine eigenen anlegen oder ändern. |
| Suchen, Ersetzen, Markieren | da | |
| Diktieren, Editor, Copilot, Add-Ins | nicht | |

## Einfügen

| Word | Stand | Anmerkung |
|---|---|---|
| Leere Seite, Seitenumbruch | da | |
| Deckblatt | offen | |
| Tabelle | da | „Tabelle zeichnen“ fehlt. |
| Bilder | da | |
| Formen | vereinfacht | Rechteck, Ellipse, Linie. |
| Piktogramme, 3D-Modelle, SmartArt, Screenshot | nicht | |
| Diagramm | nicht | Die Dialoge von LibreOffice lassen sich nicht einbetten. |
| Onlinevideos, Add-Ins | nicht | |
| Link, Textmarke | da | |
| Querverweis | offen | |
| Kommentar, Kopfzeile, Fußzeile, Seitenzahl | da | |
| Textfeld | vereinfacht | Feste Größe. |
| Datum und Uhrzeit, Initiale | vereinfacht | Feste Formate, Initiale über drei Zeilen. |
| Schnellbausteine, WordArt, Signaturzeile, Objekt | offen | |
| Symbol | vereinfacht | Feste Auswahl an Zeichen. |
| Formel | nicht | Der Formeleditor lässt sich nicht einbetten. |

## Entwurf

| Word | Stand | Anmerkung |
|---|---|---|
| Absatzabstand | da | Vier Stufen. |
| Wasserzeichen, Seitenfarbe, Seitenränder | vereinfacht | |
| Designs, Formatvorlagensätze, Farben, Schriftarten, Effekte | nicht | LibreOffice kennt Words Designs nicht. |

## Layout

| Word | Stand | Anmerkung |
|---|---|---|
| Seitenränder, Ausrichtung, Format | da | |
| Spalten | vereinfacht | Eine bis drei, für die ganze Seite. |
| Umbrüche | vereinfacht | Seite, Spalte, Zeile; keine Abschnitte. |
| Zeilennummern, Silbentrennung | vereinfacht | Ein und aus. |
| Einzug und Abstand | vereinfacht | Schaltflächen und Dialog, keine Zahlenfelder im Menüband. |
| Textumbruch, Ebene, Ausrichten | vereinfacht | |
| Position, Auswahlbereich, Gruppieren, Drehen | offen | |

## Referenzen

| Word | Stand | Anmerkung |
|---|---|---|
| Inhaltsverzeichnis, aktualisieren | da | |
| Text hinzufügen | offen | |
| Fußnote, Endnote, nächste Fußnote | da | |
| Beschriftung, Abbildungsverzeichnis | vereinfacht | Abbildung oder Tabelle. |
| Eintrag markieren, Index einfügen | vereinfacht | |
| Querverweis | offen | |
| Zitate und Literaturverzeichnis | nicht | |
| Rechtsgrundlagenverzeichnis, Recherche | nicht | |

## Sendungen

Seriendruck, Umschläge und Etiketten: **nicht**. Das Register fehlt.

## Überprüfen

| Word | Stand | Anmerkung |
|---|---|---|
| Rechtschreibung, Sprache, Wörter zählen | da | |
| Kommentare: neu, löschen, vor, zurück, anzeigen | da | |
| Änderungen nachverfolgen, anzeigen, annehmen, ablehnen | da | |
| Vergleichen | da | |
| Markup-Auswahl, Überarbeitungsbereich | offen | |
| Schützen | offen | |
| Thesaurus, Laut vorlesen, Barrierefreiheit, Übersetzen, Freihand | nicht | |

## Ansicht

| Word | Stand | Anmerkung |
|---|---|---|
| Lineal, Navigationsbereich, Zoom, 100 %, eine Seite, Seitenbreite | da | |
| Neues Fenster | vereinfacht | Ein leeres Dokument, keine zweite Sicht auf dasselbe. |
| Lesemodus, Weblayout, Gliederung, Entwurf, Fokus | offen | |
| Gitternetzlinien, mehrere Seiten, Fenster anordnen und teilen | offen | |
| Makros | nicht | Makros sind aus Sicherheitsgründen abgeschaltet. |

## Tabellenentwurf

| Word | Stand | Anmerkung |
|---|---|---|
| Tabellenformatvorlagen | vereinfacht | Fünf Vorlagen. |
| Kopfzeile, Ergebniszeile, gebänderte Zeilen und Spalten | offen | |
| Schattierung, Rahmen | vereinfacht | Alle, außen, keine. |
| Stiftart, Stärke, Stiftfarbe, Rahmen übertragen | offen | |

## Tabellenlayout

| Word | Stand | Anmerkung |
|---|---|---|
| Auswählen, Löschen, Einfügen | da | |
| Zellen verbinden, teilen, Tabelle teilen | vereinfacht | Teilen in zwei nebeneinander. |
| AutoAnpassen, Zeilen und Spalten verteilen | da | |
| Höhe und Breite als Zahl | offen | |
| Ausrichtung | vereinfacht | Oben, Mitte, unten und links, zentriert, rechts getrennt. |
| Sortieren, Überschriften wiederholen, in Text, Formel | vereinfacht | Als Formel nur die Summe darüber. |
| Tabelle zeichnen, Radierer, Textrichtung, Eigenschaften | offen | |
