//! Windows entry point for the portable release. The Bevy executable lives in versions/.
#![windows_subsystem = "windows"]
#![forbid(unsafe_code)]

use std::io;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn launch() -> io::Result<()> {
    let executable = std::env::current_exe()?;
    let root = executable
        .parent()
        .ok_or_else(|| io::Error::other("missing installation directory"))?;

    if let Some(system_root) = std::env::var_os("SystemRoot") {
        let powershell = PathBuf::from(system_root)
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe");
        let status = Command::new(powershell)
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-EncodedCommand",
                env!("DND_UPDATE_COMMAND"),
            ])
            .env("DND_INSTALL_ROOT", root)
            .current_dir(root)
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        if status.is_ok_and(|status| status.success()) {
            return Ok(());
        }
    }

    let bundled = root.join("versions").join(env!("DND_BUNDLED_VERSION"));
    Command::new(bundled.join("dnd-table.exe"))
        .current_dir(bundled)
        .spawn()?;
    Ok(())
}

fn main() -> ExitCode {
    if launch().is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
