// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! An extension that opens a document of its own, as LibreCharts does with its
//! data sheet, must not take the presentation away. Needs that extension.

mod common;

use common::*;
use protocol::Edit;

#[test]
fn a_librecharts_chart_keeps_the_slide() {
    let store = engine_host::extensions::store();
    if !installed() || !store.join("LibreCharts-10.0.2.oxt").is_file() {
        return;
    }
    let files = temporary("impress-extension-chart");
    let mut harness = gui_slides(files.join("backups"), "de");
    editor(&mut harness).run("new-presentation");
    ready_slides(&mut harness, 1);
    settle(&mut harness);
    screenshot(&mut harness, "chart-before.png");

    let insert = "org.librecharts:InsertWaterfallChart".to_owned();
    editor(&mut harness).edit(Edit::Command(insert));
    for _ in 0..8 {
        settle(&mut harness);
    }
    screenshot(&mut harness, "chart-after.png");
    // An empty spot of the slide is still white, not the grey around it.
    let image = harness.render().expect("render");
    let empty = image.get_pixel(image.width() * 23 / 100, image.height() * 78 / 100);
    assert_eq!(&empty.0[..3], [255, 255, 255], "the slide is gone");
    // Commands still go to the presentation.
    editor(&mut harness).run("slide-new");
    run_until(&mut harness, "a second slide", |editor| {
        editor.slides().len() == 2
    });
}
