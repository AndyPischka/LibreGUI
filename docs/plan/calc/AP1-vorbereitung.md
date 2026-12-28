# AP1: Ausgangslage prüfen

**Ergebnis:** Du weißt, dass das Projekt vor den Änderungen in Ordnung ist.

## Schritt 1: Offene Änderungen

```sh
git status --short
```

Der Plan passt zu einem Stand, in dem diese Dateien bereits vorhanden sind:

- `crates/app/src/glyphs.rs`
- `crates/app/src/designs.rs`
- `crates/engine-host/src/slides.rs`
- `crates/engine-host/helper/pythonpath/libregui_slides.py`
- `crates/lok/src/ui_thread.rs`

Fehlt eine davon, höre auf und melde das.

Der Plan passt zum Stand vom 28.12.2026. Damals war der Umbau für Impress noch in
Arbeit und nicht committet. Beginne mit AP2 erst, wenn der Mensch sagt, dass der
Umbau fertig und committet ist. Sonst ändern zwei zugleich dieselben Dateien.

## Schritt 2: Passen die Änderungen?

Führe im Wurzelverzeichnis des Projekts aus (Git Bash, Linux oder macOS):

```sh
git apply --check --ignore-whitespace -C1 docs/plan/calc/vorlagen/aenderungen/engine/*.patch
git apply --check --ignore-whitespace -C1 docs/plan/calc/vorlagen/aenderungen/app/*.patch
```

Beide Befehle müssen ohne Ausgabe enden. Eine Ausgabe heißt: Diese Datei wurde
seither geändert. Das ist kein Grund aufzuhören: Notiere den Namen; [AP2](AP2-engine.md) sagt, wie du sie von
Hand änderst.

## Schritt 3: LibreOffice

Es muss LibreOffice 26.8 installiert sein, unter Linux zusätzlich das Paket
`python3-uno`. Ohne LibreOffice überspringen sich die Tests mit der Zeile
`skipped: LibreOffice not found` und beweisen nichts.

**Fertig, wenn** alle Dateien aus Schritt 1 da sind, LibreOffice installiert ist und
du weißt, welche Patches nicht passen.
