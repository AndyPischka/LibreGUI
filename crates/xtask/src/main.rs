// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The project's tasks: `cargo xtask <task>`. CI and the Git hook run these, so
//! that they cannot drift from what is run locally.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// What `dist` collects: package and executable. A list of its own, so that
/// these tasks need not build the programs' libraries.
const PROGRAMS: [(&str, &str); 4] = [
    ("writer", "writer"),
    ("impress", "impress"),
    ("calc", "calc"),
    ("engine-host", "libregui-engine"),
];
const LICENSES: [&str; 4] = [
    "LICENSE",
    "LICENSE.GPL-3.0",
    "LICENSE.LGPL-3.0",
    "crates/common/assets/FluentSystemIcons-LICENSE",
];
/// Lies in a folder that `dist` made, so that it never replaces another one.
const MARKER: &str = ".made-by-xtask";

const USAGE: &str = "\
usage: cargo xtask <task>

  setup    enable the Git hooks and fetch dependencies
  format   format all code
  lint     check formatting and run clippy, warnings are errors
  test     run all tests (needs LibreOffice)
  check    lint and test; what CI runs
  dist     build the programs and collect them in dist/";

fn main() -> ExitCode {
    let done = match env::args().nth(1).as_deref() {
        Some("setup") => setup(),
        Some("format") => cargo(&["fmt", "--all"]),
        Some("lint") => lint(),
        Some("test") => test(),
        Some("check") => lint() && test(),
        Some("dist") => dist().map_err(|error| eprintln!("{error}")).is_ok(),
        _ => {
            eprintln!("{USAGE}");
            false
        }
    };
    if done {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn setup() -> bool {
    run(Command::new("git").args(["config", "core.hooksPath", ".githooks"])) && cargo(&["fetch"])
}

fn lint() -> bool {
    cargo(&["fmt", "--all", "--check"])
        && cargo(&[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ])
}

fn test() -> bool {
    let mut command = cargo_command(&["test", "--workspace", "--no-fail-fast"]);
    // The tests drive a real LibreOffice. Several at once run into its time
    // limits and into each other when the helper extension is installed.
    if env::var_os("RUST_TEST_THREADS").is_none() {
        command.env("RUST_TEST_THREADS", "1");
    }
    run(&mut command)
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Puts the release build of all programs and the licenses into `dist/`.
fn dist() -> io::Result<()> {
    let folder = root().join("dist");
    // Before the long build.
    replaceable(&folder)?;
    let target = env::var_os("CARGO_TARGET_DIR").map_or_else(|| root().join("target"), Into::into);
    let mut build = cargo_command(&["build", "--release", "--target-dir"]);
    build.arg(&target).current_dir(root());
    for (package, executable) in PROGRAMS {
        build.args(["--package", package, "--bin", executable]);
    }
    if !run(&mut build) {
        return Err(io::Error::other("the build failed"));
    }
    fresh(&folder)?;
    for (_, executable) in PROGRAMS {
        let name = format!("{executable}{}", env::consts::EXE_SUFFIX);
        let size = fs::copy(target.join("release").join(&name), folder.join(&name))?;
        println!("{name}: {:.1} MB", size as f64 / 1e6);
    }
    for license in LICENSES {
        let name = Path::new(license).file_name().expect("a file");
        fs::copy(root().join(license), folder.join(name))?;
    }
    Ok(())
}

/// `folder` is missing or one of ours.
fn replaceable(folder: &Path) -> io::Result<()> {
    if folder.exists() && !folder.join(MARKER).is_file() {
        let message = format!(
            "{} was not made by `cargo xtask dist`; move it away first",
            folder.display()
        );
        return Err(io::Error::other(message));
    }
    Ok(())
}

/// Leaves `folder` empty but for the marker.
fn fresh(folder: &Path) -> io::Result<()> {
    replaceable(folder)?;
    if folder.exists() {
        fs::remove_dir_all(folder)?;
    }
    fs::create_dir_all(folder)?;
    fs::write(folder.join(MARKER), "")
}

fn cargo_command(args: &[&str]) -> Command {
    let mut command = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.args(args);
    command
}

fn cargo(args: &[&str]) -> bool {
    run(&mut cargo_command(args))
}

fn run(command: &mut Command) -> bool {
    match command.status() {
        Ok(status) => status.success(),
        Err(error) => {
            eprintln!("{command:?}: {error}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dist_lists_every_program() {
        let executables = PROGRAMS.map(|(_, executable)| executable);
        assert_eq!(
            executables,
            ["writer", "impress", "calc", "libregui-engine"]
        );
        for (package, executable) in PROGRAMS {
            let crate_folder = root().join("crates").join(package);
            let manifest = fs::read_to_string(crate_folder.join("Cargo.toml")).unwrap();
            let declared = manifest.contains(&format!("name = \"{executable}\""));
            let beside = crate_folder.join(format!("src/bin/{executable}.rs"));
            assert!(declared || beside.is_file(), "{package}: {executable}");
        }
        for license in LICENSES {
            assert!(root().join(license).is_file(), "{license}");
        }
    }

    #[test]
    fn dist_replaces_only_a_folder_it_made() {
        let folder = env::temp_dir().join(format!("libregui-dist-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("letter.odt"), "somebody's").unwrap();
        assert!(fresh(&folder).is_err());
        assert!(folder.join("letter.odt").is_file());

        fs::remove_dir_all(&folder).unwrap();
        fresh(&folder).unwrap();
        fs::write(folder.join("writer"), "old").unwrap();
        fresh(&folder).unwrap();
        assert!(!folder.join("writer").exists() && folder.join(MARKER).is_file());
        fs::remove_dir_all(folder).unwrap();
    }
}
