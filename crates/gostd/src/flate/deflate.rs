//! The DEFLATE writer (Go's deflate.go).
use std::io;

use super::fast::{FastEncoder, load32, match_len};
use super::huffman::{BitWriter, HuffmanEncoder, LENGTH_EXTRA_BITS, OFFSET_EXTRA_BITS};
use super::tables::LENGTH_CODES;
use super::tokens::{Tokens, boxed, offset_code};
use crate::Result;

/// Stored blocks only.
pub const NO_COMPRESSION: i64 = 0;
/// The fastest level.
pub const BEST_SPEED: i64 = 1;
/// The level with the smallest output.
pub const BEST_COMPRESSION: i64 = 9;
/// The default level, 6.
pub const DEFAULT_COMPRESSION: i64 = -1;
/// Huffman coding without matches.
pub const HUFFMAN_ONLY: i64 = -2;

const WINDOW_SIZE: i32 = 1 << 15;
const WINDOW_MASK: i32 = WINDOW_SIZE - 1;
const MIN_MATCH_LENGTH: i32 = 4;
const MAX_MATCH_LENGTH: i32 = 258;
const MAX_FLATE_BLOCK_TOKENS: u16 = 1 << 15;
const MAX_STORE_BLOCK_SIZE: usize = 65535;
const HASH_BITS: u32 = 17;
const MAX_HASH_OFFSET: i32 = 1 << 28;

/// The parameters and state of the lazy match finder of levels 7 to 9.
struct Lazy {
    /// Look for a later, better match only below this length.
    lazy: i32,
    /// Stop looking for a better match above this length.
    nice: i32,
    /// The most hash chain entries to search.
    chain: i32,
    /// The literal code of the window, to price literals (level 9).
    h: Option<Box<HuffmanEncoder>>,
    length: i32,
    offset: i32,
    max_insert_index: i32,
    chain_head: i32,
    hash_offset: i32,
    literal_counter: u16,
    index: i32,
    block_start: i32,
    byte_available: bool,
    hash_head: Box<[i32; 1 << HASH_BITS]>,
    hash_prev: Box<[i32; WINDOW_SIZE as usize]>,
}

enum Method {
    Store,
    HuffmanOnly,
    Fast5(FastEncoder),
    Fast6(FastEncoder),
    Lazy(Lazy),
}

/// The compressor behind [`Writer`]: it takes input and leaves output in a
/// buffer the caller drains.
pub(crate) struct Compressor {
    w: BitWriter,
    window: Vec<u8>,
    window_end: usize,
    tokens: Tokens,
    sync: bool,
    method: Method,
}

fn hash4(b: &[u8], i: i32) -> usize {
    (load32(b, i).wrapping_mul(2654435761) >> (32 - HASH_BITS)) as usize
}

impl Lazy {
    fn new(lazy: i32, nice: i32, chain: i32) -> Lazy {
        Lazy {
            lazy,
            nice,
            chain,
            h: None,
            length: MIN_MATCH_LENGTH - 1,
            offset: 0,
            max_insert_index: 0,
            chain_head: -1,
            hash_offset: 1,
            literal_counter: 0,
            index: 0,
            block_start: 0,
            byte_available: false,
            hash_head: boxed(),
            hash_prev: boxed(),
        }
    }

    fn reset(&mut self) {
        self.length = MIN_MATCH_LENGTH - 1;
        self.offset = 0;
        self.max_insert_index = 0;
        self.chain_head = -1;
        self.hash_offset = 1;
        self.literal_counter = 0;
        self.index = 0;
        self.block_start = 0;
        self.byte_available = false;
        self.hash_head.fill(0);
        self.hash_prev.fill(0);
    }

    /// Slides the window when it is nearly used up.
    fn slide(&mut self, window: &mut [u8], window_end: &mut usize) {
        if self.index < 2 * WINDOW_SIZE - (MIN_MATCH_LENGTH + MAX_MATCH_LENGTH) {
            return;
        }
        window.copy_within(WINDOW_SIZE as usize.., 0);
        self.index -= WINDOW_SIZE;
        *window_end -= WINDOW_SIZE as usize;
        self.block_start = if self.block_start >= WINDOW_SIZE {
            self.block_start - WINDOW_SIZE
        } else {
            i32::MAX
        };
        self.hash_offset += WINDOW_SIZE;
        if self.hash_offset > MAX_HASH_OFFSET {
            let delta = self.hash_offset - 1;
            self.hash_offset -= delta;
            self.chain_head -= delta;
            for v in self.hash_prev.iter_mut().chain(self.hash_head.iter_mut()) {
                *v = (*v - delta).max(0);
            }
        }
    }

    /// Enters position `i`, whose hash is `h`, and returns the one before it.
    #[inline(always)]
    fn insert(&mut self, h: usize, i: i32) -> i32 {
        let ch = self.hash_head[h];
        self.hash_prev[(i & WINDOW_MASK) as usize] = ch;
        self.hash_head[h] = i + self.hash_offset;
        ch
    }

    /// Enters the current position unless too little input follows it.
    fn insert_index(&mut self, window: &[u8]) {
        if self.index < self.max_insert_index {
            self.chain_head = self.insert(hash4(window, self.index), self.index);
        }
    }

    /// Writes the tokens as a block when there are as many as one holds.
    fn write_full_block(
        &mut self,
        w: &mut BitWriter,
        tokens: &mut Tokens,
        window: &[u8],
        sync: bool,
    ) {
        if tokens.n == MAX_FLATE_BLOCK_TOKENS {
            self.write_block(w, tokens, window, sync);
        }
    }

    /// Writes the tokens up to the current position as a block.
    fn write_block(&mut self, w: &mut BitWriter, tokens: &mut Tokens, window: &[u8], sync: bool) {
        if self.index > 0 {
            let input = (self.block_start <= self.index)
                .then(|| &window[self.block_start as usize..self.index as usize]);
            self.block_start = self.index;
            w.write_block_dynamic(tokens, input, sync);
        }
        tokens.reset();
    }

    /// The longest worthwhile match at `pos` along the hash chain from
    /// `prev_head`: its length and offset.
    fn find_match(
        &self,
        window: &[u8],
        pos: i32,
        prev_head: i32,
        lookahead: i32,
    ) -> Option<(i32, i32)> {
        let look = lookahead.min(MAX_MATCH_LENGTH);
        let win = &window[..(pos + look) as usize];
        let nice = self.nice.min(look);
        let mut length = MIN_MATCH_LENGTH - 1;
        let mut found = None;
        let mut w_end = win[(pos + length) as usize];
        let w_pos = &win[pos as usize..];
        let min_index = (pos - WINDOW_SIZE).max(0);
        // The least gain, in bits, that makes a match worth taking.
        let mut c_gain = 4;
        const BASE_COST: i64 = 3;

        let mut i = prev_head;
        for _ in 0..self.chain {
            if w_end == win[(i + length) as usize] {
                let n = match_len(&win[i as usize..(i + look) as usize], w_pos);
                if n > length {
                    let mut take = true;
                    if let Some(h) = self.h.as_ref().filter(|_| self.chain >= 100) {
                        let gain = h.bit_length_raw(&w_pos[..n as usize])
                            - OFFSET_EXTRA_BITS[offset_code((pos - i) as u32) as usize & 31] as i64
                            - BASE_COST
                            - LENGTH_EXTRA_BITS[LENGTH_CODES[((n - 3) & 255) as usize] as usize]
                                as i64;
                        take = gain > c_gain;
                        if take {
                            c_gain = gain;
                        }
                    }
                    if take {
                        length = n;
                        found = Some((length, pos - i));
                        if n >= nice {
                            break;
                        }
                        w_end = win[(pos + n) as usize];
                    }
                }
            }
            if i <= min_index {
                // The chain below has been overwritten.
                break;
            }
            i = self.hash_prev[(i & WINDOW_MASK) as usize] - self.hash_offset;
            if i < min_index {
                break;
            }
        }
        found
    }

    /// Looks for a longer match through the end of the previous one that
    /// starts up to 2 bytes later, emitting the bytes skipped.
    fn better_match_at_end(
        &mut self,
        w: &mut BitWriter,
        tokens: &mut Tokens,
        window: &[u8],
        sync: bool,
        (mut length, mut offset): (i32, i32),
        lookahead: i32,
    ) -> (i32, i32) {
        const CHECK_OFF: i32 = 2;
        let prev = self.index - 1;
        if length >= MAX_MATCH_LENGTH - CHECK_OFF || prev + length >= self.max_insert_index {
            return (length, offset);
        }
        let end = lookahead.min(MAX_MATCH_LENGTH + CHECK_OFF) + prev;
        let min_index = (self.index - WINDOW_SIZE).max(0);
        let ch2 = self.hash_head[hash4(window, prev + length)] - self.hash_offset - length;
        if prev - ch2 == offset || ch2 <= min_index + CHECK_OFF {
            return (length, offset);
        }
        let n = match_len(
            &window[(prev + CHECK_OFF) as usize..end as usize],
            &window[(ch2 + CHECK_OFF) as usize..],
        );
        if n <= length {
            return (length, offset);
        }
        length = n;
        offset = prev - ch2;
        for i in (0..CHECK_OFF).rev() {
            if length >= MAX_MATCH_LENGTH
                || window[(prev + i) as usize] != window[(ch2 + i) as usize]
            {
                for j in 0..=i {
                    tokens.add_literal(window[(prev + j) as usize]);
                    self.write_full_block(w, tokens, window, sync);
                    self.index += 1;
                    self.insert_index(window);
                }
                break;
            }
            length += 1;
        }
        (length, offset)
    }

    /// Emits more literals without looking for matches when there has been
    /// none for long.
    fn skip_literals(
        &mut self,
        w: &mut BitWriter,
        tokens: &mut Tokens,
        window: &[u8],
        end: i32,
        sync: bool,
    ) {
        let n = self.literal_counter as i32 - self.chain;
        if n <= 0 {
            return;
        }
        for _ in 0..1 + (n >> 6) {
            if self.index >= end - 1 {
                break;
            }
            tokens.add_literal(window[self.index as usize - 1]);
            self.write_full_block(w, tokens, window, sync);
            self.insert_index(window);
            self.index += 1;
        }
        tokens.add_literal(window[self.index as usize - 1]);
        self.byte_available = false;
        self.write_full_block(w, tokens, window, sync);
    }

    /// Encodes the window up to `end` with lazy matching.
    fn step(
        &mut self,
        w: &mut BitWriter,
        tokens: &mut Tokens,
        window: &[u8],
        end: i32,
        sync: bool,
    ) {
        if end - self.index < MIN_MATCH_LENGTH + MAX_MATCH_LENGTH && !sync {
            return;
        }
        if end != self.index && self.chain > 100 {
            let mut freq = [0u16; 256];
            let len = ((end - self.index) as usize).min(MAX_FLATE_BLOCK_TOKENS as usize);
            for &v in &window[self.index as usize..][..len] {
                freq[v as usize] += 1;
            }
            self.h
                .get_or_insert_with(|| Box::new(HuffmanEncoder::new()))
                .generate(&freq, 15);
        }
        self.max_insert_index = end - (MIN_MATCH_LENGTH - 1);

        loop {
            let lookahead = end - self.index;
            if lookahead < MIN_MATCH_LENGTH + MAX_MATCH_LENGTH {
                if !sync {
                    return;
                }
                if lookahead == 0 {
                    if self.byte_available {
                        tokens.add_literal(window[self.index as usize - 1]);
                        self.byte_available = false;
                    }
                    if tokens.n > 0 {
                        self.write_block(w, tokens, window, sync);
                    }
                    return;
                }
            }
            self.insert_index(window);
            let (mut prev_length, mut prev_offset) = (self.length, self.offset);
            self.length = MIN_MATCH_LENGTH - 1;
            self.offset = 0;
            let min_index = (self.index - WINDOW_SIZE).max(0);
            let head = self.chain_head - self.hash_offset;
            if head >= min_index
                && lookahead > prev_length
                && prev_length < self.lazy
                && let Some(m) = self.find_match(window, self.index, head, lookahead)
            {
                (self.length, self.offset) = m;
            }

            if prev_length >= MIN_MATCH_LENGTH && self.length <= prev_length {
                // The previous match is at least as good: emit it.
                (prev_length, prev_offset) = self.better_match_at_end(
                    w,
                    tokens,
                    window,
                    sync,
                    (prev_length, prev_offset),
                    lookahead,
                );
                tokens.add_match((prev_length - 3) as u32, (prev_offset - 1) as u32);
                // Enter the positions it covers; index and the one before
                // are in already.
                let new_index = self.index + prev_length - 1;
                let last = new_index.min(self.max_insert_index);
                for i in (self.index + 1).min(self.max_insert_index)..last {
                    self.insert(hash4(window, i), i);
                }
                self.index = new_index;
                self.byte_available = false;
                self.length = MIN_MATCH_LENGTH - 1;
                self.write_full_block(w, tokens, window, sync);
                self.literal_counter = 0;
                continue;
            }
            if self.length >= MIN_MATCH_LENGTH {
                self.literal_counter = 0;
            }
            if self.byte_available {
                self.literal_counter = self.literal_counter.wrapping_add(1);
                tokens.add_literal(window[self.index as usize - 1]);
                self.write_full_block(w, tokens, window, sync);
                self.index += 1;
                self.skip_literals(w, tokens, window, end, sync);
            } else {
                self.index += 1;
                self.byte_available = true;
            }
        }
    }
}

impl Compressor {
    /// A compressor of `level`; errors on one Go or this port has not.
    pub(crate) fn new(level: i64) -> Result<Compressor> {
        let mut w = BitWriter::new();
        let mut window = MAX_STORE_BLOCK_SIZE;
        let method = match level {
            NO_COMPRESSION => Method::Store,
            HUFFMAN_ONLY => {
                w.log_new_table_penalty = 10;
                window = 32 << 10;
                Method::HuffmanOnly
            }
            5 | 6 | DEFAULT_COMPRESSION => {
                w.log_new_table_penalty = 7;
                if level == 5 {
                    Method::Fast5(FastEncoder::new())
                } else {
                    Method::Fast6(FastEncoder::new())
                }
            }
            7..=9 => {
                w.log_new_table_penalty = 8;
                window = 2 * WINDOW_SIZE as usize;
                Method::Lazy(match level {
                    7 => Lazy::new(12, 16, 24),
                    8 => Lazy::new(30, 40, 64),
                    _ => Lazy::new(258, 258, 1024),
                })
            }
            1..=4 => crate::bail!("flate: compression level {level} is not ported"),
            _ => crate::bail!(
                "flate: invalid compression level {level}: want value in range [-2, 9]"
            ),
        };
        Ok(Compressor {
            w,
            window: vec![0; window],
            window_end: 0,
            tokens: Tokens::new(),
            sync: false,
            method,
        })
    }

    /// Makes the compressor as good as new.
    pub(crate) fn reset(&mut self) {
        self.w.reset();
        self.sync = false;
        self.window_end = 0;
        self.tokens.reset();
        match &mut self.method {
            Method::Fast5(e) | Method::Fast6(e) => e.reset(),
            Method::Lazy(l) => l.reset(),
            _ => {}
        }
    }

    /// The output so far, for the caller to take.
    pub(crate) fn out(&mut self) -> &mut Vec<u8> {
        &mut self.w.out
    }

    /// Takes some of `b`, at least one byte when it is not empty, and
    /// returns how many. At most about a window of output is added.
    pub(crate) fn write_some(&mut self, b: &[u8]) -> usize {
        if self.window_end == self.window.len() || self.sync {
            self.step();
        }
        if let Method::Lazy(l) = &mut self.method {
            l.slide(&mut self.window, &mut self.window_end);
        }
        let n = b.len().min(self.window.len() - self.window_end);
        self.window[self.window_end..][..n].copy_from_slice(&b[..n]);
        self.window_end += n;
        n
    }

    /// Compresses what the window holds, when it is full or on a flush.
    fn step(&mut self) {
        let sync = self.sync;
        let full = self.window_end == self.window.len();
        let input = &self.window[..self.window_end];
        let (w, tokens) = (&mut self.w, &mut self.tokens);
        let store = |w: &mut BitWriter| {
            w.write_stored_header(input.len(), false);
            w.write_bytes(input);
        };
        match &mut self.method {
            Method::Lazy(l) => {
                return l.step(w, tokens, &self.window, self.window_end as i32, sync);
            }
            _ if input.is_empty() || !(full || sync) => return,
            Method::Store => store(w),
            Method::HuffmanOnly => w.write_block_huff(input, sync),
            Method::Fast5(e) | Method::Fast6(e) if input.len() < 128 => {
                if input.len() <= 32 {
                    store(w);
                } else {
                    w.write_block_huff(input, true);
                }
                tokens.reset();
                e.reset();
            }
            m => {
                match m {
                    Method::Fast5(e) => e.encode::<false>(tokens, input),
                    Method::Fast6(e) => e.encode::<true>(tokens, input),
                    _ => {}
                }
                let n = input.len();
                if tokens.n == 0 {
                    store(w); // no match at all
                } else if tokens.n as usize > n - (n >> 4) {
                    w.write_block_huff(input, sync); // hardly any match
                } else {
                    w.write_block_dynamic(tokens, Some(input), sync);
                }
                tokens.reset();
            }
        }
        self.window_end = 0;
    }

    /// Writes out all input so far and an empty stored block.
    pub(crate) fn sync_flush(&mut self) {
        self.sync = true;
        self.step();
        self.w.write_stored_header(0, false);
        self.w.flush();
        self.sync = false;
    }

    /// Writes out all input and the last block.
    pub(crate) fn finish(&mut self) {
        self.sync = true;
        self.step();
        self.w.write_stored_header(0, true);
        self.w.flush();
        self.sync = false;
    }
}

/// The output held back before it goes to the underlying writer.
const HOLD: usize = 16 << 10;

/// Go's `*flate.Writer`: compresses what is written to it into `w`.
/// `close` must be called to finish the stream.
pub struct Writer<W: io::Write> {
    c: Box<Compressor>,
    w: W,
    closed: bool,
}

impl<W: io::Write> Writer<W> {
    /// Go's `flate.NewWriter`. Levels 1 to 4 are not ported.
    pub fn new(w: W, level: i64) -> Result<Writer<W>> {
        Ok(Writer {
            c: Box::new(Compressor::new(level)?),
            w,
            closed: false,
        })
    }

    /// Starts a new stream into `w`, returning the old writer.
    pub fn reset(&mut self, w: W) -> W {
        self.c.reset();
        self.closed = false;
        std::mem::replace(&mut self.w, w)
    }

    /// Finishes the stream. Closing again does nothing.
    pub fn close(&mut self) -> io::Result<()> {
        if self.closed {
            return Ok(());
        }
        self.c.finish();
        self.drain(0)?;
        self.closed = true;
        Ok(())
    }

    /// Go's `Flush`: all input so far can be decompressed from what `w` got.
    pub fn sync_flush(&mut self) -> io::Result<()> {
        self.check_open()?;
        self.c.sync_flush();
        self.drain(0)
    }

    /// The underlying writer.
    pub fn get_mut(&mut self) -> &mut W {
        &mut self.w
    }

    /// Gives back the underlying writer.
    pub fn into_inner(self) -> W {
        self.w
    }

    fn check_open(&self) -> io::Result<()> {
        if self.closed {
            Err(io::Error::other("flate: closed writer"))
        } else {
            Ok(())
        }
    }

    fn drain(&mut self, hold: usize) -> io::Result<()> {
        let out = self.c.out();
        if out.len() > hold {
            let r = self.w.write_all(out);
            out.clear();
            r?;
        }
        Ok(())
    }
}

impl<W: io::Write> io::Write for Writer<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.check_open()?;
        let mut rest = b;
        while !rest.is_empty() {
            let n = self.c.write_some(rest);
            rest = &rest[n..];
            self.drain(HOLD)?;
        }
        Ok(b.len())
    }
    /// Does nothing, so that generic code cannot change the stream: use
    /// [`Writer::sync_flush`] for Go's `Flush`.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// `data` compressed in one go.
pub fn deflate(data: &[u8], level: i64) -> Result<Vec<u8>> {
    let mut c = Compressor::new(level)?;
    let mut rest = data;
    while !rest.is_empty() {
        let n = c.write_some(rest);
        rest = &rest[n..];
    }
    c.finish();
    Ok(std::mem::take(c.out()))
}
