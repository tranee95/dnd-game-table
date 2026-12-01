#![windows_subsystem = "windows"]
#![forbid(unsafe_code)]

use rfd::{MessageDialog, MessageLevel};
use semver::Version;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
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

fn complete(path: &Path) -> bool {
    path.join("table-launcher.exe").is_file()
        && path.join("dnd-table.exe").is_file()
        && path.join("assets/packs/dndavid/pack.ron").is_file()
}

fn installed(versions: &Path) -> io::Result<Vec<(Version, PathBuf)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(versions)? {
        let entry = entry?;
        if let Some(version) = entry.file_name().to_str().and_then(stable)
            && complete(&entry.path())
        {
            found.push((version, entry.path()));
        }
    }
    found.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    Ok(found)
}

fn install(versions: &Path, version: &Version, archive: &mut File, digest: &str) -> Result<()> {
    archive.rewind()?;
    let mut sha = Sha256::new();
    io::copy(archive, &mut sha)?;
    if format!("sha256:{:x}", sha.finalize()) != digest {
        return Err("SHA-256 архива не совпадает с GitHub".into());
    }
    archive.rewind()?;
    let mut zip = zip::ZipArchive::new(archive)?;
    let stage = tempfile::tempdir_in(versions)?;
    let prefix = Path::new("versions").join(release_tag(version));
    let mut total = 0_u64;
    for i in 0..zip.len() {
        let mut item = zip.by_index(i)?;
        let path = item.enclosed_name().ok_or("Недопустимый путь в ZIP")?;
        let Ok(relative) = path.strip_prefix(&prefix) else {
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
    if !complete(stage.path()) {
        return Err("В архиве отсутствует игра или ресурсы".into());
    }
    let target = versions.join(release_tag(version));
    if target.exists() {
        if complete(&target) {
            return Ok(());
        }
        let backup = tempfile::tempdir_in(versions)?;
        fs::rename(&target, backup.path().join("incomplete"))?;
    }
    fs::rename(stage.path(), target)?;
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

fn update(versions: &Path) -> Result<()> {
    let mut options = OpenOptions::new();
    options.create(true).truncate(false).read(true).write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0);
    }
    let lock = options.open(versions.join(".update.lock"))?;
    #[cfg(not(windows))]
    lock.try_lock()?;
    let current = installed(versions)?
        .into_iter()
        .next()
        .ok_or("Нет установленной версии")?
        .0;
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
                release_tag(&current),
                release_tag(&version)
            ))
            .set_buttons(rfd::MessageButtons::YesNoCancel)
            .show()
            == rfd::MessageDialogResult::Yes
    };
    let Some(result) = install_if_approved(&current, &version, prompt, || {
        let asset = release
            .assets
            .iter()
            .find(|a| a.name == ARCHIVE && a.state == "uploaded" && (1..=LIMIT).contains(&a.size))
            .ok_or("Нет архива Windows")?;
        let digest = asset
            .digest
            .as_deref()
            .ok_or("Нет контрольной суммы релиза")?;
        let mut file = tempfile::tempfile_in(versions)?;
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
        install(versions, &version, &mut file, digest)
    }) else {
        return Ok(());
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
    result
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

fn launch() -> Result<()> {
    let exe = std::env::current_exe()?;
    let folder = exe.parent().ok_or("Нет папки установки")?;
    let payload_versions = folder.parent().filter(|p| {
        p.file_name().is_some_and(|n| n == "versions")
            && folder
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(stable)
                .is_some()
    });
    let versions = payload_versions.map_or_else(|| folder.join("versions"), Path::to_owned);
    if payload_versions.is_none()
        && let Some((_, latest)) = installed(&versions)?.first()
    {
        let helper = latest.join("table-launcher.exe");
        if helper.is_file() && Command::new(helper).current_dir(latest).spawn().is_ok() {
            return Ok(());
        }
    }
    if let Err(err) = update(&versions) {
        log(err.as_ref());
    }
    for (_, payload) in installed(&versions)? {
        match Command::new(payload.join("dnd-table.exe"))
            .current_dir(&payload)
            .spawn()
        {
            Ok(_) => return Ok(()),
            Err(err) => log(&err),
        }
    }
    Err("Не удалось запустить установленную игру".into())
}

fn main() -> ExitCode {
    match launch() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log(e.as_ref());
            notify(MessageLevel::Error, &e.to_string());
            ExitCode::FAILURE
        }
    }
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
    fn only_verified_complete_payload_is_published() -> Result<()> {
        let versions = tempfile::tempdir()?;
        let version = Version::new(8, 0, 0);
        let (mut file, digest) = package(&[
            "versions/8.0.0/dnd-table.exe",
            "versions/8.0.0/table-launcher.exe",
            "versions/8.0.0/assets/packs/dndavid/pack.ron",
        ])?;
        assert!(install(versions.path(), &version, &mut file, "incorrect").is_err());
        assert!(installed(versions.path())?.is_empty());
        install(versions.path(), &version, &mut file, &digest)?;
        assert_eq!(installed(versions.path())?[0].0, version);
        Ok(())
    }

    #[test]
    fn reset_tag_installs_and_ignores_older_launcher_generation() -> Result<()> {
        let versions = tempfile::tempdir()?;
        let old = versions.path().join("7.0.2");
        fs::create_dir_all(old.join("assets/packs/dndavid"))?;
        File::create(old.join("dnd-table.exe"))?;
        File::create(old.join("assets/packs/dndavid/pack.ron"))?;
        let tag = "7.0.0a";
        let (version, _) =
            parse_latest(br#"{"tag_name":"7.0.0a","draft":false,"prerelease":false,"assets":[]}"#)?;
        assert_eq!(release_tag(&version), tag);
        let (mut file, hash) = package(&[
            "versions/7.0.0a/dnd-table.exe",
            "versions/7.0.0a/table-launcher.exe",
            "versions/7.0.0a/assets/packs/dndavid/pack.ron",
        ])?;
        install(versions.path(), &version, &mut file, &hash)?;
        assert_eq!(
            installed(versions.path())?,
            vec![(version, versions.path().join(tag))]
        );
        Ok(())
    }

    #[test]
    fn incomplete_payload_is_discarded() -> Result<()> {
        let versions = tempfile::tempdir()?;
        let (mut file, digest) = package(&["versions/8.0.0/dnd-table.exe"])?;
        assert!(install(versions.path(), &Version::new(8, 0, 0), &mut file, &digest).is_err());
        assert_eq!(fs::read_dir(versions.path())?.count(), 0);
        Ok(())
    }
}
