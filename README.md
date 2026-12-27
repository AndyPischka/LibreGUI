# LibreGui

Eine neue Oberfläche für LibreOffice in Rust. LibreOffice läuft als Engine ohne
eigene Oberfläche und wird über LibreOfficeKit (LOK) angesteuert, siehe
[ADR 0001](docs/adr/0001-lok-frontend.md).

Stand: Anzeige und Eingabe sind per Machbarkeitstest nachgewiesen. Die GUI
([ADR 0002](docs/adr/0002-egui.md)) ist noch ein leeres Fenster.

## Voraussetzungen

- Rust (MSVC-Toolchain)
- LibreOffice 26.8 unter `C:\Program Files\LibreOffice`
  (anderer Ort: `LOK_PROGRAM_PATH` auf dessen `program`-Ordner setzen)

## Machbarkeitstest

```powershell
cargo run -p engine-host -- testdata/sample.fodt tile.png copy.odt
```

Lädt das Dokument, schreibt den oberen Teil als PNG und speichert optional eine
`.odt`-Kopie. Das Benutzerprofil liegt in `target/lok-profile`, die eigenen
LibreOffice-Einstellungen bleiben unberührt.

## Eingabetest

```powershell
cargo run -p engine-host --example input_test -- testdata/sample.fodt after.png
```

Tippt, klickt und formatiert im Testdokument, prüft den Text und die
Rückmeldungen von LibreOffice. Das Dokument wird nicht gespeichert.

## Eigenheiten von LibreOfficeKit unter Windows

`lok` fängt diese Punkte ab:

- UNO-Kommandos schlagen fehl, bis die Ansicht aktiviert wurde
  (`Document::activate_view`).
- Ohne das Feature `PART_IN_INVALIDATION_CALLBACK` kommen keine Aufforderungen
  zum Neuzeichnen.
- Ein normales Programmende kann hängen und einen nicht beendbaren Prozess
  hinterlassen. Deshalb `lok::exit_process` verwenden.

Noch nicht gelöst: Zeichen außerhalb des 16-Bit-Bereichs (z. B. Emoji) kommen
über Tastaturereignisse nicht unbeschädigt an.

## Crates

| Crate | Inhalt |
|---|---|
| `lok-sys` | Handgeschriebene FFI-Bindings |
| `lok` | Sichere Rust-API |
| `engine-host` | Prozess, in dem LibreOffice läuft (derzeit: Machbarkeitstest) |
| `protocol` | Nachrichten zwischen GUI und Engine (noch leer) |
| `app` | GUI (leeres Fenster) |

Die Header unter `crates/lok-sys/include` stammen aus
`libreoffice-26.8.4.1` und stehen unter der MPL 2.0.
