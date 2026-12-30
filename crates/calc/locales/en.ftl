# SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
# This file is part of LibreGUI. You may use it under the terms of the
# MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

# Ours come on top of the messages of `crates/editor/locales`; the same name
# replaces the message there, with all its attributes.

# Commands
new = New
    .keys = Ctrl+N
    .hint = Starts an empty workbook.
open = Open…
    .keys = Ctrl+O
    .hint = Opens an existing spreadsheet.
save = Save
    .keys = Ctrl+S
    .hint = Saves the spreadsheet in its file.
save-as = Save As…
    .keys = Ctrl+Shift+S F12
    .hint = Saves under another name or in another format.
export-pdf = Export as PDF…
    .hint = Creates a PDF that looks the same everywhere.
close-document = Close Spreadsheet
    .keys = Ctrl+W
    .hint = Closes the spreadsheet; the window stays open.
paste = Paste
    .keys = Ctrl+V
    .hint = Pastes the clipboard from the active cell on.
cut = Cut
    .keys = Ctrl+X
    .hint = Moves the selection to the clipboard.
copy = Copy
    .keys = Ctrl+C
    .hint = Copies the selection to the clipboard.
undo = Undo
    .keys = Ctrl+Z
    .hint = Takes back the last change.
redo = Redo
    .keys = Ctrl+Y
    .hint = Does the change again that was taken back.
paste-values = Paste Values
    .hint = Pastes results instead of formulas, without formatting.
paste-transpose = Paste Transposed
    .hint = Swaps rows and columns while pasting.
bold = Bold
    .keys = Ctrl+B Ctrl+2
    .hint = Makes the text bold.
italic = Italic
    .keys = Ctrl+I Ctrl+3
    .hint = Makes the text italic.
underline = Underline
    .keys = Ctrl+U Ctrl+4
    .hint = Underlines the text.
grow = Increase Font Size
    .hint = Makes the text one step larger.
shrink = Decrease Font Size
    .hint = Makes the text one step smaller.
font-dialog = Font…
    .hint = Shows all settings of the font.
border-bottom = Bottom Border
border-top = Top Border
border-left = Left Border
border-right = Right Border
border-all = All Borders
border-outer = Outside Borders
border-inner = Inside Borders
border-thick = Thick Outside Borders
border-none = No Border
align-top = Top Align
align-middle = Middle Align
align-bottom = Bottom Align
align-left = Align Left
align-center = Center
align-right = Align Right
indent-less = Decrease Indent
indent-more = Increase Indent
wrap-text = Wrap Text
    .hint = Shows long text in several lines of the cell.
merge-center = Merge & Center
    .hint = Joins the selected cells into a large one; once more parts them again.
alignment-dialog = Alignment…
    .hint = Shows all settings of the alignment.
number-general = General
number-currency = Currency
number-percent = Percent
number-thousands = Number with Thousands Separator
number-date = Date
number-time = Time
number-scientific = Scientific
number-text = Text
decimals-more = Increase Decimal
decimals-less = Decrease Decimal
number-dialog = More Number Formats…
insert-rows = Insert Rows
    .hint = Inserts as many rows above the selection as it has.
insert-columns = Insert Columns
    .hint = Inserts as many columns left of the selection as it has.
insert-sheet = Insert Sheet
    .keys = Shift+F11
delete-rows = Delete Rows
delete-columns = Delete Columns
row-height = Row Height…
column-width = Column Width…
row-autofit = AutoFit Row Height
column-autofit = AutoFit Column Width
hide-rows = Hide Rows
    .keys = Ctrl+9
show-rows = Unhide Rows
    .keys = Ctrl+Shift+9
hide-columns = Hide Columns
    .keys = Ctrl+0
show-columns = Unhide Columns
format-cells = Format Cells…
    .keys = Ctrl+1
autosum = AutoSum
    .keys = Alt+Equals
    .hint = Writes a sum of the numbers next to it.
clear-all = Clear All
clear-formats = Clear Formats
clear-contents = Clear Contents
clear-notes = Clear Notes
select-all = Select All
    .keys = Ctrl+A
go-to = Go To…
    .keys = Ctrl+G F5
chart-column = Column Chart
    .hint = Draws a chart of the selected cells.
chart-bar = Bar Chart
chart-line = Line Chart
chart-pie = Pie Chart
chart-area = Area Chart
chart-scatter = Scatter Chart
portrait = Portrait
landscape = Landscape
print-area-set = Set Print Area
print-area-clear = Clear Print Area
page-setup = Page Setup…
define-name = Define Name…
    .hint = Gives the selected cells a name for use in formulas.
show-formulas = Show Formulas
    .hint = Shows formulas in the cells instead of results.
trace-precedents = Trace Precedents
    .hint = Shows with arrows which cells the formula uses.
trace-dependents = Trace Dependents
    .hint = Shows with arrows which formulas use the cell.
trace-remove = Remove Arrows
calculate-now = Calculate Now
    .keys = F9
sort-ascending = Sort A to Z
    .hint = Sorts the table by the column of the active cell.
sort-descending = Sort Z to A
    .hint = Sorts the table the other way round.
filter = Filter
    .keys = Ctrl+Shift+L
    .hint = Shows buttons for filtering at the headers or removes them.
text-to-columns = Text to Columns…
    .hint = Parts the text of one column into several.
remove-duplicates = Remove Duplicates…
    .hint = Deletes rows that occur before.
validation = Data Validation…
    .hint = Sets what may be entered into the cells.
goal-seek = Goal Seek…
    .hint = Finds the input that gives a formula the wanted result.
group-rows = Group Rows
ungroup-rows = Ungroup Rows
note = Note…
    .keys = Shift+F2
    .hint = Writes or changes the note of the cell.
note-delete = Delete Note
protect-sheet = Protect Sheet…
unprotect-sheet = Unprotect Sheet…
gridlines = Gridlines
formula-bar = Formula Bar
freeze-panes = Freeze Panes
    .hint = Keeps rows above and columns left of the active cell in place; once more releases them.
freeze-row = Freeze Top Row
freeze-column = Freeze First Column
zoom-in = Zoom In
    .keys = Ctrl+Alt+Plus
zoom-out = Zoom Out
    .keys = Ctrl+Alt+Minus
zoom-100 = 100%
next-sheet = Next Sheet
    .keys = Ctrl+PageDown
previous-sheet = Previous Sheet
    .keys = Ctrl+PageUp

# Ribbon: tabs and groups
tab-file = File
tab-home = Home
tab-insert = Insert
tab-page-layout = Page Layout
tab-formulas = Formulas
tab-data = Data
tab-review = Review
tab-view = View
group-clipboard = Clipboard
group-font = Font
group-alignment = Alignment
group-number = Number
group-cells = Cells
group-editing = Editing
group-charts = Charts
group-page-setup = Page Setup
group-sheet-options = Sheet Options
group-function-library = Function Library
group-names = Defined Names
group-auditing = Formula Auditing
group-calculation = Calculation
group-sort-filter = Sort & Filter
group-data-tools = Data Tools
group-forecast = Forecast
group-outline = Outline
group-notes = Notes
group-protect = Protect
group-show = Show
group-zoom = Zoom
group-window = Window
paste-menu = Paste
borders = Borders
fill-color = Fill Color
font-color = Font Color
number-format = Number Format
insert-menu = Insert
delete-menu = Delete
format-menu = Format
clear-menu = Clear
sort-filter-menu = Sort & Filter
orientation = Orientation
print-area = Print Area
freeze-menu = Freeze Panes

# Window
untitled-sheet = Untitled Spreadsheet
sheet-name = Sheet{ $number }
name-box = Name Box
sheet-label = Sheet
open-hint = Open a spreadsheet (Ctrl+O) or drop it here
filter-sheets = Spreadsheets
status-ready = Ready
status-edit = Edit
sheet-rename = Rename
sheet-delete = Delete
sheet-left = Move Left
sheet-right = Move Right
sheet-copy = Create a Copy
sheet-hide = Hide
sheet-show = Unhide “{ $name }”
refused = LibreOffice refused this: { $title }
helper-failed = This did not work: { $detail }
chart-name = Chart

# Filter
filter-clear = Clear Filter
filter-search = Search
filter-select-all = (Select All)
filter-empty = (Blanks)

# Dialogs
row-height-label = Row height (mm):
column-width-label = Column width (mm):
go-to-label = Reference:
name-label = Name:
refers-to-label = Refers to:
goal-formula = Set cell:
goal-value = To value:
goal-variable = By changing cell:
goal-done = Result of the goal seek: { $Result }
has-headers = My data has headers
duplicates-done = { $Removed } duplicate rows removed, { $Kept } remain.
separators-label = Delimiters:
separators-merge = Treat consecutive delimiters as one
validation-allow = Allow:
validation-any = Any value
validation-whole = Whole number
validation-decimal = Decimal
validation-list = List
validation-date = Date
validation-time = Time
validation-length = Text length
validation-custom = Custom
validation-data = Data:
operator-between = between
operator-not-between = not between
operator-equal = equal to
operator-not-equal = not equal to
operator-greater = greater than
operator-less = less than
operator-greater-equal = greater than or equal to
operator-less-equal = less than or equal to
validation-first = Minimum, value or source:
validation-second = Maximum:
validation-blank = Ignore blank
validation-input-title = Title of the input message:
validation-input = Input message:
validation-alert = Style of the error alert:
alert-stop = Stop
alert-warning = Warning
alert-info = Information
validation-error-title = Title of the error alert:
validation-error = Error message:
note-label = Text of the note:
password-label = Password (optional):
margin-top = Top (mm):
margin-bottom = Bottom (mm):
margin-left = Left (mm):
margin-right = Right (mm):
page-scale = Scaling (%):
center-across = Center horizontally
center-down = Center vertically
print-grid = Print gridlines
print-headers = Print row and column headings

# Format Cells
tab-number = Number
tab-alignment = Alignment
tab-font = Font
tab-border = Border
tab-fill = Fill
tab-protection = Protection
category-number = Number
category-fraction = Fraction
example-label = Sample:
format-now = Until now: { $code }
align-across = Horizontal:
across-general = General
across-left = Left
across-center = Center
across-right = Right
across-justify = Justify
across-fill = Fill
align-down = Vertical:
down-standard = Standard
down-top = Top
down-center = Center
down-bottom = Bottom
indent-label = Indent:
angle-label = Rotation (degrees):
shrink-to-fit = Shrink to fit
size-label = Size:
strikeout = Strikethrough
line-label = Line:
line-thin = Thin
line-medium = Medium
line-thick = Thick
line-color = Line Color
cell-locked = Locked
cell-hidden = Formulas hidden
cell-protection-note = Both take effect only once the sheet is protected.

# Fill
fill-menu = Fill
fill-down = Down
    .keys = Ctrl+D
fill-right = Right
    .keys = Ctrl+R
fill-up = Up
fill-left = Left

# Cells that move
cells-down = Insert Cells, Shift Down
cells-right = Insert Cells, Shift Right
cells-up = Delete Cells, Shift Up
cells-left = Delete Cells, Shift Left

# Font effects
font-effects = Font Effects
strike = Strike Through
    .keys = Ctrl+5
superscript = Superscript
subscript = Subscript
underline-double = Double Underline

# Arrows
trace-menu = Remove Arrows
trace-remove-precedents = Remove Precedent Arrows
trace-remove-dependents = Remove Dependent Arrows

# Page breaks
breaks = Breaks
row-break = Insert Break above Row
column-break = Insert Break left of Column
row-break-delete = Remove Break above Row
column-break-delete = Remove Break left of Column
breaks-reset = Reset All Page Breaks

# Conditional formatting
group-styles = Styles
condition-menu = Conditional Formatting
condition-add = New Rule…
condition-clear = Clear Rules from Selected Cells
condition-operator = Cell value is:
condition-formula = Formula is TRUE
condition-first = Value or formula:
condition-second = Second value (only for “between”):
condition-look = Format:
look-red = Light red fill, dark red text
look-yellow = Yellow fill, dark yellow text
look-green = Green fill, dark green text

# Header and footer
group-header = Header & Footer
header-footer = Header & Footer…
header-left = Header left:
header-center = Header center:
header-right = Header right:
footer-left = Footer left:
footer-center = Footer center:
footer-right = Footer right:

# Sort dialog
sort-dialog = Custom Sort…
sort-first = Sort by column:
sort-second = Then by column:
sort-third = Last by column:
sort-order = Order:
sort-up = Ascending
sort-down = Descending

# Subtotals
subtotals-menu = Subtotal
subtotals = Subtotals…
subtotals-remove = Remove Subtotals
subtotals-group = At each change in column:
subtotals-function = Use function:
subtotals-column = Add subtotal to column:
function-sum = Sum
function-count = Count
function-average = Average
function-max = Max
function-min = Min

# Find and replace
find-menu = Find & Select
find = Find…
    .keys = Ctrl+F
replace = Replace…
    .keys = Ctrl+H
find-text = Find what:
replace-text = Replace with:
find-case = Match case
find-whole = Match entire cell contents
find-done = { $Count } cells found.
replace-done = { $Count } replacements made.

# Names
name-remove = Delete Name…

# More charts
chart-doughnut = Doughnut Chart
chart-radar = Radar Chart

# Pivot table
group-tables = Tables

# Cell styles
styles-menu = Cell Styles
style-default = Normal
style-good = Good
style-neutral = Neutral
style-bad = Bad
style-heading = Heading 1
style-total = Total

# Fit to pages
group-fit = Scale to Fit
fit-page = Fit Sheet on One Page
fit-width = Fit All Columns on One Page
fit-none = No Scaling

# AutoSum with other functions
auto-menu = More Functions
auto-average = Average
auto-count = Count Numbers
auto-max = Max
auto-min = Min

# Link
group-links = Links
link = Link…
    .keys = Ctrl+K
link-text = Text to display:
link-address = Address:

# Recent files
recent-files = Recent

# Dark mode
dark-mode = Dark Mode

# Insert function
functions = Insert Function…
    .keys = Shift+F3
functions-search = Search for a function

# Verified commands of AP7
align-justify = Justify
    .hint = Spreads the text evenly across the width of the cell.
clear-direct = Clear Direct Formatting
    .hint = Puts the cells back to what their style says.
outline-menu = Outline
outline-auto = Auto Outline
    .hint = Outlines by the formulas that sum up rows or columns.
outline-clear = Clear Outline
detail-show = Show Detail
    .hint = Unfolds the outline within the selected cells again.
detail-hide = Hide Detail
filter-remove = Clear Filter
    .hint = Shows all rows again and keeps the filter buttons.
date-now = Current Date
    .keys = Ctrl+Semicolon
time-now = Current Time
    .keys = Ctrl+Colon
calculate-auto = Calculate Automatically
check-errors = Trace Error
    .hint = Shows with arrows where an error value comes from.
select-row = Select Row
    .keys = Shift+Space
select-column = Select Column
    .keys = Ctrl+Space
values-highlight = Value Highlighting
    .hint = Colours numbers blue, texts black and formulas green.
chart-stacked = Stacked
chart-column-stacked = Stacked Columns
chart-bar-stacked = Stacked Bars
print = Print …
    .keys = Ctrl+P
    .hint = Makes a PDF and opens it for printing.

# Sheet tabs
sheet-color = Tab Color
no-color = No Color

# PivotTable
pivot = PivotTable
    .hint = Summarises a table.
pivot-create = Create PivotTable …
pivot-source = Change Data Source …
pivot-choose-data = Choose the data that you want to analyze.
pivot-range = Table/Range:
pivot-place = Where should the PivotTable be placed?
pivot-new-sheet = New Worksheet
pivot-old-sheet = Existing Worksheet
pivot-location = Location:
pivot-problem-reference = There is no such range. Write it like this: Sheet1!A1:C5
pivot-problem-header = The range needs different headers in its first row and data below.
pivot-problem-overlap = There is data already which the PivotTable would cover.
pivot-pane = PivotTable Fields
pivot-close = Close Field List
pivot-choose-fields = Choose fields to add to report:
pivot-search = Search
pivot-drag = Drag fields between areas:
pivot-filters = Filters
pivot-columns = Columns
pivot-rows = Rows
pivot-values = Values
pivot-values-entry = Σ Values
pivot-total = Grand Total
pivot-field = Select field:
pivot-move-up = Move Up
pivot-move-down = Move Down
pivot-move-to = Move to { $area }
pivot-remove = Remove Field
pivot-summarize = Summarize values by
pivot-sum = Sum
pivot-count = Count
pivot-average = Average
pivot-max = Max
pivot-min = Min
pivot-product = Product
pivot-sum-of = Sum of { $name }
pivot-count-of = Count of { $name }
pivot-average-of = Average of { $name }
pivot-max-of = Max of { $name }
pivot-min-of = Min of { $name }
pivot-product-of = Product of { $name }
tab-pivot-analyze = PivotTable Analyze
tab-pivot-design = Design
group-pivot = Data
group-pivot-show = Show
group-pivot-layout = Layout
pivot-refresh = Refresh
    .keys = Alt+F5
pivot-delete = Delete PivotTable
pivot-fields = Field List
pivot-subtotals = Subtotals
pivot-subtotals-show = Show Subtotals
pivot-subtotals-hide = Do Not Show Subtotals
pivot-grand = Grand Totals
pivot-grand-on = On for Rows and Columns
pivot-grand-off = Off for Rows and Columns
pivot-grand-rows = On for Rows Only
pivot-grand-columns = On for Columns Only
sidebar-functions = Functions
functions-deck-category = Category
functions-deck-all = All
functions-deck-search = Search for a function
functions-deck-insert = Insert
