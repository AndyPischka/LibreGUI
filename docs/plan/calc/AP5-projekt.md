# AP5: Automatische Prüfung, Entscheidung, README

**Vorher fertig:** [K21](karten/K21-funktion-einfuegen-fx-umschalt-f3.md)

## Schritt 1: `.github/workflows/ci.yml`

Suche diese Zeile. Lautet sie inzwischen anders, füge nur `libreoffice-calc` ein:

```yaml
          sudo apt-get install -y libreoffice-writer libreoffice-impress python3-uno libxkbcommon-x11-0 mesa-vulkan-drivers
```

Ersetze durch:

```yaml
          sudo apt-get install -y libreoffice-writer libreoffice-impress libreoffice-calc python3-uno libxkbcommon-x11-0 mesa-vulkan-drivers
```

## Schritt 2: Entscheidung festhalten

Lege `docs/adr/0006-calc.md` an:

```markdown
# ADR 0006: Eigenes Programm für Calc

Status: angenommen

## Kontext

Calc braucht ein Raster statt Seiten, andere Befehle und andere Dialoge als Writer.
LibreOffice 26.8 lässt sich für Tabellen unter Windows außerdem nicht ohne Umwege
einbetten.

## Entscheidung

- `crates/calc` ist ein eigenes Programm. Es verwendet `crates/app` als Bibliothek.
- Nachrichten für Tabellen stecken in `Request::Calc` und `Reply::Calc`.
- Was UNO-Befehle nicht können, erledigt eine Python-Funktion in `libregui_calc.py`,
  aufgerufen über `CalcRequest::Ask`.
- Köpfe, Auswahl, Ausfüllgriff, Filterliste und alle Dialoge zeichnet das Fenster.
  LibreOffice darf nichts Eigenes öffnen, weil es sonst hängt.

## Umwege

- Das Profil blendet die Bearbeitungsleiste von Calc aus (`scalc/26100`). Sonst
  hängt LibreOffice beim Laden.
- `crates/lok/src/virtual_device.rs` leitet unter Windows eine Funktion in
  `mergedlo.dll` um. Sonst bleiben alle Kacheln schwarz. Das geht nur auf x86-64 und
  nur, solange LibreOffice beide Funktionen exportiert.
- Dokumente werden mit der Option `Language` geladen. Sonst ist „1,5“ ein Text.

## Folgen

- Nach jedem Update von LibreOffice laufen die Tests in `crates/calc/tests`.
- Antwortet die Engine 90 Sekunden nicht, startet das Fenster sie neu und lädt die
  letzte Sicherung.
```

## Schritt 3: `README.md` im Wurzelverzeichnis

Suche die Zeile `## Lizenz`. Füge direkt darüber ein:

```markdown
## Calc

`cargo run -p calc` startet die Tabellenkalkulation, `cargo run -p calc -- datei.ods`
öffnet eine Datei. Der Plan dazu steht in `docs/plan/calc`.

```

Suche in der Tabelle unter „## Crates“ die Zeile, die mit `` | `app` | `` beginnt. Füge
direkt darunter ein:

```markdown
| `calc` | Tabellenkalkulation; verwendet `app` als Bibliothek |
```

## Prüfen

```sh
cargo test -p calc
```

**Fertig, wenn** 10 Tests ohne LibreOffice, 21 in `cards.rs` und 10 in `sheet.rs`
bestehen.
