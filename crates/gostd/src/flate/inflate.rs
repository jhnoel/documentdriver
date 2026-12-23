//! The DEFLATE decoder: miniz_oxide's, behind Go's `Read` and errors.
//!
//! Output leaves through a 32 KiB window, a full window at a time, as in
//! Go, so that a caller can bound it by the bytes really produced and the
//! input really consumed.
use std::io;

use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
use miniz_oxide::inflate::core::{DecompressorOxide, decompress};

use super::err_eof;
use super::exact::Exact;
use crate::errors::ErrorValue;
use crate::{Error, Result};

const WINDOW_SIZE: usize = 1 << 15;

/// Corrupt input before a byte offset, Go's `flate.CorruptInputError`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CorruptInputError(pub i64);

impl ErrorValue for CorruptInputError {
    fn message(&self) -> String {
        format!("flate: corrupt input before offset {}", self.0)
    }
}

/// A decoder that holds no input: every call gets the whole compressed
/// data again, so one decoder can serve many members in turn after
/// [`Decoder::reset`].
pub struct Decoder {
    state: Box<DecompressorOxide>,
    window: Box<[u8]>,
    /// The input bytes consumed.
    pos: usize,
    /// Where the window is written next.
    wr: usize,
    /// The window has not been full yet: a match may not reach before it.
    first: bool,
    /// The bytes decoded.
    produced: u64,
    /// The part of the window to hand out.
    to_read: (usize, usize),
    /// Why decoding stopped.
    err: Option<Error>,
}

impl Default for Decoder {
    fn default() -> Self {
        Decoder::new()
    }
}

impl Decoder {
    /// A decoder at the start of a stream.
    pub fn new() -> Decoder {
        Decoder {
            state: Box::default(),
            window: vec![0; WINDOW_SIZE].into_boxed_slice(),
            pos: 0,
            wr: 0,
            first: true,
            produced: 0,
            to_read: (0, 0),
            err: None,
        }
    }

    /// Goes back to the start of a stream, keeping the buffers.
    pub fn reset(&mut self) {
        self.state.init();
        self.pos = 0;
        self.wr = 0;
        self.first = true;
        self.produced = 0;
        self.to_read = (0, 0);
        self.err = None;
    }

    /// The number of input bytes consumed. At the end of the stream it is
    /// Go's: up to the last byte the stream has a bit in. Between portions
    /// it can be a byte short of Go's, or past it by the next block's
    /// header, which miniz_oxide reads before it hands out a full window.
    pub fn consumed(&self) -> usize {
        self.pos
    }

    /// Go's `Read`: decompresses from `input`, the same slice in every
    /// call since the last reset, into `p`. Like Go's it can return bytes
    /// and an error together; the end of the stream is [`err_eof`].
    pub fn read(&mut self, input: &[u8], p: &mut [u8]) -> (usize, Option<Error>) {
        let (portion, err) = self.next_portion(input, p.len());
        p[..portion.len()].copy_from_slice(portion);
        (portion.len(), err)
    }

    /// [`Decoder::read`] of at most `max` bytes without the copy: the bytes
    /// stay in the decoder until the next call.
    pub fn next_portion(&mut self, input: &[u8], max: usize) -> (&[u8], Option<Error>) {
        if self.to_read.0 == self.to_read.1 && self.err.is_none() {
            self.fill(input);
        }
        let (start, end) = self.to_read;
        let cut = end.min(start.saturating_add(max));
        self.to_read.0 = cut;
        (
            &self.window[start..cut],
            if cut == end { self.err.clone() } else { None },
        )
    }

    /// Decodes until the window is full or the stream stops.
    fn fill(&mut self, input: &[u8]) {
        // In the first window the flag makes miniz_oxide refuse a match
        // that starts before the output; later every distance is valid.
        let flags = if self.first {
            TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF
        } else {
            0
        };
        let rest = input.get(self.pos..).unwrap_or(&[]);
        let (status, read, n) = decompress(&mut self.state, rest, &mut self.window, self.wr, flags);
        self.pos += read;
        self.to_read = (self.wr, self.wr + n);
        self.wr += n;
        self.produced += n as u64;
        match status {
            TINFLStatus::HasMoreOutput if self.wr == WINDOW_SIZE => {
                self.wr = 0;
                self.first = false;
            }
            TINFLStatus::Done => self.err = Some(err_eof()),
            _ => {
                self.err = Some(go_error(
                    input,
                    self.produced + (WINDOW_SIZE - self.wr) as u64,
                ))
            }
        }
    }
}

/// Go's error for a stream miniz_oxide refused. Go's decoder gets no
/// further than the end of the window miniz_oxide was filling, `limit`
/// bytes in all. If it finds nothing wrong up to there the stream is still
/// reported as corrupt, at the offset it reached.
fn go_error(input: &[u8], limit: u64) -> Error {
    let mut d = Exact::new();
    let mut n = 0;
    loop {
        let (p, err) = d.next_portion(input, WINDOW_SIZE);
        n += p.len() as u64;
        match err {
            Some(e) if !e.same(&err_eof()) => return e,
            None if n < limit => {}
            _ => return Error::of(CorruptInputError(d.consumed() as i64)),
        }
    }
}

/// A decoder with its input: Go's `flate.NewReader` over bytes.
pub struct Reader<'a> {
    d: Decoder,
    input: &'a [u8],
}

impl<'a> Reader<'a> {
    /// A reader of the stream at the start of `input`.
    pub fn new(input: &'a [u8]) -> Reader<'a> {
        Reader {
            d: Decoder::new(),
            input,
        }
    }
    /// Go's `Read`, as [`Decoder::read`].
    pub fn read(&mut self, p: &mut [u8]) -> (usize, Option<Error>) {
        self.d.read(self.input, p)
    }
    /// The number of input bytes consumed.
    pub fn consumed(&self) -> usize {
        self.d.consumed()
    }
}

impl io::Read for Reader<'_> {
    fn read(&mut self, p: &mut [u8]) -> io::Result<usize> {
        match Reader::read(self, p) {
            (0, Some(e)) if !e.same(&err_eof()) => Err(io::Error::other(e.to_string())),
            (n, _) => Ok(n),
        }
    }
}

/// All of the stream at the start of `input`, or an error when it is
/// corrupt or decodes to more than `max` bytes.
pub fn inflate(input: &[u8], max: usize) -> Result<Vec<u8>> {
    let mut d = Decoder::new();
    let mut out = Vec::new();
    loop {
        let (p, err) = d.next_portion(input, WINDOW_SIZE);
        if p.len() > max - out.len() {
            crate::bail!("flate: more than {max} bytes of output");
        }
        out.extend_from_slice(p);
        match err {
            Some(e) if e.same(&err_eof()) => return Ok(out),
            Some(e) => return Err(e),
            None => {}
        }
    }
}
