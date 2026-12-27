# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Creates, inspects or surveys documents with the installed Microsoft Word.
# Uses its own hidden Word instance and never touches documents already open.
param([ValidateSet('create', 'inspect', 'survey')] [string] $Mode, [string] $Path)
$ErrorActionPreference = 'Stop'
$word = New-Object -ComObject Word.Application
$word.Visible = $false
$word.DisplayAlerts = 0
try {
    if ($Mode -eq 'create') {
        $doc = $word.Documents.Add()
        $sel = $word.Selection
        $sel.Style = $doc.Styles.Item(-2)            # Heading 1
        $sel.TypeText('Bericht'); $sel.TypeParagraph()
        $sel.TypeText('Ein Absatz mit Fussnote und Kommentar.'); $sel.TypeParagraph()
        $p = $doc.Paragraphs.Item(2).Range
        $null = $doc.Footnotes.Add($doc.Range($p.End - 1, $p.End - 1), [Type]::Missing, 'Eine Fussnote.')
        $null = $doc.Comments.Add($p.Words.Item(1), 'Ein Kommentar.')
        $sel.EndKey(6) | Out-Null
        $table = $doc.Tables.Add($sel.Range, 2, 3)
        $table.Style = -155                          # Table Grid
        $table.Cell(1, 1).Range.Text = 'A'; $table.Cell(2, 3).Range.Text = 'F'
        $section = $doc.Sections.Item(1)
        $null = $section.Footers.Item(1).PageNumbers.Add(1)
        $doc.TrackRevisions = $true
        $sel.EndKey(6) | Out-Null; $sel.TypeText('Nachverfolgt eingefuegt.')
        $doc.TrackRevisions = $false
        $doc.SaveAs2($Path, 16)
        $doc.Close($false)
    }
    elseif ($Mode -eq 'inspect') {
        $doc = $word.Documents.Open($Path, $false, $true)
        $s = $doc.Sections.Item(1)
        $facts = [ordered]@{
            paragraphs  = $doc.Paragraphs.Count
            tables      = $doc.Tables.Count
            footnotes   = $doc.Footnotes.Count
            comments    = $doc.Comments.Count
            revisions   = $doc.Revisions.Count
            footerFields = $s.Footers.Item(1).Range.Fields.Count
            footerPageNumbers = $s.Footers.Item(1).PageNumbers.Count
            heading     = $doc.Paragraphs.Item(1).Style.NameLocal
            tableStyle  = if ($doc.Tables.Count) { $doc.Tables.Item(1).Style.NameLocal }
            font        = $doc.Paragraphs.Item(2).Range.Font.Name
            size        = $doc.Paragraphs.Item(2).Range.Font.Size
            marginLeft  = [math]::Round($doc.PageSetup.LeftMargin, 1)
            pages       = $doc.ComputeStatistics(2)
            text        = ($doc.Content.Text -replace '[\r\a]+', ' / ')
        }
        $facts.GetEnumerator() | ForEach-Object { '{0} = {1}' -f $_.Key, $_.Value }
        $doc.Close($false)
    }
    else {
        $doc = $word.Documents.Add()
        $n = $doc.Styles.Item(-1); $ps = $doc.PageSetup
        "version = $($word.Version), ui language = $($word.Language)"
        "font = $($n.Font.Name) $($n.Font.Size), space after = $($n.ParagraphFormat.SpaceAfter) pt, line spacing = $($n.ParagraphFormat.LineSpacing) pt (rule $($n.ParagraphFormat.LineSpacingRule))"
        "page = $($ps.PageWidth) x $($ps.PageHeight) pt, margins left $($ps.LeftMargin) right $($ps.RightMargin) top $($ps.TopMargin) bottom $($ps.BottomMargin)"
        $word.CustomizationContext = $word.NormalTemplate
        $mods = [ordered]@{ 'Strg' = 512; 'Strg+Umschalt' = 768; 'Strg+Alt' = 1536 }
        $keys = @{}
        65..90 + 48..57 | ForEach-Object { $keys[[string][char]$_] = $_ }
        foreach ($m in $mods.GetEnumerator()) {
            foreach ($k in ($keys.GetEnumerator() | Sort-Object Name)) {
                $command = $word.FindKey($m.Value + $k.Value).Command
                if ($command) { "$($m.Key)+$($k.Name) = $command" }
            }
        }
        $doc.Close($false)
    }
}
finally {
    $word.Quit($false)
    $null = [Runtime.InteropServices.Marshal]::ReleaseComObject($word)
}
