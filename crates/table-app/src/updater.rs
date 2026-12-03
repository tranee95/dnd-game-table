use bevy::prelude::*;
use semver::Version;
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const ARCHIVE: &str = "dnd-table-windows-x64.zip";
const LIMIT: u64 = 256 * 1024 * 1024;

fn stable(name: &str) -> Option<Version> {
    let base = name.strip_suffix('a').unwrap_or(name);
    let mut version = Version::parse(base).ok()?;
    if !version.pre.is_empty() || !version.build.is_empty() {
        return None;
    }
    if base != name {
        version.pre = semver::Prerelease::new("alpha.1").ok()?;
    }
    Some(version)
}

fn release_tag(version: &Version) -> String {
    if version.pre.as_str() == "alpha.1" {
        format!("{}.{}.{}a", version.major, version.minor, version.patch)
    } else {
        version.to_string()
    }
}

fn has_assets(dir: &Path) -> bool {
    dir.join("assets/packs/dndavid/pack.ron").is_file()
}

fn prepare(
    resources: &Path,
    version: &Version,
    archive: &mut File,
    digest: &str,
) -> Result<tempfile::TempDir> {
    archive.rewind()?;
    let mut sha = Sha256::new();
    io::copy(archive, &mut sha)?;
    if format!("sha256:{:x}", sha.finalize()) != digest {
        return Err(crate::tr!(
            "SHA-256 архива не совпадает с GitHub",
            "Archive SHA-256 does not match GitHub"
        )
        .into());
    }
    archive.rewind()?;
    let mut zip = zip::ZipArchive::new(archive)?;
    let stage = tempfile::tempdir_in(resources)?;
    let prefix = Path::new("resources").join(release_tag(version));
    let mut total = 0_u64;
    for i in 0..zip.len() {
        let mut item = zip.by_index(i)?;
        let path = item
            .enclosed_name()
            .ok_or(crate::tr!("Недопустимый путь в ZIP", "Invalid path in ZIP"))?;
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
            return Err(crate::tr!(
                "Недопустимый путь внутри пакета",
                "Invalid path inside package"
            )
            .into());
        }
        total = total
            .checked_add(item.size())
            .ok_or(crate::tr!("Некорректный размер ZIP", "Invalid ZIP size"))?;
        if total > 2 * 1024 * 1024 * 1024 || item.is_symlink() {
            return Err(crate::tr!("Недопустимое содержимое ZIP", "Invalid ZIP contents").into());
        }
        let dest = stage.path().join(relative);
        fs::create_dir_all(dest.parent().ok_or(crate::tr!(
            "Нет родительской папки",
            "Missing parent folder"
        ))?)?;
        let size = item.size();
        if io::copy(
            &mut item.by_ref().take(size + 1),
            &mut File::create_new(dest)?,
        )? != size
        {
            return Err(crate::tr!("Некорректный размер файла", "Invalid file size").into());
        }
    }
    let binary = stage.path().join("dnd-table.exe");
    if !binary.is_file() || !has_assets(stage.path()) {
        return Err(crate::tr!(
            "В архиве отсутствует игра или ресурсы",
            "The game or its assets are missing from the archive"
        )
        .into());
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
    Ok(stage)
}

#[cfg(test)]
fn install(
    resources: &Path,
    version: &Version,
    file: &mut File,
    digest: &str,
    replace: impl FnOnce(&Path) -> io::Result<()>,
) -> Result<()> {
    let stage = prepare(resources, version, file, digest)?;
    replace(&stage.path().join("dnd-table.exe"))?;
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
        return Err(crate::tr!(
            "GitHub вернул предварительный релиз",
            "GitHub returned a prerelease"
        )
        .into());
    }
    let version = stable(&release.tag_name).ok_or(crate::tr!(
        "Некорректная версия релиза",
        "Invalid release version"
    ))?;
    Ok((version, release))
}

fn replace_and_launch(
    exe: &Path,
    replace: impl FnOnce() -> io::Result<()>,
    launch: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let dir = exe
        .parent()
        .ok_or_else(|| io::Error::other("Missing installation directory"))?;
    let backup = tempfile::tempdir_in(dir)?;
    let saved = backup.path().join("previous");
    if fs::hard_link(exe, &saved).is_err() {
        fs::copy(exe, &saved)?;
    }
    let replaced = replace();
    let restore_existing = replaced.is_ok();
    if let Err(error) = replaced.and_then(|()| launch()) {
        if (restore_existing || !exe.exists())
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

fn update(
    resources: &Path,
    current: &Version,
    progress: &Mutex<Progress>,
) -> Result<Option<Pending>> {
    update_from(
        resources,
        current,
        progress,
        "https://api.github.com/repos/tranee95/dnd-game-table/releases/latest",
        "https://github.com/tranee95/dnd-game-table/releases/download",
    )
}

fn update_from(
    resources: &Path,
    current: &Version,
    progress: &Mutex<Progress>,
    latest_url: &str,
    download_base: &str,
) -> Result<Option<Pending>> {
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
    self_update::Download::from_url(latest_url)
        .request_header(self_update::http::header::USER_AGENT, "DnD-Table-Launcher")
        .request_header(
            self_update::http::header::ACCEPT,
            "application/vnd.github+json",
        )
        .timeout(Duration::from_secs(6))
        .max_download_size(1024 * 1024)
        .download_to(&mut body)?;
    let (version, release) = parse_latest(&body)?;
    if version <= *current {
        return Ok(None);
    }
    let tag = release_tag(&version);
    let asset = release
        .assets
        .iter()
        .find(|a| a.name == ARCHIVE && a.state == "uploaded" && (1..=LIMIT).contains(&a.size))
        .ok_or(crate::tr!("Нет архива Windows", "Missing Windows archive"))?;
    let digest = asset.digest.as_deref().ok_or(crate::tr!(
        "Нет контрольной суммы релиза",
        "Missing release checksum"
    ))?;
    let mut file = tempfile::tempfile_in(resources)?;
    self_update::Download::from_url(format!("{download_base}/{}/{ARCHIVE}", release.tag_name))
        .request_header(
            self_update::http::header::ACCEPT,
            "application/octet-stream",
        )
        .max_download_size(asset.size)
        .timeout(Duration::from_secs(90))
        .download_to(&mut Counter {
            file: &mut file,
            bytes: 0,
            total: asset.size,
            tag: &tag,
            progress,
        })?;
    *progress
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Progress {
        label: crate::tr_format!("Проверка файла {tag}", "Verifying package {tag}"),
        percent: None,
    };
    if file.metadata()?.len() != asset.size {
        return Err(crate::tr!(
            "Размер загрузки не совпадает с GitHub",
            "Download size does not match GitHub"
        )
        .into());
    }
    let stage = prepare(resources, &version, &mut file, digest)?;
    Ok(Some(Pending {
        stage,
        resources: resources.into(),
        version,
        _lock: lock,
    }))
}

struct Counter<'a> {
    file: &'a mut File,
    bytes: u64,
    total: u64,
    tag: &'a str,
    progress: &'a Mutex<Progress>,
}
impl Write for Counter<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.file.write(buf)?;
        self.bytes += n as u64;
        let percent = u8::try_from((100 * self.bytes / self.total).min(100)).unwrap_or(100);
        let tag = self.tag;
        let mut progress = self
            .progress
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if progress.percent != Some(percent) {
            progress.label = crate::tr_format!(
                "Загрузка {tag} · {percent} %",
                "Downloading {tag} · {percent}%"
            );
            progress.percent = Some(percent);
        }
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

#[derive(Debug)]
struct Pending {
    stage: tempfile::TempDir,
    resources: PathBuf,
    version: Version,
    _lock: File,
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Progress {
    pub(crate) label: String,
    pub(crate) percent: Option<u8>,
}

#[derive(Debug, Resource, Default)]
pub(crate) struct Updater {
    pub(crate) status: Progress,
    pub(crate) failed: bool,
    progress: Arc<Mutex<Progress>>,
    job: Option<std::thread::JoinHandle<std::result::Result<Option<Pending>, String>>>,
    pending: Option<Pending>,
}
impl Updater {
    pub(crate) fn start(&mut self) {
        if self.job.is_some() || self.pending.is_some() {
            return;
        }
        self.failed = false;
        self.status = Progress {
            label: crate::tr!("Проверка обновлений", "Checking for updates").into(),
            percent: None,
        };
        self.progress = Arc::new(Mutex::new(self.status.clone()));
        let progress = self.progress.clone();
        self.job = Some(std::thread::spawn(move || {
            (|| -> Result<Option<Pending>> {
                let exe = std::env::current_exe()?;
                let resources = exe
                    .parent()
                    .ok_or("Missing installation folder")?
                    .join("resources");
                let tag = env!("DND_RELEASE_TAG");
                if !has_assets(&resources.join(tag))
                    || std::env::args_os().any(|arg| arg == "--just-updated")
                {
                    return Ok(None);
                }
                update(
                    &resources,
                    &stable(tag).ok_or("Invalid installed version")?,
                    &progress,
                )
            })()
            .map_err(|e| {
                log(e.as_ref());
                e.to_string()
            })
        }));
    }
    fn take_ready(
        &mut self,
        screen: table_core::nav::Screen,
        settings_open: bool,
        closing: bool,
    ) -> Option<Pending> {
        if closing || !screen.allows_update_restart(settings_open) {
            return None;
        }
        self.pending.take()
    }
    fn fail(&mut self, msg: String) {
        self.failed = true;
        self.status = Progress {
            label: msg,
            percent: None,
        };
    }
}
pub(crate) fn poll(
    mut updater: ResMut<Updater>,
    screen: Res<crate::table::Screen>,
    settings: Res<crate::table::Settings>,
    mut exit: ResMut<Messages<AppExit>>,
) {
    if let Some(job) = &updater.job {
        if !job.is_finished() {
            let progress = updater
                .progress
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            if progress != updater.status {
                updater.status = progress;
            }
            return;
        }
        let Some(job) = updater.job.take() else {
            return;
        };
        match job
            .join()
            .unwrap_or_else(|_| Err("Update worker stopped".into()))
        {
            Ok(pending) => {
                updater.status = Progress {
                    label: pending.as_ref().map_or_else(String::new, |p| {
                        let tag = release_tag(&p.version);
                        crate::tr_format!(
                            "Версия {tag} готова к перезапуску",
                            "Version {tag} ready to restart"
                        )
                    }),
                    percent: None,
                };
                updater.pending = pending;
            }
            Err(msg) => updater.fail(msg),
        }
    }
    if updater.pending.is_some()
        && let Some(pending) = updater.bypass_change_detection().take_ready(
            (*screen).into(),
            settings.open,
            !exit.is_empty(),
        )
    {
        let result = (|| -> Result<()> {
            let exe = std::env::current_exe()?;
            replace_and_launch(
                &exe,
                || self_replace::self_replace(pending.stage.path().join("dnd-table.exe")),
                || Command::new(&exe).arg("--just-updated").spawn().map(|_| ()),
            )?;
            if let Err(err) = record_active_version(&pending.resources, &pending.version) {
                log(&err);
            }
            Ok(())
        })();
        match result {
            Ok(()) => {
                exit.write(AppExit::Success);
            }
            Err(err) => {
                log(err.as_ref());
                updater.fail(err.to_string());
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    mod transfer;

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
    fn ready_update_survives_navigation_and_can_launch_only_once() -> Result<()> {
        use table_core::nav::Screen;
        let root = tempfile::tempdir()?;
        let mut updater = Updater {
            pending: Some(Pending {
                stage: tempfile::tempdir_in(root.path())?,
                resources: root.path().into(),
                version: Version::new(8, 0, 0),
                _lock: tempfile::tempfile_in(root.path())?,
            }),
            ..Updater::default()
        };
        assert!(updater.take_ready(Screen::Edit, false, false).is_none());
        assert!(updater.take_ready(Screen::Start, true, false).is_none());
        assert!(updater.take_ready(Screen::Start, false, true).is_none());
        assert!(updater.take_ready(Screen::Start, false, false).is_some());
        assert!(updater.take_ready(Screen::Start, false, false).is_none());
        Ok(())
    }

    #[test]
    fn failed_launch_restores_old_binary_in_isolated_install() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let exe = dir.path().join("game.exe");
        fs::write(&exe, b"previous")?;
        let result = replace_and_launch(
            &exe,
            || {
                fs::remove_file(&exe)?;
                fs::write(&exe, b"next")
            },
            || Err(io::Error::other("spawn failed")),
        );
        assert!(result.is_err());
        assert_eq!(fs::read(exe)?, b"previous");
        Ok(())
    }

    #[test]
    fn progress_uses_bytes_written_to_disk() -> Result<()> {
        let mut file = tempfile::tempfile()?;
        let progress = Mutex::new(Progress::default());
        let mut counter = Counter {
            file: &mut file,
            bytes: 0,
            total: 5,
            tag: "8.0.0",
            progress: &progress,
        };
        counter.write_all(b"ab")?;
        assert_eq!(
            progress
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .percent,
            Some(40)
        );
        counter.write_all(b"cde")?;
        assert_eq!(
            progress
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .percent,
            Some(100)
        );
        Ok(())
    }
    #[test]
    fn published_tags_round_trip_in_release_order() -> Result<()> {
        let mut previous = None;
        for tag in ["7.0.0a", "7.0.2", "8.0.0a", "8.0.0"] {
            let version = stable(tag).ok_or("invalid release tag")?;
            assert_eq!(release_tag(&version), tag);
            assert!(previous.as_ref().is_none_or(|old| old < &version));
            previous = Some(version);
        }
        for tag in ["8.0.0-beta.1", "8.0.0-alpha.1a", "8.0.0+locala"] {
            assert!(stable(tag).is_none());
        }
        Ok(())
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
        let result = replace_and_launch(
            &game,
            || {
                fs::remove_file(&game)?;
                Err(io::Error::other("replacement failed"))
            },
            || panic!("cannot launch after failed replacement"),
        );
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
