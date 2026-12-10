//! Download, verify and unpack the runtime and the voices into the app data folder.
//!
//! Layout: `<app data>/narration/runtime/` and `<app data>/narration/voices/<id>/`.
//! Nothing here runs until the user clicks Download.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

use super::catalogue::{Archive, is_pinned};
use crate::error::{AppError, AppResult};

pub fn narration_dir(base: &Path) -> PathBuf {
    base.join("narration")
}
pub fn runtime_dir(base: &Path) -> PathBuf {
    narration_dir(base).join("runtime")
}
pub fn voice_dir(base: &Path, id: &str) -> PathBuf {
    narration_dir(base).join("voices").join(id)
}
pub fn work_dir(base: &Path, name: &str) -> PathBuf {
    narration_dir(base).join(format!("tmp-{name}"))
}

#[cfg(test)]
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Refuses anything whose hash is not the pinned one.
pub fn check_sha(expected: &str, actual: &str) -> AppResult<()> {
    if !is_pinned(expected) {
        return Err(AppError::Invalid(
            "This download has no verified checksum yet, so it can't be installed.".into(),
        ));
    }
    if !expected.eq_ignore_ascii_case(actual) {
        return Err(AppError::Invalid(
            "The download didn't match its checksum, so it was not installed. Try again.".into(),
        ));
    }
    Ok(())
}

fn net_err(e: impl std::fmt::Display) -> AppError {
    AppError::Invalid(format!("Couldn't download the voice. Check your internet connection. ({e})"))
}

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent("Transtato-narration")
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .build()
        .expect("http client builds")
}

/// Unpacks a `.tar.bz2` into `dest`. The tar crate refuses paths that climb out of it.
pub fn unpack_tar_bz2(file: &Path, dest: &Path) -> AppResult<()> {
    let f = std::fs::File::open(file)?;
    let mut archive = tar::Archive::new(bzip2::read::BzDecoder::new(f));
    std::fs::create_dir_all(dest)?;
    archive.unpack(dest).map_err(|e| AppError::Invalid(format!("The download couldn't be unpacked. ({e})")))
}

/// If `dir` holds exactly one entry and it is a folder, that folder; else `dir`.
fn flatten(dir: &Path) -> AppResult<PathBuf> {
    let entries: Vec<_> = std::fs::read_dir(dir)?.filter_map(|e| e.ok()).collect();
    if entries.len() == 1 && entries[0].path().is_dir() {
        return Ok(entries[0].path());
    }
    Ok(dir.to_path_buf())
}

/// Downloads `archive` to a `.part` file (reporting `(done, total)`), checks its sha256,
/// unpacks into a temp folder and renames the result to `final_dir`.
/// The work folder is removed on success and on failure.
pub async fn install_archive(
    client: &reqwest::Client,
    archive: &Archive,
    final_dir: &Path,
    work: &Path,
    mut on_progress: impl FnMut(u64, u64) + Send,
) -> AppResult<()> {
    // Refuse before touching the network.
    check_sha(archive.sha256, archive.sha256)?;
    let _ = std::fs::remove_dir_all(work);
    std::fs::create_dir_all(work)?;
    let result = install_inner(client, archive, final_dir, work, &mut on_progress).await;
    let _ = std::fs::remove_dir_all(work);
    result
}

async fn install_inner(
    client: &reqwest::Client,
    archive: &Archive,
    final_dir: &Path,
    work: &Path,
    on_progress: &mut (impl FnMut(u64, u64) + Send),
) -> AppResult<()> {
    let part = work.join("download.part");
    let mut resp = client
        .get(archive.url)
        .send()
        .await
        .map_err(net_err)?
        .error_for_status()
        .map_err(net_err)?;
    let total = resp.content_length().unwrap_or(archive.size_bytes);
    let mut out = std::fs::File::create(&part)?;
    let mut hasher = Sha256::new();
    let (mut done, mut reported) = (0u64, 0u64);
    while let Some(chunk) = resp.chunk().await.map_err(net_err)? {
        hasher.update(&chunk);
        out.write_all(&chunk)?;
        done += chunk.len() as u64;
        if done - reported >= 256 * 1024 {
            reported = done;
            on_progress(done, total);
        }
    }
    out.flush()?;
    drop(out);
    on_progress(done, total.max(done));
    check_sha(archive.sha256, &hex(&hasher.finalize()))?;

    let unpacked = work.join("unpacked");
    let (p, u) = (part.clone(), unpacked.clone());
    tokio::task::spawn_blocking(move || unpack_tar_bz2(&p, &u))
        .await
        .map_err(|e| AppError::Io(e.to_string()))??;
    let source = flatten(&unpacked)?;
    if final_dir.exists() {
        std::fs::remove_dir_all(final_dir)?;
    }
    if let Some(parent) = final_dir.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(&source, final_dir)?;
    Ok(())
}

/// Finds a file by name anywhere under `dir`.
pub fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.filter_map(|e| e.ok()) {
        let p = e.path();
        if p.is_dir() {
            if let Some(hit) = find_file(&p, name) {
                return Some(hit);
            }
        } else if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            return Some(p);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn fixture_archive() -> Vec<u8> {
        let mut tarball = Vec::new();
        {
            let mut b = tar::Builder::new(&mut tarball);
            for (name, body) in [("voice-x/model.onnx", b"onnx".as_slice()), ("voice-x/tokens.txt", b"a 1")] {
                let mut h = tar::Header::new_gnu();
                h.set_size(body.len() as u64);
                h.set_mode(0o644);
                h.set_cksum();
                b.append_data(&mut h, name, body).unwrap();
            }
            b.finish().unwrap();
        }
        let mut enc = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::fast());
        enc.write_all(&tarball).unwrap();
        enc.finish().unwrap()
    }

    // Archive points at a leaked string so the test can build one at runtime.
    fn archive_for(url: String, sha: String, size: u64) -> Archive {
        Archive {
            url: Box::leak(url.into_boxed_str()),
            sha256: Box::leak(sha.into_boxed_str()),
            size_bytes: size,
        }
    }

    #[test]
    fn paths() {
        let b = Path::new("data");
        assert_eq!(runtime_dir(b), Path::new("data/narration/runtime"));
        assert_eq!(voice_dir(b, "v"), Path::new("data/narration/voices/v"));
    }

    #[test]
    fn sha_check_refuses_mismatch_and_placeholder() {
        let good = sha256_hex(b"abc");
        assert_eq!(good, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert!(check_sha(&good, &good).is_ok());
        assert!(check_sha(&good, &sha256_hex(b"abd")).is_err());
        assert!(check_sha(super::super::catalogue::UNPINNED_SHA256, &good).is_err());
    }

    #[tokio::test]
    async fn download_verify_and_unpack() {
        let body = fixture_archive();
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v.tar.bz2"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(body.clone()))
            .mount(&server)
            .await;
        let dir = tempfile::tempdir().unwrap();
        let final_dir = voice_dir(dir.path(), "x");
        let work = work_dir(dir.path(), "x");
        let a = archive_for(format!("{}/v.tar.bz2", server.uri()), sha256_hex(&body), body.len() as u64);
        let mut last = (0, 0);
        install_archive(&client(), &a, &final_dir, &work, |d, t| last = (d, t)).await.unwrap();
        assert_eq!(std::fs::read(final_dir.join("model.onnx")).unwrap(), b"onnx");
        assert_eq!(last.0, body.len() as u64);
        assert!(!work.exists());
    }

    #[tokio::test]
    async fn wrong_checksum_installs_nothing() {
        let body = fixture_archive();
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(body.clone()))
            .mount(&server)
            .await;
        let dir = tempfile::tempdir().unwrap();
        let final_dir = voice_dir(dir.path(), "x");
        let work = work_dir(dir.path(), "x");
        let a = archive_for(format!("{}/v.tar.bz2", server.uri()), sha256_hex(b"other"), 1);
        assert!(install_archive(&client(), &a, &final_dir, &work, |_, _| {}).await.is_err());
        assert!(!final_dir.exists());
        assert!(!work.exists());
    }

    #[tokio::test]
    async fn unpinned_is_refused_without_network() {
        let dir = tempfile::tempdir().unwrap();
        let a = archive_for("http://127.0.0.1:1/x".into(), super::super::catalogue::UNPINNED_SHA256.into(), 1);
        let err = install_archive(&client(), &a, &voice_dir(dir.path(), "x"), &work_dir(dir.path(), "x"), |_, _| {})
            .await
            .unwrap_err();
        assert!(err.to_string().contains("checksum"));
    }
}
