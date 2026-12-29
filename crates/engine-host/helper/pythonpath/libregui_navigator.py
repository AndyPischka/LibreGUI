# SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
# This file is part of LibreGUI. You may use it under the terms of the
# MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

# The Navigator deck: the things in the document by kind, and jumping to one.
# It reads and moves the view only; no content changes, so no undo context is
# needed. Look before you reach: a method that fails may end the whole
# process, even inside "try".

import traceback

# Each list stays this long at most.
LIMIT = 500

WRITER = "com.sun.star.text.TextDocument"
CALC = "com.sun.star.sheet.SpreadsheetDocument"
IMPRESS = "com.sun.star.presentation.PresentationDocument"


def handle(controller, document, request):
    """One request of the GUI; the result is what it gets back."""
    what = request.get("What", "list")
    try:
        if what == "jump":
            jump(controller, document, request)
            return {"Op": "navigator", "What": "jump"}
        return {"Op": "navigator", "What": "list", "Groups": groups(document)}
    except BaseException as error:
        traceback.print_exc()
        return {"Op": "navigator", "What": what,
                "Error": str(error) or type(error).__name__}


def name_of(thing):
    """The name of a content object, or "" when it has none."""
    try:
        name = thing.Name
    except BaseException:
        return ""
    return "" if name is None else str(name)


def named(container):
    """The contents of a container as (name, object), by name or by index."""
    if hasattr(container, "ElementNames"):
        for name in container.ElementNames:
            yield name, container.getByName(name)
    else:
        for index in range(container.getCount()):
            thing = container.getByIndex(index)
            yield name_of(thing), thing


def pick(found, index, name):
    """The payload of the entry at `index` while it still has `name`, else of
    the first entry with that name; None when there is none. The document may
    have changed since the GUI drew the list."""
    if 0 <= index < len(found) and found[index][0] == name:
        return found[index][2]
    for entry in found:
        if entry[0] == name:
            return entry[2]
    return None


# --- Writer ----------------------------------------------------------------

def writer_headings(document):
    """The paragraphs with an outline level, in the order of the text. Tables
    and frames are left out, as in the "go to heading" command."""
    found = []
    for element in document.getText().createEnumeration():
        if (element.supportsService("com.sun.star.text.Paragraph")
                and element.OutlineLevel > 0):
            found.append((element.getString()[:80],
                          {"Level": element.OutlineLevel}, element))
    return found


def writer_tables(document):
    return [(name, {}, table) for name, table in named(document.getTextTables())]


def writer_images(document):
    return [(name, {}, picture)
            for name, picture in named(document.getGraphicObjects())]


def writer_bookmarks(document):
    return [(name, {}, mark) for name, mark in named(document.getBookmarks())]


def writer_sections(document):
    return [(name, {}, section)
            for name, section in named(document.getTextSections())]


def writer_comments(document):
    """The comments, named by the text they are attached to."""
    found = []
    for field in document.getTextFields():
        if field.supportsService("com.sun.star.text.textfield.Annotation"):
            found.append((field.getAnchor().getString()[:80], {}, field))
    return found


# --- Calc ------------------------------------------------------------------

def calc_sheets(document):
    return [(sheet.Name, {}, sheet) for sheet in document.Sheets]


def calc_named_ranges(document):
    ranges = document.NamedRanges
    return [(name, {}, ranges.getByName(name)) for name in ranges.ElementNames]


def calc_database_ranges(document):
    ranges = document.DatabaseRanges
    return [(name, {}, ranges.getByName(name)) for name in ranges.ElementNames]


def is_chart(shape):
    """Whether the shape holds an embedded chart. shape.Model is read as the
    slides helper reads the model of a Math object."""
    if not shape.supportsService("com.sun.star.drawing.OLE2Shape"):
        return False
    try:
        model = shape.Model
    except BaseException:
        return False
    return (model is not None
            and model.supportsService("com.sun.star.chart.ChartDocument"))


def draw_objects(document, charts):
    """The charts or the images on the draw page of each sheet, in order;
    the payload is (sheet, shape)."""
    found = []
    for sheet in document.Sheets:
        page = sheet.DrawPage
        for index in range(page.Count):
            shape = page.getByIndex(index)
            if charts:
                if not is_chart(shape):
                    continue
            elif not shape.supportsService(
                    "com.sun.star.drawing.GraphicObjectShape"):
                continue
            found.append((name_of(shape), {}, (sheet, shape)))
    return found


def calc_charts(document):
    return draw_objects(document, True)


def calc_images(document):
    return draw_objects(document, False)


# --- Impress ---------------------------------------------------------------

def impress_slides(document):
    """Every slide with its objects that have a name. The payload is (page,
    children), the children as entries of their own for jumping."""
    found = []
    pages = document.DrawPages
    for index in range(pages.Count):
        page = pages.getByIndex(index)
        children = []
        for number in range(page.Count):
            shape = page.getByIndex(number)
            name = name_of(shape)
            if name:
                children.append((name, {}, shape))
        shown = [{"Name": name} for name, _, _ in children[:LIMIT]]
        found.append((page.Name, {"Children": shown}, (page, children)))
    return found


# --- The list ----------------------------------------------------------------

WRITER_KINDS = (
    ("headings", writer_headings),
    ("tables", writer_tables),
    ("images", writer_images),
    ("bookmarks", writer_bookmarks),
    ("sections", writer_sections),
    ("comments", writer_comments),
)

CALC_KINDS = (
    ("sheets", calc_sheets),
    ("named-ranges", calc_named_ranges),
    ("database-ranges", calc_database_ranges),
    ("charts", calc_charts),
    ("images", calc_images),
)


def describe(found):
    """The entries as JSON, at most LIMIT of them."""
    return [dict({"Name": name}, **info) for name, info, _ in found[:LIMIT]]


def groups(document):
    """The sections with their entries; empty kinds are left out."""
    if document.supportsService(WRITER):
        kinds = WRITER_KINDS
    elif document.supportsService(CALC):
        kinds = CALC_KINDS
    elif document.supportsService(IMPRESS):
        kinds = (("slides", impress_slides),)
    else:
        return []
    found = []
    for kind, collect in kinds:
        entries = describe(collect(document))
        if entries:
            found.append({"Kind": kind, "Entries": entries})
    return found


# --- Jumping ------------------------------------------------------------------

def jump(controller, document, request):
    group = request.get("Group", "")
    index = int(request.get("Index", -1))
    name = request.get("Name", "")
    if document.supportsService(WRITER):
        jump_writer(controller, document, group, index, name)
    elif document.supportsService(CALC):
        jump_calc(controller, document, group, index, name)
    elif document.supportsService(IMPRESS):
        jump_impress(controller, document, request)


def select_text(controller, text, start, end):
    """Selects the text between two positions in the view, as the link code
    of the handler builds its ranges."""
    cursor = text.createTextCursorByRange(start)
    cursor.gotoRange(end, True)
    controller.select(cursor)


def jump_writer(controller, document, group, index, name):
    collect = dict(WRITER_KINDS).get(group)
    if collect is None:
        return
    payload = pick(collect(document), index, name)
    if payload is None:
        return
    view = controller.getViewCursor()
    if group == "headings":
        # A paragraph is a range of its own text.
        view.gotoRange(payload.getStart(), False)
        select_text(controller, payload.getText(),
                    payload.getStart(), payload.getEnd())
    elif group in ("tables", "images"):
        view.gotoRange(payload.getAnchor().getStart(), False)
        controller.select(payload)
    else:
        # Bookmarks, sections and comments are ranges of the text.
        anchor = payload.getAnchor()
        view.gotoRange(anchor.getStart(), False)
        select_text(controller, anchor.getText(),
                    anchor.getStart(), anchor.getEnd())


def jump_calc(controller, document, group, index, name):
    collect = dict(CALC_KINDS).get(group)
    if collect is None:
        return
    payload = pick(collect(document), index, name)
    if payload is None:
        return
    if group == "sheets":
        controller.setActiveSheet(payload)
    elif group == "named-ranges":
        cells = payload.ReferredCells
        controller.setActiveSheet(
            document.Sheets.getByIndex(cells.RangeAddress.Sheet))
        controller.select(cells)
    elif group == "database-ranges":
        address = payload.DataArea
        sheet = document.Sheets.getByIndex(address.Sheet)
        controller.setActiveSheet(sheet)
        controller.select(sheet.getCellRangeByPosition(
            address.StartColumn, address.StartRow,
            address.EndColumn, address.EndRow))
    else:
        # Charts and images sit on the draw page of their sheet.
        sheet, shape = payload
        controller.setActiveSheet(sheet)
        controller.select(shape)


def jump_impress(controller, document, request):
    slides = impress_slides(document)
    # "Slide" names the slide; a jump to the slide itself names it in "Name".
    wanted = request.get("Slide") or request.get("Name", "")
    payload = pick(slides, int(request.get("Index", -1)), wanted)
    if payload is None:
        return
    page, children = payload
    controller.setCurrentPage(page)
    if "Child" not in request:
        return
    shape = pick(children, int(request["Child"]), request.get("Name", ""))
    if shape is not None:
        controller.select(shape)
