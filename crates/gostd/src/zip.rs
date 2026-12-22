//! Port of the parts of Go 1.27's `archive/zip` the program uses.
//!
//! Names and comments are bytes: a zip may hold any. An archive is held in
//! memory (`Rc<Vec<u8>>`), whether it came from a file or not. The
//! writer makes the same bytes as Go's.
mod reader;
mod writer;

pub use crate::flate::{err_eof, err_unexpected_eof};
pub use reader::{File, FileReader, RawData, Reader};
pub use writer::Writer;

use std::borrow::Cow;

/// The method of a stored entry.
pub const STORE: u16 = 0;
/// The method of a deflated entry.
pub const DEFLATE: u16 = 8;

const FILE_HEADER_SIGNATURE: u32 = 0x04034b50;
const DIRECTORY_HEADER_SIGNATURE: u32 = 0x02014b50;
const DIRECTORY_END_SIGNATURE: u32 = 0x06054b50;
const DIRECTORY64_LOC_SIGNATURE: u32 = 0x07064b50;
const DIRECTORY64_END_SIGNATURE: u32 = 0x06064b50;
const DATA_DESCRIPTOR_SIGNATURE: u32 = 0x08074b50;
const FILE_HEADER_LEN: usize = 30;
const DIRECTORY_HEADER_LEN: usize = 46;
const DIRECTORY_END_LEN: usize = 22;
const DATA_DESCRIPTOR_LEN: usize = 16;
const DIRECTORY64_LOC_LEN: usize = 20;
const DIRECTORY64_END_LEN: usize = 56;
const ZIP_VERSION20: u16 = 20;
const ZIP_VERSION45: u16 = 45;
const UINT16_MAX: u64 = u16::MAX as u64;
const UINT32_MAX: u64 = u32::MAX as u64;
const ZIP64_EXTRA_ID: u16 = 0x0001;
const EXT_TIME_EXTRA_ID: u16 = 0x5455;

crate::sentinel! {
    /// Go's `zip.ErrFormat`.
    pub fn err_format = "zip: not a valid zip file"
}
crate::sentinel! {
    /// Go's `zip.ErrAlgorithm`.
    pub fn err_algorithm = "zip: unsupported compression algorithm"
}
crate::sentinel! {
    /// Go's `zip.ErrChecksum`.
    pub fn err_checksum = "zip: checksum error"
}
crate::sentinel! {
    /// Go's `zip.ErrInsecurePath`. As with Go's default setting,
    /// [`Reader::new`] never returns it (Go does only under
    /// `GODEBUG=zipinsecurepath=0`, which this port ignores).
    pub fn err_insecure_path = "zip: insecure file path"
}

/// The header of a zip entry, Go's `zip.FileHeader`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileHeader {
    /// The name, as stored; a trailing slash makes the entry a directory.
    pub name: Vec<u8>,
    /// The comment, as stored.
    pub comment: Vec<u8>,
    /// Name and comment are not UTF-8.
    pub non_utf8: bool,
    pub creator_version: u16,
    pub reader_version: u16,
    pub flags: u16,
    /// The compression method: [`STORE`] or [`DEFLATE`].
    pub method: u16,
    /// The modification time in seconds since the Unix epoch, UTC, for
    /// [`Writer::create_header`] to write. The reader leaves it `None` (Go's
    /// zero time): use `modified_date` and `modified_time`.
    pub modified: Option<i64>,
    /// The MS-DOS time.
    pub modified_time: u16,
    /// The MS-DOS date.
    pub modified_date: u16,
    pub crc32: u32,
    pub compressed_size: u32,
    pub uncompressed_size: u32,
    pub compressed_size64: u64,
    pub uncompressed_size64: u64,
    /// The extra fields.
    pub extra: Vec<u8>,
    pub external_attrs: u32,
}

impl FileHeader {
    /// The name as text, bytes that are not UTF-8 replaced by U+FFFD.
    pub fn name_str(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(&self.name)
    }
    /// Reports whether the name ends in a slash.
    pub fn is_dir(&self) -> bool {
        self.name.ends_with(b"/")
    }
    fn has_data_descriptor(&self) -> bool {
        self.flags & 0x8 != 0
    }
}

/// Go's detectUTF8: whether `s` is UTF-8, and whether it must be taken as
/// UTF-8 because other common encodings read it differently.
fn detect_utf8(s: &[u8]) -> (bool, bool) {
    match std::str::from_utf8(s) {
        Ok(s) => (
            true,
            s.bytes().any(|c| !(0x20..=0x7d).contains(&c) || c == 0x5c),
        ),
        Err(_) => (false, false),
    }
}

/// The MS-DOS date and time of a Unix time, UTC, truncated as Go does.
fn unix_to_ms_dos_time(t: i64) -> (u16, u16) {
    let (days, secs) = (t.div_euclid(86400), t.rem_euclid(86400));
    // Civil date from days, in years that start in March.
    let z = days + 719468;
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + z.div_euclid(146097) * 400 + i64::from(month <= 2);
    let date = day + (month << 5) + ((year - 1980) << 9);
    let time = secs % 60 / 2 + ((secs / 60 % 60) << 5) + ((secs / 3600) << 11);
    (date as u16, time as u16)
}

#[cfg(test)]
mod tests;
