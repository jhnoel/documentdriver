use gostd::{Error, Result, errorf};
use std::collections::HashMap;

/// Font is a parsed TrueType font: the offsets of the tables it reads.
#[derive(Clone, Debug)]
pub struct Font<'a> {
    units_per_em: i64,
    num_glyphs: i64,
    loca_long: bool,
    num_h_metrics: i64,
    ascent: i64,
    descent: i64,
    /// the chosen cmap subtable
    cmap: &'a [u8],
    cmap_format: i64,
    hmtx: &'a [u8],
    loca: &'a [u8],
    glyf: &'a [u8],
}

gostd::sentinel! {
    /// ErrFormat reports a font this package cannot read.
    pub fn err_format = "ttf: not a TrueType font it can read"
}

/// MaxComponentDepth bounds composite glyph nesting.
pub const MAX_COMPONENT_DEPTH: i64 = 8;

/// MaxPoints bounds the points of one glyph, components included.
pub const MAX_POINTS: i64 = 1 << 16;

/// at reads N bytes at off of b, and None out of range.
fn at<const N: usize>(b: &[u8], off: i64) -> Option<[u8; N]> {
    let off = usize::try_from(off).ok()?;
    b.get(off..off.checked_add(N)?)?.try_into().ok()
}

/// u16 reads a big-endian uint16 at off of b, and None out of range.
fn u16(b: &[u8], off: i64) -> Option<i64> {
    at(b, off).map(|v| u16::from_be_bytes(v) as i64)
}

/// i16 reads a big-endian int16 at off of b.
fn i16(b: &[u8], off: i64) -> Option<i64> {
    at(b, off).map(|v| i16::from_be_bytes(v) as i64)
}

/// u32 reads a big-endian uint32 at off of b.
fn u32(b: &[u8], off: i64) -> Option<i64> {
    at(b, off).map(|v| u32::from_be_bytes(v) as i64)
}

/// bad_font is an ErrFormat with what is wrong.
fn bad_font(what: &str) -> Error {
    let e = err_format();
    errorf!(wrap e; "{e}: {what}")
}

/// Parse reads the table directory and the head, maxp, hhea, hmtx,
/// cmap, loca and glyf tables of a TrueType font.
pub fn parse(data: &[u8]) -> Result<Font<'_>> {
    // 1.0 or "true"
    if !matches!(u32(data, 0), Some(0x00010000 | 0x74727565)) {
        return Err(bad_font("not a TrueType outline font"));
    }
    let n = u16(data, 4).unwrap_or(0);
    let mut tables: HashMap<&[u8], &[u8]> = HashMap::new();
    for i in 0..n {
        let rec = 12 + 16 * i;
        let Some(tag) = at::<16>(data, rec) else {
            return Err(bad_font("table directory past the end"));
        };
        let off = u32(data, rec + 8).unwrap_or(0) as usize;
        let length = u32(data, rec + 12).unwrap_or(0) as usize;
        let Some(table) = off.checked_add(length).and_then(|end| data.get(off..end)) else {
            let name = gostd::unicode::utf8::lossy(&tag[..4]);
            return Err(bad_font(&format!("table {name} past the end")));
        };
        tables.insert(&data[rec as usize..rec as usize + 4], table);
    }
    for need in ["head", "maxp", "hhea", "hmtx", "cmap", "loca", "glyf"] {
        if !tables.contains_key(need.as_bytes()) {
            return Err(bad_font(&format!("no {need} table")));
        }
    }
    let table = |name: &[u8]| tables.get(name).copied().unwrap_or_default();
    let head = table(b"head");
    let units_per_em = u16(head, 18).unwrap_or(0);
    let loc_fmt = match i16(head, 50) {
        Some(v) if (16..=16384).contains(&units_per_em) => v,
        _ => return Err(bad_font("bad head table")),
    };
    let num_glyphs = u16(table(b"maxp"), 4).ok_or_else(|| bad_font("bad maxp table"))?;
    let (hhea, hmtx) = (table(b"hhea"), table(b"hmtx"));
    let num_h_metrics = match u16(hhea, 34) {
        Some(n) if n != 0 && 4 * n <= hmtx.len() as i64 => n,
        _ => return Err(bad_font("bad hhea or hmtx table")),
    };
    let (cmap, cmap_format) = choose_cmap(table(b"cmap"))?;
    Ok(Font {
        units_per_em,
        num_glyphs,
        loca_long: loc_fmt == 1,
        num_h_metrics,
        ascent: i16(hhea, 4).unwrap_or(0),
        descent: i16(hhea, 6).unwrap_or(0),
        cmap,
        cmap_format,
        hmtx,
        loca: table(b"loca"),
        glyf: table(b"glyf"),
    })
}

/// chooseCmap picks the Unicode subtable of cmap, with its format:
/// format 12 (full repertoire) when there is one, else format 4 (BMP).
fn choose_cmap(cmap: &[u8]) -> Result<(&[u8], i64)> {
    let n = u16(cmap, 2).ok_or_else(|| bad_font("bad cmap table"))?;
    let mut best: Option<(&[u8], i64)> = None;
    for i in 0..n {
        let rec = 4 + 8 * i;
        let (Some(pid), Some(eid), Some(off)) =
            (u16(cmap, rec), u16(cmap, rec + 2), u32(cmap, rec + 4))
        else {
            break;
        };
        let unicode = pid == 0 || (pid == 3 && (eid == 1 || eid == 10));
        if !unicode || off >= cmap.len() as i64 {
            continue;
        }
        let format = u16(cmap, off).unwrap_or(0);
        if (format == 12 && best.is_none_or(|b| b.1 != 12)) || (format == 4 && best.is_none()) {
            best = Some((&cmap[off as usize..], format));
        }
    }
    best.ok_or_else(|| bad_font("no Unicode cmap of format 4 or 12"))
}

/// Point is an outline point in design units, y up; On is false for a
/// quadratic control point.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub on: bool,
}

/// Contour is one closed contour of a glyph.
pub type Contour = Vec<Point>;

impl<'a> Font<'a> {
    /// UnitsPerEm returns the font's design units per em.
    pub fn units_per_em(&self) -> i64 {
        self.units_per_em
    }

    /// Ascent returns the hhea ascender in design units.
    pub fn ascent(&self) -> i64 {
        self.ascent
    }

    /// Descent returns the hhea descender in design units (negative below
    /// the baseline).
    pub fn descent(&self) -> i64 {
        self.descent
    }

    /// Index returns the glyph of r, 0 when the font has none.
    pub fn index(&self, r: char) -> i64 {
        let c = r as i64;
        match self.cmap_format {
            4 => self.index4(c),
            12 => self.index12(c),
            _ => None,
        }
        .unwrap_or(0)
    }

    /// index4 looks c up in a format 4 subtable.
    fn index4(&self, c: i64) -> Option<i64> {
        let t = self.cmap;
        if c > 0xFFFF {
            return None;
        }
        let seg_x2 = u16(t, 6)?;
        let (ends, starts, deltas, ranges) = (14, 16 + seg_x2, 16 + 2 * seg_x2, 16 + 3 * seg_x2);
        let (mut lo, mut hi) = (0, seg_x2 / 2);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if u16(t, ends + 2 * mid)? < c {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let seg = lo;
        let start = u16(t, starts + 2 * seg)?;
        if c < start {
            return None;
        }
        let delta = u16(t, deltas + 2 * seg).unwrap_or(0);
        let ro = u16(t, ranges + 2 * seg)?;
        if ro == 0 {
            return Some((c + delta) & 0xFFFF);
        }
        let g = u16(t, ranges + 2 * seg + ro + 2 * (c - start))?;
        if g == 0 {
            return None;
        }
        Some((g + delta) & 0xFFFF)
    }

    /// index12 looks c up in a format 12 subtable.
    fn index12(&self, c: i64) -> Option<i64> {
        let t = self.cmap;
        let n = u32(t, 12)?;
        if 16 + 12 * n > t.len() as i64 {
            return None;
        }
        let (mut lo, mut hi) = (0, n);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if u32(t, 16 + 12 * mid + 4)? < c {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        if lo >= n {
            return None;
        }
        let start = u32(t, 16 + 12 * lo)?;
        let first = u32(t, 16 + 12 * lo + 8)?;
        if c < start {
            return None;
        }
        let g = first + c - start;
        (g < self.num_glyphs).then_some(g)
    }

    /// Advance returns the advance width of glyph g in design units.
    pub fn advance(&self, g: i64) -> i64 {
        if g < 0 || g >= self.num_glyphs {
            return 0;
        }
        u16(self.hmtx, 4 * g.min(self.num_h_metrics - 1)).unwrap_or(0)
    }

    /// glyphData returns the glyf bytes of glyph g (empty for a glyph with
    /// no outline).
    fn glyph_data(&self, g: i64) -> Result<&'a [u8]> {
        if g < 0 || g >= self.num_glyphs {
            return Err(errorf!("ttf: glyph {g} out of range"));
        }
        let (a, b) = if self.loca_long {
            (u32(self.loca, 4 * g), u32(self.loca, 4 * g + 4))
        } else {
            (
                u16(self.loca, 2 * g).map(|v| 2 * v),
                u16(self.loca, 2 * g + 2).map(|v| 2 * v),
            )
        };
        a.zip(b)
            .and_then(|(a, b)| self.glyf.get(a as usize..b as usize))
            .ok_or_else(|| errorf!("ttf: glyph {g}: bad loca entry"))
    }

    /// Outline returns the contours of glyph g in design units, components
    /// of a composite glyph placed by their offsets and transforms.
    pub fn outline(&self, g: i64) -> Result<Vec<Contour>> {
        let mut out = Vec::new();
        self.outline_(g, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], 0, &mut out, &mut 0)?;
        Ok(out)
    }

    /// outline appends glyph g's contours, transformed by m (a, b, c, d,
    /// e, f: x' = a x + c y + e, y' = b x + d y + f), to out.
    fn outline_(
        &self,
        g: i64,
        m: [f64; 6],
        depth: i64,
        out: &mut Vec<Contour>,
        points: &mut i64,
    ) -> Result<()> {
        if depth > MAX_COMPONENT_DEPTH {
            return Err(errorf!(
                "ttf: glyph {g}: components nested past {MAX_COMPONENT_DEPTH}"
            ));
        }
        let b = self.glyph_data(g)?;
        if b.is_empty() {
            return Ok(());
        }
        let nc = i16(b, 0).ok_or_else(|| errorf!("ttf: glyph {g}: short header"))?;
        if nc < 0 {
            return self.composite(g, b, m, depth, out, points);
        }
        simple(g, b, nc, m, out, points)
    }

    /// composite decodes a composite glyph's components.
    fn composite(
        &self,
        g: i64,
        b: &[u8],
        m: [f64; 6],
        depth: i64,
        out: &mut Vec<Contour>,
        points: &mut i64,
    ) -> Result<()> {
        let mut p = 10;
        loop {
            let c = component(b, &mut p)
                .ok_or_else(|| errorf!("ttf: glyph {g}: malformed composite"))?;
            let [a, bb, cc, d] = c.map;
            let (dx, dy) = (c.dx as f64, c.dy as f64);
            // The component's map, then the parent's.
            let cm = [
                m[0] * a + m[2] * bb,
                m[1] * a + m[3] * bb,
                m[0] * cc + m[2] * d,
                m[1] * cc + m[3] * d,
                m[0] * dx + m[2] * dy + m[4],
                m[1] * dx + m[3] * dy + m[5],
            ];
            self.outline_(c.glyph, cm, depth + 1, out, points)?;
            // MORE_COMPONENTS
            if c.flags & 0x20 == 0 {
                return Ok(());
            }
        }
    }
}

/// Component is one component of a composite glyph: its offset and the
/// a, b, c, d of its map.
struct Component {
    flags: i64,
    glyph: i64,
    dx: i64,
    dy: i64,
    map: [f64; 4],
}

/// component reads the component at p of b and moves p past it, None
/// when b ends inside it.
fn component(b: &[u8], p: &mut i64) -> Option<Component> {
    let flags = u16(b, *p)?;
    let glyph = u16(b, *p + 2)?;
    *p += 4;
    let (mut dx, mut dy);
    // ARG_1_AND_2_ARE_WORDS
    if flags & 1 != 0 {
        (dx, dy) = (i16(b, *p)?, i16(b, *p + 2)?);
        *p += 4;
    } else {
        let args = at::<2>(b, *p)?;
        (dx, dy) = (args[0] as i8 as i64, args[1] as i8 as i64);
        *p += 2;
    }
    // point matching, not offsets: not applied
    if flags & 2 == 0 {
        (dx, dy) = (0, 0);
    }
    let mut f2dot14 = || {
        let v = i16(b, *p)?;
        *p += 2;
        Some(v as f64 / 16384.0)
    };
    let map = if flags & 8 != 0 {
        // WE_HAVE_A_SCALE
        let s = f2dot14()?;
        [s, 0.0, 0.0, s]
    } else if flags & 0x40 != 0 {
        // X_AND_Y_SCALE
        [f2dot14()?, 0.0, 0.0, f2dot14()?]
    } else if flags & 0x80 != 0 {
        // TWO_BY_TWO
        [f2dot14()?, f2dot14()?, f2dot14()?, f2dot14()?]
    } else {
        [1.0, 0.0, 0.0, 1.0]
    };
    Some(Component {
        flags,
        glyph,
        dx,
        dy,
        map,
    })
}

/// next_byte reads the byte at p of b and moves p past it.
fn next_byte(b: &[u8], p: &mut i64) -> Option<u8> {
    let v = at::<1>(b, *p)?;
    *p += 1;
    Some(v[0])
}

/// flag_bytes reads the flags of np points at p.
fn flag_bytes(b: &[u8], p: &mut i64, np: usize) -> Option<Vec<u8>> {
    let mut flags = Vec::with_capacity(np);
    while flags.len() < np {
        let fl = next_byte(b, p)?;
        flags.push(fl);
        if fl & 8 != 0 {
            let rep = next_byte(b, p)? as usize;
            flags.resize((flags.len() + rep).min(np), fl);
        }
    }
    Some(flags)
}

/// coordinates reads one axis of the points at p: short is the flag of a
/// one-byte step, same that of its sign or of a repeated coordinate.
fn coordinates(b: &[u8], p: &mut i64, flags: &[u8], short: u8, same: u8) -> Option<Vec<i64>> {
    let mut v = 0;
    let mut vs = Vec::with_capacity(flags.len());
    for &fl in flags {
        if fl & short != 0 {
            let d = next_byte(b, p)? as i64;
            v += if fl & same == 0 { -d } else { d };
        } else if fl & same == 0 {
            v += i16(b, *p)?;
            *p += 2;
        }
        vs.push(v);
    }
    Some(vs)
}

/// simple decodes a simple glyph of nc contours.
fn simple(
    g: i64,
    b: &[u8],
    nc: i64,
    m: [f64; 6],
    out: &mut Vec<Contour>,
    points: &mut i64,
) -> Result<()> {
    let bad = || errorf!("ttf: glyph {g}: malformed outline");
    let mut ends: Vec<i64> = Vec::new();
    for i in 0..nc {
        match u16(b, 10 + 2 * i) {
            Some(e) if ends.last().is_none_or(|&last| e >= last) => ends.push(e),
            _ => return Err(bad()),
        }
    }
    let Some(&last) = ends.last() else {
        return Ok(());
    };
    let np = last + 1;
    *points += np;
    if *points > MAX_POINTS {
        return Err(errorf!("ttf: glyph {g}: more than {MAX_POINTS} points"));
    }
    let ins_len = u16(b, 10 + 2 * nc).ok_or_else(bad)?;
    let mut p = 12 + 2 * nc + ins_len;
    let flags = flag_bytes(b, &mut p, np as usize).ok_or_else(bad)?;
    let xs = coordinates(b, &mut p, &flags, 2, 16).ok_or_else(bad)?;
    let ys = coordinates(b, &mut p, &flags, 4, 32).ok_or_else(bad)?;
    let mut start = 0;
    for e in ends {
        let end = e as usize + 1;
        let c: Contour = (start..end)
            .map(|i| {
                let (x, y) = (xs[i] as f64, ys[i] as f64);
                Point {
                    x: m[0] * x + m[2] * y + m[4],
                    y: m[1] * x + m[3] * y + m[5],
                    on: flags[i] & 1 != 0,
                }
            })
            .collect();
        if !c.is_empty() {
            out.push(c);
        }
        start = end;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// font returns the embedded font name's bytes.
    fn font(name: &str) -> &'static [u8] {
        render_fonts::bytes(name).unwrap()
    }

    /// The header facts of an embedded font are those fontTools reports
    /// for it (LiberationSans-Regular.ttf 2.1.5).
    #[test]
    fn parses() {
        let f = parse(font("LiberationSans-Regular.ttf")).unwrap();
        assert_eq!(
            [f.units_per_em(), f.ascent(), f.descent()],
            [2048, 1854, -434]
        );
        assert_eq!((f.index('A'), f.advance(f.index('A'))), (36, 1366));
        assert_ne!(f.index('\u{2192}'), 0);
        assert_eq!([f.index('\u{E000}'), f.index('\u{10FFFF}')], [0, 0]);
        for r in ['A', 'Ä', 'o', '→'] {
            assert!(!f.outline(f.index(r)).unwrap().is_empty(), "{r}");
        }
        // 'o' has an outer and an inner contour.
        assert_eq!(f.outline(f.index('o')).unwrap().len(), 2);
        assert!(f.outline(f.num_glyphs).is_err());
    }

    /// Every prefix of a font is refused or read without a panic.
    #[test]
    fn truncated() {
        let b = font("Carlito-Regular.ttf");
        let mut n = 0;
        while n < b.len() {
            if let Ok(f) = parse(&b[..n]) {
                for r in "Aa→₀".chars() {
                    let g = f.index(r);
                    f.advance(g);
                    let _ = f.outline(g);
                }
            }
            n += 1 + n / 7;
        }
    }

    /// Fonts with changed bytes never panic or pass the point bound.
    #[test]
    fn mutated() {
        let b = font("LiberationSerif-Regular.ttf");
        let mut r = gostd::rand::Rand::new_pcg(1, 2);
        let mut data = b.to_vec();
        for round in 0..300 {
            let mut changed = Vec::new();
            for _ in 0..1 + r.int_n(8) {
                let i = r.int_n(if round % 2 == 0 { 512 } else { b.len() as i64 }) as usize;
                data[i] = r.uint32() as u8;
                changed.push(i);
            }
            if let Ok(f) = parse(&data) {
                for g in (0..64).chain("Ag→é".chars().map(|c| f.index(c))) {
                    f.advance(g);
                    if let Ok(cs) = f.outline(g) {
                        assert!(cs.iter().map(Vec::len).sum::<usize>() as i64 <= MAX_POINTS);
                    }
                }
            }
            for i in changed {
                data[i] = b[i];
            }
        }
    }
}
