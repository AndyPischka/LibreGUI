# AP7: Weiterbau

## Eine eigene Karte schreiben

Nimm [K02](karten/K02-zellen-einfuegen-und-loeschen-mit-versch.md) als Muster und gehe so vor:

1. **Vorbild lesen:** Beschriftung und Zugriffstaste stehen in
   [docs/spec/excel-ui](../../spec/excel-ui/README.md).
2. **Weg wählen**, in dieser Reihenfolge:

   | Fall | Eintrag in `commands.rs` |
   |---|---|
   | LibreOffice hat einen Befehl ohne Dialog | `c("id", Uno(".uno:Name")),` |
   | derselbe mit Argumenten | `c("id", UnoWith(".uno:Name", r#"{…}"#)),` |
   | es geht nur über die UNO-Schnittstelle | `c("id", Ask("funktion", r#"{…}"#)),` und die Funktion in `libregui_calc.py` |
   | der Mensch muss etwas eingeben | `c("id", Dialog(&forms::NAME)),` und ein Formular in `forms.rs` |

3. **Platz im Menüband** in `ribbon.rs`, bei Bedarf ein Symbol in `icon()`.
4. **Texte** in beiden Sprachdateien. Der Schlüssel ist die Id des Befehls.
5. **Test** in `tests/cards.rs`, der das Ergebnis liest: mit `expect` eine Zelle oder
   mit `saved` die gespeicherte Datei.

Regeln für Python-Funktionen: Sie heißen `name(document, controller, arguments)`,
geben ein `dict` oder nichts zurück und melden Fehler mit `raise ValueError("…")`.
Ändert eine Funktion nichts, gehört ihr Name in `READS`.

## Befehle, die nicht gehen

| Befehl | Was geschieht |
|---|---|
| `Delete`, `DeleteCell`, `InsertCell`, `SelectTables`, `Protect`, `ToggleRelative` | öffnet einen Dialog; die Engine schließt ihn, nichts geschieht |
| `InsertObjectChart`, `FormatCellDialog` und alles, was in LibreOffice auf „…“ endet | öffnet einen Dialog, kann hängen |
| `DataReApply`, `FillMode`, `ShowFormulas`, `NameTextWrap`, `ToggleAutoFilter`, `HardRecalc` | gibt es nicht |
| `Move` mit `Copy` | bringt die Reihenfolge der Blätter durcheinander; nimm `sheet_move` |
| `ShowAllNotes`, `HideAllNotes`, ebenso `IsVisible` einer Notiz | ohne Wirkung: LibreOfficeKit blendet Notizen nicht dauerhaft ein |

`AutomaticCalculation` und `ViewValueHighlighting` melden ihren Zustand nicht.
Das Fenster fragt ihn deshalb mit `sheets` ab.

Fertige Python-Funktion, die noch nicht ganz genutzt wird: `chart` nimmt auch
`"Title": "…"`.

## Was noch fehlt

Alles, was ohne Entwurf ging, ist gebaut. Was Entwurfsarbeit braucht, steht als
Vorschlag in [AP8](AP8-next.md). Solver, Szenarien, Datentabelle, Power Query,
Makros und Datenschnitte sind nicht Teil dieses Plans.
