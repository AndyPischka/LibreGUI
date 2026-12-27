# ADR 0001: Eigenes Frontend über LibreOfficeKit

Status: angenommen (2026-12-27)

## Kontext

LibreOffice soll eine neue, in Rust geschriebene Oberfläche bekommen.

## Entscheidung

- Die GUI ist eine eigene Anwendung. LibreOffice liefert über LibreOfficeKit
  gerenderte Kacheln und nimmt Eingaben und UNO-Kommandos entgegen.
- LibreOffice läuft in einem eigenen Prozess. Das Programm startet sich dafür
  selbst mit `--engine`; GUI und Engine sprechen über Pipes (`protocol`).
  Kacheln gehen über die Pipe, Shared Memory erst bei messbarem Bedarf.
- Zielplattformen sind Windows, Linux und macOS.
- Die Bindings sind von Hand geschrieben; ein Test vergleicht die Reihenfolge
  der Tabelleneinträge mit dem Header. LLVM/bindgen wird nicht gebraucht.

## Verworfen

- Eigenes VCL-Backend: braucht einen kompletten LibreOffice-Build und ändert das
  Bedienkonzept nicht.
- UNO-Extension: kann die bestehende Oberfläche nur ergänzen.

## Folgen

- Menüs, Werkzeugleisten und Dialoge müssen selbst gebaut werden.
- Die Rendering-Funktionen sind Teil der „unstable“ API. Bei einem Versionswechsel
  müssen Header und Bindings nachgezogen werden.
