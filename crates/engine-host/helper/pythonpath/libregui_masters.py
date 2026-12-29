# SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
# This file is part of LibreGUI. You may use it under the terms of the
# MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

# The master pages of the Master Slides deck: their names, the one of the
# current slide, and applying one to the selected slides. Look before you
# reach: a method that fails may end the whole process, even inside "try".

import traceback

import unohelper
from com.sun.star.document import XUndoAction


class Assigned(unohelper.Base, XUndoAction):
    """Takes the assignment of a master page back, and does it again."""

    Title = "LibreGUI"

    def __init__(self, changes, master):
        self.changes = changes
        self.master = master

    def undo(self):
        for page, before in self.changes:
            page.MasterPage = before

    def redo(self):
        for page, _ in self.changes:
            page.MasterPage = self.master


def masters_of(document):
    """The master pages of the presentation, in the order of the document."""
    masters = document.MasterPages
    return [masters.getByIndex(i) for i in range(masters.Count)]


def current_master(controller):
    """The name of the master page of the current slide, or "" when none."""
    page = controller.CurrentPage
    if hasattr(page, "MasterPage") and page.MasterPage is not None:
        return str(page.MasterPage.Name)
    return ""


def selected_pages(controller, document, parts):
    """The slides to change. The GUI knows which are selected; LibreOffice's
    own selection only holds shapes."""
    slides = document.DrawPages
    chosen = [slides.getByIndex(part) for part in parts
              if 0 <= part < slides.Count]
    return chosen or [controller.CurrentPage]


def handle(controller, document, request):
    """One request of the GUI; the result is what it gets back."""
    result = {"Op": "masters"}
    try:
        what = request.get("What", "list")
        result["What"] = what
        if what == "apply":
            name = request.get("Name", "")
            master = next((m for m in masters_of(document)
                           if m.Name == name), None)
            if master is None:
                result["Error"] = "missing"
            else:
                pages = selected_pages(
                    controller, document, request.get("Slides", []))
                # The sidebar dispatch runs outside an undo context, so the
                # change opens one of its own: one step for all slides.
                undo = document.getUndoManager()
                undo.enterUndoContext("LibreGUI")
                try:
                    changes = [(page, page.MasterPage) for page in pages
                               if page.MasterPage != master]
                    for page, _ in changes:
                        page.MasterPage = master
                    if changes:
                        # An assignment through UNO records no undo itself.
                        undo.addUndoAction(Assigned(changes, master))
                finally:
                    undo.leaveUndoContext()
                result["Current"] = current_master(controller)
        else:
            result["Masters"] = [m.Name for m in masters_of(document)]
            result["Current"] = current_master(controller)
    except BaseException:
        traceback.print_exc()
        result["Error"] = "failed"
    return result
