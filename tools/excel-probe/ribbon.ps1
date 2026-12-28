# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Writes the ribbon of the installed Excel to a text file: tabs, groups,
# controls and access keys, with -Menus also the menus. -Context adds an object
# and reads the tabs that belong to it. Opens a visible Excel of its own.
#
#   pwsh -STA -NoProfile -File ribbon.ps1 -Out out/m-base.txt -Menus
#Requires -Version 7
param(
    [Parameter(Mandatory)] [string] $Out,
    [ValidateSet('base', 'table', 'chart', 'pivot', 'shape', 'picture', 'sparkline', 'headerfooter', 'slicer')]
    [string] $Context = 'base',
    [switch] $Menus
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes,System.Windows.Forms
Add-Type @'
using System; using System.Runtime.InteropServices;
public class W { [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 delegate bool P(IntPtr h, IntPtr l);
 [DllImport("user32.dll")] static extern bool EnumWindows(P p, IntPtr l);
 [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
 public static System.Collections.Generic.List<long> Wins(uint pid) { var r = new System.Collections.Generic.List<long>();
  EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid && IsWindowVisible(h)) r.Add(h.ToInt64()); return true; }, IntPtr.Zero); return r; } }
'@
Add-Type -AssemblyName Accessibility
Add-Type -Path "$PSScriptRoot\msaa.cs" -IgnoreWarnings -CompilerOptions "-nowarn:CS1701" -ReferencedAssemblies ([Accessibility.IAccessible].Assembly.Location), System.Runtime, System.Collections, System.Runtime.InteropServices, System.Threading.Thread
$Out = [IO.Path]::GetFullPath($Out, $PWD.Path)
$null = New-Item -ItemType Directory -Force (Split-Path $Out)
$AE = [Windows.Automation.AutomationElement]
$walker = [Windows.Automation.TreeWalker]::ControlViewWalker
$lines = [Collections.Generic.List[string]]::new()
function Cond($p, $v) { New-Object Windows.Automation.PropertyCondition($p, $v) }
function Line($e, $d) {
    $c = $e.Current
    $t = $c.ControlType.ProgrammaticName -replace 'ControlType\.'
    $s = ('  ' * $d) + "$t '$($c.Name)'"
    if ($c.AutomationId) { $s += " id=$($c.AutomationId)" }
    if ($c.AccessKey) { $s += " key=[$($c.AccessKey)]" }
    if ($c.AcceleratorKey) { $s += " acc=[$($c.AcceleratorKey)]" }
    if ($c.HelpText) { $s += " help=[$($c.HelpText -replace '\s+',' ')]" }
    $s
}
function Dump($e, $d, $max) {
    $c = $e.Current
    $skip = $c.ControlType.ProgrammaticName -in 'ControlType.Image','ControlType.Text'
    if (-not $skip -or $d -eq 0) { $lines.Add((Line $e $d)) }
    if ($d -ge $max) { return }
    $k = $walker.GetFirstChild($e); $n = 0
    while ($k -and $n -lt 120) { Dump $k ($d + 1) $max; $k = $walker.GetNextSibling($k); $n++ }
}
function Expand-Menus($panel) {
    $all = $panel.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition)
    $seen = @{}
    foreach ($e in $all) {
        $p = $null
        try {
            if (-not $e.TryGetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$p)) { continue }
            $name = $e.Current.Name
            if (-not $e.Current.IsEnabled -or $seen[$name]) { continue }
            $seen[$name] = 1
            $before = [W]::Wins($script:xlPid)
            $p.Expand(); Start-Sleep -Milliseconds 700
            $pop = @([W]::Wins($script:xlPid) | Where-Object { $_ -notin $before })
            $lines.Add("MENU '$name'")
            foreach ($w in $pop) { $lines.AddRange([string[]][Msaa]::Dump($w)) }
            $p.Collapse(); Start-Sleep -Milliseconds 200
            if (@([W]::Wins($script:xlPid) | Where-Object { $_ -notin $before }).Count) { [Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Milliseconds 200 }
        } catch { $lines.Add("MENU-ERR '$($e.Current.Name)': $($_.Exception.Message)") }
    }
}

$x = New-Object -ComObject Excel.Application
try {
    $x.Visible = $true; $x.DisplayAlerts = $false
    $wb = $x.Workbooks.Add()
    $x.WindowState = -4137
    $ws = $wb.ActiveSheet
    $data = @(@('Monat','Region','Umsatz'), @('Jan','Nord',10), @('Feb','Sued',20), @('Mrz','Nord',30))
    for ($r = 0; $r -lt 4; $r++) { for ($c = 0; $c -lt 3; $c++) { $ws.Cells.Item($r+1, $c+1).Formula = [string]$data[$r][$c] } }
    $null = $ws.Range('A1').Select()
    switch ($Context) {
        'table'  { $lo = $ws.ListObjects.Add(1, $ws.Range('A1:C4'), $null, 1); $null = $ws.Range('B2').Select() }
        'chart'  { $co = $ws.Shapes.AddChart2(201, 51); $co.Chart.SetSourceData($ws.Range('A1:C4')); $null = $co.Select() }
        'pivot'  { $p = $wb.PivotCaches().Create(1, $ws.Range('A1:C4')); $s2 = $wb.Worksheets.Add(); $pt = $p.CreatePivotTable($s2.Range('A3'), 'PT1'); $pt.PivotFields('Region').Orientation = 1; $pt.AddDataField($pt.PivotFields('Umsatz')) | Out-Null; $null = $s2.Range('A4').Select() }
        'shape'  { $sh = $ws.Shapes.AddShape(1, 200, 50, 100, 60); $null = $sh.Select() }
        'picture' { $null = $ws.Range('A1:C4').CopyPicture(1, 2); $ws.Paste($ws.Range('F6')); $null = $ws.Shapes.Item($ws.Shapes.Count).Select() }
        'sparkline' { $null = $ws.Range('E2').SparklineGroups.Add(1, 'C2:C4'); $null = $ws.Range('E2').Select() }
        'headerfooter' { $x.ActiveWindow.View = 3; $ws.PageSetup.CenterHeader = 'x' }
        'slicer' { $lo = $ws.ListObjects.Add(1, $ws.Range('A1:C4'), $null, 1); $sc = $wb.SlicerCaches.Add2($lo, 'Region'); $sl = $sc.Slicers.Add($ws); $null = $ws.Shapes.Item($ws.Shapes.Count).Select() }
    }
    Start-Sleep 3
    $u = 0; $null = [W]::GetWindowThreadProcessId([IntPtr]$x.Hwnd, [ref]$u); $script:xlPid = [int]$u
    $null = [W]::SetForegroundWindow([IntPtr]$x.Hwnd)
    $root = $AE::FromHandle([IntPtr]$x.Hwnd)
    $tabs = $root.FindAll('Descendants', (Cond $AE::ClassNameProperty 'NetUIRibbonTab'))
    # The names below are those of a German Excel.
    $baseTabs = 'Start','Einfügen','Seitenlayout','Formeln','Daten','Überprüfen','Ansicht','Hilfe'
    $lines.Add("CONTEXT $Context")
    $lines.Add('TABS ' + (($tabs | ForEach-Object { "$($_.Current.Name) [$($_.Current.AccessKey)]" }) -join ' | '))
    foreach ($t in $tabs) {
        $name = $t.Current.Name
        if ($name -like 'Registerkarte*') { continue }
        if ($Context -ne 'base' -and $name -in $baseTabs) { continue }
        $t.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select()
        Start-Sleep -Milliseconds 1200
        $lines.Add(""); $lines.Add("=== TAB $name ===")
        $panel = $root.FindFirst('Descendants', (Cond $AE::NameProperty 'Unteres Menüband'))
        if (-not $panel) { $lines.Add('NO PANEL'); continue }
        Dump $panel 0 8
        if ($Menus) { Expand-Menus $panel }
        [IO.File]::WriteAllLines($Out, $lines)
    }
}
finally {
    [IO.File]::WriteAllLines($Out, $lines)
    foreach ($b in @($x.Workbooks)) { $b.Close($false) }
    $x.Quit(); $null = [Runtime.InteropServices.Marshal]::ReleaseComObject($x)
}
