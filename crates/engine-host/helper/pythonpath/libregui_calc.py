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
         "name_here"}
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
                          "Last": address.EndColumn})
    pivots = [name_of(table.OutputRange)
              for table in sheet_of(controller).DataPilotTables]
    return {"Filters": found, "Pivots": pivots}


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


def pivot(document, controller, arguments):
    """Rows, Columns and Values are headers of the table around the cursor."""
    source = table_around(controller, arguments).RangeAddress
    tables = sheet_of(controller).DataPilotTables
    descriptor = tables.createDataPilotDescriptor()
    descriptor.setSourceRange(source)
    fields = descriptor.DataPilotFields
    for name, role in (("Rows", "ROW"), ("Columns", "COLUMN"), ("Values", "DATA")):
        header = arguments[name].strip()
        if not header:
            continue
        if not fields.hasByName(header):
            raise ValueError("no column " + header)
        field = fields.getByName(header)
        field.Orientation = enum("sheet.DataPilotFieldOrientation", role)
        if role == "DATA":
            field.Function = enum("sheet.GeneralFunction", arguments["Function"])
    number = 1
    while document.Sheets.hasByName("Pivot" + str(number)):
        number += 1
    name = "Pivot" + str(number)
    index = source.Sheet + 1
    document.Sheets.insertNewByName(name, index)
    sheet = document.Sheets.getByIndex(index)
    place = sheet.getCellByPosition(0, 0).CellAddress
    sheet.DataPilotTables.insertNewByName(name, place, descriptor)
    controller.setActiveSheet(sheet)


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
