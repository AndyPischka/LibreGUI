// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The user's LibreOffice extensions, kept outside the engine profiles so that
//! each new profile can be brought in line with them before LibreOffice starts.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::process::{ExitStatus, Stdio};

const ADD_ARGS: [&str; 3] = ["add", "--force", "--suppress-license"];

/// The extensions chosen by the user, outside the changing engine profiles.
pub fn store() -> PathBuf {
    crate::files::app_dir().join("extensions")
}

/// One stored package; `file` never includes the disabling `.off` suffix.
#[derive(Debug, Eq, PartialEq)]
pub struct Stored {
    pub file: String,
    pub enabled: bool,
}

/// Lists only package files, so unrelated files in the store are harmless.
pub fn list(store: &Path) -> io::Result<Vec<Stored>> {
    let entries = match fs::read_dir(store) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut extensions = Vec::new();
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let (file, enabled) = if let Some(name) = name.strip_suffix(".oxt.off") {
            (format!("{name}.oxt"), false)
        } else if name.ends_with(".oxt") {
            (name, true)
        } else {
            continue;
        };
        extensions.push(Stored { file, enabled });
    }
    extensions.sort_by(|a, b| a.file.cmp(&b.file));
    Ok(extensions)
}

fn invalid_input() -> io::Error {
    io::Error::from(io::ErrorKind::InvalidInput)
}

/// A store entry is one plain name, never a path supplied by the caller.
fn validate_file(file: &str) -> io::Result<()> {
    let mut components = Path::new(file).components();
    let plain =
        matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none();
    if file.len() > ".oxt".len()
        && file.ends_with(".oxt")
        && plain
        && !file.contains("..")
        && !file.contains('/')
        && !file.contains('\\')
    {
        Ok(())
    } else {
        Err(invalid_input())
    }
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Adding the same name again replaces it and leaves it enabled.
pub fn add(store: &Path, source: &Path) -> io::Result<String> {
    let file = source
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(invalid_input)?;
    validate_file(file)?;
    fs::create_dir_all(store)?;
    fs::copy(source, store.join(file))?;
    remove_if_present(&store.join(format!("{file}.off")))?;
    Ok(file.to_owned())
}

/// Removing either state also removes a stale copy in the other state.
pub fn remove(store: &Path, file: &str) -> io::Result<()> {
    validate_file(file)?;
    remove_if_present(&store.join(file))?;
    remove_if_present(&store.join(format!("{file}.off")))
}

/// Renaming between the two suffixes keeps the package bytes untouched.
pub fn set_enabled(store: &Path, file: &str, enabled: bool) -> io::Result<()> {
    validate_file(file)?;
    let (source, target) = if enabled {
        (store.join(format!("{file}.off")), store.join(file))
    } else {
        (store.join(file), store.join(format!("{file}.off")))
    };
    match fs::rename(source, &target) {
        Err(error) if error.kind() == io::ErrorKind::NotFound && target.is_file() => Ok(()),
        result => result,
    }
}

/// The marker changes only when an enabled name, size or modification time does.
fn fingerprint(store: &Path, enabled: &[Stored]) -> io::Result<String> {
    let mut hasher = DefaultHasher::new();
    for extension in enabled {
        let metadata = fs::metadata(store.join(&extension.file))?;
        extension.file.hash(&mut hasher);
        metadata.len().hash(&mut hasher);
        metadata.modified()?.hash(&mut hasher);
    }
    Ok(format!("{:016x}", hasher.finish()))
}

/// Other output is localized prose; only unindented Identifier lines count.
fn identifiers(output: &str) -> Vec<&str> {
    output
        .lines()
        .filter_map(|line| line.strip_prefix("Identifier: "))
        .collect()
}

fn check_status(status: ExitStatus) -> io::Result<()> {
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("unopkg failed: {status}")))
    }
}

fn install(program: &Path, profile: &Path, package: &Path) -> io::Result<()> {
    let mut command = crate::helper::unopkg(program, profile, &ADD_ARGS)?;
    let status = command.arg(package).stdout(Stdio::null()).status()?;
    check_status(status)
}

/// Makes the profile match the store before LibreOffice caches its extensions.
pub fn sync(program: &Path, profile: &Path, store: &Path) -> io::Result<()> {
    let enabled: Vec<Stored> = list(store)?
        .into_iter()
        .filter(|extension| extension.enabled)
        .collect();
    let fingerprint = fingerprint(store, &enabled)?;
    let marker = profile.join("libregui-extensions");
    let previous = match fs::read_to_string(&marker) {
        Ok(previous) => Some(previous),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    if previous.as_deref() == Some(fingerprint.as_str()) {
        return Ok(());
    }
    if previous.is_none() && enabled.is_empty() {
        return Ok(());
    }

    fs::create_dir_all(profile)?;
    let mut command = crate::helper::unopkg(program, profile, &["list"])?;
    let output = command.stdout(Stdio::piped()).output()?;
    check_status(output.status)?;
    let stdout = String::from_utf8(output.stdout)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    for identifier in identifiers(&stdout) {
        if identifier == "org.libregui.handler" {
            continue;
        }
        let mut command = crate::helper::unopkg(program, profile, &["remove"])?;
        let status = command.arg(identifier).stdout(Stdio::null()).status()?;
        check_status(status)?;
    }
    let mut all = true;
    for extension in &enabled {
        if let Err(error) = install(program, profile, &store.join(&extension.file)) {
            eprintln!("engine: extension {}: {error}", extension.file);
            all = false;
        }
    }
    // Without the marker the next start tries again.
    if all {
        fs::write(marker, fingerprint)?;
    } else if previous.is_some() {
        fs::remove_file(marker)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> io::Result<Self> {
            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let sequence = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "libregui-extensions-{}-{nonce}-{sequence}",
                std::process::id()
            ));
            fs::create_dir(&path)?;
            Ok(Self(path))
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn stored(file: &str, enabled: bool) -> Stored {
        Stored {
            file: file.into(),
            enabled,
        }
    }

    #[test]
    fn lists_both_states_in_file_order() -> io::Result<()> {
        let temporary = TestDirectory::new()?;
        let store = temporary.path().join("store");
        assert!(list(&store)?.is_empty());
        fs::create_dir(&store)?;
        fs::write(store.join("z.oxt"), "z")?;
        fs::write(store.join("a.oxt.off"), "a")?;
        fs::write(store.join("notes.txt"), "ignored")?;
        fs::create_dir(store.join("directory.oxt"))?;

        assert_eq!(
            list(&store)?,
            [stored("a.oxt", false), stored("z.oxt", true)]
        );
        Ok(())
    }

    #[test]
    fn add_replaces_the_same_name_and_enables_it() -> io::Result<()> {
        let temporary = TestDirectory::new()?;
        let store = temporary.path().join("store");
        let source = temporary.path().join("sample.oxt");
        fs::write(&source, "first")?;
        assert_eq!(add(&store, &source)?, "sample.oxt");
        set_enabled(&store, "sample.oxt", false)?;
        fs::write(&source, "second")?;

        assert_eq!(add(&store, &source)?, "sample.oxt");
        assert_eq!(fs::read_to_string(store.join("sample.oxt"))?, "second");
        assert!(!store.join("sample.oxt.off").exists());
        assert_eq!(list(&store)?, [stored("sample.oxt", true)]);

        let invalid = temporary.path().join("sample.zip");
        fs::write(&invalid, "not a package")?;
        assert_eq!(
            add(&store, &invalid).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        Ok(())
    }

    #[test]
    fn remove_deletes_either_state() -> io::Result<()> {
        let temporary = TestDirectory::new()?;
        let store = temporary.path().join("store");
        for name in ["one.oxt", "two.oxt"] {
            let source = temporary.path().join(name);
            fs::write(&source, name)?;
            add(&store, &source)?;
        }
        set_enabled(&store, "two.oxt", false)?;

        remove(&store, "one.oxt")?;
        remove(&store, "two.oxt")?;
        assert!(list(&store)?.is_empty());
        Ok(())
    }

    #[test]
    fn set_enabled_renames_between_the_two_suffixes() -> io::Result<()> {
        let temporary = TestDirectory::new()?;
        let store = temporary.path().join("store");
        let source = temporary.path().join("sample.oxt");
        fs::write(&source, "package")?;
        add(&store, &source)?;

        set_enabled(&store, "sample.oxt", false)?;
        assert!(!store.join("sample.oxt").exists());
        assert_eq!(fs::read_to_string(store.join("sample.oxt.off"))?, "package");
        assert_eq!(list(&store)?, [stored("sample.oxt", false)]);

        set_enabled(&store, "sample.oxt", true)?;
        set_enabled(&store, "sample.oxt", true)?;
        assert!(!store.join("sample.oxt.off").exists());
        assert_eq!(list(&store)?, [stored("sample.oxt", true)]);
        Ok(())
    }

    #[test]
    fn file_names_cannot_escape_the_store() {
        for valid in ["one.oxt", "name.with.dots.oxt"] {
            assert!(validate_file(valid).is_ok(), "rejected {valid}");
        }
        for invalid in [
            "",
            ".oxt",
            "one.txt",
            "one.oxt.off",
            "../one.oxt",
            "one..oxt",
            "dir/one.oxt",
            r"dir\one.oxt",
            "/tmp/one.oxt",
        ] {
            assert_eq!(
                validate_file(invalid).unwrap_err().kind(),
                io::ErrorKind::InvalidInput,
                "accepted {invalid}"
            );
        }
        let store = std::env::temp_dir();
        assert_eq!(
            remove(&store, "../one.oxt").unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            set_enabled(&store, "dir/one.oxt", true).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }

    #[test]
    fn parses_only_exact_identifier_lines() {
        let output = concat!(
            "Enabled: yes\n",
            "Identifier: org.example.first\n",
            " Identifier: org.example.indented\n",
            "Identifier:org.example.no_space\n",
            "Some Identifier: org.example.embedded\n",
            "Identifier: org.libregui.handler\r\n",
        );
        assert_eq!(
            identifiers(output),
            ["org.example.first", "org.libregui.handler"]
        );
    }
}
