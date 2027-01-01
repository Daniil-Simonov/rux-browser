//! The user's own picture or video for the new tab: one file in the profile.
use crate::storage::Media;
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

const PICTURE: u64 = 30 << 20;
const VIDEO: u64 = 300 << 20;
/// The player asks for a video in pieces, and none of them should take much memory.
const PIECE: u64 = 4 << 20;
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
        // The same family of files as AVIF. QuickTime video rarely plays, so it is checked by the player.
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => "video/mp4",
        [0x1a, 0x45, 0xdf, 0xa3, ..] => "video/webm",
        _ => return None,
    })
}

fn media(kind: &str, head: &[u8]) -> Media {
    let moving = match kind {
        "image/gif" => true,
        // The flag of animation in the extended header.
        "image/webp" => {
            head.get(12..16) == Some(b"VP8X") && head.get(20).is_some_and(|f| f & 2 != 0)
        }
        _ => false,
    };
    match kind {
        "video/mp4" | "video/webm" => Media::Video,
        _ if moving => Media::Moving,
        _ => Media::Still,
    }
}

fn head(file: &mut fs::File) -> std::io::Result<Vec<u8>> {
    let mut head = Vec::new();
    file.by_ref().take(64).read_to_end(&mut head)?;
    file.rewind()?;
    Ok(head)
}

/// Copies the file into the profile. The previous one stays if anything is wrong.
pub fn save(root: &Path, source: &Path) -> Option<Media> {
    let mut file = fs::File::open(source).ok()?;
    let head = head(&mut file).ok()?;
    let found = media(kind(&head)?, &head);
    let limit = if found == Media::Video {
        VIDEO
    } else {
        PICTURE
    };
    if file.metadata().ok()?.len() > limit {
        return None;
    }
    let draft = root.join("wallpaper.new");
    let copied = fs::File::create(&draft)
        .and_then(|mut copy| std::io::copy(&mut file.take(limit), &mut copy))
        .and_then(|_| fs::rename(&draft, root.join(FILE)));
    if copied.is_err() {
        let _ = fs::remove_file(draft);
        return None;
    }
    Some(found)
}

pub struct Part {
    pub kind: &'static str,
    pub data: Vec<u8>,
    /// Value of Content-Range when only a piece was asked for.
    pub range: Option<String>,
}

/// First and last byte of a request such as `bytes=0-` within a file of this size.
fn piece(range: &str, size: u64) -> Option<(u64, u64)> {
    let (from, to) = range.strip_prefix("bytes=")?.split_once('-')?;
    let from: u64 = from.parse().ok()?;
    let last = size.checked_sub(1)?;
    let to = if to.is_empty() {
        last
    } else {
        to.parse::<u64>().ok()?.min(last)
    };
    (from <= to).then(|| (from, to.min(from + PIECE - 1)))
}

pub fn read(root: &Path, range: Option<&str>) -> Option<Part> {
    let mut file = fs::File::open(root.join(FILE)).ok()?;
    let kind = kind(&head(&mut file).ok()?)?;
    let size = file.metadata().ok()?.len();
    let mut data = Vec::new();
    let Some(range) = range else {
        file.read_to_end(&mut data).ok()?;
        return Some(Part {
            kind,
            data,
            range: None,
        });
    };
    let (from, to) = piece(range, size)?;
    file.seek(SeekFrom::Start(from)).ok()?;
    file.take(to - from + 1).read_to_end(&mut data).ok()?;
    Some(Part {
        kind,
        data,
        range: Some(format!("bytes {from}-{to}/{size}")),
    })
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
        assert!(read(&root, None).is_none());
        fs::write(&source, b"\x89PNG\r\n\x1a\nrest").unwrap();
        assert_eq!(save(&root, &source), Some(Media::Still));
        assert_eq!(read(&root, None).unwrap().kind, "image/png");
        for bad in [&b"<svg onload=alert(1)>"[..], b"", b"MZ"] {
            fs::write(&source, bad).unwrap();
            assert!(save(&root, &source).is_none());
        }
        assert!(save(&root, &root.join("missing")).is_none());
        assert_eq!(read(&root, None).unwrap().kind, "image/png");
        fs::write(&source, b"GIF89a").unwrap();
        assert_eq!(save(&root, &source), Some(Media::Moving));
        fs::write(&source, b"\0\0\0\x18ftypisom0123456789").unwrap();
        assert_eq!(save(&root, &source), Some(Media::Video));
        let part = read(&root, Some("bytes=4-7")).unwrap();
        assert_eq!((part.kind, &part.data[..]), ("video/mp4", &b"ftyp"[..]));
        assert_eq!(part.range.unwrap(), "bytes 4-7/22");
        assert_eq!(read(&root, Some("bytes=20-")).unwrap().data, b"89");
        for bad in ["bytes=22-", "bytes=5-4", "bytes=-5", "other", "bytes=a-b"] {
            assert!(read(&root, Some(bad)).is_none(), "{bad}");
        }
        assert_eq!(piece("bytes=0-", 1 << 30).unwrap(), (0, PIECE - 1));
        remove(&root).unwrap();
        remove(&root).unwrap();
        assert!(read(&root, None).is_none());
        fs::remove_dir_all(&root).unwrap();
    }
}
