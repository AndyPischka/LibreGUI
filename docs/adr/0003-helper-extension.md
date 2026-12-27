# ADR 0003: Eigene LibreOffice-Erweiterung für das, was UNO-Befehle nicht können

Status: angenommen (2026-12-27)

## Kontext

Die Oberfläche steuert LibreOffice mit UNO-Befehlen über LibreOfficeKit. Für
einiges reicht das nicht: die Werte eines eigenen Dialogs lesen (Schriftart,
Absatz, Seitenränder), Seite und Absatzmaße setzen, Vorlagen unabhängig von der
Sprache anwenden, Kopf- und Fußzeile mit Seitenzahl anlegen. Die Dialoge von
LibreOffice lassen sich nicht einbetten (siehe Plan, M0).

## Entscheidung

- Eine kleine Erweiterung in Python (`crates/engine-host/helper`) meldet sich
  als Protokoll-Handler für Befehle, die mit `libregui:` beginnen.
- Die Engine baut daraus beim Start eine `.oxt` und installiert sie mit `unopkg`
  in das eigene Profil, nicht in das des Nutzers. Ein Fingerabdruck im Profil
  verhindert, dass das bei jedem Start geschieht.
- Antworten schreibt die Erweiterung als JSON in eine Datei, die die Engine liest.
- Alle Änderungen eines Befehls bilden einen Schritt beim Rückgängigmachen.

## Verworfen

- Basic-Makros: Dafür müsste die Makroausführung im Profil eingeschaltet sein.
  Sie bleibt gesperrt, damit Makros aus fremden Dokumenten nicht laufen.
- Erweiterung in C++: braucht das SDK und einen eigenen Build je Plattform.

## Folgen

- Linux braucht die Python-Anbindung von LibreOffice (bei Debian und Ubuntu das
  Paket `python3-uno`). Fehlt sie, gehen die betroffenen Dialoge und Befehle
  nicht; der Rest läuft.
- Eine unbehandelte Ausnahme in Python würde die Engine beenden. Der Handler
  fängt deshalb alles ab und schreibt den Fehler nur in die Ausgabe.
