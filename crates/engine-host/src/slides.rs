// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! What presentations have and text documents have not.

use std::error::Error;
use std::io::BufReader;
use std::path::Path;

use protocol::{Reply, Slide, TILE_PX};

use crate::{WorkDir, ask_with};

/// What was last known about the presentation.
#[derive(Default)]
pub struct Slides {
    /// The slides last sent to the GUI.
    sent: Option<(u32, Vec<Slide>)>,
    /// The slide size at the last look.
    size: Option<(i32, i32)>,
}

impl Slides {
    /// Whether the slide size differs from that at the last call. Before 26.8,
    /// LibreOffice does not announce a changed slide size.
    pub fn resized(&mut self, document: &lok::Document) -> Option<(i32, i32)> {
        if !document.is_presentation().ok()? || document.edit_mode().ok()? != 0 {
            return None;
        }
        let now = document.size().ok()?;
        let before = self.size.replace(now);
        before.is_some_and(|before| before != now).then_some(now)
    }

    /// The slides, if they differ from those sent before.
    pub fn check(&mut self, doc: u32, document: &lok::Document) -> Option<Reply> {
        if !document.is_presentation().ok()? || document.edit_mode().ok()? != 0 {
            return None;
        }
        let now = read(document).ok()?;
        if self.sent.as_ref() == Some(&now) {
            return None;
        }
        self.sent = Some(now.clone());
        let (current, slides) = now;
        Some(Reply::Slides {
            doc,
            current,
            slides,
        })
    }
}

fn read(document: &lok::Document) -> Result<(u32, Vec<Slide>), lok::Error> {
    let mut slides = Vec::new();
    for part in 0..document.parts()? {
        let info = document.part_info(part)?;
        let info: serde_json::Value = serde_json::from_str(&info).unwrap_or_default();
        let hash = info["hash"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| info["hash"].as_i64().map(|hash| hash.to_string()))
            .unwrap_or_default();
        let name = match info["name"].as_str() {
            Some(name) => name.to_owned(),
            None => document.part_name(part)?,
        };
        slides.push(Slide {
            name,
            hash,
            // LibreOffice writes 0 and 1.
            visible: info["visible"] != 0,
            selected: info["selected"] == 1,
        });
    }
    Ok((document.part()?.max(0) as u32, slides))
}

/// Paints a tile of a text document, or of slide `part`. The caller caches the
/// document kind and edit mode, avoiding two UI-thread jobs per tile.
pub fn paint(
    document: &lok::Document,
    part: u32,
    area: lok::Area,
    normal_slide: bool,
) -> Result<Vec<u8>, lok::Error> {
    // Notes and masters are only painted as the current view.
    if normal_slide {
        document.paint_part_tile(part as i32, TILE_PX, TILE_PX, area)
    } else {
        document.paint_tile(TILE_PX, TILE_PX, area)
    }
}

/// Exports a clean slide image and decodes it to RGBA for the slide show.
pub fn picture(
    document: &lok::Document,
    work: &WorkDir,
    doc: u32,
    part: u32,
    width: u32,
    height: u32,
) -> Option<Reply> {
    if part as i32 >= document.parts().ok()? || document.edit_mode().ok()? != 0 {
        return None;
    }
    let file = work.file(doc, &format!("show-{part}.png")).ok()?;
    let _ = std::fs::remove_file(&file);
    let url = url::Url::from_file_path(&file).ok()?;
    let arguments = serde_json::json!({
        "Slide": {"type": "long", "value": part},
        "Width": {"type": "long", "value": width.clamp(1, 3840)},
        "Height": {"type": "long", "value": height.clamp(1, 2160)},
        "Url": {"type": "string", "value": url.as_str()},
    })
    .to_string();
    let answer = ask_with(document, work, c"libregui:slide-picture", &arguments)?;
    let answer: serde_json::Value = serde_json::from_str(&answer).ok()?;
    if answer["Ok"].as_bool() != Some(true) {
        let _ = std::fs::remove_file(&file);
        return None;
    }
    let decoded = read_png(&file).map_err(|error| {
        eprintln!("slide picture: {error}");
        error
    });
    let _ = std::fs::remove_file(&file);
    let (width, height, pixels) = decoded.ok()?;
    Some(Reply::Picture {
        doc,
        part,
        width,
        height,
        pixels,
    })
}

fn read_png(path: &Path) -> Result<(u32, u32, Vec<u8>), Box<dyn Error>> {
    decode_png(&std::fs::read(path)?)
}

/// Decodes a PNG to straight-alpha RGBA8 for textures in the GUI.
pub fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), Box<dyn Error>> {
    let mut decoder = png::Decoder::new(BufReader::new(bytes));
    decoder.set_transformations(
        png::Transformations::ALPHA | png::Transformations::EXPAND | png::Transformations::STRIP_16,
    );
    let mut reader = decoder.read_info()?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer)?;
    let bytes = &buffer[..info.buffer_size()];
    let expected = (info.width as usize)
        .checked_mul(info.height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, "PNG dimensions overflow")
        })?;
    let mut rgba = Vec::with_capacity(expected);
    match info.color_type {
        png::ColorType::Rgba => rgba.extend_from_slice(bytes),
        png::ColorType::Rgb => {
            for pixel in bytes.as_chunks::<3>().0 {
                rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
            }
        }
        png::ColorType::Grayscale => {
            for &gray in bytes {
                rgba.extend_from_slice(&[gray, gray, gray, 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for pixel in bytes.as_chunks::<2>().0 {
                rgba.extend_from_slice(&[pixel[0], pixel[0], pixel[0], pixel[1]]);
            }
        }
        png::ColorType::Indexed => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "indexed PNG was not expanded",
            )
            .into());
        }
    }
    if info.width == 0 || info.height == 0 || rgba.len() != expected {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "PNG pixel data does not match its dimensions",
        )
        .into());
    }
    Ok((info.width, info.height, rgba))
}

pub fn thumbnail(
    document: &lok::Document,
    doc: u32,
    part: u32,
    width: u32,
    height: u32,
) -> Result<Option<Reply>, lok::Error> {
    // The slide may be gone by now.
    if part as i32 >= document.parts()? || document.edit_mode()? != 0 {
        return Ok(None);
    }
    let (across, down) = document.size()?;
    let area = lok::Area {
        x: 0,
        y: 0,
        width: across,
        height: down,
    };
    let (width, height) = (width.clamp(1, 1024), height.clamp(1, 1024));
    let pixels = document.paint_part_tile(part as i32, width, height, area)?;
    Ok(Some(Reply::Thumbnail {
        doc,
        part,
        width,
        height,
        pixels,
    }))
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::sync::mpsc::Receiver;
    use std::time::{Duration, Instant};

    use protocol::Reply;

    use super::picture;
    use crate::files::{Profile, WorkDir};

    const DOC: u32 = 73;
    const PART: u32 = 0;
    const QUIET: Duration = Duration::from_millis(300);

    // Office and its window thread are process-wide, so both export phases share one test.
    #[test]
    fn picture_exports_clean_blank_and_rectangle() -> Result<(), Box<dyn Error>> {
        let program = crate::program_dir();
        if !program.is_dir() {
            return Err(format!(
                "LibreOffice program directory does not exist: {}",
                program.display()
            )
            .into());
        }
        let profile = Profile::claim()?;
        let work = WorkDir::create()?;
        crate::install_helper(&program, &profile.directory)?;
        let file = work.empty_presentation(DOC, "en")?;
        let office = lok::Office::new(&program, &profile.directory)?;
        let document = office.load(&file)?;
        let events = document.subscribe()?;
        document.initialize_for_rendering("{}")?;
        settle(&events);

        let blank = export(&document, &work, 320, 180)?;
        assert_rgba_size(&blank, 320, 180);
        assert!(
            blank
                .2
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel == &[255, 255, 255, 255]),
            "a new blank presentation must export as opaque white without placeholders"
        );
        println!(
            "blank picture: {}x{}, {} RGBA bytes, all opaque white",
            blank.0,
            blank.1,
            blank.2.len()
        );
        settle(&events);

        document.post_command(c".uno:BasicShapes.rectangle")?;
        settle(&events);
        let drawn = export(&document, &work, 321, 181)?;
        assert_rgba_size(&drawn, 321, 181);
        let nonwhite = nonwhite_pixels(&drawn.2);
        assert!(nonwhite > 0, "the rectangle must be visible in the export");
        println!(
            "rectangle picture: {}x{}, {} RGBA bytes, {nonwhite} nonwhite pixels",
            drawn.0,
            drawn.1,
            drawn.2.len()
        );

        // Office::drop waits for LibreOffice's window thread and must not run there.
        drop(document);
        drop(office);
        Ok(())
    }

    fn export(
        document: &lok::Document,
        work: &WorkDir,
        width: u32,
        height: u32,
    ) -> Result<(u32, u32, Vec<u8>), Box<dyn Error>> {
        let reply = picture(document, work, DOC, PART, width, height)
            .ok_or("slides::picture returned None")?;
        match reply {
            Reply::Picture {
                doc,
                part,
                width,
                height,
                pixels,
            } => {
                if (doc, part) != (DOC, PART) {
                    return Err(format!("picture returned for document {doc}, part {part}").into());
                }
                Ok((width, height, pixels))
            }
            _ => Err("slides::picture returned a non-picture reply".into()),
        }
    }

    fn assert_rgba_size(picture: &(u32, u32, Vec<u8>), width: u32, height: u32) {
        assert_eq!((picture.0, picture.1), (width, height));
        assert_eq!(
            picture.2.len(),
            width as usize * height as usize * 4,
            "the export must contain exactly four bytes per requested pixel"
        );
    }

    fn nonwhite_pixels(pixels: &[u8]) -> usize {
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[0] != 255 || pixel[1] != 255 || pixel[2] != 255)
            .count()
    }

    fn settle(events: &Receiver<lok::Event>) {
        let start = Instant::now();
        while events.recv_timeout(QUIET).is_ok() {
            if start.elapsed() > Duration::from_secs(8) {
                break;
            }
        }
    }
}
