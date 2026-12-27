//! Writes, saves and recovers against a real LibreOffice, headlessly.
//! Skipped when LibreOffice is not installed. Screenshots go to `out/`.

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use app::{Editor, Texts};
use eframe::egui::{self, Event, ImeEvent, Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// A pause before backups, in the harness's time, which runs a quarter second
/// per frame. Long enough for LibreOffice to have handled the input.
const PAUSE: f64 = 30.0;

type Gui<'a> = Harness<'a, Option<Editor>>;

fn temporary(name: &str) -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    directory
}

fn gui<'a>(backups: PathBuf, language: &'static str) -> Gui<'a> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .wgpu()
        .build_ui_state(
            move |ui, editor: &mut Option<Editor>| {
                editor
                    .get_or_insert_with(|| {
                        Editor::new(
                            ui.ctx(),
                            env!("CARGO_BIN_EXE_libregui").into(),
                            Texts::new(language),
                            backups.clone(),
                        )
                    })
                    .show(ui);
            },
            None,
        );
    harness.step();
    harness
}

fn editor<'h>(harness: &'h mut Gui<'_>) -> &'h mut Editor {
    harness.state_mut().as_mut().expect("created")
}

fn run_until(harness: &mut Gui<'_>, what: &str, mut done: impl FnMut(&mut Editor) -> bool) {
    let start = Instant::now();
    loop {
        harness.step();
        if done(editor(harness)) {
            return;
        }
        if start.elapsed() > Duration::from_secs(60) {
            let editor = editor(harness);
            panic!(
                "timed out: {what}, error {:?}, notice {:?}, path {:?}, modified {}, complete {}",
                editor.error(),
                editor.notice(),
                editor.path(),
                editor.is_modified(),
                editor.is_complete(),
            );
        }
        thread::sleep(Duration::from_millis(10));
    }
}

/// Lets LibreOffice work through queued input and repaint.
fn settle(harness: &mut Gui<'_>) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(600) {
        harness.step();
        thread::sleep(Duration::from_millis(10));
    }
    run_until(harness, "painting", |editor| editor.is_complete());
}

fn ready(harness: &mut Gui<'_>) {
    run_until(harness, "document", |editor| {
        editor.is_complete() && editor.cursor().is_some()
    });
}

fn event(harness: &mut Gui<'_>, event: Event) {
    harness.event(event);
    harness.step();
}

fn text(harness: &mut Gui<'_>, text: &str) {
    for c in text.chars() {
        event(harness, Event::Text(c.to_string()));
    }
}

fn press(harness: &mut Gui<'_>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.step();
}

fn save(harness: &mut Gui<'_>, path: &Path) {
    editor(harness).save_to(path.to_owned());
    run_until(harness, "saving", |editor| {
        editor.path() == Some(path) && !editor.is_modified() && editor.is_complete()
    });
    assert_eq!(editor(harness).notice(), None);
}

/// The text of an ODT or DOCX file, without markup.
fn content(path: &Path) -> String {
    let member = match path.extension().unwrap().to_str().unwrap() {
        "docx" => "word/document.xml",
        _ => "content.xml",
    };
    let mut archive = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut xml = String::new();
    archive
        .by_name(member)
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    let mut plain = String::new();
    let mut tag = false;
    for c in xml.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => plain.push(c),
            _ => {}
        }
    }
    plain
}

fn screenshot(harness: &mut Gui<'_>, name: &str) {
    let image = harness.render().expect("render");
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out");
    fs::create_dir_all(&out).unwrap();
    image.save(out.join(name)).unwrap();
}

fn installed() -> bool {
    let installed = engine_host::program_dir().exists();
    if !installed {
        eprintln!("skipped: LibreOffice not found");
    }
    installed
}

#[test]
fn write_format_and_save() {
    if !installed() {
        return;
    }
    let files = temporary("write");
    let mut harness = gui(files.join("backups"), "de");
    editor(&mut harness).new_document();
    ready(&mut harness);
    assert!(!editor(&mut harness).is_modified());

    text(&mut harness, "Sehr geehrte Damen und Herren,");
    press(&mut harness, Modifiers::NONE, Key::Enter);
    text(&mut harness, "Preis: 5 € @ Stück ");
    event(
        &mut harness,
        Event::Ime(ImeEvent::Preedit {
            text: "にほ".into(),
            active_range_chars: None,
        }),
    );
    event(&mut harness, Event::Ime(ImeEvent::Commit("日本 😀".into())));
    text(&mut harness, "xy");
    press(&mut harness, Modifiers::NONE, Key::Backspace);
    press(&mut harness, Modifiers::NONE, Key::Backspace);
    settle(&mut harness);
    assert!(editor(&mut harness).is_modified());
    screenshot(&mut harness, "editor.png");

    let odt = files.join("Brief.odt");
    save(&mut harness, &odt);
    let written = content(&odt);
    assert!(
        written.contains("Sehr geehrte Damen und Herren,"),
        "{written}"
    );
    assert!(written.contains("5 € @ Stück 日本 😀"), "{written}");
    assert!(!written.contains("😀x"), "{written}");
    assert!(!written.contains("にほ"), "{written}");
    let leftovers: Vec<_> = fs::read_dir(&files)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .filter(|name| name != "Brief.odt" && name != "backups" && name != ".~lock.Brief.odt#")
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");

    // Select the last line, copy and paste it twice; undo once.
    press(&mut harness, Modifiers::SHIFT, Key::Home);
    run_until(&mut harness, "selection", |e| !e.selection().is_empty());
    settle(&mut harness);
    screenshot(&mut harness, "editor-selection.png");
    event(&mut harness, Event::Copy);
    settle(&mut harness);
    press(&mut harness, Modifiers::NONE, Key::End);
    event(
        &mut harness,
        Event::Paste("Preis: 5 € @ Stück 日本 😀".into()),
    );
    settle(&mut harness);
    event(&mut harness, Event::Paste(" von außen".into()));
    settle(&mut harness);
    press(&mut harness, Modifiers::COMMAND, Key::Z);
    settle(&mut harness);

    // Saving again writes to the same file; `.docx` is another format.
    press(&mut harness, Modifiers::COMMAND, Key::S);
    run_until(&mut harness, "saved again", |e| !e.is_modified());
    settle(&mut harness);
    let written = content(&odt);
    assert_eq!(written.matches("Preis:").count(), 2, "{written}");
    assert!(!written.contains("von außen"), "{written}");

    let docx = files.join("Brief.docx");
    save(&mut harness, &docx);
    assert!(content(&docx).contains("Sehr geehrte Damen"));

    // Open what was saved; a click moves the cursor.
    editor(&mut harness).open(odt.clone());
    ready(&mut harness);
    settle(&mut harness);
    let before = editor(&mut harness).cursor().unwrap();
    let click = egui::pos2(400.0, 160.0);
    harness.drag_at(click);
    harness.step();
    harness.drop_at(click);
    run_until(&mut harness, "cursor", |e| e.cursor() != Some(before));
    assert!(!editor(&mut harness).is_modified());
}

#[test]
fn unsaved_changes_are_asked_about() {
    if !installed() {
        return;
    }
    let files = temporary("ask");
    let mut harness = gui(files.join("backups"), "en");
    editor(&mut harness).new_document();
    ready(&mut harness);
    text(&mut harness, "draft");

    // Closing the window asks too.
    let root = harness.input_mut().viewports.entry(egui::ViewportId::ROOT);
    root.or_default().events.push(egui::ViewportEvent::Close);
    harness.step();
    let root = harness
        .input_mut()
        .viewports
        .get_mut(&egui::ViewportId::ROOT);
    root.expect("added above").events.clear();
    harness.step();
    harness.get_by_label("Cancel").click();
    harness.step();
    harness.step();
    assert!(harness.query_by_label("Cancel").is_none());

    press(&mut harness, Modifiers::COMMAND, Key::N);
    harness.step();
    screenshot(&mut harness, "editor-unsaved.png");
    harness.get_by_label("Cancel").click();
    harness.step();
    harness.step();
    assert!(editor(&mut harness).is_modified(), "cancel keeps the text");

    press(&mut harness, Modifiers::COMMAND, Key::N);
    harness.step();
    harness.get_by_label("Don't Save").click();
    harness.step();
    harness.step();
    ready(&mut harness);
    assert!(!editor(&mut harness).is_modified());
}

#[test]
fn a_crashed_engine_costs_nothing_that_was_backed_up() {
    if !installed() {
        return;
    }
    let files = temporary("crash");
    let backups = files.join("backups");
    let mut harness = gui(backups.clone(), "de");
    editor(&mut harness).set_backup_delay(PAUSE, 1e6);
    editor(&mut harness).new_document();
    ready(&mut harness);
    text(&mut harness, "Nicht verlieren");
    run_until(&mut harness, "backup", |e| e.is_backed_up());
    settle(&mut harness);

    editor(&mut harness).kill_engine();
    run_until(&mut harness, "restart", |e| {
        e.notice().is_some() && e.is_complete()
    });
    assert!(editor(&mut harness).is_modified());
    screenshot(&mut harness, "editor-recovered.png");
    let saved = files.join("danach.odt");
    save(&mut harness, &saved);
    assert!(content(&saved).contains("Nicht verlieren"));

    // A crash while loading is answered by loading again.
    editor(&mut harness).open(saved.clone());
    editor(&mut harness).kill_engine();
    ready(&mut harness);
    assert!(!editor(&mut harness).is_modified());
}

#[test]
fn backups_of_an_earlier_run_are_offered() {
    if !installed() {
        return;
    }
    let files = temporary("earlier");
    let backups = files.join("backups");
    {
        let mut harness = gui(backups.clone(), "de");
        editor(&mut harness).set_backup_delay(PAUSE, 1e6);
        editor(&mut harness).new_document();
        ready(&mut harness);
        text(&mut harness, "Von gestern");
        run_until(&mut harness, "backup", |e| e.is_backed_up());
        settle(&mut harness);
        // Dropped without saving or discarding, like a crash of the program.
    }
    let mut harness = gui(backups.clone(), "de");
    harness.step();
    harness.get_by_label("Wiederherstellen").click();
    harness.step();
    harness.step();
    ready(&mut harness);
    assert!(editor(&mut harness).is_modified());
    // A crash before the next backup must not fall back to less.
    editor(&mut harness).kill_engine();
    run_until(&mut harness, "restart", |e| {
        e.notice().is_some() && e.is_complete()
    });
    assert!(editor(&mut harness).is_modified());
    let saved = files.join("wieder.odt");
    save(&mut harness, &saved);
    assert!(content(&saved).contains("Von gestern"));
    let left = fs::read_dir(&backups)
        .unwrap()
        .filter(|e| e.as_ref().unwrap().path().extension().unwrap() != "lock")
        .count();
    assert_eq!(left, 0, "backups are removed once saved");
}

#[test]
fn the_open_file_is_locked() {
    if !installed() {
        return;
    }
    let files = temporary("lock");
    let file = files.join("Brief.odt");
    let mut first = gui(files.join("backups"), "de");
    editor(&mut first).new_document();
    ready(&mut first);
    text(&mut first, "Eins");
    settle(&mut first);
    save(&mut first, &file);

    // Others cannot write it, saving still can.
    #[cfg(windows)]
    assert!(fs::File::options().write(true).open(&file).is_err());
    text(&mut first, " zwei");
    settle(&mut first);
    save(&mut first, &file);
    assert!(content(&file).contains("Eins zwei"));

    // A second window opens it read-only and cannot overwrite it.
    let mut second = gui(files.join("backups"), "de");
    editor(&mut second).open(file.clone());
    ready(&mut second);
    assert!(editor(&mut second).is_read_only());
    assert!(editor(&mut second).notice().is_some());
    text(&mut second, "Fremd ");
    settle(&mut second);
    screenshot(&mut second, "editor-read-only.png");
    editor(&mut second).save_to(file.clone());
    second.step();
    assert!(editor(&mut second).is_modified());
    assert!(!content(&file).contains("Fremd"));
    let copy = files.join("Kopie.odt");
    save(&mut second, &copy);
    assert!(!editor(&mut second).is_read_only());
    assert!(content(&copy).contains("Fremd"));

    // Nor may it save over the file the first one holds.
    editor(&mut second).save_to(file.clone());
    second.step();
    assert!(editor(&mut second).notice().is_some());
    assert!(!content(&file).contains("Fremd"));

    // Closing the document releases the file.
    press(&mut first, Modifiers::COMMAND, Key::W);
    first.step();
    fs::File::options()
        .write(true)
        .open(&file)
        .expect("released");
    assert!(!files.join(".~lock.Brief.odt#").exists());
}

#[test]
fn changes_by_others_are_not_overwritten_unasked() {
    if !installed() {
        return;
    }
    let files = temporary("changed");
    let backups = files.join("backups");
    let file = files.join("Brief.odt");
    {
        let mut harness = gui(backups.clone(), "de");
        editor(&mut harness).set_backup_delay(PAUSE, 1e6);
        editor(&mut harness).new_document();
        ready(&mut harness);
        text(&mut harness, "Eins");
        settle(&mut harness);
        save(&mut harness, &file);
        text(&mut harness, " Zwei");
        run_until(&mut harness, "backup", |e| e.is_backed_up());
        settle(&mut harness);
        // Ends like a crash of the program, which releases the file.
    }
    // Someone else writes it before the backup is restored.
    thread::sleep(Duration::from_millis(100));
    let mut bytes = fs::read(&file).unwrap();
    bytes.extend_from_slice(b"changed elsewhere");
    fs::write(&file, &bytes).unwrap();

    let mut harness = gui(backups.clone(), "de");
    harness.step();
    harness.get_by_label("Wiederherstellen").click();
    harness.step();
    harness.step();
    ready(&mut harness);

    editor(&mut harness).save_to(file.clone());
    harness.step();
    harness.step();
    screenshot(&mut harness, "editor-changed.png");
    harness.get_by_label("Abbrechen").click();
    harness.step();
    harness.step();
    assert_eq!(fs::read(&file).unwrap(), bytes, "cancel leaves it alone");
    assert!(editor(&mut harness).is_modified());

    press(&mut harness, Modifiers::COMMAND, Key::S);
    harness.step();
    harness.get_by_label("Überschreiben").click();
    run_until(&mut harness, "overwritten", |e| !e.is_modified());
    assert!(content(&file).contains("Eins Zwei"));
}

/// Key to repainted tiles through the whole program, without the GPU drawing.
/// Run with `cargo test --release -p app --test editor -- --ignored --nocapture`.
#[test]
#[ignore = "measurement"]
fn typing_latency() {
    if !installed() {
        return;
    }
    let files = temporary("latency");
    let mut harness = gui(files.join("backups"), "de");
    editor(&mut harness).set_backup_delay(1e9, 1e9);
    editor(&mut harness).new_document();
    ready(&mut harness);
    settle(&mut harness);

    let mut times = Vec::new();
    for i in 0..60 {
        let before = editor(&mut harness).tiles_received();
        let start = Instant::now();
        let letter = if i % 8 == 7 { " " } else { "n" };
        harness.event(Event::Text(letter.into()));
        loop {
            harness.step();
            let editor = editor(&mut harness);
            if editor.tiles_received() > before && editor.is_complete() {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(5), "no repaint");
            thread::sleep(Duration::from_micros(200));
        }
        times.push(start.elapsed());
        // Further repaints, such as spell checking, are not part of the next key.
        thread::sleep(Duration::from_millis(30));
        harness.step();
    }
    times.sort();
    println!(
        "median {:?}, 95% {:?}, max {:?}",
        times[30], times[56], times[59]
    );
}
