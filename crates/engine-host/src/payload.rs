// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The text payloads of LibreOffice's notifications.

use protocol::{Area, Object};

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

fn coordinate(value: &serde_json::Value, name: &str) -> Option<f64> {
    let value = &value[name];
    value
        .as_f64()
        .or_else(|| value.as_str()?.parse::<f64>().ok())
}

/// One of LibreOffice's eight rectangle handles, counted from the top left.
fn handle(kinds: &serde_json::Value, id: &str) -> Option<(f64, f64)> {
    kinds.as_object()?.values().find_map(|handles| {
        handles.get(id)?.as_array()?.iter().find_map(|handle| {
            let point = &handle["point"];
            Some((coordinate(point, "x")?, coordinate(point, "y")?))
        })
    })
}

/// LibreOffice reports the axis-aligned hull in the first four numbers. Its
/// handles still describe the unrotated frame, including at 45 degrees where
/// the hull alone cannot distinguish width from height.
fn frame(json: &serde_json::Value, fallback: Area) -> Area {
    let kinds = &json["handles"]["kinds"];
    let (Some(top_left), Some(top_right), Some(bottom_left), Some(bottom_right)) = (
        handle(kinds, "1"),
        handle(kinds, "3"),
        handle(kinds, "6"),
        handle(kinds, "8"),
    ) else {
        return fallback;
    };
    let distance = |a: (f64, f64), b: (f64, f64)| (b.0 - a.0).hypot(b.1 - a.1);
    // Opposite edges average out LibreOffice's integer-coordinate rounding.
    let width = (distance(top_left, top_right) + distance(bottom_left, bottom_right)) / 2.0;
    let height = (distance(top_left, bottom_left) + distance(top_right, bottom_right)) / 2.0;
    let center_x = (top_left.0 + top_right.0 + bottom_left.0 + bottom_right.0) / 4.0;
    let center_y = (top_left.1 + top_right.1 + bottom_left.1 + bottom_right.1) / 4.0;
    let values = [width, height, center_x, center_y];
    if values
        .iter()
        .any(|value| !value.is_finite() || value.abs() > f64::from(i32::MAX))
        || width <= 0.0
        || height <= 0.0
    {
        return fallback;
    }
    Area {
        x: (center_x - width / 2.0).round() as i32,
        y: (center_y - height / 2.0).round() as i32,
        width: width.round() as i32,
        height: height.round() as i32,
    }
}

/// "x, y, width, height, angle, {json}" of a selected slide object.
pub fn object(payload: &str) -> Option<Object> {
    let area = area(payload)?;
    let (numbers, json) = match payload.find('{') {
        Some(start) => payload.split_at(start),
        None => (payload, "{}"),
    };
    let angle = numbers
        .split(',')
        .nth(4)
        .and_then(|angle| angle.trim().parse().ok())
        .unwrap_or(0);
    let json: serde_json::Value = serde_json::from_str(json).unwrap_or(serde_json::Value::Null);
    let kind = json["type"].as_i64().unwrap_or(0) as i32;
    let area = frame(&json, area);
    Some(Object { area, angle, kind })
}

/// The part in "x, y, width, height, part, mode" or "EMPTY, part, mode".
pub fn part(payload: &str) -> Option<u32> {
    let mut fields = payload.split(',').map(str::trim);
    let skipped = if payload.starts_with("EMPTY") { 1 } else { 4 };
    fields.nth(skipped)?.parse().ok()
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
    fn objects() {
        let found = object("10, 20, 30, 40, 4500, {\"id\":\"1\",\"type\":33,\"OrdNum\":0}")
            .expect("object");
        assert_eq!(found.area.width, 30);
        assert_eq!(found.angle, 4500);
        assert_eq!(found.kind, 33);
        assert_eq!(object("10, 20, 30, 40").expect("without JSON").angle, 0);
        assert_eq!(object("EMPTY"), None);
    }

    #[test]
    fn object_frame_comes_from_handles_not_the_rotated_hull() {
        let json = r#"{"type":33,"handles":{"kinds":{"rectangle":{
            "1":[{"point":{"x":"595","y":"2323"}}],
            "3":[{"point":{"x":"4522","y":"56"}}],
            "6":[{"point":{"x":"2012","y":"4778"}}],
            "8":[{"point":{"x":"5940","y":"2510"}}]
        }}}}"#;
        let payload = format!("595, 56, 5345, 4722, 3000, {json}");
        let found = object(&payload).expect("rotated object");
        assert_eq!(
            found.area,
            Area {
                x: 1000,
                y: 1000,
                width: 4535,
                height: 2834,
            }
        );
        assert_eq!(found.angle, 3000);
    }

    #[test]
    fn parts() {
        assert_eq!(part("0, 0, 19681, 11281, 3, 0"), Some(3));
        assert_eq!(part("EMPTY, 1, 0"), Some(1));
        assert_eq!(part("284, 1418, 12239, 653"), None);
        assert_eq!(part("EMPTY"), None);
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
