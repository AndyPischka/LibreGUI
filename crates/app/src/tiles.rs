// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tile grid arithmetic and the tile cache.

use std::collections::HashMap;

use eframe::egui::TextureHandle;
use protocol::{Area, TILE_PX, TileId};

/// Twips per point at 100% zoom: 1440 twips and 96 points per inch.
pub const TWIPS_PER_POINT: f32 = 15.0;

/// Enough for about 160 MiB of textures.
const CAPACITY: usize = 640;

/// The key part for one combination of zoom and display density.
pub fn scale(zoom: f32, pixels_per_point: f32) -> u32 {
    (zoom * pixels_per_point * 1000.0).round().max(1.0) as u32
}

/// Edge length of a tile in twips.
pub fn tile_twips(scale: u32) -> i32 {
    (f64::from(TILE_PX) * f64::from(TWIPS_PER_POINT) * 1000.0 / f64::from(scale)).round() as i32
}

pub fn area(tile: TileId) -> Area {
    let edge = tile_twips(tile.scale);
    Area {
        x: tile.col as i32 * edge,
        y: tile.row as i32 * edge,
        width: edge,
        height: edge,
    }
}

pub fn overlaps(a: Area, b: Area) -> bool {
    let (a_x, a_y, b_x, b_y) = (
        i64::from(a.x),
        i64::from(a.y),
        i64::from(b.x),
        i64::from(b.y),
    );
    a_x < b_x + i64::from(b.width)
        && b_x < a_x + i64::from(a.width)
        && a_y < b_y + i64::from(b.height)
        && b_y < a_y + i64::from(a.height)
}

/// The tiles covering `visible`, limited to the document, nearest to the
/// middle of the visible region first.
pub fn covering(scale: u32, part: u32, visible: Area, (width, height): (i32, i32)) -> Vec<TileId> {
    let edge = tile_twips(scale);
    let range = |start: i32, length: i32, limit: i32| {
        let end = start.saturating_add(length).min(limit);
        let first = start.max(0) / edge;
        let last = (end + edge - 1) / edge;
        first..last.max(first)
    };
    let mut tiles: Vec<TileId> = range(visible.y, visible.height, height)
        .flat_map(|row| {
            range(visible.x, visible.width, width).map(move |col| TileId {
                scale,
                col: col as u32,
                row: row as u32,
                part,
            })
        })
        .collect();
    let middle = (
        i64::from(visible.x) + i64::from(visible.width) / 2,
        i64::from(visible.y) + i64::from(visible.height) / 2,
    );
    tiles.sort_by_key(|tile| {
        let area = area(*tile);
        let dx = i64::from(area.x) + i64::from(edge) / 2 - middle.0;
        let dy = i64::from(area.y) + i64::from(edge) / 2 - middle.1;
        dx * dx + dy * dy
    });
    tiles
}

pub struct Entry {
    pub texture: TextureHandle,
    /// The document changed since this was painted.
    pub stale: bool,
    used: u64,
}

#[derive(Default)]
pub struct Cache {
    entries: HashMap<TileId, Entry>,
    clock: u64,
}

impl Cache {
    pub fn insert(&mut self, tile: TileId, texture: TextureHandle, stale: bool) {
        self.clock += 1;
        let used = self.clock;
        self.entries.insert(
            tile,
            Entry {
                texture,
                stale,
                used,
            },
        );
        while self.entries.len() > CAPACITY {
            let oldest = self.entries.iter().min_by_key(|(_, e)| e.used);
            let Some(oldest) = oldest.map(|(id, _)| *id) else {
                break;
            };
            self.entries.remove(&oldest);
        }
    }

    /// Returns the tile and marks it as recently used.
    pub fn get(&mut self, tile: TileId) -> Option<&Entry> {
        self.clock += 1;
        let entry = self.entries.get_mut(&tile)?;
        entry.used = self.clock;
        Some(entry)
    }

    /// Tiles of other scales, to show while the current ones are on their way.
    pub fn other_scales(&self, current: u32, part: u32) -> impl Iterator<Item = (TileId, &Entry)> {
        let mut others: Vec<_> = self
            .entries
            .iter()
            .filter(|(id, _)| id.scale != current && id.part == part)
            .map(|(id, entry)| (*id, entry))
            .collect();
        others.sort_by_key(|(_, entry)| entry.used);
        others.into_iter()
    }

    /// `None` stands for every slide and for the whole of it.
    pub fn invalidate(&mut self, part: Option<u32>, changed: Option<Area>) {
        for (id, entry) in &mut self.entries {
            if part.is_none_or(|p| p == id.part) && changed.is_none_or(|c| overlaps(c, area(*id))) {
                entry.stale = true;
            }
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_size_follows_the_scale() {
        assert_eq!(tile_twips(scale(1.0, 1.0)), 3840);
        assert_eq!(tile_twips(scale(2.0, 1.0)), 1920);
        assert_eq!(tile_twips(scale(1.0, 1.5)), 2560);
    }

    #[test]
    fn covers_only_the_visible_part_of_the_document() {
        let visible = Area {
            x: -500,
            y: 8000,
            width: 30_000,
            height: 6000,
        };
        let tiles = covering(1000, 0, visible, (12_808, 16_408));
        let mut grid: Vec<_> = tiles.iter().map(|t| (t.col, t.row)).collect();
        grid.sort();
        assert_eq!(
            grid,
            [
                (0, 2),
                (0, 3),
                (1, 2),
                (1, 3),
                (2, 2),
                (2, 3),
                (3, 2),
                (3, 3)
            ]
        );
    }

    #[test]
    fn nothing_to_cover_outside_the_document() {
        let visible = Area {
            x: 0,
            y: 40_000,
            width: 1000,
            height: 1000,
        };
        assert!(covering(1000, 0, visible, (12_808, 16_408)).is_empty());
    }

    #[test]
    fn touching_areas_do_not_overlap() {
        let a = Area {
            x: 0,
            y: 0,
            width: 10,
            height: 10,
        };
        assert!(!overlaps(a, Area { x: 10, ..a }));
        assert!(overlaps(a, Area { x: 9, ..a }));
    }
}
