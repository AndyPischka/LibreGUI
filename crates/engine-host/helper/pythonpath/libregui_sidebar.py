# SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
# This file is part of LibreGUI. You may use it under the terms of the
# MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

# The sidebar panels of installed extensions. LibreOffice cannot paint them for
# us, so each is made in a window nobody sees; its controls are read and sent to
# the GUI, which draws them and tells back what was done with them.
import hashlib
import os
import tempfile
import traceback
import urllib.parse

import uno
import unohelper
from com.sun.star.awt import XCallback
from com.sun.star.beans import PropertyValue

import libregui_dialogs
import libregui_extensions
import libregui_gallery
import libregui_masters
import libregui_navigator
import libregui_styles

# Decks and dialogs that have a module of their own, by operation.
MODULES = {
    "extensions": libregui_extensions,
    "gallery": libregui_gallery,
    "masters": libregui_masters,
    "navigator": libregui_navigator,
    "styles": libregui_styles,
}

# Panels are laid out for this width; tall enough that none needs to scroll.
WIDTH, HEIGHT = 280, 3000

APPS = {
    "com.sun.star.text.TextDocument": ("Writer",),
    "com.sun.star.sheet.SpreadsheetDocument": ("Calc",),
    "com.sun.star.presentation.PresentationDocument": ("Impress",),
}

# By panel address: (frame, element, window, parent).
panels = {}
# Kept until the call has happened.
pending = []


def context():
    return uno.getComponentContext()


def service(name):
    return context().ServiceManager.createInstanceWithContext(name, context())


def configuration(path):
    provider = service("com.sun.star.configuration.ConfigurationProvider")
    return provider.createInstanceWithArguments(
        "com.sun.star.configuration.ConfigurationAccess",
        (PropertyValue(Name="nodepath", Value=path),))


def builtin(url):
    """Whether the panel is one of LibreOffice's own, which we draw ourselves."""
    parts = url.split("/")
    return len(parts) < 3 or parts[2].endswith("PanelFactory")


def fits(entries, application):
    """Whether a context list such as "Impress, any, visible" names us."""
    for entry in entries:
        name = entry.split(",")[0].strip()
        if name in (application, "any") or (
                name == "WriterVariants" and application == "Writer"):
            return True
    return False


def picture(address):
    """The image at `address` as a PNG file the GUI can read, or ""."""
    if not address:
        return ""
    folder = os.path.join(tempfile.gettempdir(), "libregui-sidebar")
    path = os.path.join(
        folder, hashlib.sha1(address.encode("utf-8")).hexdigest() + ".png")
    if not os.path.exists(path):
        own = "vnd.sun.star.extension://"
        if address.startswith(own):
            identifier, _, inside = address[len(own):].partition("/")
            packages = context().getByName(
                "/singletons/com.sun.star.deployment.PackageInformationProvider")
            address = packages.getPackageLocation(identifier) + "/" + inside
        prefix = "vnd.sun.star.expand:"
        if address.startswith(prefix):
            expander = context().getByName(
                "/singletons/com.sun.star.util.theMacroExpander")
            address = expander.expandMacros(
                urllib.parse.unquote(address[len(prefix):]))
        provider = service("com.sun.star.graphic.GraphicProvider")
        graphic = provider.queryGraphic((PropertyValue(Name="URL", Value=address),))
        if graphic is None:
            return ""
        os.makedirs(folder, exist_ok=True)
        provider.storeGraphic(graphic, (
            PropertyValue(Name="URL", Value=uno.systemPathToFileUrl(path)),
            PropertyValue(Name="MimeType", Value="image/png")))
    return path


def decks(application):
    """The decks that installed extensions bring for this kind of document."""
    root = "/org.openoffice.Office.UI.Sidebar/Content/"
    all_decks = configuration(root + "DeckList")
    all_panels = configuration(root + "PanelList")
    by_deck = {}
    for name in all_panels.getElementNames():
        panel = all_panels.getByName(name)
        if builtin(panel.ImplementationURL):
            continue
        if not fits(panel.ContextList, application):
            continue
        by_deck.setdefault(panel.DeckId, []).append(
            (panel.OrderIndex, panel.ImplementationURL, panel.Title))
    found = []
    for name in all_decks.getElementNames():
        deck = all_decks.getByName(name)
        inside = by_deck.get(deck.Id)
        if not inside:
            continue
        try:
            icon = picture(deck.IconURL)
        except Exception:
            traceback.print_exc()
            icon = ""
        found.append({
            "Id": deck.Id,
            "Title": deck.Title,
            "Order": deck.OrderIndex,
            "Icon": icon,
            "Panels": [{"Url": url, "Title": title}
                       for _, url, title in sorted(inside)],
        })
    found.sort(key=lambda deck: (deck["Order"], deck["Id"]))
    return found


def window_of(frame, address):
    """The window with the controls of a panel, made on first use."""
    known = panels.get(address)
    if known is not None:
        if known[0] == frame:
            return known[2]
        dispose(address)
    descriptor = uno.createUnoStruct("com.sun.star.awt.WindowDescriptor")
    descriptor.Type = uno.Enum("com.sun.star.awt.WindowClass", "TOP")
    descriptor.WindowServiceName = "window"
    descriptor.ParentIndex = -1
    descriptor.Bounds = uno.createUnoStruct(
        "com.sun.star.awt.Rectangle", 0, 0, WIDTH, HEIGHT)
    parent = service("com.sun.star.awt.Toolkit").createWindow(descriptor)
    manager = context().getByName(
        "/singletons/com.sun.star.ui.theUIElementFactoryManager")
    element = manager.createUIElement(address, (
        PropertyValue(Name="Frame", Value=frame),
        PropertyValue(Name="ParentWindow", Value=parent)))
    if element is None:
        parent.dispose()
        raise RuntimeError("the extension made no panel")
    real = element.getRealInterface()
    window = getattr(real, "Window", None) or real
    window.setPosSize(0, 0, WIDTH, HEIGHT, 15)
    window.setVisible(True)
    panels[address] = (frame, element, window, parent)
    return window


def dispose(address):
    _, element, _, parent = panels.pop(address)
    for thing in (element, parent):
        try:
            thing.dispose()
        except Exception:
            pass


KINDS = {
    "UnoControlButtonModel": "button",
    "UnoControlFixedTextModel": "label",
    "UnoControlFixedHyperlinkModel": "link",
    "UnoControlCheckBoxModel": "check",
    "UnoControlRadioButtonModel": "radio",
    "UnoControlEditModel": "edit",
    "UnoControlNumericFieldModel": "edit",
    "UnoControlCurrencyFieldModel": "edit",
    "UnoControlFormattedFieldModel": "edit",
    "UnoControlDateFieldModel": "edit",
    "UnoControlTimeFieldModel": "edit",
    "UnoControlPatternFieldModel": "edit",
    "UnoControlFileControlModel": "edit",
    "UnoControlListBoxModel": "list",
    "UnoControlComboBoxModel": "combo",
    "UnoControlImageControlModel": "image",
    "UnoControlFixedLineModel": "line",
    "UnoControlProgressBarModel": "progress",
    "UnoControlGroupBoxModel": "group",
}


def kind_of(model):
    for name in model.getSupportedServiceNames():
        kind = KINDS.get(name.rsplit(".", 1)[-1])
        if kind:
            return kind
    return None


def flatten(container, left=0, top=0):
    """All controls with their place in the panel; containers are opened up."""
    for control in container.getControls():
        area = control.getPosSize()
        model = control.getModel()
        inner = getattr(control, "getControls", None)
        if inner is not None and (model is None or kind_of(model) is None):
            yield from flatten(control, left + area.X, top + area.Y)
        else:
            yield control, model, left + area.X, top + area.Y, area


def describe(window):
    """The visible controls; their numbers are what `act` takes."""
    found = []
    for number, (control, model, x, y, area) in enumerate(flatten(window)):
        visible = getattr(control, "isVisible", None)
        if visible is not None and not visible():
            continue
        kind = kind_of(model) if model is not None else None
        if kind is None:
            continue

        def value(name, otherwise):
            if model.getPropertySetInfo().hasPropertyByName(name):
                result = model.getPropertyValue(name)
                return otherwise if result is None else result
            return otherwise

        entry = {
            "Id": number, "Kind": kind,
            "X": x, "Y": y, "W": area.Width, "H": area.Height,
            "Enabled": bool(value("Enabled", True)),
            "Tip": value("HelpText", ""),
        }
        if kind in ("edit", "combo"):
            entry["Text"] = str(value("Text", ""))
            entry["Multiline"] = bool(value("MultiLine", False))
            entry["ReadOnly"] = bool(value("ReadOnly", False))
        else:
            entry["Text"] = str(value("Label", ""))
        if kind in ("check", "radio"):
            entry["On"] = value("State", 0) == 1
        if kind in ("list", "combo"):
            entry["Items"] = list(value("StringItemList", ()))
        if kind == "list":
            entry["Selected"] = [int(i) for i in value("SelectedItems", ())]
        if kind == "progress":
            low, high = value("ProgressValueMin", 0), value("ProgressValueMax", 100)
            entry["Fraction"] = (value("ProgressValue", 0) - low) / max(1, high - low)
        if kind in ("button", "image"):
            try:
                entry["Image"] = picture(value("ImageURL", ""))
            except Exception:
                traceback.print_exc()
        found.append(entry)
    return found


class Call(unohelper.Base, XCallback):
    """What is done later from LibreOffice's loop: a click may open a dialog,
    which runs its own loop, and our answer must not wait for it."""

    def __init__(self, do):
        self.do = do

    def notify(self, data):
        pending.remove(self)
        try:
            self.do()
        except Exception:
            traceback.print_exc()


def later(do):
    call = Call(do)
    pending.append(call)
    service("com.sun.star.awt.AsyncCallback").addCallback(call, None)


def act(window, number, what, value):
    """Carries out what was done with control `number` in the GUI."""
    control, model = next(
        ((c, m) for i, (c, m, _, _, _) in enumerate(flatten(window))
         if i == number), (None, None))
    if model is None:
        return
    kind = kind_of(model)
    if (model.getPropertySetInfo().hasPropertyByName("Enabled")
            and not model.getPropertyValue("Enabled")):
        return
    if what == "click" and kind in ("button", "link"):
        later(lambda: control.getAccessibleContext().doAccessibleAction(0))
    elif what == "check" and kind == "check":
        later(lambda: control.setState(1 if value else 0))
    elif what == "check" and kind == "radio":
        later(lambda: control.setState(True))
    elif what == "select" and kind == "list":
        later(lambda: control.selectItemPos(int(value), True))
    elif what == "text" and kind in ("edit", "combo"):
        later(lambda: control.setText(str(value)))


def data_sheet():
    """The spreadsheet an extension has opened for a chart's data, if any. The
    engine opens no other document without a location."""
    desktop = context().ServiceManager.createInstanceWithContext(
        "com.sun.star.frame.Desktop", context())
    components = desktop.getComponents().createEnumeration()
    while components.hasMoreElements():
        component = components.nextElement()
        service = "com.sun.star.sheet.SpreadsheetDocument"
        if (hasattr(component, "supportsService")
                and component.supportsService(service) and not component.getURL()):
            return component
    return None


def chart_data(request):
    """Reads, changes or closes the data sheet; the extension that opened it
    redraws its chart after every change."""
    calc = data_sheet()
    answer = {"Op": "chart-data", "Cells": None}
    if calc is None:
        return answer
    if request["Do"] == "close":
        calc.close(True)
        return answer
    sheet = calc.Sheets.getByIndex(0)
    if request["Do"] == "set":
        cell = sheet.getCellByPosition(request["Column"], request["Row"])
        value = request["Value"]
        try:
            cell.setValue(float(value.strip().replace(",", ".")))
        except ValueError:
            if value.startswith("="):
                cell.setFormula(value)
            else:
                cell.setString(value)
    cursor = sheet.createCursor()
    cursor.gotoEndOfUsedArea(False)
    end = cursor.getRangeAddress()
    answer["Cells"] = [
        [sheet.getCellByPosition(column, row).getString()
         for column in range(min(end.EndColumn + 1, 25))]
        for row in range(min(end.EndRow + 1, 100))]
    return answer


def handle(controller, document, request):
    """One request of the GUI; the result is what it gets back."""
    operation = request["Op"]
    if operation == "chart-data":
        return chart_data(request)
    if operation in MODULES:
        return MODULES[operation].handle(controller, document, request)
    if operation == "decks":
        for name, applications in APPS.items():
            if document.supportsService(name):
                return {"Decks": decks(applications[0])}
        return {"Decks": []}
    address = request["Panel"]
    window = window_of(controller.getFrame(), address)
    if operation == "act":
        number, what = request["Control"], request["What"]
        act(window, number, what, request.get("Value"))
    answer = {"Panel": address, "Width": WIDTH, "Controls": describe(window)}
    try:
        closed = libregui_dialogs.close_open(context())
        if closed is not None:
            answer["Closed"] = closed
    except Exception:
        traceback.print_exc()
    return answer
