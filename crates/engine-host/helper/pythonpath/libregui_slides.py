# SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
# This file is part of LibreGUI. You may use it under the terms of the
# MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

# What UNO commands cannot do with slides. LibreOffice finds this module
# because it is in "pythonpath". Look before you reach: a method that fails
# may end the whole process, even inside "try".
import json
import os

import uno
import unohelper
from com.sun.star.animations.Timing import INDEFINITE
from com.sun.star.beans import NamedValue, PropertyValue
from com.sun.star.document import XUndoAction

TRANSITION = ("TransitionType", "TransitionSubtype", "TransitionDirection",
              "TransitionDuration", "TransitionFadeColor", "Change", "Duration")
FOOTER = ("IsFooterVisible", "FooterText", "IsPageNumberVisible",
          "IsDateTimeVisible", "IsDateTimeFixed", "DateTimeText")

# Effects as LibreOffice lists them: preset, transition type and subtype.
ENTRANCES = {
    "appear": ("ooo-entrance-appear", None),
    "fade": ("ooo-entrance-fade-in", (37, 101)),
    "wipe": ("ooo-entrance-wipe", (1, 1)),
}


def answer(file, values):
    """Written aside first, so that the reader never sees half of it."""
    with open(file + ".part", "w", encoding="utf-8") as out:
        json.dump(values, out)
    os.replace(file + ".part", file)


def mutation_answer(values, changed):
    """Report actual mutation separately from the normal undo context."""
    if "Result" in values:
        answer(values["Result"], {"Changed": bool(changed)})


def pages(controller, document, values):
    """The current slide, or every one with "All"."""
    if not values.get("All"):
        return [controller.CurrentPage]
    slides = document.DrawPages
    return [slides.getByIndex(i) for i in range(slides.Count)]


def notes_shape(page):
    notes = page.NotesPage
    for i in range(notes.Count):
        shape = notes.getByIndex(i)
        if shape.ShapeType.endswith("NotesShape"):
            return shape
    return None


def slide_info(page):
    result = {name: page.getPropertyValue(name)
              for name in TRANSITION + FOOTER + ("Layout", "Visible")}
    shape = notes_shape(page)
    result["Notes"] = shape.String if shape else ""
    fill = page.Background
    result["Background"] = (fill.FillColor if fill is not None
                            and fill.FillStyle.value == "SOLID" else -1)
    result["Effects"] = [describe(page, e) for e in effects(page)]
    return result


def ask_slide(context, controller, document, values):
    answer(values["File"], slide_info(controller.CurrentPage))


def ask_show(context, controller, document, values):
    """Slide properties and master names, in document order."""
    slides = document.DrawPages
    masters = document.MasterPages
    current = controller.CurrentPage
    answer(values["File"], {
        "Slides": [slide_info(slides.getByIndex(i)) for i in range(slides.Count)],
        "Masters": [masters.getByIndex(i).Name for i in range(masters.Count)],
        "CurrentMaster": (current.MasterPage.Name
                          if hasattr(current, "MasterPage") else ""),
    })


def outline_rows(page):
    rows = []
    for index in range(page.Count):
        shape = page.getByIndex(index)
        try:
            if not bool(shape.IsPresentationObject):
                continue
            kind = str(shape.ShapeType)
            paragraphs = shape.Text.createEnumeration()
        except BaseException:
            continue
        if kind.endswith("TitleTextShape"):
            class_name = "TITLE"
        elif kind.endswith("OutlinerShape"):
            class_name = "OUTLINE"
        elif kind.endswith("SubtitleShape") or kind.endswith("SubtitleTextShape"):
            class_name = "SUBTITLE"
        else:
            class_name = "TEXT"
        while paragraphs.hasMoreElements():
            paragraph = paragraphs.nextElement()
            try:
                text = paragraph.String
            except BaseException:
                continue
            if not text:
                continue
            try:
                level = max(0, min(8, int(paragraph.NumberingLevel)))
            except BaseException:
                level = 0
            rows.append({"Text": text, "Level": level,
                         "Class": class_name, "Shape": index})
    return rows


def ask_outline(context, controller, document, values):
    slides = document.DrawPages
    answer(values["File"], {"Slides": [
        {"Part": part, "Rows": outline_rows(slides.getByIndex(part))}
        for part in range(slides.Count)
    ]})


def ask_masters(context, controller, document, values):
    """Master names without confusing them with the normal slide parts."""
    masters = document.MasterPages
    current = controller.CurrentPage
    answer(values["File"], {
        "Masters": [masters.getByIndex(i).Name for i in range(masters.Count)],
        "Current": current.MasterPage.Name if hasattr(current, "MasterPage") else "",
    })


def set_slide(context, controller, document, values):
    """Transition and footer; only what is given changes."""
    for page in pages(controller, document, values):
        for name in TRANSITION + FOOTER:
            if name in values:
                page.setPropertyValue(name, values[name])


def set_background(context, controller, document, values):
    for page in pages(controller, document, values):
        if values["Color"] < 0:
            page.Background = None
            continue
        fill = document.createInstance("com.sun.star.drawing.Background")
        fill.FillStyle = uno.Enum("com.sun.star.drawing.FillStyle", "SOLID")
        fill.FillColor = values["Color"]
        page.Background = fill


def set_notes(context, controller, document, values):
    shape = notes_shape(controller.CurrentPage)
    if shape is not None:
        shape.String = values["Text"]


def picture(context, controller, document, values):
    """Writes slide "Slide", counted from 0, as PNG to "Url"."""
    slides = document.DrawPages
    ok = 0 <= values["Slide"] < slides.Count
    if ok:
        size = (PropertyValue(Name="PixelWidth", Value=values["Width"]),
                PropertyValue(Name="PixelHeight", Value=values["Height"]))
        export = context.ServiceManager.createInstanceWithContext(
            "com.sun.star.drawing.GraphicExportFilter", context)
        export.setSourceDocument(slides.getByIndex(values["Slide"]))
        ok = export.filter((
            PropertyValue(Name="MediaType", Value="image/png"),
            PropertyValue(Name="URL", Value=values["Url"]),
            PropertyValue(Name="FilterData", Value=uno.Any(
                "[]com.sun.star.beans.PropertyValue", size))))
    answer(values["File"], {"Ok": bool(ok)})


def children(node):
    result = []
    if not hasattr(node, "createEnumeration"):
        return result
    found = node.createEnumeration()
    while found.hasMoreElements():
        result.append(found.nextElement())
    return result


def user_data(node, name):
    for value in node.UserData or ():
        if value.Name == name:
            return value.Value
    return None


def main_sequence(page):
    for node in children(page.AnimationNode):
        if user_data(node, "node-type") == 4:
            return node
    return None


def effects(page):
    """Click, group and effect of every animation, in order."""
    sequence = main_sequence(page)
    if sequence is None:
        return []
    return [(click, group, effect) for click in children(sequence)
            for group in children(click) for effect in children(group)]


def describe(page, found):
    effect = found[2]
    parts = children(effect)
    target = parts[0].Target if parts else None
    place = -1
    for i in range(page.Count):
        if page.getByIndex(i) == target:
            place = i
    duration = 0.0
    for part in parts:
        if part.ImplementationName.endswith("TransitionFilter"):
            duration = part.Duration
            break
    position = target.Position if target is not None else None
    size = target.Size if target is not None else None
    return {"Preset": user_data(effect, "preset-id") or "",
            "Start": user_data(effect, "node-type") or 0,
            "Shape": place,
            "Name": target.Name if target is not None and hasattr(target, "Name") else "",
            "X": position.X if position is not None else 0,
            "Y": position.Y if position is not None else 0,
            "Width": size.Width if size is not None else 0,
            "Height": size.Height if size is not None else 0,
            "Duration": duration}


def duration_effect(context, controller, document, values):
    """Changes the duration of effect "Index", counted from 0."""
    found = effects(controller.CurrentPage)
    if not 0 <= values["Index"] < len(found):
        return
    for part in children(found[values["Index"]][2]):
        if hasattr(part, "Duration"):
            part.Duration = values["Duration"]


def animate(context, controller, document, values):
    """Adds an entrance on click to each selected object."""
    preset, transition = ENTRANCES[values["Effect"]]
    chosen = controller.getSelection()
    if chosen is None or not hasattr(chosen, "Count"):
        return
    page = controller.CurrentPage

    def node(kind, **properties):
        made = context.ServiceManager.createInstanceWithContext(
            "com.sun.star.animations." + kind, context)
        for name, value in properties.items():
            setattr(made, name, value)
        return made

    def short(name, value):
        return NamedValue(name, uno.Any("short", value))

    sequence = main_sequence(page)
    if sequence is None:
        sequence = node("SequenceTimeContainer",
                        UserData=(short("node-type", 4),))
        page.AnimationNode.appendChild(sequence)
    for i in range(chosen.Count):
        shape = chosen.getByIndex(i)
        click = node("ParallelTimeContainer", Begin=INDEFINITE, Fill=2)
        group = node("ParallelTimeContainer", Begin=0.0, Fill=2)
        effect = node("ParallelTimeContainer", Begin=0.0, Fill=2, UserData=(
            short("node-type", 1), short("preset-class", 1),
            NamedValue("preset-id", preset),
            NamedValue("group-id", uno.Any("long", 0))))
        effect.appendChild(node(
            "AnimateSet", Target=shape, AttributeName="Visibility", To=True,
            Begin=0.0, Duration=0.001, Fill=2))
        if transition is not None:
            effect.appendChild(node(
                "TransitionFilter", Target=shape, Transition=transition[0],
                Subtype=transition[1], Mode=True, Begin=0.0,
                Duration=values.get("Duration", 0.5)))
        group.appendChild(effect)
        click.appendChild(group)
        sequence.appendChild(click)


def remove_effect(context, controller, document, values):
    """Removes effect "Index", counted from 0."""
    found = effects(controller.CurrentPage)
    if not 0 <= values["Index"] < len(found):
        return
    click, group, effect = found[values["Index"]]
    group.removeChild(effect)
    if not children(group):
        click.removeChild(group)
    if not children(click):
        main_sequence(controller.CurrentPage).removeChild(click)


def remove_selected_effects(context, controller, document, values):
    """Removes effects whose target is in the current object selection."""
    chosen = controller.getSelection()
    if chosen is None or not hasattr(chosen, "Count"):
        return
    selected = [chosen.getByIndex(i) for i in range(chosen.Count)]
    found = effects(controller.CurrentPage)
    for index in range(len(found) - 1, -1, -1):
        parts = children(found[index][2])
        target = parts[0].Target if parts else None
        if target is not None and any(target == shape for shape in selected):
            remove_effect(context, controller, document, {"Index": index})


def order_effect(context, controller, document, values):
    """Moves the click of effect "Index" one step earlier or later."""
    page = controller.CurrentPage
    found = effects(page)
    if not 0 <= values["Index"] < len(found):
        return
    sequence = main_sequence(page)
    clicks = children(sequence)
    place = clicks.index(found[values["Index"]][0])
    other = place + (-1 if values["Earlier"] else 1)
    if not 0 <= other < len(clicks):
        return
    click = clicks[place]
    neighbour = clicks[other]
    sequence.removeChild(click)
    if values["Earlier"]:
        sequence.insertBefore(click, neighbour)
    else:
        sequence.insertAfter(click, neighbour)


# Object formatting is kept as UNO values, not JSON: enums and structs must
# retain their types. Geometry, names, text and identity are deliberately not
# in this allowlist.
FORMAT_PROPERTIES = (
    "FillStyle", "FillColor", "FillTransparence", "FillGradient",
    "FillHatch", "FillBitmap", "FillBitmapURL", "FillBitmapMode",
    "LineStyle", "LineColor", "LineWidth", "LineTransparence",
    "LineStart", "LineEnd", "LineStartWidth", "LineEndWidth",
    "LineJoint", "LineCap", "Shadow",
    "CharFontName", "CharHeight", "CharWeight", "CharPosture",
    "CharUnderline", "CharStrikeout", "CharColor", "CharBackColor",
    "CharEscapement", "CharCaseMap", "ParaAdjust", "ParaLeftMargin",
    "ParaRightMargin", "ParaFirstLineIndent", "ParaTopMargin",
    "ParaBottomMargin", "ParaLineSpacing",
)
copied_format = None


def selected_shapes(controller):
    """Return a single shape or every member of a ShapeCollection."""
    chosen = controller.getSelection()
    if chosen is None:
        return []
    if hasattr(chosen, "Count") and hasattr(chosen, "getByIndex"):
        shapes = [chosen.getByIndex(i) for i in range(chosen.Count)]
    else:
        shapes = [chosen]
    return [shape for shape in shapes
            if hasattr(shape, "getPropertySetInfo") and hasattr(shape, "ShapeType")]


object_id_document = None
object_id_shapes = []


def object_id(document, shape):
    """Session-scoped opaque identity based on UNO equality, never geometry."""
    global object_id_document, object_id_shapes
    if object_id_document != document:
        object_id_document = document
        object_id_shapes = []
    for known, identifier in object_id_shapes:
        if known == shape:
            return identifier
    identifier = "object-" + str(len(object_id_shapes) + 1)
    object_id_shapes.append((shape, identifier))
    return identifier


def object_rows(controller, document):
    page = controller.CurrentPage
    selected = selected_shapes(controller)
    rows = []
    for index in range(page.Count):
        shape = page.getByIndex(index)
        try:
            name = shape.Name
        except BaseException:
            name = ""
        if not name:
            try:
                name = shape.ShapeType
            except BaseException:
                name = "Object"
        try:
            visible = bool(shape.Visible)
        except BaseException:
            visible = True
        rows.append({
            "Id": object_id(document, shape),
            "Name": name,
            "Selected": any(shape == chosen for chosen in selected),
            "Visible": visible,
            "ZOrder": index,
            "Depth": 0,
        })
    return rows


def ask_objects(context, controller, document, values):
    answer(values["File"], {"Objects": object_rows(controller, document)})


def resolve_object(controller, document, values):
    wanted = values.get("Id", "")
    page = controller.CurrentPage
    for index in range(page.Count):
        shape = page.getByIndex(index)
        if object_id(document, shape) == wanted:
            return shape
    return None


def select_object(context, controller, document, values):
    shape = resolve_object(controller, document, values)
    if shape is not None:
        controller.select(shape)


HIDDEN_LAYER_PREFIX = "LibreGUIHidden:"
# Documents saved before the project was renamed carry this spelling.
HIDDEN_LAYER_PREFIXES = (HIDDEN_LAYER_PREFIX, "LibreGui" + "Hidden:")


def layer(layers, name, visible=None, printable=None):
    """Find or create a layer, optionally setting its output flags."""
    try:
        found = layers.getByName(name)
    except BaseException:
        found = layers.insertNewByIndex(layers.Count)
        found.Name = name
    if visible is not None:
        found.IsVisible = visible
    if printable is not None:
        found.IsPrintable = printable
    return found


def set_object_visibility(context, controller, document, values):
    shape = resolve_object(controller, document, values)
    if shape is not None:
        visible = bool(values["Visible"])
        # Visible alone only controls screen output; a hidden PowerPoint object
        # must stay hidden in print, export, and slide show as well.
        shape.Visible = visible
        shape.Printable = visible
        try:
            presentation = bool(shape.IsPresentationObject)
        except BaseException:
            presentation = False
        if presentation:
            # LOK paints presentation placeholder text even when Visible is
            # false. A hidden layer is respected by tile paint and export.
            # Encode the original layer and its flags in our layer's name so
            # showing the object still works after save and reopen.
            layers = document.LayerManager
            current = shape.LayerName
            if visible and current.startswith(HIDDEN_LAYER_PREFIXES):
                saved = current.split(":", 1)[1]
                flags, original = saved.split(":", 1)
                target = layer(layers, original, flags[0] == "1", flags[1] == "1")
                layers.attachShapeToLayer(shape, target)
            elif not visible and not current.startswith(HIDDEN_LAYER_PREFIXES):
                original = layer(layers, current)
                flags = ("1" if original.IsVisible else "0") + (
                    "1" if original.IsPrintable else "0")
                hidden = layer(layers, HIDDEN_LAYER_PREFIX + flags + ":" + current,
                               False, False)
                layers.attachShapeToLayer(shape, hidden)
            # Layer visibility is cached by the LOK view. Reassigning the same
            # page refreshes that cache without changing the user's slide.
            controller.setCurrentPage(controller.CurrentPage)


def select_last_shape(context, controller, document, values):
    """Select the topmost last shape without hit-testing its visible fill."""
    page = controller.CurrentPage
    if page.Count:
        controller.select(page.getByIndex(page.Count - 1))


MATH_CLSID = "078B7ABA-54FC-457F-8551-6147E776A997"
MATH_SERVICE = "com.sun.star.formula.FormulaProperties"


def math_model(shape):
    """Return the StarMath model, including legacy Math class IDs."""
    try:
        model = shape.Model
        if model is None or not model.supportsService(MATH_SERVICE):
            return None
        return model
    except BaseException:
        return None


def sync_formula_frame(model, shape):
    """Match Math's natural Twip visual area without non-uniform scaling."""
    if model.getMapUnit(1) != 9:  # com.sun.star.embed.EmbedMapUnits.TWIP
        raise RuntimeError("LibreOffice Math uses an unsupported visual map unit")
    accepted = model.getVisualAreaSize(1)  # com.sun.star.embed.Aspects.MSOLE_CONTENT
    frame = uno.createUnoStruct("com.sun.star.awt.Size")
    frame.Width = round(accepted.Width * 2540 / 1440)
    frame.Height = round(accepted.Height * 2540 / 1440)
    shape.Size = frame


def formula_size(dimensions):
    size = uno.createUnoStruct("com.sun.star.awt.Size")
    size.Width, size.Height = dimensions
    return size


def formula_point(coordinates):
    point = uno.createUnoStruct("com.sun.star.awt.Point")
    point.X, point.Y = coordinates
    return point


def formula_geometry(shape):
    size = shape.Size
    point = shape.Position
    return (size.Width, size.Height), (point.X, point.Y)


def write_formula(model, shape, source):
    model.Formula = source
    if model.Formula != source:
        raise RuntimeError("LibreOffice Math rejected the formula source")
    sync_formula_frame(model, shape)


def create_formula(controller, document, page, source, point, size):
    """Create Math on `page`, adding the shape before assigning its CLSID."""
    shape = document.createInstance("com.sun.star.drawing.OLE2Shape")
    page.add(shape)
    try:
        shape.Size = formula_size(size)
        shape.Position = formula_point(point)
        shape.CLSID = MATH_CLSID
        model = math_model(shape)
        if model is None:
            raise RuntimeError("LibreOffice Math model is unavailable")
        write_formula(model, shape, source)
        shape.Position = formula_point(point)
        controller.select(shape)
        return shape, model
    except BaseException:
        try:
            page.remove(shape)
        except BaseException:
            pass
        raise


class FormulaInsertUndo(unohelper.Base, XUndoAction):
    """One insertion step; never retain an off-page shape after undo."""

    def __init__(self, controller, document, page, shape, source, point, size):
        self.Title = "LibreGUI"
        self.controller = controller
        self.document = document
        self.page = page
        self.shape = shape
        self.source = source
        self.point = point
        self.size = size

    def undo(self):
        if self.shape is None:
            return
        manager = self.document.getUndoManager()
        manager.lock()
        try:
            self.controller.setCurrentPage(self.page)
            self.page.remove(self.shape)
            self.shape = None
        finally:
            manager.unlock()
        self.document.setModified(True)

    def redo(self):
        manager = self.document.getUndoManager()
        manager.lock()
        try:
            self.controller.setCurrentPage(self.page)
            self.shape, _ = create_formula(
                self.controller, self.document, self.page,
                self.source, self.point, self.size)
        finally:
            manager.unlock()
        self.document.setModified(True)


class FormulaEditUndo(unohelper.Base, XUndoAction):
    """Restore both StarMath source and its natural frame in one step."""

    def __init__(self, controller, document, page, shape,
                 old_source, new_source, old_size, new_size, point):
        self.Title = "LibreGUI"
        self.controller = controller
        self.document = document
        self.page = page
        self.shape = shape
        self.old_source = old_source
        self.new_source = new_source
        self.old_size = old_size
        self.new_size = new_size
        self.point = point

    def apply(self, source, size):
        model = math_model(self.shape)
        if model is None:
            raise RuntimeError("the formula object no longer exists")
        manager = self.document.getUndoManager()
        manager.lock()
        try:
            self.controller.setCurrentPage(self.page)
            write_formula(model, self.shape, source)
            self.shape.Size = formula_size(size)
            self.shape.Position = formula_point(self.point)
            self.controller.select(self.shape)
        finally:
            manager.unlock()
        self.document.setModified(True)

    def undo(self):
        self.apply(self.old_source, self.old_size)

    def redo(self):
        self.apply(self.new_source, self.new_size)


def insert_formula(context, controller, document, values):
    """Insert a real embedded StarMath object and one explicit undo action."""
    page = controller.CurrentPage
    source = values.get("Formula", "")
    point = (values.get("X", 5000), values.get("Y", 5000))
    size = (values.get("Width", 8000), values.get("Height", 3000))
    manager = document.getUndoManager()
    manager.lock()
    try:
        shape, model = create_formula(
            controller, document, page, source, point, size)
    finally:
        manager.unlock()
    manager.addUndoAction(FormulaInsertUndo(
        controller, document, page, shape, source, point, size))
    document.setModified(True)
    if "Result" in values:
        answer(values["Result"], {
            "Id": object_id(document, shape),
            "Formula": model.Formula,
            "CLSID": str(shape.CLSID),
        })


def set_formula(context, controller, document, values):
    shape = resolve_object(controller, document, values)
    model = math_model(shape) if shape is not None else None
    if model is None:
        raise RuntimeError("the selected object is not a LibreOffice Math formula")
    source = values.get("Formula", "")
    old_source = model.Formula
    old_size, point = formula_geometry(shape)
    manager = document.getUndoManager()
    manager.lock()
    try:
        try:
            write_formula(model, shape, source)
            shape.Position = formula_point(point)
            new_size, _ = formula_geometry(shape)
        except BaseException:
            write_formula(model, shape, old_source)
            shape.Size = formula_size(old_size)
            shape.Position = formula_point(point)
            raise
    finally:
        manager.unlock()
    manager.addUndoAction(FormulaEditUndo(
        controller, document, controller.CurrentPage, shape,
        old_source, source, old_size, new_size, point))
    document.setModified(True)
    if "Result" in values:
        answer(values["Result"], {
            "Id": object_id(document, shape),
            "Formula": model.Formula,
            "CLSID": str(shape.CLSID),
        })


def ask_formula(context, controller, document, values):
    if values.get("Id"):
        shape = resolve_object(controller, document, values)
    else:
        chosen = selected_shapes(controller)
        shape = chosen[0] if len(chosen) == 1 else None
    model = math_model(shape) if shape is not None else None
    result = {
        "Found": model is not None,
        "Id": object_id(document, shape) if model is not None else "",
        "Formula": model.Formula if model is not None else "",
        "CLSID": str(shape.CLSID) if model is not None else "",
        "ShapeType": str(shape.ShapeType) if shape is not None else "",
    }
    answer(values["File"], result)


ungrouped = None


def dispatch(context, controller, name):
    """Run an established UNO command through the current document frame."""
    helper = context.ServiceManager.createInstanceWithContext(
        "com.sun.star.frame.DispatchHelper", context)
    helper.executeDispatch(controller.getFrame(), name, "", 0, ())


def group_members(shape):
    """Direct members of a GroupShape, or None for every other shape."""
    if not shape.supportsService("com.sun.star.drawing.GroupShape"):
        return None
    if not hasattr(shape, "Count") or not hasattr(shape, "getByIndex"):
        return None
    return [shape.getByIndex(i) for i in range(shape.Count)]


def same_members(group, shapes):
    members = group_members(group)
    return members is not None and len(members) == len(shapes) and all(
        any(member == shape for shape in shapes) for member in members)


def ungroup(context, controller, document, values):
    """Ungroup one verified group and remember its direct members."""
    global ungrouped
    ungrouped = None
    chosen = selected_shapes(controller)
    if len(chosen) != 1:
        return
    group = chosen[0]
    shapes = group_members(group)
    if not shapes:
        return
    page = controller.CurrentPage
    snapshot = {"document": document, "page": page, "shapes": shapes}
    dispatch(context, controller, ".uno:FormatUngroup")
    current = [page.getByIndex(i) for i in range(page.Count)]
    if any(group == present for present in current):
        return
    if all(any(shape == present for present in current) for shape in shapes):
        ungrouped = snapshot


def regroup(context, controller, document, values):
    """Restore the remembered members and report whether the group is exact."""
    global ungrouped
    snapshot = ungrouped
    if snapshot is None:
        return
    page = controller.CurrentPage
    if snapshot["document"] != document or snapshot["page"] != page:
        ungrouped = None
        return
    current = [page.getByIndex(i) for i in range(page.Count)]
    shapes = snapshot["shapes"]
    if not all(any(shape == present for present in current) for shape in shapes):
        ungrouped = None
        return
    collection = context.ServiceManager.createInstanceWithContext(
        "com.sun.star.drawing.ShapeCollection", context)
    for shape in shapes:
        collection.add(shape)
    controller.select(collection)
    dispatch(context, controller, ".uno:FormatGroup")
    restored = selected_shapes(controller)
    # Consume the snapshot after the dispatch, whether the postcondition holds
    # or not; a failed restore must not leave stale UNO references behind.
    ungrouped = None
    return len(restored) == 1 and same_members(restored[0], shapes)


def writable(shape, name):
    try:
        info = shape.getPropertySetInfo().getPropertyByName(name)
        # com.sun.star.beans.PropertyAttribute.READONLY is bit zero.
        return not (info.Attributes & 1)
    except BaseException:
        return False


def copy_object_format(context, controller, document, values):
    """Remember the first selected shape's format in this document only."""
    global copied_format
    copied_format = None
    chosen = selected_shapes(controller)
    if not chosen:
        return
    source = chosen[0]
    snapshot = []
    for name in FORMAT_PROPERTIES:
        if not writable(source, name):
            continue
        try:
            snapshot.append((name, source.getPropertyValue(name)))
        except BaseException:
            # A property can be listed but unavailable for this shape kind.
            continue
    copied_format = {"document": document, "values": snapshot}


def paste_object_format(context, controller, document, values):
    """Apply the snapshot without replacing target content or geometry."""
    snapshot = copied_format
    if snapshot is None or snapshot["document"] != document:
        mutation_answer(values, False)
        return
    targets = selected_shapes(controller)
    if not targets:
        mutation_answer(values, False)
        return
    # Preflight the complete common set and every old value before changing
    # any target. A property can be writable yet still reject a particular
    # value; roll back every attempted write if that happens late.
    applicable = [(name, value) for name, value in snapshot["values"]
                  if all(writable(target, name) for target in targets)]
    original = []
    try:
        for target in targets:
            for name, value in applicable:
                original.append((target, name, value,
                                 target.getPropertyValue(name)))
    except BaseException:
        mutation_answer(values, False)
        return
    attempted = []
    try:
        for target, name, value, old in original:
            attempted.append((target, name, old))
            target.setPropertyValue(name, value)
    except BaseException:
        restored = True
        for target, name, old in reversed(attempted):
            try:
                if target.getPropertyValue(name) != old:
                    target.setPropertyValue(name, old)
            except BaseException:
                # A failed rollback can leave a partial format behind. The
                # app must therefore treat the document as possibly dirty.
                restored = False
        mutation_answer(values, not restored)
        return
    mutation_answer(values, bool(applicable))


# Detached click branches and their source shapes. Keeping UNO nodes rather
# than preset names preserves timing, triggers, user data and every child.
copied_animation = None


def animation_targets(node):
    """Every shape targeted by this node or one of its descendants."""
    result = []
    try:
        target = node.Target
        if target is not None:
            result.append(target)
    except BaseException:
        pass
    for child in children(node):
        result.extend(animation_targets(child))
    return result


def prune_animation(original, clone, sources, depth=0):
    """Keep complete effects whose targets all belong to the copied shapes."""
    if depth == 2:
        targets = animation_targets(original)
        return bool(targets) and all(
            any(target == source for source in sources) for target in targets)
    for original_child, clone_child in zip(children(original), children(clone)):
        if not prune_animation(original_child, clone_child, sources, depth + 1):
            clone.removeChild(clone_child)
    return bool(children(clone))


def copy_animation(context, controller, document, values):
    """Remember complete effects of the selected shapes in this document."""
    global copied_animation
    copied_animation = None
    sources = selected_shapes(controller)
    sequence = main_sequence(controller.CurrentPage)
    if not sources or sequence is None:
        return
    clicks = []
    for click in children(sequence):
        clone = click.createClone()
        if prune_animation(click, clone, sources):
            clicks.append(clone)
    if clicks:
        copied_animation = {
            "document": document,
            "sources": sources,
            "clicks": clicks,
        }


def remap_animation_targets(node, mapping):
    """Replace every descendant Target using (old shape, new shape) pairs."""
    try:
        target = node.Target
    except BaseException:
        # Containers have no Target property.
        target = None
    if target is not None:
        for old, new in mapping:
            if target == old:
                # Assignment errors and silent no-ops must reach preflight.
                node.Target = new
                if node.Target != new:
                    raise RuntimeError("animation Target did not change")
                break
        else:
            raise RuntimeError("animation Target has no paste mapping")
    for child in children(node):
        remap_animation_targets(child, mapping)


def paste_animation(context, controller, document, values):
    """Paste copied effects with an unambiguous source/target assignment."""
    snapshot = copied_animation
    if snapshot is None or snapshot["document"] != document:
        mutation_answer(values, False)
        return
    sources = snapshot["sources"]
    targets = selected_shapes(controller)
    if not targets:
        mutation_answer(values, False)
        return
    if len(sources) == 1:
        # One source can supply the same complete effect to many targets.
        jobs = [[(sources[0], target)] for target in targets]
    elif len(sources) == len(targets):
        # Equal counts map in selection order; all other cardinalities would
        # be ambiguous and are deliberately left unchanged.
        jobs = [list(zip(sources, targets))]
    else:
        mutation_answer(values, False)
        return

    # Clone and remap everything before touching the document. In particular,
    # a read-only Target or a broken branch cannot leave a partial paste.
    prepared = []
    try:
        for mapping in jobs:
            for click in snapshot["clicks"]:
                clone = click.createClone()
                remap_animation_targets(clone, mapping)
                prepared.append(clone)
    except BaseException:
        mutation_answer(values, False)
        return

    page = controller.CurrentPage
    sequence = main_sequence(page)
    created = sequence is None
    if created:
        sequence = context.ServiceManager.createInstanceWithContext(
            "com.sun.star.animations.SequenceTimeContainer", context)
        sequence.UserData = (NamedValue(
            "node-type", uno.Any("short", 4)),)
    appended = []
    try:
        if created:
            page.AnimationNode.appendChild(sequence)
        for clone in prepared:
            sequence.appendChild(clone)
            appended.append(clone)
    except BaseException:
        for clone in reversed(appended):
            sequence.removeChild(clone)
        if created:
            page.AnimationNode.removeChild(sequence)
        mutation_answer(values, False)
        return
    mutation_answer(values, bool(appended))


SLIDES = {
    "ask-slide": ask_slide,
    "ask-show": ask_show,
    "ask-masters": ask_masters,
    "ask-outline": ask_outline,
    "ask-objects": ask_objects,
    "select-object": select_object,
    "set-object-visibility": set_object_visibility,
    "insert-formula": insert_formula,
    "set-formula": set_formula,
    "ask-formula": ask_formula,
    "set-slide": set_slide,
    "slide-background": set_background,
    "slide-notes": set_notes,
    "slide-picture": picture,
    "animate": animate,
    "remove-effect": remove_effect,
    "remove-selected-effects": remove_selected_effects,
    "order-effect": order_effect,
    "duration-effect": duration_effect,
    "copyformat": copy_object_format,
    "pasteformat": paste_object_format,
    "select-last-shape": select_last_shape,
    "ungroup": ungroup,
    "regroup": regroup,
    "copyanimation": copy_animation,
    "pasteanimation": paste_animation,
}
