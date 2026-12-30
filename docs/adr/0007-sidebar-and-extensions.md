# ADR 0007: A sidebar of our own that mirrors extension panels

Status: accepted (2026-12-29)

## Context

LibreOffice has a sidebar, and extensions put their panels there. LibreOfficeKit
cannot paint it for us: on Windows `paintWindow` returns a blank picture.
LibreOffice must not open windows of its own either, so a dialog of an extension
would stay invisible.

## Decision

- The sidebar is drawn by `app`, one deck at a time. Its built-in decks are egui
  and use the helper where UNO commands are not enough.
- The helper creates the panel of an extension through LibreOffice's UI element
  factory, in a window nobody sees. It sends the controls (kind, place, text,
  state) to the GUI, which draws native widgets and sends back what was done.
- A dialog that a panel opens is closed at once, and the sidebar says so. Its
  window is invisible, and its buttons cannot be pressed through the window
  interfaces, so LibreOffice would wait for it forever.
- Extensions that the user adds are kept in LibreGUI's own folder. Every engine
  brings its profile in line with that store with `unopkg` when it starts.
  LibreOffice's installation and the user's profile are not touched.

## Consequences

- Panels look like the rest of LibreGUI, not pixel for pixel as in LibreOffice.
- A panel that paints itself, without standard controls, cannot be shown.
- Extensions whose panels work through dialogs are only partly usable. Mirroring
  dialogs needs a way to press their buttons, such as LibreOfficeKit's window
  events.
- A change to the extensions takes effect when the engine restarts.
- Extensions run code in the engine. Macro execution in documents stays disabled.
