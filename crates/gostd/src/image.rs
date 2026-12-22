//! Port of the parts of Go's `image`, `image/color`, `image/png`,
//! `image/jpeg` and `image/gif` the program uses.
use crate::errors::{self, Error, Result};

pub mod color;
pub mod gif;
pub mod jpeg;
pub mod png;
mod zlib;

use color::Color;

/// A point (Go's `image.Point`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i64,
    pub y: i64,
}

impl Point {
    /// Reports whether the point is inside `r`.
    pub fn in_(self, r: Rectangle) -> bool {
        r.min.x <= self.x && self.x < r.max.x && r.min.y <= self.y && self.y < r.max.y
    }
}

/// Go's `image.Pt`.
pub fn pt(x: i64, y: i64) -> Point {
    Point { x, y }
}

/// A half-open rectangle (Go's `image.Rectangle`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rectangle {
    pub min: Point,
    pub max: Point,
}

/// Go's `image.Rect`: the corners in either order.
pub fn rect(x0: i64, y0: i64, x1: i64, y1: i64) -> Rectangle {
    Rectangle {
        min: pt(x0.min(x1), y0.min(y1)),
        max: pt(x0.max(x1), y0.max(y1)),
    }
}

impl Rectangle {
    /// The width.
    pub fn dx(self) -> i64 {
        self.max.x - self.min.x
    }
    /// The height.
    pub fn dy(self) -> i64 {
        self.max.y - self.min.y
    }
    /// Reports whether the rectangle holds no points.
    pub fn empty(self) -> bool {
        self.min.x >= self.max.x || self.min.y >= self.max.y
    }
    /// The rectangle moved by `p`.
    #[expect(clippy::should_implement_trait, reason = "Go's name")]
    pub fn add(self, p: Point) -> Rectangle {
        Rectangle {
            min: pt(self.min.x + p.x, self.min.y + p.y),
            max: pt(self.max.x + p.x, self.max.y + p.y),
        }
    }
    /// The largest rectangle inside both; the zero one when there is none.
    pub fn intersect(self, s: Rectangle) -> Rectangle {
        let r = Rectangle {
            min: pt(self.min.x.max(s.min.x), self.min.y.max(s.min.y)),
            max: pt(self.max.x.min(s.max.x), self.max.y.min(s.max.y)),
        };
        if r.empty() { Rectangle::default() } else { r }
    }
    /// Reports whether the two share a point.
    pub fn overlaps(self, s: Rectangle) -> bool {
        !self.empty()
            && !s.empty()
            && self.min.x < s.max.x
            && s.min.x < self.max.x
            && self.min.y < s.max.y
            && s.min.y < self.max.y
    }
}

/// An image's dimensions (Go's `image.Config`, without the colour model).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Config {
    pub width: i64,
    pub height: i64,
}

/// An in-memory image of alpha-premultiplied RGBA pixels (Go's `image.RGBA`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RGBA {
    /// The pixels, 4 bytes each, row by row.
    pub pix: Vec<u8>,
    /// Bytes between vertically adjacent pixels.
    pub stride: i64,
    /// The bounds.
    pub rect: Rectangle,
}

/// The same type under Rust's casing.
pub type Rgba = RGBA;

impl RGBA {
    /// Go's `image.NewRGBA`: transparent black.
    pub fn new(r: Rectangle) -> RGBA {
        let (w, h) = (r.dx().max(0), r.dy().max(0));
        RGBA {
            pix: vec![0; (w * h * 4) as usize],
            stride: 4 * w,
            rect: r,
        }
    }
    /// The bounds.
    pub fn bounds(&self) -> Rectangle {
        self.rect
    }
    /// The index in `pix` of the pixel at (x, y).
    pub fn pix_offset(&self, x: i64, y: i64) -> i64 {
        (y - self.rect.min.y) * self.stride + (x - self.rect.min.x) * 4
    }
    /// The pixel at (x, y), zero outside the bounds.
    pub fn at(&self, x: i64, y: i64) -> color::RGBA {
        if !pt(x, y).in_(self.rect) {
            return color::RGBA::default();
        }
        let i = self.pix_offset(x, y) as usize;
        let p = &self.pix[i..i + 4];
        color::RGBA {
            r: p[0],
            g: p[1],
            b: p[2],
            a: p[3],
        }
    }
    /// Sets the pixel at (x, y), converting `c`; nothing outside the bounds.
    pub fn set(&mut self, x: i64, y: i64, c: impl Into<Color>) {
        if !pt(x, y).in_(self.rect) {
            return;
        }
        let i = self.pix_offset(x, y) as usize;
        let c = c.into().to_rgba();
        self.pix[i..i + 4].copy_from_slice(&[c.r, c.g, c.b, c.a]);
    }
    /// Reports whether every pixel is fully opaque.
    pub fn opaque(&self) -> bool {
        if self.rect.empty() {
            return true;
        }
        let w = 4 * self.rect.dx() as usize;
        (0..self.rect.dy()).all(|y| {
            let i = (y * self.stride) as usize;
            self.pix[i..i + w]
                .iter()
                .skip(3)
                .step_by(4)
                .all(|&a| a == 0xff)
        })
    }
}

/// How a decoded image stores its pixels: Go's concrete image type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(clippy::upper_case_acronyms, reason = "Go's names")]
pub(crate) enum Format {
    Gray,
    Gray16,
    RGBA,
    RGBA64,
    NRGBA,
    NRGBA64,
    Paletted,
    CMYK,
    /// Y, Cb and Cr planes; chroma is divided by `h` and `v`.
    YCbCr {
        cb: usize,
        cr: usize,
        cstride: usize,
        h: usize,
        v: usize,
    },
}

impl Format {
    /// Bytes per pixel of `pix` (of the Y plane for YCbCr).
    pub(crate) fn bytes(self) -> usize {
        match self {
            Format::Gray | Format::Paletted | Format::YCbCr { .. } => 1,
            Format::Gray16 => 2,
            Format::RGBA | Format::NRGBA | Format::CMYK => 4,
            Format::RGBA64 | Format::NRGBA64 => 8,
        }
    }
}

/// A decoded image (Go's `image.Image`), read with `at`.
#[derive(Clone, Debug)]
pub struct Image {
    pub(crate) format: Format,
    pub(crate) pix: Vec<u8>,
    pub(crate) stride: usize,
    pub(crate) rect: Rectangle,
    pub(crate) palette: Vec<Color>,
}

impl Image {
    /// The bounds.
    pub fn bounds(&self) -> Rectangle {
        self.rect
    }
    /// The colour at (x, y), in the image's own colour type.
    pub fn at(&self, x: i64, y: i64) -> Color {
        let inside = pt(x, y).in_(self.rect);
        let (px, py) = (
            (x - self.rect.min.x) as usize,
            (y - self.rect.min.y) as usize,
        );
        let i = if inside {
            py * self.stride + px * self.format.bytes()
        } else {
            0
        };
        let mut p = [0u8; 8];
        if inside {
            let n = self.format.bytes();
            p[..n].copy_from_slice(&self.pix[i..i + n]);
        }
        let w = |i: usize| u16::from_be_bytes([p[i], p[i + 1]]);
        match self.format {
            Format::Gray => Color::Gray(p[0]),
            Format::Gray16 => Color::Gray16(w(0)),
            Format::RGBA => Color::RGBA(color::RGBA {
                r: p[0],
                g: p[1],
                b: p[2],
                a: p[3],
            }),
            Format::NRGBA => Color::NRGBA(color::NRGBA {
                r: p[0],
                g: p[1],
                b: p[2],
                a: p[3],
            }),
            Format::RGBA64 => Color::RGBA64([w(0), w(2), w(4), w(6)]),
            Format::NRGBA64 => Color::NRGBA64([w(0), w(2), w(4), w(6)]),
            Format::CMYK => Color::CMYK([p[0], p[1], p[2], p[3]]),
            Format::Paletted => self.palette.get(p[0] as usize).copied().unwrap_or_default(),
            Format::YCbCr {
                cb,
                cr,
                cstride,
                h,
                v,
            } if inside => {
                let c = py / v * cstride + px / h;
                Color::YCbCr([p[0], self.pix[cb + c], self.pix[cr + c]])
            }
            Format::YCbCr { .. } => Color::YCbCr([0; 3]),
        }
    }
}

crate::sentinel!(
    /// The data is in none of the known formats.
    pub fn err_format = "image: unknown format"
);

/// What a read of the input can fail with: Go's two EOF values are told
/// apart by their callers, everything else passes through.
#[derive(Clone)]
pub(crate) enum ReadError {
    Eof,
    UnexpectedEof,
    Other(Error),
}

impl From<Error> for ReadError {
    fn from(e: Error) -> ReadError {
        ReadError::Other(e)
    }
}

impl From<ReadError> for Error {
    /// The error a decoder returns: a bare EOF becomes "unexpected EOF".
    fn from(e: ReadError) -> Error {
        match e {
            ReadError::Eof | ReadError::UnexpectedEof => errors::new("unexpected EOF"),
            ReadError::Other(e) => e,
        }
    }
}

/// A zeroed buffer, or an error where the allocator refuses the size.
pub(crate) fn zeroed(n: usize) -> Result<Vec<u8>> {
    if Vec::<u8>::new().try_reserve_exact(n).is_err() {
        return Err(errors::new("image: out of memory"));
    }
    Ok(vec![0; n])
}

/// The registered format whose magic starts `data`.
fn sniff(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\xff\xd8") {
        Some("jpeg")
    } else if data.starts_with(png::HEADER) {
        Some("png")
    } else if data.len() >= 6 && data.starts_with(b"GIF8") && data[5] == b'a' {
        Some("gif")
    } else {
        None
    }
}

/// Go's `image.Decode` of PNG, JPEG and GIF data: the image and its format's name.
pub fn decode(data: &[u8]) -> Result<(Image, &'static str)> {
    let name = sniff(data).ok_or_else(err_format)?;
    let m = match name {
        "jpeg" => jpeg::decode(data),
        "gif" => gif::decode(data),
        _ => png::decode_buffered(data),
    }?;
    Ok((m, name))
}

/// Go's `image.DecodeConfig`: the dimensions, and the format's name.
pub fn decode_config(data: &[u8]) -> Result<(Config, &'static str)> {
    let name = sniff(data).ok_or_else(err_format)?;
    let c = match name {
        "jpeg" => jpeg::decode_config(data),
        "gif" => gif::decode_config(data),
        _ => png::decode_config(data),
    }?;
    Ok((c, name))
}

#[cfg(test)]
mod tests;
