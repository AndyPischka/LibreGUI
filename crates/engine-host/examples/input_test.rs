// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Feasibility test for input: type, click and format, then read the text back.
//!
//! Usage: input_test <testdata/sample.fodt> <after.png>
//! The document is not saved.

use std::error::Error;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use lok::{Area, Document, Event, callback, key_event, mouse_event, text_input};

// Key codes from com.sun.star.awt.Key and KeyModifier.
const HOME: i32 = 1028;
const RETURN: i32 = 1280;
const BACKSPACE: i32 = 1283;
const SHIFT: i32 = 0x1000;

const QUIET: Duration = Duration::from_millis(500);
const SIZE: u32 = 1000;

/// Collects events until none arrives for `QUIET`.
fn settle(events: &Receiver<Event>) -> Vec<Event> {
    let start = Instant::now();
    let mut seen = Vec::new();
    while let Ok(event) = events.recv_timeout(QUIET) {
        seen.push(event);
        if start.elapsed() > Duration::from_secs(10) {
            break;
        }
    }
    seen
}

fn key(document: &Document, char_code: i32, key_code: i32) -> Result<(), lok::Error> {
    document.post_key(key_event::KEYINPUT, char_code, key_code)?;
    document.post_key(key_event::KEYUP, char_code, key_code)
}

fn type_text(document: &Document, text: &str) -> Result<(), lok::Error> {
    text.chars().try_for_each(|c| key(document, c as i32, 0))
}

/// Parses the cursor rectangle "x, y, width, height", plain or inside JSON.
fn cursor_rect(events: &[Event]) -> Option<[i32; 4]> {
    let payload = &events
        .iter()
        .rev()
        .find(|e| e.kind == callback::INVALIDATE_VISIBLE_CURSOR)?
        .payload;
    let text = match payload.split_once("\"rectangle\"") {
        Some((_, rest)) => rest.split('"').nth(1)?,
        None => payload,
    };
    let numbers: Vec<i32> = text
        .split(',')
        .filter_map(|n| n.trim().parse().ok())
        .collect();
    numbers.get(..4)?.try_into().ok()
}

fn all_text(document: &Document, events: &Receiver<Event>) -> Result<String, Box<dyn Error>> {
    document.post_command(c".uno:SelectAll")?;
    settle(events);
    Ok(document.selected_text()?.ok_or("no text selected")?)
}

struct Checks(u32);

impl Checks {
    fn check(&mut self, ok: bool, what: &str) {
        println!("{}  {what}", if ok { "ok  " } else { "FAIL" });
        self.0 += u32::from(!ok);
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("Error: {error}");
        lok::exit_process(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let (Some(input), Some(output)) = (args.next(), args.next()) else {
        return Err("usage: input_test <document> <after.png>".into());
    };
    let input = std::path::absolute(PathBuf::from(input))?;
    let program = std::env::var_os("LOK_PROGRAM_PATH").map_or_else(
        || PathBuf::from(r"C:\Program Files\LibreOffice\program"),
        PathBuf::from,
    );

    let office = lok::Office::new(&program, &std::path::absolute("target/lok-profile")?)?;
    let document = office.load(&input)?;
    document.initialize_for_rendering("{}")?;
    let events = document.subscribe()?;
    settle(&events);

    let (width, _) = document.size()?;
    let area = Area {
        x: 0,
        y: 0,
        width,
        height: width,
    };
    let before = document.paint_tile(SIZE, SIZE, area)?;
    let mut checks = Checks(0);
    let mut total = Vec::new();

    // One key: how long until LibreOffice reports what to repaint?
    document.post_command(c".uno:GoToEndOfDoc")?;
    total.extend(settle(&events));
    key(&document, 0, RETURN)?;
    total.extend(settle(&events));
    let start = Instant::now();
    key(&document, 'T' as i32, 0)?;
    let mut latency = None;
    while let Ok(event) = events.recv_timeout(Duration::from_secs(5)) {
        let repaint = event.kind == callback::INVALIDATE_TILES;
        total.push(event);
        if repaint {
            latency = Some(start.elapsed());
            break;
        }
    }
    checks.check(
        latency.is_some(),
        &format!("repaint request after key press: {latency:?}"),
    );

    // Typing, umlauts, a non-ASCII symbol and Backspace.
    type_text(&document, "ippen geht: äöüß €X")?;
    key(&document, 0, BACKSPACE)?;
    total.extend(settle(&events));
    let text = all_text(&document, &events)?;
    checks.check(
        text.contains("Tippen geht: äöüß €"),
        "typed text arrives in order",
    );
    checks.check(!text.contains("€X"), "backspace deletes");

    // Mouse: remember where the document starts, then click there from the end.
    document.post_command(c".uno:GoToStartOfDoc")?;
    let at_start = settle(&events);
    let [x, y, _, height] = cursor_rect(&at_start).ok_or("no cursor position reported")?;
    document.post_command(c".uno:GoToEndOfDoc")?;
    total.extend(settle(&events));
    let point = (x + 5, y + height / 2);
    document.post_mouse(mouse_event::MOUSEBUTTONDOWN, point, 1, 1, 0)?;
    document.post_mouse(mouse_event::MOUSEBUTTONUP, point, 1, 1, 0)?;
    total.extend(settle(&events));
    type_text(&document, "»")?;
    total.extend(settle(&events));
    let text = all_text(&document, &events)?;
    checks.check(
        text.starts_with("»LibreGui"),
        "mouse click moves the cursor",
    );

    // Select the last line with Shift+Home and make it bold.
    document.post_command(c".uno:GoToEndOfDoc")?;
    total.extend(settle(&events));
    key(&document, 0, HOME | SHIFT)?;
    total.extend(settle(&events));
    let line = document.selected_text()?.unwrap_or_default();
    checks.check(
        line == "Tippen geht: äöüß €",
        &format!("Shift+Home selects the line: {line:?}"),
    );
    document.post_command(c".uno:Bold")?;
    let after_bold = settle(&events);
    checks.check(
        after_bold
            .iter()
            .any(|e| e.kind == callback::STATE_CHANGED && e.payload == ".uno:Bold=true"),
        "UNO command reports its new state",
    );
    total.extend(after_bold);

    let after = document.paint_tile(SIZE, SIZE, area)?;
    checks.check(before != after, "rendered page changed");
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(output)?), SIZE, SIZE);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&after)?;

    // Input methods and paste carry what key events cannot.
    let sample = "😀 ^é ñ 中文 𝔘";
    document.post_command(c".uno:GoToEndOfDoc")?;
    // A composition is shown, replaced and then committed, as an IME does.
    document.post_text(text_input::TEXTINPUT, "zhong")?;
    document.post_text(text_input::TEXTINPUT, sample)?;
    document.post_text(text_input::TEXTINPUT_END, sample)?;
    settle(&events);
    let text = all_text(&document, &events)?;
    checks.check(text.contains(sample), "text input carries all of Unicode");
    checks.check(!text.contains("zhong"), "the composition is replaced");

    document.post_command(c".uno:GoToEndOfDoc")?;
    settle(&events);
    document.paste_text(" eingefügt 🎉")?;
    settle(&events);
    let text = all_text(&document, &events)?;
    checks.check(text.ends_with(" eingefügt 🎉"), "paste inserts Unicode");

    for command in [c".uno:CharFontName", c".uno:StyleApply"] {
        let values = document.command_values(command)?;
        let head: String = values.chars().take(160).collect();
        println!(
            "note  {command:?}: {} bytes: {}",
            values.len(),
            head.replace('\n', " ")
        );
        std::fs::write(
            format!(
                "out/values-{}.json",
                command.to_str()?.trim_start_matches(".uno:")
            ),
            &values,
        )?;
    }

    let mut counts = std::collections::BTreeMap::new();
    for event in &total {
        *counts.entry(event.kind).or_insert(0) += 1;
    }
    println!("events by kind: {counts:?}");

    drop(document);
    drop(office);
    if checks.0 > 0 {
        eprintln!("{} check(s) failed", checks.0);
    }
    lok::exit_process(i32::from(checks.0 > 0))
}
