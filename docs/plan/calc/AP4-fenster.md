# AP4: Das Fenster

**Ergebnis:** `libregui-calc` läuft.

**Vorher fertig:** [AP3](AP3-app-bibliothek.md)

## Schritt 1: Kopieren

```sh
cp -r docs/plan/calc/vorlagen/dateien/crates/calc crates/calc
```

`Cargo.toml` im Wurzelverzeichnis bleibt, wie es ist: Es nimmt alle Ordner unter
`crates/` auf. `Cargo.lock` ändert sich beim ersten Bau von selbst.

## Prüfen

```sh
cargo fmt -p calc -- --check
cargo clippy --no-deps -p calc --all-targets -- -D warnings
cargo test -p calc
```

**Fertig, wenn** alle Befehle ohne Fehler enden. Erwartet sind 10 Tests ohne und
10 Tests mit LibreOffice (`tests/sheet.rs`); `tests/cards.rs` ist noch leer.

## Ansehen

```sh
cargo run -p calc
```

Tippe `12,5` in A1 und `=A1*2` in A2. A2 zeigt `25`. Die Tests legen außerdem
Bilder in `out/calc-*.png` ab.

Weiter mit [K01](karten/K01-fuellen-strg-u-strg-r.md).
