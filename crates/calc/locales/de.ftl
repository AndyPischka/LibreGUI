# SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
# This file is part of LibreGUI. You may use it under the terms of the
# MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

# Ours come on top of the messages of `crates/editor/locales`; the same name
# replaces the message there, with all its attributes.

# Commands
new = Neu
    .keys = Ctrl+N
    .hint = Beginnt eine leere Mappe.
open = Öffnen …
    .keys = Ctrl+O
    .hint = Öffnet eine vorhandene Tabelle.
save = Speichern
    .keys = Ctrl+S
    .hint = Speichert die Tabelle in ihrer Datei.
save-as = Speichern unter …
    .keys = Ctrl+Shift+S F12
    .hint = Speichert unter einem anderen Namen oder in einem anderen Format.
export-pdf = Als PDF exportieren …
    .hint = Erzeugt ein PDF, das überall gleich aussieht.
close-document = Tabelle schließen
    .keys = Ctrl+W
    .hint = Schließt die Tabelle, das Fenster bleibt offen.
paste = Einfügen
    .keys = Ctrl+V
    .hint = Fügt den Inhalt der Zwischenablage ab der aktiven Zelle ein.
cut = Ausschneiden
    .keys = Ctrl+X
    .hint = Verschiebt die Auswahl in die Zwischenablage.
copy = Kopieren
    .keys = Ctrl+C
    .hint = Kopiert die Auswahl in die Zwischenablage.
undo = Rückgängig
    .keys = Ctrl+Z
    .hint = Nimmt die letzte Änderung zurück.
redo = Wiederholen
    .keys = Ctrl+Y
    .hint = Stellt die zurückgenommene Änderung wieder her.
paste-values = Nur Werte einfügen
    .hint = Fügt Ergebnisse statt Formeln ein, ohne Formatierung.
paste-transpose = Transponiert einfügen
    .hint = Vertauscht beim Einfügen Zeilen und Spalten.
bold = Fett
    .keys = Ctrl+Shift+F Ctrl+2
    .hint = Hebt den Text durch fette Schrift hervor.
italic = Kursiv
    .keys = Ctrl+Shift+K Ctrl+3
    .hint = Stellt den Text kursiv.
underline = Unterstrichen
    .keys = Ctrl+Shift+U Ctrl+4
    .hint = Unterstreicht den Text.
grow = Schriftgrad vergrößern
    .hint = Macht die Schrift eine Stufe größer.
shrink = Schriftgrad verkleinern
    .hint = Macht die Schrift eine Stufe kleiner.
font-dialog = Schriftart …
    .hint = Zeigt alle Einstellungen der Schrift.
border-bottom = Rahmenlinie unten
border-top = Rahmenlinie oben
border-left = Rahmenlinie links
border-right = Rahmenlinie rechts
border-all = Alle Rahmenlinien
border-outer = Rahmenlinien außen
border-inner = Rahmenlinien innen
border-thick = Dicke Rahmenlinien außen
border-none = Kein Rahmen
align-top = Oben ausrichten
align-middle = Zentriert ausrichten
align-bottom = Unten ausrichten
align-left = Linksbündig ausrichten
align-center = Zentrieren
align-right = Rechtsbündig ausrichten
indent-less = Einzug verkleinern
indent-more = Einzug vergrößern
wrap-text = Zeilenumbruch
    .hint = Zeigt langen Text in mehreren Zeilen der Zelle.
merge-center = Verbinden und zentrieren
    .hint = Macht aus den gewählten Zellen eine große; noch einmal trennt sie wieder.
alignment-dialog = Ausrichtung …
    .hint = Zeigt alle Einstellungen der Ausrichtung.
number-general = Standard
number-currency = Währung
number-percent = Prozent
number-thousands = Zahl mit Tausendertrennzeichen
number-date = Datum
number-time = Uhrzeit
number-scientific = Wissenschaftlich
number-text = Text
decimals-more = Dezimalstelle hinzufügen
decimals-less = Dezimalstelle entfernen
number-dialog = Weitere Zahlenformate …
insert-rows = Zeilen einfügen
    .hint = Fügt über der Auswahl so viele Zeilen ein, wie gewählt sind.
insert-columns = Spalten einfügen
    .hint = Fügt links der Auswahl so viele Spalten ein, wie gewählt sind.
insert-sheet = Blatt einfügen
    .keys = Shift+F11
delete-rows = Zeilen löschen
delete-columns = Spalten löschen
row-height = Zeilenhöhe …
column-width = Spaltenbreite …
row-autofit = Zeilenhöhe automatisch anpassen
column-autofit = Spaltenbreite automatisch anpassen
hide-rows = Zeilen ausblenden
    .keys = Ctrl+9
show-rows = Zeilen einblenden
    .keys = Ctrl+Shift+9
hide-columns = Spalten ausblenden
    .keys = Ctrl+0
show-columns = Spalten einblenden
format-cells = Zellen formatieren …
    .keys = Ctrl+1
autosum = AutoSumme
    .keys = Alt+Equals
    .hint = Schreibt eine Summe über die Zahlen daneben.
clear-all = Alle löschen
clear-formats = Formate löschen
clear-contents = Inhalte löschen
clear-notes = Notizen löschen
select-all = Alles auswählen
    .keys = Ctrl+A
go-to = Gehe zu …
    .keys = Ctrl+G F5
chart-column = Säulendiagramm
    .hint = Zeichnet ein Diagramm aus den gewählten Zellen.
chart-bar = Balkendiagramm
chart-line = Liniendiagramm
chart-pie = Kreisdiagramm
chart-area = Flächendiagramm
chart-scatter = Punktdiagramm (XY)
portrait = Hochformat
landscape = Querformat
print-area-set = Druckbereich festlegen
print-area-clear = Druckbereich aufheben
page-setup = Seite einrichten …
define-name = Namen definieren …
    .hint = Gibt den gewählten Zellen einen Namen, der in Formeln gilt.
show-formulas = Formeln anzeigen
    .hint = Zeigt in den Zellen die Formeln statt der Ergebnisse.
trace-precedents = Spur zum Vorgänger
    .hint = Zeigt mit Pfeilen, welche Zellen in die Formel eingehen.
trace-dependents = Spur zum Nachfolger
    .hint = Zeigt mit Pfeilen, welche Formeln die Zelle verwenden.
trace-remove = Pfeile entfernen
calculate-now = Neu berechnen
    .keys = F9
sort-ascending = Von A bis Z sortieren
    .hint = Sortiert die Tabelle nach der Spalte der aktiven Zelle.
sort-descending = Von Z bis A sortieren
    .hint = Sortiert die Tabelle umgekehrt.
filter = Filtern
    .keys = Ctrl+Shift+L
    .hint = Zeigt an den Überschriften Knöpfe zum Filtern oder entfernt sie.
text-to-columns = Text in Spalten …
    .hint = Teilt den Text einer Spalte auf mehrere Spalten auf.
remove-duplicates = Duplikate entfernen …
    .hint = Löscht Zeilen, die schon einmal vorkommen.
validation = Datenüberprüfung …
    .hint = Legt fest, was in die Zellen eingegeben werden darf.
goal-seek = Zielwertsuche …
    .hint = Sucht den Eingabewert, mit dem eine Formel das gewünschte Ergebnis hat.
group-rows = Zeilen gruppieren
ungroup-rows = Gruppierung aufheben
note = Notiz …
    .keys = Shift+F2
    .hint = Schreibt oder ändert die Notiz der Zelle.
note-delete = Notiz löschen
protect-sheet = Blatt schützen …
unprotect-sheet = Blattschutz aufheben …
gridlines = Gitternetzlinien
formula-bar = Bearbeitungsleiste
freeze-panes = Fenster fixieren
    .hint = Hält Zeilen über und Spalten links der aktiven Zelle fest; noch einmal löst sie.
freeze-row = Oberste Zeile fixieren
freeze-column = Erste Spalte fixieren
zoom-in = Vergrößern
    .keys = Ctrl+Alt+Plus
zoom-out = Verkleinern
    .keys = Ctrl+Alt+Minus
zoom-100 = 100 %
next-sheet = Nächstes Blatt
    .keys = Ctrl+PageDown
previous-sheet = Vorheriges Blatt
    .keys = Ctrl+PageUp

# Ribbon: tabs and groups
tab-file = Datei
tab-home = Start
tab-insert = Einfügen
tab-page-layout = Seitenlayout
tab-formulas = Formeln
tab-data = Daten
tab-review = Überprüfen
tab-view = Ansicht
group-clipboard = Zwischenablage
group-font = Schriftart
group-alignment = Ausrichtung
group-number = Zahl
group-cells = Zellen
group-editing = Bearbeiten
group-charts = Diagramme
group-page-setup = Seite einrichten
group-sheet-options = Blattoptionen
group-function-library = Funktionsbibliothek
group-names = Definierte Namen
group-auditing = Formelüberwachung
group-calculation = Berechnung
group-sort-filter = Sortieren und Filtern
group-data-tools = Datentools
group-forecast = Prognose
group-outline = Gliederung
group-notes = Notizen
group-protect = Schützen
group-show = Anzeigen
group-zoom = Zoom
group-window = Fenster
paste-menu = Einfügen
borders = Rahmen
fill-color = Füllfarbe
font-color = Schriftfarbe
number-format = Zahlenformat
insert-menu = Einfügen
delete-menu = Löschen
format-menu = Format
clear-menu = Löschen
sort-filter-menu = Sortieren und Filtern
orientation = Ausrichtung
print-area = Druckbereich
freeze-menu = Fenster fixieren

# Window
untitled-sheet = Unbenannte Tabelle
sheet-name = Tabelle{ $number }
name-box = Namenfeld
sheet-label = Tabellenblatt
open-hint = Tabelle öffnen (Strg+O) oder hierher ziehen
filter-sheets = Tabellen
status-ready = Bereit
status-edit = Bearbeiten
sheet-rename = Umbenennen
sheet-delete = Löschen
sheet-left = Nach links verschieben
sheet-right = Nach rechts verschieben
sheet-copy = Kopie erstellen
sheet-hide = Ausblenden
sheet-show = „{ $name }“ einblenden
refused = LibreOffice hat das abgelehnt: { $title }
helper-failed = Das hat nicht geklappt: { $detail }
chart-name = Diagramm

# Filter
filter-clear = Filter löschen
filter-search = Suchen
filter-select-all = (Alles auswählen)
filter-empty = (Leere)

# Dialogs
row-height-label = Zeilenhöhe (mm):
column-width-label = Spaltenbreite (mm):
go-to-label = Verweis:
name-label = Name:
refers-to-label = Bezieht sich auf:
goal-formula = Zielzelle:
goal-value = Zielwert:
goal-variable = Veränderbare Zelle:
goal-done = Ergebnis der Zielwertsuche: { $Result }
has-headers = Daten haben Überschriften
duplicates-done = { $Removed } doppelte Zeilen entfernt, { $Kept } bleiben übrig.
separators-label = Trennzeichen:
separators-merge = Aufeinanderfolgende Trennzeichen als ein Zeichen behandeln
validation-allow = Zulassen:
validation-any = Jeden Wert
validation-whole = Ganze Zahl
validation-decimal = Dezimal
validation-list = Liste
validation-date = Datum
validation-time = Uhrzeit
validation-length = Textlänge
validation-custom = Benutzerdefiniert
validation-data = Daten:
operator-between = zwischen
operator-not-between = nicht zwischen
operator-equal = gleich
operator-not-equal = ungleich
operator-greater = größer als
operator-less = kleiner als
operator-greater-equal = größer oder gleich
operator-less-equal = kleiner oder gleich
validation-first = Minimum, Wert oder Quelle:
validation-second = Maximum:
validation-blank = Leere Zellen ignorieren
validation-input-title = Titel der Eingabemeldung:
validation-input = Eingabemeldung:
validation-alert = Typ der Fehlermeldung:
alert-stop = Stopp
alert-warning = Warnung
alert-info = Information
validation-error-title = Titel der Fehlermeldung:
validation-error = Fehlermeldung:
note-label = Text der Notiz:
password-label = Kennwort (optional):
margin-top = Oben (mm):
margin-bottom = Unten (mm):
margin-left = Links (mm):
margin-right = Rechts (mm):
page-scale = Skalierung (%):
center-across = Horizontal zentrieren
center-down = Vertikal zentrieren
print-grid = Gitternetzlinien drucken
print-headers = Zeilen- und Spaltenköpfe drucken

# Format Cells
tab-number = Zahlen
tab-alignment = Ausrichtung
tab-font = Schrift
tab-border = Rahmen
tab-fill = Ausfüllen
tab-protection = Schutz
category-number = Zahl
category-fraction = Bruch
example-label = Beispiel:
format-now = Bisher: { $code }
align-across = Horizontal:
across-general = Standard
across-left = Links
across-center = Zentriert
across-right = Rechts
across-justify = Blocksatz
across-fill = Ausfüllen
align-down = Vertikal:
down-standard = Standard
down-top = Oben
down-center = Zentriert
down-bottom = Unten
indent-label = Einzug:
angle-label = Drehung (Grad):
shrink-to-fit = An Zellgröße anpassen
size-label = Schriftgrad:
strikeout = Durchgestrichen
line-label = Linie:
line-thin = Dünn
line-medium = Mittel
line-thick = Dick
line-color = Linienfarbe
cell-locked = Gesperrt
cell-hidden = Formeln ausgeblendet
cell-protection-note = Beides wirkt erst, wenn das Blatt geschützt ist.

# Fill
fill-menu = Füllbereich
fill-down = Unten
    .keys = Ctrl+U
fill-right = Rechts
    .keys = Ctrl+R
fill-up = Oben
fill-left = Links

# Cells that move
cells-down = Zellen einfügen, Rest nach unten
cells-right = Zellen einfügen, Rest nach rechts
cells-up = Zellen löschen, Rest nach oben
cells-left = Zellen löschen, Rest nach links

# Font effects
font-effects = Schrifteffekte
strike = Durchstreichen
    .keys = Ctrl+5
superscript = Hochgestellt
subscript = Tiefgestellt
underline-double = Doppelt unterstrichen

# Arrows
trace-menu = Pfeile entfernen
trace-remove-precedents = Spur zum Vorgänger entfernen
trace-remove-dependents = Spur zum Nachfolger entfernen

# Page breaks
breaks = Umbrüche
row-break = Umbruch über der Zeile einfügen
column-break = Umbruch links der Spalte einfügen
row-break-delete = Umbruch über der Zeile entfernen
column-break-delete = Umbruch links der Spalte entfernen
breaks-reset = Alle Umbrüche zurücksetzen

# Conditional formatting
group-styles = Formatvorlagen
condition-menu = Bedingte Formatierung
condition-add = Neue Regel …
condition-clear = Regeln in gewählten Zellen löschen
condition-operator = Zellwert ist:
condition-formula = Formel ergibt WAHR
condition-first = Wert oder Formel:
condition-second = Zweiter Wert (nur bei „zwischen“):
condition-look = Formatierung:
look-red = Hellrote Füllung, dunkelroter Text
look-yellow = Gelbe Füllung, dunkelgelber Text
look-green = Grüne Füllung, dunkelgrüner Text

# Header and footer
group-header = Kopf- und Fußzeile
header-footer = Kopf- und Fußzeile …
header-left = Kopfzeile links:
header-center = Kopfzeile Mitte:
header-right = Kopfzeile rechts:
footer-left = Fußzeile links:
footer-center = Fußzeile Mitte:
footer-right = Fußzeile rechts:

# Sort dialog
sort-dialog = Benutzerdefiniertes Sortieren …
sort-first = Sortieren nach Spalte:
sort-second = Dann nach Spalte:
sort-third = Zuletzt nach Spalte:
sort-order = Reihenfolge:
sort-up = Aufsteigend
sort-down = Absteigend

# Subtotals
subtotals-menu = Teilergebnis
subtotals = Teilergebnisse …
subtotals-remove = Teilergebnisse entfernen
subtotals-group = Gruppieren nach Spalte:
subtotals-function = Unter Verwendung von:
subtotals-column = Teilergebnis zu Spalte:
function-sum = Summe
function-count = Anzahl
function-average = Mittelwert
function-max = Maximum
function-min = Minimum

# Find and replace
find-menu = Suchen und Auswählen
find = Suchen …
    .keys = Ctrl+F
replace = Ersetzen …
    .keys = Ctrl+H
find-text = Suchen nach:
replace-text = Ersetzen durch:
find-case = Groß-/Kleinschreibung beachten
find-whole = Gesamten Zellinhalt vergleichen
find-done = { $Count } Zellen gefunden.
replace-done = { $Count } Ersetzungen vorgenommen.

# Names
name-remove = Namen löschen …

# More charts
chart-doughnut = Ringdiagramm
chart-radar = Netzdiagramm

# Pivot table
group-tables = Tabellen

# Cell styles
styles-menu = Zellenformatvorlagen
style-default = Standard
style-good = Gut
style-neutral = Neutral
style-bad = Schlecht
style-heading = Überschrift 1
style-total = Ergebnis

# Fit to pages
group-fit = An Format anpassen
fit-page = Auf einer Seite darstellen
fit-width = Alle Spalten auf einer Seite darstellen
fit-none = Keine Skalierung

# AutoSum with other functions
auto-menu = Weitere Funktionen
auto-average = Mittelwert
auto-count = Anzahl
auto-max = Maximum
auto-min = Minimum

# Link
group-links = Links
link = Link …
    .keys = Ctrl+K
link-text = Anzuzeigender Text:
link-address = Adresse:

# Recent files
recent-files = Zuletzt verwendet

# Dark mode
dark-mode = Dunkles Design

# Insert function
functions = Funktion einfügen …
    .keys = Shift+F3
functions-search = Funktion suchen

# Verified commands of AP7
align-justify = Blocksatz
    .hint = Verteilt den Text gleichmäßig über die Breite der Zelle.
clear-direct = Direkte Formatierung löschen
    .hint = Setzt die Zellen auf ihre Vorlage zurück.
outline-menu = Gliederung
outline-auto = AutoGliederung
    .hint = Gliedert anhand der Formeln, die Zeilen oder Spalten zusammenfassen.
outline-clear = Gliederung entfernen
detail-show = Detail anzeigen
    .hint = Blendet die Gliederung in den markierten Zellen wieder ein.
detail-hide = Detail ausblenden
filter-remove = Filter löschen
    .hint = Zeigt wieder alle Zeilen, die Filterknöpfe bleiben.
date-now = Heutiges Datum
    .keys = Ctrl+Period
time-now = Aktuelle Uhrzeit
    .keys = Ctrl+Colon
calculate-auto = Automatisch berechnen
check-errors = Spur zum Fehler
    .hint = Zeigt mit Pfeilen, woher ein Fehlerwert kommt.
select-row = Zeile markieren
    .keys = Shift+Space
select-column = Spalte markieren
    .keys = Ctrl+Space
values-highlight = Werte hervorheben
    .hint = Färbt Zahlen blau, Texte schwarz und Formeln grün.
chart-stacked = Gestapelt
chart-column-stacked = Gestapelte Säulen
chart-bar-stacked = Gestapelte Balken
print = Drucken …
    .keys = Ctrl+P
    .hint = Erstellt ein PDF und öffnet es zum Drucken.

# Sheet tabs
sheet-color = Registerfarbe
no-color = Keine Farbe

# PivotTable
pivot = PivotTable
    .hint = Fasst eine Tabelle zusammen.
pivot-create = PivotTable erstellen …
pivot-source = Datenquelle ändern …
pivot-choose-data = Wählen Sie die zu analysierenden Daten aus.
pivot-range = Tabelle/Bereich:
pivot-place = Wo soll die PivotTable platziert werden?
pivot-new-sheet = Neues Arbeitsblatt
pivot-old-sheet = Vorhandenes Arbeitsblatt
pivot-location = Ziel:
pivot-problem-reference = Diesen Bereich gibt es nicht. Schreiben Sie ihn so: Tabelle1!A1:C5
pivot-problem-header = Der Bereich braucht in der ersten Zeile verschiedene Überschriften und darunter Daten.
pivot-problem-overlap = Dort stehen schon Daten, die die PivotTable überdecken würde.
pivot-pane = PivotTable-Felder
pivot-close = Feldliste schließen
pivot-choose-fields = Felder für den Bericht auswählen:
pivot-search = Suchen
pivot-drag = Felder zwischen den Bereichen ziehen:
pivot-filters = Filter
pivot-columns = Spalten
pivot-rows = Zeilen
pivot-values = Werte
pivot-values-entry = Σ Werte
pivot-total = Gesamtergebnis
pivot-field = Feld auswählen:
pivot-move-up = Nach oben
pivot-move-down = Nach unten
pivot-move-to = In { $area } verschieben
pivot-remove = Feld entfernen
pivot-summarize = Werte zusammenfassen nach
pivot-sum = Summe
pivot-count = Anzahl
pivot-average = Mittelwert
pivot-max = Maximum
pivot-min = Minimum
pivot-product = Produkt
pivot-sum-of = Summe von { $name }
pivot-count-of = Anzahl von { $name }
pivot-average-of = Mittelwert von { $name }
pivot-max-of = Maximum von { $name }
pivot-min-of = Minimum von { $name }
pivot-product-of = Produkt von { $name }
tab-pivot-analyze = PivotTable-Analyse
tab-pivot-design = Entwurf
group-pivot = Daten
group-pivot-show = Einblenden
group-pivot-layout = Layout
pivot-refresh = Aktualisieren
    .keys = Alt+F5
pivot-delete = PivotTable löschen
pivot-fields = Feldliste
pivot-subtotals = Teilergebnisse
pivot-subtotals-show = Teilergebnisse anzeigen
pivot-subtotals-hide = Teilergebnisse nicht anzeigen
pivot-grand = Gesamtergebnisse
pivot-grand-on = Für Zeilen und Spalten aktiviert
pivot-grand-off = Für Zeilen und Spalten deaktiviert
pivot-grand-rows = Nur für Zeilen aktiviert
pivot-grand-columns = Nur für Spalten aktiviert
sidebar-functions = Funktionen
functions-deck-category = Kategorie
functions-deck-all = Alle
functions-deck-search = Funktion suchen
functions-deck-insert = Einfügen
