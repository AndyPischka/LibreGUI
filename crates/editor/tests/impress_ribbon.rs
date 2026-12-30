// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Kittest coverage for the audited Impress ribbon and status-bar behavior.

mod common;

use common::*;
use editor::ImpressModule;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton};
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// Every window in these tests is one of Impress.
type Gui<'a> = common::Gui<'a, ImpressModule>;

const NEW_DESIGN: &str = "New Presentation from Design …";
const NEW_SLIDE_LAYOUT: &str = "Choose layout for new slide";

fn presentation(name: &str) -> Gui<'static> {
    let files = temporary(name);
    let mut harness = gui_slides(files.join("backups"), "en");
    harness.set_size(egui::vec2(1400.0, 900.0));
    editor(&mut harness).new_presentation();
    ready_slides(&mut harness, 1);
    settle(&mut harness);
    harness
}

fn click_tab(harness: &mut Gui<'_>, label: &str) {
    harness
        .get_all_by_label(label)
        .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap_or_else(|| panic!("missing ribbon tab {label}"))
        .click();
    harness.step();
    harness.step();
}

fn click(harness: &mut Gui<'_>, label: &str) {
    harness.get_by_label(label).click();
    harness.step();
    harness.step();
}

fn escape(harness: &mut Gui<'_>) {
    press(harness, Modifiers::NONE, Key::Escape);
    harness.step();
}

fn selected(harness: &mut Gui<'_>, label: &str) -> bool {
    harness
        .query_all_by_label(label)
        .any(|node| node.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
}

fn in_status<M: editor::Module>(harness: &mut common::Gui<'_, M>, label: &str) -> bool {
    harness
        .query_all_by_label(label)
        .any(|node| node.rect().top() > 800.0)
}

fn click_status(harness: &mut Gui<'_>, label: &str) {
    harness
        .query_all_by_label(label)
        .rfind(|node| node.rect().top() > 800.0)
        .unwrap_or_else(|| panic!("missing status button {label}"))
        .click();
    harness.step();
}

fn click_document(harness: &mut Gui<'_>) {
    let at = harness.get_by_label("Document").rect().center();
    event(harness, Event::PointerMoved(at));
    for pressed in [true, false] {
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
}

#[test]
fn status_views_and_new_design_are_slide_only() {
    if !installed() {
        return;
    }
    let files = temporary("impress-ribbon-status");
    // Writer's window first, then one of Impress: neither turns into the other.
    let mut harness = common::gui(files.join("backups"), "en");
    harness.set_size(egui::vec2(1400.0, 900.0));
    editor(&mut harness).new_document();
    ready(&mut harness);
    settle(&mut harness);

    harness.get_by_label("File").click();
    harness.step();
    harness.step();
    assert!(harness.query_by_label(NEW_DESIGN).is_none());
    press(&mut harness, Modifiers::NONE, Key::Escape);
    harness.step();
    assert!(in_status(&mut harness, "Page Width"));
    for label in ["Notes", "Normal", "Slide Sorter", "From Beginning"] {
        assert!(!in_status(&mut harness, label), "Writer shows {label}");
    }
    drop(harness);

    let mut harness = gui_slides(files.join("slides-backups"), "en");
    harness.set_size(egui::vec2(1400.0, 900.0));
    editor(&mut harness).new_presentation();
    ready_slides(&mut harness, 1);
    settle(&mut harness);
    click(&mut harness, "File");
    assert!(harness.query_by_label(NEW_DESIGN).is_some());
    escape(&mut harness);
    for label in [
        "Notes",
        "Normal",
        "Slide Sorter",
        "From Beginning",
        "Fit to window",
    ] {
        assert!(in_status(&mut harness, label), "Slides lack {label}");
    }
    assert!(harness.query_by_label("Slide 1 of 1").is_some());

    click_status(&mut harness, "Notes");
    settle(&mut harness);
    harness.get_by_role_and_label(egui::accesskit::Role::TextInput, "Notes");
}

#[test]
fn new_slide_split_and_layout_previews_insert_and_apply() {
    if !installed() {
        return;
    }
    let mut harness = presentation("impress-ribbon-layouts");

    click(&mut harness, "New slide");
    run_until(&mut harness, "split New Slide", |editor| {
        editor.slides().len() == 2 && editor.current_slide() == 1
    });

    click(&mut harness, NEW_SLIDE_LAYOUT);
    assert!(harness.query_by_label("Title and Content").is_some());
    click(&mut harness, "Title and Content");
    run_until(&mut harness, "insert with layout", |editor| {
        editor.slides().len() == 3 && editor.current_slide() == 2 && editor.slide_info().layout == 1
    });

    click(&mut harness, "Layout");
    assert!(selected(&mut harness, "Title and Content"));
    click(&mut harness, "Blank");
    run_until(&mut harness, "apply layout preview", |editor| {
        editor.slides().len() == 3 && editor.slide_info().layout == 20
    });
}

#[test]
fn insert_catalog_is_complete_and_chart_is_clickable() {
    if !installed() {
        return;
    }
    let mut harness = presentation("impress-ribbon-insert");
    click_tab(&mut harness, "Insert");
    assert!(harness.query_by_label("Picture …").is_some());
    assert!(harness.query_by_label("Chart").is_some());

    click(&mut harness, "Shapes");
    for label in [
        "Rectangles",
        "Basic Shapes",
        "Block Arrows",
        "Symbols",
        "Flowchart",
        "Stars and Banners",
        "Callouts",
        "Rectangle",
        "Cloud Callout",
    ] {
        assert!(
            harness.query_by_label(label).is_some(),
            "shape catalog lacks {label}"
        );
    }
    escape(&mut harness);

    assert!(!editor(&mut harness).is_modified());
    click(&mut harness, "Chart");
    run_until(&mut harness, "chart inserted from ribbon", |editor| {
        editor.is_modified()
    });
}

#[test]
fn shape_format_exposes_text_box_and_shape_merge() {
    if !installed() {
        return;
    }
    let mut harness = presentation("impress-ribbon-shape-format");
    click_tab(&mut harness, "Insert");
    click(&mut harness, "Shapes");
    click(&mut harness, "Rectangle");
    click_document(&mut harness);
    run_until(&mut harness, "shape inserted from catalog", |editor| {
        editor.object().is_some() && editor.context() == "Draw"
    });
    settle(&mut harness);

    click_tab(&mut harness, "Shape Format");
    assert!(harness.query_by_label("Text Box").is_some());
    assert!(harness.query_by_label("Merge Shapes").is_some());
}

#[test]
fn transition_catalog_distinguishes_cover_from_uncover() {
    if !installed() {
        return;
    }
    let mut harness = presentation("impress-ribbon-transition");
    editor(&mut harness).run("transition-uncover");
    run_until(&mut harness, "uncover helper state", |editor| {
        editor.slide_info().transition_type == 36
            && editor.slide_info().transition_subtype == 99
            && !editor.slide_info().transition_direction
    });

    click_tab(&mut harness, "Transitions");
    click(&mut harness, "Transition");
    assert!(selected(&mut harness, "Uncover"));
    assert!(!selected(&mut harness, "Cover"));
}

#[test]
fn design_dialog_displays_installed_otp_thumbnails() {
    if !installed() {
        return;
    }
    let designs = match engine_host::presentation_designs() {
        Ok(designs) => designs,
        Err(error) => {
            eprintln!("skipped: no design directory: {error}");
            return;
        }
    };
    let mut previewed = None;
    for file in designs {
        if matches!(
            engine_host::presentation_design_thumbnail(&file),
            Ok(Some(_))
        ) {
            previewed = Some(file);
            break;
        }
    }
    let Some(file) = previewed else {
        eprintln!("skipped: no installed OTP contains a thumbnail");
        return;
    };
    let name = std::path::Path::new(&file)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .replace('_', " ");

    let mut harness = presentation("impress-ribbon-designs");
    let images_before = harness
        .query_all_by_role(egui::accesskit::Role::Image)
        .count();
    click(&mut harness, "File");
    click(&mut harness, NEW_DESIGN);
    harness.step();
    assert!(harness.query_by_label(&name).is_some());
    assert!(
        harness
            .query_all_by_role(egui::accesskit::Role::Image)
            .count()
            > images_before,
        "the OTP thumbnail was not displayed for {name}"
    );
    screenshot(&mut harness, "impress-ribbon-designs.png");
}
