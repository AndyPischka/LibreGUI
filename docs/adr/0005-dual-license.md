# ADR 0005: MPL 2.0 or LGPL 3.0 or later

Status: accepted (2026-12-28)

## Context

LibreGUI is meant to complement LibreOffice, and we hope the LibreOffice project
will adopt parts of it. LibreOffice expects contributions under both licenses.

## Decision

LibreGUI is offered under MPL 2.0 or LGPL 3.0 or later, at the recipient's
choice. Contributions are licensed the same way. `crates/lok-sys`, derived from
the LibreOfficeKit headers, stays MPL 2.0 only. Bundled third-party files keep
their own license.

## Rejected alternatives

- MPL 2.0 only, as before: would hinder adoption by LibreOffice.

## Consequences

- New source files carry the SPDX header naming both licenses.
- Dependencies must be compatible with both.
