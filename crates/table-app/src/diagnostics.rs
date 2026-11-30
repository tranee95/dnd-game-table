//! Persistent diagnostics for the Windows release, which runs without a console.

use std::backtrace::Backtrace;
use std::fs::{File, OpenOptions, create_dir_all, rename};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use bevy::log::{BoxedLayer, tracing_subscriber};
use bevy::prelude::*;
use bevy::render::error_handler::{RenderError, RenderErrorHandler, RenderErrorPolicy};

pub(crate) fn render_error(
    error: &RenderError,
    main: &mut World,
    render: &mut World,
) -> RenderErrorPolicy {
    if let Some(source) = &error.source {
        error!(kind = ?error.ty, ?source, "Render backend error source");
    }
    (RenderErrorHandler::default().0)(error, main, render)
}

/// Keep the current and previous launch together, including panics before rendering starts.
pub(crate) fn file_layer(_: &mut App) -> Option<BoxedLayer> {
    let root = std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    let directory = root.join("DnD Table").join("logs");
    let current = directory.join("latest.log");
    let mut file = match open_log(&directory, &current) {
        Ok(file) => file,
        Err(error) => {
            eprintln!("Could not open the diagnostics log: {error}");
            return None;
        }
    };
    let _ = writeln!(file, "Starting DnD Table {}", env!("CARGO_PKG_VERSION"));
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        if let Ok(mut file) = OpenOptions::new().append(true).open(&current) {
            let _ = writeln!(
                file,
                "PANIC on {:?}: {panic}\n{}",
                std::thread::current().name(),
                Backtrace::force_capture(),
            );
        }
        previous_hook(panic);
    }));
    Some(Box::new(
        tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_writer(Mutex::new(file)),
    ))
}

fn open_log(directory: &Path, current: &Path) -> io::Result<File> {
    create_dir_all(directory)?;
    if current.exists() {
        rename(current, directory.join("previous.log"))?;
    }
    OpenOptions::new().create(true).append(true).open(current)
}

pub(crate) fn started() {
    info!(
        version = env!("CARGO_PKG_VERSION"),
        os = std::env::consts::OS,
        "DnD Table started"
    );
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_log_keeps_the_previous_launch_and_appends_messages() {
        let parent = tempfile::tempdir().unwrap();
        let directory = parent.path().join("logs");
        let latest = directory.join("latest.log");
        for event in ["first launch", "second launch", "third launch"] {
            writeln!(open_log(&directory, &latest).unwrap(), "{event}").unwrap();
        }
        writeln!(
            OpenOptions::new().append(true).open(&latest).unwrap(),
            "map edit completed"
        )
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(latest).unwrap(),
            "third launch\nmap edit completed\n"
        );
        assert_eq!(
            std::fs::read_to_string(directory.join("previous.log")).unwrap(),
            "second launch\n"
        );
    }
}
