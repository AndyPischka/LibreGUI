# M3: Objekte und Text

Zurück zum [Plan](../impress-gui.md). Braucht M2. Befehle:
[Referenz, Abschnitte 5, 6, 8 und 9](referenz.md#5-objekte).

Schreiben, Klicken, Doppelklick, Zwischenablage und Bilder laufen schon über den
Writer-Code (`Edit::Mouse`, `Edit::Key`, `Edit::Commit`, `Edit::InsertImage`). Dieses
Kapitel ergänzt, was in Impress anders ist.

## 3.1 Auswahl vollständig übertragen

Heute kennt die GUI nur das Rechteck. Gebraucht werden auch Winkel und Art.

**Dateien:** `protocol/src/lib.rs`, `engine-host/src/payload.rs`, `engine-host/src/lib.rs`,
`app/src/state.rs`, `app/src/lib.rs`.

1. Protokoll:

```rust
/// What is selected, if it is not text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Object {
    pub area: Area,
    /// Counterclockwise in 1/100 degree.
    pub angle: i32,
    /// LibreOffice's number for its kind: 22 is an image, 33 a shape.
    pub kind: i32,
}
```

2. In `Reply::Graphic` das Feld `object: Option<Object>` **zusätzlich** zu `area` aufnehmen.
   `area` bleibt, damit Writer unverändert ist.
3. `payload.rs` (**Entwurf**):

```rust
/// "x, y, width, height, angle, {json}" of a selected object.
pub fn object(payload: &str) -> Option<Object> {
    let area = area(payload)?;
    let (numbers, json) = match payload.find('{') {
        Some(start) => payload.split_at(start),
        None => (payload, "{}"),
    };
    let angle = numbers.split(',').nth(4).and_then(|a| a.trim().parse().ok());
    let json: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    Some(Object {
        area,
        angle: angle.unwrap_or(0),
        kind: json["type"].as_i64().unwrap_or(0) as i32,
    })
}
```

4. `state.rs`: Feld `object: Option<Object>`; in `handle` bei `Reply::Graphic` setzen. Beim
   Folienwechsel (`Reply::Slides` mit anderem `current`) `object`, `graphic` und
   `view.graphic` leeren.

**Unit-Test** in `payload.rs`:
`object("10, 20, 30, 40, 4500, {\"id\":\"1\",\"type\":33,\"OrdNum\":0}")` ergibt Winkel 4500,
Art 33; `object("EMPTY")` ergibt `None`.

**Falle:** Der JSON-Teil kann mit `{ }` leer sein oder fehlen. Nie `unwrap`.

**Fertig, wenn** ein Test nach `run("shape-rectangle")` (oder dem UNO-Befehl) Art 33 sieht.

## 3.2 Auswahlrahmen und Griffe

**Datei:** neu `crates/app/src/objects.rs`; Aufruf in `view.rs`, `paint_frame`.

`handles(rect)` in `view.rs` liefert 8 Punkte in der Reihenfolge oben links, Mitte, rechts;
links, rechts; unten links, Mitte, rechts. Bei Folien kommt ein **Drehgriff** dazu: Kreis,
24 Punkte über der Mitte der Oberkante.

```rust
/// What the pointer has hold of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Grip {
    Move,
    /// One of the eight handles, in the order of `view::handles`.
    Size(usize),
    Turn,
}
```

Zeichnen: Rahmen 1 Punkt grau, Griffe als weiße Kreise (Radius 4,5) mit grauem Rand, wie
PowerPoint. Ist `angle != 0`, alle Punkte um die Rahmenmitte drehen:

```rust
/// Turns `p` around `center`; LibreOffice counts counterclockwise.
fn turned(p: Pos2, center: Pos2, angle: i32) -> Pos2 {
    let radians = -(angle as f32 / 100.0).to_radians();
    center + egui::emath::Rot2::from_angle(radians) * (p - center)
}
```

Beim Schreiben im Objekt (`self.view.cursor.is_some()`) nur einen gestrichelten Rahmen ohne
Griffe zeichnen.

**Geprüfter Sonderfall:** `event 6` liefert bei gedrehten Formen die achsenparallele Hülle, nicht
den ungedrehten Rahmen. Eine Form mit 4535 × 2834 Twips meldete nach 30° genau 5345 × 4722
Twips, während das FODP weiterhin 4535 × 2834 speicherte. `payload::object` rekonstruiert den
Rahmen deshalb aus den Griffpunkten 1, 3, 6 und 8; gegenüberliegende Kanten werden gemittelt,
um LibreOffices Rundung auf ganze Twips auszugleichen. Das funktioniert auch bei 45°, wo die
Hülle allein Breite und Höhe nicht unterscheiden könnte. Fehlen verwertbare Griffe, bleibt der
bisherige Fallback. Der Unit-Test nutzt die echten 30°-Messwerte; `impress_objects` prüft Mausdrehung,
Rotate Left einschließlich vollem Winkel und Auswahl nach dem erneuten Öffnen. `out/impress-rotated-object.png`
wurde mit acht Griffen und gedrehtem Drehgriff angesehen.

**Fertig, wenn** ein Bild aus dem Test Rahmen, 8 Griffe und Drehgriff zeigt.

## 3.3 Verschieben

**Regel:** Mausereignisse, die ein Objekt verschieben, gehen **nicht** an LibreOffice.

**Datei:** `objects.rs`, aufgerufen in `View::show` vor `mouse`, nur bei Folien.

Ablauf:

1. **Drücken** auf ein markiertes Objekt (nicht auf einen Griff, nicht beim Schreiben):
   `drag = Some(Drag { grip: Move, start: twips, object })`. Noch nichts senden.
2. **Bewegen** um mehr als 4 Punkte: Umriss an der neuen Stelle zeichnen (Akzentfarbe,
   gefüllt mit 15 % Deckkraft).
3. **Loslassen** nach Bewegung: `TransformDialog` mit neuer Lage senden.
4. **Loslassen** ohne Bewegung: Drücken und Loslassen als normalen Klick nachreichen
   (`Edit::Mouse`), damit Klick und Doppelklick wie bisher wirken.
5. **Esc** während des Ziehens: verwerfen, nichts senden.

Drücken auf ein **nicht** markiertes Objekt geht zuerst als Klick an LibreOffice. Kommt danach
`Reply::Graphic`, während die Taste noch gedrückt ist, beginnt das Ziehen. So lässt sich ein
Objekt in einem Zug markieren und verschieben.

Reine Rechenfunktion (**Entwurf**):

```rust
/// Where an object goes when dragged by `by`; `straight` keeps to one axis.
pub fn moved(area: Area, by: (i32, i32), straight: bool) -> Area {
    let (dx, dy) = match (straight, by.0.abs() >= by.1.abs()) {
        (false, _) => by,
        (true, true) => (by.0, 0),
        (true, false) => (0, by.1),
    };
    Area { x: area.x + dx, y: area.y + dy, ..area }
}
```

Senden:

```rust
pub fn place(area: Area) -> Cmd {
    Cmd::with(
        ".uno:TransformDialog",
        &[
            ("TransformPosX", "long", area.x.into()),
            ("TransformPosY", "long", area.y.into()),
            ("TransformWidth", "long", area.width.into()),
            ("TransformHeight", "long", area.height.into()),
        ],
    )
}
```

Beim reinen Verschieben nur `TransformPosX` und `TransformPosY` senden.

| Zusatztaste | Wirkung |
|---|---|
| Umschalt | nur waagerecht oder senkrecht |
| Strg | Kopie: `Copy`, `Paste`, dann `TransformDialog` |
| Alt | ohne Einrasten (erst mit Hilfslinien von Bedeutung) |

**Test:** Rechteck einfügen, mit simulierter Maus um 100 Punkte nach rechts ziehen, als `.fodp`
speichern: `svg:x` ist größer, `svg:width` gleich. **Unit-Test** für `moved`.

**Falle:** `.uno:TransformDialog` klingt nach Dialog, öffnet mit Argumenten aber keinen.
Ohne Argumente nie senden.

## 3.4 Größe ändern

**Datei:** `objects.rs`. Reine Funktion (**Entwurf**):

```rust
/// The new frame when handle `index` is dragged by `(dx, dy)`.
pub fn resized(area: Area, index: usize, (dx, dy): (i32, i32), keep: bool, centred: bool) -> Area {
    const LEAST: i32 = 60; // about 1 mm
    // -1 moves the left or top edge, 1 the right or bottom one.
    let (across, down) = [
        (-1, -1), (0, -1), (1, -1),
        (-1, 0), (1, 0),
        (-1, 1), (0, 1), (1, 1),
    ][index];
    let twice = if centred { 2 } else { 1 };
    let mut width = (area.width + across * dx * twice).max(LEAST);
    let mut height = (area.height + down * dy * twice).max(LEAST);
    if keep && across != 0 && down != 0 {
        let scale = (width as f64 / f64::from(area.width.max(1)))
            .max(height as f64 / f64::from(area.height.max(1)));
        width = ((f64::from(area.width) * scale) as i32).max(LEAST);
        height = ((f64::from(area.height) * scale) as i32).max(LEAST);
    }
    let place = |start: i32, old: i32, new: i32, side: i32| match side {
        _ if centred => start + (old - new) / 2,
        -1 => start + old - new,
        _ => start,
    };
    Area {
        x: place(area.x, area.width, width, across),
        y: place(area.y, area.height, height, down),
        width,
        height,
    }
}
```

`keep` ist wahr bei Umschalt, bei Bildern (Art 22) immer an Eckgriffen. `centred` bei Strg.
Beim Loslassen `place(resized(…))`.

Der vorhandene Weg `Edit::Handle` bleibt für Writer; bei Folien wirkt er nicht. In
`View::show` also bei Folien `drag_handle` überspringen.

**Unit-Tests:** Griff 7 um (100, 50) vergrößert Breite und Höhe, Lage gleich; Griff 0 um
(100, 50) verschiebt die Ecke, rechte untere Kante bleibt; Mindestgröße wird gehalten.

**Test:** Ziehen am Griff unten rechts → `svg:width` in der Datei größer.

**Gedrehte Objekte:** Vor dem Rechnen `(dx, dy)` um `-angle` drehen. Danach kann die
gegenüberliegende Ecke wandern; das ist für die erste Fassung hinzunehmen.

## 3.5 Drehen

Ziehen am Drehgriff. Winkel aus Zeiger `p` und Rahmenmitte `c`:

```rust
/// Counterclockwise in 1/100 degree, 0 straight up.
pub fn angle(c: Pos2, p: Pos2, step: bool) -> i32 {
    let v = p - c;
    let degrees = (-v.x).atan2(-v.y).to_degrees().rem_euclid(360.0);
    let degrees = if step { (degrees / 15.0).round() * 15.0 } else { degrees };
    ((degrees * 100.0).round() as i32).rem_euclid(36_000)
}
```

`step` bei Umschalt. Beim Loslassen `.uno:TransformDialog` mit `TransformRotationAngle` (dieser
Winkel), `TransformRotationX` und `TransformRotationY` (Rahmenmitte in Twips).

**Unit-Tests:** Zeiger über der Mitte → 0; links → 9000; unten → 18000; rechts → 27000.

**Befehle** (Menü „Drehen“): `rotate-right` (Winkel − 9000), `rotate-left` (+ 9000), beide als
`Gui`-Befehle mit `TransformDialog`; `flip-horizontal` `Uno(".uno:FlipHorizontal")`,
`flip-vertical` `Uno(".uno:FlipVertical")`.

**Test:** `run("rotate-left")` → die Datei enthält `draw:transform="rotate`.

## 3.6 Tastatur für Objekte

Nur wenn ein Objekt markiert ist und nicht geschrieben wird:

| Taste | Wirkung |
|---|---|
| Tab, Umschalt+Tab | nächstes, voriges Objekt; an LibreOffice weitergeben |
| Eingabe | Text bearbeiten; weitergeben |
| Esc, Entf | weitergeben |
| Pfeile | weitergeben (1 mm) |
| Strg+Pfeile | fein: `TransformDialog` um 15 Twips |
| Umschalt+Pfeile | Größe um 5 %: `resized` mit Griff 7 |
| Alt+Pfeil links, rechts | 15° drehen |
| Strg+D | duplizieren (unten) |
| Strg+G, Strg+Umschalt+G | `object-group`, `object-ungroup` |
| Strg+Eingabe | nächster Platzhalter; weitergeben |

Duplizieren als `Gui::DuplicateObject`: `Edit::Command(".uno:Copy")`,
`Edit::Command(".uno:Paste")`, dann `Cmd` mit Lage + 300 Twips in beide Richtungen.

**Falle:** `Copy` überschreibt die interne Zwischenablage. Das ist hinzunehmen.
**Falle:** `Edit::Copy` ist etwas anderes; es holt markierten **Text** für die
Systemzwischenablage. Strg+C bei markiertem Objekt muss `.uno:Copy` senden, Strg+V danach
`.uno:Paste`, wenn seit dem Kopieren nichts anderes in die Systemzwischenablage kam. Dazu beim
Objektkopieren den aktuellen Text der Systemzwischenablage merken und vor dem Einfügen
vergleichen.

**Test:** Rechteck, `run("object-duplicate")`, speichern → zwei `<draw:custom-shape`.

## 3.7 Kontextmenüs der Folie

**Datei:** `panels.rs`, Funktion `context_menu`. Neuer Zweig für Folien, Auswahl nach Lage
(Spezifikation 8):

| Lage | Einträge |
|---|---|
| nichts markiert (`DrawPage`) | `paste`, –, Layout ▸, –, `ruler`, `slide-background`, `comment` |
| Form (`Draw`) | `cut`, `copy`, `paste`, –, `object-edit-text`, `object-group`, `object-ungroup`, –, `object-front`, `object-back`, –, `link`, `object-size`, `comment` |
| Text (`DrawText`, `TextObject` beim Schreiben) | Rechtschreibvorschläge, `cut`, `copy`, `paste`, –, `font-dialog`, `paragraph-dialog`, `bullets`, `numbering`, `link` |
| Bild (`Graphic`) | wie Form ohne `object-edit-text` |
| Tabelle (`Table`) | wie in Writer |

Noch fehlende Befehle weglassen. `object-edit-text` sendet Eingabe
(`Edit::Key { character: 0, code: 1280 }`).

**Falle:** Der Schriftart- und der Absatzdialog lesen ihre Werte über `libregui:query`. Das
gibt es für Folien nicht. Bis Aufgabe 4.3 beide Einträge weglassen.

**Fertig, wenn** je Lage ein Test das Menü öffnet und die Einträge findet.

**Aktuelle Nachweise:** `target/impress-objects-final-14.log` bestand mit **14/14 Tests**.
Darin sind Auswahl und Geometrie, Mausrahmen, Drehung und Textdurchreichung, Duplizieren,
Gruppieren/Wiederherstellen, Formatübertragung, Tabellen-Cursor-Schutz, Miniatur- und
Sorter-Identität sowie die späteren Objektbefehle gegen echte LibreOffice-Dateien geprüft.
Der zusätzliche Tastaturtest liest nach jeder der vier 15-Twip-Bewegungen, vier 5-%-Größenänderungen
und beiden 15°-Drehungen den realen LibreOffice-Rahmen beziehungsweise Winkel aus; `Ctrl+D` und
`Ctrl+C`/`Ctrl+V` werden anhand der gespeicherten ODP-Objektzahlen bestätigt.
`target/impress-context-final-8.log` bestand mit **8/8 Tests** für leere Seite, Form, Text,
Bild, Tabelle, Tastaturfokus und das Auslösen jeder sicheren Miniaturaktion. Darin wählt der
Rechtschreibtest das falsch geschriebene Wort über die echte Textauswahl aus, öffnet dessen
Kontextmenü, wendet den Vorschlag „Fehlerhaft“ an und prüft den korrigierten Text in der
gespeicherten ODP-Datei. Die reinen Geometrie- und Rahmenrechnungen sind zusätzlich in den
**146/146** Unit-Tests aus `target/app-lib-current.log` enthalten.
