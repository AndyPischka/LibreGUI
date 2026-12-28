// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tries out commands in Impress and shows what they change.
//!
//! Usage: probe <script.txt> <new empty directory>
//!
//! Every line of the script is one step on an empty presentation:
//!
//! ```text
//! uno .uno:InsertPage
//! uno .uno:FillColor {"FillColor":{"type":"long","value":255}}
//! click 9600 2500 2      position in twips, number of clicks
//! key 0 1281             character code, key code (1281 = Esc)
//! type Some text
//! part 0                 goes to a slide
//! shot name.png          paints the current slide into the directory
//! ```
//!
//! After each step the document is saved as .fodp and compared with the one
//! before: "changed" with the first new lines, or "NOTHING".

use std::collections::HashSet;
use std::error::Error;
use std::ffi::CString;
use std::fs;
use std::io::BufWriter;
use std::path::Path;
use std::time::{Duration, Instant};

use lok::{Area, Document, key_event, mouse_event};

const QUIET: Duration = Duration::from_millis(300);

fn main() {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let [script, directory] = &arguments[..] else {
        eprintln!("usage: probe <script.txt> <new empty directory>");
        std::process::exit(2);
    };
    let result = run(Path::new(script), Path::new(directory));
    if let Err(error) = &result {
        println!("ERROR {error}");
    }
    lok::exit_process(i32::from(result.is_err()));
}

fn run(script: &Path, directory: &Path) -> Result<(), Box<dyn Error>> {
    let script = fs::read_to_string(script)?;
    fs::create_dir_all(directory)?;
    let directory = std::path::absolute(directory)?;
    let file = directory.join("document.fodp");
    fs::write(&file, include_str!("../templates/blank.fodp"))?;

    let program = engine_host::program_dir();
    let profile = directory.join("profile");
    engine_host::install_helper(&program, &profile)?;
    let office = lok::Office::new(&program, &profile)?;
    let document = office.load(&file)?;
    let events = document.subscribe()?;
    document.initialize_for_rendering("{}")?;
    let settle = || {
        let start = Instant::now();
        while let Ok(event) = events.recv_timeout(QUIET) {
            // 6: selection, 13: document size, 14: slide, 39: context.
            if matches!(event.kind, 6 | 13 | 14 | 39) {
                println!("    event {}: {}", event.kind, short(&event.payload, 160));
            }
            if start.elapsed() > Duration::from_secs(8) {
                break;
            }
        }
    };
    settle();
    let mut before = content(&document, &directory)?;
    for line in script
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        println!("> {line}");
        step(&document, line, &directory)?;
        settle();
        let after = content(&document, &directory)?;
        let known: HashSet<&String> = before.iter().collect();
        let new: Vec<&str> = after
            .iter()
            .filter(|line| !known.contains(line))
            .map(|line| line.trim())
            .collect();
        if before == after {
            println!("  NOTHING");
        } else {
            println!("  changed {}", short(&new.join(" "), 400));
        }
        before = after;
    }
    Ok(())
}

fn step(document: &Document, line: &str, directory: &Path) -> Result<(), Box<dyn Error>> {
    let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
    let numbers: Vec<i32> = rest
        .split_whitespace()
        .filter_map(|word| word.parse().ok())
        .collect();
    let number = |index: usize| numbers.get(index).copied().ok_or("a number is missing");
    let key = |character, code| -> Result<(), lok::Error> {
        document.post_key(key_event::KEYINPUT, character, code)?;
        document.post_key(key_event::KEYUP, character, code)
    };
    match verb {
        "uno" => match rest.split_once(' ') {
            Some((name, arguments)) => {
                document.post_command_with(&CString::new(name)?, arguments)?;
            }
            None => document.post_command(&CString::new(rest)?)?,
        },
        "click" => {
            let place = (number(0)?, number(1)?);
            for count in 1..=number(2).unwrap_or(1) {
                document.post_mouse(mouse_event::MOUSEBUTTONDOWN, place, count, 1, 0)?;
                document.post_mouse(mouse_event::MOUSEBUTTONUP, place, count, 1, 0)?;
            }
        }
        "key" => key(number(0)?, number(1)?)?,
        "type" => rest.chars().try_for_each(|c| key(c as i32, 0))?,
        "part" => document.set_part(number(0)?)?,
        "select" => document.select_part(number(0)?, true)?,
        "info" => {
            let part = numbers.first().copied().unwrap_or(document.part()?);
            println!("{}", document.part_info(part)?);
        }
        "clipboard" => {
            for format in document.clipboard(None)? {
                println!("clipboard {} {}", format.mime, format.bytes.len());
                if format.mime.starts_with("text/plain") {
                    println!("{}", String::from_utf8_lossy(&format.bytes));
                }
            }
        }
        "paste-clipboard" => {
            let requested = vec![rest.to_owned()];
            let mut formats = document.clipboard(Some(&requested))?;
            let format = formats.pop().ok_or("clipboard format is unavailable")?;
            if format.mime != rest {
                return Err("LibreOffice returned a different clipboard format".into());
            }
            println!("pasting {} {}", format.mime, format.bytes.len());
            document.paste_bytes(&format.mime, &format.bytes)?;
        }
        "annotations" => println!("{}", document.command_values(c".uno:ViewAnnotations")?),
        "state" => match document.command_values(&CString::new(rest)?) {
            Ok(json) => println!("{json}"),
            Err(error) => println!("state unavailable: {error}"),
        },
        "ask" => {
            let file = directory.join("answer.json");
            let _ = fs::remove_file(&file);
            let (command, source) = rest.split_once(' ').unwrap_or((rest, "{}"));
            let mut values = serde_json::from_str::<serde_json::Value>(source)?;
            values["File"] = serde_json::json!({
                "type": "string", "value": file.to_string_lossy(),
            });
            document.post_command_with(&CString::new(command)?, &values.to_string())?;
            let start = Instant::now();
            loop {
                if let Ok(answer) = fs::read_to_string(&file) {
                    println!("{answer}");
                    break;
                }
                if start.elapsed() > Duration::from_secs(5) {
                    return Err("the helper did not answer".into());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        "picture" => {
            let answer = directory.join("picture-answer.json");
            let file = directory.join(rest);
            let url = url::Url::from_file_path(&file).map_err(|()| "invalid picture URL")?;
            let _ = fs::remove_file(&answer);
            let arguments = serde_json::json!({
                "File": {"type": "string", "value": answer.to_string_lossy()},
                "Slide": {"type": "long", "value": 0},
                "Width": {"type": "long", "value": 960},
                "Height": {"type": "long", "value": 540},
                "Url": {"type": "string", "value": url.as_str()},
            })
            .to_string();
            document.post_command_with(c"libregui:slide-picture", &arguments)?;
            let start = Instant::now();
            loop {
                if let Ok(json) = fs::read_to_string(&answer) {
                    println!("{json}");
                    break;
                }
                if start.elapsed() > Duration::from_secs(5) {
                    return Err("the picture helper did not answer".into());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        "geometry" => {
            println!(
                "size {:?}, edit mode {}, pages {}",
                document.size()?,
                document.edit_mode()?,
                document.page_rectangles().unwrap_or_default()
            );
        }
        "shot" => {
            let (width, height) = document.size()?;
            let area = Area {
                x: 0,
                y: 0,
                width,
                height,
            };
            let across = 960;
            let down = (across as i64 * height as i64 / width as i64) as u32;
            let pixels = document.paint_part_tile(document.part()?, across, down, area)?;
            let file = fs::File::create(directory.join(rest))?;
            let mut encoder = png::Encoder::new(BufWriter::new(file), across, down);
            encoder.set_color(png::ColorType::Rgba);
            encoder.write_header()?.write_image_data(&pixels)?;
        }
        _ => return Err(format!("unknown step: {verb}").into()),
    }
    Ok(())
}

/// The saved document, one element per line, without what changes by itself.
fn content(document: &Document, directory: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let file = directory.join("saved.fodp");
    document.save_copy(&file, "fodp")?;
    let text = fs::read_to_string(&file)?;
    let body = text
        .split_once("</office:settings>")
        .map_or(text.as_str(), |(_, body)| body);
    Ok(body
        .replace("><", ">\n<")
        .lines()
        .map(str::to_owned)
        .collect())
}

fn short(text: &str, length: usize) -> String {
    text.replace('\n', " ").chars().take(length).collect()
}
