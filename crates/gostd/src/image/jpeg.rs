//! Port of the decoder of Go's `image/jpeg`.
use super::color::ycbcr_to_rgb;
use super::{Config, Format, Image, rect, zeroed};
use crate::errors::{self, Error, Result};
use std::num::Wrapping;

fn format_error(s: &str) -> Error {
    errors::new(format!("invalid JPEG format: {s}"))
}

fn unsupported(s: &str) -> Error {
    errors::new(format!("unsupported JPEG feature: {s}"))
}

fn unsupported_ratio() -> Error {
    unsupported("luma/chroma subsampling ratio")
}

/// A failed read. The first two are Go's sentinels that the Huffman
/// decoder recovers from.
enum Fail {
    MissingFF00,
    ShortHuffman,
    Eof,
    Other(Error),
}

impl From<Fail> for Error {
    fn from(f: Fail) -> Error {
        match f {
            Fail::MissingFF00 => format_error("missing 0xff00 sequence"),
            Fail::ShortHuffman => format_error("short Huffman data"),
            Fail::Eof => errors::new("unexpected EOF"),
            Fail::Other(e) => e,
        }
    }
}

type Read<T> = std::result::Result<T, Fail>;

const BLOCK_SIZE: usize = 64;
type Block = [i32; BLOCK_SIZE];

const MAX_TH: u8 = 3;
const MAX_TQ: u8 = 3;

/// Zig-zag to natural order.
const UNZIG: [usize; BLOCK_SIZE] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

#[derive(Clone, Copy, Default)]
struct Component {
    /// Sampling factors.
    h: usize,
    v: usize,
    /// Identifier and quantization table.
    c: u8,
    tq: u8,
    /// Expansion factors in flex mode.
    expand_h: usize,
    expand_v: usize,
}

#[derive(Clone, Copy)]
struct Huffman {
    n_codes: i32,
    /// For the next 8 bits: the value above 1 plus the code length, or 0.
    lut: [u16; 256],
    vals: [u8; 256],
    /// Per code length: the least and greatest code (or -1) and the index of the least's value.
    min_codes: [i32; 16],
    max_codes: [i32; 16],
    vals_indices: [i32; 16],
}

const NO_HUFFMAN: Huffman = Huffman {
    n_codes: 0,
    lut: [0; 256],
    vals: [0; 256],
    min_codes: [0; 16],
    max_codes: [0; 16],
    vals_indices: [0; 16],
};

/// The unread bits: the `n` low bits of `a`; `m` masks the highest of them.
#[derive(Clone, Copy, Default)]
struct Bits {
    a: u32,
    m: u32,
    n: i32,
}

struct Decoder<'a> {
    data: &'a [u8],
    pos: usize,
    /// How many bytes to back up after overshooting: 0, 1 or 2.
    n_unreadable: usize,
    bits: Bits,

    width: usize,
    height: usize,
    /// The image being decoded: gray or YCbCr.
    img: Option<Image>,
    black: Option<(Vec<u8>, usize)>,
    /// Non-standard subsampling, expanded pixel by pixel.
    flex: bool,
    max_h: usize,
    max_v: usize,

    ri: usize,
    n_comp: usize,
    baseline: bool,
    progressive: bool,
    jfif: bool,
    adobe_transform: Option<u8>,
    eob_run: u16,

    comp: [Component; 4],
    /// The coefficients of a progressive image, BLOCK_SIZE a block: one flat
    /// list, because only a zeroed list of integers costs no memory until it
    /// is written, and the header alone sets its size.
    prog_coeffs: [Option<Vec<i32>>; 4],
    huff: Box<[[Huffman; 4]; 2]>,
    quant: [Block; 4],
}

impl<'a> Decoder<'a> {
    fn new(data: &'a [u8]) -> Self {
        Decoder {
            data,
            pos: 0,
            n_unreadable: 0,
            bits: Bits::default(),
            width: 0,
            height: 0,
            img: None,
            black: None,
            flex: false,
            max_h: 0,
            max_v: 0,
            ri: 0,
            n_comp: 0,
            baseline: false,
            progressive: false,
            jfif: false,
            adobe_transform: None,
            eob_run: 0,
            comp: Default::default(),
            prog_coeffs: Default::default(),
            huff: Box::new([[NO_HUFFMAN; 4]; 2]),
            quant: [[0; BLOCK_SIZE]; 4],
        }
    }

    // Byte input.

    fn unread_byte_stuffed_byte(&mut self) {
        self.pos -= self.n_unreadable;
        self.n_unreadable = 0;
        if self.bits.n >= 8 {
            self.bits.a >>= 8;
            self.bits.n -= 8;
            self.bits.m >>= 8;
        }
    }

    fn read_byte(&mut self) -> Read<u8> {
        let x = *self.data.get(self.pos).ok_or(Fail::Eof)?;
        self.pos += 1;
        self.n_unreadable = 0;
        Ok(x)
    }

    fn read_byte_stuffed_byte(&mut self) -> Read<u8> {
        self.n_unreadable = 0;
        let x = self.read_byte()?;
        self.n_unreadable = 1;
        if x != 0xff {
            return Ok(x);
        }
        let x = self.read_byte()?;
        self.n_unreadable = 2;
        if x != 0 {
            return Err(Fail::MissingFF00);
        }
        Ok(0xff)
    }

    /// The next `n` bytes, with no care for byte stuffing.
    fn read_full(&mut self, n: usize) -> Read<&'a [u8]> {
        if self.n_unreadable != 0 {
            if self.bits.n >= 8 {
                self.unread_byte_stuffed_byte();
            }
            self.n_unreadable = 0;
        }
        let data = self.data;
        if n > data.len() - self.pos {
            self.pos = data.len();
            return Err(Fail::Eof);
        }
        self.pos += n;
        Ok(&data[self.pos - n..self.pos])
    }

    fn read_two(&mut self) -> Read<[u8; 2]> {
        let b = self.read_full(2)?;
        Ok([b[0], b[1]])
    }

    fn ignore(&mut self, n: usize) -> Read<()> {
        self.read_full(n).map(|_| ())
    }

    // Huffman-coded input.

    fn ensure_n_bits(&mut self, n: i32) -> Read<()> {
        loop {
            let c = match self.read_byte_stuffed_byte() {
                Ok(c) => c,
                Err(Fail::Eof) => return Err(Fail::ShortHuffman),
                Err(e) => return Err(e),
            };
            self.bits.a = self.bits.a << 8 | c as u32;
            self.bits.n += 8;
            self.bits.m = if self.bits.m == 0 {
                1 << 7
            } else {
                self.bits.m << 8
            };
            if self.bits.n >= n {
                return Ok(());
            }
        }
    }

    /// The signed integer encoded in the next `t` bits, t at most 16.
    fn receive_extend(&mut self, t: u8) -> Read<i32> {
        let x = self.decode_bits(t as i32)? as i32;
        if t == 0 {
            return Ok(0);
        }
        Ok(if x < 1 << (t - 1) {
            x + (-1 << t) + 1
        } else {
            x
        })
    }

    fn decode_huffman(&mut self, tc: usize, th: u8) -> Read<u8> {
        if self.huff[tc][th as usize].n_codes == 0 {
            return Err(Fail::Other(format_error("uninitialized Huffman table")));
        }
        let mut fast = true;
        if self.bits.n < 8 {
            match self.ensure_n_bits(8) {
                Ok(()) => {}
                Err(Fail::MissingFF00 | Fail::ShortHuffman) => {
                    // The segment has no more bytes, but the bits already
                    // read may still hold a symbol.
                    if self.n_unreadable != 0 {
                        self.unread_byte_stuffed_byte();
                    }
                    fast = false;
                }
                Err(e) => return Err(e),
            }
        }
        if fast {
            let v =
                self.huff[tc][th as usize].lut[(self.bits.a >> (self.bits.n - 8) & 0xff) as usize];
            if v != 0 {
                let n = (v & 0xff) - 1;
                self.bits.n -= n as i32;
                self.bits.m >>= n;
                return Ok((v >> 8) as u8);
            }
        }
        let mut code = 0i32;
        for i in 0..16 {
            code |= self.decode_bit()? as i32;
            let h = &self.huff[tc][th as usize];
            if code <= h.max_codes[i] {
                return Ok(h.vals[(h.vals_indices[i] + code - h.min_codes[i]) as usize]);
            }
            code <<= 1;
        }
        Err(Fail::Other(format_error("bad Huffman code")))
    }

    fn decode_bit(&mut self) -> Read<bool> {
        if self.bits.n == 0 {
            self.ensure_n_bits(1)?;
        }
        let ret = self.bits.a & self.bits.m != 0;
        self.bits.n -= 1;
        self.bits.m >>= 1;
        Ok(ret)
    }

    fn decode_bits(&mut self, n: i32) -> Read<u32> {
        if self.bits.n < n {
            self.ensure_n_bits(n)?;
        }
        let ret = self.bits.a >> (self.bits.n - n) & ((1 << n) - 1);
        self.bits.n -= n;
        self.bits.m >>= n;
        Ok(ret)
    }

    // Marker segments of `n` bytes.

    fn process_dht(&mut self, mut n: usize) -> Result<()> {
        while n > 0 {
            if n < 17 {
                return Err(format_error("DHT has wrong length"));
            }
            let b = self.read_full(17)?;
            let (tc, th) = (b[0] >> 4, b[0] & 0x0f);
            if tc > 1 {
                return Err(format_error("bad Tc value"));
            }
            if th > MAX_TH || (self.baseline && th > 1) {
                return Err(format_error("bad Th value"));
            }
            let counts = &b[1..17];
            let total: usize = counts.iter().map(|&c| c as usize).sum();
            if total == 0 {
                return Err(format_error("Huffman table has zero length"));
            }
            if total > 256 {
                return Err(format_error("Huffman table has excessive length"));
            }
            if n < total + 17 {
                return Err(format_error("DHT has wrong length"));
            }
            n -= total + 17;
            let vals = self.read_full(total)?;
            let h = &mut self.huff[tc as usize][th as usize];
            h.n_codes = total as i32;
            h.vals[..total].copy_from_slice(vals);

            h.lut = [0; 256];
            let (mut x, mut code) = (0, 0u32);
            for i in 0..8u32 {
                code <<= 1;
                for _ in 0..counts[i as usize] {
                    let base = (code << (7 - i)) as u8;
                    let v = (h.vals[x] as u16) << 8 | (2 + i) as u16;
                    for k in 0..1u32 << (7 - i) {
                        h.lut[(base | k as u8) as usize] = v;
                    }
                    code += 1;
                    x += 1;
                }
            }

            let (mut c, mut index) = (0i32, 0i32);
            for (i, &n) in counts.iter().enumerate() {
                let n = n as i32;
                if n == 0 {
                    (h.min_codes[i], h.max_codes[i], h.vals_indices[i]) = (-1, -1, -1);
                } else {
                    (h.min_codes[i], h.max_codes[i], h.vals_indices[i]) = (c, c + n - 1, index);
                    c += n;
                    index += n;
                }
                c <<= 1;
            }
        }
        Ok(())
    }

    fn process_sof(&mut self, n: usize) -> Result<()> {
        if self.n_comp != 0 {
            return Err(format_error("multiple SOF markers"));
        }
        self.n_comp = match n {
            9 => 1,
            15 => 3,
            18 => 4,
            _ => return Err(unsupported("number of components")),
        };
        let b = self.read_full(n)?;
        if b[0] != 8 {
            return Err(unsupported("precision"));
        }
        self.height = (b[1] as usize) << 8 | b[2] as usize;
        self.width = (b[3] as usize) << 8 | b[4] as usize;
        if b[5] as usize != self.n_comp {
            return Err(format_error("SOF has wrong length"));
        }
        for i in 0..self.n_comp {
            let c = b[6 + 3 * i];
            self.comp[i].c = c;
            if self.comp[..i].iter().any(|p| p.c == c) {
                return Err(format_error("repeated component identifier"));
            }
            self.comp[i].tq = b[8 + 3 * i];
            if self.comp[i].tq > MAX_TQ {
                return Err(format_error("bad Tq value"));
            }
            let hv = b[7 + 3 * i];
            let (mut h, mut v) = ((hv >> 4) as usize, (hv & 0x0f) as usize);
            if !(1..=4).contains(&h) || !(1..=4).contains(&v) {
                return Err(format_error("luma/chroma subsampling ratio"));
            }
            if h == 3 || v == 3 {
                return Err(unsupported_ratio());
            }
            match self.n_comp {
                // One component is never interleaved: its factors do not matter.
                1 => (h, v) = (1, 1),
                4 => {
                    let ok = match i {
                        0 => hv == 0x11 || hv == 0x22,
                        3 => self.comp[0].h == h && self.comp[0].v == v,
                        _ => hv == 0x11,
                    };
                    if !ok {
                        return Err(unsupported_ratio());
                    }
                }
                _ => {}
            }
            (self.max_h, self.max_v) = (self.max_h.max(h), self.max_v.max(v));
            (self.comp[i].h, self.comp[i].v) = (h, v);
        }
        let (max_h, max_v) = (self.max_h, self.max_v);
        let comp = &mut self.comp[..self.n_comp];
        if comp.len() == 3 && comp.iter().any(|c| max_h % c.h != 0 || max_v % c.v != 0) {
            return Err(unsupported_ratio());
        }
        for c in comp {
            (c.expand_h, c.expand_v) = (max_h / c.h, max_v / c.v);
        }
        Ok(())
    }

    fn process_dqt(&mut self, mut n: usize) -> Result<()> {
        while n > 0 {
            n -= 1;
            let x = self.read_byte()?;
            let tq = x & 0x0f;
            if tq > MAX_TQ {
                return Err(format_error("bad Tq value"));
            }
            let size = match x >> 4 {
                0 => 1,
                1 => 2,
                _ => return Err(format_error("bad Pq value")),
            };
            if n < size * BLOCK_SIZE {
                // Go leaves the loop here, and n may be 0.
                break;
            }
            n -= size * BLOCK_SIZE;
            let b = self.read_full(size * BLOCK_SIZE)?;
            for (q, b) in self.quant[tq as usize].iter_mut().zip(b.chunks_exact(size)) {
                *q = b.iter().fold(0, |v, &b| v << 8 | b as i32);
            }
        }
        if n != 0 {
            return Err(format_error("DQT has wrong length"));
        }
        Ok(())
    }

    fn process_dri(&mut self, n: usize) -> Result<()> {
        if n != 2 {
            return Err(format_error("DRI has wrong length"));
        }
        self.ri = u16::from_be_bytes(self.read_two()?) as usize;
        Ok(())
    }

    fn process_app0(&mut self, n: usize) -> Result<()> {
        if n < 5 {
            return Ok(self.ignore(n)?);
        }
        self.jfif = self.read_full(5)? == b"JFIF\0";
        Ok(self.ignore(n - 5)?)
    }

    fn process_app14(&mut self, n: usize) -> Result<()> {
        if n < 12 {
            return Ok(self.ignore(n)?);
        }
        let b = self.read_full(12)?;
        if b.starts_with(b"Adobe") {
            self.adobe_transform = Some(b[11]);
        }
        Ok(self.ignore(n - 12)?)
    }

    /// Allocates the destination image for mxx by myy MCUs.
    fn make_img(&mut self, mxx: usize, myy: usize) -> Result<()> {
        let bounds = rect(0, 0, self.width as i64, self.height as i64);
        // Go's SubImage of an empty rectangle has the zero one.
        let rect = if bounds.empty() {
            Default::default()
        } else {
            bounds
        };
        let image = |format, pix, stride| Image {
            format,
            pix,
            stride,
            rect,
            palette: Vec::new(),
        };
        if self.n_comp == 1 {
            self.img = Some(image(Format::Gray, zeroed(64 * mxx * myy)?, 8 * mxx));
            return Ok(());
        }
        let c = &self.comp;
        let (mut h, mut v) = (self.max_h / c[1].h, self.max_v / c[1].v);
        self.flex = (c[1].h, c[1].v) != (c[2].h, c[2].v)
            || (self.max_h, self.max_v) != (c[0].h, c[0].v)
            || !matches!((h, v), (1 | 2 | 4, 1 | 2));
        if self.flex {
            (h, v) = (1, 1);
        }
        let (w, ht) = (8 * self.max_h * mxx, 8 * self.max_v * myy);
        let (cw, ch) = (w.div_ceil(h), ht.div_ceil(v));
        let (cb, cr) = (w * ht, w * ht + cw * ch);
        self.img = Some(image(
            Format::YCbCr {
                cb,
                cr,
                cstride: cw,
                h,
                v,
            },
            zeroed(cr + cw * ch)?,
            w,
        ));
        if self.n_comp == 4 {
            let (h3, v3) = (c[3].h, c[3].v);
            self.black = Some((zeroed(8 * h3 * mxx * 8 * v3 * myy)?, 8 * h3 * mxx));
        }
        Ok(())
    }

    fn process_sos(&mut self, n: usize) -> Result<()> {
        if self.n_comp == 0 {
            return Err(format_error("missing SOF marker"));
        }
        if n < 6 || 4 + 2 * self.n_comp < n || !n.is_multiple_of(2) {
            return Err(format_error("SOS has wrong length"));
        }
        let b = self.read_full(n)?;
        let n_comp = b[0] as usize;
        if n != 4 + 2 * n_comp {
            return Err(format_error(
                "SOS length inconsistent with number of components",
            ));
        }
        // Each scan component: its index and its DC and AC tables.
        let mut scan: Vec<(usize, u8, u8)> = Vec::with_capacity(n_comp);
        let mut total_hv = 0;
        for s in b[1..1 + 2 * n_comp].as_chunks::<2>().0 {
            let Some(ci) = self.comp[..self.n_comp].iter().rposition(|c| c.c == s[0]) else {
                return Err(format_error("unknown component selector"));
            };
            if scan.iter().any(|p| p.0 == ci) {
                return Err(format_error("repeated component selector"));
            }
            total_hv += self.comp[ci].h * self.comp[ci].v;
            let (td, ta) = (s[1] >> 4, s[1] & 0x0f);
            if td > MAX_TH || (self.baseline && td > 1) {
                return Err(format_error("bad Td value"));
            }
            if ta > MAX_TH || (self.baseline && ta > 1) {
                return Err(format_error("bad Ta value"));
            }
            scan.push((ci, td, ta));
        }
        if self.n_comp > 1 && total_hv > 10 {
            return Err(format_error("total sampling factors too large"));
        }

        // The spectral selection bounds and the successive approximation
        // high and low values.
        let (mut zig_start, mut zig_end, mut ah, mut al) = (0i32, 63i32, 0u32, 0u32);
        if self.progressive {
            let t = &b[1 + 2 * n_comp..];
            (zig_start, zig_end) = (t[0] as i32, t[1] as i32);
            (ah, al) = ((t[2] >> 4) as u32, (t[2] & 0x0f) as u32);
            if (zig_start == 0 && zig_end != 0) || zig_start > zig_end || zig_end >= 64 {
                return Err(format_error("bad spectral selection bounds"));
            }
            if zig_start != 0 && n_comp != 1 {
                return Err(format_error(
                    "progressive AC coefficients for more than one component",
                ));
            }
            if ah != 0 && ah != al + 1 {
                return Err(format_error("bad successive approximation values"));
            }
        }

        let mxx = self.width.div_ceil(8 * self.max_h);
        let myy = self.height.div_ceil(8 * self.max_v);
        if self.img.is_none() {
            self.make_img(mxx, myy)?;
        }
        if self.progressive {
            for &(ci, ..) in &scan {
                if self.prog_coeffs[ci].is_none() {
                    let n = mxx * myy * self.comp[ci].h * self.comp[ci].v * BLOCK_SIZE;
                    if Vec::<i32>::new().try_reserve_exact(n).is_err() {
                        return Err(errors::new("image: out of memory"));
                    }
                    self.prog_coeffs[ci] = Some(vec![0; n]);
                }
            }
        }

        self.bits = Bits::default();
        let (mut mcu, mut expected_rst) = (0usize, 0xd0u8);
        let mut dc = [0i32; 4];
        let mut block_count = 0;
        for my in 0..myy {
            for mx in 0..mxx {
                for &(ci, td, ta) in &scan {
                    let (hi, vi) = (self.comp[ci].h, self.comp[ci].v);
                    for j in 0..hi * vi {
                        let (bx, by);
                        if n_comp != 1 {
                            (bx, by) = (hi * mx + j % hi, vi * my + j / hi);
                        } else {
                            let q = mxx * hi;
                            (bx, by) = (block_count % q, block_count / q);
                            block_count += 1;
                            if bx * 8 >= self.width || by * 8 >= self.height {
                                continue;
                            }
                        }
                        let at = by * mxx * hi + bx;
                        let mut b = match &self.prog_coeffs[ci] {
                            Some(p) => p.as_chunks().0[at],
                            None => [0; BLOCK_SIZE],
                        };
                        if ah != 0 {
                            self.refine(&mut b, ta, zig_start, zig_end, 1 << al)?;
                        } else {
                            self.decode_block(&mut b, &mut dc[ci], td, ta, zig_start, zig_end, al)?;
                        }
                        match &mut self.prog_coeffs[ci] {
                            // Reconstructed after the last scan.
                            Some(p) => p.as_chunks_mut().0[at] = b,
                            None => self.reconstruct_block(b, bx, by, ci),
                        }
                    }
                }
                mcu += 1;
                if self.ri > 0 && mcu % self.ri == 0 && mcu < mxx * myy {
                    let t = self.read_two()?;
                    if t != [0xff, expected_rst] {
                        self.find_rst(t, expected_rst)?;
                    }
                    expected_rst = if expected_rst == 0xd7 {
                        0xd0
                    } else {
                        expected_rst + 1
                    };
                    self.bits = Bits::default();
                    dc = [0; 4];
                    self.eob_run = 0;
                }
            }
        }
        Ok(())
    }

    /// Decodes a block of a sequential or first progressive scan.
    #[allow(clippy::too_many_arguments)]
    fn decode_block(
        &mut self,
        b: &mut Block,
        dc: &mut i32,
        td: u8,
        ta: u8,
        start: i32,
        end: i32,
        al: u32,
    ) -> Read<()> {
        let mut zig = start;
        if zig == 0 {
            zig += 1;
            let value = self.decode_huffman(0, td)?;
            if value > 16 {
                return Err(Fail::Other(unsupported("excessive DC component")));
            }
            *dc = dc.wrapping_add(self.receive_extend(value)?);
            b[0] = *dc << al;
        }
        if zig <= end && self.eob_run > 0 {
            self.eob_run -= 1;
            return Ok(());
        }
        while zig <= end {
            let value = self.decode_huffman(1, ta)?;
            let (val0, val1) = (value >> 4, value & 0x0f);
            if val1 != 0 {
                zig += val0 as i32;
                if zig > end {
                    break;
                }
                b[UNZIG[zig as usize]] = self.receive_extend(val1)? << al;
            } else {
                if val0 != 0x0f {
                    self.read_eob_run(val0)?;
                    self.eob_run -= 1;
                    break;
                }
                zig += 0x0f;
            }
            zig += 1;
        }
        Ok(())
    }

    fn read_eob_run(&mut self, val0: u8) -> Read<()> {
        self.eob_run = 1 << val0;
        if val0 != 0 {
            self.eob_run |= self.decode_bits(val0 as i32)? as u16;
        }
        Ok(())
    }

    /// Decodes a successive approximation refinement block.
    fn refine(&mut self, b: &mut Block, ta: u8, start: i32, end: i32, delta: i32) -> Read<()> {
        if start == 0 {
            if self.decode_bit()? {
                b[0] |= delta;
            }
            return Ok(());
        }
        let mut zig = start;
        if self.eob_run == 0 {
            while zig <= end {
                let mut z = 0;
                let value = self.decode_huffman(1, ta)?;
                let (val0, val1) = (value >> 4, value & 0x0f);
                match val1 {
                    0 => {
                        if val0 != 0x0f {
                            self.read_eob_run(val0)?;
                            break;
                        }
                    }
                    1 => z = if self.decode_bit()? { delta } else { -delta },
                    _ => return Err(Fail::Other(format_error("unexpected Huffman code"))),
                }
                zig = self.refine_non_zeroes(b, zig, end, val0 as i32, delta)?;
                if zig > end {
                    return Err(Fail::Other(format_error("too many coefficients")));
                }
                if z != 0 {
                    b[UNZIG[zig as usize]] = z;
                }
                zig += 1;
            }
        }
        if self.eob_run > 0 {
            self.eob_run -= 1;
            self.refine_non_zeroes(b, zig, end, -1, delta)?;
        }
        Ok(())
    }

    /// Refines non-zero entries in zig-zag order, skipping nz zero ones if nz >= 0.
    fn refine_non_zeroes(
        &mut self,
        b: &mut Block,
        mut zig: i32,
        end: i32,
        mut nz: i32,
        delta: i32,
    ) -> Read<i32> {
        while zig <= end {
            let u = UNZIG[zig as usize];
            if b[u] == 0 {
                if nz == 0 {
                    break;
                }
                nz -= 1;
            } else if self.decode_bit()? {
                b[u] = if b[u] >= 0 {
                    b[u].wrapping_add(delta)
                } else {
                    b[u].wrapping_sub(delta)
                };
            }
            zig += 1;
        }
        Ok(zig)
    }

    fn reconstruct_progressive_image(&mut self) {
        let mxx = self.width.div_ceil(8 * self.max_h);
        for i in 0..self.n_comp {
            let Some(coeffs) = self.prog_coeffs[i].take() else {
                continue;
            };
            let v = 8 * self.max_v / self.comp[i].v;
            let h = 8 * self.max_h / self.comp[i].h;
            let stride = mxx * self.comp[i].h;
            for by in 0..self.height.div_ceil(v) {
                for bx in 0..self.width.div_ceil(h) {
                    self.reconstruct_block(coeffs.as_chunks().0[by * stride + bx], bx, by, i);
                }
            }
        }
    }

    /// Dequantizes a block, inverts its DCT and stores it to the image.
    fn reconstruct_block(&mut self, mut b: Block, bx: usize, by: usize, ci: usize) {
        let c = self.comp[ci];
        for (&u, &q) in UNZIG.iter().zip(&self.quant[c.tq as usize]) {
            b[u] = b[u].wrapping_mul(q);
        }
        idct(&mut b);
        let (h, v) = if self.flex {
            (c.expand_h, c.expand_v)
        } else {
            (1, 1)
        };
        let Some(img) = &mut self.img else { return };
        let (dst, stride) = match (ci, img.format, &mut self.black) {
            (1, Format::YCbCr { cb, cstride, .. }, _) => (&mut img.pix[cb..], cstride),
            (2, Format::YCbCr { cr, cstride, .. }, _) => (&mut img.pix[cr..], cstride),
            (3, _, Some((pix, stride))) => (&mut pix[..], *stride),
            _ => (&mut img.pix[..], img.stride),
        };
        let dst = &mut dst[8 * (by * v * stride + bx * h)..];
        for (y, row) in b.as_chunks::<8>().0.iter().enumerate() {
            for (x, &p) in row.iter().enumerate() {
                let val = p.wrapping_add(128).clamp(0, 255) as u8;
                for yy in 0..v {
                    let at = (y * v + yy) * stride + x * h;
                    dst[at..at + h].fill(val);
                }
            }
        }
    }

    /// Advances past the next restart marker `expected`; t holds the next two bytes.
    fn find_rst(&mut self, mut t: [u8; 2], expected: u8) -> Result<()> {
        loop {
            let keep_ff = if t[0] == 0xff {
                if t[1] == expected {
                    return Ok(());
                }
                if t[1] != 0xff && t[1] != 0 {
                    return Err(format_error("bad RST marker"));
                }
                t[1] == 0xff
            } else {
                t[1] == 0xff
            };
            t = if keep_ff {
                [0xff, self.read_full(1)?[0]]
            } else {
                self.read_two()?
            };
        }
    }

    /// Reads the segments up to the end of the image, or for a config up to the first scan.
    fn decode(&mut self, config_only: bool) -> Result<()> {
        if self.read_two()? != [0xff, 0xd8] {
            return Err(format_error("missing SOI marker"));
        }
        loop {
            let mut t = self.read_two()?;
            while t[0] != 0xff {
                // Extraneous data is ignored, as libjpeg does.
                t = [t[1], self.read_byte()?];
            }
            let mut marker = t[1];
            if marker == 0 {
                continue;
            }
            while marker == 0xff {
                marker = self.read_byte()?;
            }
            if marker == 0xd9 {
                break;
            }
            if (0xd0..=0xd7).contains(&marker) {
                continue;
            }
            let n = u16::from_be_bytes(self.read_two()?) as usize;
            if n < 2 {
                return Err(format_error("short segment length"));
            }
            let n = n - 2;
            match marker {
                0xc0..=0xc2 => {
                    self.baseline = marker == 0xc0;
                    self.progressive = marker == 0xc2;
                    let r = self.process_sof(n);
                    if config_only && self.jfif {
                        return r;
                    }
                    r?;
                }
                0xc4 | 0xdb | 0xdd if config_only => self.ignore(n)?,
                0xc4 => self.process_dht(n)?,
                0xdb => self.process_dqt(n)?,
                0xda if config_only => return Ok(()),
                0xda => self.process_sos(n)?,
                0xdd => self.process_dri(n)?,
                0xe0 => self.process_app0(n)?,
                0xee => self.process_app14(n)?,
                0xe1..=0xef | 0xfe => self.ignore(n)?,
                0..0xc0 => return Err(format_error("unknown marker")),
                _ => return Err(unsupported("unknown marker")),
            }
        }
        if self.progressive {
            self.reconstruct_progressive_image();
        }
        if self.img.is_none() {
            return Err(format_error("missing SOS marker"));
        }
        Ok(())
    }

    fn is_rgb(&self) -> bool {
        !self.jfif
            && (self.adobe_transform == Some(0) || [0, 1, 2].map(|i| self.comp[i].c) == *b"RGB")
    }

    /// The decoded image in its final colour type.
    fn finish(mut self) -> Result<Image> {
        let Some(img) = self.img.take() else {
            return Err(format_error("missing SOS marker"));
        };
        let Format::YCbCr {
            cb,
            cr,
            cstride,
            h,
            v,
        } = img.format
        else {
            return Ok(img);
        };
        let (w, ht) = (img.rect.dx() as usize, img.rect.dy() as usize);
        let interleave = |f: &dyn Fn(usize, usize) -> [u8; 4], format| -> Result<Image> {
            let mut pix = zeroed(4 * w * ht)?;
            for (i, p) in pix.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                p.copy_from_slice(&f(i % w, i / w));
            }
            Ok(Image {
                format,
                pix,
                stride: 4 * w,
                rect: img.rect,
                palette: Vec::new(),
            })
        };
        let ycc = |x: usize, y: usize| {
            let c = y / v * cstride + x / h;
            [
                img.pix[y * img.stride + x],
                img.pix[cb + c],
                img.pix[cr + c],
            ]
        };
        if let Some((black, stride)) = &self.black {
            // Adobe CMYK is inverted: 255 means no ink.
            let Some(transform) = self.adobe_transform else {
                return Err(unsupported(
                    "unknown color model: 4-component JPEG doesn't have Adobe APP14 metadata",
                ));
            };
            let at = |x: usize, y: usize| {
                let [a, b, c] = ycc(x, y);
                let k = 255 - black[y * stride + x];
                if transform != 0 {
                    // YCbCrK: the RGB is the inverted CMY already.
                    let (r, g, b) = ycbcr_to_rgb(a, b, c);
                    [r, g, b, k]
                } else {
                    [255 - a, 255 - b, 255 - c, k]
                }
            };
            return interleave(&at, Format::CMYK);
        }
        if self.is_rgb() {
            let [c0, c1, c2, _] = self.comp;
            if c1.h != c2.h || c0.h % c1.h != 0 || c1.v != c2.v || c0.v % c1.v != 0 {
                return Err(unsupported_ratio());
            }
            let scale = c0.h / c1.h;
            let at = |x: usize, y: usize| {
                let c = y / v * cstride + x / scale;
                [
                    img.pix[y * img.stride + x],
                    img.pix[cb + c],
                    img.pix[cr + c],
                    255,
                ]
            };
            return interleave(&at, Format::RGBA);
        }
        Ok(img)
    }
}

type W = Wrapping<i32>;

/// A fixed-point constant of 60 fractional bits cut to `bits`.
const fn c(x: u64, bits: u32) -> W {
    Wrapping(((x + (1 << (59 - bits))) >> (60 - bits)) as i32)
}

const COS1: u64 = 1130768441178740757;
const SIN1: u64 = 224923827593068887;
const COS3: u64 = 958619196450722178;
const SIN3: u64 = 640528868967736374;
const SQRT2INV: u64 = 815238614083298888;
const SQRT2INV_COS6: u64 = 311978311033955632;
const SQRT2INV_SIN6: u64 = 753182269664427492;

/// A rotation and scaling of (x0, x1).
fn dct_box(x0: W, x1: W, kcos: W, ksin: W) -> (W, W) {
    let ksum = kcos * (x0 + x1);
    (ksum + (ksin - kcos) * x1, ksum - (kcos + ksin) * x0)
}

/// The inverse DCT: rows, then columns.
fn idct(b: &mut Block) {
    for x in b.as_chunks_mut::<8>().0 {
        let [x0, x7, x2, x5, x1, x6, x3, x4] = std::array::from_fn(|i| Wrapping(x[i]));

        let (x0, x1) = (x0 << 17, x1 << 17);
        let (x0, x1) = (x0 + x1, x0 - x1);
        let (x2, x3) = dct_box(x2, x3, c(SQRT2INV_COS6, 18), -c(SQRT2INV_SIN6, 18));
        let (x1, x2) = (x1 + x2, x1 - x2);
        let (x0, x3) = (x0 + x3, x0 - x3);

        let (x4, x7) = (x4 << 7, x7 << 7);
        let (x7, x4) = (x7 + x4, x7 - x4);
        let (x6, x5) = (x6 * c(SQRT2INV, 8), x5 * c(SQRT2INV, 8));
        let (x7, x5) = (x7 + x5, x7 - x5);
        let (x4, x6) = (x4 + x6, x4 - x6);
        let (x4, x7) = dct_box(x4 >> 2, x7 >> 2, c(COS3, 12), -c(SIN3, 12));
        let (x5, x6) = dct_box(x5 >> 2, x6 >> 2, c(COS1, 12), -c(SIN1, 12));

        let out = [
            x0 + x7,
            x1 + x6,
            x2 + x5,
            x3 + x4,
            x3 - x4,
            x2 - x5,
            x1 - x6,
            x0 - x7,
        ];
        for (x, o) in x.iter_mut().zip(out) {
            *x = o.0;
        }
    }
    for i in 0..8 {
        let [x0, x7, x2, x5, x1, x6, x3, x4] = std::array::from_fn(|r| Wrapping(b[r * 8 + i]));

        // The half that makes the final shifts round.
        let x0 = x0 + Wrapping(1 << 19);
        let (x0, x1) = ((x0 + x1) >> 2, (x0 - x1) >> 2);
        let (x2, x3) = dct_box(
            x2 >> 13,
            x3 >> 13,
            c(SQRT2INV_COS6, 12),
            -c(SQRT2INV_SIN6, 12),
        );
        let (x1, x2) = (x1 + x2, x1 - x2);
        let (x0, x3) = (x0 + x3, x0 - x3);

        let (x7, x4) = (x7 + x4, x7 - x4);
        let (x5, x6) = ((x5 >> 13) * c(SQRT2INV, 14), (x6 >> 13) * c(SQRT2INV, 14));
        let (x7, x5) = (x7 + x5, x7 - x5);
        let (x4, x6) = (x4 + x6, x4 - x6);
        let (x4, x7) = dct_box(x4 >> 14, x7 >> 14, c(COS3, 12), -c(SIN3, 12));
        let (x5, x6) = dct_box(x5 >> 14, x6 >> 14, c(COS1, 12), -c(SIN1, 12));

        let out = [
            x0 + x7,
            x1 + x6,
            x2 + x5,
            x3 + x4,
            x3 - x4,
            x2 - x5,
            x1 - x6,
            x0 - x7,
        ];
        for (r, o) in out.into_iter().enumerate() {
            b[r * 8 + i] = (o >> 18).0;
        }
    }
}

/// Go's `jpeg.Decode`.
pub fn decode(data: &[u8]) -> Result<Image> {
    let mut d = Decoder::new(data);
    d.decode(false)?;
    d.finish()
}

/// Go's `jpeg.DecodeConfig`.
pub fn decode_config(data: &[u8]) -> Result<Config> {
    let mut d = Decoder::new(data);
    d.decode(true)?;
    if d.n_comp == 0 {
        return Err(format_error("missing SOF marker"));
    }
    Ok(Config {
        width: d.width as i64,
        height: d.height as i64,
    })
}
