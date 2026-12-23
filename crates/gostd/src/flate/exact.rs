//! Go's DEFLATE decoder (inflate.go and dict_decoder.go), kept exact and
//! plain. miniz_oxide decodes everything; this one runs only when that
//! refuses a stream, to word the error and place its offset as Go does,
//! when a caller needs the exact count of the input consumed, and in the
//! tests that compare the two.
use super::{CorruptInputError, err_eof, err_unexpected_eof};
use crate::Error;

const MAX_NUM_LIT: usize = 286;
const MAX_NUM_DIST: usize = 30;
const HIST_SIZE: usize = 1 << 15;
const CHUNK_BITS: u32 = 9;
const NUM_CHUNKS: usize = 1 << CHUNK_BITS;
const COUNT_MASK: u32 = 15;
const VALUE_SHIFT: u32 = 4;
static CODE_ORDER: [u8; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// Why decoding stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    Eof,
    UnexpectedEof,
    Corrupt(usize),
}

impl Stop {
    fn error(self) -> Error {
        match self {
            Stop::Eof => err_eof(),
            Stop::UnexpectedEof => err_unexpected_eof(),
            Stop::Corrupt(n) => Error::of(CorruptInputError(n as i64)),
        }
    }
}

/// A Huffman decoding table: 9 bits look up a chunk (bits 0-3 the code
/// length, the rest the symbol); a length of 10 leads to a link table that
/// the rest of the code looks up.
struct HuffmanDecoder {
    min: u32,
    link_bits: u32,
    chunks: [u32; NUM_CHUNKS],
    links: Vec<u32>,
}

impl HuffmanDecoder {
    const fn new() -> HuffmanDecoder {
        HuffmanDecoder {
            min: 0,
            link_bits: 0,
            chunks: [0; NUM_CHUNKS],
            links: Vec::new(),
        }
    }

    /// Builds the table for code lengths of at most 15. Returns false when
    /// they do not make a complete code; an empty one, and one code of one
    /// bit, are allowed.
    fn init(&mut self, lengths: &[u8]) -> bool {
        self.min = 0;
        self.link_bits = 0;
        self.chunks = [0; NUM_CHUNKS];
        self.links.clear();
        let mut count = [0u32; 16];
        for &n in lengths {
            count[n as usize & 15] += 1;
        }
        count[0] = 0;
        let Some(max) = count.iter().rposition(|&c| c != 0) else {
            return true;
        };
        let min = count.iter().position(|&c| c != 0).unwrap_or(0);
        let mut code = 0u32;
        let mut next = [0u32; 16];
        for i in min..=max {
            code <<= 1;
            next[i] = code;
            code += count[i];
        }
        if code != 1 << max && !(code == 1 && max == 1) {
            return false;
        }
        self.min = min as u32;
        if max as u32 > CHUNK_BITS {
            self.link_bits = max as u32 - CHUNK_BITS;
            let link = next[CHUNK_BITS as usize + 1] >> 1;
            for j in link..NUM_CHUNKS as u32 {
                let reverse = (j as u16).reverse_bits() >> (16 - CHUNK_BITS);
                self.chunks[reverse as usize] = (j - link) << VALUE_SHIFT | (CHUNK_BITS + 1);
            }
            self.links
                .resize((NUM_CHUNKS - link as usize) << self.link_bits, 0);
        }
        for (i, &n) in lengths.iter().enumerate() {
            let n = n as u32 & 15;
            if n == 0 {
                continue;
            }
            let code = next[n as usize];
            next[n as usize] += 1;
            let chunk = (i as u32) << VALUE_SHIFT | n;
            let reverse = ((code as u16).reverse_bits() >> (16 - n)) as usize;
            if n <= CHUNK_BITS {
                for c in self.chunks[reverse..].iter_mut().step_by(1 << n) {
                    *c = chunk;
                }
            } else {
                let value = self.chunks[reverse & (NUM_CHUNKS - 1)] >> VALUE_SHIFT;
                let table =
                    &mut self.links[(value as usize) << self.link_bits..][..1 << self.link_bits];
                for c in table[reverse >> CHUNK_BITS..]
                    .iter_mut()
                    .step_by(1 << (n - CHUNK_BITS))
                {
                    *c = chunk;
                }
            }
        }
        true
    }

    /// The chunk the low bits of `b` lead to.
    #[inline(always)]
    fn lookup(&self, b: u64) -> u32 {
        let c = self.chunks[b as usize & (NUM_CHUNKS - 1)];
        if c & COUNT_MASK <= CHUNK_BITS {
            return c;
        }
        let i = (b >> CHUNK_BITS) as usize & ((1 << self.link_bits) - 1);
        self.links
            .get((c >> VALUE_SHIFT << self.link_bits) as usize | i)
            .copied()
            .unwrap_or(0)
    }
}

/// The length less 3 and extra bits of each length code from 257; codes
/// 286 and 287 are invalid.
static LENGTHS: [(u16, u8); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];

/// The base distance and extra bits of distance code `d` below 30.
#[inline(always)]
fn distance(d: u32) -> (usize, u32) {
    if d < 4 {
        (d as usize + 1, 0)
    } else {
        let nb = (d - 2) >> 1;
        ((1 << (nb + 1)) + 1 + (((d & 1) as usize) << nb), nb)
    }
}

/// The step to take next.
#[derive(Clone, Copy)]
enum Step {
    NextBlock,
    /// More of a Huffman block; `true` when a copy is under way.
    Huffman(bool),
    CopyData,
}

/// Which codes the current block uses.
#[derive(Clone, Copy, PartialEq)]
enum Codes {
    Fixed,
    Dynamic,
}

/// Go's decompressor. Every call gets the whole compressed data again.
pub struct Exact {
    pos: usize,
    b: u64,
    nb: u32,
    h1: HuffmanDecoder,
    h2: HuffmanDecoder,
    fixed_lit: HuffmanDecoder,
    fixed_dist: HuffmanDecoder,
    lengths: [u8; MAX_NUM_LIT + MAX_NUM_DIST],
    hist: Box<[u8]>,
    wr: usize,
    rd: usize,
    full: bool,
    step: Step,
    codes: Codes,
    last: bool,
    stop: Option<Stop>,
    to_read: (usize, usize),
    copy_len: usize,
    copy_dist: usize,
}

impl Default for Exact {
    fn default() -> Exact {
        Exact::new()
    }
}

impl Exact {
    /// A decoder at the start of a stream.
    pub fn new() -> Exact {
        let mut lit = [8u8; 288];
        lit[144..256].fill(9);
        lit[256..280].fill(7);
        let mut d = Exact {
            pos: 0,
            b: 0,
            nb: 0,
            h1: HuffmanDecoder::new(),
            h2: HuffmanDecoder::new(),
            fixed_lit: HuffmanDecoder::new(),
            fixed_dist: HuffmanDecoder::new(),
            lengths: [0; MAX_NUM_LIT + MAX_NUM_DIST],
            hist: vec![0; HIST_SIZE].into_boxed_slice(),
            wr: 0,
            rd: 0,
            full: false,
            step: Step::NextBlock,
            codes: Codes::Fixed,
            last: false,
            stop: None,
            to_read: (0, 0),
            copy_len: 0,
            copy_dist: 0,
        };
        d.fixed_lit.init(&lit);
        d.fixed_dist.init(&[5; 32]);
        d
    }

    /// The number of input bytes read, exactly those Go would have read.
    pub fn consumed(&self) -> usize {
        self.pos
    }

    /// The next at most `max` bytes, Go's `Read`: bytes and an error may
    /// come together, and the end is [`err_eof`].
    pub fn next_portion(&mut self, input: &[u8], max: usize) -> (&[u8], Option<Error>) {
        loop {
            let (start, end) = self.to_read;
            if start < end {
                let cut = end.min(start.saturating_add(max));
                self.to_read.0 = cut;
                let err = if cut == end {
                    self.stop.map(Stop::error)
                } else {
                    None
                };
                return (&self.hist[start..cut], err);
            }
            if let Some(s) = self.stop {
                return (&[], Some(s.error()));
            }
            let r = match self.step {
                Step::NextBlock => self.next_block(input),
                Step::Huffman(copying) => self.huffman_block(input, copying),
                Step::CopyData => self.copy_data(input),
            };
            if let Err(s) = r {
                self.stop = Some(s);
                if self.to_read.0 >= self.to_read.1 {
                    self.read_flush();
                }
            }
        }
    }

    /// Hands out what the window has gained since the last time.
    fn read_flush(&mut self) {
        self.to_read = (self.rd, self.wr);
        self.rd = self.wr;
        if self.wr == HIST_SIZE {
            self.wr = 0;
            self.rd = 0;
            self.full = true;
        }
    }

    fn corrupt<T>(&self) -> std::result::Result<T, Stop> {
        Err(Stop::Corrupt(self.pos))
    }

    /// Reads bytes until `n` bits are there.
    #[inline(always)]
    fn need(&mut self, input: &[u8], n: u32) -> std::result::Result<(), Stop> {
        while self.nb < n {
            let Some(&c) = input.get(self.pos) else {
                return Err(Stop::UnexpectedEof);
            };
            self.pos += 1;
            self.b |= (c as u64) << self.nb;
            self.nb += 8;
        }
        Ok(())
    }

    /// The next `n` bits.
    #[inline(always)]
    fn bits(&mut self, input: &[u8], n: u32) -> std::result::Result<u32, Stop> {
        self.need(input, n)?;
        let v = self.b as u32 & ((1 << n) - 1);
        self.b >>= n;
        self.nb -= n;
        Ok(v)
    }

    /// The next symbol of `h`, reading no byte more than it takes (or its
    /// shortest code, if longer).
    fn sym(
        &mut self,
        input: &[u8],
        h: fn(&Exact) -> &HuffmanDecoder,
    ) -> std::result::Result<u32, Stop> {
        let mut n = h(self).min;
        loop {
            self.need(input, n)?;
            let c = h(self).lookup(self.b);
            n = c & COUNT_MASK;
            if n <= self.nb {
                if n == 0 {
                    return self.corrupt();
                }
                self.b >>= n;
                self.nb -= n;
                return Ok(c >> VALUE_SHIFT);
            }
        }
    }

    fn next_block(&mut self, input: &[u8]) -> std::result::Result<(), Stop> {
        let v = self.bits(input, 3)?;
        self.last = v & 1 == 1;
        match v >> 1 {
            0 => self.data_block(input),
            1 => {
                self.codes = Codes::Fixed;
                self.huffman_block(input, false)
            }
            2 => {
                self.read_huffman(input)?;
                self.codes = Codes::Dynamic;
                self.huffman_block(input, false)
            }
            _ => self.corrupt(),
        }
    }

    /// Reads the code tables of a dynamic block.
    fn read_huffman(&mut self, input: &[u8]) -> std::result::Result<(), Stop> {
        self.need(input, 5 + 5 + 4)?;
        let nlit = self.bits(input, 5)? as usize + 257;
        if nlit > MAX_NUM_LIT {
            return self.corrupt();
        }
        let ndist = self.bits(input, 5)? as usize + 1;
        if ndist > MAX_NUM_DIST {
            return self.corrupt();
        }
        let nclen = self.bits(input, 4)? as usize + 4;
        let mut code_lengths = [0u8; 19];
        for &o in &CODE_ORDER[..nclen] {
            code_lengths[o as usize] = self.bits(input, 3)? as u8;
        }
        if !self.h1.init(&code_lengths) {
            return self.corrupt();
        }
        let n = nlit + ndist;
        let mut i = 0;
        while i < n {
            let x = self.sym(input, |d| &d.h1)?;
            if x < 16 {
                self.lengths[i] = x as u8;
                i += 1;
                continue;
            }
            let (base, extra, v) = match x {
                16 if i == 0 => return self.corrupt(),
                16 => (3, 2, self.lengths[i - 1]),
                17 => (3, 3, 0),
                _ => (11, 7, 0),
            };
            let rep = base + self.bits(input, extra)? as usize;
            if i + rep > n {
                return self.corrupt();
            }
            self.lengths[i..i + rep].fill(v);
            i += rep;
        }
        if !self.h1.init(&self.lengths[..nlit]) || !self.h2.init(&self.lengths[nlit..n]) {
            return self.corrupt();
        }
        // Every block ends with the end marker, so its length can always
        // be read at once.
        self.h1.min = self.h1.min.max(self.lengths[256] as u32);
        Ok(())
    }

    /// The bytes of history a copy may reach.
    fn hist_size(&self) -> usize {
        if self.full { HIST_SIZE } else { self.wr }
    }

    /// Copies as much of the pending match as the window has room for.
    /// Returns true when the window must be flushed.
    fn copy_history(&mut self) -> bool {
        let n = copy_match(&mut self.hist, self.wr, self.copy_dist, self.copy_len);
        self.wr += n;
        self.copy_len -= n;
        self.wr == HIST_SIZE || self.copy_len > 0
    }

    /// Decodes a Huffman block until its end or a full window.
    fn huffman_block(&mut self, input: &[u8], copying: bool) -> std::result::Result<(), Stop> {
        if copying && self.copy_history() {
            self.read_flush();
            self.step = Step::Huffman(true);
            return Ok(());
        }
        loop {
            let v = match self.codes {
                Codes::Fixed => self.sym(input, |d| &d.fixed_lit)?,
                Codes::Dynamic => self.sym(input, |d| &d.h1)?,
            };
            if v < 256 {
                self.hist[self.wr] = v as u8;
                self.wr += 1;
                if self.wr == HIST_SIZE {
                    self.read_flush();
                    self.step = Step::Huffman(false);
                    return Ok(());
                }
                continue;
            }
            if v == 256 {
                return self.finish_block();
            }
            let Some(&(base, extra)) = LENGTHS.get(v as usize - 257) else {
                return self.corrupt();
            };
            let length = base as usize + self.bits(input, extra as u32)? as usize;
            let d = match self.codes {
                Codes::Fixed => (self.bits(input, 5)? as u8).reverse_bits() as u32 >> 3,
                Codes::Dynamic => self.sym(input, |d| &d.h2)?,
            };
            if d as usize >= MAX_NUM_DIST {
                return self.corrupt();
            }
            let (base, extra) = distance(d);
            let dist = base + self.bits(input, extra)? as usize;
            if dist > self.hist_size() {
                return self.corrupt();
            }
            (self.copy_len, self.copy_dist) = (length, dist);
            if self.copy_history() {
                self.read_flush();
                self.step = Step::Huffman(true);
                return Ok(());
            }
        }
    }

    /// Starts a stored block.
    fn data_block(&mut self, input: &[u8]) -> std::result::Result<(), Stop> {
        self.nb = 0;
        self.b = 0;
        let rest = input.get(self.pos..).unwrap_or(&[]);
        let Some(&[a, b, c, d]) = rest.first_chunk::<4>() else {
            self.pos += rest.len();
            return Err(Stop::UnexpectedEof);
        };
        self.pos += 4;
        let n = u16::from_le_bytes([a, b]);
        if u16::from_le_bytes([c, d]) != !n {
            return self.corrupt();
        }
        if n == 0 {
            self.read_flush();
            return self.finish_block();
        }
        self.copy_len = n as usize;
        self.copy_data(input)
    }

    /// Copies stored bytes until the window is full or the block ends.
    fn copy_data(&mut self, input: &[u8]) -> std::result::Result<(), Stop> {
        let want = self.copy_len.min(HIST_SIZE - self.wr);
        let rest = input.get(self.pos..).unwrap_or(&[]);
        let n = want.min(rest.len());
        self.hist[self.wr..self.wr + n].copy_from_slice(&rest[..n]);
        self.pos += n;
        self.copy_len -= n;
        self.wr += n;
        if n < want {
            return Err(Stop::UnexpectedEof);
        }
        if self.wr == HIST_SIZE || self.copy_len > 0 {
            self.read_flush();
            self.step = Step::CopyData;
            return Ok(());
        }
        self.finish_block()
    }

    fn finish_block(&mut self) -> std::result::Result<(), Stop> {
        self.step = Step::NextBlock;
        if self.last {
            if self.wr > self.rd {
                self.read_flush();
            }
            return Err(Stop::Eof);
        }
        Ok(())
    }
}

/// Copies `length` bytes from `dist` back in the circular window to `wr`,
/// as many as fit before its end, and returns how many.
#[inline(always)]
fn copy_match(hist: &mut [u8], wr: usize, dist: usize, length: usize) -> usize {
    let end = (wr + length).min(hist.len());
    let mut dst = wr;
    let src = if dist <= wr {
        wr - dist
    } else {
        // The source starts before the wrap.
        let src = wr + hist.len() - dist;
        let n = (hist.len() - src).min(end - dst);
        hist.copy_within(src..src + n, dst);
        dst += n;
        0
    };
    // The source may run into the destination, repeating it.
    while dst < end {
        let n = (dst - src).min(end - dst);
        hist.copy_within(src..src + n, dst);
        dst += n;
    }
    end - wr
}
