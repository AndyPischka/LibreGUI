// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Real slide-show input against LibreOffice Impress.

mod common;

use std::collections::HashSet;
use std::thread;
use std::time::{Duration, Instant};

use common::*;
use editor::ImpressModule;
use editor::Pointer;
use editor::Screen;
use eframe::egui::{
    self, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, TextureId,
    TouchPhase,
};
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// Every window in these tests is one of Impress.
type Gui<'a> = common::Gui<'a, ImpressModule>;

fn presentation(harness: &mut Gui<'_>, count: usize) {
    editor(harness).new_presentation();
    ready_slides(harness, 1);
    for number in 2..=count {
        editor(harness).run("slide-new");
        run_until(harness, "new slide", |editor| {
            editor.slides().len() == number && editor.current_slide() == number as u32 - 1
        });
    }
    settle(harness);
}

fn select_slide(harness: &mut Gui<'_>, number: usize) {
    harness.get_by_label(&format!("Folie {number}")).click();
    harness.step();
    run_until(harness, "selected slide", |editor| {
        editor.current_slide() == number as u32 - 1
    });
}

#[derive(Debug)]
struct PaintedSlide {
    texture: TextureId,
    bounds: egui::Rect,
    clip: egui::Rect,
}

/// Large, full-slide-aspect image meshes painted in the root output. This
/// excludes the editor's small thumbnails and square document tiles. Immediate
/// viewports are embedded by kittest, so their meshes are present here as well.
fn slide_paints(harness: &Gui<'_>) -> Vec<PaintedSlide> {
    fn visit(shape: &egui::Shape, clip: egui::Rect, aspect: f32, paints: &mut Vec<PaintedSlide>) {
        match shape {
            egui::Shape::Mesh(mesh) => {
                let Some(first) = mesh.vertices.first() else {
                    return;
                };
                let mut bounds = egui::Rect::from_min_size(first.pos, egui::Vec2::ZERO);
                for vertex in &mesh.vertices[1..] {
                    bounds = bounds.union(egui::Rect::from_min_size(vertex.pos, egui::Vec2::ZERO));
                }
                if let TextureId::Managed(id) = mesh.texture_id
                    && id != 0
                    && bounds.width() >= 200.0
                    && bounds.height() >= 100.0
                    && (bounds.width() / bounds.height() - aspect).abs() < 0.03
                {
                    paints.push(PaintedSlide {
                        texture: mesh.texture_id,
                        bounds,
                        clip,
                    });
                }
            }
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    visit(shape, clip, aspect, paints);
                }
            }
            _ => {}
        }
    }

    let aspect = harness
        .state()
        .as_ref()
        .and_then(|editor| editor.document_size())
        .map(|(width, height)| width as f32 / height as f32)
        .unwrap_or(16.0 / 9.0);
    let mut paints = Vec::new();
    for clipped in &harness.output().shapes {
        visit(&clipped.shape, clipped.clip_rect, aspect, &mut paints);
    }
    paints
}

fn slide_textures(harness: &Gui<'_>) -> HashSet<TextureId> {
    slide_paints(harness)
        .into_iter()
        .map(|paint| paint.texture)
        .collect()
}

/// Waits until the real engine's PNG replies have actually been painted,
/// rather than assuming that a fixed sleep is enough.
fn wait_for_pictures(
    harness: &mut Gui<'_>,
    root_textures: &HashSet<TextureId>,
    count: usize,
    what: &str,
) {
    let start = Instant::now();
    let mut pictures = HashSet::new();
    loop {
        harness.step();
        pictures.extend(slide_textures(harness).difference(root_textures).copied());
        if pictures.len() >= count {
            return;
        }
        if start.elapsed() > Duration::from_secs(60) {
            panic!(
                "timed out: {what}; painted {} of {count} new pictures, error {:?}",
                pictures.len(),
                editor(harness).error()
            );
        }
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn show_skips_hidden_slides_and_returns_to_the_last_shown_slide() {
    if !installed() {
        return;
    }
    let files = temporary("impress-show");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 3);

    select_slide(&mut harness, 2);
    editor(&mut harness).run("slide-hide");
    run_until(&mut harness, "hidden middle slide", |editor| {
        editor.slides().len() == 3 && !editor.slides()[1].visible
    });
    assert!(editor(&mut harness).slides()[0].visible);
    assert!(editor(&mut harness).slides()[2].visible);
    select_slide(&mut harness, 1);

    let root_textures = slide_textures(&harness);
    press(&mut harness, Modifiers::NONE, Key::F5);
    run_until(&mut harness, "show-start", |editor| {
        editor.showing() && editor.show_position() == Some(0)
    });
    assert!(!editor(&mut harness).show_end());
    wait_for_pictures(&mut harness, &root_textures, 1, "show slide picture");
    screenshot(&mut harness, "impress-show.png");

    press(&mut harness, Modifiers::NONE, Key::ArrowRight);
    run_until(&mut harness, "Next to the last visible slide", |editor| {
        editor.showing() && editor.show_position() == Some(1)
    });
    assert!(!editor(&mut harness).show_end());

    press(&mut harness, Modifiers::NONE, Key::ArrowRight);
    run_until(&mut harness, "Next to the end screen", |editor| {
        editor.showing() && editor.show_end()
    });
    assert_eq!(editor(&mut harness).show_position(), Some(2));

    press(&mut harness, Modifiers::NONE, Key::ArrowRight);
    run_until(&mut harness, "Next closes the show", |editor| {
        !editor.showing() && editor.current_slide() == 2 && editor.is_complete()
    });
    assert_eq!(editor(&mut harness).current_slide(), 2);
}

/// Focuses the document without clicking a shape, then edits its title.
fn write_title(harness: &mut Gui<'_>, title: &str) {
    settle(harness);
    let at = harness.get_by_label("Dokument").rect().left_top() + egui::vec2(4.0, 4.0);
    harness.drag_at(at);
    harness.step();
    harness.drop_at(at);
    harness.step();
    press(harness, Modifiers::NONE, Key::Tab);
    settle(harness);
    press(harness, Modifiers::NONE, Key::Enter);
    settle(harness);
    text(harness, title);
    settle(harness);
}

fn notes_input<'h>(harness: &'h Gui<'_>) -> egui_kittest::Node<'h> {
    harness
        .get_all_by_label("Notizen")
        .find(|node| node.accesskit_node().role() == egui::Role::TextInput)
        .expect("notes text input")
}

fn label_values(harness: &Gui<'_>) -> Vec<String> {
    harness
        .query_all_by(|node| node.role() == egui::Role::Label)
        .filter_map(|node| node.value())
        .collect()
}

fn clock(harness: &Gui<'_>) -> Option<u64> {
    label_values(harness).iter().find_map(|label| {
        let time = label.strip_prefix("Verstrichen: ")?;
        let (minutes, seconds) = time.split_once(':')?;
        if minutes.len() != 2
            || seconds.len() != 2
            || !minutes.bytes().all(|byte| byte.is_ascii_digit())
            || !seconds.bytes().all(|byte| byte.is_ascii_digit())
        {
            return None;
        }
        Some(minutes.parse::<u64>().ok()? * 60 + seconds.parse::<u64>().ok()?)
    })
}

fn wall_clock(harness: &Gui<'_>) -> Option<String> {
    label_values(harness).iter().find_map(|label| {
        let time = label.strip_prefix("Uhrzeit: ")?.strip_suffix(" UTC")?;
        let valid = time.len() == 8
            && time.bytes().enumerate().all(|(index, byte)| {
                if index == 2 || index == 5 {
                    byte == b':'
                } else {
                    byte.is_ascii_digit()
                }
            });
        valid.then(|| time.to_owned())
    })
}

#[test]
fn presenter_view_captures_notes_and_a_running_clock_in_the_embedded_viewport() {
    if !installed() {
        return;
    }
    const NOTES: &str = "Presenter notes for the first slide";

    let files = temporary("impress-presenter");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 3);
    for (number, title) in ["Current slide", "Hidden slide", "Next slide"]
        .into_iter()
        .enumerate()
    {
        select_slide(&mut harness, number + 1);
        write_title(&mut harness, title);
    }

    select_slide(&mut harness, 2);
    editor(&mut harness).run("slide-hide");
    run_until(&mut harness, "hidden middle slide", |editor| {
        editor.slides().len() == 3 && !editor.slides()[1].visible
    });
    select_slide(&mut harness, 1);
    editor(&mut harness).run("view-notes");
    harness.step();
    notes_input(&harness).focus();
    harness.step();
    assert!(notes_input(&harness).is_focused(), "notes field focus");
    text(&mut harness, NOTES);
    run_until(&mut harness, "presenter notes", |editor| {
        editor.slide_info().notes == NOTES
    });
    // Keep the editor's own notes editor out of the root-window composite.
    editor(&mut harness).run("view-notes");
    settle(&mut harness);

    // Alt+F5 is the real show-presenter shortcut. The kittest context embeds
    // immediate viewports, so both callbacks receive root-window input.
    let root_textures = slide_textures(&harness);
    press(&mut harness, Modifiers::ALT, Key::F5);
    run_until(&mut harness, "show-presenter", |editor| {
        editor.showing()
            && editor.show_position() == Some(0)
            && editor.show_info().len() == 3
            && editor.show_info()[0].notes == NOTES
    });
    harness.step();
    assert!(
        harness.query_all_by_label(NOTES).next().is_some(),
        "presenter notes are missing: {:?}",
        label_values(&harness)
    );
    let started = clock(&harness).expect("presenter running-time label");
    assert!(
        wall_clock(&harness).is_some(),
        "presenter UTC wall clock is missing: {:?}",
        label_values(&harness)
    );
    for _ in 0..8 {
        harness.step();
        if clock(&harness).is_some_and(|now| now > started) {
            break;
        }
    }
    assert!(
        clock(&harness).is_some_and(|now| now > started),
        "presenter clock did not advance from {started}: {:?}",
        label_values(&harness)
    );

    // Both the current and next real engine PNGs must be painted before the
    // capture. This is a root composite, not independent native viewports.
    wait_for_pictures(&mut harness, &root_textures, 2, "presenter slide pictures");
    assert!(harness.query_all_by_label(NOTES).next().is_some());
    screenshot(&mut harness, "presenter.png");

    press(&mut harness, Modifiers::NONE, Key::Escape);
    run_until(&mut harness, "close presenter", |editor| !editor.showing());
}

fn assert_show(harness: &mut Gui<'_>, position: usize, screen: Screen) {
    let editor = editor(harness);
    assert!(editor.showing());
    assert_eq!(editor.show_position(), Some(position));
    assert_eq!(editor.show_screen(), Some(screen));
}

fn wheel(harness: &mut Gui<'_>, y: f32) {
    event(
        harness,
        Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: egui::vec2(0.0, y),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        },
    );
}

#[test]
fn complete_input_mapping_reaches_the_running_show() {
    if !installed() {
        return;
    }
    let files = temporary("impress-show-input-mapping");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 4);
    press(&mut harness, Modifiers::NONE, Key::F5);
    run_until(&mut harness, "input mapping show", |editor| {
        editor.showing() && editor.show_position() == Some(0)
    });

    // Digits accumulate without navigating; Enter uses document numbering.
    press(&mut harness, Modifiers::NONE, Key::Num3);
    assert_show(&mut harness, 0, Screen::Slide);
    press(&mut harness, Modifiers::NONE, Key::Enter);
    assert_show(&mut harness, 2, Screen::Slide);

    for key in [
        Key::N,
        Key::Enter,
        Key::PageDown,
        Key::ArrowRight,
        Key::ArrowDown,
        Key::Space,
    ] {
        press(&mut harness, Modifiers::NONE, Key::Home);
        assert_show(&mut harness, 0, Screen::Slide);
        press(&mut harness, Modifiers::NONE, key);
        assert_show(&mut harness, 1, Screen::Slide);
    }
    for key in [
        Key::P,
        Key::PageUp,
        Key::ArrowLeft,
        Key::ArrowUp,
        Key::Backspace,
    ] {
        press(&mut harness, Modifiers::NONE, Key::End);
        assert_show(&mut harness, 3, Screen::Slide);
        press(&mut harness, Modifiers::NONE, key);
        assert_show(&mut harness, 2, Screen::Slide);
    }

    for key in [Key::B, Key::Period] {
        press(&mut harness, Modifiers::NONE, key);
        assert_show(&mut harness, 2, Screen::Black);
        press(&mut harness, Modifiers::NONE, key);
        assert_show(&mut harness, 2, Screen::Slide);
    }
    for key in [Key::W, Key::Comma] {
        press(&mut harness, Modifiers::NONE, key);
        assert_show(&mut harness, 2, Screen::White);
        press(&mut harness, Modifiers::NONE, key);
        assert_show(&mut harness, 2, Screen::Slide);
    }

    for (key, pointer) in [
        (Key::L, Pointer::Laser),
        (Key::H, Pointer::Hidden),
        (Key::A, Pointer::Auto),
    ] {
        press(&mut harness, Modifiers::COMMAND, key);
        assert_eq!(editor(&mut harness).show_pointer(), Some(pointer));
    }

    press(&mut harness, Modifiers::NONE, Key::Home);
    let at = egui::pos2(500.0, 350.0);
    event(&mut harness, Event::PointerMoved(at));
    event(
        &mut harness,
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
    );
    assert_show(&mut harness, 1, Screen::Slide);
    event(
        &mut harness,
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
    );
    assert_show(&mut harness, 1, Screen::Slide);

    press(&mut harness, Modifiers::NONE, Key::Home);
    wheel(&mut harness, -1.0);
    assert_show(&mut harness, 1, Screen::Slide);
    press(&mut harness, Modifiers::NONE, Key::End);
    wheel(&mut harness, 1.0);
    assert_show(&mut harness, 2, Screen::Slide);

    press(&mut harness, Modifiers::NONE, Key::Escape);
    run_until(&mut harness, "Escape closes input mapping show", |editor| {
        !editor.showing()
    });
}

#[test]
fn engine_crash_keeps_cached_show_until_it_closes_then_restarts() {
    if !installed() {
        return;
    }
    let files = temporary("impress-show-engine-crash");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 2);
    press(&mut harness, Modifiers::NONE, Key::F5);
    run_until(&mut harness, "show and both pictures ready", |editor| {
        editor.showing()
            && editor.show_picture_arrived_at(0).is_some()
            && editor.show_picture_arrived_at(1).is_some()
    });
    press(&mut harness, Modifiers::NONE, Key::ArrowRight);
    run_until(&mut harness, "second show picture painted", |editor| {
        editor.show_position() == Some(1) && editor.show_picture_painted_at(1).is_some()
    });

    editor(&mut harness).kill_engine();
    for _ in 0..20 {
        harness.step();
        thread::sleep(Duration::from_millis(10));
    }
    assert!(editor(&mut harness).showing());
    assert_eq!(editor(&mut harness).show_position(), Some(1));
    assert!(editor(&mut harness).show_picture_painted_at(1).is_some());

    press(&mut harness, Modifiers::NONE, Key::Escape);
    run_until(&mut harness, "restart after show closes", |editor| {
        !editor.showing()
            && editor.is_complete()
            && editor.slides().len() == 2
            && editor.notice().is_some()
    });
    assert_eq!(editor(&mut harness).current_slide(), 1);
}

#[test]
fn interrupted_save_during_show_restarts_only_after_it_closes() {
    if !installed() {
        return;
    }
    let files = temporary("impress-show-interrupted-save");
    let mut harness = gui_slides(files.join("backups"), "de");
    editor(&mut harness).set_backup_delay(PAUSE, 1e6);
    presentation(&mut harness, 2);
    run_until(&mut harness, "show backup", |editor| editor.is_backed_up());
    settle(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::F5);
    run_until(&mut harness, "show and both pictures ready", |editor| {
        editor.showing()
            && editor.show_picture_arrived_at(0).is_some()
            && editor.show_picture_arrived_at(1).is_some()
    });
    press(&mut harness, Modifiers::NONE, Key::ArrowRight);
    run_until(&mut harness, "second show picture painted", |editor| {
        editor.show_position() == Some(1) && editor.show_picture_painted_at(1).is_some()
    });

    let generation = editor(&mut harness).document_generation();
    let target = files.join("show-interrupted.odp");
    editor(&mut harness).kill_engine();
    editor(&mut harness).save_to(target.clone());
    run_until(&mut harness, "save interruption during show", |editor| {
        editor.showing()
            && editor
                .notice()
                .is_some_and(|notice| notice.contains("Speichern wurde abgebrochen"))
    });
    assert_eq!(editor(&mut harness).document_generation(), generation);
    assert!(editor(&mut harness).is_modified());
    assert_eq!(editor(&mut harness).show_position(), Some(1));
    assert!(editor(&mut harness).show_picture_painted_at(1).is_some());
    assert!(!target.exists());

    press(&mut harness, Modifiers::NONE, Key::Escape);
    run_until(
        &mut harness,
        "interrupted save restart after show",
        |editor| {
            !editor.showing()
                && editor.document_generation() > generation
                && editor.is_complete()
                && editor.slides().len() == 2
                && editor.notice().is_some_and(|notice| {
                    notice.contains("Speichern wurde abgebrochen")
                        && notice.contains("aus der Sicherung wiederhergestellt")
                })
        },
    );
    assert!(editor(&mut harness).is_modified());
    assert_eq!(editor(&mut harness).current_slide(), 1);
    assert!(!target.exists());

    // The deferred restart did not replay Save; an explicit new one works.
    save(&mut harness, &target);
    assert!(target.exists());
}

#[test]
fn animated_slide_show_reports_the_final_state_fallback() {
    if !installed() {
        return;
    }
    let files = temporary("impress-show-animation-notice");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 1);
    editor(&mut harness).run("layout-blank");
    settle(&mut harness);
    editor(&mut harness).run("shape-rectangle");
    harness.get_by_label("Dokument").click();
    harness.step();
    run_until(&mut harness, "animation shape", |editor| {
        editor.object().is_some_and(|object| object.kind == 33)
    });
    editor(&mut harness).run("animation-fade");
    run_until(&mut harness, "animation before show", |editor| {
        !editor.slide_info().effects.is_empty()
    });
    assert_eq!(editor(&mut harness).notice(), None);

    press(&mut harness, Modifiers::NONE, Key::F5);
    run_until(&mut harness, "final-state fallback notice", |editor| {
        editor.showing()
            && editor.show_info().len() == 1
            && !editor.show_info()[0].effects.is_empty()
            && editor.notice().is_some()
    });
    press(&mut harness, Modifiers::NONE, Key::Escape);
    run_until(&mut harness, "close fallback show", |editor| {
        !editor.showing()
    });
}

#[test]
fn non_default_transition_paints_both_real_slide_textures_with_push_geometry() {
    if !installed() {
        return;
    }
    let files = temporary("impress-show-transition-painting");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 2);

    // The transition belongs to the slide being entered, not the slide left.
    select_slide(&mut harness, 2);
    editor(&mut harness).run("transition-push");
    run_until(&mut harness, "push transition metadata", |editor| {
        editor.slide_info().transition_type == 35
            && editor.slide_info().transition_subtype == 99
            && editor.slide_info().transition_duration == 1.0
    });
    editor(&mut harness).refresh_show_info();
    run_until(&mut harness, "push transition in show metadata", |editor| {
        editor.show_info().len() == 2
            && editor.show_info()[1].transition_type == 35
            && editor.show_info()[1].transition_subtype == 99
    });
    select_slide(&mut harness, 1);

    let root_textures = slide_textures(&harness);
    press(&mut harness, Modifiers::NONE, Key::F5);
    run_until(
        &mut harness,
        "both real transition pictures ready",
        |editor| {
            editor.showing()
                && editor.show_position() == Some(0)
                && editor.show_picture_arrived_at(0).is_some()
                && editor.show_picture_arrived_at(1).is_some()
                && editor.show_picture_painted_at(0).is_some()
        },
    );
    let old_textures: HashSet<_> = slide_textures(&harness)
        .difference(&root_textures)
        .copied()
        .collect();
    assert_eq!(
        old_textures.len(),
        1,
        "initial show paints: {old_textures:?}"
    );
    let old = *old_textures.iter().next().expect("old slide texture");

    // Send only key-down, then advance exactly one 250 ms harness frame. This
    // captures the one-second transition at t=0.25 instead of at its endpoint.
    event(
        &mut harness,
        Event::Key {
            key: Key::ArrowRight,
            pressed: true,
            modifiers: Modifiers::NONE,
            repeat: false,
            physical_key: None,
        },
    );
    assert_show(&mut harness, 1, Screen::Slide);
    let started = harness.ctx.input(|input| input.time);
    harness.step();
    let elapsed = harness.ctx.input(|input| input.time) - started;
    assert!(elapsed > 0.0 && elapsed < 1.0, "transition time {elapsed}");

    let paints = slide_paints(&harness);
    let old_paint = paints
        .iter()
        .find(|paint| paint.texture == old)
        .expect("old slide remains painted during push");
    let new_paint = paints
        .iter()
        .find(|paint| paint.texture != old && !root_textures.contains(&paint.texture))
        .expect("new real slide texture is painted during push");
    println!("push transition at {elapsed:.3}s: old {old_paint:?}, new {new_paint:?}");
    assert!(
        new_paint.bounds.center().x - old_paint.bounds.center().x > old_paint.bounds.width() * 0.5,
        "push layers must have opposite horizontal offsets: {paints:?}"
    );
    assert!(
        new_paint.clip.width() > 0.0 && new_paint.clip.width() < new_paint.bounds.width() * 0.98,
        "push must clip the incoming slide to a partial strip: {new_paint:?}"
    );
    screenshot(&mut harness, "impress-transition-push.png");

    press(&mut harness, Modifiers::NONE, Key::Escape);
    run_until(&mut harness, "close painted transition show", |editor| {
        !editor.showing()
    });
}

#[test]
fn automatic_advance_dialog_metadata_and_timer_reach_the_next_slide() {
    if !installed() {
        return;
    }
    let files = temporary("impress-show-automatic-advance");
    let mut harness = gui_slides(files.join("backups"), "de");
    presentation(&mut harness, 2);
    select_slide(&mut harness, 1);

    editor(&mut harness).run("transition-timing");
    run_until(&mut harness, "timing dialog", |editor| editor.has_dialog());
    harness.step();
    harness.step();
    harness.get_by_label("Nach").click();
    harness.step();
    press(&mut harness, Modifiers::NONE, Key::Tab);
    press(&mut harness, Modifiers::COMMAND, Key::A);
    text(&mut harness, "1");
    harness.get_by_label("OK").click();
    run_until(&mut harness, "automatic metadata", |editor| {
        !editor.has_dialog() && editor.slide_info().change == 1 && editor.slide_info().duration == 1
    });

    let path = files.join("automatic.odp");
    save(&mut harness, &path);
    editor(&mut harness).open(path);
    ready_slides(&mut harness, 2);
    editor(&mut harness).refresh_show_info();
    run_until(&mut harness, "reopened automatic metadata", |editor| {
        editor.show_info().len() == 2
            && editor.show_info()[0].change == 1
            && editor.show_info()[0].duration == 1
    });

    let started = Instant::now();
    let ui_started = harness.ctx.input(|input| input.time);
    press(&mut harness, Modifiers::NONE, Key::F5);
    run_until(&mut harness, "automatic next slide", |editor| {
        editor.showing() && editor.show_position() == Some(1)
    });
    let elapsed = started.elapsed();
    let ui_elapsed = harness.ctx.input(|input| input.time) - ui_started;
    println!("automatic advance after dialog and reopen: wall {elapsed:?}, egui {ui_elapsed:.3}s");
    assert!(
        ui_elapsed >= 1.0,
        "the one-second advance fired too early on ShowView's clock: {ui_elapsed:.3}s"
    );
    press(&mut harness, Modifiers::NONE, Key::Escape);
    run_until(&mut harness, "close automatic show", |editor| {
        !editor.showing()
    });
}
