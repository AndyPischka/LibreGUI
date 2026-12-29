# SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
# This file is part of LibreGUI. You may use it under the terms of the
# MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

# The styles of the document, as the sidebar deck shows them: the families of
# the kind of document, their styles with LibreOffice's localized name, and
# the one in use at the cursor. Applying and the commands new and update by
# example are UNO dispatches, which record their own undo step; no exception
# may escape, a Python exception would end the whole process.
import traceback

import uno
from com.sun.star.beans import PropertyValue

# The families of each kind of document, in the order the deck offers them.
FAMILIES = {
    "com.sun.star.text.TextDocument": (
        "ParagraphStyles", "CharacterStyles", "FrameStyles", "PageStyles",
        "NumberingStyles"),
    "com.sun.star.presentation.PresentationDocument": ("graphics",),
    "com.sun.star.sheet.SpreadsheetDocument": ("CellStyles",),
}


def prop(name, value):
    result = PropertyValue()
    result.Name, result.Value = name, value
    return result


def dispatch(controller, command, **arguments):
    """A UNO command of LibreOffice's, waited for; it records its own undo."""
    context = uno.getComponentContext()
    helper = context.ServiceManager.createInstanceWithContext(
        "com.sun.star.frame.DispatchHelper", context)
    arguments["SynchronMode"] = True
    helper.executeDispatch(
        controller.getFrame(), command, "", 0,
        tuple(prop(name, value) for name, value in arguments.items()))


def families_of(document):
    """The families the deck offers for this kind of document."""
    for service, families in FAMILIES.items():
        if document.supportsService(service):
            return families
    return ()


def hidden(style):
    """Whether LibreOffice hides the style in its own lists."""
    info = style.getPropertySetInfo()
    for name in ("IsHidden", "Hidden"):
        if info.hasPropertyByName(name):
            return bool(style.getPropertyValue(name))
    return False


def styles_of(document, family, used_only):
    """The styles of `family` that are not hidden: internal and shown name."""
    families = document.getStyleFamilies()
    if not family or not families.hasByName(family):
        return []
    styles = families.getByName(family)
    found = []
    for name in styles.getElementNames():
        try:
            style = styles.getByName(name)
            if hidden(style):
                continue
            if used_only and not style.isInUse():
                continue
            # The localized name; the internal one goes in the requests.
            display = style.getPropertyValue("DisplayName") or name
        except Exception:
            traceback.print_exc()
            continue
        found.append({"Name": name, "Display": display})
    # As LibreOffice lists them: by the shown name, case aside.
    found.sort(key=lambda style: style["Display"].lower())
    return found


def current_of(controller, document, family):
    """The internal name of the style in use at the cursor, else empty."""
    try:
        if document.supportsService("com.sun.star.text.TextDocument"):
            if family == "FrameStyles":
                selection = controller.getSelection()
                if (selection is not None and selection.supportsService(
                        "com.sun.star.text.TextFrame")):
                    return str(selection.getPropertyValue("FrameStyleName"))
                return ""
            cursor = controller.getViewCursor()
            return {
                "ParagraphStyles": cursor.ParaStyleName,
                "CharacterStyles": cursor.CharStyleName,
                "PageStyles": cursor.PageStyleName,
                "NumberingStyles": cursor.NumberingStyleName,
            }.get(family, "")
        if document.supportsService("com.sun.star.sheet.SpreadsheetDocument"):
            return str(controller.getSelection().CellStyle)
        # Impress: the drawing style of the selected shape.
        selection = controller.getSelection()
        if selection is None:
            return ""
        if not selection.supportsService("com.sun.star.drawing.Shape"):
            # A collection of shapes: the first one speaks for the rest.
            count = getattr(selection, "getCount", None)
            get = getattr(selection, "getByIndex", None)
            if count is None or get is None or count() == 0:
                return ""
            selection = get(0)
        info = selection.getPropertySetInfo()
        if info.hasPropertyByName("Style"):
            return str(selection.getPropertyValue("Style"))
    except Exception:
        traceback.print_exc()
    return ""


def has_style(document, family, name):
    families = document.getStyleFamilies()
    return (bool(family) and bool(name)
            and families.hasByName(family)
            and families.getByName(family).hasByName(name))


def apply_style(controller, document, family, name):
    """Puts the style on the selection, as one undo step either way."""
    if document.supportsService("com.sun.star.sheet.SpreadsheetDocument"):
        # Calc reads and writes the cell style at the selection itself.
        undo = document.getUndoManager()
        undo.enterUndoContext("LibreGUI")
        try:
            controller.getSelection().CellStyle = name
        finally:
            undo.leaveUndoContext()
    else:
        # The command applies to whatever is selected and records its own
        # undo step.
        dispatch(controller, ".uno:StyleApply", Style=name, FamilyName=family)


def handle(controller, document, request):
    """One request of the GUI; the result is what it gets back."""
    result = {"Op": "styles"}
    try:
        what = request.get("What", "list")
        result["What"] = what
        if what == "list":
            families = families_of(document)
            family = request.get("Family") or (families[0] if families else "")
            used = bool(request.get("Used"))
            result.update(Families=list(families), Family=family, Used=used,
                          Current=current_of(controller, document, family),
                          Styles=styles_of(document, family, used))
        elif what == "apply":
            family = request.get("Family", "")
            name = request.get("Name", "")
            if not has_style(document, family, name):
                result["Error"] = "missing"
            else:
                apply_style(controller, document, family, name)
                result["Current"] = current_of(controller, document, family)
        elif what == "new":
            family = request.get("Family", "")
            name = request.get("Name", "").strip()
            families = document.getStyleFamilies()
            if not name or not family or not families.hasByName(family):
                result["Error"] = "failed"
            elif families.getByName(family).hasByName(name):
                result["Error"] = "exists"
            else:
                dispatch(controller, ".uno:StyleNewByExample", Param=name)
        elif what == "update":
            family = request.get("Family", "")
            name = current_of(controller, document, family)
            if not name:
                result["Error"] = "no-current"
            else:
                dispatch(controller, ".uno:StyleUpdateByExample", Param=name)
    except Exception:
        traceback.print_exc()
        result["Error"] = "failed"
    return result
