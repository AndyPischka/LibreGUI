// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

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
pub const TILE_PX: u32 = 256;

/// Largest frame accepted; pasted text is the biggest message.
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
    /// The engine works on a copy, so `path` is never locked.
    Open {
        doc: u32,
        path: PathBuf,
    },
    /// An empty document; `language` is a tag such as "de-DE".
    New {
        doc: u32,
        language: String,
    },
    Tile {
        doc: u32,
        tile: TileId,
        area: Area,
    },
    Edit {
        doc: u32,
        edit: Edit,
    },
    /// Writes the document to `path`, in the format of its extension.
    Save {
        doc: u32,
        path: PathBuf,
    },
    /// Writes an ODT copy without changing the document's state.
    Backup {
        doc: u32,
        path: PathBuf,
    },
    /// Asks for the formatting at the cursor, answered by [`Reply::Info`].
    Query {
        doc: u32,
    },
    /// Looks for fonts that are missing, answered by [`Reply::Inspected`].
    Inspect {
        doc: u32,
    },
    /// The name under which comments and changes are made from now on.
    Author {
        name: String,
    },
    /// Writes a PDF; the document stays as it is.
    Export {
        doc: u32,
        path: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseKind {
    Down,
    Up,
    Move,
}

/// Input for the document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Edit {
    /// A key press. `character` is the Unicode code point for text, `code` a
    /// `com.sun.star.awt.Key` code with modifiers for other keys.
    Key {
        character: i32,
        code: i32,
    },
    /// Shows or replaces the text an input method is composing.
    Compose(String),
    /// Inserts text, ending a composition.
    Commit(String),
    /// Inserts plain text from the system clipboard.
    Paste(String),
    /// A left-button mouse event at a position in twips.
    Mouse {
        kind: MouseKind,
        x: i32,
        y: i32,
        clicks: i32,
        modifiers: i32,
    },
    /// A right click at a position in twips; LibreOffice answers with
    /// [`Reply::Menu`].
    ContextMenu {
        x: i32,
        y: i32,
    },
    /// Inserts the image file at the cursor.
    InsertImage(PathBuf),
    /// A UNO command such as ".uno:Undo".
    Command(String),
    /// A command with arguments as LibreOfficeKit's JSON.
    CommandWith {
        name: String,
        arguments: String,
    },
    /// Press or release of a drag on a handle of the selected image.
    Handle {
        release: bool,
        x: i32,
        y: i32,
    },
    /// Copies the selection; answered by [`Reply::Copied`].
    Copy,
    Cut,
}

/// What saving in another format than ODT does not keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Loss {
    /// Plain text: no formatting, pictures or tables.
    Formatting,
    /// Frames become text boxes.
    Frames,
    Macros,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Reply {
    /// LibreOffice is running.
    Ready,
    /// LibreOffice could not be started; the engine exits.
    Fatal {
        message: String,
    },
    /// Size and pages in twips.
    Opened {
        doc: u32,
        width: i32,
        height: i32,
        pages: Vec<Area>,
    },
    Failed {
        doc: u32,
        message: String,
    },
    /// The comments, whenever they differ from those sent before.
    Comments {
        doc: u32,
        /// LibreOfficeKit's JSON for ".uno:ViewAnnotations".
        json: String,
    },
    /// The tracked changes, likewise.
    Changes {
        doc: u32,
        /// LibreOfficeKit's JSON for ".uno:AcceptTrackedChanges".
        json: String,
    },
    /// LibreOffice's own context menu, for its spelling suggestions.
    Menu {
        doc: u32,
        json: String,
    },
    /// The installed fonts, after [`Reply::Opened`].
    Fonts {
        doc: u32,
        /// LibreOfficeKit's JSON for ".uno:CharFontName".
        json: String,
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
        pages: Vec<Area>,
    },
    /// The text cursor, in twips.
    Cursor {
        doc: u32,
        area: Area,
    },
    CursorVisible {
        doc: u32,
        visible: bool,
    },
    /// The highlighted areas; empty without a selection.
    Selection {
        doc: u32,
        areas: Vec<Area>,
    },
    /// Whether there are changes since the last [`Request::Save`].
    Modified {
        doc: u32,
        modified: bool,
    },
    /// The selected text, after [`Edit::Copy`] or [`Edit::Cut`].
    Copied {
        doc: u32,
        text: String,
    },
    Saved {
        doc: u32,
        path: PathBuf,
        error: Option<String>,
        /// What the format of the file cannot keep.
        lost: Vec<Loss>,
    },
    /// The fonts the document asks for but the system does not have, each
    /// with the one LibreOffice shows instead, if that can be told.
    Inspected {
        doc: u32,
        missing: Vec<(String, Option<String>)>,
    },
    BackedUp {
        doc: u32,
        error: Option<String>,
    },
    /// The state of a command, such as "true", "disabled" or a font name.
    State {
        doc: u32,
        command: String,
        value: String,
    },
    /// What the cursor is in, such as "Text", "Table" or "Graphic".
    Context {
        doc: u32,
        context: String,
    },
    /// The frame of the selected image, in twips.
    Graphic {
        doc: u32,
        area: Option<Area>,
    },
    SearchNotFound {
        doc: u32,
    },
    /// JSON with the formatting at the cursor.
    Info {
        doc: u32,
        json: String,
    },
    Exported {
        doc: u32,
        path: PathBuf,
        error: Option<String>,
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
