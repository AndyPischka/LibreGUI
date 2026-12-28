// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Loads and saves a document to check what survives. Writer gets a sentence
//! appended; a presentation is saved unchanged.
//!
//! Usage: roundtrip <in> <out> <format such as docx or odt>

use std::error::Error;
use std::time::Duration;

fn main() {
    let result = run();
    if let Err(error) = &result {
        eprintln!("Error: {error}");
    }
    lok::exit_process(i32::from(result.is_err()));
}

fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [input, output, format] = args.as_slice() else {
        return Err("usage: roundtrip <in> <out> <format>".into());
    };
    let profile = std::path::absolute("target/lok-profile")?;
    let office = lok::Office::new(&engine_host::program_dir(), &profile)?;
    let document = office.load(&std::path::absolute(input)?)?;
    document.initialize_for_rendering("{}")?;
    let events = document.subscribe()?;
    if !document.is_presentation()? {
        document.post_command(c".uno:GoToEndOfDoc")?;
        while events.recv_timeout(Duration::from_millis(500)).is_ok() {}
        document.paste_text(" Ergaenzt in LibreOffice.")?;
        while events.recv_timeout(Duration::from_millis(500)).is_ok() {}
    }
    document.save_as(&std::path::absolute(output)?, format)?;
    Ok(())
}
