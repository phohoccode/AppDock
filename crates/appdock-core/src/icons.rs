//! Hybrid Pure-Rust Android APK Icon Extractor & Disk Cache Helpers.
//!
//! - Extracts the highest-quality raster launcher icon (`.png` / `.webp`) from a pulled APK
//!   with strict entry/byte bounds (immune to ZIP bombs).
//! - Normalizes decoded icons to `64×64` RGBA8 PNG (~3–6 KB on disk) for minimal RAM & GPU use.
//! - Uses deterministic cache keys bound to `(physical_serial, user_id, package_id, apk_size, apk_mtime)`
//!   so icons invalidate automatically whenever an app is updated or switched across users/devices.

use image::imageops::FilterType;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

/// Normalized icon edge size in pixels (sharp at 30px, 44px, and 24px on HiDPI displays).
pub const ICON_NORMALIZED_PX: u32 = 64;
/// Maximum disk cache budget enforced via SQLite LRU (`50 MiB`).
pub const ICON_CACHE_MAX_BYTES: u64 = 50 * 1024 * 1024;
/// Maximum cached icon count enforced via SQLite LRU.
pub const ICON_CACHE_MAX_ENTRIES: usize = 1_000;
/// Automatic background icon pull cap over Wi-Fi (`45 MiB`, covers apps like PC-Covid).
pub const AUTO_ICON_MAX_APK_WIFI_BYTES: u64 = 45 * 1024 * 1024;
/// Automatic background icon pull cap over USB (`60 MiB`).
pub const AUTO_ICON_MAX_APK_USB_BYTES: u64 = 60 * 1024 * 1024;
/// Hard safety cap even for manual "Load Real Icon" (`180 MiB`).
pub const MANUAL_ICON_MAX_APK_BYTES: u64 = 180 * 1024 * 1024;

const MAX_ZIP_ENTRIES_SCAN: usize = 12_000;
pub const MAX_SINGLE_ICON_BYTES: u64 = 4 * 1024 * 1024;
const MAX_ICON_DIMENSION_PX: u32 = 2048;
const MIN_ICON_DIMENSION_PX: u32 = 24;
const MIN_VALID_PNG_BYTES: u64 = 45; // 8B sig + 25B IHDR + 12B IEND
const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const PNG_IEND_CHUNK: &[u8; 12] = b"\x00\x00\x00\x00IEND\xae\x42\x60\x82";

#[derive(Debug, Clone)]
pub struct DecodedAppIcon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub png_bytes: Vec<u8>,
}

/// Combined icon + real Android `android:label` extracted in a single APK open.
#[derive(Debug, Clone, Default)]
pub struct ExtractedApkVisuals {
    pub icon: Option<DecodedAppIcon>,
    pub app_label: Option<String>,
    /// Exact raster icon archive paths declared by `AndroidManifest.xml` + `resources.arsc`
    /// (retained so sibling `split_config.*dpi.apk` files can resolve obfuscated names like `res/aB.png`).
    pub resolved_icon_paths: Vec<String>,
}

/// Reads a sidecar cached label (`<cache_key>.label`) if present and valid.
pub fn load_cached_app_label(path: &Path) -> Option<String> {
    let raw = std::fs::read_to_string(path).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 160 {
        return None;
    }
    Some(trimmed.to_string())
}

/// Computes an invalidation-safe cache key bound to device identity, package ID, and APK stat.
pub fn compute_icon_cache_key(
    physical_serial: &str,
    package_id: &str,
    apk_size: u64,
    apk_mtime: i64,
) -> String {
    compute_icon_cache_key_scoped(physical_serial, 0, package_id, apk_size, apk_mtime, "")
}

/// Computes an invalidation-safe cache key strictly distinguishing
/// `(physical_serial, user_id, package_id, apk_size, apk_mtime, apk_version)`.
pub fn compute_icon_cache_key_scoped(
    physical_serial: &str,
    user_id: u32,
    package_id: &str,
    apk_size: u64,
    apk_mtime: i64,
    apk_version: &str,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"icon_v2|");
    hasher.update(physical_serial.as_bytes());
    hasher.update(b"|u");
    hasher.update(user_id.to_le_bytes());
    hasher.update(b"|");
    hasher.update(package_id.as_bytes());
    hasher.update(b"|");
    hasher.update(apk_size.to_le_bytes());
    hasher.update(b"|");
    hasher.update(apk_mtime.to_le_bytes());
    if !apk_version.is_empty() {
        hasher.update(b"|v");
        hasher.update(apk_version.as_bytes());
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(24);
    for b in &digest[..12] {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

/// Computes a deterministic label cache key bound to
/// `(physical_serial, user_id, package_id, apk_size, apk_mtime, locale, parser_version)`
/// so cached labels automatically invalidate on APK update, locale change, or parser upgrade.
#[allow(clippy::too_many_arguments)]
pub fn compute_label_cache_key_scoped(
    physical_serial: &str,
    user_id: u32,
    package_id: &str,
    apk_size: u64,
    apk_mtime: i64,
    locale: &str,
    parser_version: u32,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"label_v");
    hasher.update(parser_version.to_le_bytes());
    hasher.update(b"|");
    hasher.update(physical_serial.as_bytes());
    hasher.update(b"|u");
    hasher.update(user_id.to_le_bytes());
    hasher.update(b"|");
    hasher.update(package_id.as_bytes());
    hasher.update(b"|");
    hasher.update(apk_size.to_le_bytes());
    hasher.update(b"|");
    hasher.update(apk_mtime.to_le_bytes());
    hasher.update(b"|loc=");
    hasher.update(locale.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(24);
    for b in &digest[..12] {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

/// Verifies PNG structural integrity (bounds, signature, `IHDR` header, and `IEND` trailer)
/// without allocating the full file into memory. Removes corrupted/truncated cache files best-effort
/// so callers automatically self-heal via re-extraction.
pub fn verify_cached_icon_png_file(path: &Path) -> bool {
    use std::io::{Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let Ok(meta) = f.metadata() else {
        return false;
    };
    let len = meta.len();
    if !(MIN_VALID_PNG_BYTES..=MAX_SINGLE_ICON_BYTES).contains(&len) {
        let _ = std::fs::remove_file(path);
        return false;
    }
    let mut header = [0u8; 16];
    if f.read_exact(&mut header).is_err()
        || &header[..8] != PNG_SIGNATURE
        || &header[12..16] != b"IHDR"
    {
        let _ = std::fs::remove_file(path);
        return false;
    }
    let mut trailer = [0u8; 12];
    if f.seek(SeekFrom::End(-12)).is_err()
        || f.read_exact(&mut trailer).is_err()
        || &trailer != PNG_IEND_CHUNK
    {
        let _ = std::fs::remove_file(path);
        return false;
    }
    true
}

/// Reads raw cached PNG bytes directly from disk with strict size & structural integrity bounds
/// (PNG signature + `IHDR` header, plus `IEND` trailer check for full PNG payloads; removes
/// corrupted/truncated files best-effort).
pub fn load_cached_icon_png_bytes(path: &Path) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(path).ok()?;
    let len = meta.len();
    if !(16..=MAX_SINGLE_ICON_BYTES).contains(&len) {
        let _ = std::fs::remove_file(path);
        return None;
    }
    let png_bytes = std::fs::read(path).ok()?;
    if png_bytes.len() < 16
        || (png_bytes.len() as u64) > MAX_SINGLE_ICON_BYTES
        || &png_bytes[..8] != PNG_SIGNATURE
        || &png_bytes[12..16] != b"IHDR"
    {
        let _ = std::fs::remove_file(path);
        return None;
    }
    if (png_bytes.len() as u64) >= MIN_VALID_PNG_BYTES
        && &png_bytes[png_bytes.len() - 12..] != PNG_IEND_CHUNK
    {
        let _ = std::fs::remove_file(path);
        return None;
    }
    Some(png_bytes)
}

/// Loads a previously cached `64×64` PNG icon from disk into RGBA8 pixels.
pub fn load_cached_icon_png(path: &Path) -> Option<DecodedAppIcon> {
    let png_bytes = load_cached_icon_png_bytes(path)?;
    let img = image::load_from_memory(&png_bytes).ok()?;
    let rgba_img = img.to_rgba8();
    let (width, height) = rgba_img.dimensions();
    Some(DecodedAppIcon {
        width,
        height,
        rgba: rgba_img.into_raw(),
        png_bytes,
    })
}

/// Scans an APK (ZIP) once and extracts both the exact launcher icon declared in
/// `AndroidManifest.xml` + `resources.arsc` (falling back only to explicit launcher filenames)
/// and the real Android `android:label`.
pub fn extract_icon_and_label_from_apk_file(
    apk_path: &Path,
    preferred_lang: &str,
) -> ExtractedApkVisuals {
    let Ok(file) = std::fs::File::open(apk_path) else {
        return ExtractedApkVisuals::default();
    };
    let Ok(mut archive) = ZipArchive::new(file) else {
        return ExtractedApkVisuals::default();
    };
    let app_label = crate::apk_label::extract_app_label_from_archive(&mut archive, preferred_lang);
    let resolved_icon_paths = crate::apk_label::extract_app_icon_paths_from_archive(&mut archive);
    let icon = extract_icon_from_archive_with_paths(&mut archive, &resolved_icon_paths);
    ExtractedApkVisuals {
        icon,
        app_label,
        resolved_icon_paths,
    }
}

/// Extracts a launcher icon from a sibling split density APK (e.g. `split_config.xxhdpi.apk`),
/// trying exact `preferred_paths` resolved from `base.apk`'s `resources.arsc` first before
/// falling back to explicit launcher icon filenames inside the split archive.
pub fn extract_icon_from_split_apk_file(
    split_apk_path: &Path,
    preferred_paths: &[String],
) -> Option<DecodedAppIcon> {
    let file = std::fs::File::open(split_apk_path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    extract_icon_from_archive_with_paths(&mut archive, preferred_paths)
}

/// Scans an APK (ZIP) safely and extracts the best available raster launcher icon (`.png`/`.webp`),
/// normalized to `64×64` RGBA8. Returns `None` if the APK only has XML vector icons or no icon.
pub fn extract_icon_from_apk_file(apk_path: &Path) -> Option<DecodedAppIcon> {
    let file = std::fs::File::open(apk_path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let resolved_paths = crate::apk_label::extract_app_icon_paths_from_archive(&mut archive);
    extract_icon_from_archive_with_paths(&mut archive, &resolved_paths)
}

/// Decodes a raw PNG/WebP icon payload with strict pre-decode dimension & byte checks
/// (rejecting decompression bombs before pixel allocation) and normalizes to `64×64` RGBA8 PNG.
pub fn decode_and_normalize_icon_bytes(raw: &[u8]) -> Option<DecodedAppIcon> {
    if raw.is_empty() || (raw.len() as u64) > MAX_SINGLE_ICON_BYTES {
        return None;
    }
    let reader = image::ImageReader::new(std::io::Cursor::new(raw))
        .with_guessed_format()
        .ok()?;
    let (w, h) = reader.into_dimensions().ok()?;
    if !(MIN_ICON_DIMENSION_PX..=MAX_ICON_DIMENSION_PX).contains(&w)
        || !(MIN_ICON_DIMENSION_PX..=MAX_ICON_DIMENSION_PX).contains(&h)
    {
        return None;
    }
    let ratio = (w as f32) / (h as f32);
    if !(0.85..=1.18).contains(&ratio) {
        return None;
    }
    let img = image::ImageReader::new(std::io::Cursor::new(raw))
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    normalize_icon(&img)
}

fn decode_zip_entry_icon<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
) -> Option<DecodedAppIcon> {
    let entry = archive.by_name(name).ok()?;
    if entry.is_dir() || entry.size() == 0 || entry.size() > MAX_SINGLE_ICON_BYTES {
        return None;
    }
    let mut raw = Vec::new();
    if entry
        .take(MAX_SINGLE_ICON_BYTES + 1)
        .read_to_end(&mut raw)
        .is_err()
        || raw.len() as u64 > MAX_SINGLE_ICON_BYTES
    {
        return None;
    }
    decode_and_normalize_icon_bytes(&raw)
}

fn extract_icon_from_archive_with_paths<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    resolved_paths: &[String],
) -> Option<DecodedAppIcon> {
    // 1. Prefer exact paths declared in AndroidManifest.xml + resources.arsc (100% accurate,
    //    including AAPT2-obfuscated paths like `res/aB.png`).
    for path in resolved_paths.iter().take(12) {
        if let Some(icon) = decode_zip_entry_icon(archive, path) {
            return Some(icon);
        }
    }

    // 2. Fallback strictly to explicit launcher icon filenames (NEVER random `res/*.png`).
    let entry_count = archive.len().min(MAX_ZIP_ENTRIES_SCAN);

    let mut candidates: Vec<(i32, usize)> = Vec::new();
    for idx in 0..entry_count {
        let Ok(entry) = archive.by_index_raw(idx) else {
            continue;
        };
        if entry.is_dir() || entry.size() == 0 || entry.size() > MAX_SINGLE_ICON_BYTES {
            continue;
        }
        let Ok(name) = entry.name() else {
            continue;
        };
        if let Some(score) = score_apk_icon_entry(&name) {
            candidates.push((score, idx));
        }
    }

    candidates.sort_by_key(|a| std::cmp::Reverse(a.0));

    for (_, idx) in candidates.into_iter().take(8) {
        let Ok(entry) = archive.by_index(idx) else {
            continue;
        };
        let mut raw = Vec::new();
        if entry
            .take(MAX_SINGLE_ICON_BYTES + 1)
            .read_to_end(&mut raw)
            .is_err()
            || raw.len() as u64 > MAX_SINGLE_ICON_BYTES
        {
            continue;
        }
        if let Some(icon) = decode_and_normalize_icon_bytes(&raw) {
            return Some(icon);
        }
    }

    None
}

fn score_apk_icon_entry(name: &str) -> Option<i32> {
    let ext_ok = Path::new(name)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png") || e.eq_ignore_ascii_case("webp"));
    if !ext_ok {
        return None;
    }
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".9.png") || !lower.starts_with("res/") {
        return None;
    }
    for skip in [
        "monochrome",
        "_background",
        "ic_stat",
        "notification",
        "splash",
        "banner",
        "abc_",
        "mtrl_",
        "design_",
        "common_google",
        "googleg_",
    ] {
        if lower.contains(skip) {
            return None;
        }
    }

    let file_name = lower.rsplit('/').next().unwrap_or("");
    let mut score: i32 = 0;

    if file_name.starts_with("ic_launcher_round") {
        score += 240;
    } else if file_name.starts_with("ic_launcher") && !file_name.contains("foreground") {
        score += 230;
    } else if file_name.starts_with("ic_launcher_foreground") {
        score += 180;
    } else if file_name.starts_with("app_icon")
        || file_name.starts_with("ic_app_icon")
        || file_name.starts_with("ic_app_launcher")
        || file_name == "icon.png"
        || file_name == "icon.webp"
        || file_name == "ic_icon.png"
        || file_name == "ic_icon.webp"
    {
        score += 200;
    } else if lower.contains("mipmap") && file_name.contains("launcher") {
        score += 170;
    } else {
        // Strict rejection of unrelated internal graphics and obfuscated `res/*.png` files
        // when not explicitly referenced by AndroidManifest.xml + resources.arsc.
        return None;
    }

    if lower.contains("xxxhdpi") {
        score += 45;
    } else if lower.contains("xxhdpi") {
        score += 50;
    } else if lower.contains("xhdpi") {
        score += 40;
    } else if lower.contains("hdpi") {
        score += 25;
    } else if lower.contains("mdpi") {
        score += 10;
    } else if lower.contains("anydpi") {
        score += 35;
    }

    if lower.contains("mipmap") {
        score += 20;
    }

    Some(score)
}

fn normalize_icon(img: &image::DynamicImage) -> Option<DecodedAppIcon> {
    let resized = img
        .resize_exact(ICON_NORMALIZED_PX, ICON_NORMALIZED_PX, FilterType::Triangle)
        .to_rgba8();
    let mut png_bytes = Vec::with_capacity(4096);
    let mut cursor = std::io::Cursor::new(&mut png_bytes);
    image::DynamicImage::ImageRgba8(resized.clone())
        .write_to(&mut cursor, image::ImageFormat::Png)
        .ok()?;
    Some(DecodedAppIcon {
        width: ICON_NORMALIZED_PX,
        height: ICON_NORMALIZED_PX,
        rgba: resized.into_raw(),
        png_bytes,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn extracts_highest_dpi_launcher_png_from_synthetic_apk() {
        let dir = tempfile::TempDir::new().unwrap();
        let apk_path = dir.path().join("sample.apk");
        let file = std::fs::File::create(&apk_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();

        let img = image::RgbaImage::from_pixel(48, 48, image::Rgba([0, 122, 255, 255]));
        let mut png_buf = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(
                &mut std::io::Cursor::new(&mut png_buf),
                image::ImageFormat::Png,
            )
            .unwrap();

        zip.start_file("res/mipmap-xxhdpi/ic_launcher.png", opts)
            .unwrap();
        zip.write_all(&png_buf).unwrap();
        zip.finish().unwrap();

        let decoded = extract_icon_from_apk_file(&apk_path).expect("icon should be extracted");
        assert_eq!(decoded.width, ICON_NORMALIZED_PX);
        assert_eq!(decoded.height, ICON_NORMALIZED_PX);
        assert_eq!(
            decoded.rgba.len(),
            (ICON_NORMALIZED_PX * ICON_NORMALIZED_PX * 4) as usize
        );
        assert!(decoded.png_bytes.len() > 8);
    }

    #[test]
    fn rejects_unrelated_obfuscated_res_png_when_manifest_absent() {
        let dir = tempfile::TempDir::new().unwrap();
        let apk_path = dir.path().join("obfuscated_no_manifest.apk");
        let file = std::fs::File::create(&apk_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();

        let img = image::RgbaImage::from_pixel(64, 64, image::Rgba([0, 200, 80, 255]));
        let mut png_buf = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(
                &mut std::io::Cursor::new(&mut png_buf),
                image::ImageFormat::Png,
            )
            .unwrap();

        // Random square graphic in res/ — must NOT be mistaken for an app icon!
        zip.start_file("res/aB.png", opts).unwrap();
        zip.write_all(&png_buf).unwrap();
        zip.finish().unwrap();

        assert!(extract_icon_from_apk_file(&apk_path).is_none());

        // When explicitly declared in preferred_paths (from Manifest+ARSC), it IS extracted.
        let exact = extract_icon_from_split_apk_file(&apk_path, &["res/aB.png".to_string()]);
        assert!(exact.is_some());
    }

    #[test]
    fn icon_cache_key_distinguishes_device_user_package_and_version() {
        let k1 = compute_icon_cache_key_scoped("SER1", 0, "com.example.a", 1000, 10, "1.0");
        let k2 = compute_icon_cache_key_scoped("SER2", 0, "com.example.a", 1000, 10, "1.0");
        let k3 = compute_icon_cache_key_scoped("SER1", 10, "com.example.a", 1000, 10, "1.0");
        let k4 = compute_icon_cache_key_scoped("SER1", 0, "com.example.b", 1000, 10, "1.0");
        let k5 = compute_icon_cache_key_scoped("SER1", 0, "com.example.a", 1000, 10, "2.0");
        assert_ne!(k1, k2);
        assert_ne!(k1, k3);
        assert_ne!(k1, k4);
        assert_ne!(k1, k5);
    }

    #[test]
    fn cached_png_verification_rejects_and_heals_truncated_or_corrupt_files() {
        let dir = tempfile::TempDir::new().unwrap();
        let valid_path = dir.path().join("valid.png");
        let img = image::RgbaImage::from_pixel(64, 64, image::Rgba([10, 120, 240, 255]));
        let mut png_buf = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(
                &mut std::io::Cursor::new(&mut png_buf),
                image::ImageFormat::Png,
            )
            .unwrap();
        std::fs::write(&valid_path, &png_buf).unwrap();

        assert!(verify_cached_icon_png_file(&valid_path));
        assert!(load_cached_icon_png_bytes(&valid_path).is_some());

        // Truncated PNG (valid magic header, missing IEND trailer) must be rejected & deleted.
        let truncated_path = dir.path().join("truncated.png");
        std::fs::write(&truncated_path, &png_buf[..png_buf.len() - 6]).unwrap();
        assert!(!verify_cached_icon_png_file(&truncated_path));
        assert!(!truncated_path.exists());

        // Corrupt bytes with valid length must be rejected & deleted.
        let corrupt_path = dir.path().join("corrupt.png");
        std::fs::write(&corrupt_path, vec![0xAAu8; 128]).unwrap();
        assert!(load_cached_icon_png_bytes(&corrupt_path).is_none());
        assert!(!corrupt_path.exists());

        // Missing file returns false / None cleanly.
        let missing_path = dir.path().join("missing.png");
        assert!(!verify_cached_icon_png_file(&missing_path));
        assert!(load_cached_icon_png_bytes(&missing_path).is_none());
    }

    #[test]
    fn label_cache_key_invalidates_on_apk_locale_and_parser_version() {
        let base = compute_label_cache_key_scoped(
            "SER1",
            0,
            "com.oplus.videoeditor",
            141_024_760,
            100,
            "vi",
            3,
        );
        let diff_size = compute_label_cache_key_scoped(
            "SER1",
            0,
            "com.oplus.videoeditor",
            141_024_761,
            100,
            "vi",
            3,
        );
        let diff_mtime = compute_label_cache_key_scoped(
            "SER1",
            0,
            "com.oplus.videoeditor",
            141_024_760,
            101,
            "vi",
            3,
        );
        let diff_locale = compute_label_cache_key_scoped(
            "SER1",
            0,
            "com.oplus.videoeditor",
            141_024_760,
            100,
            "en",
            3,
        );
        let diff_ver = compute_label_cache_key_scoped(
            "SER1",
            0,
            "com.oplus.videoeditor",
            141_024_760,
            100,
            "vi",
            4,
        );
        assert_ne!(base, diff_size);
        assert_ne!(base, diff_mtime);
        assert_ne!(base, diff_locale);
        assert_ne!(base, diff_ver);
    }

    #[test]
    fn decode_and_normalize_enforces_dimensions_and_aspect_ratio() {
        let ok_img = image::RgbaImage::from_pixel(96, 96, image::Rgba([255, 200, 0, 255]));
        let mut ok_png = Vec::new();
        image::DynamicImage::ImageRgba8(ok_img)
            .write_to(
                &mut std::io::Cursor::new(&mut ok_png),
                image::ImageFormat::Png,
            )
            .unwrap();
        let dec = decode_and_normalize_icon_bytes(&ok_png).expect("96x96 PNG should decode");
        assert_eq!(dec.width, ICON_NORMALIZED_PX);
        assert_eq!(dec.height, ICON_NORMALIZED_PX);

        // Banner aspect ratio (120x32) must be rejected
        let banner = image::RgbaImage::from_pixel(120, 32, image::Rgba([1, 2, 3, 255]));
        let mut banner_png = Vec::new();
        image::DynamicImage::ImageRgba8(banner)
            .write_to(
                &mut std::io::Cursor::new(&mut banner_png),
                image::ImageFormat::Png,
            )
            .unwrap();
        assert!(decode_and_normalize_icon_bytes(&banner_png).is_none());

        // Too small (16x16) must be rejected
        let tiny = image::RgbaImage::from_pixel(16, 16, image::Rgba([1, 2, 3, 255]));
        let mut tiny_png = Vec::new();
        image::DynamicImage::ImageRgba8(tiny)
            .write_to(
                &mut std::io::Cursor::new(&mut tiny_png),
                image::ImageFormat::Png,
            )
            .unwrap();
        assert!(decode_and_normalize_icon_bytes(&tiny_png).is_none());
    }
}
