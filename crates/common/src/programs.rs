// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The three programs and how they start each other. Each program is an
//! executable beside the others; what belongs to another program is handed
//! over by starting that executable with it on the command line.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use protocol::DocKind;

/// One of the three programs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Program {
    Writer,
    Impress,
    Calc,
}

/// What a started program opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    /// An empty document of the program's own kind.
    New,
    /// The file of this path.
    File(PathBuf),
    /// A presentation from the design of this name.
    Design(String),
}

/// How new windows and other programs are started; tests replace it.
pub type Launcher = Box<dyn FnMut(Program, &Start) -> io::Result<()>>;

/// The engine process of a program.
pub struct EngineProgram {
    pub path: PathBuf,
    /// Calc draws as on a screen of 96 DPI (ADR 0006); only its engine asks.
    pub ignore_display_scaling: bool,
}

/// The extensions of each program, for [`Program::for_file`].
const EXTENSIONS: &[(Program, &[&str])] = &[
    (
        Program::Writer,
        &["odt", "fodt", "docx", "doc", "rtf", "txt"],
    ),
    (Program::Impress, &["odp", "fodp", "pptx", "ppt"]),
    (
        Program::Calc,
        &["ods", "fods", "ots", "xlsx", "xlsm", "xls", "csv", "tsv"],
    ),
];

impl Program {
    /// The program a file belongs to, by its extension; `None` if unknown.
    pub fn for_file(path: &Path) -> Option<Program> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        EXTENSIONS
            .iter()
            .find(|(_, extensions)| extensions.contains(&extension.as_str()))
            .map(|(program, _)| *program)
    }

    /// The program that shows documents of this kind.
    pub fn for_kind(kind: DocKind) -> Program {
        match kind {
            DocKind::Text => Program::Writer,
            DocKind::Slides => Program::Impress,
        }
    }

    /// The kind this program shows; Calc has none in the protocol.
    pub fn kind(self) -> Option<DocKind> {
        match self {
            Program::Writer => Some(DocKind::Text),
            Program::Impress => Some(DocKind::Slides),
            Program::Calc => None,
        }
    }

    /// The extensions this program opens, for the file dialog.
    pub fn extensions(self) -> &'static [&'static str] {
        EXTENSIONS
            .iter()
            .find(|(program, _)| *program == self)
            .map(|(_, extensions)| *extensions)
            .unwrap_or(&[])
    }

    /// The message that names this program.
    pub fn text_key(self) -> &'static str {
        match self {
            Program::Writer => "program-writer",
            Program::Impress => "program-impress",
            Program::Calc => "program-calc",
        }
    }

    /// The executable beside the current one. Programs start each other by
    /// full path only, never by name (Windows has its own `calc.exe`).
    pub fn executable(self) -> io::Result<PathBuf> {
        let name = match self {
            Program::Writer => "writer",
            Program::Impress => "impress",
            Program::Calc => "calc",
        };
        Ok(std::env::current_exe()?
            .with_file_name(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
    }

    /// Starts this program with what it opens.
    pub fn open(self, start: &Start) -> io::Result<()> {
        std::process::Command::new(self.executable()?)
            .args(start.arguments())
            .spawn()?;
        Ok(())
    }
}

/// The launcher that starts the programs as they are installed.
pub fn launcher() -> Launcher {
    Box::new(|program, start| program.open(start))
}

impl Start {
    /// The program this start belongs to; `None` for a new document, which
    /// every program starts itself, and for files of an unknown extension.
    pub fn program(&self) -> Option<Program> {
        match self {
            Start::New => None,
            Start::File(path) => Program::for_file(path),
            Start::Design(_) => Some(Program::Impress),
        }
    }

    /// The command line of a started program; unambiguous, so that even a
    /// file named `--new` survives.
    fn arguments(&self) -> Vec<OsString> {
        match self {
            Start::New => vec![OsString::from("--new")],
            Start::File(path) => vec![OsString::from("--file"), path.clone().into_os_string()],
            Start::Design(name) => vec![
                OsString::from("--new"),
                OsString::from("design"),
                OsString::from(name),
            ],
        }
    }

    /// What a command line asks for. A single other word is a file, as the
    /// system passes it; `None` without arguments.
    pub fn from_arguments(arguments: &[OsString]) -> Option<Start> {
        let first = arguments.first()?;
        if first.to_str() == Some("--new") {
            match arguments.get(1).and_then(|word| word.to_str()) {
                None => Some(Start::New),
                Some("design") => Some(Start::Design(arguments.get(2)?.to_str()?.to_owned())),
                _ => None,
            }
        } else if first.to_str() == Some("--file") {
            Some(Start::File(PathBuf::from(arguments.get(1)?)))
        } else {
            Some(Start::File(PathBuf::from(first)))
        }
    }
}

/// The engine process of the current program. Debug builds start the program
/// itself, so that `cargo run` needs no freshly built engine and an outdated
/// engine cannot speak another protocol; release builds prefer the lightweight
/// `libregui-engine` beside the program and fall back to the program itself.
pub fn engine(ignore_display_scaling: bool) -> io::Result<EngineProgram> {
    let current = std::env::current_exe()?;
    let path = if cfg!(debug_assertions) {
        current
    } else {
        let sibling =
            current.with_file_name(format!("libregui-engine{}", std::env::consts::EXE_SUFFIX));
        if sibling.is_file() { sibling } else { current }
    };
    Ok(EngineProgram {
        path,
        ignore_display_scaling,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(words: &[&str]) -> Vec<OsString> {
        words.iter().map(OsString::from).collect()
    }

    #[test]
    fn every_extension_belongs_to_one_program() {
        for &(program, extensions) in EXTENSIONS {
            for extension in extensions {
                let name = format!("document.{extension}");
                assert_eq!(
                    Program::for_file(Path::new(&name)),
                    Some(program),
                    "{extension}"
                );
            }
        }
        // No extension belongs to two programs.
        let mut seen = std::collections::BTreeSet::new();
        for &(_, extensions) in EXTENSIONS {
            for extension in extensions {
                assert!(seen.insert(extension), "twice: {extension}");
            }
        }
        // Case does not matter.
        assert_eq!(
            Program::for_file(Path::new("talk.ODP")),
            Some(Program::Impress)
        );
        // Unknown extensions belong to no program.
        assert_eq!(Program::for_file(Path::new("document.xyz")), None);
        assert_eq!(Program::for_file(Path::new("document")), None);
    }

    #[test]
    fn a_program_understands_what_opens_it() {
        for start in [
            Start::New,
            Start::File(PathBuf::from("talk.odp")),
            Start::File(PathBuf::from("--new")),
            Start::Design("Blue Curve".into()),
        ] {
            let passed = start.arguments();
            assert_eq!(
                Start::from_arguments(&passed),
                Some(start.clone()),
                "{start:?}"
            );
        }
        // A file the system passed is not one of our flags.
        assert_eq!(
            Start::from_arguments(&arguments(&["letter.odt"])),
            Some(Start::File(PathBuf::from("letter.odt")))
        );
        assert_eq!(Start::from_arguments(&[]), None);
    }
}
