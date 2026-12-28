# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Reads a presentation with a hidden, separate PowerPoint instance and writes
# the features that matter for the LibreGui round-trip as JSON.
param(
    [Parameter(Mandatory = $true)] [string] $Path,
    [string] $OutFile = ($Path + '.json')
)
$ErrorActionPreference = 'Stop'
$fullPath = [IO.Path]::GetFullPath($Path)
$powerPoint = New-Object -ComObject PowerPoint.Application
$document = $null
try {
    # ReadOnly and Untitled prevent PowerPoint from changing the source or
    # reusing a document that is already open in the user's instance.
    $document = $powerPoint.Presentations.Open($fullPath, $false, $false, $true)
    $slides = @()
    foreach ($slide in $document.Slides) {
        $shapes = @()
        foreach ($shape in $slide.Shapes) {
            $text = ''
            $paragraphs = @()
            if ($shape.HasTextFrame -and $shape.TextFrame.HasText) {
                $text = $shape.TextFrame.TextRange.Text
                $paragraphCount = @($text -split "`r").Count
                for ($i = 1; $i -le $paragraphCount; $i++) {
                    $paragraph = $shape.TextFrame.TextRange.Paragraphs($i, 1)
                    $paragraphs += [ordered]@{
                        text = $paragraph.Text
                        level = $paragraph.IndentLevel
                    }
                }
            }
            $shapes += [ordered]@{
                name = $shape.Name
                type = $shape.Type
                rotation = [math]::Round($shape.Rotation, 3)
                left = [math]::Round($shape.Left, 3)
                top = [math]::Round($shape.Top, 3)
                width = [math]::Round($shape.Width, 3)
                height = [math]::Round($shape.Height, 3)
                text = $text
                paragraphs = $paragraphs
                groupedShapes = if ($shape.Type -eq 6) { $shape.GroupItems.Count } else { 0 }
                table = if ($shape.HasTable) { @{
                    rows = $shape.Table.Rows.Count
                    columns = $shape.Table.Columns.Count
                } } else { $null }
            }
        }
        $notes = @()
        foreach ($shape in $slide.NotesPage.Shapes) {
            if ($shape.HasTextFrame -and $shape.TextFrame.HasText) {
                $text = $shape.TextFrame.TextRange.Text.Trim()
                # Automatic slide-number placeholders are not speaker notes.
                if ($text -and $text -notmatch '^\s*\d+\s*$') { $notes += $text }
            }
        }
        $transition = $slide.SlideShowTransition
        $footer = $slide.HeadersFooters.Footer
        $slides += [ordered]@{
            number = $slide.SlideNumber
            name = $slide.Name
            hidden = [bool] $transition.Hidden
            shapes = $shapes
            notes = $notes
            footer = [ordered]@{
                text = $footer.Text
                visible = [bool] $footer.Visible
            }
            transition = [ordered]@{
                entryEffect = $transition.EntryEffect
                duration = $transition.Duration
                advanceOnClick = [bool] $transition.AdvanceOnClick
                advanceTime = $transition.AdvanceTime
            }
        }
    }
    $result = [ordered]@{
        path = $fullPath
        powerPointVersion = $powerPoint.Version
        slideCount = $document.Slides.Count
        slides = $slides
    }
    $result | ConvertTo-Json -Depth 7 | Set-Content -Path $OutFile -Encoding UTF8
    Get-Item $OutFile | Select-Object -ExpandProperty FullName
}
finally {
    if ($null -ne $document) { $document.Close() }
    $powerPoint.Quit()
    $null = [Runtime.InteropServices.Marshal]::ReleaseComObject($powerPoint)
}
