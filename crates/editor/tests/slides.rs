// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Presentations in the editor.

mod common;

use std::fs;
use std::io::Read as _;

use common::*;
use editor::ImpressModule;
use eframe::egui::{self, Key, Modifiers};
use egui_kittest::kittest::{NodeT as _, Queryable};

/// Every window in these tests is one of Impress.
type Gui<'a> = common::Gui<'a, ImpressModule>;

fn new_presentation(harness: &mut Gui<'_>) {
    editor(harness).run("new-presentation");
    ready_slides(harness, 1);
}

/// Focuses the document without clicking a shape, then edits its title.
fn write_title(harness: &mut Gui<'_>, title: &str) {
    settle(harness);
    let at = harness.get_by_label("Dokument").rect().left_top() + egui::vec2(4.0, 4.0);
    harness.drag_at(at);
    harness.step();
    harness.drop_at(at);
    harness.step();
    press(harness, Modifiers::NONE, Key::Tab);
    settle(harness);
    press(harness, Modifiers::NONE, Key::Enter);
    settle(harness);
    text(harness, title);
    run_until(harness, "slide title", |editor| editor.is_modified());
    settle(harness);
}

#[test]
fn a_presentation_is_written_and_saved() {
    if !installed() {
        return;
    }
    let files = temporary("slides-written");
    let mut harness = gui_slides(files.join("backups"), "de");
    new_presentation(&mut harness);
    settle(&mut harness);
    screenshot(&mut harness, "slides-new.png");

    let path = files.join("vortrag.odp");
    editor(&mut harness).save_to(path.clone());
    run_until(&mut harness, "saving", |e| {
        e.path() == Some(&path) && !e.is_modified()
    });
    assert!(xml(&path, "content.xml").contains("<draw:page "));

    // The same again from the file.
    editor(&mut harness).open(path);
    ready_slides(&mut harness, 1);
}

#[test]
fn start_formatting_survives_in_the_saved_slide() {
    if !installed() {
        return;
    }
    let files = temporary("slides-start-formatting");
    let mut harness = gui_slides(files.join("backups"), "de");
    new_presentation(&mut harness);
    write_title(&mut harness, "Format");
    press(&mut harness, Modifiers::NONE, Key::Escape);
    run_until(&mut harness, "title object selected", |editor| {
        editor.object().is_some() && editor.cursor().is_none()
    });

    editor(&mut harness).run("bold");
    editor(&mut harness).run("bullets");
    editor(&mut harness).run("text-top");
    let path = files.join("formatting.odp");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    assert!(saved.contains("fo:font-weight=\"bold\""), "{saved}");
    assert!(saved.contains("<text:list"), "{saved}");
    assert!(saved.contains("textarea-vertical-align=\"top\""), "{saved}");
}

#[test]
fn a_design_becomes_an_untitled_odp_without_touching_the_template() {
    if !installed() {
        return;
    }
    let designs = engine_host::presentation_designs().unwrap_or_default();
    let Some(design) = designs.first().cloned() else {
        eprintln!("skipped: no installed presentation design");
        return;
    };
    let installed = engine_host::program_dir()
        .parent()
        .map(|parent| parent.join("share/template/common/presnt").join(&design));
    let Some(installed) = installed else {
        eprintln!("skipped: no design directory");
        return;
    };
    let before = fs::read(&installed).unwrap();
    let files = temporary("slides-design");
    let mut harness = gui_slides(files.join("backups"), "de");
    editor(&mut harness).new_presentation_from_design(&design);
    run_until(&mut harness, "design", |editor| {
        editor.is_complete() && !editor.slides().is_empty()
    });
    assert_eq!(editor(&mut harness).path(), None);
    let count = editor(&mut harness).slides().len();

    let path = files.join("design.odp");
    save(&mut harness, &path);
    assert_eq!(editor(&mut harness).path(), Some(path.as_path()));
    let mut archive = zip::ZipArchive::new(fs::File::open(&path).unwrap()).unwrap();
    let mut mimetype = String::new();
    archive
        .by_name("mimetype")
        .unwrap()
        .read_to_string(&mut mimetype)
        .unwrap();
    assert_eq!(mimetype, "application/vnd.oasis.opendocument.presentation");
    assert!(xml(&path, "content.xml").contains("<draw:page "));
    assert_eq!(fs::read(&installed).unwrap(), before);

    editor(&mut harness).open(path);
    ready_slides(&mut harness, count);
}

#[test]
fn a_pptx_keeps_its_format() {
    if !installed() {
        return;
    }
    let files = temporary("slides-pptx");
    let mut harness = gui_slides(files.join("backups"), "de");
    new_presentation(&mut harness);

    let path = files.join("a.pptx");
    save(&mut harness, &path);
    assert!(fs::read(&path).unwrap().starts_with(b"PK"));

    editor(&mut harness).open(path.clone());
    ready_slides(&mut harness, 1);
    write_title(&mut harness, "PowerPoint");
    editor(&mut harness).run("save");
    run_until(&mut harness, "saving PPTX", |editor| {
        editor.path() == Some(&path) && !editor.is_modified() && editor.is_complete()
    });

    assert_eq!(editor(&mut harness).path(), Some(path.as_path()));
    assert_eq!(
        path.extension().and_then(|extension| extension.to_str()),
        Some("pptx")
    );
    assert!(fs::read(&path).unwrap().starts_with(b"PK"));
    let slide = xml(&path, "ppt/slides/slide1.xml");
    assert!(slide.contains("PowerPoint"), "{slide}");
}

#[test]
fn a_crash_loses_nothing_backed_up() {
    if !installed() {
        return;
    }
    let files = temporary("slides-crash");
    let mut harness = gui_slides(files.join("backups"), "de");
    editor(&mut harness).set_backup_delay(PAUSE, 1e6);
    new_presentation(&mut harness);
    write_title(&mut harness, "Folientitel");
    run_until(&mut harness, "backup", |editor| editor.is_backed_up());
    settle(&mut harness);

    let generation = editor(&mut harness).document_generation();
    editor(&mut harness).kill_engine();
    run_until(&mut harness, "restart", |editor| {
        editor.document_generation() > generation
            && editor.notice().is_some()
            && editor.is_complete()
            && editor.slides().len() == 1
    });
    assert!(editor(&mut harness).is_modified());
    assert_eq!(editor(&mut harness).slides().len(), 1);

    let saved = files.join("danach.odp");
    save(&mut harness, &saved);
    let restored = content(&saved);
    assert!(restored.contains("Folientitel"), "{restored}");
    assert_eq!(xml(&saved, "content.xml").matches("<draw:page ").count(), 1);
}

#[test]
fn an_orphan_is_offered() {
    if !installed() {
        return;
    }
    let files = temporary("slides-earlier");
    let backups = files.join("backups");
    {
        let mut harness = gui_slides(backups.clone(), "de");
        editor(&mut harness).set_backup_delay(PAUSE, 1e6);
        new_presentation(&mut harness);
        write_title(&mut harness, "Von gestern");
        run_until(&mut harness, "backup", |editor| editor.is_backed_up());
        settle(&mut harness);
        // Dropped without saving or discarding, like a crash of the program.
    }
    assert!(fs::read_dir(&backups).unwrap().any(|entry| {
        entry
            .unwrap()
            .path()
            .extension()
            .is_some_and(|extension| extension == "odp")
    }));

    let mut harness = gui_slides(backups, "de");
    harness.step();
    harness.get_by_label("Wiederherstellen").click();
    harness.step();
    harness.step();
    ready_slides(&mut harness, 1);
    assert!(editor(&mut harness).is_modified());

    let saved = files.join("wieder.odp");
    save(&mut harness, &saved);
    let restored = content(&saved);
    assert!(restored.contains("Von gestern"), "{restored}");
}

#[test]
fn pdf_export_has_one_page_per_slide() {
    if !installed() {
        return;
    }
    let files = temporary("slides-pdf");
    let mut harness = gui_slides(files.join("backups"), "de");
    new_presentation(&mut harness);
    editor(&mut harness).run("slide-new");
    ready_slides(&mut harness, 2);

    let path = files.join("folien.pdf");
    editor(&mut harness).export_pdf(path.clone());
    run_until(&mut harness, "PDF export", |editor| {
        editor.notice().is_some()
    });
    let pdf = fs::read(&path).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    assert_eq!(pdf_page_count(&pdf), 2);
}

/// Counts explicit page objects, without decompressing streams or trusting
/// the page tree's `/Count` (which also occurs in other PDF structures).
fn pdf_page_count(pdf: &[u8]) -> usize {
    let mut pages = 0;
    for at in 0..pdf.len().saturating_sub(4) {
        if &pdf[at..at + 5] != b"/Type" {
            continue;
        }
        let mut name = at + 5;
        while pdf.get(name).is_some_and(u8::is_ascii_whitespace) {
            name += 1;
        }
        if pdf.get(name..name + 5) == Some(b"/Page".as_slice())
            && pdf
                .get(name + 5)
                .is_none_or(|byte| !byte.is_ascii_alphabetic())
        {
            pages += 1;
        }
    }
    pages
}

/// The current slide's shapes, excluding the notes page and master pages.
fn saved_slide_body(content: &str) -> &str {
    let start = content.find("<draw:page ").expect("saved slide");
    let page = &content[start..];
    let end = page.find("</draw:page>").expect("end of saved slide");
    page[..end]
        .split("<presentation:notes")
        .next()
        .expect("slide body")
}

/// The actual multiline egui field, rather than a ribbon or status-bar button.
fn notes_input<'h>(harness: &'h Gui<'_>) -> egui_kittest::Node<'h> {
    harness
        .get_all_by_label("Notizen")
        .find(|node| node.accesskit_node().role() == egui::Role::TextInput)
        .expect("notes text input")
}

#[test]
fn slide_size_layouts_and_animation_survive_save() {
    if !installed() {
        return;
    }
    let files = temporary("slides-size-layout-animation");
    let mut harness = gui_slides(files.join("backups"), "de");
    new_presentation(&mut harness);

    editor(&mut harness).run("slide-size-standard");
    run_until(&mut harness, "standard slide size", |editor| {
        editor.document_size() == Some((14401, 10801))
    });
    assert_eq!(editor(&mut harness).document_size(), Some((14401, 10801)));

    let path = files.join("layouts.odp");
    editor(&mut harness).run("layout-blank");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    assert_eq!(
        saved_slide_body(&saved)
            .matches("presentation:placeholder=\"true\"")
            .count(),
        0,
        "{saved}"
    );

    editor(&mut harness).run("layout-title");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    assert_eq!(
        saved_slide_body(&saved)
            .matches("presentation:placeholder=\"true\"")
            .count(),
        2,
        "{saved}"
    );

    // Start with no placeholders so Tab can only select the inserted rectangle.
    editor(&mut harness).run("layout-blank");
    editor(&mut harness).run("shape-rectangle");
    harness.step();
    // The catalog arms insertion; a document click completes it with the
    // default centered rectangle (a drag would choose a custom frame).
    harness.get_by_label("Dokument").click();
    harness.step();
    run_until(&mut harness, "rectangle selection", |editor| {
        editor.object().is_some_and(|object| object.kind == 33)
    });
    editor(&mut harness).run("animation-fade");
    run_until(&mut harness, "fade effect", |editor| {
        editor
            .slide_info()
            .effects
            .iter()
            .any(|effect| effect.preset == "ooo-entrance-fade-in")
    });
    assert_eq!(editor(&mut harness).slide_info().effects.len(), 1);

    save(&mut harness, &path);
    editor(&mut harness).open(path.clone());
    ready_slides(&mut harness, 1);
    run_until(&mut harness, "reopened fade effect", |editor| {
        editor
            .slide_info()
            .effects
            .iter()
            .any(|effect| effect.preset == "ooo-entrance-fade-in")
    });

    // Focus the document outside the page, then select its only shape by keyboard.
    let at = harness.get_by_label("Dokument").rect().left_top() + egui::vec2(4.0, 4.0);
    harness.drag_at(at);
    harness.step();
    harness.drop_at(at);
    harness.step();
    press(&mut harness, Modifiers::NONE, Key::Tab);
    run_until(&mut harness, "reopened rectangle selection", |editor| {
        editor.object().is_some_and(|object| object.kind == 33)
    });
    editor(&mut harness).run("animation-none");
    run_until(&mut harness, "selected effect removal", |editor| {
        editor.slide_info().effects.is_empty()
    });
}

#[test]
fn every_layout_has_the_expected_saved_placeholders() {
    if !installed() {
        return;
    }
    const LAYOUTS: &[(&str, usize)] = &[
        ("layout-title", 2),
        ("layout-content", 2),
        ("layout-two", 3),
        ("layout-title-only", 1),
        ("layout-blank", 0),
        ("layout-center", 1),
        ("layout-one-two", 4),
        ("layout-two-one", 4),
        ("layout-over", 3),
        ("layout-four", 5),
        ("layout-six", 7),
    ];
    let files = temporary("slides-every-layout");
    let mut harness = gui_slides(files.join("backups"), "de");
    new_presentation(&mut harness);
    for (index, (command, _)) in LAYOUTS.iter().enumerate() {
        if index > 0 {
            editor(&mut harness).run("slide-new");
            run_until(&mut harness, "layout slide", |editor| {
                editor.slides().len() == index + 1 && editor.current_slide() == index as u32
            });
        }
        editor(&mut harness).run(command);
    }
    let path = files.join("layouts.odp");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    let counts: Vec<usize> = saved
        .split("<draw:page ")
        .skip(1)
        .map(|page| {
            page.split("<presentation:notes")
                .next()
                .expect("slide body")
                .matches("presentation:placeholder=\"true\"")
                .count()
        })
        .collect();
    eprintln!("saved layout placeholder counts: {counts:?}");
    assert_eq!(counts.len(), LAYOUTS.len(), "{saved}");
    for (count, (_, expected)) in counts.iter().zip(LAYOUTS) {
        assert_eq!(count, expected, "{counts:?}");
    }
}

#[test]
fn custom_slide_size_survives_save_and_reopen() {
    if !installed() {
        return;
    }
    let files = temporary("slides-custom-size");
    let mut harness = gui_slides(files.join("backups"), "de");
    new_presentation(&mut harness);
    editor(&mut harness).run("slide-size-custom");
    run_until(&mut harness, "custom size dialog", |editor| {
        editor.has_dialog()
    });
    harness.step();
    harness.step();
    for (label, value) in [("Breite:", "30"), ("Höhe:", "20")] {
        harness.get_by_label(label).focus();
        harness.step();
        press(&mut harness, Modifiers::COMMAND, Key::A);
        text(&mut harness, value);
        harness.step();
    }
    harness.get_by_label("OK").click();
    harness.step();

    let expected = (
        (f64::from(30_000) * 1440.0 / 2540.0).round() as i32 + 1,
        (f64::from(20_000) * 1440.0 / 2540.0).round() as i32 + 1,
    );
    let matches = |editor: &mut editor::Editor<ImpressModule>| {
        editor.document_size().is_some_and(|(width, height)| {
            (width - expected.0).abs() <= 2 && (height - expected.1).abs() <= 2
        })
    };
    run_until(&mut harness, "custom size applied", |editor| {
        matches(editor)
    });
    let path = files.join("custom-size.odp");
    save(&mut harness, &path);
    editor(&mut harness).open(path);
    ready_slides(&mut harness, 1);
    run_until(&mut harness, "custom size reopened", |editor| {
        matches(editor)
    });
}

#[test]
fn all_transitions_survive_save_and_reopen() {
    if !installed() {
        return;
    }
    const TRANSITIONS: &[(&str, i32, i32, bool, f32)] = &[
        ("transition-none", 0, 0, true, 1.2),
        ("transition-fade", 37, 101, true, 0.7),
        ("transition-black", 37, 104, true, 1.2),
        ("transition-push", 35, 99, true, 1.0),
        ("transition-push-up", 35, 100, true, 1.0),
        ("transition-wipe", 1, 1, true, 1.0),
        ("transition-cut", 1, 104, true, 0.1),
        ("transition-split", 4, 13, true, 1.2),
        ("transition-uncover", 36, 99, false, 1.0),
        ("transition-cover", 36, 99, true, 1.0),
        ("transition-dissolve", 40, 0, true, 1.2),
        ("transition-checkerboard", 39, 108, true, 1.2),
        ("transition-random-bars", 38, 13, true, 1.2),
        ("transition-blinds", 41, 13, true, 1.2),
        ("transition-clock", 23, 107, true, 1.2),
        ("transition-shape", 17, 27, true, 1.2),
        ("transition-box", 12, 25, true, 1.2),
        ("transition-comb", 35, 110, true, 1.2),
    ];
    let files = temporary("slides-all-transitions");
    let mut harness = gui_slides(files.join("backups"), "de");
    new_presentation(&mut harness);

    for (index, (command, kind, subtype, direction, _)) in TRANSITIONS.iter().enumerate() {
        if index > 0 {
            editor(&mut harness).run("slide-new");
            run_until(&mut harness, "transition slide", |editor| {
                editor.slides().len() == index + 1 && editor.current_slide() == index as u32
            });
        }
        editor(&mut harness).run(command);
        run_until(&mut harness, "applied transition", |editor| {
            let info = editor.slide_info();
            info.transition_type == *kind
                && info.transition_subtype == *subtype
                && info.transition_direction == *direction
        });
    }

    let path = files.join("transitions.odp");
    save(&mut harness, &path);
    editor(&mut harness).open(path);
    ready_slides(&mut harness, TRANSITIONS.len());
    editor(&mut harness).refresh_show_info();
    run_until(&mut harness, "all reopened transition metadata", |editor| {
        editor.show_info().len() == TRANSITIONS.len()
    });
    let infos = editor(&mut harness).show_info().to_vec();
    assert!(
        infos
            .iter()
            .zip(TRANSITIONS)
            .all(|(info, (_, kind, subtype, direction, duration))| {
                info.transition_type == *kind
                    && info.transition_subtype == *subtype
                    && info.transition_direction == *direction
                    // ODP stores no transitionFilter for "None"; LibreOffice
                    // resets that unused duration to its one-second default.
                    && (*kind == 0 || (info.transition_duration - duration).abs() < 0.001)
            },),
        "reopened transition values differ: {infos:#?}"
    );
    assert_eq!(infos[2].transition_fade_color, 0);
}

#[test]
fn notes_panel_follows_slide_changes_and_saves_notes() {
    if !installed() {
        return;
    }
    let files = temporary("slides-notes-panel");
    let mut harness = gui_slides(files.join("backups"), "de");
    new_presentation(&mut harness);
    editor(&mut harness).run("view-notes");
    harness.step();

    const FIRST: &str = "Speaker notes for slide one";
    const SECOND: &str = "Speaker notes for slide two";
    notes_input(&harness).focus();
    harness.step();
    assert!(notes_input(&harness).is_focused(), "notes field focus");
    text(&mut harness, FIRST);
    assert_eq!(notes_input(&harness).value().as_deref(), Some(FIRST));
    run_until(&mut harness, "first slide notes", |editor| {
        editor.slide_info().notes == FIRST
    });

    editor(&mut harness).run("slide-new");
    run_until(&mut harness, "second slide", |editor| {
        editor.slides().len() == 2
            && editor.current_slide() == 1
            && editor.slide_info().notes.is_empty()
    });
    assert_eq!(notes_input(&harness).value().as_deref(), Some(""));
    notes_input(&harness).focus();
    harness.step();
    assert!(notes_input(&harness).is_focused(), "notes field focus");
    text(&mut harness, SECOND);
    assert_eq!(notes_input(&harness).value().as_deref(), Some(SECOND));
    run_until(&mut harness, "second slide notes", |editor| {
        editor.slide_info().notes == SECOND
    });

    harness.get_by_label("Folie 1").click();
    harness.step();
    run_until(&mut harness, "return to first slide", |editor| {
        editor.current_slide() == 0 && editor.slide_info().notes == FIRST
    });
    assert_eq!(notes_input(&harness).value().as_deref(), Some(FIRST));

    let path = files.join("notes.odp");
    save(&mut harness, &path);
    let saved = xml(&path, "content.xml");
    let pages: Vec<_> = saved.split("<draw:page ").skip(1).collect();
    assert_eq!(pages.len(), 2, "{saved}");
    for (page, expected) in pages.into_iter().zip([FIRST, SECOND]) {
        let notes = page
            .split_once("<presentation:notes")
            .expect("presentation notes")
            .1
            .split("</presentation:notes>")
            .next()
            .expect("end of presentation notes");
        assert!(notes.contains(expected), "missing {expected:?} in {notes}");
    }
}
