//! The zlib framing of a PNG's pixel data (Go's `compress/zlib`), over `crate::flate`.
use super::ReadError;
use crate::errors;
use crate::flate::{Compressor, DEFAULT_COMPRESSION, Decoder, err_eof, err_unexpected_eof};

/// The Adler-32 checksum.
#[derive(Clone, Copy)]
struct Adler32 {
    a: u32,
    b: u32,
}

impl Adler32 {
    fn new() -> Adler32 {
        Adler32 { a: 1, b: 0 }
    }

    fn write(&mut self, p: &[u8]) {
        // The most bytes before `b` can overflow.
        for part in p.chunks(5552) {
            for &v in part {
                self.a += v as u32;
                self.b += self.a;
            }
            self.a %= 65521;
            self.b %= 65521;
        }
    }

    fn sum(self) -> u32 {
        self.b << 16 | self.a
    }
}

/// Decompresses a zlib stream and verifies its checksum.
pub(super) struct Reader<'a> {
    d: Box<Decoder>,
    /// The stream after its header.
    input: &'a [u8],
    header: usize,
    /// What reading past the end of the input fails with.
    end: ReadError,
    digest: Adler32,
    err: Option<ReadError>,
}

impl<'a> Reader<'a> {
    /// Reads the header of the stream in `data`; a read past `data` fails with `end`.
    pub(super) fn new(data: &'a [u8], end: ReadError) -> Result<Reader<'a>, ReadError> {
        let end = match end {
            ReadError::Eof => ReadError::UnexpectedEof,
            e => e,
        };
        let Some(&[cmf, flg]) = data.first_chunk() else {
            return Err(end);
        };
        if cmf & 0x0f != 8 || cmf >> 4 > 7 || u16::from_be_bytes([cmf, flg]) % 31 != 0 {
            return Err(errors::new("zlib: invalid header").into());
        }
        let mut header = 2;
        if flg & 0x20 != 0 {
            let Some(&id) = data[2..].first_chunk() else {
                return Err(end);
            };
            if u32::from_be_bytes(id) != Adler32::new().sum() {
                return Err(errors::new("zlib: invalid dictionary").into());
            }
            header += 4;
        }
        Ok(Reader {
            d: Box::new(Decoder::new()),
            input: &data[header..],
            header,
            end,
            digest: Adler32::new(),
            err: None,
        })
    }

    /// Go's `Read`: bytes and an error can come together; `Eof` is the
    /// verified end, and errors are sticky.
    pub(super) fn read(&mut self, p: &mut [u8]) -> (usize, Option<ReadError>) {
        if self.err.is_some() {
            return (0, self.err.clone());
        }
        let (n, err) = self.d.read(self.input, p);
        self.digest.write(&p[..n]);
        self.err = err.map(|e| {
            if e.same(&err_unexpected_eof()) {
                return self.end.clone();
            }
            if !e.same(&err_eof()) {
                return e.into();
            }
            match self.input[self.d.consumed()..].first_chunk() {
                None => self.end.clone(),
                Some(&sum) if u32::from_be_bytes(sum) != self.digest.sum() => {
                    errors::new("zlib: invalid checksum").into()
                }
                Some(_) => ReadError::Eof,
            }
        });
        (n, self.err.clone())
    }

    /// Go's `io.ReadFull` of `n` bytes into `buf`, which grows with the data.
    pub(super) fn read_full(&mut self, buf: &mut Vec<u8>, n: usize) -> Result<(), ReadError> {
        let mut have = 0;
        while have < n {
            let want = n.min(have + (1 << 16));
            if buf.len() < want {
                buf.resize(want, 0);
            }
            let (k, err) = self.read(&mut buf[have..want]);
            have += k;
            match err {
                Some(_) if have == n => {}
                Some(ReadError::Eof) if have > 0 => return Err(ReadError::UnexpectedEof),
                Some(e) => return Err(e),
                None => {}
            }
        }
        Ok(())
    }

    /// The number of bytes of a stream read to its end, framing included.
    pub(super) fn consumed(&self) -> usize {
        self.header + self.d.consumed() + 4
    }
}

/// The window `flate` compresses at the default level: one block each.
const WINDOW: usize = 65535;

/// The size of the `bufio.Writer` between the compressor and the chunks.
const HOLD: usize = 1 << 15;

/// Go's `zlib.Writer` at the default level into a `bufio.Writer` into
/// `emit`, called with the same pieces as Go's underlying writer.
pub(super) struct Writer<F: FnMut(&[u8])> {
    c: Box<Compressor>,
    digest: Adler32,
    /// How much of the compressor's window is filled.
    filled: usize,
    held: Vec<u8>,
    emit: F,
}

impl<F: FnMut(&[u8])> Writer<F> {
    pub(super) fn new(emit: F) -> crate::Result<Writer<F>> {
        Ok(Writer {
            c: Box::new(Compressor::new(DEFAULT_COMPRESSION)?),
            digest: Adler32::new(),
            filled: 0,
            held: vec![0x78, 0x9c],
            emit,
        })
    }

    pub(super) fn write(&mut self, p: &[u8]) {
        self.digest.write(p);
        let mut rest = p;
        while !rest.is_empty() {
            let full = self.filled == WINDOW;
            let n = self.c.write_some(rest);
            rest = &rest[n..];
            if full {
                self.drain(0);
                self.filled = 0;
            }
            self.filled += n;
        }
    }

    pub(super) fn close(mut self) {
        self.c.finish();
        // The empty last block: 5 bytes after a stored one.
        self.drain(5);
        self.hold(&self.digest.sum().to_be_bytes());
        if !self.held.is_empty() {
            (self.emit)(&self.held);
        }
    }

    /// Passes on the output of one block, `tail` bytes more after it.
    fn drain(&mut self, tail: usize) {
        let out = std::mem::take(self.c.out());
        // A stored block's content is one write, which skips the buffer
        // when it is large; everything else comes in small ones.
        let stored = out.len().checked_sub(tail + self.filled).filter(|&at| {
            let len = (self.filled as u16).to_le_bytes();
            at >= 4 && out[at - 4..at] == [len[0], len[1], !len[0], !len[1]]
        });
        let (head, content) = out.split_at(stored.unwrap_or(out.len()));
        let (content, tail) = content.split_at(if stored.is_some() { self.filled } else { 0 });
        head.chunks(HOLD).for_each(|p| self.hold(p));
        self.hold(content);
        self.hold(tail);
    }

    /// Go's `bufio.Writer.Write`.
    fn hold(&mut self, mut p: &[u8]) {
        while p.len() > HOLD - self.held.len() {
            if self.held.is_empty() {
                (self.emit)(p);
                return;
            }
            let (now, rest) = p.split_at(HOLD - self.held.len());
            self.held.extend_from_slice(now);
            (self.emit)(&self.held);
            self.held.clear();
            p = rest;
        }
        self.held.extend_from_slice(p);
    }
}
