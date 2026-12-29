# SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
# This file is part of LibreGUI. You may use it under the terms of the
# MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

# The Gallery deck of the sidebar: the themes of LibreOffice's gallery and
# the pictures of one theme, which a click inserts into the document. The
# GUI asks about once a second and never two things at a time, so every
# answer carries what was asked for.
import hashlib
import os
import tempfile
import traceback

import uno
import unohelper
from com.sun.star.beans import PropertyValue
from com.sun.star.document import XUndoAction

# At most this many pictures go into one answer; the GUI offers "More".
LIMIT = 60

try:
    GRAPHIC = uno.getConstantByName(
        "com.sun.star.gallery.GalleryItemType.GRAPHIC")
except Exception:
    # The constant group has carried this value since its beginning.
    GRAPHIC = 1
# Graphics and drawings; not sounds or videos.
PICTURES = (GRAPHIC, 3)
# Stands before the theme and number of a picture in place of its address.
PLACE = "gallery-picture:"


def context():
    return uno.getComponentContext()


def service(name):
    return context().ServiceManager.createInstanceWithContext(name, context())


def value(item, info, name, otherwise=""):
    """A property of a gallery item, or `otherwise` when it has not got it."""
    if info.hasPropertyByName(name):
        found = item.getPropertyValue(name)
        return otherwise if found is None else found
    return otherwise


def thumbnail(graphic, address):
    """The graphic as a PNG file the GUI can read, or "" without one."""
    if graphic is None:
        return ""
    folder = os.path.join(tempfile.gettempdir(), "libregui-gallery")
    path = os.path.join(
        folder, hashlib.sha1(address.encode("utf-8")).hexdigest() + ".png")
    if not os.path.exists(path):
        try:
            os.makedirs(folder, exist_ok=True)
            store = service("com.sun.star.graphic.GraphicProvider")
            store.storeGraphic(graphic, (
                PropertyValue(Name="URL",
                              Value=uno.systemPathToFileUrl(path)),
                PropertyValue(Name="MimeType", Value="image/png")))
        except Exception:
            traceback.print_exc()
            return ""
    return path


def themes():
    """The themes of the gallery. A theme's name is what LibreOffice shows."""
    gallery = service("com.sun.star.gallery.GalleryThemeProvider")
    return [{"Name": name, "Title": name} for name in gallery.getElementNames()]


def item_at(theme, index):
    """One picture of the theme; sounds and videos are left out."""
    item = theme.getByIndex(index)
    info = item.getPropertySetInfo()
    if value(item, info, "GalleryItemType", -1) not in PICTURES:
        return None
    url = str(value(item, info, "URL")) or "%s/%d" % (theme.getName(), index)
    # The small preview where there is one, the picture itself otherwise.
    graphic = None
    for name in ("Thumbnail", "Graphic"):
        graphic = value(item, info, name, None)
        if graphic is not None:
            break
    return {
        # The place, not the address: `insert` asks the item for its picture.
        "Url": "%s%s\t%d" % (PLACE, theme.getName(), index),
        "Title": str(value(item, info, "Title")) or "%s %d" % (
            theme.getName(), index + 1),
        "Thumbnail": thumbnail(graphic, url),
    }


def items(name, start):
    """Up to LIMIT pictures of the theme from `start`; whether more follow."""
    gallery = service("com.sun.star.gallery.GalleryThemeProvider")
    theme = gallery.getByName(name)
    count = theme.getCount()
    found = []
    index = start
    while index < count and len(found) < LIMIT:
        try:
            item = item_at(theme, index)
            if item is not None:
                found.append(item)
        except Exception:
            # One broken picture must not hide the others.
            traceback.print_exc()
        index += 1
    return found, index < count


def picture_at(place):
    """The picture at "theme\tnumber"."""
    name, _, index = place.partition("\t")
    gallery = service("com.sun.star.gallery.GalleryThemeProvider")
    # An item only lasts as long as its theme is held.
    theme = gallery.getByName(name)
    item = theme.getByIndex(int(index))
    info = item.getPropertySetInfo()
    graphic = value(item, info, "Graphic", None)
    if graphic is None:
        provider = service("com.sun.star.graphic.GraphicProvider")
        graphic = provider.queryGraphic((PropertyValue(
            Name="URL", Value=str(value(item, info, "URL"))),))
    return graphic


def size_of(graphic):
    """The size to insert with, in 1/100 mm, at most 10 cm either way."""
    size = graphic.getPropertyValue("Size100thMM")
    width, height = size.Width, size.Height
    if width <= 0 or height <= 0:
        pixels = graphic.getPropertyValue("SizePixel")
        width, height = pixels.Width * 26, pixels.Height * 26
    width, height = max(width, 1), max(height, 1)
    scale = min(1.0, 10000.0 / max(width, height))
    return uno.createUnoStruct(
        "com.sun.star.awt.Size", int(width * scale), int(height * scale))


class Added(unohelper.Base, XUndoAction):
    """Takes a shape off its page again, and puts it back."""

    Title = "LibreGUI"

    def __init__(self, page, shape):
        self.page = page
        self.shape = shape

    def undo(self):
        self.page.remove(self.shape)

    def redo(self):
        self.page.add(self.shape)


def insert(controller, document, url):
    """Inserts the picture of the item at `url` as one undo step. Through the API:
    ".uno:InsertGraphic" does nothing for us."""
    graphic = picture_at(url[len(PLACE):])
    if graphic is None:
        raise RuntimeError("the picture cannot be read")
    undo = document.getUndoManager()
    undo.enterUndoContext("LibreGUI")
    try:
        if document.supportsService("com.sun.star.text.TextDocument"):
            picture = document.createInstance(
                "com.sun.star.text.TextGraphicObject")
            picture.Graphic = graphic
            picture.AnchorType = uno.Enum(
                "com.sun.star.text.TextContentAnchorType", "AS_CHARACTER")
            picture.setSize(size_of(graphic))
            cursor = controller.getViewCursor()
            cursor.getText().insertTextContent(cursor, picture, False)
            return
        if document.supportsService(
                "com.sun.star.sheet.SpreadsheetDocument"):
            page = controller.getActiveSheet().getDrawPage()
        else:
            page = controller.getCurrentPage()
        shape = document.createInstance(
            "com.sun.star.drawing.GraphicObjectShape")
        page.add(shape)
        shape.Graphic = graphic
        shape.setSize(size_of(graphic))
        shape.setPosition(uno.createUnoStruct(
            "com.sun.star.awt.Point", 2000, 2000))
        undo.addUndoAction(Added(page, shape))
    finally:
        undo.leaveUndoContext()


def handle(controller, document, request):
    """One request of the GUI; the result is what it gets back."""
    result = {"Op": "gallery", "Ask": request.get("Ask", "")}
    try:
        what = request.get("Ask", "")
        if what == "themes":
            result["Themes"] = themes()
        elif what == "items":
            name = request.get("Theme", "")
            start = request.get("From", 0)
            if not isinstance(start, int) or start < 0:
                start = 0
            found, more = items(name, start)
            result["Theme"] = name
            result["From"] = start
            result["Items"] = found
            result["More"] = more
        elif what == "insert":
            url = str(request.get("Url", ""))
            insert(controller, document, url)
            result["Url"] = url
    except BaseException as error:
        traceback.print_exc()
        text = getattr(error, "Message", "") or str(error)
        result["Error"] = text or type(error).__name__
    return result
