// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Writer: what the editor does not do for text documents.

mod messages;
mod module;

pub use messages::{LANGUAGES, texts};
pub use module::{MISSING, WriterModule};
