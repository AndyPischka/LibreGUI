# SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
# This file is part of LibreGUI. You may use it under the terms of the
# MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

import traceback

import uno
import unohelper
from com.sun.star.awt import XActionListener, XItemListener, XTextListener
from com.sun.star.awt.PosSize import POSSIZE
from com.sun.star.lang import XServiceInfo
from com.sun.star.ui import (
    XSidebarPanel,
    XToolPanel,
    XUIElement,
    XUIElementFactory,
)

NAME = "org.libregui.test.PanelFactory"
SERVICES = ("com.sun.star.ui.UIElementFactory",)
WIDTH = 240
HEIGHT = 220


def add_control(context, container, name, kind, x, y, width, height, **properties):
    service_manager = context.ServiceManager
    model = service_manager.createInstanceWithContext(
        "com.sun.star.awt.UnoControl" + kind + "Model", context)
    for property_name, value in properties.items():
        setattr(model, property_name, value)
    control = service_manager.createInstanceWithContext(
        "com.sun.star.awt.UnoControl" + kind, context)
    control.setModel(model)
    container.addControl(name, control)
    control.setPosSize(x, y, width, height, POSSIZE)
    return control, model


class Listener(unohelper.Base, XActionListener, XItemListener, XTextListener):
    def __init__(self, callback):
        self.callback = callback

    def actionPerformed(self, event):
        try:
            self.callback(event)
        except BaseException:
            traceback.print_exc()

    def itemStateChanged(self, event):
        try:
            self.callback(event)
        except BaseException:
            traceback.print_exc()

    def textChanged(self, event):
        try:
            self.callback(event)
        except BaseException:
            traceback.print_exc()

    def disposing(self, event):
        try:
            self.callback = None
        except BaseException:
            traceback.print_exc()


class Panel(unohelper.Base, XUIElement, XToolPanel, XSidebarPanel):
    def __init__(self, context, frame, parent, sidebar):
        self.context = context
        self.frame = frame
        self.sidebar = sidebar
        self.listeners = []
        self.count = 0
        service_manager = context.ServiceManager
        self.container = service_manager.createInstanceWithContext(
            "com.sun.star.awt.UnoControlContainer", context)
        self.container.setModel(service_manager.createInstanceWithContext(
            "com.sun.star.awt.UnoControlContainerModel", context))
        toolkit = service_manager.createInstanceWithContext(
            "com.sun.star.awt.Toolkit", context)
        self.container.createPeer(toolkit, parent)
        self.container.setPosSize(0, 0, WIDTH, HEIGHT, POSSIZE)

        self.count_label, self.count_label_model = add_control(
            context, self.container, "CountLabel", "FixedText",
            0, 0, WIDTH, 20, Label="Count: 0")
        self.count_button, self.count_button_model = add_control(
            context, self.container, "CountButton", "Button",
            0, 24, WIDTH, 26, Label="Count")
        self.checkbox, self.checkbox_model = add_control(
            context, self.container, "EnabledCheckBox", "CheckBox",
            0, 54, WIDTH, 22, Label="Enabled", State=1)
        self.edit, self.edit_model = add_control(
            context, self.container, "Edit", "Edit",
            0, 80, WIDTH, 24, Text="")
        self.echo, self.echo_model = add_control(
            context, self.container, "Echo", "FixedText",
            0, 108, WIDTH, 20, Label="")
        self.listbox, self.listbox_model = add_control(
            context, self.container, "ListBox", "ListBox",
            0, 132, WIDTH, 24, Dropdown=True,
            StringItemList=("One", "Two", "Three"))
        self.listbox.selectItem("One", True)
        self.selection, self.selection_model = add_control(
            context, self.container, "Selection", "FixedText",
            0, 160, WIDTH, 20, Label="Selected: One")
        self.dialog_button, self.dialog_button_model = add_control(
            context, self.container, "DialogButton", "Button",
            0, 184, WIDTH, 26, Label="Dialog")

        self.listen(self.count_button, "addActionListener", self.count_clicked)
        self.listen(self.checkbox, "addItemListener", self.enabled_changed)
        self.listen(self.edit, "addTextListener", self.text_changed)
        self.listen(self.listbox, "addItemListener", self.selection_changed)
        self.listen(self.dialog_button, "addActionListener", self.open_dialog)

    def listen(self, control, method, callback):
        listener = Listener(callback)
        self.listeners.append(listener)
        getattr(control, method)(listener)

    def count_clicked(self, event):
        self.count += 1
        self.count_label_model.Label = "Count: %d" % self.count

    def enabled_changed(self, event):
        self.count_button_model.Enabled = self.checkbox_model.State == 1

    def text_changed(self, event):
        self.echo_model.Label = event.Source.Text

    def selection_changed(self, event):
        self.selection_model.Label = "Selected: " + self.listbox.getSelectedItem()

    def open_dialog(self, event):
        service_manager = self.context.ServiceManager
        dialog_model = service_manager.createInstanceWithContext(
            "com.sun.star.awt.UnoControlDialogModel", self.context)
        dialog_model.PositionX = 100
        dialog_model.PositionY = 100
        dialog_model.Width = 190
        dialog_model.Height = 65
        dialog_model.Title = "Test dialog"
        dialog = service_manager.createInstanceWithContext(
            "com.sun.star.awt.UnoControlDialog", self.context)
        dialog.setModel(dialog_model)
        toolkit = service_manager.createInstanceWithContext(
            "com.sun.star.awt.Toolkit", self.context)
        # As extensions do it: the dialog belongs to the window of the document.
        dialog.createPeer(toolkit, self.frame.getContainerWindow())

        def place(name, kind, x, y, width, **properties):
            model = dialog_model.createInstance(
                "com.sun.star.awt.UnoControl" + kind + "Model")
            model.PositionX, model.PositionY = x, y
            model.Width, model.Height = width, 14
            for key, value in properties.items():
                setattr(model, key, value)
            dialog_model.insertByName(name, model)
            return dialog.getControl(name)

        place("NameLabel", "FixedText", 10, 12, 40, Label="Name:")
        name_edit = place("NameEdit", "Edit", 55, 10, 120)
        ok_button = place("OK", "Button", 10, 40, 60, Label="OK")
        cancel_button = place("Cancel", "Button", 80, 40, 60, Label="Cancel")
        def accepted(action_event):
            self.count_label_model.Label = "Hello " + name_edit.Text
            dialog.endExecute()

        def cancelled(action_event):
            dialog.endExecute()

        ok_listener = Listener(accepted)
        cancel_listener = Listener(cancelled)
        ok_button.addActionListener(ok_listener)
        cancel_button.addActionListener(cancel_listener)
        try:
            dialog.execute()
        finally:
            dialog.dispose()

    def getRealInterface(self):
        try:
            return self.container
        except BaseException:
            traceback.print_exc()
            return None

    def getWindow(self):
        try:
            return self.container
        except BaseException:
            traceback.print_exc()
            return None

    def getHeightForWidth(self, width):
        try:
            return HEIGHT
        except BaseException:
            traceback.print_exc()
            return 0

    def disposing(self, event):
        try:
            self.listeners = []
        except BaseException:
            traceback.print_exc()


class PanelFactory(unohelper.Base, XUIElementFactory, XServiceInfo):
    def __init__(self, context):
        self.context = context

    def createUIElement(self, name, arguments):
        try:
            values = {argument.Name: argument.Value for argument in arguments}
            parent = values.get("ParentWindow")
            if parent is None:
                return None
            return Panel(self.context, values.get("Frame"), parent,
                         values.get("Sidebar"))
        except BaseException:
            traceback.print_exc()
            return None

    def getImplementationName(self):
        return NAME

    def supportsService(self, service):
        return service in SERVICES

    def getSupportedServiceNames(self):
        return SERVICES


g_ImplementationHelper = unohelper.ImplementationHelper()
try:
    g_ImplementationHelper.addImplementation(PanelFactory, NAME, SERVICES)
except BaseException:
    traceback.print_exc()
