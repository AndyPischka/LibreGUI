// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The GUI's side of the engine process.

use std::io::{self, BufReader};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;
use protocol::{Reply, Request};

use crate::ENGINE_FLAG;

pub struct Engine {
    child: Child,
    requests: Option<ChildStdin>,
    /// Disconnects when the engine process closes its output.
    pub replies: Receiver<Reply>,
}

impl Engine {
    /// Starts `program --engine`; `ctx` is woken for every reply.
    pub fn start(program: &Path, ctx: egui::Context) -> io::Result<Self> {
        let spawned = Instant::now();
        let errors = if cfg!(debug_assertions) || std::env::var_os("LIBREGUI_TRACE").is_some() {
            Stdio::inherit()
        } else {
            Stdio::null()
        };
        let mut child = Command::new(program)
            .arg(ENGINE_FLAG)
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
