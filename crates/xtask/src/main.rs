// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The project's tasks: `cargo xtask <task>`. CI and the Git hook run these, so
//! that they cannot drift from what is run locally.

use std::env;
use std::process::{Command, ExitCode};

const USAGE: &str = "\
usage: cargo xtask <task>

  setup    enable the Git hooks and fetch dependencies
  format   format all code
  lint     check formatting and run clippy, warnings are errors
  test     run all tests (needs LibreOffice)
  check    lint and test; what CI runs";

fn main() -> ExitCode {
    let done = match env::args().nth(1).as_deref() {
        Some("setup") => setup(),
        Some("format") => cargo(&["fmt", "--all"]),
        Some("lint") => lint(),
        Some("test") => test(),
        Some("check") => lint() && test(),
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
