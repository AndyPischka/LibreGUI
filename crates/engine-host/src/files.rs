// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Files the engine reads and writes. LibreOffice keeps its file locked, so it
//! works on a copy and saving replaces the user's file in one step.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The directory for this program's per-user data.
pub fn app_dir() -> PathBuf {
    let var = |name| std::env::var_os(name).map(PathBuf::from);
    let home = |rest| var("HOME").map(|home| home.join(rest));
    let dir = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        home("Library/Application Support")
    } else {
        var("XDG_DATA_HOME").or_else(|| home(".local/share"))
    };
    dir.unwrap_or_else(std::env::temp_dir).join("LibreGui")
}

/// A LibreOffice profile no other engine is using. LibreOffice does not allow
/// two processes to share one, so each takes the first free of a small pool.
/// The user's own LibreOffice settings stay untouched.
pub struct Profile {
    pub directory: PathBuf,
    /// Held as long as the profile is in use.
    _lock: fs::File,
}

impl Profile {
    pub fn claim() -> io::Result<Self> {
        let all = std::path::absolute(app_dir().join("profiles"))?;
        fs::create_dir_all(&all)?;
        for number in 0.. {
            let lock = fs::File::options()
                .write(true)
                .create(true)
                .truncate(false)
                .open(all.join(format!("{number}.lock")))?;
            if lock.try_lock().is_ok() {
                return Ok(Self {
                    directory: all.join(number.to_string()),
                    _lock: lock,
                });
            }
        }
        unreachable!("the range does not end")
    }
}

/// Working copies older than this were left behind by a crash.
const STALE: Duration = Duration::from_secs(7 * 24 * 3600);

/// The working copies of this process, removed when it ends normally.
pub struct WorkDir {
    root: PathBuf,
}

impl WorkDir {
    pub fn create() -> io::Result<Self> {
        let all = std::path::absolute(app_dir().join("work"))?;
        remove_stale(&all);
        let root = all.join(std::process::id().to_string());
        fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    fn directory(&self, doc: u32) -> io::Result<PathBuf> {
        let directory = self.root.join(doc.to_string());
        fs::create_dir_all(&directory)?;
        Ok(directory)
    }

    pub fn copy_of(&self, doc: u32, source: &Path) -> io::Result<PathBuf> {
        let name = source
            .file_name()
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        let copy = self.directory(doc)?.join(name);
        // Not `fs::copy`: that would carry over a read-only attribute.
        io::copy(&mut fs::File::open(source)?, &mut fs::File::create(&copy)?)?;
        Ok(copy)
    }

    /// A blank A4 document with Word's defaults.
    pub fn empty_document(&self, doc: u32, language: &str) -> io::Result<PathBuf> {
        let file = self.directory(doc)?.join("document.fodt");
        fs::write(&file, template(language))?;
        Ok(file)
    }

    /// A one-line document in the font `name`, and where its PDF goes.
    pub fn font_probe(&self, name: &str) -> io::Result<(PathBuf, PathBuf)> {
        let directory = self.root.join("probe");
        fs::create_dir_all(&directory)?;
        let name = name
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('"', "&quot;");
        let text = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"
    xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0"
    xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"
    xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0"
    office:version="1.3" office:mimetype="application/vnd.oasis.opendocument.text">
<office:font-face-decls><style:font-face style:name="probe" svg:font-family="{name}"/></office:font-face-decls>
<office:automatic-styles><style:style style:name="P" style:family="paragraph">
<style:text-properties style:font-name="probe"/></style:style></office:automatic-styles>
<office:body><office:text><text:p text:style-name="P">abc</text:p></office:text></office:body>
</office:document>
"#
        );
        let source = directory.join("probe.fodt");
        fs::write(&source, text)?;
        Ok((source, directory.join("probe.pdf")))
    }

    /// Where the helper extension writes its answers.
    pub fn query_file(&self) -> PathBuf {
        self.root.join("query.json")
    }

    /// Writes a PDF next to the document and puts it in place at `target`.
    pub fn export(&self, document: &lok::Document, doc: u32, target: &Path) -> Result<(), String> {
        let work = self
            .directory(doc)
            .map_err(|e| e.to_string())?
            .join("export.pdf");
        document
            .save_copy(&work, "pdf")
            .map_err(|e| e.to_string())?;
        replace(&work, target).map_err(|e| e.to_string())
    }

    /// Saves into the working directory, then replaces `target` with the result.
    pub fn save(&self, document: &lok::Document, doc: u32, target: &Path) -> Result<(), String> {
        let name = target.file_name().ok_or("no file name")?;
        let format = target.extension().and_then(|e| e.to_str()).unwrap_or("odt");
        let work = self.directory(doc).map_err(|e| e.to_string())?.join(name);
        document
            .save_as(&work, &format.to_lowercase())
            .map_err(|e| e.to_string())?;
        replace(&work, target).map_err(|e| e.to_string())
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn remove_stale(all: &Path) {
    for entry in fs::read_dir(all).into_iter().flatten().flatten() {
        let modified = entry.metadata().and_then(|m| m.modified());
        if modified.is_ok_and(|time| time.elapsed().is_ok_and(|age| age > STALE)) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// The file next to `target` that is written before it replaces `target`.
fn temporary(target: &Path) -> PathBuf {
    let mut name = std::ffi::OsString::from(".");
    name.push(target.file_name().unwrap_or_default());
    name.push(".libregui-tmp");
    target.with_file_name(name)
}

/// Replaces `target` with the content of `source`. A crash or a full disk
/// leaves the old `target` as it was.
fn replace(source: &Path, target: &Path) -> io::Result<()> {
    let temporary = temporary(target);
    let written = (|| {
        let mut out = fs::File::create(&temporary)?;
        io::copy(&mut fs::File::open(source)?, &mut out)?;
        out.sync_all()?;
        drop(out);
        fs::rename(&temporary, target)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

pub fn backup(document: &lok::Document, path: &Path) -> Result<(), String> {
    let temporary = temporary(path);
    document
        .save_copy(&temporary, "odt")
        .map_err(|e| e.to_string())?;
    fs::rename(&temporary, path).map_err(|e| e.to_string())
}

/// Page and text defaults of a new Word document. Carlito has the metrics of
/// Calibri and comes with LibreOffice.
fn template(language: &str) -> String {
    let mut parts = language.split(['-', '_']);
    let letters = |part: Option<&str>| {
        part.filter(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_alphabetic()))
            .map(str::to_owned)
    };
    let language = letters(parts.next()).unwrap_or_else(|| "en".into());
    let country = letters(parts.next()).unwrap_or_else(|| {
        let usual = if language == "de" { "DE" } else { "US" };
        usual.into()
    });
    // Headings and titles as in Word, each followed by normal text.
    let headings: String = [
        ("Heading_20_1", 1, "16pt", "#2f5496", "0.423cm", "0cm"),
        ("Heading_20_2", 2, "13pt", "#2f5496", "0.071cm", "0cm"),
        ("Heading_20_3", 3, "12pt", "#1f3763", "0.071cm", "0cm"),
        ("Title", 0, "28pt", "#000000", "0cm", "0cm"),
        ("Subtitle", 0, "11pt", "#5a5a5a", "0cm", "0.282cm"),
    ]
    .iter()
    .map(|&(name, level, size, color, above, below)| {
        let display = name.replace("_20_", " ");
        let outline = match level {
            0 => String::new(),
            level => format!(r#" style:default-outline-level="{level}""#),
        };
        format!(
            r#"<style:style style:name="{name}" style:display-name="{display}"
        style:family="paragraph" style:parent-style-name="Standard"
        style:next-style-name="Standard"{outline}>
      <style:paragraph-properties fo:margin-top="{above}" fo:margin-bottom="{below}"
          fo:keep-with-next="always"/>
      <style:text-properties style:font-name="Carlito" fo:font-family="Carlito"
          fo:font-size="{size}" fo:color="{color}" fo:font-weight="normal"/>
    </style:style>"#
        )
    })
    .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"
    xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0"
    xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"
    xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0"
    office:version="1.3" office:mimetype="application/vnd.oasis.opendocument.text">
  <office:styles>
    <style:default-style style:family="paragraph">
      <style:text-properties style:font-name="Carlito" fo:font-family="Carlito"
          fo:font-size="11pt" fo:language="{language}" fo:country="{country}"/>
    </style:default-style>
    <style:style style:name="Standard" style:family="paragraph" style:class="text">
      <style:paragraph-properties fo:margin-top="0cm" fo:margin-bottom="0.282cm"
          fo:line-height="108%"/>
    </style:style>
    {headings}
  </office:styles>
  <office:automatic-styles>
    <style:page-layout style:name="page">
      <style:page-layout-properties fo:page-width="21cm" fo:page-height="29.7cm"
          fo:margin-top="2.5cm" fo:margin-bottom="2cm"
          fo:margin-left="2.5cm" fo:margin-right="2.5cm"/>
    </style:page-layout>
  </office:automatic-styles>
  <office:master-styles>
    <style:master-page style:name="Standard" style:page-layout-name="page"/>
  </office:master-styles>
  <office:body><office:text><text:p text:style-name="Standard"/></office:text></office:body>
</office:document>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacing_keeps_the_old_file_on_failure() {
        let directory = std::env::temp_dir().join(format!("libregui-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let target = directory.join("target.txt");
        fs::write(&target, "old").unwrap();

        assert!(replace(&directory.join("missing"), &target).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), "old");

        let source = directory.join("source.txt");
        fs::write(&source, "new").unwrap();
        replace(&source, &target).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "new");
        assert!(!temporary(&target).exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_template_takes_only_plain_language_tags() {
        assert!(template("de-AT").contains(r#"fo:language="de" fo:country="AT""#));
        assert!(template("de").contains(r#"fo:country="DE""#));
        assert!(template("\"><x").contains(r#"fo:language="en" fo:country="US""#));
    }
}
