// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where columns and rows are, in device pixels, and how cells are written.

use protocol::Axis;

struct Run {
    first: i32,
    last: i32,
    /// Pixels of each column or row; 0 for hidden ones.
    size: i64,
    start: i64,
}

/// All columns or all rows of a sheet at one scale.
#[derive(Default)]
pub struct Lines {
    runs: Vec<Run>,
}

impl Lines {
    /// `pixels` is `protocol::pixels_per_twip`.
    pub fn new(axis: &Axis, pixels: f64) -> Self {
        let mut runs = Vec::new();
        let (mut first, mut start) = (0, 0);
        for &(twips, last) in &axis.runs {
            // As LibreOffice: cut off, but at least one pixel.
            let size = match twips {
                0 => 0,
                twips => ((f64::from(twips) * pixels) as i64).max(1),
            };
            runs.push(Run {
                first,
                last,
                size,
                start,
            });
            start += size * i64::from(last - first + 1);
            first = last + 1;
        }
        Self { runs }
    }

    pub fn count(&self) -> i32 {
        self.runs.last().map_or(0, |run| run.last + 1)
    }

    pub fn total(&self) -> i64 {
        self.start(self.count())
    }

    fn run(&self, index: i32) -> Option<&Run> {
        self.runs.iter().find(|run| index <= run.last)
    }

    /// The left or upper edge; behind the last one its end.
    pub fn start(&self, index: i32) -> i64 {
        match self.run(index) {
            Some(run) => run.start + i64::from(index - run.first) * run.size,
            None => self
                .runs
                .last()
                .map_or(0, |r| r.start + i64::from(r.last - r.first + 1) * r.size),
        }
    }

    pub fn size(&self, index: i32) -> i64 {
        self.run(index).map_or(0, |run| run.size)
    }

    /// The visible column or row at a position; the last one behind the end.
    pub fn at(&self, position: i64) -> i32 {
        let position = position.max(0);
        let shown = self.runs.iter().filter(|run| run.size > 0);
        let mut found = 0;
        for run in shown {
            let count = i64::from(run.last - run.first + 1);
            if position < run.start + count * run.size {
                return run.first + ((position - run.start) / run.size) as i32;
            }
            found = run.last;
        }
        found
    }
}

/// 0 is "A", 26 is "AA".
pub fn letters(column: i32) -> String {
    let mut text = Vec::new();
    let mut rest = column + 1;
    while rest > 0 {
        text.push(b'A' + ((rest - 1) % 26) as u8);
        rest = (rest - 1) / 26;
    }
    text.reverse();
    String::from_utf8(text).unwrap_or_default()
}

pub fn cell_name(column: i32, row: i32) -> String {
    format!("{}{}", letters(column), row + 1)
}

/// First column and row, last column and row, counted from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub first: (i32, i32),
    pub last: (i32, i32),
}

impl Range {
    pub fn name(&self) -> String {
        let first = cell_name(self.first.0, self.first.1);
        match self.first == self.last {
            true => first,
            false => format!("{first}:{}", cell_name(self.last.0, self.last.1)),
        }
    }

    #[allow(dead_code)]
    pub fn contains(&self, column: i32, row: i32) -> bool {
        (self.first.0..=self.last.0).contains(&column)
            && (self.first.1..=self.last.1).contains(&row)
    }
}

fn parse_cell(text: &str) -> Option<(i32, i32)> {
    let digits = text.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = text.split_at(digits);
    if letters.is_empty() || letters.len() > 3 {
        return None;
    }
    let mut column = 0;
    for c in letters.bytes() {
        if !c.is_ascii_uppercase() {
            return None;
        }
        column = column * 26 + i32::from(c - b'A') + 1;
    }
    let row: i32 = digits.parse().ok()?;
    (row > 0).then_some((column - 1, row - 1))
}

/// "B2" or "A1:C4", as LibreOffice reports the selection.
pub fn parse_range(text: &str) -> Option<Range> {
    let (first, last) = text.split_once(':').unwrap_or((text, text));
    Some(Range {
        first: parse_cell(first)?,
        last: parse_cell(last)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_ones_take_no_room() {
        let axis = Axis {
            runs: vec![(960, 1), (0, 3), (1500, 10)],
        };
        let lines = Lines::new(&axis, 1.0 / 15.0 + 1e-9);
        assert_eq!(
            [0, 1, 2, 4, 5].map(|i| lines.start(i)),
            [0, 64, 128, 128, 228]
        );
        assert_eq!(
            [0, 63, 64, 127, 128, 228].map(|p| lines.at(p)),
            [0, 0, 1, 1, 4, 5]
        );
        assert_eq!(lines.at(1_000_000), 10);
        assert_eq!((lines.count(), lines.total()), (11, 128 + 700));
    }

    #[test]
    fn names_of_cells() {
        assert_eq!([0, 25, 26, 16383].map(letters), ["A", "Z", "AA", "XFD"]);
        let range = parse_range("B2:AA10").unwrap();
        assert_eq!((range.first, range.last), ((1, 1), (26, 9)));
        assert_eq!(range.name(), "B2:AA10");
        assert_eq!(parse_range("C3").unwrap().name(), "C3");
        for wrong in ["", "3", "B", "B0", "Umsatz", "$A$1"] {
            assert_eq!(parse_range(wrong), None, "{wrong}");
        }
    }
}
