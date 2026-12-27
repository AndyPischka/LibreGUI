# Referenz: Oberfläche von Microsoft PowerPoint (Microsoft 365)

Stand: 2026-12-27. Zweck: Nachschlagewerk für eine Oberfläche nach dem Vorbild
von PowerPoint, so wie [writer-gui.md](writer-gui.md) es für Word tut. Dieses
Dokument beschreibt das Vorbild; es legt nichts für die Umsetzung fest.

## 0. Grundlage und Grenzen

**Zielstand ist PowerPoint für Windows in Microsoft 365**, deutsche Oberfläche,
Dezember 2026. Microsoft 365 stand zum Auslesen **nicht** zur Verfügung. Das
Dokument ist deshalb zweistufig entstanden:

1. **Grundgerüst, am Programm ausgelesen:** PowerPoint 16.0, Build 14334.21116
   (Stand Office 2021), per UI Automation. Alles ohne Zeichen stammt daher und
   ist für Microsoft 365 **als unverändert angenommen, nicht geprüft**.
2. **Änderungen für Microsoft 365, aus Microsofts Seiten:** mit ‡ markiert,
   Quellen in [Abschnitt 11](#11-unterschiede-zu-2021-und-quellen).

Microsoft liefert Funktionen nach Kanal, Lizenz und Administratorvorgaben
unterschiedlich aus. Vor einem Nachbau im Detail sollten Menüband und neue
Dialoge an einem echten Microsoft 365 abgeglichen werden.

**Zeichen:**

| Zeichen | Bedeutung |
|---|---|
| ▾ | öffnet ein Menü oder einen Katalog |
| ◨ | geteilte Schaltfläche: Befehl und Menü |
| … | öffnet einen Dialog oder Aufgabenbereich |
| ☐ / ☑ | Kontrollkästchen, ☑ = beim Auslesen aktiv |
| ◉ | gewählte Option |
| [XY] | Zugriffstasten nach Alt, z. B. Start [R] + [SC] = Alt, R, S, C |
| ‡ | Microsoft 365: aus Microsofts Dokumentation, nicht am Programm gesehen |
| † | weder ausgelesen noch belegt, sondern aus Kenntnis ergänzt; vor Verwendung prüfen |

**Beim Auslesen nicht erfasst:**

- Register „Zeichnen“ (nicht eingeblendet; [2.12](#212-neu-in-microsoft-365) nach
  Dokumentation) und „Entwicklertools“ (ab Werk aus).
- Online-Dialoge: Archivbilder, Onlinebilder, Piktogramme, 3D-Modelle, Add-Ins.
- Die Überlagerung der Bildschirmaufzeichnung, die Referentenansicht und die
  Ansichten Gliederung, Notizenseite und Lesen.
- Standarddateidialoge von Windows und die Unterseiten des Trust Centers.
- Add-Ins von Drittanbietern sind bewusst weggelassen.

Werte in Dialogen sind die beim Auslesen angezeigten. Wo der Rechner
Benutzereinstellungen hat, können sie von den Werkseinstellungen abweichen.

## 1. Fensteraufbau

```text
┌──────────────────────────────────────────────────────────────────────────┐
│ AutoSpeichern ⬤ 💾 ↶ ↷  Name ▾    [ Suchen ]           Konto    _ □ ×   │ Titelleiste
├──────────────────────────────────────────────────────────────────────────┤
│ Datei Start Einfügen Zeichnen Entwurf Übergänge Animationen              │ Register
│ Bildschirmpräsentation Aufzeichnen Überprüfen Ansicht Hilfe              │
│                (+ Kontextregister)     [Aufzeichnen] [Teams] [Teilen]    │
├──────────────────────────────────────────────────────────────────────────┤
│ Menüband: Gruppen mit Befehlen, Gruppenpfeil … rechts unten              │
├───────────┬─────────────────────────────────────────────┬────────────────┤
│ Miniatur- │              Folie (Arbeitsfläche)          │ Aufgaben-      │
│ ansicht   │        (Lineale, Führungslinien wahlweise)  │ bereich        │
│ 1 ▢       │                                             │ (Formatieren,  │
│ 2 ▢ ★     ├─────────────────────────────────────[Copilot]┤  Animation …)  │
│ Abschnitte│ Notizen: „Klicken Sie, um Notizen …“        │                │
├───────────┴─────────────────────────────────────────────┴────────────────┤
│ Folie 2 von 8 │ Prüfung │ Sprache    Notizen Kommentare ▤▦▥▶ −──●── + ⛶ │ Statusleiste
└──────────────────────────────────────────────────────────────────────────┘
```

- **Titelleiste ‡:** AutoSpeichern-Schalter, Speichern, Rückgängig, Wiederholen
  (Schnellzugriff, ab Werk eingeblendet). AutoSpeichern wirkt nur bei Dateien in
  OneDrive oder SharePoint. Der Dateiname führt zum Versionsverlauf.
- **Rechts über dem Menüband ‡:** Aufzeichnen, In Teams präsentieren, Teilen.
- **Copilot ‡:** schwebende Schaltfläche in der Ecke der Arbeitsfläche (Alt+C,
  F6); per Rechtsklick andockbar oder ins Menüband verschiebbar. Nur mit
  entsprechender Lizenz.
- **Miniaturansicht:** Folien mit Nummer, ★ bei Animation oder Übergang,
  Abschnittsüberschriften; alternativ die Gliederung.
- **Arbeitsfläche:** Folie auf grauem Grund; Bildlaufleiste mit „Vorherige/
  Nächste Folie“.
- **Statusleiste:** „Folie x von y“, Rechtschreibprüfung, Sprache, Notizen,
  Kommentare, Ansichten (Normal, Foliensortierung, Leseansicht,
  Bildschirmpräsentation), Zoom (−, Regler, +, Prozentwert öffnet den
  Zoom-Dialog), „An Fenstergröße anpassen“.

### Registerkarten

| Register | Zugriffstaste (2021 ausgelesen) |
|---|---|
| Datei | Alt, D |
| Start | Alt, R |
| Einfügen | Alt, I |
| Zeichnen ‡ | nicht ausgelesen |
| Entwurf | Alt, U |
| Übergänge | Alt, Ä |
| Animationen | Alt, V |
| Bildschirmpräsentation | Alt, L |
| Aufzeichnen ‡ (2021: „Aufzeichnung“) | Alt, Y, 1 |
| Überprüfen | Alt, P |
| Ansicht | Alt, F |
| Hilfe | Alt, H |

‡ Manche Hilfeseiten nennen „Entwurf“ auch „Design“; hier gilt „Entwurf“.

## 2. Menüband

### 2.1 Start

**Zwischenablage** [ZL], Gruppenpfeil: Office-Zwischenablage… [WF]

| Befehl | Inhalt |
|---|---|
| Einfügen ◨ [V1] (Strg+V) | Einfügeoptionen (Symbole), Grafik, Inhalte einfügen… |
| Ausschneiden [X] | |
| Kopieren ◨ [C] (Strg+C) | Kopieren, Duplizieren |
| Format übertragen [FO] | |

**Folien** [ZS]

| Befehl | Inhalt |
|---|---|
| Neue Folie ◨ [ÄN] | Layoutkatalog (s. u.), Ausgewählte Folien duplizieren, Folien aus Gliederung…, Folien wiederverwenden… |
| Layout ▾ [OA] | Layoutkatalog |
| Zurücksetzen [FF] | |
| Abschnitt ▾ [TA] | Abschnitt hinzufügen, umbenennen, entfernen; Alle Abschnitte entfernen; Alle reduzieren; Alle erweitern |

Layouts des Designs „Office“: Titelfolie, Titel und Inhalt,
Abschnittsüberschrift, Zwei Inhalte, Vergleich, Nur Titel, Leer, Inhalt mit
Überschrift, Bild mit Überschrift.

**Schriftart** [ZF], Gruppenpfeil: Schriftart… [TC] → [4.1](#41-schriftart)

| Befehl | Inhalt |
|---|---|
| Schriftart ▾ [SC], Schriftgrad ▾ [HC] | Eingabefelder mit Liste |
| Vergrößern [SV], Verkleinern [J], Formatierung löschen [Q] | |
| Fett [1], Kursiv [21], Unterstreichen [3], Schatten [5], Durchstreichen [4] | |
| Zeichenabstand ▾ [6] | Sehr eng, Eng, Normal, Weit, Sehr weit, Weitere Abstände… |
| Groß-/Kleinschreibung ▾ [7] | Ersten Buchstaben im Satz großschreiben; kleinbuchstaben; GROSSBUCHSTABEN; Ersten Buchstaben Im Wort Großschreiben; gROSS-/kLEINSCHREIBUNG umkehren |
| Texthervorhebungsfarbe ◨ [TF] | 15 Farben, Keine Farbe, Hervorheben beenden |
| Schriftfarbe ◨ [AC] | Farbwähler ([3](#3-wiederkehrende-bausteine)) |

**Absatz** [ZP], Gruppenpfeil: Absatz… [BA] → [4.2](#42-absatz)

| Befehl | Inhalt |
|---|---|
| Aufzählungszeichen ◨ [UL] | Keine, ausgefüllt rund, hohl rund, quadratisch, „Silbentrennung“ (Strich), Stern, Pfeil, Häkchen; Nummerierung und Aufzählungszeichen… |
| Nummerierung ◨ [AN] | Keine; 1. 2. 3.; 1) 2) 3); I. II. III.; Nummern in Klammern; a) b) c); a. b. c.; i. ii. iii.; Aufzählungszeichen und Nummerierung… |
| Einzug verkleinern [DI], vergrößern [ÄI] | Listenebene |
| Zeilenabstand ▾ [IZ] | 1; 1,5; 2; 2,5; 3; Zeilenabstandsoptionen… |
| Linksbündig [II], Zentriert [RZ], Rechtsbündig [RE], Blocksatz [OL] | |
| Spalten ▾ [HS] | Eine, Zwei, Drei Spalten; Mehr Spalten… |
| Textrichtung ▾ [MT] | Horizontal, um 90° drehen, um 270° drehen, Gestapelt, Weitere Optionen… |
| Text ausrichten ▾ [PE] | Oben, Mitte, Unten, Weitere Optionen… |
| In SmartArt konvertieren ▾ [NI] | 20 Layouts, Weitere SmartArt-Grafiken… |

**Zeichnen** [ZD], Gruppenpfeil: Objekt formatieren… [BB]

| Befehl | Inhalt |
|---|---|
| Formen ▾ [23] | Formenkatalog ([3](#3-wiederkehrende-bausteine)) |
| Anordnen ▾ [G] | *Sortieren:* In den Vordergrund, In den Hintergrund, Ebene nach vorne, Ebene nach hinten. *Gruppieren:* Gruppieren, Gruppierung aufheben, wiederherstellen. *Positionieren:* Ausrichten ▸, Drehen ▸, Auswahlbereich… |
| Schnellformatvorlagen ▾ [NC] | 6 Zeilen × 7 Farben: Farbige Kontur; Farbige Füllung; Helle Kontur mit Füllung; Subtiler, Moderater, Intensiver Effekt |
| Fülleffekt ◨ [Ü], Formkontur ◨ [V2] | Farbwähler |
| Formeffekte ▾ [MO] | Voreinstellung, Schatten, Spiegelung, Leuchteffekt, Weiche Kanten, Abschrägung, 3D-Drehung |

**Weitere Gruppen in Microsoft 365**

| Befehl | Inhalt |
|---|---|
| Diktieren ‡ (Gruppe „Stimme“) | Mikrofon; Alt+' setzt fort; Sprachbefehle wie „Neue Zeile“ |
| Entwurfsvorschläge ‡ | öffnet den Bereich „Entwurfsempfehlungen“; je nach Lizenz auf „Start“ oder „Entwurf“ |
| Add-Ins † | ersetzt „Add-Ins abrufen“ und „Meine Add-Ins“ unter Einfügen |

**Bearbeiten** [ZN]: Suchen… [US] (Strg+F) · Ersetzen ◨ [RP] (Strg+H;
Ersetzen…, Schriftarten ersetzen…) · Markieren ▾ [Ö] (Alles markieren, Objekte
auswählen, Auswahlbereich…)

### 2.2 Einfügen [I]

| Gruppe | Befehl | Inhalt |
|---|---|---|
| Folien | Neue Folie ◨ [SI] | wie unter Start |
| Tabellen | Tabelle ▾ [LA] | Raster 10 × 8 zum Aufziehen, Tabelle einfügen…, Tabelle zeichnen, Excel-Kalkulationstabelle |
| Bilder | Bilder ▾ [B] | Dieses Gerät…, Archivbilder…, Onlinebilder… |
| | Screenshot ▾ [C] | Verfügbare Fenster, Bildschirmausschnitt |
| | Fotoalbum ◨ [F] | Neues Fotoalbum…, Fotoalbum bearbeiten… |
| Illustrationen | Formen ▾ [2] | Formenkatalog |
| | Piktogramme [S1], 3D-Modelle ◨ [S3] (Dieses Gerät…, Archiv-3D-Modelle…) | |
| | SmartArt… [M], Diagramm… [I] | |
| Add-Ins | Add-Ins abrufen [AI], Meine Add-Ins ◨ [AP] | |
| Links | Zoom ▾ [Y1] | Zusammenfassungszoom, Abschnittszoom, Folienzoom |
| | Link [H1] (Strg+K), Aktion [T] | |
| Kommentare | Kommentar [N] | |
| Text | Textfeld [LT], Kopf- und Fußzeile… [KO], WordArt ▾ [W], Datum und Uhrzeit… [D], Foliennummer [H2], Objekt… [9] | |
| Symbole | Formel ◨ [A1] | Kreisoberfläche, Binomischer Lehrsatz, Erweiterung einer Summe, Fourierreihe, Satz des Pythagoras, Quadratische Gleichung, Taylorentwicklung, 2 trigonometrische Identitäten; Neue Formel einfügen, Freihandgleichung |
| | Symbol… [SY] | |
| Medien | Video ▾ [V] | Dieses Gerät…, Archiv-Videos…, Onlinevideos… |
| | Audio ▾ [U] | Audio auf meinem Computer…, Audio aufzeichnen… |
| | Bildschirmaufzeichnung… [R] | |
| Kamera ‡ | Cameo | Live-Kamerabild als Objekt auf der Folie |
| Formulare ‡ | Formulare | Bereich „Meine Formulare“: Neues Formular, Neues Quiz, Einfügen, Bearbeiten |

### 2.3 Entwurf [U]

| Gruppe | Befehl | Inhalt |
|---|---|---|
| Designs | Designkatalog [G] | Office, Facette, Fetzen, Integral, Ion, Ion-Sitzungssaal, Katalog, Organisch, Rückblick, Segment, Ausschnitt, Aussicht, Badge, Basis, Berlin, Damast, Dividende, Gebändert, Holzart, Kondensstreifen, Metropolitan, Netz, Paket, Rahmen, Savon, Schaltkreis, Schiefer, Tropfen, Wichtiges Ereignis, Zitierfähig; Nach Designs suchen…, Aktuelles Design speichern… |
| Varianten | Variantenkatalog [V] | 4 Varianten; Farben ▸, Schriftarten ▸, Effekte ▸, Hintergrundformate ▸ |
| Anpassen | Foliengröße ▾ [Ö] | Standard (4:3), Breitbild (16:9), Benutzerdefinierte Foliengröße… |
| | Hintergrund formatieren [H] | Aufgabenbereich |
| Designer ‡ | Entwurfsvorschläge | Bereich „Entwurfsempfehlungen“ |

‡ Seit Juli 2026 ist das Register vereinfacht: Farben, Schriftarten, Effekte,
Hintergrundformate und Layout liegen direkt im Menüband statt unter „Varianten“.
Dazu 13 neue Designs; ältere sind über „Datei“ weiter auffindbar. Die genaue
Gruppierung ist nicht belegt.

### 2.4 Übergänge [Ä]

| Gruppe | Befehl |
|---|---|
| Vorschau | Vorschau [V] |
| Übergang zu dieser Folie | Übergangskatalog [Ü], Effektoptionen ▾ [E] (abhängig vom Übergang) |
| Anzeigedauer | Sound ▾ [S] („[Ohne Sound]“) · Dauer [D] (Sekunden, z. B. 02,00) · Auf alle anwenden [F] · Nächste Folie: ☑ Bei Mausklick [B], ☐ Nach [N] mit Zeitfeld 00:00,00 [A] |

| Kategorie | Übergänge |
|---|---|
| Dezent | Ohne, Morphen, Verblassen, Schieben, Wischen, Teilen, Anzeigen, Schnitt, Zufällige Balken, Form, Aufdecken, Bedecken, Blitz |
| Spektakulär | Umfallen, Verhängen, Vorhänge, Verwehen, Wegziehen, Zersplittern, Zerknüllen, Blatt abziehen, Seite einrollen, Papierflieger, Origami, Auflösen, Schachbrett, Jalousie, Uhr, Wellen, Bienenwabe, Glitzern, Wirbel, Fetzen, Wechseln, Spiegeln, Katalog, Würfel, Türen, Kästchen, Kamm, Zoom, Zufällig |
| Dynamischer Inhalt | Schwenken, Riesenrad, Förderband, Drehen, Fenster, Orbit, Hindurchfliegen |

### 2.5 Animationen [V]

| Gruppe | Befehl |
|---|---|
| Vorschau | Vorschau ◨ [U] (Vorschau, AutoVorschau) |
| Animation | Animationskatalog [N] · Effektoptionen ▾ [E] · Gruppenpfeil: Weitere Optionen… [W] → [4.10](#410-effektoptionen-einer-animation) |
| Erweiterte Animation | Animation hinzufügen ▾ [Q] · Animationsbereich [I] · Trigger ▾ [T] · Animation übertragen [M] |
| Anzeigedauer | Start ▾ [S] · Dauer [D] · Verzögerung · Animation neu anordnen: Früher, Später |

| Art | Effekte im Katalog |
|---|---|
| Ohne | Ohne |
| Eingang | Erscheinen, Verblassen, Einfliegen, Hineinschweben, Teilen, Wischen, Form, Rad, Zufällige Balken, Wachsen und Bewegen, Zoom, Drehen, Springen |
| Hervorhebung | Impuls, Farbimpuls, Schwanken, Rotieren, Vergrößern/Verkleinern, Durchtränken, Verdunkeln, Erhellen, Transparent, Objektfarbe, Komplementärfarbe, Linienfarbe, Füllfarbe, Pinselfarbe, Schriftfarbe, Unterstreichen, Deutlicher Blitz, Fett anzeigen, Welle |
| Ausgang | Verschwinden, Verblassen, Hinausfliegen, Herausschweben, Teilen, Wischen, Form, Rad, Zufällige Balken, Verkleinern und Drehen, Zoom, Drehen, Springen |
| Animationspfade | Linien, Bögen, Wendungen, Formen, Schleifen, Benutzerdefinierter Pfad |

Darunter: Weitere Eingangs-, Hervorhebungs-, Ausgangseffekte…, Weitere
Animationspfade… ([4.11](#411-weitere-effekte)), OLE-Aktionsarten….

### 2.6 Bildschirmpräsentation [L]

| Gruppe | Befehl |
|---|---|
| Bildschirmpräsentation starten | Von Beginn an [V] · Ab aktueller Folie [T] · Benutzerdefinierte Bildschirmpräsentation ▾ [E] (Zielgruppenorientierte Präsentationen…) |
| Einrichten | Bildschirmpräsentation einrichten… [I] · Folie ausblenden [F] · Anzeigedauern testen [U] · Bildschirmpräsentation aufzeichnen ◨ [B] (ab aktueller Folie, von Anfang an, Löschen) · ☑ Kommentare wiedergeben [K] · ☑ Anzeigedauern verwenden [N] · ☑ Mediensteuerelemente anzeigen [D] |
| Bildschirme | Bildschirm ▾ [L] („Automatisch“) · ☑ Referentenansicht [R] |
| Proben ‡ | Mit Coach proben (Dialog „Probe starten“, ☐ Echtzeitfeedback; danach Probenbericht). Laut Hilfe nur bei englischer Sprache. |
| Untertitel ‡ | Untertiteleinstellungen (gesprochene Sprache, Untertitelsprache, Position „Unter der Folie“, weitere Einstellungen) · ☐ Immer Untertitel verwenden. In der Show: „Untertitel umschalten“ (J) |

### 2.7 Überprüfen [P]

| Gruppe | Befehl |
|---|---|
| Rechtschreibung | Rechtschreibung… · Thesaurus… |
| Barrierefreiheit | Barrierefreiheit überprüfen ◨ (Alternativtext, Lesereihenfolgebereich, Optionen: Erleichterte Bedienung) |
| Einblicke | Suchen (intelligente Suche) |
| Sprache | Übersetzen · Sprache ▾ (Sprache für die Korrekturhilfen festlegen…, Spracheinstellungen…) |
| Kommentare | Neuer Kommentar · Löschen ◨ · Zurück · Weiter · Kommentare anzeigen ◨ (Kommentarbereich, Markup anzeigen) |
| Vergleichen | Vergleichen · Annehmen ◨ · Ablehnen ◨ · Zurück · Weiter · Überarbeitungsbereich · Bearbeitung beenden |
| Freihand | Freihand ausblenden ◨ |
| OneNote | Verknüpfte Notizen |

‡ Microsoft 365 verwendet **moderne Kommentare**: Verfassen mit „Posten“,
Antworten in Diskussionen, Erwähnungen und Aufgaben („Zuweisen an“, „Aufgabe
auflösen“), erledigte Diskussionen bleiben im Kommentarbereich. „Kommentare
anzeigen“ enthält „Erweitertes Markup anzeigen“. Die Barrierefreiheitsprüfung
öffnet zusätzlich ein eigenes Register mit den Korrekturbefehlen.

### 2.8 Ansicht [F]

| Gruppe | Befehl |
|---|---|
| Präsentationsansichten | Normal · Gliederungsansicht · Foliensortierung · Notizenseite · Leseansicht |
| Masteransichten | Folienmaster · Handzettelmaster · Notizenmaster |
| Anzeigen | ☐ Lineal · ☐ Gitternetzlinien · ☐ Führungslinien · Notizen (an) · Gruppenpfeil: Rastereinstellungen… |
| Zoom | Zoom… · An Fenster anpassen |
| Farbe/Graustufe | Farbe · Graustufe · Schwarzweiß |
| Fenster | Neues Fenster · Alle anordnen · Überlappend · Teilung verschieben · Fenster wechseln ▾ |
| Makros | Makros |

### 2.9 Aufzeichnen [Y1] und Hilfe [H]

| Gruppe | Befehl |
|---|---|
| Aufzeichnen ‡ | Neue Aufzeichnung: ab aktueller Folie oder von Anfang an (öffnet das Aufzeichnungsfenster) |
| Inhalt | Screenshot ▾ · Cameo ‡ |
| Medien automatisch wiedergeben | Bildschirmaufzeichnung · Video · Audio ▾ |
| Speichern | Als Bildschirmpräsentation speichern · Als Video exportieren |
| Hilfe | Hilfe · Support kontaktieren… · Feedback · Schulung anzeigen |

‡ **Aufzeichnungsfenster** (ersetzt den Ablauf von 2021):

- Zwei Ansichten, oben umschaltbar: **Aufzeichnen** und **Exportieren**.
- Teleprompter mit den Notizen über der Folienvorschau und automatischem Bildlauf;
  auch als Referentenansicht (Auswahl „Ansichten“ unten rechts).
- Auswahl „Kameramodus“, „Hintergrund weichzeichnen“.
- Löschen, „Auf Cameo zurücksetzen“, Zeitleiste mit Wiedergeben/Anhalten.
- Export: MP4 in 1080p; „Export anpassen“ führt zu Datei → Exportieren.

### 2.10 Kontextregister

Sie erscheinen nur bei passender Auswahl.

| Auswahl | Register |
|---|---|
| Form, Textfeld | Formformat |
| Bild | Bildformat |
| Tabelle | Tabellenentwurf, Layout |
| Diagramm | Diagrammentwurf, Format |
| SmartArt | SmartArt-Design, Format |
| Kamerabild (Cameo) ‡ | Kameraformat: Vorschau, Kamerastile, Kameraform, Kamerarahmen, Kameraeffekte |
| Audio | Audioformat, Wiedergabe |
| Video | Videoformat, Wiedergabe |

‡ Microsofts Hilfe nennt teils andere Namen („SmartArt-Entwurf“,
„Diagrammdesign“, „Tabellenlayout“); die Tabellen verwenden die ausgelesenen.

Gemeinsame Gruppen, unten nur noch mit Namen genannt:

- **Anordnen:** Ebene nach vorne ◨, Ebene nach hinten ◨, Auswahlbereich…,
  Ausrichten ▾, Gruppieren ▾, Drehen ▾.
  *Ausrichten:* links, horizontal zentrieren, rechts, oben, vertikal zentrieren,
  unten, horizontal verteilen, vertikal verteilen, An Folie ausrichten,
  Ausgewählte Objekte ausrichten. *Drehen:* 90° rechts, 90° links, vertikal
  umdrehen, horizontal spiegeln, Weitere Drehungsoptionen….
- **Größe:** Höhe, Breite; Gruppenpfeil: Größe und Position….
- **Formenarten:** Schnellformatvorlagen, Fülleffekt ◨, Formkontur ◨,
  Formeffekte ▾; Gruppenpfeil: Objekt formatieren….
- **WordArt-Formate:** Schnellformatvorlagen, Textfüllung ◨, Textkontur ◨,
  Texteffekte ▾ (Schatten, Spiegelung, Leuchten, Abschrägung, 3D-Drehung,
  Transformieren); Gruppenpfeil: Texteffekte formatieren….
- **Barrierefreiheit:** Alternativtext.

**Formformat:** Formen einfügen (Formenkatalog, Form bearbeiten ▾: Form ändern,
Punkte bearbeiten, Verbindungen neu erstellen · Textfeld · Formen
zusammenführen ▾) · Formenarten · WordArt-Formate · Barrierefreiheit · Anordnen ·
Größe.

**Bildformat:**

| Gruppe | Befehl | Inhalt |
|---|---|---|
| Anpassen | Freistellen | |
| | Korrekturen ▾ | Schärfen/Weichzeichnen: −50 % bis +50 % in 25er-Schritten; Helligkeit/Kontrast: je −40 % bis +40 % in 20er-Schritten |
| | Farbe ▾ | Sättigung 0, 33, 66, 100, 200, 300, 400 %; Temperatur 4700 bis 11200 K; Neu einfärben (Graustufe, Sepia, Ausgeblichen, Schwarzweiß 25/50/75 %, Akzentfarben dunkel/hell) |
| | Künstlerische Effekte ▾ | 23 Effekte (Markierung, Bleistiftskizze … Leuchteffekt Ränder), Optionen… |
| | Transparenz ▾ | 0, 15, 30, 50, 65, 80, 95 %; Optionen… |
| | Bilder komprimieren… | [4.9](#49-bilder-medien-und-objekte) |
| | Bild ändern ▾ | Aus Datei, Archivbildern, Onlinequellen, Piktogrammen, Zwischenablage |
| | Bild zurücksetzen ◨ | auch „Bild und Größe zurücksetzen“ |
| Bildformatvorlagen | Katalog, Bildrahmen ◨, Bildeffekte ▾, Bildlayout ▾ (30 SmartArt-Layouts); Gruppenpfeil: Bild formatieren | |
| Barrierefreiheit, Anordnen | wie oben | |
| Größe | Zuschneiden ◨ | Zuschneiden, Auf Form zuschneiden, Seitenverhältnis, Ausfüllen, Einpassen; dazu Höhe und Breite |

**Tabellenentwurf:**

| Gruppe | Befehl |
|---|---|
| Tabellenformatoptionen | ☑ Überschrift · ☐ Ergebniszeile · ☑ Gebänderte Zeilen · ☐ Erste Spalte · ☐ Letzte Spalte · ☐ Gebänderte Spalten |
| Tabellenformatvorlagen | Katalog (Keine Formatvorlage kein Raster, Tabellenraster; Helle, Mittlere, Dunkle Formatvorlagen je mit Akzentfarben) · Schattierung ◨ · Rahmen ◨ · Effekte ▾ (Zellenabschrägung, Schatten, Spiegelung) |
| WordArt-Formate | wie oben |
| Rahmenlinien zeichnen | Stiftart ▾ · Stiftstärke ▾ (1 pt) · Stiftfarbe ◨ · Tabelle zeichnen · Radierer |

*Rahmen:* Kein, Alle, außen, innen, oben, unten, links, rechts, horizontal
innen, vertikal innen, diagonal nach unten, diagonal nach oben.

**Layout (Tabelle):**

| Gruppe | Befehl |
|---|---|
| Tabelle | Auswählen ▾ · Gitternetzlinien anzeigen |
| Zeilen und Spalten | Löschen ▾ (Spalten, Zeilen, Tabelle) · Darüber, Darunter, Links, Rechts einfügen |
| Zusammenführen | Zellen verbinden · Zellen teilen… |
| Zellengröße | Höhe, Breite, Zeilen verteilen †, Spalten verteilen |
| Ausrichtung | links, zentriert, rechts; oben, vertikal zentriert, unten · Textrichtung ▾ · Zellenbegrenzungen ▾ (Normal, Keine, Schmal, Breit, Benutzerdefinierte Seitenränder…) |
| Tabellengröße | Höhe, Breite, ☐ Seitenverhältnis sperren |
| Anordnen | wie oben |

**Diagrammentwurf:**

| Gruppe | Befehl |
|---|---|
| Diagrammlayouts | Diagrammelement hinzufügen ▾ (Achsen, Achsentitel, Diagrammtitel, Datenbeschriftungen, Datentabelle, Fehlerindikatoren, Gitternetzlinien, Legende, Linien, Trendlinie, Pos./Neg. Abweichung) · Schnelllayout ▾ (Layout 1–11) |
| Diagrammformatvorlagen | Farben ändern ▾ (4 bunte, 13 einfarbige Paletten) · Katalog (Formatvorlage 1–14) |
| Daten | Daten auswählen… · Daten bearbeiten ◨ (auch in Excel) · Daten aktualisieren |
| Typ | Diagrammtyp ändern… |

**Format (Diagramm):** Aktuelle Auswahl (Elementliste, Auswahl formatieren, Auf
Formatvorlage zurücksetzen) · Formen einfügen (Formen, Form ändern) ·
Formenarten · WordArt-Formate · Barrierefreiheit · Anordnen · Größe.

**SmartArt-Design:**

| Gruppe | Befehl |
|---|---|
| Grafik erstellen | Form hinzufügen ◨ (danach, davor, darüber, darunter, Assistent) · Aufzählungszeichen hinzufügen · Textbereich · Höher stufen · Tiefer stufen · Von rechts nach links · Nach oben · Nach unten · Layout ▾ |
| Layouts | Katalog „Layout ändern“ |
| SmartArt-Formatvorlagen | Farben ändern ▾ (Primärdesignfarben, Bunt, Akzent 1–6; Bilder neu einfärben) · Katalog (Einfache Füllung, Weiße Kontur, Subtiler, Moderater, Intensiver Effekt; 3D: Poliert, Abgesenkt, Cartoon, Pulver, Backsteinszene, Flache Szene, Metallische Szene, Sonnenuntergang, Vogelperspektive) |
| Zurücksetzen | Grafik zurücksetzen · Konvertieren ▾ (in Text, in Formen) |

**Format (SmartArt):** Formen (In 2D bearbeiten, Form ändern, Größer, Kleiner) ·
Formenarten · WordArt-Formate · Barrierefreiheit · Anordnen · Größe.

**Audioformat:** wie Bildformat, ohne Transparenz und Barrierefreiheit (es
formatiert das Lautsprechersymbol).

**Videoformat:** Vorschau (Wiedergabe) · Anpassen (Korrekturen, Farbe,
Vorschaubild, Entwurf zurücksetzen) · Videoeffekte (Katalog, Videoform,
Videorahmen, Videoeffekte) · Barrierefreiheit · Anordnen · Größe (Zuschneiden).

**Wiedergabe:**

| Gruppe | Audio | Video |
|---|---|---|
| Vorschau | Wiedergabe | Wiedergabe |
| Sprungmarken | hinzufügen, entfernen | hinzufügen, entfernen |
| Bearbeiten | Audio kürzen…, Einblenden, Ausblenden | Video kürzen…, Einblenden, Ausblenden |
| Optionen | Lautstärke ▾ (Niedrig, Mittel, Hoch, Stumm) · Start ▾ („Beim Daraufklicken“) · ☐ Folienübergreifend · ☐ Endlos · ☐ Bei Präsentation ausblenden · ☐ Zurückspulen | Lautstärke ▾ · Start ▾ · ☐ Vollbild · ☐ Ausblenden ohne Wiedergabe · ☐ Endlos · ☐ Zurückspulen |
| Sonstiges | Audioeffekte: Kein Effekt, Im Hintergrund wiedergeben; Untertitel einfügen ‡ | Untertitel einfügen ◨ ‡ (2021: „Beschriftungen“) |

‡ „Untertitel einfügen“ öffnet einen Dateidialog für VTT und SRT; das Menü
enthält auch „Alle Untertitel entfernen“.

### 2.11 Masteransichten

Die Masteransicht fügt ein eigenes Register [O] mit „Masteransicht schließen“
hinzu. Allen gemeinsam: Designs ▾; Hintergrund mit Farben ▾, Schriftarten ▾,
Effekte ▾, Hintergrundformate ▾, ☐ Hintergrundgrafiken ausblenden, Hintergrund
formatieren….

| Register | Eigene Gruppen |
|---|---|
| Folienmaster | Master bearbeiten: Folienmaster einfügen, Layout einfügen, Löschen, Umbenennen, Beibehalten · Masterlayout: Masterlayout…, Platzhalter einfügen ◨, ☑ Titel, ☑ Fußzeilen · Größe: Foliengröße ▾ |
| Handzettelmaster | Seite einrichten: Handzettelausrichtung, Foliengröße, Folien pro Seite · Platzhalter: ☑ Kopfzeile, Fußzeile, Datum, Seitenzahl |
| Notizenmaster | Seite einrichten: Notizenseitenausrichtung, Foliengröße · Platzhalter: ☑ Kopfzeile, Folienbild, Fußzeile, Datum, Textkörper, Seitenzahl |

‡ Im Folienmaster bietet „Platzhalter einfügen“ zusätzlich den Platzhalter
„Cameo“.

### 2.12 Neu in Microsoft 365

**Register „Zeichnen“ ‡** (bei Touchgeräten automatisch, sonst über Optionen →
Menüband anpassen):

| Bereich | Inhalt |
|---|---|
| Zeichentools | Auswahl, Lasso, Radierer ▾ (vier Varianten), Stifte, Bleistift, Textmarker; je Stift ▾ Stärke, Farbe, Weitere Farben, Effekte (Regenbogen, Galaxie, Lava, Ozean, Rotgold, Gold, Silber, Bronze) |
| Konvertieren | Freihand in Form, Freihand in Mathematik |
| Weitere | Lineal, Freihandwiedergabe (nur Normalansicht) |

Die Zuordnung zu Gruppen außer „Zeichentools“ ist †.

## 3. Wiederkehrende Bausteine

### Farbwähler

Designfarben (10 Spalten: Hintergrund 1, Text 1, Hintergrund 2, Text 2, Akzent
1–6; darunter je 5 Helligkeitsstufen) · Standardfarben (10) † · Zuletzt
verwendet † · „Keine Füllung/Kontur“ · Weitere Farben… · Pipette. Bei Füllung
zusätzlich Bild, Farbverlauf, Struktur †; bei Kontur Stärke, Skizziert, Striche,
Pfeile †.

**Dialog „Farben“**, Register:

- *Standard:* Wabenraster, Graustufenreihe; Vorschau „Neu/Aktuell“; OK,
  Abbrechen.
- *Benutzerdefiniert:* Farbfeld mit Helligkeitsregler; Farbmodell (RGB
  voreingestellt, HSL †); Rot, Grün, Blau; Hex.

### Formenkatalog

| Kategorie | Formen |
|---|---|
| Zuletzt verwendet | wechselnd |
| Linien | Linie, Linienpfeil, Doppelpfeil, Verbinder gewinkelt (ohne, mit Pfeil, Doppelpfeil), Verbinder gekrümmt (ohne, mit Pfeil, Doppelpfeil), Kurve, Freihandform, Skizze |
| Rechtecke | Rechteck; abgerundete Ecken; eine, obere, diagonale Ecken abgeschnitten; eine abgerundet, eine abgeschnitten; eine, obere, diagonale Ecken abgerundet |
| Standardformen | Textfeld, Ellipse, Dreiecke, Parallelogramm, Trapez, Raute, Vielecke (5–8, 10, 12), Teilkreis, Sehne, Träne, Rahmen, Halber Rahmen, L-Form, Diagonaler Streifen, Kreuz, Zierrahmen, Zylinder, Würfel, Abgeschrägt, Ring, Verbotsymbol, Halbbogen, Gefaltete Ecke, Smiley, Herz, Gewitterblitz, Sonne, Mond, Wolke, Bogen, Klammern |
| Blockpfeile, Formelformen, Flussdiagramm, Sterne und Banner, Legenden, Interaktive Schaltflächen † | |

## 4. Dialoge

Klassische Dialoge haben unten **OK** und **Abbrechen**, sofern nichts anderes
genannt ist. Unterstrichene Buchstaben sind Alt-Kürzel.

### 4.1 Schriftart

Register **Schriftart** (Alt+S):

- Schriftart für westlichen Text (Alt+W, „+Textkörper“), Schriftschnitt (Alt+C,
  „Standard“), Schriftgrad (Alt+G, 18)
- *Gesamten Text:* Schriftfarbe (Alt+I), Unterstreichung (Alt+N, „(ohne)“),
  Unterstreichungsfarbe (Alt+U)
- *Effekte:* ☐ Durchgestrichen (D) · ☐ Doppelt durchgestrichen (L) · ☐
  Hochgestellt (H) · ☐ Tiefgestellt (T) · Abstand (A, 0 %) · ☐ Kapitälchen (K) ·
  ☐ Großbuchstaben · ☐ Zeichenhöhe angleichen (Z)

Register **Zeichenabstand** (Alt+B): Abstand (Normal, Erweitert †, Verengt †) ·
Innerhalb von … Pt. · ☑ Unterschneidung ab 12 Punkt.

### 4.2 Absatz

- *Allgemein:* Ausrichtung (Links)
- *Einzug:* Vor Text (0 cm) · Sondereinzug ((ohne), Erste Zeile †, Hängend †) ·
  um … cm
- *Abstand:* Vor, Nach (0 pt) · Zeilenabstand (Einfach, 1,5 Zeilen †, Doppelt †,
  Genau †, Mehrere †) · Maß
- Schaltfläche **Tabstopps…** †: Tabstoppposition, Standardtabstopps,
  Ausrichtung (links, zentriert, rechts, dezimal), Liste; Festlegen, Löschen,
  Alle löschen.

### 4.3 Nummerierung und Aufzählungszeichen

| Register | Inhalt |
|---|---|
| Aufzählungszeichen | 8 Kacheln (Keine + 7 Zeichen) · Größe 100 % von Text · Farbe · Bild… · Anpassen… (Symboldialog) · Zurücksetzen |
| Nummerierung | 8 Kacheln · Größe 100 % von Text · Farbe · Beginnen bei 1 · Zurücksetzen |

**Spalten:** Zahl (1), Abstand (0 cm).

### 4.4 Suchen und Ersetzen

| Dialog | Felder | Schaltflächen |
|---|---|---|
| Suchen | Suchen nach · ☐ Groß-/Kleinschreibung beachten · ☐ Nur ganzes Wort | Weitersuchen, Schließen, Ersetzen… |
| Ersetzen | Suchen nach · Ersetzen durch · dieselben Kästchen | Weitersuchen, Schließen, Ersetzen, Alle ersetzen |
| Schriftart ersetzen | Ersetzen · Durch | Ersetzen, Schließen |

### 4.5 Einfügen

**Inhalte einfügen:** Quelle · ◉ Einfügen / ○ Verknüpfung einfügen · Liste „Als“
(je nach Zwischenablage) · Erklärung „Ergebnis“ · ☐ Als Symbol anzeigen.

**Tabelle einfügen:** Spaltenanzahl (5), Zeilenanzahl (2).

**Zellen teilen:** Spaltenanzahl (2), Zeilenanzahl (1).

**Zellentextlayout:** Vertikale Ausrichtung (Oben), Textrichtung (Horizontal);
Innenrand Links, Rechts, Oben, Unten; Vorschau.

**SmartArt-Grafik auswählen:** Kategorien Alle, Liste, Prozess, Zyklus,
Hierarchie, Beziehung, Matrix, Pyramide, Grafik · Kacheln · Vorschau mit
Beschreibung †.

**Diagramm einfügen / Diagrammtyp ändern:** Kategorien Zuletzt verwendet,
Vorlagen, Säule, Linie, Kreis, Balken, Fläche, Punkt (XY), Karte, Kurs,
Oberfläche, Netz, Treemap, Sunburst, Histogramm, Kastengrafik, Wasserfall,
Trichter, Kombi · Untertypen als Symbole (bei Säule: gruppiert, gestapelt,
gestapelt 100 %, dieselben in 3D, 3D-Säulen) · Vorschau. „Einfügen“ öffnet ein
Datenblatt aus Excel.

**Objekt einfügen:** ◉ Neu erstellen / ○ Aus Datei erstellen · Objekttyp (Liste
der registrierten OLE-Typen) · Ergebnis · ☐ Als Symbol anzeigen.

**Symbol** (vergrößerbar): Schriftart („(normaler Text)“) · Subset · Zeichenraster
· Zuletzt verwendete Symbole · Unicodename · Zeichencode · von (Unicode hex) ·
**Einfügen**, Abbrechen.

**Datum und Uhrzeit:** Verfügbare Formate (z. B. 27.12.2026; Sonntag, 27.
Dezember 2026; 27/12/26; 27. Dezember 2026; 26-12-27; Dezember 26; Dez-26; mit
Uhrzeit; nur Uhrzeit; Jahr) · Sprache · Kalendertyp · ☐ Automatisch
aktualisieren · Standard….

**Kopf- und Fußzeile:**

| Register „Folie“ | Register „Notizen und Handzettel“ |
|---|---|
| ☐ Datum und Uhrzeit: ◉ Automatisch aktualisieren (Format, Sprache, Kalendertyp) / ○ Fest | dasselbe |
| ☐ Foliennummer | ☑ Seitenzahl |
| ☐ Fußzeile mit Textfeld | ☐ Kopfzeile, ☐ Fußzeile mit Textfeld |
| ☐ Auf Titelfolie nicht anzeigen | — |
| Vorschau; **Übernehmen**, **Für alle übernehmen**, Abbrechen | Vorschau; Für alle übernehmen, Abbrechen |

**Folienzoom / Zusammenfassungszoom einfügen:** Folien mit Kontrollkästchen ·
Zähler „0 Folien ausgewählt“ · **Einfügen**, Abbrechen.

**Fotoalbum:** *Albuminhalt:* Bild aus Datei/Datenträger…, Neues Textfenster,
☐ Beschriftung unter allen Bildern, ☐ Alle schwarzweiß, Liste mit Reihenfolge und
Entfernen, Vorschau mit Drehen, Kontrast, Helligkeit. *Albumlayout:* Bildlayout
(An Folie anpassen), Fensterform (Rechteck), Design + Durchsuchen… ·
**Erstellen**, Abbrechen.

### 4.6 Links und Aktionen

**Link einfügen** (mit „Anzuzeigender Text“ und „QuickInfo…“):

| Ziel links | Inhalt |
|---|---|
| Datei oder Webseite | Suchen in; Aktueller Ordner, Besuchte Webseiten, Zuletzt verwendet; Adresse; Textmarke… |
| Aktuelles Dokument | Baum: Erste, Letzte, Nächste, Vorherige Folie, Folientitel, Zielgruppenpräsentationen †; Folienvorschau; ☐ Anzeigen und zurück |
| Neues Dokument erstellen | Name; Vollständiger Pfad, Ändern…; ○ später / ◉ jetzt bearbeiten |
| E-Mail-Adresse | E-Mail-Adresse, Betreff, Zuletzt verwendete Adressen |

**Aktionseinstellungen:** Register **Mausklick** und **Maus ruhen lassen auf**,
je: ◉ Keine · ○ Hyperlink zu (Liste) · ○ Programm ausführen (Pfad,
Durchsuchen…) · ○ Makro ausführen · ○ Objektaktion · ☐ Sound wiedergeben (Liste) ·
☐ Beim Klicken bzw. bei Mouseover markieren.

### 4.7 Foliengröße, Zoom, Raster

**Foliengröße:** Papierformat (Breitbild) · Breite 33,867 cm, Höhe 19,05 cm ·
Nummerierung beginnt bei (1) · Ausrichtung Folien (◉ Querformat) · Ausrichtung
Notizen, Handzettel, Gliederung (◉ Hochformat). Beim Verkleinern folgt die
Rückfrage „Maximieren“ oder „Passend skalieren“ †.

**Zoom:** ◉ Anpassen, 400, 200, 100, 66, 50, 33 % · Prozent.

**Raster und Führungslinien:** ☐ Objekte am Raster ausrichten · Abstand (5 Linien
pro cm) · ☐ Raster anzeigen · ☐ Führungslinien anzeigen · ☑ Intelligente
Führungslinien · Als Standard festlegen.

### 4.8 Bildschirmpräsentation

**Bildschirmpräsentation einrichten:**

| Block | Inhalt |
|---|---|
| Art der Präsentation | ◉ durch einen Redner (Vollbild) · ○ durch eine Einzelperson (Fenster) · ○ an einem Kiosk (Vollbild) |
| Anzeigeoptionen | ☐ Wiederholen bis Esc · ☐ ohne Kommentar · ☐ ohne Animation · ☐ Hardwarebeschleunigung deaktivieren · Stiftfarbe (rot) · Laserpointerfarbe (rot) |
| Folien anzeigen | ◉ Alle · ○ Von … bis … · ○ Zielgruppenorientierte Präsentation |
| Nächste Folie | ○ Manuell · ◉ Anzeigedauer verwenden, wenn vorhanden |
| Mehrere Monitore | Bildschirm (Automatisch) · Auflösung · ☑ Referentenansicht |

**Zielgruppenorientierte Präsentationen:** Liste; Neu…, Bearbeiten…, Entfernen,
Kopieren, Vorführen, Schließen. *Definieren:* Name · Folien links, Hinzufügen,
rechts die Auswahl mit Nach oben, Entfernen, Nach unten.

### 4.9 Bilder, Medien und Objekte

**Bilder komprimieren:** ☑ Nur für dieses Bild · ☑ Zugeschnittene Bereiche
löschen · Auflösung: High Fidelity, HD (330 ppi), Drucken (220), Web (150),
E-Mail (96), ◉ Standardauflösung.

**Audio/Video kürzen:** Name, Dauer, Zeitachse mit zwei Marken, Startzeit,
Endzeit, Vorheriges Bild, Wiedergabe, Nächstes Bild.

**Sound aufzeichnen:** Name („Aufgezeichneter Sound“), Gesamtlänge, Wiedergabe,
Beenden, Aufzeichnen.

### 4.10 Effektoptionen einer Animation

Titel = Effektname; Beispiel „Einfliegen“:

| Register | Inhalt |
|---|---|
| Effekt | Richtung (Von unten) · Gleiten Start, Gleiten Ende, Springen Ende (Regler, 0 Sek.) · Sound · Nach Animation (Nicht abblenden) · Text animieren · % Verzögerung zwischen Buchstaben |
| Anzeigedauer | Start (Beim Klicken) · Verzögerung (0 Sekunden) · Dauer (0,5 Sekunden, sehr schnell) · Wiederholen ((Keine)) · ☐ Zurückspulen · Trigger ⌄ |
| Textanimation | Text gruppieren (Als einzelnes Objekt) · ☐ Automatisch nach … Sekunden · ☑ Angefügte Form animieren · ☐ Umgekehrte Reihenfolge |

### 4.11 Weitere Effekte

Vier Dialoge gleicher Bauart, gegliedert in Einfach, Dezent, Klassisch,
Spektakulär, mit ☑ Effektvorschau. „Effekt hinzufügen/ändern“:

| Dialog | Effekte |
|---|---|
| Eingang | Blenden, Einfliegen, Erscheinen, Hineinblitzen, Karo, Kasten, Keil, Kreis, Manifestieren, Plus, Rad, Schachbrett, Streifen, Teilen, Wischen, Zufällige Balken · Ausdehnen, Drehen, Verblassen, Zoom · Abwärts schweben, Aufwärts schweben, Erheben, Komprimieren, Strecken, Um Zentrum drehen, Wachsen und Bewegen, Wirbeln, Zoom einfach · Abspann, Bumerang, Drehen einfach, Fallen lassen, Fegen, Gekrümmt nach oben, Schwimmen, Spiegeln, Spirale, Springen, Sprossenrad |
| Ausgang | Gegenstücke: Auflösen, Hervorblitzen, Hinausfliegen, Verschwinden, Hinabsinken, Dehnen, Reduzieren, Zusammenziehen, Spirale hinaus, Gekrümmt nach unten usw. |
| Hervorhebung | Füllfarbe, Linienfarbe, Rotieren, Schriftfarbe, Transparent, Vergrößern/Verkleinern · Deutlicher Blitz, Durchtränken, Erhellen, Impuls, Komplementärfarbe (1, 2), Kontrastfarbe, Objektfarbe, Pinselfarbe, Unterstreichen, Verdunkeln · Farbimpuls, Mit Farbe zunehmend, Schimmer, Schwanken · Blinken, Fett anzeigen, Welle |
| Animationspfad | *Einfach:* Vielecke, Sterne, Herz, Kreis, Halbmond, Träne usw. · *Linien und Kurven:* Links, Rechts, Nach oben, Nach unten, Bögen, Diagonalen, Wellen, Spiralen, Treppen, Zickzack usw. · *Spezial:* Acht, Bohne, Erdnuss, Neutron, Schleifen usw. |

Nicht anwendbare Effekte (z. B. textbezogene bei Formen ohne Text) sind grau.

### 4.12 Sprache, Makros, Master

**Sprache:** „Ausgewählten Text markieren als“ mit Sprachliste.

**Makro:** Makroname, Liste, Ausführen, Einzelschritt, Bearbeiten, Erstellen,
Löschen, Makro in, Beschreibung.

**Masterlayout:** ☑ Titel, Text, Datum, Foliennummer, Fußzeile.

**Layout umbenennen:** Layoutname; Umbenennen, Abbrechen.

### 4.13 Speichern, Schützen, Exportieren

**Speichern unter** ist der Dateidialog von Windows. Dateitypen:

| Gruppe | Typen |
|---|---|
| Präsentation | .pptx, .pptm, .ppt, .xml, Strict Open XML (.pptx), Bildpräsentation (.pptx), **.odp** |
| Vorlage, Design | .potx, .potm, .pot, .thmx |
| Bildschirmpräsentation, Add-In | .ppsx, .ppsm, .pps, .ppam, .ppa |
| Dokument, Gliederung | .pdf, .xps, .rtf |
| Video | .mp4, .wmv, .gif |
| Bild (je Folie) | .png, .jpg, .tif, .bmp, .wmf, .emf, .svg |

**Als PDF oder XPS veröffentlichen:** Dateidialog mit „Optimieren für“ und
„Optionen…“ † (Folienbereich, was veröffentlichen, Folienrahmen, ausgeblendete
Folien, Kommentare, PDF/A).

**Dokument verschlüsseln:** Kennwort mit Warnhinweis.

**Verpacken für CD:** CD-Name, Dateiliste, Hinzufügen…, Entfernen, Optionen…,
In Ordner kopieren…, Auf CD kopieren, Schließen.

**An Microsoft Word senden** (Handzettel): Notizen oder leere Linien neben bzw.
unter den Folien, Nur Gliederung · ◉ Einfügen / ○ Verknüpfen.

## 5. Aufgabenbereiche

Rechts angedockt, mit Titel, Menü ▾ und ×.

### 5.1 Form / Bild / Video / Diagramm formatieren

Kopf: **Formoptionen | Textoptionen** (beim Diagramm
**Diagrammoptionen | Textoptionen** und eine Elementliste). Darunter Symbole für
die Unterseiten, darunter aufklappbare Abschnitte.

**Füllung und Linie**

- *Füllung:* Keine, Einfarbig, Farbverlauf, Bild oder Textur, Muster,
  Folienhintergrund; Farbe, Transparenz
- *Linie:* Keine, Einfarbig, Farbverlauf; Farbe, Transparenz, Breite,
  Skizzenstil, Verbundtyp, Strichtyp, Abschlusstyp, Anschlusstyp, Start- und
  Endpfeil (Typ, Größe)
- Diagramm: zusätzlich „Automatisch“ und „Abgerundete Ecken“

**Effekte**

- *Schatten:* Voreinstellungen, Farbe, Transparenz, Größe, Weichzeichnen, Winkel,
  Abstand
- *Spiegelung*, *Leuchten* (Farbe), *Weiche Kanten*
- *3D-Format:* Abschrägung oben/unten (Breite, Höhe), Tiefe, Kontur, Material,
  Beleuchtung; Zurücksetzen
- *3D-Drehung* †

**Größe und Eigenschaften**

- *Größe:* Höhe, Breite, Drehung, Höhe/Breite skalieren (%), ☐ Seitenverhältnis
  sperren, ☐ Relativ zur Originalbildgröße, ☐ Optimal für Bildschirmpräsentation,
  Auflösung
- *Position:* horizontal und vertikal, jeweils „Von“ (obere linke Ecke …)
- *Textfeld:* Vertikale Ausrichtung, Textrichtung; ○ nicht automatisch anpassen,
  ○ Text bei Überlauf verkleinern, ○ Form dem Text anpassen; vier Innenränder,
  ☐ Text umbrechen, Spalten…
- *Alternativtext* †

**Bild** (nur Bilder): Bildkorrekturen (Voreinstellungen, Schärfe, Helligkeit,
Kontrast), Bildfarbe (Sättigung, Temperatur), Bildtransparenz, Zuschnitt (Breite,
Höhe, X-/Y-Versatz, Links, Oben).

**Video:** Voreinstellungen, Helligkeit, Kontrast, Zuschnitt.

**Textoptionen:** *Textfüllung und -kontur* · *Texteffekte* (wie „Effekte“) ·
*Textfeld* (wie oben).

### 5.2 Weitere Bereiche

| Bereich | Inhalt |
|---|---|
| Hintergrund formatieren | ◉ Einfarbig, Farbverlauf, Bild/Textur, Muster · ☐ Hintergrundgrafiken ausblenden · Farbe, Transparenz · Auf alle anwenden · Hintergrund zurücksetzen |
| Animationsbereich | „Wiedergeben ab“, Liste der Effekte mit Reihenfolge und Zeitbalken †, Nach oben, Nach unten |
| Auswahl | Alle anzeigen, Alle ausblenden, Nach vorne, Nach hinten; Baum der Objekte mit Sichtbarkeitssymbol |
| Kommentare ‡ | Neu, Zurück, Weiter; Diskussionen mit Antworten, „Posten“, @-Erwähnung, Aufgabe zuweisen und auflösen |
| Entwurfsempfehlungen ‡ | Vorschaubilder von Layoutvorschlägen; Klick wendet an; × schließt |
| Meine Formulare ‡ | Neues Formular, Neues Quiz, je Formular Einfügen/Bearbeiten |
| Copilot ‡ | Chat im Aufgabenbereich (Inhalt nicht erfasst) |
| Rechtschreibung | Wort; Einmal ignorieren, Alle ignorieren, Hinzufügen; Vorschläge; Ändern, Alle ändern; Synonyme; Sprache |
| Thesaurus | Zurück, Ausgangswort, Suchen, Synonymbaum, Sprache |
| Alternativtext | Anleitung, Beschreibung, „Für mich generieren“, ☐ Als dekorativ markieren |
| Barrierefreiheit | Fehler (fehlender Alternativtext, fehlender Folientitel) und Warnungen (fehlende Untertitel) als Baum · ☑ Während der Arbeit prüfen |
| Folien wiederverwenden | Quelldatei, Durchsuchen, Folienliste |

## 6. Datei-Ansicht (Backstage)

Vollbild mit Spalte links: **Startseite, Neu, Öffnen** — **Informationen,
Speichern, Speichern unter, Verlauf, Drucken, Freigeben, Exportieren, Schließen**
— **Konto, Feedback, Optionen**.

| Seite | Inhalt |
|---|---|
| Startseite, Neu | Leere Präsentation, Vorlagen, zuletzt verwendete Dateien (Register „Zuletzt verwendet“, „Angeheftet“) |
| Speichern unter | Zuletzt verwendet, Cloudspeicher, Dieser PC, Ort hinzufügen, Durchsuchen |
| Informationen | Medienkompatibilität optimieren · Medien komprimieren ▾ (1080p, 720p, 480p, Rückgängig) · Präsentation schützen ▾ (Immer schreibgeschützt öffnen, Mit Kennwort verschlüsseln, Zugriff einschränken, Digitale Signatur, Als final kennzeichnen) · Auf Probleme überprüfen ▾ (Dokument, Barrierefreiheit, Kompatibilität) · Präsentation verwalten ▾ (nicht gespeicherte wiederherstellen oder löschen) · rechts Eigenschaften (Größe, Folien, ausgeblendete Folien, Titel, Tags, Kategorien, Daten, Autor) |
| Freigeben | Für Personen freigeben · E-Mail · Online vorführen |

**Drucken** (Einstellungen links, Seitenvorschau rechts): Drucken, Exemplare ·
Drucker, Druckereigenschaften · Bereich (Alle, Auswahl, Aktuelle,
Benutzerdefiniert, Ausgeblendete) mit Feld „Folien“ · Layout (Ganzseitige Folien,
Notizenseiten, Gliederung; Handzettel 1, 2, 3, 4, 6, 9 je horizontal/vertikal;
Folienrahmen, An Seite skalieren, Hohe Qualität, Kommentare, Freihand) · Ein-
oder beidseitig · Sortiert/Getrennt · Farbe, Graustufen, Schwarzweiß · „Kopf- und
Fußzeile bearbeiten“.

**Exportieren:**

| Eintrag | Einstellungen |
|---|---|
| PDF/XPS-Dokument erstellen | Schaltfläche, Hinweis zur Barrierefreiheit |
| Video erstellen | Qualität (Full HD 1080p) · Zeitabläufe und Kommentare · Sekunden je Folie (05,00) · Video erstellen |
| Animiertes GIF | Qualität (Mittel) · ☐ Transparent · Sekunden je Folie (01,00) · Folien von … bis |
| Für CD verpacken | Dialog [4.13](#413-speichern-schützen-exportieren) |
| Handzettel erstellen | Dialog An Microsoft Word senden |
| Dateityp ändern | .pptx, .ppt, .odp, .potx, .ppsx, Bildpräsentation; .png, .jpg; anderer Dateityp |

‡ Abweichungen in Microsoft 365: Bei Dateien in der Cloud heißt „Speichern
unter“ **Kopie speichern**; „Informationen“ enthält den **Versionsverlauf**;
Organisationen können Vertraulichkeitsbezeichnungen † vorgeben.

## 7. PowerPoint-Optionen

Liste der Kategorien links, rechts die Einstellungen; OK, Abbrechen.

| Kategorie | Einstellungen (☑ = beim Auslesen an) |
|---|---|
| Allgemein | Bei mehreren Anzeigen: ◉ Aussehen / ○ Kompatibilität · ☑ Minisymbolleiste · ☑ Livevorschau · ☐ Menüband automatisch reduzieren · ☐ Suchfeld reduzieren · QuickInfo-Format · Benutzername, Initialen · Office-Hintergrund, Office-Design · Datenschutz · Kommentarart (moderne oder klassische ‡) · ☑ Vorschläge automatisch anzeigen ‡ · ☑ LinkedIn · Standardprogramme · ☑ Startbildschirm |
| Dokumentprüfung | AutoKorrektur-Optionen… · ☑ GROSSBUCHSTABEN, Wörter mit Zahlen, Adressen ignorieren · ☑ Wiederholte Wörter · ☑ Neue Rechtschreibung · ☐ Akzente · ☐ Nur Hauptwörterbuch · Benutzerwörterbücher… · ☑ Während der Eingabe prüfen · ☐ Fehler ausblenden · ☐ Häufig verwechselte Wörter · ☑ Grammatik markieren |
| Speichern | Standardformat (PowerPoint-Präsentation) · ☑ AutoWiederherstellen alle 10 Minuten · ☑ Letzte Version behalten · Pfade · ☐ Keine Backstage bei Tastenkürzeln · ☐ Standardmäßig lokal speichern · Cache-Einstellungen (14 Tage) · ☐ Schriftarten einbetten (nur verwendete Zeichen / alle) |
| Sprache | Anzeigesprachen, Bearbeitungs- und Korrektursprachen mit Reihenfolge, Hinzufügen, Entfernen, Bevorzugt |
| Erleichterte Bedienung | ☑ Barrierefreiheit laufend prüfen · ☐ Feedback mit Sound · QuickInfos · ☑ Tastenkombinationen in QuickInfos · ☑ Alternativtext automatisch |
| Erweitert | siehe unten |
| Menüband anpassen | Befehlsquelle und Befehlsliste · Hinzufügen/Entfernen · Baum der Register mit Kontrollkästchen · Neue Registerkarte, Neue Gruppe, Umbenennen · Zurücksetzen, Importieren/Exportieren |
| Symbolleiste für den Schnellzugriff | Befehlslisten, Hinzufügen/Entfernen, Reihenfolge, Ändern · ☐ unter dem Menüband · für alle oder dieses Dokument |
| Add-Ins | Liste mit Details · Verwalten: COM-Add-Ins …, Los |
| Trust Center | Links, „Einstellungen für das Trust Center…“ |

**Erweitert:**

| Abschnitt | Einstellungen |
|---|---|
| Bearbeiten | ☑ Ganzes Wort markieren · ☑ Drag & Drop für Text · ☐ Screenshot nicht als Link · Rückgängig-Schritte (20) |
| Ausschneiden, Kopieren, Einfügen | ☑ Intelligentes Ausschneiden · ☑ Einfügeoptionen-Schaltfläche |
| Stift | ☐ Stift standardmäßig zum Auswählen verwenden |
| Bildgröße und -qualität | je Präsentation: ☐ Bearbeitungsdaten verwerfen · ☐ Nicht komprimieren · Standardauflösung (High Fidelity) |
| Diagramm | ☑ Eigenschaften folgen dem Datenpunkt |
| Anzeigen | Anzahl zuletzt verwendeter Dateien und Ordner · ☑ Vertikales Lineal · ☐ Hardwarebeschleunigung deaktivieren · ☑ Anzeige beim Präsentieren erweitern · Öffnen in Ansicht |
| Bildschirmpräsentation | ☑ Kontextmenü bei Rechtsklick · ☑ Popupsymbolleiste · ☑ Fragen, ob Freihand behalten · ☑ Mit schwarzer Folie beenden |
| Drucken | ☑ Im Hintergrund · ☐ TrueType als Grafik · ☐ Hohe Qualität · Dokumenteinstellungen (zuletzt verwendet oder fest) |

### AutoKorrektur

| Register | Inhalt |
|---|---|
| AutoKorrektur | ☑ Schaltfläche anzeigen · ☑ ZWei GRoßbuchstaben · ☑ Satzanfang groß · ☑ Tabellenzelle groß · ☑ Wochentage groß · ☑ Feststelltaste · Ausnahmen… · ☑ Ersetzen während der Eingabe (Ersetzen/Durch) · ☑ Vorschläge aus dem Wörterbuch |
| AutoFormat während der Eingabe | *Ersetzen:* typografische Anführungszeichen, Bruchzahlen, Ordnungszahlen, Geviertstrich, Smileys und Pfeile, Links · *Übernehmen:* automatische Listen, Titel- und Untertiteltext an Platzhalter anpassen (alle ☑) |
| Aktionen | ☐ Zusätzliche Aktionen im Kontextmenü |
| Math. AutoKorrektur | ☑ Ersetzen während der Eingabe; Tabelle (`\alpha` → α usw.) |

## 8. Kontextmenüs

Darüber erscheint jeweils die Minisymbolleiste (Format, Füllung, Kontur,
Ausrichten …). „Einfügen“ steht als „Einfügeoptionen“ mit Symbolen.

| Ziel | Einträge in Reihenfolge |
|---|---|
| Form | Ausschneiden, Kopieren, Einfügeoptionen, Text bearbeiten, Punkte bearbeiten, Gruppieren ▸, In den Vordergrund ▸, In den Hintergrund ▸, Hyperlink…, Suchen, Als Grafik speichern…, Übersetzen, Alternativtext bearbeiten…, Als Standardform festlegen, Größe und Position…, Form formatieren…, Neuer Kommentar |
| Text im Textfeld | Ausschneiden, Kopieren, Einfügeoptionen, Textbearbeitung beenden, Schriftart…, Absatz…, Aufzählungszeichen ▸, Nummerierung ▸, In SmartArt konvertieren ▸, Hyperlink…, Synonyme ▸, Übersetzen, Texteffekte formatieren…, Form formatieren…, Neuer Kommentar |
| Bild | Ausschneiden, Kopieren, Einfügeoptionen, Bild ändern ▸, Gruppieren ▸, Vorder-/Hintergrund ▸, Hyperlink…, Als Grafik speichern…, Alternativtext bearbeiten…, Größe und Position…, Grafik formatieren…, Neuer Kommentar |
| Tabelle | Ausschneiden, Kopieren, Einfügeoptionen, Schriftart…, Aufzählungszeichen ▸, Nummerierung ▸, Gruppieren ▸, Vorder-/Hintergrund ▸, Hyperlink…, Alternativtext bearbeiten…, Als Grafik speichern…, Übersetzen, Form formatieren…, Neuer Kommentar |
| Diagramm | Ausschneiden, Kopieren, Einfügeoptionen, Auf Formatvorlage zurücksetzen, Schriftart…, Diagrammtyp ändern…, Als Vorlage speichern…, Daten bearbeiten, 3D-Drehung…, Gruppieren ▸, Vorder-/Hintergrund ▸, Als Grafik speichern…, Alternativtext bearbeiten…, Diagrammbereich formatieren…, Neuer Kommentar |
| Video | Ausschneiden, Kopieren, Einfügeoptionen, Vorschau, Gruppieren ▸, Vorder-/Hintergrund ▸, Hyperlink…, Medien speichern unter…, Als Grafik speichern…, Alternativtext bearbeiten…, Größe und Position…, Video formatieren…, Neuer Kommentar |
| Leere Folienfläche | Einfügeoptionen, Layout ▸, Folie zurücksetzen, Raster und Führungslinien…, Lineal, Hintergrund formatieren…, Neuer Kommentar |
| Miniatur | Ausschneiden, Kopieren, Einfügeoptionen, Neue Folie, Folie duplizieren, Folie löschen, Abschnitt hinzufügen, Layout ▸, Folie zurücksetzen, Hintergrund formatieren…, Fotoalbum…, Folie ausblenden, Neuer Kommentar |
| Bildschirmpräsentation | Weiter, Zurück, Zuletzt angesehen, Alle Folien anzeigen, Vergrößern, Zielgruppenorientierte Präsentation ▸, Referentenansicht, Bildschirm ▸, Zeigeroptionen ▸, Hilfe, Anhalten, Präsentation beenden |

## 9. Tastatur

### 9.1 Am deutschen PowerPoint 2021 geprüft

Weicht von Microsofts deutscher Hilfeseite ab; diese nennt zum Teil die
englische Belegung.

| Wirkung | Tasten | ohne Wirkung |
|---|---|---|
| Fett | Strg+Umschalt+F | Strg+B |
| Kursiv | Strg+Umschalt+K | Strg+I |
| Unterstrichen | Strg+U | Strg+Umschalt+U |
| Links, zentriert, rechts, Blocksatz | Strg+L, E, R, J | |
| Schrift größer | Strg+Umschalt+Punkt | Strg+9 |

Aus den QuickInfos gelesen: Strg+V, Strg+C, Strg+H, Strg+K, Strg+F1.

### 9.2 Nach Microsofts Hilfe (nicht einzeln geprüft)

Quellen:
[Erstellen](https://support.microsoft.com/de-de/office/verwenden-von-tastenkombinationen-zum-erstellen-von-powerpoint-pr%C3%A4sentationen-ebb3d20e-dcd4-444f-a38e-bb5c5ed180f4),
[Vorführen](https://support.microsoft.com/de-de/office/verwenden-von-tastenkombinationen-beim-vorf%C3%BChren-von-powerpoint-pr%C3%A4sentationen-1524ffce-bd2a-45f4-9a7f-f18b992b93a0).
Die Seiten beschreiben Microsoft 365. Widersprüche zu 9.1 sind hier schon
ersetzt; bei weiteren Buchstabenkürzeln ist eine Prüfung ratsam.

**Datei und Ansicht**

| Wirkung | Tasten |
|---|---|
| Neu, Öffnen, Speichern, Speichern unter | Strg+N, Strg+O, Strg+S, Strg+Umschalt+S |
| Drucken, Präsentation schließen, Programm beenden | Strg+P, Strg+W †, Strg+Q |
| Rückgängig, Wiederholen | Strg+Z, Strg+Y |
| Suchen, Ersetzen, Suche wiederholen | Strg+F, Strg+H, Umschalt+F4 |
| Befehlssuche, Menüband, Hilfe | Alt+Q, Strg+F1, F1 |
| Bereiche wechseln | F6, Umschalt+F6 |
| Gliederung ↔ Miniaturen | Strg+Umschalt+Tab |
| Führungslinien, Raster | Alt+F9, Umschalt+F9 |
| Auswahlbereich | Alt+F10 |
| Zoom | Strg+Plus, Strg+Minus |
| Kontextmenü | Umschalt+F10 |

**Folien**

| Wirkung | Tasten |
|---|---|
| Neue Folie, Folie duplizieren | Strg+M, Strg+Umschalt+D |
| Vorherige, nächste Folie | Bild auf, Bild ab |
| Folie verschieben, ganz an den Anfang/Ende | Strg+Pfeil auf/ab, mit Umschalt |

**Objekte**

| Wirkung | Tasten |
|---|---|
| Nächstes, vorheriges Objekt; alle | Tab, Umschalt+Tab; Strg+A |
| Text bearbeiten, Objekt wieder markieren | Eingabe, Esc |
| Duplizieren | Strg+D, Strg+Ziehen |
| Format kopieren, einfügen | Strg+Umschalt+C, V |
| Animation kopieren, einfügen | Alt+Umschalt+C, V |
| Inhalte einfügen | Strg+Alt+V |
| Gruppieren, aufheben, wiederherstellen | Strg+G, Strg+Umschalt+G, Strg+Umschalt+J |
| Eine Ebene nach hinten, vorne | Strg+Umschalt+[ , ] (englische Belegung) |
| Um 15° drehen | Alt+Pfeil links/rechts |
| Verschieben; fein; Größe ändern † | Pfeile; Strg+Pfeile; Umschalt+Pfeile |
| Link, Kommentar, Formel | Strg+K, Strg+Alt+M, Alt+= |

**Text**

| Wirkung | Tasten |
|---|---|
| Schriftart-Dialog | Strg+T |
| Groß-/Kleinschreibung wechseln | Umschalt+F3 |
| Tiefgestellt, hochgestellt | Strg+=, Strg+Umschalt+Plus |
| Formatierung entfernen | Strg+Leertaste |
| Nächster Platzhalter (am Ende: neue Folie) | Strg+Eingabe |
| Absatz höher/tiefer stufen | Alt+Umschalt+Pfeil links/rechts |
| Absatz verschieben | Alt+Umschalt+Pfeil auf/ab |
| Tabelle: nächste Zelle, neue Zeile am Ende, Tabulator | Tab, Tab in letzter Zelle, Strg+Tab |

**Bildschirmpräsentation**

| Wirkung | Tasten |
|---|---|
| Ab Anfang, ab aktueller Folie, Referentenansicht | F5, Umschalt+F5, Alt+F5 |
| Weiter | N, Eingabe, Bild ab, →, ↓, Leertaste |
| Zurück | P, Bild auf, ←, ↑, Rücktaste |
| Zu Folie n, erste, letzte | n + Eingabe, Pos1, Ende |
| Alle Folien | Strg+S |
| Schwarzer, weißer Bildschirm | B oder Punkt, W oder Komma |
| Laserpointer, Stift, Pfeil, Radierer | Strg+L, P, A, E |
| Anmerkungen löschen, ein/aus | E, Strg+M |
| Zeiger ausblenden, Taskleiste | Strg+H, Strg+T |
| Nächster Link, öffnen | Tab, Eingabe |
| Medien Wiedergabe/Pause, Ende | Alt+S, Alt+Q |
| Lautstärke, stumm | Alt+Pfeil auf/ab, Alt+U |
| Probelauf: neue Zeiten, alte, Mausklick | T, O, M |
| Beenden | Esc |

## 10. Verhalten auf der Arbeitsfläche †

Nicht am Programm ausgelesen; die wichtigsten Regeln für einen Nachbau.

- Klick in Text setzt den Cursor, Klick auf den Rand markiert das Objekt.
- Markierte Objekte haben 8 Größengriffe und oben einen Drehgriff; Formen mit
  gelben Anpassungspunkten.
- Umschalt hält beim Ziehen die Richtung bzw. das Seitenverhältnis, Strg
  kopiert bzw. skaliert aus der Mitte, Alt hebt das Einrasten auf.
- Intelligente Führungslinien zeigen beim Ziehen Fluchten und gleiche Abstände.
- Leere Platzhalter zeigen Aufforderungstext und Symbole für Tabelle, Diagramm,
  SmartArt, Bild, Video; sie erscheinen nicht in der Präsentation.
- Text in Platzhaltern wird bei Überlauf automatisch verkleinert.
- Foliensortierung: Ziehen ordnet um, Doppelklick öffnet die Folie, unter jeder
  Folie stehen Nummer, Übergangssymbol und Dauer.

## 11. Unterschiede zu 2021 und Quellen

| Änderung in Microsoft 365 | Quelle |
|---|---|
| Schnellzugriff ab Werk sichtbar, AutoSpeichern in der Titelleiste | [Schnellzugriff](https://techcommunity.microsoft.com/blog/microsoft365insiderblog/quick-access-toolbar-on-by-default/4219349) |
| Vereinfachtes Register Entwurf, neue Designs und SmartArt-Layouts | [PowerPoint Craft, Juli 2026](https://techcommunity.microsoft.com/blog/microsoft_365blog/whats-new-in-powerpoint-craft/4535409) |
| Copilot-Schaltfläche | [Copilot-Schaltfläche](https://support.microsoft.com/en-us/office/foundations-experiences/copilot-dab/the-copilot-dynamic-action-button-in-word-excel-and-powerpoint) |
| Entwurfsvorschläge | [Designer](https://support.microsoft.com/de-de/powerpoint/create-professional-slide-layouts-with-designer) |
| Register Zeichnen | [Freihand](https://support.microsoft.com/de-de/office/draw-and-write-with-ink-in-office) |
| Register Aufzeichnen, Aufzeichnungsfenster | [Aufzeichnen](https://support.microsoft.com/de-de/powerpoint/record-your-presentation) |
| Cameo, Register Kameraformat | [Cameo](https://support.microsoft.com/de-de/powerpoint/presenting-with-cameo) |
| Coach | [Vortragscoach](https://support.microsoft.com/de-de/office/testen-ihrer-bildschirmpr%C3%A4sentation-mit-speaker-coach-cd7fc941-5c3b-498c-a225-83ef3f64f07b) |
| Live-Untertitel | [Untertitel in der Show](https://support.microsoft.com/de-de/powerpoint/present-with-real-time-automatic-captions-or-subtitles-in-powerpoint) |
| Untertitel für Medien | [Untertitel in Medien](https://support.microsoft.com/de-de/powerpoint/add-closed-captions-or-subtitles-to-media-in-powerpoint) |
| Moderne Kommentare | [Kommentare](https://support.microsoft.com/de-de/PowerPoint/modern-comments-in-powerpoint) |
| Diktieren | [Diktieren](https://support.microsoft.com/de-de/powerpoint/dictate-your-presentations-and-slide-notes-in-powerpoint) |
| Formulare | [Formulare](https://support.microsoft.com/de-de/forms/insert-a-form-or-quiz-into-powerpoint) |
| Versionsverlauf, AutoSpeichern | [AutoSpeichern](https://support.microsoft.com/de-de/office/collab-files/what-is-autosave) |

**Offen für Microsoft 365** (nicht belegt, am Programm zu prüfen): genaue
Gruppen und Reihenfolge in den Registern Start, Entwurf und Zeichnen; neue
Zugriffstasten; das neue Standarddesign mit der Schrift Aptos † und dessen
Layouts; Dialoge, die seit 2021 neu gestaltet wurden; Copilot-Bereich.

Einige deutsche Microsoft-Seiten sind maschinell übersetzt und uneinheitlich
(„Vortragscoach“/„Referentencoach“, „Entwurfsvorschläge“/„Designideen“).
Bezeichnungen mit ‡ deshalb beim Abgleich prüfen.
