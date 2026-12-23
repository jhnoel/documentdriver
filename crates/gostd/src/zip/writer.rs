//! The archive writer (Go's writer.go).
use std::io;

use super::*;
use crate::errors::{self, Result};
use crate::flate::Compressor;
use crate::hash::Crc32;

const BUF_SIZE: usize = 4096;

/// The underlying writer behind a buffer, and the bytes written so far.
/// Unlike std's `BufWriter` it writes nothing when dropped.
struct CountWriter<W: io::Write> {
    w: W,
    buf: Vec<u8>,
    count: u64,
    failed: bool,
}

impl<W: io::Write> CountWriter<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<()> {
        if self.buf.len() + b.len() > BUF_SIZE {
            self.flush()?;
        }
        if b.len() > BUF_SIZE {
            self.pass(b)?;
        } else {
            self.buf.extend_from_slice(b);
        }
        self.count += b.len() as u64;
        Ok(())
    }

    fn pass(&mut self, b: &[u8]) -> io::Result<()> {
        if self.failed {
            return Err(io::Error::other("zip: write after a failed write"));
        }
        let r = self.w.write_all(b);
        self.failed = r.is_err();
        r
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut buf = std::mem::take(&mut self.buf);
        let r = if buf.is_empty() {
            Ok(())
        } else {
            self.pass(&buf)
        };
        buf.clear();
        self.buf = buf;
        r
    }
}

struct Header {
    h: FileHeader,
    offset: u64,
    raw: bool,
}

/// What the bytes written to the archive writer are.
#[derive(Clone, Copy, PartialEq)]
enum Entry {
    /// No entry is open.
    None,
    Dir,
    Raw,
    Store,
    Deflate,
}

/// Writes an archive to `w`, Go's `zip.Writer`.
///
/// Where Go's `CreateHeader` and `CreateRaw` return a writer for the
/// content, here the content is written to the `Writer` itself (it is an
/// `io::Write`) until the next entry or [`Writer::close`].
pub struct Writer<W: io::Write> {
    cw: CountWriter<W>,
    dir: Vec<Header>,
    entry: Entry,
    crc: Crc32,
    raw_count: u64,
    comp_count: u64,
    comp: Option<Box<Compressor>>,
    closed: bool,
    comment: Vec<u8>,
}

fn put16(b: &mut Vec<u8>, v: u16) {
    b.extend_from_slice(&v.to_le_bytes());
}

fn put32(b: &mut Vec<u8>, v: u32) {
    b.extend_from_slice(&v.to_le_bytes());
}

fn put64(b: &mut Vec<u8>, v: u64) {
    b.extend_from_slice(&v.to_le_bytes());
}

/// `v`, or the largest `u32` when it is larger.
fn cap32(v: u64) -> u32 {
    v.min(UINT32_MAX) as u32
}

impl<W: io::Write> Writer<W> {
    /// An archive writer to `w`.
    pub fn new(w: W) -> Writer<W> {
        Writer {
            cw: CountWriter {
                w,
                buf: Vec::with_capacity(BUF_SIZE),
                count: 0,
                failed: false,
            },
            dir: Vec::new(),
            entry: Entry::None,
            crc: Crc32::new(),
            raw_count: 0,
            comp_count: 0,
            comp: None,
            closed: false,
            comment: Vec::new(),
        }
    }

    /// Sets the comment of the archive.
    pub fn set_comment(&mut self, comment: impl Into<Vec<u8>>) -> Result<()> {
        let comment = comment.into();
        if comment.len() as u64 > UINT16_MAX {
            return Err(errors::new("zip: Writer.Comment too long"));
        }
        self.comment = comment;
        Ok(())
    }

    /// Gives back the underlying writer.
    pub fn into_inner(self) -> W {
        self.cw.w
    }

    /// Go's `Create`: starts a deflated entry without a time.
    pub fn create(&mut self, name: &str) -> Result<()> {
        self.create_header(FileHeader {
            name: name.into(),
            method: DEFLATE,
            ..Default::default()
        })
    }

    /// Starts an entry whose content is compressed as it is written, with
    /// its sizes in a data descriptor after it.
    pub fn create_header(&mut self, mut fh: FileHeader) -> Result<()> {
        self.close_entry()?;
        let (valid1, require1) = detect_utf8(&fh.name);
        let (valid2, require2) = detect_utf8(&fh.comment);
        if fh.non_utf8 {
            fh.flags &= !0x800;
        } else if (require1 || require2) && valid1 && valid2 {
            fh.flags |= 0x800;
        }
        fh.creator_version = fh.creator_version & 0xff00 | ZIP_VERSION20;
        fh.reader_version = ZIP_VERSION20;
        if let Some(t) = fh.modified {
            (fh.modified_date, fh.modified_time) = unix_to_ms_dos_time(t);
            // The extended timestamp field, of the modification time only.
            put16(&mut fh.extra, EXT_TIME_EXTRA_ID);
            put16(&mut fh.extra, 5);
            fh.extra.push(1);
            put32(&mut fh.extra, t as u32);
        }
        let entry = if fh.is_dir() {
            fh.method = STORE;
            fh.flags &= !0x8;
            fh.compressed_size = 0;
            fh.compressed_size64 = 0;
            fh.uncompressed_size = 0;
            fh.uncompressed_size64 = 0;
            Entry::Dir
        } else {
            fh.flags |= 0x8;
            match fh.method {
                STORE => Entry::Store,
                DEFLATE => {
                    match &mut self.comp {
                        Some(c) => c.reset(),
                        // Go's zip package compresses at level 5.
                        None => self.comp = Some(Box::new(Compressor::new(5)?)),
                    }
                    Entry::Deflate
                }
                _ => return Err(err_algorithm()),
            }
        };
        self.crc = Crc32::new();
        self.raw_count = 0;
        self.comp_count = 0;
        self.start(fh, false, entry)
    }

    /// Starts an entry whose content is written as it is: already
    /// compressed, with the sizes and CRC-32 of the header. A directory's
    /// name does not keep the content its header states from being written.
    pub fn create_raw(&mut self, mut fh: FileHeader) -> Result<()> {
        self.close_entry()?;
        fh.compressed_size = cap32(fh.compressed_size64);
        fh.uncompressed_size = cap32(fh.uncompressed_size64);
        let empty_dir = fh.is_dir() && fh.compressed_size64 == 0;
        let entry = if empty_dir { Entry::Dir } else { Entry::Raw };
        self.start(fh, true, entry)
    }

    /// Copies an entry of another archive without decompressing it.
    pub fn copy(&mut self, f: &File) -> Result<()> {
        let raw = f.raw()?;
        self.create_raw(f.header.clone())?;
        raw.copy_to(self).map(drop)
    }

    /// Writes the local header and opens the entry.
    fn start(&mut self, h: FileHeader, raw: bool, entry: Entry) -> Result<()> {
        self.dir.push(Header {
            h,
            offset: self.cw.count,
            raw,
        });
        self.write_header()?;
        self.entry = entry;
        Ok(())
    }

    /// Writes the local header of the last entry.
    fn write_header(&mut self) -> Result<()> {
        let Some(Header { h, raw, .. }) = self.dir.last() else {
            return Ok(());
        };
        if h.name.len() as u64 > UINT16_MAX {
            return Err(errors::new("zip: FileHeader.Name too long"));
        }
        if h.extra.len() as u64 > UINT16_MAX {
            return Err(errors::new("zip: FileHeader.Extra too long"));
        }
        // The sizes are known, and go into the header, only for a raw entry
        // without a data descriptor.
        let sized = *raw && !h.has_data_descriptor();
        let mut reader_version = h.reader_version;
        let mut zip64 = Vec::new();
        if sized && (h.compressed_size64 > UINT32_MAX || h.uncompressed_size64 > UINT32_MAX) {
            reader_version = reader_version.max(ZIP_VERSION45);
            put16(&mut zip64, ZIP64_EXTRA_ID);
            put16(&mut zip64, 16);
            put64(&mut zip64, h.uncompressed_size64);
            put64(&mut zip64, h.compressed_size64);
        }
        let mut b =
            Vec::with_capacity(FILE_HEADER_LEN + h.name.len() + h.extra.len() + zip64.len());
        put32(&mut b, FILE_HEADER_SIGNATURE);
        put16(&mut b, reader_version);
        put16(&mut b, h.flags);
        put16(&mut b, h.method);
        put16(&mut b, h.modified_time);
        put16(&mut b, h.modified_date);
        let (crc, comp, uncomp) = match (sized, zip64.is_empty()) {
            (false, _) => (0, 0, 0),
            (true, true) => (
                h.crc32,
                h.compressed_size64 as u32,
                h.uncompressed_size64 as u32,
            ),
            (true, false) => (h.crc32, u32::MAX, u32::MAX),
        };
        put32(&mut b, crc);
        put32(&mut b, comp);
        put32(&mut b, uncomp);
        put16(&mut b, h.name.len() as u16);
        put16(&mut b, (h.extra.len() + zip64.len()) as u16);
        b.extend_from_slice(&h.name);
        b.extend_from_slice(&h.extra);
        b.extend_from_slice(&zip64);
        self.cw.write(&b)?;
        Ok(())
    }

    /// Writes content of the open entry.
    fn put(&mut self, b: &[u8]) -> io::Result<()> {
        match self.entry {
            Entry::None => return Err(io::Error::other("zip: write to closed file")),
            Entry::Dir if b.is_empty() => {}
            Entry::Dir => return Err(io::Error::other("zip: write to directory")),
            Entry::Raw => self.cw.write(b)?,
            Entry::Store => {
                self.crc.write(b);
                self.raw_count += b.len() as u64;
                self.comp_count += b.len() as u64;
                self.cw.write(b)?;
            }
            Entry::Deflate => {
                self.crc.write(b);
                self.raw_count += b.len() as u64;
                let mut rest = b;
                while let (Some(c), false) = (&mut self.comp, rest.is_empty()) {
                    let n = c.write_some(rest);
                    rest = &rest[n..];
                    self.drain()?;
                }
            }
        }
        Ok(())
    }

    /// Writes out what the compressor has made.
    fn drain(&mut self) -> io::Result<()> {
        if let Some(c) = &mut self.comp {
            let out = c.out();
            self.comp_count += out.len() as u64;
            let r = self.cw.write(out);
            out.clear();
            r?;
        }
        Ok(())
    }

    /// Finishes the open entry, if any, with its data descriptor.
    fn close_entry(&mut self) -> Result<()> {
        let entry = std::mem::replace(&mut self.entry, Entry::None);
        if matches!(entry, Entry::None | Entry::Dir) {
            return Ok(());
        }
        if entry == Entry::Deflate {
            if let Some(c) = &mut self.comp {
                c.finish();
            }
            self.drain()?;
        }
        let Some(Header { h, .. }) = self.dir.last_mut() else {
            return Ok(());
        };
        if entry != Entry::Raw {
            h.crc32 = self.crc.sum();
            h.compressed_size64 = self.comp_count;
            h.uncompressed_size64 = self.raw_count;
            if self.comp_count > UINT32_MAX || self.raw_count > UINT32_MAX {
                h.compressed_size = u32::MAX;
                h.uncompressed_size = u32::MAX;
                h.reader_version = ZIP_VERSION45;
            } else {
                h.compressed_size = self.comp_count as u32;
                h.uncompressed_size = self.raw_count as u32;
            }
        }
        if !h.has_data_descriptor() {
            return Ok(());
        }
        let mut b = Vec::with_capacity(24);
        put32(&mut b, DATA_DESCRIPTOR_SIGNATURE);
        put32(&mut b, h.crc32);
        if h.compressed_size64 > UINT32_MAX || h.uncompressed_size64 > UINT32_MAX {
            put64(&mut b, h.compressed_size64);
            put64(&mut b, h.uncompressed_size64);
        } else {
            put32(&mut b, h.compressed_size);
            put32(&mut b, h.uncompressed_size);
        }
        self.cw.write(&b)?;
        Ok(())
    }

    /// Finishes the archive with its central directory.
    pub fn close(&mut self) -> Result<()> {
        self.close_entry()?;
        if self.closed {
            return Err(errors::new("zip: writer closed twice"));
        }
        self.closed = true;
        let start = self.cw.count;
        let mut used_zip64 = false;
        for Header { h, offset, .. } in &mut self.dir {
            let mut reader_version = h.reader_version;
            if h.compressed_size64 >= UINT32_MAX
                || h.uncompressed_size64 >= UINT32_MAX
                || *offset >= UINT32_MAX
            {
                used_zip64 = true;
                reader_version = reader_version.max(ZIP_VERSION45);
                let mut large = [h.uncompressed_size64, h.compressed_size64, *offset].to_vec();
                large.retain(|&v| v >= UINT32_MAX);
                put16(&mut h.extra, ZIP64_EXTRA_ID);
                put16(&mut h.extra, 8 * large.len() as u16);
                for v in large {
                    put64(&mut h.extra, v);
                }
            }
            let mut b = Vec::with_capacity(
                DIRECTORY_HEADER_LEN + h.name.len() + h.extra.len() + h.comment.len(),
            );
            put32(&mut b, DIRECTORY_HEADER_SIGNATURE);
            put16(&mut b, h.creator_version);
            put16(&mut b, reader_version);
            put16(&mut b, h.flags);
            put16(&mut b, h.method);
            put16(&mut b, h.modified_time);
            put16(&mut b, h.modified_date);
            put32(&mut b, h.crc32);
            put32(&mut b, cap32(h.compressed_size64));
            put32(&mut b, cap32(h.uncompressed_size64));
            put16(&mut b, h.name.len() as u16);
            put16(&mut b, h.extra.len() as u16);
            put16(&mut b, h.comment.len() as u16);
            put32(&mut b, 0); // disk number and internal attributes
            put32(&mut b, h.external_attrs);
            put32(&mut b, cap32(*offset));
            b.extend_from_slice(&h.name);
            b.extend_from_slice(&h.extra);
            b.extend_from_slice(&h.comment);
            self.cw.write(&b)?;
        }
        let end = self.cw.count;
        let records = self.dir.len() as u64;
        let size = end - start;

        let mut b = Vec::new();
        if used_zip64 || records >= UINT16_MAX || size >= UINT32_MAX || start >= UINT32_MAX {
            put32(&mut b, DIRECTORY64_END_SIGNATURE);
            put64(&mut b, DIRECTORY64_END_LEN as u64 - 12);
            put16(&mut b, ZIP_VERSION45);
            put16(&mut b, ZIP_VERSION45);
            put64(&mut b, 0); // disk numbers
            put64(&mut b, records);
            put64(&mut b, records);
            put64(&mut b, size);
            put64(&mut b, start);
            put32(&mut b, DIRECTORY64_LOC_SIGNATURE);
            put32(&mut b, 0);
            put64(&mut b, end);
            put32(&mut b, 1);
        }
        put32(&mut b, DIRECTORY_END_SIGNATURE);
        put32(&mut b, 0); // disk numbers
        put16(&mut b, records.min(UINT16_MAX) as u16);
        put16(&mut b, records.min(UINT16_MAX) as u16);
        put32(&mut b, cap32(size));
        put32(&mut b, cap32(start));
        put16(&mut b, self.comment.len() as u16);
        b.extend_from_slice(&self.comment);
        self.cw.write(&b)?;
        self.cw.flush()?;
        Ok(())
    }
}

/// Writes the content of the entry last created.
impl<W: io::Write> io::Write for Writer<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.put(b)?;
        Ok(b.len())
    }
    /// Does nothing: [`Writer::close`] writes everything out.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
