# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Started by dialogs.ps1. An open dialog blocks the script that opened it, so
# this second process reads and closes whatever dialog Excel shows, until the
# file "done" appears.
#Requires -Version 7
param([int] $XlPid, [long] $Main, [string] $Out, [string] $Dir)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes,System.Windows.Forms
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public class U {
 delegate bool P(IntPtr h, IntPtr l);
 [DllImport("user32.dll")] static extern bool EnumWindows(P p, IntPtr l);
 [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
 [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 public static List<string> Windows(int pid) {
  var r = new List<string>();
  EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p);
   if (p == pid && IsWindowVisible(h)) { var s = new StringBuilder(200); GetClassName(h, s, 200); r.Add(h.ToInt64() + "|" + s); } return true; }, IntPtr.Zero);
  return r; }
}
'@
Add-Type -AssemblyName Accessibility
Add-Type -Path "$PSScriptRoot\msaa.cs" -IgnoreWarnings -CompilerOptions "-nowarn:CS1701" -ReferencedAssemblies ([Accessibility.IAccessible].Assembly.Location), System.Runtime, System.Collections, System.Runtime.InteropServices, System.Threading.Thread
$AE = [Windows.Automation.AutomationElement]
$walker = [Windows.Automation.TreeWalker]::ControlViewWalker
$lines = [Collections.Generic.List[string]]::new()
function Cond($p, $v) { New-Object Windows.Automation.PropertyCondition($p, $v) }
function Dialogs {
    foreach ($w in [U]::Windows($XlPid)) {
        $h, $cls = $w.Split('|')
        if ([long]$h -ne $Main -and $cls -match '^(bosa_sdm|#32770|NUIDialog|_WwG|EXCEL|XLDialog|Net UI Dialog|.*Dialog)') { [long]$h }
    }
}
function Line($e, $d) {
    $c = $e.Current
    $t = $c.ControlType.ProgrammaticName -replace 'ControlType\.'
    $s = ('  ' * $d) + "$t '$($c.Name)'"
    if ($c.AccessKey) { $s += " key=[$($c.AccessKey)]" }
    if (-not $c.IsEnabled) { $s += ' (deaktiviert)' }
    $p = $null
    if ($e.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$p)) { $s += " state=$($p.Current.ToggleState)" }
    if ($e.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$p)) { if ($p.Current.IsSelected) { $s += ' *gewählt*' } }
    if ($t -in 'Edit','ComboBox','Spinner' -and $e.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$p)) { $s += " value='$($p.Current.Value)'" }
    $s
}
function Dump($e, $d) {
    $c = $e.Current
    if ($c.ControlType.ProgrammaticName -ne 'ControlType.Image') { $lines.Add((Line $e $d)) }
    if ($d -ge 11) { return }
    $k = $walker.GetFirstChild($e); $n = 0
    while ($k -and $n -lt 90) { Dump $k ($d + 1); $k = $walker.GetNextSibling($k); $n++ }
    if ($k) { $lines.Add(('  ' * ($d+1)) + '... (weitere Einträge)') }
}
while (-not (Test-Path "$Dir\done")) {
    Start-Sleep -Milliseconds 300
    $dlg = @(Dialogs)[0]
    if (-not $dlg) { continue }
    $lines.Clear()
    try {
        $Title = [IO.File]::ReadAllText("$Dir\current.txt")
        Start-Sleep -Milliseconds 800
        $root = $AE::FromHandle([IntPtr]$dlg)
        $lines.Add("## $Title : Dialogtitel '$($root.Current.Name)' [$($root.Current.ClassName)]")
        if ($root.Current.ClassName -like 'bosa_sdm*') { $lines.AddRange([string[]][Msaa]::Dump($dlg)) }
        elseif ($Title -like 'ApplicationOptionsDialog*') {
            $list = $root.FindAll('Descendants', (Cond $AE::ControlTypeProperty ([Windows.Automation.ControlType]::ListItem)))
            foreach ($item in @($list | Select-Object -First 14)) {
                try {
                    $p = $null
                    if ($item.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$p)) { $p.Select() }
                    else { $item.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
                    Start-Sleep -Milliseconds 1200
                    $lines.Add("--- Kategorie '$($item.Current.Name)'")
                    $root = $AE::FromHandle([IntPtr]$dlg)
                    Dump $root 0
                } catch { $lines.Add("--- Kategorie nicht waehlbar '$($item.Current.Name)': $($_.Exception.Message)") }
            }
        }
        else {
        $tabs = @($root.FindAll('Descendants', (Cond $AE::ControlTypeProperty ([Windows.Automation.ControlType]::TabItem))))
        Dump $root 0
        foreach ($t in $tabs) {
            try {
                $t.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select()
                Start-Sleep -Milliseconds 700
                $lines.Add("--- Registerkarte '$($t.Current.Name)'")
                Dump $root 0
            } catch { $lines.Add("--- Registerkarte nicht waehlbar: $($_.Exception.Message)") }
        }
        }
    } catch { $lines.Add("FEHLER $Title : $($_.Exception.Message)") }
    [IO.File]::AppendAllLines($Out, $lines)
    for ($i = 0; $i -lt 10; $i++) {
        $open = @(Dialogs)
        if (-not $open.Count) { break }
        if ($i % 2 -eq 0) { $null = [U]::PostMessage([IntPtr]$open[0], 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
        else { $null = [U]::SetForegroundWindow([IntPtr]$open[0]); [Windows.Forms.SendKeys]::SendWait('{ESC}') }
        Start-Sleep -Milliseconds 500
    }
}
