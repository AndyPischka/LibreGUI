//! Messages between the GUI and the engine process.
//!
//! Each message is a little-endian `u32` length followed by that many bytes of
//! postcard-encoded data. `doc` numbers the documents the GUI has opened, so
//! that late replies for an earlier document can be told apart.

use std::io::{self, Read, Write};
use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Edge length of a tile in pixels.
pub const TILE_PX: u32 = 512;

/// Largest frame accepted; a tile is about 1 MiB.
const MAX_FRAME: usize = 16 * 1024 * 1024;

/// A region of the document in twips (1/1440 inch).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// A tile in the grid of one scale. `scale` is pixels per point times zoom,
/// in thousandths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TileId {
    pub scale: u32,
    pub col: u32,
    pub row: u32,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Request {
    Open { doc: u32, path: PathBuf },
    Tile { doc: u32, tile: TileId, area: Area },
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Reply {
    /// LibreOffice is running.
    Ready,
    /// LibreOffice could not be started; the engine exits.
    Fatal {
        message: String,
    },
    /// Size in twips.
    Opened {
        doc: u32,
        width: i32,
        height: i32,
    },
    Failed {
        doc: u32,
        message: String,
    },
    /// `TILE_PX` x `TILE_PX` premultiplied RGBA.
    Tile {
        doc: u32,
        tile: TileId,
        #[serde(with = "serde_bytes")]
        pixels: Vec<u8>,
    },
    /// The content of `area` changed; `None` means everything.
    Invalidated {
        doc: u32,
        area: Option<Area>,
    },
    Resized {
        doc: u32,
        width: i32,
        height: i32,
    },
}

pub fn write<T: Serialize>(mut out: impl Write, message: &T) -> io::Result<()> {
    let bytes = postcard::to_stdvec(message).map_err(io::Error::other)?;
    let length = u32::try_from(bytes.len()).map_err(io::Error::other)?;
    out.write_all(&length.to_le_bytes())?;
    out.write_all(&bytes)?;
    out.flush()
}

/// Returns `None` when the other side has closed the stream between messages.
pub fn read<T: DeserializeOwned>(mut input: impl Read) -> io::Result<Option<T>> {
    let mut length = [0; 4];
    match input.read_exact(&mut length) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let length = u32::from_le_bytes(length) as usize;
    if length > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame too large",
        ));
    }
    let mut bytes = vec![0; length];
    input.read_exact(&mut bytes)?;
    postcard::from_bytes(&bytes)
        .map(Some)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_survive_the_round_trip() {
        let tile = TileId {
            scale: 1000,
            col: 1,
            row: 2,
        };
        let mut stream = Vec::new();
        write(
            &mut stream,
            &Reply::Tile {
                doc: 3,
                tile,
                pixels: vec![7; 16],
            },
        )
        .unwrap();
        write(&mut stream, &Reply::Ready).unwrap();

        let mut input = stream.as_slice();
        match read::<Reply>(&mut input).unwrap() {
            Some(Reply::Tile {
                doc: 3,
                tile: t,
                pixels,
            }) => {
                assert_eq!((t, pixels), (tile, vec![7; 16]));
            }
            other => panic!("unexpected {other:?}"),
        }
        assert!(matches!(
            read::<Reply>(&mut input).unwrap(),
            Some(Reply::Ready)
        ));
        assert!(read::<Reply>(&mut input).unwrap().is_none());
    }

    #[test]
    fn oversized_frames_are_rejected() {
        let stream = u32::MAX.to_le_bytes();
        assert!(read::<Reply>(stream.as_slice()).is_err());
    }
}
