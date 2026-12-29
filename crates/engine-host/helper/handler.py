# SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
# This file is part of LibreGUI. You may use it under the terms of the
# MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

# What UNO commands cannot do: what the dialogs set and read, links, jumping
# about, and looking over the document. Only the engine sends "libregui:"
# commands.
# A Python exception would end the whole process, so none may escape.
import datetime
import functools
import json
import os
import traceback

import uno
import unohelper
from com.sun.star.beans import PropertyValue
from com.sun.star.frame import XDispatch, XDispatchProvider
from com.sun.star.lang import XInitialization, XServiceInfo

import libregui_calc
import libregui_sidebar
from libregui_slides import SLIDES

NAME = "org.libregui.Handler"
SERVICES = ("com.sun.star.frame.ProtocolHandler",)

PAGE = ("Width", "Height", "IsLandscape", "LeftMargin", "RightMargin",
        "TopMargin", "BottomMargin", "GutterMargin")
PARAGRAPH = ("ParaLeftMargin", "ParaRightMargin", "ParaFirstLineIndent",
             "ParaTopMargin", "ParaBottomMargin", "ParaAdjust")
# Set by the paragraph dialog only.
PARAGRAPH_MORE = ("ParaContextMargin", "ParaWidows", "ParaOrphans",
                  "ParaKeepTogether", "ParaSplit", "ParaIsHyphenation",
                  "ParaLineNumberCount", "OutlineLevel", "BreakType")
CHARACTER = ("CharFontName", "CharHeight", "CharWeight", "CharPosture",
             "CharUnderline", "CharStrikeout", "CharColor", "CharBackColor",
             "CharEscapement", "CharUnderlineColor", "CharUnderlineHasColor",
             "CharCaseMap", "CharHidden", "CharWordMode")


ANCHOR = "com.sun.star.text.TextContentAnchorType"
SIDES = ("Top", "Bottom", "Left", "Right")


def size(width, height):
    result = uno.createUnoStruct("com.sun.star.awt.Size")
    result.Width, result.Height = width, height
    return result


def line(wanted):
    """A thin black line, or none."""
    result = uno.createUnoStruct("com.sun.star.table.BorderLine2")
    if wanted:
        result.LineWidth = 18
        result.OuterLineWidth = 18
    return result


# The formatting remembered by "copy format".
copied = {}


def enum(name, value):
    return uno.Enum(name, value)


def set_line_spacing(cursor, height, mode=0):
    """Mode 0 in percent, 1 at least and 3 exactly in 1/100 mm."""
    spacing = uno.createUnoStruct("com.sun.star.style.LineSpacing")
    spacing.Mode = mode
    spacing.Height = height
    cursor.ParaLineSpacing = spacing


def set_character(cursor, name, value):
    if name == "CharPosture":
        value = enum("com.sun.star.awt.FontSlant", "ITALIC" if value else "NONE")
    elif name == "CharEscapement":
        # "Automatic" super- and subscript, as the commands set them.
        cursor.setPropertyValue("CharEscapementHeight", 58 if value else 100)
        value = 14000 if value > 0 else -14000 if value < 0 else 0
    cursor.setPropertyValue(name, value)


class Handler(unohelper.Base, XInitialization, XDispatchProvider, XDispatch,
              XServiceInfo):
    def __init__(self, context):
        self.context = context
        self.frame = None

    def initialize(self, arguments):
        if arguments:
            self.frame = arguments[0]

    def queryDispatch(self, url, target, flags):
        return self if url.Protocol == "libregui:" else None

    def queryDispatches(self, requests):
        return [self.queryDispatch(r.FeatureURL, r.FrameName, r.SearchFlags)
                for r in requests]

    def front(self):
        """The controller of the document, whose frame commands go to.

        LibreOffice sends them to the active frame. On a busy computer its
        start-up can make an empty frame the active one after the document has
        been loaded, and every command would then fail."""
        context = uno.getComponentContext()
        desktop = context.ServiceManager.createInstanceWithContext(
            "com.sun.star.frame.Desktop", context)
        active = desktop.getActiveFrame()
        controller = active and active.getController()
        if controller is not None and controller.getModel() is not None:
            return controller
        components = desktop.getComponents().createEnumeration()
        while components.hasMoreElements():
            component = components.nextElement()
            controller = getattr(component, "getCurrentController", lambda: None)()
            if controller is not None:
                desktop.setActiveFrame(controller.getFrame())
                return controller
        return self.frame.getController()

    def dispatch(self, url, arguments):
        try:
            values = {a.Name: a.Value for a in arguments}
            if url.Path == "flush":
                # Keys and clicks are queued, commands and saving are not:
                # work the queue off, so that nothing overtakes the typing.
                context = uno.getComponentContext()
                context.ServiceManager.createInstanceWithContext(
                    "com.sun.star.awt.Toolkit", context).processEventsToIdle()
                self.front()
                self.answer(values["File"], {})
                return
            controller = self.front()
            self.frame = controller.getFrame()
            document = controller.getModel()
            if url.Path == "sidebar":
                # Outside an undo context: extensions keep their own.
                request = {}
                try:
                    request = json.loads(values["Action"])
                    result = libregui_sidebar.handle(controller, document, request)
                except Exception as e:
                    traceback.print_exc()
                    result = {"Op": request.get("Op"), "Error": str(e),
                              "Panel": request.get("Panel", "")}
                self.answer(values["File"], result)
                return
            if url.Path == "modified":
                # Read or restore XModifiable without an undo context. Copy uses
                # this to remove its spurious status transitions, not content.
                if "Modified" in values:
                    document.setModified(bool(values["Modified"]))
                self.answer(values["File"], {"Modified": document.isModified()})
                return
            if document.supportsService(
                    "com.sun.star.presentation.PresentationDocument"):
                self.slides(url.Path, controller, document, values)
                return
            if url.Path == "calc":
                self.calc(document, controller, values)
                return
            cursor = controller.getViewCursor()
            if url.Path == "query":
                self.query(document, cursor, values["File"])
                return
            if url.Path == "inspect":
                self.inspect(document, values["File"])
                return
            if url.Path == "goto":
                self.go_to(document, cursor, values)
                return
            if url.Path == "copyformat":
                copied.clear()
                source = self.sample(cursor)
                for name in PARAGRAPH + CHARACTER + ("ParaLineSpacing",):
                    copied[name] = source.getPropertyValue(name)
                return
            undo = document.getUndoManager()
            undo.enterUndoContext("LibreGUI")
            try:
                self.change(url.Path, document, cursor, values)
            finally:
                undo.leaveUndoContext()
        except BaseException:
            traceback.print_exc()

    def slides(self, what, controller, document, values):
        """The commands of a presentation; it has no text cursor."""
        command = SLIDES.get(what)
        if command is None:
            return
        # Copying and selection are read-only and create no undo step.
        if what in ("copyformat", "copyanimation", "select-last-shape", "select-object"):
            command(self.context, controller, document, values)
            return
        # Questions carry a file for the answer and change nothing.
        if "File" in values:
            command(self.context, controller, document, values)
            return
        undo = document.getUndoManager()
        undo.enterUndoContext("LibreGUI")
        try:
            command(self.context, controller, document, values)
        finally:
            undo.leaveUndoContext()

    def calc(self, document, controller, values):
        """Runs one function of libregui_calc.py and answers with its result."""
        undo = document.getUndoManager()
        try:
            name = values["Name"]
            function = getattr(libregui_calc, name)
            arguments = json.loads(values["Arguments"])
            if name in libregui_calc.READS:
                result = function(document, controller, arguments)
            else:
                undo.enterUndoContext("LibreGUI")
                try:
                    result = function(document, controller, arguments)
                finally:
                    undo.leaveUndoContext()
            self.answer(values["File"], {"Result": result})
        except BaseException as error:
            traceback.print_exc()
            text = getattr(error, "Message", "") or str(error)
            self.answer(values["File"], {"Error": text or type(error).__name__})

    def change(self, what, document, cursor, values):
        if what == "page":
            style = self.page_style(document, cursor)
            for name in PAGE:
                if name in values:
                    style.setPropertyValue(name, values[name])
        elif what == "paragraph":
            for name in PARAGRAPH + PARAGRAPH_MORE:
                if name in values:
                    value = values[name]
                    if name == "BreakType":
                        value = enum("com.sun.star.style.BreakType", value)
                    cursor.setPropertyValue(name, value)
            if "LineSpacing" in values:
                set_line_spacing(cursor, values["LineSpacing"],
                                 values.get("LineSpacingMode", 0))
        elif what == "character":
            for name in CHARACTER:
                if name in values:
                    set_character(cursor, name, values[name])
        elif what == "link":
            self.link(cursor, values["Text"], values["URL"])
        elif what == "unlink":
            target = self.link_range(cursor) or cursor
            target.HyperLinkURL = ""
        elif what == "table":
            # LibreOffice's own insertion, but waited for.
            helper = uno.getComponentContext().ServiceManager.createInstanceWithContext(
                "com.sun.star.frame.DispatchHelper", uno.getComponentContext())
            arguments = tuple(
                PropertyValue(Name=name, Value=value) for name, value in
                (("Columns", values["Columns"]), ("Rows", values["Rows"]),
                 ("SynchronMode", True)))
            helper.executeDispatch(self.frame, ".uno:InsertTable", "", 0, arguments)
            table = document.getCurrentController().getViewCursor().TextTable
            if table is not None:
                table.HoriOrient = 3  # left
                table.Width = values["Column"] * table.getColumns().getCount()
        elif what == "style":
            # The programmatic name, independent of LibreOffice's language.
            cursor.ParaStyleName = values["Name"]
        elif what == "liststyle":
            cursor.NumberingStyleName = values["Name"]
        elif what == "text":
            cursor.getText().insertString(cursor, values["Text"], True)
            cursor.collapseToEnd()
        elif what == "today":
            text = datetime.date.today().strftime(values["Format"])
            cursor.getText().insertString(cursor, text, True)
            cursor.collapseToEnd()
        elif what == "sort":
            self.sort(cursor, values["Descending"])
        elif what == "border":
            for side, name in zip("TBLR", SIDES):
                wanted = side in values["Sides"]
                cursor.setPropertyValue(name + "Border", line(wanted))
        elif what == "pageborder":
            style = self.page_style(document, cursor)
            for side, name in zip("TBLR", SIDES):
                wanted = side in values["Sides"]
                style.setPropertyValue(name + "Border", line(wanted))
                style.setPropertyValue(name + "BorderDistance",
                                       500 if wanted else 0)
        elif what == "shading":
            cursor.ParaBackColor = values["Color"]
        elif what == "pagecolor":
            self.page_style(document, cursor).BackColor = values["Color"]
        elif what == "togglespace":
            name = values["Name"]
            space = 423 if name == "ParaTopMargin" else 282
            now = cursor.getPropertyValue(name)
            cursor.setPropertyValue(name, 0 if now else space)
        elif what == "docspacing":
            style = self.body_style(document)
            style.ParaBottomMargin = values["After"]
            set_line_spacing(style, values["Line"])
        elif what == "blankpage":
            self.run(".uno:InsertPagebreak")
            self.run(".uno:InsertPagebreak")
        elif what == "shape":
            shape = document.createInstance(
                "com.sun.star.drawing." + values["Kind"])
            shape.setSize(size(5000, 0 if values["Kind"] == "LineShape"
                               else 3000))
            shape.AnchorType = enum(ANCHOR, "AS_CHARACTER")
            cursor.getText().insertTextContent(cursor, shape, False)
        elif what == "textbox":
            frame = document.createInstance("com.sun.star.text.TextFrame")
            frame.setSize(size(6000, 2000))
            frame.AnchorType = enum(ANCHOR, "AS_CHARACTER")
            cursor.getText().insertTextContent(cursor, frame, False)
        elif what == "dropcap":
            drop = uno.createUnoStruct("com.sun.star.style.DropCapFormat")
            if cursor.DropCapFormat.Lines < 2:
                drop.Lines, drop.Count, drop.Distance = 3, 1, 100
            cursor.DropCapFormat = drop
        elif what == "datefield":
            field = document.createInstance(
                "com.sun.star.text.textfield.DateTime")
            field.IsDate = values["IsDate"]
            field.IsFixed = False
            cursor.getText().insertTextContent(cursor, field, False)
        elif what == "bookmark":
            mark = document.createInstance("com.sun.star.text.Bookmark")
            mark.setName(values["Name"])
            cursor.getText().insertTextContent(cursor, mark, True)
        elif what == "columns":
            style = self.page_style(document, cursor)
            columns = document.createInstance("com.sun.star.text.TextColumns")
            columns.setColumnCount(values["Count"])
            if values["Count"] > 1:
                columns.setPropertyValue("AutomaticDistance", 500)
            style.TextColumns = columns
        elif what == "linenumbers":
            document.getLineNumberingProperties().IsOn = values["On"]
        elif what == "hyphenation":
            self.body_style(document).ParaIsHyphenation = values["On"]
        elif what == "alignobject":
            selection = document.getCurrentSelection()
            if hasattr(selection, "getByIndex"):
                selection = selection.getByIndex(0)
            selection.HoriOrient = values["Orient"]
        elif what == "figureindex":
            index = document.createInstance(
                "com.sun.star.text.IllustrationsIndex")
            index.CreateFromLabels = True
            index.LabelCategory = "Illustration"
            self.insert_index(cursor, index)
        elif what == "index":
            index = document.createInstance("com.sun.star.text.DocumentIndex")
            self.insert_index(cursor, index)
        elif what == "indexmark":
            if cursor.getString():
                mark = document.createInstance(
                    "com.sun.star.text.DocumentIndexMark")
                mark.AlternativeText = cursor.getString()
                place = cursor.getText().createTextCursorByRange(
                    cursor.getStart())
                cursor.getText().insertTextContent(place, mark, False)
        elif what == "caption":
            self.caption(document, cursor, values)
        elif what == "splitcell":
            table = cursor.TextTable
            if table is not None:
                name = cursor.Cell.CellName
                table.createCursorByCellName(name).splitRange(1, False)
        elif what == "splittable":
            self.run(".uno:SplitTable", Mode=0)
        elif what == "repeatheader":
            table = cursor.TextTable
            if table is not None:
                # Setting the count switches repeating on, so read first.
                repeat = not table.RepeatHeadline
                table.HeaderRowCount = 1
                table.RepeatHeadline = repeat
        elif what == "totext":
            self.run(".uno:ConvertTableToText", Delimiter="\t")
        elif what == "sumabove":
            self.sum_above(cursor)
        elif what == "tablestyle":
            table = cursor.TextTable
            if table is not None:
                # A style must not undo the repeated header row.
                repeat = table.RepeatHeadline
                table.TableTemplateName = values["Name"]
                table.RepeatHeadline = repeat
        elif what == "tableborder":
            self.table_border(cursor, values["Outer"], values["Inner"])
        elif what == "cellshading":
            self.cell_shading(document, cursor, values["Color"])
        elif what in ("header", "footer"):
            # Switches it on and moves the cursor there, ready for typing.
            style = self.page_style(document, cursor)
            name = "Header" if what == "header" else "Footer"
            style.setPropertyValue(name + "IsOn", True)
            text = style.getPropertyValue(name + "Text")
            cursor.gotoRange(text.getStart(), False)
        elif what == "pagenumber":
            self.page_number(document, cursor, values.get("Top", False))
        elif what == "pasteformat":
            # As Word: the paragraph's part only onto whole paragraphs.
            whole = self.whole_paragraphs(cursor)
            for name, value in copied.items():
                if whole or name in CHARACTER:
                    cursor.setPropertyValue(name, value)
        elif what == "contents":
            self.contents(document, cursor, values.get("Title", ""))

    def run(self, command, **arguments):
        """A UNO command of LibreOffice's, waited for."""
        context = uno.getComponentContext()
        helper = context.ServiceManager.createInstanceWithContext(
            "com.sun.star.frame.DispatchHelper", context)
        arguments["SynchronMode"] = True
        helper.executeDispatch(
            self.frame, command, "", 0,
            tuple(PropertyValue(Name=n, Value=v)
                  for n, v in arguments.items()))

    def body_style(self, document):
        families = document.getStyleFamilies()
        return families.getByName("ParagraphStyles").getByName("Standard")

    def sort(self, cursor, descending):
        """The selected paragraphs, or the rows of the table, by their text."""
        table = cursor.TextTable
        if table is not None:
            names = table.getCellNames()
            target = table.getCellRangeByName(names[0] + ":" + names[-1])
        else:
            text = cursor.getText()
            target = text.createTextCursorByRange(cursor)
            if not target.getString():
                return
        field = uno.createUnoStruct("com.sun.star.table.TableSortField")
        field.Field = 1
        field.IsAscending = not descending
        field.FieldType = enum("com.sun.star.table.TableSortFieldType",
                               "AUTOMATIC")
        descriptor = list(target.createSortDescriptor())
        for entry in descriptor:
            if entry.Name == "SortFields":
                entry.Value = uno.Any(
                    "[]com.sun.star.table.TableSortField", (field,))
            elif entry.Name == "IsSortColumns":
                entry.Value = False
        uno.invoke(target, "sort", (uno.Any(
            "[]com.sun.star.beans.PropertyValue", tuple(descriptor)),))

    def insert_index(self, cursor, index):
        cursor.collapseToEnd()
        cursor.getText().insertTextContent(cursor, index, False)
        index.update()
        index.update()

    def caption(self, document, cursor, values):
        """A numbered caption in a new paragraph below this one."""
        kind = "Table" if values["Table"] else "Illustration"
        service = "com.sun.star.text.fieldmaster.SetExpression."
        master = document.getTextFieldMasters().getByName(service + kind)
        field = document.createInstance(
            "com.sun.star.text.textfield.SetExpression")
        field.SubType = 8  # a sequence
        field.NumberingType = 4  # arabic
        field.Content = kind + "+1"
        field.attachTextFieldMaster(master)
        text = cursor.getText()
        place = text.createTextCursorByRange(cursor.getEnd())
        place.gotoEndOfParagraph(False)
        text.insertControlCharacter(place, 0, False)  # paragraph break
        styles = document.getStyleFamilies().getByName("ParagraphStyles")
        if styles.hasByName("Caption"):
            place.ParaStyleName = "Caption"
        text.insertString(place, values["Label"] + " ", False)
        text.insertTextContent(place, field, False)
        if values["Text"]:
            text.insertString(place, ": " + values["Text"], False)
        cursor.gotoRange(place, False)

    def sum_above(self, cursor):
        table = cursor.TextTable
        if table is None:
            return
        name = cursor.Cell.CellName
        column = name.rstrip("0123456789")
        row = int(name[len(column):])
        if row > 1:
            cursor.Cell.setFormula(
                "sum <%s1:%s%d>" % (column, column, row - 1))

    def table_border(self, cursor, outer, inner):
        table = cursor.TextTable
        if table is None:
            return
        border = uno.createUnoStruct("com.sun.star.table.TableBorder2")
        for name in ("Top", "Bottom", "Left", "Right"):
            setattr(border, name + "Line", line(outer))
            setattr(border, "Is" + name + "LineValid", True)
        for name in ("Horizontal", "Vertical"):
            setattr(border, name + "Line", line(inner))
            setattr(border, "Is" + name + "LineValid", True)
        border.Distance = 97
        border.IsDistanceValid = True
        table.TableBorder2 = border

    def cell_shading(self, document, cursor, color):
        table = cursor.TextTable
        if table is None:
            return
        selection = document.getCurrentSelection()
        name = getattr(selection, "getRangeName", None)
        name = name() if name else cursor.Cell.CellName
        if ":" in name:
            table.getCellRangeByName(name).BackColor = color
        else:
            table.getCellByName(name).BackColor = color

    def contents(self, document, cursor, title):
        """A table of contents of the headings, at the cursor."""
        if cursor.getText() != document.getText():
            return  # in a footnote, header or table cell
        index = document.createInstance("com.sun.star.text.ContentIndex")
        index.Title = title
        index.CreateFromOutline = True
        index.Level = 3
        cursor.collapseToEnd()
        cursor.getText().insertTextContent(cursor, index, False)
        # The first pass moves the pages, the second numbers them.
        index.update()
        index.update()

    def link_range(self, cursor):
        """The whole link around the start of the selection, or None."""
        url = self.sample(cursor).HyperLinkURL
        if not url:
            return None
        text = cursor.getText()
        start = text.createTextCursorByRange(cursor.getStart())
        paragraphs = text.createTextCursorByRange(start)
        paragraphs.gotoStartOfParagraph(False)
        paragraphs.gotoEndOfParagraph(True)
        first = last = None
        for paragraph in paragraphs.createEnumeration():
            for portion in paragraph.createEnumeration():
                if portion.TextPortionType != "Text":
                    continue
                if portion.HyperLinkURL == url:
                    first = first or portion.getStart()
                    last = portion.getEnd()
                    continue
                if last is not None and text.compareRegionStarts(start, last) >= 0:
                    break
                first = last = None
        if first is None:
            return None
        found = text.createTextCursorByRange(first)
        found.gotoRange(last, True)
        return found

    def link(self, cursor, shown, url):
        """Makes or changes a link; `shown` replaces its text."""
        target = None if cursor.getString() else self.link_range(cursor)
        text = cursor.getText()
        target = target or text.createTextCursorByRange(cursor)
        if target.getString() != shown:
            target.setString(shown)
        target.HyperLinkURL = url
        cursor.gotoRange(target.getEnd(), False)

    def paragraphs(self, text):
        """Every paragraph, those in tables included."""
        for element in text.createEnumeration():
            if element.supportsService("com.sun.star.text.TextTable"):
                for name in element.getCellNames():
                    yield from self.paragraphs(element.getCellByName(name))
            else:
                yield element

    def headings(self, document):
        for element in document.getText().createEnumeration():
            if not element.supportsService("com.sun.star.text.TextTable"):
                if element.OutlineLevel > 0:
                    yield element

    def places(self, document, what):
        """Where the things of one kind are, in the order of the text."""
        if what == "heading":
            found = list(self.headings(document))
        elif what == "footnote":
            notes = document.getFootnotes()
            found = [notes.getByIndex(i).getAnchor() for i in range(notes.getCount())]
        elif what == "endnote":
            notes = document.getEndnotes()
            found = [notes.getByIndex(i).getAnchor() for i in range(notes.getCount())]
        elif what == "comment":
            service = "com.sun.star.text.textfield.Annotation"
            found = [field.getAnchor() for field in document.getTextFields()
                     if field.supportsService(service)]
        elif what == "table":
            tables = document.getTextTables()
            found = [tables.getByIndex(i).getAnchor() for i in range(tables.getCount())]
        else:
            pictures = document.getGraphicObjects()
            found = [pictures.getByIndex(i).getAnchor()
                     for i in range(pictures.getCount())]
        # Only those in the body can be put in order.
        text = document.getText()
        body = [place for place in found if place.getText() == text]
        order = functools.cmp_to_key(lambda a, b: -text.compareRegionStarts(a, b))
        return sorted(body, key=order)

    def go_to(self, document, cursor, values):
        """To page, line or thing number `Number`, or that many further."""
        what, number = values["What"], values["Number"]
        relative = values.get("Relative", False)
        if what == "page":
            if relative:
                number += cursor.getPage()
            cursor.jumpToLastPage()
            cursor.jumpToPage(max(1, min(number, cursor.getPage())))
        elif what == "line":
            if not relative:
                cursor.gotoRange(document.getText().getStart(), False)
                number -= 1
            if number > 0:
                cursor.goDown(number, False)
            elif number < 0:
                cursor.goUp(-number, False)
        else:
            places = self.places(document, what)
            if not places:
                return
            if relative:
                text = document.getText()
                here = cursor.getStart()
                if cursor.getText() != text:
                    here = text.getStart()
                before = sum(1 for p in places
                             if text.compareRegionStarts(p, here) > 0)
                on = sum(1 for p in places
                         if text.compareRegionStarts(p, here) == 0)
                # The first one after here is number `before + on`.
                index = before + on + number - 1 if number > 0 else before + number
                index %= len(places)
            else:
                index = max(1, min(number, len(places))) - 1
            cursor.gotoRange(places[index].getStart(), False)

    def inspect(self, document, file):
        """Writes what may not survive elsewhere to `file` as JSON."""
        toolkit = uno.getComponentContext().ServiceManager.createInstanceWithContext(
            "com.sun.star.awt.Toolkit", uno.getComponentContext())
        device = toolkit.createScreenCompatibleDevice(1, 1)
        known = {font.Name.lower() for font in device.getFontDescriptors()}
        used = []
        texts = [document.getText()]
        styles = document.getStyleFamilies().getByName("PageStyles")
        for style in (styles.getByIndex(i) for i in range(styles.getCount())):
            if style.isInUse():
                if style.HeaderIsOn:
                    texts.append(style.HeaderText)
                if style.FooterIsOn:
                    texts.append(style.FooterText)
        for text in texts:
            for paragraph in self.paragraphs(text):
                for portion in paragraph.createEnumeration():
                    name = portion.CharFontName.split(";")[0]
                    if name and name.lower() not in known and name not in used:
                        used.append(name)
        macros = False
        libraries = document.BasicLibraries
        for name in libraries.getElementNames():
            if libraries.isLibraryLoaded(name):
                macros = macros or bool(libraries.getByName(name).getElementNames())
        self.answer(file, {"Fonts": used, "Macros": macros,
                           "Frames": document.getTextFrames().getCount()})

    def answer(self, file, result):
        with open(file + ".tmp", "w", encoding="utf-8") as out:
            json.dump(result, out)
        os.replace(file + ".tmp", file)

    def sample(self, cursor):
        """Where to read formatting: the first selected character, as Word."""
        if not cursor.getString():
            return cursor
        first = cursor.getText().createTextCursorByRange(cursor.getStart())
        first.goRight(1, True)
        return first

    def whole_paragraphs(self, cursor):
        text = cursor.getText()
        first = text.createTextCursorByRange(cursor.getStart())
        last = text.createTextCursorByRange(cursor.getEnd())
        return first.isStartOfParagraph() and last.isEndOfParagraph()

    def page_style(self, document, cursor):
        families = document.getStyleFamilies()
        return families.getByName("PageStyles").getByName(cursor.PageStyleName)

    def page_number(self, document, cursor, top):
        """A centred page number as the only content of header or footer."""
        style = self.page_style(document, cursor)
        if top:
            style.HeaderIsOn = True
            text = style.HeaderText
        else:
            style.FooterIsOn = True
            text = style.FooterText
        text.setString("")
        place = text.createTextCursor()
        place.ParaAdjust = 3  # centre
        field = document.createInstance("com.sun.star.text.textfield.PageNumber")
        field.NumberingType = 4  # arabic
        field.SubType = enum("com.sun.star.text.PageNumberType", "CURRENT")
        text.insertTextContent(place, field, False)

    def query(self, document, cursor, file):
        """Writes the formatting at the cursor to `file` as JSON."""
        result = {}
        source = self.sample(cursor)
        for name in PARAGRAPH + PARAGRAPH_MORE + CHARACTER:
            value = source.getPropertyValue(name)
            # Enums such as the posture become their names.
            result[name] = getattr(value, "value", value)
        spacing = source.ParaLineSpacing
        result["LineSpacing"] = spacing.Height
        result["LineSpacingMode"] = spacing.Mode
        result["ParaStyleName"] = cursor.ParaStyleName
        page = self.page_style(document, cursor)
        for name in PAGE:
            result[name] = page.getPropertyValue(name)
        result["Selection"] = cursor.getString()[:200]
        result["HyperLinkURL"] = source.HyperLinkURL
        result["PageCount"] = document.getCurrentController().PageCount
        for name in ("WordCount", "CharacterCount", "ParagraphCount"):
            result[name] = document.getPropertyValue(name)
        link = None if cursor.getString() else self.link_range(cursor)
        if link is not None:
            result["Selection"] = link.getString()[:200]
        result["Headings"] = [p.getString()[:100]
                              for _, p in zip(range(100), self.headings(document))]
        self.answer(file, result)

    def addStatusListener(self, listener, url):
        pass

    def removeStatusListener(self, listener, url):
        pass

    def getImplementationName(self):
        return NAME

    def supportsService(self, service):
        return service in SERVICES

    def getSupportedServiceNames(self):
        return SERVICES


g_ImplementationHelper = unohelper.ImplementationHelper()
g_ImplementationHelper.addImplementation(Handler, NAME, SERVICES)
