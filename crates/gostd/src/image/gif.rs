//! Port of the decoder of Go's `image/gif` (first frame).
use super::color::{Color, RGBA};
use super::{Config, Format, Image, Rectangle, pt};
use crate::errors::{self, Error, Result};
use crate::strconv::quote_bytes;
use crate::{bail, errorf};

/// The interlace passes: row step and first row.
const INTERLACING: [(usize, usize); 4] = [(8, 0), (8, 4), (4, 2), (2, 1)];

/// How a read from the LZW stream ended.
#[derive(Clone, Copy, PartialEq)]
enum End {
    /// The block terminator, or the LZW end code.
    Eof,
    /// The file, or the LZW stream before its end code.
    UnexpectedEof,
    /// "lzw: invalid code".
    InvalidCode,
}

impl End {
    fn text(self) -> &'static str {
        match self {
            End::Eof => "EOF",
            End::UnexpectedEof => "unexpected EOF",
            End::InvalidCode => "lzw: invalid code",
        }
    }
}

fn err_not_enough() -> Error {
    errors::new("gif: not enough image data")
}

fn err_too_much() -> Error {
    errors::new("gif: too much image data")
}

struct Decoder<'a> {
    /// The unread input.
    r: &'a [u8],
    width: i64,
    height: i64,
    transparent: Option<u8>,
    global_color_table: Option<Vec<Color>>,
}

impl<'a> Decoder<'a> {
    /// The next `n` bytes; the caller words the "unexpected EOF".
    fn read_full(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.r.len() < n {
            self.r = &[];
            return Err(errors::new("unexpected EOF"));
        }
        let (b, rest) = self.r.split_at(n);
        self.r = rest;
        Ok(b)
    }

    fn read_byte(&mut self) -> Result<u8> {
        Ok(self.read_full(1)?[0])
    }

    fn read_header_and_screen_descriptor(&mut self) -> Result<()> {
        let b = self
            .read_full(13)
            .map_err(|e| errorf!("gif: reading header: {e}"))?;
        if &b[..6] != b"GIF87a" && &b[..6] != b"GIF89a" {
            bail!("gif: can't recognize format {}", quote_bytes(&b[..6]));
        }
        self.width = b[6] as i64 | (b[7] as i64) << 8;
        self.height = b[8] as i64 | (b[9] as i64) << 8;
        if b[10] & 0x80 != 0 {
            self.global_color_table = Some(self.read_color_table(b[10])?);
        }
        Ok(())
    }

    fn read_color_table(&mut self, fields: u8) -> Result<Vec<Color>> {
        let n = 1usize << (1 + (fields & 7));
        let b = self
            .read_full(3 * n)
            .map_err(|e| errorf!("gif: reading color table: {e}"))?;
        Ok(b.as_chunks::<3>()
            .0
            .iter()
            .map(|c| {
                Color::RGBA(RGBA {
                    r: c[0],
                    g: c[1],
                    b: c[2],
                    a: 0xff,
                })
            })
            .collect())
    }

    fn read_extension(&mut self) -> Result<()> {
        let wrap = |e: Error| errorf!("gif: reading extension: {e}");
        let size = match self.read_byte().map_err(wrap)? {
            0x01 => 13,
            0xf9 => return self.read_graphic_control(),
            0xfe => 0,
            0xff => self.read_byte().map_err(wrap)? as usize,
            x => bail!("gif: unknown extension 0x{x:02x}"),
        };
        self.read_full(size).map_err(wrap)?;
        // Go also reads the loop count here; its blocks are skipped alike.
        loop {
            let n = self.read_byte().map_err(wrap)? as usize;
            if n == 0 {
                return Ok(());
            }
            self.read_full(n).map_err(wrap)?;
        }
    }

    fn read_graphic_control(&mut self) -> Result<()> {
        let b = self
            .read_full(6)
            .map_err(|e| errorf!("gif: can't read graphic control: {e}"))?;
        if b[0] != 4 {
            bail!(
                "gif: invalid graphic control extension block size: {}",
                b[0]
            );
        }
        if b[1] & 1 != 0 {
            self.transparent = Some(b[4]);
        }
        if b[5] != 0 {
            bail!(
                "gif: invalid graphic control extension block terminator: {}",
                b[5]
            );
        }
        Ok(())
    }

    fn read_image(&mut self) -> Result<Image> {
        let b = self
            .read_full(9)
            .map_err(|e| errorf!("gif: can't read image descriptor: {e}"))?;
        let word = |i: usize| b[i] as i64 | (b[i + 1] as i64) << 8;
        let (left, top, width, height, fields) = (word(0), word(2), word(4), word(6), b[8]);
        if left + width > self.width || top + height > self.height {
            bail!("gif: frame bounds larger than image bounds");
        }
        let mut palette = if fields & 0x80 != 0 {
            self.read_color_table(fields)?
        } else {
            self.global_color_table
                .clone()
                .ok_or_else(|| errors::new("gif: no color table"))?
        };
        if let Some(ti) = self.transparent {
            // An index past the palette enlarges it with transparent colours.
            let ti = ti as usize;
            if ti >= palette.len() {
                palette.resize(ti + 1, Color::default());
            }
            palette[ti] = Color::default();
        }
        let wrap = |e: &str| errorf!("gif: reading image data: {e}");
        let lit_width = self.read_byte().map_err(|e| wrap(&e.to_string()))?;
        if !(2..=8).contains(&lit_width) {
            bail!("gif: pixel size in decode out of range: {lit_width}");
        }
        let (dx, dy) = (width as usize, height as usize);
        let n = dx * dy;
        let mut lzw = Lzw::new(
            BlockReader {
                d: self,
                i: 0,
                block: &[],
                err: None,
            },
            lit_width as u32,
        );
        // The pixels grow with the data, never ahead of it.
        let mut pix = Vec::new();
        while pix.len() < n {
            match lzw.read() {
                Ok(b) => {
                    let k = b.len().min(n - pix.len());
                    pix.extend_from_slice(&b[..k]);
                    lzw.consume(k);
                }
                Err(End::InvalidCode) => return Err(wrap(End::InvalidCode.text())),
                Err(_) => return Err(err_not_enough()),
            }
        }
        match lzw.read() {
            Ok(_) => return Err(err_too_much()),
            Err(End::InvalidCode) => return Err(wrap(End::InvalidCode.text())),
            Err(_) => {}
        }
        lzw.r.close()?;
        if palette.len() < 256 && pix.iter().any(|&p| p as usize >= palette.len()) {
            bail!("gif: invalid pixel value");
        }
        if fields & 0x40 != 0 && n > 0 {
            pix = uninterlace(&pix, dx, dy);
        }
        Ok(Image {
            format: Format::Paletted,
            pix,
            stride: dx,
            rect: Rectangle {
                min: pt(left, top),
                max: pt(left + width, top + height),
            },
            palette,
        })
    }
}

/// The rows of `pix` moved from interlaced to top-down order.
fn uninterlace(pix: &[u8], dx: usize, dy: usize) -> Vec<u8> {
    let mut out = vec![0; pix.len()];
    let mut rows = pix.chunks_exact(dx);
    for (skip, start) in INTERLACING {
        for y in (start..dy).step_by(skip) {
            if let Some(row) = rows.next() {
                out[y * dx..(y + 1) * dx].copy_from_slice(row);
            }
        }
    }
    out
}

/// The bytes of a sequence of (n, n bytes) blocks.
struct BlockReader<'d, 'a> {
    d: &'d mut Decoder<'a>,
    /// The current block and the read position in it.
    block: &'a [u8],
    i: usize,
    err: Option<End>,
}

impl BlockReader<'_, '_> {
    fn fill(&mut self) {
        if self.err.is_some() {
            return;
        }
        (self.i, self.block) = (0, &[]);
        match self.d.read_byte() {
            Ok(0) => self.err = Some(End::Eof),
            Ok(n) => match self.d.read_full(n as usize) {
                Ok(b) => self.block = b,
                Err(_) => self.err = Some(End::UnexpectedEof),
            },
            Err(_) => self.err = Some(End::UnexpectedEof),
        }
    }

    fn read_byte(&mut self) -> std::result::Result<u8, End> {
        if self.i == self.block.len() {
            self.fill();
            if let Some(e) = self.err {
                return Err(e);
            }
        }
        self.i += 1;
        Ok(self.block[self.i - 1])
    }

    /// Checks that the block terminator follows, after at most one
    /// sub-block's worth of trailing data.
    fn close(&mut self) -> Result<()> {
        let wrap = |e: End| errorf!("gif: reading image data: {}", e.text());
        match self.err {
            Some(End::Eof) => return Ok(()),
            Some(e) => return Err(wrap(e)),
            None => {}
        }
        if self.i == self.block.len() {
            self.fill();
            match self.err {
                Some(End::Eof) => return Ok(()),
                Some(e) => return Err(wrap(e)),
                None if self.block.len() > 1 => return Err(err_too_much()),
                None => {}
            }
        }
        self.fill();
        match self.err {
            Some(End::Eof) => Ok(()),
            Some(e) => Err(wrap(e)),
            None => Err(err_too_much()),
        }
    }
}

const MAX_WIDTH: u32 = 12;
const INVALID_CODE: u16 = 0xffff;
const FLUSH: usize = 1 << MAX_WIDTH;

/// Port of the LSB-first reader of Go's `compress/lzw`.
struct Lzw<'d, 'a> {
    r: BlockReader<'d, 'a>,
    bits: u32,
    n_bits: u32,
    width: u32,
    lit_width: u32,
    err: Option<End>,
    clear: u16,
    eof: u16,
    hi: u16,
    overflow: u16,
    last: u16,
    suffix: Vec<u8>,
    prefix: Vec<u16>,
    output: Vec<u8>,
    /// The decoded bytes not yet read are output[start..end].
    start: usize,
    end: usize,
}

impl<'d, 'a> Lzw<'d, 'a> {
    fn new(r: BlockReader<'d, 'a>, lit_width: u32) -> Self {
        let clear = 1u16 << lit_width;
        Lzw {
            r,
            bits: 0,
            n_bits: 0,
            width: 1 + lit_width,
            lit_width,
            err: None,
            clear,
            eof: clear + 1,
            hi: clear + 1,
            overflow: 1 << (1 + lit_width),
            last: INVALID_CODE,
            suffix: vec![0; FLUSH],
            prefix: vec![0; FLUSH],
            output: vec![0; 2 * FLUSH],
            start: 0,
            end: 0,
        }
    }

    /// The bytes ready to be consumed, at least one.
    fn read(&mut self) -> std::result::Result<&[u8], End> {
        while self.start == self.end {
            if let Some(e) = self.err {
                return Err(e);
            }
            self.decode();
        }
        Ok(&self.output[self.start..self.end])
    }

    fn consume(&mut self, n: usize) {
        self.start += n;
    }

    fn next_code(&mut self) -> std::result::Result<u16, End> {
        while self.n_bits < self.width {
            self.bits |= (self.r.read_byte()? as u32) << self.n_bits;
            self.n_bits += 8;
        }
        let code = self.bits & ((1 << self.width) - 1);
        self.bits >>= self.width;
        self.n_bits -= self.width;
        Ok(code as u16)
    }

    /// Notes that the code `hi` expands to `last` followed by `c`.
    fn save(&mut self, c: u8) {
        if self.last != INVALID_CODE {
            self.suffix[self.hi as usize] = c;
            self.prefix[self.hi as usize] = self.last;
        }
    }

    fn decode(&mut self) {
        let mut o = 0;
        loop {
            let code = match self.next_code() {
                Ok(c) => c,
                Err(_) => {
                    self.err = Some(End::UnexpectedEof);
                    break;
                }
            };
            if code < self.clear {
                self.output[o] = code as u8;
                o += 1;
                self.save(code as u8);
            } else if code == self.clear {
                self.width = 1 + self.lit_width;
                self.hi = self.eof;
                self.overflow = 1 << self.width;
                self.last = INVALID_CODE;
                continue;
            } else if code == self.eof {
                self.err = Some(End::Eof);
                break;
            } else if code <= self.hi {
                let (mut c, mut i) = (code, self.output.len() - 1);
                if code == self.hi && self.last != INVALID_CODE {
                    // hi expands to the last expansion followed by its head.
                    c = self.last;
                    while c >= self.clear {
                        c = self.prefix[c as usize];
                    }
                    self.output[i] = c as u8;
                    i -= 1;
                    c = self.last;
                }
                while c >= self.clear {
                    self.output[i] = self.suffix[c as usize];
                    i -= 1;
                    c = self.prefix[c as usize];
                }
                self.output[i] = c as u8;
                let n = (self.output.len() - i).min(self.output.len() - o);
                self.output.copy_within(i..i + n, o);
                o += n;
                self.save(c as u8);
            } else {
                self.err = Some(End::InvalidCode);
                break;
            }
            (self.last, self.hi) = (code, self.hi + 1);
            if self.hi >= self.overflow {
                if self.width == MAX_WIDTH {
                    self.last = INVALID_CODE;
                    self.hi -= 1;
                } else {
                    self.width += 1;
                    self.overflow = 1 << self.width;
                }
            }
            if o >= FLUSH {
                break;
            }
        }
        (self.start, self.end) = (0, o);
    }
}

fn start(data: &[u8]) -> Result<Decoder<'_>> {
    let mut d = Decoder {
        r: data,
        width: 0,
        height: 0,
        transparent: None,
        global_color_table: None,
    };
    d.read_header_and_screen_descriptor()?;
    Ok(d)
}

/// Go's `gif.Decode`: the first embedded image.
pub fn decode(data: &[u8]) -> Result<Image> {
    let mut d = start(data)?;
    loop {
        match d
            .read_byte()
            .map_err(|e| errorf!("gif: reading frames: {e}"))?
        {
            0x21 => d.read_extension()?,
            0x2c => return d.read_image(),
            0x3b => bail!("gif: missing image data"),
            c => bail!("gif: unknown block type: 0x{c:02x}"),
        }
    }
}

/// Go's `gif.DecodeConfig`.
pub fn decode_config(data: &[u8]) -> Result<Config> {
    let d = start(data)?;
    Ok(Config {
        width: d.width,
        height: d.height,
    })
}
