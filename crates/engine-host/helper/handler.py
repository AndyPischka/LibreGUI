# What UNO commands cannot do: page setup, paragraph measures, and reading the
# current formatting for dialogs. Only the engine sends "libregui:" commands.
# A Python exception would end the whole process, so none may escape.
import json
import os
import traceback

import uno
import unohelper
from com.sun.star.frame import XDispatch, XDispatchProvider
from com.sun.star.lang import XInitialization, XServiceInfo

NAME = "org.libregui.Handler"
SERVICES = ("com.sun.star.frame.ProtocolHandler",)

PAGE = ("Width", "Height", "IsLandscape", "LeftMargin", "RightMargin",
        "TopMargin", "BottomMargin")
PARAGRAPH = ("ParaLeftMargin", "ParaRightMargin", "ParaFirstLineIndent",
             "ParaTopMargin", "ParaBottomMargin", "ParaAdjust")
CHARACTER = ("CharFontName", "CharHeight", "CharWeight", "CharPosture",
             "CharUnderline", "CharStrikeout", "CharColor", "CharBackColor",
             "CharEscapement")


def enum(name, value):
    return uno.Enum(name, value)


def set_line_spacing(cursor, percent):
    spacing = uno.createUnoStruct("com.sun.star.style.LineSpacing")
    spacing.Mode = 0  # proportional
    spacing.Height = percent
    cursor.ParaLineSpacing = spacing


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
            for name in PARAGRAPH:
                if name in values:
                    cursor.setPropertyValue(name, values[name])
            if "LineSpacing" in values:
                set_line_spacing(cursor, values["LineSpacing"])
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
        for name in PARAGRAPH + CHARACTER:
            value = cursor.getPropertyValue(name)
            # Enums such as the posture become their names.
            result[name] = getattr(value, "value", value)
        spacing = cursor.ParaLineSpacing
        result["LineSpacing"] = spacing.Height if spacing.Mode == 0 else 100
        result["ParaStyleName"] = cursor.ParaStyleName
        page = self.page_style(document, cursor)
        for name in PAGE:
            result[name] = page.getPropertyValue(name)
        result["Selection"] = cursor.getString()[:200]
        with open(file + ".tmp", "w", encoding="utf-8") as out:
            json.dump(result, out)
        os.replace(file + ".tmp", file)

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
