//! The tokens of a block and their histograms (Go's token.go).
use super::huffman::{LENGTH_EXTRA_BITS, LITERAL_COUNT, OFFSET_CODE_COUNT, OFFSET_EXTRA_BITS};
use super::tables::{LENGTH_CODES, OFFSET_CODES};

const LENGTH_SHIFT: u32 = 22;
const MATCH_TYPE: u32 = 1 << 30;
const BASE_MATCH_LENGTH: i32 = 3;

/// The token that ends a block.
pub(super) const END_BLOCK_MARKER: u32 = 256;

/// A literal (below 256), the end-of-block marker, or a match: bits 0-15
/// offset less 1, 16-21 offset code, 22-29 length less 3, 30 set.
#[derive(Clone, Copy)]
pub(super) struct Token(pub(super) u32);

impl Token {
    /// The length less 3 of a match.
    pub(super) fn length(self) -> u8 {
        (self.0 >> LENGTH_SHIFT) as u8
    }
    /// The offset less 1 of a match, with its code above bit 16.
    pub(super) fn offset(self) -> u32 {
        self.0 & ((1 << LENGTH_SHIFT) - 1)
    }
}

/// The tokens of one block with the histograms of their codes.
pub(super) struct Tokens {
    /// Codes from 256 up.
    pub(super) extra_hist: [u16; 32],
    /// Offset codes.
    pub(super) off_hist: [u16; 32],
    /// Literals.
    pub(super) lit_hist: [u16; 256],
    /// The number of tokens; wraps as Go's does.
    pub(super) n: u16,
    tokens: Box<[u32; 65536]>,
}

/// A zeroed boxed array, never on the stack.
pub(super) fn boxed<T: Copy + Default, const N: usize>() -> Box<[T; N]> {
    match vec![T::default(); N].into_boxed_slice().try_into() {
        Ok(b) => b,
        Err(_) => unreachable!("the vector has N elements"),
    }
}

/// The code of an offset less 1.
#[inline(always)]
pub(super) fn offset_code(off: u32) -> u32 {
    if off < 256 {
        OFFSET_CODES[off as usize] as u32
    } else {
        OFFSET_CODES[(off >> 7) as u8 as usize] as u32 + 14
    }
}

/// Go's mFastLog2: an approximate log2, its constants as Go writes them.
#[allow(clippy::excessive_precision)]
fn fast_log2(val: f32) -> f32 {
    let mut ux = val.to_bits() as i32;
    let mut log2 = (((ux >> 23) & 255) - 128) as f32;
    ux &= -0x7f800001;
    ux += 127 << 23;
    let uval = f32::from_bits(ux as u32);
    log2 += ((-0.34484843f32) * uval + 2.02466578f32) * uval - 0.67487759f32;
    log2
}

impl Tokens {
    pub(super) fn new() -> Tokens {
        Tokens {
            extra_hist: [0; 32],
            off_hist: [0; 32],
            lit_hist: [0; 256],
            n: 0,
            tokens: boxed(),
        }
    }

    pub(super) fn reset(&mut self) {
        if self.n == 0 {
            return;
        }
        self.n = 0;
        self.lit_hist = [0; 256];
        self.extra_hist = [0; 32];
        self.off_hist = [0; 32];
    }

    #[inline(always)]
    fn push(&mut self, t: u32) {
        self.tokens[self.n as usize] = t;
        self.n = self.n.wrapping_add(1);
    }

    pub(super) fn add_literals(&mut self, lit: &[u8]) {
        for &v in lit {
            self.add_literal(v);
        }
    }

    #[inline(always)]
    pub(super) fn add_literal(&mut self, v: u8) {
        self.push(v as u32);
        self.lit_hist[v as usize] = self.lit_hist[v as usize].wrapping_add(1);
    }

    #[inline(always)]
    fn add_match_code(&mut self, xlength: u32, xoffset: u32, code: u32) {
        let l = &mut self.extra_hist[(LENGTH_CODES[xlength as u8 as usize] as usize + 1) & 31];
        *l = l.wrapping_add(1);
        let o = &mut self.off_hist[(code & 31) as usize];
        *o = o.wrapping_add(1);
        self.push(MATCH_TYPE | xlength << LENGTH_SHIFT | xoffset | code << 16);
    }

    /// Adds a match of length `xlength + 3` at offset `xoffset + 1`.
    pub(super) fn add_match(&mut self, xlength: u32, xoffset: u32) {
        self.add_match_code(xlength, xoffset, offset_code(xoffset));
    }

    /// Adds a match of any length (not less 3) at offset `xoffset + 1`.
    pub(super) fn add_match_long(&mut self, mut xlength: i32, xoffset: u32) {
        let code = offset_code(xoffset);
        while xlength > 0 {
            let mut xl = xlength;
            if xl > 258 {
                // At least 3 must be left for the next round.
                xl = if xl > 258 + BASE_MATCH_LENGTH {
                    258
                } else {
                    258 - BASE_MATCH_LENGTH
                };
            }
            xlength -= xl;
            self.add_match_code((xl - BASE_MATCH_LENGTH) as u32 & 0xff, xoffset, code);
        }
    }

    pub(super) fn add_eob(&mut self) {
        self.push(END_BLOCK_MARKER);
        self.extra_hist[0] = self.extra_hist[0].wrapping_add(1);
    }

    pub(super) fn slice(&self) -> &[u32] {
        &self.tokens[..self.n as usize]
    }

    /// Go's EstimatedBits: the estimated least size of the block. The
    /// arithmetic is single precision without fused operations, as on
    /// amd64.
    pub(super) fn estimated_bits(&self) -> i64 {
        let mut shannon = 0f32;
        let mut bits = 0i64;
        let mut matches = 0i64;
        let cost = |v: u16, inv: f32| {
            let n = v as f32;
            (-fast_log2(n * inv)).clamp(1.0, 15.0) * n
        };
        if self.n > 0 {
            let inv = 1.0 / self.n as f32;
            for &v in &self.lit_hist {
                if v > 0 {
                    shannon += cost(v, inv);
                }
            }
            shannon += 15.0; // the end-of-block marker
            for (i, &v) in self.extra_hist[1..LITERAL_COUNT - 256].iter().enumerate() {
                if v > 0 {
                    shannon += cost(v, inv);
                    bits += LENGTH_EXTRA_BITS[i] as i64 * v as i64;
                    matches += v as i64;
                }
            }
        }
        if matches > 0 {
            let inv = 1.0 / matches as f32;
            for (i, &v) in self.off_hist[..OFFSET_CODE_COUNT].iter().enumerate() {
                if v > 0 {
                    shannon += cost(v, inv);
                    bits += OFFSET_EXTRA_BITS[i] as i64 * v as i64;
                }
            }
        }
        shannon as i64 + bits
    }
}
