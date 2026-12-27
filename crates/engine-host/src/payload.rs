// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The text payloads of LibreOffice's notifications.

use protocol::Area;

/// The payload is "x, y, width, height, ..." or starts with "EMPTY", meaning all.
pub fn area(payload: &str) -> Option<Area> {
    let mut numbers = payload.split(',').map(|n| n.trim().parse::<i32>().ok());
    let mut next = || numbers.next().flatten();
    Some(Area {
        x: next()?,
        y: next()?,
        width: next()?,
        height: next()?,
    })
}

/// The cursor rectangle, plain or as `"rectangle": "..."` inside JSON.
pub fn cursor(payload: &str) -> Option<Area> {
    match payload.split_once("\"rectangle\"") {
        Some((_, rest)) => area(rest.split('"').nth(1)?),
        None => area(payload),
    }
}

/// The command without ".uno:" and its value, from "name=value" or from JSON
/// with `commandName` and `state`.
pub fn state(payload: &str) -> Option<(String, String)> {
    let payload = payload.trim();
    if let Some(text) = payload.strip_prefix(".uno:") {
        let (command, value) = text.split_once('=')?;
        return Some((command.to_owned(), value.to_owned()));
    }
    let after = |name: &str| payload.split_once(&format!("\"{name}\"")).map(|(_, r)| r);
    let command = after("commandName")?.split('"').nth(1)?;
    // Only plain values; structured states are not used.
    let value = after("state")?.split('"').nth(1)?;
    let command = command.strip_prefix(".uno:")?;
    Some((command.to_owned(), value.to_owned()))
}

/// Rectangles separated by semicolons; empty without a selection.
pub fn areas(payload: &str) -> Vec<Area> {
    payload.split(';').filter_map(area).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Area = Area {
        x: 284,
        y: 1418,
        width: 12239,
        height: 653,
    };

    #[test]
    fn invalidations() {
        assert_eq!(area("284, 1418, 12239, 653, 0, 0"), Some(AREA));
        assert_eq!(area("EMPTY, 0, 0"), None);
        assert_eq!(area("EMPTY"), None);
    }

    #[test]
    fn cursors() {
        assert_eq!(cursor("284, 1418, 12239, 653"), Some(AREA));
        let json = r#"{ "viewId": "1", "rectangle": "284, 1418, 12239, 653" }"#;
        assert_eq!(cursor(json), Some(AREA));
    }

    #[test]
    fn states() {
        let plain = |c: &str, v: &str| Some((c.to_owned(), v.to_owned()));
        assert_eq!(state(".uno:Bold=true"), plain("Bold", "true"));
        let font = ".uno:CharFontName=Liberation Sans";
        assert_eq!(state(font), plain("CharFontName", "Liberation Sans"));
        let json = r#"{ "commandName": ".uno:Left", "disabled": false, "state": "true"}"#;
        assert_eq!(state(json), plain("Left", "true"));
        assert_eq!(state("nothing"), None);
    }

    #[test]
    fn selections() {
        let two = "284, 1418, 12239, 653; 284, 1418, 12239, 653";
        assert_eq!(areas(two), [AREA, AREA]);
        assert_eq!(areas(""), []);
    }
}
