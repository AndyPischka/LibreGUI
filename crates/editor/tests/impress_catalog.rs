// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Real LibreOffice coverage for the Impress shape catalog, shape formatting,
//! and animation ordering (plans M4 4.5/4.7 and M6 6.1/6.2).

mod common;

use std::thread;
use std::time::{Duration, Instant};

use common::*;
use editor::Editor;
use editor::ImpressModule;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect};
use egui_kittest::kittest::Queryable as _;
use protocol::Area;

/// Every window in these tests is one of Impress.
type Gui<'a> = common::Gui<'a, ImpressModule>;

const DOCUMENT: &str = "Document";
const TWIPS_PER_POINT: f32 = 15.0;
const AREA_TOLERANCE: i32 = 120;

/// The seven catalog groups from M4 4.5. Keeping one slide per group avoids
/// 69 document creations while still checking every saved slide independently.
const CATALOG: &[(&str, &[&str])] = &[
    (
        "rectangles",
        &[
            "shape-rectangle",
            "shape-round-rectangle",
            "shape-quadrat",
            "shape-round-quadrat",
        ],
    ),
    (
        "basic",
        &[
            "shape-ellipse",
            "shape-circle",
            "shape-isosceles-triangle",
            "shape-right-triangle",
            "shape-trapezoid",
            "shape-diamond",
            "shape-parallelogram",
            "shape-pentagon",
            "shape-hexagon",
            "shape-octagon",
            "shape-cross",
            "shape-ring",
            "shape-block-arc",
            "shape-circle-pie",
            "shape-can",
            "shape-cube",
            "shape-paper",
            "shape-frame",
        ],
    ),
    (
        "symbols",
        &[
            "shape-smiley",
            "shape-sun",
            "shape-moon",
            "shape-lightning",
            "shape-heart",
            "shape-flower",
            "shape-cloud",
            "shape-forbidden",
            "shape-puzzle",
            "shape-left-bracket",
            "shape-right-bracket",
            "shape-left-brace",
            "shape-right-brace",
        ],
    ),
    (
        "arrows",
        &[
            "shape-right-arrow",
            "shape-left-arrow",
            "shape-up-arrow",
            "shape-down-arrow",
            "shape-left-right-arrow",
            "shape-up-down-arrow",
            "shape-quad-arrow",
            "shape-chevron",
            "shape-pentagon-right",
            "shape-striped-right-arrow",
            "shape-notched-right-arrow",
            "shape-circular-arrow",
        ],
    ),
    (
        "flowchart",
        &[
            "shape-flowchart-process",
            "shape-flowchart-decision",
            "shape-flowchart-data",
            "shape-flowchart-document",
            "shape-flowchart-terminator",
            "shape-flowchart-preparation",
            "shape-flowchart-manual-input",
            "shape-flowchart-connector",
        ],
    ),
    (
        "stars",
        &[
            "shape-star4",
            "shape-star5",
            "shape-star6",
            "shape-star8",
            "shape-star12",
            "shape-star24",
            "shape-bang",
            "shape-vertical-scroll",
            "shape-horizontal-scroll",
            "shape-signet",
        ],
    ),
    (
        "callouts",
        &[
            "shape-rectangular-callout",
            "shape-round-rectangular-callout",
            "shape-round-callout",
            "shape-cloud-callout",
        ],
    ),
];

fn presentation(harness: &mut Gui<'_>, count: usize) {
    editor(harness).run("new-presentation");
    ready_slides(harness, 1);
    editor(harness).run("layout-blank");
    for number in 2..=count {
        editor(harness).run("slide-new");
        run_until(harness, "new catalog slide", |editor| {
            editor.slides().len() == number && editor.current_slide() == number as u32 - 1
        });
        editor(harness).run("layout-blank");
    }
    settle(harness);
    // At the initial 91% only the centre of a wide slide is visible in the
    // harness. Fit the whole page so every catalog drag starts inside the view.
    editor(harness).run("zoom-50");
    run_until(harness, "half-size catalog view", |editor| {
        (editor.zoom() - 0.5).abs() < 0.001
    });
    settle(harness);
    eprintln!(
        "presentation page: {:?} twips at 50% zoom",
        editor(harness).document_size()
    );
}

fn pointer_button(harness: &mut Gui<'_>, at: Pos2, pressed: bool) {
    event(
        harness,
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        },
    );
}

/// Uses distinct frames for press, move and release so the editor's actual
/// catalog-armed drawing state machine sees a drag, not a synthesized UNO insert.
fn drag(harness: &mut Gui<'_>, from: Pos2, to: Pos2) {
    event(harness, Event::PointerMoved(from));
    pointer_button(harness, from, true);
    event(harness, Event::PointerMoved(from + egui::vec2(8.0, 0.0)));
    event(harness, Event::PointerMoved(to));
    pointer_button(harness, to, false);
}

fn document_rect(harness: &mut Gui<'_>, area: Area) -> Rect {
    let view = harness.get_by_label(DOCUMENT).rect();
    let zoom = editor(harness).zoom();
    let width = editor(harness)
        .document_size()
        .expect("open presentation")
        .0;
    let scale = zoom / TWIPS_PER_POINT;
    let origin = egui::pos2(
        view.center().x - width as f32 * scale / 2.0,
        view.top() + 12.0,
    );
    Rect::from_min_size(
        origin + egui::vec2(area.x as f32, area.y as f32) * scale,
        egui::vec2(area.width as f32, area.height as f32) * scale,
    )
}

fn document_point(harness: &mut Gui<'_>, x: i32, y: i32) -> Pos2 {
    document_rect(
        harness,
        Area {
            x,
            y,
            width: 0,
            height: 0,
        },
    )
    .left_top()
}

fn area_close(actual: Area, expected: Area) -> bool {
    (actual.x - expected.x).abs() <= AREA_TOLERANCE
        && (actual.y - expected.y).abs() <= AREA_TOLERANCE
        && (actual.width - expected.width).abs() <= AREA_TOLERANCE
        && (actual.height - expected.height).abs() <= AREA_TOLERANCE
}

/// Arms a catalog command and completes it with a real document drag. The
/// unique requested frame also proves that this insertion, rather than the
/// previously selected shape, reached LibreOffice.
fn insert_shape(harness: &mut Gui<'_>, id: &str, requested: Area) -> bool {
    editor(harness).run(id);
    let start = document_point(harness, requested.x, requested.y);
    let end = document_point(
        harness,
        requested.x + requested.width,
        requested.y + requested.height,
    );
    drag(harness, start, end);

    let started = Instant::now();
    loop {
        harness.step();
        if editor(harness)
            .object()
            .is_some_and(|object| area_close(object.area, requested))
        {
            settle(harness);
            return true;
        }
        if started.elapsed() > Duration::from_secs(15) {
            let state = editor(harness);
            eprintln!(
                "INSERT FAILED {id}: requested {requested:?}, selected {:?}, error {:?}, notice {:?}",
                state.object(),
                state.error(),
                state.notice()
            );
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn saved_pages(xml: &str) -> Vec<&str> {
    xml.match_indices("<draw:page ")
        .map(|(start, _)| {
            let page = &xml[start..];
            let end = page.find("</draw:page>").expect("end of saved slide");
            page[..end]
                .split("<presentation:notes")
                .next()
                .expect("slide body")
        })
        .collect()
}

#[test]
fn every_catalog_shape_is_drag_inserted_and_saved() {
    if !installed() {
        return;
    }
    assert_eq!(
        CATALOG
            .iter()
            .map(|(_, shapes)| shapes.len())
            .sum::<usize>(),
        69
    );

    let files = temporary("impress-catalog");
    let mut harness = gui_slides(files.join("backups"), "en");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, CATALOG.len());
    let (page_width, page_height) = editor(&mut harness)
        .document_size()
        .expect("catalog page size");

    let mut failures = Vec::new();
    for (group, (_, shapes)) in CATALOG.iter().enumerate() {
        harness
            .get_all_by_label(&format!("Slide {}", group + 1))
            .last()
            .expect("catalog slide thumbnail")
            .click();
        harness.step();
        run_until(&mut harness, "catalog slide selection", |editor| {
            editor.current_slide() == group as u32
        });
        settle(&mut harness);
        for (index, id) in shapes.iter().enumerate() {
            // Six columns and at most three rows fit on the actual page. Derive
            // twip frames from document_size rather than confusing them with
            // LibreOffice's 1/100-mm UNO dimensions.
            let column = index % 6;
            let row = index / 6;
            let cell_width = page_width / 6;
            let cell_height = page_height / 3;
            let width = cell_width * 3 / 5;
            let height = cell_height / 2;
            let requested = Area {
                x: column as i32 * cell_width + (cell_width - width) / 2,
                y: row as i32 * cell_height + (cell_height - height) / 2,
                width,
                height,
            };
            if !insert_shape(&mut harness, id, requested) {
                failures.push((*id).to_owned());
            }
        }
        if group == 1 {
            screenshot(&mut harness, "impress-catalog.png");
        }
    }

    let path = files.join("catalog.odp");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    let pages = saved_pages(&saved);
    assert_eq!(pages.len(), CATALOG.len(), "saved slide count: {saved}");
    let mut counts = Vec::new();
    for ((name, shapes), page) in CATALOG.iter().zip(&pages) {
        let actual = page.matches("<draw:custom-shape").count();
        counts.push(actual);
        eprintln!(
            "catalog {name}: saved {actual}/{} draw:custom-shape elements",
            shapes.len()
        );
        assert_eq!(actual, shapes.len(), "catalog group {name}: {saved}");
    }
    assert_eq!(counts.iter().sum::<usize>(), 69);
    assert!(
        failures.is_empty(),
        "failed shape insertions: {failures:#?}"
    );
}

fn click_tab(harness: &mut Gui<'_>, label: &str) {
    harness
        .get_all_by_label(label)
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .expect("ribbon tab")
        .click();
    harness.step();
    harness.step();
}

/// Shape Format intentionally exposes both small and large paint controls.
/// Choose the large Form Styles instance, not the small Drawing-group one.
fn click_large_control(harness: &mut Gui<'_>, label: &str) {
    harness
        .get_all_by_label(label)
        .max_by(|a, b| a.rect().height().total_cmp(&b.rect().height()))
        .unwrap_or_else(|| panic!("missing control {label}"))
        .click();
    harness.step();
    harness.step();
}

fn click(harness: &mut Gui<'_>, label: &str) {
    harness.get_by_label(label).click();
    harness.step();
    harness.step();
}

fn start_tag<'a>(xml: &'a str, opening: &str) -> &'a str {
    let start = xml
        .find(opening)
        .unwrap_or_else(|| panic!("missing {opening}"));
    let end = xml[start..].find('>').expect("end of start tag") + start;
    &xml[start..=end]
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')? + start;
    Some(&tag[start..end])
}

/// Returns the graphic properties of the automatic style used by the first
/// inserted custom shape, avoiding unrelated default styles in the ODP.
fn shape_graphic_properties(xml: &str) -> &str {
    let shape = start_tag(xml, "<draw:custom-shape ");
    let style = attribute(shape, "draw:style-name").expect("shape style name");
    for (start, _) in xml.match_indices("<style:style ") {
        let tag = start_tag(&xml[start..], "<style:style ");
        if attribute(tag, "style:name") != Some(style) {
            continue;
        }
        let rest = &xml[start..];
        let end = rest.find("</style:style>").expect("end of shape style");
        let style_body = &rest[..end];
        return start_tag(style_body, "<style:graphic-properties ");
    }
    panic!("shape style {style:?} not found in {xml}");
}

fn saved_centimetres(tag: &str, name: &str) -> f64 {
    let value = attribute(tag, name).unwrap_or_else(|| panic!("missing {name} in {tag}"));
    value
        .strip_suffix("cm")
        .unwrap_or_else(|| panic!("{name} is not in cm: {value}"))
        .parse()
        .expect("numeric SVG length")
}

#[test]
fn shape_fill_outline_line_width_and_transparency_reach_saved_style() {
    if !installed() {
        return;
    }
    let files = temporary("impress-catalog-format");
    let mut harness = gui_slides(files.join("backups"), "en");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    let (page_width, page_height) = editor(&mut harness)
        .document_size()
        .expect("formatting page size");
    let requested = Area {
        x: page_width / 4,
        y: page_height / 4,
        width: page_width / 2,
        height: page_height / 2,
    };
    assert!(insert_shape(&mut harness, "shape-rectangle", requested));
    run_until(&mut harness, "shape context", |editor| {
        editor.context() == "Draw"
    });

    click_tab(&mut harness, "Shape Format");
    click_large_control(&mut harness, "Shape Fill");
    click(&mut harness, "#c00000");
    settle(&mut harness);
    click_large_control(&mut harness, "Shape Outline");
    click(&mut harness, "No Color");
    settle(&mut harness);
    editor(&mut harness).run("line-three");
    settle(&mut harness);
    editor(&mut harness).run("transparency-50");
    settle(&mut harness);
    screenshot(&mut harness, "impress-catalog-format.png");

    let path = files.join("format.odp");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    let properties = shape_graphic_properties(&saved);
    eprintln!("formatted shape graphic properties: {properties}");
    assert_eq!(
        attribute(properties, "draw:fill-color"),
        Some("#c00000"),
        "{properties}"
    );
    assert_eq!(
        attribute(properties, "draw:stroke"),
        Some("none"),
        "{properties}"
    );
    let width = saved_centimetres(properties, "svg:stroke-width");
    assert!(
        (width - 0.106).abs() <= 0.002,
        "3 pt is 0.106 cm, saved {width} cm: {properties}"
    );
    assert_eq!(
        attribute(properties, "draw:opacity"),
        Some("50%"),
        "{properties}"
    );

    // Restoring a color after "No Color" must send XLineStyle=1 before the
    // color. This is the branch that previously lacked probe evidence.
    click_large_control(&mut harness, "Shape Outline");
    click(&mut harness, "#0070c0");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    let properties = shape_graphic_properties(&saved);
    eprintln!("restored outline graphic properties: {properties}");
    assert_eq!(
        attribute(properties, "svg:stroke-color"),
        Some("#0070c0"),
        "{properties}"
    );
    assert_ne!(
        attribute(properties, "draw:stroke"),
        Some("none"),
        "{properties}"
    );
}

fn order(editor: &Editor<ImpressModule>) -> Vec<(String, i32)> {
    editor
        .slide_info()
        .effects
        .iter()
        .map(|effect| (effect.preset.clone(), effect.shape))
        .collect()
}

fn wait_for_order(harness: &mut Gui<'_>, what: &str, expected: &[(&str, i32)]) {
    run_until(harness, what, |editor| {
        let actual = order(editor);
        actual.len() == expected.len()
            && actual
                .iter()
                .zip(expected)
                .all(|((preset, shape), (want_preset, want_shape))| {
                    preset == want_preset && shape == want_shape
                })
    });
    assert_eq!(
        order(editor(harness)),
        expected
            .iter()
            .map(|(preset, shape)| ((*preset).to_owned(), *shape))
            .collect::<Vec<_>>()
    );
}

fn select_shape(harness: &mut Gui<'_>, area: Area, what: &str) {
    let center = document_rect(harness, area).center();
    event(harness, Event::PointerMoved(center));
    event(harness, Event::ModifiersChanged(Modifiers::NONE));
    pointer_button(harness, center, true);
    pointer_button(harness, center, false);
    run_until(harness, what, |editor| {
        editor
            .object()
            .is_some_and(|object| area_close(object.area, area))
    });
    settle(harness);
}

#[test]
fn two_animation_effects_reorder_remove_and_survive_reopen() {
    if !installed() {
        return;
    }
    let files = temporary("impress-animation");
    let mut harness = gui_slides(files.join("backups"), "en");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    let (page_width, page_height) = editor(&mut harness)
        .document_size()
        .expect("animation page size");
    let first = Area {
        x: page_width / 10,
        y: page_height / 4,
        width: page_width * 3 / 10,
        height: page_height / 2,
    };
    let second = Area {
        x: page_width * 6 / 10,
        y: page_height / 4,
        width: page_width * 3 / 10,
        height: page_height / 2,
    };

    assert!(insert_shape(&mut harness, "shape-rectangle", first));
    editor(&mut harness).run("animation-fade");
    wait_for_order(
        &mut harness,
        "first fade effect",
        &[("ooo-entrance-fade-in", 0)],
    );

    assert!(insert_shape(&mut harness, "shape-rectangle", second));
    editor(&mut harness).run("animation-wipe");
    let original = [("ooo-entrance-fade-in", 0), ("ooo-entrance-wipe", 1)];
    wait_for_order(&mut harness, "two entrance effects", &original);

    editor(&mut harness).run("animation-pane");
    harness.step();
    settle(&mut harness);
    screenshot(&mut harness, "impress-animation.png");

    // The pane starts on row zero. Move Fade later, then select its new row
    // and move that same effect earlier again.
    click(&mut harness, "1  Fade");
    editor(&mut harness).run("animation-later");
    let swapped = [("ooo-entrance-wipe", 1), ("ooo-entrance-fade-in", 0)];
    wait_for_order(&mut harness, "animation later", &swapped);
    eprintln!("animation later: {:?}", order(editor(&mut harness)));

    click(&mut harness, "2  Fade");
    editor(&mut harness).run("animation-earlier");
    wait_for_order(&mut harness, "animation earlier", &original);
    eprintln!("animation earlier: {:?}", order(editor(&mut harness)));

    let path = files.join("animation.odp");
    save(&mut harness, &path);
    editor(&mut harness).open(path.clone());
    ready_slides(&mut harness, 1);
    wait_for_order(&mut harness, "reopened two effects", &original);
    eprintln!(
        "reopened animation order: {:?}",
        order(editor(&mut harness))
    );

    // Removal is only a pane button, so use that actual GUI path and verify
    // the helper's SlideInfo rather than inferring success from the click.
    // The sidebar stays open across documents.
    editor(&mut harness).open_deck(Some("animation"));
    harness.step();
    settle(&mut harness);
    click(&mut harness, "2  Wipe");
    click(&mut harness, "Remove");
    wait_for_order(
        &mut harness,
        "removed wipe effect",
        &[("ooo-entrance-fade-in", 0)],
    );
    eprintln!("after pane remove: {:?}", order(editor(&mut harness)));

    save(&mut harness, &path);
    editor(&mut harness).open(path);
    ready_slides(&mut harness, 1);
    wait_for_order(
        &mut harness,
        "reopened removed effect",
        &[("ooo-entrance-fade-in", 0)],
    );
    assert!(
        editor(&mut harness)
            .slide_info()
            .effects
            .iter()
            .all(|effect| effect.preset != "ooo-entrance-wipe")
    );
}

#[test]
fn appear_animation_survives_save_and_reopen() {
    if !installed() {
        return;
    }
    let files = temporary("impress-animation-appear");
    let mut harness = gui_slides(files.join("backups"), "en");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    let (width, height) = editor(&mut harness)
        .document_size()
        .expect("animation page size");
    assert!(insert_shape(
        &mut harness,
        "shape-rectangle",
        Area {
            x: width / 4,
            y: height / 4,
            width: width / 2,
            height: height / 2,
        },
    ));

    editor(&mut harness).run("animation-appear");
    wait_for_order(&mut harness, "appear effect", &[("ooo-entrance-appear", 0)]);
    let path = files.join("appear.odp");
    save(&mut harness, &path);
    editor(&mut harness).open(path);
    ready_slides(&mut harness, 1);
    wait_for_order(
        &mut harness,
        "reopened appear effect",
        &[("ooo-entrance-appear", 0)],
    );
}

#[test]
fn animation_copy_and_paste_clone_the_complete_effect_and_survive_reopen() {
    if !installed() {
        return;
    }
    let files = temporary("impress-animation-copy");
    let mut harness = gui_slides(files.join("backups"), "en");
    harness.set_size(egui::vec2(1400.0, 900.0));
    presentation(&mut harness, 1);
    let (width, height) = editor(&mut harness)
        .document_size()
        .expect("animation copy page size");
    let source = Area {
        x: width / 20,
        y: height / 4,
        width: width / 5,
        height: height / 2,
    };
    let target = Area {
        x: width * 2 / 5,
        y: height / 4,
        width: width / 5,
        height: height / 2,
    };
    let unrelated = Area {
        x: width * 3 / 4,
        y: height / 4,
        width: width / 5,
        height: height / 2,
    };

    assert!(insert_shape(&mut harness, "shape-rectangle", source));
    editor(&mut harness).run("animation-fade");
    wait_for_order(
        &mut harness,
        "animation copy source",
        &[("ooo-entrance-fade-in", 0)],
    );

    // Use the real pane and timing dialog to make the copied duration
    // distinct from the default, rather than calling the Python helper directly.
    editor(&mut harness).run("animation-pane");
    harness.step();
    settle(&mut harness);
    click(&mut harness, "1  Fade");
    editor(&mut harness).run("animation-timing");
    harness.step();
    harness.get_by_label("Duration").focus();
    harness.step();
    press(&mut harness, Modifiers::COMMAND, Key::A);
    text(&mut harness, "1.25");
    press(&mut harness, Modifiers::NONE, Key::Enter);
    run_until(&mut harness, "source duration", |editor| {
        editor
            .slide_info()
            .effects
            .first()
            .is_some_and(|effect| (effect.duration - 1.25).abs() < 0.001)
    });

    assert!(insert_shape(&mut harness, "shape-ellipse", target));
    assert!(insert_shape(&mut harness, "shape-rectangle", unrelated));
    editor(&mut harness).run("animation-wipe");
    let original = [("ooo-entrance-fade-in", 0), ("ooo-entrance-wipe", 2)];
    wait_for_order(&mut harness, "unrelated animation", &original);

    let path = files.join("animation-copy.odp");
    save(&mut harness, &path);
    select_shape(&mut harness, source, "animation copy source selection");
    press(&mut harness, Modifiers::ALT | Modifiers::SHIFT, Key::C);
    settle(&mut harness);
    assert!(
        !editor(&mut harness).is_modified(),
        "copying an animation must be read-only"
    );

    // A valid snapshot with no target is a true no-op, not an unsaved edit.
    press(&mut harness, Modifiers::NONE, Key::Escape);
    run_until(&mut harness, "empty animation paste selection", |editor| {
        editor.object().is_none() && editor.cursor().is_none()
    });
    press(&mut harness, Modifiers::ALT | Modifiers::SHIFT, Key::V);
    settle(&mut harness);
    assert!(!editor(&mut harness).is_modified());
    wait_for_order(&mut harness, "empty animation paste", &original);

    select_shape(&mut harness, target, "animation paste target selection");
    press(&mut harness, Modifiers::ALT | Modifiers::SHIFT, Key::V);
    let pasted = [
        ("ooo-entrance-fade-in", 0),
        ("ooo-entrance-wipe", 2),
        ("ooo-entrance-fade-in", 1),
    ];
    wait_for_order(&mut harness, "pasted complete animation", &pasted);
    assert!(
        editor(&mut harness).is_modified(),
        "LibreOffice must report the successful helper paste as modified"
    );
    let effects = editor(&mut harness).slide_info().effects.clone();
    assert!((effects[0].duration - 1.25).abs() < 0.001, "{effects:?}");
    assert!((effects[1].duration - 0.5).abs() < 0.001, "{effects:?}");
    assert!((effects[2].duration - 1.25).abs() < 0.001, "{effects:?}");
    let actual = Area {
        x: effects[2].x,
        y: effects[2].y,
        width: effects[2].width,
        height: effects[2].height,
    };
    // SlideInfo reports 1/100 mm, while pointer fixtures use twips.
    let expected = Area {
        x: target.x * 2540 / 1440,
        y: target.y * 2540 / 1440,
        width: target.width * 2540 / 1440,
        height: target.height * 2540 / 1440,
    };
    assert!(
        (actual.x - expected.x).abs() <= 20
            && (actual.y - expected.y).abs() <= 20
            && (actual.width - expected.width).abs() <= 20
            && (actual.height - expected.height).abs() <= 20,
        "target geometry: expected {expected:?}, got {actual:?}"
    );

    save(&mut harness, &path);
    editor(&mut harness).open(path);
    ready_slides(&mut harness, 1);
    wait_for_order(&mut harness, "reopened copied animation", &pasted);
    let reopened = editor(&mut harness).slide_info().effects.clone();
    assert!((reopened[0].duration - 1.25).abs() < 0.001, "{reopened:?}");
    assert!((reopened[1].duration - 0.5).abs() < 0.001, "{reopened:?}");
    assert!((reopened[2].duration - 1.25).abs() < 0.001, "{reopened:?}");
    assert_eq!(
        reopened[2].shape, 1,
        "the target identity changed: {reopened:?}"
    );

    // Reopening creates a different UNO document. The old snapshot must be
    // rejected without changing either the effects or the clean state.
    select_shape(&mut harness, target, "stale animation snapshot target");
    press(&mut harness, Modifiers::ALT | Modifiers::SHIFT, Key::V);
    settle(&mut harness);
    assert!(!editor(&mut harness).is_modified());
    wait_for_order(&mut harness, "stale animation snapshot rejected", &pasted);
}
