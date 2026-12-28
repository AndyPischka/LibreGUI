# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Creates the empty presentation, 16:9. Run with LibreOffice's own Python:
# python make_impress_template.py <program directory> <target.fodp>
import sys, time, subprocess, uno, tempfile, pathlib
from com.sun.star.beans import PropertyValue
program, target = sys.argv[1], pathlib.Path(sys.argv[2]).resolve()
profile = pathlib.Path(tempfile.mkdtemp()).as_uri()
pipe = "libreguitemplate"
office = subprocess.Popen([program + "/soffice.exe" if sys.platform == "win32" else program + "/soffice", "--headless", "--norestore", f"--accept=pipe,name={pipe};urp;", f"-env:UserInstallation={profile}"])
local = uno.getComponentContext()
resolver = local.ServiceManager.createInstanceWithContext("com.sun.star.bridge.UnoUrlResolver", local)
for _ in range(240):
    try:
        context = resolver.resolve(f"uno:pipe,name={pipe};urp;StarOffice.ComponentContext"); break
    except Exception: time.sleep(0.25)
desktop = context.ServiceManager.createInstanceWithContext("com.sun.star.frame.Desktop", context)
document = desktop.loadComponentFromURL("private:factory/simpress", "_blank", 0, (PropertyValue(Name="Hidden", Value=True),))
W, H = 33867, 19050
master = document.MasterPages.getByIndex(0)
page = document.DrawPages.getByIndex(0)
for p in (master, page):
    p.Width, p.Height = W, H
def place(shape, x, y, w, h):
    size = uno.createUnoStruct("com.sun.star.awt.Size", w, h); pos = uno.createUnoStruct("com.sun.star.awt.Point", x, y)
    shape.setSize(size); shape.setPosition(pos)
boxes = {"TitleTextShape": (2328, 1014, 29210, 3682), "OutlinerShape": (2328, 5071, 29210, 12087), "DateTimeShape": (2328, 17657, 7620, 1014), "FooterShape": (11218, 17657, 11430, 1014), "SlideNumberShape": (23918, 17657, 7620, 1014)}
for i in range(master.Count):
    shape = master.getByIndex(i); name = shape.ShapeType.split(".")[-1]
    if name in boxes: place(shape, *boxes[name])
page.Layout = 0
print(document.StyleFamilies.ElementNames, master.Name, page.Count)
document.storeToURL(target.as_uri(), (PropertyValue(Name="FilterName", Value="OpenDocument Presentation Flat XML"),))
document.close(True)
try: desktop.terminate()
except Exception: pass
office.wait(20)
