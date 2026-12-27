# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# What UNO commands cannot do: what the dialogs set and read, links, jumping
# about, and looking over the document. Only the engine sends "libregui:"
# commands.
# A Python exception would end the whole process, so none may escape.
import functools
import json
import os
import traceback

import uno
import unohelper
from com.sun.star.beans import PropertyValue
from com.sun.star.frame import XDispatch, XDispatchProvider
from com.sun.star.lang import XInitialization, XServiceInfo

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
        self.frame = None

    def initialize(self, arguments):
        if arguments:
            self.frame = arguments[0]

    def queryDispatch(self, url, target, flags):
        return self if url.Protocol == "libregui:" else None

    def queryDispatches(self, requests):
        return [self.queryDispatch(r.FeatureURL, r.FrameName, r.SearchFlags)
                for r in requests]

    def dispatch(self, url, arguments):
        try:
            values = {a.Name: a.Value for a in arguments}
            controller = self.frame.getController()
            document = controller.getModel()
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
            undo.enterUndoContext("LibreGui")
            try:
                self.change(url.Path, document, cursor, values)
            finally:
                undo.leaveUndoContext()
        except BaseException:
            traceback.print_exc()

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
