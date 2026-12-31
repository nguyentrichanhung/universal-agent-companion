use crate::{dialogue::Dialogue, install::Source, PackError};
use std::{
    collections::BTreeSet,
    fs::File,
    io::{self, Read, Seek},
    path::{Path, PathBuf},
};

pub(crate) const MAX_CLIP_BYTES: u64 = 256 * 1024;
pub(crate) const MAX_VOICE_BYTES: u64 = 28 * 1024 * 1024;
pub(crate) const VOICE_LIMIT: &str = "tổng dung lượng thoại MP3 vượt quá 28 MiB";

pub(crate) fn voice_paths(dialogue: &Dialogue) -> Result<BTreeSet<PathBuf>, Vec<PackError>> {
    let mut paths = BTreeSet::new();
    for line in dialogue.lines.values().flatten() {
        let Some(audio) = &line.audio else { continue };
        for (path, prefix) in [(&audio.anh, "voice/anh/"), (&audio.chi, "voice/chi/")] {
            if !path
                .strip_prefix(prefix)
                .and_then(|s| s.strip_suffix(".mp3"))
                .is_some_and(|id| {
                    let lower_or_digit = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
                    id.len() <= 64
                        && id.bytes().next().is_some_and(lower_or_digit)
                        && id
                            .bytes()
                            .all(|b| lower_or_digit(b) || matches!(b, b'_' | b'-'))
                })
            {
                return Err(vec![PackError::File(
                    "voice".into(),
                    "đường dẫn MP3 không hợp lệ".into(),
                )]);
            }
            if line.text.contains("{ten}") {
                return Err(vec![PackError::File(
                    path.into(),
                    "không được có MP3 cho câu chứa {ten}".into(),
                )]);
            }
            paths.insert(PathBuf::from(path));
        }
    }
    Ok(paths)
}

pub(crate) fn voice_files(
    pack_dir: &Path,
    dialogue: &Dialogue,
) -> Result<BTreeSet<PathBuf>, Vec<PackError>> {
    let paths = voice_paths(dialogue)?;
    if paths.is_empty() {
        return Ok(paths);
    }
    let source = Source::open(pack_dir).map_err(|_| {
        vec![PackError::File(
            pack_dir.into(),
            "không mở được thư mục nguồn an toàn".into(),
        )]
    })?;
    let mut total = 0;
    let files = paths.iter().map(PathBuf::as_path);
    #[cfg(target_os = "linux")]
    let files = prefetch(&source, files, 4);
    for path in files {
        let (_, len) = open_clip(&source, path)
            .map_err(|_| vec![PackError::File(pack_dir.join(path), BAD_CLIP.into())])?;
        total += len;
        if total > MAX_VOICE_BYTES {
            return Err(vec![PackError::File(
                pack_dir.join("voice"),
                VOICE_LIMIT.into(),
            )]);
        }
    }
    Ok(paths)
}

// Batch disk requests so a cold HDD can reorder seeks. The normal reads still validate every clip.
#[cfg(target_os = "linux")]
pub(crate) fn prefetch<'a>(
    source: &'a Source,
    paths: impl Iterator<Item = &'a Path> + Clone + 'a,
    bytes: u64,
) -> impl Iterator<Item = &'a Path> + 'a {
    use rustix::fs::{fadvise, Advice};
    let mut ahead = paths.clone();
    paths.enumerate().map(move |(i, path)| {
        if i.is_multiple_of(64) {
            for next in ahead.by_ref().take(64) {
                if let Ok(file) = source.open_file(next) {
                    let _ = fadvise(file, 0, std::num::NonZeroU64::new(bytes), Advice::WillNeed);
                }
            }
        }
        path
    })
}

pub(crate) const BAD_CLIP: &str = "MP3 không an toàn, sai định dạng hoặc vượt quá 256 KiB";

pub(crate) fn open_clip(source: &Source, path: &Path) -> io::Result<(File, u64)> {
    let mut file = source.open_file(path)?;
    let len = file.metadata()?.len();
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, BAD_CLIP);
    if len > MAX_CLIP_BYTES {
        return Err(invalid());
    }
    let mut header = [0; 3];
    file.read_exact(&mut header)?;
    if &header != b"ID3" {
        let [sync, flags, rates] = header;
        let mut mode = [0];
        file.read_exact(&mut mode)?;
        if sync != 0xff
            || flags & 0xe0 != 0xe0
            || flags & 0x18 == 0x08 // reserved MPEG version
            || flags & 0x06 != 0x02 // not Layer III
            || !matches!(rates >> 4, 1..=14)
            || rates & 0x0c == 0x0c // reserved sample rate
            || mode[0] & 0x03 == 0x02
        // reserved emphasis
        {
            return Err(invalid());
        }
    }
    file.rewind()?;
    Ok((file, len))
}
