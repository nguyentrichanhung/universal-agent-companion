use crate::manifest::{load_manifest, PackManifest};
use image::{
    codecs::{png::PngDecoder, webp::WebPDecoder},
    ImageDecoder, ImageFormat,
};
use std::{
    collections::BTreeSet,
    fmt, fs,
    io::Read,
    path::{Component, Path, PathBuf},
};
pub const MAX_FILE_BYTES: u64 = 4 << 20;
pub const MAX_TOTAL_BYTES: u64 = 64 << 20;
pub const MAX_DECODE_BYTES: u64 = 64 << 20;
pub const MAX_SIDE: usize = 2048;
#[derive(Debug)]
pub enum PackError {
    File(PathBuf, String),
    Manifest(String),
}
impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(p, e) => write!(f, "Tệp {}: {}", p.display(), e),
            Self::Manifest(e) => write!(f, "Manifest không hợp lệ: {e}"),
        }
    }
}
#[derive(Debug)]
pub struct ValidPack {
    pub dir: PathBuf,
    pub manifest: PackManifest,
    pub files: Vec<PathBuf>,
    pub dialogue: Option<crate::dialogue::Dialogue>,
    pub warnings: Vec<String>,
}
impl ValidPack {
    /// Only media is exposed to the WebView; dialogue JSON is copied, not served.
    pub fn asset_files(&self) -> impl Iterator<Item = &PathBuf> {
        self.files.iter().filter(|path| {
            matches!(
                path.extension().and_then(|s| s.to_str()),
                Some("png" | "webp" | "mp3")
            )
        })
    }
}

fn walk(dir: &Path, total: &mut u64, errors: &mut Vec<PackError>) {
    let entries = match fs::read_dir(dir) {
        Ok(x) => x,
        Err(_) => {
            errors.push(PackError::File(dir.into(), "không đọc được thư mục".into()));
            return;
        }
    };
    let mut small_images = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            errors.push(PackError::File(dir.into(), "không đọc được mục".into()));
            continue;
        };
        let path = entry.path();
        let name = entry.file_name();
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(_) => {
                errors.push(PackError::File(path, "không đọc được".into()));
                continue;
            }
        };
        if meta.file_type().is_symlink() {
            errors.push(PackError::File(
                path,
                "là liên kết tượng trưng, không được phép".into(),
            ));
            continue;
        }
        if name.to_string_lossy().starts_with('.') {
            errors.push(PackError::File(
                path.clone(),
                "là tệp ẩn, không được phép".into(),
            ));
        }
        if meta.is_dir() {
            walk(&path, total, errors);
        } else if meta.is_file() {
            *total = total.saturating_add(meta.len());
            if meta.len() > MAX_FILE_BYTES {
                errors.push(PackError::File(path.clone(), "vượt quá 4 MiB".into()));
            }
            if matches!(
                path.extension()
                    .and_then(|s| s.to_str())
                    .map(str::to_ascii_lowercase)
                    .as_deref(),
                Some("png" | "webp")
            ) && meta.len() <= MAX_FILE_BYTES
            {
                // Decode large sprite sheets serially to limit peak memory.
                if imagesize::size(&path).is_ok_and(|size| size.width <= 512 && size.height <= 512)
                {
                    small_images.push((path, errors.len()));
                    if small_images.len() == 32 {
                        check_batch(&mut small_images, errors);
                    }
                } else {
                    errors.extend(validate_image(&path));
                }
                continue;
            }
            if matches!(
                path.extension()
                    .and_then(|s| s.to_str())
                    .map(str::to_ascii_lowercase)
                    .as_deref(),
                Some("html" | "js" | "css" | "svg")
            ) {
                errors.push(PackError::File(path, "định dạng không được phép".into()));
            }
        } else {
            errors.push(PackError::File(path, "không phải tệp thông thường".into()));
        }
    }
    check_batch(&mut small_images, errors);
}

fn check_batch(batch: &mut Vec<(PathBuf, usize)>, errors: &mut Vec<PackError>) {
    let check = |items: &[(PathBuf, usize)]| {
        items
            .iter()
            .filter_map(|(path, index)| validate_image(path).map(|error| (*index, error)))
            .collect::<Vec<_>>()
    };
    let failures = if batch.len() >= 8
        && std::thread::available_parallelism().is_ok_and(|n| n.get() > 1)
    {
        let (left, right) = batch.split_at(batch.len() / 2);
        std::thread::scope(|scope| {
            let Ok(worker) = std::thread::Builder::new().spawn_scoped(scope, || check(left)) else {
                return check(batch);
            };
            let last = check(right);
            let mut first = worker.join().unwrap();
            first.extend(last);
            first
        })
    } else {
        check(batch)
    };
    // Preserve directory traversal order even when an earlier image finishes last.
    for (index, failure) in failures.into_iter().rev() {
        errors.insert(index, failure);
    }
    batch.clear();
}

pub(crate) fn pack_root(dir: &Path) -> Result<PathBuf, PackError> {
    // Strip trailing slashes and `/.` before checking the final component.
    let path: PathBuf = dir.components().collect();
    let meta = fs::symlink_metadata(&path)
        .map_err(|_| PackError::File(dir.into(), "không tìm thấy thư mục".into()))?;
    if meta.file_type().is_symlink() {
        return Err(PackError::File(
            path,
            "là liên kết tượng trưng, không được phép".into(),
        ));
    }
    if !meta.is_dir() {
        return Err(PackError::File(path, "không phải thư mục".into()));
    }
    // Ancestors may be aliases (e.g. macOS /var -> /private/var).
    path.canonicalize()
        .map_err(|_| PackError::File(dir.into(), "không tìm thấy thư mục".into()))
}

pub fn validate_dir(dir: &Path) -> Result<ValidPack, Vec<PackError>> {
    let dir = pack_root(dir).map_err(|e| vec![e])?;
    let mut errors = vec![];
    let mut total = 0;
    walk(&dir, &mut total, &mut errors);
    if total > MAX_TOTAL_BYTES {
        errors.push(PackError::File(
            dir.clone(),
            "tổng dung lượng vượt quá 64 MiB".into(),
        ));
    }
    let manifest_path = dir.join("manifest.json");
    let manifest = match fs::symlink_metadata(&manifest_path) {
        Ok(m) if m.is_file() && !m.file_type().is_symlink() && m.len() <= MAX_FILE_BYTES => {
            match fs::read_to_string(&manifest_path) {
                Ok(content) => load_manifest(&content).map_err(PackError::Manifest),
                Err(e) => Err(PackError::File(
                    manifest_path.clone(),
                    format!("không đọc được manifest ({})", io_reason(&e)),
                )),
            }
        }
        Ok(_) => Err(PackError::File(
            manifest_path.clone(),
            "manifest không phải tệp an toàn hoặc vượt quá 4 MiB".into(),
        )),
        Err(e) => Err(PackError::File(
            manifest_path.clone(),
            format!("không đọc được manifest ({})", io_reason(&e)),
        )),
    };
    let manifest = match manifest {
        Ok(m) => m,
        Err(e) => {
            errors.push(e);
            return Err(errors);
        }
    };
    let mut files = BTreeSet::new();
    for (_, asset) in crate::manifest::all_assets(&manifest) {
        let mut p = dir.clone();
        let mut ok = true;
        for part in Path::new(asset).components() {
            match part {
                Component::Normal(s) if !s.to_string_lossy().starts_with('.') => p.push(s),
                _ => {
                    ok = false;
                    break;
                }
            }
            if !fs::symlink_metadata(&p).is_ok_and(|m| !m.file_type().is_symlink()) {
                ok = false;
                break;
            }
        }
        if !ok || !fs::metadata(&p).is_ok_and(|m| m.is_file() && m.len() <= MAX_FILE_BYTES) {
            errors.push(PackError::File(
                p,
                "không tồn tại hoặc không an toàn".into(),
            ));
            continue;
        }
        match p.canonicalize() {
            Ok(p) if p.starts_with(&dir) => {
                files.insert(p);
            }
            _ => errors.push(PackError::File(p, "đường dẫn không an toàn".into())),
        }
    }
    validate_motion_images(&dir, &manifest, &files, &mut errors);
    let mut dialogue = None;
    let mut warnings = Vec::new();
    if let Some(reference) = &manifest.dialogue {
        let path = Path::new(&reference.file);
        let result = (|| {
            let source = crate::install::Source::open(&dir).map_err(|_| "không mở được thư mục")?;
            let parsed = crate::dialogue::load(&source, path)?;
            let warnings = crate::dialogue::validate(&parsed, &manifest)?;
            Ok((parsed, warnings))
        })();
        match result {
            Ok((parsed, w)) => {
                match crate::voice::voice_files(&dir, &parsed) {
                    Ok(paths) => files.extend(paths.into_iter().map(|path| dir.join(path))),
                    Err(e) => errors.extend(e),
                }
                files.insert(dir.join(path));
                dialogue = Some(parsed);
                warnings = w;
            }
            Err(e) => errors.push(PackError::File(dir.join(path), e)),
        }
    }
    if errors.is_empty() {
        Ok(ValidPack {
            dir,
            manifest,
            files: files.into_iter().collect(),
            dialogue,
            warnings,
        })
    } else {
        Err(errors)
    }
}

fn validate_motion_images(
    dir: &Path,
    manifest: &PackManifest,
    files: &BTreeSet<PathBuf>,
    errors: &mut Vec<PackError>,
) {
    let Some(motion) = &manifest.motion else {
        return;
    };
    let square_size = |path: &Path| {
        let canonical = path.canonicalize().ok()?;
        imagesize::size(files.get(&canonical)?)
            .ok()
            .filter(|size| size.width > 0 && size.width == size.height && size.width <= MAX_SIDE)
            .map(|size| size.width)
    };
    let canvas = manifest.canvas.width;
    for layer in motion.rig.iter().flat_map(|rig| &rig.layers) {
        for asset in std::iter::once(&layer.asset).chain(layer.variants.values()) {
            let path = dir.join(asset);
            if square_size(&path).is_some_and(|side| side != canvas as usize) {
                errors.push(PackError::File(
                    path,
                    format!("ảnh lớp rig phải bằng kích thước canvas ({canvas}×{canvas})"),
                ));
            }
        }
    }
    for clip in motion.clips.values() {
        let path = dir.join(&clip.sheet);
        let columns = clip.columns;
        if square_size(&path).is_some_and(|side| !side.is_multiple_of(columns as usize)) {
            errors.push(PackError::File(
                path,
                format!("cạnh ảnh chuỗi khung phải chia hết cho {columns} cột"),
            ));
        }
    }
}

fn io_reason(e: &std::io::Error) -> &'static str {
    match e.kind() {
        std::io::ErrorKind::NotFound => "không tìm thấy tệp",
        std::io::ErrorKind::PermissionDenied => "không có quyền truy cập",
        std::io::ErrorKind::InvalidData => "dữ liệu không phải UTF-8",
        _ => "lỗi vào ra",
    }
}
fn validate_image(p: &Path) -> Option<PackError> {
    let mut magic = [0u8; 12];
    let valid_magic = fs::File::open(p)
        .and_then(|mut f| f.read_exact(&mut magic))
        .is_ok()
        && (magic.starts_with(b"\x89PNG\r\n\x1a\n")
            || (&magic[0..4] == b"RIFF" && &magic[8..12] == b"WEBP"));
    let size = imagesize::size(p);
    if !valid_magic
        || !size.is_ok_and(|s| s.width > 0 && s.width == s.height && s.width <= MAX_SIDE)
    {
        return Some(PackError::File(
            p.into(),
            "ảnh không hợp lệ hoặc kích thước không được phép".into(),
        ));
    }
    let rejection = match (|| {
        let reader = image::ImageReader::open(p)
            .ok()?
            .with_guessed_format()
            .ok()?;
        let expected = match p.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "png" => ImageFormat::Png,
            "webp" => ImageFormat::WebP,
            _ => return None,
        };
        if reader.format() != Some(expected) {
            return None;
        }
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(MAX_SIDE as u32);
        limits.max_image_height = Some(MAX_SIDE as u32);
        // max_alloc covers the output buffer only. The side cap bounds decoder pixel buffers;
        // other working memory (e.g. WebP lossless Huffman tables) is not bounded here.
        limits.max_alloc = Some(MAX_DECODE_BYTES);
        let input = reader.into_inner();
        let (animated, mut decoder): (_, Box<dyn ImageDecoder>) = match expected {
            ImageFormat::Png => {
                let decoder = PngDecoder::with_limits(input, limits.clone()).ok()?;
                (decoder.is_apng().ok()?, Box::new(decoder))
            }
            ImageFormat::WebP => {
                let decoder = WebPDecoder::new(input).ok()?;
                (decoder.has_animation(), Box::new(decoder))
            }
            _ => return None,
        };
        if !animated {
            limits.reserve(decoder.total_bytes()).ok()?;
            decoder.set_limits(limits).ok()?;
            image::DynamicImage::from_decoder(decoder).ok()?;
        }
        Some(animated)
    })() {
        Some(false) => return None,
        Some(true) => "ảnh động không được phép",
        None => "ảnh không giải mã được",
    };
    Some(PackError::File(p.into(), rejection.into()))
}
