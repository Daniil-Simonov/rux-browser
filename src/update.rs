//! Updates from the GitHub releases of this repository.
//! Nothing is downloaded until the user asks for it.
use serde::{Deserialize, Serialize};
use std::{
    ffi::c_void,
    fs,
    path::{Path, PathBuf},
};
use url::Url;
use windows::{
    Win32::{
        Networking::WinHttp::*,
        Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash},
    },
    core::{HSTRING, PCWSTR, w},
};

type Result<T> = std::result::Result<T, String>;

const LATEST: &str = "https://api.github.com/repos/Daniil-Simonov/rux-browser/releases/latest";
const FILES: &str = "https://github.com/Daniil-Simonov/rux-browser/releases/download/";
const NAME: &str = "rux-browser.exe";
const LIMIT: usize = 64 << 20;

#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(tag = "stage", content = "version", rename_all = "lowercase")]
pub enum Update {
    #[default]
    Idle,
    Checking,
    Latest,
    Available(String),
    Downloading(String),
    /// The new file is in place and starts with the next launch.
    Ready(String),
    /// The release page is private, missing or out of reach.
    Unreachable,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    url: String,
    sha256: [u8; 32],
}

#[derive(Deserialize)]
struct Answer {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

fn number(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.strip_prefix('v').unwrap_or(version).split('.');
    let mut next = || parts.next()?.parse().ok();
    let number = [next()?, next()?, next()?];
    parts.next().is_none().then_some(number)
}

/// The release in the answer when it is newer than the running version.
fn newer(answer: &[u8], current: &str, files: &str) -> Result<Option<Release>> {
    let answer: Answer = serde_json::from_slice(answer).map_err(|e| e.to_string())?;
    let version = answer.tag_name.trim_start_matches('v').to_string();
    let offered = number(&version).ok_or("release version")?;
    // A development build is older than the release with the same number.
    let (base, development) = current
        .split_once('-')
        .map_or((current, false), |(base, _)| (base, true));
    let own = number(base).ok_or("own version")?;
    if offered < own || (offered == own && !development) {
        return Ok(None);
    }
    let asset = answer
        .assets
        .into_iter()
        .find(|asset| asset.name == NAME)
        .ok_or("no file in the release")?;
    if !asset.browser_download_url.starts_with(files) {
        return Err("unexpected file address".into());
    }
    let sha256 = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .and_then(bytes)
        .ok_or("no checksum")?;
    Ok(Some(Release {
        version,
        url: asset.browser_download_url,
        sha256,
    }))
}

fn bytes(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 || !hex.is_ascii() {
        return None;
    }
    let mut out = [0; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

pub fn sha256(data: &[u8]) -> Result<[u8; 32]> {
    let mut out = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out) }
        .ok()
        .map_err(|e| e.to_string())?;
    Ok(out)
}

/// Addresses of the release list and of its files. A test build takes them from the environment.
fn source() -> (String, String) {
    #[cfg(feature = "update-test")]
    if let Ok(base) = std::env::var("RUX_UPDATE_TEST") {
        return (format!("{base}/latest"), format!("{base}/files/"));
    }
    (LATEST.into(), FILES.into())
}

pub fn check() -> Result<Option<Release>> {
    let (latest, files) = source();
    newer(&get(&latest, 1 << 20)?, env!("CARGO_PKG_VERSION"), &files)
}

/// Downloads the release and puts it in place of the running file.
/// Windows allows renaming a running EXE, so the old one stays until the next start.
pub fn install(release: &Release) -> Result<()> {
    let data = get(&release.url, LIMIT)?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    replace(&exe, &data, &release.sha256)
}

fn spare(exe: &Path, kind: &str) -> PathBuf {
    exe.with_extension(format!("{kind}.exe"))
}

fn replace(exe: &Path, data: &[u8], expected: &[u8; 32]) -> Result<()> {
    if sha256(data)? != *expected || !data.starts_with(b"MZ") {
        return Err("checksum".into());
    }
    let text = |e: std::io::Error| e.to_string();
    let (new, old) = (spare(exe, "new"), spare(exe, "old"));
    fs::write(&new, data).map_err(text)?;
    fs::File::options()
        .write(true)
        .open(&new)
        .and_then(|file| file.sync_all())
        .map_err(text)?;
    if old.exists() {
        fs::remove_file(&old).map_err(text)?;
    }
    fs::rename(exe, &old).map_err(text)?;
    if let Err(error) = fs::rename(&new, exe) {
        // Without this step there would be no program to start.
        fs::rename(&old, exe).map_err(text)?;
        return Err(error.to_string());
    }
    Ok(())
}

/// Removes files left by the previous update.
pub fn tidy() {
    if let Ok(exe) = std::env::current_exe() {
        for kind in ["old", "new"] {
            let _ = fs::remove_file(spare(&exe, kind));
        }
    }
}

struct Handle(*mut c_void);
impl Handle {
    fn new(raw: *mut c_void) -> Result<Self> {
        if raw.is_null() {
            return Err(windows::core::Error::from_thread().to_string());
        }
        Ok(Self(raw))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

/// Reads an address with the Windows HTTP client: system certificates and proxy settings.
/// It never follows a redirect from HTTPS to HTTP.
pub fn get(address: &str, limit: usize) -> Result<Vec<u8>> {
    let url = Url::parse(address).map_err(|e| e.to_string())?;
    let host = HSTRING::from(url.host_str().ok_or("host")?);
    let path = HSTRING::from(&url[url::Position::BeforePath..url::Position::AfterQuery]);
    let port = url.port_or_known_default().ok_or("port")?;
    let secure = url.scheme() == "https";
    if !secure && !cfg!(feature = "update-test") {
        return Err("scheme".into());
    }
    let text = |e: windows::core::Error| e.to_string();
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("Rux-Browser"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 20_000, 30_000).map_err(text)?;
        let connection = Handle::new(WinHttpConnect(session.0, &host, port, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            &path,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            if secure {
                WINHTTP_FLAG_SECURE
            } else {
                WINHTTP_OPEN_REQUEST_FLAGS(0)
            },
        ))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(text)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(text)?;
        let (mut status, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
        .map_err(text)?;
        if status != 200 {
            return Err(format!("status {status}"));
        }
        let mut data = Vec::new();
        let mut block = vec![0u8; 64 << 10];
        loop {
            let mut read = 0;
            WinHttpReadData(
                request.0,
                block.as_mut_ptr().cast(),
                block.len() as u32,
                &mut read,
            )
            .map_err(text)?;
            if read == 0 {
                return Ok(data);
            }
            if data.len() + read as usize > limit {
                return Err("too large".into());
            }
            data.extend_from_slice(&block[..read as usize]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    fn answer(tag: &str, url: &str, digest: &str) -> Vec<u8> {
        serde_json::json!({"tag_name":tag,"assets":[
            {"name":"notes.txt","browser_download_url":"https://example.org/","digest":null},
            {"name":NAME,"browser_download_url":url,"digest":digest}]})
        .to_string()
        .into_bytes()
    }

    #[test]
    fn only_a_newer_release_with_a_checksum_is_offered() {
        let (url, digest) = (format!("{FILES}v0.5.0/{NAME}"), format!("sha256:{HASH}"));
        let offer = |tag: &str, own: &str| newer(&answer(tag, &url, &digest), own, FILES);
        assert_eq!(
            offer("v0.5.0", "0.4.9").unwrap().unwrap().sha256,
            sha256(b"abc").unwrap()
        );
        assert!(offer("v0.10.0", "0.9.0").unwrap().is_some());
        assert!(offer("v0.5.0", "0.5.0-dev").unwrap().is_some());
        assert!(offer("v0.5.0", "0.5.0").unwrap().is_none());
        assert!(offer("v0.4.0", "0.5.0").unwrap().is_none());
        assert!(offer("latest", "0.5.0").is_err());
        assert!(newer(&answer("v0.6.0", &url, "sha256:00"), "0.5.0", FILES).is_err());
        let foreign = "https://github.com/someone/else/releases/download/v1/rux-browser.exe";
        assert!(newer(&answer("v0.6.0", foreign, &digest), "0.5.0", FILES).is_err());
        assert!(newer(b"{}", "0.5.0", FILES).is_err());
    }

    #[test]
    fn a_wrong_file_never_replaces_the_program() {
        let dir = std::env::temp_dir().join(format!("rux-update-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join(NAME);
        fs::write(&exe, b"MZ old").unwrap();
        assert!(replace(&exe, b"MZ bad", &sha256(b"MZ new").unwrap()).is_err());
        assert!(replace(&exe, b"<html>", &sha256(b"<html>").unwrap()).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"MZ old");
        for version in ["MZ new", "MZ newer"] {
            let data = version.as_bytes();
            replace(&exe, data, &sha256(data).unwrap()).unwrap();
            assert_eq!(fs::read(&exe).unwrap(), data);
        }
        assert_eq!(fs::read(spare(&exe, "old")).unwrap(), b"MZ new");
        fs::remove_dir_all(&dir).unwrap();
    }
}
