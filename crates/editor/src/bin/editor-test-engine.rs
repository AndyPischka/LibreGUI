// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The engine of the tests of `editor`: until Writer and Impress have crates of
//! their own (Task 5 of docs/plan/three-programs.md), the tests start this
//! binary as the engine.

fn main() {
    engine_host::serve_if_asked();
}
