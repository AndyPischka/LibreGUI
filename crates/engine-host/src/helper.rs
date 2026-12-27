// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Our LibreOffice extension, installed into the engine's own profile. It does
//! what UNO commands cannot. See docs/adr/0003-helper-extension.md.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};

const FILES: [(&str, &str); 4] = [
    (
        "META-INF/manifest.xml",
        include_str!("../helper/META-INF/manifest.xml"),
    ),
    ("description.xml", include_str!("../helper/description.xml")),
    (
        "ProtocolHandler.xcu",
        include_str!("../helper/ProtocolHandler.xcu"),
    ),
    ("handler.py", include_str!("../helper/handler.py")),
];

/// Changes whenever a file of the extension does.
fn fingerprint() -> String {
    let mut hasher = DefaultHasher::new();
    FILES.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Installs the extension unless the profile has this version already. Must run
/// before LibreOffice uses the profile.
pub fn install(program: &Path, profile: &Path) -> io::Result<()> {
    let marker = profile.join("libregui-helper");
    if fs::read_to_string(&marker).is_ok_and(|v| v == fingerprint()) {
        return Ok(());
    }
    fs::create_dir_all(profile)?;
    let package = profile.join("libregui-helper.oxt");
    let mut zip = zip::ZipWriter::new(fs::File::create(&package)?);
    for (name, content) in FILES {
        zip.start_file(name, zip::write::SimpleFileOptions::default())?;
        zip.write_all(content.as_bytes())?;
    }
    zip.finish()?;

    let unopkg = if cfg!(windows) {
        program.join("unopkg.com")
    } else if cfg!(target_os = "macos") {
        program.join("../MacOS/unopkg")
    } else {
        program.join("unopkg")
    };
    let profile_url = url::Url::from_file_path(profile)
        .map_err(|()| io::Error::from(io::ErrorKind::InvalidInput))?;
    let status = Command::new(unopkg)
        .args(["add", "--force", "--suppress-license"])
        .arg(format!("-env:UserInstallation={profile_url}"))
        .arg(&package)
        // Stdout belongs to the protocol.
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()?;
    if !status.success() {
        return Err(io::Error::other(format!("unopkg failed: {status}")));
    }
    fs::write(marker, fingerprint())
}
