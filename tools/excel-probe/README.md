# Excel vermessen

Mit diesen Skripten sind die gemessenen Kapitel 02 bis 09 der
[Excel-Referenz](../../docs/spec/excel-ui/README.md) entstanden. Sie brauchen
Windows, PowerShell 7, Python 3 und ein installiertes Excel mit **deutscher**
Oberfläche.

| Datei | Aufgabe |
|---|---|
| `ribbon.ps1` | Register, Gruppen, Steuerelemente, Zugriffstasten, Menüs |
| `dialogs.ps1` | öffnet die Dialoge nacheinander, liest die Kontextmenüs |
| `watch.ps1` | wird von `dialogs.ps1` gestartet, liest und schließt jeden Dialog |
| `msaa.cs` | liest die alten Dialoge, die UI Automation nicht sieht |
| `generate.py` | macht aus den Messungen die Kapitel |

## Ablauf

Aus dem Hauptordner des Repos. `out/` steht in `.gitignore`.

```powershell
foreach ($c in 'base','table','chart','pivot','shape','picture','sparkline','headerfooter','slicer') {
    pwsh -STA -NoProfile -File tools/excel-probe/ribbon.ps1 -Out "out/excel/m-$c.txt" -Context $c -Menus
}
pwsh -STA -NoProfile -File tools/excel-probe/dialogs.ps1 -Dir out/excel/dialogs
python tools/excel-probe/generate.py out/excel out/excel/chapters --private Vorname Nachname
```

`generate.py` überschreibt nichts in `docs/`. Die neuen Kapitel vor dem
Übernehmen mit den vorhandenen vergleichen: Dort stehen Ergänzungen von Hand.

## Zu beachten

- **Die Messdaten enthalten Persönliches:** Kontoname, Pfade, zuletzt benutzte
  Dateien, Titel offener Fenster. Nicht einchecken. `generate.py` ersetzt
  Benutzername, Pfade, E-Mail-Adressen und die Wörter hinter `--private`;
  das Ergebnis trotzdem durchlesen.
- Excel ist während der Messung sichtbar und braucht den Vordergrund. Maus und
  Tastatur solange nicht benutzen.
- `SymbolInsert` dauert sehr lange, `DataFormExcel` muss von Hand geschlossen
  werden. Nach einem Abbruch `dialogs.ps1` erneut starten; schon Geöffnetes
  (`tried.txt`) wird übersprungen.
- Einige Nummern (`xl142`, `xl276`, `xl281`, `xl282`, `xl386`, `xl583`) öffnen
  andere Dialoge als ihr Name sagt. Maßgeblich ist der gemessene Titel.
