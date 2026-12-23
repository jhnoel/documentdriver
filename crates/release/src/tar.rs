//! Tar archives in gzip, as npm packs them.
use crate::Result;
use crate::files::{ENTRY_TIME, File};
use gostd::{flate, hash};

/// The size of a tar block: a header is one, and a file fills whole ones.
const BLOCK: usize = 512;

/// The gzip header: deflate, no name and no time, the best compression, and
/// no named system.
const GZIP: [u8; 10] = [0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 2, 255];

/// The compression level.
const BEST: i64 = 9;

/// What [`unpack`] takes of one archive.
const LIMIT: usize = 256 << 20;

/// An entry of an archive.
pub struct Entry {
    pub name: String,
    /// The type byte of its header: '0' for a file.
    pub kind: u8,
    pub mode: u32,
    pub data: Vec<u8>,
}

/// Packs `files` as npm does, under package/. The bytes are a function of
/// the files: sorted entries, one fixed time, fixed modes.
pub fn pack(files: &[File]) -> Result<Vec<u8>> {
    let mut files: Vec<&File> = files.iter().collect();
    files.sort_by(|a, b| a.name.cmp(&b.name));
    let mut tar = Vec::new();
    for f in files {
        tar.extend_from_slice(&header(f)?);
        tar.extend_from_slice(&f.data);
        tar.resize(tar.len().next_multiple_of(BLOCK), 0);
    }
    tar.resize(tar.len() + 2 * BLOCK, 0);
    let mut out = GZIP.to_vec();
    out.extend(flate::deflate(&tar, BEST).map_err(|e| format!("deflate: {e}"))?);
    out.extend(hash::crc32(&tar).to_le_bytes());
    out.extend((tar.len() as u32).to_le_bytes());
    Ok(out)
}

/// The USTAR header of `f`.
fn header(f: &File) -> Result<[u8; BLOCK]> {
    let name = format!("package/{}", f.name);
    if name.len() > 100 {
        return Err(format!("the name {name} is over 100 bytes"));
    }
    if f.data.len() >= 1 << 33 {
        return Err(format!("{name} is too large"));
    }
    let mut h = [0; BLOCK];
    let mut put = |at: usize, text: &str| h[at..at + text.len()].copy_from_slice(text.as_bytes());
    put(0, &name);
    put(100, if f.exec { "0000755" } else { "0000644" });
    put(108, "0000000"); // the owner
    put(116, "0000000"); // the group
    put(124, &format!("{:011o}", f.data.len()));
    put(136, &format!("{ENTRY_TIME:011o}"));
    put(148, "        "); // the checksum counts as spaces
    put(156, "0");
    put(257, "ustar\x0000");
    put(329, "0000000"); // the device
    put(337, "0000000");
    let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
    h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    Ok(h)
}

/// The entries of an archive [`pack`] wrote: gzip with nothing in its header
/// but the method, and USTAR without prefixes.
pub fn unpack(tgz: &[u8]) -> Result<Vec<Entry>> {
    let damaged = || "it is no whole gzip file".to_string();
    let (body, tail) = tgz
        .strip_prefix(&GZIP)
        .and_then(|b| b.split_last_chunk::<8>())
        .ok_or_else(damaged)?;
    let tar = flate::inflate(body, LIMIT).map_err(|e| e.to_string())?;
    let mut want = hash::crc32(&tar).to_le_bytes().to_vec();
    want.extend((tar.len() as u32).to_le_bytes());
    if want != tail {
        return Err(damaged());
    }
    let mut out = Vec::new();
    let mut rest = &tar[..];
    loop {
        let (h, after) = rest
            .split_first_chunk::<BLOCK>()
            .ok_or("the tar archive has no end")?;
        if h.iter().all(|&b| b == 0) {
            return Ok(out);
        }
        let entry = entry(h, after).ok_or("the tar archive has a damaged entry")?;
        rest = after
            .get(entry.data.len().next_multiple_of(BLOCK)..)
            .ok_or("the tar archive ends inside an entry")?;
        out.push(entry);
    }
}

/// The entry whose header is `h`, with its data from the front of `after`.
fn entry(h: &[u8; BLOCK], after: &[u8]) -> Option<Entry> {
    let text = |at: usize, len: usize| {
        let field = &h[at..at + len];
        let end = field.iter().position(|&b| b == 0).unwrap_or(len);
        std::str::from_utf8(&field[..end]).ok()
    };
    let number = |at, len| u64::from_str_radix(text(at, len)?.trim(), 8).ok();
    let sum: u64 = h
        .iter()
        .enumerate()
        .map(|(i, &b)| u64::from(if (148..156).contains(&i) { b' ' } else { b }))
        .sum();
    if number(148, 8)? != sum || &h[257..263] != b"ustar\0" || h[345] != 0 {
        return None;
    }
    Some(Entry {
        name: text(0, 100)?.to_string(),
        kind: h[156],
        mode: u32::try_from(number(100, 8)?).ok()?,
        data: after
            .get(..usize::try_from(number(124, 12)?).ok()?)?
            .to_vec(),
    })
}
