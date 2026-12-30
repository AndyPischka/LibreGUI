// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! What the tests of the three programs need of a program's window.

use eframe::egui::Ui;

pub trait Window {
    /// Draws the whole window into `ui`.
    fn show(&mut self, ui: &mut Ui);
    /// A document is shown and nothing visible is missing.
    fn is_complete(&self) -> bool;
    /// The state, for the message of a test that waits in vain.
    fn describe(&self) -> String;
}
