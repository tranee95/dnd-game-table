use super::*;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;

fn run_transfer(size_delta: usize, valid_hash: bool) -> Result<bool> {
    let root = tempfile::tempdir()?;
    let resources = root.path().join("resources");
    fs::create_dir(&resources)?;
    let exe = root.path().join("dnd-table.exe");
    fs::write(&exe, b"installed")?;
    let (mut archive, hash) = package(&[
        "dnd-table.exe",
        "resources/8.0.0/assets/packs/dndavid/pack.ron",
    ])?;
    archive.rewind()?;
    let mut bytes = Vec::new();
    archive.read_to_end(&mut bytes)?;
    let release = serde_json::json!({
        "tag_name": "8.0.0", "draft": false, "prerelease": false,
        "assets": [{"name": ARCHIVE, "state":"uploaded", "size": bytes.len() + size_delta,
                    "digest": if valid_hash { hash } else { String::from("incorrect") }}],
    });
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let base = format!("http://{}", listener.local_addr()?);
    let server = std::thread::spawn(move || -> io::Result<()> {
        for body in [release.to_string().into_bytes(), bytes] {
            let (mut socket, _) = listener.accept()?;
            let reader = BufReader::new(&socket);
            for line in reader.lines() {
                if line?.is_empty() {
                    break;
                }
            }
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )?;
            socket.write_all(&body)?;
        }
        Ok(())
    });
    let result = update_from(
        &resources,
        &Version::new(7, 0, 0),
        &Mutex::default(),
        &base,
        &base,
    );
    assert_eq!(fs::read(exe)?, b"installed");
    if let Ok(Some(pending)) = result {
        server.join().map_err(|_| "test server stopped")??;
        assert_eq!(
            fs::read(pending.stage.path().join("dnd-table.exe"))?,
            b"payload"
        );
        return Ok(true);
    }
    assert!(!resources.join("8.0.0").exists());
    Ok(false)
}

#[test]
fn local_release_download_stages_only_complete_verified_payload() -> Result<()> {
    assert!(run_transfer(0, true)?);
    assert!(!run_transfer(1, true)?);
    assert!(!run_transfer(0, false)?);
    Ok(())
}
