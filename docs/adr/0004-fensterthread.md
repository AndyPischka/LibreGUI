# ADR 0004: LibreOffice unter Windows auf seinem Fenster-Thread aufrufen

Status: angenommen (2026-12-27)

## Kontext

LibreOffice bearbeitet seine Fenster unter Windows auf einem eigenen Thread. Beim Laden
einer Präsentation hält der aufrufende Thread LibreOffices Sperre und wartet auf diesen
Thread, der auf die Sperre wartet. Das Laden endet nie. Textdokumente sind nicht betroffen.

## Entscheidung

- `lok` führt jeden Aufruf nach der Initialisierung mit `ui_thread::run` auf LibreOffices
  Fenster-Thread aus.
- Den Thread findet `lok` über das interne Fenster der Klasse `SALCOMWND` im eigenen
  Prozess. Ein kurzlebiger Hook legt dort ein eigenes Nachrichtenfenster an.
- `lok_sys::init` ist die unumgängliche Bootstrap-Ausnahme: Der Hook muss den Fenster-Thread
  erst erzeugen, bevor `attach` ihn finden kann. Schlägt `attach` fehl, bricht `Office::new`
  ab; es gibt keinen Aufruf auf dem Aufrufer-Thread als Ersatz.
- Auch ein fehlgeschlagenes `PostMessageW` liefert einen Fehler und verwirft den Auftrag,
  statt ihn auf dem Aufrufer-Thread auszuführen. Antwortet ein erfolgreich gesendeter Auftrag
  nicht innerhalb von zehn Sekunden, endet das Warten kontrolliert mit `WindowThreadTimeout`.
- Nur das Beenden der Office-Instanz (`Office::drop`) läuft auf dem Thread des Aufrufers,
  weil es auf das Ende des Fenster-Threads wartet. Dokumentzerstörung verwendet `run`.
- Auf Linux und macOS ruft `run` direkt auf.

## Verworfen

- `SendMessage`: COM-Aufrufe von LibreOffice scheitern innerhalb einer gesendeten Nachricht.
- `runLoop` von LibreOfficeKit: Die Engine müsste ihre Schleife an LibreOffice abgeben.

## Folgen

- Die Fensterklasse ist ein internes Detail von LibreOffice. Ändert sie sich, schlägt die
  Initialisierung kontrolliert fehl, statt einen Deadlock oder einen unsicheren Fallback zu
  riskieren. Die Engine- und Writer-Tests decken diesen Startpfad ab.
- Ein Aufruf aus einem Rückruf von LibreOffice läuft direkt, da er schon auf dem Thread ist.
- Wartet die Engine auf eine Antwort des Python-Helfers, dann außerhalb von `run`, sonst
  blockiert sie den Thread, der antworten soll.
