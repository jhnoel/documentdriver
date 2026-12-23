//! Huffman code generation and the block writer (Go's huffman_code.go and
//! huffman_bit_writer.go).
use super::tables::LENGTH_CODES;
use super::tokens::{END_BLOCK_MARKER, Token, Tokens};

pub(super) const LITERAL_COUNT: usize = 286;
pub(super) const OFFSET_CODE_COUNT: usize = 30;
const LENGTH_CODES_START: usize = 257;
const CODEGEN_CODE_COUNT: usize = 19;
const BAD_CODE: u8 = 255;
const MAX_PREDEFINED_TOKENS: u16 = 250;
const MAX_STORE_BLOCK_SIZE: usize = 65535;
const EOB: usize = END_BLOCK_MARKER as usize;
const MAX_INT32: i64 = i32::MAX as i64;

/// The extra bits of each length code.
pub(super) static LENGTH_EXTRA_BITS: [u8; 32] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0, 0, 0, 0,
];
/// The length less 3 each length code starts at.
static LENGTH_BASE: [u8; 32] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 14, 16, 20, 24, 28, 32, 40, 48, 56, 64, 80, 96, 112, 128,
    160, 192, 224, 255, 0, 0, 0,
];
/// The extra bits of each offset code.
pub(super) static OFFSET_EXTRA_BITS: [u8; 32] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13, 14, 14,
];
/// The order code length codes are written in.
static CODEGEN_ORDER: [u8; CODEGEN_CODE_COUNT] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// A code: its bits, reversed, above bit 8, and its length below.
type HCode = u32;

/// The number of code slots in every table.
const SLOTS: usize = 320;

#[inline(always)]
fn code_len(c: HCode) -> u32 {
    c & 0xff
}

const fn hcode(code: u16, len: u32) -> HCode {
    len | (((code << ((16 - len) & 15)).reverse_bits() as u32) << 8)
}

const fn fixed_literal() -> [HCode; SLOTS] {
    let mut t = [0; SLOTS];
    let mut ch = 0u16;
    while (ch as usize) < LITERAL_COUNT {
        t[ch as usize] = match ch {
            0..144 => hcode(ch + 48, 8),
            144..256 => hcode(ch + 400 - 144, 9),
            256..280 => hcode(ch - 256, 7),
            _ => hcode(ch + 192 - 280, 8),
        };
        ch += 1;
    }
    t
}

const fn fixed_offset() -> [HCode; SLOTS] {
    let mut t = [0; SLOTS];
    let mut ch = 0;
    while ch < OFFSET_CODE_COUNT {
        t[ch] = hcode(ch as u16, 5);
        ch += 1;
    }
    t
}

static FIXED_LITERAL: [HCode; SLOTS] = fixed_literal();
static FIXED_OFFSET: [HCode; SLOTS] = fixed_offset();
/// The offset codes of a block without matches: one code of one bit.
static HUFF_OFFSET: [HCode; SLOTS] = {
    let mut t = [0; SLOTS];
    t[0] = hcode(0, 1);
    t
};

/// The bits `freq` takes in `codes`.
fn bit_length(codes: &[HCode; SLOTS], freq: &[u16]) -> i64 {
    codes
        .iter()
        .zip(freq)
        .map(|(&c, &f)| code_len(c) as i64 * f as i64)
        .sum()
}

/// A Huffman code made from a histogram.
pub(super) struct HuffmanEncoder {
    codes: [HCode; SLOTS],
}

#[derive(Clone, Copy, Default)]
struct LevelInfo {
    last_freq: i32,
    next_char_freq: i32,
    next_pair_freq: i32,
    needed: i32,
}

impl HuffmanEncoder {
    pub(super) fn new() -> HuffmanEncoder {
        HuffmanEncoder { codes: [0; SLOTS] }
    }

    /// The bits `b` takes, counting 1 for a byte without a code.
    pub(super) fn bit_length_raw(&self, b: &[u8]) -> i64 {
        b.iter()
            .map(|&f| code_len(self.codes[f as usize]).max(1) as i64)
            .sum()
    }

    /// The bits `freq` takes, or MAX_INT32 when a symbol has no code.
    fn can_encode_len(&self, freq: &[u16]) -> i64 {
        let mut total = 0;
        for (&c, &f) in self.codes.iter().zip(freq) {
            if f != 0 {
                if c == 0 {
                    return MAX_INT32;
                }
                total += f as i64 * code_len(c) as i64;
            }
        }
        total
    }

    /// The number of codes of each length up to `max_bits`, by package
    /// merge. `list` holds frequency and symbol in rising order, at least
    /// three, and a sentinel.
    fn bit_counts(list: &[u32], n: usize, mut max_bits: usize) -> ([i32; 17], usize) {
        max_bits = max_bits.min(n - 1);
        let freq = |i: usize| (list[i] >> 16) as i32;
        let mut levels = [LevelInfo::default(); 17];
        // leaf_counts[i][j]: the literals left of the level j ancestor of
        // the rightmost node at level i.
        let mut leaf_counts = [[0i32; 16]; 16];
        for level in 1..=max_bits {
            levels[level] = LevelInfo {
                last_freq: freq(1),
                next_char_freq: freq(2),
                next_pair_freq: if level == 1 {
                    i32::MAX
                } else {
                    freq(0) + freq(1)
                },
                needed: 0,
            };
            leaf_counts[level][level] = 2;
        }
        levels[max_bits].needed = 2 * n as i32 - 4;

        let mut level = max_bits;
        while level < 16 {
            let l = &mut levels[level];
            if l.next_pair_freq == i32::MAX && l.next_char_freq == i32::MAX {
                // Out of both leaves and pairs: this level and those below
                // are done.
                l.needed = 0;
                levels[level + 1].next_pair_freq = i32::MAX;
                level += 1;
                continue;
            }
            let prev_freq = l.last_freq;
            if l.next_char_freq < l.next_pair_freq {
                // The next item is a leaf.
                let k = leaf_counts[level][level] + 1;
                l.last_freq = l.next_char_freq;
                leaf_counts[level][level] = k;
                let e = list[k as usize];
                l.next_char_freq = if e & 0xffff < 0xffff {
                    (e >> 16) as i32
                } else {
                    i32::MAX
                };
            } else {
                // The next item is a pair from the level below.
                l.last_freq = l.next_pair_freq;
                let save = leaf_counts[level][level];
                leaf_counts[level] = leaf_counts[level - 1];
                leaf_counts[level][level] = save;
                levels[level - 1].needed = 2;
            }
            levels[level].needed -= 1;
            if levels[level].needed == 0 {
                if level == max_bits {
                    break;
                }
                levels[level + 1].next_pair_freq = prev_freq + levels[level].last_freq;
                level += 1;
            } else {
                while levels[level - 1].needed > 0 {
                    level -= 1;
                }
            }
        }

        let mut bit_count = [0i32; 17];
        let counts = &leaf_counts[max_bits];
        for (bits, level) in (1..=max_bits).rev().enumerate() {
            bit_count[bits + 1] = counts[level] - counts[level - 1];
        }
        (bit_count, max_bits)
    }

    /// Makes the code for `freq` with no code longer than `max_bits`.
    pub(super) fn generate(&mut self, freq: &[u16], max_bits: usize) {
        // Frequency above symbol, so that a plain sort orders by both.
        let mut list = [0u32; LITERAL_COUNT + 2];
        let mut n = 0;
        for (i, &f) in freq.iter().enumerate() {
            if f != 0 {
                list[n] = (f as u32) << 16 | i as u32;
                n += 1;
            } else {
                self.codes[i] = 0;
            }
        }
        if n <= 2 {
            for (i, &e) in list[..n].iter().enumerate() {
                self.codes[(e & 0xffff) as usize] = hcode(i as u16, 1);
            }
            return;
        }
        list[..n].sort_unstable();
        list[n] = u32::MAX;
        let (bit_count, max_bits) = Self::bit_counts(&list, n, max_bits);

        let mut code = 0u16;
        let mut end = n;
        for (bits, &count) in bit_count.iter().enumerate().take(max_bits + 1).skip(1) {
            code <<= 1;
            let chunk = &mut list[end - count as usize..end];
            // Codes go in symbol order.
            chunk.sort_unstable_by_key(|e| e & 0xffff);
            for e in chunk {
                self.codes[(*e & 0xffff) as usize] = hcode(code, bits as u32);
                code = code.wrapping_add(1);
            }
            end -= count as usize;
        }
    }
}

/// Writes blocks as a bit stream, reusing the last Huffman table while a
/// new one would not pay.
pub(super) struct BitWriter {
    /// Whole bytes ready for the caller to take.
    pub(super) out: Vec<u8>,
    bits: u64,
    nbits: u32,
    /// The current table codes literals only.
    wrote_huffman: bool,
    literal_encoding: Box<HuffmanEncoder>,
    tmp_lit_encoding: Box<HuffmanEncoder>,
    offset_encoding: Box<HuffmanEncoder>,
    codegen_encoding: Box<HuffmanEncoder>,
    /// The size of the current table's header; when it is not 0 the table
    /// can be reused and its block still needs an end marker.
    prev_header: i64,
    /// The penalty for a new table is its size shifted right by this.
    pub(super) log_new_table_penalty: u32,
    literal_freq: [u16; LENGTH_CODES_START + 32],
    offset_freq: [u16; 32],
    codegen_freq: [u16; CODEGEN_CODE_COUNT],
    codegen: [u8; LITERAL_COUNT + OFFSET_CODE_COUNT + 6],
}

/// The code tables a block's tokens are written with.
#[derive(Clone, Copy)]
enum Tables {
    Fixed,
    Current,
}

/// Adds `$n` low bits of `$v` to the local bit buffer.
macro_rules! put {
    ($out:ident $bits:ident $nbits:ident, $v:expr, $n:expr) => {
        $bits |= ($v as u64) << ($nbits & 63);
        $nbits += $n;
        if $nbits >= 48 {
            $out.extend_from_slice(&$bits.to_le_bytes()[..6]);
            $bits >>= 48;
            $nbits -= 48;
        }
    };
}

impl BitWriter {
    pub(super) fn new() -> BitWriter {
        BitWriter {
            out: Vec::new(),
            bits: 0,
            nbits: 0,
            wrote_huffman: false,
            literal_encoding: Box::new(HuffmanEncoder::new()),
            tmp_lit_encoding: Box::new(HuffmanEncoder::new()),
            offset_encoding: Box::new(HuffmanEncoder::new()),
            codegen_encoding: Box::new(HuffmanEncoder::new()),
            prev_header: 0,
            log_new_table_penalty: 0,
            literal_freq: [0; LENGTH_CODES_START + 32],
            offset_freq: [0; 32],
            codegen_freq: [0; CODEGEN_CODE_COUNT],
            codegen: [0; LITERAL_COUNT + OFFSET_CODE_COUNT + 6],
        }
    }

    pub(super) fn reset(&mut self) {
        self.out.clear();
        self.bits = 0;
        self.nbits = 0;
        self.prev_header = 0;
        self.wrote_huffman = false;
    }

    /// Reports whether the current tables have a code for every symbol of `t`.
    fn can_reuse(&self, t: &Tokens) -> bool {
        let covers =
            |freq: &[u16], codes: &[HCode]| freq.iter().zip(codes).all(|(&f, &c)| f == 0 || c != 0);
        covers(
            &t.off_hist[..OFFSET_CODE_COUNT],
            &self.offset_encoding.codes,
        ) && covers(
            &t.extra_hist[..LITERAL_COUNT - 256],
            &self.literal_encoding.codes[256..],
        ) && covers(&t.lit_hist, &self.literal_encoding.codes)
    }

    #[inline]
    fn write_bits(&mut self, v: u32, n: u32) {
        let (out, mut bits, mut nbits) = (&mut self.out, self.bits, self.nbits);
        put!(out bits nbits, v, n);
        (self.bits, self.nbits) = (bits, nbits);
    }

    fn write_code(&mut self, c: HCode) {
        self.write_bits(c >> 8, code_len(c));
    }

    /// Writes the end marker the current block still needs, if any.
    fn end_block(&mut self) {
        if self.prev_header > 0 {
            self.write_code(self.literal_encoding.codes[EOB]);
            self.prev_header = 0;
        }
    }

    /// Ends the block and pads to a byte boundary.
    pub(super) fn flush(&mut self) {
        self.end_block();
        self.write_out();
    }

    /// Moves the pending bits to `out`, padding the last byte.
    fn write_out(&mut self) {
        let n = self.nbits.div_ceil(8) as usize;
        self.out.extend_from_slice(&self.bits.to_le_bytes()[..n]);
        self.bits = 0;
        self.nbits = 0;
    }

    /// Writes the content of a stored block after its header.
    pub(super) fn write_bytes(&mut self, b: &[u8]) {
        self.write_out(); // the header ends on a byte boundary
        self.out.extend_from_slice(b);
    }

    /// Run-length codes the code lengths of both tables into `codegen` and
    /// counts the codes used.
    fn generate_codegen(&mut self, literals: usize, offsets: usize, huff_offset: bool) {
        self.codegen_freq = [0; CODEGEN_CODE_COUNT];
        let codegen = &mut self.codegen;
        let freq = &mut self.codegen_freq;
        let off = if huff_offset {
            &HUFF_OFFSET
        } else {
            &self.offset_encoding.codes
        };
        for (g, &c) in codegen[..literals]
            .iter_mut()
            .zip(&self.literal_encoding.codes)
        {
            *g = code_len(c) as u8;
        }
        for (g, &c) in codegen[literals..literals + offsets].iter_mut().zip(off) {
            *g = code_len(c) as u8;
        }
        codegen[literals + offsets] = BAD_CODE;

        let mut size = codegen[0];
        let mut count = 1i32;
        let mut out = 0;
        let mut at = 1;
        while size != BAD_CODE {
            let next = codegen[at];
            at += 1;
            if next == size {
                count += 1;
                continue;
            }
            let mut put = |v: u8| {
                codegen[out] = v;
                out += 1;
            };
            if size != 0 {
                put(size);
                freq[size as usize] += 1;
                count -= 1;
                while count >= 3 {
                    let n = count.min(6);
                    put(16);
                    put((n - 3) as u8);
                    freq[16] += 1;
                    count -= n;
                }
            } else {
                while count >= 11 {
                    let n = count.min(138);
                    put(18);
                    put((n - 11) as u8);
                    freq[18] += 1;
                    count -= n;
                }
                if count >= 3 {
                    put(17);
                    put((count - 3) as u8);
                    freq[17] += 1;
                    count = 0;
                }
            }
            for _ in 0..count {
                put(size);
                freq[size as usize] += 1;
            }
            size = next;
            count = 1;
        }
        codegen[out] = BAD_CODE;
        self.codegen_encoding.generate(&self.codegen_freq, 7);
    }

    /// The size of the header with the current tables, and its number of
    /// code length codes.
    fn header_size(&self) -> (i64, usize) {
        let mut n = CODEGEN_CODE_COUNT;
        while n > 4 && self.codegen_freq[CODEGEN_ORDER[n - 1] as usize] == 0 {
            n -= 1;
        }
        let f = |i: usize| self.codegen_freq[i] as i64;
        let size = 3
            + 5
            + 5
            + 4
            + 3 * n as i64
            + bit_length(&self.codegen_encoding.codes, &self.codegen_freq)
            + f(16) * 2
            + f(17) * 3
            + f(18) * 7;
        (size, n)
    }

    /// The bits the block's symbols take in the current tables.
    fn dynamic_reuse_size(&self) -> i64 {
        bit_length(&self.literal_encoding.codes, &self.literal_freq)
            + bit_length(&self.offset_encoding.codes, &self.offset_freq)
    }

    /// The extra bits of the block's matches.
    fn extra_bit_size(&self) -> i64 {
        let sum = |freq: &[u16], bits: &[u8]| -> i64 {
            freq.iter()
                .zip(bits)
                .map(|(&n, &b)| n as i64 * b as i64)
                .sum()
        };
        sum(&self.literal_freq[257..LITERAL_COUNT], &LENGTH_EXTRA_BITS)
            + sum(&self.offset_freq[..OFFSET_CODE_COUNT], &OFFSET_EXTRA_BITS)
    }

    fn fixed_size(&self, extra_bits: i64) -> i64 {
        3 + bit_length(&FIXED_LITERAL, &self.literal_freq)
            + bit_length(&FIXED_OFFSET, &self.offset_freq)
            + extra_bits
    }

    /// The bits `input` takes stored, when one block can hold it.
    fn stored_size(input: Option<&[u8]>) -> Option<i64> {
        input
            .filter(|b| b.len() <= MAX_STORE_BLOCK_SIZE)
            .map(|b| (b.len() as i64 + 5) * 8)
    }

    fn write_dynamic_header(&mut self, literals: usize, offsets: usize, codegens: usize) {
        self.write_bits(4, 3);
        self.write_bits((literals - 257) as u32, 5);
        self.write_bits((offsets - 1) as u32, 5);
        self.write_bits((codegens - 4) as u32, 4);
        for &o in &CODEGEN_ORDER[..codegens] {
            self.write_bits(code_len(self.codegen_encoding.codes[o as usize]), 3);
        }
        let mut i = 0;
        loop {
            let code = self.codegen[i];
            i += 1;
            if code == BAD_CODE {
                break;
            }
            self.write_code(self.codegen_encoding.codes[code as usize]);
            let extra = match code {
                16 => 2,
                17 => 3,
                18 => 7,
                _ => continue,
            };
            self.write_bits(self.codegen[i] as u32, extra);
            i += 1;
        }
    }

    /// Writes the header of a stored block. The empty last block becomes a
    /// fixed Huffman block, which is shorter.
    pub(super) fn write_stored_header(&mut self, length: usize, eof: bool) {
        self.end_block();
        if length == 0 && eof {
            self.write_fixed_header(true);
            self.write_bits(0, 7);
            self.flush();
            return;
        }
        self.write_bits(eof as u32, 3);
        self.flush();
        self.write_bits(length as u32, 16);
        self.write_bits(!(length as u16) as u32, 16);
    }

    fn write_fixed_header(&mut self, eof: bool) {
        self.end_block();
        self.write_bits(2 | eof as u32, 3);
    }

    fn write_stored(&mut self, input: Option<&[u8]>) {
        let b = input.unwrap_or(&[]);
        self.write_stored_header(b.len(), false);
        self.write_bytes(b);
    }

    fn write_fixed(&mut self, tokens: &mut Tokens, sync: bool) {
        self.write_fixed_header(false);
        if !sync {
            tokens.add_eob();
        }
        self.write_tokens(tokens.slice(), Tables::Fixed);
    }

    /// Writes a block of tokens whose source is `input` in the smallest of
    /// the forms Go considers; `sync` ends the block.
    pub(super) fn write_block_dynamic(
        &mut self,
        tokens: &mut Tokens,
        input: Option<&[u8]>,
        sync: bool,
    ) {
        if sync {
            tokens.add_eob();
        } else {
            // The end marker must always have a code.
            tokens.extra_hist[0] = 1;
        }
        if self.wrote_huffman && self.prev_header > 0 {
            // A literal-only table is never reused here.
            self.end_block();
            self.wrote_huffman = false;
        }
        if self.prev_header > 0 && !self.can_reuse(tokens) {
            self.end_block();
        }

        let (literals, offsets) = self.index_tokens(tokens);
        let stored = Self::stored_size(input);
        let extra_bits = if stored.is_some() || self.prev_header > 0 {
            self.extra_bit_size()
        } else {
            0
        };
        let stored_fits = |size: i64| stored.is_some_and(|s| s <= size);

        // Reuse the previous table?
        if self.prev_header > 0 {
            let mut new_size = self.prev_header + tokens.estimated_bits();
            new_size += code_len(self.literal_encoding.codes[EOB]) as i64
                + (new_size >> self.log_new_table_penalty);
            let reuse_size = self.dynamic_reuse_size() + extra_bits;
            let size = if new_size < reuse_size {
                self.end_block();
                new_size
            } else {
                reuse_size
            };
            if tokens.n < MAX_PREDEFINED_TOKENS && self.fixed_size(extra_bits) + 7 < size {
                if stored_fits(size) {
                    self.write_stored(input);
                } else {
                    self.write_fixed(tokens, sync);
                }
                return;
            }
            if stored_fits(size) {
                self.write_stored(input);
                return;
            }
        }

        // A new table?
        if self.prev_header == 0 {
            self.literal_freq[EOB] = 1;
            self.literal_encoding
                .generate(&self.literal_freq[..LITERAL_COUNT], 15);
            self.offset_encoding
                .generate(&self.offset_freq[..OFFSET_CODE_COUNT], 15);
            self.generate_codegen(literals, offsets, false);
            let (header, codegens) = self.header_size();
            let size = header + self.dynamic_reuse_size() + extra_bits;

            if tokens.n < MAX_PREDEFINED_TOKENS {
                let pre_size = self.fixed_size(extra_bits);
                if pre_size <= size {
                    if stored_fits(pre_size) {
                        self.write_stored(input);
                    } else {
                        self.write_fixed(tokens, sync);
                    }
                    return;
                }
            }
            if stored_fits(size) {
                self.write_stored(input);
                return;
            }
            self.write_dynamic_header(literals, offsets, codegens);
            if !sync {
                self.prev_header = header;
            }
            self.wrote_huffman = false;
        }
        if sync {
            self.prev_header = 0;
        }
        self.write_tokens(tokens.slice(), Tables::Current);
    }

    /// Takes the histograms of `t` and returns the number of literal and
    /// offset codes the block needs.
    fn index_tokens(&mut self, t: &Tokens) -> (usize, usize) {
        self.literal_freq[..256].copy_from_slice(&t.lit_hist);
        self.literal_freq[256..288].copy_from_slice(&t.extra_hist);
        self.offset_freq = t.off_hist;
        // The end marker is always counted, so there are at least 257.
        let used = |f: &[u16]| f.iter().rposition(|&v| v != 0).map_or(0, |i| i + 1);
        let literals = used(&self.literal_freq).max(LENGTH_CODES_START);
        let mut offsets = used(&self.offset_freq);
        if offsets == 0 {
            // A dynamic block needs at least one offset code.
            self.offset_freq[0] = 1;
            offsets = 1;
        }
        (literals, offsets)
    }

    fn write_tokens(&mut self, mut tokens: &[u32], tables: Tables) {
        let (lits, offs) = match tables {
            Tables::Fixed => (&FIXED_LITERAL, &FIXED_OFFSET),
            Tables::Current => (&self.literal_encoding.codes, &self.offset_encoding.codes),
        };
        let mut eob = None;
        if let [rest @ .., END_BLOCK_MARKER] = tokens {
            tokens = rest;
            eob = Some(lits[EOB]);
        }
        let out = &mut self.out;
        let (mut bits, mut nbits) = (self.bits, self.nbits);
        for &t in tokens {
            if t < 256 {
                let c = lits[t as usize];
                put!(out bits nbits, c >> 8, code_len(c));
                continue;
            }
            let t = Token(t);
            let length = t.length();
            let lc = (LENGTH_CODES[length as usize] & 31) as usize;
            let c = lits[LENGTH_CODES_START + lc];
            put!(out bits nbits, c >> 8, code_len(c));
            put!(out bits nbits, length.wrapping_sub(LENGTH_BASE[lc]), LENGTH_EXTRA_BITS[lc] as u32);
            let offset = t.offset();
            let oc = (offset >> 16 & 31) as usize;
            let c = offs[oc];
            put!(out bits nbits, c >> 8, code_len(c));
            let extra = OFFSET_EXTRA_BITS[oc] as u32;
            put!(out bits nbits, offset & ((1 << extra) - 1), extra);
        }
        (self.bits, self.nbits) = (bits, nbits);
        if let Some(c) = eob {
            self.write_code(c);
        }
    }

    /// Writes `input` as Huffman coded literals, or stored when that gains
    /// very little; `sync` ends the block.
    pub(super) fn write_block_huff(&mut self, input: &[u8], sync: bool) {
        const LITERALS: usize = EOB + 1;
        const OFFSETS: usize = 1;
        const GUESS_HEADER_SIZE_BITS: i64 = 70 * 8;

        self.literal_freq = [0; LENGTH_CODES_START + 32];
        if !self.wrote_huffman {
            self.offset_freq = [0; 32];
        }
        for &b in input {
            self.literal_freq[b as usize] = self.literal_freq[b as usize].wrapping_add(1);
        }
        let stored = Self::stored_size(Some(input));
        if stored.is_some() && input.len() > 1024 {
            // All frequencies close to the average: incompressible.
            let mut abs = 0f64;
            let avg = input.len() as f64 / 256.0;
            let max = (input.len() * 2) as f64;
            for &v in &self.literal_freq[..256] {
                let diff = v as f64 - avg;
                abs += diff * diff;
                if abs >= max {
                    break;
                }
            }
            if abs < max {
                self.write_stored(Some(input));
                return;
            }
        }
        self.literal_freq[EOB] = 1;
        self.tmp_lit_encoding
            .generate(&self.literal_freq[..LITERALS], 15);
        let mut est_bits = self
            .tmp_lit_encoding
            .can_encode_len(&self.literal_freq[..LITERALS]);
        if est_bits < MAX_INT32 {
            est_bits += if self.prev_header == 0 {
                GUESS_HEADER_SIZE_BITS
            } else {
                self.prev_header
            };
            est_bits += est_bits >> self.log_new_table_penalty;
        }
        if stored.is_some_and(|s| s <= est_bits) {
            self.write_stored(Some(input));
            return;
        }
        if self.prev_header > 0
            && est_bits
                < self
                    .literal_encoding
                    .can_encode_len(&self.literal_freq[..256])
        {
            self.end_block();
        }
        if self.prev_header == 0 {
            std::mem::swap(&mut self.literal_encoding, &mut self.tmp_lit_encoding);
            self.generate_codegen(LITERALS, OFFSETS, true);
            let (header, codegens) = self.header_size();
            self.write_dynamic_header(LITERALS, OFFSETS, codegens);
            self.wrote_huffman = true;
            self.prev_header = header;
        }
        let codes = &self.literal_encoding.codes;
        let out = &mut self.out;
        let (mut bits, mut nbits) = (self.bits, self.nbits);
        for &b in input {
            let c = codes[b as usize];
            put!(out bits nbits, c >> 8, code_len(c));
        }
        (self.bits, self.nbits) = (bits, nbits);
        if sync {
            self.end_block();
            self.wrote_huffman = false;
        }
    }
}
