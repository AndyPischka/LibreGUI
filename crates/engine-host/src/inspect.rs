// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a document asks for that is not there, or that another format drops.

use std::path::Path;

use protocol::Loss;
use serde_json::Value;

use crate::files::WorkDir;

/// Each probe loads a small document; a text rarely misses more.
const PROBED: usize = 4;

fn look(document: &lok::Document, work: &WorkDir) -> Option<Value> {
    let json = crate::ask(document, work, c"libregui:inspect")?;
    serde_json::from_str(&json).ok()
}

/// What saving as `target` will not keep.
pub fn losses(document: &lok::Document, work: &WorkDir, target: &Path) -> Vec<Loss> {
    let format = target.extension().and_then(|e| e.to_str()).unwrap_or("");
    match format.to_lowercase().as_str() {
        "txt" => vec![Loss::Formatting],
        "docx" | "doc" | "rtf" => {
            let Some(found) = look(document, work) else {
                return Vec::new();
            };
            let mut lost = Vec::new();
            if found["Frames"].as_u64().unwrap_or(0) > 0 {
                lost.push(Loss::Frames);
            }
            if found["Macros"].as_bool().unwrap_or(false) {
                lost.push(Loss::Macros);
            }
            lost
        }
        _ => Vec::new(),
    }
}

/// The missing fonts of `document` and what is shown for each.
pub fn missing_fonts(
    office: &lok::Office,
    document: &lok::Document,
    work: &WorkDir,
) -> Vec<(String, Option<String>)> {
    let Some(found) = look(document, work) else {
        return Vec::new();
    };
    let names = found["Fonts"].as_array().into_iter().flatten();
    let missing: Vec<String> = names.filter_map(Value::as_str).map(str::to_owned).collect();
    let probed = missing
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            let shown = (i < PROBED).then(|| substitute(office, work, &name));
            (name, shown.flatten())
        })
        .collect();
    // The probes have a view of their own.
    if let Err(e) = document.activate_view() {
        eprintln!("engine: {e}");
    }
    probed
}

/// LibreOffice tells no one which font stands in for a missing one, but a PDF
/// names the fonts it was laid out with.
fn substitute(office: &lok::Office, work: &WorkDir, name: &str) -> Option<String> {
    let (source, pdf) = work.font_probe(name).ok()?;
    {
        let document = office.load(&source).ok()?;
        document.save_copy(&pdf, "pdf").ok()?;
    }
    let bytes = std::fs::read(&pdf).ok()?;
    let _ = std::fs::remove_file(&pdf);
    embedded_font(&bytes)
}

/// The name in "/BaseFont/BAAAAA+LiberationSans-Bold".
fn embedded_font(pdf: &[u8]) -> Option<String> {
    let marker = b"/BaseFont/";
    let start = pdf.windows(marker.len()).position(|w| w == marker)? + marker.len();
    let name: String = pdf[start..]
        .iter()
        .take_while(|c| c.is_ascii_graphic() && !b"/<>[]()".contains(c))
        .map(|&c| char::from(c))
        .collect();
    let name = name.split_once('+').map_or(name.as_str(), |(_, name)| name);
    let name = name.split(['-', ',']).next().unwrap_or(name);
    // "LiberationSans" is "Liberation Sans".
    let mut spaced = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() && spaced.ends_with(|p: char| p.is_ascii_lowercase()) {
            spaced.push(' ');
        }
        spaced.push(c);
    }
    (!spaced.is_empty()).then_some(spaced)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_font_of_a_pdf_is_read_by_its_name() {
        let pdf = b"<</Type/Font/Subtype/TrueType/BaseFont/BAAAAA+LiberationSans-Bold\n/ToUni";
        assert_eq!(embedded_font(pdf).as_deref(), Some("Liberation Sans"));
        assert_eq!(
            embedded_font(b"/BaseFont/Carlito>>").as_deref(),
            Some("Carlito")
        );
        assert_eq!(embedded_font(b"no font here"), None);
    }
}
