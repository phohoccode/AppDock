//! Android Binary XML (AXML) parsers for `AndroidManifest.xml` labels/icons and adaptive icons.

use super::string_pool::{StringPool, read_i32, read_u16, read_u32};
use super::{
    ATTR_ANDROID_DRAWABLE_RES_ID, ATTR_ANDROID_ICON_RES_ID, ATTR_ANDROID_LABEL_RES_ID,
    ATTR_ANDROID_ROUND_ICON_RES_ID, ATTR_ANDROID_VERSION_CODE_MAJOR_RES_ID,
    ATTR_ANDROID_VERSION_CODE_RES_ID, ATTR_ANDROID_VERSION_NAME_RES_ID, ManifestLabel,
    RES_STRING_POOL_TYPE, RES_XML_RESOURCE_MAP_TYPE, RES_XML_START_ELEMENT_TYPE, RES_XML_TYPE,
    TYPE_INT_DEC, TYPE_INT_HEX, TYPE_REFERENCE, TYPE_STRING,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RawManifestPackageInfo {
    pub package_id: String,
    pub version_code: Option<u64>,
    pub version_name: Option<ManifestLabel>,
    pub split_name: Option<String>,
}

pub(super) fn parse_manifest_application_label(data: &[u8]) -> Option<ManifestLabel> {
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
pub(super) fn parse_manifest_icon_refs(data: &[u8]) -> Vec<(i32, ManifestLabel)> {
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
pub(super) fn parse_adaptive_icon_foreground(data: &[u8]) -> Option<ManifestLabel> {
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

/// Parses `<manifest package="..." android:versionCode="..." android:versionName="..." split="...">`
/// attributes from binary `AndroidManifest.xml`.
pub(super) fn parse_manifest_package_info(data: &[u8]) -> Option<RawManifestPackageInfo> {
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

                    if elem_name == "manifest" {
                        let attr_start = read_u16(ext, 8)? as usize;
                        let attr_size = read_u16(ext, 10)? as usize;
                        let attr_count = read_u16(ext, 12)? as usize;
                        if attr_size >= 20 && attr_count <= 256 {
                            let mut package_id = String::new();
                            let mut split_name: Option<String> = None;
                            let mut vc_minor: Option<u32> = None;
                            let mut vc_major: Option<u32> = None;
                            let mut version_name: Option<ManifestLabel> = None;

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

                                let raw_val = read_i32(attr, 8).unwrap_or(-1);
                                let data_type = attr[15];
                                let data_val = read_u32(attr, 16).unwrap_or(0);

                                if name_opt.as_deref() == Some("package")
                                    && data_type == TYPE_STRING
                                {
                                    let str_idx =
                                        usize::try_from(raw_val).ok().unwrap_or(data_val as usize);
                                    if let Some(pkg) = pool.get(str_idx) {
                                        let trimmed = pkg.trim();
                                        if !trimmed.is_empty() {
                                            package_id = trimmed.to_string();
                                        }
                                    }
                                } else if name_opt.as_deref() == Some("split")
                                    && data_type == TYPE_STRING
                                {
                                    let str_idx =
                                        usize::try_from(raw_val).ok().unwrap_or(data_val as usize);
                                    if let Some(s) = pool.get(str_idx) {
                                        let trimmed = s.trim();
                                        if !trimmed.is_empty() {
                                            split_name = Some(trimmed.to_string());
                                        }
                                    }
                                } else if (res_id_opt == Some(ATTR_ANDROID_VERSION_CODE_RES_ID)
                                    || name_opt.as_deref() == Some("versionCode"))
                                    && matches!(data_type, TYPE_INT_DEC | TYPE_INT_HEX)
                                {
                                    vc_minor = Some(data_val);
                                } else if (res_id_opt
                                    == Some(ATTR_ANDROID_VERSION_CODE_MAJOR_RES_ID)
                                    || name_opt.as_deref() == Some("versionCodeMajor"))
                                    && matches!(data_type, TYPE_INT_DEC | TYPE_INT_HEX)
                                {
                                    vc_major = Some(data_val);
                                } else if res_id_opt == Some(ATTR_ANDROID_VERSION_NAME_RES_ID)
                                    || name_opt.as_deref() == Some("versionName")
                                {
                                    version_name = match data_type {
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
                                }
                            }

                            if !package_id.is_empty() {
                                let version_code = vc_minor.map(|minor| {
                                    (u64::from(vc_major.unwrap_or(0)) << 32) | u64::from(minor)
                                });
                                return Some(RawManifestPackageInfo {
                                    package_id,
                                    version_code,
                                    version_name,
                                    split_name,
                                });
                            }
                        }
                        return None;
                    }
                }
            }
            _ => {}
        }

        pos = end;
    }

    None
}
