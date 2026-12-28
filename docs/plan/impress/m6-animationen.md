# M6: Animationen und weitere Ansichten

Zurück zum [Plan](../impress-gui.md). Braucht M5.

## 6.1 Register Animationen

Vorhanden sind drei Eingangseffekte in `ENTRANCES` (`libregui_slides.py`): `appear`, `fade`,
`wipe`. Weitere mit reinem Bildübergang lassen sich ergänzen: Name in LibreOffice, Typ und
Untertyp, zum Beispiel

```python
    "split": ("ooo-entrance-split", (4, 13)),
    "bars": ("ooo-entrance-random-bars", (38, 13)),
    "wheel": ("ooo-entrance-wheel", (23, 107)),
```

Diese drei sind **Entwurf**. Nach dem Einfügen die Datei speichern, in LibreOffice Impress
öffnen und im Animationsbereich ansehen, ob der Effekt mit Namen erscheint.
Nicht so einfach sind „Einfliegen“, „Zoom“, „Springen“ (Bewegung statt Übergang), Hervorhebungen,
Ausgänge und Pfade; sie sind zurückgestellt.

| Gruppe | Befehle |
|---|---|
| Animation | `animation-none`, `animation-appear`, `animation-fade`, `animation-wipe` |
| Erweiterte Animation | `animation-pane` (6.2) |
| Anzeigedauer | Dauer; `animation-earlier`, `animation-later` |

`animation-fade`: `UnoWith("libregui:animate", r#"{"Effect":{"type":"string","value":"fade"},"Duration":{"type":"float","value":0.5}}"#)`.
`animation-none` entfernt alle Effekte der markierten Objekte, von hinten nach vorn mit
`remove-effect`.

**Falle:** `Duration` muss `float` sein; bei `double` kommt `None` an.
**Falle:** Während im Objekt geschrieben wird, ist kein Objekt markiert; vorher Esc senden.

**Test:** Form, `run("animation-fade")` → `SlideInfo.effects` hat einen Eintrag mit
`ooo-entrance-fade-in`; nach Speichern und Laden noch immer.

## 6.2 Animationsbereich

Rechter Bereich (`egui::Panel::right`), eine Zeile je Effekt: Nummer, Name des Effekts, Name des
Objekts. Schaltflächen Früher, Später, Entfernen (`order-effect`, `remove-effect`). Die Namen
übersetzt ein Fluent-Schlüssel je Preset (`effect-ooo-entrance-fade-in` = Verblassen / Fade),
unbekannte zeigt `effect-other` = Weiterer Effekt / Other effect.

Auf der Folie an jedem animierten Objekt die Nummer als kleines Schild zeigen. Dafür braucht
`describe` in Python zusätzlich `X`, `Y`, `Width`, `Height` des Objekts in hmm
(`shape.Position`, `shape.Size`).

**Falle:** `order-effect` verschiebt die ganze Klickgruppe. Haben zwei Effekte denselben Klick
(kommt aus anderen Programmen), wandern beide.

**Test:** zwei Effekte, zweiten nach vorn → Reihenfolge in `SlideInfo.effects` getauscht.

## 6.3 Animationen in der Vorführung (Versuch)

**Idee:** Eine Folie mit *k* Klicks braucht *k* + 1 Bilder. Bild *j* zeigt nur die Objekte, die
nach *j* Klicks sichtbar sind.

1. Hilfsbefehl `show-steps`: Dokument mit `storeToURL` in das Arbeitsverzeichnis schreiben und
   über den Desktop **verborgen** laden:
   `desktop.loadComponentFromURL(url, "_blank", 0, (PropertyValue(Name="Hidden", Value=True),))`
   (verborgenes Laden ist an einer `.otp` geprüft).
2. In der Kopie je Schritt `shape.Visible` der noch nicht erschienenen Objekte auf `False`,
   Bild mit `GraphicExportFilter`, danach die Kopie mit `close(True)` schließen.
3. `Show` zählt Schritte statt Folien; `Next` geht erst durch die Schritte.
   Zwischen zwei Schritten 0,5 s überblenden.

**Zuerst prüfen**, ob `GraphicExportFilter` `Visible = False` beachtet: Form einfügen,
unsichtbar machen, Bild erzeugen, ansehen.

**Ersatzweg:** Folie im Endzustand zeigen und beim Start einmal melden:
`show-no-animation` = „Animationen werden in der Vorführung noch nicht gezeigt.“ /
“Animations are not shown yet.”

**Falle:** Nie das geöffnete Dokument verändern; sonst gilt es als geändert und Rückgängig ist
voller Schritte.

## 6.4 Foliensortierung

**Datei:** neu `crates/app/src/sorter.rs`. Statt Folie und Leiste ein Raster aus Miniaturen
(Breite 200 Punkt, mit dem Zoom veränderlich), darunter Nummer und Dauer.

Markieren, Ziehen und Kontextmenü mit denselben Funktionen wie in M2 (`chosen`, `gap`).
`gap` hier: Zeile aus `y`, Spalte aus `x`. Doppelklick und Eingabe öffnen die Folie in der
Normalansicht. Eigene Texturen sind unnötig; `Thumbnails` liefert sie, mit größerer
Anforderungsgröße.

Befehle `view-normal`, `view-sorter`; Zustand `enum Mode { Normal, Sorter, Notes, Master }` in
`Editor`.

**Test:** vier Folien, in der Sortierung Folie 4 an den Anfang → Reihenfolge geändert.

## 6.5 Folienmaster

`view-master`: `.uno:SlideMasterPage` senden, `Mode::Master`. Zurück: `.uno:CloseMasterView`.

1. Links **keine** Miniaturen anfordern; `slides::thumbnail` antwortet dort nicht. Stattdessen
   die Liste der Master mit Namen zeigen.
2. Eigenes Register „Folienmaster“ mit `master-close`, Schriftart, Absatz, Zeichnen,
   Hintergrund.
3. Beim Zurückkehren alle Miniaturen und Kacheln verwerfen
   (`view.invalidate(None, None)`, `thumbnails.invalidate(None)`).
4. Vor Speichern und Vorführung in die Normalansicht wechseln.

**Falle:** In der Masteransicht gibt es andere `parts`. Die Folienliste der GUI in dieser Zeit
nicht überschreiben: `Slides::check` in der Engine bei `edit_mode()? != 0` `None` liefern lassen.

**Test:** Titel im Master fett, zurück → `<style:style … style:name="Standard-title"` bzw. die
Titelvorlage enthält `fo:font-weight="bold"`.

**Zusatznachweis:** `special_view_round_trips_and_direct_save_stay_clean` setzt nach dem
Master-Wechsel die echten Thumbnail-Zähler zurück, wartet länger als die 150-ms-Beruhigungszeit
und lässt fünf Frames zeichnen; `requests == 0` beweist die app-seitige Sperre, nicht nur die
ablehnende Engine. Derselbe Lauf prüft saubere Master-/Notiz-Roundtrips und direktes Speichern.
`target/impress-views-thumbnail-metric.log`: **5/5 Tests bestanden**.

## 6.6 Designs (Versuch)

LibreOffice bringt Vorlagen mit: `share/template/common/presnt/*.otp`.

**Sicherer Weg:** Datei → „Neue Präsentation aus Design“. Ein Dialog listet die Dateien mit Namen
(Dateiname ohne Endung, `_` als Leerzeichen); die Engine kopiert die `.otp` ins
Arbeitsverzeichnis und öffnet sie. Dazu `Request::New` um `design: Option<String>` erweitern
(nur Dateinamen annehmen, die im Verzeichnis wirklich vorkommen). Prüfen, ob die geöffnete
Vorlage als neue, unbenannte Präsentation gilt und als `.odp` gespeichert wird.
Vorschaubild: Vorlage im Hintergrund öffnen ist zu langsam; die meisten `.otp` enthalten
`Thumbnails/thumbnail.png` (Zip lesen).

**Versuch auf das offene Dokument:** im Helfer die Vorlage verborgen laden, dann je Folie
`page.MasterPage` auf einen Master des eigenen Dokuments setzen. Ein Master aus einem fremden
Dokument lässt sich so vermutlich nicht zuweisen. Deshalb zuerst `document.StyleFamilies` und
`MasterPages.insertNewByIndex` untersuchen. Nach drei Ansätzen ohne Erfolg abbrechen und den
sicheren Weg behalten.

## 6.7 Abschnitte

`section-add` (`.uno:AddSlideSection`), `section-remove` (`.uno:RemoveSlideSection`), beide
geprüft. Der Name bleibt „Untitled Section“; `.uno:RenameSlideSection` hat mit dem Argument
`Name` nichts geändert. Die Abschnitte stehen in der Datei als `loext:section`; eine Abfrage für
die GUI ist nicht bekannt. **Nur bauen, wenn** sich über den Helfer Namen und Grenzen lesen
lassen (`document` nach Eigenschaften mit „Section“ durchsuchen). Sonst Aufgabe als „nicht
möglich“ schließen und in 7.3 aufnehmen.

**Ergebnis:** In der Installation und im vorhandenen Helfer konnte keine API für Namen und
Grenzen ermittelt werden. Es werden keine Eigenschaften geraten und keine leere Abschnittsliste
angezeigt. Die Befehlssuche verweist unter „Abschnitte“ stattdessen auf LibreOffice Impress.

**Aktuelle Nachweise:** `target/impress-catalog-stale-final.log` bestand mit **5/5 Tests** für
Effekte, Reihenfolge, Entfernen, vollständige Kopiervorgänge und alle Formenkataloge;
`target/impress-animation-after-rollback.log` bestätigte den Kopiervorgang nach der letzten
Helferänderung erneut. `target/impress-views-thumbnail-metric.log` bestand mit **5/5 Tests**
für Sortierung, Master, Notizseiten, saubere View-Wechsel und Show aus Spezialansichten.
`target/impress-ribbon-current.log` bestand mit **6/6 Tests**, einschließlich installierter
OTP-Designvorschaubilder. `target/impress-show-final-7.log` belegt den dokumentierten
Endzustands-Fallback für Animationen in der Vorführung sowie die übrigen Show-Funktionen
(**7/7**). Die lokalisierte Abschnittsalternative ist in
`target/impress-comfort-current.log` (**5/5**) enthalten. Der erfolgreiche serielle Gesamtlauf
`target/workspace-final-retry.log` enthält alle genannten Suiten erneut.
