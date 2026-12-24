//! Port of Go's `image/png`: the decoder, and the encoder of RGBA images.
use super::color::{Color, NRGBA, RGBA};
use super::zlib;
use super::{Config, Format, Image, ReadError, rect, zeroed};
use crate::errors::{self, Error, Result};
use crate::hash::Crc32;
use std::borrow::Cow;

/// The magic that starts every PNG.
pub(crate) const HEADER: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The size of Go's default `bufio.Reader`.
const BUF_SIZE: usize = 4096;

// Colour types.
const GRAYSCALE: u8 = 0;
const TRUE_COLOR: u8 = 2;
const PALETTED: u8 = 3;
const GRAYSCALE_ALPHA: u8 = 4;
const TRUE_COLOR_ALPHA: u8 = 6;

/// The Adam7 passes: x factor, y factor, x offset, y offset.
const INTERLACING: [[usize; 4]; 7] = [
    [8, 8, 0, 0],
    [8, 8, 4, 0],
    [4, 8, 0, 4],
    [4, 4, 2, 0],
    [2, 4, 0, 2],
    [2, 2, 1, 0],
    [1, 2, 0, 1],
];

/// How far the decoder is in the chunk order the specification requires.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
enum Stage {
    Start,
    SeenIHDR,
    SeenPLTE,
    SeentRNS,
    SeenIDAT,
    SeenIEND,
}

fn format_error(s: impl std::fmt::Display) -> Error {
    errors::new(format!("png: invalid format: {s}"))
}

fn unsupported(s: &str) -> Error {
    errors::new(format!("png: unsupported feature: {s}"))
}

fn order_error() -> ReadError {
    format_error("chunk out of order").into()
}

/// The input, read in the pieces Go reads it in: how much of an IDAT chunk
/// the inflater has consumed when its stream ends decides whether trailing
/// bytes are "too much pixel data".
struct Input<'a> {
    data: &'a [u8],
    /// Bytes left in the 4096-byte `bufio.Reader` of `image.Decode`;
    /// None reads the data directly.
    buffered: Option<usize>,
}

impl Input<'_> {
    /// Reads once, up to `p`'s length; 0 is the end.
    fn read(&mut self, p: &mut [u8]) -> usize {
        let mut n = p.len().min(self.data.len());
        if let Some(left) = &mut self.buffered {
            if *left == 0 && p.len() < BUF_SIZE {
                *left = BUF_SIZE.min(self.data.len());
            }
            if *left > 0 {
                n = n.min(*left);
                *left -= n;
            }
        }
        p[..n].copy_from_slice(&self.data[..n]);
        self.data = &self.data[n..];
        n
    }

    fn read_full(&mut self, p: &mut [u8]) -> Result<(), ReadError> {
        let mut n = 0;
        while n < p.len() {
            match self.read(&mut p[n..]) {
                0 if n == 0 => return Err(ReadError::Eof),
                0 => return Err(ReadError::UnexpectedEof),
                k => n += k,
            }
        }
        Ok(())
    }
}

/// The chunk layer: the input, the running checksum and what is left of the current IDAT.
struct Chunks<'a> {
    r: Input<'a>,
    crc: Crc32,
    idat_length: u32,
}

impl Chunks<'_> {
    /// Reads a chunk's data into the checksum.
    fn read_data(&mut self, p: &mut [u8]) -> Result<(), ReadError> {
        self.r.read_full(p)?;
        self.crc.write(p);
        Ok(())
    }

    /// Reads a chunk's length and type, and starts its checksum.
    fn read_chunk_header(&mut self) -> Result<(u32, [u8; 4]), ReadError> {
        let mut t = [0; 8];
        self.r.read_full(&mut t)?;
        let [a, b, c, d, name @ ..] = t;
        Ok((u32::from_be_bytes([a, b, c, d]), name))
    }

    fn start_crc(&mut self, name: &[u8; 4]) {
        self.crc = Crc32::new();
        self.crc.write(name);
    }

    fn verify_checksum(&mut self) -> Result<(), ReadError> {
        let mut t = [0; 4];
        self.r.read_full(&mut t)?;
        if u32::from_be_bytes(t) != self.crc.sum() {
            return Err(format_error("invalid checksum").into());
        }
        Ok(())
    }
}

impl<'a> Chunks<'a> {
    /// The content of the current and the following IDAT chunks as one
    /// stream, and what reading past its end fails with. Reads nothing.
    fn idat_stream(&self) -> (Cow<'a, [u8]>, ReadError) {
        let r = Input {
            data: self.r.data,
            buffered: None,
        };
        let mut ahead = Chunks {
            r,
            crc: self.crc.clone(),
            idat_length: 0,
        };
        let mut length = self.idat_length as usize;
        let mut stream = Cow::Borrowed(&[][..]);
        loop {
            let data = ahead.r.data;
            let (part, rest) = data.split_at(length.min(data.len()));
            if stream.is_empty() {
                stream = Cow::Borrowed(part);
            } else if !part.is_empty() {
                stream.to_mut().extend_from_slice(part);
            }
            if part.len() < length {
                return (stream, ReadError::Eof);
            }
            ahead.crc.write(part);
            ahead.r.data = rest;
            match ahead.next_idat() {
                Ok(()) => length = ahead.idat_length as usize,
                Err(e) => return (stream, e),
            }
        }
    }

    /// Goes from the end of an IDAT chunk's data to the start of the next one's.
    fn next_idat(&mut self) -> Result<(), ReadError> {
        self.verify_checksum()?;
        let (length, name) = self.read_chunk_header()?;
        if &name != b"IDAT" {
            return Err(format_error("not enough pixel data").into());
        }
        self.idat_length = length;
        self.start_crc(&name);
        Ok(())
    }

    /// Reads past the `n` bytes of the IDAT stream that were consumed, in
    /// the 4096-byte steps of Go's inflater, which can take in some more.
    /// (Go reads the inside of a long stored block in larger steps; that
    /// shows only when garbage follows the stream in its last chunk.)
    fn skip_idat(&mut self, n: usize) -> Result<(), ReadError> {
        let mut buf = [0; BUF_SIZE];
        let mut done = 0;
        while done < n {
            while self.idat_length == 0 {
                self.next_idat()?;
            }
            let k = self
                .r
                .read(&mut buf[..BUF_SIZE.min(self.idat_length as usize)]);
            if k == 0 {
                return Err(ReadError::Eof);
            }
            self.crc.write(&buf[..k]);
            self.idat_length -= k as u32;
            done += k;
        }
        Ok(())
    }
}

struct Decoder<'a> {
    chunks: Chunks<'a>,
    stage: Stage,
    width: usize,
    height: usize,
    depth: u8,
    color_type: u8,
    interlaced: bool,
    /// 256 entries, of which the first `palette_len` count.
    palette: Vec<Color>,
    palette_len: usize,
    /// The transparent colour of a grayscale or truecolour image.
    transparent: Option<[u8; 6]>,
    img: Option<Image>,
}

impl<'a> Decoder<'a> {
    /// Checks the magic.
    fn new(data: &'a [u8], buffered: bool) -> Result<Decoder<'a>> {
        // image.Decode's sniffing has filled the buffer once.
        let buffered = buffered.then_some(BUF_SIZE.min(data.len()));
        let mut chunks = Chunks {
            r: Input { data, buffered },
            crc: Crc32::new(),
            idat_length: 0,
        };
        let mut t = [0; 8];
        chunks.r.read_full(&mut t)?;
        if t != HEADER {
            return Err(format_error("not a PNG file"));
        }
        Ok(Decoder {
            chunks,
            stage: Stage::Start,
            width: 0,
            height: 0,
            depth: 0,
            color_type: 0,
            interlaced: false,
            palette: Vec::new(),
            palette_len: 0,
            transparent: None,
            img: None,
        })
    }

    fn parse_ihdr(&mut self, length: u32) -> Result<(), ReadError> {
        if length != 13 {
            return Err(format_error("bad IHDR length").into());
        }
        let mut t = [0; 13];
        self.chunks.read_data(&mut t)?;
        if t[10] != 0 {
            return Err(unsupported("compression method").into());
        }
        if t[11] != 0 {
            return Err(unsupported("filter method").into());
        }
        if t[12] > 1 {
            return Err(format_error("invalid interlace method").into());
        }
        self.interlaced = t[12] == 1;
        let w = i32::from_be_bytes([t[0], t[1], t[2], t[3]]);
        let h = i32::from_be_bytes([t[4], t[5], t[6], t[7]]);
        if w <= 0 || h <= 0 {
            return Err(format_error("non-positive dimension").into());
        }
        // There can be up to 8 bytes per pixel.
        if (w as i64 * h as i64).checked_mul(8).is_none() {
            return Err(unsupported("dimension overflow").into());
        }
        (self.depth, self.color_type) = (t[8], t[9]);
        let ok = match self.depth {
            1 | 2 | 4 => matches!(self.color_type, GRAYSCALE | PALETTED),
            8 => matches!(
                self.color_type,
                GRAYSCALE | TRUE_COLOR | PALETTED | GRAYSCALE_ALPHA | TRUE_COLOR_ALPHA
            ),
            16 => matches!(
                self.color_type,
                GRAYSCALE | TRUE_COLOR | GRAYSCALE_ALPHA | TRUE_COLOR_ALPHA
            ),
            _ => false,
        };
        if !ok {
            return Err(unsupported(&format!("bit depth {}, color type {}", t[8], t[9])).into());
        }
        (self.width, self.height) = (w as usize, h as usize);
        self.chunks.verify_checksum()
    }

    fn parse_plte(&mut self, length: u32) -> Result<(), ReadError> {
        let np = (length / 3) as usize;
        if !length.is_multiple_of(3) || np == 0 || np > 256 || np > 1 << self.depth {
            return Err(format_error("bad PLTE length").into());
        }
        let mut t = [0; 3 * 256];
        let t = &mut t[..3 * np];
        self.chunks.read_data(t)?;
        match self.color_type {
            PALETTED => {
                self.palette = t
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|c| {
                        RGBA {
                            r: c[0],
                            g: c[1],
                            b: c[2],
                            a: 0xff,
                        }
                        .into()
                    })
                    .collect();
                // The rest is opaque black, as in libpng, for the images
                // whose pixels are out of range.
                self.palette.resize(
                    256,
                    RGBA {
                        a: 0xff,
                        ..RGBA::default()
                    }
                    .into(),
                );
                self.palette_len = np;
            }
            TRUE_COLOR | TRUE_COLOR_ALPHA => {}
            _ => return Err(format_error("PLTE, color type mismatch").into()),
        }
        self.chunks.verify_checksum()
    }

    fn parse_trns(&mut self, length: u32) -> Result<(), ReadError> {
        let bad = || Err(format_error("bad tRNS length").into());
        let n = length as usize;
        let mut t = [0; 256];
        match self.color_type {
            GRAYSCALE | TRUE_COLOR => {
                if n != if self.color_type == GRAYSCALE { 2 } else { 6 } {
                    return bad();
                }
                self.chunks.read_data(&mut t[..n])?;
                let mut c = [0; 6];
                c.copy_from_slice(&t[..6]);
                if self.color_type == GRAYSCALE && self.depth < 8 {
                    c[1] = c[1].wrapping_mul(gray_scale(self.depth));
                }
                self.transparent = Some(c);
            }
            PALETTED => {
                if n > 256 {
                    return bad();
                }
                self.chunks.read_data(&mut t[..n])?;
                self.palette_len = self.palette_len.max(n);
                for (p, &a) in self.palette.iter_mut().zip(&t[..n]) {
                    let RGBA { r, g, b, .. } = p.to_rgba();
                    *p = NRGBA { r, g, b, a }.into();
                }
            }
            _ => return Err(format_error("tRNS, color type mismatch").into()),
        }
        self.chunks.verify_checksum()
    }

    /// The type of the decoded image.
    fn format(&self) -> Format {
        let transparent = self.transparent.is_some();
        match (self.color_type, self.depth) {
            (PALETTED, _) => Format::Paletted,
            (GRAYSCALE, 16) if !transparent => Format::Gray16,
            (GRAYSCALE, _) if !transparent => Format::Gray,
            (TRUE_COLOR, 16) if !transparent => Format::RGBA64,
            (TRUE_COLOR, _) if !transparent => Format::RGBA,
            (_, 16) => Format::NRGBA64,
            _ => Format::NRGBA,
        }
    }

    /// Decodes the IDAT data into an image.
    fn decode(&mut self) -> Result<Image, ReadError> {
        let (width, height, depth, format) = (self.width, self.height, self.depth, self.format());
        let channels = match self.color_type {
            GRAYSCALE | PALETTED => 1,
            GRAYSCALE_ALPHA => 2,
            TRUE_COLOR => 3,
            _ => 4,
        };
        let layout = Layout {
            format,
            depth,
            channels,
            transparent: self.transparent,
        };
        let bpp = format.bytes();
        let stride = width * bpp;
        let (stream, end) = self.chunks.idat_stream();
        let mut r = zlib::Reader::new(&stream, end)?;
        let mut palette_len = self.palette_len;
        let pix = if !self.interlaced {
            layout.read_pass(&mut r, width, height, &mut palette_len)?
        } else {
            let mut pix = Vec::new();
            for [xf, yf, xo, yo] in INTERLACING {
                let w = (width + xf - 1 - xo) / xf;
                let h = (height + yf - 1 - yo) / yf;
                if w == 0 || h == 0 {
                    continue;
                }
                let pass = layout.read_pass(&mut r, w, h, &mut palette_len)?;
                if pix.is_empty() {
                    // Only once the first pass has proven to hold data.
                    pix = zeroed(stride * height)?;
                }
                for (y, row) in pass.chunks_exact(w * bpp).enumerate() {
                    let dst = &mut pix[(y * yf + yo) * stride..][..stride];
                    for (x, p) in row.chunks_exact(bpp).enumerate() {
                        let d = (x * xf + xo) * bpp;
                        dst[d..d + bpp].copy_from_slice(p);
                    }
                }
            }
            pix
        };

        // Check for the end, to verify the zlib checksum.
        let (n, err) = r.read(&mut [0]);
        match err {
            None | Some(ReadError::Eof) => {}
            Some(e) => return Err(format_error(Error::from(e)).into()),
        }
        if n == 0 {
            self.chunks.skip_idat(r.consumed())?;
        }
        if n != 0 || self.chunks.idat_length != 0 {
            return Err(format_error("too much pixel data").into());
        }
        let mut palette = std::mem::take(&mut self.palette);
        palette.truncate(palette_len);
        Ok(Image {
            format,
            pix,
            stride,
            rect: rect(0, 0, width as i64, height as i64),
            palette,
        })
    }

    fn parse_chunk(&mut self, config_only: bool) -> Result<(), ReadError> {
        let (length, name) = self.chunks.read_chunk_header()?;
        self.chunks.start_crc(&name);
        let stage = self.stage;
        match &name {
            b"IHDR" => {
                if stage != Stage::Start {
                    return Err(order_error());
                }
                self.stage = Stage::SeenIHDR;
                return self.parse_ihdr(length);
            }
            b"PLTE" => {
                if stage != Stage::SeenIHDR {
                    return Err(order_error());
                }
                self.stage = Stage::SeenPLTE;
                return self.parse_plte(length);
            }
            b"tRNS" => {
                let ok = match self.color_type {
                    PALETTED => stage == Stage::SeenPLTE,
                    TRUE_COLOR => stage == Stage::SeenIHDR || stage == Stage::SeenPLTE,
                    _ => stage == Stage::SeenIHDR,
                };
                if !ok {
                    return Err(order_error());
                }
                self.stage = Stage::SeentRNS;
                return self.parse_trns(length);
            }
            b"IDAT" => {
                if stage < Stage::SeenIHDR
                    || stage > Stage::SeenIDAT
                    || (stage == Stage::SeenIHDR && self.color_type == PALETTED)
                {
                    return Err(order_error());
                }
                // Trailing IDAT chunks are ignored like unknown ones.
                if stage != Stage::SeenIDAT {
                    self.stage = Stage::SeenIDAT;
                    if config_only {
                        return Ok(());
                    }
                    self.chunks.idat_length = length;
                    self.img = Some(self.decode()?);
                    return self.chunks.verify_checksum();
                }
            }
            b"IEND" => {
                if stage != Stage::SeenIDAT {
                    return Err(order_error());
                }
                self.stage = Stage::SeenIEND;
                if length != 0 {
                    return Err(format_error("bad IEND length").into());
                }
                return self.chunks.verify_checksum();
            }
            _ => {}
        }
        if length > 0x7fffffff {
            return Err(format_error(format_args!("Bad chunk length: {length}")).into());
        }
        let mut ignored = [0; 4096];
        let mut left = length as usize;
        while left > 0 {
            let n = left.min(ignored.len());
            self.chunks.read_data(&mut ignored[..n])?;
            left -= n;
        }
        self.chunks.verify_checksum()
    }
}

/// What a sample of fewer than 8 bits is multiplied by to fill 8.
fn gray_scale(depth: u8) -> u8 {
    0xff / ((1 << depth) - 1) as u8
}

/// How the rows of an image are stored in the file and in memory.
struct Layout {
    format: Format,
    depth: u8,
    channels: usize,
    transparent: Option<[u8; 6]>,
}

impl Layout {
    /// Reads and converts one (reduced) image of w by h pixels, at least one.
    fn read_pass(
        &self,
        r: &mut zlib::Reader,
        w: usize,
        h: usize,
        palette_len: &mut usize,
    ) -> Result<Vec<u8>, ReadError> {
        let bits = self.channels * self.depth as usize;
        let bpp = bits.div_ceil(8);
        let row_size = 1 + (bits * w).div_ceil(8);
        // The rows and the pixels grow with the data, never ahead of it.
        let (mut cr, mut pr) = (Vec::new(), Vec::new());
        let mut pix = Vec::new();
        for _ in 0..h {
            match r.read_full(&mut cr, row_size) {
                Err(ReadError::Eof | ReadError::UnexpectedEof) => {
                    return Err(format_error("not enough pixel data").into());
                }
                r => r?,
            }
            pr.resize(row_size, 0);
            let (ft, cdat) = (cr[0], &mut cr[1..]);
            let pdat = &pr[1..];
            match ft {
                0 => {}
                1 => {
                    for i in bpp..cdat.len() {
                        cdat[i] = cdat[i].wrapping_add(cdat[i - bpp]);
                    }
                }
                2 => {
                    for (c, p) in cdat.iter_mut().zip(pdat) {
                        *c = c.wrapping_add(*p);
                    }
                }
                3 => {
                    for i in 0..cdat.len() {
                        let left = if i < bpp { 0 } else { cdat[i - bpp] as u16 };
                        cdat[i] = cdat[i].wrapping_add(((left + pdat[i] as u16) / 2) as u8);
                    }
                }
                4 => {
                    for i in 0..cdat.len() {
                        let (a, c) = if i < bpp {
                            (0, 0)
                        } else {
                            (cdat[i - bpp], pdat[i - bpp])
                        };
                        cdat[i] = cdat[i].wrapping_add(paeth(a, pdat[i], c));
                    }
                }
                _ => return Err(format_error("bad filter type").into()),
            }
            self.convert(cdat, w, &mut pix, palette_len);
            std::mem::swap(&mut cr, &mut pr);
        }
        Ok(pix)
    }

    /// Appends the w pixels of an unfiltered row to `pix`.
    fn convert(&self, cdat: &[u8], w: usize, pix: &mut Vec<u8>, palette_len: &mut usize) {
        if self.format == Format::Paletted {
            let start = pix.len();
            unpack(cdat, self.depth, 1, w, pix);
            // A pixel past the palette extends it.
            let max = pix[start..].iter().copied().max().unwrap_or(0) as usize;
            *palette_len = (*palette_len).max(max + 1);
            return;
        }
        let bytes = if self.depth == 16 { 2 } else { 1 };
        let mut samples = Vec::new();
        let cdat = if self.depth < 8 {
            unpack(cdat, self.depth, gray_scale(self.depth), w, &mut samples);
            &samples
        } else {
            cdat
        };
        // The transparent colour as a pixel of the row's layout.
        let (mut key, mut key_len) = ([0; 6], 0);
        if let Some(t) = self.transparent {
            for i in 0..self.channels {
                key[key_len..key_len + bytes].copy_from_slice(&t[2 * i + 2 - bytes..2 * i + 2]);
                key_len += bytes;
            }
        }
        let opaque = [0xff; 2];
        match (self.format, self.channels) {
            (Format::Gray | Format::Gray16, _) | (_, 4) => pix.extend_from_slice(cdat),
            (_, 2) => {
                for p in cdat.chunks_exact(2 * bytes) {
                    let (y, a) = p.split_at(bytes);
                    [y, y, y, a].iter().for_each(|s| pix.extend_from_slice(s));
                }
            }
            (_, n) => {
                for p in cdat.chunks_exact(n * bytes) {
                    for _ in 0..if n == 1 { 3 } else { 1 } {
                        pix.extend_from_slice(p);
                    }
                    let a = if self.transparent.is_some() && *p == key[..key_len] {
                        [0; 2]
                    } else {
                        opaque
                    };
                    pix.extend_from_slice(&a[..bytes]);
                }
            }
        }
    }
}

/// Appends w samples of `depth` bits, multiplied by `scale`.
fn unpack(cdat: &[u8], depth: u8, scale: u8, w: usize, out: &mut Vec<u8>) {
    if depth == 8 {
        out.extend_from_slice(cdat);
        return;
    }
    let per_byte = 8 / depth as usize;
    out.extend((0..w).map(|x| {
        let b = cdat[x / per_byte] << (x % per_byte * depth as usize);
        (b >> (8 - depth)) * scale
    }));
}

/// The Paeth predictor of left, above and above left.
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let pa = b as i32 - c as i32;
    let pb = a as i32 - c as i32;
    let pc = (pa + pb).abs();
    let (pa, pb) = (pa.abs(), pb.abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

fn decode_input(data: &[u8], buffered: bool) -> Result<Image> {
    let mut d = Decoder::new(data, buffered)?;
    while d.stage != Stage::SeenIEND {
        d.parse_chunk(false)?;
    }
    d.img.ok_or_else(|| format_error("not enough pixel data"))
}

/// Go's `png.Decode` of a reader that is not buffered.
pub fn decode(data: &[u8]) -> Result<Image> {
    decode_input(data, false)
}

/// PNG decoding as `image.Decode` runs it, through a `bufio.Reader`.
pub(crate) fn decode_buffered(data: &[u8]) -> Result<Image> {
    decode_input(data, true)
}

/// Go's `png.DecodeConfig`.
pub fn decode_config(data: &[u8]) -> Result<Config> {
    let mut d = Decoder::new(data, false)?;
    loop {
        d.parse_chunk(true)?;
        // A paletted image's palette is part of Go's config.
        if d.stage
            >= if d.color_type == PALETTED {
                Stage::SeentRNS
            } else {
                Stage::SeenIHDR
            }
        {
            return Ok(Config {
                width: d.width as i64,
                height: d.height as i64,
            });
        }
    }
}

fn write_chunk(out: &mut Vec<u8>, name: &[u8; 4], b: &[u8]) {
    let mut crc = Crc32::new();
    crc.write(name);
    crc.write(b);
    out.extend_from_slice(&(b.len() as u32).to_be_bytes());
    out.extend_from_slice(name);
    out.extend_from_slice(b);
    out.extend_from_slice(&crc.sum().to_be_bytes());
}

/// The sum of the bytes' absolute values as signed ones, up to where it reaches `best`.
struct Sum {
    sum: usize,
    best: usize,
}

impl Sum {
    fn add(&mut self, v: u8) -> bool {
        self.sum += (v as i8).unsigned_abs() as usize;
        self.sum < self.best
    }
}

/// Picks the filter with the least sum of absolute differences for the row
/// cr[0], and returns its number; cr[number] holds the filtered row.
fn filter(cr: &mut [Vec<u8>; 5], pr: &[u8], bpp: usize) -> usize {
    let [cr0, cr1, cr2, cr3, cr4] = cr;
    let (c0, pdat) = (&cr0[1..], &pr[1..]);
    let left = |i: usize| if i < bpp { 0 } else { c0[i - bpp] };
    let mut best = usize::MAX;
    let mut choice = 0;
    // In order of how likely each is to be the least: the first wins a tie.
    let mut attempt = |ft: usize, row: Option<&mut Vec<u8>>, f: &dyn Fn(usize) -> u8| {
        let mut s = Sum { sum: 0, best };
        match row {
            Some(row) => {
                for (i, d) in row[1..].iter_mut().enumerate() {
                    *d = f(i);
                    if !s.add(*d) {
                        break;
                    }
                }
            }
            None => _ = c0.iter().all(|&v| s.add(v)),
        }
        if s.sum < best {
            (best, choice) = (s.sum, ft);
        }
    };
    attempt(2, Some(cr2), &|i| c0[i].wrapping_sub(pdat[i]));
    attempt(4, Some(cr4), &|i| {
        c0[i].wrapping_sub(paeth(
            left(i),
            pdat[i],
            if i < bpp { 0 } else { pdat[i - bpp] },
        ))
    });
    attempt(0, None, &|_| 0);
    attempt(1, Some(cr1), &|i| c0[i].wrapping_sub(left(i)));
    attempt(3, Some(cr3), &|i| {
        c0[i].wrapping_sub(((left(i) as u16 + pdat[i] as u16) / 2) as u8)
    });
    choice
}

/// Go's `png.Encode` of an `*image.RGBA`, byte for byte.
pub fn encode(m: &super::RGBA) -> Result<Vec<u8>> {
    let (mw, mh) = (m.rect.dx(), m.rect.dy());
    if mw <= 0 || mh <= 0 || mw >= 1 << 32 || mh >= 1 << 32 {
        return Err(format_error(format_args!("invalid image size: {mw}x{mh}")));
    }
    let bpp = if m.opaque() { 3 } else { 4 };
    let mut out = HEADER.to_vec();
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(mw as u32).to_be_bytes());
    ihdr.extend_from_slice(&(mh as u32).to_be_bytes());
    ihdr.extend_from_slice(&[
        8,
        if bpp == 3 {
            TRUE_COLOR
        } else {
            TRUE_COLOR_ALPHA
        },
        0,
        0,
        0,
    ]);
    write_chunk(&mut out, b"IHDR", &ihdr);

    let size = 1 + bpp * mw as usize;
    // cr[f] is the current row under filter f, pr the previous row.
    let mut cr: [Vec<u8>; 5] = std::array::from_fn(|f| {
        let mut row = vec![0; size];
        row[0] = f as u8;
        row
    });
    let mut pr = vec![0; size];
    let mut zw = zlib::Writer::new(|b: &[u8]| write_chunk(&mut out, b"IDAT", b))?;
    for y in 0..mh {
        let at = (y * m.stride) as usize;
        let (src, _) = m.pix[at..at + 4 * mw as usize].as_chunks::<4>();
        for (d, s) in cr[0][1..].chunks_exact_mut(bpp).zip(src) {
            let a = s[3];
            match a {
                _ if bpp == 3 => d.copy_from_slice(&s[..3]),
                0 => d.fill(0),
                0xff => d.copy_from_slice(s),
                _ => {
                    for i in 0..3 {
                        d[i] = ((s[i] as u32 * (0x101 * 0xffff) / (a as u32 * 0x101)) >> 8) as u8;
                    }
                    d[3] = a;
                }
            }
        }
        let f = filter(&mut cr, &pr, bpp);
        zw.write(&cr[f]);
        std::mem::swap(&mut cr[0], &mut pr);
    }
    zw.close();
    write_chunk(&mut out, b"IEND", &[]);
    Ok(out)
}
