use rfd::{MessageDialog, MessageLevel};
use semver::Version;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const ARCHIVE: &str = "dnd-table-windows-x64.zip";
const LIMIT: u64 = 256 * 1024 * 1024;

fn stable(name: &str) -> Option<Version> {
    if name == "7.0.0a" {
        return Version::parse("7.0.0-alpha.1").ok();
    }
    Version::parse(name)
        .ok()
        .filter(|v| v.pre.is_empty() && v.build.is_empty())
}

fn release_tag(version: &Version) -> String {
    if version.to_string() == "7.0.0-alpha.1" {
        "7.0.0a".into()
    } else {
        version.to_string()
    }
}

fn has_assets(dir: &Path) -> bool {
    dir.join("assets/packs/dndavid/pack.ron").is_file()
}

fn install(
    resources: &Path,
    version: &Version,
    archive: &mut File,
    digest: &str,
    replace: impl FnOnce(&Path) -> io::Result<()>,
) -> Result<()> {
    archive.rewind()?;
    let mut sha = Sha256::new();
    io::copy(archive, &mut sha)?;
    if format!("sha256:{:x}", sha.finalize()) != digest {
        return Err("SHA-256 архива не совпадает с GitHub".into());
    }
    archive.rewind()?;
    let mut zip = zip::ZipArchive::new(archive)?;
    let stage = tempfile::tempdir_in(resources)?;
    let prefix = Path::new("resources").join(release_tag(version));
    let mut total = 0_u64;
    for i in 0..zip.len() {
        let mut item = zip.by_index(i)?;
        let path = item.enclosed_name().ok_or("Недопустимый путь в ZIP")?;
        let relative = if path == Path::new("dnd-table.exe") {
            Path::new("dnd-table.exe")
        } else if let Ok(asset) = path.strip_prefix(&prefix) {
            if !asset.starts_with("assets") {
                continue;
            }
            asset
        } else {
            continue;
        };
        if relative.as_os_str().is_empty() || item.is_dir() {
            continue;
        }
        if !relative
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
        {
            return Err("Недопустимый путь внутри пакета".into());
        }
        total = total
            .checked_add(item.size())
            .ok_or("Некорректный размер ZIP")?;
        if total > 2 * 1024 * 1024 * 1024 || item.is_symlink() {
            return Err("Недопустимое содержимое ZIP".into());
        }
        let dest = stage.path().join(relative);
        fs::create_dir_all(dest.parent().ok_or("Нет родительской папки")?)?;
        let size = item.size();
        if io::copy(
            &mut item.by_ref().take(size + 1),
            &mut File::create_new(dest)?,
        )? != size
        {
            return Err("Некорректный размер файла".into());
        }
    }
    let binary = stage.path().join("dnd-table.exe");
    if !binary.is_file() || !has_assets(stage.path()) {
        return Err("В архиве отсутствует игра или ресурсы".into());
    }
    // Publish immutable resources first. Until the executable switches, the running
    // version continues to read its own directory, even if replacement fails.
    let target = resources.join(release_tag(version));
    if !has_assets(&target) {
        let previous = tempfile::tempdir_in(resources)?;
        let saved = previous.path().join("incomplete");
        if target.exists() {
            fs::rename(&target, &saved)?;
        }
        let prepared = stage.path().join("payload");
        fs::create_dir(&prepared)?;
        fs::rename(stage.path().join("assets"), prepared.join("assets"))?;
        if let Err(error) = fs::rename(prepared, &target) {
            if saved.exists() {
                fs::rename(saved, &target)?;
            }
            return Err(error.into());
        }
    }
    replace(&binary)?;
    // The executable has switched. A marker failure must not prevent its restart.
    if let Err(error) = record_active_version(resources, version) {
        log(&error);
    }
    Ok(())
}
fn record_active_version(resources: &Path, version: &Version) -> io::Result<()> {
    let mut marker = tempfile::NamedTempFile::new_in(resources)?;
    marker.write_all(release_tag(version).as_bytes())?;
    marker.persist(resources.join(".active-version"))?;
    Ok(())
}

#[derive(serde::Deserialize)]
struct GithubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<GithubAsset>,
}

#[derive(serde::Deserialize)]
struct GithubAsset {
    name: String,
    state: String,
    size: u64,
    digest: Option<String>,
}

fn parse_latest(bytes: &[u8]) -> Result<(Version, GithubRelease)> {
    let release: GithubRelease = serde_json::from_slice(bytes)?;
    if release.draft || release.prerelease {
        return Err("GitHub вернул предварительный релиз".into());
    }
    let version = stable(&release.tag_name).ok_or("Некорректная версия релиза")?;
    Ok((version, release))
}

fn install_if_approved(
    current: &Version,
    candidate: &Version,
    confirm: impl FnOnce() -> bool,
    install: impl FnOnce() -> Result<()>,
) -> Option<Result<()>> {
    (candidate > current && confirm()).then(install)
}

fn replace_with_backup(exe: &Path, replace: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    let dir = exe
        .parent()
        .ok_or_else(|| io::Error::other("Missing installation directory"))?;
    let backup = tempfile::tempdir_in(dir)?;
    let saved = backup.path().join("previous");
    if fs::hard_link(exe, &saved).is_err() {
        fs::copy(exe, &saved)?;
    }
    if let Err(error) = replace() {
        if !exe.exists()
            && let Err(restore) = fs::rename(&saved, exe)
        {
            let retained = backup.keep();
            return Err(io::Error::other(format!(
                "{error}. Recovery failed: {restore}. Backup: {}",
                retained.display()
            )));
        }
        return Err(error);
    }
    Ok(())
}

fn update(resources: &Path, current: &Version) -> Result<bool> {
    let mut options = OpenOptions::new();
    options.create(true).truncate(false).read(true).write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
    }
    let lock = options.open(resources.join(".update.lock"))?;
    #[cfg(not(windows))]
    lock.try_lock()?;
    let mut body = Vec::new();
    self_update::Download::from_url(
        "https://api.github.com/repos/tranee95/dnd-game-table/releases/latest",
    )
    .request_header(self_update::http::header::USER_AGENT, "DnD-Table-Launcher")
    .request_header(
        self_update::http::header::ACCEPT,
        "application/vnd.github+json",
    )
    .timeout(Duration::from_secs(6))
    .max_download_size(1024 * 1024)
    .download_to(&mut body)?;
    let (version, release) = parse_latest(&body)?;
    let prompt = || {
        MessageDialog::new()
            .set_title("D&D Game Table")
            .set_description(format!(
                "Установлена версия {}. Обновиться до версии {}?",
                release_tag(current),
                release_tag(&version)
            ))
            .set_buttons(rfd::MessageButtons::YesNoCancel)
            .show()
            == rfd::MessageDialogResult::Yes
    };
    let Some(result) = install_if_approved(current, &version, prompt, || {
        let asset = release
            .assets
            .iter()
            .find(|a| a.name == ARCHIVE && a.state == "uploaded" && (1..=LIMIT).contains(&a.size))
            .ok_or("Нет архива Windows")?;
        let digest = asset
            .digest
            .as_deref()
            .ok_or("Нет контрольной суммы релиза")?;
        let mut file = tempfile::tempfile_in(resources)?;
        self_update::Download::from_url(format!(
            "https://github.com/tranee95/dnd-game-table/releases/download/{}/{ARCHIVE}",
            release.tag_name
        ))
        .request_header(
            self_update::http::header::ACCEPT,
            "application/octet-stream",
        )
        .max_download_size(asset.size)
        .timeout(Duration::from_secs(90))
        .download_to(&mut file)?;
        if file.metadata()?.len() != asset.size {
            return Err("Размер загрузки не совпадает с GitHub".into());
        }
        install(resources, &version, &mut file, digest, |exe| {
            replace_with_backup(&std::env::current_exe()?, || {
                self_replace::self_replace(exe)
            })
        })
    }) else {
        return Ok(false);
    };
    let version = release_tag(&version);
    drop(lock);
    match &result {
        Ok(()) => notify(
            MessageLevel::Info,
            &format!("Установлена версия {version}. Нажмите OK для запуска."),
        ),
        Err(e) => notify(
            MessageLevel::Warning,
            &format!("Не удалось установить {version}. Будет запущена установленная игра.\n{e}"),
        ),
    }
    result.map(|()| true)
}

fn notify(level: MessageLevel, message: &str) {
    MessageDialog::new()
        .set_title("D&D Game Table")
        .set_level(level)
        .set_description(message)
        .show();
}

fn log(error: &dyn Error) {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let dir = PathBuf::from(local).join("DnD Table/logs");
        if fs::create_dir_all(&dir).is_ok()
            && let Ok(mut file) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("updater.log"))
        {
            let _ = writeln!(file, "{:?} {error}", std::time::SystemTime::now());
        }
    }
}

/// Returns true once the updated game has started in a new process.
pub(super) fn before_start() -> bool {
    let result = (|| -> Result<bool> {
        let exe = std::env::current_exe()?;
        let root = exe.parent().ok_or("Нет папки установки")?;
        let resources = root.join("resources");
        let tag = env!("DND_RELEASE_TAG");
        if !has_assets(&resources.join(tag))
            || std::env::args_os().any(|arg| arg == "--just-updated")
        {
            return Ok(false);
        }
        let version = stable(tag).ok_or("Некорректная версия игры")?;
        if !update(&resources, &version)? {
            return Ok(false);
        }
        Command::new(&exe)
            .arg("--just-updated")
            .current_dir(root)
            .spawn()?;
        Ok(true)
    })();
    result.unwrap_or_else(|err| {
        log(err.as_ref());
        false
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    #[test]
    fn downloading_requires_a_newer_version_and_consent() {
        let old = Version::new(7, 0, 0);
        let new = Version::new(7, 0, 1);
        assert!(
            install_if_approved(&old, &new, || false, || panic!("download after refusal"))
                .is_none()
        );
        assert!(
            install_if_approved(
                &new,
                &new,
                || panic!("unexpected prompt"),
                || panic!("unexpected download")
            )
            .is_none()
        );
        assert!(matches!(
            install_if_approved(&old, &new, || true, || Ok(())),
            Some(Ok(()))
        ));
    }

    fn package(names: &[&str]) -> Result<(File, String)> {
        let mut archive = zip::ZipWriter::new(tempfile::tempfile()?);
        for name in names {
            archive.start_file(*name, SimpleFileOptions::default())?;
            archive.write_all(b"payload")?;
        }
        let mut file = archive.finish()?;
        file.rewind()?;
        let mut hash = Sha256::new();
        io::copy(&mut file, &mut hash)?;
        Ok((file, format!("sha256:{:x}", hash.finalize())))
    }

    #[test]
    fn only_verified_payload_replaces_the_running_binary() -> Result<()> {
        let resources = tempfile::tempdir()?;
        let (version, _) =
            parse_latest(br#"{"tag_name":"7.0.0a","draft":false,"prerelease":false,"assets":[]}"#)?;
        let (mut file, hash) = package(&[
            "dnd-table.exe",
            "resources/7.0.0a/assets/packs/dndavid/pack.ron",
        ])?;
        assert!(
            install(
                resources.path(),
                &version,
                &mut file,
                "incorrect",
                |_| panic!("unverified")
            )
            .is_err()
        );
        install(resources.path(), &version, &mut file, &hash, |exe| {
            assert!(has_assets(&resources.path().join("7.0.0a")));
            assert_eq!(fs::read(exe)?, b"payload");
            Ok(())
        })?;
        assert!(!resources.path().join("7.0.0a/dnd-table.exe").exists());
        Ok(())
    }
    #[test]
    fn failed_replacement_restores_the_launch_path() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let game = dir.path().join("dnd-table.exe");
        fs::write(&game, b"old")?;
        let result = replace_with_backup(&game, || {
            fs::remove_file(&game)?;
            Err(io::Error::other("replacement failed"))
        });
        assert!(result.is_err());
        assert_eq!(fs::read(game)?, b"old");
        Ok(())
    }

    #[test]
    fn incomplete_package_never_replaces_the_game() -> Result<()> {
        let resources = tempfile::tempdir()?;
        let (mut file, hash) = package(&["dnd-table.exe"])?;
        assert!(
            install(
                resources.path(),
                &Version::new(8, 0, 0),
                &mut file,
                &hash,
                |_| panic!("incomplete")
            )
            .is_err()
        );
        Ok(())
    }
}
