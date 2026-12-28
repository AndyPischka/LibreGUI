// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Comments and tracked changes. LibreOfficeKit does not announce every change
//! of them, so the lists are read again once LibreOffice has settled.

use std::time::{Duration, Instant};

use protocol::Reply;

/// LibreOffice works through input after receiving it.
const SOON: Duration = Duration::from_millis(250);
/// A second look, in case it took longer.
const LATER: Duration = Duration::from_millis(1200);

#[derive(Default)]
pub struct Review {
    due: Option<Instant>,
    again: bool,
    comments: String,
    changes: String,
}

impl Review {
    /// Something may have changed.
    pub fn touch(&mut self) {
        self.due = Some(Instant::now() + SOON);
        self.again = true;
    }

    /// When [`check`](Self::check) wants to be called.
    pub fn deadline(&self) -> Option<Instant> {
        self.due
    }

    /// The lists that differ from those sent before.
    pub fn check(&mut self, doc: u32, document: &lok::Document) -> Vec<Reply> {
        self.due = std::mem::take(&mut self.again).then(|| Instant::now() + LATER);
        let mut replies = Vec::new();
        if let Ok(json) = document.command_values(c".uno:ViewAnnotations")
            && json != self.comments
        {
            self.comments.clone_from(&json);
            replies.push(Reply::Comments { doc, json });
        }
        if document.is_presentation().ok() != Some(true)
            && let Ok(json) = document.command_values(c".uno:AcceptTrackedChanges")
            && json != self.changes
        {
            self.changes.clone_from(&json);
            replies.push(Reply::Changes { doc, json });
        }
        replies
    }
}
