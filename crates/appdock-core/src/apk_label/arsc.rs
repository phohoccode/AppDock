//! Android `resources.arsc` binary resource table lookup with locale & density scoring.

use super::string_pool::{StringPool, read_u16, read_u32};
use super::{
    FLAG_COMPLEX, RES_STRING_POOL_TYPE, RES_TABLE_PACKAGE_TYPE, RES_TABLE_TYPE,
    RES_TABLE_TYPE_TYPE, TYPE_FLAG_OFFSET16, TYPE_FLAG_SPARSE, TYPE_REFERENCE, TYPE_STRING,
};

pub(super) fn resolve_arsc_all_strings(data: &[u8], res_id: u32, depth: u8) -> Vec<(i32, String)> {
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

pub(super) fn resolve_arsc_string(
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
