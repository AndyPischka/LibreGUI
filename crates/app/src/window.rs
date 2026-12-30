// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! New documents in windows of their own. A window is a process of this
//! program; the command line says what it starts with.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::Command;

const NEW_FLAG: &str = "--new";

/// The new document a window starts with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    Text,
    Slides,
    /// A presentation from the design of this name.
    Design(String),
}

/// Opens a window that starts with this document.
pub type Opener = Box<dyn FnMut(&Start) -> io::Result<()>>;

impl Start {
    fn arguments(&self) -> Vec<&str> {
        match self {
            Start::Text => vec![NEW_FLAG, "text"],
            Start::Slides => vec![NEW_FLAG, "slides"],
            Start::Design(name) => vec![NEW_FLAG, "design", name],
        }
    }

    /// Reads what [`opener`] passed, from the arguments after the program.
    /// `None` if they ask for something else, such as a file.
    pub fn from_arguments(arguments: &[OsString]) -> Option<Start> {
        let mut words = arguments.iter().map(|argument| argument.to_str());
        if words.next()?? != NEW_FLAG {
            return None;
        }
        match words.next()?? {
            "text" => Some(Start::Text),
            "slides" => Some(Start::Slides),
            "design" => Some(Start::Design(words.next()??.to_owned())),
            _ => None,
        }
    }
}

/// Starts `program` again for each new window.
pub fn opener(program: PathBuf) -> Opener {
    Box::new(move |start| {
        Command::new(&program).args(start.arguments()).spawn()?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(words: &[&str]) -> Vec<OsString> {
        words.iter().map(OsString::from).collect()
    }

    #[test]
    fn a_window_understands_what_opens_it() {
        for start in [
            Start::Text,
            Start::Slides,
            Start::Design("Blue Curve".into()),
        ] {
            let passed = arguments(&start.arguments());
            assert_eq!(Start::from_arguments(&passed), Some(start));
        }
    }

    #[test]
    fn a_file_is_not_a_new_document() {
        for words in [&[][..], &["letter.odt"], &["--new"], &["--new", "design"]] {
            assert_eq!(Start::from_arguments(&arguments(words)), None, "{words:?}");
        }
    }
}
