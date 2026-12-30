//! Bounded binary readers and Android `ResStringPool` UTF-8 / UTF-16 decoder.

pub(super) const MAX_STRING_POOL_COUNT: usize = 500_000;
pub(super) const UTF8_FLAG: u32 = 1 << 8;

pub(super) fn read_u16(data: &[u8], off: usize) -> Option<u16> {
    let bytes: [u8; 2] = data.get(off..off + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(bytes))
}

pub(super) fn read_u32(data: &[u8], off: usize) -> Option<u32> {
    let bytes: [u8; 4] = data.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

pub(super) fn read_i32(data: &[u8], off: usize) -> Option<i32> {
    let bytes: [u8; 4] = data.get(off..off + 4)?.try_into().ok()?;
    Some(i32::from_le_bytes(bytes))
}

/// Lazy random-access view into an Android `ResStringPool` chunk.
pub(super) struct StringPool<'a> {
    chunk: &'a [u8],
    header_size: usize,
    string_count: usize,
    is_utf8: bool,
    strings_start: usize,
}

impl<'a> StringPool<'a> {
    pub(super) fn parse(chunk: &'a [u8]) -> Option<Self> {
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

    pub(super) fn get(&self, idx: usize) -> Option<String> {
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
