// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The GUI's side of the engine process.

use std::io::{self, BufReader};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;
use engine_host::{ENGINE_FLAG, IGNORE_DISPLAY_SCALING_FLAG};
use protocol::{Reply, Request};

use crate::programs::EngineProgram;

pub struct Engine {
    child: Child,
    requests: Option<ChildStdin>,
    /// Disconnects when the engine process closes its output.
    pub replies: Receiver<Reply>,
}

impl Engine {
    /// Starts the engine program with `--engine`; `ctx` is woken for every
    /// reply.
    pub fn start(program: &EngineProgram, ctx: egui::Context) -> io::Result<Self> {
        let spawned = Instant::now();
        let errors = if cfg!(debug_assertions) || std::env::var_os("LIBREGUI_TRACE").is_some() {
            Stdio::inherit()
        } else {
            Stdio::null()
        };
        let mut command = Command::new(&program.path);
        // Without this variable LibreOffice before 26.8 turns spell checking
        // off. It takes the beginnings of language tags: these allow them all,
        // as later versions do by themselves.
        if std::env::var_os("LOK_ALLOWLIST_LANGUAGES").is_none() {
            let all: Vec<String> = ('a'..='z').map(String::from).collect();
            command.env("LOK_ALLOWLIST_LANGUAGES", all.join(" "));
        }
        command.arg(ENGINE_FLAG);
        if program.ignore_display_scaling {
            command.arg(IGNORE_DISPLAY_SCALING_FLAG);
        }
        let mut child = command
            // Asking the printers for their fonts takes many seconds.
            .env("SAL_DISABLE_PRINTERLIST", "1")
            .env("SAL_DISABLE_DEFAULTPRINTER", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(errors)
            .spawn()?;
        if std::env::var_os("LIBREGUI_TRACE").is_some() {
            eprintln!("TRACE engine spawn: {:?}", spawned.elapsed());
        }
        let requests = child.stdin.take();
        let output = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("no pipe"))?;
        let (sender, replies) = mpsc::channel();
        thread::spawn(move || {
            let mut output = BufReader::new(output);
            while let Ok(Some(reply)) = protocol::read(&mut output) {
                if sender.send(reply).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
            drop(sender);
            ctx.request_repaint();
        });
        Ok(Self {
            child,
            requests,
            replies,
        })
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
    }

    /// A failure means the engine is gone, which `replies` reports as well.
    pub fn send(&mut self, request: &Request) {
        if let Some(pipe) = &mut self.requests
            && protocol::write(pipe, request).is_err()
        {
            self.requests = None;
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        // Closing the pipe asks the engine to close the document and exit.
        self.requests = None;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(3) {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
