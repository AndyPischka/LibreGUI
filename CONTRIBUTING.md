# Contributing to LibreGUI

More people are more than welcome. LibreGUI complements LibreOffice; see the
[vision and goals](README.md) and the [roadmap](ROADMAP.md).

## Set up

1. Install Rust with [rustup](https://rustup.rs); the version is pinned in
   `rust-toolchain.toml`.
2. Install LibreOffice 26.2 or newer. Outside
   `C:\Program Files\LibreOffice`, set `LOK_PROGRAM_PATH` to the folder with its
   libraries. The tests also need the German and English spelling dictionaries.
   The packages used on Linux are listed in
   [the CI workflow](.github/workflows/ci.yml).
3. Run `cargo xtask setup`, then `cargo xtask check`.
4. `cargo xtask dist` collects a release build of all programs in `dist/`.

## Make a change

- Open an issue first for anything larger than a small fix.
- Branch from `main`, and open a pull request. It is merged when CI is green;
  CI does not run for changes to Markdown files alone.
- Write commit subjects as imperative English sentences, for example
  "Add a sort command to tables".
- Conventions, pitfalls and the definition of done are in
  [AGENTS.md](AGENTS.md). They apply to people as much as to coding agents.

## Tests

| Kind | Where | Notes |
|---|---|---|
| Unit tests | next to the code | No LibreOffice needed. |
| Engine tests | `crates/engine-host/tests` | Real LibreOffice. |
| Window tests | `crates/{writer,impress,calc}/tests` | The programs in `egui_kittest` with a real engine. Screenshots go to `out/`. |
| User tests | [docs/test/nutzertest.md](docs/test/nutzertest.md) | By hand, with Word users. |

LibreOffice is not mocked: the point of the tests is how it really behaves. Tests
that need it run one at a time.

## License

LibreGUI is dual-licensed under [MPL 2.0](LICENSE) or
[LGPL 3.0](LICENSE.LGPL-3.0) or later. Unless you state otherwise, your
contribution is licensed under both
([ADR 0005](docs/adr/0005-dual-license.md)).
