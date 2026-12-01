//! Self-contained Windows installer for the portable release.
#![windows_subsystem = "windows"]
#![forbid(unsafe_code)]

use std::fs::{File, remove_file};
use std::io::{self, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{self, Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const PACKAGE: &[u8] = include_bytes!(env!("DND_SETUP_ARCHIVE"));

fn install() -> io::Result<()> {
    let system_root = std::env::var_os("SystemRoot")
        .ok_or_else(|| io::Error::other("missing Windows system directory"))?;
    let powershell = PathBuf::from(system_root)
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let archive = std::env::temp_dir().join(format!("dnd-setup-{}-{timestamp}.zip", process::id()));
    let file = File::create_new(&archive)?;
    let result = (|| {
        let mut file = file;
        file.write_all(PACKAGE)?;
        drop(file);
        let status = Command::new(powershell)
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-STA",
                "-EncodedCommand",
                env!("DND_SETUP_COMMAND"),
            ])
            .env("DND_SETUP_PACKAGE", &archive)
            .env("DND_SETUP_VERSION", env!("DND_BUNDLED_VERSION"))
            .creation_flags(CREATE_NO_WINDOW)
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other("Windows setup failed"))
        }
    })();
    let _ = remove_file(archive);
    result
}

fn main() -> ExitCode {
    if install().is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
