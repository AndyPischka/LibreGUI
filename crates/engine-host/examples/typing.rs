// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Measures typing: from the key press to the repaint request and to the
//! finished tile, for several tile sizes at 100% zoom.
//!
//! Usage: typing <document>

use std::error::Error;
use std::time::{Duration, Instant};

use lok::{Area, callback, key_event};

const KEYS: usize = 60;
/// `com.sun.star.awt.Key.BACKSPACE`
const BACKSPACE: i32 = 1283;
/// Twips per pixel at 100% zoom.
const TWIPS: i32 = 15;

fn main() {
    let result = run();
    if let Err(error) = &result {
        eprintln!("Error: {error}");
    }
    lok::exit_process(i32::from(result.is_err()));
}

/// Median, 95th percentile and maximum in milliseconds.
fn summary(times: &mut [Duration]) -> String {
    times.sort();
    let ms = |index: usize| times[index].as_secs_f64() * 1000.0;
    let last = times.len() - 1;
    format!(
        "median {:5.1}  p95 {:5.1}  max {:5.1}",
        ms(last / 2),
        ms(last * 95 / 100),
        ms(last)
    )
}

fn run() -> Result<(), Box<dyn Error>> {
    let input = std::env::args_os()
        .nth(1)
        .ok_or("usage: typing <document>")?;
    let profile = std::path::absolute("target/lok-profile")?;
    let office = lok::Office::new(&engine_host::program_dir(), &profile)?;
    let document = office.load(&std::path::absolute(input)?)?;
    document.initialize_for_rendering("{}")?;
    let events = document.subscribe()?;
    // Repaint requests only cover regions that have been painted.
    let page = Area {
        x: 0,
        y: 0,
        width: 1024 * TWIPS,
        height: 1024 * TWIPS,
    };
    document.paint_tile(1024, 1024, page)?;
    while events.recv_timeout(Duration::from_millis(500)).is_ok() {}

    // The text starts in the first tile whatever its size.
    for (width, height) in [(512, 512), (256, 256), (1024, 64)] {
        let y = if height == 64 { 90 } else { 0 };
        let area = Area {
            x: 0,
            y: y * TWIPS,
            width: width as i32 * TWIPS,
            height: height as i32 * TWIPS,
        };
        let (mut requests, mut tiles) = (Vec::new(), Vec::new());
        let before = document.paint_tile(width, height, area)?;
        let mut missing = 0;
        for index in 0..KEYS {
            let start = Instant::now();
            document.post_key(key_event::KEYINPUT, 'a' as i32 + (index % 26) as i32, 0)?;
            document.post_key(key_event::KEYUP, 'a' as i32 + (index % 26) as i32, 0)?;
            while events.recv_timeout(Duration::from_secs(5))?.kind != callback::INVALIDATE_TILES {}
            requests.push(start.elapsed());
            let tile = document.paint_tile(width, height, area)?;
            tiles.push(start.elapsed());
            // Without a visible change the measurement would mean nothing.
            missing += usize::from(tile == before);
            // Delete it again, so that the text stays inside the tile.
            document.post_key(key_event::KEYINPUT, 0, BACKSPACE)?;
            document.post_key(key_event::KEYUP, 0, BACKSPACE)?;
            // About 10 keys per second; also drains follow-up events.
            while start.elapsed() < Duration::from_millis(100) {
                let _ = events.recv_timeout(Duration::from_millis(5));
            }
        }
        println!("{width:4}x{height:<4} request: {}", summary(&mut requests));
        println!("          tile:    {}", summary(&mut tiles));
        println!("          tiles without the new character: {missing} of {KEYS}");
    }
    Ok(())
}
