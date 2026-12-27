// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A tile must show the same as that region of one large rendering, and at the
//! requested scale. Skipped when LibreOffice is not installed.

use std::path::Path;

/// Twips per pixel, i.e. 150% zoom.
const TWIPS: u32 = 10;
const BIG: (u32, u32) = (1600, 900);

fn main() {
    let program = engine_host::program_dir();
    if !program.exists() {
        eprintln!("skipped: LibreOffice not found");
        return;
    }
    let failures = run(&program);
    lok::exit_process(i32::from(failures > 0));
}

fn run(program: &Path) -> u32 {
    let temporary = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/sample.fodt");
    let office = lok::Office::new(program, &temporary.join("tiles-profile")).expect("LibreOffice");
    let document = office
        .load(&std::path::absolute(sample).unwrap())
        .expect("sample");
    document.initialize_for_rendering("{}").expect("rendering");

    // RGBA of the rectangle given in pixels.
    let paint = |x: u32, y: u32, width: u32, height: u32| {
        let area = lok::Area {
            x: (x * TWIPS) as i32,
            y: (y * TWIPS) as i32,
            width: (width * TWIPS) as i32,
            height: (height * TWIPS) as i32,
        };
        document.paint_tile(width, height, area).expect("tile")
    };
    let big = paint(0, 0, BIG.0, BIG.1);
    let pixel = |image: &[u8], width: u32, x: u32, y: u32| image[((y * width + x) * 4) as usize];
    let mut failures = 0;

    // The page starts 284 twips from the left, which is pixel 28.
    let edge = (0..BIG.0).find(|&x| pixel(&big, BIG.0, x, 500) == 255);
    if !edge.is_some_and(|x| x.abs_diff(28) <= 1) {
        eprintln!("FAIL: page edge at pixel {edge:?}, expected 28: wrong scale");
        failures += 1;
    }

    for (x, y) in [(0, 128), (0, 192), (256, 0), (512, 0), (512, 128)] {
        let (width, height) = (512, 256);
        let tile = paint(x, y, width, height);
        let differing = (0..height)
            .flat_map(|row| (0..width).map(move |column| (column, row)))
            .filter(|&(column, row)| {
                let of_tile = pixel(&tile, width, column, row);
                let of_big = pixel(&big, BIG.0, column + x, row + y);
                of_tile.abs_diff(of_big) > 96
            })
            .count();
        // Rounding may move single edge pixels.
        if differing > 200 {
            eprintln!("FAIL: tile at ({x}, {y}): {differing} pixels differ");
            failures += 1;
        }
    }

    println!("tile rendering: {failures} failure(s)");
    drop(document);
    drop(office);
    failures
}
