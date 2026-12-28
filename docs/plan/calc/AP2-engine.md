# AP2: Engine

**Ergebnis:** Die Engine lädt Tabellen, zeichnet sie und ruft Python-Funktionen auf.
Für Writer ändert sich nichts.

**Vorher fertig:** [AP1](AP1-vorbereitung.md)

## Schritt 1: Neue Dateien kopieren

Im Wurzelverzeichnis:

```sh
V=docs/plan/calc/vorlagen/dateien
cp $V/crates/protocol/src/calc.rs crates/protocol/src/calc.rs
cp $V/crates/lok/src/virtual_device.rs crates/lok/src/virtual_device.rs
cp $V/crates/engine-host/src/calc.rs crates/engine-host/src/calc.rs
cp $V/crates/engine-host/helper/pythonpath/libregui_calc.py crates/engine-host/helper/pythonpath/libregui_calc.py
```

## Schritt 2: Vorhandene Dateien ändern

```sh
git apply --ignore-whitespace -C1 docs/plan/calc/vorlagen/aenderungen/engine/*.patch
```

| Datei | Änderung |
|---|---|
| `crates/engine-host/helper/handler.py` | [engine-host-helper-handler.py.patch](vorlagen/aenderungen/engine/engine-host-helper-handler.py.patch) |
| `crates/engine-host/src/files.rs` | [engine-host-src-files.rs.patch](vorlagen/aenderungen/engine/engine-host-src-files.rs.patch) |
| `crates/engine-host/src/helper.rs` | [engine-host-src-helper.rs.patch](vorlagen/aenderungen/engine/engine-host-src-helper.rs.patch) |
| `crates/engine-host/src/lib.rs` | [engine-host-src-lib.rs.patch](vorlagen/aenderungen/engine/engine-host-src-lib.rs.patch) |
| `crates/lok-sys/src/lib.rs` | [lok-sys-src-lib.rs.patch](vorlagen/aenderungen/engine/lok-sys-src-lib.rs.patch) |
| `crates/lok/Cargo.toml` | [lok-Cargo.toml.patch](vorlagen/aenderungen/engine/lok-Cargo.toml.patch) |
| `crates/lok/src/lib.rs` | [lok-src-lib.rs.patch](vorlagen/aenderungen/engine/lok-src-lib.rs.patch) |
| `crates/protocol/src/lib.rs` | [protocol-src-lib.rs.patch](vorlagen/aenderungen/engine/protocol-src-lib.rs.patch) |

**Meldet `git apply` einen Fehler?** Dann hat es gar nichts geändert. Wende die
Dateien einzeln an, also `git apply --ignore-whitespace -C1` mit je
einer Patch-Datei. Für die Datei, die
nicht passt, öffne den Patch und gehe Block für Block vor (ein Block beginnt mit
`@@`):

1. Suche in der Zieldatei die Zeilen, die im Patch mit Leerzeichen oder `-` beginnen.
2. Lösche die Zeilen mit `-`.
3. Füge an derselben Stelle die Zeilen mit `+` ein, ohne das `+`.

## Prüfen

```sh
cargo clippy --no-deps -p protocol -p lok-sys -p lok -p engine-host --all-targets -- -D warnings
cargo test -p protocol -p engine-host
```

**Fertig, wenn** beide Befehle ohne Fehler enden.
