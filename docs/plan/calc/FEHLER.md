# Fehlertabelle

| Anzeichen | Ursache | Abhilfe |
|---|---|---|
| Die gesuchte Stelle einer Karte fehlt | eine frühere Karte fehlt oder diese Karte ist schon eingebaut | mit `git diff` nachsehen; die fehlende Karte zuerst |
| Die gesuchte Stelle ist nur anders umbrochen | `cargo fmt` hat umbrochen | gleiche Änderung an der umbrochenen Stelle |
| `both_languages_define_the_same_messages` schlägt fehl | Text fehlt in einer Sprache | die Ausgabe zeigt beide Listen; fehlenden Schlüssel ergänzen |
| `every_message_in_the_code_exists` oder `no message …` | Schlüssel fehlt oder ist vertippt | Id in `commands.rs` und in den `.ftl`-Dateien vergleichen |
| `unknown command …` | `ribbon.rs` nennt eine Id, die in `commands.rs` fehlt | Zeile in `commands.rs` ergänzen |
| `ids_and_keys_are_unique` schlägt fehl | Id oder Taste doppelt vergeben | andere Taste wählen; Excel-Tasten stehen in `docs/spec/excel-ui/10-tastatur-verhalten.md` |
| Meldung „Das hat nicht geklappt: …“ | die Python-Funktion meldet einen Fehler | die Engine schreibt den ganzen Python-Fehler in die Testausgabe (`-- --nocapture`) |
| Meldung „LibreOffice hat das abgelehnt: …“ | der Befehl wollte einen Dialog öffnen | anderen Befehl oder eine Python-Funktion verwenden |
| `timed out: …` nach 60 Sekunden | LibreOffice hängt in einem Dialog oder der Rechner ist überlastet | den Test allein wiederholen; hängt er wieder, ist es der Dialog |
| Test besteht allein, aber nicht mit allen zusammen | zu viele LibreOffice zugleich | `cargo test -p calc -- --test-threads 4` |
| Tabelle ist schwarz (Windows) | die Umleitung in `virtual_device.rs` greift nicht | die Ausgabe der Engine nennt die fehlende Funktion; das melden |
| Laden endet nie | Eintrag `scalc/26100` fehlt im Profil | prüfen, ob der Patch für `files.rs` angewendet ist |
| „1,5“ steht links in der Zelle | Sprache kam nicht an | `CalcRequest::Language` muss vor dem ersten Laden gesendet werden (`start` in `lib.rs`) |
| Köpfe und Zellen verschieben sich beim Blättern | Pixel wurden gerundet statt abgeschnitten | nur `tile_edge` und `pixels_per_twip` aus `protocol` verwenden |
| Datei öffnet schreibgeschützt | eine Datei `.~lock.…#` liegt daneben | anderes Programm schließen |
| `skipped: LibreOffice not found` | LibreOffice fehlt | installieren; so gilt kein Test als bestanden |
| `cargo clippy --workspace` meldet Fehler in `crates/app` | bestand schon vor diesem Plan | nur die Befehle des Auftrags verwenden; `--no-deps` nicht weglassen |
