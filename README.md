# LibreGui

Eine neue Oberfläche für LibreOffice in Rust. LibreOffice läuft als Engine ohne
eigene Oberfläche und wird über LibreOfficeKit (LOK) angesteuert, siehe
[ADR 0001](docs/adr/0001-lok-frontend.md).

Stand: Ein Viewer für Textdokumente (öffnen, scrollen, zoomen). Bearbeiten
geht noch nicht; die Eingabe ist per Machbarkeitstest nachgewiesen.

Ziel sind Windows, Linux und macOS. **Gebaut und getestet ist bisher nur
Windows.**

## Viewer starten

```powershell
cargo run -p app -- testdata/sample.fodt
```

Die Oberfläche folgt der Systemsprache (Deutsch oder Englisch);
`LIBREGUI_LANG=en` legt sie fest. Texte: `crates/app/locales/`.

Öffnen: Strg O oder Datei ins Fenster ziehen. Zoom: Strg + Mausrad, Strg +/−,
Strg 0. Blättern: Bild auf/ab, Pos 1, Ende, Pfeiltasten.

`cargo test` prüft auch Kacheln und Viewer gegen das installierte LibreOffice;
Bildschirmfotos landen in `out/`.

## Voraussetzungen

- Rust (MSVC-Toolchain)
- LibreOffice 26.8 unter `C:\Program Files\LibreOffice`
  (anderer Ort: `LOK_PROGRAM_PATH` auf den Ordner mit den LibreOffice-Bibliotheken
  setzen)

## Machbarkeitstest

```powershell
cargo run -p engine-host -- testdata/sample.fodt tile.png copy.odt
```

Lädt das Dokument, schreibt den oberen Teil als PNG und speichert optional eine
`.odt`-Kopie. LibreOffice nutzt ein eigenes Benutzerprofil, die eigenen
LibreOffice-Einstellungen bleiben unberührt.

## Eingabetest

```powershell
cargo run -p engine-host --example input_test -- testdata/sample.fodt after.png
```

Tippt, klickt und formatiert im Testdokument, prüft den Text und die
Rückmeldungen von LibreOffice. Das Dokument wird nicht gespeichert.

## Eigenheiten von LibreOfficeKit unter Windows

`lok` und `engine-host` fangen diese Punkte ab:

- UNO-Kommandos schlagen fehl, bis die Ansicht aktiviert wurde
  (`Document::activate_view`).
- Ohne das Feature `PART_IN_INVALIDATION_CALLBACK` kommen keine Aufforderungen
  zum Neuzeichnen.
- Ein normales Programmende kann hängen und einen nicht beendbaren Prozess
  hinterlassen. Deshalb `lok::exit_process` verwenden.

- Bei Bildschirmskalierung rendert LibreOffice jede Kachel zu groß; zwischen
  den Kacheln fehlen dann Streifen (`lok` korrigiert das, Test:
  `engine-host/tests/tiles.rs`).
- Ein wartender Lesevorgang auf der Standardeingabe kann das Laden eines
  Dokuments blockieren. Die Engine übernimmt die Pipe deshalb privat.

Noch nicht gelöst: Zeichen außerhalb des 16-Bit-Bereichs (z. B. Emoji) kommen
über Tastaturereignisse nicht unbeschädigt an.

## Crates

| Crate | Inhalt |
|---|---|
| `lok-sys` | Handgeschriebene FFI-Bindings |
| `lok` | Sichere Rust-API |
| `engine-host` | Engine-Prozess, in dem LibreOffice läuft; Render-Testprogramm |
| `protocol` | Nachrichten zwischen GUI und Engine |
| `app` | Viewer; startet sich selbst ein zweites Mal als Engine |

Die Header unter `crates/lok-sys/include` stammen aus
`libreoffice-26.8.4.1` und stehen unter der MPL 2.0.
