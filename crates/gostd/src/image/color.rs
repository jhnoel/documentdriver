//! Port of the colours of Go's `image/color` that decoded images hold.

/// An alpha-premultiplied 32-bit colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RGBA {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

/// A non-alpha-premultiplied 32-bit colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NRGBA {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

/// Any colour (Go's `color.Color`), by its concrete type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    RGBA(RGBA),
    NRGBA(NRGBA),
    /// Red, green, blue, alpha; premultiplied.
    RGBA64([u16; 4]),
    /// Red, green, blue, alpha; not premultiplied.
    NRGBA64([u16; 4]),
    Gray(u8),
    Gray16(u16),
    YCbCr([u8; 3]),
    CMYK([u8; 4]),
}

impl Default for Color {
    fn default() -> Color {
        Color::RGBA(RGBA::default())
    }
}

impl From<RGBA> for Color {
    fn from(c: RGBA) -> Color {
        Color::RGBA(c)
    }
}

impl From<NRGBA> for Color {
    fn from(c: NRGBA) -> Color {
        Color::NRGBA(c)
    }
}

/// An 8-bit channel widened to 16 bits.
fn wide(v: u8) -> u32 {
    v as u32 * 0x101
}

/// YCbCr to RGB, each channel cut to `shift` fewer bits (16 for 8-bit
/// results, 8 for 16-bit ones).
fn ycbcr([y, cb, cr]: [u8; 3], shift: u32) -> [u32; 3] {
    let yy = y as i32 * 0x10101;
    let (cb, cr) = (cb as i32 - 128, cr as i32 - 128);
    let cut = |v: i32| (v.clamp(0, 0xff_ffff) >> shift) as u32;
    [
        cut(yy + 91881 * cr),
        cut(yy - 22554 * cb - 46802 * cr),
        cut(yy + 116130 * cb),
    ]
}

/// Go's `color.YCbCrToRGB`.
pub fn ycbcr_to_rgb(y: u8, cb: u8, cr: u8) -> (u8, u8, u8) {
    let [r, g, b] = ycbcr([y, cb, cr], 16);
    (r as u8, g as u8, b as u8)
}

impl Color {
    /// The alpha-premultiplied channels, each 0 to 0xffff (Go's `RGBA()`).
    pub fn rgba(self) -> (u32, u32, u32, u32) {
        match self {
            Color::RGBA(c) => (wide(c.r), wide(c.g), wide(c.b), wide(c.a)),
            Color::NRGBA(c) => {
                let f = |v: u8| wide(v) * c.a as u32 / 0xff;
                (f(c.r), f(c.g), f(c.b), wide(c.a))
            }
            Color::RGBA64([r, g, b, a]) => (r as u32, g as u32, b as u32, a as u32),
            Color::NRGBA64([r, g, b, a]) => {
                let f = |v: u16| v as u32 * a as u32 / 0xffff;
                (f(r), f(g), f(b), a as u32)
            }
            Color::Gray(y) => (wide(y), wide(y), wide(y), 0xffff),
            Color::Gray16(y) => (y as u32, y as u32, y as u32, 0xffff),
            Color::YCbCr(c) => {
                let [r, g, b] = ycbcr(c, 8);
                (r, g, b, 0xffff)
            }
            Color::CMYK([c, m, y, k]) => {
                let w = 0xffff - wide(k);
                let f = |v: u8| (0xffff - wide(v)) * w / 0xffff;
                (f(c), f(m), f(y), 0xffff)
            }
        }
    }

    /// Go's `color.RGBAModel.Convert`.
    pub fn to_rgba(self) -> RGBA {
        if let Color::RGBA(c) = self {
            return c;
        }
        let (r, g, b, a) = self.rgba();
        RGBA {
            r: (r >> 8) as u8,
            g: (g >> 8) as u8,
            b: (b >> 8) as u8,
            a: (a >> 8) as u8,
        }
    }

    /// Go's `color.NRGBAModel.Convert`.
    pub fn to_nrgba(self) -> NRGBA {
        if let Color::NRGBA(c) = self {
            return c;
        }
        let (r, g, b, a) = self.rgba();
        if a == 0 {
            return NRGBA::default();
        }
        let f = |v: u32| {
            if a == 0xffff {
                (v >> 8) as u8
            } else {
                ((v * 0xffff / a) >> 8) as u8
            }
        };
        NRGBA {
            r: f(r),
            g: f(g),
            b: f(b),
            a: (a >> 8) as u8,
        }
    }
}
