//! The user's own picture for the new tab: one file in the profile.
use std::{fs, io::Read, path::Path};

const LIMIT: u64 = 30 * 1024 * 1024;
const FILE: &str = "wallpaper";

/// The type by content: the extension of the chosen file proves nothing.
fn kind(data: &[u8]) -> Option<&'static str> {
    Some(match data {
        [0xff, 0xd8, 0xff, ..] => "image/jpeg",
        [0x89, b'P', b'N', b'G', b'\r', b'\n', ..] => "image/png",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [b'B', b'M', ..] => "image/bmp",
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => "image/webp",
        [
            _,
            _,
            _,
            _,
            b'f',
            b't',
            b'y',
            b'p',
            b'a',
            b'v',
            b'i',
            b'f' | b's',
            ..,
        ] => "image/avif",
        _ => return None,
    })
}

/// Copies the picture into the profile. The previous one stays if anything is wrong.
pub fn save(root: &Path, source: &Path) -> bool {
    let mut data = Vec::new();
    let read = fs::File::open(source).and_then(|f| f.take(LIMIT + 1).read_to_end(&mut data));
    if read.is_err() || data.len() as u64 > LIMIT || kind(&data).is_none() {
        return false;
    }
    let draft = root.join("wallpaper.new");
    fs::write(&draft, data)
        .and_then(|()| fs::rename(&draft, root.join(FILE)))
        .is_ok()
}

pub fn read(root: &Path) -> Option<(&'static str, Vec<u8>)> {
    let data = fs::read(root.join(FILE)).ok()?;
    Some((kind(&data)?, data))
}

pub fn remove(root: &Path) -> std::io::Result<()> {
    match fs::remove_file(root.join(FILE)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pictures_replace_the_wallpaper() {
        let root = std::env::temp_dir().join(format!("rux-wallpaper-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let source = root.join("photo.txt");
        assert!(read(&root).is_none());
        fs::write(&source, b"\x89PNG\r\n\x1a\nrest").unwrap();
        assert!(save(&root, &source));
        assert_eq!(read(&root).unwrap().0, "image/png");
        for bad in [&b"<svg onload=alert(1)>"[..], b"", b"MZ"] {
            fs::write(&source, bad).unwrap();
            assert!(!save(&root, &source));
        }
        assert!(!save(&root, &root.join("missing")));
        assert_eq!(read(&root).unwrap().0, "image/png");
        remove(&root).unwrap();
        remove(&root).unwrap();
        assert!(read(&root).is_none());
        fs::remove_dir_all(&root).unwrap();
    }
}
