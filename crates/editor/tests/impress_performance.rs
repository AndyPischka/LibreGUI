// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Wall-clock measurements against the whole Impress GUI and a real LibreOffice.
//! These are ignored measurements, not performance targets that fail on slow machines.
//! Run with `cargo test --release -p app --test impress_performance -- --ignored --nocapture`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use common::*;
use editor::ImpressModule;
use eframe::egui::{self, Event, Key, Modifiers};
use egui_kittest::kittest::Queryable as _;

/// Every window in these tests is one of Impress.
type Gui<'a> = common::Gui<'a, ImpressModule>;

/// The default test runner is parallel; concurrent LibreOffice instances would
/// contend for CPU and make these wall-clock measurements incomparable.
static MEASUREMENT_LOCK: Mutex<()> = Mutex::new(());

/// Gives the document keyboard focus without clicking a placeholder.
fn focus_document(harness: &mut Gui<'_>) {
    settle(harness);
    let at = harness.get_by_label("Dokument").rect().left_top() + egui::vec2(4.0, 4.0);
    harness.drag_at(at);
    harness.step();
    harness.drop_at(at);
    harness.step();
}

/// Key to a repainted tile through the whole presentation GUI, without GPU drawing.
#[test]
#[ignore = "measurement"]
fn impress_typing_latency() {
    if !installed() {
        return;
    }
    let _guard = MEASUREMENT_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let files = temporary("impress-typing-latency");
    let mut harness = gui_slides(files.join("backups"), "de");
    editor(&mut harness).set_backup_delay(1e9, 1e9);
    editor(&mut harness).new_presentation();
    ready_slides(&mut harness, 1);
    focus_document(&mut harness);

    // Tab selects the title placeholder and Enter enters its text edit mode.
    press(&mut harness, Modifiers::NONE, Key::Tab);
    settle(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::Enter);
    settle(&mut harness);

    // A warm-up key proves that the following events really edit the slide.
    text(&mut harness, "x");
    run_until(&mut harness, "presentation text edit", |editor| {
        editor.is_modified()
    });
    settle(&mut harness);

    let mut times = Vec::with_capacity(60);
    for i in 0..60 {
        let before = editor(&mut harness).tiles_received();
        let start = Instant::now();
        let letter = if i % 8 == 7 { " " } else { "n" };
        harness.event(Event::Text(letter.into()));
        loop {
            harness.step();
            let editor = editor(&mut harness);
            if editor.tiles_received() > before && editor.is_complete() {
                break;
            }
            if start.elapsed() >= Duration::from_secs(30) {
                panic!(
                    "typing measurement received no repaint for key {i}; \
                     context {:?}, cursor {:?}, complete {}, tiles {}",
                    editor.context(),
                    editor.cursor(),
                    editor.is_complete(),
                    editor.tiles_received(),
                );
            }
            thread::sleep(Duration::from_micros(200));
        }
        times.push(start.elapsed());
        // Further repaints, such as spell checking, are not part of the next key.
        thread::sleep(Duration::from_millis(30));
        harness.step();
    }

    times.sort_unstable();
    // Conventional median for 60 samples; p95 uses the nearest-rank method.
    let median = (times[29] + times[30]) / 2;
    let p95_index = (times.len() as f64 * 0.95).ceil() as usize - 1;
    let p95 = times[p95_index];
    let max = times[times.len() - 1];
    println!("typing samples: {}", times.len());
    println!("typing median: {median:?}");
    println!("typing p95: {p95:?}");
    println!("typing max: {max:?}");
    println!(
        "typing milliseconds: median {:.6}, p95 {:.6}, max {:.6}",
        median.as_secs_f64() * 1000.0,
        p95.as_secs_f64() * 1000.0,
        max.as_secs_f64() * 1000.0,
    );
}

fn set_attribute(xml: &mut String, name: &str, value: &str) {
    let marker = format!("{name}=\"");
    let start = xml
        .find(&marker)
        .unwrap_or_else(|| panic!("missing {name} in draw:page"))
        + marker.len();
    let end = start
        + xml[start..]
            .find('"')
            .unwrap_or_else(|| panic!("unterminated {name} in draw:page"));
    xml.replace_range(start..end, value);
}

/// Duplicates only the body's real page, not master pages or page thumbnails.
fn hundred_slide_fodp() -> String {
    let template = include_str!("../../engine-host/templates/blank.fodp");
    let body = template
        .find("<office:presentation>")
        .expect("presentation body");
    let start = body
        + template[body..]
            .find("<draw:page ")
            .expect("body draw:page");
    let closing = "</draw:page>";
    let end = start
        + template[start..]
            .find(closing)
            .expect("end of body draw:page")
        + closing.len();
    let page = &template[start..end];
    let opening_end = page.find('>').expect("draw:page opening tag");
    assert!(
        !page[..opening_end].contains("draw:id="),
        "the template already has a page id; rewrite it instead of adding another"
    );

    let newline = if template.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut pages = String::new();
    for number in 1..=100 {
        if number > 1 {
            pages.push_str(newline);
            pages.push_str("   ");
        }
        let mut copy = page.to_owned();
        set_attribute(&mut copy, "draw:name", &format!("page{number}"));
        set_attribute(&mut copy, "draw:page-number", &number.to_string());
        // Reconcompute this after changing attribute lengths (page 10 onward).
        let opening_end = copy.find('>').expect("copied draw:page opening tag");
        // This template has no ids. Give every copied page a distinct XML id.
        copy.insert_str(
            opening_end,
            &format!(" draw:id=\"impress-performance-{number}\""),
        );
        pages.push_str(&copy);
    }

    let generated = format!("{}{pages}{}", &template[..start], &template[end..]);
    assert_eq!(generated.matches("<draw:page ").count(), 100);
    generated
}

fn write_hundred_slide_fodp(path: &Path) {
    fs::write(path, hundred_slide_fodp()).expect("write generated FODP");
}

/// Measures a fresh whole-app open, including engine startup and document load.
/// The clock starts before `Editor::open`, never after the load has finished.
fn measure_open(backups: PathBuf, path: &Path, label: &str, running_engine: bool) {
    let mut harness = gui_slides(backups.clone(), "de");
    editor(&mut harness).set_backup_delay(1e9, 1e9);
    if running_engine {
        editor(&mut harness).new_presentation();
        ready_slides(&mut harness, 1);
        save(&mut harness, &backups.join("startup.odp"));
    }

    // Every start resets View::tiles_received, including an open in an already
    // running engine. The first new tile therefore has index one.
    let tiles_before = 0;
    let start = Instant::now();
    editor(&mut harness).open(path.to_owned());

    // This event must be handled while the document is still loading. Apart
    // from proving responsiveness, its frame time is reported separately from
    // the open latency (which includes the sleeps that let LibreOffice work).
    let probe_at = egui::pos2(37.0, 41.0);
    harness.event(Event::PointerMoved(probe_at));
    let probe_was_loading = editor(&mut harness).document_size().is_none();
    let mut probe_processed = false;
    let mut probe_step = Duration::ZERO;
    let mut document_opened = None;
    let mut first_complete = None;
    let mut first_complete_zoom = None;
    let mut first_complete_tiles = 0;
    let mut all_slides = None;
    let mut loading_steps = 0;
    let mut max_loading_step = Duration::ZERO;

    loop {
        let loading = first_complete.is_none();
        let frame_before = harness.ctx.cumulative_pass_nr();
        let step_start = Instant::now();
        harness.step();
        let step_time = step_start.elapsed();
        if loading {
            loading_steps += 1;
            max_loading_step = max_loading_step.max(step_time);
        }
        if loading && loading_steps == 1 {
            let frame_advanced = harness.ctx.cumulative_pass_nr() > frame_before;
            let pointer_seen =
                harness.ctx.input(|input| input.pointer.latest_pos()) == Some(probe_at);
            probe_processed = probe_was_loading && frame_advanced && pointer_seen;
            probe_step = step_time;
        }

        let elapsed = start.elapsed();
        let editor = editor(&mut harness);
        if let Some(error) = editor.error() {
            panic!("{label} open failed: {error}");
        }
        if document_opened.is_none() && editor.document_size().is_some() {
            document_opened = Some(elapsed);
        }
        if first_complete.is_none()
            && editor.is_fitted()
            && editor.tiles_received() > tiles_before
            && editor.is_complete()
        {
            first_complete = Some(elapsed);
            first_complete_zoom = Some(editor.zoom());
            first_complete_tiles = editor.tiles_received();
        }
        if editor.slides().len() == 100 && all_slides.is_none() {
            all_slides = Some(elapsed);
        }
        if first_complete.is_some() && all_slides.is_some() && editor.is_complete() {
            break;
        }
        if elapsed >= Duration::from_secs(120) {
            panic!(
                "{label} open measurement did not complete; slides {}, complete {}, tiles {}, error {:?}",
                editor.slides().len(),
                editor.is_complete(),
                editor.tiles_received(),
                editor.error(),
            );
        }
        thread::sleep(Duration::from_millis(1));
    }

    assert!(
        probe_processed,
        "{label}: the UI did not process the loading pointer probe"
    );
    let document_opened = document_opened.expect("document open state");
    let first_complete = first_complete.expect("first complete slide");
    let first_complete_zoom = first_complete_zoom.expect("fitted zoom at first completion");
    let all_slides = all_slides.expect("all slide metadata");
    println!("{label} document open state observed: {document_opened:?}");
    println!("{label} first complete slide/tile: {first_complete:?}");
    println!("{label} first-complete fitted zoom: {first_complete_zoom}");
    println!("{label} all 100 slide records: {all_slides:?}");
    println!("{label} first-complete tiles received: {first_complete_tiles}");
    println!("{label} loading UI steps: {loading_steps}");
    println!("{label} loading pointer probe step: {probe_step:?}");
    println!("{label} max loading UI step: {max_loading_step:?}");
    println!(
        "{label} milliseconds: open state {:.6}, first complete {:.6}, all slides {:.6}, probe step {:.6}, max UI step {:.6}",
        document_opened.as_secs_f64() * 1000.0,
        first_complete.as_secs_f64() * 1000.0,
        all_slides.as_secs_f64() * 1000.0,
        probe_step.as_secs_f64() * 1000.0,
        max_loading_step.as_secs_f64() * 1000.0,
    );
    println!("{label} file: {}", path.display());
}

/// Compares the synthetic flat file with LibreOffice's normalized ODP package.
#[test]
#[ignore = "measurement"]
fn open_hundred_slide_formats() {
    if !installed() {
        return;
    }
    let _guard = MEASUREMENT_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let files = temporary("impress-open-hundred-formats");
    let fodp = files.join("hundred.fodp");
    let odp = files.join("hundred-normalized.odp");
    write_hundred_slide_fodp(&fodp);

    measure_open(
        files.join("fodp-initial-backups"),
        &fodp,
        "flat FODP initial",
        false,
    );

    // Generate the normalized input once. This setup load and save are
    // deliberately outside all timed opens. Dropping the harness closes the
    // engine and releases the file before the fresh ODP measurement begins.
    {
        let mut harness = gui_slides(files.join("normalization-backups"), "de");
        editor(&mut harness).set_backup_delay(1e9, 1e9);
        editor(&mut harness).open(fodp.clone());
        ready_slides(&mut harness, 100);
        save(&mut harness, &odp);
    }

    let package = fs::read(&odp).expect("read normalized ODP");
    assert!(
        package.starts_with(b"PK"),
        "normalized output is not an ODP zip"
    );
    let content = xml(&odp, "content.xml");
    assert_eq!(content.matches("<draw:page ").count(), 100);
    println!(
        "normalized ODP setup (untimed): FODP {} bytes, ODP {} bytes, content.xml {} bytes, 100 slides",
        fs::metadata(&fodp).expect("FODP metadata").len(),
        package.len(),
        content.len(),
    );

    measure_open(
        files.join("odp-backups"),
        &odp,
        "LibreOffice-normalized ODP",
        false,
    );
    // A repeat of the same flat file controls for profile and OS cache warmth
    // introduced by the initial open and the normalization setup.
    measure_open(
        files.join("fodp-repeat-backups"),
        &fodp,
        "flat FODP warm repeat",
        false,
    );
    measure_open(
        files.join("fodp-running-backups"),
        &fodp,
        "flat FODP running engine",
        true,
    );
}

fn two_slides(harness: &mut Gui<'_>) {
    editor(harness).new_presentation();
    ready_slides(harness, 1);
    editor(harness).run("slide-new");
    ready_slides(harness, 2);
    harness.get_by_label("Folie 1").click();
    harness.step();
    run_until(harness, "first slide", |editor| editor.current_slide() == 0);
    settle(harness);
}

/// One edit causes at most one request per slide and reports the fresh reply.
#[test]
#[ignore = "measurement"]
fn thumbnail_requests_are_deduplicated_and_timed() {
    if !installed() {
        return;
    }
    let _guard = MEASUREMENT_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let files = temporary("impress-thumbnail-performance");
    let mut harness = gui_slides(files.join("backups"), "de");
    two_slides(&mut harness);
    focus_document(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::Tab);
    settle(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::Enter);
    run_until(&mut harness, "title cursor", |editor| {
        editor.cursor().is_some()
    });
    settle(&mut harness);
    editor(&mut harness).reset_thumbnail_metrics();

    let start = Instant::now();
    text(&mut harness, "n");
    let wait = Instant::now();
    loop {
        harness.step();
        let metric = editor(&mut harness).thumbnail_metric(0);
        if metric.replies > 0 && !metric.last_reply_stale {
            break;
        }
        assert!(
            wait.elapsed() < Duration::from_secs(30),
            "no fresh thumbnail"
        );
        thread::sleep(Duration::from_millis(2));
    }
    let received = editor(&mut harness)
        .thumbnail_metric(0)
        .last_reply
        .expect("fresh thumbnail reply time");
    let elapsed = received
        .checked_duration_since(start)
        .expect("thumbnail reply follows the edit");
    println!("thumbnail fresh reply after edit: {elapsed:?}");

    // Extra frames must not produce a duplicate for the same change.
    for _ in 0..30 {
        harness.step();
        thread::sleep(Duration::from_millis(5));
    }
    let first = editor(&mut harness).thumbnail_metric(0);
    let second = editor(&mut harness).thumbnail_metric(1);
    println!("thumbnail counters after edit and 30 frames: slide 1 {first:?}, slide 2 {second:?}");
    println!(
        "thumbnail milliseconds: fresh reply {:.6}, slide 1 requests {}, slide 2 requests {}",
        elapsed.as_secs_f64() * 1000.0,
        first.requests,
        second.requests
    );
    assert!(
        first.requests <= 1,
        "duplicate requests for slide 1: {first:?}"
    );
    assert!(
        second.requests <= 1,
        "duplicate requests for slide 2: {second:?}"
    );
}

/// The next image must already be cached; only key-to-first-paint is measured.
#[test]
#[ignore = "measurement"]
fn preloaded_show_slide_changes_to_first_paint() {
    if !installed() {
        return;
    }
    let _guard = MEASUREMENT_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let files = temporary("impress-show-performance");
    let mut harness = gui_slides(files.join("backups"), "de");
    two_slides(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::F5);
    run_until(&mut harness, "show starts", |editor| {
        editor.showing() && editor.show_position() == Some(0)
    });

    let wait = Instant::now();
    loop {
        harness.step();
        if editor(&mut harness).show_picture_arrived_at(0).is_some()
            && editor(&mut harness).show_picture_arrived_at(1).is_some()
        {
            break;
        }
        assert!(
            wait.elapsed() < Duration::from_secs(30),
            "show preload timeout"
        );
        thread::sleep(Duration::from_millis(2));
    }
    assert!(
        editor(&mut harness).show_picture_painted_at(1).is_none(),
        "the next slide was already painted before navigation"
    );

    let start = Instant::now();
    press(&mut harness, Modifiers::NONE, Key::ArrowRight);
    let wait = Instant::now();
    loop {
        if let Some(painted) = editor(&mut harness).show_picture_painted_at(1) {
            let elapsed = painted
                .checked_duration_since(start)
                .expect("first paint follows the key");
            println!("preloaded show key to first paint: {elapsed:?}");
            println!(
                "preloaded show milliseconds: {:.6}",
                elapsed.as_secs_f64() * 1000.0
            );
            break;
        }
        harness.step();
        assert!(wait.elapsed() < Duration::from_secs(5), "no first paint");
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(editor(&mut harness).show_position(), Some(1));
    press(&mut harness, Modifiers::NONE, Key::Escape);
    run_until(&mut harness, "show closes", |editor| !editor.showing());
}
