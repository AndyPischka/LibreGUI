// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Presentations load, and slides can be added, moved, hidden and painted.
//! Skipped when LibreOffice is not installed.

use std::path::Path;
use std::thread;
use std::time::Duration;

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
    let mut failures = 0;
    let mut check = |what: &str, ok: bool| {
        println!("{} {what}", if ok { "ok  " } else { "FAIL" });
        failures += u32::from(!ok);
    };
    // LibreOffice works through commands in its own time.
    let pause = || thread::sleep(Duration::from_millis(800));

    let temporary = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let template = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/blank.fodp");
    // A copy: two tests with the same file would get it read-only.
    let file = temporary.join("slides-test.fodp");
    std::fs::copy(template, &file).expect("copy");
    let office = lok::Office::new(program, &temporary.join("slides-profile")).expect("LibreOffice");
    let document = office
        .load(&std::path::absolute(&file).unwrap())
        .expect("template");
    let _events = document.subscribe().expect("events");
    document.initialize_for_rendering("{}").expect("rendering");
    pause();

    check("is a presentation", document.is_presentation().unwrap());
    check("one slide", document.parts().unwrap() == 1);
    check("16:9", document.size().unwrap() == (19201, 10801));

    let layout = r#"{"PageName":{"type":"string","value":""},"WhatLayout":{"type":"long","value":1},"IsPageBack":{"type":"boolean","value":true},"IsPageObj":{"type":"boolean","value":true}}"#;
    for _ in 0..2 {
        document
            .post_command_with(c".uno:InsertPage", layout)
            .unwrap();
        pause();
    }
    check("three slides", document.parts().unwrap() == 3);
    check("the new one is current", document.part().unwrap() == 2);

    document.post_command(c".uno:HideSlide").unwrap();
    pause();
    let info = document.part_info(2).unwrap();
    check("hidden", info.contains("\"visible\": 0"));

    let area = lok::Area {
        x: 0,
        y: 0,
        width: 19201,
        height: 10801,
    };
    let pixels = document.paint_part_tile(1, 320, 180, area).unwrap();
    check(
        "painted",
        pixels.as_chunks::<4>().0.iter().any(|p| p[0] < 128),
    );

    for part in 0..3 {
        document.select_part(part, part == 2).unwrap();
    }
    document.move_selected_parts(-1).unwrap();
    pause();
    let info = document.part_info(0).unwrap();
    check("moved to the start", info.contains("\"visible\": 0"));
    // Would end the process without the limit in `move_selected_parts`.
    document.move_selected_parts(99).unwrap();
    pause();
    check("still three slides", document.parts().unwrap() == 3);

    drop(document);
    drop(office);
    println!("slides: {failures} failure(s)");
    failures
}
