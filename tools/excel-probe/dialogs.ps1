# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Opens the dialogs of the installed Excel one after the other and has watch.ps1
# write down their contents. Also writes the context menus. Opens a visible
# Excel of its own; leave keyboard and mouse alone while it runs.
#
#   pwsh -STA -NoProfile -File dialogs.ps1 -Dir out/dialogs [-Only GoTo,SortDialog]
#
# The run can be repeated after a hang: tried.txt lists what was opened before.
#Requires -Version 7
param([Parameter(Mandatory)] [string] $Dir, [string] $Only)
$ErrorActionPreference = 'Stop'
Add-Type @'
using System; using System.Runtime.InteropServices;
public class W { [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); }
'@
$Dir = [IO.Path]::GetFullPath($Dir, $PWD.Path)
$null = New-Item -ItemType Directory -Force $Dir
$x = New-Object -ComObject Excel.Application
try {
    $x.Visible = $true; $x.DisplayAlerts = $false
    $wb = $x.Workbooks.Add()
    $x.WindowState = -4137
    $ws = $wb.ActiveSheet
    $data = @(@('Monat','Region','Umsatz'), @('Jan','Nord','10'), @('Feb','Sued','20'), @('Mrz','Nord','30'))
    for ($r = 0; $r -lt 4; $r++) { for ($c = 0; $c -lt 3; $c++) { $ws.Cells.Item($r+1, $c+1).Formula = [string]$data[$r][$c] } }
    $u = 0; $null = [W]::GetWindowThreadProcessId([IntPtr]$x.Hwnd, [ref]$u)

    # Context menus come from the object model, without the interface.
    $ctx = [Collections.Generic.List[string]]::new()
    function Walk($controls, $d) {
        foreach ($c in $controls) {
            if (-not $c.Visible) { continue }
            $ctx.Add(('  ' * $d) + $c.Caption + $(if ($c.BeginGroup) { '  [Trennlinie davor]' }))
            if ($c.Type -eq 10 -and $d -lt 3) { Walk $c.Controls ($d + 1) }
        }
    }
    foreach ($n in 'Cell','Row','Column','Ply','List Range Popup','PivotTable Context Menu','Shapes','Pictures Context Menu','Object/Plot','Chart','Title Bar (Charting)','Formula Bar','AutoFill','Workbook tabs') {
        foreach ($bar in @($x.CommandBars | Where-Object { $_.Name -eq $n } | Select-Object -First 1)) {
            $ctx.Add("=== $n"); try { Walk $bar.Controls 1 } catch { $ctx.Add("  ($($_.Exception.Message))") }
        }
    }
    [IO.File]::WriteAllLines("$Dir\contextmenus.txt", $ctx)

    # Names of commands, or xl<number>:<name> for Application.Dialogs.
    $ids = -split @'
FormatCellsDialog PasteSpecialDialog ReplaceDialog GoTo GoToSpecial SortDialog xl370:Spezialfilter xl7:SeiteEinrichten PrintTitles CellsInsertDialog CellsDelete
ColumnWidth RowHeight ColumnWidthDefault SheetMoveOrCopy SheetTabColorMoreColorsDialog NameDefine NameManager NameCreateFromSelection FunctionWizard
DataValidation RemoveDuplicates xl422:TextInSpalten Consolidate GoalSeek DataTable xl41:Datentabelle OutlineGroup OutlineSubtotals xl398:Teilergebnis OutlineSettings
ConditionalFormattingNewRule ConditionalFormattingsManage ConditionalFormattingHighlightGreaterThan ConditionalFormattingTopNItems
CellStyleNew xl473:FormatvorlagenZusammenfuehren CellStylesMerge TableStyleNew ChartInsert InsertChartDialog PivotTableInsert PivotTableSuggestion TableInsertExcel SlicerInsert TimelineInsert
HyperlinkInsert SymbolInsert HeaderFooterInsert SmartArtInsert ObjectInsert SignatureLineInsert SheetProtect ReviewProtectWorkbook ReviewAllowUsersToEditRanges
Spelling ThemeColorsCreateNew ThemeFontsCreateNew FillSeries SeriesDialog xl40:Reihe ZoomDialog ViewCustomViews WindowUnhide MacroPlay MacroRecord
FileProperties ObjectFormatDialog FormulaEvaluate ErrorChecking WatchWindow EditLinks ExternalDataExistingConnections
BordersMoreDialog FontColorMoreColorsDialog FormatCellsFontDialog AutoCorrect PageMarginsCustom ForecastSheet CreateForecastSheet DataFormExcel xl282:Datenmaske xl64:Suchen xl977:Namensmanager
xl422:TextInSpalten xl259:Objekt xl281:ArbeitsmappeSchuetzen xl583:Arbeitsmappeneigenschaften xl386:ErlaubteBereiche xl142:Rahmen xl276:Optionen ApplicationOptionsDialog ScenarioManager
'@
    Set-Content "$Dir\current.txt" 'start' -NoNewline
    Remove-Item "$Dir\done" -ErrorAction SilentlyContinue
    $w = Start-Process pwsh -PassThru -WindowStyle Hidden -RedirectStandardError "$Dir\watch-err.txt" -ArgumentList '-STA','-NoProfile','-File',"$PSScriptRoot\watch.ps1",'-XlPid',$u,'-Main',$x.Hwnd,'-Out',"$Dir\dialogs.txt",'-Dir',$Dir
    Start-Sleep 5
    if ($Only) { $ids = $Only -split ',' }
    if (Test-Path "$Dir\tried.txt") { $tried = Get-Content "$Dir\tried.txt"; $ids = @($ids | Where-Object { $_ -notin $tried }) }
    foreach ($id in $ids) {
        Add-Content "$Dir\tried.txt" $id
        if ($id -match '^xl(\d+):(.*)$') {
            $n = [int]$Matches[1]; $title = $Matches[2]
            try { $ws.Activate(); $null = $ws.Range($(if ($n -eq 422) { 'A1:A4' } else { 'A1:C4' })).Select() } catch {}
            $null = [W]::SetForegroundWindow([IntPtr]$x.Hwnd)
            Set-Content "$Dir\current.txt" $id -NoNewline
            try { $null = $x.Dialogs.Item($n).Show() } catch { Add-Content "$Dir\dialogs-skip.txt" "$id : $($_.Exception.Message)"; continue }
            Start-Sleep 2; continue
        }
        try { $ws.Activate(); $null = $ws.Range('A1:C4').Select() } catch { Add-Content "$Dir\dialogs-skip.txt" "$id : Auswahl nicht möglich" }
        $null = [W]::SetForegroundWindow([IntPtr]$x.Hwnd)
        try { $enabled = $x.CommandBars.GetEnabledMso($id); $label = $x.CommandBars.GetLabelMso($id) } catch { Add-Content "$Dir\dialogs-skip.txt" "$id : unbekannt"; continue }
        if (-not $enabled) { Add-Content "$Dir\dialogs-skip.txt" "$id : deaktiviert"; continue }
        Set-Content "$Dir\current.txt" "$id ($label)" -NoNewline
        Write-Host "start $id"
        try { $x.CommandBars.ExecuteMso($id) } catch { Add-Content "$Dir\dialogs-skip.txt" "$id : $($_.Exception.Message)"; continue }
        Start-Sleep 3
    }
    Set-Content "$Dir\done" ''
    $w.WaitForExit(60000) | Out-Null
}
finally {
    foreach ($b in @($x.Workbooks)) { $b.Close($false) }
    $x.Quit(); $null = [Runtime.InteropServices.Marshal]::ReleaseComObject($x)
}
