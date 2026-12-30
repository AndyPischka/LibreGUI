// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Files the engine reads and writes. LibreOffice keeps its file locked, so it
//! works on a copy and saving replaces the user's file in one step.

#[cfg(not(target_os = "macos"))]
use std::ffi::OsStr;
use std::fs;
use std::io;
#[cfg(not(target_os = "macos"))]
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// The directory for this program's per-user data.
pub fn app_dir() -> PathBuf {
    // Tests keep profiles and extensions apart from the user's.
    if let Some(dir) = std::env::var_os("LIBREGUI_DATA") {
        return dir.into();
    }
    let var = |name| std::env::var_os(name).map(PathBuf::from);
    let home = |rest| var("HOME").map(|home| home.join(rest));
    let dir = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        home("Library/Application Support")
    } else {
        var("XDG_DATA_HOME").or_else(|| home(".local/share"))
    };
    dir.unwrap_or_else(std::env::temp_dir).join("LibreGUI")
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
                let directory = all.join(number.to_string());
                prepare(&directory)?;
                return Ok(Self {
                    directory,
                    _lock: lock,
                });
            }
        }
        unreachable!("the range does not end")
    }
}

/// Settings every profile needs before LibreOffice uses it for the first time.
///
/// - `scalc/26100` is Calc's formula bar. LibreOffice stops for good while it
///   builds the bar, because its windows belong to another thread. We draw our
///   own, so it is never needed.
/// - Without OpenCL LibreOffice does not load the graphics driver.
const SETTINGS: [&str; 2] = [
    r#"<item oor:path="/org.openoffice.Office.Views/Windows"><node oor:name="scalc/26100" oor:op="replace"><prop oor:name="Visible" oor:op="fuse"><value>false</value></prop><node oor:name="UserData"><prop oor:name="Data" oor:op="fuse" oor:type="xs:string"><value>V2,H,0</value></prop></node><prop oor:name="WindowState" oor:op="fuse"><value/></prop></node></item>"#,
    r#"<item oor:path="/org.openoffice.Office.Common/Misc"><prop oor:name="UseOpenCL" oor:op="fuse"><value>false</value></prop></item>"#,
];

/// Writes [`SETTINGS`] into a profile that lacks them.
fn prepare(profile: &Path) -> io::Result<()> {
    const END: &str = "</oor:items>";
    let file = profile.join("user").join("registrymodifications.xcu");
    let old = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<oor:items xmlns:oor="http://openoffice.org/2001/registry" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
{END}
"#
        ),
        Err(e) => return Err(e),
    };
    // LibreOffice writes the file anew and keeps what is in it.
    if old.contains("scalc/26100") {
        return Ok(());
    }
    let new = old.replace(END, &format!("{}\n{END}", SETTINGS.join("\n")));
    fs::create_dir_all(profile.join("user"))?;
    fs::write(file, new)
}

/// Working copies older than this were left behind by a crash.
const STALE: Duration = Duration::from_secs(7 * 24 * 3600);

/// The working copies of this process, removed when it ends normally.
pub struct WorkDir {
    root: PathBuf,
}

static NEXT_QUERY: AtomicU64 = AtomicU64::new(0);

/// Installed presentation templates, as exact file names rather than paths.
pub fn presentation_designs() -> io::Result<Vec<String>> {
    #[cfg(target_os = "macos")]
    {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
    #[cfg(not(target_os = "macos"))]
    {
        design_names(&design_directory(&crate::program_dir()))
    }
}

/// A decoded design preview, ready for an egui texture.
pub struct DesignThumbnail {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Optional preview from an installed OTP, read only after `design_file` has
/// validated the exact enumerated template name.
pub fn presentation_design_thumbnail(requested: &str) -> io::Result<Option<DesignThumbnail>> {
    #[cfg(target_os = "macos")]
    {
        let _ = requested;
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let path = design_file(&design_directory(&crate::program_dir()), requested)?;
        let mut archive = zip::ZipArchive::new(fs::File::open(path)?)?;
        match archive.by_name("Thumbnails/thumbnail.png") {
            Ok(mut file) => {
                const MAX_PREVIEW: u64 = 16 * 1024 * 1024;
                if file.size() > MAX_PREVIEW {
                    return Err(io::Error::from(io::ErrorKind::InvalidData));
                }
                let mut bytes = Vec::new();
                file.read_to_end(&mut bytes)?;
                let (width, height, pixels) =
                    crate::slides::decode_png(&bytes).map_err(|error| {
                        io::Error::new(io::ErrorKind::InvalidData, error.to_string())
                    })?;
                Ok(Some(DesignThumbnail {
                    width,
                    height,
                    pixels,
                }))
            }
            Err(zip::result::ZipError::FileNotFound) => Ok(None),
            Err(error) => Err(io::Error::new(io::ErrorKind::InvalidData, error)),
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn design_directory(program: &Path) -> PathBuf {
    program
        .parent()
        .unwrap_or(program)
        .join("share/template/common/presnt")
}

#[cfg(not(target_os = "macos"))]
fn design_names(directory: &Path) -> io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() || entry.path().extension() != Some(OsStr::new("otp")) {
            continue;
        }
        if let Ok(name) = entry.file_name().into_string() {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

#[cfg(not(target_os = "macos"))]
fn design_file(directory: &Path, requested: &str) -> io::Result<PathBuf> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidInput);
    if requested.is_empty() || Path::new(requested).file_name() != Some(OsStr::new(requested)) {
        return Err(invalid());
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_name() == OsStr::new(requested)
            && entry.file_type()?.is_file()
            && entry.path().extension() == Some(OsStr::new("otp"))
        {
            // Use the enumerated path, never `directory.join(requested)`.
            return Ok(entry.path());
        }
    }
    Err(invalid())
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

    /// Copies an allowed installed design; the installed file is never opened.
    pub fn presentation_design(&self, doc: u32, requested: &str) -> io::Result<PathBuf> {
        #[cfg(target_os = "macos")]
        {
            let _ = (doc, requested);
            Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "the presentation template directory is not known on macOS",
            ))
        }
        #[cfg(not(target_os = "macos"))]
        {
            let source = design_file(&design_directory(&crate::program_dir()), requested)?;
            let copy = self.directory(doc)?.join("presentation.otp");
            io::copy(&mut fs::File::open(source)?, &mut fs::File::create(&copy)?)?;
            Ok(copy)
        }
    }

    /// A blank A4 document with Word's defaults.
    pub fn empty_document(&self, doc: u32, language: &str) -> io::Result<PathBuf> {
        let file = self.directory(doc)?.join("document.fodt");
        fs::write(&file, template(language))?;
        Ok(file)
    }

    /// An empty title slide, 33.867 x 19.05 cm as in PowerPoint.
    pub fn empty_presentation(&self, doc: u32, language: &str) -> io::Result<PathBuf> {
        let file = self.directory(doc)?.join("presentation.fodp");
        let (language, country) = codes(language);
        let text = include_str!("../templates/blank.fodp").replace(
            r#"fo:language="de" fo:country="DE""#,
            &format!(r#"fo:language="{language}" fo:country="{country}""#),
        );
        fs::write(&file, text)?;
        Ok(file)
    }

    /// A spreadsheet with one empty sheet and Excel's defaults.
    pub fn empty_sheet(&self, doc: u32, language: &str, sheet: &str) -> io::Result<PathBuf> {
        let file = self.directory(doc)?.join("document.fods");
        fs::write(&file, sheet_template(language, sheet))?;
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

    /// A new answer file for every question, so a late answer cannot be
    /// mistaken for the next question's reply.
    pub fn query_file(&self) -> PathBuf {
        let id = NEXT_QUERY.fetch_add(1, Ordering::Relaxed);
        self.root.join(format!("query-{id}.json"))
    }

    /// A private working file for one document.
    pub fn file(&self, doc: u32, name: &str) -> io::Result<PathBuf> {
        Ok(self.directory(doc)?.join(name))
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
        let format = target.extension().and_then(|e| e.to_str());
        let format = format.unwrap_or(own_format(document));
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

/// OpenDocument for this kind of document.
fn own_format(document: &lok::Document) -> &'static str {
    match document.is_spreadsheet() {
        true => "ods",
        false => "odt",
    }
}

pub fn backup(document: &lok::Document, path: &Path) -> Result<(), String> {
    let format = path.extension().and_then(|e| e.to_str()).unwrap_or("odt");
    let temporary = temporary(path);
    document
        .save_copy(&temporary, format)
        .map_err(|e| e.to_string())?;
    fs::rename(&temporary, path).map_err(|e| e.to_string())
}

/// Language and country of a tag such as "de-AT"; never anything but letters.
fn codes(language: &str) -> (String, String) {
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
    (language, country)
}

/// Calibri 11 as in Excel, by the font with its metrics. Columns are 64 pixels
/// and rows 20 pixels large.
fn sheet_template(language: &str, sheet: &str) -> String {
    let (language, country) = codes(language);
    let sheet = sheet
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"
    xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0"
    xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0"
    xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0"
    office:version="1.3" office:mimetype="application/vnd.oasis.opendocument.spreadsheet">
  <office:styles>
    <style:default-style style:family="table-cell">
      <style:text-properties style:font-name="Carlito" fo:font-family="Carlito"
          fo:font-size="11pt" fo:language="{language}" fo:country="{country}"/>
    </style:default-style>
    <style:style style:name="Default" style:family="table-cell"/>
  </office:styles>
  <office:automatic-styles>
    <style:style style:name="co" style:family="table-column">
      <style:table-column-properties style:column-width="1.693cm"/>
    </style:style>
    <style:style style:name="ro" style:family="table-row">
      <style:table-row-properties style:row-height="0.529cm" style:use-optimal-row-height="true"/>
    </style:style>
  </office:automatic-styles>
  <office:body><office:spreadsheet>
    <table:table table:name="{sheet}">
      <table:table-column table:style-name="co" table:number-columns-repeated="16384"
          table:default-cell-style-name="Default"/>
      <table:table-row table:style-name="ro" table:number-rows-repeated="1048576">
        <table:table-cell table:number-columns-repeated="16384"/>
      </table:table-row>
    </table:table>
  </office:spreadsheet></office:body>
</office:document>
"#
    )
}

/// Page and text defaults of a new Word document. Carlito has the metrics of
/// Calibri and comes with LibreOffice.
fn template(language: &str) -> String {
    let (language, country) = codes(language);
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
    fn settings_are_added_once_and_keep_the_others() {
        let profile = std::env::temp_dir().join(format!("libregui-p{}", std::process::id()));
        let file = profile.join("user/registrymodifications.xcu");
        prepare(&profile).unwrap();
        let first = fs::read_to_string(&file).unwrap();
        assert_eq!(first.matches("scalc/26100").count(), 1);
        prepare(&profile).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), first);

        fs::write(&file, "<oor:items>\n<item>own</item>\n</oor:items>").unwrap();
        prepare(&profile).unwrap();
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains("own") && text.contains("UseOpenCL"));
        assert!(text.ends_with("</oor:items>"));
        fs::remove_dir_all(profile).unwrap();
    }

    #[test]
    fn a_sheet_name_cannot_break_the_template() {
        let text = sheet_template("de-DE", "a<b\"&");
        assert!(text.contains(r#"table:name="a&lt;b&quot;&amp;""#));
        assert!(text.contains(r#"fo:country="DE""#));
    }

    #[test]
    fn the_template_takes_only_plain_language_tags() {
        assert!(template("de-AT").contains(r#"fo:language="de" fo:country="AT""#));
        assert!(template("de").contains(r#"fo:country="DE""#));
        assert!(template("\"><x").contains(r#"fo:language="en" fo:country="US""#));
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn designs_are_an_exact_file_allowlist() -> io::Result<()> {
        let directory =
            std::env::temp_dir().join(format!("libregui-design-allowlist-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory)?;
        fs::write(directory.join("Beehive.otp"), "template")?;
        fs::write(directory.join("notes.txt"), "not a design")?;
        fs::create_dir(directory.join("Directory.otp"))?;

        assert_eq!(design_names(&directory)?, ["Beehive.otp"]);
        assert!(design_file(&directory, "Beehive.otp")?.ends_with("Beehive.otp"));
        let absolute = directory.join("Beehive.otp").to_string_lossy().into_owned();
        for invalid in [
            "../Beehive.otp",
            "..\\Beehive.otp",
            absolute.as_str(),
            "beehive.otp",
            "missing.otp",
            "notes.txt",
            "Directory.otp",
        ] {
            assert!(
                design_file(&directory, invalid).is_err(),
                "accepted {invalid}"
            );
        }
        fs::remove_dir_all(directory)?;
        Ok(())
    }
}
