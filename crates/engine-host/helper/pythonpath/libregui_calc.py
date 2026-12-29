# SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
# This file is part of LibreGUI. You may use it under the terms of the
# MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

"""What UNO commands cannot do in Calc, or only through a dialog.

Every function takes the document model, its controller and the arguments as a
dict. Sheets count from 0; ranges are written like "A1:C5" and mean the active
sheet. No function may open a dialog: on Windows that blocks LibreOffice.
"""
import re

import uno
from com.sun.star.beans import PropertyValue
from com.sun.star.lang import Locale
from com.sun.star.table import CellRangeAddress

# These change nothing, so they leave no step to undo. "validation", "names"
# and "page" also set; without a change LibreOffice drops the empty step.
READS = {"sheets", "cell", "filters", "filter_values", "functions", "measure",
         "name_here", "pivot_source", "pivot_read", "pivot_items"}
READS |= set((
    "find",
    "choices",
    # New reading functions go above this line.
))


def enum(kind, name):
    return uno.Enum("com.sun.star." + kind, name)


def prop(name, value):
    result = PropertyValue()
    result.Name, result.Value = name, value
    return result


def sheet_of(controller):
    return controller.ActiveSheet


def range_of(controller, arguments):
    """The range named in "Range", or else the selected one."""
    name = arguments.get("Range")
    if name:
        return sheet_of(controller).getCellRangeByName(name)
    selected = controller.Model.CurrentSelection
    if selected.supportsService("com.sun.star.sheet.SheetCellRanges"):
        if not selected.Count:
            raise ValueError("no visible cell is selected")
        return selected.getByIndex(0)
    return selected


def letters(column):
    text = ""
    column += 1
    while column:
        column, rest = divmod(column - 1, 26)
        text = chr(65 + rest) + text
    return text


def name_of(address):
    """ "A1:C5" for a CellRangeAddress."""
    first = letters(address.StartColumn) + str(address.StartRow + 1)
    last = letters(address.EndColumn) + str(address.EndRow + 1)
    return first if first == last else first + ":" + last


# --- Sheets ---------------------------------------------------------------

def sheets(document, controller, arguments):
    found = []
    for sheet in document.Sheets:
        found.append({"Name": sheet.Name, "Visible": sheet.IsVisible,
                      "Color": sheet.TabColor, "Protected": sheet.isProtected()})
    # The engine does not report the last two as states of their commands.
    return {"Sheets": found, "Active": sheet_of(controller).RangeAddress.Sheet,
            "Automatic": document.isAutomaticCalculationEnabled(),
            "Highlight": controller.IsValueHighlightingEnabled}


def sheet_insert(document, controller, arguments):
    document.Sheets.insertNewByName(arguments["Name"], arguments["Index"])
    controller.setActiveSheet(document.Sheets.getByIndex(arguments["Index"]))


def sheet_remove(document, controller, arguments):
    visible = [s for s in document.Sheets if s.IsVisible]
    if len(visible) > 1:
        document.Sheets.removeByName(arguments["Name"])


def sheet_rename(document, controller, arguments):
    document.Sheets.getByName(arguments["Name"]).Name = arguments["New"]


def sheet_move(document, controller, arguments):
    """Index is the place before which the sheet goes, as LibreOffice has it."""
    if arguments.get("Copy"):
        document.Sheets.copyByName(arguments["Name"], arguments["New"],
                                   arguments["Index"])
        controller.setActiveSheet(document.Sheets.getByName(arguments["New"]))
    else:
        document.Sheets.moveByName(arguments["Name"], arguments["Index"])


def sheet_show(document, controller, arguments):
    sheet = document.Sheets.getByName(arguments["Name"])
    visible = [s for s in document.Sheets if s.IsVisible]
    if arguments["Visible"] or len(visible) > 1:
        sheet.IsVisible = arguments["Visible"]


def sheet_color(document, controller, arguments):
    document.Sheets.getByName(arguments["Name"]).TabColor = arguments["Color"]


def sheet_protect(document, controller, arguments):
    sheet = sheet_of(controller)
    if arguments["On"]:
        sheet.protect(arguments.get("Password", ""))
    else:
        sheet.unprotect(arguments.get("Password", ""))


# --- Cells ----------------------------------------------------------------

# How clipboard content with formats is announced.
FORMATTED = ("text/html", "application/x-openoffice-html",
             "application/x-openoffice-biff", "application/x-openoffice-sylk",
             "application/x-openoffice-embed-source", "text/rtf",
             "text/richtext", "application/x-openoffice-rtf")


def plain_lines(text):
    return text.replace("\r\n", "\n").replace("\r", "\n").rstrip("\n")


def formatted_clipboard(text):
    """The system's clipboard if it holds `text` with formats as well."""
    context = uno.getComponentContext()
    try:
        clipboard = context.ServiceManager.createInstanceWithContext(
            "com.sun.star.datatransfer.clipboard.SystemClipboard", context)
        contents = clipboard.getContents()
        flavors = contents.getTransferDataFlavors()
        if not any(f.MimeType.startswith(FORMATTED) for f in flavors):
            return None
        plain = next(f for f in flavors if f.MimeType.startswith("text/plain"))
        # It may have changed since the window pasted.
        if plain_lines(contents.getTransferData(plain)) != plain_lines(text):
            return None
        return contents
    except Exception:  # such as a system without a clipboard for us
        return None


def paste_text(document, controller, arguments):
    """Content of other programs. With "Plain" not set and formats on the
    clipboard, LibreOffice takes it from there. Otherwise tabs part the columns,
    line ends the rows, and each piece is taken as if it had been typed."""
    # On a protected sheet LibreOffice would answer with a dialog.
    if not arguments.get("Plain") and not sheet_of(controller).isProtected():
        contents = formatted_clipboard(arguments["Text"])
        if contents is not None:
            controller.insertTransferable(contents)
            return
    text = arguments["Text"].replace("\r\n", "\n").replace("\r", "\n")
    rows = [row.split("\t") for row in text.rstrip("\n").split("\n")]
    start = range_of(controller, arguments).RangeAddress
    sheet = sheet_of(controller)
    width = max(len(row) for row in rows)
    for y, row in enumerate(rows):
        for x, piece in enumerate(row):
            cell = sheet.getCellByPosition(start.StartColumn + x,
                                           start.StartRow + y)
            cell.FormulaLocal = piece
    target = sheet.getCellRangeByPosition(
        start.StartColumn, start.StartRow,
        start.StartColumn + width - 1, start.StartRow + len(rows) - 1)
    controller.select(target)


def clear(document, controller, arguments):
    """Flags are those of com.sun.star.sheet.CellFlags."""
    range_of(controller, arguments).clearContents(arguments["Flags"])


def fill(document, controller, arguments):
    """Extends Source over Target, which contains it."""
    source = sheet_of(controller).getCellRangeByName(arguments["Source"]).RangeAddress
    target = sheet_of(controller).getCellRangeByName(arguments["Target"])
    whole = target.RangeAddress
    down = whole.EndRow > source.EndRow
    up = whole.StartRow < source.StartRow
    right = whole.EndColumn > source.EndColumn
    if down or up:
        count = source.EndRow - source.StartRow + 1
        direction = "TO_BOTTOM" if down else "TO_TOP"
    else:
        count = source.EndColumn - source.StartColumn + 1
        direction = "TO_RIGHT" if right else "TO_LEFT"
    target.fillAuto(enum("sheet.FillDirection", direction), count)
    controller.select(target)


def format_code(document, controller, arguments):
    """A number format as its code in the language of the document, or as in
    English."""
    cells = range_of(controller, arguments)
    formats, locale = document.NumberFormats, document.CharLocale
    code = arguments["Code"]
    if arguments.get("English"):
        key = formats.addNewConverted(code, Locale("en", "US", ""), locale)
    else:
        key = formats.queryKey(code, locale, False)
        if key == -1:
            key = formats.addNew(code, locale)
    cells.NumberFormat = key


CELL = ("CharFontName", "CharHeight", "CharWeight", "CharPosture",
        "CharUnderline", "CharStrikeout", "CharColor", "CellBackColor",
        "IsTextWrapped", "HoriJustify", "VertJustify", "ParaIndent",
        "RotateAngle", "ShrinkToFit", "NumberFormat")
SIDES = ("Top", "Bottom", "Left", "Right")


def plain(value):
    """JSON knows no UNO enumerations."""
    if isinstance(value, uno.Enum):
        return value.value
    return value


def cell(document, controller, arguments):
    """All that the dialog "Format Cells" shows."""
    cells = range_of(controller, arguments)
    first = cells.getCellByPosition(0, 0)
    result = {}
    for name in CELL:
        try:
            result[name] = plain(getattr(cells, name))
        except Exception:
            result[name] = None
    form = document.NumberFormats.getByKey(first.NumberFormat)
    result["FormatCode"] = form.FormatString
    result["FormatType"] = form.Type
    protection = first.CellProtection
    result["Locked"] = protection.IsLocked
    result["FormulaHidden"] = protection.IsFormulaHidden
    result["Merged"] = cells.getIsMerged()
    result["Range"] = name_of(cells.RangeAddress)
    result["Text"] = first.String
    for side in SIDES:
        line = getattr(first, side + "Border2")
        result[side] = [line.LineStyle, line.LineWidth, line.Color]
    return result


def cell_set(document, controller, arguments):
    """Sets the properties given; "Locked" and "FormulaHidden" belong together."""
    cells = range_of(controller, arguments)
    kinds = {"CharPosture": "awt.FontSlant", "HoriJustify":
             "table.CellHoriJustify"}
    for name in CELL:
        if name not in arguments:
            continue
        value = arguments[name]
        if name in kinds:
            value = enum(kinds[name], value)
        setattr(cells, name, value)
    if "FormatCode" in arguments:
        format_code(document, controller, {"Code": arguments["FormatCode"]})
    if "Locked" in arguments:
        protection = cells.getCellByPosition(0, 0).CellProtection
        protection.IsLocked = arguments["Locked"]
        protection.IsFormulaHidden = arguments["FormulaHidden"]
        cells.CellProtection = protection


def border(document, controller, arguments):
    """Sides is any of T B L R H V; Width in 1/100 mm, 0 takes the line away.
    Style is one of com.sun.star.table.BorderLineStyle."""
    cells = range_of(controller, arguments)
    line = uno.createUnoStruct("com.sun.star.table.BorderLine2")
    line.LineWidth = arguments["Width"]
    line.OuterLineWidth = arguments["Width"]
    line.LineStyle = arguments.get("Style", 0)
    line.Color = arguments.get("Color", 0)
    table = cells.TableBorder2
    for letter, name in (("T", "Top"), ("B", "Bottom"), ("L", "Left"),
                         ("R", "Right"), ("H", "Horizontal"), ("V", "Vertical")):
        wanted = letter in arguments["Sides"]
        if wanted:
            setattr(table, name + "Line", line)
        setattr(table, "Is" + name + "LineValid", wanted)
    table.IsDistanceValid = False
    cells.TableBorder2 = table


def size(document, controller, arguments):
    """Width or Height in 1/100 mm; 0 means optimal."""
    cells = range_of(controller, arguments)
    if "Width" in arguments:
        if arguments["Width"]:
            cells.Columns.Width = arguments["Width"]
        else:
            cells.Columns.OptimalWidth = True
    if "Height" in arguments:
        if arguments["Height"]:
            cells.Rows.Height = arguments["Height"]
        else:
            cells.Rows.OptimalHeight = True


def measure(document, controller, arguments):
    """Width and height of the first cell in 1/100 mm."""
    first = range_of(controller, arguments).getCellByPosition(0, 0)
    return {"Width": first.Columns.Width, "Height": first.Rows.Height}


def note(document, controller, arguments):
    """The note of the active cell; sets it when Text is given."""
    address = range_of(controller, arguments).getCellByPosition(0, 0).CellAddress
    notes = sheet_of(controller).Annotations
    text = ""
    for index in range(notes.Count):
        one = notes.getByIndex(index)
        place = one.Position
        if (place.Column, place.Row) == (address.Column, address.Row):
            text = one.String
            if "Text" in arguments:
                notes.removeByIndex(index)
            break
    if arguments.get("Text"):
        notes.insertNew(address, arguments["Text"])
    return {"Text": arguments.get("Text", text)}


# --- Data -----------------------------------------------------------------

def table_around(controller, arguments):
    """As Excel: a single cell stands for the filled block around it."""
    cells = range_of(controller, arguments)
    address = cells.RangeAddress
    if (address.StartColumn, address.StartRow) != (address.EndColumn, address.EndRow):
        return cells
    cursor = sheet_of(controller).createCursorByRange(cells)
    cursor.collapseToCurrentRegion()
    return sheet_of(controller).getCellRangeByName(name_of(cursor.RangeAddress))


def sort(document, controller, arguments):
    """Keys are [column within the range, ascending]."""
    cells = table_around(controller, arguments)
    fields = []
    for column, ascending in arguments["Keys"]:
        field = uno.createUnoStruct("com.sun.star.table.TableSortField")
        field.Field = column
        field.IsAscending = ascending
        field.IsCaseSensitive = arguments.get("CaseSensitive", False)
        fields.append(field)
    cells.sort((
        prop("SortFields", uno.Any("[]com.sun.star.table.TableSortField",
                                   tuple(fields))),
        prop("ContainsHeader", arguments["Header"]),
        prop("IsSortColumns", arguments.get("ByColumns", False)),
        prop("BindFormatsToContent", True)))


def database_ranges(document):
    """The named ones, and per sheet the one a plain AutoFilter uses."""
    known = document.DatabaseRanges
    for name in known.ElementNames:
        yield name, known.getByName(name)
    # Missing in the list of properties, so not reachable as an attribute.
    unnamed = document.getPropertyValue("UnnamedDatabaseRanges")
    for index in range(document.Sheets.Count):
        if unnamed.hasByTable(index):
            yield "", unnamed.getByTable(index)


def apply_filter(area, fields):
    descriptor = area.FilterDescriptor
    descriptor.ContainsHeader = True
    descriptor.setFilterFields3(tuple(fields))
    if fields:
        area.refresh()
        return
    # Without a condition LibreOffice leaves the rows hidden.
    rows = area.ReferredCells.Rows
    for index in range(rows.Count):
        row = rows.getByIndex(index)
        if row.IsFiltered:
            row.IsFiltered = False
            row.IsVisible = True


def filter_toggle(document, controller, arguments):
    """Turns the filter buttons of the table around the cursor on or off."""
    cells = table_around(controller, arguments)
    address = cells.RangeAddress
    ranges = document.DatabaseRanges
    for name, area in list(database_ranges(document)):
        if area.DataArea.Sheet == address.Sheet and area.AutoFilter:
            apply_filter(area, [])
            area.AutoFilter = False
            if name.startswith("LibreGUIFilter"):
                ranges.removeByName(name)
            return
    number = 1
    while ranges.hasByName("LibreGUIFilter" + str(number)):
        number += 1
    name = "LibreGUIFilter" + str(number)
    ranges.addNewByName(name, address)
    area = ranges.getByName(name)
    area.ContainsHeader = True
    area.AutoFilter = True


def filters(document, controller, arguments):
    """The places of all filter buttons on the active sheet, so that the GUI
    can open its own list instead of clicking them, and the pivot tables."""
    current = sheet_of(controller).RangeAddress.Sheet
    found = []
    for name, area in database_ranges(document):
        address = area.DataArea
        if address.Sheet == current and area.AutoFilter:
            found.append({"Name": name, "Range": name_of(address),
                          "Row": address.StartRow,
                          "First": address.StartColumn,
                          "Last": address.EndColumn,
                          "Filtered": [address.StartColumn + field.Field for field
                                       in area.FilterDescriptor.FilterFields3]})
    pivots, buttons = [], []
    sheet = sheet_of(controller)
    for table in sheet.DataPilotTables:
        pivots.append(name_of(table.OutputRange))
        buttons.extend(pivot_buttons(sheet, table))
    return {"Filters": found, "Pivots": pivots, "Buttons": buttons}


def pivot_buttons(sheet, table):
    """[table, fields, column, row, filtered] for each arrow of a PivotTable,
    so that the GUI can draw it and open its own list there."""
    places = name_places(sheet, table)
    names = field_names(table)
    rows = shown_order(sheet, table)[0]
    # In the compact layout, one arrow stands for all row fields.
    compact = bool(rows) and all(
        pivot_field(table, name).HasLayoutInfo
        and pivot_field(table, name).LayoutInfo.LayoutMode == COMPACT
        for name in rows)
    found = []
    if compact:
        row = table.getOutputRangeByType(PIVOT_RESULT).StartRow - 1
        found.append([table.Name, rows, table.OutputRange.StartColumn, row])
    for area, _, getter in PIVOT_AREAS:
        for field in entries(getattr(table, getter)()):
            if compact and area == "Rows":
                continue
            if field.Name in places and field.Name in names:
                column, row = places[field.Name]
                # A filter shows what it lets through next to its name.
                column += 1 if area == "Filters" else 0
                found.append([table.Name, [field.Name], column, row])
    for button in found:
        button.append(any(
            item.IsHidden
            for name in button[1]
            for item in entries(pivot_field(table, name).Items)))
    return found


def filter_values(document, controller, arguments):
    """The different entries of one column below its header, at most 10000:
    [shown text, value for filter_set, now visible]."""
    address = sheet_of(controller).getCellRangeByName(arguments["Range"]).RangeAddress
    sheet, found = sheet_of(controller), {}
    for row in range(address.StartRow + 1, address.EndRow + 1):
        one = sheet.getCellByPosition(arguments["Column"], row)
        kind = one.FormulaResultType2 if one.Type.value == "FORMULA" else 0
        number = one.Type.value == "VALUE" or kind == 1
        value = one.Value if number else one.String
        visible = not sheet.Rows.getByIndex(row).IsFiltered
        entry = found.setdefault(value, [one.String, value, False])
        entry[2] = entry[2] or visible
        if len(found) >= 10000:
            break
    # Numbers first, then texts, each in order, as Excel lists them.
    entries = sorted(found.values(), key=lambda e: (isinstance(e[1], str),
                     e[1].lower() if isinstance(e[1], str) else e[1]))
    return {"Values": entries}


def area_with_filter(document, controller, wanted):
    current = sheet_of(controller).RangeAddress.Sheet
    for _, area in database_ranges(document):
        if (area.DataArea.Sheet == current
                and name_of(area.DataArea) == wanted):
            return area
    raise ValueError("no filter at " + wanted)


def filter_set(document, controller, arguments):
    """Shows only the rows whose text in Column is one of Values; without
    Values the condition of that column goes away. Others are kept."""
    area = area_with_filter(document, controller, arguments["Range"])
    cells = area.ReferredCells
    descriptor = area.FilterDescriptor
    column = arguments["Column"] - cells.RangeAddress.StartColumn
    fields = [f for f in descriptor.FilterFields3 if f.Field != column]
    if arguments.get("Values") is not None:
        field = uno.createUnoStruct("com.sun.star.sheet.TableFilterField3")
        field.Field = column
        field.Connection = enum("sheet.FilterConnection", "AND")
        field.Operator = uno.getConstantByName(
            "com.sun.star.sheet.FilterOperator2.EQUAL")
        values = []
        for text in arguments["Values"]:
            # A number of the list comes as a number, a text as a text.
            number = not isinstance(text, str)
            value = uno.createUnoStruct("com.sun.star.sheet.FilterFieldValue")
            value.IsNumeric = number
            value.FilterType = uno.getConstantByName(
                "com.sun.star.sheet.FilterFieldType."
                + ("NUMERIC" if number else "STRING"))
            if number:
                value.NumericValue = text
            else:
                value.StringValue = text
            values.append(value)
        field.Values = tuple(values)
        fields.append(field)
    apply_filter(area, fields)


VALIDATION = ("ANY", "WHOLE", "DECIMAL", "DATE", "TIME", "TEXT_LEN", "LIST", "CUSTOM")


def validation(document, controller, arguments):
    """Sets it when Type is given, and returns what now holds."""
    cells = range_of(controller, arguments)
    if "Type" in arguments:
        rule = cells.Validation
        rule.Type = enum("sheet.ValidationType", arguments["Type"])
        rule.setOperator(enum("sheet.ConditionOperator",
                              arguments.get("Operator", "NONE")))
        first = arguments.get("Formula1", "").strip()
        if first.startswith("="):
            first = first[1:]
        elif arguments["Type"] == "LIST" and not first.startswith('"'):
            # As in Excel: yes;no
            entries = [entry.strip() for entry in first.split(";")]
            first = ";".join('"' + entry + '"' for entry in entries)
        rule.setFormula1(first)
        rule.setFormula2(arguments.get("Formula2", ""))
        rule.IgnoreBlankCells = arguments.get("IgnoreBlank", True)
        rule.ShowList = 1 if arguments.get("ShowList", True) else 0
        rule.ShowInputMessage = bool(arguments.get("InputText"))
        rule.InputTitle = arguments.get("InputTitle", "")
        rule.InputMessage = arguments.get("InputText", "")
        rule.ShowErrorMessage = arguments.get("ShowError", True)
        rule.ErrorAlertStyle = enum("sheet.ValidationAlertStyle",
                                    arguments.get("Alert", "STOP"))
        rule.ErrorTitle = arguments.get("ErrorTitle", "")
        rule.ErrorMessage = arguments.get("ErrorText", "")
        cells.Validation = rule
    rule = cells.Validation
    operator = rule.getOperator().value
    return {"Type": rule.Type.value,
            "Operator": "BETWEEN" if operator == "NONE" else operator,
            "Formula1": rule.getFormula1(), "Formula2": rule.getFormula2(),
            "IgnoreBlank": rule.IgnoreBlankCells, "ShowList": rule.ShowList != 0,
            "InputTitle": rule.InputTitle, "InputText": rule.InputMessage,
            "ShowError": rule.ShowErrorMessage,
            "Alert": rule.ErrorAlertStyle.value,
            "ErrorTitle": rule.ErrorTitle, "ErrorText": rule.ErrorMessage}


def condition_add(document, controller, arguments):
    """One rule: Operator of com.sun.star.sheet.ConditionOperator, formulas and
    the name of a cell style, made here from colours when it is missing."""
    styles = document.StyleFamilies.getByName("CellStyles")
    if not styles.hasByName(arguments["Style"]):
        style = document.createInstance("com.sun.star.style.CellStyle")
        styles.insertByName(arguments["Style"], style)
        style.CellBackColor = arguments.get("Back", -1)
        style.CharColor = arguments.get("Color", -1)
    cells = range_of(controller, arguments)
    first = cells.getCellByPosition(0, 0).CellAddress
    rules = cells.ConditionalFormat
    rules.addNew((
        prop("Operator", enum("sheet.ConditionOperator", arguments["Operator"])),
        prop("Formula1", arguments.get("Formula1", "")),
        prop("Formula2", arguments.get("Formula2", "")),
        prop("StyleName", arguments["Style"]),
        prop("SourcePosition", first)))
    cells.ConditionalFormat = rules


def names(document, controller, arguments):
    """Adds or removes a name when asked and returns all of them."""
    all_names = document.NamedRanges
    if arguments.get("Remove"):
        all_names.removeByName(arguments["Remove"])
    if arguments.get("Add"):
        if all_names.hasByName(arguments["Add"]):
            all_names.removeByName(arguments["Add"])
        start = sheet_of(controller).getCellByPosition(0, 0).CellAddress
        all_names.addNewByName(arguments["Add"], arguments["Content"], start, 0)
    return {"Names": [[n, all_names.getByName(n).Content]
                      for n in all_names.ElementNames]}


def name_here(document, controller, arguments):
    """The selected cells as the content of a new name."""
    address = range_of(controller, arguments).RangeAddress
    sheet = "$'" + sheet_of(controller).Name.replace("'", "''") + "'."
    text = sheet + "$" + letters(address.StartColumn) + "$" + str(address.StartRow + 1)
    if (address.StartColumn, address.StartRow) != (address.EndColumn, address.EndRow):
        text += ":$" + letters(address.EndColumn) + "$" + str(address.EndRow + 1)
    return {"Add": "", "Content": text}


def replace_duplicates(document, controller, arguments):
    """Removes rows that repeat an earlier one in the given columns; returns
    how many went."""
    cells = table_around(controller, arguments)
    address = cells.RangeAddress
    sheet = sheet_of(controller)
    rows = cells.getDataArray()
    first = 1 if arguments["Header"] else 0
    columns = arguments.get("Columns") or range(len(rows[0]))
    seen, repeated = set(), []
    for number, row in enumerate(rows[first:], first):
        key = tuple(str(row[c]).lower() for c in columns)
        if key in seen:
            repeated.append(number)
        seen.add(key)
    for number in reversed(repeated):
        gone = CellRangeAddress()
        gone.Sheet = address.Sheet
        gone.StartColumn, gone.EndColumn = address.StartColumn, address.EndColumn
        gone.StartRow = gone.EndRow = address.StartRow + number
        sheet.removeRange(gone, enum("sheet.CellDeleteMode", "UP"))
    return {"Removed": len(repeated), "Kept": len(rows) - first - len(repeated)}


def split_text(document, controller, arguments):
    """Text to columns at any of the characters in Separators."""
    cells = range_of(controller, arguments)
    address = cells.RangeAddress
    sheet = sheet_of(controller)
    pattern = "[" + re.escape(arguments["Separators"]) + "]"
    if arguments.get("Merge"):
        pattern += "+"
    for row in range(address.StartRow, address.EndRow + 1):
        text = sheet.getCellByPosition(address.StartColumn, row).String
        if not text:
            continue
        for offset, piece in enumerate(re.split(pattern, text)):
            sheet.getCellByPosition(address.StartColumn + offset,
                                    row).FormulaLocal = piece


def goal_seek(document, controller, arguments):
    sheet = sheet_of(controller)
    formula = sheet.getCellRangeByName(arguments["Formula"]).getCellByPosition(0, 0)
    variable = sheet.getCellRangeByName(arguments["Variable"]).getCellByPosition(0, 0)
    found = document.seekGoal(formula.CellAddress, variable.CellAddress,
                              arguments["Goal"])
    if arguments.get("Apply") and found.Divergence < 1e-6:
        variable.Value = found.Result
    return {"Result": found.Result, "Divergence": found.Divergence}


# --- Objects and page -----------------------------------------------------

CHARTS = {"column": ("Bar", {"Vertical": False}), "bar": ("Bar", {"Vertical": True}),
          "line": ("Line", {}), "pie": ("Pie", {}), "area": ("Area", {}),
          "scatter": ("XY", {"Lines": False}), "doughnut": ("Donut", {}),
          "radar": ("Net", {})}


def chart(document, controller, arguments):
    cells = table_around(controller, arguments)
    sheet = sheet_of(controller)
    kind, more = CHARTS[arguments["Kind"]]
    place = uno.createUnoStruct("com.sun.star.awt.Rectangle")
    after = sheet.getCellByPosition(cells.RangeAddress.EndColumn + 1,
                                    cells.RangeAddress.StartRow).Position
    place.X, place.Y, place.Width, place.Height = after.X + 300, after.Y, 12700, 7620
    charts = sheet.Charts
    number = 1
    while charts.hasByName(arguments["Name"] + " " + str(number)):
        number += 1
    name = arguments["Name"] + " " + str(number)
    charts.addNewByName(name, place, (cells.RangeAddress,),
                        arguments.get("ColumnHeaders", True),
                        arguments.get("RowHeaders", True))
    model = charts.getByName(name).EmbeddedObject
    diagram = model.createInstance("com.sun.star.chart." + kind + "Diagram")
    model.setDiagram(diagram)
    for key, value in more.items():
        setattr(model.Diagram, key, value)
    if arguments.get("Stacked"):
        model.Diagram.Stacked = True
    model.HasMainTitle = bool(arguments.get("Title"))
    if arguments.get("Title"):
        model.Title.String = arguments["Title"]
    return {"Name": name}


PAGE = ("IsLandscape", "Width", "Height", "LeftMargin", "RightMargin",
        "TopMargin", "BottomMargin", "PageScale", "ScaleToPagesX",
        "ScaleToPagesY", "CenterHorizontally", "CenterVertically", "PrintGrid",
        "PrintHeaders", "PrintDownFirst", "HeaderIsOn", "FooterIsOn")


def page(document, controller, arguments):
    """Sets what is given and returns the whole page setup of the sheet."""
    styles = document.StyleFamilies.getByName("PageStyles")
    style = styles.getByName(sheet_of(controller).PageStyle)
    for name in PAGE:
        if name in arguments:
            setattr(style, name, arguments[name])
    result = {name: getattr(style, name) for name in PAGE}
    areas = sheet_of(controller).getPrintAreas()
    result["PrintAreas"] = [name_of(a) for a in areas]
    return result


def page_turn(document, controller, arguments):
    """Portrait or landscape; the paper turns along."""
    now = page(document, controller, {})
    if now["IsLandscape"] != arguments["Landscape"]:
        page(document, controller, {"IsLandscape": arguments["Landscape"],
                                    "Width": now["Height"], "Height": now["Width"]})


def print_area(document, controller, arguments):
    sheet = sheet_of(controller)
    if arguments["On"]:
        sheet.setPrintAreas((range_of(controller, arguments).RangeAddress,))
    else:
        sheet.setPrintAreas(())


def header_text(document, controller, arguments):
    """Part is Left, Center or Right."""
    styles = document.StyleFamilies.getByName("PageStyles")
    style = styles.getByName(sheet_of(controller).PageStyle)
    which = "Footer" if arguments.get("Footer") else "Header"
    setattr(style, which + "IsOn", True)
    content = getattr(style, "RightPage" + which + "Content")
    getattr(content, arguments["Part"] + "Text").String = arguments["Text"]
    setattr(style, "RightPage" + which + "Content", content)


def freeze(document, controller, arguments):
    controller.freezeAtPosition(arguments["Columns"], arguments["Rows"])


def functions(document, controller, arguments):
    """Names, texts and parameters of all functions, in the language of the
    user interface."""
    manager = uno.getComponentContext().ServiceManager
    listed = manager.createInstance("com.sun.star.sheet.FunctionDescriptions")
    result = []
    for index in range(listed.Count):
        one = {p.Name: p.Value for p in listed.getByIndex(index)}
        result.append({"Name": one["Name"], "Category": one["Category"],
                       "Text": one["Description"],
                       "Arguments": [[a.Name, a.Description, a.IsOptional]
                                     for a in one["Arguments"] or ()]})
    return {"Functions": result}


def cells_remove(document, controller, arguments):
    """Mode is UP or LEFT: where the cells behind move to."""
    address = range_of(controller, arguments).RangeAddress
    mode = enum("sheet.CellDeleteMode", arguments["Mode"])
    sheet_of(controller).removeRange(address, mode)


# Background and text, as Excel's preset rules have them.
LOOKS = {"Red": (0xFFC7CE, 0x9C0006), "Yellow": (0xFFEB9C, 0x9C5700),
         "Green": (0xC6EFCE, 0x006100)}


def condition_simple(document, controller, arguments):
    back, color = LOOKS[arguments["Look"]]
    condition_add(document, controller, dict(
        arguments, Style="LibreGUI " + arguments["Look"], Back=back, Color=color))


def condition_clear(document, controller, arguments):
    cells = range_of(controller, arguments)
    rules = cells.ConditionalFormat
    rules.clear()
    cells.ConditionalFormat = rules


def header_all(document, controller, arguments):
    """Sets the parts given, such as HeaderLeft, and returns all six. A part
    that does not change is left alone: it may contain fields."""
    styles = document.StyleFamilies.getByName("PageStyles")
    style = styles.getByName(sheet_of(controller).PageStyle)
    result = {}
    for which in ("Header", "Footer"):
        for part in ("Left", "Center", "Right"):
            name = which + part
            content = getattr(style, "RightPage" + which + "Content")
            text = getattr(content, part + "Text")
            if name in arguments and text.String != arguments[name]:
                text.String = arguments[name]
                setattr(style, which + "IsOn", True)
                setattr(style, "RightPage" + which + "Content", content)
            result[name] = arguments.get(name, text.String)
    return result


def sort_by(document, controller, arguments):
    """Up to three columns by their letters."""
    start = table_around(controller, arguments).RangeAddress.StartColumn
    keys = []
    for number in "123":
        name = arguments["Column" + number].strip()
        if name:
            place = sheet_of(controller).getCellRangeByName(name + "1").RangeAddress
            keys.append([place.StartColumn - start, arguments["Order" + number] == "up"])
    sort(document, controller, {"Keys": keys, "Header": arguments["Header"]})


def subtotals(document, controller, arguments):
    """Group and Column are letters. The table is sorted by Group first."""
    cells = table_around(controller, arguments)
    start = cells.RangeAddress.StartColumn

    def place(name):
        cell = sheet_of(controller).getCellRangeByName(name.strip() + "1")
        return cell.RangeAddress.StartColumn - start

    column = uno.createUnoStruct("com.sun.star.sheet.SubTotalColumn")
    column.Column = place(arguments["Column"])
    column.Function = enum("sheet.GeneralFunction", arguments["Function"])
    descriptor = cells.createSubTotalDescriptor(True)
    descriptor.addNew((column,), place(arguments["Group"]))
    cells.applySubTotals(descriptor, True)


def subtotals_remove(document, controller, arguments):
    table_around(controller, arguments).removeSubTotals()


def find(document, controller, arguments):
    """Selects the next cell with the text, row by row and round again."""
    sheet = sheet_of(controller)
    wanted = sheet.createSearchDescriptor()
    wanted.SearchString = arguments["Text"]
    wanted.SearchCaseSensitive = arguments["Case"]
    wanted.SearchWords = arguments["Whole"]
    found = sheet.findAll(wanted) if arguments["Text"] else None
    places = []
    for index in range(found.Count if found else 0):
        area = found.getByIndex(index).RangeAddress
        for row in range(area.StartRow, area.EndRow + 1):
            for column in range(area.StartColumn, area.EndColumn + 1):
                places.append((row, column))
    if places:
        here = range_of(controller, {}).RangeAddress
        after = [p for p in sorted(places) if p > (here.StartRow, here.StartColumn)]
        row, column = after[0] if after else min(places)
        controller.select(sheet.getCellByPosition(column, row))
    return {"Count": len(places)}


def replace_all(document, controller, arguments):
    sheet = sheet_of(controller)
    wanted = sheet.createReplaceDescriptor()
    wanted.SearchString = arguments["Text"]
    wanted.ReplaceString = arguments["New"]
    wanted.SearchCaseSensitive = arguments["Case"]
    wanted.SearchWords = arguments["Whole"]
    return {"Count": sheet.replaceAll(wanted) if arguments["Text"] else 0}


def choices(document, controller, arguments):
    """What the validation of the active cell allows, as texts."""
    rule = range_of(controller, arguments).Validation
    if rule.Type.value != "LIST":
        return {"Values": []}
    source = rule.getFormula1()
    if source.startswith('"'):
        return {"Values": re.findall('"([^"]*)"', source)}
    source = source.replace("$", "")
    sheet = sheet_of(controller)
    if "." in source:
        name, source = source.rsplit(".", 1)
        sheet = document.Sheets.getByName(name.strip("'"))
    elif document.NamedRanges.hasByName(source):
        cells = document.NamedRanges.getByName(source).ReferredCells
        return {"Values": [text for row in cells.FormulaArray for text in row]}
    cells = sheet.getCellRangeByName(source)
    found = []
    address = cells.RangeAddress
    for row in range(address.EndRow - address.StartRow + 1):
        for column in range(address.EndColumn - address.StartColumn + 1):
            found.append(cells.getCellByPosition(column, row).String)
    return {"Values": found}


# --- PivotTable -------------------------------------------------------------

# The areas of the field list and the orientation of LibreOffice for each. The
# order of rows and columns cannot be asked for, see pivot_layout.
PIVOT_AREAS = (("Filters", "PAGE", "getPageFields"),
               ("Columns", "COLUMN", "getColumnFields"),
               ("Rows", "ROW", "getRowFields"))
# What a table keeps when it is built anew.
PIVOT_TABLE = ("ColumnGrand", "RowGrand", "ShowFilterButton",
               "DrillDownOnDoubleClick", "IgnoreEmptyRows", "RepeatIfEmpty")
# Field names are looked for in this many rows from the top of a table, and in
# this many columns.
PIVOT_HEADER = (40, 200)
# The colours of the default style of Excel: the fill of the headings and of
# the grand total, and the lines beside them.
PIVOT_FILL = 0xDDEBF7
PIVOT_LINE = 0x9BC2E6
# com.sun.star.sheet.DataPilotOutputRangeType and DataPilotTablePositionType,
# and the compact layout of DataPilotFieldLayoutMode.
PIVOT_INNER, PIVOT_RESULT = 1, 2
ROW_HEADER, COLUMN_HEADER = 2, 3
COMPACT = 3


def orientation(name):
    return enum("sheet.DataPilotFieldOrientation", name)


def reference(document, controller, text):
    """The cells of "A1:C4", "Sheet1!A1:C4" or "$Sheet1.$A$1", or None."""
    text = text.strip().replace("$", "")
    sheet, mark, cells = text.rpartition("!" if "!" in text else ".")
    try:
        found = (document.Sheets.getByName(sheet.strip("'")) if mark
                 else sheet_of(controller))
        return found.getCellRangeByName(cells)
    except Exception:  # no such sheet or no such cells
        return None


def pivot_problem(cells):
    """Why these cells cannot be summarised, or None."""
    if cells is None:
        return "reference"
    rows = cells.getDataArray()
    names = [str(name).strip().lower() for name in rows[0]]
    if len(rows) < 2 or "" in names or len(set(names)) != len(names):
        return "header"
    return None


def pivot_table(controller, name):
    return sheet_of(controller).DataPilotTables.getByName(name)


def contains(area, column, row):
    return (area.StartColumn <= column <= area.EndColumn
            and area.StartRow <= row <= area.EndRow)


def pivot_at_cursor(controller):
    cursor = range_of(controller, {}).RangeAddress
    tables = sheet_of(controller).DataPilotTables
    for name in tables.ElementNames:
        table = tables.getByName(name)
        if contains(table.OutputRange, cursor.StartColumn, cursor.StartRow):
            return table
    return None


def field_names(table):
    """The columns of the source; the last field of LibreOffice is the one
    that stands for the values."""
    fields = table.DataPilotFields
    return [fields.getByIndex(i).Name for i in range(fields.Count - 1)]


def pivot_field(table, name):
    return table.DataPilotFields.getByName(name)


def entries(container):
    return [container.getByIndex(i) for i in range(container.Count)]


def header_area(table):
    area = table.OutputRange
    return (area.StartColumn, area.StartRow,
            min(area.EndColumn, area.StartColumn + PIVOT_HEADER[1]),
            min(area.EndRow, area.StartRow + PIVOT_HEADER[0]))


def name_places(sheet, table):
    """{text: (column, row)} of the first cell with it, which for the name of
    a field is its button."""
    left, top, right, bottom = header_area(table)
    places = {}
    cells = sheet.getCellRangeByPosition(left, top, right, bottom)
    for row, line in enumerate(cells.getDataArray()):
        for column, text in enumerate(line):
            if isinstance(text, str) and text:
                places.setdefault(text, (left + column, top + row))
    return places


def header_positions(sheet, table):
    """(column, row, what it is, position) of the header cells."""
    left, top, right, bottom = header_area(table)
    for row in range(top, bottom + 1):
        for column in range(left, right + 1):
            address = sheet.getCellByPosition(column, row).CellAddress
            position = table.getPositionData(address)
            # Some cells count as headings and have nothing to say.
            data = position.PositionData
            if (position.PositionType in (ROW_HEADER, COLUMN_HEADER)
                    and data is not None):
                yield column, row, position.PositionType, data


def shown_order(sheet, table):
    """(row fields, column fields, value fields) as they are shown.
    LibreOffice lists them by source column; only the header cells tell the
    order."""
    names = field_names(table)
    lines = {ROW_HEADER: [], COLUMN_HEADER: []}
    values = []
    for _, _, kind, data in header_positions(sheet, table):
        # Behind the columns of the source stands the field of the values.
        if data.Dimension == len(names):
            if data.MemberName not in values:
                values.append(data.MemberName)
        elif names[data.Dimension] not in lines[kind]:
            lines[kind].append(names[data.Dimension])
    return lines[ROW_HEADER], lines[COLUMN_HEADER], values


def value_fields(document, sheet, table, order):
    """[name in the table, column of the source, function] of each value."""
    names = field_names(table)
    data = {f.Name: f.Function.value for f in entries(table.getDataFields())}
    order = [name for name in order if name in data]
    order += [name for name in data if name not in order]
    numeric = numeric_columns(document, table)
    values = []
    for entry in order:
        # A column used more than once gets stars.
        name = entry if entry in names else entry.rstrip("*")
        function = data[entry]
        if function in ("AUTO", "NONE"):
            number = name in names and numeric[names.index(name)]
            function = "SUM" if number else "COUNT"
        values.append([entry, name, function])
    return values


def numeric_columns(document, table):
    source = table.getSourceRange()
    sheet = document.Sheets.getByIndex(source.Sheet)
    rows = sheet.getCellRangeByName(name_of(source)).getDataArray()
    result = []
    for column in range(len(rows[0])):
        values = [row[column] for row in rows[1:] if row[column] != ""]
        result.append(bool(values)
                      and all(isinstance(value, float) for value in values))
    return result


def source_name(document, table):
    source = table.getSourceRange()
    sheet = document.Sheets.getByIndex(source.Sheet).Name
    if not sheet.isalnum():
        sheet = "'" + sheet + "'"
    return sheet + "!" + name_of(source)


def pivot_layout(document, sheet, table):
    """What the field list shows."""
    names = field_names(table)
    numeric = numeric_columns(document, table)
    places = name_places(sheet, table)
    layout = {"Name": table.Name, "Source": source_name(document, table),
              "Fields": [[name, number] for name, number in zip(names, numeric)],
              "ColumnGrand": table.ColumnGrand, "RowGrand": table.RowGrand}
    rows, columns, order = shown_order(sheet, table)
    for area, _, getter in PIVOT_AREAS:
        found = [f.Name for f in entries(getattr(table, getter)())
                 if f.Name in names]
        if area == "Filters":
            # From the top.
            found.sort(key=lambda n: places.get(n, (0, 10**9))[::-1])
        else:
            seen = rows if area == "Rows" else columns
            found.sort(key=lambda n: seen.index(n) if n in seen else 10**9)
        layout[area] = found
    values = [[name, function] for _, name, function
              in value_fields(document, sheet, table, order)]
    layout["Values"] = values
    in_rows = [f.Name for f in entries(table.getRowFields())
               if f.Name not in names]
    layout["ValuesInRows"] = bool(in_rows)
    # Shown unless every field has none, as in Excel.
    lines = layout["Rows"] + layout["Columns"]
    layout["Subtotals"] = not lines or any(
        pivot_field(table, name).Subtotals for name in lines)
    return layout


def field_settings(table, names):
    """What these fields keep when the table is built anew."""
    result = {}
    for name in names:
        field = pivot_field(table, name)
        hidden = [item.Name for item in entries(field.Items) if item.IsHidden]
        result[name] = {
            "Hidden": hidden,
            "Sort": field.SortInfo if field.HasSortInfo else None,
            "LayoutInfo": field.LayoutInfo if field.HasLayoutInfo else None,
            "Subtotals": field.Subtotals or (),
            "RepeatItemLabels": field.RepeatItemLabels,
        }
    return result


def border_line(width):
    line = uno.createUnoStruct("com.sun.star.table.BorderLine2")
    line.Color = PIVOT_LINE
    line.OuterLineWidth = line.LineWidth = width
    return line


def rule(cells, side):
    """A thin line at the "Top" or "Bottom" of these cells."""
    border = uno.createUnoStruct("com.sun.star.table.TableBorder2")
    setattr(border, side + "Line", border_line(26))
    setattr(border, "Is" + side + "LineValid", True)
    cells.TableBorder2 = border


def plain(cells):
    """Without the lines and fills that LibreOffice or an earlier layout
    gave."""
    border = uno.createUnoStruct("com.sun.star.table.TableBorder2")
    for side in ("Top", "Bottom", "Left", "Right", "Horizontal", "Vertical"):
        setattr(border, side + "Line", border_line(0))
        setattr(border, "Is" + side + "LineValid", True)
    cells.TableBorder2 = border
    cells.CellBackColor = -1


def value_captions(document, sheet, table, order, captions):
    """{name in the table: "Sum of ..."}, numbered from the second on."""
    result, seen = {}, []
    for entry, name, function in value_fields(document, sheet, table, order):
        caption = captions["Of"].get(function, "{}").replace("{}", name)
        seen.append(caption)
        number = seen.count(caption)
        result[entry] = caption + (str(number) if number > 1 else "")
    return result


def pivot_captions(document, sheet, table, captions):
    """Names the values as Excel does: "Sum of Sales", not "Sum - Sales"."""
    rows, _, order = shown_order(sheet, table)
    called = value_captions(document, sheet, table, order, captions)
    if not called:
        return
    names = field_names(table)
    for column, row, _, data in list(header_positions(sheet, table)):
        if data.Dimension == len(names) and data.MemberName in called:
            sheet.getCellByPosition(column, row).String = called[data.MemberName]
    # The heading of a single value, or of the column of the values.
    left, top, right, _ = header_area(table)
    first = table.getOutputRangeByType(PIVOT_RESULT).StartRow
    for row in range(table.getOutputRangeByType(PIVOT_INNER).StartRow, first):
        for column in range(left, right + 1):
            cell = sheet.getCellByPosition(column, row)
            if not cell.String or cell.String in names:
                continue
            if len(called) == 1 and cell.CellStyle == "Pivot Table Corner":
                cell.String = next(iter(called.values()))
            elif (len(called) > 1 and row < first - 1
                  and cell.CellStyle == "Pivot Table Field"):
                cell.String = captions["Values"]


def drop_buttons(sheet, table):
    """Removes the grey buttons that LibreOffice puts behind the field names;
    the GUI draws its own arrows. Text and cell style stay."""
    cells = []
    left, top, right, _ = header_area(table)
    first = table.getOutputRangeByType(PIVOT_RESULT).StartRow
    for row in range(top, first):
        for column in range(left, right + 1):
            cell = sheet.getCellByPosition(column, row)
            if cell.CellStyle == "Pivot Table Field":
                cells.append(cell)
    places = name_places(sheet, table)
    for field in entries(table.getPageFields()):
        if field.Name in places:
            column, row = places[field.Name]
            cells.append(sheet.getCellByPosition(column, row))
            cells.append(sheet.getCellByPosition(column + 1, row))
    # Only copying an empty cell over it takes the button away; the last cell
    # of the sheet serves as that.
    blank = sheet.getCellByPosition(sheet.Columns.Count - 1,
                                    sheet.Rows.Count - 1).RangeAddress
    for cell in cells:
        text, style = cell.String, cell.CellStyle
        sheet.copyRange(cell.CellAddress, blank)
        cell.CellStyle = style
        cell.String = text


def pivot_look(document, sheet, table, captions):
    """The default style of Excel: no frames, filled headings and grand total,
    bold group rows."""
    whole = table.OutputRange
    plain(sheet.getCellRangeByPosition(whole.StartColumn, whole.StartRow,
                                       whole.EndColumn, whole.EndRow))
    used = sum(getattr(table, getter)().Count
               for _, _, getter in PIVOT_AREAS) + table.getDataFields().Count
    if not used:
        # Excel shows the name where the table will be.
        sheet.getCellByPosition(whole.StartColumn,
                                whole.StartRow).String = table.Name
        return
    if captions:
        pivot_captions(document, sheet, table, captions)
    drop_buttons(sheet, table)
    inner = table.getOutputRangeByType(PIVOT_INNER)
    first = table.getOutputRangeByType(PIVOT_RESULT).StartRow

    def band(top, bottom):
        return sheet.getCellRangeByPosition(inner.StartColumn, top,
                                            inner.EndColumn, bottom)

    if first > inner.StartRow:
        head = band(inner.StartRow, first - 1)
        head.CellBackColor = PIVOT_FILL
        head.CharWeight = 150.0
        rule(band(first - 1, first - 1), "Bottom")

    names = field_names(table)
    rows, _, _ = shown_order(sheet, table)
    if not rows:
        return
    values_in_rows = any(f.Name not in names
                         for f in entries(table.getRowFields()))
    leaf = len(names) if values_in_rows else names.index(rows[-1])
    fields = {}
    for _, row, kind, data in header_positions(sheet, table):
        if kind == ROW_HEADER:
            fields.setdefault(row, set()).add(data.Dimension)
    for row, found in fields.items():
        if table.ColumnGrand and row == inner.EndRow:
            total = band(row, row)
            total.CellBackColor = PIVOT_FILL
            total.CharWeight = 150.0
            rule(total, "Top")
        elif leaf not in found:
            band(row, row).CharWeight = 150.0


def pivot_write(sheet, place, source, layout, options, settings, captions):
    """Puts the table layout["Name"] onto a sheet that does not have it.
    Everything that decides which cells it takes is set before it is put
    there: LibreOffice 26.2 empties the cells of every state it passes
    through."""
    name = layout["Name"]
    tables = sheet.DataPilotTables
    descriptor = tables.createDataPilotDescriptor()
    descriptor.setSourceRange(source)
    fields = descriptor.DataPilotFields
    for area, role, _ in PIVOT_AREAS:
        for field in layout[area]:
            fields.getByName(field).Orientation = orientation(role)
    for field, _ in layout["Values"]:
        fields.getByName(field).Orientation = orientation("DATA")
    if len(layout["Values"]) > 1:
        role = "ROW" if layout["ValuesInRows"] else "COLUMN"
        fields.getByIndex(fields.Count - 1).Orientation = orientation(role)
    for key, value in options.items():
        setattr(descriptor, key, value)
    if captions:
        descriptor.GrandTotalName = captions["Total"]

    used = layout["Rows"] + layout["Columns"] + layout["Filters"]
    for field_name, kept in settings.items():
        if field_name not in used:
            continue
        field = fields.getByName(field_name)
        for item in field.Items.ElementNames:
            field.Items.getByName(item).IsHidden = item in kept["Hidden"]
        for key, value in (("SortInfo", kept["Sort"]),
                           ("RepeatItemLabels", kept["RepeatItemLabels"])):
            if value is not None:
                setattr(field, key, value)
    for field_name in layout["Rows"]:
        info = settings.get(field_name, {}).get("LayoutInfo")
        if info is None:
            # The layout of Excel for a new row field.
            info = uno.createUnoStruct(
                "com.sun.star.sheet.DataPilotFieldLayoutInfo")
            info.LayoutMode = COMPACT
        fields.getByName(field_name).LayoutInfo = info
    for field_name in layout["Rows"] + layout["Columns"]:
        field = fields.getByName(field_name)
        kept = settings.get(field_name, {}).get("Subtotals")
        automatic = enum("sheet.GeneralFunction", "AUTO")
        field.Subtotals = ((kept or (automatic,)) if layout["Subtotals"]
                           else ())
        # Only what there is data for, as in Excel.
        field.ShowEmpty = False
    tables.insertNewByName(name, place, descriptor)

    # The functions, in the order in which a column was put into the values.
    # A column used twice has its second entry only now; no function changes
    # which cells the table takes.
    waiting = {}
    for entry in entries(tables.getByName(name).getDataFields()):
        known = entry.Name.rstrip("*")
        waiting.setdefault(known, []).append(entry.Name)
    for field, function in layout["Values"]:
        entry = waiting[field].pop(0)
        for data in entries(tables.getByName(name).getDataFields()):
            if data.Name == entry:
                data.Function = enum("sheet.GeneralFunction", function)
                break


def pivot_covers(sheet, area, own):
    """Whether a table on `area` would take cells that are not empty, or cells
    of another table; `own` are the cells of the table it replaces."""
    for name in sheet.DataPilotTables.ElementNames:
        other = sheet.DataPilotTables.getByName(name).OutputRange
        if (other != own
                and other.StartColumn <= area.EndColumn
                and area.StartColumn <= other.EndColumn
                and other.StartRow <= area.EndRow
                and area.StartRow <= other.EndRow):
            return True
    block = sheet.getCellRangeByPosition(area.StartColumn, area.StartRow,
                                         area.EndColumn, area.EndRow)
    for down, line in enumerate(block.getFormulaArray()):
        for right, formula in enumerate(line):
            if formula and not (own and contains(
                    own, area.StartColumn + right, area.StartRow + down)):
                return True
    return False


def pivot_measure(document, place, source, layout, options, settings,
                  captions):
    """The cells the table would take at `place` with the data as they are
    now. LibreOffice 26.2 empties whatever a table runs into, so this is found
    out by building it in a document of its own, which is not shown: nothing
    of it gets into this one or its undo history."""
    context = uno.getComponentContext()
    desktop = context.ServiceManager.createInstanceWithContext(
        "com.sun.star.frame.Desktop", context)
    hidden = PropertyValue()
    hidden.Name, hidden.Value = "Hidden", True
    trial = desktop.loadComponentFromURL("private:factory/scalc", "_blank", 0,
                                         (hidden,))
    try:
        # What dates count from; entries are known by their formatted text.
        trial.NullDate = document.NullDate
        sheets = trial.Sheets
        sheets.insertNewByName("data", 1)
        original = document.Sheets.getByIndex(source.Sheet)
        original = original.getCellRangeByPosition(
            source.StartColumn, source.StartRow,
            source.EndColumn, source.EndRow)
        values = original.getDataArray()
        data = sheets.getByName("data")
        copy = data.getCellRangeByPosition(
            0, 0, len(values[0]) - 1, len(values) - 1)
        copy.setDataArray(values)
        for cells in entries(original.getCellFormatRanges()):
            if not cells.NumberFormat:
                continue
            form = document.NumberFormats.getByKey(cells.NumberFormat)
            key = trial.NumberFormats.queryKey(form.FormatString, form.Locale,
                                               False)
            if key == -1:
                key = trial.NumberFormats.addNew(form.FormatString,
                                                 form.Locale)
            at = cells.RangeAddress
            data.getCellRangeByPosition(
                at.StartColumn - source.StartColumn,
                at.StartRow - source.StartRow,
                at.EndColumn - source.StartColumn,
                at.EndRow - source.StartRow).NumberFormat = key
        sheet = sheets.getByIndex(0)
        spot = sheet.getCellByPosition(place.Column, place.Row).CellAddress
        pivot_write(sheet, spot, copy.RangeAddress, layout, options, settings,
                    captions)
        area = sheet.DataPilotTables.getByName(layout["Name"]).OutputRange
        area.Sheet = place.Sheet
        return area
    finally:
        trial.close(True)


def pivot_reread(document, source, captions, own=None):
    """Reads the data anew for every table made from `source` but `own`, which
    all share what was read. False if one of them has no room to grow; then
    nothing has changed."""
    shared = []
    for sheet in entries(document.Sheets):
        for name in sheet.DataPilotTables.ElementNames:
            table = sheet.DataPilotTables.getByName(name)
            if table.getSourceRange() == source and name != own:
                shared.append((sheet, name))
    for sheet, name in shared:
        table = sheet.DataPilotTables.getByName(name)
        area = table.OutputRange
        place = sheet.getCellByPosition(area.StartColumn,
                                        area.StartRow).CellAddress
        wanted = pivot_measure(document, place, source,
                               *pivot_state(document, sheet, table), captions)
        if pivot_covers(sheet, wanted, area):
            return False
    if shared:
        sheet, name = shared[0]
        sheet.DataPilotTables.getByName(name).refresh()
        for sheet, name in shared:
            pivot_look(document, sheet, sheet.DataPilotTables.getByName(name),
                       captions)
    return True


def pivot_build(document, sheet, place, source, layout, options, settings,
                captions):
    """Puts the table layout["Name"] at `place`, anew if it is there. False if
    it would cover cells that are not empty; then nothing has changed."""
    name = layout["Name"]
    tables = sheet.DataPilotTables
    own = (tables.getByName(name).OutputRange if tables.hasByName(name)
           else None)
    write = (source, layout, options, settings, captions)
    area = pivot_measure(document, place, *write)
    # The new table reads the data anew only if no other holds older ones.
    if (pivot_covers(sheet, area, own)
            or not pivot_reread(document, source, captions, name)):
        return False
    if own:
        tables.removeByName(name)
    pivot_write(sheet, place, *write)
    pivot_look(document, sheet, tables.getByName(name), captions)
    return True


def pivot_widen(sheet, name):
    """Widens the columns of a table to what it holds, as Excel does."""
    area = sheet.DataPilotTables.getByName(name).OutputRange
    for number in range(area.StartColumn, area.EndColumn + 1):
        column = sheet.Columns.getByIndex(number)
        before = column.Width
        column.OptimalWidth = True
        if column.Width < before:
            column.Width = before


def select_anew(controller):
    """LibreOffice reports the content of the current cell only when the
    cursor moves; a table that was built anew may have changed it."""
    selection = controller.getSelection()
    cursor = range_of(controller, {}).RangeAddress
    # A neighbour of the current cell, so that the view stays where it is.
    column = cursor.StartColumn - 1 if cursor.StartColumn else 1
    controller.select(sheet_of(controller).getCellByPosition(column,
                                                             cursor.StartRow))
    controller.select(selection)


def pivot_source(document, controller, arguments):
    """What "Create PivotTable" starts with."""
    cells = table_around(controller, arguments)
    sheet = sheet_of(controller).Name
    if not sheet.isalnum():
        sheet = "'" + sheet + "'"
    return {"Source": sheet + "!" + name_of(cells.RangeAddress)}


def pivot_create(document, controller, arguments):
    cells = reference(document, controller, arguments["Source"])
    problem = pivot_problem(cells)
    if problem:
        return {"Problem": problem}
    source = cells.RangeAddress
    if arguments["NewSheet"]:
        number = 1
        while document.Sheets.hasByName("Pivot" + str(number)):
            number += 1
        document.Sheets.insertNewByName("Pivot" + str(number), source.Sheet + 1)
        sheet = document.Sheets.getByName("Pivot" + str(number))
        # Room for filters above, as in Excel.
        start = sheet.getCellByPosition(0, 2)
    else:
        target = reference(document, controller, arguments["Location"])
        if target is None:
            return {"Problem": "reference"}
        address = target.RangeAddress
        sheet = document.Sheets.getByIndex(address.Sheet)
        start = sheet.getCellByPosition(address.StartColumn, address.StartRow)
    number = 1
    # Table names count for the whole document.
    taken = {name for index in range(document.Sheets.Count)
             for name in document.Sheets.getByIndex(index)
             .DataPilotTables.ElementNames}
    while "PivotTable" + str(number) in taken:
        number += 1
    layout = {"Name": "PivotTable" + str(number), "Filters": [], "Columns": [],
              "Rows": [], "Values": [], "ValuesInRows": False,
              "Subtotals": True}
    # Excel has no button for a filter of the whole table.
    options = {"ShowFilterButton": False}
    if not pivot_build(document, sheet, start.CellAddress, source, layout,
                       options, {}, arguments.get("Captions")):
        if arguments["NewSheet"]:
            document.Sheets.removeByName(sheet.Name)
        return {"Problem": "overlap"}
    controller.setActiveSheet(sheet)
    controller.select(start)
    return {}


def pivot_read(document, controller, arguments):
    table = pivot_at_cursor(controller)
    return {"Table": pivot_layout(document, sheet_of(controller), table)
            if table else None}


def pivot_state(document, sheet, table):
    """What it takes to build `table` again: (layout, options, settings)."""
    layout = pivot_layout(document, sheet, table)
    options = {key: getattr(table, key) for key in PIVOT_TABLE}
    # Only what stood in a line has settings worth keeping: a field that was a
    # value or unused would bring along "show items without data".
    lines = layout["Filters"] + layout["Columns"] + layout["Rows"]
    settings = field_settings(table, lines)
    for field, kept in settings.items():
        # Only a row field keeps its layout; elsewhere it means nothing.
        if field not in layout["Rows"]:
            kept["LayoutInfo"] = None
    return layout, options, settings


def pivot_rebuild(document, controller, arguments, change):
    """Builds the table anew after `change(layout, settings, options)`; the old
    one stays if the new one does not fit."""
    name, captions = arguments["Name"], arguments.get("Captions")
    sheet = sheet_of(controller)
    table = pivot_table(controller, name)
    area = table.OutputRange
    start = sheet.getCellByPosition(area.StartColumn, area.StartRow)
    place = start.CellAddress
    before = table.getSourceRange()
    layout, options, settings = pivot_state(document, sheet, table)
    source = change(layout, settings, options) or before
    if not pivot_build(document, sheet, place, source, layout, options,
                       settings, captions):
        return {"Problem": "overlap"}
    area = sheet.DataPilotTables.getByName(name).OutputRange
    cursor = range_of(controller, {}).RangeAddress
    if not contains(area, cursor.StartColumn, cursor.StartRow):
        controller.select(start)
    select_anew(controller)
    pivot_widen(sheet, name)
    return {}


def pivot_change(document, controller, arguments):
    """The layout as pivot_read gave it, changed. "Source" may name other
    cells with the same columns."""
    source = None
    if "Source" in arguments:
        cells = reference(document, controller, arguments["Source"])
        problem = pivot_problem(cells)
        if problem:
            return {"Problem": problem}
        source = cells.RangeAddress

    def change(layout, settings, options):
        known = [name for name, _ in layout["Fields"]]
        if source:
            known = [str(name) for name in cells.getDataArray()[0]]
        for area, _, _ in PIVOT_AREAS:
            layout[area] = [n for n in arguments.get(area, layout[area])
                            if n in known]
        layout["Values"] = [v for v in arguments.get("Values", layout["Values"])
                            if v[0] in known]
        layout["ValuesInRows"] = arguments.get("ValuesInRows",
                                               layout["ValuesInRows"])
        layout["Subtotals"] = arguments.get("Subtotals", layout["Subtotals"])
        for key in ("ColumnGrand", "RowGrand"):
            options[key] = arguments.get(key, options[key])
        return source

    return pivot_rebuild(document, controller, arguments, change)


def pivot_items(document, controller, arguments):
    """The entries of a field, like those of a filter."""
    field = pivot_field(pivot_table(controller, arguments["Name"]),
                        arguments["Field"])
    return {"Values": [[item.Name, item.Name, not item.IsHidden]
                       for item in entries(field.Items)]}


def pivot_item_set(document, controller, arguments):
    """"Shown" lists the entries to show, None all of them; "Ascending" sorts."""
    wanted = arguments["Field"]
    shown = arguments.get("Shown", False)
    ascending = arguments.get("Ascending")
    table = pivot_table(controller, arguments["Name"])
    names = [item.Name for item in entries(pivot_field(table, wanted).Items)]

    def change(layout, settings, options):
        kept = settings[wanted]
        if shown is not False:
            kept["Hidden"] = [] if shown is None else [
                name for name in names if name not in shown]
        if ascending is not None:
            sort = uno.createUnoStruct(
                "com.sun.star.sheet.DataPilotFieldSortInfo")
            sort.IsAscending = ascending
            sort.Mode = 2  # by name
            kept["Sort"] = sort

    return pivot_rebuild(document, controller, arguments, change)


def pivot_refresh(document, controller, arguments):
    name, captions = arguments["Name"], arguments.get("Captions")
    source = pivot_table(controller, name).getSourceRange()
    # New data may make a table grow.
    if not pivot_reread(document, source, captions):
        return {"Problem": "overlap"}
    select_anew(controller)
    pivot_widen(sheet_of(controller), name)


def pivot_delete(document, controller, arguments):
    sheet_of(controller).DataPilotTables.removeByName(arguments["Name"])
    select_anew(controller)


# What a style gets when the document does not have it yet.
STYLES = {
    "Good": {"CellBackColor": 0xC6EFCE, "CharColor": 0x006100},
    "Neutral": {"CellBackColor": 0xFFEB9C, "CharColor": 0x9C5700},
    "Bad": {"CellBackColor": 0xFFC7CE, "CharColor": 0x9C0006},
    "Heading 1": {"CharHeight": 15.0, "CharWeight": 150.0, "CharColor": 0x44546A},
    "Result": {"CharWeight": 150.0},
}


def style_apply(document, controller, arguments):
    name = arguments["Style"]
    styles = document.StyleFamilies.getByName("CellStyles")
    if name in STYLES and not styles.hasByName(name):
        style = document.createInstance("com.sun.star.style.CellStyle")
        styles.insertByName(name, style)
        for key, value in STYLES[name].items():
            setattr(style, key, value)
    range_of(controller, arguments).CellStyle = name


def auto_function(document, controller, arguments):
    """Function, by its English name, of the numbers above the active cell, or
    else of those left of it."""
    cell = range_of(controller, arguments).getCellByPosition(0, 0)
    sheet, here = sheet_of(controller), cell.CellAddress

    def is_number(column, row):
        one = sheet.getCellByPosition(column, row)
        return one.Type.value == "VALUE" or (
            one.Type.value == "FORMULA" and one.FormulaResultType2 == 1)

    row, column = here.Row, here.Column
    while row > 0 and is_number(here.Column, row - 1):
        row -= 1
    if row < here.Row:
        first = letters(column) + str(row + 1)
        last = letters(column) + str(here.Row)
    else:
        while column > 0 and is_number(column - 1, here.Row):
            column -= 1
        if column == here.Column:
            raise ValueError("no numbers next to the cell")
        first = letters(column) + str(here.Row + 1)
        last = letters(here.Column - 1) + str(here.Row + 1)
    cell.Formula = "=" + arguments["Function"] + "(" + first + ":" + last + ")"


def link(document, controller, arguments):
    cell = range_of(controller, arguments).getCellByPosition(0, 0)
    field = document.createInstance("com.sun.star.text.TextField.URL")
    field.URL = arguments["Address"]
    field.Representation = arguments["Text"] or arguments["Address"]
    cell.String = ""
    cell.insertTextContent(cell.createTextCursor(), field, False)
