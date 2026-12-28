# AP6: Abnahme von Hand

Ein Mensch startet `cargo run -p calc` und hakt ab. Automatische Tests sehen weder
hässliche noch unscharfe Darstellung.

| Nr. | Tun | Erwartet |
|---|---|---|
| 1 | Text und Zahlen tippen, mit Enter, Tab und Pfeiltasten bewegen | Eingabe erscheint sofort |
| 2 | Zelle doppelt anklicken, Text ändern, Esc | alter Inhalt ist wieder da |
| 3 | Mit der Maus einen Bereich ziehen, dann mit Umschalt+Klick erweitern | Rahmen und Namenfeld stimmen |
| 4 | Bis Zeile 5000 und Spalte ZZ blättern | Köpfe stehen genau über und neben den Zellen |
| 5 | Zoom 50 %, 100 %, 200 % | Linien und Köpfe passen, Schrift ist scharf |
| 6 | Spaltenkopf anklicken; Rand ziehen; Rand doppelt anklicken | Spalte gewählt; Breite folgt; Breite passt zum Inhalt |
| 7 | Ausfüllgriff an 1, 2 nach unten ziehen | 3, 4, 5 … |
| 8 | Aus einem anderen Programm mehrere Zeilen einfügen | auf Zellen verteilt, nichts hängt |
| 9 | Filter setzen, zwei Werte abwählen, wieder löschen | Zeilen verschwinden und kommen zurück |
| 10 | Blatt anlegen, umbenennen, verschieben, kopieren, löschen | Register stimmen |
| 11 | Als `.ods`, `.xlsx` und `.csv` speichern und wieder öffnen | Inhalt gleich |
| 12 | Große Datei aus dem Alltag öffnen | Blättern bleibt flüssig |
| 13 | Fenster auf einem Bildschirm mit 125 % oder 150 % Skalierung | Raster passt zu den Köpfen |
| 14 | Mit ungespeicherten Änderungen schließen | Nachfrage erscheint |
| 15 | Prozess `libregui-calc --engine` beenden | Neustart mit der letzten Sicherung |

Linux und macOS: Dieselbe Liste. Dort wurde der Code **noch nie ausgeführt**.
