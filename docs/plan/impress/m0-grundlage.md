# M0: Grundlage

Zurück zum [Plan](../impress-gui.md). Ziel: Writer läuft unverändert, LibreOffice wird auf
dem richtigen Thread aufgerufen.

## 0.1 Fenster-Thread einbauen

**Warum:** Unter Windows bearbeitet LibreOffice seine Fenster auf einem eigenen Thread. Lädt
ein anderer Thread eine Präsentation, warten beide aufeinander.

**Dateien:** `crates/lok/Cargo.toml`, `crates/lok/src/lib.rs`, neu `crates/lok/src/ui_thread.rs`.

**Schritte**

1. `git apply --index --3way docs/plan/impress/patches/01-fensterthread.patch`
2. Meldet Git Konflikte: Datei öffnen, zwischen `<<<<<<<` und `>>>>>>>` beide Änderungen
   behalten. Regel: Jeder Aufruf einer LOK-Funktion steht in
   `ui_thread::run(|| unsafe { … })`, **außer** in `impl Drop for Office`.
3. Kam seit dem Patch eine neue Methode in `lok` dazu, sie genauso umschließen:

```rust
pub fn part(&self) -> Result<i32, Error> {
    let get = entry!(self.raw, DocumentClass, getPart)?;
    Ok(ui_thread::run(|| unsafe { get(self.raw.as_ptr()) }))
}
```

**So arbeitet es:** `attach()` sucht das Fenster der Klasse `SALCOMWND`, hängt kurz einen Hook
an dessen Thread und lässt dort ein unsichtbares Fenster `LibreGuiJobs` anlegen. `run` schickt
die Aufgabe mit `PostMessageW` dorthin und wartet. Auf anderen Systemen ruft `run` direkt auf.

**Test:** `cargo test --workspace`, also die ganze Writer-Suite.

**Fertig, wenn** alle Prüfbefehle bestehen und
`cargo run -p app -- testdata/sample.fodt` ein Writer-Dokument öffnet, in das man tippen kann.

**Fallen**
- `SendMessageW` statt `PostMessageW`: LibreOffices COM-Aufrufe scheitern dann.
- Der Hook darf nicht bleiben; `UnhookWindowsHookEx` nicht entfernen.

## 0.2 CI für Impress

**Datei:** `.github/workflows/ci.yml`. Im Schritt „Install LibreOffice (Linux)“ die Zeile mit
`apt-get install` ersetzen durch:

```yaml
          sudo apt-get install -y libreoffice-writer libreoffice-impress python3-uno libxkbcommon-x11-0 mesa-vulkan-drivers
```

**Fertig, wenn** die Zeile geändert ist. Ein Lauf ist erst mit einem Remote möglich; das
nicht als geprüft melden.

## 0.3 ADR 0004 schreiben

**Datei:** neu `docs/adr/0004-fensterthread.md`, Inhalt:

```markdown
# ADR 0004: LibreOffice unter Windows auf seinem Fenster-Thread aufrufen

Status: angenommen (2026-12-27)

## Kontext

LibreOffice bearbeitet seine Fenster unter Windows auf einem eigenen Thread. Beim Laden
einer Präsentation hält der aufrufende Thread LibreOffices Sperre und wartet auf diesen
Thread, der auf die Sperre wartet. Das Laden endet nie. Textdokumente sind nicht betroffen.

## Entscheidung

- `lok` führt jeden Aufruf mit `ui_thread::run` auf LibreOffices Fenster-Thread aus.
- Den Thread findet `lok` über das interne Fenster der Klasse `SALCOMWND` im eigenen
  Prozess. Ein kurzlebiger Hook legt dort ein eigenes Nachrichtenfenster an.
- Nur das Beenden (`destroy`) läuft auf dem Thread des Aufrufers, weil es auf das Ende des
  Fenster-Threads wartet.
- Auf Linux und macOS ruft `run` direkt auf.

## Verworfen

- `SendMessage`: COM-Aufrufe von LibreOffice scheitern innerhalb einer gesendeten Nachricht.
- `runLoop` von LibreOfficeKit: Die Engine müsste ihre Schleife an LibreOffice abgeben.

## Folgen

- Die Fensterklasse ist ein internes Detail von LibreOffice. Ändert sie sich, läuft Writer weiter,
  Präsentationen laden nicht mehr. Der Test `tests/slides.rs` der Engine zeigt das.
- Ein Aufruf aus einem Rückruf von LibreOffice läuft direkt, da er schon auf dem Thread ist.
- Wartet die Engine auf eine Antwort des Python-Helfers, dann außerhalb von `run`, sonst
  blockiert sie den Thread, der antworten soll.
```

**Fertig, wenn** die Datei besteht und der Hauptplan sie verlinkt.

**Umsetzungsstand:** `docs/adr/0004-fensterthread.md` besteht und ist im Hauptplan verlinkt.
Die in 0.2 geforderte apt-Zeile einschließlich `libreoffice-impress`, `python3-uno`,
`libxkbcommon-x11-0` und `mesa-vulkan-drivers` steht in `.github/workflows/ci.yml`; ein
Remote-Lauf wird ausdrücklich nicht als erfolgt ausgegeben.

Der serielle Gesamtlauf `target/workspace-final-retry.log` endete mit **Exitcode 0**; darin
bestanden unter anderem Writer, Impress, Engine, `lok` und Protokoll sowie alle Doc-Tests. Der
native Abnahmelauf `cargo run -p app -- testdata/sample.fodt` ist in
`target/writer-manual-native.log` festgehalten: Das echte Fenster öffnete das Dokument, eine
echte Tastatureingabe änderte den sichtbaren Text und die Wortzahl von 13 auf 16. Die geprüften
Screenshots sind `out/writer-manual-before.png` und `out/writer-manual-after.png`; die Instanz
wurde ohne Speichern beendet und der SHA-256 der Beispieldatei blieb unverändert.

**Offene Regelabweichung in 0.1:** Die ursprüngliche Aufgabe erlaubt außer `Office::drop` jeden
LOK-Aufruf nur innerhalb von `ui_thread::run`. Der unumgängliche Bootstrap `lok_sys::init` läuft
dagegen vor `attach()` auf dem Aufrufer-Thread (`crates/lok/src/lib.rs`). Eine Verlagerung in
`run` wäre zirkulär, weil `attach()` das erst durch die Initialisierung erzeugte
LibreOffice-Fenster sucht; ADR 0004 dokumentiert diese zusätzliche Ausnahme ausdrücklich. Die
Abweichung wird nicht durch Umformulieren der ursprünglichen Anforderung versteckt; 0.1 bleibt
deshalb in der Hauptliste offen, obwohl Workspace und manueller Writer-Test bestanden.
