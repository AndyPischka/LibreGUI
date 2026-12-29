// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Our LibreOffice extension, installed into the engine's own profile. It does
//! what UNO commands cannot. See docs/adr/0003-helper-extension.md.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};

const FILES: [(&str, &str); 13] = [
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
    (
        "pythonpath/libregui_slides.py",
        include_str!("../helper/pythonpath/libregui_slides.py"),
    ),
    (
        "pythonpath/libregui_sidebar.py",
        include_str!("../helper/pythonpath/libregui_sidebar.py"),
    ),
    (
        "pythonpath/libregui_styles.py",
        include_str!("../helper/pythonpath/libregui_styles.py"),
    ),
    (
        "pythonpath/libregui_gallery.py",
        include_str!("../helper/pythonpath/libregui_gallery.py"),
    ),
    (
        "pythonpath/libregui_masters.py",
        include_str!("../helper/pythonpath/libregui_masters.py"),
    ),
    (
        "pythonpath/libregui_navigator.py",
        include_str!("../helper/pythonpath/libregui_navigator.py"),
    ),
    (
        "pythonpath/libregui_dialogs.py",
        include_str!("../helper/pythonpath/libregui_dialogs.py"),
    ),
    (
        "pythonpath/libregui_extensions.py",
        include_str!("../helper/pythonpath/libregui_extensions.py"),
    ),
    (
        "pythonpath/libregui_calc.py",
        include_str!("../helper/pythonpath/libregui_calc.py"),
    ),
];

/// Changes whenever a file of the extension does.
fn fingerprint() -> String {
    let mut hasher = DefaultHasher::new();
    FILES.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Builds `unopkg` for this program and profile, without a console window.
pub(crate) fn unopkg(program: &Path, profile: &Path, args: &[&str]) -> io::Result<Command> {
    let executable = if cfg!(windows) {
        program.join("unopkg.com")
    } else if cfg!(target_os = "macos") {
        program.join("../MacOS/unopkg")
    } else {
        program.join("unopkg")
    };
    let profile_url = url::Url::from_file_path(profile)
        .map_err(|()| io::Error::from(io::ErrorKind::InvalidInput))?;
    let mut command = Command::new(executable);
    // The window program has no console, so Windows would open one for
    // unopkg, which is a console program.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
        .args(args)
        .arg(format!("-env:UserInstallation={profile_url}"))
        // The engine's standard descriptors belong to the protocol.
        .stdin(Stdio::null());
    Ok(command)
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

    let mut command = unopkg(program, profile, &["add", "--force", "--suppress-license"])?;
    let status = command
        .arg(&package)
        // Stdout belongs to the protocol.
        .stdout(Stdio::null())
        .status()?;
    if !status.success() {
        return Err(io::Error::other(format!("unopkg failed: {status}")));
    }
    fs::write(marker, fingerprint())
}
