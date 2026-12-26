//! Chromium extensions. WebView2 loads only unpacked folders, so every extension
//! gets its own copy in `RuxData\Extensions`, wherever it came from.
use crate::{engine, storage::Language};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use windows::{
    Win32::{
        Foundation::HWND,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
        UI::Shell::{
            Common::COMDLG_FILTERSPEC, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog,
            IFileOpenDialog, SIGDN_FILESYSPATH,
        },
    },
    core::{PCWSTR, w},
};

type Result<T> = std::result::Result<T, &'static str>;

const PACKAGE_LIMIT: usize = 200 << 20;
const FILES_LIMIT: usize = 30_000;
const ICON_LIMIT: u64 = 256 << 10;

/// An installed extension as the database keeps it.
#[derive(Clone, Debug, Serialize)]
pub struct Extension {
    pub id: String,
    pub name: String,
    pub version: String,
    /// Name of its folder inside `Extensions`.
    #[serde(skip)]
    pub folder: String,
    /// Not loaded by the engine at the moment when it is `None`.
    pub enabled: Option<bool>,
    #[serde(flatten)]
    pub details: Details,
}

/// What the panel shows besides the name.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Details {
    description: String,
    icon: Option<String>,
    /// Addresses of the pages inside the extension.
    pub popup: Option<String>,
    pub options: Option<String>,
}

/// An unpacked extension that waits for the consent of the user.
#[derive(Debug)]
pub struct Package {
    pub folder: PathBuf,
    pub name: String,
    pub version: String,
    pub access: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Chrome(String),
    Edge(String),
    Path(PathBuf),
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Pick {
    Folder,
    File,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Page {
    Popup,
    Options,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Action {
    /// A store address, an extension id or a path.
    Add {
        value: String,
    },
    Pick {
        what: Pick,
    },
    Enable {
        id: String,
        enabled: bool,
    },
    Remove {
        id: String,
    },
    Open {
        id: String,
        page: Page,
    },
}

fn is_id(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|byte| (b'a'..=b'p').contains(&byte))
}

pub fn source(text: &str) -> Option<Source> {
    let text = text.trim().trim_matches('"');
    if is_id(text) {
        return Some(Source::Chrome(text.into()));
    }
    if let Ok(url) = url::Url::parse(text)
        && url.scheme() == "https"
    {
        let id = url
            .path_segments()?
            .find(|part| is_id(part))
            .map(String::from)?;
        return match url.host_str()? {
            "chromewebstore.google.com" => Some(Source::Chrome(id)),
            "chrome.google.com" if url.path().starts_with("/webstore/") => Some(Source::Chrome(id)),
            "microsoftedge.microsoft.com" => Some(Source::Edge(id)),
            _ => None,
        };
    }
    let path = PathBuf::from(text);
    (path.is_absolute() && path.exists()).then_some(Source::Path(path))
}

fn address(source: &Source) -> Option<String> {
    let engine = engine::version().unwrap_or_else(|| "140.0.0.0".into());
    Some(match source {
        Source::Chrome(id) => format!(
            "https://clients2.google.com/service/update2/crx?response=redirect&prodversion={engine}&acceptformat=crx3&x=id%3D{id}%26installsource%3Dondemand%26uc"
        ),
        Source::Edge(id) => format!(
            "https://edge.microsoft.com/extensionwebstorebase/v1/crx?response=redirect&x=id%3D{id}%26installsource%3Dondemand%26uc"
        ),
        Source::Path(_) => return None,
    })
}

/// A new empty folder with a name nobody can guess in advance.
fn fresh(store: &Path) -> Result<PathBuf> {
    fs::create_dir_all(store).map_err(|_| "extensionFiles")?;
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos());
    let folder = store.join(format!("{time:x}"));
    fs::create_dir(&folder).map_err(|_| "extensionFiles")?;
    Ok(folder)
}

/// Downloads, copies or unpacks an extension. Runs on its own thread.
pub fn prepare(source: &Source, store: &Path, language: Language) -> Result<Package> {
    let folder = fresh(store)?;
    let package = unpack(source, &folder).and_then(|()| describe(&folder, language));
    if package.is_err() {
        let _ = fs::remove_dir_all(&folder);
    }
    package
}

fn unpack(source: &Source, folder: &Path) -> Result<()> {
    let (data, id) = match source {
        Source::Path(path) if path.is_dir() => {
            if !path.join("manifest.json").is_file() {
                return Err("extensionManifest");
            }
            return copy(path, folder, &mut 0, &mut 0);
        }
        Source::Path(path) => {
            let size = fs::metadata(path).map_err(|_| "extensionFiles")?.len();
            if size > PACKAGE_LIMIT as u64 {
                return Err("extensionLarge");
            }
            (fs::read(path).map_err(|_| "extensionFiles")?, None)
        }
        Source::Chrome(id) | Source::Edge(id) => {
            let address = address(source).ok_or("extensionSource")?;
            let data =
                crate::update::get(&address, PACKAGE_LIMIT).map_err(|_| "extensionNetwork")?;
            (data, Some(id))
        }
    };
    let (zip, key) = open(&data).ok_or("extensionPackage")?;
    // A package from a store must be the one that was asked for.
    if let Some(id) = id
        && key.as_deref().and_then(id_of).as_ref() != Some(id)
    {
        return Err("extensionPackage");
    }
    let archive = folder.with_extension("zip");
    let result = extract(zip, &archive, folder);
    let _ = fs::remove_file(&archive);
    result?;
    // Files of the store itself. The engine refuses names that start with an underscore.
    let _ = fs::remove_dir_all(folder.join("_metadata"));
    match key {
        Some(key) => keep_id(folder, &key),
        None => Ok(()),
    }
}

/// Unpacks with the archiver of Windows. It does not leave the folder it was given.
fn extract(zip: &[u8], archive: &Path, folder: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    fs::write(archive, zip).map_err(|_| "extensionFiles")?;
    let system = std::env::var_os("SystemRoot").ok_or("extensionFiles")?;
    let done = Command::new(PathBuf::from(system).join("System32").join("tar.exe"))
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(folder)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|output| output.status.success());
    if !done {
        return Err("extensionPackage");
    }
    check(folder, &mut 0)
}

/// Links could lead out of the folder, so nothing with a link is loaded.
fn check(folder: &Path, count: &mut usize) -> Result<()> {
    for entry in fs::read_dir(folder).map_err(|_| "extensionFiles")? {
        let entry = entry.map_err(|_| "extensionFiles")?;
        let kind = entry.file_type().map_err(|_| "extensionFiles")?;
        *count += 1;
        if kind.is_symlink() || *count > FILES_LIMIT {
            return Err("extensionPackage");
        }
        if kind.is_dir() {
            check(&entry.path(), count)?;
        }
    }
    Ok(())
}

fn copy(from: &Path, to: &Path, count: &mut usize, size: &mut u64) -> Result<()> {
    for entry in fs::read_dir(from).map_err(|_| "extensionFiles")? {
        let entry = entry.map_err(|_| "extensionFiles")?;
        let info = entry.metadata().map_err(|_| "extensionFiles")?;
        let name = entry.file_name();
        if info.is_symlink() || name == ".git" || name == "_metadata" {
            continue;
        }
        *count += 1;
        *size += info.len();
        if *count > FILES_LIMIT || *size > PACKAGE_LIMIT as u64 {
            return Err("extensionLarge");
        }
        let target = to.join(name);
        if info.is_dir() {
            fs::create_dir(&target).map_err(|_| "extensionFiles")?;
            copy(&entry.path(), &target, count, size)?;
        } else {
            fs::copy(entry.path(), target).map_err(|_| "extensionFiles")?;
        }
    }
    Ok(())
}

/// The archive inside a package and, for CRX3, the public key that gives the extension its id.
fn open(data: &[u8]) -> Option<(&[u8], Option<Vec<u8>>)> {
    if data.starts_with(b"PK") {
        return Some((data, None));
    }
    let number = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
    if !data.starts_with(b"Cr24") || number(4)? != 3 {
        return None;
    }
    let end = 12usize.checked_add(number(8)? as usize)?;
    let (header, zip) = (data.get(12..end)?, data.get(end..)?);
    if !zip.starts_with(b"PK") {
        return None;
    }
    // Several keys may sign a package. The id belongs to one of them.
    let signed = fields(header).find(|(tag, _)| *tag == 10000)?.1;
    let id = fields(signed).find(|(tag, _)| *tag == 1)?.1;
    let key = fields(header)
        .filter(|(tag, _)| *tag == 2 || *tag == 3)
        .filter_map(|(_, proof)| fields(proof).find(|(tag, _)| *tag == 1))
        .map(|(_, key)| key)
        .find(|key| crate::update::sha256(key).is_ok_and(|hash| hash[..16] == *id))?;
    Some((zip, Some(key.to_vec())))
}

/// Byte fields of a protobuf message with their numbers. Stops at anything unexpected.
fn fields(mut data: &[u8]) -> impl Iterator<Item = (u64, &[u8])> {
    fn number(data: &mut &[u8]) -> Option<u64> {
        let mut value = 0u64;
        for shift in (0..63).step_by(7) {
            let (byte, rest) = data.split_first()?;
            *data = rest;
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }
    std::iter::from_fn(move || {
        let key = number(&mut data)?;
        let length = usize::try_from(number(&mut data)?).ok()?;
        if key & 7 != 2 || length > data.len() {
            return None;
        }
        let (value, rest) = data.split_at(length);
        data = rest;
        Some((key >> 3, value))
    })
}

fn id_of(key: &[u8]) -> Option<String> {
    let hash = crate::update::sha256(key).ok()?;
    Some(
        hash[..16]
            .iter()
            .flat_map(|byte| [byte >> 4, byte & 15])
            .map(|half| (b'a' + half) as char)
            .collect(),
    )
}

/// Without a key in the manifest the id would depend on the folder.
fn keep_id(folder: &Path, key: &[u8]) -> Result<()> {
    let path = folder.join("manifest.json");
    let mut manifest = manifest(folder)?;
    manifest["key"] = engine::base64(key).into();
    fs::write(path, manifest.to_string()).map_err(|_| "extensionFiles")
}

fn manifest(folder: &Path) -> Result<Value> {
    let text = fs::read_to_string(folder.join("manifest.json")).map_err(|_| "extensionManifest")?;
    let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|_| "extensionManifest")?;
    if value.is_object() {
        Ok(value)
    } else {
        Err("extensionManifest")
    }
}

/// Text of the manifest. `__MSG_name__` stands for a line in `_locales`.
fn text(folder: &Path, manifest: &Value, field: &str, language: Language) -> String {
    let raw = manifest[field].as_str().unwrap_or_default();
    let found = raw
        .strip_prefix("__MSG_")
        .and_then(|name| name.strip_suffix("__"))
        .and_then(|name| {
            let own = match language {
                Language::Ru => "ru",
                Language::En => "en",
            };
            let default = manifest["default_locale"].as_str().unwrap_or("en");
            [own, default]
                .into_iter()
                .filter(|locale| {
                    locale
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                })
                .find_map(|locale| {
                    let path = folder.join("_locales").join(locale).join("messages.json");
                    let text = fs::read_to_string(path).ok()?;
                    let lines: Value =
                        serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
                    lines
                        .as_object()?
                        .iter()
                        .find(|(key, _)| key.eq_ignore_ascii_case(name))
                        .and_then(|(_, line)| line["message"].as_str().map(String::from))
                })
        })
        .unwrap_or_else(|| raw.to_string());
    found
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect()
}

fn describe(folder: &Path, language: Language) -> Result<Package> {
    let manifest = manifest(folder)?;
    let name = text(folder, &manifest, "name", language);
    let version: String = manifest["version"]
        .as_str()
        .unwrap_or_default()
        .chars()
        .take(40)
        .collect();
    if name.is_empty() || version.is_empty() {
        return Err("extensionManifest");
    }
    let mut access: Vec<String> = Vec::new();
    let scripts = manifest["content_scripts"].as_array();
    let lists = [&manifest["permissions"], &manifest["host_permissions"]]
        .into_iter()
        .chain(
            scripts
                .into_iter()
                .flatten()
                .map(|script| &script["matches"]),
        );
    for item in lists.filter_map(Value::as_array).flatten() {
        if let Some(item) = item
            .as_str()
            .map(|s| s.chars().take(80).collect::<String>())
            && !access.contains(&item)
        {
            access.push(item);
        }
    }
    Ok(Package {
        folder: folder.into(),
        name,
        version,
        access,
    })
}

/// A path inside the extension. Anything that could lead elsewhere is refused.
fn inner(value: &Value) -> Option<String> {
    let path = value.as_str()?;
    let path = path.strip_prefix("./").unwrap_or(path);
    let path = path.trim_start_matches('/');
    (!path.is_empty() && !path.contains([':', '\\']) && !path.contains("..")).then(|| path.into())
}

pub fn details(folder: &Path, language: Language) -> Details {
    let Ok(manifest) = manifest(folder) else {
        return Details::default();
    };
    let popup = ["action", "browser_action", "page_action"]
        .iter()
        .find_map(|name| inner(&manifest[name]["default_popup"]));
    let options =
        inner(&manifest["options_ui"]["page"]).or_else(|| inner(&manifest["options_page"]));
    let icon = manifest["icons"].as_object().and_then(|icons| {
        let mut sizes: Vec<_> = icons
            .iter()
            .filter_map(|(size, path)| Some((size.parse::<u32>().ok()?, inner(path)?)))
            .collect();
        sizes.sort();
        // The first one that is sharp enough for the list.
        let path = sizes
            .iter()
            .find(|(size, _)| *size >= 48)
            .or(sizes.last())
            .map(|(_, path)| folder.join(path))?;
        let kind = match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "png" => "png",
            "jpg" | "jpeg" => "jpeg",
            "webp" => "webp",
            _ => return None,
        };
        if fs::metadata(&path).ok()?.len() > ICON_LIMIT {
            return None;
        }
        let data = engine::base64(&fs::read(path).ok()?);
        Some(format!("data:image/{kind};base64,{data}"))
    });
    Details {
        description: text(folder, &manifest, "description", language),
        icon,
        popup,
        options,
    }
}

/// Folders that no installed extension uses: refused, interrupted or replaced ones.
pub fn tidy(store: &Path, used: &[Extension]) {
    for entry in fs::read_dir(store).into_iter().flatten().flatten() {
        let name = entry.file_name();
        if !used.iter().any(|e| name == *e.folder) {
            let path = entry.path();
            let _ = if path.is_dir() {
                fs::remove_dir_all(path)
            } else {
                fs::remove_file(path)
            };
        }
    }
}

/// The question of Windows about a folder or a file. `None` when it was closed.
pub fn pick(window: HWND, what: Pick) -> Option<PathBuf> {
    choose(
        window,
        (what != Pick::Folder).then_some((w!("CRX, ZIP"), w!("*.crx;*.zip"))),
    )
}

/// The system window for choosing a file of the given type, or a folder without a type.
pub fn choose(window: HWND, kind: Option<(PCWSTR, PCWSTR)>) -> Option<PathBuf> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let mut options = dialog.GetOptions().ok()? | FOS_FORCEFILESYSTEM;
        if let Some((name, spec)) = kind {
            dialog
                .SetFileTypes(&[COMDLG_FILTERSPEC {
                    pszName: name,
                    pszSpec: spec,
                }])
                .ok()?;
        } else {
            options |= FOS_PICKFOLDERS;
        }
        dialog.SetOptions(options).ok()?;
        dialog.Show(Some(window)).ok()?;
        let raw = dialog
            .GetResult()
            .ok()?
            .GetDisplayName(SIGDN_FILESYSPATH)
            .ok()?;
        let path = raw.to_string().ok();
        CoTaskMemFree(Some(raw.as_ptr().cast()));
        path.map(PathBuf::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "abcdefghijklmnopabcdefghijklmnop";

    fn field(tag: u64, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        for mut value in [tag << 3 | 2, data.len() as u64] {
            while value > 127 {
                out.push(value as u8 | 128);
                value >>= 7;
            }
            out.push(value as u8);
        }
        out.extend_from_slice(data);
        out
    }

    #[test]
    fn only_stores_ids_and_existing_paths_are_sources() {
        let chrome = Some(Source::Chrome(ID.into()));
        assert_eq!(source(ID), chrome);
        for address in [
            "https://chromewebstore.google.com/detail/name/",
            "https://chromewebstore.google.com/detail/",
            "https://chrome.google.com/webstore/detail/name/",
        ] {
            assert_eq!(source(&format!("{address}{ID}?hl=ru")), chrome);
        }
        assert_eq!(
            source(&format!(
                "https://microsoftedge.microsoft.com/addons/detail/name/{ID}"
            )),
            Some(Source::Edge(ID.into()))
        );
        for wrong in [
            "",
            "https://example.org/",
            "name",
            "relative/folder",
            "C:\\missing\\folder",
            &format!("https://example.org/detail/{ID}"),
            &format!("http://chromewebstore.google.com/detail/{ID}"),
        ] {
            assert_eq!(source(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_package_gives_its_archive_and_the_key_of_its_id() {
        let key = b"public key";
        let hash = crate::update::sha256(key).unwrap();
        let header = [
            field(2, &field(1, b"another key")),
            field(2, &field(1, key)),
            field(10000, &field(1, &hash[..16])),
        ]
        .concat();
        let mut data = b"Cr24\x03\0\0\0".to_vec();
        data.extend((header.len() as u32).to_le_bytes());
        data.extend(&header);
        data.extend(b"PK rest");
        let (zip, found) = open(&data).unwrap();
        assert_eq!((zip, found.as_deref()), (&b"PK rest"[..], Some(&key[..])));
        assert_eq!(id_of(key).unwrap().len(), 32);
        assert!(is_id(&id_of(key).unwrap()));
        assert_eq!(open(b"PK").unwrap().1, None);
        for size in 0..data.len() - 6 {
            assert!(open(&data[..size]).is_none(), "cut at {size}");
        }
        data[20] ^= 1;
        assert!(open(b"<html>").is_none());
    }

    #[test]
    fn a_folder_is_copied_described_and_read_without_leaving_it() {
        let root = std::env::temp_dir().join(format!("rux-extension-{}", std::process::id()));
        let own = root.join("own");
        fs::create_dir_all(own.join("_locales/ru")).unwrap();
        fs::write(
            own.join("manifest.json"),
            "\u{feff}{\"name\":\"__MSG_appName__\",\"version\":\"1.2\",\"default_locale\":\"ru\",
            \"permissions\":[\"storage\"],\"host_permissions\":[\"<all_urls>\"],\"content_scripts\":[{\"matches\":[\"<all_urls>\",\"https://a.org/*\"]}],
            \"action\":{\"default_popup\":\"/ui/popup.html\"},\"options_page\":\"../../secret.html\",\"icons\":{\"16\":\"a.png\",\"128\":\"b.png\"}}",
        )
        .unwrap();
        fs::write(
            own.join("_locales/ru/messages.json"),
            "{\"appname\":{\"message\":\"Имя\"}}",
        )
        .unwrap();
        fs::write(own.join("b.png"), "abc").unwrap();
        let store = root.join("store");
        let package = prepare(&Source::Path(own), &store, Language::En).unwrap();
        assert_eq!(
            (package.name.as_str(), package.version.as_str()),
            ("Имя", "1.2")
        );
        assert_eq!(package.access, ["storage", "<all_urls>", "https://a.org/*"]);
        let shown = details(&package.folder, Language::Ru);
        assert_eq!(shown.popup.as_deref(), Some("ui/popup.html"));
        assert_eq!(shown.options, None);
        assert_eq!(shown.icon.as_deref(), Some("data:image/png;base64,YWJj"));
        assert_eq!(
            prepare(&Source::Path(root.join("store")), &store, Language::Ru).unwrap_err(),
            "extensionManifest"
        );
        assert_eq!(fs::read_dir(&store).unwrap().count(), 1);
        tidy(&store, &[]);
        assert_eq!(fs::read_dir(&store).unwrap().count(), 0);
        fs::remove_dir_all(root).unwrap();
    }
}
