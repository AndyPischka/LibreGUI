# SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
# This file is part of LibreGUI. You may use it under the terms of the
# MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

# A dialog that a panel of an extension has opened. Nobody sees its window and
# its buttons cannot be pressed from here, so it is closed and the GUI says so.
# It must not stay open: LibreOffice would wait for it.


def close_open(context):
    """Closes every dialog that is up; the title of the last one, or None."""
    toolkit = context.ServiceManager.createInstanceWithContext(
        "com.sun.star.awt.Toolkit", context)
    title = None
    for number in reversed(range(toolkit.getTopWindowCount())):
        window = toolkit.getTopWindow(number)
        # Only dialogs can end; asking otherwise would raise.
        if window is None or "endExecute" not in dir(window):
            continue
        if window.isVisible():
            title = window.getProperty("Text")
            window.endExecute()
    return title
