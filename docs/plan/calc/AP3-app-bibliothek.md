# AP3: Bausteine des Writer-Programms freigeben

**Ergebnis:** `crates/calc` darf Teile von `crates/app` verwenden: Dialoge, Symbole,
Dateisperre, Sicherung, Texte. Writer verhält sich wie vorher.

**Vorher fertig:** [AP2](AP2-engine.md)

## Schritt 1

```sh
git apply --ignore-whitespace -C1 docs/plan/calc/vorlagen/aenderungen/app/*.patch
```

| Datei | Änderung |
|---|---|
| `crates/app/src/commands.rs` | [app-src-commands.rs.patch](vorlagen/aenderungen/app/app-src-commands.rs.patch) |
| `crates/app/src/dialogs.rs` | [app-src-dialogs.rs.patch](vorlagen/aenderungen/app/app-src-dialogs.rs.patch) |
| `crates/app/src/engine.rs` | [app-src-engine.rs.patch](vorlagen/aenderungen/app/app-src-engine.rs.patch) |
| `crates/app/src/i18n.rs` | [app-src-i18n.rs.patch](vorlagen/aenderungen/app/app-src-i18n.rs.patch) |
| `crates/app/src/lib.rs` | [app-src-lib.rs.patch](vorlagen/aenderungen/app/app-src-lib.rs.patch) |
| `crates/app/src/ribbon.rs` | [app-src-ribbon.rs.patch](vorlagen/aenderungen/app/app-src-ribbon.rs.patch) |

Bei einem Fehler gehe vor wie in [AP2, Schritt 2](AP2-engine.md).

## Prüfen

```sh
cargo build -p app
cargo test -p app
```

**Fertig, wenn** beide Befehle ohne Fehler enden. Die Tests öffnen LibreOffice und
dauern einige Minuten.
