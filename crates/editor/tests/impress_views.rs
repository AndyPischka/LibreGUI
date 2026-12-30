// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Impress' sorter, master and notes-page views against real LibreOffice.

mod common;

use std::path::Path;

use common::*;
use editor::ImpressModule;
use eframe::egui::{self, Key, Modifiers};
use egui_kittest::kittest::Queryable as _;

/// Every window in these tests is one of Impress.
type Gui<'a> = common::Gui<'a, ImpressModule>;

fn new_presentation(harness: &mut Gui<'_>) {
    editor(harness).new_presentation();
    ready_slides(harness, 1);
    settle(harness);
}

/// Gives the document keyboard focus without clicking a placeholder.
fn focus_document(harness: &mut Gui<'_>) {
    settle(harness);
    let at = harness.get_by_label("Dokument").rect().left_top() + egui::vec2(4.0, 4.0);
    harness.drag_at(at);
    harness.step();
    harness.drop_at(at);
    harness.step();
}

/// The saved slide bodies, in document order and without their opening tag's
/// preceding markup. Master pages live in styles.xml, not in this list.
fn saved_slides(content: &str) -> Vec<&str> {
    content
        .split("<draw:page ")
        .skip(1)
        .map(|page| {
            page.split("</draw:page>")
                .next()
                .expect("end of saved slide")
        })
        .collect()
}

fn named_style<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let marker = format!("<style:style style:name=\"{name}\"");
    let start = xml.find(&marker)?;
    Some(
        xml[start..]
            .split("</style:style>")
            .next()
            .expect("end of saved style"),
    )
}

fn saved_named_style(path: &Path, name: &str) -> String {
    let styles = xml(path, "styles.xml");
    let content = xml(path, "content.xml");
    named_style(&styles, name)
        .or_else(|| named_style(&content, name))
        .unwrap_or_else(|| panic!("saved style {name:?} is missing"))
        .to_owned()
}

/// LibreOffice stores a hidden slide's visibility on its automatic
/// drawing-page style rather than directly on the draw:page element.
fn saved_slide_is_hidden(content: &str, slide: &str) -> bool {
    let style = slide
        .split_once("draw:style-name=\"")
        .expect("saved slide style reference")
        .1
        .split('"')
        .next()
        .expect("saved slide style name");
    named_style(content, style)
        .unwrap_or_else(|| panic!("saved drawing-page style {style:?} is missing"))
        .contains("presentation:visibility=\"hidden\"")
}

/// LibreOffice sometimes loses its view while it opens a presentation. It then
/// reports the first slide as the current one for good.
#[test]
fn every_new_presentation_follows_its_slides() {
    if !installed() {
        return;
    }
    let files = temporary("impress-view-kept");
    for _ in 0..4 {
        let mut harness = gui_slides(files.join("backups"), "de");
        new_presentation(&mut harness);
        editor(&mut harness).run("slide-new");
        run_until(&mut harness, "second slide", |editor| {
            editor.current_slide() == 1 && editor.slides().len() == 2 && editor.slides()[1].selected
        });
    }
}

#[test]
fn sorter_drag_changes_the_saved_slide_order() {
    if !installed() {
        return;
    }
    let files = temporary("impress-view-sorter");
    let mut harness = gui_slides(files.join("backups"), "de");
    // The strip of the sidebar takes its share of the width.
    harness.set_size(egui::vec2(736.0, 760.0));
    new_presentation(&mut harness);
    for count in 2..=4 {
        editor(&mut harness).run("slide-new");
        ready_slides(&mut harness, count);
    }
    // The number of slides can be known before the new slide is shown.
    run_until(&mut harness, "slide four", |editor| {
        editor.current_slide() == 3
    });

    // Hiding slide four gives its identity a marker that survives in ODP.
    editor(&mut harness).run("slide-hide");
    run_until(&mut harness, "hide slide four", |editor| {
        editor.slides().len() == 4 && !editor.slides()[3].visible
    });
    editor(&mut harness).run("view-sorter");
    settle(&mut harness);
    harness.step();

    let first = harness.get_by_label("Folie 1").rect();
    let second = harness.get_by_label("Folie 2").rect();
    let fourth = harness.get_by_label("Folie 4").rect();
    assert!(second.left() > first.left(), "slides 1 and 2 share a row");
    assert!(
        fourth.top() > first.top() && fourth.left() == first.left(),
        "four slides form a 3 by 2 grid at this width: {first:?} {second:?} {fourth:?}"
    );
    screenshot(&mut harness, "impress-sorter.png");

    // Make the dragged slide the only selected one, then use the actual grid.
    harness.get_by_label("Folie 4").click();
    harness.step();
    run_until(&mut harness, "select slide four", |editor| {
        editor.current_slide() == 3
            && editor
                .slides()
                .iter()
                .enumerate()
                .filter(|(_, slide)| slide.selected)
                .map(|(part, _)| part)
                .collect::<Vec<_>>()
                == [3]
    });
    settle(&mut harness);
    let first = harness.get_by_label("Folie 1").rect();
    let fourth = harness.get_by_label("Folie 4").rect();
    let from = fourth.center();
    let to = first.left_top() + egui::vec2(2.0, 2.0);
    harness.drag_at(from);
    harness.step();
    harness.hover_at(to);
    harness.step();
    harness.drop_at(to);
    harness.step();

    run_until(&mut harness, "drag slide four to the start", |editor| {
        editor.slides().len() == 4
            && !editor.slides()[0].visible
            && editor.slides()[1..].iter().all(|slide| slide.visible)
    });
    let path = files.join("sorter.odp");
    editor(&mut harness).save_to(path.clone());
    run_until(&mut harness, "saving from the sorter", |editor| {
        editor.path() == Some(&path) && !editor.is_modified()
    });
    assert_eq!(editor(&mut harness).notice(), None);
    let content = xml(&path, "content.xml");
    let slides = saved_slides(&content);
    assert_eq!(slides.len(), 4, "{content}");
    assert!(
        saved_slide_is_hidden(&content, slides[0]),
        "the dragged slide is not first in the saved file: {content}"
    );
    assert!(
        slides[1..]
            .iter()
            .all(|slide| !saved_slide_is_hidden(&content, slide)),
        "the hidden-slide marker moved to the wrong saved slide: {content}"
    );
    println!("saved slide order verified in {}", path.display());
}

#[test]
fn master_title_bold_survives_closing_and_saving() {
    if !installed() {
        return;
    }
    let files = temporary("impress-view-master");
    let mut harness = gui_slides(files.join("backups"), "de");
    new_presentation(&mut harness);
    let normal_size = editor(&mut harness).document_size();

    editor(&mut harness).run("view-master");
    run_until(&mut harness, "master view", |editor| {
        editor.is_complete() && editor.context() == "MasterPage"
    });
    settle(&mut harness);
    harness.step();
    assert!(
        harness.query_all_by_label("Standard").any(|node| {
            let rect = node.rect();
            rect.top() > 100.0 && rect.right() <= 190.0
        }),
        "the master list has no Standard entry"
    );
    screenshot(&mut harness, "impress-master.png");

    // Tab through the real master objects until LibreOffice identifies the
    // title placeholder (kind 20), then apply Bold through the UNO command.
    focus_document(&mut harness);
    let mut title_selected = false;
    for _ in 0..8 {
        press(&mut harness, Modifiers::NONE, Key::Tab);
        settle(&mut harness);
        if editor(&mut harness)
            .object()
            .is_some_and(|object| object.kind == 20)
        {
            title_selected = true;
            break;
        }
    }
    if !title_selected {
        let editor = editor(&mut harness);
        panic!(
            "UI blocker: Tab did not select the master title; context {:?}, object {:?}, cursor {:?}",
            editor.context(),
            editor.object(),
            editor.cursor()
        );
    }
    editor(&mut harness).run("bold");
    run_until(&mut harness, "bold master title", |editor| {
        editor.command_state("Bold") == "true"
    });
    settle(&mut harness);

    editor(&mut harness).run("master-close");
    run_until(&mut harness, "close master view", |editor| {
        editor.is_complete()
            && editor.context() != "MasterPage"
            && editor.document_size() == normal_size
    });
    let path = files.join("master.odp");
    save(&mut harness, &path);
    let title = saved_named_style(&path, "Standard-title");
    assert!(
        title.contains("fo:font-weight=\"bold\""),
        "the saved Standard-title master style is not bold: {title}"
    );
    println!("saved master style verified in {}", path.display());
}

#[test]
fn notes_page_and_normal_view_round_trip() {
    if !installed() {
        return;
    }
    let files = temporary("impress-view-notes-page");
    let mut harness = gui_slides(files.join("backups"), "de");
    new_presentation(&mut harness);
    let normal_size = editor(&mut harness).document_size();

    editor(&mut harness).run("view-notes-page");
    run_until(&mut harness, "notes page", |editor| {
        editor.is_complete()
            && editor.context() == "NotesPage"
            && editor.document_size() == Some((12241, 15841))
    });
    settle(&mut harness);
    screenshot(&mut harness, "impress-notes-page.png");

    editor(&mut harness).run("view-normal");
    run_until(&mut harness, "normal view", |editor| {
        editor.is_complete()
            && editor.context() == "DrawPage"
            && editor.document_size() == normal_size
    });
    settle(&mut harness);
    assert!(
        harness.query_all_by_label("Folie 1").next().is_some(),
        "the normal slide thumbnail pane did not return"
    );
}

#[test]
fn special_view_round_trips_and_direct_save_stay_clean() {
    if !installed() {
        return;
    }
    let files = temporary("impress-view-clean-roundtrip");
    let mut harness = gui_slides(files.join("backups"), "de");
    new_presentation(&mut harness);
    let normal_size = editor(&mut harness).document_size();
    let path = files.join("clean.odp");
    save(&mut harness, &path);

    editor(&mut harness).run("view-master");
    run_until(&mut harness, "clean master view", |editor| {
        editor.is_complete() && editor.context() == "MasterPage"
    });
    assert!(!editor(&mut harness).is_modified());

    // The engine also declines master thumbnails, but the app must not send
    // requests in the first place. Wait beyond the thumbnail request quiet
    // period so an erroneous left-pane paint could not be hidden by it.
    editor(&mut harness).reset_thumbnail_metrics();
    std::thread::sleep(std::time::Duration::from_millis(200));
    for _ in 0..5 {
        harness.step();
    }
    assert_eq!(
        editor(&mut harness).thumbnail_metric(0).requests,
        0,
        "the master view requested a left-pane slide thumbnail"
    );
    editor(&mut harness).run("master-close");
    run_until(&mut harness, "clean master return", |editor| {
        editor.is_complete()
            && editor.context() == "DrawPage"
            && editor.document_size() == normal_size
    });
    assert!(!editor(&mut harness).is_modified());

    editor(&mut harness).run("view-notes-page");
    run_until(&mut harness, "clean notes view", |editor| {
        editor.is_complete() && editor.context() == "NotesPage"
    });
    assert!(!editor(&mut harness).is_modified());
    editor(&mut harness).run("view-normal");
    run_until(&mut harness, "clean notes return", |editor| {
        editor.is_complete()
            && editor.context() == "DrawPage"
            && editor.document_size() == normal_size
    });
    assert!(!editor(&mut harness).is_modified());

    // Saving directly from a special view must flush the asynchronous return
    // before LibreOffice writes the file.
    editor(&mut harness).run("view-master");
    run_until(&mut harness, "master before direct save", |editor| {
        editor.is_complete() && editor.context() == "MasterPage"
    });
    let direct = files.join("direct.odp");
    editor(&mut harness).save_to(direct.clone());
    run_until(&mut harness, "direct save returned to normal", |editor| {
        editor.path() == Some(&direct)
            && !editor.is_modified()
            && editor.context() == "DrawPage"
            && editor.document_size() == normal_size
    });
}

#[test]
fn show_from_special_views_waits_for_normal_size_and_context() {
    if !installed() {
        return;
    }
    let files = temporary("impress-show-from-special-view");
    let mut harness = gui_slides(files.join("backups"), "de");
    new_presentation(&mut harness);
    let normal_size = editor(&mut harness).document_size();

    for view in ["view-master", "view-notes-page"] {
        editor(&mut harness).run(view);
        run_until(&mut harness, "special view before show", |editor| {
            editor.is_complete() && editor.context() != "DrawPage"
        });
        editor(&mut harness).run("show-start");
        run_until(&mut harness, "show starts only in normal view", |editor| {
            if editor.showing() {
                assert_eq!(editor.document_size(), normal_size);
                assert_eq!(editor.context(), "DrawPage");
            }
            editor.showing()
        });
        press(&mut harness, Modifiers::NONE, Key::Escape);
        run_until(&mut harness, "show closes", |editor| !editor.showing());
        run_until(&mut harness, "normal view after show", |editor| {
            editor.is_complete()
                && editor.context() == "DrawPage"
                && editor.document_size() == normal_size
        });
    }
}
