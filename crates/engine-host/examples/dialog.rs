// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Experiment: show a LibreOffice dialog as an image and operate it.
//!
//! Usage: dialog <document> <command such as .uno:FontDialog> <output prefix> [x y]
//! Writes `<prefix>-1.png`; with a click position also `<prefix>-2.png`.

use std::error::Error;
use std::ffi::CString;
use std::fs::File;
use std::io::BufWriter;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use lok::{Document, Event, callback, mouse_event};

fn main() {
    let result = run();
    if let Err(error) = &result {
        eprintln!("Error: {error}");
    }
    lok::exit_process(i32::from(result.is_err()));
}

/// Collects events until none arrives for a second.
fn settle(events: &Receiver<Event>) -> Vec<String> {
    let mut windows = Vec::new();
    while let Ok(event) = events.recv_timeout(Duration::from_secs(1)) {
        if event.kind == callback::WINDOW {
            windows.push(event.payload);
        }
    }
    windows
}

/// The value of `"name": "value"` in a flat JSON object.
fn field<'a>(json: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = json.split_once(&format!("\"{name}\""))?;
    rest.split('"').nth(1)
}

fn save(
    document: &Document,
    window: u32,
    (width, height): (u32, u32),
    path: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let pixels = document.paint_window(window, width, height)?;
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&pixels)?;
    Ok(pixels)
}

fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [input, command, prefix, click @ ..] = args.as_slice() else {
        return Err("usage: dialog <document> <command> <prefix> [x y]".into());
    };
    let profile = std::path::absolute("target/lok-profile")?;
    let office = lok::Office::new(&engine_host::program_dir(), &profile)?;
    let document = office.load(&std::path::absolute(input)?)?;
    document.initialize_for_rendering("{}")?;
    let events = document.subscribe()?;
    settle(&events);

    document.post_command(&CString::new(command.as_str())?)?;
    let messages = settle(&events);
    messages.iter().for_each(|m| println!("{m}"));
    let created = messages
        .iter()
        .find(|m| field(m, "action") == Some("created"))
        .ok_or("no window was created")?;
    let window: u32 = field(created, "id").ok_or("window without id")?.parse()?;
    // The size may follow in a later message.
    let size = messages
        .iter()
        .rev()
        .filter(|m| field(m, "id") == field(created, "id"))
        .find_map(|m| field(m, "size"))
        .ok_or("window without size")?;
    let (width, height) = size.split_once(',').ok_or("unexpected size")?;
    let size = (width.trim().parse()?, height.trim().parse()?);

    let before = save(&document, window, size, &format!("{prefix}-1.png"))?;
    let colors: std::collections::HashSet<&[u8; 4]> = before.as_chunks::<4>().0.iter().collect();
    println!(
        "window {window}, {} x {} pixels, {} colours",
        size.0,
        size.1,
        colors.len()
    );

    if let [x, y] = click {
        let at = (x.parse()?, y.parse()?);
        document.post_window_mouse(window, mouse_event::MOUSEBUTTONDOWN, at, 1)?;
        document.post_window_mouse(window, mouse_event::MOUSEBUTTONUP, at, 1)?;
        settle(&events).iter().for_each(|m| println!("{m}"));
        let after = save(&document, window, size, &format!("{prefix}-2.png"))?;
        println!("click changed the dialog: {}", before != after);
    }

    document.close_window(window)?;
    settle(&events).iter().for_each(|m| println!("{m}"));
    Ok(())
}
