//! Minimal, zero-dependency, fuzz-safe binary AndroidManifest.xml (AXML) and
//! `resources.arsc` (ARSC) parser for extracting real Android application labels
//! and launcher icon archive paths from pulled APKs.

mod arsc;
mod axml;
mod string_pool;

use arsc::{resolve_arsc_all_strings, resolve_arsc_string};
use axml::{
    RawManifestPackageInfo, parse_adaptive_icon_foreground, parse_manifest_application_label,
    parse_manifest_icon_refs, parse_manifest_package_info,
};
use std::io::{Read, Seek};
#[cfg(test)]
use string_pool::UTF8_FLAG;
use zip::ZipArchive;

pub const MAX_MANIFEST_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_ARSC_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_ADAPTIVE_XML_BYTES: u64 = 512 * 1024;
/// Monotonic parser revision included in label cache keys and SQLite locale tags.
/// Bump whenever AXML/ARSC extraction semantics change to invalidate stale cached labels.
pub const APK_LABEL_PARSER_VERSION: u32 = 3;

pub(super) const RES_STRING_POOL_TYPE: u16 = 0x0001;
pub(super) const RES_TABLE_TYPE: u16 = 0x0002;
pub(super) const RES_XML_TYPE: u16 = 0x0003;
pub(super) const RES_XML_START_ELEMENT_TYPE: u16 = 0x0102;
pub(super) const RES_XML_RESOURCE_MAP_TYPE: u16 = 0x0180;
pub(super) const RES_TABLE_PACKAGE_TYPE: u16 = 0x0200;
pub(super) const RES_TABLE_TYPE_TYPE: u16 = 0x0201;

pub(super) const ATTR_ANDROID_LABEL_RES_ID: u32 = 0x0101_0001;
pub(super) const ATTR_ANDROID_ICON_RES_ID: u32 = 0x0101_0002;
pub(super) const ATTR_ANDROID_DRAWABLE_RES_ID: u32 = 0x0101_0199;
pub(super) const ATTR_ANDROID_VERSION_CODE_RES_ID: u32 = 0x0101_021b;
pub(super) const ATTR_ANDROID_VERSION_NAME_RES_ID: u32 = 0x0101_021c;
pub(super) const ATTR_ANDROID_ROUND_ICON_RES_ID: u32 = 0x0101_052c;
pub(super) const ATTR_ANDROID_VERSION_CODE_MAJOR_RES_ID: u32 = 0x0101_0576;
pub(super) const TYPE_REFERENCE: u8 = 0x01;
pub(super) const TYPE_STRING: u8 = 0x03;
pub(super) const TYPE_INT_DEC: u8 = 0x10;
pub(super) const TYPE_INT_HEX: u8 = 0x11;

pub(super) const FLAG_COMPLEX: u16 = 0x0001;
pub(super) const TYPE_FLAG_SPARSE: u8 = 0x01;
pub(super) const TYPE_FLAG_OFFSET16: u8 = 0x02;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestLabel {
    Inline(String),
    ResourceId(u32),
}

/// Package identity & version metadata extracted from binary `AndroidManifest.xml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestPackageInfo {
    pub package_id: String,
    pub version_code: Option<u64>,
    pub version_name: Option<String>,
    pub split_name: Option<String>,
}

/// Parses `<manifest package="..." android:versionCode="..." android:versionName="...">`
/// from raw binary `AndroidManifest.xml` (and optional `resources.arsc` when `versionName`
/// references a string resource).
pub fn parse_manifest_package_info_from_bytes(
    manifest_bytes: &[u8],
    arsc_bytes: Option<&[u8]>,
    preferred_lang: &str,
) -> Option<ManifestPackageInfo> {
    if manifest_bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return None;
    }
    let RawManifestPackageInfo {
        package_id,
        version_code,
        version_name,
        split_name,
    } = parse_manifest_package_info(manifest_bytes)?;
    let resolved_version_name = match version_name {
        Some(ManifestLabel::Inline(s)) => sanitize_label(&s),
        Some(ManifestLabel::ResourceId(res_id)) => arsc_bytes
            .filter(|a| (a.len() as u64) <= MAX_ARSC_BYTES)
            .and_then(|arsc| resolve_arsc_string(arsc, res_id, preferred_lang, 0))
            .and_then(|s| sanitize_label(&s)),
        None => None,
    };
    Some(ManifestPackageInfo {
        package_id,
        version_code,
        version_name: resolved_version_name,
        split_name,
    })
}

/// Extracts `<manifest>` package info AND optional human-readable `android:label`
/// from an open APK `ZipArchive` in a single pass.
pub fn extract_manifest_package_info_from_archive<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    preferred_lang: &str,
) -> Option<(ManifestPackageInfo, Option<String>)> {
    let manifest_bytes = read_bounded_entry(archive, "AndroidManifest.xml", MAX_MANIFEST_BYTES)?;
    let raw = parse_manifest_package_info(&manifest_bytes)?;
    let label_ref = parse_manifest_label_ref(&manifest_bytes);
    let needs_arsc = matches!(raw.version_name, Some(ManifestLabel::ResourceId(_)))
        || matches!(label_ref, Some(ManifestLabel::ResourceId(_)));
    let arsc_bytes = if needs_arsc {
        read_bounded_entry(archive, "resources.arsc", MAX_ARSC_BYTES)
    } else {
        None
    };

    let info = parse_manifest_package_info_from_bytes(
        &manifest_bytes,
        arsc_bytes.as_deref(),
        preferred_lang,
    )?;
    let app_label =
        extract_app_label_from_bytes(&manifest_bytes, arsc_bytes.as_deref(), preferred_lang);
    Some((info, app_label))
}

/// Parses the `<application android:label>` (with `<activity>` fallback) reference from raw
/// binary `AndroidManifest.xml` bytes without requiring `resources.arsc`.
pub fn parse_manifest_label_ref(manifest_bytes: &[u8]) -> Option<ManifestLabel> {
    if manifest_bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return None;
    }
    parse_manifest_application_label(manifest_bytes)
}

/// Extracts the real Android `android:label` from raw binary `AndroidManifest.xml` and optional
/// `resources.arsc` slices.
pub fn extract_app_label_from_bytes(
    manifest_bytes: &[u8],
    arsc_bytes: Option<&[u8]>,
    preferred_lang: &str,
) -> Option<String> {
    let label = parse_manifest_label_ref(manifest_bytes)?;
    match label {
        ManifestLabel::Inline(s) => sanitize_label(&s),
        ManifestLabel::ResourceId(res_id) => {
            let arsc = arsc_bytes?;
            if arsc.len() as u64 > MAX_ARSC_BYTES {
                return None;
            }
            resolve_arsc_string(arsc, res_id, preferred_lang, 0).and_then(|s| sanitize_label(&s))
        }
    }
}

/// Extracts ordered `(raster_icon_paths, adaptive_xml_paths)` declared by `android:roundIcon`
/// and `android:icon` in raw `AndroidManifest.xml` + optional `resources.arsc` bytes.
pub fn extract_app_icon_candidates_from_bytes(
    manifest_bytes: &[u8],
    arsc_bytes: Option<&[u8]>,
) -> (Vec<String>, Vec<String>) {
    if manifest_bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return (Vec::new(), Vec::new());
    }
    let icon_refs = parse_manifest_icon_refs(manifest_bytes);
    if icon_refs.is_empty() {
        return (Vec::new(), Vec::new());
    }

    let arsc_ok = arsc_bytes.filter(|a| (a.len() as u64) <= MAX_ARSC_BYTES);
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
                if let Some(arsc) = arsc_ok {
                    for (density_score, path) in resolve_arsc_all_strings(arsc, res_id, 0) {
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

    raster_candidates.sort_by_key(|(s, _)| std::cmp::Reverse(*s));
    xml_candidates.sort_by_key(|(s, _)| std::cmp::Reverse(*s));

    let mut rasters = Vec::new();
    for (_, path) in raster_candidates {
        if !rasters.contains(&path) {
            rasters.push(path);
        }
    }
    let mut xmls = Vec::new();
    for (_, path) in xml_candidates {
        if !xmls.contains(&path) {
            xmls.push(path);
        }
    }
    (rasters, xmls)
}

/// Resolves raster icon paths (`.png`/`.webp`) from an `<adaptive-icon>` binary XML's
/// `<foreground android:drawable="..."/>` against `resources.arsc`.
pub fn resolve_adaptive_icon_rasters_from_bytes(
    adaptive_xml_bytes: &[u8],
    arsc_bytes: &[u8],
) -> Vec<String> {
    if adaptive_xml_bytes.len() as u64 > MAX_ADAPTIVE_XML_BYTES
        || arsc_bytes.len() as u64 > MAX_ARSC_BYTES
    {
        return Vec::new();
    }
    let Some(fg_ref) = parse_adaptive_icon_foreground(adaptive_xml_bytes) else {
        return Vec::new();
    };
    let mut scored: Vec<(i32, String)> = Vec::new();
    match fg_ref {
        ManifestLabel::Inline(p) => {
            if is_raster_path(&p) {
                scored.push((100, p));
            }
        }
        ManifestLabel::ResourceId(fg_id) => {
            for (density_score, p) in resolve_arsc_all_strings(arsc_bytes, fg_id, 0) {
                if is_raster_path(&p) {
                    scored.push((density_score, p));
                }
            }
        }
    }
    scored.sort_by_key(|(s, _)| std::cmp::Reverse(*s));
    let mut out = Vec::new();
    for (_, path) in scored {
        if !out.contains(&path) {
            out.push(path);
        }
    }
    out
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
    match parse_manifest_label_ref(&manifest_bytes)? {
        ManifestLabel::Inline(s) => sanitize_label(&s),
        ManifestLabel::ResourceId(_) => {
            let arsc_bytes = read_bounded_entry(archive, "resources.arsc", MAX_ARSC_BYTES)?;
            extract_app_label_from_bytes(&manifest_bytes, Some(&arsc_bytes), preferred_lang)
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
    let arsc_bytes = read_bounded_entry(archive, "resources.arsc", MAX_ARSC_BYTES);
    let (mut rasters, xmls) =
        extract_app_icon_candidates_from_bytes(&manifest_bytes, arsc_bytes.as_deref());

    if let Some(ref arsc) = arsc_bytes {
        for xml_path in xmls.into_iter().take(4) {
            let Some(xml_bytes) = read_bounded_entry(archive, &xml_path, MAX_ADAPTIVE_XML_BYTES)
            else {
                continue;
            };
            for path in resolve_adaptive_icon_rasters_from_bytes(&xml_bytes, arsc) {
                if !rasters.contains(&path) {
                    rasters.push(path);
                }
            }
        }
    }

    rasters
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

    #[test]
    fn extracts_label_from_raw_bytes_without_zip_container() {
        let res_id = 0x7f02_0000;
        let axml = build_synthetic_axml(TYPE_REFERENCE, res_id, None);
        let default_tc = build_type_chunk(0x02, [0, 0], 0, false);
        let vi_tc = build_type_chunk(0x02, *b"vi", 1, true);
        let arsc = build_synthetic_arsc(&["Soloop Cut", "Soloop Cut"], &[default_tc, vi_tc]);

        assert_eq!(
            parse_manifest_label_ref(&axml),
            Some(ManifestLabel::ResourceId(res_id))
        );
        assert_eq!(
            extract_app_label_from_bytes(&axml, Some(&arsc), "vi").as_deref(),
            Some("Soloop Cut")
        );
        assert_eq!(extract_app_label_from_bytes(&axml, None, "vi"), None);
    }
}
