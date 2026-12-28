// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The commands the helper extension carries out, checked in the saved file.
//! Python's errors cannot be seen from here, so only the result counts.

mod common;

use common::*;
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable as _;

fn run(harness: &mut Gui<'_>, id: &str) {
    editor(harness).run(id);
    settle(harness);
}

fn end(harness: &mut Gui<'_>) {
    press(harness, Modifiers::COMMAND, Key::End);
    press(harness, Modifiers::NONE, Key::Enter);
    settle(harness);
}

fn select_line(harness: &mut Gui<'_>) {
    press(harness, Modifiers::NONE, Key::Home);
    press(harness, Modifiers::SHIFT, Key::End);
    settle(harness);
}

/// Opens a command's dialog, types into its first field and says OK.
fn answer(harness: &mut Gui<'_>, id: &str, typed: &str) {
    editor(harness).run(id);
    run_until(harness, id, |e| e.has_dialog());
    harness.step();
    harness.step();
    text(harness, typed);
    screenshot(harness, &format!("feature-{id}.png"));
    harness.get_by_label("OK").click();
    harness.step();
    settle(harness);
}

fn check(failed: &mut Vec<String>, what: &str, ok: bool) {
    if !ok {
        failed.push(what.to_owned());
    }
}

#[test]
fn paragraphs_pages_and_inserted_things() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("features", "de", 1400.0);
    text(&mut harness, "banane");
    press(&mut harness, Modifiers::NONE, Key::Enter);
    text(&mut harness, "apfel");
    settle(&mut harness);
    press(&mut harness, Modifiers::COMMAND, Key::A);
    settle(&mut harness);
    run(&mut harness, "sort-ascending");

    end(&mut harness);
    text(&mut harness, "laut");
    select_line(&mut harness);
    for id in [
        "case-upper",
        "text-shadow",
        "text-outline",
        "border-bottom",
        "space-before-toggle",
    ] {
        run(&mut harness, id);
    }
    end(&mut harness);
    run(&mut harness, "border-none");
    text(&mut harness, "Punkt");
    run(&mut harness, "list-roman");
    end(&mut harness);
    run(&mut harness, "list-none");

    for id in [
        "text-box",
        "shape-rectangle",
        "shape-ellipse",
        "shape-line",
        "date-field",
        "time-field",
        "date-short",
    ] {
        end(&mut harness);
        run(&mut harness, id);
    }
    end(&mut harness);
    text(&mut harness, "Initial");
    run(&mut harness, "drop-cap");
    end(&mut harness);
    answer(&mut harness, "bookmark", "Marke1");
    end(&mut harness);
    editor(&mut harness).run("symbol");
    run_until(&mut harness, "symbols", |e| e.has_dialog());
    for _ in 0..4 {
        harness.step();
    }
    screenshot(&mut harness, "feature-symbol.png");
    harness.get_by_label("€").click();
    harness.step();
    harness.get_by_label("OK").click();
    harness.step();
    settle(&mut harness);
    end(&mut harness);
    text(&mut harness, "Stichwort");
    select_line(&mut harness);
    run(&mut harness, "index-mark");
    end(&mut harness);
    run(&mut harness, "index-insert");
    end(&mut harness);
    text(&mut harness, "Bildplatz");
    answer(&mut harness, "caption", "Ein Haus");
    end(&mut harness);
    run(&mut harness, "figure-index");
    answer(&mut harness, "watermark", "Geheim");
    for id in [
        "columns-2",
        "linenumbers-on",
        "hyphenation-on",
        "page-border-box",
        "docspacing-open",
    ] {
        run(&mut harness, id);
    }
    end(&mut harness);
    run(&mut harness, "blank-page");
    screenshot(&mut harness, "feature-document.png");
    editor(&mut harness).run("word-count");
    run_until(&mut harness, "word count", |e| e.has_dialog());
    harness.step();
    harness.step();
    screenshot(&mut harness, "feature-word-count.png");
    press(&mut harness, Modifiers::NONE, Key::Escape);
    settle(&mut harness);

    let odt = files.join("features.odt");
    save(&mut harness, &odt);
    let body = xml(&odt, "content.xml");
    let styles = xml(&odt, "styles.xml");
    let plain = content(&odt);
    let both = format!("{body}{styles}");
    let mut failed = Vec::new();
    let f = &mut failed;
    // AutoCorrect may capitalize the first word, and the second is upper case.
    let lower = plain.to_lowercase();
    let place = |word: &str| lower.find(word).unwrap_or(usize::MAX);
    check(f, "sort", place("apfel") < place("banane"));
    check(f, "case-upper", plain.contains("LAUT"));
    check(f, "text-shadow", body.contains("fo:text-shadow"));
    check(f, "text-outline", body.contains("style:text-outline"));
    check(f, "border-bottom", body.contains("fo:border-bottom="));
    check(f, "space-before", body.contains("fo:margin-top="));
    check(f, "list-roman", body.contains("Numbering_20_IVX"));
    check(f, "text-box", body.contains("<draw:text-box"));
    check(f, "rectangle", body.contains("<draw:rect"));
    check(f, "ellipse", body.contains("<draw:ellipse"));
    check(f, "line", body.contains("<draw:line "));
    check(f, "date-field", body.contains("<text:date"));
    check(f, "time-field", body.contains("<text:time"));
    check(f, "date-short", {
        let today = plain.matches('.').count();
        today >= 2
    });
    check(f, "drop-cap", body.contains("<style:drop-cap "));
    check(f, "bookmark", body.contains("text:name=\"Marke1\""));
    check(f, "symbol", plain.contains('€'));
    check(
        f,
        "index-mark",
        body.contains("<text:alphabetical-index-mark"),
    );
    check(f, "index", body.contains("<text:alphabetical-index "));
    check(
        f,
        "caption",
        body.contains("<text:sequence ") && plain.contains("Ein Haus"),
    );
    check(f, "figure-index", body.contains("<text:illustration-index"));
    check(f, "watermark", both.contains("Geheim"));
    check(f, "columns", styles.contains("fo:column-count=\"2\""));
    let numbering = styles
        .split_once("<text:linenumbering-configuration")
        .map_or("", |(_, rest)| rest.split('>').next().unwrap_or(""));
    check(
        f,
        "line numbers",
        !numbering.contains("number-lines=\"false\""),
    );
    check(f, "hyphenation", styles.contains("fo:hyphenate=\"true\""));
    check(f, "page border", styles.contains("fo:border="));
    check(f, "docspacing", styles.contains("fo:line-height=\"115%\""));
    assert!(failed.is_empty(), "{failed:?}\n{body}");
}

#[test]
fn what_tables_can_do() {
    if !installed() {
        return;
    }
    let (files, mut harness) = new_document("table-features", "de", 1400.0);
    answer(&mut harness, "table-dialog", "");
    run_until(&mut harness, "in table", |e| e.context() == "Table");
    // Two columns of the five, filled from top to bottom.
    text(&mut harness, "2");
    // Five columns: the fifth step is the cell below the first.
    for _ in 0..5 {
        press(&mut harness, Modifiers::NONE, Key::Tab);
    }
    settle(&mut harness);
    run(&mut harness, "table-sum");
    for id in ["tablestyle-blue", "cell-middle", "table-borders-outer"] {
        run(&mut harness, id);
    }
    run(&mut harness, "split-cells");
    // Last: before 26.8, splitting a cell takes the header row away again.
    settle(&mut harness);
    run(&mut harness, "repeat-header");
    screenshot(&mut harness, "feature-table.png");
    let odt = files.join("table.odt");
    save(&mut harness, &odt);
    let body = xml(&odt, "content.xml");
    let mut failed = Vec::new();
    let f = &mut failed;
    check(f, "sum", body.contains("sum &lt;A1:A1&gt;"));
    check(
        f,
        "repeat-header",
        body.contains("<table:table-header-rows"),
    );
    check(
        f,
        "table style",
        body.contains("Box List Blue") || body.contains("Box_20_List_20_Blue"),
    );
    check(
        f,
        "cell-middle",
        body.contains("style:vertical-align=\"middle\""),
    );
    check(
        f,
        "split",
        body.matches("<table:table-cell ").count() > 10
            || body.contains("table:number-columns-spanned"),
    );
    check(f, "borders", body.contains("fo:border"));

    run(&mut harness, "select-table");
    run(&mut harness, "table-to-text");
    let odt = files.join("text.odt");
    save(&mut harness, &odt);
    check(
        f,
        "to text",
        !xml(&odt, "content.xml").contains("<table:table "),
    );
    assert!(failed.is_empty(), "{failed:?}\n{body}");
}
