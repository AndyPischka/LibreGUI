// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Feasibility test: load a document and write the top of it as a PNG.
//!
//! Usage: engine-host <document> <out.png> [copy.odt]
//! `LOK_PROGRAM_PATH` overrides the LibreOffice `program` directory.

use std::error::Error;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::time::Instant;

const WIDTH: u32 = 1000;
const HEIGHT: u32 = 1000;

fn main() {
    engine_host::serve_if_asked();
    let code = match run() {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("Error: {error}");
            1
        }
    };
    // `run` has dropped the document and LibreOffice by now.
    lok::exit_process(code)
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let (Some(input), Some(output)) = (args.next(), args.next()) else {
        return Err("usage: engine-host <document> <out.png> [copy.odt]".into());
    };
    let copy = args.next().map(std::path::absolute).transpose()?;
    let input = std::path::absolute(PathBuf::from(input))?;
    let output = PathBuf::from(output);
    let program = engine_host::program_dir();
    let profile = std::path::absolute("target/lok-profile")?;

    let start = Instant::now();
    let office = lok::Office::new(&program, &profile)?;
    println!("init      {:?}", start.elapsed());
    println!("version   {}", office.version_info()?);

    let start = Instant::now();
    let document = office.load(&input)?;
    document.initialize_for_rendering("{}")?;
    let (width, height) = document.size()?;
    println!(
        "load      {:?}, size {width} x {height} twips",
        start.elapsed()
    );

    let area = lok::Area {
        x: 0,
        y: 0,
        width,
        height: width,
    };
    let start = Instant::now();
    let pixels = document.paint_tile(WIDTH, HEIGHT, area)?;
    println!("paint     {:?}", start.elapsed());

    let mut encoder = png::Encoder::new(BufWriter::new(File::create(&output)?), WIDTH, HEIGHT);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&pixels)?;
    println!("written   {}", output.display());

    if let Some(copy) = copy {
        document.save_as(&copy, "odt")?;
        println!("saved     {}", copy.display());
    }
    Ok(())
}
