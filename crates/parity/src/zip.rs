//! The least of zip needed to say which member of two packages differs.

use crate::*;

/// One central directory entry.
pub struct ZipMember {
    pub name: String,
    method: u16,
    flags: u16,
    time: u32,
    crc: u32,
    packed: usize,
    size: usize,
    offset: usize,
    extra: Vec<u8>,
    versions: u32,
    attrs: u32,
}

fn u16_at(b: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as usize)
}

fn u32_at(b: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize)
}

/// The members of a zip in directory order, or `None` when `b` is not one.
pub fn zip_members(b: &[u8]) -> Option<Vec<ZipMember>> {
    let end = (0..=b.len().checked_sub(22)?)
        .rev()
        .take(66_000)
        .find(|&i| b[i..].starts_with(b"PK\x05\x06"))?;
    let count = u16_at(b, end + 10)?;
    let mut at = u32_at(b, end + 16)?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if !b.get(at..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let (n, x, c) = (
            u16_at(b, at + 28)?,
            u16_at(b, at + 30)?,
            u16_at(b, at + 32)?,
        );
        out.push(ZipMember {
            versions: u32_at(b, at + 4)? as u32,
            flags: u16_at(b, at + 8)? as u16,
            method: u16_at(b, at + 10)? as u16,
            time: u32_at(b, at + 12)? as u32,
            crc: u32_at(b, at + 16)? as u32,
            packed: u32_at(b, at + 20)?,
            size: u32_at(b, at + 24)?,
            attrs: u32_at(b, at + 38)? as u32,
            offset: u32_at(b, at + 42)?,
            name: String::from_utf8_lossy(b.get(at + 46..at + 46 + n)?).into_owned(),
            extra: b.get(at + 46 + n..at + 46 + n + x)?.to_vec(),
        });
        at += 46 + n + x + c;
    }
    Some(out)
}

impl ZipMember {
    /// The stored (compressed) bytes.
    pub fn raw<'a>(&self, b: &'a [u8]) -> Option<&'a [u8]> {
        let start = self.offset + 30 + u16_at(b, self.offset + 26)? + u16_at(b, self.offset + 28)?;
        b.get(start..start.checked_add(self.packed)?)
    }

    /// The content.
    pub fn content(&self, b: &[u8]) -> Option<Vec<u8>> {
        let raw = self.raw(b)?;
        match self.method {
            0 => Some(raw.to_vec()),
            8 => inflate(raw),
            _ => None,
        }
    }

    /// The first directory field in which two entries differ.
    pub fn header_diff(&self, want: &ZipMember) -> Option<String> {
        [
            ("method", self.method as u32, want.method as u32),
            ("flags", self.flags as u32, want.flags as u32),
            ("time", self.time, want.time),
            ("versions", self.versions, want.versions),
            ("attributes", self.attrs, want.attrs),
            ("crc", self.crc, want.crc),
            ("size", self.size as u32, want.size as u32),
        ]
        .iter()
        .find(|(_, a, b)| a != b)
        .map(|(n, a, b)| format!("same content, {n} got {a:#x}, want {b:#x}"))
        .or_else(|| {
            (self.extra != want.extra).then(|| {
                format!(
                    "same content, extra field got {:02x?}, want {:02x?}",
                    self.extra, want.extra
                )
            })
        })
    }
}
