// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Impress: what the editor does not do for presentations.

mod animation;
mod chart_data;
mod deck_masters;
mod designs;
mod formula;
mod messages;
mod module;
mod notes;
#[cfg(test)]
mod ribbon_tests;
mod show;
mod show_view;
mod slide_commands;
mod slide_panes;
mod sorter;
mod thumbnails;

pub use messages::{LANGUAGES, texts};
pub use module::{ImpressModule, MISSING, SlideEditor};
pub use show::{Pointer, Screen};
pub use slide_panes::{ObjectRow, OutlineRow};
pub use thumbnails::ThumbnailMetric;

/// The command `id` of the editor or of Impress.
fn command(id: &str) -> &'static editor::commands::Command {
    use editor::Module as _;
    ImpressModule::PROFILE.command(id)
}
