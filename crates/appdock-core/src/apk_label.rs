//! Pure-Rust Android binary `AndroidManifest.xml` (AXML) + `resources.arsc` (ARSC)
//! application label extractor.
//!
//! Zero external crates beyond `zip`, zero `unsafe`, and strict byte/entry caps to remain
//! immune to malformed APKs and ZIP bombs.

use std::io::{Read, Seek};
use zip::ZipArchive;

const MAX_MANIFEST_BYTES: u64 = 2 * 1024 * 1024;
const MAX_ARSC_BYTES: u64 = 32 * 1024 * 1024;
const MAX_STRING_POOL_COUNT: usize = 500_000;

const RES_STRING_POOL_TYPE: u16 = 0x0001;
const RES_TABLE_TYPE: u16 = 0x0002;
const RES_XML_TYPE: u16 = 0x0003;
const RES_XML_START_ELEMENT_TYPE: u16 = 0x0102;
const RES_XML_RESOURCE_MAP_TYPE: u16 = 0x0180;
const RES_TABLE_PACKAGE_TYPE: u16 = 0x0200;
const RES_TABLE_TYPE_TYPE: u16 = 0x0201;

const ATTR_ANDROID_LABEL_RES_ID: u32 = 0x0101_0001;
const ATTR_ANDROID_ICON_RES_ID: u32 = 0x0101_0002;
const ATTR_ANDROID_DRAWABLE_RES_ID: u32 = 0x0101_0199;
const ATTR_ANDROID_ROUND_ICON_RES_ID: u32 = 0x0101_052c;
const TYPE_REFERENCE: u8 = 0x01;
const TYPE_STRING: u8 = 0x03;

const MAX_ADAPTIVE_XML_BYTES: u64 = 512 * 1024;

const UTF8_FLAG: u32 = 1 << 8;
const FLAG_COMPLEX: u16 = 0x0001;
const TYPE_FLAG_SPARSE: u8 = 0x01;
const TYPE_FLAG_OFFSET16: u8 = 0x02;

#[derive(Debug, Clone, PartialEq, Eq)]
enum ManifestLabel {
    Inline(String),
    ResourceId(u32),
}

/// Extracts the real Android `android:label` from an open APK `ZipArchive`.
///
/// Prefers `preferred_lang` (e.g. `"vi"` or `"en"`) when resolving `@string/...` from
/// `resources.arsc`, cleanly falling back to the default resource configuration.
pub fn extract_app_label_from_archive<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    preferred_lang: &str,
) -> Option<String> {
    let manifest_bytes = read_bounded_entry(archive, "AndroidManifest.xml", MAX_MANIFEST_BYTES)?;
    let label = parse_manifest_application_label(&manifest_bytes)?;
    match label {
        ManifestLabel::Inline(s) => sanitize_label(&s),
        ManifestLabel::ResourceId(res_id) => {
            let arsc_bytes = read_bounded_entry(archive, "resources.arsc", MAX_ARSC_BYTES)?;
            resolve_arsc_string(&arsc_bytes, res_id, preferred_lang, 0)
                .and_then(|s| sanitize_label(&s))
        }
    }
}

/// Extracts exact raster icon archive paths (`.png`/`.webp`) declared by `android:roundIcon`
/// and `android:icon` in `AndroidManifest.xml` + `resources.arsc`, including resolving
/// `<adaptive-icon><foreground android:drawable="..."/></adaptive-icon>` references.
///
/// Returns paths ordered from highest-priority / best DPI to lowest. Works even when AAPT2
/// resource obfuscation renames paths to `res/aB.png`.
pub fn extract_app_icon_paths_from_archive<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
) -> Vec<String> {
    let Some(manifest_bytes) =
        read_bounded_entry(archive, "AndroidManifest.xml", MAX_MANIFEST_BYTES)
    else {
        return Vec::new();
    };
    let icon_refs = parse_manifest_icon_refs(&manifest_bytes);
    if icon_refs.is_empty() {
        return Vec::new();
    }

    let arsc_bytes = read_bounded_entry(archive, "resources.arsc", MAX_ARSC_BYTES);
    let mut raster_candidates: Vec<(i32, String)> = Vec::new();
    let mut xml_candidates: Vec<(i32, String)> = Vec::new();

    for (base_bonus, item) in icon_refs {
        match item {
            ManifestLabel::Inline(path) => {
                classify_icon_path(
                    base_bonus + 100,
                    path,
                    &mut raster_candidates,
                    &mut xml_candidates,
                );
            }
            ManifestLabel::ResourceId(res_id) => {
                if let Some(ref arsc) = arsc_bytes {
                    let resolved = resolve_arsc_all_strings(arsc, res_id, 0);
                    for (density_score, path) in resolved {
                        classify_icon_path(
                            base_bonus + density_score,
                            path,
                            &mut raster_candidates,
                            &mut xml_candidates,
                        );
                    }
                }
            }
        }
    }

    // If an <adaptive-icon> XML was referenced, check its <foreground android:drawable="..."/>
    // for raster PNG/WebP drawables in resources.arsc.
    if let Some(ref arsc) = arsc_bytes {
        xml_candidates.sort_by_key(|(s, _)| std::cmp::Reverse(*s));
        for (xml_bonus, xml_path) in xml_candidates.into_iter().take(4) {
            let Some(xml_bytes) = read_bounded_entry(archive, &xml_path, MAX_ADAPTIVE_XML_BYTES)
            else {
                continue;
            };
            if let Some(fg_ref) = parse_adaptive_icon_foreground(&xml_bytes) {
                match fg_ref {
                    ManifestLabel::Inline(p) => {
                        if is_raster_path(&p) {
                            raster_candidates.push((xml_bonus - 25, p));
                        }
                    }
                    ManifestLabel::ResourceId(fg_id) => {
                        for (density_score, p) in resolve_arsc_all_strings(arsc, fg_id, 0) {
                            if is_raster_path(&p) {
                                raster_candidates.push((xml_bonus - 25 + density_score, p));
                            }
                        }
                    }
                }
            }
        }
    }

    raster_candidates.sort_by_key(|(s, _)| std::cmp::Reverse(*s));
    let mut out = Vec::new();
    for (_, path) in raster_candidates {
        if !out.contains(&path) {
            out.push(path);
        }
    }
    out
}

fn is_raster_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".9.png") {
        return false;
    }
    std::path::Path::new(path)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png") || ext.eq_ignore_ascii_case("webp"))
}

fn classify_icon_path(
    score: i32,
    path: String,
    rasters: &mut Vec<(i32, String)>,
    xmls: &mut Vec<(i32, String)>,
) {
    if is_raster_path(&path) {
        rasters.push((score, path));
    } else if std::path::Path::new(&path)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("xml"))
    {
        xmls.push((score, path));
    }
}

fn read_bounded_entry<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
    max_bytes: u64,
) -> Option<Vec<u8>> {
    let entry = archive.by_name(name).ok()?;
    if entry.is_dir() || entry.size() == 0 || entry.size() > max_bytes {
        return None;
    }
    let mut buf = Vec::with_capacity((entry.size() as usize).min(1024 * 1024));
    entry.take(max_bytes + 1).read_to_end(&mut buf).ok()?;
    if buf.len() as u64 > max_bytes {
        return None;
    }
    Some(buf)
}

fn sanitize_label(raw: &str) -> Option<String> {
    let clean: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let trimmed = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.is_empty() || trimmed.len() > 120 {
        return None;
    }
    // Reject unresolved resource references or class/package-looking noise.
    if trimmed.starts_with('@') || trimmed.starts_with("res/") {
        return None;
    }
    Some(trimmed)
}

fn read_u16(data: &[u8], off: usize) -> Option<u16> {
    let bytes: [u8; 2] = data.get(off..off + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(bytes))
}

fn read_u32(data: &[u8], off: usize) -> Option<u32> {
    let bytes: [u8; 4] = data.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

fn read_i32(data: &[u8], off: usize) -> Option<i32> {
    let bytes: [u8; 4] = data.get(off..off + 4)?.try_into().ok()?;
    Some(i32::from_le_bytes(bytes))
}

/// Lazy random-access view into an Android `ResStringPool` chunk.
struct StringPool<'a> {
    chunk: &'a [u8],
    header_size: usize,
    string_count: usize,
    is_utf8: bool,
    strings_start: usize,
}

impl<'a> StringPool<'a> {
    fn parse(chunk: &'a [u8]) -> Option<Self> {
        let header_size = read_u16(chunk, 2)? as usize;
        if header_size < 28 || header_size > chunk.len() {
            return None;
        }
        let string_count = read_u32(chunk, 8)? as usize;
        if string_count > MAX_STRING_POOL_COUNT {
            return None;
        }
        let flags = read_u32(chunk, 16)?;
        let strings_start = read_u32(chunk, 20)? as usize;
        if strings_start > chunk.len() {
            return None;
        }
        // Validate offset table fits inside chunk.
        let offsets_end = header_size.checked_add(string_count.checked_mul(4)?)?;
        if offsets_end > chunk.len() {
            return None;
        }
        Some(Self {
            chunk,
            header_size,
            string_count,
            is_utf8: (flags & UTF8_FLAG) != 0,
            strings_start,
        })
    }

    fn get(&self, idx: usize) -> Option<String> {
        if idx >= self.string_count {
            return None;
        }
        let rel_off = read_u32(self.chunk, self.header_size + idx * 4)? as usize;
        let pos = self.strings_start.checked_add(rel_off)?;
        if pos >= self.chunk.len() {
            return None;
        }
        if self.is_utf8 {
            decode_utf8_pool_string(&self.chunk[pos..])
        } else {
            decode_utf16_pool_string(&self.chunk[pos..])
        }
    }
}

fn decode_utf8_pool_string(slice: &[u8]) -> Option<String> {
    // Skip UTF-16 char length (1 or 2 bytes)
    let first = *slice.first()?;
    let idx = if (first & 0x80) != 0 { 2 } else { 1 };
    let b0 = *slice.get(idx)?;
    let (byte_len, data_start) = if (b0 & 0x80) != 0 {
        let b1 = *slice.get(idx + 1)?;
        ((((b0 & 0x7f) as usize) << 8) | (b1 as usize), idx + 2)
    } else {
        (b0 as usize, idx + 1)
    };
    let bytes = slice.get(data_start..data_start.checked_add(byte_len)?)?;
    Some(String::from_utf8_lossy(bytes).into_owned())
}

fn decode_utf16_pool_string(slice: &[u8]) -> Option<String> {
    let w0 = read_u16(slice, 0)?;
    let (char_len, data_start): (usize, usize) = if (w0 & 0x8000) != 0 {
        let w1 = read_u16(slice, 2)?;
        ((((w0 & 0x7fff) as usize) << 16) | (w1 as usize), 4)
    } else {
        (w0 as usize, 2)
    };
    let byte_len = char_len.checked_mul(2)?;
    let bytes = slice.get(data_start..data_start.checked_add(byte_len)?)?;
    let mut units = Vec::with_capacity(char_len.min(256));
    for pair in bytes.as_chunks::<2>().0 {
        units.push(u16::from_le_bytes(*pair));
    }
    Some(String::from_utf16_lossy(&units))
}

fn parse_manifest_application_label(data: &[u8]) -> Option<ManifestLabel> {
    if data.len() < 8 {
        return None;
    }
    let root_type = read_u16(data, 0)?;
    if root_type != RES_XML_TYPE {
        return None;
    }
    let root_header = read_u16(data, 2)? as usize;
    let root_size = (read_u32(data, 4)? as usize).min(data.len());
    if root_header < 8 || root_header > root_size {
        return None;
    }

    let mut strings: Option<StringPool<'_>> = None;
    let mut res_map: Vec<u32> = Vec::new();
    let mut fallback_activity_label: Option<ManifestLabel> = None;

    let mut pos = root_header;
    while pos + 8 <= root_size {
        let chunk_type = read_u16(data, pos)?;
        let header_size = read_u16(data, pos + 2)? as usize;
        let chunk_size = read_u32(data, pos + 4)? as usize;
        if chunk_size < 8 || header_size < 8 || chunk_size < header_size {
            break;
        }
        let end = pos.checked_add(chunk_size)?;
        if end > root_size {
            break;
        }
        let chunk = &data[pos..end];

        match chunk_type {
            RES_STRING_POOL_TYPE if strings.is_none() => {
                strings = StringPool::parse(chunk);
            }
            RES_XML_RESOURCE_MAP_TYPE => {
                let body = chunk.get(header_size..)?;
                res_map.clear();
                for w in body.as_chunks::<4>().0 {
                    res_map.push(u32::from_le_bytes(*w));
                }
            }
            RES_XML_START_ELEMENT_TYPE => {
                if let Some(ref pool) = strings
                    && let Some(ext) = chunk.get(header_size..)
                    && ext.len() >= 20
                {
                    let name_idx = read_i32(ext, 4)?;
                    let elem_name = usize::try_from(name_idx)
                        .ok()
                        .and_then(|i| pool.get(i))
                        .unwrap_or_default();

                    if elem_name == "application" || elem_name == "activity" {
                        let attr_start = read_u16(ext, 8)? as usize;
                        let attr_size = read_u16(ext, 10)? as usize;
                        let attr_count = read_u16(ext, 12)? as usize;
                        if attr_size >= 20 && attr_count <= 256 {
                            for i in 0..attr_count {
                                let off = attr_start.saturating_add(i.saturating_mul(attr_size));
                                let Some(attr) = ext.get(off..off + 20) else {
                                    break;
                                };
                                let attr_name_idx = read_i32(attr, 4)?;
                                let Ok(uidx) = usize::try_from(attr_name_idx) else {
                                    continue;
                                };
                                let is_label_attr = res_map
                                    .get(uidx)
                                    .is_some_and(|&id| id == ATTR_ANDROID_LABEL_RES_ID)
                                    || pool.get(uidx).is_some_and(|n| n == "label");
                                if !is_label_attr {
                                    continue;
                                }

                                let raw_val = read_i32(attr, 8)?;
                                let data_type = attr[15];
                                let data_val = read_u32(attr, 16)?;
                                let parsed = match data_type {
                                    TYPE_STRING => {
                                        let str_idx = usize::try_from(raw_val)
                                            .ok()
                                            .unwrap_or(data_val as usize);
                                        pool.get(str_idx).map(ManifestLabel::Inline)
                                    }
                                    TYPE_REFERENCE if data_val != 0 => {
                                        Some(ManifestLabel::ResourceId(data_val))
                                    }
                                    _ => None,
                                };

                                if let Some(lbl) = parsed {
                                    if elem_name == "application" {
                                        return Some(lbl);
                                    }
                                    if fallback_activity_label.is_none() {
                                        fallback_activity_label = Some(lbl);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }

        pos = end;
    }

    fallback_activity_label
}

/// Parses `android:icon` and `android:roundIcon` attributes from `<application>` (with fallback
/// to the first `<activity>`). Returns `(priority_bonus, ManifestLabel)` pairs.
fn parse_manifest_icon_refs(data: &[u8]) -> Vec<(i32, ManifestLabel)> {
    if data.len() < 8 {
        return Vec::new();
    }
    let Some(root_type) = read_u16(data, 0) else {
        return Vec::new();
    };
    if root_type != RES_XML_TYPE {
        return Vec::new();
    }
    let Some(root_header) = read_u16(data, 2).map(usize::from) else {
        return Vec::new();
    };
    let Some(root_size) = read_u32(data, 4).map(|v| (v as usize).min(data.len())) else {
        return Vec::new();
    };
    if root_header < 8 || root_header > root_size {
        return Vec::new();
    }

    let mut strings: Option<StringPool<'_>> = None;
    let mut res_map: Vec<u32> = Vec::new();
    let mut app_icons: Vec<(i32, ManifestLabel)> = Vec::new();
    let mut activity_icons: Vec<(i32, ManifestLabel)> = Vec::new();

    let mut pos = root_header;
    while pos + 8 <= root_size {
        let Some(chunk_type) = read_u16(data, pos) else {
            break;
        };
        let Some(header_size) = read_u16(data, pos + 2).map(usize::from) else {
            break;
        };
        let Some(chunk_size) = read_u32(data, pos + 4).map(|v| v as usize) else {
            break;
        };
        if chunk_size < 8 || header_size < 8 || chunk_size < header_size {
            break;
        }
        let Some(end) = pos.checked_add(chunk_size) else {
            break;
        };
        if end > root_size {
            break;
        }
        let chunk = &data[pos..end];

        match chunk_type {
            RES_STRING_POOL_TYPE if strings.is_none() => {
                strings = StringPool::parse(chunk);
            }
            RES_XML_RESOURCE_MAP_TYPE => {
                if let Some(body) = chunk.get(header_size..) {
                    res_map.clear();
                    for w in body.as_chunks::<4>().0 {
                        res_map.push(u32::from_le_bytes(*w));
                    }
                }
            }
            RES_XML_START_ELEMENT_TYPE => {
                if let Some(ref pool) = strings
                    && let Some(ext) = chunk.get(header_size..)
                    && ext.len() >= 20
                {
                    let name_idx = read_i32(ext, 4).unwrap_or(-1);
                    let elem_name = usize::try_from(name_idx)
                        .ok()
                        .and_then(|i| pool.get(i))
                        .unwrap_or_default();

                    if elem_name == "application"
                        || (elem_name == "activity" && activity_icons.is_empty())
                    {
                        let attr_start = read_u16(ext, 8).unwrap_or(0) as usize;
                        let attr_size = read_u16(ext, 10).unwrap_or(0) as usize;
                        let attr_count = read_u16(ext, 12).unwrap_or(0) as usize;
                        if attr_size >= 20 && attr_count <= 256 {
                            for i in 0..attr_count {
                                let off = attr_start.saturating_add(i.saturating_mul(attr_size));
                                let Some(attr) = ext.get(off..off + 20) else {
                                    break;
                                };
                                let attr_name_idx = read_i32(attr, 4).unwrap_or(-1);
                                let Ok(uidx) = usize::try_from(attr_name_idx) else {
                                    continue;
                                };
                                let res_id_opt = res_map.get(uidx).copied();
                                let name_opt = pool.get(uidx);

                                let is_icon = res_id_opt == Some(ATTR_ANDROID_ICON_RES_ID)
                                    || name_opt.as_deref() == Some("icon");
                                let is_round = res_id_opt == Some(ATTR_ANDROID_ROUND_ICON_RES_ID)
                                    || name_opt.as_deref() == Some("roundIcon");
                                if !is_icon && !is_round {
                                    continue;
                                }

                                let raw_val = read_i32(attr, 8).unwrap_or(-1);
                                let data_type = attr[15];
                                let data_val = read_u32(attr, 16).unwrap_or(0);
                                let parsed = match data_type {
                                    TYPE_STRING => {
                                        let str_idx = usize::try_from(raw_val)
                                            .ok()
                                            .unwrap_or(data_val as usize);
                                        pool.get(str_idx).map(ManifestLabel::Inline)
                                    }
                                    TYPE_REFERENCE if data_val != 0 => {
                                        Some(ManifestLabel::ResourceId(data_val))
                                    }
                                    _ => None,
                                };

                                if let Some(val) = parsed {
                                    let bonus = if is_round { 320 } else { 300 };
                                    if elem_name == "application" {
                                        app_icons.push((bonus, val));
                                    } else {
                                        activity_icons.push((bonus - 50, val));
                                    }
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }

        pos = end;
    }

    if app_icons.is_empty() {
        activity_icons
    } else {
        app_icons
    }
}

/// Parses a binary Android `<adaptive-icon>` XML and returns the `<foreground android:drawable="..."/>`
/// resource reference (if present).
fn parse_adaptive_icon_foreground(data: &[u8]) -> Option<ManifestLabel> {
    if data.len() < 8 || read_u16(data, 0)? != RES_XML_TYPE {
        return None;
    }
    let root_header = read_u16(data, 2)? as usize;
    let root_size = (read_u32(data, 4)? as usize).min(data.len());
    if root_header < 8 || root_header > root_size {
        return None;
    }

    let mut strings: Option<StringPool<'_>> = None;
    let mut res_map: Vec<u32> = Vec::new();
    let mut saw_adaptive = false;

    let mut pos = root_header;
    while pos + 8 <= root_size {
        let chunk_type = read_u16(data, pos)?;
        let header_size = read_u16(data, pos + 2)? as usize;
        let chunk_size = read_u32(data, pos + 4)? as usize;
        if chunk_size < 8 || header_size < 8 || chunk_size < header_size {
            break;
        }
        let end = pos.checked_add(chunk_size)?;
        if end > root_size {
            break;
        }
        let chunk = &data[pos..end];

        match chunk_type {
            RES_STRING_POOL_TYPE if strings.is_none() => {
                strings = StringPool::parse(chunk);
            }
            RES_XML_RESOURCE_MAP_TYPE => {
                if let Some(body) = chunk.get(header_size..) {
                    res_map.clear();
                    for w in body.as_chunks::<4>().0 {
                        res_map.push(u32::from_le_bytes(*w));
                    }
                }
            }
            RES_XML_START_ELEMENT_TYPE => {
                if let Some(ref pool) = strings
                    && let Some(ext) = chunk.get(header_size..)
                    && ext.len() >= 20
                {
                    let name_idx = read_i32(ext, 4).unwrap_or(-1);
                    let elem_name = usize::try_from(name_idx)
                        .ok()
                        .and_then(|i| pool.get(i))
                        .unwrap_or_default();
                    if elem_name == "adaptive-icon" {
                        saw_adaptive = true;
                    } else if saw_adaptive && elem_name == "foreground" {
                        let attr_start = read_u16(ext, 8).unwrap_or(0) as usize;
                        let attr_size = read_u16(ext, 10).unwrap_or(0) as usize;
                        let attr_count = read_u16(ext, 12).unwrap_or(0) as usize;
                        if attr_size >= 20 && attr_count <= 64 {
                            for i in 0..attr_count {
                                let off = attr_start.saturating_add(i.saturating_mul(attr_size));
                                let Some(attr) = ext.get(off..off + 20) else {
                                    break;
                                };
                                let attr_name_idx = read_i32(attr, 4).unwrap_or(-1);
                                let Ok(uidx) = usize::try_from(attr_name_idx) else {
                                    continue;
                                };
                                let is_drawable = res_map
                                    .get(uidx)
                                    .is_some_and(|&id| id == ATTR_ANDROID_DRAWABLE_RES_ID)
                                    || pool.get(uidx).is_some_and(|n| n == "drawable");
                                if !is_drawable {
                                    continue;
                                }
                                let raw_val = read_i32(attr, 8).unwrap_or(-1);
                                let data_type = attr[15];
                                let data_val = read_u32(attr, 16).unwrap_or(0);
                                match data_type {
                                    TYPE_STRING => {
                                        let str_idx = usize::try_from(raw_val)
                                            .ok()
                                            .unwrap_or(data_val as usize);
                                        return pool.get(str_idx).map(ManifestLabel::Inline);
                                    }
                                    TYPE_REFERENCE if data_val != 0 => {
                                        return Some(ManifestLabel::ResourceId(data_val));
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }

        pos = end;
    }

    None
}

/// Resolves ALL configuration string entries for a resource ID (such as mipmap/drawable icon paths
/// across `mdpi`/`hdpi`/`xhdpi`/`xxhdpi`/`xxxhdpi`/`anydpi`) scored by pixel density.
fn resolve_arsc_all_strings(data: &[u8], res_id: u32, depth: u8) -> Vec<(i32, String)> {
    if depth >= 4 || data.len() < 12 {
        return Vec::new();
    }
    if read_u16(data, 0) != Some(RES_TABLE_TYPE) {
        return Vec::new();
    }
    let Some(root_header) = read_u16(data, 2).map(usize::from) else {
        return Vec::new();
    };
    let Some(root_size) = read_u32(data, 4).map(|v| (v as usize).min(data.len())) else {
        return Vec::new();
    };
    if root_header < 12 || root_header > root_size {
        return Vec::new();
    }

    let target_pkg = (res_id >> 24) & 0xff;
    let target_type = ((res_id >> 16) & 0xff) as u8;
    let target_entry = (res_id & 0xffff) as usize;

    let mut global_strings: Option<StringPool<'_>> = None;
    let mut results: Vec<(i32, String)> = Vec::new();
    let mut refs_to_follow: Vec<u32> = Vec::new();

    let mut pos = root_header;
    while pos + 8 <= root_size {
        let Some(chunk_type) = read_u16(data, pos) else {
            break;
        };
        let Some(header_size) = read_u16(data, pos + 2).map(usize::from) else {
            break;
        };
        let Some(chunk_size) = read_u32(data, pos + 4).map(|v| v as usize) else {
            break;
        };
        if chunk_size < 8 || header_size < 8 || chunk_size < header_size {
            break;
        }
        let Some(end) = pos.checked_add(chunk_size) else {
            break;
        };
        if end > root_size {
            break;
        }
        let chunk = &data[pos..end];

        match chunk_type {
            RES_STRING_POOL_TYPE if global_strings.is_none() => {
                global_strings = StringPool::parse(chunk);
            }
            RES_TABLE_PACKAGE_TYPE => {
                if read_u32(chunk, 8) == Some(target_pkg)
                    && let Some(pool) = global_strings.as_ref()
                {
                    let mut sub = header_size;
                    while sub + 8 <= chunk.len() {
                        let Some(sub_type) = read_u16(chunk, sub) else {
                            break;
                        };
                        let Some(sub_hdr) = read_u16(chunk, sub + 2).map(usize::from) else {
                            break;
                        };
                        let Some(sub_sz) = read_u32(chunk, sub + 4).map(|v| v as usize) else {
                            break;
                        };
                        if sub_sz < 8 || sub_hdr < 8 || sub_sz < sub_hdr {
                            break;
                        }
                        let Some(sub_end) = sub.checked_add(sub_sz) else {
                            break;
                        };
                        if sub_end > chunk.len() {
                            break;
                        }
                        if sub_type == RES_TABLE_TYPE_TYPE {
                            let tc = &chunk[sub..sub_end];
                            if tc.len() >= 28 && tc[8] == target_type {
                                let flags = tc[9];
                                let entry_count = read_u32(tc, 12).unwrap_or(0) as usize;
                                let entries_start = read_u32(tc, 16).unwrap_or(0) as usize;
                                if let Some(entry_rel_off) = lookup_type_entry_offset(
                                    tc,
                                    sub_hdr,
                                    flags,
                                    entry_count,
                                    target_entry,
                                ) && let Some(entry_abs) =
                                    entries_start.checked_add(entry_rel_off)
                                    && let Some(val) = read_simple_entry_value(tc, entry_abs, pool)
                                {
                                    let dscore = score_res_table_density(tc);
                                    match val {
                                        ResolvedValue::String(s) => results.push((dscore, s)),
                                        ResolvedValue::Reference(next_id)
                                            if next_id != res_id
                                                && next_id != 0
                                                && !refs_to_follow.contains(&next_id) =>
                                        {
                                            refs_to_follow.push(next_id);
                                        }
                                        ResolvedValue::Reference(_) => {}
                                    }
                                }
                            }
                        }
                        sub = sub_end;
                    }
                }
            }
            _ => {}
        }

        pos = end;
    }

    for next_id in refs_to_follow.into_iter().take(4) {
        results.extend(resolve_arsc_all_strings(data, next_id, depth + 1));
    }
    results
}

fn score_res_table_density(type_chunk: &[u8]) -> i32 {
    // ResTable_config at offset 20: +0 size(u32), +14 density(u16)
    let Some(cfg) = type_chunk.get(20..) else {
        return 0;
    };
    let cfg_size = read_u32(cfg, 0).unwrap_or(0) as usize;
    if cfg_size < 16 || cfg.len() < 16 {
        return 25;
    }
    let density = read_u16(cfg, 14).unwrap_or(0);
    match density {
        480 => 65,   // xxhdpi (ideal for 64x64)
        640 => 60,   // xxxhdpi
        320 => 55,   // xhdpi
        240 => 40,   // hdpi
        160 => 25,   // mdpi
        0 => 30,     // default
        65534 => 15, // anydpi (often XML)
        _ => 20,
    }
}

fn resolve_arsc_string(
    data: &[u8],
    res_id: u32,
    preferred_lang: &str,
    depth: u8,
) -> Option<String> {
    if depth >= 4 || data.len() < 12 {
        return None;
    }
    if read_u16(data, 0)? != RES_TABLE_TYPE {
        return None;
    }
    let root_header = read_u16(data, 2)? as usize;
    let root_size = (read_u32(data, 4)? as usize).min(data.len());
    if root_header < 12 || root_header > root_size {
        return None;
    }

    let target_pkg = (res_id >> 24) & 0xff;
    let target_type = ((res_id >> 16) & 0xff) as u8;
    let target_entry = (res_id & 0xffff) as usize;
    let pref_lang = preferred_lang.get(..2).unwrap_or(preferred_lang);

    let mut global_strings: Option<StringPool<'_>> = None;
    let mut best: Option<(i32, ResolvedValue)> = None;

    let mut pos = root_header;
    while pos + 8 <= root_size {
        let chunk_type = read_u16(data, pos)?;
        let header_size = read_u16(data, pos + 2)? as usize;
        let chunk_size = read_u32(data, pos + 4)? as usize;
        if chunk_size < 8 || header_size < 8 || chunk_size < header_size {
            break;
        }
        let end = pos.checked_add(chunk_size)?;
        if end > root_size {
            break;
        }
        let chunk = &data[pos..end];

        match chunk_type {
            RES_STRING_POOL_TYPE if global_strings.is_none() => {
                global_strings = StringPool::parse(chunk);
            }
            RES_TABLE_PACKAGE_TYPE => {
                let pkg_id = read_u32(chunk, 8)?;
                if pkg_id == target_pkg {
                    scan_package_chunk_for_entry(
                        chunk,
                        header_size,
                        target_type,
                        target_entry,
                        pref_lang,
                        global_strings.as_ref(),
                        &mut best,
                    );
                }
            }
            _ => {}
        }

        pos = end;
    }

    match best?.1 {
        ResolvedValue::String(s) => Some(s),
        ResolvedValue::Reference(next_id) if next_id != res_id && next_id != 0 => {
            resolve_arsc_string(data, next_id, preferred_lang, depth + 1)
        }
        ResolvedValue::Reference(_) => None,
    }
}

enum ResolvedValue {
    String(String),
    Reference(u32),
}

fn scan_package_chunk_for_entry(
    pkg_chunk: &[u8],
    pkg_header_size: usize,
    target_type: u8,
    target_entry: usize,
    pref_lang: &str,
    global_strings: Option<&StringPool<'_>>,
    best: &mut Option<(i32, ResolvedValue)>,
) {
    let Some(pool) = global_strings else {
        return;
    };
    let mut pos = pkg_header_size;
    while pos + 8 <= pkg_chunk.len() {
        let Some(chunk_type) = read_u16(pkg_chunk, pos) else {
            break;
        };
        let Some(header_size) = read_u16(pkg_chunk, pos + 2).map(usize::from) else {
            break;
        };
        let Some(chunk_size) = read_u32(pkg_chunk, pos + 4).map(|v| v as usize) else {
            break;
        };
        if chunk_size < 8 || header_size < 8 || chunk_size < header_size {
            break;
        }
        let Some(end) = pos.checked_add(chunk_size) else {
            break;
        };
        if end > pkg_chunk.len() {
            break;
        }

        if chunk_type == RES_TABLE_TYPE_TYPE {
            let tc = &pkg_chunk[pos..end];
            if tc.len() >= 28 && tc[8] == target_type {
                let flags = tc[9];
                let entry_count = read_u32(tc, 12).unwrap_or(0) as usize;
                let entries_start = read_u32(tc, 16).unwrap_or(0) as usize;
                let score = score_res_table_config(tc, pref_lang);

                if let Some(entry_rel_off) =
                    lookup_type_entry_offset(tc, header_size, flags, entry_count, target_entry)
                    && let Some(entry_abs) = entries_start.checked_add(entry_rel_off)
                    && let Some(val) = read_simple_entry_value(tc, entry_abs, pool)
                {
                    let replace = best.as_ref().is_none_or(|(s, _)| score > *s);
                    if replace {
                        *best = Some((score, val));
                    }
                }
            }
        }

        pos = end;
    }
}

fn score_res_table_config(type_chunk: &[u8], pref_lang: &str) -> i32 {
    // ResTable_config starts at offset 20:
    // +0: size(u32), +4: imsi(u32), +8: language([u8;2]), +10: country([u8;2])
    let Some(cfg) = type_chunk.get(20..) else {
        return 0;
    };
    let cfg_size = read_u32(cfg, 0).unwrap_or(0) as usize;
    if cfg_size < 12 || cfg.len() < 12 {
        return 40;
    }
    let lang = decode_config_two_char(cfg[8], cfg[9]);
    let country = decode_config_two_char(cfg[10], cfg[11]);

    let mut score = if !pref_lang.is_empty() && lang.eq_ignore_ascii_case(pref_lang) {
        120
    } else if lang.is_empty() {
        60
    } else if lang.eq_ignore_ascii_case("en") {
        40
    } else {
        10
    };

    if country.is_empty() {
        score += 5;
    }
    score
}

fn decode_config_two_char(b0: u8, b1: u8) -> String {
    if b0 == 0 && b1 == 0 {
        return String::new();
    }
    if (b0 & 0x80) == 0 && b0.is_ascii_alphabetic() && b1.is_ascii_alphabetic() {
        return format!("{}{}", b0 as char, b1 as char);
    }
    String::new()
}

fn lookup_type_entry_offset(
    tc: &[u8],
    header_size: usize,
    flags: u8,
    entry_count: usize,
    target_entry: usize,
) -> Option<usize> {
    if (flags & TYPE_FLAG_SPARSE) != 0 {
        // Each sparse entry is (index: u16, offset_div_4: u16).
        let max_scan = entry_count.min(65_536);
        for i in 0..max_scan {
            let off = header_size.checked_add(i * 4)?;
            let idx = read_u16(tc, off)? as usize;
            if idx == target_entry {
                let off16 = read_u16(tc, off + 2)?;
                if off16 == 0xffff {
                    return None;
                }
                return Some((off16 as usize) * 4);
            }
        }
        None
    } else if (flags & TYPE_FLAG_OFFSET16) != 0 {
        if target_entry >= entry_count {
            return None;
        }
        let off = header_size.checked_add(target_entry * 2)?;
        let off16 = read_u16(tc, off)?;
        if off16 == 0xffff {
            return None;
        }
        Some((off16 as usize) * 4)
    } else {
        if target_entry >= entry_count {
            return None;
        }
        let off = header_size.checked_add(target_entry * 4)?;
        let off32 = read_u32(tc, off)?;
        if off32 == 0xffff_ffff {
            return None;
        }
        Some(off32 as usize)
    }
}

fn read_simple_entry_value(
    tc: &[u8],
    entry_abs: usize,
    pool: &StringPool<'_>,
) -> Option<ResolvedValue> {
    let entry_size = read_u16(tc, entry_abs)? as usize;
    let entry_flags = read_u16(tc, entry_abs + 2)?;
    if entry_size < 8 || (entry_flags & FLAG_COMPLEX) != 0 {
        return None;
    }
    let val_off = entry_abs.checked_add(entry_size)?;
    let val_bytes = tc.get(val_off..val_off + 8)?;
    let data_type = val_bytes[3];
    let data = u32::from_le_bytes([val_bytes[4], val_bytes[5], val_bytes[6], val_bytes[7]]);
    match data_type {
        TYPE_STRING => {
            let s = pool.get(data as usize)?;
            if s.trim().is_empty() {
                None
            } else {
                Some(ResolvedValue::String(s))
            }
        }
        TYPE_REFERENCE if data != 0 => Some(ResolvedValue::Reference(data)),
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    fn build_utf8_string_pool(strings: &[&str]) -> Vec<u8> {
        let mut str_data = Vec::new();
        let mut offsets = Vec::with_capacity(strings.len());
        for s in strings {
            offsets.push(str_data.len() as u32);
            let utf16_len = s.encode_utf16().count();
            let utf8_len = s.len();
            assert!(utf16_len < 128 && utf8_len < 128);
            str_data.push(utf16_len as u8);
            str_data.push(utf8_len as u8);
            str_data.extend_from_slice(s.as_bytes());
            str_data.push(0);
        }
        while !str_data.len().is_multiple_of(4) {
            str_data.push(0);
        }
        let header_size = 28u16;
        let strings_start = u32::from(header_size) + (strings.len() as u32) * 4;
        let chunk_size = strings_start + str_data.len() as u32;

        let mut out = Vec::with_capacity(chunk_size as usize);
        out.extend_from_slice(&RES_STRING_POOL_TYPE.to_le_bytes());
        out.extend_from_slice(&header_size.to_le_bytes());
        out.extend_from_slice(&chunk_size.to_le_bytes());
        out.extend_from_slice(&(strings.len() as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes()); // style_count
        out.extend_from_slice(&UTF8_FLAG.to_le_bytes());
        out.extend_from_slice(&strings_start.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes()); // styles_start
        for off in offsets {
            out.extend_from_slice(&off.to_le_bytes());
        }
        out.extend_from_slice(&str_data);
        out
    }

    fn build_synthetic_axml(label_type: u8, label_data: u32, inline_str: Option<&str>) -> Vec<u8> {
        let mut strs = vec!["label", "application"];
        let raw_val: i32 = if let Some(s) = inline_str {
            strs.push(s);
            2
        } else {
            -1
        };
        let pool = build_utf8_string_pool(&strs);

        // Resource map mapping index 0 ("label") -> ATTR_ANDROID_LABEL_RES_ID
        let mut res_map = Vec::new();
        res_map.extend_from_slice(&RES_XML_RESOURCE_MAP_TYPE.to_le_bytes());
        res_map.extend_from_slice(&8u16.to_le_bytes());
        res_map.extend_from_slice(&12u32.to_le_bytes());
        res_map.extend_from_slice(&ATTR_ANDROID_LABEL_RES_ID.to_le_bytes());

        // StartElement <application android:label=...>
        let mut elem = Vec::new();
        let elem_size = 16u32 + 20 + 20;
        elem.extend_from_slice(&RES_XML_START_ELEMENT_TYPE.to_le_bytes());
        elem.extend_from_slice(&16u16.to_le_bytes());
        elem.extend_from_slice(&elem_size.to_le_bytes());
        elem.extend_from_slice(&1u32.to_le_bytes()); // line
        elem.extend_from_slice(&(-1i32).to_le_bytes()); // comment
        // attrExt (20 bytes)
        elem.extend_from_slice(&(-1i32).to_le_bytes()); // ns
        elem.extend_from_slice(&1i32.to_le_bytes()); // name = "application"
        elem.extend_from_slice(&20u16.to_le_bytes()); // attr_start
        elem.extend_from_slice(&20u16.to_le_bytes()); // attr_size
        elem.extend_from_slice(&1u16.to_le_bytes()); // attr_count
        elem.extend_from_slice(&0u16.to_le_bytes());
        elem.extend_from_slice(&0u16.to_le_bytes());
        elem.extend_from_slice(&0u16.to_le_bytes());
        // attribute (20 bytes)
        elem.extend_from_slice(&(-1i32).to_le_bytes()); // ns
        elem.extend_from_slice(&0i32.to_le_bytes()); // name = "label"
        elem.extend_from_slice(&raw_val.to_le_bytes());
        elem.extend_from_slice(&8u16.to_le_bytes()); // typed value size
        elem.push(0); // res0
        elem.push(label_type);
        elem.extend_from_slice(&label_data.to_le_bytes());

        let total = 8u32 + (pool.len() + res_map.len() + elem.len()) as u32;
        let mut xml = Vec::with_capacity(total as usize);
        xml.extend_from_slice(&RES_XML_TYPE.to_le_bytes());
        xml.extend_from_slice(&8u16.to_le_bytes());
        xml.extend_from_slice(&total.to_le_bytes());
        xml.extend_from_slice(&pool);
        xml.extend_from_slice(&res_map);
        xml.extend_from_slice(&elem);
        xml
    }

    fn build_type_chunk(type_id: u8, lang: [u8; 2], str_idx: u32, use_offset16: bool) -> Vec<u8> {
        let header_size = 68u16; // 20 + 48 config
        let offsets_bytes = 4usize; // 1 entry padded to 4 bytes
        let entries_start = u32::from(header_size) + offsets_bytes as u32;
        let entry_bytes = 16u32; // 8-byte ResTable_entry + 8-byte Res_value
        let chunk_size = entries_start + entry_bytes;

        let mut tc = vec![0u8; chunk_size as usize];
        tc[0..2].copy_from_slice(&RES_TABLE_TYPE_TYPE.to_le_bytes());
        tc[2..4].copy_from_slice(&header_size.to_le_bytes());
        tc[4..8].copy_from_slice(&chunk_size.to_le_bytes());
        tc[8] = type_id;
        tc[9] = if use_offset16 { TYPE_FLAG_OFFSET16 } else { 0 };
        tc[12..16].copy_from_slice(&1u32.to_le_bytes()); // entry_count = 1
        tc[16..20].copy_from_slice(&entries_start.to_le_bytes());
        // config at 20: size=48, language at +8
        tc[20..24].copy_from_slice(&48u32.to_le_bytes());
        tc[28] = lang[0];
        tc[29] = lang[1];
        // offset table at 68: entry 0 -> offset 0
        if use_offset16 {
            tc[68..70].copy_from_slice(&0u16.to_le_bytes());
        } else {
            tc[68..72].copy_from_slice(&0u32.to_le_bytes());
        }
        // entry at entries_start
        let e = entries_start as usize;
        tc[e..e + 2].copy_from_slice(&8u16.to_le_bytes()); // entry_size
        tc[e + 2..e + 4].copy_from_slice(&0u16.to_le_bytes()); // flags
        tc[e + 4..e + 8].copy_from_slice(&0u32.to_le_bytes()); // key
        // Res_value at e+8
        tc[e + 8..e + 10].copy_from_slice(&8u16.to_le_bytes());
        tc[e + 10] = 0;
        tc[e + 11] = TYPE_STRING;
        tc[e + 12..e + 16].copy_from_slice(&str_idx.to_le_bytes());
        tc
    }

    fn build_synthetic_arsc(strings: &[&str], type_chunks: &[Vec<u8>]) -> Vec<u8> {
        let pool = build_utf8_string_pool(strings);
        let pkg_header_size = 288u16;
        let types_len: usize = type_chunks.iter().map(Vec::len).sum();
        let pkg_size = u32::from(pkg_header_size) + types_len as u32;
        let mut pkg = vec![0u8; pkg_header_size as usize];
        pkg[0..2].copy_from_slice(&RES_TABLE_PACKAGE_TYPE.to_le_bytes());
        pkg[2..4].copy_from_slice(&pkg_header_size.to_le_bytes());
        pkg[4..8].copy_from_slice(&pkg_size.to_le_bytes());
        pkg[8..12].copy_from_slice(&0x7fu32.to_le_bytes());
        for tc in type_chunks {
            pkg.extend_from_slice(tc);
        }

        let total = 12u32 + (pool.len() + pkg.len()) as u32;
        let mut arsc = Vec::with_capacity(total as usize);
        arsc.extend_from_slice(&RES_TABLE_TYPE.to_le_bytes());
        arsc.extend_from_slice(&12u16.to_le_bytes());
        arsc.extend_from_slice(&total.to_le_bytes());
        arsc.extend_from_slice(&1u32.to_le_bytes()); // package_count
        arsc.extend_from_slice(&pool);
        arsc.extend_from_slice(&pkg);
        arsc
    }

    fn make_apk_zip(manifest: &[u8], arsc: Option<&[u8]>) -> ZipArchive<Cursor<Vec<u8>>> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default();
            zip.start_file("AndroidManifest.xml", opts).unwrap();
            zip.write_all(manifest).unwrap();
            if let Some(a) = arsc {
                zip.start_file("resources.arsc", opts).unwrap();
                zip.write_all(a).unwrap();
            }
            zip.finish().unwrap();
        }
        buf.set_position(0);
        ZipArchive::new(buf).unwrap()
    }

    #[test]
    fn extracts_inline_application_label() {
        let axml = build_synthetic_axml(TYPE_STRING, 2, Some("PC-Covid"));
        let mut zip = make_apk_zip(&axml, None);
        assert_eq!(
            extract_app_label_from_archive(&mut zip, "vi").as_deref(),
            Some("PC-Covid")
        );
    }

    #[test]
    fn resolves_arsc_label_with_locale_preference_and_offset16() {
        let res_id = 0x7f02_0000;
        let axml = build_synthetic_axml(TYPE_REFERENCE, res_id, None);
        let default_tc = build_type_chunk(0x02, [0, 0], 0, false);
        let vi_tc = build_type_chunk(0x02, *b"vi", 1, true);
        let arsc = build_synthetic_arsc(&["Browser", "Trình Duyệt"], &[default_tc, vi_tc]);
        let mut zip = make_apk_zip(&axml, Some(&arsc));

        assert_eq!(
            extract_app_label_from_archive(&mut zip, "vi").as_deref(),
            Some("Trình Duyệt")
        );
        assert_eq!(
            extract_app_label_from_archive(&mut zip, "en").as_deref(),
            Some("Browser")
        );
    }

    #[test]
    fn safely_rejects_malformed_axml_and_arsc() {
        let mut zip = make_apk_zip(b"not-valid-axml", Some(b"broken-arsc"));
        assert!(extract_app_label_from_archive(&mut zip, "vi").is_none());
    }
}
