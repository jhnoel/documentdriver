//! The archive reader (Go's reader.go).
use std::borrow::Cow;
use std::cell::RefCell;
use std::fs;
use std::io::{self, Write};
use std::ops::Deref;
use std::rc::Rc;

use super::*;
use crate::errors::{self, Error, Result};
use crate::flate::Decoder;
use crate::hash::Crc32;

/// Where the bytes of an archive are.
enum Archive {
    /// In memory.
    Memory(Rc<Vec<u8>>),
    /// In the first `size` bytes of an open file, read when they are used:
    /// the archive is never held whole. None while it is released.
    File {
        file: RefCell<Option<fs::File>>,
        size: u64,
        path: String,
    },
}

/// The longest directory header: its fixed part and three 16-bit lengths.
const DIRECTORY_HEADER_MAX: i64 = DIRECTORY_HEADER_LEN as i64 + 3 * 0xffff;

/// The most bytes a raw copy holds at once.
const COPY_CHUNK: usize = 64 << 10;

/// Reads from `file` at `off` until `b` is full or the file ends, and
/// returns how much was read.
fn read_file_at(file: &fs::File, mut b: &mut [u8], mut off: u64) -> io::Result<usize> {
    let mut n = 0;
    while !b.is_empty() {
        #[cfg(unix)]
        let got = std::os::unix::fs::FileExt::read_at(file, b, off);
        #[cfg(not(unix))]
        let got = {
            use io::{Read, Seek};
            let mut f = file;
            f.seek(io::SeekFrom::Start(off)).and_then(|_| f.read(b))
        };
        match got {
            Ok(0) => break,
            Ok(k) => {
                n += k;
                off += k as u64;
                b = &mut b[k..];
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

/// An open archive, Go's `zip.Reader`.
pub struct Reader {
    /// The entries, in directory order.
    pub file: Vec<Rc<File>>,
    /// The comment of the archive.
    pub comment: Vec<u8>,
    archive: Rc<Archive>,
}

/// An entry of an archive, Go's `zip.File`. It derefs to its header.
pub struct File {
    /// The header, from the central directory.
    pub header: FileHeader,
    archive: Rc<Archive>,
    header_offset: i64,
}

impl Deref for File {
    type Target = FileHeader;
    fn deref(&self) -> &FileHeader {
        &self.header
    }
}

/// Little-endian fields taken from the front of a slice long enough for
/// them.
struct ReadBuf<'a>(&'a [u8]);

impl ReadBuf<'_> {
    fn take<const N: usize>(&mut self) -> [u8; N] {
        match self.0.split_first_chunk::<N>() {
            Some((v, rest)) => {
                self.0 = rest;
                *v
            }
            None => [0; N],
        }
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.take())
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.take())
    }
    fn u64(&mut self) -> u64 {
        u64::from_le_bytes(self.take())
    }
    fn skip(&mut self, n: usize) {
        self.0 = self.0.get(n..).unwrap_or(&[]);
    }
}

/// Go's directoryEnd, the fields that are used.
struct DirectoryEnd {
    records: u64,
    size: u64,
    offset: u64,
    comment: Vec<u8>,
}

/// Why a directory header could not be read.
enum Bad {
    Format,
    UnexpectedEof,
    Eof,
}

impl Bad {
    fn error(self) -> Error {
        match self {
            Bad::Format => err_format(),
            Bad::UnexpectedEof => err_unexpected_eof(),
            Bad::Eof => err_eof(),
        }
    }
}

/// Go's `io.ReadFull` of `n` bytes from the front of `r`.
fn read_full<'a>(r: &mut &'a [u8], n: usize) -> std::result::Result<&'a [u8], Bad> {
    if n == 0 {
        return Ok(&[]);
    }
    if r.is_empty() {
        return Err(Bad::Eof);
    }
    let (b, rest) = r.split_at_checked(n).ok_or(Bad::UnexpectedEof)?;
    *r = rest;
    Ok(b)
}

/// Reads a central directory header and the offset it names.
fn read_directory_header(r: &mut &[u8]) -> std::result::Result<(FileHeader, i64), Bad> {
    let mut b = ReadBuf(read_full(r, DIRECTORY_HEADER_LEN)?);
    if b.u32() != DIRECTORY_HEADER_SIGNATURE {
        return Err(Bad::Format);
    }
    let mut f = FileHeader {
        creator_version: b.u16(),
        reader_version: b.u16(),
        flags: b.u16(),
        method: b.u16(),
        modified_time: b.u16(),
        modified_date: b.u16(),
        crc32: b.u32(),
        compressed_size: b.u32(),
        uncompressed_size: b.u32(),
        ..Default::default()
    };
    f.compressed_size64 = f.compressed_size as u64;
    f.uncompressed_size64 = f.uncompressed_size as u64;
    let name_len = b.u16() as usize;
    let extra_len = b.u16() as usize;
    let comment_len = b.u16() as usize;
    b.skip(4); // start disk number and internal attributes
    f.external_attrs = b.u32();
    let mut header_offset = b.u32() as i64;
    let d = read_full(r, name_len + extra_len + comment_len)?;
    let (name, d) = d.split_at(name_len);
    let (extra, comment) = d.split_at(extra_len);
    f.name = name.to_vec();
    f.extra = extra.to_vec();
    f.comment = comment.to_vec();

    let (valid1, require1) = detect_utf8(name);
    let (valid2, require2) = detect_utf8(comment);
    f.non_utf8 = if !valid1 || !valid2 {
        true
    } else if !require1 && !require2 {
        false
    } else {
        // It may be UTF-8 or another encoding: trust the flag.
        f.flags & 0x800 == 0
    };

    let mut extra = ReadBuf(extra);
    while extra.0.len() >= 4 {
        let tag = extra.u16();
        let size = extra.u16() as usize;
        let Some((field, rest)) = extra.0.split_at_checked(size) else {
            break;
        };
        extra.0 = rest;
        if tag != ZIP64_EXTRA_ID {
            continue;
        }
        // The zip64 values stand in for the 32-bit ones that are maxed out.
        let mut field = ReadBuf(field);
        let mut next = || {
            if field.0.len() < 8 {
                Err(Bad::Format)
            } else {
                Ok(field.u64())
            }
        };
        if f.uncompressed_size == u32::MAX {
            f.uncompressed_size64 = next()?;
        }
        if f.compressed_size == u32::MAX {
            f.compressed_size64 = next()?;
        }
        if header_offset == u32::MAX as i64 {
            header_offset = next()? as i64;
        }
    }
    Ok((f, header_offset))
}

/// The offset of the end-of-directory record in `b`, whose comment must
/// fit after it.
fn find_signature(b: &[u8]) -> Option<usize> {
    let last = b.len().checked_sub(DIRECTORY_END_LEN)?;
    let i = (0..=last)
        .rev()
        .find(|&i| b[i..].starts_with(b"PK\x05\x06"))?;
    let n =
        u16::from_le_bytes([b[i + DIRECTORY_END_LEN - 2], b[i + DIRECTORY_END_LEN - 1]]) as usize;
    (n + DIRECTORY_END_LEN + i <= b.len()).then_some(i)
}

impl Archive {
    /// The length of the archive.
    fn len(&self) -> u64 {
        match self {
            Archive::Memory(data) => data.len() as u64,
            Archive::File { size, .. } => *size,
        }
    }

    /// Go's `ReadAt` of exactly `N` bytes.
    fn read_at<const N: usize>(&self, off: i64) -> Result<[u8; N]> {
        if off < 0 {
            return Err(match self {
                Archive::File { path, .. } => {
                    errors::path_error("readat", path, io::Error::other("negative offset"))
                }
                Archive::Memory(_) => errors::new("bytes.Reader.ReadAt: negative offset"),
            });
        }
        let b = self.section(off, N as i64)?;
        b.first_chunk::<N>().copied().ok_or_else(err_eof)
    }

    /// What an `io.SectionReader` of `n` bytes at `off` reads: less at the
    /// end of the data, and everything when `n` is negative.
    fn section(&self, off: i64, n: i64) -> Result<Cow<'_, [u8]>> {
        let len = i64::try_from(self.len()).unwrap_or(i64::MAX);
        let start = if off < 0 { len } else { off.min(len) };
        let end = if n < 0 {
            len
        } else {
            off.saturating_add(n).clamp(start, len)
        };
        match self {
            Archive::Memory(data) => Ok(Cow::Borrowed(&data[start as usize..end as usize])),
            Archive::File { file, path, .. } => {
                let fail = |e| errors::path_error("read", path, e);
                let n = usize::try_from(end - start)
                    .map_err(|_| fail(io::ErrorKind::OutOfMemory.into()))?;
                let mut b = Vec::new();
                b.try_reserve_exact(n)
                    .map_err(|_| fail(io::ErrorKind::OutOfMemory.into()))?;
                b.resize(n, 0);
                let held = file.borrow();
                let file = held
                    .as_ref()
                    .ok_or_else(|| fail(io::Error::other("file already closed")))?;
                let got = read_file_at(file, &mut b, start as u64).map_err(fail)?;
                b.truncate(got);
                Ok(Cow::Owned(b))
            }
        }
    }

    /// The end-of-directory record and the offset the archive starts at.
    fn read_directory_end(&self) -> Result<(DirectoryEnd, i64)> {
        let size = self.len();
        let mut found = None;
        for len in [1024, 65 * 1024] {
            let from = size.saturating_sub(len);
            let tail = self.section(from as i64, -1)?;
            if let Some(p) = find_signature(&tail) {
                found = Some((from + p as u64, tail.get(p + 4..).unwrap_or(&[]).to_vec()));
                break;
            }
            if from == 0 {
                break;
            }
        }
        let (end, record) = found.ok_or_else(err_format)?;
        let mut b = ReadBuf(&record);
        b.skip(6); // disk numbers and the records on this disk
        let mut d = DirectoryEnd {
            records: b.u16() as u64,
            size: b.u32() as u64,
            offset: b.u32() as u64,
            comment: Vec::new(),
        };
        let comment_len = b.u16() as usize;
        d.comment = match b.0.get(..comment_len) {
            Some(c) => c.to_vec(),
            None => return Err(errors::new("zip: invalid comment length")),
        };
        let mut end = end as i64;
        if (d.records == 0xffff || d.size == 0xffff_ffff || d.offset == 0xffff_ffff)
            && let Some(p) = self.find_directory64_end(end)?
        {
            end = p;
            self.read_directory64_end(p, &mut d)?;
        }
        if d.size > i64::MAX as u64 || d.offset > i64::MAX as u64 {
            return Err(err_format());
        }
        let offset = d.offset as i64;
        let mut base = end.wrapping_sub(d.size as i64).wrapping_sub(offset);
        let o = base.wrapping_add(offset);
        if o < 0 || o >= size as i64 {
            return Err(err_format());
        }
        // Some files give a wrong start: take 0 when a header is there.
        if base > 0
            && read_directory_header(
                &mut &*self.section(offset, (size as i64).min(DIRECTORY_HEADER_MAX))?,
            )
            .is_ok()
        {
            base = 0;
        }
        Ok((d, base))
    }

    /// The offset of the zip64 end-of-directory record, if there is one.
    fn find_directory64_end(&self, end: i64) -> Result<Option<i64>> {
        let at = end - DIRECTORY64_LOC_LEN as i64;
        if at < 0 {
            return Ok(None);
        }
        let loc = self.read_at::<DIRECTORY64_LOC_LEN>(at)?;
        let mut b = ReadBuf(&loc);
        if b.u32() != DIRECTORY64_LOC_SIGNATURE || b.u32() != 0 {
            return Ok(None);
        }
        let p = b.u64() as i64;
        Ok((b.u32() == 1 && p >= 0).then_some(p))
    }

    fn read_directory64_end(&self, off: i64, d: &mut DirectoryEnd) -> Result<()> {
        let end = self.read_at::<DIRECTORY64_END_LEN>(off)?;
        let mut b = ReadBuf(&end);
        if b.u32() != DIRECTORY64_END_SIGNATURE {
            return Err(err_format());
        }
        b.skip(12 + 4 + 4 + 8); // sizes, versions, disks, records on this disk
        d.records = b.u64();
        d.size = b.u64();
        d.offset = b.u64();
        Ok(())
    }
}

impl Reader {
    /// Reads the directory of the archive `data`, Go's `zip.NewReader` over
    /// a `bytes.Reader`.
    pub fn new(data: Rc<Vec<u8>>) -> Result<Reader> {
        Reader::open(Archive::Memory(data))
    }

    /// [`Reader::new`] for the first `size` bytes of the open file `path`.
    /// The reader keeps the file and reads an entry when it is used.
    pub fn from_file(file: fs::File, size: u64, path: &str) -> Result<Reader> {
        let path = path.to_string();
        let file = RefCell::new(Some(file));
        Reader::open(Archive::File { file, size, path })
    }

    /// Go's `zip.OpenReader`.
    pub fn open_file(path: &str) -> Result<Reader> {
        let file = fs::File::open(crate::os::path(path))
            .map_err(|e| errors::path_error("open", path, e))?;
        let info = file
            .metadata()
            .map_err(|e| errors::path_error("stat", path, e))?;
        Reader::from_file(file, info.len(), path)
    }

    /// The length of the archive in bytes.
    pub fn size(&self) -> u64 {
        self.archive.len()
    }

    /// Closes the file of the archive, for the reader and its entries: Windows
    /// may refuse to replace a file that is open. Reading fails from here on,
    /// unless [`Reader::reclaim`] opens it again.
    pub fn release(&self) {
        if let Archive::File { file, .. } = &*self.archive {
            file.take();
        }
    }

    /// Opens the file of the archive again after [`Reader::release`]. The
    /// caller knows that the file at its path is still the same.
    pub fn reclaim(&self) -> Result<()> {
        if let Archive::File { file, path, .. } = &*self.archive {
            let f = fs::File::open(crate::os::path(path))
                .map_err(|e| errors::path_error("open", path, e))?;
            file.replace(Some(f));
        }
        Ok(())
    }

    /// Writes the bytes of the archive, as they are, to `w`.
    pub fn copy_to(&self, w: &mut dyn Write) -> Result<()> {
        let mut at = 0;
        loop {
            let b = self.archive.section(at, COPY_CHUNK as i64)?;
            if b.is_empty() {
                return Ok(());
            }
            w.write_all(&b)?;
            at += b.len() as i64;
        }
    }

    fn open(archive: Archive) -> Result<Reader> {
        let (end, base) = archive.read_directory_end()?;
        let archive = Rc::new(archive);
        let mut file = Vec::new();
        // The record count is only 16 bits: read headers until one is bad,
        // then compare the count modulo 65536.
        let directory = archive.section(base.wrapping_add(end.offset as i64), i64::MAX)?;
        let mut r = &*directory;
        let bad = loop {
            match read_directory_header(&mut r) {
                Ok((header, off)) => file.push(Rc::new(File {
                    header,
                    archive: archive.clone(),
                    header_offset: off.wrapping_add(base),
                })),
                Err(Bad::Eof) => return Err(err_eof()),
                Err(e) => break e,
            }
        };
        if file.len() as u16 != end.records as u16 {
            return Err(bad.error());
        }
        drop(directory);
        Ok(Reader {
            file,
            comment: end.comment,
            archive,
        })
    }
}

impl File {
    /// The length of the local header before the data.
    fn find_body_offset(&self) -> Result<i64> {
        let header = self
            .archive
            .read_at::<FILE_HEADER_LEN>(self.header_offset)?;
        let mut b = ReadBuf(&header);
        if b.u32() != FILE_HEADER_SIGNATURE {
            return Err(err_format());
        }
        b.skip(22);
        Ok(FILE_HEADER_LEN as i64 + b.u16() as i64 + b.u16() as i64)
    }

    /// The offset of the entry's compressed data in the archive.
    pub fn data_offset(&self) -> Result<i64> {
        Ok(self.header_offset + self.find_body_offset()?)
    }

    /// The compressed data, Go's `OpenRaw`: shorter than the header says
    /// when the archive ends first.
    pub fn open_raw(&self) -> Result<Cow<'_, [u8]>> {
        self.archive
            .section(self.data_offset()?, self.header.compressed_size64 as i64)
    }

    /// The compressed data as [`File::open_raw`] gives it, to be read a
    /// piece at a time.
    pub fn raw(&self) -> Result<RawData<'_>> {
        Ok(RawData {
            f: self,
            off: self.data_offset()?,
        })
    }

    /// A reader of the content that checks its size and CRC-32, Go's
    /// `Open`.
    pub fn open(&self) -> Result<FileReader<'_>> {
        self.data_offset()?; // a bad local header goes before a bad method
        let source = match self.method {
            _ if self.is_dir() => Source::Dir,
            STORE => Source::Store(self.open_raw()?, 0),
            DEFLATE => Source::Deflate(Box::default(), self.open_raw()?),
            _ => return Err(err_algorithm()),
        };
        let descriptor = if self.has_data_descriptor() {
            let at = self
                .data_offset()?
                .wrapping_add(self.compressed_size64 as i64);
            Some(self.archive.section(at, DATA_DESCRIPTOR_LEN as i64)?)
        } else {
            None
        };
        Ok(FileReader {
            f: self,
            source,
            descriptor,
            crc: Crc32::new(),
            n: 0,
            err: None,
        })
    }

    /// The whole content through [`File::open`], never more than the header
    /// declares.
    pub fn read_all(&self) -> Result<Vec<u8>> {
        let mut r = self.open()?;
        let mut out = Vec::with_capacity(self.uncompressed_size64.min(1 << 20) as usize);
        let mut buf = vec![0; 32 << 10];
        loop {
            let (n, err) = r.read(&mut buf);
            out.extend_from_slice(&buf[..n]);
            match err {
                Some(e) if e.same(&err_eof()) => return Ok(out),
                Some(e) => return Err(e),
                None => {}
            }
        }
    }
}

/// The compressed data of an entry, read from the archive as it is asked
/// for.
pub struct RawData<'a> {
    f: &'a File,
    off: i64,
}

impl RawData<'_> {
    /// The `n` bytes at `pos`: fewer where the data ends.
    pub fn at(&self, pos: u64, n: usize) -> Result<Cow<'_, [u8]>> {
        let size = self.f.header.compressed_size64;
        let n = i64::try_from(n).unwrap_or(i64::MAX);
        // A size past i64::MAX reads to the end of the archive.
        let n = match i64::try_from(size) {
            Ok(size) => n.min(size.saturating_sub_unsigned(pos).max(0)),
            Err(_) => n,
        };
        self.f
            .archive
            .section(self.off.saturating_add_unsigned(pos), n)
    }

    /// Whether the archive holds as many bytes as the entry declares.
    pub fn is_whole(&self) -> bool {
        let len = self.f.archive.len();
        let start = u64::try_from(self.off).unwrap_or(len);
        self.f.header.compressed_size64 <= len.saturating_sub(start)
    }

    /// Writes all of it to `w`.
    pub fn copy_to(&self, w: &mut dyn Write) -> Result<()> {
        let mut pos = 0;
        loop {
            let b = self.at(pos, COPY_CHUNK)?;
            if b.is_empty() {
                return Ok(());
            }
            w.write_all(&b)?;
            pos += b.len() as u64;
        }
    }
}

enum Source<'a> {
    Dir,
    /// Stored data and how much of it was read.
    Store(Cow<'a, [u8]>, usize),
    Deflate(Box<Decoder>, Cow<'a, [u8]>),
}

/// The reader [`File::open`] returns, Go's checksumReader.
pub struct FileReader<'a> {
    f: &'a File,
    source: Source<'a>,
    descriptor: Option<Cow<'a, [u8]>>,
    crc: Crc32,
    n: u64,
    err: Option<Error>,
}

impl FileReader<'_> {
    /// Go's `Read`: bytes and an error may come together, and the end is
    /// [`err_eof`].
    pub fn read(&mut self, p: &mut [u8]) -> (usize, Option<Error>) {
        if self.err.is_some() {
            return (0, self.err.clone());
        }
        let (n, err) = match &mut self.source {
            Source::Dir => {
                let empty = self.f.uncompressed_size64 == 0;
                return (0, Some(if empty { err_eof() } else { err_format() }));
            }
            Source::Store(b, at) if *at == b.len() => (0, Some(err_eof())),
            Source::Store(b, at) => {
                let n = (b.len() - *at).min(p.len());
                p[..n].copy_from_slice(&b[*at..*at + n]);
                *at += n;
                (n, None)
            }
            Source::Deflate(d, raw) => d.read(raw, p),
        };
        self.crc.write(&p[..n]);
        self.n += n as u64;
        if self.n > self.f.uncompressed_size64 {
            return (0, Some(err_format()));
        }
        let Some(mut err) = err else {
            return (n, None);
        };
        if err.same(&err_eof()) {
            if self.n != self.f.uncompressed_size64 {
                return (0, Some(err_unexpected_eof()));
            }
            err = self.check().err().unwrap_or(err);
        }
        self.err = Some(err.clone());
        (n, Some(err))
    }

    /// Checks the data descriptor, if there is one, and the CRC-32.
    fn check(&self) -> Result<()> {
        let sum = self.crc.sum();
        if let Some(d) = &self.descriptor {
            let mut b = ReadBuf(d);
            if d.len() < 4 {
                return Err(err_unexpected_eof());
            }
            // The signature is optional. After it Go reads 12 bytes, and
            // without it the 8 that follow.
            let mut crc = b.u32();
            let mut need = 12;
            if crc == DATA_DESCRIPTOR_SIGNATURE {
                crc = b.u32();
                need = 16;
            }
            if d.len() < need {
                return Err(err_unexpected_eof());
            }
            if crc != self.f.crc32 || sum != self.f.crc32 {
                return Err(err_checksum());
            }
        } else if self.f.crc32 != 0 && sum != self.f.crc32 {
            return Err(err_checksum());
        }
        Ok(())
    }
}
