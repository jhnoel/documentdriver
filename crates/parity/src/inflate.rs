//! A small, unhurried DEFLATE decoder, independent of the port's own.

struct Bits<'a> {
    b: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<usize> {
        let v = self.b.get(self.at / 8)? >> (self.at % 8) & 1;
        self.at += 1;
        Some(v as usize)
    }

    fn take(&mut self, n: usize) -> Option<usize> {
        (0..n).try_fold(0, |v, i| Some(v | self.bit()? << i))
    }
}

/// A canonical Huffman code: how many codes have each length, and the
/// symbols in code order.
struct Code {
    count: [usize; 16],
    symbols: Vec<usize>,
}

impl Code {
    fn new(lengths: &[usize]) -> Code {
        let mut count = [0; 16];
        lengths.iter().for_each(|&l| count[l] += 1);
        count[0] = 0;
        let symbols = (1..16)
            .flat_map(|n| {
                lengths
                    .iter()
                    .enumerate()
                    .filter(move |(_, l)| **l == n)
                    .map(|(s, _)| s)
            })
            .collect();
        Code { count, symbols }
    }

    fn next(&self, bits: &mut Bits) -> Option<usize> {
        let (mut code, mut first, mut index) = (0, 0, 0);
        for n in 1..16 {
            code |= bits.bit()?;
            if code < first + self.count[n] {
                return self.symbols.get(index + code - first).copied();
            }
            index += self.count[n];
            first = (first + self.count[n]) << 1;
            code <<= 1;
        }
        None
    }
}

const LEN_BASE: [usize; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [usize; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [usize; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// The decompressed bytes of a raw DEFLATE stream, `None` when it is damaged.
pub fn inflate(b: &[u8]) -> Option<Vec<u8>> {
    let mut bits = Bits { b, at: 0 };
    let mut out = Vec::new();
    loop {
        let last = bits.bit()? == 1;
        let (lit, dist) = match bits.take(2)? {
            0 => {
                let at = bits.at.div_ceil(8);
                let n = u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize;
                out.extend_from_slice(b.get(at + 4..at + 4 + n)?);
                bits.at = (at + 4 + n) * 8;
                if last {
                    return Some(out);
                }
                continue;
            }
            1 => {
                let l: Vec<usize> = (0..288)
                    .map(|i| {
                        [8, 9, 7, 8]
                            [(i >= 144) as usize + (i >= 256) as usize + (i >= 280) as usize]
                    })
                    .collect();
                (Code::new(&l), Code::new(&[5; 30]))
            }
            2 => {
                let (nlit, ndist, ncode) =
                    (bits.take(5)? + 257, bits.take(5)? + 1, bits.take(4)? + 4);
                let mut l = [0; 19];
                for &i in &ORDER[..ncode] {
                    l[i] = bits.take(3)?;
                }
                let code = Code::new(&l);
                let mut l: Vec<usize> = Vec::new();
                while l.len() < nlit + ndist {
                    let (v, n) = match code.next(&mut bits)? {
                        16 => (*l.last()?, bits.take(2)? + 3),
                        17 => (0, bits.take(3)? + 3),
                        18 => (0, bits.take(7)? + 11),
                        s => (s, 1),
                    };
                    l.extend(std::iter::repeat_n(v, n));
                }
                (Code::new(&l[..nlit]), Code::new(l.get(nlit..nlit + ndist)?))
            }
            _ => return None,
        };
        loop {
            match lit.next(&mut bits)? {
                s @ 0..256 => out.push(s as u8),
                256 => break,
                s => {
                    let n = LEN_BASE.get(s - 257)? + bits.take(LEN_EXTRA[s - 257])?;
                    let d = dist.next(&mut bits)?;
                    let back = DIST_BASE.get(d)? + bits.take(d.saturating_sub(2) / 2)?;
                    let from = out.len().checked_sub(back)?;
                    for i in 0..n {
                        out.push(out[from + i]);
                    }
                }
            }
        }
        if last {
            return Some(out);
        }
    }
}
