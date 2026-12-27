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
    fn selections() {
        let two = "284, 1418, 12239, 653; 284, 1418, 12239, 653";
        assert_eq!(areas(two), [AREA, AREA]);
        assert_eq!(areas(""), []);
    }
}
