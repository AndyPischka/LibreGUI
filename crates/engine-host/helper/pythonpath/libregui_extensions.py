# SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
# This file is part of LibreGUI. You may use it under the terms of the
# MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

# The Extension Manager dialog: the descriptions of the stored extensions and
# of the ones shipped with LibreOffice, the license of a file before it is
# added, and the look for updates. Nothing from a package is run or imported;
# description.xml and the license are only read as data. The network work runs
# in threads, so what runs on LibreOffice's main thread stays fast.
import os
import tempfile
import threading
import traceback
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET
import zipfile

import uno

DESCRIPTION = "description.xml"
HREF = "{http://www.w3.org/1999/xlink}href"
# What a package names is run in the engine: only fetched over HTTPS.
SCHEMES = ("https",)
TIMEOUT = 15
# No extension comes near this; a server must not fill the disk.
LIMIT = 200 * 1024 * 1024


def local(tag):
    """The name of an element without its namespace."""
    return tag.rsplit("}", 1)[-1]


def children(element, name):
    if element is None:
        return []
    return [node for node in element if local(node.tag) == name]


def first(element, name):
    found = children(element, name)
    return found[0] if found else None


def find(element, name):
    """The first element with this name, at any depth."""
    if element is None:
        return None
    if local(element.tag) == name:
        return element
    for node in element:
        found = find(node, name)
        if found is not None:
            return found
    return None


def pick(nodes, language):
    """One node of several languages: the one asked for, then English, then any."""
    wanted = (language or "").replace("_", "-").lower()
    primary = wanted.split("-")[0]
    for node in nodes:
        if wanted and (node.get("lang") or "").lower() in (wanted, primary):
            return node
    for node in nodes:
        if (node.get("lang") or "").lower() == "en":
            return node
    return nodes[0] if nodes else None


def preferred(nodes, language):
    node = pick(nodes, language)
    return (node.text or "") if node is not None else ""


def license_text(root, language, read):
    """The license the registration names; `read` returns a href's bytes."""
    simple = first(first(root, "registration"), "simple-license")
    node = pick(children(simple, "license-text"), language)
    href = node.get(HREF, "") if node is not None else ""
    if not href:
        return ""
    try:
        return read(href).decode("utf-8", "replace")
    except Exception:
        traceback.print_exc()
        return ""


def facts(root, language, read):
    """What one description.xml says; `read` returns the bytes of a href."""
    result = {}

    def value(name):
        node = first(root, name)
        return node.get("value", "") if node is not None else ""

    result["Identifier"] = value("identifier")
    result["Version"] = value("version")
    result["Name"] = preferred(children(first(root, "display-name"), "name"), language)
    result["Publisher"] = preferred(children(first(root, "publisher"), "name"), language)
    result["License"] = license_text(root, language, read)
    update = first(root, "update-information")
    result["Update"] = update is not None
    src = first(update, "src")
    result["UpdateUrl"] = src.get(HREF, "") if src is not None else ""
    return result


def from_zip(path, language):
    """The facts of one packaged extension, or None when it cannot be read."""
    try:
        with zipfile.ZipFile(path) as package:
            try:
                data = package.read(DESCRIPTION)
            except KeyError:
                return None  # no description, nothing to tell
            return facts(ET.fromstring(data), language,
                         lambda href: package.read(href))
    except Exception:
        traceback.print_exc()
        return None


def from_folder(folder, language):
    """The facts of one unpacked extension, such as the shipped ones."""
    with open(os.path.join(folder, DESCRIPTION), "rb") as source:
        data = source.read()

    def read(href):
        with open(os.path.join(folder, href), "rb") as inside:
            return inside.read()

    return facts(ET.fromstring(data), language, read)


def shipped_folder():
    """The folder with the extensions that come with LibreOffice.

    The macro expander turns "$BRAND_BASE_DIR/share/extensions" into the
    folder next to "program"; a file URL becomes a system path."""
    expander = uno.getComponentContext().getByName(
        "/singletons/com.sun.star.util.theMacroExpander")
    address = expander.expandMacros("$BRAND_BASE_DIR/share/extensions")
    if address.startswith("file:"):
        address = uno.fileUrlToSystemPath(address)
    return address


def shipped(language):
    """The extensions shipped with LibreOffice; the dialog cannot change them."""
    found = []
    try:
        root = shipped_folder()
        names = sorted(os.listdir(root))
    except Exception:
        traceback.print_exc()
        return found
    for name in names:
        folder = os.path.join(root, name)
        if not os.path.isdir(folder):
            continue
        entry = {"Name": name, "Version": "", "Publisher": ""}
        try:
            fact = from_folder(folder, language)
            entry["Name"] = fact["Name"] or name
            entry["Version"] = fact["Version"]
            entry["Publisher"] = fact["Publisher"]
        except Exception:
            # A folder without a readable description keeps its name.
            pass
        found.append(entry)
    return found


def op_list(request):
    language = request.get("Language", "")
    extensions = []
    for path in request.get("Files", []):
        entry = {"File": path}
        fact = from_zip(path, language)
        if fact is not None:
            entry.update(fact)
        extensions.append(entry)
    return {"Op": "extensions", "What": "list",
            "Extensions": extensions, "Shipped": shipped(language)}


def op_license(request):
    path = request.get("File", "")
    fact = from_zip(path, request.get("Language", "")) or {}
    return {"Op": "extensions", "What": "license", "File": path,
            "Name": fact.get("Name") or os.path.basename(path),
            "License": fact.get("License", "")}


# What the running check has found, by the path of the stored file.
check_found = {}
check_running = False
check_lock = threading.Lock()


def allowed(url):
    """Only HTTPS addresses are contacted."""
    return urllib.parse.urlparse(url).scheme.lower() in SCHEMES


def fetch(url):
    with urllib.request.urlopen(url, timeout=TIMEOUT) as answer:
        return answer.read(1024 * 1024)


def version_parts(text):
    """The numbers of a version and the words between them."""
    parts = []
    for piece in text.replace("-", ".").split("."):
        digits = ""
        for char in piece:
            if not char.isdigit():
                break
            digits += char
        parts.append((int(digits) if digits else 0, piece))
    return parts


def newer(installed, found):
    """Whether `found` is newer than `installed`, number by number."""
    a, b = version_parts(installed), version_parts(found)
    for index in range(max(len(a), len(b))):
        x = a[index][0] if index < len(a) else 0
        y = b[index][0] if index < len(b) else 0
        if x != y:
            return y > x
    return False


def check(files, language):
    """Starts the background look for newer versions and returns at once."""
    global check_running
    with check_lock:
        if check_running:
            return
        check_running = True
        check_found.clear()

    def run():
        global check_running
        try:
            for path in files:
                try:
                    fact = from_zip(path, language)
                    url = fact.get("UpdateUrl", "") if fact else ""
                    if not fact or not url or not allowed(url):
                        continue
                    root = ET.fromstring(fetch(url))
                    node = find(root, "version")
                    found = node.get("value", "") if node is not None else ""
                    src = find(find(root, "update-download"), "src")
                    href = src.get(HREF, "") if src is not None else ""
                    if not found or not href or not allowed(href):
                        continue
                    if not newer(fact.get("Version", ""), found):
                        continue
                    with check_lock:
                        check_found[path] = {"Version": found, "Url": href}
                except Exception:
                    traceback.print_exc()
        finally:
            with check_lock:
                check_running = False

    threading.Thread(target=run, daemon=True).start()


# What the running update did, by the path of the stored file: None means the
# file was replaced, a string is the error.
update_done = {}
update_running = False
update_lock = threading.Lock()


def update(path):
    """Starts the background download of the new package; an error or None."""
    global update_running
    with check_lock:
        info = check_found.get(path)
    if info is None:
        return "no update is known for this file"
    with update_lock:
        if update_running:
            return "an update is already running"
        update_running = True
        update_done.pop(path, None)

    def run():
        global update_running
        error = None
        temporary = None
        try:
            fact = from_zip(path, "")
            if not fact or not fact.get("Identifier"):
                raise ValueError("the stored extension cannot be read")
            # Next to the target, so that os.replace stays on one filesystem.
            with tempfile.NamedTemporaryFile(
                    dir=os.path.dirname(path) or ".", suffix=".oxt",
                    delete=False) as out:
                temporary = out.name
                with urllib.request.urlopen(info["Url"], timeout=TIMEOUT) as answer:
                    size = 0
                    while block := answer.read(1024 * 1024):
                        size += len(block)
                        if size > LIMIT:
                            raise ValueError("the download is too large")
                        out.write(block)
            if not zipfile.is_zipfile(temporary):
                raise ValueError("the download is not a package")
            found = from_zip(temporary, "")
            if not found or found.get("Identifier") != fact["Identifier"]:
                raise ValueError("the download is another extension")
            os.replace(temporary, path)
            temporary = None
        except Exception as e:
            traceback.print_exc()
            error = str(e) or type(e).__name__
        finally:
            if temporary is not None:
                try:
                    os.remove(temporary)
                except OSError:
                    pass
            with update_lock:
                update_running = False
                update_done[path] = error

    threading.Thread(target=run, daemon=True).start()
    return None


def op_status():
    with check_lock:
        running = check_running
        found = dict(check_found)
    with update_lock:
        done = dict(update_done)
    return {"Op": "extensions", "What": "status", "Running": running,
            "Updates": found, "Updated": done}


def op_update(request):
    path = request.get("File", "")
    error = update(path)
    answer = {"Op": "extensions", "What": "update", "File": path,
              "Running": error is None}
    if error is not None:
        answer["Error"] = error
    return answer


def handle(controller, document, request):
    """One request of the GUI; the result is what it gets back.

    Nothing here changes the document, so there is no undo context. Let no
    exception escape: one in the helper would end the engine."""
    what = request.get("What", "")
    try:
        if what == "list":
            return op_list(request)
        if what == "license":
            return op_license(request)
        if what == "check":
            check(request.get("Files", []), request.get("Language", ""))
            return {"Op": "extensions", "What": "check", "Running": True}
        if what == "status":
            return op_status()
        if what == "update":
            return op_update(request)
        return {"Op": "extensions", "What": what,
                "Error": "unknown operation: %s" % what}
    except Exception as error:
        traceback.print_exc()
        return {"Op": "extensions", "What": what, "Error": str(error)}
