# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Turns the output of ribbon.ps1 and dialogs.ps1 into chapters 02 to 09.

    python generate.py <measurements> <target> [--private word ...]

<measurements> holds m-<context>.txt and dialogs/. The words after --private,
and the name of the current user, are replaced in the result.
"""
import getpass
import os
import re
import sys

S, OUT = sys.argv[1:3]
PRIVATE = [getpass.getuser(), *(sys.argv[4:] if sys.argv[3:4] == ['--private'] else [])]
os.makedirs(OUT, exist_ok=True)

TYPES = {'Button': 'Schaltfläche', 'CheckBox': 'Kontrollkästchen', 'RadioButton': 'Optionsfeld',
         'Optionsschaltfläche': 'Optionsfeld', 'ComboBox': 'Auswahlliste', 'Kombinationsfeld': 'Auswahlliste',
         'Edit': 'Eingabefeld', 'bearbeitbarer Text': 'Eingabefeld', 'Spinner': 'Drehfeld', 'List': 'Liste',
         'DataGrid': 'Raster', 'Hyperlink': 'Link', 'Tree': 'Baum', 'TreeItem': 'Baumeintrag',
         'HeaderItem': 'Spaltenkopf', 'SplitButton': 'Geteilte Schaltfläche', 'MenuItem': 'Menü',
         'Slider': 'Schieberegler', 'Table': 'Tabelle', 'Tabelle': 'Tabelle', 'Gliederung': 'Baum',
         'Dropdownschaltfläche': 'Schaltfläche mit Auswahl', 'Menüschaltfläche': 'Schaltfläche mit Menü'}
LINE = re.compile(r"^( *)(bearbeitbarer Text|[^' ]+) '(.*?)'(?= key=\[| value='| \[| \(deaktiviert| state=| \*| id=| acc=| help=|$)(.*)$")

def scrub(s):
    s = re.sub('(?i)' + '|'.join(rf'\b{re.escape(p)}\b' for p in PRIVATE), '<Benutzer>', s)
    s = re.sub(r'[\w.+-]+@[\w-]+\.[\w.]+', '<E-Mail>', s)
    s = re.sub(r'[A-Z]:\\[^\'|]*', '<Pfad>', s)
    return s.replace('\u200b', '').replace('\u200e', '')

class N:
    def __init__(s, t, name, rest):
        s.t, s.name, s.rest, s.kids = t, name.strip(), rest, []
        s.key = (re.search(r"key=\[(.*?)\]", rest) or [None, ''])[1]
        s.value = (re.search(r"value='(.*?)'", rest) or [None, ''])[1]
        s.help = (re.search(r"help=\[(.*)\]", rest) or [None, ''])[1]
        s.acc = (re.search(r"acc=\[(.*?)\]", rest) or [None, ''])[1]
        s.on = '[an]' in rest or 'state=On' in rest
        s.off = '(deaktiviert)' in rest

def tree(lines):
    root = N('root', '', ''); stack = [(-1, root)]
    for l in lines:
        m = LINE.match(l)
        if not m:
            continue
        d = len(m[1]); n = N(m[2], m[3], m[4])
        while stack[-1][0] >= d:
            stack.pop()
        stack[-1][1].kids.append(n); stack.append((d, n))
    return root

SKIP = {'ScrollBar', 'Thumb', 'Image', 'Grafik', 'Register', 'Registerkarte', 'Tab', 'TabItem', 'TitleBar',
        'Trennzeichen', 'Separator', 'QuickInfo', 'ToolTip', 'Menüleiste'}
ITEMS = {'ListItem', 'Listenobjekt', 'MenuItem', 'Menüelement', 'TreeItem', 'Gliederungselement', 'DataItem'}

def render(node, depth, out, seen):
    kids = node.kids
    for i, c in enumerate(kids):
        t, name = c.t, c.name
        if t in SKIP:
            continue
        if t in ('List', 'Liste', 'Tree', 'Gliederung'):
            items = [x.name for x in c.kids if x.name and x.t not in ('ScrollBar', 'Header', 'Thumb')]
            if name == 'Kategorien':
                continue
            if 'Schriftart' in name or (len(items) > 10 and 'Arial' in items):
                items = ['(alle installierten Schriftarten)']
            if len(items) > 30:
                items = items[:30] + ['…']
            label = name or 'Liste'
            line = f"- **{label}** (Liste){keys(c)}" + (': ' + ' · '.join(items) if items else '')
            add(out, depth, line, seen)
            continue
        if t in ('Button', 'Schaltfläche') and name in ('Öffnen', 'Mehr', 'Weniger', 'Zeile nach oben', 'Zeile nach unten',
                  'Seite nach oben', 'Seite nach unten', 'Schließen', 'Hilfe', 'Spalte nach links', 'Spalte nach rechts',
                  'Seite nach links', 'Seite nach rechts', 'Kontexthilfe', ''):
            continue
        if t in ('Pane', 'Window', 'Group', 'Dialogfeld', 'Fenster', 'Bereich', 'Client', 'Custom', 'Header', 'DataItem', 'Gruppierung'):
            if name and t in ('Group', 'Gruppierung', 'Pane') and not re.match(r'^[=$]|^MSO ', name) and c.kids:
                add(out, depth, f"- *{name}*", seen); render(c, depth + 1, out, seen)
            elif name and t == 'Gruppierung':
                add(out, depth, f"- *{name}*", seen)
            else:
                render(c, depth, out, seen)
            continue
        if t == 'Text':
            nxt = kids[i + 1] if i + 1 < len(kids) else None
            if not name or (nxt and nxt.name.rstrip(':') == name.rstrip(':')):
                continue
            add(out, depth, f"- Text: „{name}“", seen); continue
        if t in ITEMS:
            if name:
                add(out, depth, f"- {name}", seen)
            continue
        if not name and not c.kids:
            continue
        extra = []
        if t in ('CheckBox', 'Kontrollkästchen'):
            extra.append('Vorgabe: an' if c.on else 'Vorgabe: aus')
        elif t in ('RadioButton', 'Optionsschaltfläche'):
            if '*gewählt*' in c.rest or c.on or '[gewählt]' in c.rest:
                extra.append('vorgewählt')
        elif c.value and t not in ('Text',) and not re.match(r'^=|^Tabelle1|^\$', c.value) and c.value not in ('Monat',):
            v = re.sub(r'\.000000$', '', c.value)
            extra.append(f"Vorgabe: {v}")
        if c.off:
            extra.append('zunächst inaktiv')
        line = f"- **{name or '(ohne Beschriftung)'}** ({TYPES.get(t, t)}){keys(c)}"
        if extra:
            line += ' – ' + ', '.join(extra)
        add(out, depth, line, seen)
        if t not in ('ComboBox', 'Kombinationsfeld', 'Spinner', 'Drehfeld', 'Edit', 'bearbeitbarer Text'):
            render(c, depth + 1, out, seen)

def keys(c):
    return f" `{c.key}`" if c.key else ''

def add(out, depth, line, seen):
    l = '  ' * depth + scrub(line)
    if out and out[-1] == l:
        return
    out.append(l)

def polish(md):
    res = []; colors = False
    for l in md:
        if l.strip() == '- Text: „Monat“':
            continue
        if re.match(r'^\s*- (RGB\(.*\)|Weiß|Schwarz|Grau|Orange|Keine Farbe)$', l):
            if not colors:
                res.append(l[:l.index('-')] + '- Farbfelder: Keine Farbe, Designfarben mit Abstufungen, Standardfarben'); colors = True
            continue
        colors = False
        l = l.replace('ð', '').replace('\t', ' ')
        l = re.sub(r'(\*\*Objekttyp:\*\* \(Liste\) `Alt\+O`).*', r'\1: (alle auf dem Rechner registrierten OLE-Objekttypen)', l)
        l = re.sub(r'(Fügt ein neues ).*?(-Objekt in die Arbeitsmappe ein)', r'\1<Typ>\2', l)
        res.append(l)
    return res

def clean_indent(out):
    res, prev = [], -1
    for l in out:
        d = (len(l) - len(l.lstrip(' '))) // 2
        d = min(d, prev + 1); prev = d
        res.append('  ' * d + l.lstrip(' '))
    return res

# ---------------- dialogs
def read(p):
    return open(p, encoding='utf-8-sig').read().splitlines() if os.path.exists(p) else []

blocks = []
for l in read(f'{S}/dialogs/dialogs.txt'):
    m = re.match(r"^## (\S+?)(?: \((.*?)\))? : Dialogtitel '(.*)' \[", l)
    if m:
        blocks.append({'id': m[1], 'label': m[2] or '', 'title': m[3], 'sec': [['', '', []]]})
        continue
    m = re.match(r"^--- (Registerkarte|Kategorie|Zahlenkategorie) '(.*)'", l)
    if m and blocks:
        blocks[-1]['sec'].append([m[1], m[2], []]); continue
    if blocks:
        blocks[-1]['sec'][-1][2].append(l)

best = {}
for b in blocks:
    size = sum(len(s[2]) for s in b['sec'])
    t = scrub(b['title'])
    if t not in best or size > best[t][0]:
        best[t] = (size, b)

AREAS = [
    ('05-dialoge-zellen.md', 'Dialoge: Zellen, Formate, Bearbeiten',
     ['Zellen formatieren', 'Inhalte einfügen', 'Suchen und Ersetzen', 'Suchen', 'Gehe zu', 'Inhalte auswählen', 'Zellen einfügen', 'Löschen',
      'Spaltenbreite', 'Zeilenhöhe', 'Standardbreite', 'Verschieben oder kopieren', 'Blatt umbenennen', 'Farben', 'Reihe',
      'Formatvorlage', 'Formatvorlagen zusammenführen', 'Neues Tabellenformat', 'Neue Formatierungsregel', 'Manager für Regeln', 'Größer als',
      'Obere 10 Elemente', 'AutoKorrektur', 'Rechtschreibung', 'Neue Designfarben erstellen', 'Neue Designschriftarten erstellen']),
    ('06-dialoge-daten-formeln.md', 'Dialoge: Daten und Formeln',
     ['Sortieren', 'Spezialfilter', 'Duplikate entfernen', 'Datenüberprüfung', 'Text', 'Konsolidieren', 'Zielwertsuche', 'Datentabelle',
      'Szenario', 'Gruppieren', 'Teilergebnisse', 'Einstellungen', 'Neuer Name', 'Namens-Manager', 'Namen aus Auswahl erstellen',
      'Funktion einfügen', 'Tabelle1', 'Vorhandene Verbindungen']),
    ('07-dialoge-einfuegen-seite-sonstige.md', 'Dialoge: Einfügen, Seite, Ansicht, Schutz, Makros', []),
]
grouped = {a[0]: [] for a in AREAS}
for title, (_, b) in best.items():
    if title == 'Excel-Optionen':
        continue
    for fn, _h, names in AREAS:
        if not names or any(title == n or title.startswith(n + ':') or (n == 'Manager für Regeln' and title.startswith(n)) or (n == 'Szenario' and title.startswith(n)) for n in names):
            grouped[fn].append((title, b)); break

def section(b, secs, level):
    md = []
    for kind, name, lines in secs:
        out = []
        render(tree(lines), 0, out, set())
        if not out:
            continue
        if kind:
            md.append(f"\n{'#' * level} {kind} „{name}“\n")
        md += polish(clean_indent(out))
    return md

NOTE = ("> Erzeugt aus Messdaten (Excel 16.0, Build 14334, Oberfläche de-DE). `Tasten` sind die Zugriffstasten im Dialog. "
        "„Vorgabe“ ist der Zustand beim Öffnen mit den Testdaten (A1:C4 markiert).\n")

for fn, head, _n in AREAS:
    md = [f"# {head}\n", NOTE]
    for title, b in sorted(grouped[fn], key=lambda x: x[0].lower()):
        secs = b['sec']
        kinds = [s[0] for s in secs]
        if 'Registerkarte' in kinds:
            secs = [s for s in secs if s[0]]
            seenk = set(); u = []
            for s in secs:
                if (s[0], s[1]) in seenk:
                    continue
                seenk.add((s[0], s[1]))
                if s[0] == 'Zahlenkategorie':
                    # only what this category adds
                    s = [s[0], s[1], [l for l in s[2] if not re.match(r"^\s*(Register|Registerkarte|Listenobjekt '(Standard|Zahl|Währung|Buchhaltung|Datum|Uhrzeit|Prozent|Bruch|Wissenschaft|Text|Sonderformat|Benutzerdefiniert)'$|Liste 'Kategorie:'|Text 'Kategorie:')", l)]]
                u.append(s)
            secs = u
        md.append(f"\n## {'Datenmaske (Titel = Blattname)' if title == 'Tabelle1' else title}\n")
        body = section(b, secs, 3)
        md += body if body else ["*Die Felder dieses Dialogs waren nicht auslesbar.*"]
    open(f'{OUT}/{fn}', 'w', encoding='utf-8', newline='\n').write('\n'.join(md) + '\n')

if 'Excel-Optionen' in best:
    b = best['Excel-Optionen'][1]
    md = ["# Excel-Optionen (Datei → Optionen)\n", NOTE]
    md += section(b, [s for s in b['sec'] if s[0] == 'Kategorie'], 2)
    open(f'{OUT}/08-optionen.md', 'w', encoding='utf-8', newline='\n').write('\n'.join(md) + '\n')

# ---------------- ribbon
def parse_ribbon(path):
    tabs, cur, mode, menus = [], None, None, {}
    for l in read(path):
        m = re.match(r'^=== TAB (.*) ===$', l)
        if m:
            cur = {'name': m[1], 'lines': [], 'menus': []}; tabs.append(cur); mode = 'panel'; continue
        if cur is None:
            continue
        m = re.match(r"^MENU '(.*)'$", l)
        if m:
            cur['menus'].append([m[1], []]); mode = 'menu'; continue
        if l.startswith('MENU-ERR'):
            continue
        (cur['lines'] if mode == 'panel' else cur['menus'][-1][1]).append(l)
    return tabs

def shortcut(c):
    for src in (c.acc, c.help):
        m = re.search(r'\((?=[^)]*(?:Strg|Alt|Umschalt|F\d))([^)]*)\)', src) if src is c.help else (re.match(r'(.+)', src) if src else None)
        if m:
            return m[1]
    for k in c.kids:
        s = shortcut(k)
        if s:
            return s
    if c.key and re.match(r'^(Strg|Alt\+|F\d|Umschalt)', c.key) and c.key != 'Alt+Pfeil nach unten':
        return c.key
    return ''

KIND = {'Button': 'Schaltfläche', 'SplitButton': 'Geteilte Schaltfläche', 'MenuItem': 'Menü / Katalog', 'CheckBox': 'Kontrollkästchen',
        'ComboBox': 'Auswahlfeld', 'Spinner': 'Drehfeld', 'RadioButton': 'Optionsfeld', 'Edit': 'Eingabefeld', 'List': 'Katalog'}

def controls(node, prefix, rows):
    for c in node.kids:
        if c.t in KIND:
            tip = c.key if c.key.startswith('Alt,') else next((k.key for k in c.kids if k.key.startswith('Alt,')), '')
            tip = tip.replace('Alt, ', 'Alt ').replace(', ', ' ')
            rows.append((prefix + (c.name or 'Katalog'), KIND[c.t], tip, shortcut(c)))
        elif c.t in ('Group', 'ToolBar', 'Pane', 'Custom'):
            controls(c, prefix + (c.name + ': ' if c.name and c.t == 'Group' else ''), rows)

def groups(panel_lines):
    r = tree(panel_lines)
    for pane in r.kids:
        for tabg in pane.kids:
            for g in tabg.kids:
                if g.t in ('Group', 'ToolBar'):
                    yield g

def menu_entries(lines):
    out = []
    want = {'Menüelement', 'Listenobjekt', 'Schaltfläche', 'Menüschaltfläche', 'Dropdownschaltfläche', 'Kontrollkästchen',
            'geteilte Schaltfläche', 'MenuItem', 'ListItem', 'Button', 'CheckBox'}
    noise = ('Zeile nach oben', 'Zeile nach unten', 'Seite nach oben', 'Seite nach unten', 'Öffnen', 'Größe ändern', 'Position', 'Spalte nach oben', 'Spalte nach unten')
    def walk(n, d):
        for c in n.kids:
            if c.t in want and c.name and c.name not in noise:
                last = c.key.split(',')[-1].strip() if c.key.startswith('Alt,') or '; Alt,' in c.key else ''
                direct = c.key.split(';')[0] if c.key.startswith(('Ctrl', 'Strg', 'Shift', 'F')) else ''
                extra = ''.join(f' `{x}`' for x in (last, direct) if x)
                out.append((d, scrub(c.name) + extra, c.t))
                walk(c, d + 1)
            elif c.t in ('Gruppierung', 'Group') and c.name and c.kids:
                out.append((d, scrub(c.name), 'Abschnitt')); walk(c, d + 1)
            else:
                walk(c, d)
    walk(tree(lines), 0)
    private = None; kept = []
    for d, n, t in out:
        if private is not None and d > private:
            continue
        private = None
        kept.append((d, n, t))
        if n.startswith('Verfügbare Fenster'):
            private = d
            kept.append((d + 1, '(Miniaturen der gerade offenen Fenster)', t))
    out = kept
    # colour fields as one
    colour = re.compile(r'(Hintergrund \d|Text \d|Akzent\w* ?\d|^RGB|^Weiß|^Schwarz|^Dunkelrot$|^Rot$|^Orange$|^Gelb$|^Hellgrün$|^Grün$|^Hellblau$|^Blau$|^Dunkelblau$|^Lila$)')
    res = []
    for d, n, t in out:
        if t == 'Listenobjekt' and colour.search(n):
            if not (res and res[-1][1] == '(Farbfelder)'):
                res.append((d, '(Farbfelder)', t))
            continue
        res.append((d, n, t))
    return res

def esc(s):
    return scrub(s).replace('|', '\\|')

def tab_md(t, menus_from=None):
    md = [f"\n## Register „{t['name']}“\n"]
    for g in groups(t['lines']):
        rows = []
        controls(g, '', rows)
        md.append(f"### Gruppe „{g.name or 'ohne Namen'}“\n")
        md.append('| Steuerelement | Art | Zugriffstasten | Kürzel |')
        md.append('|---|---|---|---|')
        seen = set()
        for r in rows:
            if r not in seen:
                seen.add(r)
                md.append('| ' + ' | '.join(esc(x) for x in r) + ' |')
        md.append('')
    menus = (menus_from or t)['menus']
    done = set()
    body = []
    for name, lines in menus:
        e = menu_entries(lines)
        if not e or name == 'Weitere Optionen':
            continue
        if name in ('Schriftart',):
            body.append(f"#### {name}\n\nListe aller installierten Schriftarten, oben Designschriftarten und zuletzt verwendete.\n"); continue
        key = (name, tuple(e))
        if key in done:
            continue
        done.add(key)
        body.append(f"#### {scrub(name) or 'Formatvorlagenkatalog'}\n")
        limit = 120
        for d, n, ty in e[:limit]:
            body.append('  ' * min(d, 3) + '- ' + (f"*{n}*" if ty == 'Abschnitt' else n))
        if len(e) > limit:
            body.append(f"- … ({len(e) - limit} weitere Einträge)")
        body.append('')
    if body:
        md.append('### Aufklappmenüs und Kataloge\n')
        md += body
    return md

base = parse_ribbon(f'{S}/m-base.txt')
mbase = {t['name']: t for t in parse_ribbon(f'{S}/m-base.txt')}
NOTE2 = ("> Erzeugt aus Messdaten (Excel 16.0, Build 14334, de-DE, Fenster maximiert). Die Zugriffstasten sind nacheinander zu drücken. "
         "Zusätze von Microsoft 365 stehen in [11-microsoft-365.md](11-microsoft-365.md).\n")
for fn, head, names in [('02-menueband-start-einfuegen.md', 'Menüband: Start und Einfügen', ['Start', 'Einfügen']),
                        ('03-menueband-weitere.md', 'Menüband: Seitenlayout bis Hilfe', ['Seitenlayout', 'Formeln', 'Daten', 'Überprüfen', 'Ansicht', 'Hilfe'])]:
    md = [f"# {head}\n", NOTE2]
    for t in base:
        if t['name'] in names:
            md += tab_md(t, mbase.get(t['name']))
    open(f'{OUT}/{fn}', 'w', encoding='utf-8', newline='\n').write('\n'.join(md) + '\n')

md = ["# Kontextbezogene Register\n", NOTE2, "Diese Register erscheinen nur, solange das passende Objekt markiert ist.\n"]
labels = {'table': 'Tabelle', 'chart': 'Diagramm', 'pivot': 'PivotTable', 'shape': 'Form / Textfeld', 'picture': 'Bild',
          'sparkline': 'Sparkline', 'headerfooter': 'Kopf- und Fußzeile (Seitenlayoutansicht)', 'slicer': 'Datenschnitt'}
printed = set()
for ctx, lab in labels.items():
    for t in parse_ribbon(f'{S}/m-{ctx}.txt'):
        sig = (t['name'], tuple(g.name for g in groups(t['lines'])))
        if sig in printed or t['name'] in ('Start', 'Einfügen', 'Seitenlayout', 'Formeln', 'Daten', 'Überprüfen', 'Ansicht', 'Hilfe'):
            continue
        printed.add(sig)
        md.append(f"\n---\n\n*Kontext: {lab}*")
        md += tab_md(t)
open(f'{OUT}/04-kontextregister.md', 'w', encoding='utf-8', newline='\n').write('\n'.join(md) + '\n')

# ---------------- added by hand
with open(f'{OUT}/02-menueband-start-einfuegen.md', 'a', encoding='utf-8', newline='\n') as f:
    f.write("""
## Untermenüs (Fachwissen, nicht nachgemessen)

| Menü | Einträge |
|---|---|
| Bedingte Formatierung → Regeln zum Hervorheben | Größer als, Kleiner als, Zwischen, Gleich, Text der enthält, Datum, Doppelte Werte, Weitere Regeln |
| → Regeln für oberste/unterste Werte | Obere 10 Elemente, Obere 10 %, Untere 10 Elemente, Untere 10 %, Über dem Durchschnitt, Unter dem Durchschnitt, Weitere Regeln |
| → Datenbalken | Farbverlauf und einfarbig in je sechs Farben, Weitere Regeln |
| → Farbskalen | zwölf Skalen aus zwei oder drei Farben, Weitere Regeln |
| → Symbolsätze | Richtung, Formen, Indikatoren, Bewertung, Weitere Regeln |
| → Regeln löschen | in ausgewählten Zellen, im gesamten Blatt, in dieser Tabelle, in dieser PivotTable |
""")
with open(f'{OUT}/04-kontextregister.md', 'a', encoding='utf-8', newline='\n') as f:
    f.write("""
---

## Nicht nachgemessen (Fachwissen)

| Register | Erscheint bei | Gruppen |
|---|---|---|
| Kopf- und Fußzeile | Cursor in Kopf- oder Fußzeile (Seitenlayoutansicht) | Kopf- und Fußzeile; Kopf- und Fußzeilenelemente (Seitenzahl, Anzahl der Seiten, Aktuelles Datum, Uhrzeit, Dateipfad, Dateiname, Blattname, Grafik, Grafik formatieren); Navigation; Optionen |
| Zeitachse | markierter Zeitachse | Zeitachse, Zeitachsenformatvorlagen, Anordnen, Größe, Anzeigen |
| SmartArt-Entwurf, Format | SmartArt | Grafik erstellen, Layouts, SmartArt-Formatvorlagen, Zurücksetzen |
| Formel | Formeleditor | Tools, Umwandlungen, Symbole, Strukturen |
| Freihandzeichnen/Zeichnen | Stifteingabe | Stifte, Radierer, Lasso |
""")

# ---------------- context menus
md = ["# Kontextmenüs\n", "> Aus dem Objektmodell gelesen (Build 14334, de-DE). Der unterstrichene Zugriffsbuchstabe steht vor `_`: `Auss_chneiden` heißt: Taste c.\n"]
open_block = False
for l in read(f'{S}/dialogs/contextmenus.txt'):
    if l.startswith('=== '):
        names = {'Cell': 'Zelle', 'Row': 'Zeilenkopf', 'Column': 'Spaltenkopf', 'Ply': 'Blattregister', 'List Range Popup': 'Zelle in einer Tabelle',
                 'PivotTable Context Menu': 'PivotTable', 'Shapes': 'Form', 'Pictures Context Menu': 'Bild', 'Object/Plot': 'Diagramm (klassisches Objektmenü)',
                 'Chart': 'Diagrammleiste (Altbestand)', 'Title Bar (Charting)': 'Diagrammblatt, Titelleiste', 'Formula Bar': 'Bearbeitungsleiste',
                 'AutoFill': 'Ziehen am Ausfüllkästchen mit der rechten Maustaste', 'Workbook tabs': None}
        k = l[4:]
        open_block = names.get(k) is not None
        if open_block:
            md.append(f"\n## {names[k]}\n")
        continue
    if not open_block or not l.strip():
        continue
    d = (len(l) - len(l.lstrip(' '))) // 2 - 1
    sep = '[Trennlinie davor]' in l
    t = l.strip().replace('[Trennlinie davor]', '').strip().replace('\u200b', '')
    t = re.sub(r'&(\w)', r'\1̲', t)
    if sep:
        md.append('  ' * d + '- ───')
    md.append('  ' * d + '- ' + scrub(t))
md[1] = "> Aus dem Objektmodell gelesen (Build 14334, de-DE). Der unterstrichene Buchstabe ist der Zugriffsbuchstabe.\n"
open(f'{OUT}/09-kontextmenues.md', 'w', encoding='utf-8', newline='\n').write('\n'.join(md) + '\n')
print('ok', {k: len(v) for k, v in grouped.items()})
